use crate::client::gui::登录状态;
use crate::client::network_task::{GUI指令, 网络事件};
use crate::common::types::用户信息;
use bevy::prelude::*;
use tokio::sync::mpsc;

/// mpsc 通道句柄（从 `客户端应用::新建()` 逻辑移植）
#[derive(Resource)]
pub struct 网络通道 {
    pub gui指令发送端: mpsc::UnboundedSender<GUI指令>,
    pub 网络事件接收端: mpsc::UnboundedReceiver<网络事件>,
}

/// 全局会话状态
#[derive(Resource)]
pub struct 会话数据 {
    pub 会话令牌: Option<String>,
    pub 登录状态: 登录状态,
    pub 熔断冷却剩余: Option<u64>,
    /// 用户信息（由 `网络事件::用户信息已更新` 填充；登录成功事件本身不含用户信息）
    pub 用户信息: Option<用户信息>,
    /// 携行队伍（生灵实例 ID，来自 `网络事件::登录成功`；PVE 挑战时作为参战生灵来源）
    pub 携行队伍: Vec<u64>,
}

/// PVE 挑战状态 — 主页 PVE 状态栏 + 桥接响应回写（MVP：文本/Toast 呈现，Phase 4 战斗页扩展）
#[derive(Resource, Default)]
pub struct PVE状态 {
    /// 主页 PVE 状态栏文本（如"挑战已发起/已连接/失败原因"）
    pub 状态文本: String,
    /// 已创建的战斗 id（发起成功后由桥接回填；Phase 4 战斗页使用）
    pub 战斗id: Option<u64>,
    /// 是否已发起且等待服务端响应（防重复点击）
    pub 请求中: bool,
}

/// 服务器连接配置
#[derive(Resource)]
pub struct 服务器配置 {
    pub 地址: String,
}

/// 登录表单输入（Phase 1 预留字段，Phase 2+ egui overlay 读写）
#[derive(Resource)]
pub struct 登录输入数据 {
    pub 邮箱: String,
    pub 密码: String,
    pub 记住登录: bool,
}

/// 登录页 UI 状态（错误消息等）
#[derive(Resource)]
pub struct 登录页面数据 {
    pub 登录状态: 登录状态,
    pub 错误消息: Option<String>,
}

/// 设置页数据（Phase 2 只读展示；Phase 5 egui overlay 负责编辑保存）
#[derive(Resource)]
pub struct 设置数据 {
    pub 自动连接: bool,
}

/// Phase 1 占位动画状态（Phase 4 战斗页激活）
#[derive(Resource)]
pub struct 动画状态 {
    pub 总帧数: u32,
    pub 当前帧索引: u32,
    pub 帧累计时间: f32,
}

/// 全局字体句柄 — 强制所有 Bevy UI Text 使用 HarmonyOS_SansSC_Semibold.ttf
#[derive(Resource)]
pub struct 字体句柄 {
    pub 默认: Handle<Font>,
}
