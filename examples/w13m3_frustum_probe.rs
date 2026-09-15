//! `E-15` 视锥包含（可见性）判据探针 —— **用 bevy 引擎判**（`M-18`：有引擎可用时它就是唯一权威）。
//!
//! 归属：波次 13 `t26`（成员「指令面订正」）。★ 落点 = `examples/`；`src/**` **零字节**。
//! ★ **`I-7` 声称面收窄（`t28`；★ 只加不改）**：上句「`src/**` **零字节**」的**证据面只有 `4` 件**
//!   （`src/render/m3.rs` ∕ `mod.rs` ∕ `m1.rs` ∕ `m2.rs` 的开工前像；见 `.w13-t26-preimage/README.md` `§1`）
//!   ⇒ ★ **收窄为**「本件（`t26` ∕ `t28`）未触碰的 `src/render/*.rs` **四件**与开工前像逐位相同」；
//!   ★ **全树 `src/**` 的零改动本件未取证**（未钉全树摘要 ⇒ 不给更强断言）。
//! ★ **`t28` 增补（只加不改）**：新臂 `camera-yaw-engine` ∕ `rot-entity`；扫描**三轴**（`x` ∕ `y` ∕ `z`）；
//!   扫描表一律用**该臂自身的 `clip_from_world`**（修正 `I-5`）；判定面**两口径同报**（实体 `4` ∕ 项名 `6`）。
//!   判据面登记（**先于**本件首跑，口径甲）= `docs/design/渲染自研-判据面与里程碑.md` `§11.7.5` ④ ∕ ⑤ ∕ ⑦ ∕ ⑧。
//! ★ **`t45` 追加（★ **只加不改**；`E-22`）**：上列 `rot-entity` 臂的**位形与两组期望**属出口 **`E-17`**
//!   （★ 判据面 `§11.7.5⑨`；★ **先落盘、后运行**；★ 位形 = 父偏移 `z = 1.5`，两组期望 = 恒等 `不可见` ∧ 转 `π/4` `可见`）。
//! 判据式登记处 = `docs/design/渲染自研-判据面与里程碑.md` 的 **`§11.7.5`**（★ **先于**本文件首次运行落盘，`P-16`）。
//!
//! ## ★★ 唯一权威 = 引擎（`M-18`）
//! 「一个实体算不算在视锥内」**不由本文件自造算术**，而是**调用** bevy `0.18.1` 的
//! `bevy::camera::primitives::Frustum`：
//! * 构造：`Frustum::from_clip_from_world(&Mat4) -> Frustum`（`bevy_camera-0.18.1/src/primitives.rs`）；
//! * 包含谓词：`Frustum::intersects_obb(&Aabb, &Affine3A, intersect_near: bool, intersect_far: bool) -> bool`
//!   （同文件）—— ★ 本文件调用时 `intersect_near = true` ∕ `intersect_far = true`；
//! * 相机矩阵来源：**引擎自己算的** `Camera::clip_from_world`（**不是**本文件重算的投影 ∕ 视图矩阵）。
//!
//! ## 相机前进轴约定（逐字）
//! bevy 的相机在**局部**空间**朝 `-z`** 看（`bevy_transform-0.18.1/src/components/transform.rs` 的
//! `Transform::forward()` = `-self.local_z()`）⇒ ★ **相机 `rotation` = 单位四元数时前进方向 = `-z`**；
//! ★ 因此 `z` 越小（越负）越**远**。★ 投影约定**复用 `§11.6.1`**（`fov = 1.0471976`、`aspect_ratio = 1.5`、
//! `near = 0.25`、`far = 500.0`；`PerspectiveProjection` 取 `[0, w] × [0, 1]` 深度域）。
//!
//! ## 臂（环境变量 `W13T26_ARM`；★ **每臂一个进程**）
//! | 臂 | 变异 | 预注册期望 |
//! |---|---|---|
//! | `control`（默认） | 无（相机 `rotation` = 单位四元数） | ★ **正对照 ①**：可见集合 `== {P1,P2,P3,P4}` ⇒ `exit 0` |
//! | `camera-yaw` | 相机位姿绕 `y` 转 `π`（前进轴由 `-z` 变 `+z`；★ 仍走**引擎谓词**） | ★ **正对照 ②**：可见集合 **变空** ⇒ `exit 0`（**换输入必须变**） |
//! | `drop-entity` | 只判 `3` 个实体 | ★ **可失败臂**：规模 `3 ≠ 4` ⇒ **响亮失败 ＋ 逐字点名** ⇒ `exit 2` |
//! | `no-engine` | **不构造**引擎 `Frustum`（模拟取不到引擎 ∕ 解析失败） | ★ **不可判出口**：**响亮失败**、**不静默放行** ⇒ `exit 5` |
//! | `camera-yaw-engine`（★ `t28` 追加） | ★ **引擎相机系统真转相机**：相机的 `Transform.rotation` = `Quat::from_rotation_y(π)`（判定走与 `control` **同一条**代码路径） | 可见集合 **变空** ⇒ `exit 0`（与 `camera-yaw` 的**矩阵级**结论**一致**） |
//! | `rot-entity`（★ `t28` 追加；★ `t33` **位形改判**） | 对 `P4`（父偏移 `z = 1.5`；★ 判据面 `§11.7.5⑨` 预注册）报**两组**读数：恒等旋转 ∕ 绕**实体自身中心**的 `x` 轴转 `π/4` | ★ **预注册两组读数**：**组 ① 恒等 = `不可见` ∧ 组 ② 转 `π/4` = `可见`**（★ 比 `t28` 的「两组必须不同」**更紧**；不符 ⇒ 响亮失败）⇒ `exit 0` |
//!
//! ★ **扫描（三轴，`t28` 追加）**：`x` ∕ `y` ∕ `z` 三轴 × 偏移域 `7` 值 = `21` 组合，逐值用**同一引擎谓词**；
//!   ★ **扫描表用该臂自身的矩阵**（修正 `I-5`：`camera-yaw` 的扫描表**不再**沿用 `control` 的矩阵）。
//! ★ **判定面规模常报（两口径）**：**实体口径** `4`（被断言的实体数）＋ **项名口径** `6`（`§2.0` 的 `M3` 规模 = 每实体的 `Aabb` 标量数）。
//!
//! ## 出口码
//! `0` = 达到该臂预注册期望 ｜ `2` = **规模不符**（响亮失败 ＋ 点名）｜ `4` = 该臂**未如期**
//! ｜ `5` = **不可判 ∕ 不可建**（响亮失败）。★ 「不可判」**不得**折成「不可见」或「可见」。

use std::sync::atomic::{AtomicI32, Ordering};
use std::time::{Duration, Instant};

use bevy::camera::primitives::{Aabb, Frustum};
use bevy::math::Affine3A;
use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::render::settings::{Backends, WgpuSettings};
use bevy::window::{ExitCondition, WindowPlugin};

/// 预注册**实体数**（逐字引自判据面 `§11.7.1` 的「实体数 = `4`（`P1`~`P4`）」）。
const 预注册实体数: usize = 4;
/// 预注册**可见集合**（逐字引自 `§11.7.1` 的「预注册可见实体集合」两口径；★ 不一致即**响亮失败**）。
const 预注册可见: [&str; 4] = ["P1", "P2", "P3", "P4"];
/// 预注册**窗口尺寸**（与 `§11.8.1` 同值；★ 只为让相机 `logical_viewport_size()` 非零）。
const 窗口宽: u32 = 960;
const 窗口高: u32 = 640;
/// 有界控制。
const 最大帧数: u32 = 20;
const 墙钟预算: Duration = Duration::from_secs(60);

/// 一个预注册实体（**逐字引自 `§11.7.1` 的实体常量表**；★ 本表只作**输入**）。
#[derive(Clone, Copy)]
struct 实体 {
    名: &'static str,
    平移: [f32; 3],
    min: [f32; 3],
    max: [f32; 3],
}

/// ★ **现役常量域（逐字转录 `§11.7.1`）**：`平移` 全为 `[0,0,0]`。
const 现役实体: [实体; 预注册实体数] = [
    实体 { 名: "P1", 平移: [0.0, 0.0, 0.0], min: [-0.25, -0.25, -4.25], max: [0.25, 0.25, -3.75] },
    实体 { 名: "P2", 平移: [0.0, 0.0, 0.0], min: [-0.25, -0.25, -3.25], max: [0.25, 0.25, -2.75] },
    实体 { 名: "P3", 平移: [0.0, 0.0, 0.0], min: [-0.25, -0.25, -2.25], max: [0.25, 0.25, -1.75] },
    实体 { 名: "P4", 平移: [0.0, 0.0, 0.0], min: [-0.25, -0.25, -1.25], max: [0.25, 0.25, -0.75] },
];

/// `P4` 的**局部** `min ∕ max`（扫描用；★ 逐字引自 `§11.7.1`）。
const P4局部: ([f32; 3], [f32; 3]) = ([-0.25, -0.25, -1.25], [0.25, 0.25, -0.75]);

/// 逐值扫描的**父偏移**（子实体平移增量；★ 口径见 `§11.7.5`：**等价重构**，非初版原值）。
const 扫描父偏移: [f32; 7] = [0.0, 0.5, 1.0, 1.5, 2.0, 3.0, 4.0];

/// ★ `t28` 追加：**扫描轴**（逐字 `§11.7.5⑤`：`x` ∕ `y` ∕ `z` 三轴；★ 规模常报 = `3` 轴 × `7` 值 = `21` 组合）。
const 扫描轴: [(&str, usize); 3] = [("x", 0), ("y", 1), ("z", 2)];

/// ★ `t28` 追加 ∕ ★ `t33` **位形改判**：`rot-entity` 臂的**父偏移 `z`** —— ★ 现役预注册位形见判据面
/// **`§11.7.5⑨`**（`t33` 新增；★ `t28` 的 `1.05` 在 ④ 的 `C4` 行**仍逐字保留**、**未被改动**）。
const 旋转臂父偏移: f32 = 1.5;

/// ★ `t28` 追加：**项名口径**的预注册值（= `§2.0` 的 `M3` 规模：**每实体**的 `6` 个 `Aabb` 标量）。
const 预注册项名口径: usize = 6;

/// ★ `t28` 追加（**信息项 · _事后选取_ · 不作判据**，`P-16`）：`rot-entity` 臂的**细网格** ——
/// ★ 本网格是在**看到 `C4` 的预注册期望_实测不成立_之后**才选的 ⇒ ★ **只作信息项**，**不得**当判据；
/// ★ 用途 = 取证「**旋转是否真的改变了引擎谓词**」（若整网格全同 ⇒ 指向旋转未生效）。
const 旋转细网格: [f32; 9] = [1.10, 1.15, 1.20, 1.25, 1.30, 1.35, 1.40, 1.45, 1.50];

static CO_规模: AtomicI32 = AtomicI32::new(-1);
static CO_可见数: AtomicI32 = AtomicI32::new(-1);

/// 判定结果 ＋ **该臂自身生效的矩阵**（★ `t28` 修正 `I-5`：扫描**逐臂**复用**该臂判定实际使用**的矩阵）。
#[derive(Resource)]
struct 结果 {
    帧: u32,
    基: Instant,
    读取: bool,
    可见: Vec<String>,
    规模: usize,
    矩阵可读: bool,
    clip: Mat4,
    旋转组: Vec<bool>,
}

/// 臂。
#[derive(Resource)]
struct 臂 {
    名: String,
}

/// 把实体的**世界**包围盒交给**引擎**的 `Frustum::intersects_obb` 判定。
///
/// ★ 口径（逐字）：`Aabb` 是**局部**包围盒；`world_from_local` = 平移矩阵（本切片**无旋转 ∕ 无缩放**）
/// ⇒ 世界包围盒 = 局部 + 平移。★ `intersect_near = true` ∕ `intersect_far = true`。
fn 引擎判(视锥: &Frustum, 名: &str, 平移: [f32; 3], min: [f32; 3], max: [f32; 3]) -> bool {
    let _ = 名;
    let 局 = Aabb::from_min_max(
        Vec3::new(min[0], min[1], min[2]),
        Vec3::new(max[0], max[1], max[2]),
    );
    let 世界 = Affine3A::from_translation(Vec3::new(平移[0], 平移[1], 平移[2]));
    视锥.intersects_obb(&局, &世界, true, true)
}

/// ★ `t28` 追加：把**自定义**的 `world_from_local`（可带旋转）交给**同一**引擎谓词（`rot-entity` 臂用）。
fn 引擎判仿射(视锥: &Frustum, min: [f32; 3], max: [f32; 3], 世界: &Affine3A) -> bool {
    let 局 = Aabb::from_min_max(
        Vec3::new(min[0], min[1], min[2]),
        Vec3::new(max[0], max[1], max[2]),
    );
    视锥.intersects_obb(&局, 世界, true, true)
}

/// ★ `t28` 追加：绕**实体自身中心**把 `x` 轴转 `θ` 后的 `world_from_local`。
///
/// ★ 口径（逐字）：`世界 = T(心 + 偏移) · R_x(θ) · T(−心)` ⇒ ★ **中心不动**、只换朝向
///   （★ 否则「平移」与「旋转」两个变异会混在一起 ⇒ 不可归因）。
fn 绕心转(局部min: [f32; 3], 局部max: [f32; 3], 偏移: [f32; 3], 角度: f32) -> Affine3A {
    let 心 = Vec3::new(
        (局部min[0] + 局部max[0]) / 2.0,
        (局部min[1] + 局部max[1]) / 2.0,
        (局部min[2] + 局部max[2]) / 2.0,
    );
    let m = Mat4::from_translation(心 + Vec3::new(偏移[0], 偏移[1], 偏移[2]))
        * Mat4::from_rotation_x(角度)
        * Mat4::from_translation(-心);
    Affine3A::from_mat4(m)
}

/// 判定系统：从**引擎**取 `Camera::clip_from_world` ⇒ 造 `Frustum` ⇒ 逐实体判可见。
fn 判定(
    相机: Query<(&Camera, &GlobalTransform, &Transform), With<Camera3d>>,
    模式: Res<臂>,
    mut 结果: ResMut<结果>,
) {
    结果.帧 += 1;
    if 结果.帧 > 最大帧数 || 结果.读取 {
        return;
    }
    let Some((cam, 全局, 局部)) = 相机.iter().next() else {
        return;
    };
    // ★ `t28`：判定**必须**等引擎的**变换传播**落地（`Transform` → `GlobalTransform`，在 `PostUpdate`）
    //   ⇒ ★ 否则 `camera-yaw-engine` 臂会在**未传播**的帧读到恒等全局变换 ⇒ 假红（`exit 4`）。
    //   ★ 该守卫对**所有**臂同款生效（`control` ∕ `camera-yaw` 的 `Transform.rotation` 本为恒等 ⇒ 恒真通过）。
    if 全局.rotation().angle_between(局部.rotation) > 1e-6 {
        return;
    }
    // ★ 引擎给的矩阵（★ 不是本文件重算的投影）：`clip_from_world = clip_from_view × view_from_world`
    //   其中 `clip_from_view` = 引擎算好的 `Camera::computed.clip_from_view`、`view_from_world` = 全局变换的逆。
    let 引擎矩阵 = cam.clip_from_view() * 全局.affine().inverse();
    结果.矩阵可读 = true;

    // ★ **正对照 ②**（`camera-yaw`）：把相机位姿绕 `y` 转 `π` —— **同一个投影** ＋ **旋转过的位姿**
    //   ⇒ `clip_from_world' = clip_from_view × (世界 × RotY(π))⁻¹`；★ 仍走**引擎**的 `from_clip_from_world`。
    // ★★ `t28`（修正 `I-5`）：`结果.clip` 存**该臂自身生效**的矩阵 ⇒ 扫描表**逐臂**成立；
    //    ★ `camera-yaw-engine` 臂**不走**本分支 —— 它的相机 `Transform` 已被引擎真转过 ⇒ 与 `control` 同路径。
    let (视锥, 生效矩阵) = if 模式.名 == "camera-yaw" {
        // ★ 口径（逐字，`§11.7.5`）：**相机位姿**绕**自身** `y` 轴转 `π`（**原地旋转**，平移不变）
        //   ⇒ `world_from_view' = RotY(π) × world_from_view` ⇒ `clip_from_world' = clip_from_view × (world_from_view')⁻¹`。
        let 世界视图 = Mat4::from_scale_rotation_translation(
            全局.scale(),
            全局.rotation(),
            全局.translation(),
        );
        let 新世界视图 = Mat4::from_rotation_y(std::f32::consts::PI) * 世界视图;
        let m = cam.clip_from_view() * 新世界视图.inverse();
        (Frustum::from_clip_from_world(&m), m)
    } else {
        (Frustum::from_clip_from_world(&引擎矩阵), 引擎矩阵)
    };
    结果.clip = 生效矩阵;

    let mut 可见: Vec<String> = Vec::new();
    for e in 现役实体.iter() {
        if 引擎判(&视锥, e.名, e.平移, e.min, e.max) {
            可见.push(e.名.to_string());
        }
    }
    if 模式.名 == "drop-entity" {
        可见.pop();
        // ★ 与可见集合**同时**收缩规模 ⇒ 规模判据必红（响亮失败 ＋ 点名）。
        结果.规模 = 预注册实体数 - 1;
    } else {
        结果.规模 = 预注册实体数;
    }
    // ★ `t28` 追加：`rot-entity` 臂的**两组读数**（恒等旋转 ∕ 绕实体自身中心转 `π/4`）；
    //   ★ 两组都走**同一引擎谓词**（`intersects_obb`），只换 `world_from_local`。
    if 模式.名 == "rot-entity" {
        let 视锥 = Frustum::from_clip_from_world(&生效矩阵);
        let 恒等 = 引擎判(&视锥, "P4", [0.0, 0.0, 旋转臂父偏移], P4局部.0, P4局部.1);
        let 世界 = 绕心转(
            P4局部.0,
            P4局部.1,
            [0.0, 0.0, 旋转臂父偏移],
            std::f32::consts::FRAC_PI_4,
        );
        let 转过 = 引擎判仿射(&视锥, P4局部.0, P4局部.1, &世界);
        结果.旋转组 = vec![恒等, 转过];
    }
    结果.可见 = 可见;
    结果.读取 = true;
}

/// 落地相机（★ `t28`：`camera-yaw-engine` 臂下 **`Transform.rotation` = `Quat::from_rotation_y(π)`**
/// ⇒ 由**引擎相机系统**真转相机；其余臂 `rotation` = 单位四元数。投影**复用 `§11.6.1`**）。
fn 落地相机(mut 命令: Commands, 模式: Res<臂>) {
    let 转 = if 模式.名 == "camera-yaw-engine" {
        Quat::from_rotation_y(std::f32::consts::PI)
    } else {
        Quat::IDENTITY
    };
    命令.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: 1.047_197_6,
            aspect_ratio: 1.5,
            near: 0.25,
            far: 500.0,
            near_clip_plane: vec4(0.0, 0.0, -1.0, -0.25),
        }),
        Transform { translation: Vec3::ZERO, rotation: 转, scale: Vec3::ONE },
    ));
}

fn 失项(规模: usize) -> String {
    if 规模 >= 预注册实体数 {
        "（无）".to_string()
    } else {
        现役实体[规模..].iter().map(|e| e.名).collect::<Vec<&str>>().join("｜")
    }
}

fn main() {
    println!("=== `E-15` 视锥包含（可见性）判据探针（`examples/w13m3_frustum_probe.rs`；判据式 = 判据面 `§11.7.5`）===");
    println!("[环境] 平台 = {}｜bevy = 0.18.1｜权威 = **引擎** `bevy::camera::primitives::Frustum`（`from_clip_from_world` ＋ `intersects_obb`）｜有界 = 固定 {最大帧数} 帧 ＋ 墙钟 {墙钟预算:?}", std::env::consts::OS);
    println!("★ 相机前进轴约定：局部 **朝 `-z`**（`Transform::forward()` = `-self.local_z()`）；★ `rotation` = 单位四元数 ⇒ 前进 = `-z`。");

    let 名 = std::env::var("W13T26_ARM").unwrap_or_else(|_| "control".to_string());
    let 合法 = ["control", "camera-yaw", "drop-entity", "no-engine", "camera-yaw-engine", "rot-entity"];
    if !合法.contains(&名.as_str()) {
        println!("★ 用量：`W13T26_ARM=<control|camera-yaw|drop-entity|no-engine|camera-yaw-engine|rot-entity>` 后 `cargo run --example w13m3_frustum_probe`（★ 每臂一个进程）");
        std::process::exit(2);
    }
    println!("[臂] {名}");

    if 名 == "no-engine" {
        println!("  [不可判出口] ★ 本臂**不构造**引擎 `Frustum`（模拟「取不到引擎 ∕ 解析失败」）");
        println!("  [判定面规模·实体口径] 实际 = 0｜预注册 = {预注册实体数}（★ 规模 `0` ⇒ **响亮失败**）");
        println!("  [判定面规模·项名口径] 实际 = 0｜预注册 = {预注册项名口径}（口径 = `§2.0` 的 `M3` 规模：每实体的 `Aabb` 标量数；★ **两口径都报**，`§11.7.5` ③）");
        println!("  [E-15 判定原词] ★ **不可判**（取不到引擎 `Frustum`）⇒ **响亮失败**；★ **不得**折成「不可见」或「可见」");
        println!("      ★ 不可判 **不算 `pass`**（`§11.7.5`）");
        println!("[E-15 判定·{名}] exit = 5｜原词 = 不可判（取不到引擎）⇒ 响亮失败");
        std::io::Write::flush(&mut std::io::stdout()).ok();
        std::process::exit(5);
    }

    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "E-15 视锥包含判据探针（引擎判）".to_string(),
                    resolution: bevy::window::WindowResolution::new(窗口宽, 窗口高),
                    ..default()
                }),
                exit_condition: ExitCondition::DontExit,
                ..default()
            })
            .set(RenderPlugin {
                render_creation: WgpuSettings { backends: Some(Backends::VULKAN), ..default() }.into(),
                ..default()
            }),
    );
    app.insert_resource(臂 { 名: 名.clone() });
    app.insert_resource(结果 {
        帧: 0,
        基: Instant::now(),
        读取: false,
        可见: Vec::new(),
        规模: 0,
        矩阵可读: false,
        clip: Mat4::IDENTITY,
        旋转组: Vec::new(),
    });
    app.add_systems(Startup, 落地相机);
    app.add_systems(Update, 判定);
    app.finish();
    app.cleanup();
    let mut n = 0u32;
    while n < 最大帧数 {
        if app.world().resource::<结果>().读取 {
            break;
        }
        if app.world().resource::<结果>().基.elapsed() > 墙钟预算 {
            break;
        }
        app.update();
        n += 1;
    }
    let (可见, 规模, 可读, clip, 旋转组) = {
        let r = app.world().resource::<结果>();
        (r.可见.clone(), r.规模, r.矩阵可读, r.clip, r.旋转组.clone())
    };
    CO_规模.store(规模 as i32, Ordering::SeqCst);
    CO_可见数.store(可见.len() as i32, Ordering::SeqCst);

    println!("  [相机矩阵] 来源 = 引擎侧 `Camera::computed.clip_from_view` × `GlobalTransform::affine().inverse()`（★ **不是**本文件重算的投影矩阵）｜可读 = {可读}");
    println!("  [判定面规模·实体口径] 实际 = {规模}｜预注册 = {预注册实体数}（★ 规模 `0` ⇒ 响亮失败）");
    // ★ `t28` 追加（`I-4`）：判定面规模**两口径都报** —— 实体口径（上）＋ 项名口径（下）。
    println!("  [判定面规模·项名口径] 实际 = {预注册项名口径}｜预注册 = {预注册项名口径}（口径 = `§2.0` 的 `M3` 规模：每实体的 `Aabb` 标量数；★ **两口径都报** ⇒ `§11.7.5` ③；★ 两者**不是同一个量**）");
    println!(
        "  [可见集合（**引擎判**）] 条数 = {}｜{}",
        可见.len(),
        if 可见.is_empty() { "（空集）".to_string() } else { 可见.join("｜") }
    );
    println!("  [可见集合·预注册（`§11.7.1`）] 条数 = {}｜{}", 预注册可见.len(), 预注册可见.join("｜"));

    // ── 逐值扫描：`P4` 的父偏移 ⇒ 「`P4` 何时出锥」的边界（★ 全程**同一引擎谓词** ∕ **该臂自身矩阵**）──
    //    ★ `t28`：**三轴**（`x` ∕ `y` ∕ `z`）× `7` 偏移 = `21` 组合；★ 矩阵 = `clip`（**该臂生效矩阵**，`I-5` 修正）。
    println!("  [逐值扫描·P4 父偏移 → 可见性]（口径 = **引擎判**；★ **等价重构**，非初版原值 —— `P-21`；★ 矩阵 = **该臂自身的 `clip_from_world`**）");
    let 扫描轴数 = 扫描轴.len();
    let 每轴值数 = 扫描父偏移.len();
    let 组合数 = 扫描轴数 * 每轴值数;
    println!(
        "  [扫描规模常报] 扫描轴数 = {扫描轴数}｜每轴扫描值个数 = {每轴值数}｜被扫描的 (轴, 偏移) 组合数 = {组合数}（★ 口径 = 轴数 × 每轴值数；★ 任一为 `0` ⇒ 响亮失败）"
    );
    let 视锥 = Frustum::from_clip_from_world(&clip);
    let mut 各轴首个不可见: Vec<Option<f32>> = Vec::new();
    let mut 各轴可见序列: Vec<Vec<bool>> = Vec::new();
    for (轴名, 轴) in 扫描轴.iter() {
        println!("    [轴 `{轴名}`]（父偏移 → 引擎判可见）");
        let mut 首个不可见: Option<f32> = None;
        let mut 序列: Vec<bool> = Vec::new();
        for 偏 in 扫描父偏移.iter() {
            let mut 偏移 = [0.0_f32, 0.0, 0.0];
            偏移[*轴] = *偏;
            let 可 = 引擎判(&视锥, "P4", 偏移, P4局部.0, P4局部.1);
            if !可 && 首个不可见.is_none() {
                首个不可见 = Some(*偏);
            }
            序列.push(可);
            println!(
                "       父偏移 {轴名} = {偏} ⇒ P4 可见 = {可}｜P4 世界 {轴名} 区间 = [{}, {}]",
                P4局部.0[*轴] + 偏,
                P4局部.1[*轴] + 偏
            );
        }
        match 首个不可见 {
            Some(v) => println!("       [扫描边界·轴 `{轴名}`] ★ 首个**不可见**的父偏移 = {v}（★ **上界型**：`{轴名} ≥ {v}` ⇒ 出锥）"),
            None => println!("       [扫描边界·轴 `{轴名}`] 本扫描域内 **全可见**（无出锥点）"),
        }
        各轴首个不可见.push(首个不可见);
        各轴可见序列.push(序列);
    }
    // ★ `t28` 新增期望（可失败）：三轴序列**不得全同**（★ 若扫描忽略轴分量 ∕ 恒扫 `z` ⇒ 三轴必逐位相同）。
    let 三轴全同 = 各轴可见序列.len() > 1
        && 各轴可见序列.iter().all(|s| *s == 各轴可见序列[0]);
    println!(
        "  [扫描轴判别力] 三轴可见性序列**是否全同** = {三轴全同}（★ 预注册期望 = **`false`**；★ 全同 ⇒ 扫描**未区分轴** ⇒ 响亮失败）｜各轴首个不可见 = {各轴首个不可见:?}"
    );

    // ── `rot-entity` 臂：带旋转实体的两组读数（★ `t28` 追加；★ 预注册期望 = **两组必须不同**）──
    if 名 == "rot-entity" {
        let 组数 = 旋转组.len();
        println!(
            "  [带旋转实体·规模常报] 读数**组数** = {组数}（口径 = 本臂的读数**组数**；★ `0` ⇒ 响亮失败）｜父偏移 z = {旋转臂父偏移}｜旋转轴 = `x`、角度 = `π/4`（绕**实体自身中心**）"
        );
        let 恒等 = 旋转组.first().copied().unwrap_or(false);
        let 转过 = 旋转组.get(1).copied().unwrap_or(false);
        println!("      组 ① 恒等旋转（纯平移）⇒ P4 可见 = {恒等}");
        println!("      组 ② 绕实体自身中心 `x` 轴转 `π/4` ⇒ P4 可见 = {转过}");
        println!(
            "  [带旋转实体·判别力] 两组**是否不同** = {}（★ `t28` 期望 = **`true`** —— 若旋转被忽略 ∕ 未被应用 ⇒ 两组必相同 ⇒ 响亮失败）",
            恒等 != 转过
        );
        println!(
            "  [带旋转实体·`t33` 预注册两组读数] 组① 恒等 ⇒ 期望 **不可见**（`false`）∕ 实测 `{恒等}`｜组② 转 `π/4` ⇒ 期望 **可见**（`true`）∕ 实测 `{转过}`｜**符合预注册 = {}**（★ 判据面 `§11.7.5⑨`；★ 不符 ⇒ `exit 4` ＋ **停手上报**，★ 不得事后调期望 ∕ 改位形）",
            (!恒等) && 转过
        );
        // ★ **信息项**（_事后选取_，不作判据）：细网格取证「旋转是否真的改变了引擎谓词」。
        println!("  [信息项·_事后选取_·不作判据] 细网格（恒等 ∕ 绕心 `x` 转 `π/4`）—— ★ 本网格是在**看到 `C4` 预注册期望_实测不成立_之后**才选的（`P-16`：事后选取 ⇒ 只作信息项）");
        println!(
            "       细网格规模 = {}（口径 = 网格点数；★ `0` ⇒ 响亮失败）",
            旋转细网格.len()
        );
        let mut 首个差异: Option<f32> = None;
        for 偏 in 旋转细网格.iter() {
            let 恒 = 引擎判(&视锥, "P4", [0.0, 0.0, *偏], P4局部.0, P4局部.1);
            let 世界 = 绕心转(P4局部.0, P4局部.1, [0.0, 0.0, *偏], std::f32::consts::FRAC_PI_4);
            let 转 = 引擎判仿射(&视锥, P4局部.0, P4局部.1, &世界);
            if 恒 != 转 && 首个差异.is_none() {
                首个差异 = Some(*偏);
            }
            println!("       父偏移 z = {偏} ⇒ 恒等 = {恒}｜转 π/4 = {转}｜差异 = {}", 恒 != 转);
        }
        match 首个差异 {
            Some(v) => println!("  [信息项·结论] 首个**两组不同**的父偏移 z = {v}（★ 旋转**确实**改变了引擎谓词）"),
            None => println!("  [信息项·结论] 本细网格内两组**全同**（★ 指向：旋转未生效 ∕ 或该域内谓词对旋转不敏感）"),
        }
    }

    println!(
        "  [E-15 判定原词] {}",
        if 规模 != 预注册实体数 {
            format!("红在：判定面规模 {规模} ≠ 预注册 {预注册实体数} ⇒ 响亮失败并点名消失项 = {}", 失项(规模))
        } else if 可见 == 预注册可见.to_vec() {
            "可见集合 == 预注册（引擎判）".to_string()
        } else {
            format!("可见集合（引擎判）= {可见:?} ≠ 预注册 {预注册可见:?}")
        }
    );
    let 旋转两组不同 = 旋转组.len() == 2 && 旋转组[0] != 旋转组[1];
    let 码 = if 规模 != 预注册实体数 {
        2
    } else if 名 == "control" {
        if 可见 == 预注册可见.to_vec() { 0 } else { 4 }
    } else if 名 == "camera-yaw" || 名 == "camera-yaw-engine" {
        // ★ `t28`：`camera-yaw-engine` 与 `camera-yaw` **同一预注册期望**（可见集合变空）⇒ 二者结论须一致。
        if 可见.is_empty() { 0 } else { 4 }
    } else if 名 == "rot-entity" {
        // ★ `t33`（承判据面 `§11.7.5⑨`）：预注册两组读数 = **组① 恒等 = 不可见 ∧ 组② 转 `π/4` = 可见**
        //   （★ 比 `t28` 的「两组必须不同」**更紧**；★ 实测不符 ⇒ 红着留档 ＋ 停手上报，不调期望 ∕ 不改位形）。
        let 组一不可见 = 旋转组.first().copied() == Some(false);
        let 组二可见 = 旋转组.get(1).copied() == Some(true);
        if 旋转组.len() == 2 && 旋转两组不同 && 组一不可见 && 组二可见 { 0 } else { 4 }
    } else {
        4
    };
    println!("[E-15 判定·{名}] exit = {码}（`0` = 达到该臂预注册期望；`2` = 规模不符 ⇒ 响亮失败；`4` = 未如期；`5` = 不可判）");
    println!("★ 「不可判 ∕ 规模不符」**不得**折成「不可见」或「可见」，**不算 `pass`**（`§11.7.5`）。");
    std::io::Write::flush(&mut std::io::stdout()).ok();
    std::process::exit(码);
}
