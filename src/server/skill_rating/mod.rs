//! 技巧强度评分引擎（SPI: Skill Power Index）
//!
//! 基于等效伤害值（DE）的统一度量，评估技巧的本征强度。
//! 上下文无关：STAB=1.0、克制=1.0、攻防比=1.0。
//! 可扩展：通过 `Uv处理器` trait + `Uv注册表` 支持新增效果类型，
//! 未注册的效果降级为 UV=0 并记录警告，不 panic。
//!
//! # 模块结构
//! - `uv_core`：Uv处理器 trait、Uv输出/上下文/注册表、辅助函数
//! - `handlers_attack/damage/status/buff/special`：41 种效果处理器
//! - `registry`：默认注册表创建

use std::collections::HashMap;
use crate::common::types::{技巧, 技巧类型, 精准度};

mod uv_core;
mod handlers_attack;
mod handlers_damage;
mod handlers_status;
mod handlers_buff;
mod handlers_special;
mod registry;

// Re-exports：保持外部 `use crate::server::skill_rating::*` 路径不变
pub use uv_core::{Uv处理器, Uv输出, Uv上下文, Uv注册表, 查询能力等级倍率, 计算pv};
pub use registry::创建默认注册表;

// ════════════════════════════════════════════════════════════════
// 评级
// ════════════════════════════════════════════════════════════════

/// 技巧强度评级（D 最弱 → SS 超模）
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum 技巧评级 {
    D, C, B, A, S, SS,
}

impl 技巧评级 {
    /// SPI 分数 → 评级
    pub fn from_spi(spi: f32) -> Self {
        if spi < 25.0 { 技巧评级::D }
        else if spi < 40.0 { 技巧评级::C }
        else if spi < 60.0 { 技巧评级::B }
        else if spi < 90.0 { 技巧评级::A }
        else if spi < 130.0 { 技巧评级::S }
        else { 技巧评级::SS }
    }

    pub fn 中文名(&self) -> &'static str {
        match self {
            技巧评级::D => "D", 技巧评级::C => "C", 技巧评级::B => "B",
            技巧评级::A => "A", 技巧评级::S => "S", 技巧评级::SS => "SS",
        }
    }
}

// ════════════════════════════════════════════════════════════════
// 配置
// ════════════════════════════════════════════════════════════════

/// SPI 评分配置（全部可调参数）
#[derive(Debug, Clone)]
pub struct Spi配置 {
    pub hp_ref: f32,
    pub hp_cur: f32,
    pub t: u32,
    pub 折现率: f32,
    pub p_先手: f32,
    pub p_低血: f32,
    pub edo_opp: f32,
    pub 边际递减: [f32; 3],
    pub stab倍率: f32,
    pub 超常发挥概率: f32,
    pub 超常发挥倍率: f32,
    pub 怒气_每回合: f32,
    pub 怒气_攻法命中: f32,
    pub 怒气_上限: f32,
}

impl Default for Spi配置 {
    fn default() -> Self {
        Self {
            hp_ref: 200.0,
            hp_cur: 140.0,
            t: 3,
            折现率: 0.8,
            p_先手: 0.5,
            p_低血: 0.3,
            edo_opp: 40.0,
            边际递减: [1.0, 0.7, 0.5],
            stab倍率: 1.5,
            超常发挥概率: 0.04,
            超常发挥倍率: 2.0,
            怒气_每回合: 15.0,
            怒气_攻法命中: crate::common::pvp::攻法回怒 as f32,
            怒气_上限: 100.0,
        }
    }
}

// ════════════════════════════════════════════════════════════════
// 评分结果
// ════════════════════════════════════════════════════════════════

/// SPI 评分完整结果
#[derive(Debug, Clone)]
pub struct Spi结果 {
    pub spi: f32,
    pub 评级: 技巧评级,
    pub edo: f32,
    pub uv_明细: Vec<(String, f32)>,
    pub r: f32,
    pub rp: f32,
    pub ui: f32,
    pub nev: f32,
    pub stab适配性: Option<f32>,
    pub 互斥警告: Vec<String>,
    pub 设计缺陷: bool,
    pub 未注册效果: Vec<String>,
}

// ════════════════════════════════════════════════════════════════
// 辅助计算
// ════════════════════════════════════════════════════════════════

fn 计算命中概率(技巧: &技巧) -> f32 {
    let 有必中 = 技巧.作用.效果列表.iter().any(|e| e.效果类型 == "必中");
    if 有必中 { return 1.0; }
    match &技巧.精准度 {
        精准度::必中 => 1.0,
        精准度::数值(v) => (*v as f32 / 100.0).clamp(0.0, 1.0),
    }
}

fn 计算ui_内部(是攻法: bool, 怒气消耗: u32, 配置: &Spi配置) -> f32 {
    let 命中回怒 = if 是攻法 { 配置.怒气_攻法命中 } else { 0.0 };
    let 净怒气流 = 配置.怒气_每回合 + 命中回怒 - 怒气消耗 as f32;
    if 净怒气流 >= 0.0 {
        1.0
    } else {
        ((-净怒气流) / 配置.怒气_每回合).ceil() + 1.0
    }
}

pub fn 计算实际强度分(nev: f32, 是攻法: bool, 怒气消耗: u32, 配置: &Spi配置) -> f32 {
    let ui = 计算ui_内部(是攻法, 怒气消耗, 配置);
    if ui > 0.0 { nev / ui } else { nev }
}

fn 效果维度(效果类型: &str) -> &'static str {
    match 效果类型 {
        "突袭" | "后发" | "挣扎" | "士气" | "叠浪" | "连击" | "惩罚" | "随心" => "伤害修正",
        "吸取" => "吸取",
        "舍身" | "克制" | "折寿" | "牺牲" => "自伤",
        "固伤" | "扣挠" | "秒杀" | "刺击" => "额外伤害",
        "强化" | "虚弱" | "解弱" | "消强" => "能力变化",
        "障壁" | "招架" | "闪躲" | "免弱" | "抗损" => "防御",
        "充能" | "锁定" | "观察" | "复制" | "转置" | "镜像" | "瞄准" | "必中" | "速击" => "辅助",
        "仁慈" | "静心" => "控制",
        "损伤" => "损伤",
        "治疗" | "缓疗" => "回复",
        _ => "其他",
    }
}

fn 检测互斥(技巧: &技巧) -> Vec<String> {
    let mut 警告 = Vec::new();
    let 类型集: std::collections::HashSet<&str> =
        技巧.作用.效果列表.iter().map(|e| e.效果类型.as_str()).collect();

    if 类型集.contains("突袭") && 类型集.contains("后发") {
        警告.push("突袭与后发互斥（先手/后手矛盾）".to_string());
    }
    if 类型集.contains("仁慈") && 类型集.contains("秒杀") {
        警告.push("仁慈与秒杀互斥（保命/击杀矛盾）".to_string());
    }
    let 有自身强化 = 技巧.作用.效果列表.iter().any(|e|
        e.效果类型 == "强化" && e.参数.get("目标").and_then(|v| v.as_str()).unwrap_or("自身") == "自身");
    let 有自身虚弱 = 技巧.作用.效果列表.iter().any(|e|
        e.效果类型 == "虚弱" && e.参数.get("目标").and_then(|v| v.as_str()).unwrap_or("对方") == "自身");
    if 有自身强化 && 有自身虚弱 {
        警告.push("强化(自身)与虚弱(自身)矛盾".to_string());
    }
    警告
}

// ════════════════════════════════════════════════════════════════
// 核心评估逻辑
// ════════════════════════════════════════════════════════════════

struct 评估中间 {
    edo: f32,
    uv_明细: Vec<(String, f32)>,
    总uv: f32,
    总rp: f32,
    未注册效果: Vec<String>,
}

fn 计算edo(技巧: &技巧, 配置: &Spi配置, p_命中: f32, edo乘数积: f32, stab倍率: f32) -> f32 {
    if 技巧.类型 == 技巧类型::妙窍 || 技巧.攻击性 == 0 {
        return 0.0;
    }
    let 有瞄准 = 技巧.作用.效果列表.iter().any(|e| e.效果类型 == "瞄准");
    let e_超常发挥 = if 有瞄准 {
        配置.超常发挥倍率
    } else {
        1.0 + 配置.超常发挥概率 * (配置.超常发挥倍率 - 1.0)
    };
    技巧.攻击性 as f32 * p_命中 * edo乘数积 * e_超常发挥 * stab倍率
}

fn 计算中间结果(
    技巧: &技巧,
    配置: &Spi配置,
    注册表: &Uv注册表,
    stab倍率: f32,
) -> 评估中间 {
    let p_命中 = 计算命中概率(技巧);
    let mut edo乘数积 = 1.0f32;
    let mut 未注册效果 = Vec::new();

    for 效果 in &技巧.作用.效果列表 {
        match 注册表.查找(&效果.效果类型) {
            Some(处理器) => {
                let ctx = Uv上下文 {
                    技巧, 配置, 参数: &效果.参数,
                    edo: 0.0, p_命中, stab倍率,
                };
                edo乘数积 *= 处理器.计算(&ctx).edo乘数;
            }
            None => 未注册效果.push(效果.效果类型.clone()),
        }
    }

    let edo = 计算edo(技巧, 配置, p_命中, edo乘数积, stab倍率);

    let mut uv_明细 = Vec::new();
    let mut 总uv = 0.0f32;
    let mut 总rp = 0.0f32;
    let mut 同维度计数: HashMap<&str, usize> = HashMap::new();

    for 效果 in &技巧.作用.效果列表 {
        let Some(处理器) = 注册表.查找(&效果.效果类型) else { continue; };
        let ctx = Uv上下文 {
            技巧, 配置, 参数: &效果.参数,
            edo, p_命中, stab倍率,
        };
        let 输出 = 处理器.计算(&ctx);

        if 输出.uv == 0.0 && 输出.rp == 0.0 && 输出.edo乘数 != 1.0 {
            continue;
        }

        let 维度 = 效果维度(&效果.效果类型);
        let 计数 = 同维度计数.entry(维度).or_insert(0);
        let 折扣 = 配置.边际递减.get(*计数).copied().unwrap_or(0.5);
        *计数 += 1;

        let 折扣后uv = 输出.uv * 折扣;
        if 折扣后uv.abs() > 0.001 {
            uv_明细.push((效果.效果类型.clone(), 折扣后uv));
        }
        总uv += 折扣后uv;
        总rp += 输出.rp;
    }

    评估中间 { edo, uv_明细, 总uv, 总rp, 未注册效果 }
}

// ════════════════════════════════════════════════════════════════
// 公共 API
// ════════════════════════════════════════════════════════════════

pub fn 评估技巧(技巧: &技巧, 配置: &Spi配置) -> Spi结果 {
    let 注册表 = 创建默认注册表();
    评估技巧_带注册表(技巧, 配置, &注册表)
}

pub fn 评估技巧_带注册表(
    技巧: &技巧,
    配置: &Spi配置,
    注册表: &Uv注册表,
) -> Spi结果 {
    let p_命中 = 计算命中概率(技巧);
    let 互斥警告 = 检测互斥(技巧);
    let 设计缺陷 = !互斥警告.is_empty();

    let 中间 = 计算中间结果(技巧, 配置, 注册表, 1.0);
    let nev = 中间.edo + 中间.总uv - 中间.总rp;
    let ui = 1.0;
    let spi = nev;

    let stab适配性 = if 技巧.属相.is_some() && 技巧.类型 != 技巧类型::妙窍 && 技巧.攻击性 > 0 {
        let 中间_stab = 计算中间结果(技巧, 配置, 注册表, 配置.stab倍率);
        let nev_stab = 中间_stab.edo + 中间_stab.总uv - 中间_stab.总rp;
        let spi_stab = if ui > 0.0 { nev_stab / ui } else { nev_stab };
        Some(spi_stab - spi)
    } else {
        None
    };

    Spi结果 {
        spi,
        评级: 技巧评级::from_spi(spi),
        edo: 中间.edo,
        uv_明细: 中间.uv_明细,
        r: p_命中,
        rp: 中间.总rp,
        ui,
        nev,
        stab适配性,
        互斥警告,
        设计缺陷,
        未注册效果: 中间.未注册效果,
    }
}

pub fn 评估技巧_快速(
    技巧: &技巧,
    配置: &Spi配置,
    注册表: &Uv注册表,
) -> Spi结果 {
    let p_命中 = 计算命中概率(技巧);
    let 互斥警告 = 检测互斥(技巧);
    let 设计缺陷 = !互斥警告.is_empty();

    let 中间 = 计算中间结果(技巧, 配置, 注册表, 1.0);
    let nev = 中间.edo + 中间.总uv - 中间.总rp;
    let ui = 1.0;
    let spi = nev;

    Spi结果 {
        spi,
        评级: 技巧评级::from_spi(spi),
        edo: 中间.edo,
        uv_明细: 中间.uv_明细,
        r: p_命中,
        rp: 中间.总rp,
        ui,
        nev,
        stab适配性: None,
        互斥警告,
        设计缺陷,
        未注册效果: 中间.未注册效果,
    }
}

// ════════════════════════════════════════════════════════════════
// 单元测试
// ════════════════════════════════════════════════════════════════

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::types::{技巧, 作用, 效果引用};

    fn 基线技巧() -> 技巧 {
        技巧 {
            id: 0,
            名称: "基线".to_string(),
            类型: 技巧类型::攻法物理,
            属相: None,
            攻击性: 40,
            精准度: 精准度::数值(100),
            怒气消耗: 10,
            作用: 作用 { 效果列表: vec![] },
        }
    }

    #[test]
    fn 基线技巧评分为40() {
        let 技巧 = 基线技巧();
        let 配置 = Spi配置::default();
        let 结果 = 评估技巧(&技巧, &配置);
        assert!((结果.spi - 41.6).abs() < 0.1, "基线 SPI 应为 ~41.6, 实际 {}", 结果.spi);
        assert_eq!(结果.评级, 技巧评级::B);
    }

    #[test]
    fn 妙窍无伤害() {
        let 技巧 = 技巧 {
            id: 1, 名称: "治疗".to_string(),
            类型: 技巧类型::妙窍, 属相: None, 攻击性: 0,
            精准度: 精准度::必中, 怒气消耗: 15,
            作用: 作用 { 效果列表: vec![
                效果引用 { 效果类型: "治疗".to_string(),
                    参数: toml::Value::Table([("比例".to_string(), toml::Value::Float(0.25))].into_iter().collect()) }
            ]},
        };
        let 结果 = 评估技巧(&技巧, &Spi配置::default());
        assert_eq!(结果.edo, 0.0);
        assert!(结果.spi > 0.0, "妙窍治疗应有正分, 实际 {}", 结果.spi);
    }

    #[test]
    fn 高怒气消耗不影响主spi但影响实际强度分() {
        let 低怒气 = 基线技巧();
        let 高怒气 = 技巧 { 怒气消耗: 35, ..基线技巧() };
        let 配置 = Spi配置::default();
        let r1 = 评估技巧(&低怒气, &配置);
        let r2 = 评估技巧(&高怒气, &配置);
        assert_eq!(r1.ui, 1.0, "UI 应恒为 1");
        assert_eq!(r2.ui, 1.0, "UI 应恒为 1");
        assert!((r1.spi - r2.spi).abs() < 0.001, "怒气消耗不应影响主 SPI");

        let s1 = 计算实际强度分(r1.nev, true, 低怒气.怒气消耗, &配置);
        let s2 = 计算实际强度分(r2.nev, true, 高怒气.怒气消耗, &配置);
        assert!(s1 > s2, "低怒气实际强度分应更高: {} vs {}", s1, s2);
        assert!((s1 - r1.spi).abs() < 0.001, "低怒气(10)实际强度分应等于主 SPI: {} vs {}", s1, r1.spi);
        assert!(s2 < r2.spi, "高怒气(35)实际强度分应低于主 SPI: {} vs {}", s2, r2.spi);
    }

    #[test]
    fn 互斥检测() {
        let 技巧 = 技巧 {
            id: 2, 名称: "矛盾".to_string(),
            类型: 技巧类型::攻法物理, 属相: None, 攻击性: 60,
            精准度: 精准度::数值(100), 怒气消耗: 20,
            作用: 作用 { 效果列表: vec![
                效果引用 { 效果类型: "突袭".to_string(), 参数: toml::Value::Table(Default::default()) },
                效果引用 { 效果类型: "后发".to_string(), 参数: toml::Value::Table(Default::default()) },
            ]},
        };
        let 结果 = 评估技巧(&技巧, &Spi配置::default());
        assert!(结果.设计缺陷, "突袭+后发应检测为设计缺陷");
        assert!(!结果.互斥警告.is_empty());
    }

    #[test]
    fn stab适配性仅对有属相攻法生效() {
        let 无属相 = 基线技巧();
        let 有属相 = 技巧 {
            属相: Some(crate::common::types::属相::火),
            ..基线技巧()
        };
        let 配置 = Spi配置::default();
        let r1 = 评估技巧(&无属相, &配置);
        let r2 = 评估技巧(&有属相, &配置);
        assert!(r1.stab适配性.is_none(), "无属相应无 STAB 适配性");
        assert!(r2.stab适配性.is_some(), "有属相应有 STAB 适配性");
        assert!(r2.stab适配性.unwrap() > 0.0, "STAB 适配性应为正");
    }

    #[test]
    fn 未注册效果降级处理() {
        let 技巧 = 技巧 {
            id: 3, 名称: "未知效果".to_string(),
            类型: 技巧类型::攻法物理, 属相: None, 攻击性: 40,
            精准度: 精准度::数值(100), 怒气消耗: 10,
            作用: 作用 { 效果列表: vec![
                效果引用 { 效果类型: "不存在的效果".to_string(),
                    参数: toml::Value::Table(Default::default()) }
            ]},
        };
        let 结果 = 评估技巧(&技巧, &Spi配置::default());
        assert!(结果.未注册效果.contains(&"不存在的效果".to_string()));
    }

    #[test]
    fn 连击倍增edo() {
        let 单击 = 基线技巧();
        let 连击技 = 技巧 {
            id: 4, 名称: "连击".to_string(),
            类型: 技巧类型::攻法物理, 属相: None, 攻击性: 25,
            精准度: 精准度::数值(100), 怒气消耗: 20,
            作用: 作用 { 效果列表: vec![
                效果引用 { 效果类型: "连击".to_string(),
                    参数: toml::Value::Table([("次数".to_string(), toml::Value::Integer(2))].into_iter().collect()) }
            ]},
        };
        let 配置 = Spi配置::default();
        let r1 = 评估技巧(&单击, &配置);
        let r2 = 评估技巧(&连击技, &配置);
        assert!(r2.edo > r1.edo, "连击 EDO 应更高: {} vs {}", r2.edo, r1.edo);
    }

    #[test]
    fn 能力等级倍率表正确() {
        assert_eq!(查询能力等级倍率(0), 1.00);
        assert_eq!(查询能力等级倍率(1), 1.50);
        assert_eq!(查询能力等级倍率(6), 4.00);
        assert_eq!(查询能力等级倍率(-1), 0.80);
        assert_eq!(查询能力等级倍率(-6), 0.25);
        assert_eq!(查询能力等级倍率(10), 4.00);
        assert_eq!(查询能力等级倍率(-10), 0.25);
    }

    #[test]
    fn pv折现正确() {
        let 配置 = Spi配置::default();
        let pv = 计算pv(1.0, 5, &配置);
        assert!((pv - 1.952).abs() < 0.001, "PV 应为 1.952, 实际 {}", pv);
    }

    #[test]
    fn 自定义注册表扩展() {
        let mut 注册表 = 创建默认注册表();
        注册表.注册("自定义增益", Box::new(自定义处理器));
        let 技巧 = 技巧 {
            id: 5, 名称: "自定义".to_string(),
            类型: 技巧类型::妙窍, 属相: None, 攻击性: 0,
            精准度: 精准度::必中, 怒气消耗: 10,
            作用: 作用 { 效果列表: vec![
                效果引用 { 效果类型: "自定义增益".to_string(),
                    参数: toml::Value::Table(Default::default()) }
            ]},
        };
        let 结果 = 评估技巧_带注册表(&技巧, &Spi配置::default(), &注册表);
        assert!(!结果.未注册效果.contains(&"自定义增益".to_string()));
        assert!(结果.spi > 0.0);
    }

    struct 自定义处理器;
    impl Uv处理器 for 自定义处理器 {
        fn 计算(&self, _ctx: &Uv上下文) -> Uv输出 {
            Uv输出::uv(30.0)
        }
    }
}
