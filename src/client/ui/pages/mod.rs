pub mod login;
pub mod home;
pub mod profile;
pub mod settings;

// Re-export 页面 System 函数，供 mod.rs 集中注册
pub use login::{on_enter_登录页, on_exit_登录页};
pub use home::{on_enter_主页, on_exit_主页, 主页_交互系统};
pub use profile::{on_enter_个人中心, on_exit_个人中心, 个人中心_交互系统};
pub use settings::{on_enter_设置页, on_exit_设置页, 设置页_交互系统};
