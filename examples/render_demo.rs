//! Sprint 2 无限块流 demo（`t7`；★ 契约见派单正文）。
//!
//! **目标 = 飞到哪生成到哪 ∕ 无限世界 ∕ 无加载暂停。**
//! 管线（每帧，`Update`）：
//!   ① `块流调度`：`Camera Transform` → `所在块坐标`（`floor(pos / 8)`，`chunk.rs` 纯函数）→
//!      立方环 `−R..=R`（`R = 3`）内缺失块按契曼距离排序 → 每帧最多 `8` 个任务 spawn 到
//!      `ComputeTaskPool` 并行提取（★ 分帧入队 ⇒ 无加载暂停）；
//!   ② `提取收割`：轮询完成任务 → `bevy::Mesh`（＋平滑法线）→ `Assets::add` → `Mesh3d` 实体；
//!      空结果块只记账不生成（全空 ∕ 全实块）；
//!   ③ `卸载系统`：`应卸载`（契曼距离 > `R+1` 迟滞）⇒ `despawn` ∕ 移出表
//!      （`Mesh` 句柄随实体丢弃 ⇒ bevy 资产引用计数归零 ⇒ GPU 资源释放）。
//! 纯坐标逻辑（`所在块坐标` ∕ `块距离` ∕ `应卸载`）在 `src/render/chunk.rs`（本单 inScope，含测试）。
//! **自动飞行验证（A5）**：加载稳定 → 截图 A（起始域）→ 沿 `+x` 自动飞行 `8 s`（`WASD` 手动
//! 飞行始终可用，叠加生效）→ 截图 B（新域）→ 退出；日志逐段报 玩家块 ∕ 已加载 ∕ 累计新增 ∕
//! 累计卸载 ⇒ 「新块持续出现 ∕ 旧块消失」的机器证据。
//! ★ **只调用不改**：`surface_nets` ∕ `density` ∕ `plugin` 均按现役契约（本单 `outOfScope`）。

use std::collections::HashMap;
use std::time::Instant;

use bevy::app::AppExit;
use bevy::asset::RenderAssetUsages;
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::mesh::{Indices, Mesh, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};
use bevy::tasks::{block_on, ComputeTaskPool, Task, TaskPool};

use semon::render::app::build_terrain_app;
use semon::render::chunk::{所在块坐标, 应卸载, 块距离, ChunkCoord};
use semon::render::density::{sample_and_extract, 体积密度场};
use semon::render::surface_nets::SurfaceNetsResult;

/// 高度基准 ∕ 种子（`体积密度场`；同 `seed` ⇒ 三台 Perlin 确定 ⇒ 逐位可复现）。
const 高度基准: f32 = 0.0;
const 密度种子: u64 = 42;
/// 块世界尺寸（与 `plugin::CHUNK_WORLD_SIZE` 同值口径）。
const 块尺寸: f32 = 8.0;
/// 体素尺寸（= `块尺寸 / 32`，与 `chunk::Lod::Near` 口径一致）。
const 体素: f32 = 0.25;
/// 采样维度（= `CHUNK_DIMS + 2` 共享边界圈，与 `chunk::SAMPLE_DIMS` 同口径）。
const 采样维度: [usize; 3] = [34, 34, 34];
/// 渲染半径（块；契曼距离 ∕ 立方环 `−R..=R`；派单 A2 指定 `R = 3`）。
const 渲染半径: i32 = 3;
/// 每帧最多入队的提取任务数（分帧 ⇒ 无加载暂停）。
const 每帧提取上限: usize = 8;
/// 自动飞行速度（世界单位 ∕ 秒）与时长（秒）。
const 飞行速度: f32 = 12.0;
const 飞行秒: f32 = 8.0;
/// 加载稳定兜底（秒）：加载阶段超时也进入飞行阶段（截图内容如实反映当时状态）。
const 加载兜底秒: u64 = 25;
const 截图A路径: &str = ".dsh/work/p3/screenshot-stream-a.png";
const 截图B路径: &str = ".dsh/work/p3/screenshot-stream-b.png";

/// 共享地形材质（`Startup` 期注册）。
#[derive(Resource)]
struct 地形材质(Handle<StandardMaterial>);

/// 块流状态：已加载（`None` = 已提取但空网格 ∕ 不生成实体）∕ 提取中任务 ∕ 累计计数。
#[derive(Resource)]
struct 块流状态 {
    起: Instant,
    已加载: HashMap<ChunkCoord, Option<Entity>>,
    提取中: HashMap<ChunkCoord, Task<SurfaceNetsResult>>,
    累计新增: usize,
    累计卸载: usize,
}

/// 流程阶段：加载（静止）→ 飞行（自动 +x）→ 收尾（稳定 20 帧 → 退出）。
#[derive(PartialEq, Clone, Copy, Debug)]
enum 阶段 {
    加载,
    飞行,
    收尾,
}

#[derive(Resource)]
struct 流程 {
    帧: u32,
    阶段: 阶段,
    阶段起帧: u32,
    已存A: bool,
    已存B: bool,
}

fn main() {
    if let Err(e) = std::fs::create_dir_all(".dsh/work/p3") {
        panic!("创建 .dsh/work/p3 失败：{e}");
    }
    println!(
        "=== Sprint 2 无限块流（examples/render_demo.rs；R={渲染半径} ∕ 每帧提取上限 {每帧提取上限}）==="
    );
    println!(
        "=== 截图 A → {截图A路径}｜截图 B → {截图B路径}（飞行 {飞行秒}s @ {飞行速度} u/s）==="
    );
    let mut app = build_terrain_app();
    app.insert_resource(ClearColor(Color::srgb(0.47, 0.65, 0.85)));
    app.insert_resource(块流状态 {
        起: Instant::now(),
        已加载: HashMap::new(),
        提取中: HashMap::new(),
        累计新增: 0,
        累计卸载: 0,
    });
    app.insert_resource(流程 {
        帧: 0,
        阶段: 阶段::加载,
        阶段起帧: 0,
        已存A: false,
        已存B: false,
    });
    app.add_systems(Startup, 准备材质);
    app.add_systems(
        Update,
        (首帧校正, 块流调度, 提取收割, 卸载系统, 阶段调度, 自动飞行, 飞行相机, 进度日志, 退出调度),
    );
    app.run();
}

/// 注册共享材质（`Startup`）。
fn 准备材质(mut commands: Commands, mut materials: ResMut<Assets<StandardMaterial>>) {
    let h = materials.add(StandardMaterial {
        base_color: Color::srgb(0.38, 0.52, 0.26), // 绿棕（草地基调）
        perceptual_roughness: 0.95,
        ..default()
    });
    commands.insert_resource(地形材质(h));
}

/// 首帧校正（`t4` 沿用）：视角斜上方 ∕ 环境光 500。★ `app.rs` 不在本单 inScope ⇒ 在本件改。
fn 首帧校正(
    mut 完成: Local<bool>,
    mut 相机: Query<(&mut Transform, &mut AmbientLight), (With<Camera3d>, With<AmbientLight>)>,
) {
    if *完成 {
        return;
    }
    *完成 = true;
    if let Ok((mut tf, mut 环境光)) = 相机.single_mut() {
        *tf = Transform::from_xyz(-26.0, 20.0, -26.0).looking_at(Vec3::new(0.0, -1.0, 0.0), Vec3::Y);
        环境光.brightness = 500.0;
        println!("[首帧校正] 视角 → (-26,20,-26) 斜上朝 (0,-1,0)｜环境光 300 → 500");
    }
}

/// ① 块流调度（A1 ∕ A2）：玩家块 → 立方环缺失块按契曼距离排序 → 分帧入队并行提取。
fn 块流调度(相机: Query<&Transform, With<Camera3d>>, mut 状态: ResMut<块流状态>) {
    let Ok(tf) = 相机.single() else {
        return;
    };
    let player = 所在块坐标([tf.translation.x, tf.translation.y, tf.translation.z], 块尺寸);
    // 收集缺失块（不在已加载 ∕ 不在提取中）＋ 距离排序（近者先提取）。
    let mut 缺失: Vec<(i32, ChunkCoord)> = Vec::new();
    for dx in -渲染半径..=渲染半径 {
        for dy in -渲染半径..=渲染半径 {
            for dz in -渲染半径..=渲染半径 {
                let c = ChunkCoord([player.0[0] + dx, player.0[1] + dy, player.0[2] + dz]);
                if !状态.已加载.contains_key(&c) && !状态.提取中.contains_key(&c) {
                    缺失.push((块距离(c, player), c));
                }
            }
        }
    }
    if 缺失.is_empty() {
        return;
    }
    缺失.sort_by_key(|(d, _)| *d);
    let pool = ComputeTaskPool::get_or_init(TaskPool::default);
    let mut 新任务数 = 0usize;
    for (_, c) in 缺失.into_iter().take(每帧提取上限) {
        let origin = [
            c.0[0] as f32 * 块尺寸,
            c.0[1] as f32 * 块尺寸,
            c.0[2] as f32 * 块尺寸,
        ];
        // 每任务就地构造密度场（三台 Perlin 构造 ≈ 微秒级；任务自持 ⇒ `Send` 无碍）。
        let task = pool.spawn(async move {
            let field = 体积密度场::new(高度基准, 密度种子);
            sample_and_extract(&field, origin, 采样维度, 体素)
        });
        状态.提取中.insert(c, task);
        新任务数 += 1;
    }
    let _ = 新任务数; // 读数走 进度日志（提取中 ∕ 累计新增）
}

/// ② 提取收割（A2）：完成任务 → `Mesh`（＋平滑法线）→ `Assets::add` → 实体 ∕ 记账；
/// 空结果只记账不生成（全空 ∕ 全实块）。
fn 提取收割(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    材质: Option<Res<地形材质>>,
    mut 状态: ResMut<块流状态>,
) {
    let Some(材质) = 材质 else { return };
    let mut 完成: Vec<ChunkCoord> = Vec::new();
    for (c, task) in 状态.提取中.iter_mut() {
        if task.is_finished() {
            完成.push(*c);
        }
    }
    for c in 完成 {
        let Some(task) = 状态.提取中.remove(&c) else { continue };
        let r = block_on(task);
        状态.累计新增 += 1;
        if r.vertices.is_empty() {
            状态.已加载.insert(c, None); // 全空 ∕ 全实块：记账不生成
            continue;
        }
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, r.vertices);
        mesh.insert_indices(Indices::U32(r.indices));
        let handle = meshes.add(mesh.with_computed_smooth_normals());
        let eid = commands
            .spawn((Mesh3d(handle), MeshMaterial3d(材质.0.clone()), Transform::default()))
            .id();
        状态.已加载.insert(c, Some(eid));
    }
}

/// ③ 卸载系统（A3）：`应卸载`（契曼 > R+1 迟滞）⇒ `despawn` ∕ 移出表（`Mesh` 句柄随实体
/// 丢弃 ⇒ bevy 资产引用计数归零 ⇒ GPU 资源释放；提取中超距的任务完成后再被本系统卸载）。
fn 卸载系统(
    mut commands: Commands,
    相机: Query<&Transform, With<Camera3d>>,
    mut 状态: ResMut<块流状态>,
) {
    let Ok(tf) = 相机.single() else { return };
    let player = 所在块坐标([tf.translation.x, tf.translation.y, tf.translation.z], 块尺寸);
    let mut 卸下: Vec<ChunkCoord> = Vec::new();
    for (c, _) in &状态.已加载 {
        if 应卸载(*c, player, 渲染半径) {
            卸下.push(*c);
        }
    }
    for c in 卸下 {
        if let Some(Some(e)) = 状态.已加载.remove(&c) {
            commands.entity(e).despawn();
        }
        状态.累计卸载 += 1;
    }
}

/// 阶段调度 + 截图触发（A5）：加载稳定 → 截图 A → 飞行 `8s` → 截图 B → 收尾。
fn 阶段调度(mut 流程: ResMut<流程>, mut 状态: ResMut<块流状态>, mut commands: Commands) {
    流程.帧 += 1;
    match 流程.阶段 {
        阶段::加载 => {
            let 稳定 = 状态.提取中.is_empty() && !状态.已加载.is_empty();
            let 超时 = 状态.起.elapsed().as_secs() > 加载兜底秒;
            if (稳定 && 流程.帧 > 60) || 超时 {
                if !流程.已存A {
                    commands
                        .spawn(Screenshot::primary_window())
                        .observe(save_to_disk(截图A路径));
                    流程.已存A = true;
                    println!(
                        "[阶段] 加载稳定（块 {}）⇒ 截图 A → {截图A路径} ⇒ 进入自动飞行",
                        状态.已加载.len()
                    );
                }
                流程.阶段 = 阶段::飞行;
                流程.阶段起帧 = 流程.帧;
            }
        }
        阶段::飞行 => {
            if 流程.帧 - 流程.阶段起帧 >= (飞行秒 * 60.0) as u32 {
                if !流程.已存B {
                    commands
                        .spawn(Screenshot::primary_window())
                        .observe(save_to_disk(截图B路径));
                    流程.已存B = true;
                    println!("[阶段] 飞行结束 ⇒ 截图 B → {截图B路径}");
                }
                流程.阶段 = 阶段::收尾;
                流程.阶段起帧 = 流程.帧;
            }
        }
        阶段::收尾 => {}
    }
}

/// 自动飞行（A5）：飞行阶段沿 `+x` 匀速平移相机（手动 `WASD` 叠加可用）。
fn 自动飞行(流程: Res<流程>, time: Res<Time>, mut 相机: Query<&mut Transform, With<Camera3d>>) {
    if 流程.阶段 != 阶段::飞行 {
        return;
    }
    if let Ok(mut tf) = 相机.single_mut() {
        tf.translation.x += 飞行速度 * time.delta_secs();
    }
}

/// 退出调度：收尾稳定 `20` 帧后写 `AppExit::Success`。
fn 退出调度(mut 状态: ResMut<块流状态>, mut 流程: ResMut<流程>, mut exit: MessageWriter<AppExit>) {
    if 流程.阶段 == 阶段::收尾 && 流程.帧 - 流程.阶段起帧 >= 20 {
        println!(
            "[退出] 累计新增 {} ∕ 累计卸载 {} ∕ 在载 {}",
            状态.累计新增,
            状态.累计卸载,
            状态.已加载.len()
        );
        exit.write(AppExit::Success);
        流程.阶段 = 阶段::加载; // 防重复写（幂等，但日志干净）
    }
}

/// 进度日志（每 120 帧）：玩家块 ∕ 已加载 ∕ 提取中 ∕ 累计新增 ∕ 累计卸载（A5 机器证据）。
fn 进度日志(
    相机: Query<&Transform, With<Camera3d>>,
    状态: Res<块流状态>,
    mut 流程: ResMut<流程>,
) {
    if 流程.帧 % 120 != 0 || 流程.帧 == 0 {
        return;
    }
    let Ok(tf) = 相机.single() else { return };
    let player = 所在块坐标([tf.translation.x, tf.translation.y, tf.translation.z], 块尺寸);
    println!(
        "[块流] 帧 {}｜玩家块 {:?}｜已加载 {}（提取中 {}）｜累计新增 {} ∕ 累计卸载 {}",
        流程.帧,
        player.0,
        状态.已加载.len(),
        状态.提取中.len(),
        状态.累计新增,
        状态.累计卸载
    );
}

/// 飞行相机（`t4` 沿用）：`WASD` 移动 ∕ 左键拖动控制朝向（叠加在自动飞行之上）。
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
    if mouse_buttons.pressed(MouseButton::Left) {
        let (yaw, pitch, _) = tf.rotation.to_euler(EulerRot::YXZ);
        let 灵敏度 = 0.0022;
        let pitch = (pitch - mouse.delta.y * 灵敏度).clamp(-1.55, 1.55);
        let yaw = yaw - mouse.delta.x * 灵敏度;
        tf.rotation = Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0);
    }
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
