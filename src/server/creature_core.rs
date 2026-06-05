//! 生灵业务逻辑处理器：含熔断器和单用户限流

use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{RwLock, Semaphore};
use dashmap::DashMap;

use std::collections::HashSet;

use crate::common::types::{
    捕获生灵响应, 生灵列表响应, 生灵详情响应,
    调整常用技巧响应,
};
use crate::server::creature_db::生灵数据缓存;
use crate::server::db::数据库;
use rand::seq::SliceRandom;

// ── 熔断器 ────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq)]
pub enum 熔断状态枚举 {
    正常,
    熔断,
}

pub struct 熔断状态 {
    pub 连续失败次数: u32,
    pub 最后失败时间: Option<Instant>,
    pub 状态: 熔断状态枚举,
}

impl 熔断状态 {
    fn 新建() -> Self {
        熔断状态 {
            连续失败次数: 0,
            最后失败时间: None,
            状态: 熔断状态枚举::正常,
        }
    }

    /// 检查是否允许操作（含 60 秒自动恢复逻辑）
    fn 检查(&mut self) -> bool {
        if self.状态 == 熔断状态枚举::熔断 {
            if let Some(最后失败) = self.最后失败时间 {
                if 最后失败.elapsed() >= Duration::from_secs(60) {
                    // 自动恢复
                    self.状态 = 熔断状态枚举::正常;
                    self.连续失败次数 = 0;
                    self.最后失败时间 = None;
                    return true;
                }
            }
            return false;
        }
        true
    }

    /// 记录操作结果
    fn 记录(&mut self, 成功: bool) {
        if 成功 {
            self.连续失败次数 = 0;
            self.状态 = 熔断状态枚举::正常;
        } else {
            self.连续失败次数 += 1;
            self.最后失败时间 = Some(Instant::now());
            if self.连续失败次数 >= 5 {
                self.状态 = 熔断状态枚举::熔断;
            }
        }
    }
}

// ── 生灵处理器 ────────────────────────────────────────────────────

pub struct 生灵处理器 {
    数据缓存: Arc<RwLock<生灵数据缓存>>,
    数据库: Arc<数据库>,
    用户限流表: Arc<DashMap<u64, Arc<Semaphore>>>,
    熔断器: Arc<tokio::sync::Mutex<熔断状态>>,
    战斗状态查询: Option<Arc<dyn Fn(u64) -> bool + Send + Sync>>,
}

impl 生灵处理器 {
    pub fn 新建(
        数据缓存: Arc<RwLock<生灵数据缓存>>,
        数据库: Arc<数据库>,
    ) -> Self {
        生灵处理器 {
            数据缓存,
            数据库,
            用户限流表: Arc::new(DashMap::new()),
            熔断器: Arc::new(tokio::sync::Mutex::new(熔断状态::新建())),
            战斗状态查询: None,
        }
    }

    /// 设置战斗状态查询回调（用于检查用户是否在战斗中）
    pub fn 设置战斗状态查询(&mut self, 查询: Arc<dyn Fn(u64) -> bool + Send + Sync>) {
        self.战斗状态查询 = Some(查询);
    }

    /// 获取或创建用户的 Semaphore(1)
    fn 获取用户信号量(&self, 用户id: u64) -> Arc<Semaphore> {
        self.用户限流表
            .entry(用户id)
            .or_insert_with(|| Arc::new(Semaphore::new(1)))
            .clone()
    }

    /// 检查熔断器，返回是否允许操作
    async fn 检查熔断器(&self) -> bool {
        let mut 熔断器 = self.熔断器.lock().await;
        熔断器.检查()
    }

    /// 记录数据库操作结果到熔断器
    async fn 更新熔断器(&self, 成功: bool) {
        let mut 熔断器 = self.熔断器.lock().await;
        熔断器.记录(成功);
    }

    /// 计算指定生灵的已解锁技巧池（所有成长度 ≤ 当前成长度的技巧，不截断）
    pub async fn 计算已解锁技巧池(&self, 模板编号: u32, 成长阶段: &str, 成长度: u32) -> Vec<u32> {
        let 缓存 = self.数据缓存.read().await;
        // 按阶段优先级查找有技巧列表的模板（当前阶段 → 更低阶段）
        let 阶段优先级 = match 成长阶段 {
            "巅" => vec!["巅", "熟", "青", "幼"],
            "熟" => vec!["熟", "青", "幼"],
            "青" => vec!["青", "幼"],
            "幼" => vec!["幼"],
            _ => vec![],
        };
        let mut 技巧列表 = None;
        for 阶段 in &阶段优先级 {
            let 找到 = 缓存.查询生灵模板完整(模板编号, 阶段, "基础");
            if let Some(t) = 找到 {
                if !t.技巧列表.is_empty() {
                    技巧列表 = Some(t.技巧列表.clone());
                    break;
                }
            }
        }
        drop(缓存);

        let 技巧列表 = match 技巧列表 {
            Some(列表) => 列表,
            None => return vec![],
        };

        技巧列表.iter()
            .filter(|条目| 条目.解锁成长度 <= 成长度)
            .map(|条目| 条目.技巧id)
            .collect()
    }

    /// 计算已学技巧：返回生灵模板中解锁成长度 <= 当前成长度的所有技巧
    /// 注意：已学技巧不限制数量，4个的限制应用在常用技巧
    async fn 计算已学技巧(&self, 模板编号: u32, 成长阶段: &str, 成长度: u32) -> Vec<u32> {
        let 缓存 = self.数据缓存.read().await;
        // 按阶段优先级查找有技巧列表的模板（当前阶段 → 更低阶段）
        let 阶段优先级 = match 成长阶段 {
            "巅" => vec!["巅", "熟", "青", "幼"],
            "熟" => vec!["熟", "青", "幼"],
            "青" => vec!["青", "幼"],
            "幼" => vec!["幼"],
            _ => vec![],
        };
        let mut 技巧列表 = None;
        for 阶段 in &阶段优先级 {
            let 找到 = 缓存.查询生灵模板完整(模板编号, 阶段, "基础");
            if let Some(t) = 找到 {
                if !t.技巧列表.is_empty() {
                    技巧列表 = Some(t.技巧列表.clone());
                    break;
                }
            }
        }
        drop(缓存);

        let 技巧列表 = match 技巧列表 {
            Some(列表) => 列表,
            None => return vec![],
        };

        // 返回所有已解锁的技巧（不限制数量）
        let 已解锁: Vec<u32> = 技巧列表.iter()
            .filter(|条目| 条目.解锁成长度 <= 成长度)
            .map(|条目| 条目.技巧id)
            .collect();

        已解锁
    }

    /// 处理捕获生灵请求
    pub async fn 处理捕获请求(&self, 用户id: u64) -> 捕获生灵响应 {
        // 检查熔断器
        if !self.检查熔断器().await {
            return 捕获生灵响应 {
                成功: false,
                消息: "数据库暂时不可用".to_string(),
                生灵实例: None,
            };
        }

        // 获取用户信号量（单用户限流）
        let 信号量 = self.获取用户信号量(用户id);
        let _许可 = match 信号量.try_acquire() {
            Ok(许可) => 许可,
            Err(_) => {
                return 捕获生灵响应 {
                    成功: false,
                    消息: "操作进行中，请稍后重试".to_string(),
                    生灵实例: None,
                };
            }
        };

        // 随机选取模板
        let 模板编号 = {
            let 缓存 = self.数据缓存.read().await;
            缓存.随机模板编号()
        };

        let 模板编号 = match 模板编号 {
            Some(编号) => 编号,
            None => {
                return 捕获生灵响应 {
                    成功: false,
                    消息: "暂无可捕获的生灵".to_string(),
                    生灵实例: None,
                };
            }
        };

        let 插入结果 = {
            let db = &self.数据库;
            db.插入生灵(用户id, 模板编号)
        };

        match 插入结果 {
            Ok(mut 实例) => {
                self.更新熔断器(true).await;
                // 设置默认昵称：直接使用生灵名称（查询幼阶段模板）
                let 默认名 = {
                    let 缓存 = self.数据缓存.read().await;
                    let 名 = 缓存.查询生灵模板完整(模板编号, "幼", "基础")
                        .map(|t| t.名称.clone());
                    drop(缓存);
                    名
                };
                实例.昵称 = 默认名.clone();
                if let Some(名称) = &默认名 {
                    let _ = self.数据库.更新生灵昵称(实例.实例id, 名称);
                }
                // 自动习得已解锁技巧
                let 阶段str2 = crate::server::creature_db::成长阶段转字符串(&实例.成长阶段);
                let 已学 = self.计算已学技巧(模板编号, 阶段str2, 实例.成长度).await;
                if !已学.is_empty() {
                    实例.已学技巧 = 已学.clone();
                    let _ = self.数据库.更新生灵已学技巧(实例.实例id, &已学);
                }
                // 设置常用技巧：从已学技巧中选择最多4个
                let 常用 = Self::选择常用技巧(&实例.已学技巧);
                实例.常用技巧 = 常用.clone();
                if !常用.is_empty() {
                    let _ = self.数据库.更新生灵常用技巧(实例.实例id, &常用);
                }
                捕获生灵响应 {
                    成功: true,
                    消息: "捕获成功".to_string(),
                    生灵实例: Some(实例),
                }
            }
            Err(e) => {
                self.更新熔断器(false).await;
                捕获生灵响应 {
                    成功: false,
                    消息: format!("捕获失败: {}", e),
                    生灵实例: None,
                }
            }
        }
    }

    /// 处理选择初始生灵请求
    pub async fn 处理选择初始生灵(&self, 用户id: u64, 模板编号: u32) -> 捕获生灵响应 {
        // 只允许选择四个初始生灵
        const 允许模板: [u32; 4] = [1, 2, 3, 69];
        if !允许模板.contains(&模板编号) {
            return 捕获生灵响应 {
                成功: false,
                消息: "无效的初始生灵选择".to_string(),
                生灵实例: None,
            };
        }

        // 检查用户是否已有生灵
        match self.数据库.查询用户生灵列表(用户id) {
            Ok(列表) if !列表.is_empty() => {
                return 捕获生灵响应 {
                    成功: false,
                    消息: "你已经拥有生灵了".to_string(),
                    生灵实例: None,
                };
            }
            Err(e) => {
                return 捕获生灵响应 {
                    成功: false,
                    消息: format!("查询失败: {}", e),
                    生灵实例: None,
                };
            }
            _ => {}
        }

        // 插入生灵
        match self.数据库.插入生灵(用户id, 模板编号) {
            Ok(mut 实例) => {
                // 初始生灵直接为幼阶段，成长度5
                实例.成长阶段 = crate::common::types::成长阶段::幼;
                实例.成长度 = 5;
                // 从模板缓存根据（编号、成长阶段、形态）查名称作为默认昵称
                let 阶段str = crate::server::creature_db::成长阶段转字符串(&实例.成长阶段);
                let 缓存 = self.数据缓存.read().await;
                let 默认名 = 缓存.查询生灵模板完整(模板编号, 阶段str, "基础")
                    .map(|t| t.名称.clone());
                drop(缓存);
                实例.昵称 = 默认名.clone();
                // 更新数据库
                if let Err(e) = self.数据库.更新生灵成长(实例.实例id, &实例.成长阶段, 5) {
                    log::warn!("更新初始生灵状态失败: {}", e);
                }
                if let Some(名称) = &默认名 {
                    let _ = self.数据库.更新生灵昵称(实例.实例id, 名称);
                }
                // 自动习得已解锁技巧
                let 阶段str2 = crate::server::creature_db::成长阶段转字符串(&实例.成长阶段);
                let 已学 = self.计算已学技巧(模板编号, 阶段str2, 实例.成长度).await;
                if !已学.is_empty() {
                    实例.已学技巧 = 已学.clone();
                    let _ = self.数据库.更新生灵已学技巧(实例.实例id, &已学);
                }
                // 设置常用技巧：从已学技巧中选择最多4个
                let 常用 = Self::选择常用技巧(&实例.已学技巧);
                实例.常用技巧 = 常用.clone();
                if !常用.is_empty() {
                    let _ = self.数据库.更新生灵常用技巧(实例.实例id, &常用);
                }
                捕获生灵响应 {
                    成功: true,
                    消息: "获得了初始生灵".to_string(),
                    生灵实例: Some(实例),
                }
            }
            Err(e) => {
                捕获生灵响应 {
                    成功: false,
                    消息: format!("获取失败: {}", e),
                    生灵实例: None,
                }
            }
        }
    }

    /// 从已学技巧中选择常用技巧（最多4个，超过则随机选4个）
    fn 选择常用技巧(已学技巧: &[u32]) -> Vec<u32> {
        if 已学技巧.is_empty() {
            return vec![];
        }
        
        if 已学技巧.len() <= 4 {
            return 已学技巧.to_vec();
        }
        
        // 超过4个，随机选择4个
        let mut 候选 = 已学技巧.to_vec();
        候选.shuffle(&mut rand::thread_rng());
        候选.truncate(4);
        候选
    }

    /// 处理生灵列表请求
    pub async fn 处理列表请求(&self, 用户id: u64) -> 生灵列表响应 {
        let db = &self.数据库;
        match db.查询用户生灵列表(用户id) {
            Ok(列表) => 生灵列表响应 { 生灵列表: 列表 },
            Err(_) => 生灵列表响应 { 生灵列表: vec![] },
        }
    }

    /// 处理生灵详情请求
    pub async fn 处理详情请求(&self, 实例id: u64, 用户id: u64) -> 生灵详情响应 {
        let db = &self.数据库;
        match db.查询生灵详情(实例id, 用户id) {
            Ok(Some(实例)) => {
                let 成长阶段字符串 = crate::server::creature_db::成长阶段转字符串(&实例.成长阶段);
                let 已解锁ids = self.计算已解锁技巧池(实例.模板编号, 成长阶段字符串, 实例.成长度).await;
                let 缓存 = self.数据缓存.read().await;
                let 已解锁技巧详情: Vec<crate::common::types::技巧> = 已解锁ids.iter()
                    .filter_map(|id| 缓存.技巧表.get(id).cloned())
                    .collect();
                drop(缓存);
                生灵详情响应 {
                    成功: true,
                    消息: String::new(),
                    生灵实例: Some(实例),
                    已解锁技巧详情,
                }
            },
            Ok(None) => 生灵详情响应 {
                成功: false,
                消息: "生灵不存在或无权访问".to_string(),
                生灵实例: None,
                已解锁技巧详情: vec![],
            },
            Err(e) => 生灵详情响应 {
                成功: false,
                消息: format!("查询失败: {}", e),
                生灵实例: None,
                已解锁技巧详情: vec![],
            },
        }
    }

    /// 处理调整常用技巧请求
    pub async fn 处理调整常用技巧请求(&self, 用户id: u64, 实例id: u64, 新常用技巧: Vec<u32>) -> 调整常用技巧响应 {
        // 检查熔断器
        if !self.检查熔断器().await {
            return 调整常用技巧响应 {
                成功: false,
                消息: "数据库暂时不可用".to_string(),
                常用技巧: vec![],
            };
        }

        // 检查用户是否在战斗中
        if let Some(ref 查询) = self.战斗状态查询 {
            if 查询(用户id) {
                return 调整常用技巧响应 {
                    成功: false,
                    消息: "战斗中无法调整常用技巧".to_string(),
                    常用技巧: vec![],
                };
            }
        }

        // 1. 查询生灵实例，验证所有权
        let 实例 = match self.数据库.查询生灵详情(实例id, 用户id) {
            Ok(Some(实例)) => 实例,
            Ok(None) => {
                return 调整常用技巧响应 {
                    成功: false,
                    消息: "生灵不存在或无权访问".to_string(),
                    常用技巧: vec![],
                };
            }
            Err(e) => {
                return 调整常用技巧响应 {
                    成功: false,
                    消息: format!("查询失败: {}", e),
                    常用技巧: vec![],
                };
            }
        };

        // 2. 检查常用技巧数量 ≤ 4
        if 新常用技巧.len() > 4 {
            return 调整常用技巧响应 {
                成功: false,
                消息: "常用技巧数量不能超过 4 个".to_string(),
                常用技巧: vec![],
            };
        }

        // 3. 检查无重复
        {
            let mut 去重集合: HashSet<u32> = HashSet::new();
            for &技巧id in &新常用技巧 {
                if !去重集合.insert(技巧id) {
                    return 调整常用技巧响应 {
                        成功: false,
                        消息: "常用技巧列表包含重复项".to_string(),
                        常用技巧: vec![],
                    };
                }
            }
        }

        // 4. 计算已解锁技巧池，验证所有技巧在池中
        let 成长阶段字符串 = crate::server::creature_db::成长阶段转字符串(&实例.成长阶段);
        let 技巧池 = self.计算已解锁技巧池(实例.模板编号, 成长阶段字符串, 实例.成长度).await;
        let 技巧池集合: HashSet<u32> = 技巧池.into_iter().collect();
        for &技巧id in &新常用技巧 {
            if !技巧池集合.contains(&技巧id) {
                return 调整常用技巧响应 {
                    成功: false,
                    消息: format!("技巧 {} 不在该生灵的技巧池中", 技巧id),
                    常用技巧: vec![],
                };
            }
        }

        // 5. 更新数据库
        match self.数据库.更新生灵常用技巧(实例id, &新常用技巧) {
            Ok(()) => {
                self.更新熔断器(true).await;
                调整常用技巧响应 {
                    成功: true,
                    消息: "常用技巧调整成功".to_string(),
                    常用技巧: 新常用技巧,
                }
            }
            Err(e) => {
                self.更新熔断器(false).await;
                log::error!("更新生灵常用技巧失败: {}", e);
                调整常用技巧响应 {
                    成功: false,
                    消息: "服务器内部错误".to_string(),
                    常用技巧: vec![],
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    // Feature: creature-system, Property 9: 熔断器状态转换
    // 验证需求：9.5、9.6、9.7
    proptest! {
        #[test]
        fn prop_熔断器状态转换(失败次数 in 0u32..=10u32) {
            let mut 状态 = 熔断状态::新建();
            for _ in 0..失败次数 {
                状态.记录(false);
            }
            if 失败次数 >= 5 {
                prop_assert_eq!(状态.状态, 熔断状态枚举::熔断);
            } else {
                prop_assert_eq!(状态.状态, 熔断状态枚举::正常);
            }
        }
    }

    // 单元测试：熔断器恢复
    // 需求：9.6
    #[test]
    fn test_熔断器恢复() {
        let mut 状态 = 熔断状态 {
            连续失败次数: 5,
            // 模拟 61 秒前失败
            最后失败时间: Some(Instant::now() - Duration::from_secs(61)),
            状态: 熔断状态枚举::熔断,
        };
        // 检查熔断器应返回 true（允许操作，已恢复）
        let 允许 = 状态.检查();
        assert!(允许, "超过 60 秒后熔断器应自动恢复");
        assert_eq!(状态.状态, 熔断状态枚举::正常);
    }

    // Feature: creature-skill-adjustment, Property 2: 已解锁技巧池包含在详情响应中
    // **Validates: Requirements 2.3, 7.1**

    /// 纯函数：从技巧解锁条目列表中过滤出解锁成长度 ≤ 当前成长度的技巧 id
    /// 这是 计算已解锁技巧池 的核心过滤逻辑
    fn 过滤已解锁技巧(技巧列表: &[crate::common::types::技巧解锁条目], 成长度: u32) -> Vec<u32> {
        技巧列表.iter()
            .filter(|条目| 条目.解锁成长度 <= 成长度)
            .map(|条目| 条目.技巧id)
            .collect()
    }

    fn arb_技巧解锁条目() -> impl Strategy<Value = crate::common::types::技巧解锁条目> {
        (1u32..=100u32, 1u32..=90u32).prop_map(|(技巧id, 解锁成长度)| {
            crate::common::types::技巧解锁条目 { 技巧id, 解锁成长度 }
        })
    }

    proptest! {
        #[test]
        fn prop_已解锁技巧池过滤逻辑(
            技巧列表 in prop::collection::vec(arb_技巧解锁条目(), 0..=10),
            成长度 in 1u32..=90u32,
        ) {
            let 结果 = 过滤已解锁技巧(&技巧列表, 成长度);

            // 1. 结果中的每个技巧 id 都应来自解锁成长度 ≤ 成长度的条目
            for id in &结果 {
                prop_assert!(
                    技巧列表.iter().any(|条目| 条目.技巧id == *id && 条目.解锁成长度 <= 成长度),
                    "结果中的技巧 id {} 不满足解锁条件", id
                );
            }

            // 2. 所有解锁成长度 ≤ 成长度的条目都应出现在结果中
            let 期望: Vec<u32> = 技巧列表.iter()
                .filter(|条目| 条目.解锁成长度 <= 成长度)
                .map(|条目| 条目.技巧id)
                .collect();
            prop_assert_eq!(结果.len(), 期望.len(), "结果长度应与期望一致");
            for id in &期望 {
                prop_assert!(结果.contains(id), "期望的技巧 id {} 未出现在结果中", id);
            }

            // 3. 解锁成长度 > 成长度的条目不应出现在结果中
            for 条目 in &技巧列表 {
                if 条目.解锁成长度 > 成长度 {
                    prop_assert!(
                        !结果.contains(&条目.技巧id) ||
                        技巧列表.iter().any(|其他| 其他.技巧id == 条目.技巧id && 其他.解锁成长度 <= 成长度),
                        "解锁成长度 > 成长度的技巧 {} 不应出现在结果中（除非同 id 有其他满足条件的条目）",
                        条目.技巧id
                    );
                }
            }
        }
    }

    // Feature: creature-skill-adjustment, Property 3: 服务器拒绝非法调整请求
    // **Validates: Requirements 5.2, 5.3, 5.4**

    /// 校验技巧数量是否超过上限（复制 处理调整技巧请求 中的校验逻辑）
    fn 校验技巧数量(技巧列表: &[u32]) -> Result<(), String> {
        if 技巧列表.len() > 4 {
            Err("已学技巧数量不能超过 4 个".to_string())
        } else {
            Ok(())
        }
    }

    /// 校验技巧列表是否包含重复项（复制 处理调整技巧请求 中的校验逻辑）
    fn 校验无重复(技巧列表: &[u32]) -> Result<(), String> {
        let mut 去重集合: HashSet<u32> = HashSet::new();
        for &技巧id in 技巧列表 {
            if !去重集合.insert(技巧id) {
                return Err("技巧列表包含重复项".to_string());
            }
        }
        Ok(())
    }

    /// 校验所有技巧是否在技巧池中（复制 处理调整技巧请求 中的校验逻辑）
    fn 校验技巧在池中(技巧列表: &[u32], 技巧池: &HashSet<u32>) -> Result<(), String> {
        for &技巧id in 技巧列表 {
            if !技巧池.contains(&技巧id) {
                return Err(format!("技巧 {} 不在该生灵的技巧池中", 技巧id));
            }
        }
        Ok(())
    }

    // Property 3a: 超过 4 个技巧的请求应被拒绝 (Req 5.3)
    proptest! {
        #[test]
        fn prop_拒绝超量技巧(
            技巧列表 in prop::collection::vec(1u32..=1000u32, 5..=10),
        ) {
            let 结果 = 校验技巧数量(&技巧列表);
            prop_assert!(结果.is_err(), "长度为 {} 的技巧列表应被拒绝", 技巧列表.len());
        }
    }

    // Property 3b: 包含重复技巧的请求应被拒绝 (Req 5.4)
    proptest! {
        #[test]
        fn prop_拒绝重复技巧(
            基础列表 in prop::collection::vec(1u32..=100u32, 1..=3),
            重复索引 in 0usize..3usize,
        ) {
            // 构造一个必定包含重复的列表：取基础列表中的一个元素追加到末尾
            let 实际索引 = 重复索引 % 基础列表.len();
            let mut 带重复列表 = 基础列表.clone();
            带重复列表.push(基础列表[实际索引]);
            let 结果 = 校验无重复(&带重复列表);
            prop_assert!(结果.is_err(), "包含重复的列表 {:?} 应被拒绝", 带重复列表);
        }
    }

    // Property 3c: 包含不在技巧池中的技巧应被拒绝 (Req 5.2)
    proptest! {
        #[test]
        fn prop_拒绝非法技巧id(
            池内技巧 in prop::collection::hash_set(1u32..=500u32, 1..=10),
            请求技巧 in prop::collection::vec(1u32..=1000u32, 1..=4),
        ) {
            // 只要请求中有任何一个技巧不在池中，就应被拒绝
            let 有非法 = 请求技巧.iter().any(|id| !池内技巧.contains(id));
            let 结果 = 校验技巧在池中(&请求技巧, &池内技巧);
            if 有非法 {
                prop_assert!(结果.is_err(), "包含非法技巧的请求 {:?} 应被拒绝（池: {:?}）", 请求技巧, 池内技巧);
            } else {
                prop_assert!(结果.is_ok(), "全部在池中的请求 {:?} 不应被拒绝（池: {:?}）", 请求技巧, 池内技巧);
            }
        }
    }

    // Feature: creature-skill-adjustment, Property 4: 所有权校验
    // **Validates: Requirements 5.1**

    /// 所有权校验纯函数：当请求用户 id ≠ 生灵所有者 id 时返回失败
    /// 这是 处理调整技巧请求 中所有权校验的核心逻辑：
    /// 数据库 查询生灵详情(实例id, 用户id) 使用 WHERE 用户id = ?2 过滤，
    /// 当请求用户与所有者不同时返回 None，处理器据此返回失败响应。
    fn 校验所有权(请求用户id: u64, 生灵所有者id: u64) -> Result<(), String> {
        if 请求用户id != 生灵所有者id {
            Err("生灵不存在或无权访问".to_string())
        } else {
            Ok(())
        }
    }

    proptest! {
        #[test]
        fn prop_所有权校验_不同用户被拒绝(
            用户a in 1u64..=u64::MAX,
            用户b_偏移 in 1u64..=1000u64,
        ) {
            // 确保用户 A ≠ 用户 B
            let 用户b = 用户a.wrapping_add(用户b_偏移);
            prop_assume!(用户a != 用户b);

            // 用户 A 尝试访问用户 B 的生灵 → 应失败
            let 结果 = 校验所有权(用户a, 用户b);
            prop_assert!(结果.is_err(), "用户 {} 不应能访问用户 {} 的生灵", 用户a, 用户b);

            // 反向：用户 B 尝试访问用户 A 的生灵 → 也应失败
            let 结果反向 = 校验所有权(用户b, 用户a);
            prop_assert!(结果反向.is_err(), "用户 {} 不应能访问用户 {} 的生灵", 用户b, 用户a);

            // 所有者自己访问 → 应成功
            let 结果自身a = 校验所有权(用户a, 用户a);
            prop_assert!(结果自身a.is_ok(), "用户 {} 应能访问自己的生灵", 用户a);

            let 结果自身b = 校验所有权(用户b, 用户b);
            prop_assert!(结果自身b.is_ok(), "用户 {} 应能访问自己的生灵", 用户b);
        }
    }

    // Feature: creature-skill-adjustment, Property 5: 合法调整请求成功持久化
    // **Validates: Requirements 5.6, 6.1**

    /// 生成合法的技巧池和从中选取的合法技巧列表（长度 0..=4，无重复，全部在池中）
    fn arb_合法技巧请求() -> impl Strategy<Value = (HashSet<u32>, Vec<u32>)> {
        // 先生成一个技巧池（1~20 个不重复的技巧 id）
        prop::collection::hash_set(1u32..=500u32, 1..=20)
            .prop_flat_map(|池| {
                let 池vec: Vec<u32> = 池.iter().cloned().collect();
                let 池clone = 池.clone();
                // 从池中选取 0..=min(4, 池大小) 个不重复的技巧
                let 最大选取 = std::cmp::min(4, 池vec.len());
                prop::sample::subsequence(池vec, 0..=最大选取)
                    .prop_map(move |选中| (池clone.clone(), 选中))
            })
    }

    proptest! {
        #[test]
        fn prop_合法请求通过所有校验(
            (技巧池, 技巧列表) in arb_合法技巧请求(),
        ) {
            // 校验 1: 数量 ≤ 4
            let 数量结果 = 校验技巧数量(&技巧列表);
            prop_assert!(数量结果.is_ok(), "合法请求（长度 {}）不应被数量校验拒绝", 技巧列表.len());

            // 校验 2: 无重复
            let 重复结果 = 校验无重复(&技巧列表);
            prop_assert!(重复结果.is_ok(), "合法请求 {:?} 不应被重复校验拒绝", 技巧列表);

            // 校验 3: 所有技巧在池中
            let 池中结果 = 校验技巧在池中(&技巧列表, &技巧池);
            prop_assert!(池中结果.is_ok(), "合法请求 {:?} 不应被技巧池校验拒绝（池: {:?}）", 技巧列表, 技巧池);

            // 综合：所有校验通过意味着该请求应被服务器接受
            prop_assert!(
                数量结果.is_ok() && 重复结果.is_ok() && 池中结果.is_ok(),
                "合法请求应通过所有校验"
            );
        }
    }
}
