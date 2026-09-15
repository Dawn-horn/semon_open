//! `E-15` 视锥包含（可见性）判据探针 —— **用 bevy 引擎判**（`M-18`：有引擎可用时它就是唯一权威）。
//!
//! 归属：波次 13 `t26`（成员「指令面订正」）。★ 落点 = `examples/`；`src/**` **零字节**。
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

static CO_规模: AtomicI32 = AtomicI32::new(-1);
static CO_可见数: AtomicI32 = AtomicI32::new(-1);

/// 判定结果 ＋ **引擎给的矩阵**（★ 扫描复用同一矩阵 ⇒ 全程**同一个权威**）。
#[derive(Resource)]
struct 结果 {
    帧: u32,
    基: Instant,
    读取: bool,
    可见: Vec<String>,
    规模: usize,
    矩阵可读: bool,
    clip: Mat4,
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

/// 判定系统：从**引擎**取 `Camera::clip_from_world` ⇒ 造 `Frustum` ⇒ 逐实体判可见。
fn 判定(
    相机: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    模式: Res<臂>,
    mut 结果: ResMut<结果>,
) {
    结果.帧 += 1;
    if 结果.帧 > 最大帧数 || 结果.读取 {
        return;
    }
    let Some((cam, 全局)) = 相机.iter().next() else {
        return;
    };
    // ★ 引擎给的矩阵（★ 不是本文件重算的投影）：`clip_from_world = clip_from_view × view_from_world`
    //   其中 `clip_from_view` = 引擎算好的 `Camera::computed.clip_from_view`、`view_from_world` = 全局变换的逆。
    let clip = cam.clip_from_view() * 全局.affine().inverse();
    结果.clip = clip;
    结果.矩阵可读 = true;
    let 视锥 = Frustum::from_clip_from_world(&clip);

    // ★ **正对照 ②**（`camera-yaw`）：把相机位姿绕 `y` 转 `π` —— **同一个投影** ＋ **旋转过的位姿**
    //   ⇒ `clip_from_world' = clip_from_view × (世界 × RotY(π))⁻¹`；★ 仍走**引擎**的 `from_clip_from_world`。
    let 视锥 = if 模式.名 == "camera-yaw" {
        // ★ 口径（逐字，`§11.7.5`）：**相机位姿**绕**自身** `y` 轴转 `π`（**原地旋转**，平移不变）
        //   ⇒ `world_from_view' = RotY(π) × world_from_view` ⇒ `clip_from_world' = clip_from_view × (world_from_view')⁻¹`。
        let 世界视图 = Mat4::from_scale_rotation_translation(
            全局.scale(),
            全局.rotation(),
            全局.translation(),
        );
        let 新世界视图 = Mat4::from_rotation_y(std::f32::consts::PI) * 世界视图;
        Frustum::from_clip_from_world(&(cam.clip_from_view() * 新世界视图.inverse()))
    } else {
        视锥
    };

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
    结果.可见 = 可见;
    结果.读取 = true;
}

/// 落地相机（`rotation` = 单位四元数；投影**复用 `§11.6.1`**）。
fn 落地相机(mut 命令: Commands) {
    命令.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: 1.047_197_6,
            aspect_ratio: 1.5,
            near: 0.25,
            far: 500.0,
            near_clip_plane: vec4(0.0, 0.0, -1.0, -0.25),
        }),
        Transform { translation: Vec3::ZERO, rotation: Quat::IDENTITY, scale: Vec3::ONE },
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
    let 合法 = ["control", "camera-yaw", "drop-entity", "no-engine"];
    if !合法.contains(&名.as_str()) {
        println!("★ 用量：`W13T26_ARM=<control|camera-yaw|drop-entity|no-engine>` 后 `cargo run --example w13m3_frustum_probe`（★ 每臂一个进程）");
        std::process::exit(2);
    }
    println!("[臂] {名}");

    if 名 == "no-engine" {
        println!("  [不可判出口] ★ 本臂**不构造**引擎 `Frustum`（模拟「取不到引擎 ∕ 解析失败」）");
        println!("  [判定面规模·实体口径] 实际 = 0｜预注册 = {预注册实体数}（★ 规模 `0` ⇒ **响亮失败**）");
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
    let (可见, 规模, 可读, clip) = {
        let r = app.world().resource::<结果>();
        (r.可见.clone(), r.规模, r.矩阵可读, r.clip)
    };
    CO_规模.store(规模 as i32, Ordering::SeqCst);
    CO_可见数.store(可见.len() as i32, Ordering::SeqCst);

    println!("  [相机矩阵] 来源 = 引擎侧 `Camera::computed.clip_from_view` × `GlobalTransform::affine().inverse()`（★ **不是**本文件重算的投影矩阵）｜可读 = {可读}");
    println!("  [判定面规模·实体口径] 实际 = {规模}｜预注册 = {预注册实体数}（★ 规模 `0` ⇒ 响亮失败）");
    println!(
        "  [可见集合（**引擎判**）] 条数 = {}｜{}",
        可见.len(),
        if 可见.is_empty() { "（空集）".to_string() } else { 可见.join("｜") }
    );
    println!("  [可见集合·预注册（`§11.7.1`）] 条数 = {}｜{}", 预注册可见.len(), 预注册可见.join("｜"));

    // ── 逐值扫描：`P4` 的父偏移 ⇒ 「`P4` 何时出锥」的边界（★ 全程**同一引擎谓词** ∕ **同一矩阵**）──
    println!("  [逐值扫描·P4 父偏移 → 可见性]（口径 = **引擎判**；★ **等价重构**，非初版原值 —— `P-21`）");
    let mut 首个不可见: Option<f32> = None;
    for 偏 in 扫描父偏移.iter() {
        let 视锥 = Frustum::from_clip_from_world(&clip);
        let 可 = 引擎判(&视锥, "P4", [0.0, 0.0, *偏], P4局部.0, P4局部.1);
        if !可 && 首个不可见.is_none() {
            首个不可见 = Some(*偏);
        }
        println!(
            "     父偏移 z = {偏} ⇒ P4 可见 = {可}｜P4 世界 z 区间 = [{}, {}]",
            P4局部.0[2] + 偏,
            P4局部.1[2] + 偏
        );
    }
    match 首个不可见 {
        Some(z) => println!("  [扫描边界] ★ 首个**不可见**的父偏移 z = {z}（★ 口径 = 父偏移的 `z` 分量；★ **上界型**边界：`z ≥ {z}` ⇒ 出锥）"),
        None => println!("  [扫描边界] 本扫描域内 **全可见**（无出锥点）"),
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
    let 码 = if 规模 != 预注册实体数 {
        2
    } else if 名 == "control" {
        if 可见 == 预注册可见.to_vec() { 0 } else { 4 }
    } else if 名 == "camera-yaw" {
        if 可见.is_empty() { 0 } else { 4 }
    } else {
        4
    };
    println!("[E-15 判定·{名}] exit = {码}（`0` = 达到该臂预注册期望；`2` = 规模不符 ⇒ 响亮失败；`4` = 未如期；`5` = 不可判）");
    println!("★ 「不可判 ∕ 规模不符」**不得**折成「不可见」或「可见」，**不算 `pass`**（`§11.7.5`）。");
    std::io::Write::flush(&mut std::io::stdout()).ok();
    std::process::exit(码);
}
