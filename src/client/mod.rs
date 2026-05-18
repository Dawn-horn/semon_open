#[cfg(feature = "client")]
mod gui;
#[cfg(feature = "client")]
mod fonts;
pub mod network_task;

#[cfg(feature = "client")]
pub use gui::客户端应用;
#[cfg(feature = "client")]
pub use fonts::加载自定义字体;

pub use network_task::{GUI指令, 网络事件, 运行网络任务};
