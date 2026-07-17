//! NPC 战斗处理器 - 为 PVE 战斗提供 NPC 自动控制
//!
//! # 功能说明
//!
//! - 管理 NPC 队伍（野生生灵）
//! - 控制 NPC 回合行动决策
//! - 处理 NPC 换场逻辑

use std::sync::Arc;
use tokio::sync::RwLock;
use std::collections::HashMap;
use rand::{Rng, seq::SliceRandom};

use crate::common::types::{
    技巧, 作用, 战斗生灵快照, 成长阶段, 生灵模板,
    战斗规模,
};
use crate::common::creature::克制矩阵;
use crate::server::npc_ai::{NpcAi, NpcAi难度};
use crate::server::creature_db::生灵数据缓存;

/// NPC 难度配置
#[derive(Debug, Clone)]
pub struct Npc难度配置 {
    /// 难度名称
    pub 名称: String,
    /// AI 难度等级
    pub ai难度: NpcAi难度,
    /// 允许的最高成长阶段
    pub 最高成长阶段: 成长阶段,
    /// 允许的最高成长度
    pub 最高成长度: u32,
    /// 天赋值随机范围下限（含）
    pub 天赋下限: u32,
    /// 天赋值随机范围上限（含）
    pub 天赋上限: u32,
    /// 练习度总值（随机分配到6项）
    pub 练习度总值: u32,
}

impl Npc难度配置 {
    /// 创建简单难度配置
    pub fn 简单() -> Self {
        Npc难度配置 {
            名称: "简单".to_string(),
            ai难度: NpcAi难度::简单,
            最高成长阶段: 成长阶段::青,
            最高成长度: 30,
            天赋下限: 0,
            天赋上限: 20,
            练习度总值: 100,
        }
    }

    /// 创建普通难度配置
    pub fn 普通() -> Self {
        Npc难度配置 {
            名称: "普通".to_string(),
            ai难度: NpcAi难度::普通,
            最高成长阶段: 成长阶段::熟,
            最高成长度: 60,
            天赋下限: 10,
            天赋上限: 30,
            练习度总值: 260,
        }
    }

    /// 创建困难难度配置
    pub fn 困难() -> Self {
        Npc难度配置 {
            名称: "困难".to_string(),
            ai难度: NpcAi难度::困难,
            最高成长阶段: 成长阶段::巅,
            最高成长度: 100,
            天赋下限: 25,
            天赋上限: 45,
            练习度总值: 400,
        }
    }

    /// 根据字符串创建难度配置
    pub fn 从字符串(名称: &str) -> Option<Self> {
        match 名称 {
            "简单" => Some(Self::简单()),
            "普通" => Some(Self::普通()),
            "困难" => Some(Self::困难()),
            _ => None,
        }
    }
}

/// NPC 战斗状态
#[derive(Debug, Clone)]
pub struct Npc战斗状态 {
    /// NPC 用户 ID（用于标识，通常为负数或特殊区间）
    pub npc用户id: u64,
    /// NPC 昵称
    pub 昵称: String,
    /// 难度配置
    pub 难度: Npc难度配置,
    /// NPC 队伍
    pub 队伍: Vec<战斗生灵快照>,
    /// 当前在场索引
    pub 在场索引: usize,
    /// AI 实例
    pub ai: NpcAi,
}

impl Npc战斗状态 {
    /// 创建新的 NPC 战斗状态
    pub fn 新建(
        npc用户id: u64,
        昵称: String,
        难度: Npc难度配置,
        队伍: Vec<战斗生灵快照>,
        克制矩阵: Arc<克制矩阵>,
    ) -> Self {
        let ai = NpcAi::创建(难度.ai难度, 克制矩阵);
        Npc战斗状态 {
            npc用户id,
            昵称,
            难度,
            队伍,
            在场索引: 0,
            ai,
        }
    }

    /// 获取当前在场的生灵快照
    pub fn 获取在场生灵(&self) -> Option<&战斗生灵快照> {
        self.队伍.get(self.在场索引)
    }

    /// 获取在场生灵的可变引用
    pub fn 获取在场生灵_mut(&mut self) -> Option<&mut 战斗生灵快照> {
        self.队伍.get_mut(self.在场索引)
    }

    /// 检查是否还有可战斗的生灵
    pub fn 是否还有可战斗生灵(&self) -> bool {
        self.队伍.iter().any(|s| s.当前生命值 > 0)
    }

    /// 切换到下一只可战斗的生灵
    pub fn 切换到下一只(&mut self) -> Option<u64> {
        // 找到下一只存活生灵
        for (索引, 快照) in self.队伍.iter().enumerate() {
            if 快照.当前生命值 > 0 {
                self.在场索引 = 索引;
                return Some(快照.实例id);
            }
        }
        None
    }

    /// 更新生灵快照（战斗结束后同步）
    pub fn 更新快照(&mut self, 索引: usize, 新快照: 战斗生灵快照) {
        if 索引 < self.队伍.len() {
            self.队伍[索引] = 新快照;
        }
    }
}

/// NPC 战斗处理器
pub struct Npc战斗处理器 {
    /// NPC 用户 ID 计数器（生成负数或大整数 ID）
    next_npc_id: std::sync::atomic::AtomicU64,
    /// 生灵数据缓存
    生灵缓存: Arc<RwLock<生灵数据缓存>>,
    /// 克制矩阵
    克制矩阵: Arc<克制矩阵>,
}

impl Npc战斗处理器 {
    /// 创建新的 NPC 战斗处理器
    pub fn 新建(
        生灵缓存: Arc<RwLock<生灵数据缓存>>,
        克制矩阵: Arc<克制矩阵>,
    ) -> Self {
        Npc战斗处理器 {
            // 使用特殊 ID 区间（从 u64::MAX / 2 开始，向下递减）
            next_npc_id: std::sync::atomic::AtomicU64::new(u64::MAX / 2),
            生灵缓存,
            克制矩阵,
        }
    }

    /// 生成新的 NPC 用户 ID
    fn 生成_npc_id(&self) -> u64 {
        self.next_npc_id
            .fetch_sub(1, std::sync::atomic::Ordering::Relaxed)
    }

    /// 根据难度字符串获取难度配置
    pub fn 获取难度配置(&self, 难度名称: &str) -> Npc难度配置 {
        Npc难度配置::从字符串(难度名称).unwrap_or_else(|| Npc难度配置::普通())
    }

    /// 计算单项能力值（非生存项）
    /// 公式：floor(((群类值×2 + 天赋值/2 + 练习度/5) × (成长度/90)) + 5) × 喜好修正
    fn 计算能力值(群类值: u32, 天赋值: u32, 练习度: u32, 成长度: u32, 喜好修正: f32) -> u32 {
        let 基础 = (群类值 * 2) as f32 + 天赋值 as f32 / 2.0 + 练习度 as f32 / 5.0;
        let 成长修正 = 基础 * (成长度 as f32 / 90.0);
        let 基础值 = (成长修正 + 5.0).floor() as u32;
        (基础值 as f32 * 喜好修正).floor() as u32
    }

    /// 计算生存能力值（最大生命值）
    /// 公式：floor((群类_生存×2 + 天赋值[5]/2 + 练习度[5]/5) × (成长度/90)) + 10 + 成长度
    fn 计算生存能力值(群类_生存: u32, 天赋值: u32, 练习度: u32, 成长度: u32) -> u32 {
        let 基础 = (群类_生存 * 2) as f32 + 天赋值 as f32 / 2.0 + 练习度 as f32 / 5.0;
        let 成长修正 = (基础 * (成长度 as f32 / 90.0)).floor() as u32;
        成长修正 + 10 + 成长度
    }

    /// 查询喜好倍率表
    fn 喜好倍率(喜好: u8) -> [f32; 5] {
        match 喜好 {
             0 => [1.2, 1.0, 1.0, 1.0, 0.8],
             1 => [1.0, 1.2, 1.0, 1.0, 0.8],
             2 => [1.0, 1.0, 1.2, 1.0, 0.8],
             3 => [1.0, 1.0, 1.0, 1.2, 0.8],
             4 => [1.2, 0.8, 1.0, 1.0, 1.0],
             5 => [1.0, 1.2, 0.8, 1.0, 1.0],
             6 => [1.0, 1.0, 1.2, 0.8, 1.0],
             7 => [1.0, 1.0, 1.0, 1.2, 0.8],
             8 => [1.2, 1.0, 1.0, 0.8, 1.0],
             9 => [1.0, 1.2, 1.0, 0.8, 1.0],
            10 => [0.8, 1.0, 1.2, 1.0, 1.0],
            11 => [1.0, 0.8, 1.0, 1.2, 1.0],
            12 => [1.1, 1.1, 1.0, 1.0, 0.8],
            13 => [1.0, 1.1, 1.1, 1.0, 0.8],
            14 => [1.0, 1.0, 1.1, 1.1, 0.8],
            15 => [1.1, 1.0, 1.0, 1.1, 0.8],
            16 => [1.2, 0.9, 1.0, 1.0, 0.9],
            17 => [1.0, 1.2, 0.9, 1.0, 0.9],
            18 => [1.0, 1.0, 0.9, 1.2, 0.9],
            19 => [1.0, 1.0, 1.2, 0.9, 0.9],
            20 => [0.9, 1.0, 1.0, 1.2, 0.9],
            21 => [1.2, 0.9, 1.0, 1.0, 1.0],
            22 => [1.0, 1.2, 0.9, 1.0, 1.0],
            23 => [0.9, 1.0, 1.2, 1.0, 1.0],
            _  => [1.0, 1.0, 1.0, 1.0, 1.0], // 默认
        }
    }

    /// 生成野生 NPC 队伍
    ///
    /// 根据大陆 ID 和难度生成对应的野生生灵队伍
    pub async fn 生成野生队伍(
        &self,
        _大陆id: u32,
        难度: &str,
        规模: 战斗规模,
    ) -> Option<Npc战斗状态> {
        let 难度配置 = self.获取难度配置(难度);

        // 根据规模确定队伍数量
        let 队伍数量 = match 规模 {
            战斗规模::一对一 => 1,
            战斗规模::四对四 => 4,
            战斗规模::六对六 => 6,
        };

        // 生成队伍
        let mut 队伍: Vec<战斗生灵快照> = Vec::new();

        for _ in 0..队伍数量 {
            // TODO: 根据大陆 ID 查询该大陆的野生生灵模板
            // 目前随机选择
            if let Some(模板) = self.随机选择野生模板(&难度配置).await {
                if let Some(快照) = self.生成野生生灵快照(模板, &难度配置).await {
                    队伍.push(快照);
                }
            }
        }

        if 队伍.is_empty() {
            return None;
        }

        let npc用户id = self.生成_npc_id();
        let 昵称 = format!("野生 {} 队", 难度配置.名称);

        Some(Npc战斗状态::新建(
            npc用户id,
            昵称,
            难度配置,
            队伍,
            self.克制矩阵.clone(),
        ))
    }

    pub async fn 生成指定野生队伍(
        &self, 模板编号: u32, 成长阶段: &str, 难度: &str,
    ) -> Option<Npc战斗状态> {
        let 难度配置 = self.获取难度配置(难度);
        let 模板 = {
            let 缓存 = self.生灵缓存.read().await;
            缓存.查询生灵模板完整(模板编号, 成长阶段, "基础").cloned()
        }?;
        let 名称 = 模板.名称.clone();
        let mut 快照 = self.生成野生生灵快照(模板, &难度配置).await?;
        快照.昵称 = Some(名称.clone());
        let npc用户id = self.生成_npc_id();
        Some(Npc战斗状态::新建(npc用户id, format!("野生 {}", 名称), 难度配置,
            vec![快照], self.克制矩阵.clone()))
    }

    /// 随机选择野生生灵模板
    async fn 随机选择野生模板(&self, 难度: &Npc难度配置) -> Option<生灵模板> {
        let 缓存 = self.生灵缓存.read().await;
        let 可用模板: Vec<_> = 缓存.模板表
            .values()
            .filter(|模板| {
                // 过滤掉不允许的成长阶段
                let 阶段顺序 = match 模板.成长阶段 {
                    成长阶段::蛋 => 0,
                    成长阶段::幼 => 1,
                    成长阶段::青 => 2,
                    成长阶段::熟 => 3,
                    成长阶段::巅 => 4,
                };
                let 最高阶段顺序 = match 难度.最高成长阶段 {
                    成长阶段::蛋 => 0,
                    成长阶段::幼 => 1,
                    成长阶段::青 => 2,
                    成长阶段::熟 => 3,
                    成长阶段::巅 => 4,
                };
                阶段顺序 <= 最高阶段顺序
                    && 模板.成长度 <= 难度.最高成长度
                    && Self::可解锁合法技巧(模板, 难度, &缓存).next().is_some()
            })
            .cloned()
            .collect();

        if 可用模板.is_empty() {
            None
        } else {
            let mut rng = rand::thread_rng();
            let 索引 = rng.gen_range(0..可用模板.len());
            Some(可用模板[索引].clone())
        }
    }

    fn 可解锁合法技巧<'a>(
        模板: &'a 生灵模板,
        难度: &'a Npc难度配置,
        缓存: &'a 生灵数据缓存,
    ) -> impl Iterator<Item = u32> + 'a {
        模板.技巧列表
            .iter()
            .filter(move |条目| 条目.解锁成长度 <= 难度.最高成长度)
            .map(|条目| 条目.技巧id)
            .filter(move |id| 缓存.查询技巧(*id).is_some())
    }

    /// 生成野生生灵快照
    async fn 生成野生生灵快照(
        &self,
        模板: 生灵模板,
        难度: &Npc难度配置,
    ) -> Option<战斗生灵快照> {
        let 缓存 = self.生灵缓存.read().await;
        // 获取该模板可用的技巧
        let 已解锁技巧: Vec<u32> = Self::可解锁合法技巧(&模板, 难度, &缓存).collect();
        if 已解锁技巧.is_empty() {
            return None;
        }

        // 生成常用技巧：如果模板有定义则使用，否则随机选择1~4个
        let 常用技巧 = if !模板.常用技巧.is_empty() {
            // 模板定义了常用技巧，过滤掉不在已解锁技巧中的
            模板.常用技巧.iter()
                .filter(|&&id| 已解锁技巧.contains(&id))
                .copied()
                .collect()
        } else {
            // 模板没有定义，从已解锁技巧中随机选择1~4个
            let 数量 = 已解锁技巧.len().min(4).max(1);
            let mut rng = rand::thread_rng();
            let mut 副本 = 已解锁技巧.clone();
            副本.shuffle(&mut rng);
            副本.into_iter().take(数量).collect()
        };

        // 天赋值按难度梯度随机
        let mut rng = rand::thread_rng();
        let mut 天赋值 = [0u32; 6];
        for t in &mut 天赋值 {
            *t = rng.gen_range(难度.天赋下限..=难度.天赋上限);
        }

        // 练习度按总值随机分配到6项
        let 练习度 = {
            let 总值 = 难度.练习度总值 as usize;
            let mut splits = [0usize; 5];
            for s in &mut splits {
                *s = rng.gen_range(0..=总值);
            }
            splits.sort();
            let mut result = [0u32; 6];
            result[0] = splits[0] as u32;
            for i in 1..5 {
                result[i] = (splits[i] - splits[i - 1]) as u32;
            }
            result[5] = (总值 - splits[4]) as u32;
            result
        };

        // 随机喜好（0~23）
        let 喜好: u8 = rng.gen_range(0..24);

        // 计算能力值表（使用正确公式）
        // 公式：floor(((群类值×2 + 天赋值/2 + 练习度/5) × (成长度/90)) + 5) × 喜好修正
        let 成长度 = 难度.最高成长度;
        let 喜好倍率 = Self::喜好倍率(喜好);
        
        let 能力值表 = [
            Self::计算能力值(模板.群类_物理, 天赋值[0], 练习度[0], 成长度, 喜好倍率[0]),
            Self::计算能力值(模板.群类_能量, 天赋值[1], 练习度[1], 成长度, 喜好倍率[1]),
            Self::计算能力值(模板.群类_物甲, 天赋值[2], 练习度[2], 成长度, 喜好倍率[2]),
            Self::计算能力值(模板.群类_能抗, 天赋值[3], 练习度[3], 成长度, 喜好倍率[3]),
            Self::计算能力值(模板.群类_敏捷, 天赋值[4], 练习度[4], 成长度, 喜好倍率[4]),
        ];

        // 计算生存能力值（最大生命值）
        // 公式：floor((群类_生存×2 + 天赋值[5]/2 + 练习度[5]/5) × (成长度/90)) + 10 + 成长度
        let 最大生命值 = Self::计算生存能力值(模板.群类_生存, 天赋值[5], 练习度[5], 成长度);

        // 生成实例 ID
        let 实例id = rng.gen_range(1..=u64::MAX);

        Some(战斗生灵快照 {
            实例id,
            模板编号: 模板.编号,
            昵称: None,
            属相: 模板.属相,
            成长度,
            最大生命值,
            当前生命值: 最大生命值,
            当前怒气值: 10, // 初始怒气统一为10
            群类_物理: 模板.群类_物理,
            群类_能量: 模板.群类_能量,
            群类_物甲: 模板.群类_物甲,
            群类_能抗: 模板.群类_能抗,
            群类_敏捷: 模板.群类_敏捷,
            常用技巧,
            损伤值表: HashMap::new(),
            重症状态表: HashMap::new(),
            临时属性修正: crate::common::types::临时属性修正 {
                物甲减少: 0,
                能抗减少: 0,
                敏捷减少: 0,
            },
            能力值表,
            能力等级表: HashMap::new(),
            持续效果列表: Vec::new(),
            连击计数表: HashMap::new(),
        })
    }

    /// NPC 选择行动
    ///
    /// 返回 (行动类型, 目标实例id或技巧id)
    pub async fn 选择行动(
        &self,
        npc状态: &Npc战斗状态,
        敌方快照: &战斗生灵快照,
    ) -> Npc行动决策 {
        let 在场快照 = match npc状态.获取在场生灵() {
            Some(s) => s,
            None => {
                return Npc行动决策::换场 {
                    目标实例id: npc状态.队伍
                        .iter()
                        .find(|s| s.当前生命值 > 0)
                        .map(|s| s.实例id)
                        .unwrap_or(0),
                };
            }
        };

        // 获取可用技巧
        let 缓存: tokio::sync::RwLockReadGuard<'_, 生灵数据缓存> = self.生灵缓存.read().await;
        let 技巧候选 = 在场快照.常用技巧.clone();
        let 可用技巧: Vec<技巧> = 技巧候选
            .iter()
            .filter_map(|&id| 缓存.查询技巧(id).cloned())
            .collect();

        // 使用 AI 选择技巧
        let 决策 = npc状态.ai.选择技巧(在场快照, 敌方快照, &可用技巧);

        // 检查是否需要换场
        if 在场快照.当前生命值 == 0 {
            // 当前生灵已倒下，必须换场
            let 目标 = npc状态.队伍
                .iter()
                .find(|s| s.当前生命值 > 0)
                .map(|s| s.实例id);
            if let Some(目标实例id) = 目标 {
                return Npc行动决策::换场 { 目标实例id };
            } else {
                return Npc行动决策::投降;
            }
        }

        // 检查是否应该投降（队伍全灭）
        if !npc状态.是否还有可战斗生灵() {
            return Npc行动决策::投降;
        }

        // 决策转换为行动
        if 决策.技巧id == 0 {
            // 普通攻击（简化处理，不使用技巧）
            Npc行动决策::使用技巧 {
                技巧id: 0,
                理由: 决策.理由,
            }
        } else {
            Npc行动决策::使用技巧 {
                技巧id: 决策.技巧id,
                理由: 决策.理由,
            }
        }
    }
}

/// NPC 行动决策
#[derive(Debug, Clone)]
pub enum Npc行动决策 {
    /// 使用技巧
    使用技巧 {
        技巧id: u32,
        理由: String,
    },
    /// 换场
    换场 {
        目标实例id: u64,
    },
    /// 投降
    投降,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::types::{
        技巧解锁条目, 成长速度, 技巧类型, 精准度,
    };

    fn 测试克制矩阵() -> Arc<克制矩阵> {
        Arc::new(
            克制矩阵::从字符串解析(&{
                let 属相名 = ["水","木","火","土","金","气","雷","冰","蛊","岩","毒","斗","普"];
                let mut s = String::new();
                s.push('\t');
                s.push_str(&属相名.join("\t"));
                s.push('\n');
                for &行名 in &属相名 {
                    s.push_str(行名);
                    for _ in 0..13 { s.push_str("\t1"); }
                    s.push('\n');
                }
                s
            }).expect("克制矩阵解析失败")
        )
    }

    fn 测试模板(编号: u32, 技巧列表: Vec<技巧解锁条目>) -> 生灵模板 {
        生灵模板 {
            编号,
            形态: "基础".to_string(),
            名称: "测试野生生灵".to_string(),
            属相: crate::common::types::属相::普,
            成长阶段: 成长阶段::幼,
            成长度: 10,
            成长速度: 成长速度::迅速,
            群类_物理: 50,
            群类_能量: 50,
            群类_物甲: 50,
            群类_能抗: 50,
            群类_敏捷: 50,
            群类_生存: 50,
            技巧列表,
            常用技巧: vec![],
        }
    }

    fn 测试技巧(id: u32) -> 技巧 {
        技巧 {
            id,
            名称: "测试技巧".to_string(),
            类型: 技巧类型::攻法物理,
            属相: Some(crate::common::types::属相::普),
            攻击性: 10,
            精准度: 精准度::必中,
            怒气消耗: 0,
            作用: 作用 { 效果列表: vec![] },
        }
    }

    fn 测试处理器(缓存: 生灵数据缓存) -> Npc战斗处理器 {
        Npc战斗处理器::新建(
            Arc::new(RwLock::new(缓存)),
            测试克制矩阵(),
        )
    }

    #[tokio::test]
    async fn test_无合法技巧模板不会生成野生队伍() {
        let mut 模板表 = HashMap::new();
        模板表.insert(
            (1, "幼".to_string(), "基础".to_string()),
            测试模板(1, vec![技巧解锁条目 { 技巧id: 999, 解锁成长度: 0 }]),
        );
        let 处理器 = 测试处理器(生灵数据缓存 {
            模板表,
            技巧表: HashMap::new(),
            作用模板缓存: HashMap::new(),
        });

        let 队伍 = 处理器.生成野生队伍(1, "简单", 战斗规模::一对一).await;
        assert!(队伍.is_none(), "没有合法技巧时不应生成无法行动的 NPC 队伍");
    }

    #[tokio::test]
    async fn test_野生快照只保留真实存在的技巧() {
        let mut 模板表 = HashMap::new();
        模板表.insert(
            (1, "幼".to_string(), "基础".to_string()),
            测试模板(1, vec![
                技巧解锁条目 { 技巧id: 1, 解锁成长度: 0 },
                技巧解锁条目 { 技巧id: 999, 解锁成长度: 0 },
            ]),
        );
        let mut 技巧表 = HashMap::new();
        技巧表.insert(1, 测试技巧(1));
        let 处理器 = 测试处理器(生灵数据缓存 {
            模板表,
            技巧表,
            作用模板缓存: HashMap::new(),
        });

        let 队伍 = 处理器
            .生成野生队伍(1, "简单", 战斗规模::一对一)
            .await
            .expect("有合法技巧时应生成 NPC 队伍");
        let 快照 = 队伍.队伍.first().expect("队伍应至少有一只生灵");
        assert_eq!(快照.常用技巧, vec![1]);
    }
}
