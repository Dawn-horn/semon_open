//! UV 处理器核心 —— trait、输出、上下文、注册表、辅助函数
//!
//! 效果评分系统的基础设施。每种效果实现 `Uv处理器` trait，
//! 通过 `Uv注册表` 注册后可被技巧评分引擎调用。

use std::collections::HashMap;
use crate::common::types::技巧;
use super::Spi配置;

// ════════════════════════════════════════════════════════════════
// Uv处理器 trait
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

// ════════════════════════════════════════════════════════════════
// UV 计算输出
// ════════════════════════════════════════════════════════════════

/// UV 计算输出
#[derive(Debug, Clone, Default)]
pub struct Uv输出 {
    /// 效用值（等效伤害，正值=有益，负值=有害）
    pub uv: f32,
    /// 风险惩罚（舍身/折寿/牺牲等自伤）
    pub rp: f32,
    /// 伤害修正乘数（突袭/后发/连击等，默认 1.0 表示不影响 EDO）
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

// ════════════════════════════════════════════════════════════════
// UV 计算上下文
// ════════════════════════════════════════════════════════════════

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
        super::registry::创建默认注册表()
    }
}

// ════════════════════════════════════════════════════════════════
// 公共辅助函数
// ════════════════════════════════════════════════════════════════

/// 能力等级 → 倍率查询表（用于强化/虚弱等估值）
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

// ════════════════════════════════════════════════════════════════
// 参数读取辅助函数（模块内可见）
// ════════════════════════════════════════════════════════════════

pub(super) fn 读f32(参数: &toml::Value, 字段: &str, 默认值: f32) -> f32 {
    参数.get(字段).and_then(|v| v.as_float()).map(|v| v as f32).unwrap_or(默认值)
}

pub(super) fn 读i32(参数: &toml::Value, 字段: &str, 默认值: i32) -> i32 {
    参数.get(字段).and_then(|v| v.as_integer()).map(|v| v as i32).unwrap_or(默认值)
}

pub(super) fn 读u32(参数: &toml::Value, 字段: &str, 默认值: u32) -> u32 {
    参数.get(字段).and_then(|v| v.as_integer()).map(|v| v as u32).unwrap_or(默认值)
}

pub(super) fn 读str(参数: &toml::Value, 字段: &str, 默认值: &str) -> String {
    参数.get(字段).and_then(|v| v.as_str()).map(|s| s.to_string()).unwrap_or_else(|| 默认值.to_string())
}

pub(super) fn 读str数组(参数: &toml::Value, 字段: &str) -> Vec<String> {
    参数.get(字段)
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect())
        .unwrap_or_default()
}

pub(super) fn 读i32数组(参数: &toml::Value, 字段: &str) -> Vec<i32> {
    参数.get(字段)
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter_map(|v| v.as_integer().map(|n| n as i32)).collect())
        .unwrap_or_default()
}

/// 读取 f32 参数，若不存在则使用 fallback
pub(super) fn readf32_or(参数: &toml::Value, 字段: &str, fallback: f32) -> f32 {
    参数.get(字段).and_then(|v| v.as_float()).map(|v| v as f32).unwrap_or(fallback)
}
