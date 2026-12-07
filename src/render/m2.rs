//! `M2`（**相机与变换逐值对照**）的机器实现 —— 判据面 `docs/design/渲染自研-判据面与里程碑.md`
//! `§11.6` 的**唯一判定式**（`§2.1` 的 `M2` 行给出判据 ∕ 规模 ∕ 期望差异）。
//!
//! ## 定位（承 `src/render/mod.rs` 的现役逐字边界）
//! 本目录**只承载可计算、可失败的判据切片**；本模块**不重复定义**上游任何口径（`P-15`）：
//! * 核 → 引擎的转换 ∕ 世界变换一律引自 `crate::world_bevy`（**本模块不自己定义第二套变换**）；
//! * ★ **唯一**在本文件内落地的口径 = **判据面 `§11.6.1` 的预注册常量**（相机位姿 ∕ 投影）——
//!   它**不是新增语义**，而是判据面已登记的数值在实现侧的**逐字转写**（并**零语义**，只供探针逐值断言）。
//!
//! ## 为什么是「可判」而不再是「不可判」（`§6` `U-1`）
//! `U-1` 的登记源 = `§1.3` 的「`Camera3d` … 命中**文件数** = `0`」＋「现役渲染面 = 单一 `Camera2d`」
//! ⇒ 任何「可见」的**引擎侧**判据**当时无对象**。本模块落地的 `Camera3d` ＋ `Projection` ＋ `Transform`
//! **就是**那个「对象」⇒ 本模块落盘后 `Camera3d` 的命中文件数**不再为 `0`**（重钉读数见判据面 `§1.3` 表末）。
//! ★ **但这不构成 `M2` 的 `pass`**：判定原词只由探针 `examples/w13m2_probe.rs` 的实测读数给出。
//!
//! ## 与判据面 `§11.6` 的对应（★ 只列**名字对应**，不回写判据面）
//! | 本文件的名字 | 判据面条目 |
//! |---|---|
//! | `M2_预注册判定面规模` | `§2.0` 规模表 `M2` 行（口径 = 被逐值断言的标量数）＋ `§11.6.2` 的 `判定面（规模 6）` |
//! | `M2_项名` | `§11.6.2` 判定式里 `项1`~`项6` 的**名字**（与 `§2.1` 的 `M2` 规模括注逐字一致） |
//! | `M2_预注册常量` | `§11.6.1` **预注册常量**表（**唯一登记处**；本模块只做逐字转写） |
//! | `M2_预注册采样点` | `§11.6.2` 的「合成一致」行（预注册采样点集） |
//! | `M2_装配` | `§11.6.2` 的「前置」＋「存在性前置」（`Camera3d` 实体 ＋ 后端钉 `VULKAN`） |
//! | `逐值判定` | `§11.6.2` 的 `判定 = 前置 ∧ 存在性前置 ∧ 判定面 6/6 ∧ 合成一致` |
//!
//! ★ **运行态字段禁令（承 `§1.5`）**：本模块**不**输出任何运行态字段（时刻 ∕ 耗时 ∕ 版本 ∕ 环境）；
//! 逐值读数一律由探针印到 `stdout`。
//! ★ **不引入新的全局 `#![allow]`**：`non_snake_case` 豁免与 `m1` **同体例**，写在模块声明处（见 `mod.rs`）。

use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::render::settings::{Backends, WgpuSettings};
use bevy::window::{ExitCondition, WindowPlugin};

use crate::world_bevy::世界变换;

/// 判定面**预注册规模**（判据面 `§2.0` ∕ `§2.1` 的 `M2` 行：= 相机 ∕ 变换**被逐值断言的标量数**）。
pub const M2_预注册判定面规模: usize = 6;

/// 判定面**项名**（逐字 = `§11.6.2` 判定式里 `项1`~`项6` 的名字；★ 本表是**探针名清单**的唯一来源）。
pub const M2_项名: [&str; M2_预注册判定面规模] = [
    "fov",
    "aspect_ratio",
    "near",
    "far",
    "变换.缩放",
    "变换.平移",
];

/// **预注册投影常量** —— 判据面 `§11.6.1` 表前三项 ∕ 第 `4` 项的**逐字转写**（★ 容差 `0`）。
pub const M2_fov: f32 = 1.047_197_6;
pub const M2_aspect_ratio: f32 = 1.5;
pub const M2_near: f32 = 0.25;
pub const M2_far: f32 = 500.0;

/// **预注册相机变换常量** —— `§11.6.1` 的 `Transform.scale` ∕ `Transform.translation`（★ 容差 `0`）。
pub const M2_变换缩放: f32 = 2.5;
pub const M2_变换平移: [f32; 3] = [10.0, -4.0, 3.0];

/// `§11.6.1` 登记的 `Transform.rotation` = 单位四元数（**不作** `M2` 的逐值断言项，仅登记）。
///
/// ★ **实测（`M-18`：让编译器判）**：`Quat::from_rotation_y` **不是** `const fn`（`bevy 0.18.1`）⇒
/// 常量位置不可用（`error[E0015]`）⇒ 本项改为**函数**（值 = 单位四元数 `[0, 0, 0, 1]`，
/// 与 `Quat::from_rotation_y(0.0)` 逐位相同：`sin(0)=0`、`cos(0)=1`）。
pub fn M2_变换旋转() -> Quat {
    Quat::from_rotation_y(0.0)
}

/// **预注册世界变换常量** —— `§11.6.1` 的 `世界变换.平移` ∕ `世界变换.缩放`（与 `§2.1` 的 `M3` 行同源）。
pub const M2_世界变换平移: [f32; 3] = [10.0, -4.0, 3.0];
pub const M2_世界变换缩放: f32 = 2.5;

/// **预注册采样点集** —— `§11.6.2` 的「合成一致」行（`p` 逐分量取精确 `f32` 字面值 ⇒ 容差 `0` 可用）。
pub const M2_预注册采样点: [[f32; 3]; 3] = [[0.0, 0.0, 0.0], [1.0, 2.0, 3.0], [-2.5, 0.5, 4.0]];

/// 后端**预注册期望**（判据面 `§1.2`：钉 `VULKAN`）。
pub const M2_预注册后端: Backends = Backends::VULKAN;

/// 执行器模式 —— 探针用它把「臂」变成**运行期可失败**的结构性比较（判据面 `§11.6.3`）。
///
/// ★ **不以编译错误当对照臂**（`P-24`）：四种模式**全部**是运行期变异 ∕ 未变异。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum M2执行模式 {
    /// `C0` 控制臂（未变异，必绿）。
    控制,
    /// `A1` `aspect-drift`：把**窗口形状**由 `960 × 640` 改为 `959 × 639` ⇒ 引擎**派生**的
    /// `aspect_ratio` = `1.5007824897766113 ≠ 1.5` ⇒ **项2** 必红（其余 `5` 项仍相同）。
    ///
    /// ★ **实测订正**：初版设计为「`Startup` 里钉 `aspect_ratio = 1.5 + 1e-3`」——**不可观测**
    /// （引擎对新增相机必调 `Projection::update(视口宽, 视口高)` ⇒ 钉的字面值被覆盖）⇒ 该臂曾 `exit 4`。
    /// ⇒ 漂移点改到**唯一可观测来源**（视口形状）；★ `§11.6.1` 的预注册值**一字未改**。
    Aspect漂移,
    /// `A2` `camera2d`：不落地 `Camera3d`（换成 `Camera2d`）⇒ **存在性前置**必红。
    Camera2d,
    /// `A3` `backends-all`：把后端由 `VULKAN` 换成 `Backends::all()` ⇒ **前置**必红。
    后端All,
}

impl M2执行模式 {
    /// 逐字臂名（与判据面 `§11.6.3` 的 `#` 列一一对应）。
    pub fn 臂名(self) -> &'static str {
        match self {
            M2执行模式::控制 => "control",
            M2执行模式::Aspect漂移 => "aspect-drift",
            M2执行模式::Camera2d => "camera2d",
            M2执行模式::后端All => "backends-all",
        }
    }
    /// 由环境变量 `W13M2_ARM` 选臂（**逐臂一进程**；未设 ⇒ `control`）。
    pub fn 由环境() -> Self {
        match std::env::var("W13M2_ARM").unwrap_or_default().as_str() {
            "aspect-drift" => M2执行模式::Aspect漂移,
            "camera2d" => M2执行模式::Camera2d,
            "backends-all" => M2执行模式::后端All,
            _ => M2执行模式::控制,
        }
    }
    /// 本模式**实际装配**的投影（★ `§11.6.1` 的四个字面值；`aspect_ratio` 在引擎侧**由视口派生**）。
    pub fn 实际投影(self) -> M2投影实读 {
        M2投影实读 {
            fov: M2_fov,
            aspect_ratio: M2_aspect_ratio,
            near: M2_near,
            far: M2_far,
        }
    }
    /// 本模式**实际装配**的窗口尺寸 —— ★ **它是 `aspect_ratio` 的唯一可观测来源**。
    ///
    /// ★★ **实测（`M-18`／`P-24`；见 `§11.6.3` `A1` 行的现役订正）**：
    /// `bevy 0.18.1` 的 `bevy_render::camera::update_camera_projection` 对**新增相机**会调
    /// `Projection::update(逻辑视口宽, 逻辑视口高)` ⇒ `aspect_ratio` **必然被覆盖为视口宽高比**。
    /// ⇒ `Startup` 里钉 `aspect_ratio = 1.5 + ε` 是**不可观测的**（`A1` 初版的漂移点被引擎改写 ⇒
    /// 该臂**永不红**，`exit 4`）。
    /// ⇒ 现役 `A1` 的漂移点改为**视口形状本身**：请求 `959 × 639` ⇒（本机缩放因子 `1.5`）物理
    /// `1439 × 959` ⇒ 派生比 = `1.5005214`（实测）；控制臂请求 `960 × 640` ⇒ 物理 `1440 × 960`
    /// ⇒ 派生比 **逐位等于** `1.5`（实测）。
    /// ★ 判据面 `§11.6.1` 的**预注册值一字未改**（`P-16`／`P-20`）。
    pub fn 窗口尺寸(self) -> (u32, u32) {
        match self {
            M2执行模式::Aspect漂移 => (959, 639),
            _ => (960, 640),
        }
    }
    /// 本模式**实际装配**的后端（★ 只 `backends-all` 变异）。
    pub fn 实际后端(self) -> Backends {
        match self {
            M2执行模式::后端All => Backends::all(),
            _ => M2_预注册后端,
        }
    }
    /// 本模式是否落地 `Camera3d`（★ `camera2d` 臂不落地 ⇒ 存在性前置必红）。
    pub fn 落地3d(self) -> bool {
        self != M2执行模式::Camera2d
    }
}

/// 投影**实读**（探针从 ECS 读回的值 —— 而不是直接引常量；★ 这是「引擎侧对象」的口径）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct M2投影实读 {
    pub fov: f32,
    pub aspect_ratio: f32,
    pub near: f32,
    pub far: f32,
}

/// 相机变换**实读**（同上：自 `Transform` 组件读回）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct M2变换实读 {
    pub 缩放: f32,
    pub 平移: [f32; 3],
}

/// 判定项读数（`名字, 实测, 预注册, 是否相同`）—— ★ 名字取自 [`M2_项名`]（**不另立第二套清单**）。
pub type M2项读数 = (&'static str, String, String, bool);

/// 判定槽 —— 探针把实读值填进来，本函数给出**逐值相同项数**与**不同项的逐字清单**。
#[derive(Clone, Debug)]
pub struct M2判定槽 {
    pub 存在Camera3d实体数: usize,
    pub 实读后端: Backends,
    pub 投影: M2投影实读,
    pub 变换: M2变换实读,
    pub 世界变换实读_缩放: f32,
    pub 世界变换实读_平移: [f32; 3],
}

/// `M2` 的**逐值判定**（判据面 `§11.6.2` 的 `判定面 6/6` ＋ `合成一致`）。
///
/// ★ **自足**：全部期望值取自本模块的**预注册常量**（即 `§11.6.1` 的转写）⇒ 判据**能真红**。
/// ★ **规模常报**：`规模 == 0` ⇒ `响亮失败`；`规模 < 6` ⇒ 响亮失败并**逐字点名消失项**（由探针印）。
pub fn 逐值判定(槽: &M2判定槽) -> Vec<M2项读数> {
    let 期望 = 执行期望();
    vec![
        (M2_项名[0], 格式(槽.投影.fov), 格式(期望.投影.fov), 槽.投影.fov == 期望.投影.fov),
        (
            M2_项名[1],
            格式(槽.投影.aspect_ratio),
            格式(期望.投影.aspect_ratio),
            槽.投影.aspect_ratio == 期望.投影.aspect_ratio,
        ),
        (M2_项名[2], 格式(槽.投影.near), 格式(期望.投影.near), 槽.投影.near == 期望.投影.near),
        (M2_项名[3], 格式(槽.投影.far), 格式(期望.投影.far), 槽.投影.far == 期望.投影.far),
        (
            M2_项名[4],
            格式(槽.变换.缩放),
            格式(期望.变换.缩放),
            槽.变换.缩放 == 期望.变换.缩放,
        ),
        (
            M2_项名[5],
            格式三元(槽.变换.平移),
            格式三元(期望.变换.平移),
            槽.变换.平移[0] == 期望.变换.平移[0]
                && 槽.变换.平移[1] == 期望.变换.平移[1]
                && 槽.变换.平移[2] == 期望.变换.平移[2],
        ),
    ]
}

/// 期望值集合（**只**由预注册常量构成）。
#[derive(Clone, Copy, Debug)]
pub struct M2期望 {
    pub 投影: M2投影实读,
    pub 变换: M2变换实读,
}

/// 预注册期望（`§11.6.1` 的转写）。
pub fn 执行期望() -> M2期望 {
    M2期望 {
        投影: M2投影实读 {
            fov: M2_fov,
            aspect_ratio: M2_aspect_ratio,
            near: M2_near,
            far: M2_far,
        },
        变换: M2变换实读 {
            缩放: M2_变换缩放,
            平移: M2_变换平移,
        },
    }
}

/// 探针**仪器面**的变异器（`P-24` 判别力对照）：把逐值读数按 `变体` 修剪。
///
/// * `变体 = None` ⇒ **原样返回**（判定面与 `§11.6.2` 一字不差）；
/// * `变体 = "scale-drop"` ⇒ 丢**末 `1` 项** ⇒ 规模 `5 ≠ 6`（专测 `P-23` 规模判据**非恒真**）；
/// * `变体 = "name-drop-first"` ⇒ 把**首项**名改成 `"fov_改名"`（值不变）⇒ 名清单必不符
///   （★ 与 `scale-drop` 同规模、**只有名字变** ⇒ 专测**名清单**判据**非恒真**）。
///
/// ★ **不进判据面**：判据面 `§11.6.3` 的表内只有 `A1`~`A3` ∩ `C0`；本函数只服务探针的仪器面。
pub fn 修剪项(mut 读数: Vec<M2项读数>, 变体: Option<&str>) -> Vec<M2项读数> {
    match 变体 {
        Some("scale-drop") => {
            读数.pop();
            读数
        }
        Some("name-drop-first") => {
            if let Some(首) = 读数.first_mut() {
                首.0 = "fov_改名";
            }
            读数
        }
        _ => 读数,
    }
}

/// **合成一致**判据（`§11.6.2` 的「合成一致」行）：世界变换对位置的作用 = `p × 缩放 ＋ 平移`。
/// ★ **不复用** `world_bevy` 的私有 `作用于位置`（它非 `pub`）⇒ 本函数是**自写实现**，
/// 口径**逐字**取自 `src/world_bevy.rs` 的 `作用于位置`：`p[k] * 缩放 + 平移[k]`（`k = 0,1,2`）。
/// ★ 与 `world_bevy` 的一致性由**探针**用 `crate::world_bevy::转换` 的**实测产物**交叉验证（不靠本注释断言）。
pub fn 合成位置(缩放: f32, 平移: [f32; 3], p: [f32; 3]) -> [f32; 3] {
    [
        p[0] * 缩放 + 平移[0],
        p[1] * 缩放 + 平移[1],
        p[2] * 缩放 + 平移[2],
    ]
}

/// `f32` 的**十进制字面量**（判据面 `§11.6.1` 的口径 = `f32` 字面值 ⇒ 用 `{:?}` 打印最忠实）。
fn 格式(v: f32) -> String {
    format!("{v:?}")
}

/// 三元组的逐分量格式。
fn 格式三元(v: [f32; 3]) -> String {
    format!("[{:?}, {:?}, {:?}]", v[0], v[1], v[2])
}

/// 装配 `M2` 最小切片（`§11.6.2` 的**前置**：`App` 装配 ＋ 后端钉 `VULKAN`）。
///
/// ★ **不涉及** `Camera2d` ∕ bevy_ui ∕ egui 的任何改动（判据面 `§1.3` 的「同载」事实**不受本模块影响**）。
/// ★ **有界**：`ExitCondition::DontExit`（由探针的固定帧数上限退出；**禁 `loop`**）。
pub fn M2_装配(app: &mut App, 模式: M2执行模式) {
    let 投影 = 模式.实际投影();
    let (宽, 高) = 模式.窗口尺寸();
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "M2 探针（相机与变换逐值对照）".to_string(),
                    // ★★ **实测订正（`M-18`：让编译器 ∕ 引擎判）**：`bevy 0.18.1` 的
                    //   `bevy_render::camera::update_camera_projection` 对**新增相机**会调
                    //   `Projection::update(逻辑视口宽, 逻辑视口高)` ⇒ `aspect_ratio` 的落地值
                    //   = **窗口逻辑宽高比**（`Startup` 里钉的字面值会被覆盖）。
                    //   ⇒ 尺寸由 `模式.窗口尺寸()` 给出：控制臂 `960 × 640`（物理 `1440 × 960`，比 = **精确** `1.5`）；
                    //   `A1` 臂 `959 × 639`（物理 `1439 × 959`，比 = `1.5005214`）⇒ **该项能真红**（判据**非恒真**）。
                    resolution: bevy::window::WindowResolution::new(宽, 高),
                    ..default()
                }),
                exit_condition: ExitCondition::DontExit,
                ..default()
            })
            .set(RenderPlugin {
                render_creation: WgpuSettings {
                    backends: Some(模式.实际后端()),
                    ..default()
                }
                .into(),
                ..default()
            }),
    );
    app.insert_resource(M2投影实读_资源(投影));
    if 模式.落地3d() {
        app.add_systems(Startup, 落地相机3d);
    } else {
        app.add_systems(Startup, 落地相机2d);
    }
}

/// 把预注册投影值传进 `Startup`（★ 资源只承载**预注册常量**，无运行态字段）。
#[derive(Resource, Clone, Copy, Debug)]
pub struct M2投影实读_资源(pub M2投影实读);

/// `Startup`：落地 `Camera3d` ＋ `Projection::Perspective` ＋ `Transform`（值 = 预注册常量）。
pub fn 落地相机3d(mut commands: Commands, 投影: Res<M2投影实读_资源>) {
    commands.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: 投影.0.fov,
            aspect_ratio: 投影.0.aspect_ratio,
            near: 投影.0.near,
            far: 投影.0.far,
            // ★ 本字段**不是**判定面项：`bevy 0.18.1` 的 `PerspectiveProjection` 为**必填**字段；
            //   其 `Default` 取 `vec4(0.0, 0.0, -1.0, -near)` ⇒ 此处按 `near` 逐字对齐默认语义。
            near_clip_plane: vec4(0.0, 0.0, -1.0, -M2_near),
        }),
        Transform {
            translation: Vec3::new(M2_变换平移[0], M2_变换平移[1], M2_变换平移[2]),
            rotation: M2_变换旋转(),
            scale: Vec3::splat(M2_变换缩放),
        },
    ));
    // ★ 本切片**不需要**光源：`§11.6.2` 的判定式只断言「相机 ∕ 变换的标量」与「合成一致」；
    //   ★ 判据面「光源（若判定式要求）」⇒ **判定式未要求** ⇒ 不加（少一个非判定项，即少一处可漂移面）。
}

/// `Startup`（`A2` 臂）：**不**落地 `Camera3d`，改落地 `Camera2d` ⇒ 存在性前置必红。
pub fn 落地相机2d(mut commands: Commands, 投影: Res<M2投影实读_资源>) {
    commands.spawn((
        Camera2d,
        Projection::Perspective(PerspectiveProjection {
            fov: 投影.0.fov,
            aspect_ratio: 投影.0.aspect_ratio,
            near: 投影.0.near,
            far: 投影.0.far,
            // ★ 同 `落地相机3d`：`A2` 臂**只在相机类型**上漂移，其余值保持预注册。
            near_clip_plane: vec4(0.0, 0.0, -1.0, -M2_near),
        }),
        Transform::from_translation(Vec3::new(
             M2_变换平移[0],
            M2_变换平移[1],
            M2_变换平移[2],
        ))
        .with_scale(Vec3::splat(M2_变换缩放)),
    ));
}

/// 供探针交叉验证用：`世界变换` 的预注册实例（引自 `crate::world_bevy`，**不重复定义**）。
pub fn 预注册世界变换() -> 世界变换 {
    世界变换::新建(M2_世界变换平移, M2_世界变换缩放)
}
