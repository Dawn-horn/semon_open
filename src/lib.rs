pub mod common;
pub mod server;
pub mod client;
pub mod world;
pub mod world_assets;
// ④ 的引擎接缝（适配器）**在核目录之外**：由 `src/world/` 移出为 `src/world_bevy.rs`（`t154`；契约 §5.1）
// ⇒ 核目录（`src/world/**`）内不再有引擎依赖导入点，§5.1 原判据重新生效。
#[cfg(feature = "client")]
pub mod world_bevy;
// ② 渲染自研线的最小可判切片（`t3`）：**判据面 `§3.2` 的唯一判定式 `M1`** 的机器实现。
// 门控与 `world_bevy` 同源（它依赖 `crate::world_bevy`）⇒ `--no-default-features --features server`
// 下**不参与编译**（核仍可独立 `cargo test`）。
#[cfg(feature = "client")]
pub mod render;

pub use common::*;