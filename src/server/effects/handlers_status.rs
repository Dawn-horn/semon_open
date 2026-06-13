//! 状态施加类效果处理器（8种）
//!
//! #11 解弱  #12 消强  #13 强化  #14 虚弱
//! #24 折寿  #25 静心  #26 治疗  #17 损伤

use rand::Rng;
use crate::common::types::{效果处理器, 战斗时点, 战斗上下文, 损伤状态类型, 管线控制流};

// ── 解弱（#11）───────────────────────────────────────────────
pub struct 解弱处理器;
impl 效果处理器 for 解弱处理器 {
    fn 关注时点(&self) -> 战斗时点 { 战斗时点::技巧效果结算时 }
    fn 优先级(&self) -> i32 { 0 }
    fn 执行(&self, ctx: &mut 战斗上下文, 参数: &toml::Value) -> (Vec<String>, 管线控制流) {
        let 目标 = 参数.get("目标").and_then(|v| v.as_str()).unwrap_or("对方");
        let 快照 = if 目标 == "自身" { &mut *ctx.攻击方 } else { &mut *ctx.防御方 };
        let 能力列表: Vec<String> = 参数.get("能力列表")
            .and_then(|v| v.as_array())
            .map(|arr| arr.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect())
            .unwrap_or_else(|| 快照.能力等级表.keys().cloned().collect());
        for 能力 in &能力列表 {
            let 当前 = 快照.能力等级表.get(能力).copied().unwrap_or(0);
            if 当前 < 0 {
                快照.能力等级表.insert(能力.clone(), 0);
            }
        }
        (vec!["解弱".to_string()], 管线控制流::继续)
    }
}

// ── 消强（#12）───────────────────────────────────────────────
pub struct 消强处理器;
impl 效果处理器 for 消强处理器 {
    fn 关注时点(&self) -> 战斗时点 { 战斗时点::技巧效果结算时 }
    fn 优先级(&self) -> i32 { 1 }
    fn 执行(&self, ctx: &mut 战斗上下文, 参数: &toml::Value) -> (Vec<String>, 管线控制流) {
        let 目标 = 参数.get("目标").and_then(|v| v.as_str()).unwrap_or("对方");
        let 快照 = if 目标 == "自身" { &mut *ctx.攻击方 } else { &mut *ctx.防御方 };
        let 能力列表: Vec<String> = 参数.get("能力列表")
            .and_then(|v| v.as_array())
            .map(|arr| arr.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect())
            .unwrap_or_else(|| 快照.能力等级表.keys().cloned().collect());
        for 能力 in &能力列表 {
            let 当前 = 快照.能力等级表.get(能力).copied().unwrap_or(0);
            if 当前 > 0 {
                快照.能力等级表.insert(能力.clone(), 0);
            }
        }
        (vec!["消强".to_string()], 管线控制流::继续)
    }
}

// ── 强化（#13）───────────────────────────────────────────────
pub struct 强化处理器;
impl 效果处理器 for 强化处理器 {
    fn 关注时点(&self) -> 战斗时点 { 战斗时点::技巧效果结算时 }
    fn 优先级(&self) -> i32 { 2 }
    fn 执行(&self, ctx: &mut 战斗上下文, 参数: &toml::Value) -> (Vec<String>, 管线控制流) {
        let 概率 = 参数.get("概率").and_then(|v| v.as_float()).unwrap_or(1.0) as f32;
        if rand::thread_rng().gen_range(0.0f32..1.0f32) >= 概率 {
            return (vec![], 管线控制流::继续);
        }
        let 目标 = 参数.get("目标").and_then(|v| v.as_str()).unwrap_or("自身");
        let 快照 = if 目标 == "自身" { &mut *ctx.攻击方 } else { &mut *ctx.防御方 };
        let 能力列表: Vec<String> = 参数.get("能力列表")
            .and_then(|v| v.as_array())
            .map(|arr| arr.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect())
            .unwrap_or_default();
        let 等级列表: Vec<i32> = 参数.get("等级列表")
            .and_then(|v| v.as_array())
            .map(|arr| arr.iter().filter_map(|v| v.as_integer().map(|n| n as i32)).collect())
            .unwrap_or_default();
        for (i, 能力) in 能力列表.iter().enumerate() {
            let 变化 = 等级列表.get(i).copied().unwrap_or(1);
            let 当前 = 快照.能力等级表.get(能力).copied().unwrap_or(0);
            let 新等级 = (当前 + 变化).clamp(-6, 6);
            快照.能力等级表.insert(能力.clone(), 新等级);
        }
        (vec!["强化".to_string()], 管线控制流::继续)
    }
}

// ── 虚弱（#14）───────────────────────────────────────────────
pub struct 虚弱处理器;
impl 效果处理器 for 虚弱处理器 {
    fn 关注时点(&self) -> 战斗时点 { 战斗时点::技巧效果结算时 }
    fn 优先级(&self) -> i32 { 3 }
    fn 执行(&self, ctx: &mut 战斗上下文, 参数: &toml::Value) -> (Vec<String>, 管线控制流) {
        let 概率 = 参数.get("概率").and_then(|v| v.as_float()).unwrap_or(1.0) as f32;
        if rand::thread_rng().gen_range(0.0f32..1.0f32) >= 概率 {
            return (vec![], 管线控制流::继续);
        }
        let 目标 = 参数.get("目标").and_then(|v| v.as_str()).unwrap_or("对方");
        let 快照 = if 目标 == "自身" { &mut *ctx.攻击方 } else { &mut *ctx.防御方 };
        // 检查免弱持续效果
        if Self::查询持续效果_字符串(快照, "免弱").is_some() {
            return (vec!["虚弱被免弱抵挡".to_string()], 管线控制流::继续);
        }
        let 能力列表: Vec<String> = 参数.get("能力列表")
            .and_then(|v| v.as_array())
            .map(|arr| arr.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect())
            .unwrap_or_default();
        let 等级列表: Vec<i32> = 参数.get("等级列表")
            .and_then(|v| v.as_array())
            .map(|arr| arr.iter().filter_map(|v| v.as_integer().map(|n| n as i32)).collect())
            .unwrap_or_default();
        for (i, 能力) in 能力列表.iter().enumerate() {
            let 变化 = 等级列表.get(i).copied().unwrap_or(1);
            let 当前 = 快照.能力等级表.get(能力).copied().unwrap_or(0);
            let 新等级 = (当前 - 变化).clamp(-6, 6);
            快照.能力等级表.insert(能力.clone(), 新等级);
        }
        (vec!["虚弱".to_string()], 管线控制流::继续)
    }
}

impl 虚弱处理器 {
    fn 查询持续效果_字符串<'a>(快照: &'a crate::common::types::战斗生灵快照, 类型: &str) -> Option<&'a crate::common::types::持续效果> {
        快照.持续效果列表.iter().find(|e| e.效果类型 == 类型)
    }
}

// ── 折寿（#24）───────────────────────────────────────────────
pub struct 折寿处理器;
impl 效果处理器 for 折寿处理器 {
    fn 关注时点(&self) -> 战斗时点 { 战斗时点::技巧效果结算时 }
    fn 优先级(&self) -> i32 { 4 }
    fn 执行(&self, ctx: &mut 战斗上下文, 参数: &toml::Value) -> (Vec<String>, 管线控制流) {
        let 目标 = 参数.get("目标").and_then(|v| v.as_str()).unwrap_or("对方");
        let 数值 = 参数.get("数值").and_then(|v| v.as_integer()).unwrap_or(0) as u32;
        let 快照 = if 目标 == "自身" { &mut *ctx.攻击方 } else { &mut *ctx.防御方 };
        快照.最大生命值 = 快照.最大生命值.saturating_sub(数值).max(1);
        快照.当前生命值 = 快照.当前生命值.min(快照.最大生命值);
        (vec![format!("折寿：最大HP-{}", 数值)], 管线控制流::继续)
    }
}

// ── 静心（#25）───────────────────────────────────────────────
pub struct 静心处理器;
impl 效果处理器 for 静心处理器 {
    fn 关注时点(&self) -> 战斗时点 { 战斗时点::技巧效果结算时 }
    fn 优先级(&self) -> i32 { 5 }
    fn 执行(&self, ctx: &mut 战斗上下文, 参数: &toml::Value) -> (Vec<String>, 管线控制流) {
        let 目标 = 参数.get("目标").and_then(|v| v.as_str()).unwrap_or("对方");
        let 数值 = 参数.get("数值").and_then(|v| v.as_integer()).unwrap_or(0) as u32;
        let 快照 = if 目标 == "自身" { &mut *ctx.攻击方 } else { &mut *ctx.防御方 };
        快照.当前怒气值 = 快照.当前怒气值.saturating_sub(数值);
        (vec![format!("静心：怒气-{}", 数值)], 管线控制流::继续)
    }
}

// ── 治疗（#26）───────────────────────────────────────────────
pub struct 治疗处理器;
impl 效果处理器 for 治疗处理器 {
    fn 关注时点(&self) -> 战斗时点 { 战斗时点::技巧效果结算时 }
    fn 优先级(&self) -> i32 { 6 }
    fn 执行(&self, ctx: &mut 战斗上下文, 参数: &toml::Value) -> (Vec<String>, 管线控制流) {
        let 比例 = 参数.get("比例").and_then(|v| v.as_float()).unwrap_or(0.25) as f32;
        let 回复量 = (ctx.攻击方.最大生命值 as f32 * 比例).floor() as u32;
        ctx.攻击方.当前生命值 = (ctx.攻击方.当前生命值 + 回复量).min(ctx.攻击方.最大生命值);
        (vec![format!("治疗：回复 {}", 回复量)], 管线控制流::继续)
    }
}

// ── 损伤（#17）───────────────────────────────────────────────
pub struct 损伤处理器;
impl 效果处理器 for 损伤处理器 {
    fn 关注时点(&self) -> 战斗时点 { 战斗时点::损伤值积累时 }
    fn 优先级(&self) -> i32 { 0 }
    fn 执行(&self, ctx: &mut 战斗上下文, 参数: &toml::Value) -> (Vec<String>, 管线控制流) {
        let 目标 = 参数.get("目标").and_then(|v| v.as_str()).unwrap_or("对方");
        let 数值 = 参数.get("数值").and_then(|v| v.as_integer()).unwrap_or(0) as u32;
        let 损伤类型字符串 = 参数.get("损伤类型").and_then(|v| v.as_str()).unwrap_or("");
        let 快照 = if 目标 == "自身" { &mut *ctx.攻击方 } else { &mut *ctx.防御方 };

        if let Some(损伤类型) = Self::字符串转损伤类型(损伤类型字符串) {
            // 重症BUFF存在时不增加同类型损伤值
            if 快照.重症状态表.contains_key(&损伤类型) {
                return (vec!["损伤被重症阻挡".to_string()], 管线控制流::继续);
            }
            let 当前 = 快照.损伤值表.get(&损伤类型).copied().unwrap_or(0);
            let 新值 = (当前 + 数值).min(crate::common::types::重症阈值);
            快照.损伤值表.insert(损伤类型, 新值);
            (vec![format!("损伤值+{}", 数值)], 管线控制流::继续)
        } else {
            (vec![], 管线控制流::继续)
        }
    }
}

impl 损伤处理器 {
    fn 字符串转损伤类型(s: &str) -> Option<损伤状态类型> {
        match s {
            "渗蚀" => Some(损伤状态类型::渗蚀),
            "眠靡" => Some(损伤状态类型::眠靡),
            "霜凝" => Some(损伤状态类型::霜凝),
            "烬焰" => Some(损伤状态类型::烬焰),
            "痹滞" => Some(损伤状态类型::痹滞),
            _ => None,
        }
    }
}
