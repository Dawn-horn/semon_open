pub mod login;
pub mod home;
pub mod settings;

// Re-export 页面 System 函数，供 mod.rs 集中注册
pub use login::{on_enter_登录页, on_exit_登录页};
pub use home::{on_enter_主页, on_exit_主页, 主页_交互系统};
pub use settings::{on_enter_设置页, on_exit_设置页};
