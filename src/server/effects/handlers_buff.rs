//! 持续效果处理器（15种）
//!
//! #6 荆棘  #21 观察  #27 缓疗  #28 充能  #29 锁定
//! #30 障壁  #31 复制  #32 招架  #33 免弱  #34 抗损
//! #35 闪躲  #36 转置  #37 镜像  #38 瞄准  #40 刺击
//!
//! 注意：持续效果处理器在「技巧使用」当场注册标记到战斗生灵快照，
//! 后续在对应的时点（如受击后、回合结束时）由注册表自动触发。
//! 本文件的处理器只负责「注册标记」这一步。

use crate::common::types::{效果处理器, 战斗时点, 战斗上下文, 战斗生灵快照, 持续效果, 管线控制流};

// ── 辅助：注册持续效果标记 ──────────────────────────────────
fn 注册标记(快照: &mut 战斗生灵快照, 效果类型: &str, 回合数: u32, 参数: toml::Value) {
    let 效果 = 持续效果 {
        效果类型: 效果类型.to_string(),
        剩余回合数: 回合数,
        参数,
    };
    // 移除同类型旧效果
    快照.持续效果列表.retain(|e| e.效果类型 != 效果类型);
    快照.持续效果列表.push(效果);
}

// ── 荆棘（#6）────────────────────────────────────────────────
pub struct 荆棘处理器;
impl 效果处理器 for 荆棘处理器 {
    fn 关注时点(&self) -> 战斗时点 { 战斗时点::受击后 }
    fn 优先级(&self) -> i32 { 1 }
    fn 执行(&self, ctx: &mut 战斗上下文, 参数: &toml::Value) -> (Vec<String>, 管线控制流) {
        let 回合数 = 参数.get("回合数").and_then(|v| v.as_integer()).unwrap_or(1) as u32;
        注册标记(ctx.攻击方, "荆棘", 回合数, 参数.clone());
        (vec![format!("荆棘：{}回合", 回合数)], 管线控制流::继续)
    }
}

// ── 观察（#21）───────────────────────────────────────────────
pub struct 观察处理器;
impl 效果处理器 for 观察处理器 {
    fn 关注时点(&self) -> 战斗时点 { 战斗时点::回合结束时 }
    fn 优先级(&self) -> i32 { 0 }
    fn 执行(&self, ctx: &mut 战斗上下文, 参数: &toml::Value) -> (Vec<String>, 管线控制流) {
        let 回合数 = 参数.get("回合数").and_then(|v| v.as_integer()).unwrap_or(1) as u32;
        注册标记(ctx.攻击方, "观察", 回合数, 参数.clone());
        (vec![format!("观察：{}回合", 回合数)], 管线控制流::继续)
    }
}

// ── 缓疗（#27）───────────────────────────────────────────────
pub struct 缓疗处理器;
impl 效果处理器 for 缓疗处理器 {
    fn 关注时点(&self) -> 战斗时点 { 战斗时点::回合结束时 }
    fn 优先级(&self) -> i32 { 1 }
    fn 执行(&self, ctx: &mut 战斗上下文, 参数: &toml::Value) -> (Vec<String>, 管线控制流) {
        let 回合数 = 参数.get("回合数").and_then(|v| v.as_integer()).unwrap_or(1) as u32;
        注册标记(ctx.攻击方, "缓疗", 回合数, 参数.clone());
        (vec![format!("缓疗：{}回合", 回合数)], 管线控制流::继续)
    }
}

// ── 充能（#28）───────────────────────────────────────────────
pub struct 充能处理器;
impl 效果处理器 for 充能处理器 {
    fn 关注时点(&self) -> 战斗时点 { 战斗时点::伤害计算前 }
    fn 优先级(&self) -> i32 { 7 }
    fn 执行(&self, ctx: &mut 战斗上下文, 参数: &toml::Value) -> (Vec<String>, 管线控制流) {
        let 回合数 = 参数.get("回合数").and_then(|v| v.as_integer()).unwrap_or(1) as u32;
        注册标记(ctx.攻击方, "充能", 回合数, 参数.clone());
        (vec![format!("充能：{}回合", 回合数)], 管线控制流::继续)
    }
}

// ── 锁定（#29）───────────────────────────────────────────────
pub struct 锁定处理器;
impl 效果处理器 for 锁定处理器 {
    fn 关注时点(&self) -> 战斗时点 { 战斗时点::伤害计算前 }
    fn 优先级(&self) -> i32 { 8 }
    fn 执行(&self, ctx: &mut 战斗上下文, 参数: &toml::Value) -> (Vec<String>, 管线控制流) {
        let 回合数 = 参数.get("回合数").and_then(|v| v.as_integer()).unwrap_or(1) as u32;
        注册标记(ctx.攻击方, "锁定", 回合数, 参数.clone());
        (vec![format!("锁定：{}回合", 回合数)], 管线控制流::继续)
    }
}

// ── 障壁（#30）───────────────────────────────────────────────
pub struct 障壁处理器;
impl 效果处理器 for 障壁处理器 {
    fn 关注时点(&self) -> 战斗时点 { 战斗时点::伤害计算前 }
    fn 优先级(&self) -> i32 { 9 }
    fn 执行(&self, ctx: &mut 战斗上下文, 参数: &toml::Value) -> (Vec<String>, 管线控制流) {
        let 回合数 = 参数.get("回合数").and_then(|v| v.as_integer()).unwrap_or(1) as u32;
        let 目标 = 参数.get("目标").and_then(|v| v.as_str()).unwrap_or("自身");
        let 快照 = if 目标 == "自身" { &mut *ctx.攻击方 } else { &mut *ctx.防御方 };
        注册标记(快照, "障壁", 回合数, 参数.clone());
        (vec![format!("障壁：{}回合", 回合数)], 管线控制流::继续)
    }
}

// ── 复制（#31）───────────────────────────────────────────────
pub struct 复制处理器;
impl 效果处理器 for 复制处理器 {
    fn 关注时点(&self) -> 战斗时点 { 战斗时点::先后手判定后 }
    fn 优先级(&self) -> i32 { 3 }
    fn 执行(&self, ctx: &mut 战斗上下文, 参数: &toml::Value) -> (Vec<String>, 管线控制流) {
        let 回合数 = 参数.get("回合数").and_then(|v| v.as_integer()).unwrap_or(1) as u32;
        注册标记(ctx.攻击方, "复制", 回合数, 参数.clone());
        (vec![format!("复制：{}回合", 回合数)], 管线控制流::继续)
    }
}

// ── 招架（#32）───────────────────────────────────────────────
pub struct 招架处理器;
impl 效果处理器 for 招架处理器 {
    fn 关注时点(&self) -> 战斗时点 { 战斗时点::伤害计算后 }
    fn 优先级(&self) -> i32 { 5 }
    fn 执行(&self, ctx: &mut 战斗上下文, 参数: &toml::Value) -> (Vec<String>, 管线控制流) {
        let 次数 = 参数.get("次数").and_then(|v| v.as_integer()).unwrap_or(1) as u32;
        注册标记(ctx.防御方, "招架", 次数, 参数.clone());
        (vec![format!("招架：{}次", 次数)], 管线控制流::继续)
    }
}

// ── 免弱（#33）───────────────────────────────────────────────
pub struct 免弱处理器;
impl 效果处理器 for 免弱处理器 {
    fn 关注时点(&self) -> 战斗时点 { 战斗时点::技巧效果结算时 }
    fn 优先级(&self) -> i32 { -1 }
    fn 执行(&self, ctx: &mut 战斗上下文, 参数: &toml::Value) -> (Vec<String>, 管线控制流) {
        let 回合数 = 参数.get("回合数").and_then(|v| v.as_integer()).unwrap_or(1) as u32;
        注册标记(ctx.攻击方, "免弱", 回合数, 参数.clone());
        (vec![format!("免弱：{}回合", 回合数)], 管线控制流::继续)
    }
}

// ── 抗损（#34）───────────────────────────────────────────────
pub struct 抗损处理器;
impl 效果处理器 for 抗损处理器 {
    fn 关注时点(&self) -> 战斗时点 { 战斗时点::损伤值积累前 }
    fn 优先级(&self) -> i32 { -1 }
    fn 执行(&self, ctx: &mut 战斗上下文, 参数: &toml::Value) -> (Vec<String>, 管线控制流) {
        let 回合数 = 参数.get("回合数").and_then(|v| v.as_integer()).unwrap_or(1) as u32;
        注册标记(ctx.防御方, "抗损", 回合数, 参数.clone());
        (vec![format!("抗损：{}回合", 回合数)], 管线控制流::继续)
    }
}

// ── 闪躲（#35）───────────────────────────────────────────────
pub struct 闪躲处理器;
impl 效果处理器 for 闪躲处理器 {
    fn 关注时点(&self) -> 战斗时点 { 战斗时点::命中判定前 }
    fn 优先级(&self) -> i32 { 1 }
    fn 执行(&self, ctx: &mut 战斗上下文, 参数: &toml::Value) -> (Vec<String>, 管线控制流) {
        let 回合数 = 参数.get("回合数").and_then(|v| v.as_integer()).unwrap_or(1) as u32;
        注册标记(ctx.防御方, "闪躲", 回合数, 参数.clone());
        (vec![format!("闪躲：{}回合", 回合数)], 管线控制流::继续)
    }
}

// ── 转置（#36）───────────────────────────────────────────────
pub struct 转置处理器;
impl 效果处理器 for 转置处理器 {
    fn 关注时点(&self) -> 战斗时点 { 战斗时点::先后手判定后 }
    fn 优先级(&self) -> i32 { 4 }
    fn 执行(&self, ctx: &mut 战斗上下文, 参数: &toml::Value) -> (Vec<String>, 管线控制流) {
        let 回合数 = 参数.get("回合数").and_then(|v| v.as_integer()).unwrap_or(1) as u32;
        // 立即交换属相
        std::mem::swap(&mut ctx.攻击方.属相, &mut ctx.防御方.属相);
        注册标记(ctx.攻击方, "转置", 回合数, 参数.clone());
        (vec![format!("转置：交换属相 {}回合", 回合数)], 管线控制流::继续)
    }
}

// ── 镜像（#37）───────────────────────────────────────────────
pub struct 镜像处理器;
impl 效果处理器 for 镜像处理器 {
    fn 关注时点(&self) -> 战斗时点 { 战斗时点::先后手判定后 }
    fn 优先级(&self) -> i32 { 5 }
    fn 执行(&self, ctx: &mut 战斗上下文, 参数: &toml::Value) -> (Vec<String>, 管线控制流) {
        let 回合数 = 参数.get("回合数").and_then(|v| v.as_integer()).unwrap_or(1) as u32;
        let 防御方属相 = ctx.防御方.属相.clone();
        ctx.攻击方.属相 = 防御方属相;
        注册标记(ctx.攻击方, "镜像", 回合数, 参数.clone());
        (vec![format!("镜像：{}回合", 回合数)], 管线控制流::继续)
    }
}

// ── 瞄准（#38）───────────────────────────────────────────────
pub struct 瞄准处理器;
impl 效果处理器 for 瞄准处理器 {
    fn 关注时点(&self) -> 战斗时点 { 战斗时点::命中判定前 }
    fn 优先级(&self) -> i32 { 2 }
    fn 执行(&self, ctx: &mut 战斗上下文, 参数: &toml::Value) -> (Vec<String>, 管线控制流) {
        let 回合数 = 参数.get("回合数").and_then(|v| v.as_integer()).unwrap_or(1) as u32;
        注册标记(ctx.攻击方, "瞄准", 回合数, 参数.clone());
        (vec![format!("瞄准：{}回合", 回合数)], 管线控制流::继续)
    }
}

// ── 刺击（#40）───────────────────────────────────────────────
pub struct 刺击处理器;
impl 效果处理器 for 刺击处理器 {
    fn 关注时点(&self) -> 战斗时点 { 战斗时点::回合结束时 }
    fn 优先级(&self) -> i32 { 2 }
    fn 执行(&self, ctx: &mut 战斗上下文, 参数: &toml::Value) -> (Vec<String>, 管线控制流) {
        let 回合数 = 参数.get("回合数").and_then(|v| v.as_integer()).unwrap_or(1) as u32;
        注册标记(ctx.防御方, "刺击", 回合数, 参数.clone());
        (vec![format!("刺击：{}回合", 回合数)], 管线控制流::继续)
    }
}

