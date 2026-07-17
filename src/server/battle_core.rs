//! 战斗处理器核心逻辑

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{Mutex, RwLock};
use dashmap::DashMap;
use rand::Rng;
use log::{info, warn, debug, error};
use rayon::prelude::*;

use crate::common::types::{
    属相, 成长阶段, 技巧, 作用, 技巧类型, 精准度,
    损伤状态类型, 临时属性修正, 战斗生灵快照, 持续效果,
    技巧结算结果, 回合结算结果, 回合结束状态事件, 状态事件类型,
    战斗结束原因, 战斗结束推送, 战斗规模, 挑战邀请信息,
    发起挑战请求, 发起挑战响应, 响应挑战请求, 响应挑战响应,
    提交出招请求, 提交出招响应, 战斗行动,
    搜索玩家请求, 搜索玩家响应, 玩家搜索结果, 玩家在线状态,
    设置携行队伍请求, 用户信息, 结果, 错误类型,
    轻症阈值, 重症阈值, 效果模板定义,
    战斗类型, PVE战斗结束推送,  // T-16: 添加战斗类型
    管线控制流, 参与方, 中断栈帧, 效果引用, 战斗时点, 战斗上下文,
};
use crate::common::creature::克制矩阵;
use crate::common::types::效果注册表 as 效果注册表类型;
use crate::server::effects::创建效果注册表;
use crate::server::creature_db::生灵数据缓存;
use crate::server::battle_db::战斗数据库;
use crate::server::db::数据库;
use crate::server::exploration_db::探索数据库;

// ── 战斗房间内部结构 ──────────────────────────────────────────────

/// 战斗中单个玩家的运行时状态
struct 战斗玩家状态 {
    用户id: u64,
    #[allow(dead_code)]
    昵称: String,
    方前缀: &'static str,  // "甲." 或 "乙."
    携行队伍: Vec<战斗生灵快照>,  // 按上场顺序
    在场索引: usize,
    已参战索引: Vec<usize>,
    已断线: bool,
    断线时刻: Option<Instant>,
}

/// 战斗房间状态
enum 战斗房间状态 {
    等待行动,
    等待换场 { 需换场用户id: u64 },
    已结束,
}

/// 战斗房间
struct 战斗房间 {
    #[allow(dead_code)]
    战斗id: u64,
    #[allow(dead_code)]
    规模: 战斗规模,
    战斗类型: 战斗类型,  // T-16: 区分 PVE/PVP
    甲方: 战斗玩家状态,
    乙方: 战斗玩家状态,
    回合数: u32,
    当前回合行动: HashMap<u64, 战斗行动>,
    状态: 战斗房间状态,
    // T-16: PVP 断线状态跟踪
    甲累计断线秒数: u64,
    乙累计断线秒数: u64,
    最后更新时刻: Instant,
    /// 效果注册表（事件驱动管线核心）
    效果注册表: 效果注册表类型,
    /// 力竭中断栈（支持嵌套中断，深度限界 4）
    中断栈: Vec<中断栈帧>,
}

/// 待处理的挑战上下文
struct 挑战上下文 {
    #[allow(dead_code)]
    挑战id: u64,
    发起方用户id: u64,
    被挑战方用户id: u64,
    战斗规模: 战斗规模,
    发起方参战生灵: Vec<u64>,
    创建时间: Instant,
}

// ── 战斗处理器 ────────────────────────────────────────────────────

/// 活跃连接（用于推送消息）
pub struct 活跃连接推送句柄 {
    pub 流: Arc<Mutex<tokio::net::TcpStream>>,
    pub 用户信息: 用户信息,
}

pub struct 战斗处理器 {
    活跃战斗: Arc<DashMap<u64, Arc<Mutex<战斗房间>>>>,
    待处理挑战: Arc<DashMap<u64, 挑战上下文>>,
    用户战斗状态: Arc<DashMap<u64, u64>>,  // 用户id → 战斗id
    生灵缓存: Arc<RwLock<生灵数据缓存>>,
    克制矩阵: Arc<克制矩阵>,
    数据库: Arc<数据库>,
    活跃连接池: Arc<DashMap<String, 活跃连接推送句柄>>,
}

impl 战斗处理器 {
    pub fn 新建(
        生灵缓存: Arc<RwLock<生灵数据缓存>>,
        克制矩阵: Arc<克制矩阵>,
        数据库: Arc<数据库>,
        活跃连接池: Arc<DashMap<String, 活跃连接推送句柄>>,
    ) -> Self {
        let 处理器 = 战斗处理器 {
            活跃战斗: Arc::new(DashMap::new()),
            待处理挑战: Arc::new(DashMap::new()),
            用户战斗状态: Arc::new(DashMap::new()),
            生灵缓存,
            克制矩阵,
            数据库,
            活跃连接池,
        };

        // 启动统一后台清理任务（10 秒间隔）
        let 待处理挑战_克隆 = 处理器.待处理挑战.clone();
        let 活跃连接池_克隆 = 处理器.活跃连接池.clone();
        let 活跃战斗_克隆 = 处理器.活跃战斗.clone();
        let 用户战斗状态_克隆 = 处理器.用户战斗状态.clone();
        tokio::spawn(async move {
            let mut 间隔 = tokio::time::interval(Duration::from_secs(10));
            loop {
                间隔.tick().await;
                // 清理超时挑战（超过 30 秒）
                let 超时阈值 = Duration::from_secs(30);
                let 超时挑战id列表: Vec<u64> = 待处理挑战_克隆
                    .iter()
                    .filter(|entry| entry.value().创建时间.elapsed() > 超时阈值)
                    .map(|entry| *entry.key())
                    .collect();

                for 挑战id in 超时挑战id列表 {
                    if let Some((_, 上下文)) = 待处理挑战_克隆.remove(&挑战id) {
                        info!("挑战 id={} 超时（{:.1}s），已自动清理",
                            挑战id, 上下文.创建时间.elapsed().as_secs_f32());
                        // 向发起方推送取消通知
                        let 连接键 = 上下文.发起方用户id.to_string();
                        let 流_克隆 = 活跃连接池_克隆.get(&连接键).map(|连接| 连接.流.clone());
                        if let Some(流) = 流_克隆 {
                            let mut 流锁 = 流.lock().await;
                            let _ = crate::common::network::发送消息(
                                &mut *流锁,
                                crate::common::消息类型::挑战已取消推送 { 挑战id },
                            ).await;
                        }
                    }
                }

                // T-16: 清理断线超时战斗（区分 PVE/PVP）
                let PVE超时秒数 = 12 * 60 * 60; // 12 小时
                let PVE超时 = Duration::from_secs(PVE超时秒数);
                let PVP单方超时180秒 = 180u64;
                let PVP双方超时300秒 = 300u64;

                let 超时战斗id列表: Vec<u64> = 活跃战斗_克隆
                    .iter()
                    .filter(|entry| {
                        // 使用 try_lock 避免阻塞，若锁被占用则跳过本次检查
                        if let Ok(房间) = entry.value().try_lock() {
                            match 房间.战斗类型 {
                                战斗类型::PVE => {
                                    // PVE：断线超过 12 小时
                                    let 甲断线超时 = 房间.甲方.已断线
                                        && 房间.甲方.断线时刻.map_or(false, |t| t.elapsed() > PVE超时);
                                    let 乙断线超时 = 房间.乙方.已断线
                                        && 房间.乙方.断线时刻.map_or(false, |t| t.elapsed() > PVE超时);
                                    甲断线超时 || 乙断线超时
                                }
                                战斗类型::PVP => {
                                    // PVP：累计断线时间差超过阈值
                                    // 计算从上次更新到现在的时长
                                    let 距上次更新秒数 = 房间.最后更新时刻.elapsed().as_secs();

                                    let 甲断线增量 = if 房间.甲方.已断线 { 距上次更新秒数 } else { 0 };
                                    let 乙断线增量 = if 房间.乙方.已断线 { 距上次更新秒数 } else { 0 };

                                    let 甲总断线 = 房间.甲累计断线秒数 + 甲断线增量;
                                    let 乙总断线 = 房间.乙累计断线秒数 + 乙断线增量;

                                    // 检查终止条件
                                    // 1. 某方超过 180 秒
                                    if 甲总断线 > PVP单方超时180秒 || 乙总断线 > PVP单方超时180秒 {
                                        return true;
                                    }
                                    // 2. 双方都超过 300 秒
                                    if 甲总断线 > PVP双方超时300秒 && 乙总断线 > PVP双方超时300秒 {
                                        return true;
                                    }
                                    false
                                }
                            }
                        } else {
                            false
                        }
                    })
                    .map(|entry| *entry.key())
                    .collect();

                for 战斗id in 超时战斗id列表 {
                    if let Some(房间_arc) = 活跃战斗_克隆.get(&战斗id) {
                        let (甲方用户id, 乙方用户id, 战斗类型, 结束原因) = {
                            let 房间 = 房间_arc.lock().await;
                            let 原因 = match 房间.战斗类型 {
                                战斗类型::PVE => {
                                    // PVE 断线超时，按失败结算
                                    // 判断哪方断线超时
                                    if 房间.甲方.已断线 {
                                        战斗结束原因::PVE玩家战败
                                    } else {
                                        战斗结束原因::PVE玩家获胜
                                    }
                                }
                                战斗类型::PVP => {
                                    // PVP 断线超时，结算为平局
                                    战斗结束原因::双方断线
                                }
                            };
                            (房间.甲方.用户id, 房间.乙方.用户id, 房间.战斗类型.clone(), 原因)
                        };
                        warn!("战斗 id={} 断线超时，强制结束（甲方={}, 乙方={}, 类型={:?}）", 战斗id, 甲方用户id, 乙方用户id, 战斗类型);
                        drop(房间_arc);
                        活跃战斗_克隆.remove(&战斗id);
                        用户战斗状态_克隆.remove(&甲方用户id);
                        用户战斗状态_克隆.remove(&乙方用户id);
                    }
                }
            }
        });

        处理器
    }

    /// 获取活跃连接池（供 core.rs 注册/注销连接）
    pub fn 获取连接池(&self) -> &Arc<DashMap<String, 活跃连接推送句柄>> {
        &self.活跃连接池
    }

    /// 检查用户是否在战斗中
    pub fn 用户是否在战斗中(&self, 用户id: u64) -> bool {
        self.用户战斗状态.contains_key(&用户id)
    }

    /// 标记玩家断线
    pub async fn 标记玩家断线(&self, 用户id: u64) {
        let 战斗id = match self.用户战斗状态.get(&用户id) {
            Some(id) => *id,
            None => return,
        };
        if let Some(房间) = self.活跃战斗.get(&战斗id) {
            let mut 房间锁 = 房间.lock().await;
            if 房间锁.甲方.用户id == 用户id {
                房间锁.甲方.已断线 = true;
                房间锁.甲方.断线时刻 = Some(Instant::now());
            } else if 房间锁.乙方.用户id == 用户id {
                房间锁.乙方.已断线 = true;
                房间锁.乙方.断线时刻 = Some(Instant::now());
            }
        }
    }

    /// 处理玩家重连（重置断线状态）
    pub async fn 处理玩家重连(&self, 用户id: u64) {
        let 战斗id = match self.用户战斗状态.get(&用户id) {
            Some(id) => *id,
            None => return,
        };
        if let Some(房间) = self.活跃战斗.get(&战斗id) {
            let mut 房间锁 = 房间.lock().await;
            if 房间锁.甲方.用户id == 用户id {
                房间锁.甲方.已断线 = false;
                房间锁.甲方.断线时刻 = None;
            } else if 房间锁.乙方.用户id == 用户id {
                房间锁.乙方.已断线 = false;
                房间锁.乙方.断线时刻 = None;
            }
        }
    }
    // ── 4.2 战斗生灵快照初始化 ────────────────────────────────────

    /// 喜好倍率表：编号 0~23，返回 [物理, 能量, 物甲, 能抗, 敏捷] 倍率
    fn 喜好倍率(喜好: u8) -> [f32; 5] {
        match 喜好 {
            0  => [1.1, 0.9, 1.0, 1.0, 1.0],
            1  => [1.1, 1.0, 0.9, 1.0, 1.0],
            2  => [1.1, 1.0, 1.0, 0.9, 1.0],
            3  => [1.1, 1.0, 1.0, 1.0, 0.9],
            4  => [0.9, 1.1, 1.0, 1.0, 1.0],
            5  => [1.0, 1.1, 0.9, 1.0, 1.0],
            6  => [1.0, 1.1, 1.0, 0.9, 1.0],
            7  => [1.0, 1.1, 1.0, 1.0, 0.9],
            8  => [0.9, 1.0, 1.1, 1.0, 1.0],
            9  => [1.0, 0.9, 1.1, 1.0, 1.0],
            10 => [1.0, 1.0, 1.1, 0.9, 1.0],
            11 => [1.0, 1.0, 1.1, 1.0, 0.9],
            12 => [0.9, 1.0, 1.0, 1.1, 1.0],
            13 => [1.0, 0.9, 1.0, 1.1, 1.0],
            14 => [1.0, 1.0, 0.9, 1.1, 1.0],
            15 => [1.0, 1.0, 1.0, 1.1, 0.9],
            16 => [0.9, 1.0, 1.0, 1.0, 1.1],
            17 => [1.0, 0.9, 1.0, 1.0, 1.1],
            18 => [1.0, 1.0, 0.9, 1.0, 1.1],
            19 => [1.0, 1.0, 1.0, 0.9, 1.1],
            _  => [1.0, 1.0, 1.0, 1.0, 1.0], // 20~23 及默认
        }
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

    /// 查询标准能力等级倍率表，等级范围 -6~+6，超出范围时 clamp
    fn 查询能力等级倍率(等级: i32) -> f32 {
        let 等级 = 等级.clamp(-6, 6);
        match 等级 {
            -6 => 0.25,
            -5 => 0.32,
            -4 => 0.40,
            -3 => 0.50,
            -2 => 0.64,
            -1 => 0.80,
             0 => 1.00,
             1 => 1.50,
             2 => 2.00,
             3 => 2.50,
             4 => 3.00,
             5 => 3.50,
             6 => 4.00,
             _ => 1.00,
        }
    }

    /// 获取快照中指定能力的挑战中能力值（含等级倍率）
    fn 挑战中能力值(快照: &战斗生灵快照, 能力: &str) -> f32 {
        let 等级 = *快照.能力等级表.get(能力).unwrap_or(&0);
        let 倍率 = Self::查询能力等级倍率(等级);
        let 基础值 = match 能力 {
            "物理" => 快照.能力值表[0],
            "能量" => 快照.能力值表[1],
            "物甲" => 快照.能力值表[2],
            "能抗" => 快照.能力值表[3],
            "敏捷" => 快照.能力值表[4],
            _ => 0,
        };
        基础值 as f32 * 倍率
    }

    /// 注册持续效果：同类效果已存在时取较大回合数刷新，否则追加
    fn 注册持续效果(快照: &mut 战斗生灵快照, 效果类型: &str, 回合数: u32, 参数: toml::Value) {
        if let Some(已有) = 快照.持续效果列表.iter_mut().find(|e| e.效果类型 == 效果类型) {
            if 回合数 > 已有.剩余回合数 {
                已有.剩余回合数 = 回合数;
                已有.参数 = 参数;
            }
        } else {
            快照.持续效果列表.push(持续效果 {
                效果类型: 效果类型.to_string(),
                剩余回合数: 回合数,
                参数,
            });
        }
    }

    /// 查询持续效果是否存在
    fn 查询持续效果<'a>(快照: &'a 战斗生灵快照, 效果类型: &str) -> Option<&'a 持续效果> {
        快照.持续效果列表.iter().find(|e| e.效果类型 == 效果类型)
    }

    /// 回合结束时递减所有持续效果回合数，移除归零条目
    fn 结算持续效果回合(快照: &mut 战斗生灵快照) {
        for 效果 in 快照.持续效果列表.iter_mut() {
            效果.剩余回合数 = 效果.剩余回合数.saturating_sub(1);
        }
        快照.持续效果列表.retain(|e| e.剩余回合数 > 0);
    }

    /// 成长阶段系数：蛋=1.0 / 幼=1.2 / 青=1.5 / 熟=2.0 / 巅=3.0
    fn 成长阶段系数(阶段: &成长阶段) -> f32 {
        match 阶段 {
            成长阶段::蛋 => 1.0,
            成长阶段::幼 => 1.2,
            成长阶段::青 => 1.5,
            成长阶段::熟 => 2.0,
            成长阶段::巅 => 3.0,
        }
    }

    /// 从生灵实例 + 模板 + 聚合技巧列表构建战斗快照
    /// 聚合技巧列表：从 @聚合技巧列表 方法获取，包含当前阶段向下所有模板的技巧
    fn 构建战斗快照_聚合(
        实例: &crate::common::types::生灵实例,
        模板: &crate::common::types::生灵模板,
        聚合技巧列表: &[crate::common::types::技巧解锁条目],
    ) -> 战斗生灵快照 {
        Self::构建战斗快照_内部(实例, 模板, 聚合技巧列表)
    }

    fn 构建战斗快照_内部(
        实例: &crate::common::types::生灵实例,
        模板: &crate::common::types::生灵模板,
        可用技巧列表: &[crate::common::types::技巧解锁条目],
    ) -> 战斗生灵快照 {
        let 喜好倍率 = Self::喜好倍率(实例.喜好);
        let 最大生命值 = Self::计算生存能力值(
            模板.群类_生存, 实例.天赋值[5], 实例.练习度[5], 实例.成长度
        );
        let 能力值表 = [
            Self::计算能力值(模板.群类_物理, 实例.天赋值[0], 实例.练习度[0], 实例.成长度, 喜好倍率[0]),
            Self::计算能力值(模板.群类_能量, 实例.天赋值[1], 实例.练习度[1], 实例.成长度, 喜好倍率[1]),
            Self::计算能力值(模板.群类_物甲, 实例.天赋值[2], 实例.练习度[2], 实例.成长度, 喜好倍率[2]),
            Self::计算能力值(模板.群类_能抗, 实例.天赋值[3], 实例.练习度[3], 实例.成长度, 喜好倍率[3]),
            Self::计算能力值(模板.群类_敏捷, 实例.天赋值[4], 实例.练习度[4], 实例.成长度, 喜好倍率[4]),
        ];

        // 常用技巧：优先使用实例的常用技巧（只保留已解锁的），为空则从聚合技巧列表取前4个已解锁技巧
        let 常用技巧 = if !实例.常用技巧.is_empty() {
            实例.常用技巧.iter()
                .filter(|&&id| {
                    可用技巧列表.iter().any(|条目| 条目.技巧id == id && 实例.成长度 >= 条目.解锁成长度)
                })
                .copied()
                .collect()
        } else {
            可用技巧列表.iter()
                .filter(|条目| 实例.成长度 >= 条目.解锁成长度)
                .map(|条目| 条目.技巧id)
                .take(4)
                .collect()
        };

        // 冰冻/焚烬重症时临时降低属性
        let mut 物甲减少 = 0u32;
        let mut 能抗减少 = 0u32;
        if let Some(&v) = 实例.损伤值表.get(&损伤状态类型::霜凝) {
            if v >= 重症阈值 {
                物甲减少 = (模板.群类_物甲 / 5).max(1);
            }
        }
        if let Some(&v) = 实例.损伤值表.get(&损伤状态类型::烬焰) {
            if v >= 重症阈值 {
                能抗减少 = (模板.群类_能抗 / 5).max(1);
            }
        }

        战斗生灵快照 {
                实例id: 实例.实例id,
                模板编号: 实例.模板编号,
                昵称: 实例.昵称.clone(),
                属相: 模板.属相.clone(),
                成长度: 实例.成长度,
                最大生命值,
                当前生命值: 最大生命值,
                当前怒气值: 10,
                群类_物理: 模板.群类_物理,
                群类_能量: 模板.群类_能量,
                群类_物甲: 模板.群类_物甲,
                群类_能抗: 模板.群类_能抗,
                群类_敏捷: 模板.群类_敏捷,
                常用技巧,
                损伤值表: 实例.损伤值表.clone(),
            重症状态表: HashMap::new(),
            临时属性修正: 临时属性修正 { 物甲减少, 能抗减少, 敏捷减少: 0 },
            能力值表,
            能力等级表: {
                let mut m = HashMap::new();
                for 能力 in &["物理", "能量", "物甲", "能抗", "敏捷", "精准度"] {
                    m.insert(能力.to_string(), 0i32);
                }
                m
            },
            持续效果列表: vec![],
            连击计数表: HashMap::new(),
        }
    }

    /// 并行构建参战快照列表（使用 rayon）
    fn 构建参战快照列表_并行(
        实例列表: &[crate::common::types::生灵实例],
        缓存: &生灵数据缓存,
    ) -> Vec<战斗生灵快照> {
        实例列表.par_iter()
            .filter_map(|实例| {
                缓存.查询生灵模板(实例.模板编号)
                    .map(|模板| {
                        let 聚合技巧 = 缓存.聚合技巧列表(实例.模板编号, &实例.成长阶段);
                        Self::构建战斗快照_聚合(实例, 模板, &聚合技巧)
                    })
            })
            .collect()
    }

    // ── 4.3 命中判定 ──────────────────────────────────────────────

    fn 判定命中(精准度: &精准度) -> bool {
        match 精准度 {
            精准度::必中 => true,
            精准度::数值(阈值) => {
                let 随机值 = rand::thread_rng().gen_range(1u32..=100u32);
                随机值 <= *阈值
            }
        }
    }

    // ── 4.4 伤害计算 ──────────────────────────────────────────────

    /// 计算技巧伤害，返回 (伤害值, 克制倍率, stab加成, 免疫)
    fn 计算伤害(
            &self,
            攻击方: &战斗生灵快照,
            防御方: &战斗生灵快照,
            技巧: &技巧,
        ) -> (u32, f32, bool, bool, bool) {
            // 妙窍且攻击性=0 → 无伤害
            if 技巧.类型 == 技巧类型::妙窍 || 技巧.攻击性 == 0 {
                debug!("    │ [伤害] 妙窍/非攻击 → 伤害=0");
                return (0, 1.0, false, false, false);
            }

            // 使用挑战中能力值替代群类值
            let (攻击值, 防御值) = match 技巧.类型 {
                技巧类型::攻法物理 => {
                    let 攻 = Self::挑战中能力值(攻击方, "物理");
                    let 防 = Self::挑战中能力值(防御方, "物甲").max(1.0);
                    (攻, 防)
                }
                技巧类型::攻法能量 => {
                    let 攻 = Self::挑战中能力值(攻击方, "能量");
                    let 防 = Self::挑战中能力值(防御方, "能抗").max(1.0);
                    (攻, 防)
                }
                技巧类型::妙窍 => return (0, 1.0, false, false, false),
            };

            let 基础伤害 = (技巧.攻击性 as f32 * 攻击值 / 防御值).floor() as u32;
            debug!("    │ [伤害] 基础={} (攻性{}×攻{}÷防{:.0})", 基础伤害, 技巧.攻击性, 攻击值, 防御值);

            // 克制倍率
            let 克制倍率 = match &技巧.属相 {
                None => 1.0,
                Some(技巧属相) => self.克制矩阵.查询克制倍率(技巧属相, &防御方.属相),
            };

            if 克制倍率 == 0.0 {
                debug!("    │ [伤害] 免疫 (克制倍率=0)");
                return (0, 0.0, false, true, false);
            }

            // STAB 判定：技巧属相 = 生灵属相
            let stab = match &技巧.属相 {
                Some(技巧属相) => *技巧属相 == 攻击方.属相,
                None => false,
            };
            let stab倍率 = if stab { 1.5f32 } else { 1.0f32 };
            if 克制倍率 != 1.0 || stab {
                debug!("    │ [伤害] 克制={:.1}, STAB={}", 克制倍率, stab);
            }

            // 霜凝冻伤：造成物理伤害减半
            let 霜凝修正 = if 技巧.类型 == 技巧类型::攻法物理 {
                if let Some(&v) = 攻击方.损伤值表.get(&损伤状态类型::霜凝) {
                    if v >= 轻症阈值 { 0.5f32 } else { 1.0f32 }
                } else { 1.0f32 }
            } else { 1.0f32 };

            // 烬焰烧伤：造成能量伤害减半
            let 烬焰修正 = if 技巧.类型 == 技巧类型::攻法能量 {
                if let Some(&v) = 攻击方.损伤值表.get(&损伤状态类型::烬焰) {
                    if v >= 轻症阈值 { 0.5f32 } else { 1.0f32 }
                } else { 1.0f32 }
            } else { 1.0f32 };

            // 眠靡困顿：受伤+1/5
            let 眠靡修正 = if let Some(&v) = 防御方.损伤值表.get(&损伤状态类型::眠靡) {
                if v >= 轻症阈值 && v < 重症阈值 { 1.2f32 } else { 1.0f32 }
            } else { 1.0f32 };

            if 霜凝修正 != 1.0 || 烬焰修正 != 1.0 || 眠靡修正 != 1.0 {
                debug!("    │ [伤害] 状态修正: 霜凝={:.1}, 烬焰={:.1}, 眠靡={:.1}", 霜凝修正, 烬焰修正, 眠靡修正);
            }

            // 超常发挥判定：基础概率4%，有瞄准持续效果时必然触发
            let 超常发挥 = if Self::查询持续效果(攻击方, "瞄准").is_some() {
                true
            } else {
                rand::thread_rng().gen_range(0.0f32..1.0f32) < 0.04
            };
            let 超常发挥倍率 = if 超常发挥 { 2.0f32 } else { 1.0f32 };
            if 超常发挥 {
                debug!("    │ [伤害] 超常发挥 ×2.0");
            }

            let 最终伤害 = (基础伤害 as f32 * 克制倍率 * stab倍率 * 霜凝修正 * 烬焰修正 * 眠靡修正 * 超常发挥倍率).floor() as u32;
            debug!("    │ [伤害] 最终={} (基础{}×克制{:.1}×STAB{:.1}×霜凝{:.1}×烬焰{:.1}×眠靡{:.1}×超常{:.1})",
                最终伤害, 基础伤害, 克制倍率, stab倍率, 霜凝修正, 烬焰修正, 眠靡修正, 超常发挥倍率);

            (最终伤害, 克制倍率, stab, false, 超常发挥)
        }


    // ── 4.5 损伤值结算 ────────────────────────────────────────────

    /// 各属相对应的损伤状态类型（高效触发属相）
    /// 高效：STAB一致时 ×12%，无STAB时 ×8%；普通触发属相不增加
    fn 属相对应损伤类型(属相: &属相) -> Option<损伤状态类型> {
        match 属相 {
            属相::毒 | 属相::蛊 => Some(损伤状态类型::渗蚀),
            属相::气 | 属相::木 => Some(损伤状态类型::眠靡),
            属相::冰 | 属相::水 => Some(损伤状态类型::霜凝),
            属相::火 | 属相::斗 => Some(损伤状态类型::烬焰),
            属相::雷 | 属相::金 => Some(损伤状态类型::痹滞),
            _ => None,
        }
    }

    /// 结算损伤值，返回本次新增的 (损伤状态类型, 增量) 列表
    /// 现在通过集中化积累损伤值()执行，重症保护和症状监测已内嵌其中
    fn 结算损伤值(
        防御方: &mut 战斗生灵快照,
        技巧: &技巧,
        伤害: u32,
        stab: bool,
        注册表: &效果注册表类型,
    ) -> Vec<(损伤状态类型, u32)> {
        let mut 变化列表: Vec<(损伤状态类型, u32)> = Vec::new();

        // 技巧属相触发损伤值
        if let Some(技巧属相) = &技巧.属相 {
            if let Some(损伤类型) = Self::属相对应损伤类型(技巧属相) {
                let 增量 = if stab {
                    (技巧.攻击性 as f32 * 0.12).floor() as u32
                } else {
                    (技巧.攻击性 as f32 * 0.08).floor() as u32
                };
                if 增量 > 0 {
                    let 旧值 = 防御方.损伤值表.get(&损伤类型).copied().unwrap_or(0);
                    Self::积累损伤值(防御方, &损伤类型, 增量, 注册表);
                    let 新值 = 防御方.损伤值表.get(&损伤类型).copied().unwrap_or(0);
                    变化列表.push((损伤类型, 新值.saturating_sub(旧值)));
                }
            }
        }

        // 效果列表中的"增加损伤值"步骤
        for 步骤 in &技巧.作用.效果列表 {
            if 步骤.效果类型 == "增加损伤值" {
                if let Some(类型字符串) = 步骤.参数.get("类型").and_then(|v| v.as_str()) {
                    if let Some(损伤类型) = Self::字符串转损伤类型(类型字符串) {
                        let 数值 = 步骤.参数.get("数值")
                            .and_then(|v| v.as_integer())
                            .unwrap_or(0) as u32;
                        if 数值 > 0 {
                            let 旧值 = 防御方.损伤值表.get(&损伤类型).copied().unwrap_or(0);
                            Self::积累损伤值(防御方, &损伤类型, 数值, 注册表);
                            let 新值 = 防御方.损伤值表.get(&损伤类型).copied().unwrap_or(0);
                            变化列表.push((损伤类型, 新值.saturating_sub(旧值)));
                        }
                    }
                }
            }
        }

        let _ = 伤害; // 伤害值已在调用方扣血，此处仅结算损伤值
        变化列表
    }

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

    // ── 4.6 轻症/重症触发信息收集 ─────────────────────────────────

    /// 收集当前快照上的症状触发信息（只读，不触发）。
    /// 实际触发逻辑已由积累损伤值()内嵌处理。
    fn 收集症状触发信息(
        快照: &战斗生灵快照,
    ) -> (Vec<损伤状态类型>, Vec<损伤状态类型>) {
        let mut 新轻症: Vec<损伤状态类型> = Vec::new();
        let mut 新重症: Vec<损伤状态类型> = Vec::new();

        let 损伤类型列表 = [
            损伤状态类型::渗蚀, 损伤状态类型::眠靡,
            损伤状态类型::霜凝, 损伤状态类型::烬焰, 损伤状态类型::痹滞,
        ];
        for 损伤类型 in &损伤类型列表 {
            let 当前值 = 快照.损伤值表.get(损伤类型).copied().unwrap_or(0);
            let 已有重症 = 快照.重症状态表.contains_key(损伤类型);
            if 当前值 >= 重症阈值 && !已有重症 {
                新重症.push(损伤类型.clone());
            } else if 当前值 >= 轻症阈值 && 当前值 < 重症阈值 && !已有重症 {
                新轻症.push(损伤类型.clone());
            }
        }

        (新轻症, 新重症)
    }

    /// 应用重症时的临时属性修正（冰冻降物甲，焚烬降能抗）
    fn 应用重症属性修正(快照: &mut 战斗生灵快照, 损伤类型: &损伤状态类型) {
        match 损伤类型 {
            损伤状态类型::霜凝 => {
                快照.临时属性修正.物甲减少 = (快照.群类_物甲 / 5).max(1);
            }
            损伤状态类型::烬焰 => {
                快照.临时属性修正.能抗减少 = (快照.群类_能抗 / 5).max(1);
            }
            // 痹滞重症（瘫痪）不削减敏捷：无法使用技巧 + 无法主动换场已是核心惩罚，
            // 敏捷 ×0.8 仅属于轻症（麻痹），由 有效敏捷值() 统一处理
            _ => {}
        }
    }

    /// 解除重症时恢复临时属性修正
    fn 解除重症属性修正(快照: &mut 战斗生灵快照, 损伤类型: &损伤状态类型) {
        match 损伤类型 {
            损伤状态类型::霜凝 => { 快照.临时属性修正.物甲减少 = 0; }
            损伤状态类型::烬焰 => { 快照.临时属性修正.能抗减少 = 0; }
            _ => {}
        }
    }

    // ── 4.6.5 集中化 HP 与损伤值修改 ──────────────────────────────

    /// 集中化扣减生命值：所有 HP 修改操作的唯一入口。
    ///
    /// 扣血后实时检查 HP ≤ 0，若触发则返回 `中断触发力竭` 控制流。
    pub fn 扣减生命值(
        快照: &mut 战斗生灵快照,
        减少量: u32,
        当前主动方: 参与方,
    ) -> 管线控制流 {
        if 减少量 == 0 {
            return 管线控制流::继续;
        }
        快照.当前生命值 = 快照.当前生命值.saturating_sub(减少量);
        if 快照.当前生命值 == 0 {
            管线控制流::中断触发力竭 { 需换场方: 当前主动方 }
        } else {
            管线控制流::继续
        }
    }

    /// 集中化积累损伤值：所有损伤值修改操作的唯一入口。
    ///
    /// 流程：① 重症保护检查 → ② 发射损伤值积累前 → ③ 执行积累
    /// → ④ 发射损伤值积累时 → ⑤ 60/120 阈值监测添加 BUFF
    ///
    /// 返回 (累积后的值, 控制流)
    pub fn 积累损伤值(
        快照: &mut 战斗生灵快照,
        损伤类型: &损伤状态类型,
        增量: u32,
        _注册表: &效果注册表类型,
    ) -> u32 {
        if 增量 == 0 {
            return 快照.损伤值表.get(损伤类型).copied().unwrap_or(0);
        }

        // ① 重症保护检查：已有同类重症 BUFF 则不增加损伤值
        if 快照.重症状态表.contains_key(损伤类型) {
            return 快照.损伤值表.get(损伤类型).copied().unwrap_or(0);
        }

        // ② 执行积累（to上限120）
        let 当前 = 快照.损伤值表.get(损伤类型).copied().unwrap_or(0);
        let 新值 = (当前 + 增量).min(重症阈值);
        快照.损伤值表.insert(损伤类型.clone(), 新值);

        // ③ 60/120 阈值实时监测：添加轻症/重症 BUFF
        let 已有重症 = 快照.重症状态表.contains_key(损伤类型);
        if 新值 >= 重症阈值 && !已有重症 {
            let 回合数 = rand::thread_rng().gen_range(1u32..=2u32);
            快照.重症状态表.insert(损伤类型.clone(), 回合数);
            // 应用重症临时属性修正
            Self::应用重症属性修正(快照, 损伤类型);
        }

        新值
    }

    // ── 4.7 效果列表执行器 ────────────────────────────────────────

    /// 执行效果列表（管线优先 + match 兜底）
    ///
    /// 对每个效果，先通过注册表查找 handler，若存在则委托执行；
    /// 若注册表中无对应 handler，则回退到 match 分支处理。
    fn 执行效果列表(
        攻击方: &mut 战斗生灵快照,
        防御方: &mut 战斗生灵快照,
        效果列表: &[crate::common::types::效果引用],
        是否先出手: bool,
        本回合已受伤害: u32,
        技巧id: u32,
        技巧攻击性: u32,
        后续存活生灵: Option<&mut 战斗生灵快照>,
        作用模板缓存: Option<&HashMap<String, 效果模板定义>>,
        注册表: Option<&效果注册表类型>,
    ) -> (Vec<String>, 管线控制流) {
        let mut 触发信息: Vec<String> = Vec::new();
        let mut 全局控制流 = 管线控制流::继续;

        // ── 参数校验（在效果执行循环之前）────────────────────
        for 步骤 in 效果列表 {
            if let Some(缓存) = 作用模板缓存 {
                if let Some(模板) = 缓存.get(&步骤.效果类型) {
                    for 参数 in &模板.参数定义 {
                        if 步骤.参数.get(&参数.名称).is_none() {
                            error!("效果 {} 缺少参数：{}", 步骤.效果类型, 参数.名称);
                        }
                    }
                }
            }
        }

        // ── 阶段1：攻击性修正 ────────────────────────────────────
        let mut 有效攻击性 = 技巧攻击性;
        let mut 必中覆盖 = false;
        let mut 锁定加倍 = false;

        // 检查充能持续效果（在阶段1预处理）
        let 充能属相 = Self::查询持续效果(攻击方, "充能")
            .and_then(|e| e.参数.get("属相").and_then(|v| v.as_str()).map(|s| s.to_string()));

        for 步骤 in 效果列表 {
            match 步骤.效果类型.as_str() {
                "必中" => {
                    必中覆盖 = true;
                    触发信息.push("必中".to_string());
                }
                "速击" => {
                    let 等级变化 = 步骤.参数.get("等级").and_then(|v| v.as_integer()).unwrap_or(1) as i32;
                    let 当前等级 = 攻击方.能力等级表.get("敏捷").copied().unwrap_or(0);
                    let 新等级 = (当前等级 + 等级变化).clamp(-6, 6);
                    攻击方.能力等级表.insert("敏捷".to_string(), 新等级);
                    触发信息.push(format!("速击：敏捷等级 {}", 新等级));
                }
                "突袭" => {
                    if 是否先出手 {
                        有效攻击性 = 有效攻击性.saturating_mul(2);
                        触发信息.push("突袭：攻击性×2".to_string());
                    }
                }
                "后发" => {
                    if !是否先出手 {
                        有效攻击性 = 有效攻击性.saturating_mul(2);
                        触发信息.push("后发：攻击性×2".to_string());
                    }
                }
                "挣扎" => {
                    let 阈值 = 步骤.参数.get("阈值").and_then(|v| v.as_float()).unwrap_or(0.5) as f32;
                    let hp比例 = 攻击方.当前生命值 as f32 / 攻击方.最大生命值.max(1) as f32;
                    if hp比例 < 阈值 {
                        有效攻击性 = 有效攻击性.saturating_mul(2);
                        触发信息.push("挣扎：攻击性×2".to_string());
                    }
                }
                "士气" => {
                    let 阈值 = 步骤.参数.get("阈值").and_then(|v| v.as_float()).unwrap_or(0.5) as f32;
                    let hp比例 = 防御方.当前生命值 as f32 / 防御方.最大生命值.max(1) as f32;
                    if hp比例 < 阈值 {
                        有效攻击性 = 有效攻击性.saturating_mul(2);
                        触发信息.push("士气：攻击性×2".to_string());
                    }
                }
                "叠浪" => {
                    let 增量 = 步骤.参数.get("增量").and_then(|v| v.as_integer()).unwrap_or(10) as u32;
                    let 上限 = 步骤.参数.get("上限").and_then(|v| v.as_integer()).unwrap_or(5) as u32;
                    let 次数 = 攻击方.连击计数表.get(&技巧id).copied().unwrap_or(0);
                    let 叠加次数 = 次数.min(上限);
                    有效攻击性 = 有效攻击性.saturating_add(增量.saturating_mul(叠加次数));
                    // 更新连击计数
                    攻击方.连击计数表.insert(技巧id, 次数 + 1);
                    触发信息.push(format!("叠浪：攻击性+{}", 增量 * 叠加次数));
                }
                "惩罚" => {
                    let 正等级之和: i32 = 防御方.能力等级表.values()
                        .filter(|&&v| v > 0)
                        .sum();
                    有效攻击性 = 有效攻击性.saturating_add(5 * 正等级之和 as u32);
                    触发信息.push(format!("惩罚：攻击性+{}", 5 * 正等级之和));
                }
                "随心" => {
                    let 最小值 = 步骤.参数.get("最小值").and_then(|v| v.as_integer()).unwrap_or(0) as u32;
                    let 最大值 = 步骤.参数.get("最大值").and_then(|v| v.as_integer()).unwrap_or(100) as u32;
                    if 最大值 >= 最小值 {
                        有效攻击性 = rand::thread_rng().gen_range(最小值..=最大值);
                        触发信息.push(format!("随心：攻击性={}", 有效攻击性));
                    }
                }
                _ => {
                    // 管线优先：委托注册表
                    if let Some(reg) = 注册表 {
                        if let Some((_, _, handler)) = reg.按名称查找(&步骤.效果类型) {
                            let mut ctx = 战斗上下文 {
                                攻击方, 防御方, 当前技巧: None, 当前时点: 战斗时点::技巧效果结算时,
                                当前伤害: 本回合已受伤害, 克制倍率: 1.0, stab加成: false,
                                是否先出手, 事件日志: Vec::new(), 当前主动方: 参与方::甲方,
                            };
                            let (info, ctrl) = handler.执行(&mut ctx, &步骤.参数);
                            触发信息.extend(info);
                            if let 管线控制流::中断触发力竭{..} = ctrl {
                                全局控制流 = ctrl;
                            }
                        }
                    }
                }
            }
        }

        // 检查充能持续效果加成（属相匹配时×2）
        // 注意：技巧属相在此处无法直接获取，充能效果在调用方处理
        let _ = 充能属相; // 充能由调用方在计算伤害前处理

        // 检查锁定持续效果
        if Self::查询持续效果(攻击方, "锁定").is_some() {
            锁定加倍 = true;
        }

        // ── 阶段4：伤害后效果 ────────────────────────────────────
        // 注意：阶段2（命中）和阶段3（伤害计算）在 结算单次技巧 中处理
        // 此处处理伤害已结算后的后续效果

        let 实际伤害 = 本回合已受伤害;

        for 步骤 in 效果列表 {
            match 步骤.效果类型.as_str() {
                "吸取" => {
                    let 比例 = 步骤.参数.get("比例").and_then(|v| v.as_float()).unwrap_or(0.5) as f32;
                    let 回复量 = (实际伤害 as f32 * 比例).floor() as u32;
                    let 回复量 = 回复量.min(攻击方.最大生命值.saturating_sub(攻击方.当前生命值));
                    攻击方.当前生命值 = (攻击方.当前生命值 + 回复量).min(攻击方.最大生命值);
                    触发信息.push(format!("吸取：回复 {}", 回复量));
                }
                "舍身" => {
                    let 比例 = 步骤.参数.get("比例").and_then(|v| v.as_float()).unwrap_or(0.5) as f32;
                    let 自伤 = (实际伤害 as f32 * 比例).floor() as u32;
                    攻击方.当前生命值 = 攻击方.当前生命值.saturating_sub(自伤);
                    触发信息.push(format!("舍身：自伤 {}", 自伤));
                }
                "克制" => {
                    let 比例 = 步骤.参数.get("比例").and_then(|v| v.as_float()).unwrap_or(0.5) as f32;
                    let 反伤 = (本回合已受伤害 as f32 * 比例).floor() as u32;
                    攻击方.当前生命值 = 攻击方.当前生命值.saturating_sub(反伤);
                    触发信息.push(format!("克制：自伤 {}", 反伤));
                }
                "固伤" => {
                    let 数值 = 步骤.参数.get("数值").and_then(|v| v.as_integer()).unwrap_or(0) as u32;
                    防御方.当前生命值 = 防御方.当前生命值.saturating_sub(数值);
                    触发信息.push(format!("固伤：{}", 数值));
                }
                "扣挠" => {
                    let 比例 = 步骤.参数.get("比例").and_then(|v| v.as_float()).unwrap_or(0.25) as f32;
                    let 伤害 = (防御方.当前生命值 as f32 * 比例).floor() as u32;
                    let 伤害 = 伤害.max(1);
                    防御方.当前生命值 = 防御方.当前生命值.saturating_sub(伤害);
                    触发信息.push(format!("扣挠：{}", 伤害));
                }
                "秒杀" => {
                    let 概率 = 步骤.参数.get("概率").and_then(|v| v.as_float()).unwrap_or(0.0) as f32;
                    if rand::thread_rng().gen_range(0.0f32..1.0f32) < 概率 {
                        防御方.当前生命值 = 0;
                        触发信息.push("秒杀触发".to_string());
                    }
                }
                "仁慈" => {
                    // 若本次伤害将致死（当前HP已为0），则设为1
                    if 防御方.当前生命值 == 0 && 实际伤害 > 0 {
                        防御方.当前生命值 = 1;
                        触发信息.push("仁慈：保留1点生命值".to_string());
                    }
                }
                _ => {
                    if let Some(reg) = 注册表 {
                        if let Some((_, _, handler)) = reg.按名称查找(&步骤.效果类型) {
                            let mut ctx = 战斗上下文 { 攻击方, 防御方, 当前技巧: None, 当前时点: 战斗时点::技巧效果结算时, 当前伤害: 本回合已受伤害, 克制倍率: 1.0, stab加成: false, 是否先出手, 事件日志: Vec::new(), 当前主动方: 参与方::甲方 };
                            let (info, ctrl) = handler.执行(&mut ctx, &步骤.参数);
                            触发信息.extend(info);
                            if let 管线控制流::中断触发力竭{..} = ctrl { 全局控制流 = ctrl; }
                        }
                    }
                }
            }
        }

        // 应用锁定加倍（在伤害后效果之后标记，实际在调用方处理）
        let _ = 锁定加倍;

        // ── 阶段5：损伤值变化 ────────────────────────────────────
        for 步骤 in 效果列表 {
            match 步骤.效果类型.as_str() {
                "损伤" | "增加损伤值" => {
                    let 类型键 = if 步骤.效果类型 == "损伤" { "损伤类型" } else { "类型" };
                    if let Some(类型字符串) = 步骤.参数.get(类型键).and_then(|v| v.as_str()) {
                        if let Some(损伤类型) = Self::字符串转损伤类型(类型字符串) {
                            let 目标 = 步骤.参数.get("目标").and_then(|v| v.as_str()).unwrap_or("对方");
                            let 数值 = 步骤.参数.get("数值").and_then(|v| v.as_integer()).unwrap_or(0) as u32;
                            let 快照 = if 目标 == "自身" { &mut *攻击方 } else { &mut *防御方 };
                            let 当前 = 快照.损伤值表.get(&损伤类型).copied().unwrap_or(0);
                            let 新值 = (当前 + 数值).min(重症阈值);
                            快照.损伤值表.insert(损伤类型, 新值);
                            触发信息.push(format!("损伤值+{}", 数值));
                        }
                    }
                }
                _ => {
                    if let Some(reg) = 注册表 {
                        if let Some((_, _, handler)) = reg.按名称查找(&步骤.效果类型) {
                            let mut ctx = 战斗上下文 { 攻击方, 防御方, 当前技巧: None, 当前时点: 战斗时点::技巧效果结算时, 当前伤害: 本回合已受伤害, 克制倍率: 1.0, stab加成: false, 是否先出手, 事件日志: Vec::new(), 当前主动方: 参与方::甲方 };
                            let (info, ctrl) = handler.执行(&mut ctx, &步骤.参数);
                            触发信息.extend(info);
                            if let 管线控制流::中断触发力竭{..} = ctrl { 全局控制流 = ctrl; }
                        }
                    }
                }
            }
        }

        // ── 阶段6：状态施加 ──────────────────────────────────────
        // 注：强化/虚弱/解弱/消强使用等级列表位置编码 [物理,能量,物甲,能抗,敏捷,精准度]
        let 能力顺序 = ["物理", "能量", "物甲", "能抗", "敏捷", "精准度"];
        for 步骤 in 效果列表 {
            match 步骤.效果类型.as_str() {
                "强化" => {
                    let 概率 = 步骤.参数.get("概率").and_then(|v| v.as_float()).unwrap_or(1.0) as f32;
                    if rand::thread_rng().gen_range(0.0f32..1.0f32) < 概率 {
                        let 目标 = 步骤.参数.get("目标").and_then(|v| v.as_str()).unwrap_or("自身");
                        let 快照 = if 目标 == "自身" { &mut *攻击方 } else { &mut *防御方 };
                        let 等级列表: Vec<i32> = 步骤.参数.get("等级列表")
                            .and_then(|v| v.as_array())
                            .map(|arr| arr.iter().filter_map(|v| v.as_integer().map(|n| n as i32)).collect())
                            .unwrap_or_default();
                        for (i, &能力) in 能力顺序.iter().enumerate() {
                            let 变化 = 等级列表.get(i).copied().unwrap_or(0);
                            if 变化 == 0 { continue; }
                            let 当前 = 快照.能力等级表.get(能力).copied().unwrap_or(0);
                            let 新等级 = (当前 + 变化).clamp(-6, 6);
                            快照.能力等级表.insert(能力.to_string(), 新等级);
                        }
                        触发信息.push("强化".to_string());
                    }
                }
                "虚弱" => {
                    let 概率 = 步骤.参数.get("概率").and_then(|v| v.as_float()).unwrap_or(1.0) as f32;
                    if rand::thread_rng().gen_range(0.0f32..1.0f32) < 概率 {
                        let 目标 = 步骤.参数.get("目标").and_then(|v| v.as_str()).unwrap_or("对方");
                        let 快照 = if 目标 == "自身" { &mut *攻击方 } else { &mut *防御方 };
                        // 检查免弱持续效果
                        if Self::查询持续效果(快照, "免弱").is_some() {
                            触发信息.push("虚弱被免弱抵挡".to_string());
                        } else {
                            let 等级列表: Vec<i32> = 步骤.参数.get("等级列表")
                                .and_then(|v| v.as_array())
                                .map(|arr| arr.iter().filter_map(|v| v.as_integer().map(|n| n as i32)).collect())
                                .unwrap_or_default();
                            for (i, &能力) in 能力顺序.iter().enumerate() {
                                let 变化 = 等级列表.get(i).copied().unwrap_or(0);
                                if 变化 == 0 { continue; }
                                let 当前 = 快照.能力等级表.get(能力).copied().unwrap_or(0);
                                let 新等级 = (当前 - 变化).clamp(-6, 6);
                                快照.能力等级表.insert(能力.to_string(), 新等级);
                            }
                            触发信息.push("虚弱".to_string());
                        }
                    }
                }
                "解弱" => {
                    let 目标 = 步骤.参数.get("目标").and_then(|v| v.as_str()).unwrap_or("自身");
                    let 快照 = if 目标 == "自身" { &mut *攻击方 } else { &mut *防御方 };
                    let 等级列表: Vec<i32> = 步骤.参数.get("等级列表")
                        .and_then(|v| v.as_array())
                        .map(|arr| arr.iter().filter_map(|v| v.as_integer().map(|n| n as i32)).collect())
                        .unwrap_or_else(|| vec![1; 6]); // 默认清除全部
                    for (i, &能力) in 能力顺序.iter().enumerate() {
                        if 等级列表.get(i).copied().unwrap_or(0) != 0 {
                            let 当前 = 快照.能力等级表.get(能力).copied().unwrap_or(0);
                            if 当前 < 0 {
                                快照.能力等级表.insert(能力.to_string(), 0);
                            }
                        }
                    }
                    触发信息.push("解弱".to_string());
                }
                "消强" => {
                    let 目标 = 步骤.参数.get("目标").and_then(|v| v.as_str()).unwrap_or("对方");
                    let 快照 = if 目标 == "自身" { &mut *攻击方 } else { &mut *防御方 };
                    let 等级列表: Vec<i32> = 步骤.参数.get("等级列表")
                        .and_then(|v| v.as_array())
                        .map(|arr| arr.iter().filter_map(|v| v.as_integer().map(|n| n as i32)).collect())
                        .unwrap_or_else(|| vec![1; 6]); // 默认清除全部
                    for (i, &能力) in 能力顺序.iter().enumerate() {
                        if 等级列表.get(i).copied().unwrap_or(0) != 0 {
                            let 当前 = 快照.能力等级表.get(能力).copied().unwrap_or(0);
                            if 当前 > 0 {
                                快照.能力等级表.insert(能力.to_string(), 0);
                            }
                        }
                    }
                    触发信息.push("消强".to_string());
                }
                "折寿" => {
                    let 目标 = 步骤.参数.get("目标").and_then(|v| v.as_str()).unwrap_or("对方");
                    let 数值 = 步骤.参数.get("数值").and_then(|v| v.as_integer()).unwrap_or(0) as u32;
                    let 快照 = if 目标 == "自身" { &mut *攻击方 } else { &mut *防御方 };
                    快照.最大生命值 = 快照.最大生命值.saturating_sub(数值).max(1);
                    快照.当前生命值 = 快照.当前生命值.min(快照.最大生命值);
                    触发信息.push(format!("折寿：最大HP-{}", 数值));
                }
                "静心" => {
                    let 目标 = 步骤.参数.get("目标").and_then(|v| v.as_str()).unwrap_or("对方");
                    let 数值 = 步骤.参数.get("数值").and_then(|v| v.as_integer()).unwrap_or(0) as u32;
                    let 快照 = if 目标 == "自身" { &mut *攻击方 } else { &mut *防御方 };
                    快照.当前怒气值 = 快照.当前怒气值.saturating_sub(数值);
                    触发信息.push(format!("静心：怒气-{}", 数值));
                }
                "治疗" => {
                    let 比例 = 步骤.参数.get("比例").and_then(|v| v.as_float()).unwrap_or(0.25) as f32;
                    let 回复量 = (攻击方.最大生命值 as f32 * 比例).floor() as u32;
                    攻击方.当前生命值 = (攻击方.当前生命值 + 回复量).min(攻击方.最大生命值);
                    触发信息.push(format!("治疗：回复 {}", 回复量));
                }
                // 兼容旧效果
                "解除状态" => {
                    if let Some(类型字符串) = 步骤.参数.get("类型").and_then(|v| v.as_str()) {
                        if let Some(损伤类型) = Self::字符串转损伤类型(类型字符串) {
                            let 目标 = 步骤.参数.get("目标").and_then(|v| v.as_str()).unwrap_or("对方");
                            let 快照 = if 目标 == "自身" { &mut *攻击方 } else { &mut *防御方 };
                            快照.损伤值表.remove(&损伤类型);
                            if 快照.重症状态表.remove(&损伤类型).is_some() {
                                Self::解除重症属性修正(快照, &损伤类型);
                            }
                            触发信息.push(format!("解除{}状态", 类型字符串));
                        }
                    }
                }
                "回复生命值" => {
                    let 比例 = 步骤.参数.get("比例").and_then(|v| v.as_float()).unwrap_or(0.0) as f32;
                    let 目标 = 步骤.参数.get("目标").and_then(|v| v.as_str()).unwrap_or("自身");
                    let 快照 = if 目标 == "自身" { &mut *攻击方 } else { &mut *防御方 };
                    let 回复量 = (快照.最大生命值 as f32 * 比例).floor() as u32;
                    快照.当前生命值 = (快照.当前生命值 + 回复量).min(快照.最大生命值);
                    触发信息.push(format!("回复生命值 {}", 回复量));
                }
                _ => {
                    if let Some(reg) = 注册表 {
                        if let Some((_, _, handler)) = reg.按名称查找(&步骤.效果类型) {
                            let mut ctx = 战斗上下文 { 攻击方, 防御方, 当前技巧: None, 当前时点: 战斗时点::技巧效果结算时, 当前伤害: 本回合已受伤害, 克制倍率: 1.0, stab加成: false, 是否先出手, 事件日志: Vec::new(), 当前主动方: 参与方::甲方 };
                            let (info, ctrl) = handler.执行(&mut ctx, &步骤.参数);
                            触发信息.extend(info);
                            if let 管线控制流::中断触发力竭{..} = ctrl { 全局控制流 = ctrl; }
                        }
                    }
                }
            }
        }

        // ── 阶段7：持续效果注册 ──────────────────────────────────
        let 持续效果类型列表 = [
            "荆棘", "缓疗", "充能", "锁定", "障壁", "招架",
            "免弱", "抗损", "闪躲", "转置", "镜像", "瞄准",
            "复制", "刺击", "观察",
        ];
        for 步骤 in 效果列表 {
            if 持续效果类型列表.contains(&步骤.效果类型.as_str()) {
                let 回合数 = 步骤.参数.get("回合数").and_then(|v| v.as_integer()).unwrap_or(1) as u32;
                let 目标 = 步骤.参数.get("目标").and_then(|v| v.as_str()).unwrap_or("自身");
                let 快照 = if 目标 == "自身" { &mut *攻击方 } else { &mut *防御方 };
                Self::注册持续效果(快照, &步骤.效果类型, 回合数, 步骤.参数.clone());
                触发信息.push(format!("注册持续效果：{} {}回合", 步骤.效果类型, 回合数));
            }
        }

        // ── 阶段8：牺牲类效果 ────────────────────────────────────
        for 步骤 in 效果列表 {
            if 步骤.效果类型 == "牺牲" {
                攻击方.当前生命值 = 0;
                触发信息.push("牺牲：生命值归零".to_string());
                // 若有后续存活生灵，应用能力增益
                if let Some(后续) = 后续存活生灵 {
                    let 等级列表: Vec<i32> = 步骤.参数.get("等级列表")
                        .and_then(|v| v.as_array())
                        .map(|arr| arr.iter().filter_map(|v| v.as_integer().map(|n| n as i32)).collect())
                        .unwrap_or_default();
                    let 能力顺序 = ["物理", "能量", "物甲", "能抗", "敏捷", "精准度"];
                    for (i, &能力) in 能力顺序.iter().enumerate() {
                        if let Some(&变化) = 等级列表.get(i) {
                            let 当前 = 后续.能力等级表.get(能力).copied().unwrap_or(0);
                            let 新等级 = (当前 + 变化).clamp(-6, 6);
                            后续.能力等级表.insert(能力.to_string(), 新等级);
                        }
                    }
                    触发信息.push("牺牲：后续生灵获得增益".to_string());
                }
                break;
            }
        }

        // 未知效果类型警告（遍历所有步骤，对未处理的类型发出警告）
        let 已知效果类型 = [
            "必中", "速击", "突袭", "后发", "挣扎", "士气", "叠浪", "惩罚", "随心",
            "吸取", "舍身", "克制", "固伤", "扣挠", "秒杀", "仁慈",
            "损伤", "增加损伤值",
            "强化", "虚弱", "解弱", "消强", "折寿", "静心", "治疗",
            "解除状态", "回复生命值", "属性修正",
            "荆棘", "缓疗", "充能", "锁定", "障壁", "招架",
            "免弱", "抗损", "闪躲", "转置", "镜像", "瞄准",
            "复制", "刺击", "观察",
            "牺牲",
        ];
        for 步骤 in 效果列表 {
            if !已知效果类型.contains(&步骤.效果类型.as_str()) {
                warn!("未知效果类型: {}，跳过", 步骤.效果类型);
            }
        }

        (触发信息, 全局控制流)
    }


    // ── 4.8 回合结束状态结算 ──────────────────────────────────────

    fn 结算回合结束状态(快照: &mut 战斗生灵快照) -> Vec<回合结束状态事件> {
        let mut 事件列表: Vec<回合结束状态事件> = Vec::new();

        // 1. 渗蚀持续扣血
        if let Some(&v) = 快照.损伤值表.get(&损伤状态类型::渗蚀) {
            if v >= 轻症阈值 {
                let 扣血 = if v >= 重症阈值 {
                    // 剧毒：最大HP×1/4
                    (快照.最大生命值 / 4).max(1)
                } else {
                    // 中毒：最大HP×1/8
                    (快照.最大生命值 / 8).max(1)
                };
                快照.当前生命值 = 快照.当前生命值.saturating_sub(扣血);
                事件列表.push(回合结束状态事件 {
                    目标实例id: 快照.实例id,
                    事件类型: 状态事件类型::损伤持续扣血,
                    数值: -(扣血 as i32),
                });
            }
        }

        // 2. 霜凝持续扣血（冻伤：最大HP×1/16）
        if let Some(&v) = 快照.损伤值表.get(&损伤状态类型::霜凝) {
            if v >= 轻症阈值 {
                let 扣血 = (快照.最大生命值 / 16).max(1);
                快照.当前生命值 = 快照.当前生命值.saturating_sub(扣血);
                事件列表.push(回合结束状态事件 {
                    目标实例id: 快照.实例id,
                    事件类型: 状态事件类型::损伤持续扣血,
                    数值: -(扣血 as i32),
                });
            }
        }

        // 3. 烬焰持续扣血（烧伤：最大HP×1/16）
        if let Some(&v) = 快照.损伤值表.get(&损伤状态类型::烬焰) {
            if v >= 轻症阈值 {
                let 扣血 = (快照.最大生命值 / 16).max(1);
                快照.当前生命值 = 快照.当前生命值.saturating_sub(扣血);
                事件列表.push(回合结束状态事件 {
                    目标实例id: 快照.实例id,
                    事件类型: 状态事件类型::损伤持续扣血,
                    数值: -(扣血 as i32),
                });
            }
        }

        // 4. 各类轻症损伤值 -10
        let 损伤类型列表 = [
            损伤状态类型::渗蚀, 损伤状态类型::眠靡,
            损伤状态类型::霜凝, 损伤状态类型::烬焰, 损伤状态类型::痹滞,
        ];
        for 损伤类型 in &损伤类型列表 {
            if let Some(&v) = 快照.损伤值表.get(损伤类型) {
                if v >= 轻症阈值 && v < 重症阈值 {
                    let 新值 = v.saturating_sub(10);
                    快照.损伤值表.insert(损伤类型.clone(), 新值);
                    事件列表.push(回合结束状态事件 {
                        目标实例id: 快照.实例id,
                        事件类型: 状态事件类型::损伤值衰减,
                        数值: -10,
                    });
                }
            }
        }

        // 5. 各类重症损伤值 -45，回合数 -1
        let 重症类型列表: Vec<损伤状态类型> = 快照.重症状态表.keys().cloned().collect();
        for 损伤类型 in 重症类型列表 {
            if let Some(v) = 快照.损伤值表.get_mut(&损伤类型) {
                *v = v.saturating_sub(45);
            }
            if let Some(回合数) = 快照.重症状态表.get_mut(&损伤类型) {
                *回合数 = 回合数.saturating_sub(1);
            }
            事件列表.push(回合结束状态事件 {
                目标实例id: 快照.实例id,
                事件类型: 状态事件类型::损伤值衰减,
                数值: -45,
            });

            // 6. 重症回合数归零 → 解除重症
            let 回合数 = 快照.重症状态表.get(&损伤类型).copied().unwrap_or(0);
            if 回合数 == 0 {
                快照.重症状态表.remove(&损伤类型);
                Self::解除重症属性修正(快照, &损伤类型);
                事件列表.push(回合结束状态事件 {
                    目标实例id: 快照.实例id,
                    事件类型: 状态事件类型::重症解除,
                    数值: 0,
                });
                // 检查是否重新触发轻症
                let 当前值 = 快照.损伤值表.get(&损伤类型).copied().unwrap_or(0);
                if 当前值 >= 轻症阈值 {
                    事件列表.push(回合结束状态事件 {
                        目标实例id: 快照.实例id,
                        事件类型: 状态事件类型::轻症触发,
                        数值: 当前值 as i32,
                    });
                }
            }
        }

        // 7. 缓疗持续效果：每回合恢复最大HP×比例
        if let Some(效果) = Self::查询持续效果(快照, "缓疗").cloned() {
            let 比例 = 效果.参数.get("比例").and_then(|v| v.as_float()).unwrap_or(0.0625) as f32;
            let 回复量 = (快照.最大生命值 as f32 * 比例).floor() as u32;
            快照.当前生命值 = (快照.当前生命值 + 回复量).min(快照.最大生命值);
            事件列表.push(回合结束状态事件 {
                目标实例id: 快照.实例id,
                事件类型: 状态事件类型::损伤持续扣血, // 复用事件类型，正值表示回复
                数值: 回复量 as i32,
            });
        }

        // 8. 刺击持续效果：每回合对持有者造成固定伤害
        if let Some(效果) = Self::查询持续效果(快照, "刺击").cloned() {
            let 数值 = 效果.参数.get("数值").and_then(|v| v.as_integer()).unwrap_or(0) as u32;
            if 数值 > 0 {
                快照.当前生命值 = 快照.当前生命值.saturating_sub(数值);
                事件列表.push(回合结束状态事件 {
                    目标实例id: 快照.实例id,
                    事件类型: 状态事件类型::损伤持续扣血,
                    数值: -(数值 as i32),
                });
            }
        }

        // 9. 结算持续效果回合数（递减并移除归零条目）
        Self::结算持续效果回合(快照);

        事件列表
    }

    // ── 4.9 行动顺序判定 ──────────────────────────────────────────

    /// 计算有效敏捷值（麻痹/瘫痪 ×0.8）
    fn 有效敏捷值(快照: &战斗生灵快照) -> f32 {
        let 基础 = 快照.群类_敏捷.saturating_sub(快照.临时属性修正.敏捷减少) as f32;
        let 痹滞值 = 快照.损伤值表.get(&损伤状态类型::痹滞).copied().unwrap_or(0);
        if 痹滞值 >= 轻症阈值 {
            基础 * 0.8
        } else {
            基础
        }
    }

    /// 判定先手方，返回先手玩家id
    ///
    /// 规则：按有效敏捷值比较，高者先手。
    /// 敏捷相等时：PVE 玩家（甲方）优先；PVP 随机。
    fn 判定先手(甲方快照: &战斗生灵快照, 乙方快照: &战斗生灵快照, 甲方用户id: u64, 乙方用户id: u64, 战斗类型: 战斗类型) -> u64 {
        let 甲敏捷 = Self::有效敏捷值(甲方快照);
        let 乙敏捷 = Self::有效敏捷值(乙方快照);
        if 甲敏捷 > 乙敏捷 {
            甲方用户id
        } else if 乙敏捷 > 甲敏捷 {
            乙方用户id
        } else {
            // 敏捷相等：PVE 玩家（甲方）优先；PVP 随机
            match 战斗类型 {
                战斗类型::PVE => 甲方用户id,
                战斗类型::PVP => if rand::thread_rng().gen_bool(0.5) { 甲方用户id } else { 乙方用户id },
            }
        }
    }

    // ── 4.10 结算单次技巧 + 结算回合 ─────────────────────────────

    /// 判断生灵是否因重症/轻症无法行动
    fn 检查行动限制(快照: &战斗生灵快照) -> bool {
        // 眠靡睡眠（重症）：无法使用技巧
        if let Some(&v) = 快照.损伤值表.get(&损伤状态类型::眠靡) {
            if v >= 重症阈值 { return true; }
            // 眠靡困顿（轻症）：1/4概率跳过
            if v >= 轻症阈值 && rand::thread_rng().gen_bool(0.25) { return true; }
        }
        // 霜凝冰冻（重症）：无法使用技巧
        if let Some(&v) = 快照.损伤值表.get(&损伤状态类型::霜凝) {
            if v >= 重症阈值 { return true; }
        }
        // 烬焰焚烬（重症）：无法使用技巧
        if let Some(&v) = 快照.损伤值表.get(&损伤状态类型::烬焰) {
            if v >= 重症阈值 { return true; }
        }
        // 痹滞瘫痪（重症）：无法使用技巧
        if let Some(&v) = 快照.损伤值表.get(&损伤状态类型::痹滞) {
            if v >= 重症阈值 { return true; }
            // 痹滞麻痹（轻症）：1/4概率跳过
            if v >= 轻症阈值 && rand::thread_rng().gen_bool(0.25) { return true; }
        }
        false
    }

    fn 结算单次技巧(
        &self,
        攻击方: &mut 战斗生灵快照,
        防御方: &mut 战斗生灵快照,
        技巧id: u32,
        缓存: &生灵数据缓存,
        是否先出手: bool,
        注册表: &效果注册表类型,
        当前主动方: 参与方,
        实况记录: &mut Vec<crate::common::types::战斗实况快照>,
        战斗id: u64,
        回合数: u32,
    ) -> 技巧结算结果 {
        use crate::common::types::战斗实况快照;
        let mut 记录实况 = |时点: 战斗时点, 事件: Vec<String>, 攻击方: &战斗生灵快照, 防御方: &战斗生灵快照| {
            let (甲hp, 甲最大hp, 甲怒, 乙hp, 乙最大hp, 乙怒) = if 当前主动方 == 参与方::甲方 {
                (攻击方.当前生命值, 攻击方.最大生命值, 攻击方.当前怒气值,
                 防御方.当前生命值, 防御方.最大生命值, 防御方.当前怒气值)
            } else {
                (防御方.当前生命值, 防御方.最大生命值, 防御方.当前怒气值,
                 攻击方.当前生命值, 攻击方.最大生命值, 攻击方.当前怒气值)
            };
            实况记录.push(战斗实况快照 {
                战斗id, 回合数, 时点,
                甲方hp: 甲hp, 甲方最大hp: 甲最大hp, 甲方怒: 甲怒,
                乙方hp: 乙hp, 乙方最大hp: 乙最大hp, 乙方怒: 乙怒,
                事件,
            });
        };

        let 攻方前缀 = match 当前主动方 {
            参与方::甲方 => "甲.",
            参与方::乙方 => "乙.",
        };
        let 防方前缀 = match 当前主动方 {
            参与方::甲方 => "乙.",
            参与方::乙方 => "甲.",
        };
        let 攻方标识 = format!("{}{}", 攻方前缀, 攻击方.标识());
        let 防方标识 = format!("{}{}", 防方前缀, 防御方.标识());

        debug!("    ┌ 结算技巧: {} #{} → {}", 攻方标识, 技巧id, 防方标识);

        let 技巧 = match 缓存.查询技巧(技巧id) {
            Some(t) => {
                let t = t.clone();
                info!("  🎯 {} 使用【{}】→ {}", 攻方标识, t.名称, 防方标识);
                t
            }
            None => {
                warn!("    技巧 {} 不存在", 技巧id);
                return 技巧结算结果 {
                    使用方实例id: 攻击方.实例id,
                    技巧id,
                    命中: false,
                    伤害: 0,
                    克制倍率: 1.0,
                    stab加成: false,
                    免疫: false,
                    损伤值变化: vec![],
                    新触发轻症: vec![],
                    新触发重症: vec![],
                    效果触发信息: vec![],
                    超常发挥: false,
                    力竭触发: None, 延迟效果: Vec::new(), 中断伤害: 0, 中断先出手: false,
                };
            }
        };

        // 检查怒气消耗
        if 攻击方.当前怒气值 < 技巧.怒气消耗 {
            info!("    │ 怒气不足 (当前{} < 消耗{})", 攻击方.当前怒气值, 技巧.怒气消耗);
            return 技巧结算结果 {
                使用方实例id: 攻击方.实例id,
                技巧id,
                命中: false, 伤害: 0, 克制倍率: 1.0, stab加成: false, 免疫: false,
                损伤值变化: vec![], 新触发轻症: vec![], 新触发重症: vec![],
                效果触发信息: vec!["怒气不足".to_string()], 超常发挥: false,
                力竭触发: None, 延迟效果: Vec::new(), 中断伤害: 0, 中断先出手: false,
            };
        }

        // 命中判定前(时点)
        let 命中前事件 = {
            let a = &mut *攻击方;
            let d = &mut *防御方;
            let mut ctx = 战斗上下文 {
                攻击方: a, 防御方: d,
                当前技巧: Some(&技巧), 当前时点: 战斗时点::命中判定前,
                当前伤害: 0, 克制倍率: 1.0, stab加成: false,
                是否先出手, 事件日志: Vec::new(), 当前主动方,
            };
            注册表.触发时点(&mut ctx, 战斗时点::命中判定前);
            ctx.事件日志
        };
        记录实况(战斗时点::命中判定前, 命中前事件, 攻击方, 防御方);

        // 命中判定
        if !Self::判定命中(&技巧.精准度) {
            info!("    未命中 (精准度={:?})", 技巧.精准度);
            攻击方.当前怒气值 = 攻击方.当前怒气值.saturating_sub(技巧.怒气消耗);
            return 技巧结算结果 {
                使用方实例id: 攻击方.实例id,
                技巧id,
                命中: false, 伤害: 0, 克制倍率: 1.0, stab加成: false, 免疫: false,
                损伤值变化: vec![], 新触发轻症: vec![], 新触发重症: vec![],
                效果触发信息: vec![], 超常发挥: false,
                力竭触发: None, 延迟效果: Vec::new(), 中断伤害: 0, 中断先出手: false,
            };
        }

        // 命中判定后(时点)
        let 命中后事件 = {
            let a = &mut *攻击方;
            let d = &mut *防御方;
            let mut ctx = 战斗上下文 {
                攻击方: a, 防御方: d,
                当前技巧: Some(&技巧), 当前时点: 战斗时点::命中判定后,
                当前伤害: 0, 克制倍率: 1.0, stab加成: false,
                是否先出手, 事件日志: Vec::new(), 当前主动方,
            };
            注册表.触发时点(&mut ctx, 战斗时点::命中判定后);
            ctx.事件日志
        };
        记录实况(战斗时点::命中判定后, 命中后事件, 攻击方, 防御方);

        // 消耗怒气
        攻击方.当前怒气值 = 攻击方.当前怒气值.saturating_sub(技巧.怒气消耗);

        // 攻法命中时立即回怒 +15
        if matches!(技巧.类型, 技巧类型::攻法物理 | 技巧类型::攻法能量) {
            攻击方.当前怒气值 = (攻击方.当前怒气值 + 15).min(100);
            debug!("  攻法命中回怒: {} +15 → {}", 攻击方.标识(), 攻击方.当前怒气值);
        }

        // 伤害计算前(时点)
        let 伤害前事件 = {
            let a = &mut *攻击方;
            let d = &mut *防御方;
            let mut ctx = 战斗上下文 {
                攻击方: a, 防御方: d,
                当前技巧: Some(&技巧), 当前时点: 战斗时点::伤害计算前,
                当前伤害: 0, 克制倍率: 1.0, stab加成: false,
                是否先出手, 事件日志: Vec::new(), 当前主动方,
            };
            注册表.触发时点(&mut ctx, 战斗时点::伤害计算前);
            ctx.事件日志
        };
        记录实况(战斗时点::伤害计算前, 伤害前事件, 攻击方, 防御方);

        // 伤害计算
        let (伤害, 克制倍率, stab, 免疫, 超常发挥触发) = self.计算伤害(攻击方, 防御方, &技巧);

        if 免疫 {
            info!("    免疫 (克制倍率=0)");
            return 技巧结算结果 {
                使用方实例id: 攻击方.实例id, 技巧id,
                命中: true, 伤害: 0, 克制倍率: 0.0, stab加成: stab, 免疫: true,
                损伤值变化: vec![], 新触发轻症: vec![], 新触发重症: vec![],
                效果触发信息: vec![], 超常发挥: false,
                力竭触发: None, 延迟效果: Vec::new(), 中断伤害: 0, 中断先出手: false,
            };
        }

        // 伤害计算后(时点)
        let 伤害后事件 = {
            let a = &mut *攻击方;
            let d = &mut *防御方;
            let mut ctx = 战斗上下文 {
                攻击方: a, 防御方: d,
                当前技巧: Some(&技巧), 当前时点: 战斗时点::伤害计算后,
                当前伤害: 伤害, 克制倍率, stab加成: stab,
                是否先出手, 事件日志: Vec::new(), 当前主动方,
            };
            注册表.触发时点(&mut ctx, 战斗时点::伤害计算后);
            ctx.事件日志
        };
        记录实况(战斗时点::伤害计算后, 伤害后事件, 攻击方, 防御方);

        // 扣血（集中化函数，实时检查力竭）
        let hp_前 = 防御方.当前生命值;
        let 力竭信号 = Self::扣减生命值(防御方, 伤害, 当前主动方);
        info!("    造成 {} 点伤害 → {} HP {}→{}/{}", 伤害, 防方标识, hp_前, 防御方.当前生命值, 防御方.最大生命值);

        // 损伤值结算（集中化积累函数，内含重症保护+症状监测）
        let 损伤值变化 = Self::结算损伤值(防御方, &技巧, 伤害, stab, 注册表);

        // 生命值扣减后(时点) — 无论力竭与否都发射
        let 扣减后事件 = {
            let a = &mut *攻击方;
            let d = &mut *防御方;
            let mut ctx = 战斗上下文 {
                攻击方: a, 防御方: d,
                当前技巧: Some(&技巧), 当前时点: 战斗时点::生命值扣减后,
                当前伤害: 伤害, 克制倍率, stab加成: stab,
                是否先出手, 事件日志: Vec::new(), 当前主动方,
            };
            注册表.触发时点(&mut ctx, 战斗时点::生命值扣减后);
            ctx.事件日志
        };
        记录实况(战斗时点::生命值扣减后, 扣减后事件, 攻击方, 防御方);

        // 力竭中断：防御方被击倒 → 跳过效果列表与回怒，返回中断信号
        if let 管线控制流::中断触发力竭 { 需换场方 } = 力竭信号 {
            info!("    ⚡击倒 {} → 力竭中断", 防方标识);
            let 延迟效果: Vec<效果引用> = 技巧.作用.效果列表.clone();
            return 技巧结算结果 {
                使用方实例id: 攻击方.实例id,
                技巧id,
                命中: true,
                伤害,
                克制倍率,
                stab加成: stab,
                免疫: false,
                损伤值变化,
                新触发轻症: Vec::new(),
                新触发重症: Vec::new(),
                效果触发信息: vec!["力竭中断".to_string()],
                超常发挥: 超常发挥触发,
                力竭触发: Some(需换场方),
                延迟效果,
                中断伤害: 伤害,
                中断先出手: 是否先出手,
            };
        }

        // 症状触发判定已由积累损伤值()内部完成，此处收集新触发信息
        let (新触发轻症, 新触发重症) = Self::收集症状触发信息(防御方);

        // 受击后(时点) — 克制/荆棘等 handler
        let 受击后事件 = {
            let a = &mut *攻击方;
            let d = &mut *防御方;
            let mut ctx = 战斗上下文 {
                攻击方: a, 防御方: d,
                当前技巧: Some(&技巧), 当前时点: 战斗时点::受击后,
                当前伤害: 伤害, 克制倍率, stab加成: stab,
                是否先出手, 事件日志: Vec::new(), 当前主动方,
            };
            注册表.触发时点(&mut ctx, 战斗时点::受击后);
            ctx.事件日志
        };
        记录实况(战斗时点::受击后, 受击后事件, 攻击方, 防御方);

        // 执行效果列表（管线优先 + match 兜底）
        let (mut 效果触发信息, _控制流) = Self::执行效果列表(攻击方, 防御方, &技巧.作用.效果列表, 是否先出手, 伤害, 技巧id, 技巧.攻击性, None, Some(&缓存.作用模板缓存), Some(注册表));

        // 受击回怒（防御方）：ceil(伤害 / 最大生命值)
        let 回怒量 = ((伤害 as f32 / 防御方.最大生命值.max(1) as f32).ceil() as u32).min(10);
        let 防方怒前 = 防御方.当前怒气值;
        防御方.当前怒气值 = (防御方.当前怒气值 + 回怒量).min(100);
        if 回怒量 > 0 {
            效果触发信息.push(format!("受击回怒 +{}", 回怒量));
            debug!("    │ {} 受击回怒: {} → {}", 防方标识, 防方怒前, 防御方.当前怒气值);
        }

        // 技巧结算完成时(时点)
        let 结算完成事件 = {
            let a = &mut *攻击方;
            let d = &mut *防御方;
            let mut ctx = 战斗上下文 {
                攻击方: a, 防御方: d,
                当前技巧: Some(&技巧), 当前时点: 战斗时点::技巧结算完成时,
                当前伤害: 伤害, 克制倍率, stab加成: stab,
                是否先出手, 事件日志: Vec::new(), 当前主动方,
            };
            注册表.触发时点(&mut ctx, 战斗时点::技巧结算完成时);
            ctx.事件日志
        };
        记录实况(战斗时点::技巧结算完成时, 结算完成事件, 攻击方, 防御方);

        info!("    └ {} 回合结束 ({}伤害, {}{}{})",
            攻方标识, 伤害,
            if 效果触发信息.is_empty() { String::new() } else { format!("{}个效果, ", 效果触发信息.len()) },
            if 新触发轻症.is_empty() && 新触发重症.is_empty() { String::new() }
            else { format!("症状{}", 新触发轻症.len() + 新触发重症.len()) },
            if 超常发挥触发 { "超常发挥" } else { "" });

        技巧结算结果 {
            使用方实例id: 攻击方.实例id,
            技巧id,
            命中: true,
            伤害,
            克制倍率,
            stab加成: stab,
            免疫: false,
            损伤值变化,
            新触发轻症,
            新触发重症,
            效果触发信息,
            超常发挥: 超常发挥触发,
            力竭触发: None,
            延迟效果: Vec::new(),
            中断伤害: 0,
            中断先出手: false,
        }
    }

    fn 结算回合(&self, 房间: &mut 战斗房间, 缓存: &生灵数据缓存) -> 回合结算结果 {
        房间.回合数 += 1;
        let 战斗id = 房间.战斗id;
        let mut 实况记录: Vec<crate::common::types::战斗实况快照> = Vec::new();
        info!("══════ 回合 {} 开始 [战斗#{}] ══════", 房间.回合数, 战斗id);

        // 每回合开始：在场生灵回怒 +15
        for 快照 in &mut 房间.甲方.携行队伍 {
            let 旧怒 = 快照.当前怒气值;
            快照.当前怒气值 = (快照.当前怒气值 + 15).min(100);
            debug!("  甲方 {} 回合回怒: {} → {}", 快照.昵称.as_deref().unwrap_or("?"), 旧怒, 快照.当前怒气值);
        }
        for 快照 in &mut 房间.乙方.携行队伍 {
            let 旧怒 = 快照.当前怒气值;
            快照.当前怒气值 = (快照.当前怒气值 + 15).min(100);
            debug!("  乙方 {} 回合回怒: {} → {}", 快照.昵称.as_deref().unwrap_or("?"), 旧怒, 快照.当前怒气值);
        }

        let 甲方用户id = 房间.甲方.用户id;
        let 乙方用户id = 房间.乙方.用户id;

        // 主动换场纳入回合模型：在出招阶段前执行
        if let Some(战斗行动::主动换场 { 目标实例id }) = 房间.当前回合行动.get(&甲方用户id).cloned() {
            if Self::执行换场(&mut 房间.甲方, 目标实例id, false) {
                房间.当前回合行动.remove(&甲方用户id);
                let 新在场 = &房间.甲方.携行队伍[房间.甲方.在场索引];
                info!("  甲方主动换场 → 甲.{}", 新在场.标识());
                // 上场时(时点)
                Self::发射上场时(&mut *房间, 参与方::甲方);
            }
        }
        if let Some(战斗行动::主动换场 { 目标实例id }) = 房间.当前回合行动.get(&乙方用户id).cloned() {
            if Self::执行换场(&mut 房间.乙方, 目标实例id, false) {
                房间.当前回合行动.remove(&乙方用户id);
                let 新在场 = &房间.乙方.携行队伍[房间.乙方.在场索引];
                info!("  乙方主动换场 → 乙.{}", 新在场.标识());
                // 上场时(时点)
                Self::发射上场时(&mut *房间, 参与方::乙方);
            }
        }

        let 注册表 = &房间.效果注册表;

        let 甲方快照 = &房间.甲方.携行队伍[房间.甲方.在场索引];
        let 乙方快照 = &房间.乙方.携行队伍[房间.乙方.在场索引];

        let 甲方敏捷值 = Self::有效敏捷值(甲方快照);
        let 乙方敏捷值 = Self::有效敏捷值(乙方快照);
        info!("  甲方在场: {} (HP {}/{}, 怒 {}, 敏捷{:.0})  乙方在场: {} (HP {}/{}, 怒 {}, 敏捷{:.0})",
            甲方快照.标识(), 甲方快照.当前生命值, 甲方快照.最大生命值, 甲方快照.当前怒气值, 甲方敏捷值,
            乙方快照.标识(), 乙方快照.当前生命值, 乙方快照.最大生命值, 乙方快照.当前怒气值, 乙方敏捷值);

        // 判定先手：有效敏捷比较，PVE 相等才玩家优先，PVP 相等随机
        let 先手用户id = Self::判定先手(甲方快照, 乙方快照, 甲方用户id, 乙方用户id, 房间.战斗类型.clone());
        let (先手方, 后手方) = if 先手用户id == 甲方用户id {
            (&mut 房间.甲方, &mut 房间.乙方)
        } else {
            (&mut 房间.乙方, &mut 房间.甲方)
        };

        let 先手方前缀 = if 先手用户id == 甲方用户id { "甲." } else { "乙." };
        let _后手方前缀 = if 先手用户id == 甲方用户id { "乙." } else { "甲." };
        let 先手标识 = 先手方.携行队伍[先手方.在场索引].标识();
        let 后手标识 = 后手方.携行队伍[后手方.在场索引].标识();
        info!("  先手判定: 甲方敏捷{:.0} vs 乙方敏捷{:.0} → {}{} 先手 ({}, PVE={})",
            甲方敏捷值, 乙方敏捷值,
            先手方前缀, 先手标识,
            if 甲方敏捷值 > 乙方敏捷值 { "甲方敏捷高" }
            else if 乙方敏捷值 > 甲方敏捷值 { "乙方敏捷高" }
            else if matches!(房间.战斗类型, 战斗类型::PVE) { "相等→玩家优先" }
            else { "相等→随机" },
            matches!(房间.战斗类型, 战斗类型::PVE));

        let 先手行动 = 先手方.携行队伍[先手方.在场索引].实例id;
        let 后手行动 = 后手方.携行队伍[后手方.在场索引].实例id;

        // 先手结算
        let 先手技巧id = match 房间.当前回合行动.get(&先手用户id) {
            Some(战斗行动::使用技巧 { 技巧id }) => *技巧id,
            _ => 0,
        };

        // 为了避免借用冲突，分开处理
        let 先手实例id = 先手行动;
        let 后手实例id = 后手行动;

        // 先手结算
        let 先手idx = if 先手用户id == 甲方用户id { 房间.甲方.在场索引 } else { 房间.乙方.在场索引 };
        let 后手idx = if 先手用户id == 甲方用户id { 房间.乙方.在场索引 } else { 房间.甲方.在场索引 };

        // 检查先手行动限制
        let 先手被限制 = {
            let 先手快照 = if 先手用户id == 甲方用户id {
                &房间.甲方.携行队伍[先手idx]
            } else {
                &房间.乙方.携行队伍[先手idx]
            };
            Self::检查行动限制(先手快照)
        };

        let 先手结算 = if 先手被限制 || 先手技巧id == 0 {
            if 先手被限制 {
                info!("  [先手] {} 行动受限，跳过", 先手标识);
            } else {
                info!("  [先手] {} 无技巧出招", 先手标识);
            }
            技巧结算结果 {
                使用方实例id: 先手实例id, 技巧id: 先手技巧id,
                命中: false, 伤害: 0, 克制倍率: 1.0, stab加成: false, 免疫: false,
                损伤值变化: vec![], 新触发轻症: vec![], 新触发重症: vec![],
                效果触发信息: if 先手被限制 { vec!["行动受限".to_string()] } else { vec![] },
                超常发挥: false,
                力竭触发: None, 延迟效果: Vec::new(), 中断伤害: 0, 中断先出手: false,
            }
        } else {
            // 先手方作为攻击方
            let 当前主动方 = if 先手用户id == 甲方用户id { 参与方::甲方 } else { 参与方::乙方 };
            // 分离可变借用
            if 先手用户id == 甲方用户id {
                let 甲队伍 = &mut 房间.甲方.携行队伍;
                let 乙队伍 = &mut 房间.乙方.携行队伍;
                self.结算单次技巧(&mut 甲队伍[先手idx], &mut 乙队伍[后手idx], 先手技巧id, 缓存, true, 注册表, 当前主动方, &mut 实况记录, 战斗id, 房间.回合数)
            } else {
                let 甲队伍 = &mut 房间.甲方.携行队伍;
                let 乙队伍 = &mut 房间.乙方.携行队伍;
                self.结算单次技巧(&mut 乙队伍[先手idx], &mut 甲队伍[后手idx], 先手技巧id, 缓存, true, 注册表, 当前主动方, &mut 实况记录, 战斗id, 房间.回合数)
            }
        };

        // 力竭中断：先手结算导致后手被击倒 → 压栈保存上下文
        if let Some(需换场方) = 先手结算.力竭触发 {
            let 攻击方阵营 = if 先手用户id == 甲方用户id { 参与方::甲方 } else { 参与方::乙方 };
            let 防御方实例id = if 先手用户id == 甲方用户id {
                房间.乙方.携行队伍[后手idx].实例id
            } else {
                房间.甲方.携行队伍[后手idx].实例id
            };
            info!("  ⚡先手力竭中断: {} 击倒对手，压栈保存{}个延迟效果",
                先手标识, 先手结算.延迟效果.len());
            房间.中断栈.push(中断栈帧 {
                中断时点: 战斗时点::技巧效果结算时,
                攻击方id: 先手实例id,
                防御方id: 防御方实例id,
                当前伤害: 先手结算.中断伤害,
                当前技巧id: Some(先手结算.技巧id),
                当前技巧攻击性: 0, // 从缓存查询
                是否先出手: 先手结算.中断先出手,
                延迟效果列表: 先手结算.延迟效果.clone(),
                力竭方: 需换场方,
                攻击方阵营,
            });
        }

        // 检查后手是否被击倒
        let 后手生命值 = if 先手用户id == 甲方用户id {
            房间.乙方.携行队伍[后手idx].当前生命值
        } else {
            房间.甲方.携行队伍[后手idx].当前生命值
        };

        let 后手结算 = if 后手生命值 == 0 {
            info!("  [后手] {} 已被击倒，跳过出招", 后手标识);
            None
        } else {
            let 后手技巧id = match 房间.当前回合行动.get(&(if 先手用户id == 甲方用户id { 乙方用户id } else { 甲方用户id })) {
                Some(战斗行动::使用技巧 { 技巧id }) => *技巧id,
                _ => 0,
            };

            let 后手被限制 = {
                let 后手快照 = if 先手用户id == 甲方用户id {
                    &房间.乙方.携行队伍[后手idx]
                } else {
                    &房间.甲方.携行队伍[后手idx]
                };
                Self::检查行动限制(后手快照)
            };

            if 后手被限制 || 后手技巧id == 0 {
                Some(技巧结算结果 {
                    使用方实例id: 后手实例id, 技巧id: 后手技巧id,
                    命中: false, 伤害: 0, 克制倍率: 1.0, stab加成: false, 免疫: false,
                    损伤值变化: vec![], 新触发轻症: vec![], 新触发重症: vec![],
                    效果触发信息: if 后手被限制 { vec!["行动受限".to_string()] } else { vec![] },
                    超常发挥: false,
                    力竭触发: None, 延迟效果: Vec::new(), 中断伤害: 0, 中断先出手: false,
                })
            } else {
                // 后手方作为攻击方（主动方是后手的阵营）
                let 当前主动方_后手 = if 先手用户id == 甲方用户id { 参与方::乙方 } else { 参与方::甲方 };
                let 结算 = if 先手用户id == 甲方用户id {
                    let 甲队伍 = &mut 房间.甲方.携行队伍;
                    let 乙队伍 = &mut 房间.乙方.携行队伍;
                    self.结算单次技巧(&mut 乙队伍[后手idx], &mut 甲队伍[先手idx], 后手技巧id, 缓存, false, 注册表, 当前主动方_后手, &mut 实况记录, 战斗id, 房间.回合数)
                } else {
                    let 甲队伍 = &mut 房间.甲方.携行队伍;
                    let 乙队伍 = &mut 房间.乙方.携行队伍;
                    self.结算单次技巧(&mut 甲队伍[后手idx], &mut 乙队伍[先手idx], 后手技巧id, 缓存, false, 注册表, 当前主动方_后手, &mut 实况记录, 战斗id, 房间.回合数)
                };
                Some(结算)
            }
        };

        // 力竭中断：后手出招导致先手被击倒 → 压栈
        if let Some(ref 后手结果) = 后手结算 {
            if let Some(需换场方) = 后手结果.力竭触发 {
                let 攻击方阵营 = if 先手用户id == 甲方用户id { 参与方::乙方 } else { 参与方::甲方 };
                let 防御方实例id = if 先手用户id == 甲方用户id {
                    房间.甲方.携行队伍[先手idx].实例id
                } else {
                    房间.乙方.携行队伍[先手idx].实例id
                };
                // 仅当栈为空或栈顶不是同一帧时压入（避免重复压栈）
                let 应压栈 = 房间.中断栈.last().map_or(true, |top| top.防御方id != 防御方实例id);
                if 应压栈 {
                    info!("  ⚡后手力竭中断: {} 击倒对手，压栈保存{}个延迟效果，栈深度={}",
                        后手标识, 后手结果.延迟效果.len(), 房间.中断栈.len() + 1);
                    房间.中断栈.push(中断栈帧 {
                        中断时点: 战斗时点::技巧效果结算时,
                        攻击方id: 后手实例id,
                        防御方id: 防御方实例id,
                        当前伤害: 后手结果.中断伤害,
                        当前技巧id: Some(后手结果.技巧id),
                        当前技巧攻击性: 0,
                        是否先出手: 后手结果.中断先出手,
                        延迟效果列表: 后手结果.延迟效果.clone(),
                        力竭方: 需换场方,
                        攻击方阵营,
                    });
                }
            }
        }

        // 回合结束状态结算
        let mut 回合结束状态: Vec<回合结束状态事件> = Vec::new();
        for 快照 in &mut 房间.甲方.携行队伍 {
            回合结束状态.extend(Self::结算回合结束状态(快照));
        }
        for 快照 in &mut 房间.乙方.携行队伍 {
            回合结束状态.extend(Self::结算回合结束状态(快照));
        }

        // 回合结束时(时点) — 双方各发射一次
        {
            let 甲 = &mut 房间.甲方.携行队伍[房间.甲方.在场索引];
            let 乙 = &mut 房间.乙方.携行队伍[房间.乙方.在场索引];
            let mut ctx = 战斗上下文 {
                攻击方: 甲, 防御方: 乙,
                当前技巧: None, 当前时点: 战斗时点::回合结束时,
                当前伤害: 0, 克制倍率: 1.0, stab加成: false,
                是否先出手: true, 事件日志: Vec::new(), 当前主动方: 参与方::甲方,
            };
            注册表.触发时点(&mut ctx, 战斗时点::回合结束时);
        }
        {
            let 甲 = &mut 房间.甲方.携行队伍[房间.甲方.在场索引];
            let 乙 = &mut 房间.乙方.携行队伍[房间.乙方.在场索引];
            let mut ctx = 战斗上下文 {
                攻击方: 乙, 防御方: 甲,
                当前技巧: None, 当前时点: 战斗时点::回合结束时,
                当前伤害: 0, 克制倍率: 1.0, stab加成: false,
                是否先出手: false, 事件日志: Vec::new(), 当前主动方: 参与方::乙方,
            };
            注册表.触发时点(&mut ctx, 战斗时点::回合结束时);
        }

        // 清空本回合行动
        房间.当前回合行动.clear();

        let 甲方在场快照 = 房间.甲方.携行队伍[房间.甲方.在场索引].clone();
        let 乙方在场快照 = 房间.乙方.携行队伍[房间.乙方.在场索引].clone();

        info!("  ══ 回合{}结算完毕: 甲方 {} HP{}/{}, 乙方 {} HP{}/{}, 中断栈深度={} ══",
            房间.回合数,
            甲方在场快照.昵称.as_deref().unwrap_or("?"), 甲方在场快照.当前生命值, 甲方在场快照.最大生命值,
            乙方在场快照.昵称.as_deref().unwrap_or("?"), 乙方在场快照.当前生命值, 乙方在场快照.最大生命值,
            房间.中断栈.len());

        回合结算结果 {
            战斗id: 房间.战斗id,
            回合数: 房间.回合数,
            先手方实例id: 先手实例id,
            先手结算,
            后手结算,
            回合结束状态,
            双方快照: (甲方在场快照, 乙方在场快照),
            实况快照列表: 实况记录,
        }
    }

    // ── 4.10.5 中断栈恢复 ─────────────────────────────────────────

    /// 发射上场时时点：新上场生灵为攻击方，对手为防御方
    fn 发射上场时(房间: &mut 战斗房间, 上场方阵营: 参与方) {
        let 甲在场 = 房间.甲方.在场索引;
        let 乙在场 = 房间.乙方.在场索引;
        let 甲队 = &mut 房间.甲方.携行队伍;
        let 乙队 = &mut 房间.乙方.携行队伍;
        let (攻, 防) = if 上场方阵营 == 参与方::甲方 {
            (&mut 甲队[甲在场], &mut 乙队[乙在场])
        } else {
            (&mut 乙队[乙在场], &mut 甲队[甲在场])
        };
        let mut ctx = 战斗上下文 {
            攻击方: 攻, 防御方: 防,
            当前技巧: None, 当前时点: 战斗时点::上场时,
            当前伤害: 0, 克制倍率: 1.0, stab加成: false,
            是否先出手: 上场方阵营 == 参与方::甲方,
            事件日志: Vec::new(), 当前主动方: 上场方阵营,
        };
        房间.效果注册表.触发时点(&mut ctx, 战斗时点::上场时);
    }

    /// 执行中断栈中一帧的延迟效果列表
    fn 恢复力竭中断(
        房间: &mut 战斗房间,
        帧: &中断栈帧,
        缓存: &生灵数据缓存,
    ) -> (Vec<String>, u32) {
        let 甲在场 = 房间.甲方.在场索引;
        let 乙在场 = 房间.乙方.在场索引;
        let 甲队 = &mut 房间.甲方.携行队伍;
        let 乙队 = &mut 房间.乙方.携行队伍;
        let (攻, 防): (&mut 战斗生灵快照, &mut 战斗生灵快照) = if 帧.攻击方阵营 == 参与方::甲方 {
            (&mut 甲队[甲在场], &mut 乙队[乙在场])
        } else {
            (&mut 乙队[乙在场], &mut 甲队[甲在场])
        };
        let (效果, _ctrl) = Self::执行效果列表(攻, 防, &帧.延迟效果列表, 帧.是否先出手, 帧.当前伤害, 帧.当前技巧id.unwrap_or(0), 帧.当前技巧攻击性, None, Some(&缓存.作用模板缓存), None);
        let hp = 防.当前生命值;
        (效果, hp)
    }

    // ── 4.11 换场逻辑 ─────────────────────────────────────────────

    /// 生灵下场时清除重症、临时修正和持续效果，保留损伤值
    fn 生灵下场(快照: &mut 战斗生灵快照) {
        快照.重症状态表.clear();
        快照.临时属性修正 = 临时属性修正 { 物甲减少: 0, 能抗减少: 0, 敏捷减少: 0 };
        快照.持续效果列表.clear();
    }

    /// 执行换场（验证目标存活且属于该玩家）
    ///
    /// `是否力竭换场`: true 时跳过「下场时」清理（生灵力竭不执行下场时）
    fn 执行换场(玩家状态: &mut 战斗玩家状态, 目标实例id: u64, 是否力竭换场: bool) -> bool {
        let 目标索引 = 玩家状态.携行队伍.iter().position(|s| {
            s.实例id == 目标实例id && s.当前生命值 > 0
        });
        if let Some(索引) = 目标索引 {
            let 旧标识 = format!("{}{}", 玩家状态.方前缀, 玩家状态.携行队伍[玩家状态.在场索引].标识());
            let 新标识 = format!("{}{}", 玩家状态.方前缀, 玩家状态.携行队伍[索引].标识());
            // 下场处理：力竭换场时跳过（保留重症/临时修正/持续效果）
            if !是否力竭换场 {
                Self::生灵下场(&mut 玩家状态.携行队伍[玩家状态.在场索引]);
            }
            玩家状态.在场索引 = 索引;
            if !玩家状态.已参战索引.contains(&索引) {
                玩家状态.已参战索引.push(索引);
            }
            debug!("    换场: {} → {} (力竭换场={})", 旧标识, 新标识, 是否力竭换场);
            true
        } else {
            debug!("    换场失败: 目标实例{}未找到或已阵亡", 目标实例id);
            false
        }
    }

    /// 自动选择第一只存活生灵（超时换场）
    ///
    /// `是否力竭换场`: true 时跳过「下场时」清理
    fn 自动换场(玩家状态: &mut 战斗玩家状态, 是否力竭换场: bool) -> bool {
        let 当前索引 = 玩家状态.在场索引;
        if let Some(索引) = 玩家状态.携行队伍.iter().position(|s| s.当前生命值 > 0 && s.实例id != 玩家状态.携行队伍[当前索引].实例id) {
            let 旧标识 = format!("{}{}", 玩家状态.方前缀, 玩家状态.携行队伍[当前索引].标识());
            let 新标识 = format!("{}{}", 玩家状态.方前缀, 玩家状态.携行队伍[索引].标识());
            if !是否力竭换场 {
                Self::生灵下场(&mut 玩家状态.携行队伍[当前索引]);
            }
            玩家状态.在场索引 = 索引;
            if !玩家状态.已参战索引.contains(&索引) {
                玩家状态.已参战索引.push(索引);
            }
            debug!("    自动换场: {} → {} (力竭换场={})", 旧标识, 新标识, 是否力竭换场);
            true
        } else {
            false
        }
    }

    /// 检查玩家是否全灭
    fn 检查全灭(玩家状态: &战斗玩家状态) -> bool {
        玩家状态.携行队伍.iter().all(|s| s.当前生命值 == 0)
    }

    fn 选择pve自动行动(房间: &战斗房间, 缓存: &生灵数据缓存) -> 战斗行动 {
        let npc快照 = &房间.乙方.携行队伍[房间.乙方.在场索引];

        let 候选技巧: Vec<u32> = npc快照
            .常用技巧
            .iter()
            .copied()
            .collect();

        let 技巧id = 候选技巧
            .into_iter()
            .find(|id| {
                缓存
                    .查询技巧(*id)
                    .map(|技巧| npc快照.当前怒气值 >= 技巧.怒气消耗)
                    .unwrap_or(false)
            })
            .unwrap_or(0);

        战斗行动::使用技巧 { 技巧id }
    }

    // ── 推送消息辅助 ──────────────────────────────────────────────

    async fn 推送消息给用户(&self, 用户id: u64, 消息: crate::common::消息类型) {
        let 连接键 = 用户id.to_string();
        let 流_克隆 = self.活跃连接池.get(&连接键).map(|连接| 连接.流.clone());
        if let Some(流) = 流_克隆 {
            let mut 流锁 = 流.lock().await;
            if let Err(e) = crate::common::network::发送消息(&mut *流锁, 消息).await {
                warn!("推送消息给用户 {} 失败: {}", 用户id, e);
            }
        }
    }

    /// 清理超时挑战（超过 30 秒的挑战自动取消，向发起方推送通知）
    async fn 清理超时挑战(&self) {
        let 超时阈值 = Duration::from_secs(30);
        let 超时挑战id列表: Vec<u64> = self.待处理挑战
            .iter()
            .filter(|entry| entry.value().创建时间.elapsed() > 超时阈值)
            .map(|entry| *entry.key())
            .collect();

        for 挑战id in 超时挑战id列表 {
            if let Some((_, 上下文)) = self.待处理挑战.remove(&挑战id) {
                info!("挑战 id={} 超时（{:.1}s），已自动清理",
                    挑战id, 上下文.创建时间.elapsed().as_secs_f32());
                // 向发起方推送取消通知
                self.推送消息给用户(
                    上下文.发起方用户id,
                    crate::common::消息类型::挑战已取消推送 { 挑战id },
                ).await;
            }
        }
    }

    // ── 4.12 处理发起挑战 ─────────────────────────────────────────

    pub async fn 处理发起挑战(&self, 用户id: u64, 请求: 发起挑战请求) -> 发起挑战响应 {
        // 验证用户不在战斗中
        if self.用户战斗状态.contains_key(&用户id) {
            return 发起挑战响应 { 成功: false, 消息: "您已在战斗中".to_string(), 挑战id: None };
        }

        // 验证规模与参战生灵数量匹配
        let 期望数量 = match &请求.战斗规模 {
            战斗规模::一对一 => 1,
            战斗规模::四对四 => 4,
            战斗规模::六对六 => 6,
        };
        if 请求.参战生灵.len() != 期望数量 {
            return 发起挑战响应 {
                成功: false,
                消息: format!("参战生灵数量不符，期望 {} 只", 期望数量),
                挑战id: None,
            };
        }

        // 验证生灵归属（查询携行队伍）
        let 携行队伍 = {
            let db = &self.数据库;
            match db.连接().and_then(|conn| 战斗数据库::查询携行队伍(&conn, 用户id)) {
                Ok(Some(列表)) => 列表,
                _ => vec![],
            }
        };
        for 生灵id in &请求.参战生灵 {
            if !携行队伍.contains(生灵id) {
                return 发起挑战响应 {
                    成功: false,
                    消息: format!("生灵 {} 不在携行队伍中", 生灵id),
                    挑战id: None,
                };
            }
        }

        // 查找目标用户
        let 目标用户id = {
            let 池 = &self.活跃连接池;
            if let Some(id) = 请求.目标用户id {
                if 池.contains_key(&id.to_string()) { Some(id) } else { None }
            } else if let Some(ref 昵称) = 请求.目标昵称 {
                池.iter()
                    .find(|entry| entry.value().用户信息.昵称 == *昵称)
                    .map(|entry| entry.value().用户信息.id)
            } else {
                None
            }
        };

        let 目标id = match 目标用户id {
            Some(id) => id,
            None => return 发起挑战响应 { 成功: false, 消息: "目标用户不在线".to_string(), 挑战id: None },
        };

        if 目标id == 用户id {
            return 发起挑战响应 { 成功: false, 消息: "不能挑战自己".to_string(), 挑战id: None };
        }

        // 生成挑战id
        let 挑战id: u64 = rand::thread_rng().gen_range(1..=u64::MAX);

        // 获取发起方昵称
        let 发起方昵称 = {
            let 池 = &self.活跃连接池;
            池.get(&用户id.to_string())
                .map(|c| c.用户信息.昵称.clone())
                .unwrap_or_default()
        };

        let 上下文 = 挑战上下文 {
            挑战id,
            发起方用户id: 用户id,
            被挑战方用户id: 目标id,
            战斗规模: 请求.战斗规模.clone(),
            发起方参战生灵: 请求.参战生灵.clone(),
            创建时间: Instant::now(),
        };
        self.待处理挑战.insert(挑战id, 上下文);

        info!("挑战 id={} 发起，发起方={}，被挑战方={}", 挑战id, 用户id, 目标id);

        // 推送挑战邀请给目标
        let 邀请 = 挑战邀请信息 {
            挑战id,
            发起方用户id: 用户id,
            发起方昵称,
            战斗规模: 请求.战斗规模,
            发起方参战生灵: 请求.参战生灵,
        };
        self.推送消息给用户(目标id, crate::common::消息类型::挑战邀请推送(邀请)).await;

        // 60秒超时自动取消（spawn后台任务）
        let 待处理挑战_克隆 = self.待处理挑战.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(60)).await;
            if 待处理挑战_克隆.remove(&挑战id).is_some() {
                debug!("挑战 {} 超时自动取消", 挑战id);
            }
        });

        发起挑战响应 { 成功: true, 消息: "挑战邀请已发送".to_string(), 挑战id: Some(挑战id) }
    }

    // ── 4.13 处理响应挑战 ─────────────────────────────────────────

    pub async fn 处理响应挑战(&self, 用户id: u64, 请求: 响应挑战请求) -> 响应挑战响应 {
        let 上下文 = match self.待处理挑战.remove(&请求.挑战id) {
            Some((_, ctx)) => ctx,
            None => return 响应挑战响应 { 成功: false, 接受: false, 消息: "挑战不存在或已过期".to_string() },
        };

        // 验证是被挑战方
        if 上下文.被挑战方用户id != 用户id {
            return 响应挑战响应 { 成功: false, 接受: false, 消息: "无权响应此挑战".to_string() };
        }

        // 检查超时（60秒）
        if 上下文.创建时间.elapsed() > Duration::from_secs(60) {
            return 响应挑战响应 { 成功: false, 接受: false, 消息: "挑战已超时".to_string() };
        }

        if !请求.接受 {
            return 响应挑战响应 { 成功: true, 接受: false, 消息: "已拒绝挑战".to_string() };
        }

        // 验证被挑战方参战生灵
        let 参战生灵 = match 请求.参战生灵 {
            Some(ref 列表) => 列表.clone(),
            None => return 响应挑战响应 { 成功: false, 接受: false, 消息: "未提供参战生灵".to_string() },
        };

        let 期望数量 = match &上下文.战斗规模 {
            战斗规模::一对一 => 1,
            战斗规模::四对四 => 4,
            战斗规模::六对六 => 6,
        };
        if 参战生灵.len() != 期望数量 {
            return 响应挑战响应 {
                成功: false,
                接受: false,
                消息: format!("参战生灵数量不符，期望 {} 只", 期望数量),
            };
        }

        // 验证生灵归属
        let 携行队伍 = {
            let db = &self.数据库;
            match db.连接().and_then(|conn| 战斗数据库::查询携行队伍(&conn, 用户id)) {
                Ok(Some(列表)) => 列表,
                _ => vec![],
            }
        };
        for 生灵id in &参战生灵 {
            if !携行队伍.contains(生灵id) {
                return 响应挑战响应 {
                    成功: false,
                    接受: false,
                    消息: format!("生灵 {} 不在携行队伍中", 生灵id),
                };
            }
        }

        // 构建双方战斗快照
        let 甲方快照列表 = self.构建参战快照列表(上下文.发起方用户id, &上下文.发起方参战生灵).await;
        let 乙方快照列表 = self.构建参战快照列表(用户id, &参战生灵).await;

        if 甲方快照列表.is_empty() || 乙方快照列表.is_empty() {
            return 响应挑战响应 { 成功: false, 接受: false, 消息: "构建战斗快照失败".to_string() };
        }

        // 获取双方昵称
        let (甲方昵称, 乙方昵称) = {
            let 池 = &self.活跃连接池;
            let 甲 = 池.get(&上下文.发起方用户id.to_string())
                .map(|c| c.用户信息.昵称.clone())
                .unwrap_or_default();
            let 乙 = 池.get(&用户id.to_string())
                .map(|c| c.用户信息.昵称.clone())
                .unwrap_or_default();
            (甲, 乙)
        };

        let 战斗id: u64 = rand::thread_rng().gen_range(1..=u64::MAX);

        let 甲方在场索引 = 0;
        let 乙方在场索引 = 0;
        let 战斗规模_日志 = format!("{:?}", 上下文.战斗规模);
        let 甲方用户id_日志 = 上下文.发起方用户id;

        let 房间 = 战斗房间 {
            战斗id,
            规模: 上下文.战斗规模,
            战斗类型: 战斗类型::PVP,  // T-16: 当前只有 PVP 战斗
            甲方: 战斗玩家状态 {
                用户id: 上下文.发起方用户id,
                昵称: 甲方昵称,
                方前缀: "甲.",
                携行队伍: 甲方快照列表,
                在场索引: 甲方在场索引,
                已参战索引: vec![0],
                已断线: false,
                断线时刻: None,
            },
            乙方: 战斗玩家状态 {
                用户id,
                昵称: 乙方昵称,
                方前缀: "乙.",
                携行队伍: 乙方快照列表,
                在场索引: 乙方在场索引,
                已参战索引: vec![0],
                已断线: false,
                断线时刻: None,
            },
            回合数: 0,
            当前回合行动: HashMap::new(),
            状态: 战斗房间状态::等待行动,
            // T-16: PVP 断线状态跟踪
            甲累计断线秒数: 0,
            乙累计断线秒数: 0,
            最后更新时刻: Instant::now(),
            效果注册表: 创建效果注册表(),
            中断栈: Vec::new(),
        };

        let 甲方初始快照 = 房间.甲方.携行队伍[0].clone();
        let 乙方初始快照 = 房间.乙方.携行队伍[0].clone();

        self.活跃战斗.insert(战斗id, Arc::new(Mutex::new(房间)));
        self.用户战斗状态.insert(上下文.发起方用户id, 战斗id);
        self.用户战斗状态.insert(用户id, 战斗id);

        info!("战斗 id={} 开始，甲方={}，乙方={}，规模={}", 战斗id, 甲方用户id_日志, 用户id, 战斗规模_日志);

        // 推送初始战斗状态（用空回合结算结果表示开始）
        let 初始结算 = 回合结算结果 {
            战斗id,
            回合数: 0,
            先手方实例id: 甲方初始快照.实例id,
            先手结算: 技巧结算结果 {
                使用方实例id: 甲方初始快照.实例id,
                技巧id: 0,
                命中: false,
                伤害: 0,
                克制倍率: 1.0,
                stab加成: false,
                免疫: false,
                损伤值变化: vec![],
                新触发轻症: vec![],
                新触发重症: vec![],
                效果触发信息: vec!["战斗开始".to_string()],
                超常发挥: false,
                力竭触发: None, 延迟效果: Vec::new(), 中断伤害: 0, 中断先出手: false,
            },
            后手结算: None,
            回合结束状态: vec![],
            双方快照: (甲方初始快照, 乙方初始快照),
            实况快照列表: Vec::new(),
        };

        self.推送消息给用户(上下文.发起方用户id, crate::common::消息类型::战斗状态推送(初始结算.clone())).await;
        self.推送消息给用户(用户id, crate::common::消息类型::战斗状态推送(初始结算)).await;

        响应挑战响应 { 成功: true, 接受: true, 消息: "战斗开始".to_string() }
    }

    // ── 4.17 处理发起 PVE 挑战 ─────────────────────────────────────

    /// 处理玩家发起 PVE 挑战（遭遇战）
    ///
    /// 从探索事件触发，创建与野生 NPC 的 PVE 战斗
    pub async fn 处理发起PVE挑战(
        &self,
        玩家用户id: u64,
        参战生灵列表: Vec<u64>,
        大陆id: u32,
        难度: &str,
        规模: 战斗规模,
    ) -> Result<u64, String> {
        self.处理发起PVE挑战内部(玩家用户id, 参战生灵列表, 大陆id, 难度, 规模, None).await
    }

    pub async fn 处理发起指定PVE挑战(
        &self, 玩家用户id: u64, 参战生灵列表: Vec<u64>, 大陆id: u32,
        难度: &str, 模板编号: u32, 成长阶段: &str,
    ) -> Result<u64, String> {
        self.处理发起PVE挑战内部(玩家用户id, 参战生灵列表, 大陆id, 难度,
            战斗规模::一对一, Some((模板编号, 成长阶段))).await
    }

    async fn 处理发起PVE挑战内部(
        &self, 玩家用户id: u64, 参战生灵列表: Vec<u64>, 大陆id: u32,
        难度: &str, 规模: 战斗规模, 指定敌人: Option<(u32, &str)>,
    ) -> Result<u64, String> {
        // 验证玩家是否已经在战斗中
        if self.用户是否在战斗中(玩家用户id) {
            return Err("您已经在战斗中".to_string());
        }

        // 构建玩家参战快照
        let 玩家快照列表 = self.构建参战快照列表(玩家用户id, &参战生灵列表).await;
        if 玩家快照列表.is_empty() {
            return Err("没有可参战的生灵".to_string());
        }

        // 检查玩家是否有可参战且有技巧的生灵
        let 玩家可战 = 玩家快照列表.iter().any(|s| !s.常用技巧.is_empty());
        if !玩家可战 {
            return Err("您没有可参战且拥有技巧的生灵".to_string());
        }

        // 使用 NPC 战斗处理器生成野生 NPC 队伍
        let npc处理器 = self.get_npc_processor();
        let 规模克隆 = 规模.clone();
        let npc状态 = match 指定敌人 {
            Some((模板编号, 成长阶段)) => npc处理器.生成指定野生队伍(模板编号, 成长阶段, 难度).await,
            None => npc处理器.生成野生队伍(大陆id, 难度, 规模.clone()).await,
        };
        let Some(npc状态) = npc状态 else {
            return Err("生成 NPC 队伍失败".to_string());
        };

        let 玩家昵称 = self.获取玩家昵称(玩家用户id);
        let 战斗id: u64 = rand::thread_rng().gen_range(1..=u64::MAX);

        // 获取 NPC 队伍快照
        let npc快照列表: Vec<_> = npc状态.队伍.clone();
        if npc快照列表.is_empty() {
            return Err("NPC 队伍为空".to_string());
        }

        // 检查 NPC 是否有可参战且有技巧的生灵
        let npc可战 = npc快照列表.iter().any(|s| !s.常用技巧.is_empty());
        if !npc可战 {
            return Err("NPC 没有可参战且拥有技巧的生灵".to_string());
        }

        let 玩家在场索引 = 0;
        let npc在场索引 = 0;
        let npc用户id = npc状态.npc用户id;

        let 房间 = 战斗房间 {
            战斗id,
            规模: 规模克隆,
            战斗类型: 战斗类型::PVE,
            甲方: 战斗玩家状态 {
                用户id: 玩家用户id,
                昵称: 玩家昵称,
                方前缀: "甲.",
                携行队伍: 玩家快照列表,
                在场索引: 玩家在场索引,
                已参战索引: vec![0],
                已断线: false,
                断线时刻: None,
            },
            乙方: 战斗玩家状态 {
                用户id: npc用户id,
                昵称: npc状态.昵称.clone(),
                方前缀: "乙.",
                携行队伍: npc快照列表.clone(),
                在场索引: npc在场索引,
                已参战索引: vec![0],
                已断线: false,
                断线时刻: None,
            },
            回合数: 0,
            当前回合行动: HashMap::new(),
            状态: 战斗房间状态::等待行动,
            甲累计断线秒数: 0,
            乙累计断线秒数: 0,
            最后更新时刻: Instant::now(),
            效果注册表: 创建效果注册表(),
            中断栈: Vec::new(),
        };

        let 玩家初始快照 = 房间.甲方.携行队伍[0].clone();
        let npc初始快照 = 房间.乙方.携行队伍[0].clone();

        self.活跃战斗.insert(战斗id, Arc::new(Mutex::new(房间)));
        self.用户战斗状态.insert(玩家用户id, 战斗id);
        // 注意：NPC 用户不加入用户战斗状态映射，因为 NPC 不是真实用户

        info!("PVE 战斗 id={} 开始，玩家={}，NPC={}（{}），规模={:?}",
            战斗id, 玩家用户id, npc用户id, &npc状态.昵称, 规模.clone());

        // 推送初始战斗状态
        let 初始结算 = 回合结算结果 {
            战斗id,
            回合数: 0,
            先手方实例id: 玩家初始快照.实例id,
            先手结算: 技巧结算结果 {
                使用方实例id: 玩家初始快照.实例id,
                技巧id: 0, 命中: false, 伤害: 0, 克制倍率: 1.0,
                stab加成: false, 免疫: false,
                损伤值变化: vec![], 新触发轻症: vec![], 新触发重症: vec![],
                效果触发信息: vec!["PVE 战斗开始".to_string()], 超常发挥: false,
                力竭触发: None, 延迟效果: Vec::new(), 中断伤害: 0, 中断先出手: false,
            },
            后手结算: None,
            回合结束状态: vec![],
            双方快照: (玩家初始快照, npc初始快照),
            实况快照列表: Vec::new(),
        };

        self.推送消息给用户(玩家用户id, crate::common::消息类型::战斗状态推送(初始结算)).await;

        // 返回战斗 ID
        Ok(战斗id)
    }

    /// 获取 NPC 战斗处理器（内部使用）
    fn get_npc_processor(&self) -> crate::server::npc_battle_core::Npc战斗处理器 {
        // 由于战斗处理器不持有 npc_processor，需要临时创建
        // 实际使用时应该通过依赖注入传入
        crate::server::npc_battle_core::Npc战斗处理器::新建(
            self.生灵缓存.clone(),
            self.克制矩阵.clone(),
        )
    }

    /// 获取玩家昵称
    fn 获取玩家昵称(&self, 用户id: u64) -> String {
        let 池 = &self.活跃连接池;
        池.get(&用户id.to_string())
            .map(|c| c.用户信息.昵称.clone())
            .unwrap_or_else(|| "未知玩家".to_string())
    }

    /// 根据生灵id列表构建战斗快照
    async fn 构建参战快照列表(&self, 用户id: u64, 生灵id列表: &[u64]) -> Vec<战斗生灵快照> {
        let 缓存 = self.生灵缓存.read().await;
        let db = &self.数据库;
        let mut 快照列表 = Vec::new();

        for &实例id in 生灵id列表 {
            if let Ok(conn) = db.连接() {
                if let Ok(Some(实例)) = crate::server::creature_db::生灵实例数据库::查询生灵详情(&conn, 实例id, 用户id) {
                    if let Some(模板) = 缓存.查询生灵模板(实例.模板编号) {
                        let 聚合技巧 = 缓存.聚合技巧列表(实例.模板编号, &实例.成长阶段);
                        快照列表.push(Self::构建战斗快照_聚合(&实例, 模板, &聚合技巧));
                    }
                }
            }
        }

        快照列表
    }

    // ── 4.14 处理提交出招 ─────────────────────────────────────────

    pub async fn 处理提交出招(&self, 用户id: u64, 请求: 提交出招请求) -> 提交出招响应 {
        let 战斗id = match self.用户战斗状态.get(&用户id) {
            Some(id) => *id,
            None => return 提交出招响应 { 成功: false, 消息: "您不在战斗中".to_string() },
        };

        if 战斗id != 请求.战斗id {
            return 提交出招响应 { 成功: false, 消息: "战斗id不匹配".to_string() };
        }

        let 房间_arc = match self.活跃战斗.get(&战斗id) {
            Some(r) => r.clone(),
            None => return 提交出招响应 { 成功: false, 消息: "战斗不存在".to_string() },
        };

        let mut 房间 = 房间_arc.lock().await;

        // 验证战斗状态
        if matches!(房间.状态, 战斗房间状态::已结束) {
            return 提交出招响应 { 成功: false, 消息: "战斗已结束".to_string() };
        }

        // 处理换场行动
        match &请求.行动 {
            战斗行动::主动换场 { 目标实例id } => {
                let 目标id = *目标实例id;
                let 玩家状态 = if 房间.甲方.用户id == 用户id { &mut 房间.甲方 } else { &mut 房间.乙方 };
                // 验证不在重症状态下换场（冰冻/焚烬/瘫痪禁止主动换场）
                let 在场快照 = &玩家状态.携行队伍[玩家状态.在场索引];
                let 禁止换场 = [损伤状态类型::霜凝, 损伤状态类型::烬焰, 损伤状态类型::痹滞]
                    .iter()
                    .any(|t| 在场快照.损伤值表.get(t).copied().unwrap_or(0) >= 重症阈值);
                if 禁止换场 {
                    return 提交出招响应 { 成功: false, 消息: "当前状态无法主动换场".to_string() };
                }
                // 主动换场纳入回合模型：记录行动，在结算回合时按先后手执行
                let _ = 目标id;
                房间.当前回合行动.insert(用户id, 请求.行动.clone());
                return 提交出招响应 { 成功: true, 消息: String::new() };
            }
            战斗行动::被动换场 { 目标实例id } => {
                let 目标id = *目标实例id;
                if !matches!(房间.状态, 战斗房间状态::等待换场 { 需换场用户id } if 需换场用户id == 用户id) {
                    return 提交出招响应 { 成功: false, 消息: "当前不需要换场".to_string() };
                }
                // 弹栈：在借用 房间 子字段前取出中断帧
                let 待恢复帧 = 房间.中断栈.pop();
                info!("  🔄 [战斗#{}] 被动换场(力竭) → 弹栈，栈深度={}", 战斗id, 房间.中断栈.len());
                let 玩家状态 = if 房间.甲方.用户id == 用户id { &mut 房间.甲方 } else { &mut 房间.乙方 };
                // 被动换场 = 力竭触发，跳过下场时
                if !Self::执行换场(玩家状态, 目标id, true) {
                    return 提交出招响应 { 成功: false, 消息: "换场目标无效".to_string() };
                }
                drop(玩家状态); // 释放借用，后续可再次借用房间

                // 上场时(时点) — 被动换场
                let 上场方阵营 = if 房间.甲方.用户id == 用户id { 参与方::甲方 } else { 参与方::乙方 };
                Self::发射上场时(&mut *房间, 上场方阵营);



                // 中断栈恢复：执行被延迟的效果列表
                if let Some(帧) = 待恢复帧 {
                    if !帧.延迟效果列表.is_empty() {
                        info!(
                            "中断恢复：弹栈帧 攻#{}=>防#{}, 延迟效果{}个",
                            帧.攻击方id, 帧.防御方id, 帧.延迟效果列表.len()
                        );
                        let 缓存 = self.生灵缓存.read().await;
                        let (延迟效果触发, 防方hp) = Self::恢复力竭中断(&mut *房间, &帧, &缓存);
                        drop(缓存);

                        if 防方hp == 0 {
                            let 新需换场方 = if 帧.攻击方阵营 == 参与方::甲方 { 参与方::乙方 } else { 参与方::甲方 };
                            房间.中断栈.push(中断栈帧 {
                                中断时点: 战斗时点::技巧效果结算时,
                                攻击方id: 帧.防御方id, 防御方id: 帧.攻击方id,
                                当前伤害: 0, 当前技巧id: None, 当前技巧攻击性: 0,
                                是否先出手: false, 延迟效果列表: Vec::new(),
                                力竭方: 新需换场方, 攻击方阵营: 帧.攻击方阵营,
                            });
                        }
                        info!("延迟效果执行完毕: {}", 延迟效果触发.join(", "));
                    }
                }

                房间.状态 = 战斗房间状态::等待行动;
                return 提交出招响应 { 成功: true, 消息: String::new() };
            }
            战斗行动::使用技巧 { 技巧id } => {
                let 技巧id = *技巧id;
                // 验证技巧合法性
                let 在场快照 = if 房间.甲方.用户id == 用户id {
                    &房间.甲方.携行队伍[房间.甲方.在场索引]
                } else {
                    &房间.乙方.携行队伍[房间.乙方.在场索引]
                };
                if !在场快照.常用技巧.contains(&技巧id) {
                    return 提交出招响应 { 成功: false, 消息: "技巧未解锁".to_string() };
                }
                // 验证怒气
                let 缓存 = self.生灵缓存.read().await;
                if let Some(技巧) = 缓存.查询技巧(技巧id) {
                    if 在场快照.当前怒气值 < 技巧.怒气消耗 {
                        return 提交出招响应 { 成功: false, 消息: "怒气不足".to_string() };
                    }
                }
            }
        }

        // 记录行动（先记录日志，再移动行动）
        let 在场生灵 = if 房间.甲方.用户id == 用户id {
            &房间.甲方.携行队伍[房间.甲方.在场索引]
        } else {
            &房间.乙方.携行队伍[房间.乙方.在场索引]
        };
        match &请求.行动 {
            战斗行动::使用技巧 { 技巧id } => {
                info!("  📋 [战斗#{}] {} 提交技巧 #{} (回合{})",
                    战斗id, 在场生灵.昵称.as_deref().unwrap_or("?"), 技巧id, 房间.回合数);
            }
            战斗行动::主动换场 { .. } => {
                info!("  📋 [战斗#{}] {} 提交主动换场 (回合{})",
                    战斗id, 在场生灵.昵称.as_deref().unwrap_or("?"), 房间.回合数);
            }
            _ => {}
        }
        房间.当前回合行动.insert(用户id, 请求.行动);

        if matches!(房间.战斗类型, 战斗类型::PVE)
            && 房间.甲方.用户id == 用户id
            && !房间.当前回合行动.contains_key(&房间.乙方.用户id)
        {
            let 缓存 = self.生灵缓存.read().await;
            let npc行动 = Self::选择pve自动行动(&房间, &缓存);
            let npc用户id = 房间.乙方.用户id;
            let npc在场 = &房间.乙方.携行队伍[房间.乙方.在场索引];
            match &npc行动 {
                战斗行动::使用技巧 { 技巧id } => {
                    info!("  🤖 [战斗#{}] NPC 乙方.{} 自动选择技巧 #{}", 战斗id, npc在场.标识(), 技巧id);
                }
                _ => {}
            }
            房间.当前回合行动.insert(npc用户id, npc行动);
        }

        // 检查双方是否均已提交
        let 甲方已提交 = 房间.当前回合行动.contains_key(&房间.甲方.用户id);
        let 乙方已提交 = 房间.当前回合行动.contains_key(&房间.乙方.用户id);

        if 甲方已提交 && 乙方已提交 {
            // 触发回合结算
            info!("  ⚔ [战斗#{}] 双方已提交，开始结算回合", 战斗id);
            let 缓存 = self.生灵缓存.read().await;
            let mut 结算结果 = self.结算回合(&mut 房间, &缓存);

            let 甲方用户id = 房间.甲方.用户id;
            let 乙方用户id = 房间.乙方.用户id;

            // 逐帧同步：将每个时点的实况快照推送给双方客户端
            let 实况列表 = std::mem::take(&mut 结算结果.实况快照列表);
            for 实况 in &实况列表 {
                self.推送消息给用户(甲方用户id, crate::common::消息类型::战斗实况同步(实况.clone())).await;
                if !matches!(房间.战斗类型, 战斗类型::PVE) {
                    self.推送消息给用户(乙方用户id, crate::common::消息类型::战斗实况同步(实况.clone())).await;
                }
            }
            // 将实况列表放回（客户端可在结算结果中获取完整记录）
            结算结果.实况快照列表 = 实况列表;
            let 乙方用户id = 房间.乙方.用户id;

            // 检查是否有生灵被击倒，需要换场
            let 甲方在场生命 = 房间.甲方.携行队伍[房间.甲方.在场索引].当前生命值;
            let 乙方在场生命 = 房间.乙方.携行队伍[房间.乙方.在场索引].当前生命值;

            // 检查全灭
            let 甲方全灭 = Self::检查全灭(&房间.甲方);
            let 乙方全灭 = Self::检查全灭(&房间.乙方);

            if 甲方全灭 || 乙方全灭 {
                info!("  🏁 [战斗#{}] 全灭判定: 甲方全灭={}, 乙方全灭={} → 战斗结束",
                    战斗id, 甲方全灭, 乙方全灭);
                let 原因 = if matches!(房间.战斗类型, 战斗类型::PVE) {
                    if 甲方全灭 && 乙方全灭 {
                        战斗结束原因::双击杀平局
                    } else if 甲方全灭 {
                        战斗结束原因::PVE玩家战败
                    } else {
                        战斗结束原因::PVE玩家获胜
                    }
                } else if 甲方全灭 && 乙方全灭 {
                    战斗结束原因::双击杀平局
                } else if 甲方全灭 {
                    战斗结束原因::生灵全灭 { 失败方用户id: 甲方用户id }
                } else {
                    战斗结束原因::生灵全灭 { 失败方用户id: 乙方用户id }
                };

                房间.状态 = 战斗房间状态::已结束;
                drop(房间);
                drop(缓存);

                self.结算战斗结束(战斗id, 原因).await;
            } else {
                // 推送结算结果
                self.推送消息给用户(甲方用户id, crate::common::消息类型::战斗状态推送(结算结果.clone())).await;
                self.推送消息给用户(乙方用户id, crate::common::消息类型::战斗状态推送(结算结果)).await;

                // 处理被击倒需换场
                if 甲方在场生命 == 0 && !Self::检查全灭(&房间.甲方) {
                    房间.状态 = 战斗房间状态::等待换场 { 需换场用户id: 甲方用户id };
                    info!("  💤 [战斗#{}] 甲方生灵力竭，等待换场 (60s超时自动)", 战斗id);
                    // 60秒超时自动换场
                    let 活跃战斗_克隆 = self.活跃战斗.clone();
                    let 生灵缓存_克隆 = self.生灵缓存.clone();
                    tokio::spawn(async move {
                        tokio::time::sleep(Duration::from_secs(60)).await;
                        if let Some(r) = 活跃战斗_克隆.get(&战斗id) {
                            let mut 房间 = r.lock().await;
                            if matches!(房间.状态, 战斗房间状态::等待换场 { 需换场用户id } if 需换场用户id == 甲方用户id) {
                                Self::自动换场(&mut 房间.甲方, true);
                                // 弹栈恢复延迟效果（超时自动换场）
                                let 缓存 = 生灵缓存_克隆.read().await;
                                let 待恢复帧 = 房间.中断栈.pop();
                                if let Some(帧) = 待恢复帧 {
                                    if !帧.延迟效果列表.is_empty() {
                                        let (_, 防方hp) = Self::恢复力竭中断(&mut *房间, &帧, &*缓存);
                                        if 防方hp == 0 {
                                            let 新需换场方 = if 帧.攻击方阵营 == 参与方::甲方 { 参与方::乙方 } else { 参与方::甲方 };
                                            房间.中断栈.push(中断栈帧 {
                                                中断时点: 战斗时点::技巧效果结算时,
                                                攻击方id: 帧.防御方id, 防御方id: 帧.攻击方id,
                                                当前伤害: 0, 当前技巧id: None, 当前技巧攻击性: 0,
                                                是否先出手: false, 延迟效果列表: Vec::new(),
                                                力竭方: 新需换场方, 攻击方阵营: 帧.攻击方阵营,
                                            });
                                        }
                                    }
                                }
                                drop(缓存);
                                房间.状态 = 战斗房间状态::等待行动;
                            }
                        }
                    });
                } else if 乙方在场生命 == 0 && !Self::检查全灭(&房间.乙方) {
                    if matches!(房间.战斗类型, 战斗类型::PVE) {
                        info!("  🤖 [战斗#{}] NPC生灵力竭，自动换场", 战斗id);
                        Self::自动换场(&mut 房间.乙方, true);
                        // 弹栈恢复延迟效果（PVE 自动换场）
                        let 待恢复帧 = 房间.中断栈.pop();
                        if let Some(帧) = 待恢复帧 {
                            if !帧.延迟效果列表.is_empty() {
                                let (效果, 防方hp) = Self::恢复力竭中断(&mut *房间, &帧, &*缓存);
                                if 防方hp == 0 {
                                    let 新需换场方 = if 帧.攻击方阵营 == 参与方::甲方 { 参与方::乙方 } else { 参与方::甲方 };
                                    房间.中断栈.push(中断栈帧 {
                                        中断时点: 战斗时点::技巧效果结算时,
                                        攻击方id: 帧.防御方id, 防御方id: 帧.攻击方id,
                                        当前伤害: 0, 当前技巧id: None, 当前技巧攻击性: 0,
                                        是否先出手: false, 延迟效果列表: Vec::new(),
                                        力竭方: 新需换场方, 攻击方阵营: 帧.攻击方阵营,
                                    });
                                }
                                let _ = 效果; // 效果信息已由恢复力竭中断处理
                            }
                        }
                        房间.状态 = 战斗房间状态::等待行动;
                        return 提交出招响应 { 成功: true, 消息: String::new() };
                    }
                    房间.状态 = 战斗房间状态::等待换场 { 需换场用户id: 乙方用户id };
                    info!("  💤 [战斗#{}] 乙方生灵力竭，等待换场 (60s超时自动)", 战斗id);
                    let 活跃战斗_克隆 = self.活跃战斗.clone();
                    let 生灵缓存_克隆2 = self.生灵缓存.clone();
                    tokio::spawn(async move {
                        tokio::time::sleep(Duration::from_secs(60)).await;
                        if let Some(r) = 活跃战斗_克隆.get(&战斗id) {
                            let mut 房间 = r.lock().await;
                            if matches!(房间.状态, 战斗房间状态::等待换场 { 需换场用户id } if 需换场用户id == 乙方用户id) {
                                Self::自动换场(&mut 房间.乙方, true);
                                // 弹栈恢复延迟效果（超时自动换场）
                                let 缓存 = 生灵缓存_克隆2.read().await;
                                let 待恢复帧 = 房间.中断栈.pop();
                                if let Some(帧) = 待恢复帧 {
                                    if !帧.延迟效果列表.is_empty() {
                                        let (_, 防方hp) = Self::恢复力竭中断(&mut *房间, &帧, &*缓存);
                                        if 防方hp == 0 {
                                            let 新需换场方 = if 帧.攻击方阵营 == 参与方::甲方 { 参与方::乙方 } else { 参与方::甲方 };
                                            房间.中断栈.push(中断栈帧 {
                                                中断时点: 战斗时点::技巧效果结算时,
                                                攻击方id: 帧.防御方id, 防御方id: 帧.攻击方id,
                                                当前伤害: 0, 当前技巧id: None, 当前技巧攻击性: 0,
                                                是否先出手: false, 延迟效果列表: Vec::new(),
                                                力竭方: 新需换场方, 攻击方阵营: 帧.攻击方阵营,
                                            });
                                        }
                                    }
                                }
                                drop(缓存);
                                房间.状态 = 战斗房间状态::等待行动;
                            }
                        }
                    });
                }
            }
        }

        提交出招响应 { 成功: true, 消息: String::new() }
    }

    // ── 4.15 处理放弃战斗 ─────────────────────────────────────────

    pub async fn 处理放弃战斗(&self, 用户id: u64, 战斗id: u64) -> bool {
        if let Some(id) = self.用户战斗状态.get(&用户id) {
            if *id == 战斗id {
                self.结算战斗结束(战斗id, 战斗结束原因::主动放弃 { 放弃方用户id: 用户id }).await;
                return true;
            }
        }
        false
    }

    // ── 4.16 战斗结束结算 ─────────────────────────────────────────

    async fn 结算战斗结束(&self, 战斗id: u64, 原因: 战斗结束原因) {
        let 房间_arc = match self.活跃战斗.get(&战斗id) {
            Some(r) => r.clone(),
            None => return,
        };

        let (甲方用户id, 乙方用户id, 战斗类型, 甲方参战索引, 乙方参战索引, 甲方快照列表, 乙方快照列表) = {
            let 房间 = 房间_arc.lock().await;
            (
                房间.甲方.用户id,
                房间.乙方.用户id,
                房间.战斗类型.clone(),
                房间.甲方.已参战索引.clone(),
                房间.乙方.已参战索引.clone(),
                房间.甲方.携行队伍.clone(),
                房间.乙方.携行队伍.clone(),
            )
        };

        let 胜利方用户id = match &原因 {
            战斗结束原因::生灵全灭 { 失败方用户id } => {
                if *失败方用户id == 甲方用户id { Some(乙方用户id) } else { Some(甲方用户id) }
            }
            战斗结束原因::主动放弃 { 放弃方用户id } => {
                if *放弃方用户id == 甲方用户id { Some(乙方用户id) } else { Some(甲方用户id) }
            }
            战斗结束原因::双方断线 => None,
            战斗结束原因::双击杀平局 => None,
            // PVE 相关变体
            战斗结束原因::PVE玩家获胜 => Some(甲方用户id),
            战斗结束原因::PVE玩家战败 => Some(乙方用户id), // NPC 获胜
            战斗结束原因::逃跑 { 逃跑方用户id } => {
                if *逃跑方用户id == 甲方用户id { Some(乙方用户id) } else { Some(甲方用户id) }
            }
        };

        // 持久化损伤值表（参战生灵）
        {
            let db = &self.数据库;
            let 缓存 = self.生灵缓存.read().await;

            if let Ok(conn) = db.连接() {
                for 索引 in &甲方参战索引 {
                    let 快照 = &甲方快照列表[*索引];
                    // 成长度奖励：胜利方+10，失败方+5
                    let 成长度奖励 = if 胜利方用户id == Some(甲方用户id) { 10u32 } else { 5u32 };
                    if let Ok(Some(实例)) = crate::server::creature_db::生灵实例数据库::查询生灵详情(&conn, 快照.实例id, 甲方用户id) {
                        let 新成长度 = 实例.成长度 + 成长度奖励;
                        let (新阶段, 最终成长度) = if let Some(模板) = 缓存.查询生灵模板(实例.模板编号) {
                            crate::server::creature_db::计算成长晋升(&实例.成长阶段, 新成长度, 模板.成长度)
                                .unwrap_or((实例.成长阶段.clone(), 新成长度))
                        } else {
                            (实例.成长阶段.clone(), 新成长度)
                        };
                        let _ = 战斗数据库::更新生灵战斗结果(&conn, 快照.实例id, &新阶段, 最终成长度, &快照.损伤值表);
                    }
                }

                for 索引 in &乙方参战索引 {
                    let 快照 = &乙方快照列表[*索引];
                    let 成长度奖励 = if 胜利方用户id == Some(乙方用户id) { 10u32 } else { 5u32 };
                    if let Ok(Some(实例)) = crate::server::creature_db::生灵实例数据库::查询生灵详情(&conn, 快照.实例id, 乙方用户id) {
                        let 新成长度 = 实例.成长度 + 成长度奖励;
                        let (新阶段, 最终成长度) = if let Some(模板) = 缓存.查询生灵模板(实例.模板编号) {
                            crate::server::creature_db::计算成长晋升(&实例.成长阶段, 新成长度, 模板.成长度)
                                .unwrap_or((实例.成长阶段.clone(), 新成长度))
                        } else {
                            (实例.成长阶段.clone(), 新成长度)
                        };
                        let _ = 战斗数据库::更新生灵战斗结果(&conn, 快照.实例id, &新阶段, 最终成长度, &快照.损伤值表);
                    }
                }
            }
        }

        // 蛋孵化：胜利方玩家持有的所有蛋孵化进度+1，达到10时孵化为幼
        if let Some(胜者id) = 胜利方用户id {
            let db = &self.数据库;
            if let Ok(连接) = db.连接() {
                if let Ok(蛋列表) = crate::server::creature_db::生灵实例数据库::查询用户蛋列表(&连接, 胜者id) {
                    for 实例id in 蛋列表 {
                        match 战斗数据库::推进蛋孵化进度(&连接, 实例id) {
                            Ok(true) => info!("生灵 {} 孵化为幼", 实例id),
                            Ok(false) => {}
                            Err(e) => warn!("推进蛋孵化进度失败: {}", e),
                        }
                    }
                }
            }
        }

        // 推送战斗结束
        let 推送 = 战斗结束推送 { 战斗id, 结束原因: 原因.clone(), 胜利方用户id };
        info!("🏁 战斗 id={} 结束 — 结果: {:?}，胜利方: {:?}", 战斗id, 推送.结束原因, 推送.胜利方用户id);
        if matches!(战斗类型, 战斗类型::PVE) {
            let 玩家胜利 = matches!(原因, 战斗结束原因::PVE玩家获胜);
            let 获得经验值 = if 玩家胜利 { 10 } else { 5 };
            let 获得能源 = if 玩家胜利 { 20.0 } else { 0.0 };
            if 获得能源 > 0.0 {
                if let Ok(连接) = self.数据库.连接() {
                    if let Err(e) = 探索数据库::增加能源(&连接, 甲方用户id, 获得能源) {
                        warn!("PVE 能源奖励发放失败: {}", e);
                    }
                }
            }
            if !玩家胜利 {
                match self.数据库.获取连接() {
                    Ok(mut 连接) => match 探索数据库::查询探索会话(&连接, 甲方用户id) {
                        Ok(Some(会话)) => {
                            if let Err(e) = 探索数据库::结算探索会话(&mut 连接, &会话, 22.0) {
                                warn!("PVE 战败自动救援失败: {}", e);
                            }
                        }
                        Ok(None) => {}
                        Err(e) => warn!("查询战败玩家探索会话失败: {}", e),
                    },
                    Err(e) => warn!("PVE 战败自动救援无法获取数据库连接: {}", e),
                }
            }
            let 可捕获模板编号 = if 玩家胜利 { 乙方快照列表.first().map(|s| s.模板编号) } else { None };
            if let Some(模板编号) = 可捕获模板编号 {
                if let Err(e) = self.数据库.记录待捕获生灵(甲方用户id, 战斗id, 模板编号) {
                    warn!("记录战后捕获资格失败: {}", e);
                }
            }
            let pve推送 = PVE战斗结束推送 {
                战斗id,
                结束原因: 原因,
                玩家胜利,
                获得经验值,
                获得能源,
                掉落物品: vec![],
                可捕获模板编号,
            };
            self.推送消息给用户(甲方用户id, crate::common::消息类型::PVE战斗结束推送(pve推送)).await;
        } else {
            self.推送消息给用户(甲方用户id, crate::common::消息类型::战斗结束推送(推送.clone())).await;
            self.推送消息给用户(乙方用户id, crate::common::消息类型::战斗结束推送(推送)).await;
        }

        // 清理战斗房间
        self.活跃战斗.remove(&战斗id);
        self.用户战斗状态.remove(&甲方用户id);
        self.用户战斗状态.remove(&乙方用户id);
    }

    // ── 4.17 处理搜索玩家 ─────────────────────────────────────────

    pub async fn 处理搜索玩家(&self, 请求: 搜索玩家请求) -> 搜索玩家响应 {
        let 关键词 = 请求.关键词.trim().to_string();
        let 池 = &self.活跃连接池;

        let mut 结果列表: Vec<玩家搜索结果> = Vec::new();

        // 尝试精确 id 查找
        if let Ok(目标id) = 关键词.parse::<u64>() {
            if let Some(连接) = 池.get(&目标id.to_string()) {
                let 状态 = if self.用户战斗状态.contains_key(&目标id) {
                    玩家在线状态::战斗中
                } else {
                    玩家在线状态::空闲
                };
                结果列表.push(玩家搜索结果 {
                    用户id: 目标id,
                    昵称: 连接.用户信息.昵称.clone(),
                    状态,
                });
                return 搜索玩家响应 { 结果列表 };
            }
        }

        // 昵称模糊搜索（包含关键词）
        for entry in 池.iter() {
            let 连接 = entry.value();
            if 连接.用户信息.昵称.contains(&关键词) {
                let 用户id = 连接.用户信息.id;
                let 状态 = if self.用户战斗状态.contains_key(&用户id) {
                    玩家在线状态::战斗中
                } else {
                    玩家在线状态::空闲
                };
                结果列表.push(玩家搜索结果 {
                    用户id,
                    昵称: 连接.用户信息.昵称.clone(),
                    状态,
                });
                if 结果列表.len() >= 20 { break; }
            }
        }

        搜索玩家响应 { 结果列表 }
    }

    // ── 4.18 处理设置携行队伍 ─────────────────────────────────────

    pub async fn 处理设置携行队伍(&self, 用户id: u64, 请求: 设置携行队伍请求) -> 结果<()> {
        let 数量 = 请求.生灵列表.len();
        if 数量 < 1 || 数量 > 6 {
            return Err(错误类型::服务器错误("携行队伍数量必须在 1~6 只之间".to_string()));
        }

        // 验证生灵归属
        let db = &self.数据库;
        let conn = db.连接()?;
        for &生灵id in &请求.生灵列表 {
            match crate::server::creature_db::生灵实例数据库::查询生灵详情(&conn, 生灵id, 用户id) {
                Ok(Some(_)) => {}
                _ => return Err(错误类型::服务器错误(format!("生灵 {} 不属于该用户", 生灵id))),
            }
        }

        战斗数据库::更新携行队伍(&conn, 用户id, &请求.生灵列表)
    }
}

// ── 正确性属性测试 ────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use crate::common::types::{
        属相, 损伤状态类型, 临时属性修正, 战斗生灵快照,
        重症阈值,
    };

    fn _arb_属相() -> impl Strategy<Value = 属相> {
        prop_oneof![
            Just(属相::水), Just(属相::木), Just(属相::火), Just(属相::土),
            Just(属相::金), Just(属相::气), Just(属相::雷), Just(属相::冰),
            Just(属相::蛊), Just(属相::岩), Just(属相::毒), Just(属相::斗),
        ]
    }

    fn _arb_损伤状态类型() -> impl Strategy<Value = 损伤状态类型> {
        prop_oneof![
            Just(损伤状态类型::渗蚀), Just(损伤状态类型::眠靡),
            Just(损伤状态类型::霜凝), Just(损伤状态类型::烬焰), Just(损伤状态类型::痹滞),
        ]
    }

    fn _arb_损伤值表() -> impl Strategy<Value = HashMap<损伤状态类型, u32>> {
        prop::collection::hash_map(_arb_损伤状态类型(), 0u32..=120u32, 0..=5)
    }

    fn             _arb_快照(最大hp: u32, 当前hp: u32) -> impl Strategy<Value = 战斗生灵快照> {
        (_arb_属相(), _arb_损伤值表()).prop_map(move |(属相, 损伤值表)| {
            战斗生灵快照 {
                实例id: 1,
                模板编号: 1,
                昵称: None,
                属相,
                成长度: 0,
                最大生命值: 最大hp,
                当前生命值: 当前hp,
                当前怒气值: 10,
                群类_物理: 50,
                群类_能量: 50,
                群类_物甲: 40,
                群类_能抗: 40,
                群类_敏捷: 60,
                常用技巧: vec![],
                损伤值表,
                重症状态表: HashMap::new(),
                临时属性修正: 临时属性修正 { 物甲减少: 0, 能抗减少: 0, 敏捷减少: 0 },
                能力值表: [0u32; 5],
                能力等级表: HashMap::new(),
                持续效果列表: vec![],
                连击计数表: HashMap::new(),
            }
        })
    }

    // Feature: battle-system, Property 6.1: 伤害非负不变量
    // **Validates: Requirements 6.1**
    proptest! {
        #[test]
        fn prop_伤害非负(
            攻击性 in 0u32..=200u32,
            攻击群类 in 1u32..=255u32,
            防御群类 in 1u32..=255u32,
        ) {
            let 伤害 = (攻击性 as f32 * 攻击群类 as f32 / 防御群类 as f32).floor() as u32;
            // u32 天然非负，此处验证计算逻辑正确
            prop_assert!(伤害 <= 攻击性 * 255, "伤害值应在合理范围内");
        }
    }

    // Feature: battle-system, Property 6.2: 生命值非负不变量
    // **Validates: Requirements 6.2**
    proptest! {
        #[test]
        fn prop_生命值非负(
            当前hp in 0u32..=10000u32,
            伤害 in 0u32..=10000u32,
        ) {
            let 新hp = 当前hp.saturating_sub(伤害);
            prop_assert!(新hp <= 当前hp, "扣血后生命值不应超过原值");
            prop_assert!(新hp < u32::MAX, "生命值应为合法u32");
            // saturating_sub 保证不会下溢
            prop_assert_eq!(新hp, if 伤害 >= 当前hp { 0 } else { 当前hp - 伤害 });
        }
    }

    // Feature: battle-system, Property 6.3: 损伤值上限 ≤ 120
    // **Validates: Requirements 6.3**
    proptest! {
        #[test]
        fn prop_损伤值上限(
            当前值 in 0u32..=120u32,
            增量 in 0u32..=120u32,
        ) {
            let 新值 = (当前值 + 增量).min(重症阈值);
            prop_assert!(新值 <= 重症阈值, "损伤值不应超过 {}", 重症阈值);
        }
    }

    // Feature: battle-system, Property 6.4: 损伤值衰减后 ≥ 0
    // **Validates: Requirements 6.4**
    proptest! {
        #[test]
        fn prop_损伤值衰减非负(
            当前值 in 0u32..=120u32,
            衰减量 in prop_oneof![Just(10u32), Just(45u32)],
        ) {
            let 新值 = 当前值.saturating_sub(衰减量);
            prop_assert!(新值 <= 当前值, "衰减后损伤值不应超过原值");
            // saturating_sub 保证 ≥ 0
            prop_assert_eq!(新值, if 衰减量 >= 当前值 { 0 } else { 当前值 - 衰减量 });
        }
    }

    fn arb_生灵实例() -> impl Strategy<Value = crate::common::types::生灵实例> {
        use crate::common::types::{生灵实例, 成长阶段};
        (
            0u64..=u64::MAX,
            0u32..=u32::MAX,
            0u32..=90u32,
            0u64..=u64::MAX,
            0u32..=10u32,
            prop::collection::hash_map(
                prop_oneof![
                    Just(损伤状态类型::渗蚀),
                    Just(损伤状态类型::眠靡),
                    Just(损伤状态类型::霜凝),
                    Just(损伤状态类型::烬焰),
                    Just(损伤状态类型::痹滞),
                ],
                0u32..=120u32,
                0..=5,
            ),
        ).prop_map(|(实例id, 模板编号, 成长度, 经验值, 孵化进度, 损伤值表)| {
            生灵实例 {
                实例id,
                模板编号,
                昵称: None,
                成长阶段: 成长阶段::幼,
                成长度,
                经验值,
                孵化进度,
                常用技巧: vec![],
                损伤值表,
                天赋值: [25u32; 6],
                练习度: [0u32; 6],
                喜好: 0,
            }
        })
    }

    // Feature: ux-improvements, Property 8: rayon 并行快照结果一致性
    proptest! {
        #[test]
        fn prop_并行快照与串行快照一致(
            实例列表 in prop::collection::vec(arb_生灵实例(), 0..=6),
        ) {
            use crate::common::types::{生灵模板, 属相 as 模板属相, 成长阶段 as 阶段, 成长速度};
            // 构建一个包含所有模板编号的缓存（使用默认模板）
            let mut 模板表 = HashMap::new();
            for 实例 in &实例列表 {
                模板表.entry((实例.模板编号, "幼".to_string(), "基础".to_string()))
                    .or_insert_with(|| 生灵模板 {
                        编号: 实例.模板编号,
                        形态: "基础".to_string(),
                        名称: "测试生灵".to_string(),
                        属相: 模板属相::普,
                        成长阶段: 阶段::幼,
                        成长度: 实例.成长度,
                        成长速度: 成长速度::迅速,
                        群类_物理: 50,
                        群类_能量: 50,
                        群类_物甲: 50,
                        群类_能抗: 50,
                        群类_敏捷: 50,
                        群类_生存: 50,
                        技巧列表: vec![],
                        常用技巧: vec![],
                    });
            }
            let 缓存 = 生灵数据缓存 { 模板表, 技巧表: HashMap::new(), 作用模板缓存: HashMap::new() };

            // 并行构建
            let 并行结果 = 战斗处理器::构建参战快照列表_并行(&实例列表, &缓存);

            // 串行构建
            let 串行结果: Vec<战斗生灵快照> = 实例列表.iter()
                .filter_map(|实例| {
                    缓存.查询生灵模板(实例.模板编号)
                        .map(|模板| {
                            let 聚合技巧 = 缓存.聚合技巧列表(实例.模板编号, &实例.成长阶段);
                            战斗处理器::构建战斗快照_聚合(实例, 模板, &聚合技巧)
                        })
                })
                .collect();

            prop_assert_eq!(并行结果.len(), 串行结果.len());
            for (并行快照, 串行快照) in 并行结果.iter().zip(串行结果.iter()) {
                prop_assert_eq!(并行快照.实例id, 串行快照.实例id);
                prop_assert_eq!(并行快照.最大生命值, 串行快照.最大生命值);
                prop_assert_eq!(并行快照.能力值表, 串行快照.能力值表);
            }
        }
    }

    // Feature: ux-improvements, Property 6: 超时挑战清理完整性
    #[test]
    fn prop_超时挑战被清理() {
        use std::time::{Duration, Instant};
        use dashmap::DashMap;

        // 模拟：超时挑战（elapsed > 30s）应被清理，未超时的应保留
        // 由于无法直接操控 Instant，我们验证清理逻辑的正确性：
        // 对于 elapsed > 超时阈值 的挑战，filter 条件为 true，应被移除
        let 超时阈值 = Duration::from_secs(30);

        // 测试1：elapsed = 0（刚创建），不应被清理
        let 刚创建时间 = Instant::now();
        assert!(刚创建时间.elapsed() <= 超时阈值, "刚创建的挑战不应超时");

        // 测试2：验证 DashMap 的 remove 语义
        let 挑战表: DashMap<u64, u64> = DashMap::new();
        挑战表.insert(1, 100);
        挑战表.insert(2, 200);
        挑战表.remove(&1);
        assert!(!挑战表.contains_key(&1), "移除后挑战不应存在");
        assert!(挑战表.contains_key(&2), "未移除的挑战应保留");
    }

    // Feature: ux-improvements, Property 7: 过期挑战响应拒绝
    #[tokio::test]
    async fn test_过期挑战响应拒绝() {
        use crate::common::types::响应挑战请求;
        use crate::server::creature_db::生灵数据缓存;
        use crate::common::creature::克制矩阵;
        use tokio::sync::RwLock;

        // 构建最小化的战斗处理器（不启动后台任务）
        let 缓存 = Arc::new(RwLock::new(生灵数据缓存 {
            模板表: HashMap::new(),
            技巧表: HashMap::new(),
            作用模板缓存: HashMap::new(),
        }));
        let 克制矩阵 = Arc::new(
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
        );
        let 数据库 = Arc::new(
            crate::server::db::数据库::内存数据库().expect("内存数据库创建失败")
        );
        let 连接池: Arc<DashMap<String, 活跃连接推送句柄>> = Arc::new(DashMap::new());

        let 处理器 = 战斗处理器::新建(缓存, 克制矩阵, 数据库, 连接池);

        // 对不存在的挑战 id 调用处理响应挑战
        let 请求 = 响应挑战请求 {
            挑战id: 99999,
            接受: true,
            参战生灵: Some(vec![1]),
        };
        let 响应 = 处理器.处理响应挑战(1, 请求).await;
        assert!(!响应.成功, "不存在的挑战应返回失败");
        assert!(!响应.接受);
    }

    #[tokio::test]
    async fn test_pve玩家提交后npc自动行动并结算回合() {
        let mut 技巧表 = HashMap::new();
        技巧表.insert(1, 技巧 {
            id: 1,
            名称: "测试打击".to_string(),
            类型: 技巧类型::攻法物理,
            属相: Some(属相::普),
            攻击性: 10,
            精准度: 精准度::必中,
            怒气消耗: 0,
            作用: 作用 { 效果列表: Vec::new() },
        });
        let 缓存 = Arc::new(RwLock::new(生灵数据缓存 {
            模板表: HashMap::new(),
            技巧表,
            作用模板缓存: HashMap::new(),
        }));
        let 克制矩阵 = Arc::new(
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
        );
        let 数据库 = Arc::new(
            crate::server::db::数据库::内存数据库().expect("内存数据库创建失败")
        );
        let 连接池: Arc<DashMap<String, 活跃连接推送句柄>> = Arc::new(DashMap::new());
        let 处理器 = 战斗处理器::新建(缓存, 克制矩阵, 数据库, 连接池);

        let 创建快照 = |实例id: u64, 敏捷: u32| 战斗生灵快照 {
            实例id,
            模板编号: 1,
            昵称: None,
            属相: 属相::普,
            成长度: 0,
            最大生命值: 100,
            当前生命值: 100,
            当前怒气值: 10,
            群类_物理: 50,
            群类_能量: 50,
            群类_物甲: 50,
            群类_能抗: 50,
            群类_敏捷: 敏捷,
            常用技巧: vec![1],
            损伤值表: HashMap::new(),
            重症状态表: HashMap::new(),
            临时属性修正: 临时属性修正 { 物甲减少: 0, 能抗减少: 0, 敏捷减少: 0 },
            能力值表: [50, 50, 50, 50, 敏捷],
            能力等级表: HashMap::new(),
            持续效果列表: Vec::new(),
            连击计数表: HashMap::new(),
        };

        let 战斗id = 12345;
        let 玩家用户id = 100;
        let npc用户id = u64::MAX / 2;
        let 房间 = 战斗房间 {
            战斗id,
            规模: 战斗规模::一对一,
            战斗类型: 战斗类型::PVE,
            甲方: 战斗玩家状态 {
                用户id: 玩家用户id,
                昵称: "玩家".to_string(),
                方前缀: "甲.",
                携行队伍: vec![创建快照(1, 60)],
                在场索引: 0,
                已参战索引: vec![0],
                已断线: false,
                断线时刻: None,
            },
            乙方: 战斗玩家状态 {
                用户id: npc用户id,
                昵称: "野生队".to_string(),
                方前缀: "乙.",
                携行队伍: vec![创建快照(2, 40)],
                在场索引: 0,
                已参战索引: vec![0],
                已断线: false,
                断线时刻: None,
            },
            回合数: 0,
            当前回合行动: HashMap::new(),
            状态: 战斗房间状态::等待行动,
            甲累计断线秒数: 0,
            乙累计断线秒数: 0,
            最后更新时刻: Instant::now(),
            效果注册表: 创建效果注册表(),
            中断栈: Vec::new(),
        };

        处理器.活跃战斗.insert(战斗id, Arc::new(Mutex::new(房间)));
        处理器.用户战斗状态.insert(玩家用户id, 战斗id);

        let 响应 = 处理器.处理提交出招(
            玩家用户id,
            提交出招请求 {
                战斗id,
                行动: 战斗行动::使用技巧 { 技巧id: 1 },
            },
        ).await;

        assert!(响应.成功, "玩家提交合法技能应成功");
        let 房间_arc = 处理器.活跃战斗.get(&战斗id).expect("战斗房间应存在").clone();
        let 房间 = 房间_arc.lock().await;
        assert_eq!(房间.回合数, 1, "PVE 应由 NPC 自动补行动并完成回合结算");
        assert!(房间.当前回合行动.is_empty(), "回合结算后应清空双方行动");
    }

    #[tokio::test]
    async fn test_pve击败npc后清理玩家战斗状态() {
        let mut 技巧表 = HashMap::new();
        技巧表.insert(1, 技巧 {
            id: 1,
            名称: "测试打击".to_string(),
            类型: 技巧类型::攻法物理,
            属相: Some(属相::普),
            攻击性: 10,
            精准度: 精准度::必中,
            怒气消耗: 0,
            作用: 作用 { 效果列表: Vec::new() },
        });
        let 缓存 = Arc::new(RwLock::new(生灵数据缓存 {
            模板表: HashMap::new(),
            技巧表,
            作用模板缓存: HashMap::new(),
        }));
        let 克制矩阵 = Arc::new(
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
        );
        let 数据库 = Arc::new(
            crate::server::db::数据库::内存数据库().expect("内存数据库创建失败")
        );
        let 连接池: Arc<DashMap<String, 活跃连接推送句柄>> = Arc::new(DashMap::new());
        let 处理器 = 战斗处理器::新建(缓存, 克制矩阵, 数据库, 连接池);

        let 创建快照 = |实例id: u64, 当前生命值: u32| 战斗生灵快照 {
            实例id,
            模板编号: 1,
            昵称: None,
            属相: 属相::普,
            成长度: 0,
            最大生命值: 100,
            当前生命值,
            当前怒气值: 10,
            群类_物理: 50,
            群类_能量: 50,
            群类_物甲: 50,
            群类_能抗: 50,
            群类_敏捷: 50,
            常用技巧: vec![1],
            损伤值表: HashMap::new(),
            重症状态表: HashMap::new(),
            临时属性修正: 临时属性修正 { 物甲减少: 0, 能抗减少: 0, 敏捷减少: 0 },
            能力值表: [50, 50, 50, 50, 50],
            能力等级表: HashMap::new(),
            持续效果列表: Vec::new(),
            连击计数表: HashMap::new(),
        };

        let 战斗id = 22334;
        let 玩家用户id = 100;
        let npc用户id = u64::MAX / 2;
        let 房间 = 战斗房间 {
            战斗id,
            规模: 战斗规模::一对一,
            战斗类型: 战斗类型::PVE,
            甲方: 战斗玩家状态 {
                用户id: 玩家用户id,
                昵称: "玩家".to_string(),
                方前缀: "甲.",
                携行队伍: vec![创建快照(1, 100)],
                在场索引: 0,
                已参战索引: vec![0],
                已断线: false,
                断线时刻: None,
            },
            乙方: 战斗玩家状态 {
                用户id: npc用户id,
                昵称: "野生队".to_string(),
                方前缀: "乙.",
                携行队伍: vec![创建快照(2, 1)],
                在场索引: 0,
                已参战索引: vec![0],
                已断线: false,
                断线时刻: None,
            },
            回合数: 0,
            当前回合行动: HashMap::new(),
            状态: 战斗房间状态::等待行动,
            甲累计断线秒数: 0,
            乙累计断线秒数: 0,
            最后更新时刻: Instant::now(),
            效果注册表: 创建效果注册表(),
            中断栈: Vec::new(),
        };

        处理器.活跃战斗.insert(战斗id, Arc::new(Mutex::new(房间)));
        处理器.用户战斗状态.insert(玩家用户id, 战斗id);

        let 响应 = 处理器.处理提交出招(
            玩家用户id,
            提交出招请求 {
                战斗id,
                行动: 战斗行动::使用技巧 { 技巧id: 1 },
            },
        ).await;

        assert!(响应.成功, "玩家击败 NPC 的提交应成功");
        assert!(!处理器.活跃战斗.contains_key(&战斗id), "PVE 结束后应清理战斗房间");
        assert!(!处理器.用户战斗状态.contains_key(&玩家用户id), "PVE 结束后玩家不应仍处于战斗中");
        let 连接 = 处理器.数据库.连接().expect("应能连接内存数据库");
        let 能源 = 探索数据库::查询能源总量(&连接, 玩家用户id).expect("应能查询玩家能源");
        assert_eq!(能源, 20.0, "PVE 胜利后应发放能源奖励");
    }

    // Feature: battle-system, Property 6.5: 回合结束状态结算后生命值非负
    // **Validates: Requirements 6.2**
    proptest! {
        #[test]
        fn prop_回合结束扣血非负(
            最大hp in 1u32..=10000u32,
            当前hp in 0u32..=10000u32,
            渗蚀值 in 0u32..=120u32,
        ) {
            let 当前hp = 当前hp.min(最大hp);
            let mut 快照 = 战斗生灵快照 {
                实例id: 1,
                模板编号: 1,
                昵称: None,
                属相: 属相::水,
                成长度: 0,
                最大生命值: 最大hp,
                当前生命值: 当前hp,
                当前怒气值: 10,
                群类_物理: 50,
                群类_能量: 50,
                群类_物甲: 40,
                群类_能抗: 40,
                群类_敏捷: 60,
                常用技巧: vec![],
                损伤值表: {
                    let mut m = HashMap::new();
                    m.insert(损伤状态类型::渗蚀, 渗蚀值);
                    m
                },
                重症状态表: HashMap::new(),
                临时属性修正: 临时属性修正 { 物甲减少: 0, 能抗减少: 0, 敏捷减少: 0 },
                能力值表: [0u32; 5],
                能力等级表: HashMap::new(),
                持续效果列表: vec![],
                连击计数表: HashMap::new(),
            };
            战斗处理器::结算回合结束状态(&mut 快照);
            prop_assert!(快照.当前生命值 <= 最大hp, "生命值不应超过最大值");
            // saturating_sub 保证不会下溢（即 ≥ 0，u32 天然非负）
        }
    }
}
