#[cfg(feature = "client")]
mod gui;
#[cfg(feature = "client")]
mod fonts;
#[cfg(feature = "client")]
mod battle_anim;
#[cfg(feature = "client")]
mod audio;
#[cfg(feature = "new-ui")]
pub mod ui;
pub mod network_task;

#[cfg(feature = "client")]
pub use gui::{客户端应用, 客户端启动};
#[cfg(feature = "client")]
pub use fonts::加载自定义字体;
#[cfg(feature = "client")]
pub use battle_anim::战斗动画状态;
#[cfg(feature = "client")]
pub use audio::{SfxId, SfxEvent, BgmId, BgmEvent, 音频播放系统};

pub use network_task::{GUI指令, 网络事件, 运行网络任务};
