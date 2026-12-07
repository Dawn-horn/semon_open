//! 攻击修正类效果处理器（10种）
//!
//! #1 必中  #2 速击  #9 突袭  #10 后发
//! #7 挣扎  #8 士气  #16 叠浪  #20 连击
//! #22 惩罚  #41 随心

use rand::Rng;
use crate::common::types::{效果处理器, 战斗时点, 战斗上下文, 管线控制流};

// ── 必中（#1）────────────────────────────────────────────────
pub struct 必中处理器;
impl 效果处理器 for 必中处理器 {
    fn 关注时点(&self) -> 战斗时点 { 战斗时点::命中判定前 }
    fn 优先级(&self) -> i32 { 0 }
    fn 执行(&self, _ctx: &mut 战斗上下文, _参数: &toml::Value) -> (Vec<String>, 管线控制流) {
        // 效果：标记为必中，在命中判定阶段跳过精准度检查
        (vec!["必中".to_string()], 管线控制流::继续)
    }
}

// ── 速击（#2）────────────────────────────────────────────────
pub struct 速击处理器;
impl 效果处理器 for 速击处理器 {
    fn 关注时点(&self) -> 战斗时点 { 战斗时点::先后手判定前 }
    fn 优先级(&self) -> i32 { 0 }
    fn 执行(&self, ctx: &mut 战斗上下文, 参数: &toml::Value) -> (Vec<String>, 管线控制流) {
        let 等级变化 = 参数.get("等级").and_then(|v| v.as_integer()).unwrap_or(1) as i32;
        let 当前等级 = ctx.攻击方.能力等级表.get("敏捷").copied().unwrap_or(0);
        let 新等级 = (当前等级 + 等级变化).clamp(-6, 6);
        ctx.攻击方.能力等级表.insert("敏捷".to_string(), 新等级);
        (vec![format!("速击：敏捷等级 {}", 新等级)], 管线控制流::继续)
    }
}

// ── 突袭（#9）────────────────────────────────────────────────
pub struct 突袭处理器;
impl 效果处理器 for 突袭处理器 {
    fn 关注时点(&self) -> 战斗时点 { 战斗时点::伤害计算前 }
    fn 优先级(&self) -> i32 { 2 }
    fn 执行(&self, ctx: &mut 战斗上下文, _参数: &toml::Value) -> (Vec<String>, 管线控制流) {
        if ctx.是否先出手 {
            ctx.当前伤害 = ctx.当前伤害.saturating_mul(2);
            (vec!["突袭：攻击性×2".to_string()], 管线控制流::继续)
        } else {
            (vec![], 管线控制流::继续)
        }
    }
}

// ── 后发（#10）───────────────────────────────────────────────
pub struct 后发处理器;
impl 效果处理器 for 后发处理器 {
    fn 关注时点(&self) -> 战斗时点 { 战斗时点::伤害计算前 }
    fn 优先级(&self) -> i32 { 3 }
    fn 执行(&self, ctx: &mut 战斗上下文, _参数: &toml::Value) -> (Vec<String>, 管线控制流) {
        if !ctx.是否先出手 {
            ctx.当前伤害 = ctx.当前伤害.saturating_mul(2);
            (vec!["后发：攻击性×2".to_string()], 管线控制流::继续)
        } else {
            (vec![], 管线控制流::继续)
        }
    }
}

// ── 挣扎（#7）────────────────────────────────────────────────
pub struct 挣扎处理器;
impl 效果处理器 for 挣扎处理器 {
    fn 关注时点(&self) -> 战斗时点 { 战斗时点::伤害计算前 }
    fn 优先级(&self) -> i32 { 0 }
    fn 执行(&self, ctx: &mut 战斗上下文, 参数: &toml::Value) -> (Vec<String>, 管线控制流) {
        let 阈值 = 参数.get("阈值").and_then(|v| v.as_float()).unwrap_or(0.5) as f32;
        let hp比例 = ctx.攻击方.当前生命值 as f32 / ctx.攻击方.最大生命值.max(1) as f32;
        if hp比例 < 阈值 {
            ctx.当前伤害 = ctx.当前伤害.saturating_mul(2);
            (vec!["挣扎：攻击性×2".to_string()], 管线控制流::继续)
        } else {
            (vec![], 管线控制流::继续)
        }
    }
}

// ── 士气（#8）────────────────────────────────────────────────
pub struct 士气处理器;
impl 效果处理器 for 士气处理器 {
    fn 关注时点(&self) -> 战斗时点 { 战斗时点::伤害计算前 }
    fn 优先级(&self) -> i32 { 1 }
    fn 执行(&self, ctx: &mut 战斗上下文, 参数: &toml::Value) -> (Vec<String>, 管线控制流) {
        let 阈值 = 参数.get("阈值").and_then(|v| v.as_float()).unwrap_or(0.5) as f32;
        let hp比例 = ctx.防御方.当前生命值 as f32 / ctx.防御方.最大生命值.max(1) as f32;
        if hp比例 < 阈值 {
            ctx.当前伤害 = ctx.当前伤害.saturating_mul(2);
            (vec!["士气：攻击性×2".to_string()], 管线控制流::继续)
        } else {
            (vec![], 管线控制流::继续)
        }
    }
}

// ── 叠浪（#16）───────────────────────────────────────────────
pub struct 叠浪处理器;
impl 效果处理器 for 叠浪处理器 {
    fn 关注时点(&self) -> 战斗时点 { 战斗时点::伤害计算前 }
    fn 优先级(&self) -> i32 { 4 }
    fn 执行(&self, ctx: &mut 战斗上下文, 参数: &toml::Value) -> (Vec<String>, 管线控制流) {
        let 增量 = 参数.get("增量").and_then(|v| v.as_integer()).unwrap_or(10) as u32;
        let 上限 = 参数.get("上限").and_then(|v| v.as_integer()).unwrap_or(5) as u32;
        let 技巧id = ctx.当前技巧.map(|t| t.id).unwrap_or(0);
        let 次数 = ctx.攻击方.连击计数表.get(&技巧id).copied().unwrap_or(0);
        let 叠加次数 = 次数.min(上限);
        ctx.当前伤害 = ctx.当前伤害.saturating_add(增量.saturating_mul(叠加次数));
        ctx.攻击方.连击计数表.insert(技巧id, 次数 + 1);
        (vec![format!("叠浪：攻击性+{}", 增量 * 叠加次数)], 管线控制流::继续)
    }
}

// ── 连击（#20）───────────────────────────────────────────────
pub struct 连击处理器;
impl 效果处理器 for 连击处理器 {
    fn 关注时点(&self) -> 战斗时点 { 战斗时点::技巧使用宣告时 }
    fn 优先级(&self) -> i32 { 0 }
    fn 执行(&self, _ctx: &mut 战斗上下文, 参数: &toml::Value) -> (Vec<String>, 管线控制流) {
        let 次数 = 参数.get("次数").and_then(|v| v.as_integer()).unwrap_or(2);
        // 连击效果在管线层处理：技巧使用宣告时记录重复次数
        let 次数 = 次数.max(2) as u32;
        (vec![format!("连击：重复攻击{}次", 次数)], 管线控制流::继续)
    }
}

// ── 惩罚（#22）───────────────────────────────────────────────
pub struct 惩罚处理器;
impl 效果处理器 for 惩罚处理器 {
    fn 关注时点(&self) -> 战斗时点 { 战斗时点::伤害计算前 }
    fn 优先级(&self) -> i32 { 5 }
    fn 执行(&self, ctx: &mut 战斗上下文, _参数: &toml::Value) -> (Vec<String>, 管线控制流) {
        let 正等级之和: i32 = ctx.防御方.能力等级表.values()
            .filter(|&&v| v > 0)
            .sum();
        ctx.当前伤害 = ctx.当前伤害.saturating_add((5 * 正等级之和) as u32);
        (vec![format!("惩罚：攻击性+{}", 5 * 正等级之和)], 管线控制流::继续)
    }
}

// ── 随心（#41）───────────────────────────────────────────────
pub struct 随心处理器;
impl 效果处理器 for 随心处理器 {
    fn 关注时点(&self) -> 战斗时点 { 战斗时点::伤害计算前 }
    fn 优先级(&self) -> i32 { 6 }
    fn 执行(&self, ctx: &mut 战斗上下文, 参数: &toml::Value) -> (Vec<String>, 管线控制流) {
        let 最小值 = 参数.get("最小值").and_then(|v| v.as_integer()).unwrap_or(0) as u32;
        let 最大值 = 参数.get("最大值").and_then(|v| v.as_integer()).unwrap_or(100) as u32;
        if 最大值 >= 最小值 {
            ctx.当前伤害 = rand::thread_rng().gen_range(最小值..=最大值);
            (vec![format!("随心：攻击性={}", ctx.当前伤害)], 管线控制流::继续)
        } else {
            (vec![], 管线控制流::继续)
        }
    }
}
