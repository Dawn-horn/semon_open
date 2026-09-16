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
use semon::render::density::{sample_and_extract, 地形密度场, NoiseDensity};

/// 位移噪声参数（`frequency ∕ amplitude ∕ octaves`；`amp=2 ∕ freq=0.05` ⇒ y 向梯度保守上界
/// `≈ 0.321·amp = 0.64 < 1` ⇒ `地形密度场` y 向严格单调 ⇒ 零悬浮块 ∕ 零内部空腔 ∕ 零底面透空
/// （`t4` A1~A4 源头修复；见 `density.rs` 测试 ⑦~⑨））。
const 位移频率: f32 = 0.05;
const 位移振幅: f32 = 2.0;
const 位移倍频: u32 = 3;
/// 高度基准（表面平均海拔）。
const 高度基准: f32 = 0.0;
/// 位移噪声种子（同 `seed` 确定性）。
const 密度种子: u64 = 42;
/// 块世界尺寸（与 `plugin::CHUNK_WORLD_SIZE` 同值；此处直调 `sample_and_extract` 自管）。
const 块尺寸: f32 = 8.0;
/// 体素尺寸（= `块尺寸 / 32`，与 `chunk` 的 `Lod::Near` 口径一致）。
const 体素: f32 = 0.25;
/// 采样维度（= `CHUNK_DIMS + 2` 共享边界圈，与 `chunk::SAMPLE_DIMS` 同口径）。
const 采样维度: [usize; 3] = [34, 34, 34];
/// 截图落盘路径（`t4` A7：修复后截图；相对工作目录 = 仓库根；★ `.dsh/work/` 纪律）。
const 截图路径: &str = ".dsh/work/p1fix/screenshot-fix.png";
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
    if let Err(e) = std::fs::create_dir_all(".dsh/work/p1fix") {
        panic!("创建 .dsh/work/p1fix 失败：{e}");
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
    app.add_systems(Update, (首帧校正, 飞行相机, 截图与退出));
    app.run();
}

/// 首帧校正（`t4` A5 ∕ A6；★ 位置控制：`app.rs` 本单 `outOfScope`，派单 §二 3-4 指定在本件改
/// ⇒ 用 `Local` 首帧一次性覆盖：`Update` 必然晚于 `Startup` ⇒ 相机实体已存在，无序不确定）。
/// ① 视角：抬到地形上方高角俯瞰（地形 `x ∕ z ∈ [-16,16]` ∕ 表面 `y ∈ [-2,2]` ⇒
///    `(-26, 30, -26)` 朝原点 ⇒ 俯角约 40°，不再看到底面 ∕ 内壁）；
/// ② 环境光：`brightness` `300 → 500`（暗部死黑改善；契约口沿「0.3 → 0.5」× `10³`）。
fn 首帧校正(
    mut 完成: Local<bool>,
    mut 相机: Query<(&mut Transform, &mut AmbientLight), (With<Camera3d>, With<AmbientLight>)>,
) {
    if *完成 {
        return;
    }
    *完成 = true;
    if let Ok((mut tf, mut 环境光)) = 相机.single_mut() {
        *tf = Transform::from_xyz(-26.0, 30.0, -26.0).looking_at(Vec3::new(0.0, 0.0, 0.0), Vec3::Y);
        环境光.brightness = 500.0;
        println!("[首帧校正] 视角 → (-26,30,-26) 俯瞰原点｜环境光 300 → 500");
    }
}

/// 地形生成（`Startup`；直调 `density::sample_and_extract` ⇒ `Mesh` ⇒ `Mesh3d` ∕
/// `StandardMaterial`；★ 空结果块跳过 —— `Mesh上传系统` 的同款语义不适用于本直调路径）。
fn 生成地形(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut 状态: ResMut<截图状态>,
) {
    let field = 地形密度场::new(高度基准, NoiseDensity::new(位移频率, 位移振幅, 位移倍频, 0.0, 密度种子));
    let 材质句柄 = materials.add(StandardMaterial {
        base_color: Color::srgb(0.38, 0.52, 0.26), // 绿棕（草地基调）
        perceptual_roughness: 0.95,
        ..default()
    });
    let mut 总顶点 = 0usize;
    let mut 空块 = 0usize;
    let mut 就绪块 = 0usize;
    let mut 包围盒: (Vec3, Vec3) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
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
                for v in &result.vertices {
                    let p = Vec3::from(*v);
                    包围盒.0 = 包围盒.0.min(p);
                    包围盒.1 = 包围盒.1.max(p);
                }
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
        "[生成地形] 块 {就绪块}/{}（空块 {空块}）｜总顶点 {总顶点}｜包围盒 min={:?} max={:?}｜地形密度场 高度基准={高度基准} 位移 freq={位移频率} amp={位移振幅} oct={位移倍频} seed={密度种子}",
        状态.期待块数, 包围盒.0, 包围盒.1
    );
}

/// 飞行相机：`WASD` 移动 ∕ **按住左键拖动**控制朝向（额外：`Shift` 加速 ∕ `Space`·`E` 升 ∕
/// `Q`·`Ctrl` 降）。★ `t4` 源头修复：朝向只在左键按住时吃鼠标位移 —— 否则窗口出现时 OS 的
/// 累积初始位移会把 pitch 打到极限（实测：截图全天空，地形只剩屏缘细线）。
fn 飞行相机(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    mouse: Res<AccumulatedMouseMotion>,
    mut 相机: Query<&mut Transform, With<Camera3d>>,
) {
    let Ok(mut tf) = 相机.single_mut() else {
        return;
    };
    // 朝向（鼠标·左键拖动）：按住时按累积位移转 yaw ∕ pitch（`YXZ` 欧拉 ⇒ 无滚转漂移）。
    if mouse_buttons.pressed(MouseButton::Left) {
        let (yaw, pitch, _) = tf.rotation.to_euler(EulerRot::YXZ);
        let 灵敏度 = 0.0022;
        let pitch = (pitch - mouse.delta.y * 灵敏度).clamp(-1.55, 1.55);
        let yaw = yaw - mouse.delta.x * 灵敏度;
        tf.rotation = Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0);
    }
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
