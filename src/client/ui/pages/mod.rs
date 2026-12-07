pub mod login;
pub mod home;
pub mod profile;
pub mod settings;
pub mod creatures;
pub mod creature_detail;
pub mod team;
pub mod pve_challenge;
pub mod battle;
// Phase 5 overlay
pub mod overlay_common;
pub mod register;
pub mod nickname;
pub mod player_search;
pub mod initial_creature;
pub mod challenge_invite;

// 密码框内嵌眼睛按钮（bevy_ui Node）共享系统 — 登录/注册页均接线
pub use overlay_common::{眼睛图标同步系统, 眼睛按钮交互系统};

// Re-export 页面 System 函数，供 mod.rs 集中注册
pub use login::{
    on_enter_登录页, on_exit_登录页, 登录页_状态同步系统, 登录页_错误消息同步系统,
    登录页_交互系统, 登录页_按钮禁用同步系统, 登录页_卡片尺寸同步系统, 登录页_egui_输入框,
};
pub use home::{
    on_enter_主页, on_exit_主页, 主页_交互系统, 主页_pve状态同步系统, 主页_用户信息同步系统,
    主页_重连按钮同步系统,
};
pub use profile::{on_enter_个人中心, on_exit_个人中心, 个人中心_交互系统};
pub use settings::{on_enter_设置页, on_exit_设置页, 设置页_交互系统};
pub use creatures::{on_enter_生灵列表, on_exit_生灵列表, 生灵列表_交互系统, 生灵列表_数据同步系统, 生灵行悬停系统};
pub use creature_detail::{
    on_enter_生灵详情, on_exit_生灵详情, 生灵详情_交互系统, 生灵详情_数据同步系统,
    生灵详情_技巧弹窗系统, 生灵详情_弹窗同步系统,
};
pub use team::{
    on_enter_携行队伍管理, on_exit_携行队伍管理, 队伍_交互系统, 队伍_数据同步系统,
    队伍页_响应式布局系统, 队伍抽屉_交互系统, 队伍抽屉_管理同步系统, 候选行悬停系统,
    候选筛选_交互系统, 候选筛选_选中态同步系统, 队伍页_egui_搜索框,
};
pub use pve_challenge::{
    on_enter_pve挑战, on_exit_pve挑战, pve挑战_交互系统, pve挑战_数据同步系统,
    pve挑战_状态同步系统, pve挑战_勾选框同步系统, pve请求超时检测系统,
};
pub use battle::{
    on_enter_战斗中, on_exit_战斗中, 战斗中_数据同步系统, 战斗中_出招面板同步系统,
    战斗中_回合文本同步系统, 战斗中_状态文本同步系统, 战斗中_数值同步系统, 战斗中_交互系统,
};
// Phase 5 overlay
pub use register::{
    on_enter_注册页, on_exit_注册页, 注册页_状态同步系统, 注册页_错误消息同步系统,
    注册页_交互系统, 注册页_按钮禁用同步系统, 注册页_卡片尺寸同步系统, 注册页_egui_输入框,
};
pub use nickname::{
    昵称弹窗_管理系统, 昵称弹窗_交互系统,
    昵称弹窗_按钮禁用同步系统, 昵称弹窗_egui_输入框,
};
pub use player_search::{
    on_enter_玩家搜索, on_exit_玩家搜索, 搜索页_交互系统, 搜索页_挑战按钮系统,
    搜索页_按钮禁用同步系统, 搜索页_提示同步系统, 搜索页_消息同步系统,
    搜索页_数据同步系统, 搜索页_卡片尺寸同步系统, 搜索页_egui_输入框,
};
pub use initial_creature::{初始生灵_管理系统, 初始生灵_交互系统};
pub use challenge_invite::{挑战邀请_管理系统, 挑战邀请_交互系统};
