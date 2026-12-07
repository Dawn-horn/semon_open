//! 世界核 MVP 可视化示例（**人工步骤 · 非机器判据**）
//!
//! ## 运行方式（人工步骤）
//! ```text
//! cargo run --example world_core
//! ```
//! ⚠️ 需要**默认 feature**（`client` ⇒ `dep:bevy` 与 `semon::world_bevy`）。
//!
//! ## 纪律（契约 §5.5）
//! 机器判据**只有**：`cargo check --example world_core`（编译通过）。
//! 「打开窗口看画面」属**人工步骤**，**不得**作为 `pass` 依据 —— **本示例的作者未做视觉验证，
//! 也没有声称做过**（逐字标记：**人工步骤 · 非机器判据 · 未做视觉验证**）；
//! 窗口能否起来还取决于运行环境的图形后端（见 `AGENTS.md` §1）。
//! 任何"看起来对"的陈述都不得进入验收依据（与 `[PORT]` 的截图验收纪律一致）。
//!
//! ## 数据流（`Startup` 里跑一次）
//! ```text
//! 演示地形 → 密度场(24³, 16 bit) → 场减法破坏(球腔 R = 3 格) → dual提取 → 网格
//!          → world_bevy::转换（位置 + 索引 + 面积加权法向）→ Mesh3d
//! ```
//! 终端里会把**核的报告读数**打出来（三件套 = 清空四面体数 / 级联最远格 / 是否降级，
//! 以及提取报告）—— 这些才是**可比的机器量**；画面只是给人看的。

use bevy::prelude::*;
use semon::world_bevy::{世界变换, 转换};
use semon::world::dig::{场减法破坏, 挖除形状};
use semon::world::extract::dual提取;
use semon::world::field::{地形源, 密度场};
use semon::world::{提取方式, 世界核参数};

/// 演示地形：缓坡 + 余弦起伏。
///
/// **必须 C0 以上连续**（契约 §0.3 / D2·C0）：陡崖 = 近垂直陡坡，**不得数学阶跃** ——
/// 阶跃会让 dual 提取在阶跃面上产生大量非流形棱（t16 的二值面档实测就是 82°~89° 法向偏差）。
struct 演示地形;

impl 地形源 for 演示地形 {
    fn 高度(&self, x: f32, z: f32) -> f32 {
        // 单位：格。窗口 24³ 内高度落在 6~12 格，保证地表离窗口上下边界都有余量
        9.0 + 1.5 * (x * 0.18).sin() + 1.5 * (z * 0.23).cos()
    }
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "世界核 MVP（密度场 + Kuhn 载体 + dual 提取 + 场减法破坏）".into(),
                resolution: bevy::window::WindowResolution::new(1100, 700),
                present_mode: bevy::window::PresentMode::Fifo,
                ..default()
            }),
            ..default()
        }))
        .add_systems(Startup, 建场景)
        .run();
}

/// 构建一次完整链路并把核的读数打到终端。
fn 建场景(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let 窗口 = [24u32, 24, 24];
    let 参数 = 世界核参数 {
        窗口,
        场精度位: 16,
        提取: 提取方式::Dual,
        最小挖除尺度: 1.0,
    };
    println!("[示例] 契约版本 = {}", semon::world::契约版本);

    // ① 基础场（地形）
    let 基础场 = 密度场::新建(窗口, &演示地形, &参数);

    // ② 破坏：球腔（半径 3 格 ≥ 最小挖除尺度 1 格 ⇒ 过门禁）
    let 球心 = [12.0f32, 9.0, 12.0];
    let (合成场, 破坏报告) = 场减法破坏(
        &基础场,
        &挖除形状 {
            球心,
            半径: 3.0,
        },
        &参数,
    );
    println!(
        "[示例] 破坏三件套：清空四面体数 = {}、级联最远格 = {:.3}、是否降级 = {}（新造非流形棱 = {}）",
        破坏报告.清空四面体数, 破坏报告.级联最远格, 破坏报告.是否降级, 破坏报告.新造非流形棱
    );

    // ③ 提取（交付基线 = dual）
    let (网格数据, 报告) = dual提取(&合成场, &参数);
    println!(
        "[示例] 提取报告：三角数 = {}、顶点数 = {}、开放边 = {}、非流形棱 = {}、法向 p95 = {:.3}°、顶点场残差 p95 = {:.4} 格、轴向命中率 = {:.4}",
        报告.三角数,
        报告.顶点数,
        报告.开放边,
        报告.非流形棱,
        报告.法向偏差p95,
        报告.顶点场残差p95,
        报告.轴向六向命中率
    );

    // ④ 适配：格坐标 → 世界单位（这里把 24 格窗口平移到原点居中；核不感知缩放）
    let 变换 = 世界变换 {
        平移: [-12.0, -9.0, -12.0],
        缩放: 1.0,
    };
    let 引擎网格 =
        转换(&网格数据, &变换).expect("适配器拒绝了这个网格 —— 看 world_bevy::适配错误");

    commands.spawn((
        Mesh3d(meshes.add(引擎网格)),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.55, 0.60, 0.52),
            perceptual_roughness: 0.85,
            ..default()
        })),
    ));

    commands.spawn((
        DirectionalLight {
            illuminance: 12_000.0,
            shadows_enabled: true,
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -1.0, 0.6, 0.0)),
    ));

    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(0.0, 18.0, 34.0).looking_at(Vec3::new(0.0, 0.0, 0.0), Vec3::Y),
    ));

    // ⚠️ 人工步骤到此为止：下面这些只有人看窗口才能确认，**不是**机器判据。
    println!("[示例] 已提交场景（地形 + 球腔）。窗口画面 = 人工步骤，非机器判据。");
}
