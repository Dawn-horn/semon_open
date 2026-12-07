//! 生灵数据缓存（只读静态数据）与生灵实例数据库操作

use std::collections::{HashMap, HashSet};
use rusqlite::{Connection, Row, params};
use rand::Rng;

use crate::common::creature::字符串转属相;
use crate::common::types::{
    错误类型, 结果, 成长阶段, 成长速度, 技巧类型, 精准度,
    技巧解锁条目, 技巧, 作用, 生灵模板, 生灵实例, 损伤状态类型,
    效果模板定义, 效果参数定义,
};

// ── 生灵数据缓存 ──────────────────────────────────────────────────

/// 内存缓存：启动时从 data/生灵.db 加载
pub struct 生灵数据缓存 {
    pub 模板表: HashMap<(u32, 成长阶段, String), 生灵模板>,
    pub 技巧表: HashMap<u32, 技巧>,
    pub 作用模板缓存: HashMap<String, 效果模板定义>,
}

fn 规范化旧作用键(raw: &str) -> String {
    fn quote(segment: &str) -> String {
        let key = segment.trim();
        if key.starts_with('"') || key.starts_with('\'') { key.to_string() }
        else { format!("\"{}\"", key.replace('"', "\\\"")) }
    }
    raw.lines().map(|line| {
        let trimmed = line.trim();
        if let Some(inner) = trimmed.strip_prefix("[[").and_then(|v| v.strip_suffix("]]")) {
            format!("[[{}]]", inner.split('.').map(quote).collect::<Vec<_>>().join("."))
        } else if let Some(inner) = trimmed.strip_prefix('[').and_then(|v| v.strip_suffix(']')) {
            format!("[{}]", inner.split('.').map(quote).collect::<Vec<_>>().join("."))
        } else if let Some((key, value)) = line.split_once('=') {
            format!("{} = {}", quote(key), value.trim())
        } else { line.to_string() }
    }).collect::<Vec<_>>().join("\n")
}

impl 生灵数据缓存 {
    /// 以只读模式打开 data/生灵.db，加载全部模板和技巧到内存
    pub fn 加载(路径: &str) -> 结果<Self> {
        let 连接 = Connection::open_with_flags(
            路径,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        ).map_err(|e| 错误类型::数据库错误(format!("打开生灵数据库失败: {}", e)))?;

        let mut 模板表: HashMap<(u32, 成长阶段, String), 生灵模板> = HashMap::new();
        let mut 技巧表: HashMap<u32, 技巧> = HashMap::new();

        // 加载技巧表
        {
            let mut 语句 = 连接.prepare(
                "SELECT id, 名称, 类型, 攻击性, 精准度, 怒气消耗, 属相, 作用 FROM 技巧"
            ).map_err(|e| 错误类型::数据库错误(e.to_string()))?;

            let 行迭代器 = 语句.query_map([], |行| {
                let id: u32 = 行.get(0)?;
                let 名称: String = 行.get(1)?;
                let 类型字符串: String = 行.get(2)?;
                let 攻击性: u32 = 行.get(3)?;
                let 精准度字符串: String = 行.get(4)?;
                let 怒气消耗: u32 = 行.get(5)?;
                let 属相字符串: Option<String> = 行.get(6)?;
                let 作用字符串: String = 行.get(7)?;
                Ok((id, 名称, 类型字符串, 攻击性, 精准度字符串, 怒气消耗, 属相字符串, 作用字符串))
            }).map_err(|e| 错误类型::数据库错误(e.to_string()))?;

            for 行结果 in 行迭代器 {
                match 行结果 {
                    Ok((id, 名称, 类型字符串, 攻击性, 精准度字符串, 怒气消耗, 属相字符串, 作用字符串)) => {
                        let 类型 = match 类型字符串.as_str() {
                            "攻法物理" => 技巧类型::攻法物理,
                            "攻法能量" => 技巧类型::攻法能量,
                            "妙窍" => 技巧类型::妙窍,
                            "必杀" => 技巧类型::必杀,
                            other => {
                                log::warn!("未知技巧类型: {}", other);
                                continue;
                            }
                        };
                        let 精准度 = if 精准度字符串 == "*" {
                            精准度::必中
                        } else {
                            match 精准度字符串.parse::<u32>() {
                                Ok(v) => 精准度::数值(v),
                                Err(_) => {
                                    log::warn!("无法解析精准度: {}", 精准度字符串);
                                    continue;
                                }
                            }
                        };
                        let 属相 = match 属相字符串 {
                            None => None,
                            Some(ref s) => 字符串转属相(s),
                        };
                        let 作用 = if 作用字符串.is_empty() {
                            作用 { 效果列表: vec![] }
                        } else {
                            // 现有技能库沿用中文裸键（旧导入器写法）；标准 TOML 要求这些键加引号。
                            // 仅在原样解析失败时规范化键名，避免把合法新数据误改。
                            match toml::from_str::<作用>(&作用字符串)
                                .or_else(|_| toml::from_str::<作用>(&规范化旧作用键(&作用字符串))) {
                                Ok(a) => a,
                                Err(e) => {
                                    return Err(错误类型::数据库错误(format!("解析技巧 {} 作用失败: {}", id, e)));
                                }
                            }
                        };
                        技巧表.insert(id, 技巧 { id, 名称, 类型, 属相, 攻击性, 精准度, 怒气消耗, 作用 });
                    }
                    Err(e) => {
                        log::warn!("跳过技巧记录: {}", e);
                    }
                }
            }
        }

        // 加载生灵模板表
        {
            let mut 语句 = 连接.prepare(
                "SELECT 编号, 成长阶段, 形态, 名称, 属相, 成长度, 成长速度, 群类_物理, 群类_能量, 群类_物甲, 群类_能抗, 群类_敏捷, 群类_生存, 技巧列表 FROM 生灵模板"
            ).map_err(|e| 错误类型::数据库错误(e.to_string()))?;

            let 行迭代器 = 语句.query_map([], |行| {
                let 编号: u32 = 行.get(0)?;
                let 成长阶段字符串: String = 行.get(1)?;
                let 形态: String = 行.get(2)?;
                let 名称: String = 行.get(3)?;
                let 属相字符串: String = 行.get(4)?;
                let 成长度: u32 = 行.get(5)?;
                let 成长速度字符串: String = 行.get(6)?;
                let 群类_物理: u32 = 行.get(7)?;
                let 群类_能量: u32 = 行.get(8)?;
                let 群类_物甲: u32 = 行.get(9)?;
                let 群类_能抗: u32 = 行.get(10)?;
                let 群类_敏捷: u32 = 行.get(11)?;
                let 群类_生存: u32 = 行.get(12)?;
                let 技巧列表字符串: String = 行.get(13)?;
                Ok((编号, 形态, 名称, 属相字符串, 成长阶段字符串, 成长度,
                    成长速度字符串,
                    群类_物理, 群类_能量, 群类_物甲, 群类_能抗, 群类_敏捷, 群类_生存,
                    技巧列表字符串))
            }).map_err(|e| 错误类型::数据库错误(e.to_string()))?;

            for 行结果 in 行迭代器 {
                match 行结果 {
                    Ok((编号, 形态, 名称, 属相字符串, 成长阶段字符串, 成长度,
                        成长速度字符串,
                        群类_物理, 群类_能量, 群类_物甲, 群类_能抗, 群类_敏捷, 群类_生存,
                        技巧列表字符串)) => {
                        let 属相 = match 字符串转属相(&属相字符串) {
                            Some(a) => a,
                            None => {
                                log::warn!("未知属相: {}", 属相字符串);
                                continue;
                            }
                        };
                        let 成长阶段 = match 字符串转成长阶段(&成长阶段字符串) {
                            Some(s) => s,
                            None => {
                                log::warn!("未知成长阶段: {}", 成长阶段字符串);
                                continue;
                            }
                        };
                        let 成长速度 = match 字符串转成长速度(&成长速度字符串) {
                            Some(s) => s,
                            None => {
                                log::warn!("未知成长速度: {}", 成长速度字符串);
                                continue;
                            }
                        };
                        let 技巧列表: Vec<技巧解锁条目> = if 技巧列表字符串.is_empty() {
                            vec![]
                        } else {
                            // 解析 TOML 数组格式的技巧列表
                            match toml::from_str::<toml::Value>(&技巧列表字符串) {
                                Ok(toml::Value::Table(表)) => {
                                    if let Some(数组) = 表.get("条目").and_then(|v| v.as_array()) {
                                        数组.iter().filter_map(|v| {
                                            let 技巧id = v.get("技巧id").or_else(|| v.get("skill_id"))
                                                .and_then(|v| v.as_integer()).map(|v| v as u32)?;
                                            let 解锁成长度 = v.get("解锁成长度").or_else(|| v.get("unlock_growth"))
                                                .and_then(|v| v.as_integer()).map(|v| v as u32).unwrap_or(0);
                                            Some(技巧解锁条目 { 技巧id, 解锁成长度 })
                                        }).collect()
                                    } else {
                                        vec![]
                                    }
                                }
                                Ok(_) => vec![],
                                Err(e) => {
                                    log::warn!("解析模板 {} 技巧列表失败: {}", 编号, e);
                                    vec![]
                                }
                            }
                        };
                        // 常用技巧：从技巧列表中取前4个作为常用技巧
                        let 常用技巧: Vec<u32> = 技巧列表.iter()
                            .take(4)
                            .map(|条目| 条目.技巧id)
                            .collect();
                        模板表.insert((编号, 成长阶段, 形态.clone()), 生灵模板 {
                            编号, 形态, 名称, 属相, 成长阶段, 成长度,
                            成长速度,
                            群类_物理, 群类_能量, 群类_物甲, 群类_能抗, 群类_敏捷, 群类_生存,
                            技巧列表,
                            常用技巧,
                        });
                    }
                    Err(e) => {
                        log::warn!("跳过生灵模板记录: {}", e);
                    }
                }
            }
        }

        // 加载作用模板缓存
        let 作用模板缓存 = 加载作用模板缓存(&连接);

        Ok(生灵数据缓存 { 模板表, 技巧表, 作用模板缓存 })
    }

    /// 查询指定效果类型的模板定义
    pub fn 查询效果模板定义(&self, 效果类型: &str) -> Option<&效果模板定义> {
        self.作用模板缓存.get(效果类型)
    }

    /// 查询基础形态模板（默认取"基础"形态，若无则取该编号第一个）
    pub fn 查询生灵模板(&self, 编号: u32) -> Option<&生灵模板> {
        [成长阶段::熟, 成长阶段::青, 成长阶段::幼].iter()
            .find_map(|阶段| self.模板表.get(&(编号, *阶段, "基础".to_string())))
            .or_else(|| self.模板表.iter().find(|((n, _, _), _)| *n == 编号).map(|(_, v)| v))
    }

    /// 聚合技巧列表：从当前成长阶段向下查找，累加所有阶段的技巧（去重，取第一次出现）
    /// 例如 青 阶段 → 会聚合 青 + 幼 两个模板里所有的技巧解锁条目
    pub fn 聚合技巧列表(&self, 编号: u32, 当前阶段: &成长阶段) -> Vec<技巧解锁条目> {
        let 阶段顺序: Vec<&成长阶段> = match 当前阶段 {
            成长阶段::巅 => vec![&成长阶段::巅, &成长阶段::熟, &成长阶段::青, &成长阶段::幼],
            成长阶段::熟 => vec![&成长阶段::熟, &成长阶段::青, &成长阶段::幼],
            成长阶段::青 => vec![&成长阶段::青, &成长阶段::幼],
            成长阶段::幼 => vec![&成长阶段::幼],
            成长阶段::蛋 => vec![&成长阶段::幼], // 蛋阶段使用幼模板的技巧
        };
        let mut 结果: Vec<技巧解锁条目> = Vec::new();
        let mut 已见: HashSet<u32> = HashSet::new();
        for &阶段 in &阶段顺序 {
            if let Some(模板) = self.模板表.get(&(编号, *阶段, "基础".to_string())) {
                for 条目 in &模板.技巧列表 {
                    if 已见.insert(条目.技巧id) {
                        结果.push(条目.clone());
                    }
                }
            }
        }
        结果
    }

    /// 查询指定编号、成长阶段和形态的模板
    pub fn 查询生灵模板完整(&self, 编号: u32, 成长阶段: &成长阶段, 形态: &str) -> Option<&生灵模板> {
        self.模板表.get(&(编号, *成长阶段, 形态.to_string()))
    }

    pub fn 查询技巧(&self, id: u32) -> Option<&技巧> {
        self.技巧表.get(&id)
    }

    /// 随机选取一个模板编号（用于捕获逻辑）
    pub fn 随机模板编号(&self) -> Option<u32> {
        if self.模板表.is_empty() {
            return None;
        }
        // 只从基础形态+熟阶段中随机，避免重复同一只
        let 候选: Vec<u32> = self.模板表.keys()
            .filter(|(_, 阶段, 形态)| *阶段 == 成长阶段::熟 && 形态 == "基础")
            .map(|(编号, _, _)| *编号)
            .collect();
        let 候选 = if 候选.is_empty() {
            self.模板表.keys().map(|(编号, _, _)| *编号).collect::<Vec<_>>()
        } else {
            候选
        };
        let 索引 = rand::thread_rng().gen_range(0..候选.len());
        Some(候选[索引])
    }
}

// ── 作用模板缓存加载 ──────────────────────────────────────────────

/// 从数据库连接加载作用模板缓存（v2 单行格式）
pub fn 加载作用模板缓存(连接: &Connection) -> HashMap<String, 效果模板定义> {
    // 检查 作用模板 表是否存在
    let 表存在: bool = 连接.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='作用模板'",
        [],
        |行| 行.get::<_, i64>(0),
    ).unwrap_or(0) > 0;

    if !表存在 {
        log::warn!("作用模板表不存在，作用模板缓存初始化为空");
        return HashMap::new();
    }

    // 检测是否为新 Schema（有 编号 列）
    let is_v2: bool = 连接.query_row(
        "SELECT COUNT(*) FROM pragma_table_info('作用模板') WHERE name='编号'",
        [],
        |行| 行.get::<_, i64>(0),
    ).unwrap_or(0) > 0;

    if is_v2 {
        加载作用模板缓存_v2(连接)
    } else {
        log::warn!("作用模板表使用旧 Schema（缺少编号列），请运行 import_effect_templates 升级");
        HashMap::new()
    }
}

/// 参数定义数据使用中文裸键（如 `[[参数]]`、`名称 = ...`），而 TOML 规范要求裸键仅含 ASCII。
/// 解析前将非 ASCII 裸键统一加引号，兼容既有数据与测试，且与键序无关。
fn 规范化参数定义toml(原始: &str) -> String {
    let mut 结果 = String::with_capacity(原始.len() + 16);
    for 行 in 原始.lines() {
        let 修剪 = 行.trim_start();
        if 修剪.starts_with("[[") && 修剪.ends_with("]]") {
            // [[参数]] -> [["参数"]]
            let 键 = &修剪[2..修剪.len() - 2];
            结果.push_str(&format!("[[\"{}\"]]\n", 键));
        } else if let Some(等号位) = 修剪.find('=') {
            let 键 = 修剪[..等号位].trim();
            let 值 = 修剪[等号位 + 1..].trim();
            if 键.chars().any(|c| !c.is_ascii()) {
                结果.push_str(&format!("\"{}\" = {}\n", 键, 值));
            } else {
                结果.push_str(行);
                结果.push('\n');
            }
        } else {
            结果.push_str(行);
            结果.push('\n');
        }
    }
    结果
}

/// 加载 v2 格式作用模板（每行一种效果，参数定义按 TOML [[参数]] 解析）
fn 加载作用模板缓存_v2(连接: &Connection) -> HashMap<String, 效果模板定义> {
    let mut 语句 = match 连接.prepare(
        "SELECT 效果类型, 编号, 时点, 优先级, 参数定义, 说明 FROM 作用模板 ORDER BY 编号"
    ) {
        Ok(s) => s,
        Err(e) => {
            log::warn!("准备作用模板查询语句失败: {}", e);
            return HashMap::new();
        }
    };

    let 行迭代器 = match 语句.query_map([], |行| {
        let 效果类型: String = 行.get(0)?;
        let 编号: u32 = 行.get(1)?;
        let 时点: String = 行.get(2)?;
        let 优先级: i32 = 行.get(3)?;
        let 参数定义字符串: String = 行.get(4)?;
        let 说明: String = 行.get(5)?;
        Ok((效果类型, 编号, 时点, 优先级, 参数定义字符串, 说明))
    }) {
        Ok(iter) => iter,
        Err(e) => {
            log::warn!("查询作用模板失败: {}", e);
            return HashMap::new();
        }
    };

    let mut 缓存: HashMap<String, 效果模板定义> = HashMap::new();

    for 行结果 in 行迭代器 {
        match 行结果 {
            Ok((效果类型, 编号, 时点, 优先级, 参数定义字符串, 说明)) => {
                // 按编号排序（已在 SQL 中 ORDER BY）
                let 参数列表: Vec<效果参数定义> = if 参数定义字符串.is_empty() {
                    Vec::new()
                } else {
                    let 规范化字符串 = 规范化参数定义toml(&参数定义字符串);
                    match toml::from_str::<toml::Value>(&规范化字符串) {
                        Ok(toml::Value::Table(表)) => {
                            if let Some(数组) = 表.get("参数").and_then(|v| v.as_array()) {
                                数组.iter().filter_map(|v| {
                                    let 名称 = v.get("名称")
                                        .and_then(|n| n.as_str())
                                        .map(|s| s.to_string())?;
                                    let 类型 = v.get("类型")
                                        .and_then(|t| t.as_str())
                                        .map(|s| s.to_string())
                                        .unwrap_or_else(|| "字符串".to_string());
                                    let 默认值 = v.get("默认值").cloned();
                                    let 参数说明 = v.get("说明")
                                        .and_then(|t| t.as_str())
                                        .map(|s| s.to_string())
                                        .unwrap_or_default();
                                    Some(效果参数定义 { 名称, 类型, 默认值, 说明: 参数说明 })
                                }).collect()
                            } else {
                                log::warn!("效果 {} 参数定义格式错误（缺少数组）", 效果类型);
                                Vec::new()
                            }
                        }
                        Ok(_) => {
                            log::warn!("效果 {} 参数定义格式错误", 效果类型);
                            Vec::new()
                        }
                        Err(e) => {
                            log::warn!("效果 {} 参数定义 TOML 解析失败: {}", 效果类型, e);
                            Vec::new()
                        }
                    }
                };

                let 模板 = 效果模板定义 {
                    效果类型: 效果类型.clone(),
                    编号,
                    时点,
                    优先级,
                    参数定义: 参数列表,
                    说明,
                };
                log::debug!("加载效果模板 #{} {} (时点={}, 参数数={})", 
                    编号, 效果类型, 模板.时点, 模板.参数定义.len());
                缓存.insert(效果类型, 模板);
            }
            Err(e) => {
                log::warn!("读取作用模板行失败: {}", e);
            }
        }
    }

    log::info!("作用模板缓存加载完成：{} 条效果模板", 缓存.len());
    缓存
}


/// 检查 data/生灵.db 是否存在且包含生灵模板数据，若不存在或为空则用内嵌默认数据初始化
pub fn 确保生灵数据库存在(路径: &str) -> rusqlite::Result<()> {
    let 连接 = rusqlite::Connection::open(路径)?;
    // ★ `t3`（`A-5`）：**写连接**统一经单一登记源（`db.rs::应用连接设置`）——
    //   本函数会 `execute_batch` 建表/灌默认数据 ⇒ 属**写路径**，必须与外键开关同源。
    crate::server::db::应用连接设置(&连接)?;

    // 检查生灵模板表和作用模板表是否都存在且有数据
    let 需要初始化 = |表名: &str| -> bool {
        let 表存在: bool = 连接.query_row(
            &format!("SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='{}'", 表名),
            [],
            |行| 行.get::<_, i64>(0),
        ).unwrap_or(0) > 0;
        if !表存在 { return true; }
        连接.query_row(
            &format!("SELECT COUNT(*) FROM \"{}\"", 表名), [], |行| 行.get::<_, i64>(0),
        ).unwrap_or(0) == 0
    };

    if !需要初始化("生灵模板") && !需要初始化("作用模板") {
        return Ok(());
    }

    log::info!("生灵数据库不完整，使用内嵌默认数据初始化");
    let sql = include_str!("default_creature_db.sql");
    连接.execute_batch(sql)?;

    let 模板数: i64 = 连接.query_row("SELECT COUNT(*) FROM 生灵模板", [], |行| 行.get(0)).unwrap_or(0);
    let 作用数: i64 = 连接.query_row("SELECT COUNT(*) FROM 作用模板", [], |行| 行.get(0)).unwrap_or(0);
    log::info!("生灵数据库初始化完成，生灵模板 {} 条，作用模板 {} 条", 模板数, 作用数);
    Ok(())
}


// ── 辅助函数 ──────────────────────────────────────────────────────

pub fn 字符串转成长阶段(s: &str) -> Option<成长阶段> {
    match s {
        "蛋" => Some(成长阶段::蛋), "幼" => Some(成长阶段::幼), "青" => Some(成长阶段::青),
        "熟" => Some(成长阶段::熟), "巅" => Some(成长阶段::巅),
        _ => None,
    }
}

fn 字符串转成长速度(s: &str) -> Option<成长速度> {
    match s {
        "迅速" => Some(成长速度::迅速), "快速" => Some(成长速度::快速),
        "徐缓" => Some(成长速度::徐缓), "迟滞" => Some(成长速度::迟滞),
        _ => None,
    }
}

pub fn 成长阶段转字符串(阶段: &成长阶段) -> &'static str {
    match 阶段 {
        成长阶段::蛋 => "蛋", 成长阶段::幼 => "幼", 成长阶段::青 => "青",
        成长阶段::熟 => "熟", 成长阶段::巅 => "巅",
    }
}

fn 损伤状态类型转字符串(类型: &损伤状态类型) -> &'static str {
    match 类型 {
        损伤状态类型::渗蚀 => "渗蚀",
        损伤状态类型::眠靡 => "眠靡",
        损伤状态类型::霜凝 => "霜凝",
        损伤状态类型::烬焰 => "烬焰",
        损伤状态类型::痹滞 => "痹滞",
    }
}

fn 字符串转损伤状态类型(s: &str) -> Option<损伤状态类型> {
    match s {
        "渗蚀" => Some(损伤状态类型::渗蚀),
        "眠靡" => Some(损伤状态类型::眠靡),
        "霜凝" => Some(损伤状态类型::霜凝),
        "烬焰" => Some(损伤状态类型::烬焰),
        "痹滞" => Some(损伤状态类型::痹滞),
        _ => None,
    }
}

/// 将损伤值表序列化为 TOML 字符串（使用带引号的键以支持中文）
pub fn 损伤值表转toml(表: &HashMap<损伤状态类型, u32>) -> String {
    if 表.is_empty() {
        return String::new();
    }
    let mut 行列表: Vec<String> = 表.iter()
        .map(|(类型, 值)| format!("\"{}\" = {}", 损伤状态类型转字符串(类型), 值))
        .collect();
    行列表.sort();
    行列表.join("\n")
}

// ── 辅助函数 ──────────────────────────────────────────────────────

/// 解析天赋值/练习度字符串（逗号分隔格式: 28,45,48,42,47,1）
fn 解析数值数组(字符串: &str) -> [u32; 6] {
    let mut arr = [0u32; 6];
    for (i, s) in 字符串.split(',').take(6).enumerate() {
        arr[i] = s.trim().parse().unwrap_or(0);
    }
    arr
}

/// 序列化天赋值/练习度为逗号分隔字符串
fn 序列化数值数组(arr: &[u32; 6]) -> String {
    format!("{},{},{},{},{},{}", arr[0], arr[1], arr[2], arr[3], arr[4], arr[5])
}

// ── 生灵实例数据库 ────────────────────────────────────────────────

/// 用户生灵实例的数据库操作（操作 data/用户.db）
pub struct 生灵实例数据库;

impl 生灵实例数据库 {
    /// 建表 DDL
    pub fn 建表语句() -> &'static str {
        "CREATE TABLE IF NOT EXISTS 生灵 (
            id          INTEGER PRIMARY KEY AUTOINCREMENT,
            用户id      INTEGER NOT NULL REFERENCES 用户(id),
            模板编号    INTEGER NOT NULL,
            昵称        TEXT,
            成长阶段    TEXT NOT NULL DEFAULT '蛋',
            成长度      INTEGER NOT NULL DEFAULT 0,
            经验值      INTEGER NOT NULL DEFAULT 0,
            孵化进度    INTEGER NOT NULL DEFAULT 0,
            损伤值      TEXT NOT NULL DEFAULT '',
            天赋值      TEXT NOT NULL DEFAULT '0,0,0,0,0,0',
            练习度      TEXT NOT NULL DEFAULT '0,0,0,0,0,0',
            喜好        INTEGER NOT NULL DEFAULT 0,
            常用技巧    TEXT NOT NULL DEFAULT 'ids = []'
        )"
    }

    /// 将数据库行解析为生灵实例
    fn 行转生灵实例(行: &Row) -> rusqlite::Result<生灵实例> {
        let id: i64 = 行.get("id")?;
        let 模板编号: u32 = 行.get("模板编号")?;
        let 昵称: Option<String> = 行.get("昵称")?;
        let 成长阶段字符串: String = 行.get("成长阶段")?;
        let 成长度: u32 = 行.get("成长度")?;
        let 经验值: i64 = 行.get("经验值")?;
        let 孵化进度: u32 = 行.get("孵化进度")?;
        let 损伤值字符串: String = 行.get("损伤值")?;
        let 天赋值字符串: String = 行.get("天赋值").unwrap_or_else(|_| "0,0,0,0,0,0".to_string());
        let 练习度字符串: String = 行.get("练习度").unwrap_or_else(|_| "0,0,0,0,0,0".to_string());
        let 喜好原始: i64 = 行.get("喜好").unwrap_or(0);
        let 常用技巧字符串: String = 行.get("常用技巧").unwrap_or_default();

        let 成长阶段 = 字符串转成长阶段(&成长阶段字符串)
            .ok_or_else(|| rusqlite::Error::InvalidColumnType(4, "成长阶段".to_string(), rusqlite::types::Type::Text))?;

        #[derive(serde::Deserialize)]
        struct 技巧id列表 {
            ids: Vec<u32>,
        }

        let 常用技巧: Vec<u32> = if 常用技巧字符串.is_empty() {
            vec![]
        } else {
            toml::from_str::<技巧id列表>(&常用技巧字符串)
                .map(|v| v.ids)
                .unwrap_or_default()
        };

        let 损伤值表: HashMap<损伤状态类型, u32> = if 损伤值字符串.is_empty() {
            HashMap::new()
        } else {
            // TOML 格式: key = value，键为损伤状态类型名称
            match toml::from_str::<HashMap<String, u32>>(&损伤值字符串) {
                Ok(字符串表) => {
                    字符串表.into_iter().filter_map(|(键, 值)| {
                        字符串转损伤状态类型(&键).map(|类型| (类型, 值))
                    }).collect()
                }
                Err(e) => {
                    log::warn!("解析损伤值表失败: {}", e);
                    HashMap::new()
                }
            }
        };

        let 天赋值: [u32; 6] = 解析数值数组(&天赋值字符串);
        let 练习度: [u32; 6] = 解析数值数组(&练习度字符串);

        let 喜好: u8 = (喜好原始.clamp(0, 23)) as u8;

        Ok(生灵实例 {
            实例id: id as u64,
            模板编号,
            昵称,
            成长阶段,
            成长度,
            经验值: 经验值 as u64,
            孵化进度,
            常用技巧,
            损伤值表,
            天赋值,
            练习度,
            喜好,
        })
    }

    pub fn 插入生灵(连接: &Connection, 用户id: u64, 模板编号: u32) -> 结果<生灵实例> {
        let mut rng = rand::thread_rng();
        let 天赋值: [u32; 6] = std::array::from_fn(|_| rng.gen_range(0..=50));
        let 练习度: [u32; 6] = [0u32; 6];
        let 喜好: u8 = rng.gen_range(0..=23);

        let 天赋值字符串 = 序列化数值数组(&天赋值);
        let 练习度字符串 = 序列化数值数组(&练习度);

        连接.execute(
            "INSERT INTO 生灵 (用户id, 模板编号, 成长阶段, 成长度, 经验值, 孵化进度, 损伤值, 天赋值, 练习度, 喜好) VALUES (?1, ?2, '蛋', 0, 0, 0, '', ?3, ?4, ?5)",
            params![用户id as i64, 模板编号, 天赋值字符串, 练习度字符串, 喜好 as i64],
        ).map_err(|e| 错误类型::数据库错误(e.to_string()))?;

        let id = 连接.last_insert_rowid();
        Ok(生灵实例 {
            实例id: id as u64,
            模板编号,
            昵称: None,
            成长阶段: 成长阶段::蛋,
            成长度: 0,
            经验值: 0,
            孵化进度: 0,
            常用技巧: vec![],
            损伤值表: HashMap::new(),
            天赋值,
            练习度,
            喜好,
        })
    }

    pub fn 查询用户生灵列表(连接: &Connection, 用户id: u64) -> 结果<Vec<生灵实例>> {
        let mut 语句 = 连接.prepare(
            "SELECT id, 用户id, 模板编号, 昵称, 成长阶段, 成长度, 经验值, 孵化进度, 损伤值, 天赋值, 练习度, 喜好, 常用技巧 FROM 生灵 WHERE 用户id = ?1"
        ).map_err(|e| 错误类型::数据库错误(e.to_string()))?;

        let 行迭代器 = 语句.query_map(params![用户id as i64], |行| {
            Self::行转生灵实例(行)
        }).map_err(|e| 错误类型::数据库错误(e.to_string()))?;

        let mut 列表 = Vec::new();
        for 行结果 in 行迭代器 {
            列表.push(行结果.map_err(|e| 错误类型::数据库错误(e.to_string()))?);
        }
        Ok(列表)
    }

    /// 查询用户持有的所有蛋的实例id列表（用于孵化进度推进）
    pub fn 查询用户蛋列表(连接: &Connection, 用户id: u64) -> 结果<Vec<u64>> {
        let mut 语句 = 连接.prepare(
            "SELECT id FROM 生灵 WHERE 用户id = ?1 AND 成长阶段 = '蛋'"
        ).map_err(|e| 错误类型::数据库错误(e.to_string()))?;

        let 行迭代器 = 语句.query_map(params![用户id as i64], |行| {
            let id: i64 = 行.get(0)?;
            Ok(id as u64)
        }).map_err(|e| 错误类型::数据库错误(e.to_string()))?;

        let mut 列表 = Vec::new();
        for 行结果 in 行迭代器 {
            列表.push(行结果.map_err(|e| 错误类型::数据库错误(e.to_string()))?);
        }
        Ok(列表)
    }

    pub fn 查询生灵详情(连接: &Connection, 实例id: u64, 用户id: u64) -> 结果<Option<生灵实例>> {
        let mut 语句 = 连接.prepare(
            "SELECT id, 用户id, 模板编号, 昵称, 成长阶段, 成长度, 经验值, 孵化进度, 损伤值, 天赋值, 练习度, 喜好, 常用技巧 FROM 生灵 WHERE id = ?1 AND 用户id = ?2"
        ).map_err(|e| 错误类型::数据库错误(e.to_string()))?;

        let mut 行迭代器 = 语句.query_map(params![实例id as i64, 用户id as i64], |行| {
            Self::行转生灵实例(行)
        }).map_err(|e| 错误类型::数据库错误(e.to_string()))?;

        match 行迭代器.next() {
            Some(Ok(实例)) => Ok(Some(实例)),
            Some(Err(e)) => Err(错误类型::数据库错误(e.to_string())),
            None => Ok(None),
        }
    }

    /// ★ `t304`（`N8` · `T-27`）：**按资源 id 取所有者**（`None` = 该 id **不存在**）。
    ///
    /// **为什么需要它**：`查询生灵详情` 是**用户作用域**查询
    /// （`WHERE id = ?1 AND 用户id = ?2`）⇒ 返回 `None` 时**无法区分**「该 id 不存在」与
    /// 「存在但属于他人」；本查询**不带用户作用域**⇒ 与资源归属收口点
    /// （`crate::server::creature_core::{校验归属, 判定归属}`）配合即可**三态可区分**（`P-24` ③）。
    /// ★ 本查询**只读所有者列**，**不改**既有 5 条用户作用域查询的任何语义。
    pub fn 查询生灵所有者(连接: &Connection, 实例id: u64) -> 结果<Option<u64>> {
        let mut 语句 = 连接
            .prepare("SELECT 用户id FROM 生灵 WHERE id = ?1")
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;

        let mut 行迭代器 = 语句
            .query_map(params![实例id as i64], |行| 行.get::<_, i64>(0))
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;

        match 行迭代器.next() {
            Some(Ok(所有者)) => Ok(Some(所有者 as u64)),
            Some(Err(e)) => Err(错误类型::数据库错误(e.to_string())),
            None => Ok(None),
        }
    }

    pub fn 更新生灵成长(连接: &Connection, 实例id: u64, 成长阶段: &成长阶段, 成长度: u32) -> 结果<()> {
        连接.execute(
            "UPDATE 生灵 SET 成长阶段 = ?1, 成长度 = ?2 WHERE id = ?3",
            params![成长阶段转字符串(成长阶段), 成长度, 实例id as i64],
        ).map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        Ok(())
    }

    /// 更新生灵经验值，同时根据成长速度查表更新成长度，并检查阶段晋升
    /// 蛋阶段生灵不参与经验值系统，调用时直接返回当前状态不做任何修改
    pub fn 更新生灵经验值(
        连接: &Connection,
        实例id: u64,
        新经验值: u64,
        速度: &成长速度,
        当前阶段: &成长阶段,
        当前成长度: u32,
        晋升阈值: u32,
    ) -> 结果<(成长阶段, u32)> {
        // 蛋阶段不参与经验值系统
        if *当前阶段 == 成长阶段::蛋 {
            return Ok((成长阶段::蛋, 当前成长度));
        }
        use crate::common::types::经验值转成长度;
        let 新成长度 = 经验值转成长度(新经验值, 速度);
        let (新阶段, 最终成长度) = 计算成长晋升(当前阶段, 新成长度, 晋升阈值)?;
        连接.execute(
            "UPDATE 生灵 SET 经验值 = ?1, 成长度 = ?2, 成长阶段 = ?3 WHERE id = ?4",
            params![新经验值 as i64, 最终成长度, 成长阶段转字符串(&新阶段), 实例id as i64],
        ).map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        Ok((新阶段, 最终成长度))
    }

    /// 迁移已有数据库，为生灵表添加天赋值、练习度、喜好三列（若不存在）
    pub fn 迁移生灵表(连接: &Connection) -> 结果<()> {
        let mut 语句 = 连接.prepare("PRAGMA table_info(生灵)")
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        let 列名列表: Vec<String> = 语句.query_map([], |行| {
            行.get::<_, String>(1)
        }).map_err(|e| 错误类型::数据库错误(e.to_string()))?
        .filter_map(|r| r.ok())
        .collect();

        if !列名列表.iter().any(|c| c == "损伤值") {
            连接.execute("ALTER TABLE 生灵 ADD COLUMN 损伤值 TEXT NOT NULL DEFAULT ''", [])
                .map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        }
        if !列名列表.iter().any(|c| c == "经验值") {
            连接.execute("ALTER TABLE 生灵 ADD COLUMN 经验值 INTEGER NOT NULL DEFAULT 0", [])
                .map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        }
        if !列名列表.iter().any(|c| c == "孵化进度") {
            连接.execute("ALTER TABLE 生灵 ADD COLUMN 孵化进度 INTEGER NOT NULL DEFAULT 0", [])
                .map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        }
        if !列名列表.iter().any(|c| c == "天赋值") {
            连接.execute("ALTER TABLE 生灵 ADD COLUMN 天赋值 TEXT NOT NULL DEFAULT '0,0,0,0,0,0'", [])
                .map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        }
        if !列名列表.iter().any(|c| c == "练习度") {
            连接.execute("ALTER TABLE 生灵 ADD COLUMN 练习度 TEXT NOT NULL DEFAULT '0,0,0,0,0,0'", [])
                .map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        }
        if !列名列表.iter().any(|c| c == "喜好") {
            连接.execute("ALTER TABLE 生灵 ADD COLUMN 喜好 INTEGER NOT NULL DEFAULT 0", [])
                .map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        }
        if !列名列表.iter().any(|c| c == "常用技巧") {
            连接.execute("ALTER TABLE 生灵 ADD COLUMN 常用技巧 TEXT NOT NULL DEFAULT 'ids = []'", [])
                .map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        }
        Ok(())
    }
}

// ── 成长晋升逻辑 ──────────────────────────────────────────────────

/// 蛋阶段晋升阈值（暂未定义，孵化条件待设计）
/// TODO: 蛋→幼的孵化条件尚未确定，当前蛋阶段无法晋升
pub const 蛋阶段晋升阈值: u32 = u32::MAX;

/// 成长度范围上限（0~90）
pub const 成长度上限: u32 = 90;

/// 根据目标成长度计算晋升后的阶段和成长度
/// - 幼→青、青→熟：晋升条件为新成长度 >= 模板的成长度字段值（即进化所需等级）
/// - 熟→巅：战斗中特殊条件，此函数不处理
/// - 巅：最终形态
/// - 蛋阶段：孵化条件待定，此函数不处理（调用方应在蛋阶段提前返回）
pub fn 计算成长晋升(
    当前阶段: &成长阶段,
    新成长度: u32,
    晋升阈值: u32,
) -> 结果<(成长阶段, u32)> {
    let 新成长度 = 新成长度.min(成长度上限);
    match 当前阶段 {
        成长阶段::蛋 => {
            Ok((成长阶段::蛋, 新成长度))
        }
        成长阶段::幼 => {
            if 晋升阈值 > 0 && 新成长度 >= 晋升阈值 {
                Ok((成长阶段::青, 新成长度.saturating_sub(晋升阈值).min(成长度上限)))
            } else {
                Ok((成长阶段::幼, 新成长度))
            }
        }
        成长阶段::青 => {
            if 晋升阈值 > 0 && 新成长度 >= 晋升阈值 {
                Ok((成长阶段::熟, 新成长度.saturating_sub(晋升阈值).min(成长度上限)))
            } else {
                Ok((成长阶段::青, 新成长度))
            }
        }
        成长阶段::熟 => {
            Ok((成长阶段::熟, 新成长度))
        }
        成长阶段::巅 => {
            Ok((成长阶段::巅, 新成长度))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// 创建内存测试数据库（含用户表和生灵表）
    fn 测试数据库() -> Connection {
        let 连接 = Connection::open_in_memory().unwrap();
        连接.execute_batch("
            CREATE TABLE IF NOT EXISTS 用户 (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                邮箱 TEXT NOT NULL UNIQUE,
                昵称 TEXT NOT NULL DEFAULT '',
                密码哈希 TEXT NOT NULL,
                创建时间 INTEGER NOT NULL
            );
        ").unwrap();
        连接.execute_batch(生灵实例数据库::建表语句()).unwrap();
        连接
    }

    /// 插入测试用户，返回用户 id
    fn 插入测试用户(连接: &Connection, 邮箱: &str) -> u64 {
        连接.execute(
            "INSERT INTO 用户 (邮箱, 昵称, 密码哈希, 创建时间) VALUES (?1, '', 'hash', 0)",
            params![邮箱],
        ).unwrap();
        连接.last_insert_rowid() as u64
    }

    // Feature: creature-system, Property 5: 生灵实例 CRUD round-trip
    // 验证需求：4.2、4.3
    proptest! {
        #[test]
        fn prop_生灵实例_round_trip(模板编号 in 1u32..=100u32) {
            let 连接 = 测试数据库();
            let 用户id = 插入测试用户(&连接, &format!("user_{}@test.com", 模板编号));
            let 实例 = 生灵实例数据库::插入生灵(&连接, 用户id, 模板编号).unwrap();
            let 列表 = 生灵实例数据库::查询用户生灵列表(&连接, 用户id).unwrap();
            prop_assert!(列表.iter().any(|i| i.实例id == 实例.实例id));
            prop_assert!(列表.iter().any(|i| i.模板编号 == 模板编号));
        }
    }

    // Feature: creature-system, Property 6: 生灵用户隔离
    // 验证需求：4.4、4.7、5.3
    proptest! {
        #[test]
        fn prop_生灵用户隔离(模板编号 in 1u32..=100u32, 用户a_后缀 in 1u32..=1000u32, 用户b_后缀 in 1001u32..=2000u32) {
            let 连接 = 测试数据库();
            let 用户a_id = 插入测试用户(&连接, &format!("user_a_{}@test.com", 用户a_后缀));
            let 用户b_id = 插入测试用户(&连接, &format!("user_b_{}@test.com", 用户b_后缀));
            let 实例 = 生灵实例数据库::插入生灵(&连接, 用户a_id, 模板编号).unwrap();

            // 用户 B 的列表应为空
            let b列表 = 生灵实例数据库::查询用户生灵列表(&连接, 用户b_id).unwrap();
            prop_assert!(b列表.is_empty(), "用户 B 的列表应为空");

            // 用户 B 查询用户 A 的生灵详情应返回 None
            let 详情 = 生灵实例数据库::查询生灵详情(&连接, 实例.实例id, 用户b_id).unwrap();
            prop_assert!(详情.is_none(), "用户 B 不应能查询用户 A 的生灵");
        }
    }

    // Feature: creature-system, Property 7: 成长晋升状态转换
    // 验证需求：5.4、5.5
    // 晋升阈值=50（测试用固定值，模拟模板的成长度字段）
    const 测试晋升阈值: u32 = 50;

    proptest! {
        #[test]
        fn prop_成长晋升(新成长度 in 0u32..=90u32) {
            // 幼阶段：成长度≥测试晋升阈值晋升为青
            let (新阶段, 结果成长度) = 计算成长晋升(&成长阶段::幼, 新成长度, 测试晋升阈值).unwrap();
            if 新成长度 >= 测试晋升阈值 {
                prop_assert_eq!(新阶段, 成长阶段::青);
                prop_assert_eq!(结果成长度, (新成长度 - 测试晋升阈值).min(成长度上限));
            } else {
                prop_assert_eq!(新阶段, 成长阶段::幼);
                prop_assert_eq!(结果成长度, 新成长度);
            }

            // 青阶段：成长度≥测试晋升阈值晋升为熟
            let (新阶段, 结果成长度) = 计算成长晋升(&成长阶段::青, 新成长度, 测试晋升阈值).unwrap();
            if 新成长度 >= 测试晋升阈值 {
                prop_assert_eq!(新阶段, 成长阶段::熟);
                prop_assert_eq!(结果成长度, (新成长度 - 测试晋升阈值).min(成长度上限));
            } else {
                prop_assert_eq!(新阶段, 成长阶段::青);
                prop_assert_eq!(结果成长度, 新成长度);
            }

            // 熟阶段：日常成长度只累积，不晋升至巅
            let (新阶段, 结果成长度) = 计算成长晋升(&成长阶段::熟, 新成长度, 测试晋升阈值).unwrap();
            prop_assert_eq!(新阶段, 成长阶段::熟);
            prop_assert_eq!(结果成长度, 新成长度.min(成长度上限));

            // 巅阶段：成长度继续累积，阶段不变
            let (新阶段, 结果成长度) = 计算成长晋升(&成长阶段::巅, 新成长度, 测试晋升阈值).unwrap();
            prop_assert_eq!(新阶段, 成长阶段::巅);
            prop_assert_eq!(结果成长度, 新成长度.min(成长度上限));

            // 蛋阶段：孵化条件待定，成长度不变，阶段不变
            let (新阶段, 结果成长度) = 计算成长晋升(&成长阶段::蛋, 新成长度, 测试晋升阈值).unwrap();
            prop_assert_eq!(新阶段, 成长阶段::蛋);
            prop_assert_eq!(结果成长度, 新成长度.min(成长度上限));
        }
    }

    // 单元测试：熟阶段日常成长不晋升至巅
    #[test]
    fn test_熟阶段不晋升至巅() {
        let (阶段, 成长度) = 计算成长晋升(&成长阶段::熟, 90, 测试晋升阈值).unwrap();
        assert_eq!(阶段, 成长阶段::熟);
        assert_eq!(成长度, 90);
    }

    // 单元测试：蛋阶段孵化条件待定，不晋升
    #[test]
    fn test_蛋阶段暂不孵化() {
        let (阶段, 成长度) = 计算成长晋升(&成长阶段::蛋, 90, 测试晋升阈值).unwrap();
        assert_eq!(阶段, 成长阶段::蛋);
        assert_eq!(成长度, 90);
    }

    // ── 作用模板缓存测试辅助 ──────────────────────────────────────

    /// 创建含作用模板表（v2格式）的内存数据库
    fn 作用模板测试数据库() -> Connection {
        let 连接 = Connection::open_in_memory().unwrap();
        连接.execute_batch("
            CREATE TABLE IF NOT EXISTS 作用模板 (
                效果类型    TEXT PRIMARY KEY,
                编号        INTEGER NOT NULL UNIQUE,
                时点        TEXT NOT NULL,
                优先级      INTEGER NOT NULL DEFAULT 0,
                参数定义    TEXT NOT NULL DEFAULT '',
                说明        TEXT NOT NULL DEFAULT ''
            );
        ").unwrap();
        连接
    }

    /// 插入一条作用模板行（v2格式）
    fn 插入作用模板行(连接: &Connection, 效果类型: &str, 编号: u32, 时点: &str, 参数定义: &str, 说明: &str) {
        连接.execute(
            "INSERT OR REPLACE INTO 作用模板 (效果类型, 编号, 时点, 参数定义, 说明) VALUES (?1, ?2, ?3, ?4, ?5)",
            rusqlite::params![效果类型, 编号, 时点, 参数定义, 说明],
        ).unwrap();
    }

    // Feature: effect-template-table, 属性 2：作用模板缓存加载的幂等性
    // **Validates: Requirements 3.1、3.2**
    proptest! {
        #[test]
        fn prop_作用模板缓存加载幂等性(
            效果类型1 in "[a-z]{2,6}",
            效果类型2 in "[A-Z]{2,6}",
        ) {
            let 连接 = 作用模板测试数据库();
            插入作用模板行(&连接, &效果类型1, 1, "效果结算时", "", "测试效果1");
            插入作用模板行(&连接, &效果类型2, 2, "伤害计算前", "[[参数]]\n名称 = \"比例\"\n类型 = \"浮点\"\n默认值 = 0.5", "测试效果2");

            // 多次加载，结果应一致
            let 缓存1 = 加载作用模板缓存(&连接);
            let 缓存2 = 加载作用模板缓存(&连接);

            // 键集合相同
            let mut 键1: Vec<&String> = 缓存1.keys().collect();
            let mut 键2: Vec<&String> = 缓存2.keys().collect();
            键1.sort();
            键2.sort();
            prop_assert_eq!(&键1, &键2, "两次加载的键集合应相同");

            // 每个键对应的参数定义数量相同
            for 键 in &键1 {
                let 长度1 = 缓存1[*键].参数定义.len();
                let 长度2 = 缓存2[*键].参数定义.len();
                prop_assert_eq!(长度1, 长度2, "键 {:?} 对应的参数定义数量应相同", 键);
            }
        }
    }

    // Feature: effect-template-table, 属性 4：含参数模板的正确加载
    // **Validates: Requirements 3.4**
    proptest! {
        #[test]
        fn prop_含参数模板正确加载(
            效果类型 in "[a-z]{2,6}",
            参数名 in "[a-z]{2,4}",
        ) {
            let 连接 = 作用模板测试数据库();
            let 参数定义 = format!(
                "[[参数]]\n名称 = \"{}\"\n类型 = \"浮点\"\n默认值 = 0.5\n说明 = \"测试\"", 
                参数名
            );
            插入作用模板行(&连接, &效果类型, 1, "伤害计算前", &参数定义, "含参数效果");

            let 缓存 = 加载作用模板缓存(&连接);
            prop_assert!(缓存.contains_key(&效果类型), "应加载效果模板");
            let 模板 = &缓存[&效果类型];
            prop_assert_eq!(模板.参数定义.len(), 1);
            prop_assert_eq!(&模板.参数定义[0].名称, &参数名);
            prop_assert_eq!(模板.参数定义[0].类型.as_str(), "浮点");
        }
    }

    // Feature: effect-template-table, 属性 3：查询效果模板定义的只读性
    // **Validates: Requirements 4.3**
    proptest! {
        #[test]
        fn prop_查询效果模板定义只读性(
            效果类型1 in "[a-z]{2,6}",
            _效果类型2 in "[A-Z]{2,6}",
        ) {
            use crate::common::types::{效果模板定义, 效果参数定义};
            use toml;

            // 直接构造 生灵数据缓存 实例，无需完整数据库
            let mut 缓存map: HashMap<String, 效果模板定义> = HashMap::new();
            缓存map.insert(效果类型1.clone(), 效果模板定义 {
                效果类型: 效果类型1.clone(),
                编号: 1,
                时点: "伤害计算前".to_string(),
                优先级: 0,
                参数定义: vec![效果参数定义 {
                    名称: "等级".to_string(),
                    类型: "整数".to_string(),
                    默认值: Some(toml::Value::Integer(1)),
                    说明: "测试".to_string(),
                }],
                说明: "测试模板1".to_string(),
            });

            let 数据缓存 = 生灵数据缓存 {
                模板表: HashMap::new(),
                技巧表: HashMap::new(),
                作用模板缓存: 缓存map,
            };

            // 记录调用前键集合
            let mut 调用前键集合: Vec<String> = 数据缓存.作用模板缓存.keys().cloned().collect();
            调用前键集合.sort();

            // 调用查询方法
            let _ = 数据缓存.查询效果模板定义(&效果类型1);
            let _ = 数据缓存.查询效果模板定义("不存在的效果");

            // 验证调用后键集合不变
            let mut 调用后键集合: Vec<String> = 数据缓存.作用模板缓存.keys().cloned().collect();
            调用后键集合.sort();

            prop_assert_eq!(&调用前键集合, &调用后键集合, "查询前后键集合应保持不变");
        }
    }

    // 测试：旧 schema（含已学技巧列）+ 迁移后的读取
    #[test]
    fn test_旧schema含已学技巧列_迁移后读取天赋值练习度() {
        let 连接 = Connection::open_in_memory().unwrap();
        // 模拟旧 schema：含已学技巧列，无常用技巧列
        连接.execute_batch("
            CREATE TABLE IF NOT EXISTS 生灵 (
                id          INTEGER PRIMARY KEY AUTOINCREMENT,
                用户id      INTEGER NOT NULL,
                模板编号    INTEGER NOT NULL,
                昵称        TEXT,
                成长阶段    TEXT NOT NULL DEFAULT '蛋',
                成长度      INTEGER NOT NULL DEFAULT 0,
                经验值      INTEGER NOT NULL DEFAULT 0,
                孵化进度    INTEGER NOT NULL DEFAULT 0,
                已学技巧    TEXT NOT NULL DEFAULT 'ids = []',
                损伤值      TEXT NOT NULL DEFAULT '',
                天赋值      TEXT NOT NULL DEFAULT '值 = [0,0,0,0,0,0]',
                练习度      TEXT NOT NULL DEFAULT '值 = [0,0,0,0,0,0]',
                喜好        INTEGER NOT NULL DEFAULT 0
            );
        ").unwrap();

        // 模拟迁移：添加常用技巧列
        连接.execute("ALTER TABLE 生灵 ADD COLUMN 常用技巧 TEXT NOT NULL DEFAULT 'ids = []'", []).unwrap();

        // 用 CSV 格式插入（含已学技巧列，模拟旧 schema）
        连接.execute(
            "INSERT INTO 生灵 (用户id, 模板编号, 成长阶段, 成长度, 经验值, 孵化进度, 已学技巧, 损伤值, 天赋值, 练习度, 喜好) VALUES (?1, ?2, '蛋', 0, 0, 0, 'ids = []', '', ?3, ?4, ?5)",
            rusqlite::params![1i64, 1u32, "25,0,30,0,0,0", "0,0,0,0,0,0", 0i64],
        ).unwrap();

        // 再用 行转生灵实例 读取
        let mut 语句3 = 连接.prepare(
            "SELECT id, 用户id, 模板编号, 昵称, 成长阶段, 成长度, 经验值, 孵化进度, 损伤值, 天赋值, 练习度, 喜好, 常用技巧 FROM 生灵 WHERE 用户id = ?1"
        ).unwrap();
        let 结果: Vec<生灵实例> = 语句3.query_map(rusqlite::params![1i64], |行| {
            生灵实例数据库::行转生灵实例(行)
        }).unwrap()
        .filter_map(|r| r.ok())
        .collect();

        assert_eq!(结果.len(), 1, "应读到 1 只生灵");
        let 实例 = &结果[0];
        assert_eq!(实例.天赋值, [25, 0, 30, 0, 0, 0], "天赋值应正确解析");
        assert_eq!(实例.练习度, [0, 0, 0, 0, 0, 0], "练习度应正确解析");
        assert!(实例.常用技巧.is_empty(), "常用技巧应为空");
    }
}
