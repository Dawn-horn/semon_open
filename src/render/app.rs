//! Phase 1「看得见」地形上屏 MVP —— Bevy `App` 装配面（本单 `t2`；★ 契约见派单正文）。
//!
//! ★ **边界**：本件**只装配**（窗口 ∕ 相机 ∕ 光照 ∕ 自研 `RenderPlugin`）；地形提取 ∕ `Mesh`
//!   生成 ∕ 飞行相机 ∕ 截图**都在调用侧** `examples/render_demo.rs`（位置控制，与 `m5` 的
//!   「`App::run()` ∕ winit 留在探针」同体例）。
//! ★ **只调用不改**：`crate::render::RenderPlugin` 按现役契约装配（`plugin.rs` 在本单
//!   `outOfScope`）。
//! ★ **bevy 0.18.1 事实**（以 vendored 源码为准）：`AmbientLight` 是**相机侧组件**
//!   （`bevy_light::ambient_light`：挂在相机实体上覆盖全局 `GlobalAmbientLight` 缺省
//!   `brightness = 80`）；平行光方向 = 实体 `Transform` 的局部朝向。
//! ★ 门控与 `plugin` 一致（外层 `render` 已由 `lib.rs` 门控 ＋ 本行内层 `cfg` 双保险）。

#[cfg(feature = "client")]
use bevy::prelude::*;
#[cfg(feature = "client")]
use bevy::window::{ExitCondition, WindowPlugin, WindowResolution};

/// 构建地形上屏 `App`：窗口 `1280×720` ∕ `Camera3d`（位置 `[-20,15,-20]` 朝原点）∥
/// `DirectionalLight` ∕ `AmbientLight` ∕ 自研 `RenderPlugin`。
///
/// 调用侧在其上追加 demo 系统（地形提取 ∕ 飞行相机 ∕ 截图）后 `run()`。
#[cfg(feature = "client")]
pub fn build_terrain_app() -> App {
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Semon · 无限地形探索".into(),
                // ★ `1280×720` 为物理像素；钉 `scale_factor = 1.0` 防止 OS DPI（本机 1.5）
                //   把帧面放大到 1920×1080（否则截图 ≠ A1 的 1280×720）。
                resolution: WindowResolution::new(1280, 720).with_scale_factor_override(1.0),
                ..default()
            }),
            exit_condition: ExitCondition::OnPrimaryClosed,
            ..default()
        }),
    )
    // 自研渲染插件（现役契约：密度资源 ∕ 并行分块提取 ∕ Mesh 上传；本单只装配不改动）
    .add_plugins(crate::render::RenderPlugin)
    .add_systems(Startup, 装配相机与光照);
    app
}

/// 相机（分辨率随窗口 `1280×720`）＋ **`AmbientLight` 挂在相机实体**（覆盖全局缺省）；
/// 另spawn 一盏**平行光**（⇒ 地形有明暗面；开投影）。
#[cfg(feature = "client")]
fn 装配相机与光照(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(-20.0, 15.0, -20.0).looking_at(Vec3::ZERO, Vec3::Y),
        AmbientLight { brightness: 100.0, color: Color::srgb(0.72, 0.80, 0.92), ..default() },
        DistanceFog {
            color: Color::srgb(0.47, 0.64, 0.77),
            directional_light_color: Color::NONE,
            directional_light_exponent: 12.0,
            falloff: FogFalloff::Linear { start: 24.0, end: 42.0 },
        },
    ));
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(1.0, 0.96, 0.87),
            illuminance: 8_000.0,
            shadows_enabled: true,
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::YXZ, -0.7, -0.85, 0.0)),
    ));
}
