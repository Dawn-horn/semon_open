//! NPC AI 系统 - 为 PVE 战斗提供三种难度的 AI 策略
//!
//! # AI 难度等级
//!
//! - **简单**：随机选择技巧，略显"蠢萌"
//! - **普通**：优先选择高伤害技巧，会克制属相优先
//! - **困难**：考虑属性克制、连击机会、状态效果，预判玩家意图

use rand::Rng;

use crate::common::types::{
    技巧, 战斗生灵快照,
};
use crate::common::creature::克制矩阵;

/// NPC AI 难度等级
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NpcAi难度 {
    简单,
    普通,
    困难,
}

/// NPC AI 决策结果
#[derive(Debug, Clone)]
pub struct NpcAi决策 {
    /// 选择的技巧 ID（0 表示普通攻击）
    pub 技巧id: u32,
    /// 决策理由（用于日志）
    pub 理由: String,
}

/// NPC AI 核心
#[derive(Clone)]
pub struct NpcAi {
    难度: NpcAi难度,
    克制矩阵: Arc<克制矩阵>,
}

impl std::fmt::Debug for NpcAi {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NpcAi")
            .field("难度", &self.难度)
            .finish()
    }
}

impl NpcAi {
    /// 创建新 NPC AI
    pub fn 新建(难度: NpcAi难度, 克制矩阵: Arc<克制矩阵>) -> Self {
        NpcAi { 难度, 克制矩阵 }
    }

    /// 根据难度创建 AI
    pub fn 创建(难度: NpcAi难度, 克制矩阵: Arc<克制矩阵>) -> Self {
        Self::新建(难度, 克制矩阵)
    }

    /// 为简单难度创建 AI（随机选择）
    pub fn 简单(克制矩阵: Arc<克制矩阵>) -> Self {
        Self::新建(NpcAi难度::简单, 克制矩阵)
    }

    /// 为普通难度创建 AI（策略选择）
    pub fn 普通(克制矩阵: Arc<克制矩阵>) -> Self {
        Self::新建(NpcAi难度::普通, 克制矩阵)
    }

    /// 为困难难度创建 AI（深度思考）
    pub fn 困难(克制矩阵: Arc<克制矩阵>) -> Self {
        Self::新建(NpcAi难度::困难, 克制矩阵)
    }

    /// 选择最佳技巧
    pub fn 选择技巧(
        &self,
        我方快照: &战斗生灵快照,
        敌方快照: &战斗生灵快照,
        可用技巧列表: &[技巧],
    ) -> NpcAi决策 {
        match self.难度 {
            NpcAi难度::简单 => self.简单选择(我方快照, 敌方快照, 可用技巧列表),
            NpcAi难度::普通 => self.普通选择(我方快照, 敌方快照, 可用技巧列表),
            NpcAi难度::困难 => self.困难选择(我方快照, 敌方快照, 可用技巧列表),
        }
    }

    /// 简单难度：随机选择技巧
    fn 简单选择(
        &self,
        我方快照: &战斗生灵快照,
        _敌方快照: &战斗生灵快照,
        可用技巧列表: &[技巧],
    ) -> NpcAi决策 {
        let mut rng = rand::thread_rng();

        // 过滤出怒气足够的技巧
        let 可用技巧: Vec<_> = 可用技巧列表
            .iter()
            .filter(|技巧| 我方快照.当前怒气值 >= 技巧.怒气消耗)
            .collect();

        if 可用技巧.is_empty() {
            // 怒气不足，选择普通攻击
            return NpcAi决策 {
                技巧id: 0,
                理由: "简单难度：怒气不足，使用普通攻击".to_string(),
            };
        }

        // 随机选择
        let 选择 = rng.gen_range(0..可用技巧.len());
        let 选中技巧 = 可用技巧[选择];

        NpcAi决策 {
            技巧id: 选中技巧.id,
            理由: format!("简单难度：随机选择了 {}", 选中技巧.名称),
        }
    }

    /// 普通难度：优先高伤害，考虑克制
    fn 普通选择(
        &self,
        我方快照: &战斗生灵快照,
        敌方快照: &战斗生灵快照,
        可用技巧列表: &[技巧],
    ) -> NpcAi决策 {
        let mut rng = rand::thread_rng();

        // 过滤出怒气足够的技巧
        let 可用技巧: Vec<_> = 可用技巧列表
            .iter()
            .filter(|技巧| 我方快照.当前怒气值 >= 技巧.怒气消耗)
            .collect();

        if 可用技巧.is_empty() {
            return NpcAi决策 {
                技巧id: 0,
                理由: "普通难度：怒气不足，使用普通攻击".to_string(),
            };
        }

        // 计算每个技巧的评分
        let mut 评分列表: Vec<(f32, &技巧)> = Vec::new();

        for 技巧 in &可用技巧 {
            let mut 评分: f32 = 0.0;

            // 基础伤害评分
            评分 += 技巧.攻击性 as f32 * 2.0;

            // 属相克制加成
            if let Some(技巧属相) = &技巧.属相 {
                let 克制倍率 = self.克制矩阵.查询克制倍率(技巧属相, &敌方快照.属相);
                评分 *= 克制倍率;
            }

            // 连击加成：如果上次使用了相同技巧，增加使用它的意愿
            if let Some(&上次使用次数) = 我方快照.连击计数表.get(&技巧.id) {
                if 上次使用次数 > 0 {
                    评分 *= 1.2; // 增加 20% 权重
                }
            }

            // 敌方状态考虑
            // 如果敌方已经重伤，增加伤害技巧权重
            if 敌方快照.当前生命值 < 敌方快照.最大生命值 / 4 {
                评分 *= 1.3;
            }

            // 如果自己血量低，增加治疗/妙窍技巧权重（这里简化处理）
            if 我方快照.当前生命值 < 我方快照.最大生命值 / 3 {
                // 稍微降低攻击技巧权重
                评分 *= 0.8;
            }

            评分列表.push((评分, 技巧));
        }

        // 按评分排序
        评分列表.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());

        // 从前3名中随机选择一个（增加点不确定性）
        let 候选数量 = 评分列表.len().min(3);
        let 选择索引 = rng.gen_range(0..候选数量);
        let 选中技巧 = 评分列表[选择索引].1;

        let 克制信息 = if let Some(技巧属相) = &选中技巧.属相 {
            let 倍率 = self.克制矩阵.查询克制倍率(技巧属相, &敌方快照.属相);
            if 倍率 > 1.0 {
                format!("（属相克制 {:.1}x）", 倍率)
            } else if 倍率 < 1.0 {
                format!("（被克制 {:.1}x）", 倍率)
            } else {
                String::new()
            }
        } else {
            String::new()
        };

        NpcAi决策 {
            技巧id: 选中技巧.id,
            理由: format!("普通难度：选择 {} {}{}", 选中技巧.名称, 评分列表[选择索引].0, 克制信息),
        }
    }

    /// 困难难度：深度分析，选择最优
    fn 困难选择(
        &self,
        我方快照: &战斗生灵快照,
        敌方快照: &战斗生灵快照,
        可用技巧列表: &[技巧],
    ) -> NpcAi决策 {
        let mut rng = rand::thread_rng();

        // 过滤出怒气足够的技巧
        let 可用技巧: Vec<_> = 可用技巧列表
            .iter()
            .filter(|技巧| 我方快照.当前怒气值 >= 技巧.怒气消耗)
            .collect();

        if 可用技巧.is_empty() {
            return NpcAi决策 {
                技巧id: 0,
                理由: "困难难度：怒气不足，使用普通攻击".to_string(),
            };
        }

        // 评估每个技巧的"期望价值"
        let mut 价值列表: Vec<(f32, &技巧)> = Vec::new();

        for 技巧 in &可用技巧 {
            let 价值 = self.计算技巧价值(技巧, 我方快照, 敌方快照);
            价值列表.push((价值, 技巧));
        }

        // 排序
        价值列表.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());

        // 从前2名中随机选择一个（保留少量不确定性）
        let 候选数量 = 价值列表.len().min(2);
        let 选择索引 = if 候选数量 > 1 {
            // 70% 概率选第一，30% 概率选第二
            if rng.gen_bool(0.7) { 0 } else { 1 }
        } else {
            0
        };

        let 选中技巧 = 价值列表[选择索引].1;
        let 选中价值 = 价值列表[选择索引].0;

        // 构建详细理由
        let 理由 = self.构建决策理由(选中技巧, 我方快照, 敌方快照, 选中价值);

        NpcAi决策 {
            技巧id: 选中技巧.id,
            理由,
        }
    }

    /// 计算单个技巧的期望价值
    fn 计算技巧价值(&self, 技巧: &技巧, 我方: &战斗生灵快照, 敌方: &战斗生灵快照) -> f32 {
        let mut 价值: f32 = 0.0;

        // 1. 基础伤害评估
        let 基础伤害 = 技巧.攻击性 as f32 * 2.0;
        价值 += 基础伤害;

        // 2. 属相克制（重要因素）
        if let Some(技巧属相) = &技巧.属相 {
            let 克制倍率 = self.克制矩阵.查询克制倍率(技巧属相, &敌方.属相);
            价值 *= 克制倍率;
        }

        // 3. 命中率考虑
        let 命中率 = match 技巧.精准度 {
            crate::common::types::精准度::必中 => 1.0,
            crate::common::types::精准度::数值(v) => (v as f32 / 100.0).min(1.0),
        };
        价值 *= 命中率;

        // 4. 连击价值
        if let Some(&上次次数) = 我方.连击计数表.get(&技巧.id) {
            // 连击增加伤害
            let 连击加成 = 1.0 + (上次次数 as f32 * 0.1).min(0.5);
            价值 *= 连击加成;
        }

        // 5. 效果评估
        for 效果 in &技巧.作用.效果列表 {
            价值 += self.评估效果价值(效果, 我方, 敌方);
        }

        // 6. 战略考虑
        // 如果敌方血量很低，一击必杀优先
        if 敌方.当前生命值 <= 基础伤害 as u32 {
            价值 *= 2.0;
        }

        // 如果自己血量危险，妙窍优先
        if 我方.当前生命值 < 我方.最大生命值 / 3 {
            if matches!(技巧.类型, crate::common::types::技巧类型::妙窍) {
                价值 *= 1.5;
            }
        }

        // 7. 怒气效率（低消耗技巧稍微加分）
        if 技巧.怒气消耗 <= 20 {
            价值 *= 1.1;
        }

        价值
    }

    /// 评估技巧效果的价值
    fn 评估效果价值(
        &self,
        效果: &crate::common::types::效果引用,
        我方: &战斗生灵快照,
        _敌方: &战斗生灵快照,
    ) -> f32 {
        match 效果.效果类型.as_str() {
            // 治疗效果
            "恢复生命" => {
                let 恢复量: f32 = 效果.参数.get("值")
                    .and_then(|v| v.as_float())
                    .unwrap_or(0.0) as f32;
                let 价值 = 恢复量 * 0.5; // 恢复价值打折计算
                // 如果自己血量低，价值提升
                if 我方.当前生命值 < 我方.最大生命值 / 2 {
                    价值 * 2.0
                } else {
                    价值
                }
            }
            // 增益效果
            "提升能力" => {
                let 提升量: f32 = 效果.参数.get("值")
                    .and_then(|v| v.as_float())
                    .unwrap_or(0.0) as f32;
                提升量 * 3.0
            }
            // 减益效果（施加状态）
            "施加损伤" | "施加异常" => {
                let 状态名 = 效果.参数.get("状态")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                match 状态名 {
                    "霜凝" | "烬焰" | "痹滞" => 8.0, // 硬控制
                    "渗蚀" | "眠靡" => 5.0,         // 软控制
                    _ => 3.0,
                }
            }
            // 怒气消耗
            "消耗怒气" => {
                let 消耗量: f32 = 效果.参数.get("值")
                    .and_then(|v| v.as_float())
                    .unwrap_or(0.0) as f32;
                -消耗量 * 0.1
            }
            _ => 1.0,
        }
    }

    /// 构建决策理由字符串
    fn 构建决策理由(&self, 技巧: &技巧, 我方: &战斗生灵快照, 敌方: &战斗生灵快照, 价值: f32) -> String {
        let mut 理由 = format!("困难难度：选择 {}（价值 {:.1}）", 技巧.名称, 价值);

        // 添加属相信息
        if let Some(技巧属相) = &技巧.属相 {
            let 倍率 = self.克制矩阵.查询克制倍率(技巧属相, &敌方.属相);
            match 倍率 {
                v if v > 1.0 => 理由.push_str(&format!("，属相大克 {:.1}x", v)),
                v if v < 1.0 => 理由.push_str(&format!("，属相被克 {:.1}x", v)),
                _ => 理由.push_str("，属相正常"),
            }
        }

        // 添加血量状态信息
        if 我方.当前生命值 < 我方.最大生命值 / 3 {
            理由.push_str("，自身血量危险");
        }
        if 敌方.当前生命值 < 敌方.最大生命值 / 4 {
            理由.push_str("，敌方血量危急");
        }

        // 添加连击信息
        if let Some(&次数) = 我方.连击计数表.get(&技巧.id) {
            if 次数 > 0 {
                理由.push_str(&format!("（连击 x{}）", 次数));
            }
        }

        理由
    }

    /// 获取当前难度
    pub fn 获取难度(&self) -> NpcAi难度 {
        self.难度
    }
}

use std::sync::Arc;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ai创建() {
        let 矩阵 = Arc::new(克制矩阵::新建());
        let ai = NpcAi::简单(矩阵.clone());
        assert_eq!(ai.获取难度(), NpcAi难度::简单);

        let ai = NpcAi::普通(矩阵);
        assert_eq!(ai.获取难度(), NpcAi难度::普通);
    }
}