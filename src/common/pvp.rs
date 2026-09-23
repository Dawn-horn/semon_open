//! PvP v1 权威状态和规则；客户端不推算战斗结果。
use serde::{Deserialize, Serialize};
use super::types::{战斗生灵快照, 技巧};

pub const 初始怒气: u32 = 20;
pub const 怒气上限: u32 = 100;
pub const 回合回怒: u32 = 15;
pub const 攻法回怒: u32 = 5;
pub const 调息回怒: u32 = 20;
pub const 选招秒数: u64 = 60;
pub const 断线宽限秒数: u64 = 120;
pub const 邀请秒数: u64 = 30;
pub const 结果保留秒数: u64 = 600;
pub const 回合上限: u32 = 100;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pvp行动 { 技巧(u32), 调息 }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pvp行动请求 {
    pub 战斗id: u64,
    pub 回合: u32,
    pub 请求id: u64,
    pub 行动: Pvp行动,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pvp行动响应 {
    pub 战斗id: u64,
    pub 回合: u32,
    pub 请求id: u64,
    pub 成功: bool,
    pub 消息: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pvp阶段 { 选招, 等待重连, 已结束 }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pvp技能选项 {
    pub 技巧: 技巧,
    pub 不可用原因: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pvp结果 {
    pub 胜者: Option<u64>,
    pub 原因: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pvp快照 {
    pub 战斗id: u64,
    pub 战斗类型: super::types::战斗类型,
    pub 版本: u64,
    pub 回合: u32,
    pub 己方位置: usize,
    pub 用户: [u64; 2],
    pub 昵称: [String; 2],
    pub 生灵: [战斗生灵快照; 2],
    pub 阶段: Pvp阶段,
    pub 已提交: [bool; 2],
    pub 已断线: [bool; 2],
    pub 断线剩余秒数: [u64; 2],
    pub 选招剩余毫秒: u64,
    /// 服务端 Unix 毫秒；暂停时为 None。
    pub 截止时间: Option<i64>,
    pub 技能: Vec<Pvp技能选项>,
    pub 日志: Vec<String>,
    pub 结果: Option<Pvp结果>,
}

pub fn 技巧消耗(技巧: &技巧) -> u32 {
    if 技巧.类型 == super::types::技巧类型::必杀 { 100 } else { 技巧.怒气消耗 }
}

pub fn 受击回怒(实际损失: u32, 最大生命: u32) -> u32 {
    ((u64::from(实际损失) * 20).div_ceil(u64::from(最大生命.max(1))) as u32).min(10)
}
