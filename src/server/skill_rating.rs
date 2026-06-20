//! 技巧强度评分引擎（SPI: Skill Power Index）
//!
//! 基于等效伤害值（DE）的统一度量，评估技巧的本征强度。
//! 上下文无关：STAB=1.0、克制=1.0、攻防比=1.0。
//! 可扩展：通过 `Uv处理器` trait + `Uv注册表` 支持新增效果类型，
//! 未注册的效果降级为 UV=0 并记录警告，不 panic。

use std::collections::HashMap;
use crate::common::types::{技巧, 技巧类型, 精准度};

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
    /// 参考生灵最大 HP（校准常数）
    pub hp_ref: f32,
    /// 参考目标当前 HP
    pub hp_cur: f32,
    /// 预期剩余战斗回合（典型对战 3 回合）
    pub t: u32,
    /// 时间折现率 δ
    pub 折现率: f32,
    /// 先手概率估值
    pub p_先手: f32,
    /// HP 低于阈值概率估值
    pub p_低血: f32,
    /// 对手期望伤害（参考值）
    pub edo_opp: f32,
    /// 同维度叠加边际递减系数 [第1个, 第2个, 第3个+]
    pub 边际递减: [f32; 3],
    /// STAB 倍率
    pub stab倍率: f32,
    /// 超常发挥触发概率
    pub 超常发挥概率: f32,
    /// 超常发挥伤害倍率
    pub 超常发挥倍率: f32,
    /// 每回合怒气回复
    pub 怒气_每回合: f32,
    /// 攻法命中额外怒气回复
    pub 怒气_攻法命中: f32,
    /// 怒气上限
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
            怒气_攻法命中: 15.0,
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
    /// 最终 SPI 分数
    pub spi: f32,
    /// 评级
    pub 评级: 技巧评级,
    /// 期望伤害输出
    pub edo: f32,
    /// 各效果 UV 明细 (效果类型, 折扣后 UV)
    pub uv_明细: Vec<(String, f32)>,
    /// 可靠性系数（= 命中概率）
    pub r: f32,
    /// 风险惩罚
    pub rp: f32,
    /// 使用间隔（回合）
    pub ui: f32,
    /// 期望等效净值
    pub nev: f32,
    /// STAB 适配性增量（无属相时为 None）
    pub stab适配性: Option<f32>,
    /// 互斥效果警告
    pub 互斥警告: Vec<String>,
    /// 是否存在设计缺陷（互斥）
    pub 设计缺陷: bool,
    /// 未注册的效果类型（降级为 UV=0）
    pub 未注册效果: Vec<String>,
}

// ════════════════════════════════════════════════════════════════
// UV 处理器 trait（可扩展架构核心）
// ════════════════════════════════════════════════════════════════

/// 效果处理器 trait：每种效果实现此 trait，支持运行时注册扩展。
///
/// 新增效果时只需：
/// 1. 实现一个 struct
/// 2. impl Uv处理器
/// 3. 在 `创建默认注册表()` 中注册
/// 无需修改 `评估技巧()` 主逻辑。
pub trait Uv处理器: Send + Sync {
    /// 计算该效果的 UV / RP / EDO 乘数修正
    fn 计算(&self, ctx: &Uv上下文) -> Uv输出;
}

/// UV 计算输出
#[derive(Debug, Clone, Default)]
pub struct Uv输出 {
    /// 效用值（等效伤害，正值=有益，负值=有害）
    pub uv: f32,
    /// 风险惩罚（舍身/折寿/牺牲等自伤）
    pub rp: f32,
    /// 伤害修正乘数（突袭/随蓄/连击等，默认 1.0 表示不影响 EDO）
    pub edo乘数: f32,
}

impl Uv输出 {
    /// 无效果
    pub fn 无() -> Self { Self::default() }
    /// 纯 UV
    pub fn uv(v: f32) -> Self { Self { uv: v, ..Default::default() } }
    /// 纯风险惩罚
    pub fn rp(v: f32) -> Self { Self { rp: v, ..Default::default() } }
    /// 纯 EDO 乘数
    pub fn 乘数(v: f32) -> Self { Self { edo乘数: v, ..Default::default() } }
}

/// UV 计算上下文（传递给每个处理器）
pub struct Uv上下文<'a> {
    pub 技巧: &'a 技巧,
    pub 配置: &'a Spi配置,
    pub 参数: &'a toml::Value,
    /// 已计算的 EDO（含伤害修正乘数，供吸取/招架等引用）
    pub edo: f32,
    /// 命中概率
    pub p_命中: f32,
    /// STAB 倍率（1.0 或配置中的 stab倍率）
    pub stab倍率: f32,
}

// ════════════════════════════════════════════════════════════════
// UV 注册表
// ════════════════════════════════════════════════════════════════

/// 可扩展的效果处理器注册表
pub struct Uv注册表 {
    处理器表: HashMap<String, Box<dyn Uv处理器>>,
}

impl Uv注册表 {
    pub fn new() -> Self {
        Self { 处理器表: HashMap::new() }
    }

    /// 注册一个效果处理器（新增效果时调用）
    pub fn 注册(&mut self, 效果类型: &str, 处理器: Box<dyn Uv处理器>) {
        self.处理器表.insert(效果类型.to_string(), 处理器);
    }

    /// 查找效果处理器
    pub fn 查找(&self, 效果类型: &str) -> Option<&dyn Uv处理器> {
        self.处理器表.get(效果类型).map(|b| b.as_ref())
    }
}

impl Default for Uv注册表 {
    fn default() -> Self {
        创建默认注册表()
    }
}

// ════════════════════════════════════════════════════════════════
// 辅助函数
// ════════════════════════════════════════════════════════════════

/// 查询能力等级倍率（与 battle_core.rs:332-351 完全一致）
pub fn 查询能力等级倍率(等级: i32) -> f32 {
    match 等级.clamp(-6, 6) {
        -6 => 0.25, -5 => 0.32, -4 => 0.40, -3 => 0.50,
        -2 => 0.64, -1 => 0.80, 0 => 1.00,
        1 => 1.50, 2 => 2.00, 3 => 2.50, 4 => 3.00,
        5 => 3.50, 6 => 4.00, _ => 1.00,
    }
}

/// 计算持续效果折现价值：Σ(单回合效用 × δ^i), i=1..min(回合数, T)
pub fn 计算pv(单回合效用: f32, 回合数: u32, 配置: &Spi配置) -> f32 {
    let n = 回合数.min(配置.t).max(0);
    (1..=n).map(|i| 单回合效用 * 配置.折现率.powi(i as i32)).sum()
}

/// 读取 f32 参数
fn 读f32(参数: &toml::Value, 字段: &str, 默认值: f32) -> f32 {
    参数.get(字段).and_then(|v| v.as_float()).unwrap_or(默认值 as f64) as f32
}

/// 读取 i32 参数
fn 读i32(参数: &toml::Value, 字段: &str, 默认值: i32) -> i32 {
    参数.get(字段).and_then(|v| v.as_integer()).map(|n| n as i32).unwrap_or(默认值)
}

/// 读取 u32 参数
fn 读u32(参数: &toml::Value, 字段: &str, 默认值: u32) -> u32 {
    参数.get(字段).and_then(|v| v.as_integer()).map(|n| n as u32).unwrap_or(默认值)
}

/// 读取字符串参数
fn 读str(参数: &toml::Value, 字段: &str, 默认值: &str) -> String {
    参数.get(字段).and_then(|v| v.as_str()).unwrap_or(默认值).to_string()
}

/// 读取字符串数组参数
fn 读str数组(参数: &toml::Value, 字段: &str) -> Vec<String> {
    参数.get(字段)
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect())
        .unwrap_or_default()
}

/// 读取 i32 数组参数
fn 读i32数组(参数: &toml::Value, 字段: &str) -> Vec<i32> {
    参数.get(字段)
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter_map(|v| v.as_integer().map(|n| n as i32)).collect())
        .unwrap_or_default()
}

/// 计算命中概率（含必中效果判定）
fn 计算命中概率(技巧: &技巧) -> f32 {
    let 有必中 = 技巧.作用.效果列表.iter().any(|e| e.效果类型 == "必中");
    if 有必中 { return 1.0; }
    match &技巧.精准度 {
        精准度::必中 => 1.0,
        精准度::数值(v) => (*v as f32 / 100.0).clamp(0.0, 1.0),
    }
}

/// 计算使用间隔（怒气经济模型）
fn 计算UI(技巧: &技巧, 配置: &Spi配置) -> f32 {
    let 是攻法 = matches!(技巧.类型, 技巧类型::攻法物理 | 技巧类型::攻法能量);
    let 命中回怒 = if 是攻法 { 配置.怒气_攻法命中 } else { 0.0 };
    let 净怒气流 = 配置.怒气_每回合 + 命中回怒 - 技巧.怒气消耗 as f32;
    if 净怒气流 >= 0.0 {
        1.0
    } else {
        ((-净怒气流) / 配置.怒气_每回合).ceil() + 1.0
    }
}

/// 效果维度分类（用于边际递减）
fn 效果维度(效果类型: &str) -> &'static str {
    match 效果类型 {
        "突袭" | "随蓄" | "挣扎" | "士气" | "叠浪" | "连击" | "惩罚" | "随心" => "伤害修正",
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

/// 检测互斥效果组合
fn 检测互斥(技巧: &技巧) -> Vec<String> {
    let mut 警告 = Vec::new();
    let 类型集: std::collections::HashSet<&str> =
        技巧.作用.效果列表.iter().map(|e| e.效果类型.as_str()).collect();

    if 类型集.contains("突袭") && 类型集.contains("随蓄") {
        警告.push("突袭与随蓄互斥（先手/后手矛盾）".to_string());
    }
    if 类型集.contains("仁慈") && 类型集.contains("秒杀") {
        警告.push("仁慈与秒杀互斥（保命/击杀矛盾）".to_string());
    }
    // 强化(自身) + 虚弱(自身) 矛盾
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

/// 评估中间结果（内部用）
struct 评估中间 {
    edo: f32,
    uv_明细: Vec<(String, f32)>,
    总uv: f32,
    总rp: f32,
    未注册效果: Vec<String>,
}

/// 计算 EDO（期望伤害输出）
///
/// EDO = 攻击性 × P(命中) × ∏(伤害修正乘数) × E[超常发挥] × STAB倍率
fn 计算EDO(技巧: &技巧, 配置: &Spi配置, p_命中: f32, edo乘数积: f32, stab倍率: f32) -> f32 {
    if 技巧.类型 == 技巧类型::妙窍 || 技巧.攻击性 == 0 {
        return 0.0;
    }
    let 有瞄准 = 技巧.作用.效果列表.iter().any(|e| e.效果类型 == "瞄准");
    let e_超常发挥 = if 有瞄准 {
        配置.超常发挥倍率 // 瞄准时 100% 触发
    } else {
        1.0 + 配置.超常发挥概率 * (配置.超常发挥倍率 - 1.0) // 1.04
    };
    技巧.攻击性 as f32 * p_命中 * edo乘数积 * e_超常发挥 * stab倍率
}

/// 核心计算（内部，支持 STAB 倍率参数）
fn 计算中间结果(
    技巧: &技巧,
    配置: &Spi配置,
    注册表: &Uv注册表,
    stab倍率: f32,
) -> 评估中间 {
    let p_命中 = 计算命中概率(技巧);

    // ── 第一遍：收集 EDO 乘数 ──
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

    let edo = 计算EDO(技巧, 配置, p_命中, edo乘数积, stab倍率);

    // ── 第二遍：计算 UV 和 RP ──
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

        // 纯伤害修正效果（无 UV 和 RP）已纳入 EDO，跳过
        if 输出.uv == 0.0 && 输出.rp == 0.0 && 输出.edo乘数 != 1.0 {
            continue;
        }

        // 边际递减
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

/// 评估技巧强度（使用默认效果注册表）
pub fn 评估技巧(技巧: &技巧, 配置: &Spi配置) -> Spi结果 {
    let 注册表 = 创建默认注册表();
    评估技巧_带注册表(技巧, 配置, &注册表)
}

/// 评估技巧强度（使用自定义注册表，支持扩展效果）
pub fn 评估技巧_带注册表(
    技巧: &技巧,
    配置: &Spi配置,
    注册表: &Uv注册表,
) -> Spi结果 {
    let p_命中 = 计算命中概率(技巧);
    let 互斥警告 = 检测互斥(技巧);
    let 设计缺陷 = !互斥警告.is_empty();

    // 无 STAB 的基础评分
    let 中间 = 计算中间结果(技巧, 配置, 注册表, 1.0);
    let nev = 中间.edo + 中间.总uv - 中间.总rp;
    let ui = 计算UI(技巧, 配置);
    let spi = if ui > 0.0 { nev / ui } else { nev };

    // STAB 适配性：同属使用时的增量价值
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

/// 快速评估（跳过 STAB 适配性计算，用于批量筛选）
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
    let ui = 计算UI(技巧, 配置);
    let spi = if ui > 0.0 { nev / ui } else { nev };

    Spi结果 {
        spi,
        评级: 技巧评级::from_spi(spi),
        edo: 中间.edo,
        uv_明细: 中间.uv_明细,
        r: p_命中,
        rp: 中间.总rp,
        ui,
        nev,
        stab适配性: None, // 跳过
        互斥警告,
        设计缺陷,
        未注册效果: 中间.未注册效果,
    }
}

// ════════════════════════════════════════════════════════════════
// 效果处理器实现（41 种技巧效果 + 1 系统效果）
// ════════════════════════════════════════════════════════════════

// ── 攻击修正类（10 种）──────────────────────────────────────────

/// 必中：价值已通过 P(命中)=1.0 体现在 EDO 中
pub struct 必中处理器;
impl Uv处理器 for 必中处理器 {
    fn 计算(&self, _ctx: &Uv上下文) -> Uv输出 { Uv输出::无() }
}

/// 速击：敏捷等级变化影响先后手，间接价值难量化
pub struct 速击处理器;
impl Uv处理器 for 速击处理器 {
    fn 计算(&self, _ctx: &Uv上下文) -> Uv输出 { Uv输出::无() }
}

/// 突袭：先手时伤害 ×2
pub struct 突袭处理器;
impl Uv处理器 for 突袭处理器 {
    fn 计算(&self, ctx: &Uv上下文) -> Uv输出 {
        Uv输出::乘数(1.0 + ctx.配置.p_先手)
    }
}

/// 随蓄：后手时伤害 ×2
pub struct 随蓄处理器;
impl Uv处理器 for 随蓄处理器 {
    fn 计算(&self, ctx: &Uv上下文) -> Uv输出 {
        Uv输出::乘数(1.0 + (1.0 - ctx.配置.p_先手))
    }
}

/// 挣扎：自身 HP < 阈值时伤害 ×2
pub struct 挣扎处理器;
impl Uv处理器 for 挣扎处理器 {
    fn 计算(&self, ctx: &Uv上下文) -> Uv输出 {
        let 阈值 = 读f32(ctx.参数, "阈值", 0.5);
        let p_触发 = ctx.配置.p_低血 * 阈值; // HP 低于阈值的概率
        Uv输出::乘数(1.0 + p_触发)
    }
}

/// 士气：对手 HP < 阈值时伤害 ×2
pub struct 士气处理器;
impl Uv处理器 for 士气处理器 {
    fn 计算(&self, ctx: &Uv上下文) -> Uv输出 {
        let 阈值 = 读f32(ctx.参数, "阈值", 0.5);
        let p_触发 = ctx.配置.p_低血 * 阈值;
        Uv输出::乘数(1.0 + p_触发)
    }
}

/// 叠浪：每次连叠增量，上限次
pub struct 叠浪处理器;
impl Uv处理器 for 叠浪处理器 {
    fn 计算(&self, ctx: &Uv上下文) -> Uv输出 {
        let 增量 = 读u32(ctx.参数, "增量", 10) as f32;
        let 上限 = 读u32(ctx.参数, "上限", 5) as f32;
        let 攻击性 = ctx.技巧.攻击性 as f32;
        if 攻击性 == 0.0 { return Uv输出::无(); }
        let e_叠加 = 上限.min(2.0); // 假设平均使用 2 次
        Uv输出::乘数(1.0 + e_叠加 * 增量 / 攻击性)
    }
}

/// 连击：攻击 N 次
pub struct 连击处理器;
impl Uv处理器 for 连击处理器 {
    fn 计算(&self, ctx: &Uv上下文) -> Uv输出 {
        let 次数 = 读i32(ctx.参数, "次数", 2).max(2) as f32;
        Uv输出::乘数(次数)
    }
}

/// 惩罚：对手每级正等级 +5 伤害
pub struct 惩罚处理器;
impl Uv处理器 for 惩罚处理器 {
    fn 计算(&self, ctx: &Uv上下文) -> Uv输出 {
        let 攻击性 = ctx.技巧.攻击性 as f32;
        if 攻击性 == 0.0 { return Uv输出::无(); }
        let e_正等级和 = 3.0; // 假设平均正等级和
        Uv输出::乘数(1.0 + e_正等级和 * 5.0 / 攻击性)
    }
}

/// 随心：随机伤害 [最小值, 最大值]
pub struct 随心处理器;
impl Uv处理器 for 随心处理器 {
    fn 计算(&self, ctx: &Uv上下文) -> Uv输出 {
        let 最小值 = 读u32(ctx.参数, "最小值", 0) as f32;
        let 最大值 = 读u32(ctx.参数, "最大值", 100) as f32;
        let 攻击性 = ctx.技巧.攻击性 as f32;
        if 攻击性 == 0.0 { return Uv输出::无(); }
        let e_伤害 = (最小值 + 最大值) / 2.0;
        Uv输出::乘数(e_伤害 / 攻击性)
    }
}

// ── 伤害后类（7 种）─────────────────────────────────────────────

/// 吸取：回复造成伤害的比例（对方失血 + 己方回血）
pub struct 吸取处理器;
impl Uv处理器 for 吸取处理器 {
    fn 计算(&self, ctx: &Uv上下文) -> Uv输出 {
        let 比例 = 读f32(ctx.参数, "比例", 0.5);
        Uv输出::uv(ctx.edo * 比例 * 2.0 * ctx.p_命中)
    }
}

/// 舍身：自伤 = 伤害 × 比例
pub struct 舍身处理器;
impl Uv处理器 for 舍身处理器 {
    fn 计算(&self, ctx: &Uv上下文) -> Uv输出 {
        let 比例 = 读f32(ctx.参数, "比例", 0.5);
        Uv输出::rp(ctx.edo * 比例)
    }
}

/// 克制：使用方自伤 = 伤害 × 比例（受击后时点反伤给使用方）
pub struct 克制处理器;
impl Uv处理器 for 克制处理器 {
    fn 计算(&self, ctx: &Uv上下文) -> Uv输出 {
        let 比例 = 读f32(ctx.参数, "比例", 0.5);
        Uv输出::rp(ctx.edo * 比例)
    }
}

/// 仁慈：保留对方 1 血，防止击杀（负面价值）
pub struct 仁慈处理器;
impl Uv处理器 for 仁慈处理器 {
    fn 计算(&self, ctx: &Uv上下文) -> Uv输出 {
        let p_将死 = ctx.配置.p_低血 * 0.5;
        Uv输出::uv(-ctx.edo * p_将死 * ctx.p_命中)
    }
}

/// 固伤：固定额外伤害
pub struct 固伤处理器;
impl Uv处理器 for 固伤处理器 {
    fn 计算(&self, ctx: &Uv上下文) -> Uv输出 {
        let 数值 = 读u32(ctx.参数, "数值", 0) as f32;
        Uv输出::uv(数值 * ctx.p_命中)
    }
}

/// 扣挠：按当前 HP 比例扣血
pub struct 扣挠处理器;
impl Uv处理器 for 扣挠处理器 {
    fn 计算(&self, ctx: &Uv上下文) -> Uv输出 {
        let 比例 = 读f32(ctx.参数, "比例", 0.25);
        Uv输出::uv(ctx.配置.hp_cur * 比例 * ctx.p_命中)
    }
}

/// 秒杀：概率直接击败
pub struct 秒杀处理器;
impl Uv处理器 for 秒杀处理器 {
    fn 计算(&self, ctx: &Uv上下文) -> Uv输出 {
        let 概率 = 读f32(ctx.参数, "概率", 0.0);
        Uv输出::uv(概率 * ctx.配置.hp_cur * ctx.p_命中)
    }
}

// ── 状态施加类（8 种）───────────────────────────────────────────

/// 解弱：解除负等级
pub struct 解弱处理器;
impl Uv处理器 for 解弱处理器 {
    fn 计算(&self, ctx: &Uv上下文) -> Uv输出 {
        let 目标 = 读str(ctx.参数, "目标", "对方");
        let e_增益 = 1.0 - 查询能力等级倍率(-2); // 假设平均负等级 -2
        let p_有负等级 = ctx.配置.p_低血;
        let uv = if 目标 == "自身" {
            ctx.edo * e_增益 * p_有负等级
        } else {
            -ctx.配置.edo_opp * e_增益 * p_有负等级
        };
        Uv输出::uv(uv * ctx.p_命中)
    }
}

/// 消强：消除正等级
pub struct 消强处理器;
impl Uv处理器 for 消强处理器 {
    fn 计算(&self, ctx: &Uv上下文) -> Uv输出 {
        let 目标 = 读str(ctx.参数, "目标", "对方");
        let e_增益 = 查询能力等级倍率(2) - 1.0; // 假设平均正等级 +2
        let p_有正等级 = ctx.配置.p_低血;
        let uv = if 目标 == "自身" {
            -ctx.edo * e_增益 * p_有正等级
        } else {
            ctx.配置.edo_opp * e_增益 * p_有正等级
        };
        Uv输出::uv(uv * ctx.p_命中)
    }
}

/// 强化：提升能力等级
pub struct 强化处理器;
impl Uv处理器 for 强化处理器 {
    fn 计算(&self, ctx: &Uv上下文) -> Uv输出 {
        let 概率 = 读f32(ctx.参数, "概率", 1.0);
        let 能力列表 = 读str数组(ctx.参数, "能力列表");
        let 等级列表 = 读i32数组(ctx.参数, "等级列表");
        let 目标 = 读str(ctx.参数, "目标", "自身");

        let mut 总增益 = 0.0;
        for (i, _) in 能力列表.iter().enumerate() {
            let 等级 = 等级列表.get(i).copied().unwrap_or(1);
            总增益 += 查询能力等级倍率(等级) - 1.0;
        }
        let pv系数 = 计算pv(1.0, 3, ctx.配置);
        let uv = if 目标 == "自身" {
            ctx.edo * 总增益 * pv系数
        } else {
            -ctx.配置.edo_opp * 总增益 * pv系数
        };
        Uv输出::uv(uv * 概率 * ctx.p_命中)
    }
}

/// 虚弱：降低能力等级
pub struct 虚弱处理器;
impl Uv处理器 for 虚弱处理器 {
    fn 计算(&self, ctx: &Uv上下文) -> Uv输出 {
        let 概率 = 读f32(ctx.参数, "概率", 1.0);
        let 能力列表 = 读str数组(ctx.参数, "能力列表");
        let 等级列表 = 读i32数组(ctx.参数, "等级列表");
        let 目标 = 读str(ctx.参数, "目标", "对方");

        let mut 总增益 = 0.0;
        for (i, _) in 能力列表.iter().enumerate() {
            let 等级 = 等级列表.get(i).copied().unwrap_or(1);
            // 削弱对方防甲 → 己方伤害增加：1/倍率(-等级) - 1
            总增益 += 1.0 / 查询能力等级倍率(-等级) - 1.0;
        }
        let pv系数 = 计算pv(1.0, 3, ctx.配置);
        let uv = if 目标 == "自身" {
            -ctx.edo * 总增益 * pv系数
        } else {
            ctx.edo * 总增益 * pv系数
        };
        Uv输出::uv(uv * 概率 * ctx.p_命中)
    }
}

/// 折寿：降低最大 HP
pub struct 折寿处理器;
impl Uv处理器 for 折寿处理器 {
    fn 计算(&self, ctx: &Uv上下文) -> Uv输出 {
        let 数值 = 读u32(ctx.参数, "数值", 0) as f32;
        let 目标 = 读str(ctx.参数, "目标", "对方");
        let uv = if 目标 == "自身" { -数值 } else { 数值 };
        Uv输出::uv(uv * ctx.p_命中)
    }
}

/// 静心：降低怒气
pub struct 静心处理器;
impl Uv处理器 for 静心处理器 {
    fn 计算(&self, ctx: &Uv上下文) -> Uv输出 {
        let 数值 = 读u32(ctx.参数, "数值", 0) as f32;
        let 目标 = 读str(ctx.参数, "目标", "对方");
        // 每 15 怒气 ≈ 1 回合 ≈ 1 次攻击
        let 怒气价值 = 数值 / ctx.配置.怒气_每回合 * ctx.配置.edo_opp;
        let uv = if 目标 == "自身" { -怒气价值 } else { 怒气价值 };
        Uv输出::uv(uv * ctx.p_命中)
    }
}

/// 治疗：回复最大 HP 比例
pub struct 治疗处理器;
impl Uv处理器 for 治疗处理器 {
    fn 计算(&self, ctx: &Uv上下文) -> Uv输出 {
        let 比例 = 读f32(ctx.参数, "比例", 0.25);
        Uv输出::uv(ctx.配置.hp_ref * 比例)
    }
}

/// 损伤：增加损伤值
pub struct 损伤处理器;
impl Uv处理器 for 损伤处理器 {
    fn 计算(&self, ctx: &Uv上下文) -> Uv输出 {
        let 数值 = 读u32(ctx.参数, "数值", 0) as f32;
        let 目标 = 读str(ctx.参数, "目标", "对方");
        if 数值 == 0.0 { return Uv输出::无(); }
        // 损伤值推向轻症/重症的期望价值
        let 轻症de = ctx.配置.hp_ref / 8.0 * 计算pv(1.0, 3, ctx.配置);
        let 重症de = ctx.配置.hp_ref / 4.0 * 计算pv(1.0, 2, ctx.配置);
        let 损伤de = (数值 / 60.0).min(1.0) * 轻症de + (数值 / 120.0).min(1.0) * 重症de;
        let uv = if 目标 == "自身" { -损伤de } else { 损伤de };
        Uv输出::uv(uv * ctx.p_命中)
    }
}

// ── 持续效果类（15 种）──────────────────────────────────────────

/// 荆棘：被攻击时反伤
pub struct 荆棘处理器;
impl Uv处理器 for 荆棘处理器 {
    fn 计算(&self, ctx: &Uv上下文) -> Uv输出 {
        let 回合数 = 读u32(ctx.参数, "回合数", 1);
        let 比例 = 读f32(ctx.参数, "比例", 0.5);
        let 单回合效用 = ctx.配置.edo_opp * 比例;
        Uv输出::uv(计算pv(单回合效用, 回合数, ctx.配置))
    }
}

/// 观察：闪避 + 反击
pub struct 观察处理器;
impl Uv处理器 for 观察处理器 {
    fn 计算(&self, ctx: &Uv上下文) -> Uv输出 {
        let 回合数 = 读u32(ctx.参数, "回合数", 1);
        let p_闪避 = 0.3; // 估值
        let p_反击 = 0.3;
        let 单回合效用 = p_闪避 * ctx.配置.edo_opp + p_反击 * ctx.edo;
        Uv输出::uv(计算pv(单回合效用, 回合数, ctx.配置))
    }
}

/// 缓疗：每回合回血
pub struct 缓疗处理器;
impl Uv处理器 for 缓疗处理器 {
    fn 计算(&self, ctx: &Uv上下文) -> Uv输出 {
        let 回合数 = 读u32(ctx.参数, "回合数", 1);
        let 单回合效用 = ctx.配置.hp_ref / 8.0;
        Uv输出::uv(计算pv(单回合效用, 回合数, ctx.配置))
    }
}

/// 充能：下回合伤害增加
pub struct 充能处理器;
impl Uv处理器 for 充能处理器 {
    fn 计算(&self, ctx: &Uv上下文) -> Uv输出 {
        let 回合数 = 读u32(ctx.参数, "回合数", 1);
        let 单回合效用 = ctx.edo * 0.5; // 假设 +50% 伤害
        Uv输出::uv(计算pv(单回合效用, 回合数, ctx.配置))
    }
}

/// 锁定：必中 + 伤害增加
pub struct 锁定处理器;
impl Uv处理器 for 锁定处理器 {
    fn 计算(&self, ctx: &Uv上下文) -> Uv输出 {
        let 回合数 = 读u32(ctx.参数, "回合数", 1);
        let 单回合效用 = ctx.edo * 0.2;
        Uv输出::uv(计算pv(单回合效用, 回合数, ctx.配置))
    }
}

/// 障壁：减伤
pub struct 障壁处理器;
impl Uv处理器 for 障壁处理器 {
    fn 计算(&self, ctx: &Uv上下文) -> Uv输出 {
        let 回合数 = 读u32(ctx.参数, "回合数", 1);
        let 比例 = 读f32(ctx.参数, "比例", 0.5);
        let 单回合效用 = ctx.配置.edo_opp * 比例;
        Uv输出::uv(计算pv(单回合效用, 回合数, ctx.配置))
    }
}

/// 复制：复制能力等级
pub struct 复制处理器;
impl Uv处理器 for 复制处理器 {
    fn 计算(&self, ctx: &Uv上下文) -> Uv输出 {
        let 回合数 = 读u32(ctx.参数, "回合数", 1);
        let 单回合效用 = ctx.edo * 0.3;
        Uv输出::uv(计算pv(单回合效用, 回合数, ctx.配置))
    }
}

/// 招架：招架 N 次攻击
pub struct 招架处理器;
impl Uv处理器 for 招架处理器 {
    fn 计算(&self, ctx: &Uv上下文) -> Uv输出 {
        let 次数 = 读u32(ctx.参数, "次数", 1);
        Uv输出::uv(ctx.配置.edo_opp * 次数 as f32)
    }
}

/// 免弱：免疫虚弱
pub struct 免弱处理器;
impl Uv处理器 for 免弱处理器 {
    fn 计算(&self, ctx: &Uv上下文) -> Uv输出 {
        let 回合数 = 读u32(ctx.参数, "回合数", 1);
        let e_虚弱增益 = 查询能力等级倍率(2) - 1.0;
        let p_被虚弱 = ctx.配置.p_低血;
        let 单回合效用 = ctx.edo * e_虚弱增益 * p_被虚弱;
        Uv输出::uv(计算pv(单回合效用, 回合数, ctx.配置))
    }
}

/// 抗损：抗损伤
pub struct 抗损处理器;
impl Uv处理器 for 抗损处理器 {
    fn 计算(&self, ctx: &Uv上下文) -> Uv输出 {
        let 回合数 = 读u32(ctx.参数, "回合数", 1);
        let 损伤de = ctx.配置.hp_ref / 8.0 * 计算pv(1.0, 3, ctx.配置);
        let p_被损伤 = ctx.配置.p_低血;
        let 单回合效用 = 损伤de * p_被损伤;
        Uv输出::uv(计算pv(单回合效用, 回合数, ctx.配置))
    }
}

/// 闪躲：闪避攻击
pub struct 闪躲处理器;
impl Uv处理器 for 闪躲处理器 {
    fn 计算(&self, ctx: &Uv上下文) -> Uv输出 {
        let 回合数 = 读u32(ctx.参数, "回合数", 1);
        let p_闪避 = 0.3;
        let 单回合效用 = p_闪避 * ctx.配置.edo_opp;
        Uv输出::uv(计算pv(单回合效用, 回合数, ctx.配置))
    }
}

/// 转置：交换属相
pub struct 转置处理器;
impl Uv处理器 for 转置处理器 {
    fn 计算(&self, ctx: &Uv上下文) -> Uv输出 {
        let 回合数 = 读u32(ctx.参数, "回合数", 1);
        let 单回合效用 = ctx.配置.edo_opp * 0.2;
        Uv输出::uv(计算pv(单回合效用, 回合数, ctx.配置))
    }
}

/// 镜像：复制属相
pub struct 镜像处理器;
impl Uv处理器 for 镜像处理器 {
    fn 计算(&self, ctx: &Uv上下文) -> Uv输出 {
        let 回合数 = 读u32(ctx.参数, "回合数", 1);
        let 单回合效用 = ctx.配置.edo_opp * 0.2;
        Uv输出::uv(计算pv(单回合效用, 回合数, ctx.配置))
    }
}

/// 瞄准：必然超常发挥（当前回合价值已在 EDO 中体现，仅计后续回合）
pub struct 瞄准处理器;
impl Uv处理器 for 瞄准处理器 {
    fn 计算(&self, ctx: &Uv上下文) -> Uv输出 {
        let 回合数 = 读u32(ctx.参数, "回合数", 1);
        let 增量倍率 = ctx.配置.超常发挥倍率
            - (1.0 + ctx.配置.超常发挥概率 * (ctx.配置.超常发挥倍率 - 1.0));
        let 后续pv = if 回合数 > 1 {
            计算pv(ctx.edo * 增量倍率, 回合数 - 1, ctx.配置)
        } else { 0.0 };
        Uv输出::uv(后续pv)
    }
}

/// 刺击：每回合扣敌方血
pub struct 刺击处理器;
impl Uv处理器 for 刺击处理器 {
    fn 计算(&self, ctx: &Uv上下文) -> Uv输出 {
        let 回合数 = 读u32(ctx.参数, "回合数", 1);
        let 数值 = readf32_or(ctx.参数, "数值", ctx.配置.hp_ref / 8.0);
        Uv输出::uv(计算pv(数值, 回合数, ctx.配置))
    }
}

// ── 特殊类（1 种）───────────────────────────────────────────────

/// 牺牲：自身 HP 归 0
pub struct 牺牲处理器;
impl Uv处理器 for 牺牲处理器 {
    fn 计算(&self, ctx: &Uv上下文) -> Uv输出 {
        Uv输出::rp(ctx.配置.hp_ref)
    }
}

/// 读取 f32 参数，若不存在则使用 fallback
fn readf32_or(参数: &toml::Value, 字段: &str, fallback: f32) -> f32 {
    参数.get(字段).and_then(|v| v.as_float()).map(|v| v as f32).unwrap_or(fallback)
}

// ════════════════════════════════════════════════════════════════
// 默认注册表
// ════════════════════════════════════════════════════════════════

/// 创建并注册所有 41 种内置效果处理器的注册表
pub fn 创建默认注册表() -> Uv注册表 {
    let mut 注册表 = Uv注册表::new();

    // ── 攻击修正（10 种）──
    注册表.注册("必中", Box::new(必中处理器));
    注册表.注册("速击", Box::new(速击处理器));
    注册表.注册("突袭", Box::new(突袭处理器));
    注册表.注册("随蓄", Box::new(随蓄处理器));
    注册表.注册("挣扎", Box::new(挣扎处理器));
    注册表.注册("士气", Box::new(士气处理器));
    注册表.注册("叠浪", Box::new(叠浪处理器));
    注册表.注册("连击", Box::new(连击处理器));
    注册表.注册("惩罚", Box::new(惩罚处理器));
    注册表.注册("随心", Box::new(随心处理器));

    // ── 伤害后（7 种）──
    注册表.注册("吸取", Box::new(吸取处理器));
    注册表.注册("舍身", Box::new(舍身处理器));
    注册表.注册("克制", Box::new(克制处理器));
    注册表.注册("仁慈", Box::new(仁慈处理器));
    注册表.注册("固伤", Box::new(固伤处理器));
    注册表.注册("扣挠", Box::new(扣挠处理器));
    注册表.注册("秒杀", Box::new(秒杀处理器));

    // ── 状态施加（8 种）──
    注册表.注册("解弱", Box::new(解弱处理器));
    注册表.注册("消强", Box::new(消强处理器));
    注册表.注册("强化", Box::new(强化处理器));
    注册表.注册("虚弱", Box::new(虚弱处理器));
    注册表.注册("折寿", Box::new(折寿处理器));
    注册表.注册("静心", Box::new(静心处理器));
    注册表.注册("治疗", Box::new(治疗处理器));
    注册表.注册("损伤", Box::new(损伤处理器));

    // ── 持续效果（15 种）──
    注册表.注册("荆棘", Box::new(荆棘处理器));
    注册表.注册("观察", Box::new(观察处理器));
    注册表.注册("缓疗", Box::new(缓疗处理器));
    注册表.注册("充能", Box::new(充能处理器));
    注册表.注册("锁定", Box::new(锁定处理器));
    注册表.注册("障壁", Box::new(障壁处理器));
    注册表.注册("复制", Box::new(复制处理器));
    注册表.注册("招架", Box::new(招架处理器));
    注册表.注册("免弱", Box::new(免弱处理器));
    注册表.注册("抗损", Box::new(抗损处理器));
    注册表.注册("闪躲", Box::new(闪躲处理器));
    注册表.注册("转置", Box::new(转置处理器));
    注册表.注册("镜像", Box::new(镜像处理器));
    注册表.注册("瞄准", Box::new(瞄准处理器));
    注册表.注册("刺击", Box::new(刺击处理器));

    // ── 特殊（1 种）──
    注册表.注册("牺牲", Box::new(牺牲处理器));

    注册表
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
        // EDO = 40 × 1.0 × 1.0 × 1.04 = 41.6, UI = 1
        // SPI = 41.6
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
        // 治疗 UV = 200 × 0.25 = 50, UI = 1 (净怒气=15+0-15=0)
        assert!(结果.spi > 0.0, "妙窍治疗应有正分, 实际 {}", 结果.spi);
    }

    #[test]
    fn 高怒气消耗增加UI() {
        let 低怒气 = 基线技巧();
        let 高怒气 = 技巧 { 怒气消耗: 35, ..基线技巧() };
        let 配置 = Spi配置::default();
        let r1 = 评估技巧(&低怒气, &配置);
        let r2 = 评估技巧(&高怒气, &配置);
        assert!(r1.ui < r2.ui, "高怒气应有更大 UI");
        assert!(r1.spi > r2.spi, "高怒气应有更低 SPI");
    }

    #[test]
    fn 互斥检测() {
        let 技巧 = 技巧 {
            id: 2, 名称: "矛盾".to_string(),
            类型: 技巧类型::攻法物理, 属相: None, 攻击性: 60,
            精准度: 精准度::数值(100), 怒气消耗: 20,
            作用: 作用 { 效果列表: vec![
                效果引用 { 效果类型: "突袭".to_string(), 参数: toml::Value::Table(Default::default()) },
                效果引用 { 效果类型: "随蓄".to_string(), 参数: toml::Value::Table(Default::default()) },
            ]},
        };
        let 结果 = 评估技巧(&技巧, &Spi配置::default());
        assert!(结果.设计缺陷, "突袭+随蓄应检测为设计缺陷");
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
        // 不应 panic
    }

    #[test]
    fn 连击倍增EDO() {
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
        // 连击 EDO = 25 × 1.0 × 2.0 × 1.04 = 52, 单击 EDO = 40 × 1.04 = 41.6
        assert!(r2.edo > r1.edo, "连击 EDO 应更高: {} vs {}", r2.edo, r1.edo);
    }

    #[test]
    fn 能力等级倍率表正确() {
        assert_eq!(查询能力等级倍率(0), 1.00);
        assert_eq!(查询能力等级倍率(1), 1.50);
        assert_eq!(查询能力等级倍率(6), 4.00);
        assert_eq!(查询能力等级倍率(-1), 0.80);
        assert_eq!(查询能力等级倍率(-6), 0.25);
        assert_eq!(查询能力等级倍率(10), 4.00); // clamp
        assert_eq!(查询能力等级倍率(-10), 0.25); // clamp
    }

    #[test]
    fn pv折现正确() {
        let 配置 = Spi配置::default();
        // T=3, δ=0.8: 0.8 + 0.64 + 0.512 = 1.952
        let pv = 计算pv(1.0, 5, &配置);
        assert!((pv - 1.952).abs() < 0.001, "PV 应为 1.952, 实际 {}", pv);
    }

    #[test]
    fn 自定义注册表扩展() {
        let mut 注册表 = 创建默认注册表();
        // 注册一个自定义效果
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
