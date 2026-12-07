//! 特殊类效果处理器（1种）
//!
//! 牺牲：自身生命值归0，使己方下一位出战生灵能力等级增加
//! 评分：UV = 队友强化增益估值，RP = 参考最大HP（自伤）

use super::uv_core::{Uv处理器, Uv上下文, Uv输出, 读i32数组, 查询能力等级倍率, 计算pv};

/// 能力顺序（与等级列表位置编码对应）
const 能力顺序: [&str; 6] = ["物理", "能量", "物甲", "能抗", "敏捷", "精准度"];

/// 牺牲：自身 HP 归 0，给下一位队友加能力等级
pub struct 牺牲处理器;
impl Uv处理器 for 牺牲处理器 {
    fn 计算(&self, ctx: &Uv上下文) -> Uv输出 {
        let 等级列表 = 读i32数组(ctx.参数, "等级列表");
        let mut 总增益 = 0.0;
        for (i, _) in 能力顺序.iter().enumerate() {
            let 等级 = 等级列表.get(i).copied().unwrap_or(0);
            if 等级 > 0 {
                总增益 += 查询能力等级倍率(等级) - 1.0;
            }
        }
        let pv系数 = 计算pv(1.0, 3, ctx.配置);
        let 队友uv = ctx.edo * 总增益 * pv系数;
        Uv输出 { uv: 队友uv, rp: ctx.配置.hp_ref, edo乘数: 1.0 }
    }
}
