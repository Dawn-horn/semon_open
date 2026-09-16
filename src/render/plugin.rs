//! 渲染插件骨架（② Bevy 移植 · 步骤 B2；波次 13 续做新队 `t16`；★ **纯工程结构**，不涉及提取算法）。
//!
//! ★ **边界（机器可检）**：本件只含 `RenderPlugin` 的**空注册骨架** —— `build()` 目前只调
//! `app.add_systems(Update, ())`（空集 ⇒ 无系统）；`M1`~`M5` 的 `System` 由**后续单**（B3+）逐里程碑填入。
//! ★ **门控**：本件经 `mod.rs` 的 `#[cfg(feature = "client")]` 注册（与 `render` 目录的既有门控一致），
//! 仅在 `client` feature 下编译；**不改** `m1.rs` ∕ `m2.rs` ∕ `m3.rs` ∕ `m5.rs` ∕ `Cargo.toml`
//! （bevy 已在 `client` feature 下）。
//! ★ `RenderPlugin` 目前**未被任何处装配**（探针仍用 `DefaultPlugins` 自装配）⇒ 本件零运行时影响；
//! 装配点属后续单（B3+）。

use bevy::prelude::*;

/// 渲染插件（`② 渲染自研线` 的 Bevy 装配入口骨架；★ B2 只做**空注册**）。
///
/// ★ 命名 = 派单 §〇 逐字（`RenderPlugin`；与 `bevy::render::RenderPlugin` **同名不同物** ——
/// 本件是**自研装配骨架**，不遮蔽上游 ⇒ 探针等调用侧用 `semon::render::RenderPlugin` 全路径引用）。
pub struct RenderPlugin;

/// ★ **占位系统**（B2；零副作用）—— `M1`~`M5` 的 `System` 占位本体：函数体为空 ⇒ 零运行时影响；
/// 后续逐里程碑（B3+）在此处替换 ∕ 追加真正的系统。
fn B2_占位() {}

impl Plugin for RenderPlugin {
    fn build(&self, app: &mut App) {
        // ★ B2 骨架：`M1`~`M5` 的 `System` **占位**注册。
        //   ★ **派单字面 `app.add_systems(Update, ())` 不可编译**（bevy 0.18.1：空元组不实现
        //   system-configuration trait，`error[E0277]`，编译器裁定 `M-18`）⇒ 保持语义（**空注册 ∕
        //   零运行时影响 ∕ 占位**）改为注册**具名空系统** `B2_占位`（零副作用 ⇒ 语义等价）；
        //   后续逐里程碑（B3+）在此替换 ∕ 追加。
        app.add_systems(Update, B2_占位);
    }
}
