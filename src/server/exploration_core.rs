//! 探索引擎核心逻辑

use dashmap::DashMap;
use log::{debug, info, warn};
use std::collections::HashSet;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::common::types::{
    事件类型, 剧情对话响应, 地形类型, 探索位置, 探索移动响应, 探索移动请求, 探索结算, 救援响应,
    探索状态响应, 探索格子视图,
    旅行响应, 旅行目标类型, 旅行请求, 派出探测舱响应, 派出探测舱请求, 玩家资源响应, 移动方向, 结果,
    退出探索响应, 错误类型,
};
use crate::server::db::数据库;
use crate::server::exploration_db::{探索数据库, 持久化探索会话};
use crate::server::star_region_db::星域缓存;

// ── 探索会话 ──────────────────────────────────────────────────────

/// 探索会话状态
#[derive(Clone)]
pub struct 探索会话 {
    pub 用户id: u64,
    pub 大陆id: u32,
    pub 当前位置: 探索位置,
    pub 初始能源: f32,
    pub 剩余能源: f32,
    pub 已探索位图: Vec<u8>,
    pub 开始时间: i64,
    pub 触发剧情节点数: u32,
    pub 已触发事件: HashSet<u32>,
}

impl 探索会话 {
    /// 创建新的探索会话
    pub fn 新建(
        用户id: u64,
        大陆id: u32,
        初始位置: 探索位置,
        初始能源: f32,
        已探索位图: Vec<u8>,
    ) -> Self {
        let 时间戳 = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;

        探索会话 {
            用户id,
            大陆id,
            当前位置: 初始位置,
            初始能源,
            剩余能源: 初始能源,
            已探索位图,
            开始时间: 时间戳,
            触发剧情节点数: 0,
            已触发事件: HashSet::new(),
        }
    }

    fn 持久化快照(&self) -> 持久化探索会话 {
        let mut 已触发事件: Vec<u32> = self.已触发事件.iter().copied().collect();
        已触发事件.sort_unstable();
        持久化探索会话 { 用户id: self.用户id, 大陆id: self.大陆id,
            x坐标: self.当前位置.x坐标, y坐标: self.当前位置.y坐标,
            初始能源: self.初始能源, 剩余能源: self.剩余能源,
            已探索位图: self.已探索位图.clone(), 开始时间: self.开始时间,
            触发剧情节点数: self.触发剧情节点数, 已触发事件 }
    }

    fn 从持久化(状态: 持久化探索会话) -> Self {
        Self { 用户id: 状态.用户id, 大陆id: 状态.大陆id,
            当前位置: 探索位置 { 大陆id: 状态.大陆id, x坐标: 状态.x坐标, y坐标: 状态.y坐标 },
            初始能源: 状态.初始能源, 剩余能源: 状态.剩余能源,
            已探索位图: 状态.已探索位图, 开始时间: 状态.开始时间,
            触发剧情节点数: 状态.触发剧情节点数,
            已触发事件: 状态.已触发事件.into_iter().collect() }
    }

    /// 计算位图索引
    fn 计算位图索引(
        &self, x: i32, y: i32, 大陆宽度: u32, 大陆高度: u32
    ) -> Option<usize> {
        let 宽度 = 大陆宽度 as i32;
        let 高度 = 大陆高度 as i32;
        if x < 0 || y < 0 || x >= 宽度 || y >= 高度 {
            return None;
        }
        let 索引 = (y as usize) * (大陆宽度 as usize) + (x as usize);
        Some(索引)
    }

    /// 检查格子是否已探索
    pub fn 是否已探索(&self, x: i32, y: i32, 大陆宽度: u32, 大陆高度: u32) -> bool {
        if let Some(索引) = self.计算位图索引(x, y, 大陆宽度, 大陆高度) {
            let 字节索引 = 索引 / 8;
            let 位偏移 = 索引 % 8;
            if 字节索引 < self.已探索位图.len() {
                return (self.已探索位图[字节索引] >> 位偏移) & 1 == 1;
            }
        }
        false
    }

    /// 标记格子为已探索
    pub fn 标记已探索(
        &mut self, x: i32, y: i32, 大陆宽度: u32, 大陆高度: u32
    ) -> bool {
        if let Some(索引) = self.计算位图索引(x, y, 大陆宽度, 大陆高度) {
            let 字节索引 = 索引 / 8;
            let 位偏移 = 索引 % 8;
            if 字节索引 < self.已探索位图.len() {
                let 原有值 = self.已探索位图[字节索引];
                let 新值 = 原有值 | (1 << 位偏移);
                self.已探索位图[字节索引] = 新值;
                return 原有值 != 新值; // 返回是否新揭开
            }
        }
        false
    }

    /// 揭开目标格子及周围3x3区域的迷雾
    pub fn 揭开迷雾(
        &mut self,
        中心x: i32,
        中心y: i32,
        大陆宽度: u32,
        大陆高度: u32,
    ) -> Vec<u32> {
        let mut 新揭开格子 = Vec::new();

        for dy in -1..=1 {
            for dx in -1..=1 {
                let x = 中心x + dx;
                let y = 中心y + dy;

                if !self.是否已探索(x, y, 大陆宽度, 大陆高度) {
                    if self.标记已探索(x, y, 大陆宽度, 大陆高度) {
                        新揭开格子.push(self.计算格子id(x, y, 大陆宽度));
                    }
                }
            }
        }

        新揭开格子
    }

    /// 计算格子ID（用于事件触发推送）
    fn 计算格子id(&self, x: i32, y: i32, 大陆宽度: u32) -> u32 {
        (y as u32) * 大陆宽度 + (x as u32)
    }

    /// 计算移动后的新位置
    pub fn 计算新位置(&self, 方向: &移动方向) -> (i32, i32) {
        let (dx, dy) = match 方向 {
            移动方向::北 => (0, -1),
            移动方向::东北 => (1, -1),
            移动方向::东 => (1, 0),
            移动方向::东南 => (1, 1),
            移动方向::南 => (0, 1),
            移动方向::西南 => (-1, 1),
            移动方向::西 => (-1, 0),
            移动方向::西北 => (-1, -1),
        };

        (self.当前位置.x坐标 + dx, self.当前位置.y坐标 + dy)
    }

    /// 计算移动能源消耗
    pub fn 计算移动能源消耗(
        &self,
        方向: &移动方向,
        地形: &地形类型,
        星域缓存: &星域缓存,
    ) -> f32 {
        let 基础消耗 = 星域缓存.地形能源消耗表.get(地形).copied().unwrap_or(1.0);

        // 对角线移动能源消耗 ×1.4
        let 乘数 = match 方向 {
            移动方向::北 | 移动方向::东 | 移动方向::南 | 移动方向::西 => 1.0,
            移动方向::东北 | 移动方向::东南 | 移动方向::西南 | 移动方向::西北 => {
                1.4
            }
        };

        基础消耗 * 乘数
    }
}

// ── 探索处理器 ──────────────────────────────────────────────────────

/// 探索处理器
pub struct 探索处理器 {
    pub 活跃会话: Arc<DashMap<u64, 探索会话>>, // 键=用户id
    pub 星域缓存: Arc<tokio::sync::RwLock<星域缓存>>,
    pub 数据库: Arc<数据库>,
}

impl 探索处理器 {
    fn 地形是否可通行(地形: &地形类型) -> bool {
        matches!(地形, 地形类型::平原 | 地形类型::森林 | 地形类型::沙漠)
    }

    fn 构造事件提示(事件类型: &事件类型, 事件数据: &toml::Value) -> String {
        let 名称 = 事件数据.get("名称").and_then(|v| v.as_str()).unwrap_or("未知事件");
        let 描述 = 事件数据.get("描述").and_then(|v| v.as_str()).unwrap_or("");
        match 事件类型 {
            事件类型::遭遇战 => format!("发现敌人：{}。{}", 名称, 描述),
            事件类型::拾取 => {
                let 奖励文本 = 事件数据.get("奖励文本").and_then(|v| v.as_str()).unwrap_or("获得了一些物资");
                format!("发现{}。{}", 名称, 奖励文本)
            }
            事件类型::剧情节点 => format!("调查到{}。{}", 名称, 描述),
            事件类型::补给站 => format!("抵达{}。{}", 名称, 描述),
        }
    }

    /// 创建新的探索处理器
    pub fn 新建(
        星域缓存: Arc<tokio::sync::RwLock<星域缓存>>, 数据库: Arc<数据库>
    ) -> Self {
        探索处理器 {
            活跃会话: Arc::new(DashMap::new()),
            星域缓存,
            数据库,
        }
    }

    fn 保存会话(&self, 会话: &探索会话) -> 结果<()> {
        let 连接 = self.数据库.获取连接().map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        探索数据库::保存探索会话(&连接, &会话.持久化快照())
    }

    fn 确保会话已恢复(&self, 用户id: u64) -> 结果<()> {
        let 连接 = self.数据库.获取连接().map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        match 探索数据库::查询探索会话(&连接, 用户id)? {
            Some(状态) if !self.活跃会话.contains_key(&用户id) => { self.活跃会话.insert(用户id, 探索会话::从持久化(状态)); }
            None => { self.活跃会话.remove(&用户id); }
            _ => {}
        }
        Ok(())
    }

    /// 开始探索会话
    pub async fn 开始探索(
        &self, 用户id: u64, 大陆id: u32, 初始能源: f32
    ) -> 结果<()> {
        // 检查是否已有活跃会话
        if self.活跃会话.contains_key(&用户id) {
            return Err(错误类型::服务器错误(
                "已有活跃的探索会话".to_string(),
            ));
        }

        // 从数据库加载探索进度
        let 连接 = self
            .数据库
            .获取连接()
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        let 已探索位图 = match 探索数据库::查询探索进度(&连接, 用户id, 大陆id)? {
            Some(进度) => 进度.已探索位图,
            None => {
                // 创建新的探索进度
                let (大陆宽度, 大陆高度) = self.获取大陆尺寸(大陆id).await?;
                let 位图大小 = ((大陆宽度 * 大陆高度 + 7) / 8) as usize;
                探索数据库::创建探索进度(&连接, 用户id, 大陆id, 位图大小)?;
                vec![0u8; 位图大小]
            }
        };
        drop(连接);

        // 获取大陆的第一个格子作为初始位置（简化处理）
        let 初始位置 = 探索位置 {
            大陆id,
            x坐标: 0,
            y坐标: 0,
        };

        // 创建探索会话
        let 会话 = 探索会话::新建(用户id, 大陆id, 初始位置, 初始能源, 已探索位图);

        let mut 会话 = 会话;
        let (大陆宽度, 大陆高度) = self.获取大陆尺寸(大陆id).await?;
        会话.揭开迷雾(0, 0, 大陆宽度, 大陆高度);
        self.保存会话(&会话)?;
        self.活跃会话.insert(用户id, 会话);

        info!("用户 {} 开始探索大陆 {}", 用户id, 大陆id);
        Ok(())
    }

    /// 结束探索会话
    pub async fn 结束探索(&self, 用户id: u64) -> 结果<探索结算> {
        self.结束探索并扣费(用户id, 0.0).await
    }

    async fn 结束探索并扣费(&self, 用户id: u64, 额外扣除能源: f32) -> 结果<探索结算> {
        self.确保会话已恢复(用户id)?;
        let 会话 = match self.活跃会话.get(&用户id) {
            Some(会话) => 会话.clone(),
            None => {
                return Err(错误类型::服务器错误(
                    "没有活跃的探索会话".to_string(),
                ));
            }
        };

        // 保存探索进度到数据库
        let mut 连接 = self
            .数据库
            .获取连接()
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        探索数据库::结算探索会话(&mut 连接, &会话.持久化快照(), 额外扣除能源)?;
        self.活跃会话.remove(&用户id);

        // 计算探索结算
        let 结算 = 探索结算 {
            消耗能源: (会话.初始能源 - 会话.剩余能源).max(0.0),
            获得经验值: 0,
            获得能源: 0.0,
            触发剧情节点数: 会话.触发剧情节点数,
        };

        info!("用户 {} 结束探索大陆 {}", 用户id, 会话.大陆id);
        Ok(结算)
    }

    /// 处理探索移动请求
    pub async fn 处理探索移动请求(
        &self,
        用户id: u64,
        请求: &探索移动请求,
    ) -> 结果<探索移动响应> {
        self.确保会话已恢复(用户id)?;
        // 获取会话（可变借用）
        let mut 会话 = match self.活跃会话.get_mut(&用户id) {
            Some(会话) => 会话,
            None => {
                return Ok(探索移动响应 {
                    成功: false,
                    消息: "没有活跃的探索会话".to_string(),
                    新位置: None,
                    消耗能源: 0.0,
                    已揭开格子: vec![],
                    触发事件: None,
                });
            }
        };

        // 计算新位置
        let (新x, 新y) = 会话.计算新位置(&请求.方向);

        // 验证新位置是否合法
        let (大陆宽度, 大陆高度) = match self.获取大陆尺寸(会话.大陆id).await {
            Ok(尺寸) => 尺寸,
            Err(e) => {
                return Ok(探索移动响应 {
                    成功: false,
                    消息: e.to_string(),
                    新位置: None,
                    消耗能源: 0.0,
                    已揭开格子: vec![],
                    触发事件: None,
                });
            }
        };
        if 新x < 0 || 新y < 0 || 新x >= 大陆宽度 as i32 || 新y >= 大陆高度 as i32 {
            return Ok(探索移动响应 {
                成功: false,
                消息: "移动超出边界".to_string(),
                新位置: None,
                消耗能源: 0.0,
                已揭开格子: vec![],
                触发事件: None,
            });
        }

        // 获取地形类型
        let 星域缓存 = self.星域缓存.read().await;
        let 目标格子 = match 星域缓存.格子索引.get(&(会话.大陆id, 新x, 新y)) {
            Some(格子) => 格子,
            None => {
                return Ok(探索移动响应 {
                    成功: false,
                    消息: "目标格子不存在".to_string(),
                    新位置: None,
                    消耗能源: 0.0,
                    已揭开格子: vec![],
                    触发事件: None,
                });
            }
        };

        if !Self::地形是否可通行(&目标格子.地形类型) {
            return Ok(探索移动响应 {
                成功: false,
                消息: "该地块无法通行".to_string(),
                新位置: None,
                消耗能源: 0.0,
                已揭开格子: vec![],
                触发事件: None,
            });
        }

        // 计算能源消耗
        let 消耗能源 = 会话.计算移动能源消耗(&请求.方向, &目标格子.地形类型, &星域缓存);

        // 检查能源是否充足
        if 会话.剩余能源 < 消耗能源 {
            return Ok(探索移动响应 {
                成功: false,
                消息: "能源不足".to_string(),
                新位置: None,
                消耗能源: 0.0,
                已揭开格子: vec![],
                触发事件: None,
            });
        }

        // 更新位置
        会话.当前位置.x坐标 = 新x;
        会话.当前位置.y坐标 = 新y;
        会话.剩余能源 -= 消耗能源;

        // 揭开迷雾
        let 已揭开格子 = 会话.揭开迷雾(新x, 新y, 大陆宽度, 大陆高度);

        let mut 反馈消息 = "移动成功".to_string();
        let mut 触发事件 = None;

        // 检查格子事件
        if let Some(事件id) = 目标格子.事件id {
            if 会话.已触发事件.contains(&事件id) {
                反馈消息 = "移动成功，这里已经调查过了".to_string();
            } else {
                debug!("格子 ({}, {}) 有事件 {}", 新x, 新y, 事件id);

                if let Some(事件) = 星域缓存.事件表.get(&事件id) {
                    match 事件.事件类型 {
                        事件类型::遭遇战 => {
                            info!("触发遭遇战事件 {}，位置 ({}, {})", 事件id, 新x, 新y);
                            反馈消息 = Self::构造事件提示(&事件.事件类型, &事件.事件数据);
                        }
                        事件类型::拾取 => {
                            info!("触发拾取事件 {}，位置 ({}, {})", 事件id, 新x, 新y);
                            let 奖励能源 = 事件.事件数据.get("奖励能源").and_then(|v| v.as_integer()).unwrap_or(0) as f32;
                            let 奖励经验 = 事件.事件数据.get("奖励经验").and_then(|v| v.as_integer()).unwrap_or(0) as u64;
                            if let Ok(连接) = self.数据库.获取连接() {
                                if 奖励能源 > 0.0 { 探索数据库::增加能源(&连接, 用户id, 奖励能源)?; }
                                if 奖励经验 > 0 {
                                    if let Ok(Some(队伍)) = crate::server::battle_db::战斗数据库::查询携行队伍(&连接, 用户id) {
                                        if let Some(实例id) = 队伍.first() {
                                            连接.execute("UPDATE 生灵 SET 经验值=经验值+?1 WHERE id=?2 AND 用户id=?3",
                                                rusqlite::params![奖励经验 as i64, *实例id as i64, 用户id as i64])
                                                .map_err(|e| 错误类型::数据库错误(e.to_string()))?;
                                        }
                                    }
                                }
                            }
                            反馈消息 = Self::构造事件提示(&事件.事件类型, &事件.事件数据);
                        }
                        事件类型::剧情节点 => {
                            info!("触发剧情节点事件 {}，位置 ({}, {})", 事件id, 新x, 新y);
                            会话.触发剧情节点数 += 1;
                            反馈消息 = Self::构造事件提示(&事件.事件类型, &事件.事件数据);
                        }
                        事件类型::补给站 => {
                            info!("触发补给站事件 {}，位置 ({}, {})", 事件id, 新x, 新y);
                            if let Some(恢复体力) =
                                事件.事件数据.get("恢复体力").and_then(|v| v.as_integer())
                            {
                                会话.剩余能源 += 恢复体力 as f32;
                            }
                            反馈消息 = Self::构造事件提示(&事件.事件类型, &事件.事件数据);
                        }
                    }

                    会话.已触发事件.insert(事件id);
                    触发事件 = Some(crate::common::types::探索事件触发推送 {
                        事件类型: 事件.事件类型.clone(),
                        事件数据: toml::to_string(&事件.事件数据).unwrap_or_default(),
                        位置: 会话.当前位置.clone(),
                    });
                }
            }
        }

        self.保存会话(&会话)?;
        info!("用户 {} 移动到 ({}, {})", 用户id, 新x, 新y);

        Ok(探索移动响应 {
            成功: true,
            消息: 反馈消息,
            新位置: Some(会话.当前位置.clone()),
            消耗能源,
            已揭开格子,
            触发事件,
        })
    }

    pub async fn 处理探索状态请求(&self, 用户id: u64) -> 结果<探索状态响应> {
        self.确保会话已恢复(用户id)?;
        let 待捕获 = self.数据库.查询待捕获生灵(用户id)?;
        let 会话 = match self.活跃会话.get(&用户id) {
            Some(会话) => 会话,
            None => return Ok(探索状态响应 { 成功: true, 消息: "当前没有进行中的探索".to_string(),
                探索中: false, 大陆id: None, 大陆名称: None, 宽度: 0, 高度: 0,
                当前位置: None, 初始能源: 0.0, 剩余能源: 0.0, 格子列表: vec![],
                待捕获战斗id: 待捕获.map(|v| v.0), 待捕获模板编号: 待捕获.map(|v| v.1) }),
        };
        let 星域缓存 = self.星域缓存.read().await;
        let 大陆 = 星域缓存.大陆表.get(&会话.大陆id)
            .ok_or_else(|| 错误类型::服务器错误("探索大陆数据不存在".to_string()))?;
        let 格子列表 = 星域缓存.格子表.get(&会话.大陆id).into_iter().flatten().map(|格子| {
            let 已探索 = 会话.是否已探索(格子.x坐标, 格子.y坐标, 大陆.宽度, 大陆.高度);
            let 事件类型 = if 已探索 { 格子.事件id.and_then(|id| 星域缓存.事件表.get(&id)).map(|e| e.事件类型.clone()) } else { None };
            探索格子视图 { 格子id: 格子.格子id, x坐标: 格子.x坐标, y坐标: 格子.y坐标,
                地形类型: 格子.地形类型.clone(), 可通行: Self::地形是否可通行(&格子.地形类型), 已探索,
                事件类型, 事件已触发: 格子.事件id.map(|id| 会话.已触发事件.contains(&id)).unwrap_or(false) }
        }).collect();
        Ok(探索状态响应 { 成功: true, 消息: "探索状态已同步".to_string(), 探索中: true,
            大陆id: Some(会话.大陆id), 大陆名称: Some(大陆.名称.clone()), 宽度: 大陆.宽度, 高度: 大陆.高度,
            当前位置: Some(会话.当前位置.clone()), 初始能源: 会话.初始能源, 剩余能源: 会话.剩余能源,
            格子列表, 待捕获战斗id: 待捕获.map(|v| v.0), 待捕获模板编号: 待捕获.map(|v| v.1) })
    }

    /// 处理旅行请求
    pub async fn 处理旅行请求(
        &self, 用户id: u64, 请求: &旅行请求
    ) -> 结果<旅行响应> {
        info!("用户 {} 请求旅行到 {:?}", 用户id, 请求.目标类型);

        // 1. 验证旅行目标是否合法
        let 目标合法 = self
            .验证旅行目标(用户id, &请求.目标类型, 请求.目标id)
            .await?;
        if !目标合法 {
            return Ok(旅行响应 {
                成功: false,
                消息: "旅行目标不合法（未探测或超出范围）".to_string(),
                剩余能源: self.查询玩家能源(用户id).await?,
            });
        }

        // 2. 计算旅行能源消耗
        let 能源消耗 = self
            .计算旅行能源消耗(用户id, &请求.目标类型, 请求.目标id)
            .await?;

        // 3. 检查能源预算是否充足
        let 当前能源 = self.查询玩家能源(用户id).await?;
        if 当前能源 < 能源消耗 {
            return Ok(旅行响应 {
                成功: false,
                消息: format!("能源不足（需要 {}，当前 {}）", 能源消耗, 当前能源),
                剩余能源: 当前能源,
            });
        }

        // 4. 扣除能源并更新玩家资源
        let 连接 = self
            .数据库
            .获取连接()
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        探索数据库::扣减能源(&连接, 用户id, 能源消耗)?;

        // 5. 更新玩家当前位置（根据旅行目标类型）
        // TODO: 在后续版本中实现位置跟踪

        let 剩余能源 = self.查询玩家能源(用户id).await?;
        info!(
            "用户 {} 旅行成功，消耗能源 {}，剩余能源 {}",
            用户id, 能源消耗, 剩余能源
        );

        Ok(旅行响应 {
            成功: true,
            消息: "旅行成功".to_string(),
            剩余能源,
        })
    }

    /// 验证旅行目标是否合法
    async fn 验证旅行目标(
        &self,
        _用户id: u64,
        目标类型: &旅行目标类型,
        _目标id: u32,
    ) -> 结果<bool> {
        let 星域缓存 = self.星域缓存.read().await;

        match 目标类型 {
            旅行目标类型::星域(星域id) => {
                // 验证星域是否存在
                if !星域缓存.星域表.contains_key(星域id) {
                    return Ok(false);
                }

                // TODO: 验证玩家是否已经探测过该星域
                // 暂时返回 true（简化实现）
                Ok(true)
            }
            旅行目标类型::星球(星球id) => {
                // 验证星球是否存在
                let 星球 = match 星域缓存.星球表.get(星球id) {
                    Some(星球) => 星球,
                    None => return Ok(false),
                };

                // 验证星球所属星域是否合法
                if !星域缓存.星域表.contains_key(&星球.所属星域id) {
                    return Ok(false);
                }

                // TODO: 验证玩家是否已经探测过该星球
                // 暂时返回 true（简化实现）
                Ok(true)
            }
        }
    }

    /// 计算旅行能源消耗
    async fn 计算旅行能源消耗(
        &self,
        _用户id: u64,
        目标类型: &旅行目标类型,
        _目标id: u32,
    ) -> 结果<f32> {
        let _星域缓存 = self.星域缓存.read().await;

        // 基础能源消耗
        let 基础消耗 = 10.0;

        // 根据目标类型调整消耗
        let 调整后消耗 = match 目标类型 {
            旅行目标类型::星域(_星域id) => {
                // 星域旅行消耗更多能源
                基础消耗 * 2.0
            }
            旅行目标类型::星球(_星球id) => {
                // 星球旅行消耗基础能源
                基础消耗
            }
        };

        // TODO: 根据地形类型和距离调整能源消耗
        // 暂时返回固定消耗
        Ok(调整后消耗)
    }

    /// 查询玩家能源
    async fn 查询玩家能源(&self, 用户id: u64) -> 结果<f32> {
        let 连接 = self
            .数据库
            .获取连接()
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        探索数据库::查询能源总量(&连接, 用户id)
    }

    /// 处理派出探测舱请求
    pub async fn 处理派出探测舱请求(
        &self,
        用户id: u64,
        请求: &派出探测舱请求,
    ) -> 结果<派出探测舱响应> {
        info!(
            "用户 {} 请求派出探测舱，大陆={}，预算={}",
            用户id, 请求.目标大陆id, 请求.能源预算
        );

        if 请求.能源预算 <= 0.0 {
            return Ok(派出探测舱响应 {
                成功: false,
                消息: "能源预算必须大于 0".to_string(),
                剩余能源: self.查询玩家能源(用户id).await.unwrap_or(0.0),
            });
        }

        let 大陆存在 = {
            let 星域缓存 = self.星域缓存.read().await;
            星域缓存.大陆表.contains_key(&请求.目标大陆id)
        };
        if !大陆存在 {
            return Ok(派出探测舱响应 {
                成功: false,
                消息: "目标大陆不存在或星域数据未加载".to_string(),
                剩余能源: self.查询玩家能源(用户id).await.unwrap_or(0.0),
            });
        }

        self.确保会话已恢复(用户id)?;
        if self.活跃会话.contains_key(&用户id) {
            return Ok(派出探测舱响应 {
                成功: false,
                消息: "已有活跃的探索会话".to_string(),
                剩余能源: self.查询玩家能源(用户id).await.unwrap_or(0.0),
            });
        }

        let 当前能源 = self.查询玩家能源(用户id).await.unwrap_or(0.0);
        if 当前能源 < 请求.能源预算 {
            return Ok(派出探测舱响应 {
                成功: false,
                消息: format!(
                    "能源不足（需要 {:.1}，当前 {:.1}）",
                    请求.能源预算, 当前能源
                ),
                剩余能源: 当前能源,
            });
        }

        {
            let 连接 = self
                .数据库
                .获取连接()
                .map_err(|e| 错误类型::数据库错误(e.to_string()))?;
            探索数据库::扣减能源(&连接, 用户id, 请求.能源预算)?;
        }

        match self.开始探索(用户id, 请求.目标大陆id, 请求.能源预算).await {
            Ok(()) => Ok(派出探测舱响应 {
                成功: true,
                消息: "探测舱已派出，探索会话已建立".to_string(),
                剩余能源: 请求.能源预算,
            }),
            Err(e) => {
                warn!("派出探测舱失败: {}", e);
                if let Ok(连接) = self.数据库.获取连接() {
                    let _ = 探索数据库::增加能源(&连接, 用户id, 请求.能源预算);
                }
                Ok(派出探测舱响应 {
                    成功: false,
                    消息: format!("派出探测舱失败: {}", e),
                    剩余能源: self.查询玩家能源(用户id).await.unwrap_or(0.0),
                })
            }
        }
    }

    /// 处理救援请求
    pub async fn 处理救援请求(&self, 用户id: u64) -> 结果<救援响应> {
        info!("用户 {} 请求救援", 用户id);
        self.确保会话已恢复(用户id)?;

        // 1. 检查是否有活跃的探索会话
        if !self.活跃会话.contains_key(&用户id) {
            return Ok(救援响应 {
                成功: false,
                消息: "没有活跃的探索会话".to_string(),
                扣除能源: 0.0,
                剩余能源: self.查询玩家能源(用户id).await?,
            });
        }

        // 2. 计算返程能源（当前位置到塞蒙空间站的1.1倍能源）
        let 返程能源 = self.计算返程能源(用户id).await?;
        let 扣除能源 = 返程能源 * 1.1;

        // 3. 返还未用预算、扣除救援费并结束会话。
        let _结算 = self.结束探索并扣费(用户id, 扣除能源).await?;

        // 5. 返回救援响应
        let 剩余能源 = self.查询玩家能源(用户id).await?;
        info!(
            "用户 {} 救援成功，扣除能源 {}，剩余能源 {}",
            用户id, 扣除能源, 剩余能源
        );

        Ok(救援响应 {
            成功: true,
            消息: "救援成功，已返回塞蒙空间站".to_string(),
            扣除能源,
            剩余能源,
        })
    }

    /// 计算返程能源（当前位置到塞蒙空间站）
    async fn 计算返程能源(&self, 用户id: u64) -> 结果<f32> {
        // 获取用户的探索会话
        let _会话 = match self.活跃会话.get(&用户id) {
            Some(会话) => 会话,
            None => {
                return Err(错误类型::服务器错误(
                    "没有活跃的探索会话".to_string(),
                ));
            }
        };

        // 简化实现：返程能源固定为 20.0
        // TODO: 根据实际位置到塞蒙空间站的距离计算返程能源
        let 返程能源 = 20.0;

        Ok(返程能源)
    }

    /// 获取大陆尺寸（辅助方法）
    async fn 获取大陆尺寸(&self, 大陆id: u32) -> 结果<(u32, u32)> {
        let 星域缓存 = self.星域缓存.read().await;
        let 大陆 = 星域缓存
            .大陆表
            .get(&大陆id)
            .ok_or_else(|| 错误类型::服务器错误("大陆不存在".to_string()))?;
        Ok((大陆.宽度, 大陆.高度))
    }

    /// 检查用户是否有活跃的探索会话
    pub fn 是否有活跃会话(&self, 用户id: u64) -> bool {
        self.活跃会话.contains_key(&用户id)
    }

    /// 获取用户的探索会话（只读）
    pub fn 获取会话(
        &self,
        用户id: u64,
    ) -> Option<dashmap::mapref::one::Ref<'_, u64, 探索会话>> {
        self.活跃会话.get(&用户id)
    }

    /// 处理剧情对话请求（简化实现）
    pub async fn 处理剧情对话请求(
        &self,
        用户id: u64,
        _请求: &crate::common::types::剧情对话请求,
    ) -> 结果<剧情对话响应> {
        info!("用户 {} 请求剧情对话（简化实现）", 用户id);
        // TODO: 在后续版本中实现完整的剧情对话逻辑
        Ok(剧情对话响应 {
            成功: true,
            消息: "剧情对话功能开发中".to_string(),
            对话序列: vec![],
            有选项: false,
            选项列表: vec![],
        })
    }

    /// 处理玩家资源请求（简化实现）
    pub async fn 处理玩家资源请求(&self, 用户id: u64) -> 结果<玩家资源响应> {
        info!("用户 {} 请求玩家资源", 用户id);
        let 连接 = self
            .数据库
            .获取连接()
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        let 能源总量 = 探索数据库::查询能源总量(&连接, 用户id)?;
        Ok(玩家资源响应 { 能源总量 })
    }

    /// 处理退出探索请求（简化实现）
    pub async fn 处理退出探索请求(&self, 用户id: u64) -> 结果<退出探索响应> {
        info!("用户 {} 请求退出探索", 用户id);

        match self.结束探索(用户id).await {
            Ok(结算) => Ok(退出探索响应 {
                成功: true,
                消息: "退出探索成功".to_string(),
                结算: Some(结算),
            }),
            Err(e) => Ok(退出探索响应 {
                成功: false,
                消息: format!("退出探索失败: {}", e),
                结算: None,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::types::{大陆, 格子};
    use std::collections::HashMap;
    use tokio::sync::RwLock;

    fn 测试星域缓存() -> 星域缓存 {
        let mut 大陆表 = HashMap::new();
        大陆表.insert(
            1,
            大陆 {
                大陆id: 1,
                所属星球id: 1,
                名称: "测试大陆".to_string(),
                描述: None,
                宽度: 2,
                高度: 3,
                生态系统预留: String::new(),
            },
        );

        let mut 格子表 = HashMap::new();
        let mut 格子索引 = HashMap::new();
        let mut 格子列表 = Vec::new();
        for y in 0..3 {
            for x in 0..2 {
                let 格子 = 格子 {
                    格子id: (y * 2 + x) as u32,
                    所属大陆id: 1,
                    x坐标: x,
                    y坐标: y,
                    地形类型: 地形类型::平原,
                    高度: 0.0,
                    初始迷雾: true,
                    事件id: None,
                };
                格子索引.insert((1, x, y), 格子.clone());
                格子列表.push(格子);
            }
        }
        格子表.insert(1, 格子列表);

        let mut 地形能源消耗表 = HashMap::new();
        地形能源消耗表.insert(地形类型::平原, 1.0);

        星域缓存 {
            星域表: HashMap::new(),
            星球表: HashMap::new(),
            大陆表,
            格子表,
            格子索引,
            事件表: HashMap::new(),
            事件链表: HashMap::new(),
            事件链节点表: HashMap::new(),
            剧情节点表: HashMap::new(),
            地形能源消耗表,
        }
    }

    fn 测试处理器() -> 探索处理器 {
        let 数据库 = Arc::new(数据库::内存数据库().expect("内存数据库初始化应成功"));
        探索处理器::新建(Arc::new(RwLock::new(测试星域缓存())), 数据库)
    }

    #[tokio::test]
    async fn test_派出探测舱扣除预算并结算移动消耗() {
        let 处理器 = 测试处理器();
        let 用户id = 1u64;
        {
            let 连接 = 处理器.数据库.获取连接().unwrap();
            探索数据库::增加能源(&连接, 用户id, 100.0).unwrap();
        }

        let 派出响应 = 处理器
            .处理派出探测舱请求(
                用户id,
                &派出探测舱请求 {
                    目标大陆id: 1,
                    能源预算: 10.0,
                },
            )
            .await
            .unwrap();
        assert!(派出响应.成功);
        assert!((派出响应.剩余能源 - 10.0).abs() < 0.001);

        {
            let 连接 = 处理器.数据库.获取连接().unwrap();
            let 玩家余额 = 探索数据库::查询能源总量(&连接, 用户id).unwrap();
            assert!((玩家余额 - 90.0).abs() < 0.001, "玩家余额应扣除探测舱预算");
        }

        let 移动响应 = 处理器
            .处理探索移动请求(
                用户id,
                &探索移动请求 {
                    方向: 移动方向::东
                },
            )
            .await
            .unwrap();
        assert!(移动响应.成功);
        assert!((移动响应.消耗能源 - 1.0).abs() < 0.001);

        let 退出响应 = 处理器.处理退出探索请求(用户id).await.unwrap();
        assert!(退出响应.成功);
        let 结算 = 退出响应.结算.expect("退出成功应返回结算");
        assert!(
            (结算.消耗能源 - 1.0).abs() < 0.001,
            "结算应记录本次移动消耗"
        );
        {
            let 连接 = 处理器.数据库.获取连接().unwrap();
            let 玩家余额 = 探索数据库::查询能源总量(&连接, 用户id).unwrap();
            assert!((玩家余额 - 99.0).abs() < 0.001, "退出后应退回未消耗的探索能源");
        }
    }

    #[tokio::test]
    async fn test_派出探测舱能源不足时不创建会话() {
        let 处理器 = 测试处理器();
        let 响应 = 处理器
            .处理派出探测舱请求(
                1,
                &派出探测舱请求 {
                    目标大陆id: 1,
                    能源预算: 10.0,
                },
            )
            .await
            .unwrap();

        assert!(!响应.成功);
        assert!(!处理器.是否有活跃会话(1));
    }

    #[tokio::test]
    async fn test_探索会话在处理器重建后恢复并可正常结算() {
        let 数据库 = Arc::new(数据库::内存数据库().expect("内存数据库初始化应成功"));
        let 星域缓存 = Arc::new(RwLock::new(测试星域缓存()));
        let 用户id = 6u64;
        {
            let 连接 = 数据库.获取连接().unwrap();
            探索数据库::增加能源(&连接, 用户id, 100.0).unwrap();
        }

        let 第一处理器 = 探索处理器::新建(Arc::clone(&星域缓存), Arc::clone(&数据库));
        let 派出 = 第一处理器.处理派出探测舱请求(
            用户id,
            &派出探测舱请求 { 目标大陆id: 1, 能源预算: 10.0 },
        ).await.unwrap();
        assert!(派出.成功);
        let 移动 = 第一处理器.处理探索移动请求(
            用户id,
            &探索移动请求 { 方向: 移动方向::东 },
        ).await.unwrap();
        assert!(移动.成功);
        drop(第一处理器);

        let 第二处理器 = 探索处理器::新建(星域缓存, Arc::clone(&数据库));
        let 状态 = 第二处理器.处理探索状态请求(用户id).await.unwrap();
        assert!(状态.探索中);
        assert_eq!(状态.当前位置.as_ref().map(|位置| (位置.x坐标, 位置.y坐标)), Some((1, 0)));
        assert!((状态.剩余能源 - 9.0).abs() < 0.001);
        assert!(状态.格子列表.iter().any(|格子| 格子.已探索));

        let 退出 = 第二处理器.处理退出探索请求(用户id).await.unwrap();
        assert!(退出.成功);
        let 连接 = 数据库.获取连接().unwrap();
        assert!(探索数据库::查询探索会话(&连接, 用户id).unwrap().is_none());
        assert!((探索数据库::查询能源总量(&连接, 用户id).unwrap() - 99.0).abs() < 0.001);
    }

    #[tokio::test]
    async fn test_移动到不可通行水域时失败() {
        let 处理器 = 探索处理器::新建(
            Arc::new(RwLock::new(crate::server::star_region_db::星域缓存::测试原型缓存())),
            Arc::new(数据库::内存数据库().expect("内存数据库初始化应成功")),
        );
        let 用户id = 7u64;
        {
            let 连接 = 处理器.数据库.获取连接().unwrap();
            探索数据库::增加能源(&连接, 用户id, 50.0).unwrap();
        }

        let 派出响应 = 处理器
            .处理派出探测舱请求(
                用户id,
                &派出探测舱请求 {
                    目标大陆id: 1,
                    能源预算: 10.0,
                },
            )
            .await
            .unwrap();
        assert!(派出响应.成功);

        let 第一步 = 处理器
            .处理探索移动请求(
                用户id,
                &探索移动请求 { 方向: 移动方向::南 },
            )
            .await
            .unwrap();
        assert!(第一步.成功);

        let 第二步 = 处理器
            .处理探索移动请求(
                用户id,
                &探索移动请求 { 方向: 移动方向::南 },
            )
            .await
            .unwrap();
        assert!(!第二步.成功);
        assert_eq!(第二步.消息, "该地块无法通行");
    }

    #[tokio::test]
    async fn test_补给站事件不会重复触发() {
        let 处理器 = 探索处理器::新建(
            Arc::new(RwLock::new(crate::server::star_region_db::星域缓存::测试原型缓存())),
            Arc::new(数据库::内存数据库().expect("内存数据库初始化应成功")),
        );
        let 用户id = 8u64;
        {
            let 连接 = 处理器.数据库.获取连接().unwrap();
            探索数据库::增加能源(&连接, 用户id, 50.0).unwrap();
        }

        let 派出响应 = 处理器
            .处理派出探测舱请求(
                用户id,
                &派出探测舱请求 {
                    目标大陆id: 1,
                    能源预算: 20.0,
                },
            )
            .await
            .unwrap();
        assert!(派出响应.成功);

        {
            let mut 会话 = 处理器.活跃会话.get_mut(&用户id).unwrap();
            会话.当前位置.x坐标 = 3;
            会话.当前位置.y坐标 = 2;
        }

        let 第一次 = 处理器
            .处理探索移动请求(
                用户id,
                &探索移动请求 { 方向: 移动方向::东 },
            )
            .await
            .unwrap();
        assert!(第一次.成功);
        assert!(第一次.触发事件.is_some());

        let 第一步回退 = 处理器
            .处理探索移动请求(
                用户id,
                &探索移动请求 { 方向: 移动方向::西 },
            )
            .await
            .unwrap();
        assert!(第一步回退.成功);

        let 第二次 = 处理器
            .处理探索移动请求(
                用户id,
                &探索移动请求 { 方向: 移动方向::东 },
            )
            .await
            .unwrap();
        assert!(第二次.成功);
        assert!(第二次.触发事件.is_none());
        assert_eq!(第二次.消息, "移动成功，这里已经调查过了");
    }
}
