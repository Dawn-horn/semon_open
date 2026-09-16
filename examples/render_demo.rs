//! Phase 1「看得见」地形上屏 MVP —— demo 装配（`t2`；★ 契约见派单正文）。
//!
//! 调 `semon::render::app::build_terrain_app`（窗口 ∕ 相机 ∕ 光照 ∕ `RenderPlugin`）＋ 直调
//! `density::sample_and_extract` ⇒ `SurfaceNetsResult` → `bevy::Mesh` → `Assets::add` →
//! `Mesh3d` 实体 ∕ `StandardMaterial`（绿棕色）⇒ 上屏；飞行相机（`WASD` 移动 ∕ 鼠标朝向）；
//! 地形块就绪后自动截图到 `.dsh/work/p1/screenshot.png` 并退出（墙钟兜底 `90 s`）。
//! ★ **只调用不改**：`density` ∕ `surface_nets` ∕ `chunk` ∕ `plugin` 均按现役契约
//! （本单 `outOfScope`）；★ 同 `seed` ⇒ 密度确定性 ⇒ 截图场景可复现。
//! ★ 采样口径与 `chunk::extract_chunk`（`Lod::Near`）一致：采样维度 = `32 + 2`（共享边界圈）∕
//! `voxel = 块尺寸 / 32 = 0.25` ⇒ 顶点已是世界坐标 ⇒ `Transform::default()`。

use std::time::Instant;

use bevy::app::AppExit;
use bevy::asset::RenderAssetUsages;
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::mesh::{Indices, Mesh, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};

use semon::render::app::build_terrain_app;
use semon::render::chunk::ChunkCoord;
use semon::render::density::{sample_and_extract, NoiseDensity};

/// 密度参数（`frequency ∕ amplitude ∕ octaves ∕ bias ∕ seed`；同 `seed` 确定性）。
const 密度频率: f32 = 0.10;
const 密度振幅: f32 = 3.0;
const 密度倍频: u32 = 3;
const 密度偏置: f32 = -0.5;
const 密度种子: u64 = 42;
/// 块世界尺寸（与 `plugin::CHUNK_WORLD_SIZE` 同值；此处直调 `sample_and_extract` 自管）。
const 块尺寸: f32 = 8.0;
/// 体素尺寸（= `块尺寸 / 32`，与 `chunk` 的 `Lod::Near` 口径一致）。
const 体素: f32 = 0.25;
/// 采样维度（= `CHUNK_DIMS + 2` 共享边界圈，与 `chunk::SAMPLE_DIMS` 同口径）。
const 采样维度: [usize; 3] = [34, 34, 34];
/// 截图落盘路径（相对工作目录 = 仓库根；★ `.dsh/work/` 纪律）。
const 截图路径: &str = ".dsh/work/p1/screenshot.png";
/// 墙钟兜底（秒）：地形未全部就绪也强制进入截图流程（截图内容如实反映当时状态）。
const 兜底秒: u64 = 90;

/// 截图调度状态（地形块全部就绪 → 稳定 `20` 帧 → 截图 → 再 `20` 帧 → `AppExit`）。
#[derive(Resource)]
struct 截图状态 {
    起: Instant,
    期待块数: usize,
    已就绪块数: usize,
    截图帧: Option<u32>,
    帧: u32,
}

fn main() {
    if let Err(e) = std::fs::create_dir_all(".dsh/work/p1") {
        panic!("创建 .dsh/work/p1 失败：{e}");
    }
    println!("=== Phase 1 地形上屏 MVP（examples/render_demo.rs；截图 → {截图路径}）===");
    let mut app = build_terrain_app();
    // 天空色（避免与地形同色导致"看不出上屏"）
    app.insert_resource(ClearColor(Color::srgb(0.47, 0.65, 0.85)));
    // 块网格：x ∈ [-2,1] ∕ z ∈ [-2,1]（4×4）× y ∈ {-1, 0}（2 层）= 32 块 ⇒ 覆盖
    // 世界 x ∈ [-16,16) ∕ y ∈ [-8,8) ∕ z ∈ [-16,16)；相机 `[-20,15,-20]` 朝原点正好俯瞰。
    let mut 期待块数 = 0usize;
    for _x in -2..=1 {
        for _z in -2..=1 {
            for _y in [-1i32, 0] {
                期待块数 += 1;
            }
        }
    }
    app.insert_resource(截图状态 {
        起: Instant::now(),
        期待块数,
        已就绪块数: 0,
        截图帧: None,
        帧: 0,
    });
    app.add_systems(Startup, 生成地形);
    app.add_systems(Update, (飞行相机, 截图与退出));
    app.run();
}

/// 地形生成（`Startup`；直调 `density::sample_and_extract` ⇒ `Mesh` ⇒ `Mesh3d` ∕
/// `StandardMaterial`；★ 空结果块跳过 —— `Mesh上传系统` 的同款语义不适用于本直调路径）。
fn 生成地形(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut 状态: ResMut<截图状态>,
) {
    let field = NoiseDensity::new(密度频率, 密度振幅, 密度倍频, 密度偏置, 密度种子);
    let 材质句柄 = materials.add(StandardMaterial {
        base_color: Color::srgb(0.38, 0.52, 0.26), // 绿棕（草地基调）
        perceptual_roughness: 0.95,
        ..default()
    });
    let mut 总顶点 = 0usize;
    let mut 空块 = 0usize;
    let mut 就绪块 = 0usize;
    for x in -2..=1 {
        for z in -2..=1 {
            for y in [-1i32, 0] {
                let coord = ChunkCoord([x, y, z]);
                let origin = [
                    coord.0[0] as f32 * 块尺寸,
                    coord.0[1] as f32 * 块尺寸,
                    coord.0[2] as f32 * 块尺寸,
                ];
                let result = sample_and_extract(&field, origin, 采样维度, 体素);
                就绪块 += 1;
                if result.vertices.is_empty() {
                    空块 += 1;
                    continue;
                }
                总顶点 += result.vertices.len();
                let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
                mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, result.vertices);
                mesh.insert_indices(Indices::U32(result.indices));
                // ★ 补平滑法线（`SurfaceNetsResult` 只产 `POSITION` ∕ `indices` ⇒ 无 `NORMAL`
                //   时 PBR 平涂无明暗面）；`bevy_mesh 0.18.1` 现役 API。
                let handle = meshes.add(mesh.with_computed_smooth_normals());
                // 顶点已是世界坐标（`surface_nets::extract` 收 `origin`）⇒ 变换取缺省。
                commands.spawn((
                    Mesh3d(handle),
                    MeshMaterial3d(材质句柄.clone()),
                    Transform::default(),
                ));
            }
        }
    }
    状态.已就绪块数 = 就绪块;
    println!(
        "[生成地形] 块 {就绪块}/{}（空块 {空块}）｜总顶点 {总顶点}｜密度 freq={密度频率} amp={密度振幅} oct={密度倍频} bias={密度偏置} seed={密度种子}",
        状态.期待块数
    );
}

/// 飞行相机：`WASD` 移动 ∕ 鼠标控制朝向（额外：`Shift` 加速 ∕ `Space`·`E` 升 ∕ `Q`·`Ctrl` 降）。
fn 飞行相机(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<AccumulatedMouseMotion>,
    mut 相机: Query<&mut Transform, With<Camera3d>>,
) {
    let Ok(mut tf) = 相机.single_mut() else {
        return;
    };
    // 朝向（鼠标）：每帧按累积位移转 yaw ∕ pitch（`YXZ` 欧拉 ⇒ 无滚转漂移）。
    let (yaw, pitch, _) = tf.rotation.to_euler(EulerRot::YXZ);
    let 灵敏度 = 0.0022;
    let pitch = (pitch - mouse.delta.y * 灵敏度).clamp(-1.55, 1.55);
    let yaw = yaw - mouse.delta.x * 灵敏度;
    tf.rotation = Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0);
    // 平移（WASD，相对相机朝向）。
    let 前 = *tf.forward();
    let 右 = *tf.right();
    let mut delta = Vec3::ZERO;
    if keys.pressed(KeyCode::KeyW) {
        delta += 前;
    }
    if keys.pressed(KeyCode::KeyS) {
        delta -= 前;
    }
    if keys.pressed(KeyCode::KeyD) {
        delta += 右;
    }
    if keys.pressed(KeyCode::KeyA) {
        delta -= 右;
    }
    if keys.pressed(KeyCode::Space) || keys.pressed(KeyCode::KeyE) {
        delta += Vec3::Y;
    }
    if keys.pressed(KeyCode::KeyQ) || keys.pressed(KeyCode::ControlLeft) {
        delta -= Vec3::Y;
    }
    let 速度 = if keys.pressed(KeyCode::ShiftLeft) { 24.0 } else { 8.0 };
    tf.translation += delta * (速度 * time.delta_secs());
}

/// 截图与退出调度（`Update`）：地形块全部就绪（或 `90 s` 墙钟兜底）→ 稳定 `20` 帧 →
/// `Screenshot::primary_window()` + `save_to_disk` → 再 `20` 帧 → `AppExit::Success`。
fn 截图与退出(
    mut 状态: ResMut<截图状态>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    状态.帧 += 1;
    if 状态.帧 % 120 == 0 {
        println!(
            "[截图调度] 帧 {}｜块 {}/{}｜墙钟 {:.1}s",
            状态.帧,
            状态.已就绪块数,
            状态.期待块数,
            状态.起.elapsed().as_secs_f32()
        );
    }
    if 状态.截图帧.is_none()
        && (状态.已就绪块数 >= 状态.期待块数 || 状态.起.elapsed().as_secs() > 兜底秒)
    {
        状态.截图帧 = Some(状态.帧 + 20);
        println!("[截图调度] 就绪（块 {}/{}）⇒ 20 帧后截图", 状态.已就绪块数, 状态.期待块数);
    }
    if 状态.截图帧 == Some(状态.帧) {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(截图路径));
        println!("[截图调度] 已触发截图 → {截图路径}");
    }
    if let Some(截图帧) = 状态.截图帧 {
        if 状态.帧 >= 截图帧 + 20 {
            println!("[截图调度] 截图完成窗口已过 ⇒ AppExit::Success");
            exit.write(AppExit::Success);
        }
    }
}
