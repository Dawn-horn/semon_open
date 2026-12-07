//! WRSK 数据面资产 —— `docs/design/Bevy移植落地计划.md` §2.1 的 **S0.2 ＋ S0.5 ＋ S0.6** 落地（`t198`）。
//!
//! ## 这个模块是什么
//! `wrsk/js/data.js` 的 **17 项顶层声明** ＋ `wrsk/js/space.js` 的 **零件** 与 **车削剖面**，
//! 由生成器 `tools/wrsk-export/gen_world_assets.js` **实读源文件**产出成 Rust 数据
//! （`data_generated.rs` / `station_generated.rs`，**不得手改**；`--check` 可逐字节复跑比对）。
//!
//! ## 自包含（本模块的硬约束）
//! 只依赖 `std`；**不引用**本仓任何内部模块（`world` / `common` / `server`），
//! 也不引入新依赖（无 `ron` / `image` / `once_cell` —— 惰性索引用的是 `std::sync::OnceLock`）。
//! ⇒ S1 建「独立 crate 骨架」时，本目录**整体移动**即可。
//!
//! ## ★ 已知临时性（本单登记，`t198`）
//! 计划 §2.2 的 **S1** 要建独立 crate；本模块**暂落在 Semon 主 crate 内**（`src/world_assets/`），
//! 因为建 crate 要动 `Cargo.toml`（本仓单 crate、无 `[workspace]`），属架构变更且不在本单 inScope。
//! 出口：**S1 时整体迁入独立 crate**，届时只需移动目录（本模块零内部耦合）。
//!
//! ## ★ 三个计数口径（`P-19`：计数必连口径，三者不可混用）
//! * **`data.js`**：`depth==0` 顶层声明 = **19 个** = **17 项**数据 ＋ **2 张派生索引**
//!   （`BLOCK_BY_ID` / `RECIPE_BY_ID` —— 源里是 `{}` ＋ 一个 `for` 循环，**不得手抄第二份**，`P-15`）。
//!   ⚠️ 计划 §2.1 说的「17 张表」与 `t195` 实测的「17 个顶层声明」**同数不同集**：
//!   计划 = 15 张常量表 ＋ 2 张派生索引；`t195` = 19 − 2 派生 = 15 张常量表 ＋ `SYSTEM_PLANETS` ＋ `STATION_POS`。
//!   本模块把 **19 个全部**落地（17 项数据 ＋ 2 张由表生成的索引）。
//! * **空间站零件**：三个口径 —— 源文本 `g: '` 出现次数 **81**（计划所称「81 零件」）／
//!   `buildStation` 运行时零件 **77**（字面 61 ＋ 停机坪循环 12 ＋ 引导灯循环 4）／
//!   全文件运行时零件 **93**（＝ `WRSK零件.len()`，含 `buildVisitorShip` 16 件）。
//!   ⇒ 计划/t195 的算式「65 ＋ 16 = 81」是**口径混算**（`65` 已是文本出现次数，内部含 4 处循环体写法）；
//!   正确展开数是 **77**。本模块**把三者都断言**（见 `测试` 模块），不隐藏其中任一。
//! * **车削剖面**：**5** 条（纯数值 `x,y x,y …`；注释自称「SVG 剖面」但**格式不是 SVG 语法** ⇒ 不引 SVG 库）。

// ---------------------------------------------------------------- `S0` 数据面分组（按冻结契约逐组落地）

/// **`S0` 数据面第一组 `UNIT`**（单位与量纲基准，`2` 行）——
/// `docs/design/S0-数据面冻结契约.md` 的第一组逐条落地（`t1`）。
///
/// ★ 只做第一组：契约整体的 `8` 组 `33` 行中，另 `7` 组 **不在本单**。
pub mod unit;

pub mod data_generated;
pub mod station_generated;

pub use data_generated::*;
pub use station_generated::*;

// ★ **不用 `pub use unit::*`**：`unit` 内的 `格`／`组名` 是**通用名**，通配重导出会与其它
// 分组的同名常量在 `world_assets` 根命名空间里**互撞**（`P-15`：一名一义 / `P-22` 家族）。
// ⇒ 只**显式**重导出第一组的基线项；其余经 `world_assets::unit::…` 具名可达。
pub use unit::格;

use std::collections::BTreeMap;
use std::sync::OnceLock;

// ---------------------------------------------------------------- 派生索引（P-15：只生成一份）

/// **唯一**索引构造实现：`BLOCK_BY_ID` / `RECIPE_BY_ID` 都经它生成。
///
/// 为什么单独抽出来：① 两张索引共用一条实现（避免两份口径）；② 判别力对照可以直接**换输入**检验它
/// （同键重复 ⇒ 索引变短），而不是只能对着生产数据喊"看起来对"（`AGENTS.md §3` 恒真断言禁令）。
pub fn 建索引<K: Ord, V>(对: impl Iterator<Item = (K, V)>) -> BTreeMap<K, V> {
    对.collect()
}

static 方块索引缓存: OnceLock<BTreeMap<u32, &'static 方块>> = OnceLock::new();
static 配方索引缓存: OnceLock<BTreeMap<&'static str, &'static 配方>> = OnceLock::new();

/// 源 `data.js` 的 `const BLOCK_BY_ID = {}` 等价物：**编号 → 方块**（由 `BLOCKS` 生成）。
pub fn 方块按编号() -> &'static BTreeMap<u32, &'static 方块> {
    方块索引缓存.get_or_init(|| 建索引(BLOCKS.iter().map(|条目| (条目.id, 条目))))
}

/// 源 `data.js` 的 `const RECIPE_BY_ID = {}` 等价物：**id → 配方**（由 `RECIPES` 生成）。
pub fn 配方按id() -> &'static BTreeMap<&'static str, &'static 配方> {
    配方索引缓存.get_or_init(|| 建索引(RECIPES.iter().map(|条目| (条目.id, 条目))))
}

// ---------------------------------------------------------------- 可变运行态（不得当常量表搬）

/// 源 `data.js` 的 `let SYSTEM_PLANETS = DEFAULT_PLANETS.map(p => ({...p, pos: [...p.pos]}))`。
///
/// ⇒ **可变运行态**（被 `setGalaxy()` / `resetGalaxy()` 覆写），因此**不落成常量表**：
/// 这里只给「初始布局」的**一份拷贝**，存档层负责后续替换。
pub fn 初始系统行星() -> Vec<星球> {
    DEFAULT_PLANETS
        .iter()
        .map(|条目| 星球 {
            id: 条目.id,
            生态: 条目.生态,
            名: 条目.名,
            位置: 条目.位置,
            半径: 条目.半径,
        })
        .collect()
}

/// 源 `data.js` 的 `let STATION_POS = [...DEFAULT_STATION]` —— 同样是**可变运行态**（三种行星都不是语义常量）。
pub fn 初始空间站位置() -> [f64; 3] {
    let 片 = DEFAULT_STATION;
    [片[0], 片[1], 片[2]]
}

/// `buildStation` 产出**该空间站**的零件（口径 B：**77** 件 = 字面 61 ＋ 停机坪循环 12 ＋ 引导灯循环 4）。
///
/// 全文件零件表 `WRSK零件`（口径 C：93 件）另含 `buildVisitorShip` 的 16 件 —— 两者**不是**同一个集合。
pub fn 空间站零件() -> impl Iterator<Item = &'static 零件> {
    WRSK零件.iter().filter(|条目| 条目.构建器 == "buildStation")
}

// ---------------------------------------------------------------- 顶层声明清单（17 项）

/// `data.js` 的 **17 项**顶层声明及其**落盘条目数**（口径：条目数）。
///
/// 这是本模块对「17 项到底是哪 17 项」的**唯一登记源**：采集脚本、测试、文档都引用它，
/// 不在别处再写第二份名字清单（`P-15`）。
pub fn 顶层声明清单() -> Vec<(&'static str, usize)> {
    vec![
        ("BLOCKS", BLOCKS.len()),
        ("ITEMS", ITEMS.len()),
        ("RECIPES", RECIPES.len()),
        ("FUEL_VALUE", FUEL_VALUE.len()),
        ("TECH", TECH.len()),
        ("BIOMES", BIOMES.len()),
        ("CREATURE_TYPES", CREATURE_TYPES.len()),
        ("TRADE_GOODS", TRADE_GOODS.len()),
        ("STATION_BLUEPRINTS", STATION_BLUEPRINTS.len()),
        ("QUESTS", QUESTS.len()),
        ("DEFAULT_PLANETS", DEFAULT_PLANETS.len()),
        ("DEFAULT_STATION", DEFAULT_STATION.len()),
        ("SYSTEM_PLANETS", 初始系统行星().len()),
        ("STATION_POS", 初始空间站位置().len()),
        ("HOME_GALAXY_SEED", 1),
        ("GALAXY_PREFIX", GALAXY_PREFIX.len()),
        ("GALAXY_SUFFIX", GALAXY_SUFFIX.len()),
    ]
}

/// 源 `data.js` 的 `const HOME_GALAXY_SEED`（`data_generated.rs` 里落成 `本星系种子`）。
pub const 顶层声明数: usize = 17;

// ---------------------------------------------------------------- 可运行的核对器

#[cfg(test)]
mod 测试 {
    use super::*;

    /// **预注册期望值**（出处 = `docs/design/S0-资产数据盘点基线.md`（`t195`）的实测读数，等级 = **可复现**）。
    /// 本表是判定面的定义：**规模不得事后收缩**（`P-23`）。
    const 期望条目数: &[(&str, usize)] = &[
        ("BLOCKS", 51),
        ("ITEMS", 42),
        ("RECIPES", 34),
        ("FUEL_VALUE", 3),
        ("TECH", 13),
        ("BIOMES", 16),
        ("CREATURE_TYPES", 4),
        ("TRADE_GOODS", 23),
        ("STATION_BLUEPRINTS", 4),
        ("QUESTS", 21),
        ("DEFAULT_PLANETS", 5),
        ("DEFAULT_STATION", 3),
        ("GALAXY_PREFIX", 20),
        ("GALAXY_SUFFIX", 12),
    ];

    /// 生成器**实读** `wrsk/js/space.js` 得到的口径 A（`g: '` 出现次数）—— 即计划所称的「81 零件」。
    /// 它是**信息项**：Rust 侧无法自行复算文本出现次数，故以常量登记并在本测试里断言（改动即红）。
    const 零件文本出现次数_口径A: usize = 81;
    /// 口径 B：`buildStation` 运行时零件数（61 ＋ 12 ＋ 4）。
    const 站内展开_口径B: usize = 77;
    /// 口径 C：全文件运行时零件数（＝ `WRSK零件.len()`）。
    const 全文件展开_口径C: usize = 93;

    #[test]
    fn 顶层声明_恰好_17_项且名字齐全() {
        let 清单 = 顶层声明清单();
        assert_eq!(清单.len(), 顶层声明数, "17 项顶层声明（19 个 depth==0 声明 − 2 张派生索引）");
        let 名集: Vec<&str> = 清单.iter().map(|(名, _)| *名).collect();
        for 期望 in [
            "BLOCKS",
            "ITEMS",
            "RECIPES",
            "FUEL_VALUE",
            "TECH",
            "BIOMES",
            "CREATURE_TYPES",
            "TRADE_GOODS",
            "STATION_BLUEPRINTS",
            "QUESTS",
            "DEFAULT_PLANETS",
            "DEFAULT_STATION",
            "SYSTEM_PLANETS",
            "STATION_POS",
            "HOME_GALAXY_SEED",
            "GALAXY_PREFIX",
            "GALAXY_SUFFIX",
        ] {
            assert!(名集.contains(&期望), "顶层声明清单缺：{期望}");
        }
    }

    #[test]
    fn 逐表条目数_与_t195_读数逐表一致() {
        let 清单 = 顶层声明清单();
        let mut 已判 = 0usize;
        for (名, 期望) in 期望条目数 {
            let 实测 = 清单
                .iter()
                .find(|(候选, _)| 候选 == 名)
                .map(|(_, 条数)| *条数)
                .unwrap_or_else(|| panic!("顶层声明清单缺 {名} ⇒ 判定面被缩小（P-23）"));
            assert_eq!(实测, *期望, "{名} 条目数（口径：条目数／不同值）");
            已判 += 1;
        }
        assert_eq!(已判, 期望条目数.len(), "判定面规模必须等于预注册条数（P-23）");
        assert_eq!(清单.len(), 顶层声明数);
    }

    #[test]
    fn 派生索引_覆盖全部表条目() {
        let 索引 = 方块按编号();
        assert_eq!(
            索引.len(),
            BLOCKS.len(),
            "索引条数必须等于表条目数：小于它 = 存在同编号重复条目（这正是本判据可失败之处）"
        );
        for 条目 in BLOCKS {
            assert_eq!(索引.get(&条目.id).map(|命中| 命中.键), Some(条目.键), "编号 {} 未指向 {}", 条目.id, 条目.键);
        }
        let 配 = 配方按id();
        assert_eq!(配.len(), RECIPES.len());
        for 条目 in RECIPES {
            assert_eq!(配.get(条目.id).map(|命中| 命中.工位), Some(条目.工位));
        }
    }

    #[test]
    fn 派生索引_手工枚举的两端与空洞() {
        let 索引 = 方块按编号();
        // 源里 id 域 = 0..=24、30..=40、41..=55（中段 25..=29 是空洞）⇒ 最小 0、最大 55、共 51
        assert_eq!(索引.keys().next().copied(), Some(0));
        assert_eq!(索引.keys().last().copied(), Some(55));
        assert_eq!(索引.len(), 51);
        assert!(!索引.contains_key(&25), "25 是源里的空洞（机器块从 30 起）");
        assert!(索引.contains_key(&30), "30 起是机器块");
    }

    #[test]
    fn 派生索引_判别力对照_同键重复必须被检出() {
        let 无重复 = 建索引([(1u32, "a"), (2u32, "b")].into_iter());
        let 有重复 = 建索引([(1u32, "a"), (1u32, "b")].into_iter());
        assert_eq!(无重复.len(), 2);
        assert_eq!(有重复.len(), 1, "同键被后写覆盖 ⇒ 索引变短（与生产表的同一条判据）");
        assert_ne!(
            无重复.len(),
            有重复.len(),
            "换输入必须变 —— 否则该判据是恒真断言（AGENTS.md §3）"
        );
    }

    #[test]
    fn 空间站零件_三个口径分别成立() {
        assert_eq!(WRSK零件.len(), 全文件展开_口径C, "口径 C：全文件运行时零件数（本表条目数）");
        assert_eq!(空间站零件().count(), 站内展开_口径B, "口径 B：buildStation 运行时零件数");
        let 字面 = WRSK零件.iter().filter(|条目| 条目.源 == "P.push 字面").count();
        let 停机坪 = WRSK零件.iter().filter(|条目| 条目.源 == "停机坪循环（DOCK_L.pads × 3）").count();
        let 引导灯 = WRSK零件.iter().filter(|条目| 条目.源 == "引导灯循环（i < 4）").count();
        assert_eq!((字面, 停机坪, 引导灯), (61, 12, 4), "buildStation 内分解（口径：条目数）");
        assert_eq!(字面 + 停机坪 + 引导灯, 站内展开_口径B, "字面 61 ＋ 展开 16 = 77");
        assert_eq!(全文件展开_口径C - 站内展开_口径B, 16, "另有 buildVisitorShip 16 件");
        assert_eq!(零件文本出现次数_口径A, 81, "口径 A：源文本 `g: '` 出现次数（计划所称「81 零件」）");
    }

    #[test]
    fn 空间站零件_判别力对照_过滤必须真的筛掉一部分() {
        let 站内 = 空间站零件().count();
        let 全量 = WRSK零件.len();
        assert!(站内 > 0 && 站内 < 全量, "过滤条件必须真的筛掉一部分（否则是恒真断言）");
        let 空集 = WRSK零件.iter().filter(|条目| 条目.构建器 == "这个构建器不存在").count();
        assert_eq!(空集, 0, "换一个过滤条件必须给出不同结果");
    }

    #[test]
    fn 车削剖面_5_条_且点数列有据() {
        assert_eq!(车削剖面表.len(), 5, "口径：不同值（剖面名数）");
        let 期望: &[(&str, usize)] = &[("tower", 8), ("pad", 6), ("dish", 5), ("ring", 5), ("tank", 6)];
        for (名, 点数) in 期望 {
            let 条 = 车削剖面表
                .iter()
                .find(|候选| 候选.名 == *名)
                .unwrap_or_else(|| panic!("缺剖面 {名}"));
            assert_eq!(条.点.len(), *点数, "剖面 {名} 点数");
            let 期望源键 = format!("LATHE_PROFILES.{名}");
            assert_eq!(条.源键, 期望源键.as_str(), "逐条来源标注");
        }
    }

    #[test]
    fn 运行态_由常量表派生_而非手抄第二份() {
        let mut 行星 = 初始系统行星();
        assert_eq!(行星.len(), DEFAULT_PLANETS.len());
        for (派生, 源) in 行星.iter().zip(DEFAULT_PLANETS.iter()) {
            assert_eq!(派生.名, 源.名);
            assert_eq!(派生.位置, 源.位置, "位置必须逐值相同");
        }
        // 判别力对照：派生副本**可变**，而源常量表**不受影响**（证明确实是拷贝，而非共享同一份）
        行星[0].半径 = 0.0;
        assert_ne!(行星[0].半径, DEFAULT_PLANETS[0].半径, "派生副本改了，源表不得跟着变");
        assert_eq!(
            初始空间站位置(),
            [DEFAULT_STATION[0], DEFAULT_STATION[1], DEFAULT_STATION[2]],
            "空间站初始位置由 DEFAULT_STATION 派生"
        );
        assert_eq!(本星系种子, 7777, "HOME_GALAXY_SEED");
    }

    #[test]
    fn 抽样_逐字段值_与原数据一致() {
        // 抽样不是为了穷举正确性，而是钉住"字段映射没串位"（如 all/top/side 互串）
        let 草 = 方块按编号().get(&1).map(|条目| *条目).expect("编号 1 = grass");
        assert_eq!(草.键, "grass");
        assert_eq!(草.名, "草方块");
        assert_eq!(草.实体, true);
        assert_eq!(草.硬度, Some(0.75));
        assert_eq!(草.贴图.顶, Some("grass_top"));
        assert_eq!(草.贴图.侧, Some("grass_side"));
        assert_eq!(草.贴图.底, Some("dirt"));
        assert_eq!(草.掉落.len(), 1);
        assert_eq!(草.掉落[0].物品, "dirt");
        assert_eq!(草.掉落[0].数量, 1.0);
        assert_eq!(草.掉落[0].概率, None);
        // 致密基岩：源 `hard: Infinity` ⇒ 保留为 Some(f64::INFINITY)（语义 = 不可破坏）
        let 基岩 = 方块按编号().get(&24).map(|条目| *条目).expect("编号 24 = barrier");
        assert_eq!(基岩.硬度, Some(f64::INFINITY));
        // 生态：动物是**另一批赋值语句**（`BIOMES.<键>.animal = {…}`）拼上来的
        let 翠绿 = BIOMES.iter().find(|条目| 条目.键 == "lush").expect("生态 lush");
        assert_eq!(翠绿.危害, None, "haz: null ⇒ None");
        assert_eq!(翠绿.动物.map(|动物| 动物.名), Some("草原跳羚"));
        // 配方：in/out 是"物品→数量"
        let 铁 = 配方按id().get("iron").map(|条目| *条目).expect("配方 iron");
        assert_eq!(铁.工位, "furnace");
        assert_eq!(铁.投入.len(), 1);
        assert_eq!(铁.投入[0].物品, "iron_ore");
        assert_eq!(铁.产出[0].物品, "iron");
    }
}
