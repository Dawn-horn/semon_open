/// 从 PokeAPI 获取第8~9世代宝可梦数据，映射到 Semon 属相/群类值体系，写入 data/生灵.db
///
/// 运行方式：cargo run --example import_creatures --no-default-features
///
/// 属性映射：grass→木 bug→蛊 water→水 ice→冰 fire→火 fighting→斗 ground→土 rock→岩 steel→金 flying→气 electric→雷 poison→毒
/// 普属相：normal/dragon/ghost/psychic/fairy/dark → 普
/// 双属性：取第一个有映射的属性
///
/// 群类值映射：物理=attack 能量=special-attack 物甲=defense 能抗=special-defense 敏捷=speed 生存=hp
/// 成长速度：总种族值≥600→迟滞 ≥510→徐缓 ≥440→快速 <440→迅速
/// 成长阶段：三段进化链→幼/青/熟，两段→青/熟，无进化→熟
/// 形态：基础形态→"基础"，非默认形态→"其他"，编号=PokeAPI编号-10000，跳过gmax

use rusqlite::{Connection, params};
use serde::Deserialize;
use std::thread;
use std::time::Duration;
use rayon::prelude::*;

#[derive(Deserialize)]
struct PokeApiStat {
    base_stat: u32,
    stat: PokeApiNamedResource,
}

#[derive(Deserialize)]
struct PokeApiType {
    #[serde(rename = "type")]
    type_info: PokeApiNamedResource,
}

#[derive(Deserialize)]
struct PokeApiNamedResource {
    name: String,
    url: String,
}

#[derive(Deserialize)]
struct PokeApiPokemon {
    stats: Vec<PokeApiStat>,
    types: Vec<PokeApiType>,
}

#[derive(Deserialize)]
struct PokeApiSpeciesName {
    name: String,
    language: PokeApiNamedResource,
}

#[derive(Deserialize)]
struct PokeApiVariety {
    is_default: bool,
    pokemon: PokeApiNamedResource,
}

#[derive(Deserialize)]
struct PokeApiSpecies {
    name: String,
    names: Vec<PokeApiSpeciesName>,
    evolution_chain: PokeApiUrl,
    varieties: Vec<PokeApiVariety>,
}

#[derive(Deserialize)]
struct PokeApiUrl {
    url: String,
}

/// 进化链节点（递归结构）
#[derive(Deserialize)]
struct EvolutionDetail {
    min_level: Option<u32>,
}

#[derive(Deserialize)]
struct EvolutionChainNode {
    species: PokeApiNamedResource,
    evolution_details: Vec<EvolutionDetail>,
    evolves_to: Vec<EvolutionChainNode>,
}

#[derive(Deserialize)]
struct EvolutionChain {
    chain: EvolutionChainNode,
}

/// 判断属性是否是"普属相兜底"类型（非一般属性，但映射到普）
fn 是普属相属性(属性: &str) -> bool {
    matches!(属性, "dragon" | "ghost" | "psychic" | "fairy" | "dark")
}

fn 属性转属相(属性: &str) -> Option<&'static str> {
    match 属性 {
        "grass"    => Some("木"),
        "bug"      => Some("蛊"),
        "water"    => Some("水"),
        "ice"      => Some("冰"),
        "fire"     => Some("火"),
        "fighting" => Some("斗"),
        "ground"   => Some("土"),
        "rock"     => Some("岩"),
        "steel"    => Some("金"),
        "flying"   => Some("气"),
        "electric" => Some("雷"),
        "poison"   => Some("毒"),
        "normal" | "dragon" | "ghost" | "psychic" | "fairy" | "dark" => Some("普"),
        _ => None,
    }
}

fn 总种族值转成长速度(总和: u32) -> &'static str {
    if 总和 >= 600 { "迟滞" }
    else if 总和 >= 510 { "徐缓" }
    else if 总和 >= 440 { "快速" }
    else { "迅速" }
}

/// 从 species URL 中提取编号，如 "https://pokeapi.co/api/v2/pokemon-species/906/" → 906
fn 提取编号(url: &str) -> Option<u32> {
    url.trim_end_matches('/').rsplit('/').next()?.parse().ok()
}

/// 遍历进化链，返回 (链最大深度, 当前深度, 进化到该阶段所需等级)
/// 进化等级：该节点的 evolution_details 中的 min_level（链头节点为 0）
fn 查找进化位置(节点: &EvolutionChainNode, 目标编号: u32, 当前深度: u32) -> Option<(u32, u32, u32)> {
    let 本节点编号 = 提取编号(&节点.species.url)?;
    if 本节点编号 == 目标编号 {
        let 最大深度 = 计算最大深度(节点, 当前深度);
        // 链头节点 evolution_details 为空，进化等级为 0
        let 进化等级 = 节点.evolution_details.first()
            .and_then(|d| d.min_level)
            .unwrap_or(0);
        return Some((最大深度, 当前深度, 进化等级));
    }
    for 子节点 in &节点.evolves_to {
        if let Some(结果) = 查找进化位置(子节点, 目标编号, 当前深度 + 1) {
            return Some(结果);
        }
    }
    None
}

/// 从当前节点向下计算最大深度
fn 计算最大深度(节点: &EvolutionChainNode, 当前深度: u32) -> u32 {
    if 节点.evolves_to.is_empty() {
        return 当前深度;
    }
    节点.evolves_to.iter()
        .map(|子| 计算最大深度(子, 当前深度 + 1))
        .max()
        .unwrap_or(当前深度)
}

/// 根据链总长度和当前深度确定成长阶段
fn 判断成长阶段(链最大深度: u32, 当前深度: u32) -> &'static str {
    match 链最大深度 {
        0 => "熟",
        1 => if 当前深度 == 0 { "青" } else { "熟" },
        _ => match 当前深度 {
            0 => "幼",
            1 => "青",
            _ => "熟",
        }
    }
}

/// 英文形态后缀 → 中文形态名
fn 形态后缀转中文(后缀: &str) -> &'static str {
    match 后缀 {
        // 地区形态
        "alola"           => "阿罗拉形",
        "galar"           => "伽勒尔形",
        "hisui"           => "洗翠形",
        "paldea"          => "帕底亚形",
        // 第八世代特殊形态
        "rapid-strike"    => "连击形",
        "single-strike"   => "一击形",
        "low-key"         => "低调形",
        "amped"           => "亢奋形",
        "ice"             => "冰形",
        "shadow"          => "暗影形",
        "hero"            => "英雄形",
        "crowned"         => "王者形",
        "eternamax"       => "无极巨化形",
        "original"        => "原始形",
        "hangry"          => "饥饿形",
        "full-belly"      => "饱腹形",
        "noice"           => "冰封形",
        "gorging"         => "暴食形",
        "gulping"         => "吞食形",
        "blue-striped"    => "蓝纹形",
        "red-striped"     => "红纹形",
        "white-striped"   => "白纹形",
        // 第九世代特殊形态
        "combat"          => "格斗形",
        "blaze"           => "火焰形",
        "aqua"            => "水流形",
        "teal"            => "青绿形",
        "wellspring"      => "涌泉形",
        "hearthflame"     => "炉火形",
        "cornerstone"     => "基石形",
        "walking-wake"    => "步行觉醒形",
        "raging-bolt"     => "狂怒雷霆形",
        "iron-leaves"     => "铁叶形",
        "iron-boulder"    => "铁岩形",
        "iron-crown"      => "铁冠形",
        "iron-valiant"    => "铁勇士形",
        "iron-moth"       => "铁蛾形",
        "iron-hands"      => "铁拳形",
        "iron-jugulis"    => "铁颈形",
        "iron-thorns"     => "铁刺形",
        "iron-treads"     => "铁履形",
        "iron-bundle"     => "铁包袱形",
        "roaming"         => "游荡形",
        "family-of-three" => "三口之家形",
        "four"            => "四形",
        "three"           => "三形",
        "two"             => "二形",
        "one"             => "一形",
        "zero"            => "零形",
        "glastrier"       => "雪暴马形",
        "spectrier"       => "灵幽马形",
        "ice-rider"       => "冰骑形",
        "shadow-rider"    => "暗影骑形",
        "dada"            => "达达形",
        "zen"             => "禅形",
        "galarian-zen"    => "伽勒尔禅形",
        "sky"             => "天空形",
        "land"            => "陆地形",
        "origin"          => "起源形",
        "therian"         => "灵兽形",
        "incarnate"       => "化身形",
        "black"           => "黑色形",
        "white"           => "白色形",
        "resolute"        => "决意形",
        "ordinary"        => "普通形",
        "pirouette"       => "舞步形",
        "aria"            => "歌唱形",
        "blade"           => "刀刃形",
        "shield"          => "盾牌形",
        "attack"          => "攻击形",
        "defense"         => "防御形",
        "speed"           => "速度形",
        "sunny"           => "晴天形",
        "rainy"           => "雨天形",
        "snowy"           => "雪天形",
        "heat"            => "热量形",
        "wash"            => "清洗形",
        "frost"           => "冷冻形",
        "fan"             => "旋转形",
        "mow"             => "割草形",
        "east"            => "东方形",
        "west"            => "西方形",
        "north"           => "北方形",
        "south"           => "南方形",
        "red"             => "红色形",
        "blue"            => "蓝色形",
        "yellow"          => "黄色形",
        "green"           => "绿色形",
        "orange"          => "橙色形",
        "indigo"          => "靛色形",
        "violet"          => "紫色形",
        "white-flower"    => "白花形",
        "yellow-flower"   => "黄花形",
        "orange-flower"   => "橙花形",
        "red-flower"      => "红花形",
        "blue-flower"     => "蓝花形",
        "natural"         => "自然形",
        "trash"           => "垃圾形",
        "sandy"           => "沙漠形",
        "plant"           => "植物形",
        "small"           => "小型形",
        "large"           => "大型形",
        "super"           => "超级形",
        "average"         => "平均形",
        "male"            => "雄性形",
        "female"          => "雌性形",
        "dusk"            => "黄昏形",
        "midnight"        => "深夜形",
        "midday"          => "正午形",
        "school"          => "群游形",
        "solo"            => "单独形",
        "disguised"       => "伪装形",
        "busted"          => "破绽形",
        "totem"           => "图腾形",
        "complete"        => "完全形",
        "50"              => "50%形",
        "10"              => "10%形",
        "starter"         => "初始形",
        "eternal"         => "永恒形",
        "crowned-sword"   => "王者之剑形",
        "crowned-shield"  => "王者之盾形",
        "phony"           => "假冒形",
        "antique"         => "古董形",
        "curly"           => "卷曲形",
        "droopy"          => "下垂形",
        "stretchy"        => "伸展形",
        "terastal"        => "太晶形",
        "stellar"         => "星晶形",
        "wellspring-mask" => "涌泉面具形",
        "hearthflame-mask"=> "炉火面具形",
        "cornerstone-mask"=> "基石面具形",
        "teal-mask"       => "青绿面具形",
        "indigo-disk"     => "靛蓝圆盘形",
        "bloodmoon"       => "血月形",
        _ => "其他形",
    }
}

/// 从 PokeAPI pokemon 名称中提取形态中文名
/// species_name 是 species 的 name 字段（如 "toxtricity"），不是默认形态的 pokemon name
fn 提取形态名(pokemon_name: &str, species_name: &str) -> Option<String> {
    let 前缀 = format!("{}-", species_name);
    let 后缀 = pokemon_name.strip_prefix(&前缀)?;
    // calyrex 的 ice/shadow 是骑乘形态，需要特殊处理
    let 中文 = if species_name == "calyrex" {
        match 后缀 {
            "ice"    => "冰骑形",
            "shadow" => "暗影骑形",
            other    => 形态后缀转中文(other),
        }
    } else {
        形态后缀转中文(后缀)
    };
    Some(中文.to_string())
}

struct 宝可梦完整数据 {
    编号: u32,
    名称: String,
    形态: String,
    属相: String,
    成长阶段: &'static str,
    成长度: u32,        // 进化所需等级，无进化为 0
    成长速度: &'static str,
    hp: u32,
    攻击: u32,
    防御: u32,
    特攻: u32,
    特防: u32,
    速度: u32,
}

/// 从 pokemon API 获取种族值和属相
fn 获取宝可梦基础数据(客户端: &reqwest::blocking::Client, pokemon_name: &str) -> Option<(String, u32, u32, u32, u32, u32, u32)> {
    let url = format!("https://pokeapi.co/api/v2/pokemon/{}", pokemon_name);
    let 响应 = 带重试请求(客户端, &url)?;
    let 数据: PokeApiPokemon = 响应.json().ok()?;

    let 属相 = {
        let 第一属性 = 数据.types.get(0).map(|t| t.type_info.name.as_str()).unwrap_or("");
        let 第二属性 = 数据.types.get(1).map(|t| t.type_info.name.as_str());
        // 第一属性映射到普，且是"兜底普"类型，尝试用第二属性
        let 候选 = if 是普属相属性(第一属性) {
            第二属性
                .and_then(|t| 属性转属相(t))
                .filter(|&s| s != "普")  // 第二属性也是普就还是用普
                .unwrap_or("普")
        } else {
            match 属性转属相(第一属性) {
                Some(s) => s,
                None => {
                    // 第一属性无映射，尝试第二属性
                    match 第二属性.and_then(|t| 属性转属相(t)) {
                        Some(s) => s,
                        None => {
                            let 描述: Vec<&str> = 数据.types.iter().map(|t| t.type_info.name.as_str()).collect();
                            println!("  跳过 {}（{}无映射）", pokemon_name, 描述.join("/"));
                            return None;
                        }
                    }
                }
            }
        };
        候选.to_string()
    };

    let mut hp = 0u32; let mut 攻击 = 0u32; let mut 防御 = 0u32;
    let mut 特攻 = 0u32; let mut 特防 = 0u32; let mut 速度 = 0u32;
    for stat in &数据.stats {
        match stat.stat.name.as_str() {
            "hp"              => hp   = stat.base_stat,
            "attack"          => 攻击 = stat.base_stat,
            "defense"         => 防御 = stat.base_stat,
            "special-attack"  => 特攻 = stat.base_stat,
            "special-defense" => 特防 = stat.base_stat,
            "speed"           => 速度 = stat.base_stat,
            _ => {}
        }
    }
    Some((属相, hp, 攻击, 防御, 特攻, 特防, 速度))
}

/// 带重试的 GET 请求，最多重试3次，每次间隔递增
fn 带重试请求(客户端: &reqwest::blocking::Client, url: &str) -> Option<reqwest::blocking::Response> {
    for 次数 in 0..3u32 {
        if 次数 > 0 {
            let 等待 = Duration::from_secs(2u64.pow(次数));
            eprintln!("  重试 {} ({}/3)，等待{}秒...", url, 次数 + 1, 等待.as_secs());
            thread::sleep(等待);
        }
        match 客户端.get(url).send() {
            Ok(r) if r.status().is_success() => return Some(r),
            Ok(r) => { eprintln!("  HTTP {} for {}", r.status(), url); }
            Err(e) => { eprintln!("  请求失败 {}: {}", url, e); }
        }
    }
    None
}

/// 获取进化链链头的 species 编号（即幼阶段编号）
fn 获取链头编号(节点: &EvolutionChainNode) -> Option<u32> {
    提取编号(&节点.species.url)
}

/// 遍历进化链，收集所有节点的 species 编号（按深度顺序）
fn 收集进化链所有编号(节点: &EvolutionChainNode, 结果: &mut Vec<u32>) {
    if let Some(编号) = 提取编号(&节点.species.url) {
        结果.push(编号);
    }
    for 子节点 in &节点.evolves_to {
        收集进化链所有编号(子节点, 结果);
    }
}

/// 爬取单个 species 的基础形态和非默认形态数据（带预计算的成长速度/阈值）
fn 爬取单个species_带速度(
    客户端: &reqwest::blocking::Client,
    species_编号: u32,
    写入编号: u32,
    成长阶段: &'static str,
    成长度: u32,
    成长速度: &'static str,
) -> Vec<宝可梦完整数据> {
    let mut 结果列表 = Vec::new();

    let species_url = format!("https://pokeapi.co/api/v2/pokemon-species/{}", species_编号);
    let species_resp = match 带重试请求(客户端, &species_url) {
        Some(r) => r,
        None => { eprintln!("  species 请求失败 #{:04}，跳过", species_编号); return 结果列表; }
    };
    let species: PokeApiSpecies = match species_resp.json() {
        Ok(s) => s,
        Err(e) => { eprintln!("  species 解析失败 #{:04}: {}", species_编号, e); return 结果列表; }
    };

    let 中文名 = species.names.iter()
        .find(|n| n.language.name == "zh-hans")
        .or_else(|| species.names.iter().find(|n| n.language.name == "zh-hant"))
        .map(|n| n.name.clone())
        .unwrap_or_else(|| format!("#{:04}", species_编号));

    thread::sleep(Duration::from_millis(150));
    let base_pokemon_name = species.varieties.iter()
        .find(|v| v.is_default)
        .map(|v| v.pokemon.name.clone())
        .unwrap_or_else(|| species_编号.to_string());

    // 记录基础形态的六维，用于过滤种族值相同的其他形态
    let mut 基础六维: Option<(u32,u32,u32,u32,u32,u32)> = None;

    if let Some((属相, hp, 攻击, 防御, 特攻, 特防, 速度_值)) = 获取宝可梦基础数据(客户端, &base_pokemon_name) {
        基础六维 = Some((hp, 攻击, 防御, 特攻, 特防, 速度_值));
        结果列表.push(宝可梦完整数据 {
            编号: 写入编号, 名称: 中文名.clone(), 形态: "基础".to_string(),
            属相, 成长阶段, 成长度, 成长速度,
            hp, 攻击, 防御, 特攻, 特防, 速度: 速度_值,
        });
    }

    for 形态 in species.varieties.iter().filter(|v| !v.is_default) {
        let pokemon_name = &形态.pokemon.name;
        if pokemon_name.contains("-gmax") { continue; }
        let 是巅形态 = pokemon_name.contains("-mega")
            || pokemon_name.contains("-stellar")
            || pokemon_name.contains("-eternamax");
        let 是mega形态 = pokemon_name.contains("-mega");
        let 形态名 = 提取形态名(pokemon_name, &species.name)
            .unwrap_or_else(|| "其他形".to_string());
        // mega 形态用"超级 名称"前缀，其他形态用"名称(形态名)"
        let (写入名称, 写入形态) = if 是mega形态 {
            (format!("超级 {}", 中文名), "其他".to_string())
        } else {
            (format!("{}({})", 中文名, 形态名), "其他".to_string())
        };
        // 巅形态成长阶段为巅，成长度与基础形态一致
        let (形态成长阶段, 形态成长度) = if 是巅形态 { ("巅", 成长度) } else { (成长阶段, 成长度) };
        thread::sleep(Duration::from_millis(200));
        if let Some((属相, hp, 攻击, 防御, 特攻, 特防, 速度_值)) = 获取宝可梦基础数据(客户端, pokemon_name) {
            // 六维与基础形态完全相同则跳过
            if 基础六维 == Some((hp, 攻击, 防御, 特攻, 特防, 速度_值)) {
                println!("  跳过 {}（种族值与基础形态相同）", 写入名称);
                continue;
            }
            结果列表.push(宝可梦完整数据 {
                编号: 写入编号, 名称: 写入名称, 形态: 写入形态,
                属相, 成长阶段: 形态成长阶段, 成长度: 形态成长度, 成长速度,
                hp, 攻击, 防御, 特攻, 特防, 速度: 速度_值,
            });
        }
    }

    结果列表
}

/// 获取进化链中所有成员的种族值总和，返回最大值
/// 用于统一决定整条链的成长速度
fn 计算链最高总种族值(客户端: &reqwest::blocking::Client, 链所有编号: &[u32]) -> u32 {
    let mut 最高总和 = 0u32;
    for &species_编号 in 链所有编号 {
        // 获取该 species 的默认形态 pokemon name
        let species_url = format!("https://pokeapi.co/api/v2/pokemon-species/{}", species_编号);
        let default_pokemon_name = match 带重试请求(客户端, &species_url) {
            Some(r) => match r.json::<PokeApiSpecies>() {
                Ok(s) => s.varieties.into_iter()
                    .find(|v| v.is_default)
                    .map(|v| v.pokemon.name)
                    .unwrap_or_else(|| species_编号.to_string()),
                Err(_) => continue,
            },
            None => continue,
        };
        thread::sleep(Duration::from_millis(150));
        let pokemon_url = format!("https://pokeapi.co/api/v2/pokemon/{}", default_pokemon_name);
        let 总和 = match 带重试请求(客户端, &pokemon_url) {
            Some(r) => match r.json::<PokeApiPokemon>() {
                Ok(数据) => 数据.stats.iter().map(|s| s.base_stat).sum(),
                Err(_) => continue,
            },
            None => continue,
        };
        thread::sleep(Duration::from_millis(150));
        if 总和 > 最高总和 { 最高总和 = 总和; }
    }
    最高总和
}

/// 返回值额外包含 (写入编号, 链所有编号) 供 main 维护已处理集合
fn 爬取宝可梦(
    客户端: &reqwest::blocking::Client,
    编号: u32,
) -> (Vec<宝可梦完整数据>, u32, Vec<u32>) {
    let mut 结果列表 = Vec::new();

    // 1. 获取 species，拿到进化链 URL
    let species_url = format!("https://pokeapi.co/api/v2/pokemon-species/{}", 编号);
    let species_resp = match 带重试请求(客户端, &species_url) {
        Some(r) => r,
        None => { eprintln!("  species 请求失败 #{:04}，跳过", 编号); return (结果列表, 编号, vec![编号]); }
    };
    let species: PokeApiSpecies = match species_resp.json() {
        Ok(s) => s,
        Err(e) => { eprintln!("  species 解析失败 #{:04}: {}", 编号, e); return (结果列表, 编号, vec![编号]); }
    };

    // 2. 获取进化链，收集所有编号和深度信息
    thread::sleep(Duration::from_millis(150));
    let evo_chain = match 带重试请求(客户端, &species.evolution_chain.url) {
        Some(r) => match r.json::<EvolutionChain>() {
            Ok(evo) => evo,
            Err(_) => {
                // 进化链解析失败，只处理当前编号，视为熟阶段
                let 数据 = 爬取单个species_带速度(客户端, 编号, 编号, "熟", 0, "快速");
                return (数据, 编号, vec![编号]);
            }
        },
        None => {
            let 数据 = 爬取单个species_带速度(客户端, 编号, 编号, "熟", 0, "快速");
            return (数据, 编号, vec![编号]);
        }
    };

    // 3. 收集链内所有编号，确定链头（写入编号）
    let mut 链所有编号 = Vec::new();
    收集进化链所有编号(&evo_chain.chain, &mut 链所有编号);
    let 写入编号 = 获取链头编号(&evo_chain.chain).unwrap_or(编号);

    // 4. 统一计算链最高总种族值，决定成长速度
    thread::sleep(Duration::from_millis(150));
    let 链最高总和 = 计算链最高总种族值(客户端, &链所有编号);
    let 成长速度 = 总种族值转成长速度(链最高总和);

    // 5. 遍历链内所有编号，每个都爬一遍（< 810 的前置成员也包含在内）
    for &成员编号 in &链所有编号 {
        let (成长阶段, 成长度) = if let Some((链最大深度, 当前深度, 进化等级)) =
            查找进化位置(&evo_chain.chain, 成员编号, 0)
        {
            (判断成长阶段(链最大深度, 当前深度), 进化等级)
        } else {
            ("熟", 0)
        };
        thread::sleep(Duration::from_millis(150));
        let 成员数据 = 爬取单个species_带速度(
            客户端, 成员编号, 写入编号,
            成长阶段, 成长度, 成长速度,
        );
        结果列表.extend(成员数据);
    }

    (结果列表, 写入编号, 链所有编号)
}

fn 初始化数据库(连接: &Connection) {
    连接.execute_batch("
        CREATE TABLE IF NOT EXISTS 生灵模板 (
            编号            INTEGER NOT NULL,
            成长阶段        TEXT NOT NULL DEFAULT '幼',
            形态            TEXT NOT NULL DEFAULT '基础',
            名称            TEXT NOT NULL,
            属相            TEXT NOT NULL,
            成长度          INTEGER NOT NULL DEFAULT 0,
            成长速度        TEXT NOT NULL DEFAULT '快速',
            群类_物理       INTEGER NOT NULL DEFAULT 50,
            群类_能量       INTEGER NOT NULL DEFAULT 50,
            群类_物甲       INTEGER NOT NULL DEFAULT 50,
            群类_能抗       INTEGER NOT NULL DEFAULT 50,
            群类_敏捷       INTEGER NOT NULL DEFAULT 50,
            群类_生存       INTEGER NOT NULL DEFAULT 50,
            技巧列表        TEXT NOT NULL DEFAULT '',
            PRIMARY KEY (编号, 成长阶段, 形态)
        );
        CREATE TABLE IF NOT EXISTS 技巧 (
            id          INTEGER PRIMARY KEY,
            名称        TEXT NOT NULL,
            类型        TEXT NOT NULL DEFAULT '攻法物理',
            攻击性      INTEGER NOT NULL DEFAULT 50,
            精准度      TEXT NOT NULL DEFAULT '85',
            怒气消耗    INTEGER NOT NULL DEFAULT 20,
            属相        TEXT,
            效果列表    TEXT NOT NULL DEFAULT ''
        );
    ").expect("建表失败");
}

fn main() {
    // 第一世代 #1~#151，第三世代 #252~#386，第8~9世代 #810~#1025
    let 编号列表: Vec<u32> = (1u32..=151).chain(252u32..=386).chain(810u32..=1025).collect();
    println!("开始导入第1、3、8~9世代宝可梦（共{}只）", 编号列表.len());
    println!("数据来源：https://pokeapi.co");
    println!("属性映射：grass→木 bug→蛊 water→水 ice→冰 fire→火 fighting→斗 ground→土 rock→岩 steel→金 flying→气 electric→雷 poison→毒 normal/dragon/ghost/psychic/fairy/dark→普");
    println!("成长阶段：三段进化→幼/青/熟，两段→青/熟，无进化→熟");
    println!("形态：基础形态→'基础'，非默认形态→'其他'，跳过gmax\n");

    std::fs::create_dir_all("data").expect("无法创建 data 目录");
    let 连接 = Connection::open("data/生灵.db").expect("无法打开数据库");
    初始化数据库(&连接);

    let 客户端 = std::sync::Arc::new(
        reqwest::blocking::Client::builder()
            .user_agent("semon-importer/1.0")
            .timeout(Duration::from_secs(30))
            .build().expect("无法创建 HTTP 客户端")
    );

    // 线程安全的已处理编号集合，避免同一条进化链被多个线程重复爬取
    let 已处理: std::sync::Arc<dashmap::DashSet<u32>> = std::sync::Arc::new(dashmap::DashSet::new());
    let 总数 = 编号列表.len();
    let 已完成数 = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));

    println!("开始并行爬取（线程数={}）...\n", rayon::current_num_threads());

    // 并行爬取：每个编号检查是否已被处理，未处理则爬整条链
    let 结果集: Vec<Vec<宝可梦完整数据>> = 编号列表
        .into_par_iter()
        .filter_map(|编号| {
            // insert 返回 false 说明已被其他线程抢先标记，跳过
            if !已处理.insert(编号) {
                return None;
            }
            let c = std::sync::Arc::clone(&客户端);
            let (数据列表, _, 链所有编号) = 爬取宝可梦(&c, 编号);
            // 将整条链标记为已处理
            for n in &链所有编号 {
                已处理.insert(*n);
            }
            let 完成 = 已完成数.fetch_add(链所有编号.len(), std::sync::atomic::Ordering::Relaxed) + 链所有编号.len();
            println!("[{}/{}] #{:04} 完成（链含{}个成员）", 完成.min(总数), 总数, 编号, 链所有编号.len());
            if 数据列表.is_empty() { None } else { Some(数据列表) }
        })
        .collect();

    // 串行写入数据库
    let mut 成功数 = 0u32;
    let mut 跳过数 = 0u32;

    for 数据列表 in 结果集 {
        for d in 数据列表 {
            let 总和 = d.hp + d.攻击 + d.防御 + d.特攻 + d.特防 + d.速度;
            match 连接.execute(
                "INSERT OR REPLACE INTO 生灵模板 (
                    编号, 成长阶段, 形态, 名称, 属相, 成长度, 成长速度,
                    群类_物理, 群类_能量, 群类_物甲, 群类_能抗, 群类_敏捷, 群类_生存,
                    技巧列表
                ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,'')",
                params![d.编号, d.成长阶段, d.形态, d.名称, d.属相, d.成长度, d.成长速度,
                         d.攻击, d.特攻, d.防御, d.特防, d.速度, d.hp],
            ) {
                Ok(_) => {
                    println!("✓ {} [{}] ({}属相, {}阶, lv{}, {}速, 总{})", d.名称, d.形态, d.属相, d.成长阶段, d.成长度, d.成长速度, 总和);
                    成功数 += 1;
                }
                Err(e) => {
                    eprintln!("✗ #{:04} {} 写入失败: {}", d.编号, d.名称, e);
                    跳过数 += 1;
                }
            }
        }
    }

    println!("\n完成！导入：{}，跳过/失败：{}", 成功数, 跳过数);

    // 重置编号：按原始编号排序，从1开始分配新连续编号
    println!("正在重置编号...");
    // 取出所有唯一原始编号，按升序排列
    let 原始编号列表: Vec<u32> = {
        let mut 语句 = 连接.prepare("SELECT DISTINCT 编号 FROM 生灵模板 ORDER BY 编号 ASC").unwrap();
        语句.query_map([], |行| 行.get::<_, u32>(0)).unwrap()
            .filter_map(|r| r.ok())
            .collect()
    };
    // 用临时负数编号避免 UPDATE 时主键冲突（SQLite 不支持 DEFERRED 约束）
    for (新编号, &旧编号) in 原始编号列表.iter().enumerate() {
        let 临时编号 = -((新编号 as i64) + 1);
        连接.execute(
            "UPDATE 生灵模板 SET 编号 = ?1 WHERE 编号 = ?2",
            rusqlite::params![临时编号, 旧编号],
        ).unwrap();
    }
    // 再把临时负数编号改为最终正数编号
    for (新编号, _) in 原始编号列表.iter().enumerate() {
        let 临时编号 = -((新编号 as i64) + 1);
        let 最终编号 = (新编号 as u32) + 1;
        连接.execute(
            "UPDATE 生灵模板 SET 编号 = ?1 WHERE 编号 = ?2",
            rusqlite::params![最终编号, 临时编号],
        ).unwrap();
    }
    println!("编号重置完成，共 {} 个唯一编号（1~{}）", 原始编号列表.len(), 原始编号列表.len());
    println!("数据已写入 data/生灵.db");
}
