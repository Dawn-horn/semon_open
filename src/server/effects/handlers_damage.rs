//! 伤害后效果处理器（7种）
//!
//! #3 吸取  #4 舍身  #5 克制  #15 仁慈
//! #18 固伤  #19 扣挠  #23 秒杀

use rand::Rng;
use crate::common::types::{效果处理器, 战斗时点, 战斗上下文, 管线控制流};

// ── 吸取（#3）────────────────────────────────────────────────
pub struct 吸取处理器;
impl 效果处理器 for 吸取处理器 {
    fn 关注时点(&self) -> 战斗时点 { 战斗时点::生命值扣减后 }
    fn 优先级(&self) -> i32 { 0 }
    fn 执行(&self, ctx: &mut 战斗上下文, 参数: &toml::Value) -> (Vec<String>, 管线控制流) {
        let 比例 = 参数.get("比例").and_then(|v| v.as_float()).unwrap_or(0.5) as f32;
        let 回复量 = (ctx.当前伤害 as f32 * 比例).floor() as u32;
        let 回复量 = 回复量.min(ctx.攻击方.最大生命值.saturating_sub(ctx.攻击方.当前生命值));
        ctx.攻击方.当前生命值 = (ctx.攻击方.当前生命值 + 回复量).min(ctx.攻击方.最大生命值);
        (vec![format!("吸取：回复 {}", 回复量)], 管线控制流::继续)
    }
}

// ── 舍身（#4）────────────────────────────────────────────────
pub struct 舍身处理器;
impl 效果处理器 for 舍身处理器 {
    fn 关注时点(&self) -> 战斗时点 { 战斗时点::生命值扣减后 }
    fn 优先级(&self) -> i32 { 1 }
    fn 执行(&self, ctx: &mut 战斗上下文, 参数: &toml::Value) -> (Vec<String>, 管线控制流) {
        let 比例 = 参数.get("比例").and_then(|v| v.as_float()).unwrap_or(0.5) as f32;
        let 自伤 = (ctx.当前伤害 as f32 * 比例).floor() as u32;
        ctx.攻击方.当前生命值 = ctx.攻击方.当前生命值.saturating_sub(自伤);
        (vec![format!("舍身：自伤 {}", 自伤)], 管线控制流::继续)
    }
}

// ── 克制（#5）────────────────────────────────────────────────
pub struct 克制处理器;
impl 效果处理器 for 克制处理器 {
    fn 关注时点(&self) -> 战斗时点 { 战斗时点::受击后 }
    fn 优先级(&self) -> i32 { 0 }
    fn 执行(&self, ctx: &mut 战斗上下文, 参数: &toml::Value) -> (Vec<String>, 管线控制流) {
        let 比例 = 参数.get("比例").and_then(|v| v.as_float()).unwrap_or(0.5) as f32;
        let 反伤 = (ctx.当前伤害 as f32 * 比例).floor() as u32;
        ctx.攻击方.当前生命值 = ctx.攻击方.当前生命值.saturating_sub(反伤);
        (vec![format!("克制：受到反伤 {}", 反伤)], 管线控制流::继续)
    }
}

// ── 仁慈（#15）───────────────────────────────────────────────
pub struct 仁慈处理器;
impl 效果处理器 for 仁慈处理器 {
    fn 关注时点(&self) -> 战斗时点 { 战斗时点::生命值扣减后 }
    fn 优先级(&self) -> i32 { 2 }
    fn 执行(&self, ctx: &mut 战斗上下文, _参数: &toml::Value) -> (Vec<String>, 管线控制流) {
        if ctx.防御方.当前生命值 == 0 && ctx.当前伤害 > 0 {
            ctx.防御方.当前生命值 = 1;
            (vec!["仁慈：保留1点生命值".to_string()], 管线控制流::继续)
        } else {
            (vec![], 管线控制流::继续)
        }
    }
}

// ── 固伤（#18）───────────────────────────────────────────────
pub struct 固伤处理器;
impl 效果处理器 for 固伤处理器 {
    fn 关注时点(&self) -> 战斗时点 { 战斗时点::生命值扣减后 }
    fn 优先级(&self) -> i32 { 3 }
    fn 执行(&self, ctx: &mut 战斗上下文, 参数: &toml::Value) -> (Vec<String>, 管线控制流) {
        let 数值 = 参数.get("数值").and_then(|v| v.as_integer()).unwrap_or(0) as u32;
        ctx.防御方.当前生命值 = ctx.防御方.当前生命值.saturating_sub(数值);
        (vec![format!("固伤：{}", 数值)], 管线控制流::继续)
    }
}

// ── 扣挠（#19）───────────────────────────────────────────────
pub struct 扣挠处理器;
impl 效果处理器 for 扣挠处理器 {
    fn 关注时点(&self) -> 战斗时点 { 战斗时点::生命值扣减后 }
    fn 优先级(&self) -> i32 { 4 }
    fn 执行(&self, ctx: &mut 战斗上下文, 参数: &toml::Value) -> (Vec<String>, 管线控制流) {
        let 比例 = 参数.get("比例").and_then(|v| v.as_float()).unwrap_or(0.25) as f32;
        let 伤害 = (ctx.防御方.当前生命值 as f32 * 比例).floor() as u32;
        let 伤害 = 伤害.max(1);
        ctx.防御方.当前生命值 = ctx.防御方.当前生命值.saturating_sub(伤害);
        (vec![format!("扣挠：{}", 伤害)], 管线控制流::继续)
    }
}

// ── 秒杀（#23）───────────────────────────────────────────────
pub struct 秒杀处理器;
impl 效果处理器 for 秒杀处理器 {
    fn 关注时点(&self) -> 战斗时点 { 战斗时点::命中判定后 }
    fn 优先级(&self) -> i32 { 0 }
    fn 执行(&self, ctx: &mut 战斗上下文, 参数: &toml::Value) -> (Vec<String>, 管线控制流) {
        let 概率 = 参数.get("概率").and_then(|v| v.as_float()).unwrap_or(0.0) as f32;
        if rand::thread_rng().gen_range(0.0f32..1.0f32) < 概率 {
            ctx.防御方.当前生命值 = 0;
            (vec!["秒杀触发".to_string()], 管线控制流::继续)
        } else {
            (vec![], 管线控制流::继续)
        }
    }
}
