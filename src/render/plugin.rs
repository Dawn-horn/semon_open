//! 渲染插件（② Bevy 移植 · 步骤 B2 骨架 → **B4 ∕ 核心 ④ Bevy 集成**；波次 13 续做新队 `t16`→`t24`）。
//!
//! ★ **`t24`（核心 ④）追加注册（派单 §一 逐字）**：
//!   ① `NoiseDensity` 资源（经 `密度参数` 资源在任务内构建 —— `NoiseDensity` 未派生 `Clone`，
//!      且 `density.rs` 在本单 `outOfScope` ⇒ 以参数资源 ∕ 任务内构建替代克隆）；
//!   ② **分块提取系统**（`分块提取系统`：把 `待提取队列` 中的块 **`ComputeTaskPool::get_or_init().spawn()`
//!      到 `worker thread` 并行提取** ⇒ `A2` 多线程）；
//!   ③ **`Mesh` 上传系统**（`Mesh上传系统`：轮询完成任务 ⇒ 主线程转 `bevy::Mesh` ∕ `Assets::add` ∕ 生成实体）。
//! ★ **历史（`P-20`，下文 B2 段逐字保留）**：`build()` 曾只做空注册（占位系统 `B2_占位`）——
//!   该占位**保留**（`M1`~`M5` 的 `System` 仍属后续里程碑），本单追加的是**分块管线三系统**。
//! ★ **门控**：经 `mod.rs` 的 `#[cfg(feature = "client")]` 注册（与 `render` 目录既有门控一致）；
//!   **不改** `m1~m5` ∕ `chunk.rs` ∕ `density.rs` ∕ `surface_nets.rs` ∕ `Cargo.toml`。
//! ★ `RenderPlugin` 目前**未被任何处装配**（探针仍用 `DefaultPlugins` 自装配）⇒ 系统在装配前零运行时影响。

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, Mesh, PrimitiveTopology};
use bevy::prelude::*;
use bevy::tasks::{block_on, ComputeTaskPool, Task, TaskPool};

use crate::render::chunk::{self, ChunkCoord, ChunkMesh, Lod};
use crate::render::density::NoiseDensity;
use crate::render::surface_nets::SurfaceNetsResult;

/// 块世界尺寸（`32 cell × 0.25` 体素 ⇒ `8.0` 世界单位；★ 骨架常量，调用侧可改经 `请求提取`）。
const CHUNK_WORLD_SIZE: f32 = 8.0;

/// 密度参数资源（`NoiseDensity` 的构建参数；★ `NoiseDensity` 未派生 `Clone` ⇒ 任务内按参数构建）。
#[derive(Resource, Clone, Debug)]
pub struct 密度参数 {
    pub frequency: f32,
    pub amplitude: f32,
    pub octaves: u32,
    pub bias: f32,
    pub seed: u64,
}

impl Default for 密度参数 {
    fn default() -> Self {
        Self { frequency: 0.15, amplitude: 3.0, octaves: 3, bias: 0.0, seed: 42 }
    }
}

/// 待提取块队列（调用侧经 `请求提取` 填充）。
#[derive(Resource, Default)]
pub struct 待提取队列 {
    pub 块: Vec<ChunkCoord>,
}

/// 已 `spawn` 到 `ComputeTaskPool` 的提取任务（等待主线程收割）。
#[derive(Resource, Default)]
pub struct 提取任务队列 {
    pub 任务: Vec<(ChunkCoord, Task<ChunkMesh>)>,
}

/// 已完成上传的块（信息资源）。
#[derive(Resource, Default)]
pub struct 已提取块 {
    pub 坐标: Vec<ChunkCoord>,
}

/// 请求提取一批块（追加进 `待提取队列`；★ 重复请求由上传侧经 `已提取块` 去重前的调用侧责任）。
pub fn 请求提取(队列: &mut 待提取队列, 块: &[ChunkCoord]) {
    队列.块.extend_from_slice(块);
}

/// 渲染插件（`② 渲染自研线` 的 Bevy 装配入口）。
///
/// ★ 命名 = 派单 §〇 逐字（`RenderPlugin`；与 `bevy::render::RenderPlugin` **同名不同物** ——
/// 本件是**自研装配骨架**，不遮蔽上游 ⇒ 探针等调用侧用 `semon::render::RenderPlugin` 全路径引用）。
pub struct RenderPlugin;

/// ★ **占位系统**（B2；零副作用）—— `M1`~`M5` 的 `System` 占位本体：函数体为空 ⇒ 零运行时影响；
/// 后续逐里程碑（B3+）在此处替换 ∕ 追加真正的系统。
fn B2_占位() {}

/// ★ **分块提取系统**（核心 ④）：把 `待提取队列` 中的块 **spawn 到 `ComputeTaskPool`** 并行提取
/// （`worker thread` 上构建 `NoiseDensity` ∕ 采样 ∕ `surface_nets::extract` ⇒ 主线程零提取开销）。
fn 分块提取系统(
    密度: Res<密度参数>,
    mut 待提取: ResMut<待提取队列>,
    mut 任务: ResMut<提取任务队列>,
) {
    if 待提取.块.is_empty() {
        return;
    }
    let pool = ComputeTaskPool::get_or_init(TaskPool::default);
    let 参数 = 密度.clone();
    for coord in 待提取.块.drain(..) {
        let 参数 = 参数.clone();
        任务.任务.push((coord, pool.spawn(async move {
            let field = NoiseDensity::new(参数.frequency, 参数.amplitude, 参数.octaves, 参数.bias, 参数.seed);
            chunk::extract_chunk(&field, coord, CHUNK_WORLD_SIZE)
        })));
    }
}

/// ★ **`Mesh` 上传系统**（核心 ④；主线程）：收割**已完成**的提取任务 ⇒ 转 `bevy::Mesh` ⇒
/// `Assets::add` ＋ 生成 `Mesh3d` 实体；未完成任务保留到下一帧（★ 主线程不做提取计算）。
fn Mesh上传系统(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut 任务: ResMut<提取任务队列>,
    mut 已提取: ResMut<已提取块>,
) {
    if 任务.任务.is_empty() {
        return;
    }
    let mut 未完成 = Vec::new();
    for (coord, task) in 任务.任务.drain(..) {
        if task.is_finished() {
            let ChunkMesh { result, .. } = block_on(task);
            let handle = meshes.add(转bevy网格(result));
            commands.spawn((Mesh3d(handle), Transform::default()));
            已提取.坐标.push(coord);
        } else {
            未完成.push((coord, task));
        }
    }
    任务.任务 = 未完成;
}

/// `SurfaceNetsResult` → `bevy::Mesh`（三角形列表 ∕ `POSITION` ∕ `U32` 索引）。
fn 转bevy网格(r: SurfaceNetsResult) -> Mesh {
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, r.vertices);
    mesh.insert_indices(Indices::U32(r.indices));
    mesh
}

impl Plugin for RenderPlugin {
    fn build(&self, app: &mut App) {
        // ★ B2 骨架：`M1`~`M5` 的 `System` **占位**注册。
        //   ★ **派单字面 `app.add_systems(Update, ())` 不可编译**（bevy 0.18.1：空元组不实现
        //   system-configuration trait，`error[E0277]`，编译器裁定 `M-18`）⇒ 保持语义（**空注册 ∕
        //   零运行时影响 ∕ 占位**）改为注册**具名空系统** `B2_占位`（零副作用 ⇒ 语义等价）；
        //   后续逐里程碑（B3+）在此替换 ∕ 追加。
        // ★ `t24`（核心 ④）：追加 **① 密度资源 ② 并行分块提取系统 ③ `Mesh` 上传系统**（`chain` 定序：
        //   提取 ⇒ 上传；`B2_占位` 保持在前）。
        app.insert_resource(密度参数::default())
            .insert_resource(待提取队列::default())
            .insert_resource(提取任务队列::default())
            .insert_resource(已提取块::default())
            .add_systems(Update, (B2_占位, 分块提取系统, Mesh上传系统).chain());
    }
}
