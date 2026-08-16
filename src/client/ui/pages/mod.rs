pub mod login;
pub mod home;
pub mod profile;
pub mod settings;
pub mod creatures;
pub mod creature_detail;
pub mod team;
pub mod pve_challenge;
pub mod battle;

// Re-export 页面 System 函数，供 mod.rs 集中注册
pub use login::{
    on_enter_登录页, on_exit_登录页, 登录页_状态同步系统, 登录页_错误消息同步系统,
    登录页_交互系统, 登录页_按钮禁用同步系统, 登录页_卡片尺寸同步系统, 登录页_egui_输入框,
};
pub use home::{
    on_enter_主页, on_exit_主页, 主页_交互系统, 主页_PVE状态同步系统, 主页_用户信息同步系统,
    主页_重连按钮同步系统,
};
pub use profile::{on_enter_个人中心, on_exit_个人中心, 个人中心_交互系统};
pub use settings::{on_enter_设置页, on_exit_设置页, 设置页_交互系统};
pub use creatures::{on_enter_生灵列表, on_exit_生灵列表, 生灵列表_交互系统, 生灵列表_数据同步系统, 生灵行悬停系统};
pub use creature_detail::{
    on_enter_生灵详情, on_exit_生灵详情, 生灵详情_交互系统, 生灵详情_数据同步系统,
    生灵详情_技巧弹窗系统, 生灵详情_弹窗同步系统,
};
pub use team::{on_enter_携行队伍管理, on_exit_携行队伍管理, 队伍_交互系统, 队伍_数据同步系统};
pub use pve_challenge::{
    on_enter_PVE挑战, on_exit_PVE挑战, PVE挑战_交互系统, PVE挑战_数据同步系统,
    PVE挑战_状态同步系统, PVE挑战_勾选框同步系统, PVE请求超时检测系统,
};
pub use battle::{
    on_enter_战斗中, on_exit_战斗中, 战斗中_数据同步系统, 战斗中_出招面板同步系统,
    战斗中_回合文本同步系统, 战斗中_状态文本同步系统, 战斗中_数值同步系统, 战斗中_交互系统,
};
