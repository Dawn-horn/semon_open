#[cfg(feature = "client")]
mod fonts;
#[cfg(feature = "client")]
mod audio;
#[cfg(feature = "new-ui")]
pub mod ui;
pub mod network_task;

#[cfg(feature = "client")]
pub use fonts::加载自定义字体;
#[cfg(feature = "client")]
pub use audio::{SfxId, SfxEvent, BgmId, BgmEvent, 音频播放系统};

pub use network_task::{GUI指令, 网络事件, 运行网络任务};

/// 客户端登录状态（旧 gui.rs 迁移；新 UI 会话数据 / 登录页 / 个人中心 / PVE 挑战页共用）
#[derive(PartialEq, Debug, Clone)]
pub enum 登录状态 {
    未登录,
    登录中,
    已登录,
    登录失败,
}
