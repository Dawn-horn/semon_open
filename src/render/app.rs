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
use bevy::light::{CascadeShadowConfig, CascadeShadowConfigBuilder, DirectionalLightShadowMap};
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
    build_terrain_app_带配置(读取阴影配置())
}

/// ★ **`t14`：唯一装配入口**（同一编译产物经环境变量切换阴影 ∕ 级联档位；`t12` 原路线）。
///
/// 档位见 [`读取阴影配置`]：`A` 现役（开阴影 ∕ `4` 级联 ∕ `2048²`）｜`B` 关阴影｜`C` 单级联 ＋ `1024²`。
#[cfg(feature = "client")]
pub fn build_terrain_app_带配置(配置: 阴影配置) -> App {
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
    // ★ `t14`：`DirectionalLightShadowMap` 由 `bevy_light` `init_resource`（缺省 `2048`）
    //   ⇒ 在此**覆盖**为档位值（`bevy_light::validate_shadow_map_size` 会对非 2 的幂静默纠正
    //   ⇒ `读取阴影配置` 已断言 2 的幂，非法取值响亮失败）。
    .insert_resource(DirectionalLightShadowMap {
        size: 配置.阴影图尺寸,
    })
    .insert_resource(阴影配置资源(配置))
    .add_systems(Startup, 装配相机与光照)
    .add_systems(PostStartup, 阴影配置自检);
    app
}

/// 相机（分辨率随窗口 `1280×720`）＋ **`AmbientLight` 挂在相机实体**（覆盖全局缺省）；
/// 另spawn 一盏**平行光**（⇒ 地形有明暗面）；`t14`：投影开 ∕ 关与级联数由档位决定。
#[cfg(feature = "client")]
fn 装配相机与光照(mut commands: Commands, 配置: Res<阴影配置资源>) {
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
    // ★ `t14`：`CascadeShadowConfig` 由 `#[require(CascadeShadowConfig)]` 自动插入缺省（`4` 级联）
    //   ⇒ 在此**显式给出**以覆盖（同束内显式组件优先于 require 插入；由 `阴影配置自检` 实读复核）。
    let 级联 = CascadeShadowConfigBuilder {
        num_cascades: 配置.0.级联数,
        ..default()
    }
    .build();
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(1.0, 0.96, 0.87),
            illuminance: 8_000.0,
            shadows_enabled: 配置.0.开阴影,
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::YXZ, -0.7, -0.85, 0.0)),
        级联,
    ));
}

/// `t14` 生效自检（`PostStartup` ⇒ 此时 `Startup` 的 `Commands` 已应用）：**从 ECS 实读**
/// 平行光的 `shadows_enabled` ∕ `CascadeShadowConfig.bounds` 与 `DirectionalLightShadowMap.size`，
/// 与档位请求值一并逐字打印 ⇒ 「档位真的生效了」不靠声明而靠实读。
#[cfg(feature = "client")]
fn 阴影配置自检(
    灯: Query<(&DirectionalLight, &CascadeShadowConfig)>,
    图: Res<DirectionalLightShadowMap>,
    档: Res<阴影配置资源>,
) {
    let 请求 = &档.0;
    println!(
        "[阴影自检] 档位 {}｜请求：shadows_enabled={}｜num_cascades={}｜shadow_map={}",
        请求.档位, 请求.开阴影, 请求.级联数, 请求.阴影图尺寸
    );
    if let Ok((光, 级联)) = 灯.single() {
        println!(
            "[阴影自检] 实读（ECS）：shadows_enabled={}｜CascadeShadowConfig.bounds={:?}（级联数 {}）｜DirectionalLightShadowMap.size={}",
            光.shadows_enabled,
            级联.bounds,
            级联.bounds.len(),
            图.size
        );
    } else {
        println!(
            "[阴影自检] ⚠ 未取到唯一平行光实体（灯数 = {}）⇒ 本跑对照无效",
            灯.iter().count()
        );
    }
}

/// `t14` 阴影 ∕ 级联配置（同一编译产物经环境变量切换；★ 口径 = 派单 §一.2）。
#[cfg(feature = "client")]
#[derive(Clone, Debug)]
pub struct 阴影配置 {
    /// 档位标签：`A` 现役（开阴影 ∕ `4` 级联 ∕ `2048²`）｜`B` 关阴影｜`C` 单级联 ＋ `1024²`｜其余 = `自定义`。
    pub 档位: &'static str,
    pub 开阴影: bool,
    pub 级联数: usize,
    pub 阴影图尺寸: usize,
    /// 三个环境变量的**逐字取值**（未设置 ⇒ `<未设置>`）⇒ 报告逐字打印（抗污染：差异面必须逐字列出）。
    pub 环境变量取值: Vec<(&'static str, String)>,
}

/// `t14` 档位环境变量名（逐字）。
#[cfg(feature = "client")]
pub const 环境变量_阴影: &str = "SEMON_SHADOW";
#[cfg(feature = "client")]
pub const 环境变量_级联: &str = "SEMON_CASCADE";
#[cfg(feature = "client")]
pub const 环境变量_阴影图: &str = "SEMON_SHADOWMAP";

/// `t14` 配置资源（供 `Startup` ∕ `PostStartup` 读）。
#[cfg(feature = "client")]
#[derive(Resource)]
pub struct 阴影配置资源(pub 阴影配置);

/// `t14` 读取阴影配置：缺省 = **`A` 现役**（开阴影 ∕ `4` 级联 ∕ `2048²`）。
/// ★ 非法取值 ⇒ `panic!` **响亮失败**，**不静默取缺省**（否则三档对照会退化成同一档）。
#[cfg(feature = "client")]
pub fn 读取阴影配置() -> 阴影配置 {
    let 阴影原文 = std::env::var(环境变量_阴影).ok();
    let 级联原文 = std::env::var(环境变量_级联).ok();
    let 图原文 = std::env::var(环境变量_阴影图).ok();
    let 开阴影 = match 阴影原文.as_deref() {
        None | Some("on") => true,
        Some("off") => false,
        Some(其它) => panic!("{环境变量_阴影} 只接受 on|off，实收 {其它:?}"),
    };
    let 级联数 = match 级联原文.as_deref() {
        None => 4usize,
        Some(s) => s
            .parse::<usize>()
            .unwrap_or_else(|_| panic!("{环境变量_级联} 只接受正整数，实收 {s:?}")),
    };
    let 阴影图尺寸 = match 图原文.as_deref() {
        None => 2048usize,
        Some(s) => s
            .parse::<usize>()
            .unwrap_or_else(|_| panic!("{环境变量_阴影图} 只接受 1024|2048，实收 {s:?}")),
    };
    assert!(级联数 > 0, "{环境变量_级联} 必须 > 0（bevy 的 builder 会 panic）");
    assert!(
        阴影图尺寸.is_power_of_two(),
        "{环境变量_阴影图} 必须为 2 的幂（bevy_light 会静默纠正 ⇒ 三档对照必须响亮失败）"
    );
    let 档位 = if !开阴影 {
        "B"
    } else if 级联数 == 4 && 阴影图尺寸 == 2048 {
        "A"
    } else if 级联数 == 1 && 阴影图尺寸 == 1024 {
        "C"
    } else {
        "自定义"
    };
    阴影配置 {
        档位,
        开阴影,
        级联数,
        阴影图尺寸,
        环境变量取值: vec![
            (环境变量_阴影, 阴影原文.unwrap_or_else(|| "<未设置>".to_string())),
            (环境变量_级联, 级联原文.unwrap_or_else(|| "<未设置>".to_string())),
            (环境变量_阴影图, 图原文.unwrap_or_else(|| "<未设置>".to_string())),
        ],
    }
}
