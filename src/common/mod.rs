pub mod config;
pub mod types;
pub mod pvp;
pub mod network;
pub mod tls;
// 统一传输抽象（「连接 ＝ 一条字节流」）：**声明在 `common/mod.rs`**（C-6 的原意 = 位置上移）。
//
// **`t121` 已完整改正名**：文件名与模块名**都**改成 ASCII —— `src/common/transport.rs` ＋
// 下面这一行（模块标识符 = ASCII 的 `transport`）⇒ 当初为绕开 `E0754`（非 ASCII 模块名**无法**
// 解析文件）而额外写的那条**路径属性**已删除（它只是绕行，不是目标）。
// **类型名与文案零变化**：`传输流` / `传输类别` / `传输策略错误` 一律保留（改的只是**模块路径**）。
pub mod transport;
pub mod creature;
pub mod validation;


pub mod toml_compat;
pub use types::*;
