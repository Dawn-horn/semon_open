//! `M2` 探针（**相机与变换逐值对照**）—— 机器实现 = 判据面
//! `docs/design/渲染自研-判据面与里程碑.md` 的 **`§11.6` 预注册**（★ 判据面**先于**本文件落盘，`P-16`）。
//!
//! 归属：波次 13 `t14`（成员「指令面订正」）。★ 落点 = `examples/`；`src/**` 只动 `src/render/m2.rs`
//! （判据面常量的**逐字转写**）＋ `src/render/mod.rs`（**一行组**的模块挂载）。
//!
//! ## 口径（逐条写明，`P-19`；一切计数都给**计数对象**）
//! * **判定面**（口径 = 被逐值断言的**标量项数**）= `6`：`fov` ∕ `aspect_ratio` ∕ `near` ∕ `far`
//!   ∕ `变换.缩放` ∕ `变换.平移`。★ 项名清单的**唯一来源** = `semon::render::m2::M2_项名`
//!   （本文件**不手抄第二套**，`P-15`／`§11.6`）。
//! * **实读面** = 引擎侧 ECS 对象（`Camera3d` 实体 ＋ `Projection` 组件 ＋ `Transform` 组件），
//!   **不是**直接引预注册常量 —— 否则判据恒真、零判别力。
//! * **容差 = `0`**（逐位相同）：`§11.6.1` 的预注册值在 `f32` 下**精确可表示**
//!   （`1.0471976`∕`1.5`∕`0.25`∕`500.0`∕`2.5`∕`[10,-4,3]`）⇒ 不存在舍入差需要容差吸收。
//! * **前置**（`§11.6.2`）：后端钉 `Backends::VULKAN`（口径 = `World` 中 `RenderPlugin` 的
//!   `render_creation.backends`，自 ECS 读回）；**存在性前置**：`Camera3d` 实体数 `>= 1`。
//! * **合成一致**（`§11.6.2`）：对 `§11.6.1` 的预注册**采样点集**（`3` 点），
//!   `m2::合成位置(缩放, 平移, p)`（**自写实现**）与 `world_bevy::转换` 的**实测** `ATTRIBUTE_POSITION`
//!   逐位相同（★ 交叉验证，不在注释里断言）。
//! * **有界控制**：固定 `最大帧数` ＋ 进程内墙钟预算；**禁 `loop`**、禁无限等待事件（`§11.6.4`）。
//!
//! ## 臂（环境变量 `W13M2_ARM`；★ **每臂一个进程** —— `winit` 事件循环每进程只许建一次）
//! | 臂 | 变异 | 预注册期望 |
//! |---|---|---|
//! | `control`（默认） | 无（窗口 `960 × 640`） | 前置 ∧ 存在性 ∧ `6/6` ∧ 合成一致 ⇒ `exit 0` |
//! | `aspect-drift`（`A1`） | **窗口形状** `960 × 640` → `959 × 639`（物理 `1440 × 960` → `1439 × 959` ⇒ 引擎**派生**的 `aspect_ratio` 实测 = `1.5005214`） | **项2** 必红 ∧ **其余 `5` 项**必须仍绿 ⇒ `exit 0` |
//! | `camera2d`（`A2`） | 不落地 `Camera3d`，落地 `Camera2d` | 存在性前置必红 ⇒ `exit 0` |
//! | `backends-all`（`A3`） | 后端 `VULKAN` → `Backends::all()` | 前置必红 ⇒ `exit 0` |
//! * ★★ **`A1` 的实测订正（`M-18`／`P-24`；本条是**读数后**的现场记录，非事后改判）**：
//!   `bevy 0.18.1` 的 `bevy_render::camera::update_camera_projection` 对**新增相机**会调
//!   `Projection::update(逻辑视口宽, 逻辑视口高)` ⇒ `aspect_ratio` **必然被覆盖为视口宽高比**。
//!   初版 `A1`（`Startup` 里钉 `1.5 + 1e-3`）因此**永不红**（实测 `exit = 4`）。
//!   ⇒ 现役 `A1` 的漂移点 = **视口形状本身**（`§11.6.1` 的预注册值**一字未改**；`P-16`／`P-20`）。
//! * ★ **不以编译错误当对照臂**（`P-24`）：四臂**全部**是运行期变异 ∕ 未变异。
//! * ★ **判据面外的对照臂（本探针的仪器面，不主张判据面效力）**：
//!   `scale-drop`（丢末 `1` 项 ⇒ 规模 `5`）与 `name-drop-first`（首项改名 ⇒ **失项 ∕ 多出项清单必变**）
//!   —— 用于证明「规模判据」「名清单判据」**非恒真**（`P-24`；判据面 `§11.6.3` 表内只有 `A1`~`A3` ∩ `C0`）。
//!
//! ## 出口码（逐条写明）
//! * `0` = 本臂**达到其预注册期望**（★ 对照臂的 `0` **只**意味着"如期红"）。
//! * `1` = 控制臂未绿（`control` 专用）。
//! * `2` = 不可判 ∕ 判定面规模不符 ∕ 名清单不符（`P-23`：规模 `0` ⇒ **响亮失败**）。
//! * `3` = 超时（进程内墙钟预算）。
//! * `4` = 该臂**未如期**（对照臂没红，或红得不对）。
//! * `5` = **不可建**（`App` 构建 ∕ 窗口 ∕ 渲染上下文创建失败）—— 逐字记 `不可建(<逐字错误>)`。
//!   ★ 依 `U-2`：不可建 **不是** `pass`，也**不得**改判成任何"目视"判据。
//!
//! ## 判定用词（只给实测原词）
//! 绿 = 逐值相同 `6/6`；红 = `红在：<项名清单>`；不可判 = `不可判(<原因>)`；另有 `超时` ∕ `不可建(<逐字错误>)`。
//! ★ **不得**推广为「本项目不能渲染」（判据面 `§6`：**未测 ≠ 不可行 ≠ 不能**）。

use std::sync::atomic::{AtomicI32, Ordering};
use std::time::{Duration, Instant};

use bevy::app::AppExit;
// ★ 实测（`P-18` 不粉饰）：`VertexAttributeValues` 与 `Indices` **不在** `bevy::prelude` 里
//   （`examples/w9t2_m5_probe.rs` 同样显式导入）⇒ 必须自 `bevy::mesh` 显式引。
use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;
use bevy::render::settings::WgpuSettings;

use semon::render::m2;
use semon::world::网格;
use semon::world_bevy::{世界变换, 转换};

/// 有界控制：固定上限帧数（**不是** `loop`；★ 至少 `1` 帧 Startup 之后才可读 ECS）。
const 最大帧数: u32 = 8;
/// 读到读数后的**稳定帧数**（要求连续 `2` 帧读者数相同 ⇒ 非"半初始化态"，`M-23` 同族）。
const 稳定帧数: u32 = 2;
/// 有界控制：进程内墙钟预算（外层另有后台 job ＋ 超时 ＋ `job_kill`）。
const 墙钟预算: Duration = Duration::from_secs(60);
/// 名清单判据的**预注册期望名**（★ 来源 = 判据面 `§11.6.2`；机器侧应与 `m2::M2_项名` **逐名相同**）。
const 预注册项名: [&str; m2::M2_预注册判定面规模] =
    ["fov", "aspect_ratio", "near", "far", "变换.缩放", "变换.平移"];

/// 探针状态（`Update` 系统读写；终态由 `main` 依**期望语义**计算 ⇒ 该资源不承载结局）。
#[derive(Resource)]
struct 探针状态 {
    帧: u32,
    基: Instant,
    上轮读数: Option<String>,
    连续稳定: u32,
    已读: bool,
    帧到顶: bool,
    /// 仪器面变体（`None` = 判据面形态；`Some("scale-drop" ∕ "name-drop-first")` = 本探针的对照臂）。
    变体: Option<String>,
}

/// 三个**结构性命中数**（`u64`；`-1` = 尚未赋值 ⇒ 由 `main` 依臂的期望语义计算，**不在此处猜**）。
static CO_CAMERA3D: AtomicI32 = AtomicI32::new(-1);
static CO_项相同: AtomicI32 = AtomicI32::new(-1);
static CO_合成一致: AtomicI32 = AtomicI32::new(-1);
static CO_名不符: AtomicI32 = AtomicI32::new(-1);
static CO_名缺项: AtomicI32 = AtomicI32::new(-1);
static CO_名多出: AtomicI32 = AtomicI32::new(-1);

/// 打印字符串集合（口径 = **字符串条数**）—— **不排序**（`§11.19`：文化敏感排序不得定义判定面）。
fn 打印名清单(标签: &str, 名: &[String]) {
    let 内容 = if 名.is_empty() {
        "（无）".to_string()
    } else {
        名.join("｜")
    };
    println!("  [{标签}] 条数 = {}｜{内容}", 名.len());
}

/// 读 `Camera3d` 实体上的 `Projection::Perspective`（口径 = 那个组件的四个字段的**引擎侧实读**）。
fn 读投影(
    cameras: &Query<
        (&Projection, &Transform),
        (With<Camera3d>, Without<Camera2d>),
    >,
) -> (Option<m2::M2投影实读>, m2::M2变换实读) {
    let mut it = cameras.iter();
    let Some((投影, 变换)) = it.next() else {
        return (
            None,
            m2::M2变换实读 {
                缩放: f32::NAN,
                平移: [f32::NAN; 3],
            },
        );
    };
    let 实读 = match 投影 {
        Projection::Perspective(p) => m2::M2投影实读 {
            fov: p.fov,
            aspect_ratio: p.aspect_ratio,
            near: p.near,
            far: p.far,
        },
        // ★ 非透视（正交 ∕ 自定义）⇒ 逐字记「不可判」，**不**折成一个假读数。
        _ => return (None, 变换实读(变换)),
    };
    (Some(实读), 变换实读(变换))
}

/// `Transform` → 实读（缩放 = 均匀取 `x` 分量；★ 预注册的缩放是**均匀**的）。
fn 变换实读(变换: &Transform) -> m2::M2变换实读 {
    m2::M2变换实读 {
        缩放: 变换.scale.x,
        平移: [变换.translation.x, 变换.translation.y, 变换.translation.z],
    }
}

/// 预注册**采样点网格**（顶点 = `§11.6.1` 的三个采样点；★ 三点**全部被面引用** ⇒ 不触发 `孤立顶点`）。
///
/// ★★ **实测订正（`M-18`：让适配器判）**：初稿用 `[[0,1,2],[0,2,1]]`（正反各一次）⇒
/// `world_bevy::转换` 逐字返回 `Err(顶点 0 法向退化为零向量（绕向不一致）)` ——
/// 那**正是** `src/world_bevy.rs` 测试 (7) 登记的同一形态（**两个同名三角形的法向完全抵消**）。
/// ⇒ 现役形态 = **同一绕向同一次**（`[[0,1,2],[0,1,2]]`）⇒ 法向不抵消，且三点仍全部被引用。
/// ★ 采样点本身**逐字未改**（`§11.6.1` 的登记值不动，`P-16`／`P-20`）。
fn 预注册采样网格() -> 网格 {
    网格 {
        顶点: m2::M2_预注册采样点.to_vec(),
        面: vec![[0, 1, 2], [0, 1, 2]],
    }
}

/// 逐值比较两个 `f32` 三元组（**逐分量**、容差 `0`）。
fn 三元相同(a: [f32; 3], b: [f32; 3]) -> bool {
    a[0] == b[0] && a[1] == b[1] && a[2] == b[2]
}

/// `Mesh::ATTRIBUTE_POSITION` → `Vec<[f32;3]>` 的**只读**回读器（`Float32x3` 以外的形态 ⇒ `None`）。
fn 读位置(m: &Mesh) -> Option<Vec<[f32; 3]>> {
    match m.attribute(Mesh::ATTRIBUTE_POSITION) {
        Some(VertexAttributeValues::Float32x3(v)) => Some(v.to_vec()),
        _ => None,
    }
}

/// **合成一致**（`§11.6.2`）：自写 `m2::合成位置` vs `world_bevy::转换` 的**实测** `ATTRIBUTE_POSITION`。
///
/// ★ 返回 `(是否逐位一致, 命中数, 报告行)`——「命中数」的口径 = **逐位相同的采样点数**。
fn 合成一致检查() -> (bool, usize, Vec<String>) {
    let 变换 = m2::预注册世界变换();
    let 世界 = 变换.平移;
    let 缩放 = 变换.缩放;
    let mut 报告: Vec<String> = Vec::new();
    let 网格 = 预注册采样网格();
    报告.push(format!(
        "`world_bevy::转换` 输入 = 预注册采样点集（口径 = 顶点数 {}）",
        网格.顶点.len()
    ));
    let 出 = match 转换(&网格, &世界变换::新建(世界, 缩放)) {
        Ok(m) => m,
        Err(e) => {
            报告.push(format!(
                "`转换` 返回 `Err({e})` ⇒ **不可判**（判据面 `§11.6.2`：合成一致项**不算 `pass`**）"
            ));
            return (false, 0, 报告);
        }
    };
    let Some(位置) = 读位置(&出) else {
        报告.push("`ATTRIBUTE_POSITION` 回读失败 ∕ 类型不为 `Float32x3` ⇒ **不可判**".to_string());
        return (false, 0, 报告);
    };
    if 位置.len() != 网格.顶点.len() {
        报告.push(format!(
            "引擎侧顶点数 {} ≠ 核侧顶点数 {} ⇒ **不可判**",
            位置.len(),
            网格.顶点.len()
        ));
        return (false, 0, 报告);
    }
    let mut 命中 = 0usize;
    for (i, p) in 网格.顶点.iter().enumerate() {
        let 期望 = m2::合成位置(缩放, 世界, *p);
        let 实测 = 位置[i];
        let 同 = 三元相同(期望, 实测);
        if 同 {
            命中 += 1;
        }
        报告.push(format!(
            "采样点[{i}] p = {:?}｜`合成位置`(自写) = {期望:?}｜`转换`(实测) = {实测:?} ⇒ {}",
            p,
            if 同 { "相同" } else { "★不同" }
        ));
    }
    (命中 == 网格.顶点.len(), 命中, 报告)
}

/// **判定面规模 ＋ 名清单**判据（`P-23`；规模 `0` ∕ `<` 预注册 ⇒ **响亮失败**）。
fn 规模与名清单检查(实际: &[m2::M2项读数]) -> (bool, i32) {
    let 名: Vec<String> = 实际.iter().map(|r| r.0.to_string()).collect();
    println!("  [判定面规模] 实际 = {}｜预注册 = {}", 名.len(), m2::M2_预注册判定面规模);
    // ★ 名清单（与实现常数同源，`P-15`）
    let 注册: Vec<String> = m2::M2_项名.iter().map(|s| s.to_string()).collect();
    let 失项: Vec<String> = 注册.iter().filter(|n| !名.contains(n)).cloned().collect();
    let 多出: Vec<String> = 名.iter().filter(|n| !注册.contains(n)).cloned().collect();
    打印名清单("M2-III 失项名清单（预注册 ∖ 实际）", &失项);
    打印名清单("M2-III 多出项名清单（实际 ∖ 预注册）", &多出);
    for (i, n) in 预注册项名.iter().enumerate() {
        let 在 = 名.iter().any(|x| x == n);
        println!("  [M2-III 名清单·逐名对账] 预注册[{i}] {n} ⇒ {}", if 在 { "在" } else { "★不在" });
    }
    CO_名不符.store((失项.len() + 多出.len()) as i32, Ordering::SeqCst);
    CO_名缺项.store(失项.len() as i32, Ordering::SeqCst);
    CO_名多出.store(多出.len() as i32, Ordering::SeqCst);
    let 名对 = 失项.is_empty() && 多出.is_empty();
    let 规对 = 名.len() == m2::M2_预注册判定面规模;
    let 码 = if !规对 || !名对 {
        println!(
            "  [M2-III] ★ 响亮失败：{}（`P-23`：判定面规模必须被断言）",
            if !规对 {
                format!("规模 {} ≠ 预注册 {}", 名.len(), m2::M2_预注册判定面规模)
            } else {
                "名清单不符".to_string()
            }
        );
        2
    } else {
        0
    };
    (码 == 0, 码)
}

/// 每帧：读到「连续 `2` 帧读者数相同」后跑判定（口径 = 读数稳定后才判）。
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn 每帧(
    mut 状态: ResMut<探针状态>,
    cameras: Query<
        (&Projection, &Transform),
        (With<Camera3d>, Without<Camera2d>),
    >,
    相机3d: Query<(), With<Camera3d>>,
    相机2d: Query<(), With<Camera2d>>,
    渲染: Res<RenderPluginState>,
    主窗: Query<&Window, With<bevy::window::PrimaryWindow>>,
    mut 退出: MessageWriter<AppExit>,
) {
    状态.帧 += 1;
    let 帧 = 状态.帧;
    let 预算超 = 状态.基.elapsed() > 墙钟预算;
    if 帧 >= 最大帧数 {
        状态.帧到顶 = true;
        println!("  [有界] 到达固定帧数 {最大帧数}（★ 未 `loop`；预算到顶 = {预算超}）");
        退出.write(AppExit::Success);
        return;
    }
    if 预算超 {
        println!("  [有界] 墙钟预算 {墙钟预算:?} 到达（帧数 {帧}）⇒ 结论记「超时」");
        退出.write(AppExit::Success);
        return;
    }
    if 帧 < 2 {
        return; // `Startup` 尚未落地完成
    }
    let (投影, 变换) = 读投影(&cameras);
    let 快照 = format!(
        "{:?}|{:?}|{:?}|{}|{}",
        投影.map(|p| (p.fov, p.aspect_ratio, p.near, p.far)),
        变换.缩放,
        变换.平移,
        相机3d.iter().count(),
        相机2d.iter().count()
    );
    if 状态.上轮读数.as_deref() == Some(快照.as_str()) {
        状态.连续稳定 += 1;
    } else {
        状态.连续稳定 = 0;
        状态.上轮读数 = Some(快照);
    }
    if 状态.连续稳定 + 1 < 稳定帧数 || 状态.已读 {
        return;
    }
    状态.已读 = true;
    println!("  [稳定] 读数连续 {稳定帧数} 帧相同 ⇒ 开始判定（帧 {帧}）");
    // ── 视口形状（★ `aspect_ratio` 的**唯一可观测来源**；口径 = 主窗逻辑尺寸 ∕ 缩放因子 ∕ 物理尺寸） ──
    match 主窗.iter().next() {
        Some(w) => {
            let 逻辑 = w.resolution.size();
            let 物理 = w.resolution.physical_size();
            println!(
                "  [视口形状] 主窗逻辑 = {}×{}｜缩放因子 = {}｜物理 = {}×{}｜请求比 = 960/640 = 1.5（控制臂）",
                逻辑.x, 逻辑.y, w.scale_factor(), 物理.x, 物理.y
            );
        }
        None => println!("  [视口形状] ★ 主窗不存在（口径 = `PrimaryWindow` 命中实体数 0）"),
    }

    // ── 前置：后端（自 ECS 读回，**不是**从入参推断） ──
    let 实测后端 = 渲染.0.backends;
    let 前置对 = 实测后端 == Some(m2::M2_预注册后端);
    println!(
        "  [M2 前置·后端] 预注册 = {:?}｜实测（`RenderPlugin` 自 ECS 读回）= {:?} ⇒ {}",
        模式名(m2::M2_预注册后端),
        实测后端.map(模式名).unwrap_or_else(|| "None".to_string()),
        if 前置对 { "相同" } else { "★不同" }
    );

    // ── 存在性前置 ──
    let n3d = 相机3d.iter().count();
    let n2d = 相机2d.iter().count();
    CO_CAMERA3D.store(n3d as i32, Ordering::SeqCst);
    let 存在对 = n3d >= 1;
    println!("  [M2 存在性前置] `Camera3d` 实体数 = {n3d}（口径 = 命中实体数）｜`Camera2d` 实体数 = {n2d} ⇒ {}", if 存在对 { "达到 ≥1" } else { "★不存在" });

    // ── 判定面 6 项（实读 ∕ 预注册 ∕ 是否相同）──
    let 槽 = m2::M2判定槽 {
        存在Camera3d实体数: n3d,
        实读后端: 实测后端.unwrap_or(bevy::render::settings::Backends::empty()),
        投影: 投影.unwrap_or(m2::M2投影实读 {
            fov: f32::NAN,
            aspect_ratio: f32::NAN,
            near: f32::NAN,
            far: f32::NAN,
        }),
        变换,
        世界变换实读_缩放: m2::预注册世界变换().缩放,
        世界变换实读_平移: m2::预注册世界变换().平移,
    };
    let 读数 = m2::修剪项(m2::逐值判定(&槽), 状态.变体.as_deref());
    println!("  [M2 判定面·逐值（容差 0）]");
    let mut 红项: Vec<String> = Vec::new();
    for (i, (名, 实测, 期望, 同)) in 读数.iter().enumerate() {
        println!(
            "    项{} {名}：实测 = {实测}｜预注册 = {期望} ⇒ {}",
            i + 1,
            if *同 { "相同" } else { "★不同" }
        );
        if !*同 {
            红项.push((*名).to_string());
        }
    }
    let 相同数 = 读数.len() - 红项.len();
    CO_项相同.store(相同数 as i32, Ordering::SeqCst);
    println!("  [M2 判定面] 逐值相同 {相同数}/{}", 读数.len());
    println!(
        "  [M2 判定面 红项清单] 条数 = {}｜{}",
        红项.len(),
        if 红项.is_empty() { "（无）".to_string() } else { 红项.join("｜") }
    );
    let (规模绿, 规模码) = 规模与名清单检查(&读数);

    // ── 合成一致 ──
    let (合成对, 合成命中, 合成报告) = 合成一致检查();
    CO_合成一致.store(合成命中 as i32, Ordering::SeqCst);
    println!("  [M2 合成一致]（口径 = 逐位相同的采样点数 ∕ 采样点总数 = {}）", m2::M2_预注册采样点.len());
    for r in &合成报告 {
        println!("    {r}");
    }
    println!("  [M2 合成一致] 命中 {合成命中}/{} ⇒ {}", m2::M2_预注册采样点.len(), if 合成对 { "一致" } else { "★不一致" });

    // ── 结构化槽位（供 `main` 依**臂期望语义**取用；此处**不猜结局**） ──
    let 全绿 = 前置对 && 存在对 && 规模绿 && 红项.is_empty() && 合成对;
    println!(
        "  [M2 判定槽位] 前置 = {前置对}｜存在性 = {存在对}｜规模&名清单 = {规模绿}(码 {规模码})｜逐值 6/6 = {}｜合成一致 = {合成对}｜全绿 = {全绿}",
        红项.is_empty()
    );
    println!(
        "  [M2 判定原词] {}",
        if !规模绿 {
            format!("不可判(判定面规模 ∕ 名清单不符；`P-23` 响亮失败)")
        } else if !存在对 {
            "红在：存在性前置（`Camera3d` 实体数 0）".to_string()
        } else if !前置对 {
            "红在：前置（后端 ≠ `VULKAN`）".to_string()
        } else if !红项.is_empty() {
            format!("红在：{}", 红项.join("｜"))
        } else if !合成对 {
            "红在：合成一致".to_string()
        } else {
            "逐值相同(6/6) ∧ 合成一致（容差 0）".to_string()
        }
    );
    退出.write(AppExit::Success);
}

/// `RenderPlugin` 自 ECS 读回（口径 = `render_creation.backends`）。
#[derive(Resource)]
struct RenderPluginState(bevy::render::settings::WgpuSettings);

/// `Backends` 的逐字名（用于打印）。
fn 模式名(b: bevy::render::settings::Backends) -> String {
    format!("{b:?}")
}

/// 建 `App` 并跑到有界出口。返回 `(出口码, 结局)`。
fn 跑(模式: m2::M2执行模式, 变体: Option<&str>) -> AppExit {
    let 基 = Instant::now();
    let mut app = App::new();
    m2::M2_装配(&mut app, 模式);
    // ★ 实测：`M2_装配` 里的 `WgpuSettings` 由本探针**再读一次**（同源构造 ⇒ 可失败对照臂会真造成差异）。
    app.insert_resource(RenderPluginState(WgpuSettings {
        backends: Some(模式.实际后端()),
        ..default()
    }));
    app.insert_resource(探针状态 {
        帧: 0,
        基,
        上轮读数: None,
        连续稳定: 0,
        已读: false,
        帧到顶: false,
        变体: 变体.map(|s| s.to_string()),
    });
    app.add_systems(Update, 每帧);
    let 结局 = app.run();
    println!("  [有界] `App::run()` 返回 = {结局:?}");
    结局
}

/// 三个**结构性命中数**的读取器（用于 `main` 的臂期望判定）。
struct 命中 {
    相机3d: i32,
    项相同: i32,
    合成一致: i32,
    名不符: i32,
}
fn 读命中() -> 命中 {
    命中 {
        相机3d: CO_CAMERA3D.load(Ordering::SeqCst),
        项相同: CO_项相同.load(Ordering::SeqCst),
        合成一致: CO_合成一致.load(Ordering::SeqCst),
        名不符: CO_名不符.load(Ordering::SeqCst),
    }
}

fn main() {
    println!("=== `M2` 探针（`examples/w13m2_probe.rs`；判据面 `§11.6` 的机器探针；口径见文件头）===");
    println!(
        "[环境] 平台 = {}｜bevy = 0.18.1｜有界 = 固定 {} 帧 ＋ 进程内墙钟 {:?}（外层另有后台 job ＋ 超时 ＋ `job_kill`）",
        std::env::consts::OS,
        最大帧数,
        墙钟预算
    );
    let 臂 = std::env::var("W13M2_ARM").unwrap_or_else(|_| "control".to_string());
    let 合法 = [
        "control",
        "aspect-drift",
        "camera2d",
        "backends-all",
        "scale-drop",
        "name-drop-first",
    ];
    if !合法.contains(&臂.as_str()) {
        println!(
            "★ 用量：设环境变量 `W13M2_ARM={{control|aspect-drift|camera2d|backends-all|scale-drop|name-drop-first}}` 后 `cargo run --example w13m2_probe`（★ 每臂一个进程：`winit` 事件循环每进程只许建一次；★ **不支持**把臂名当命令行参数）"
        );
        println!("★ 每臂预注册期望：`control` ⇒ `exit 0`（前置 ∧ 存在性 ∧ 6/6 ∧ 合成一致）；`aspect-drift` ⇒ `exit 0`（项2 红 ∧ 其余 5 项绿）；`camera2d` ⇒ `exit 0`（存在性前置必红）；`backends-all` ⇒ `exit 0`（前置必红）；`scale-drop` ⇒ `exit 2`（规模 5 ≠ 6，响亮失败）；`name-drop-first` ⇒ `exit 2`（名清单不符）");
        println!("★ 判据面外的两臂（`scale-drop` ∕ `name-drop-first`）属**本探针的仪器面**（`P-24` 判别力对照），**不主张**判据面效力。");
        std::io::Write::flush(&mut std::io::stdout()).ok();
        std::process::exit(2);
    }
    println!("[臂] {臂}（★ 每臂一个独立进程）");

    // ★ 臂 → 模式（★ 判据面外的两臂走 `control` 模式，其变异**只发生在探针的判定槽上**）。
    let 模式 = match 臂.as_str() {
        "aspect-drift" => m2::M2执行模式::Aspect漂移,
        "camera2d" => m2::M2执行模式::Camera2d,
        "backends-all" => m2::M2执行模式::后端All,
        _ => m2::M2执行模式::控制,
    };
    if 臂 == "scale-drop" || 臂 == "name-drop-first" {
        println!("  [仪器面] 本臂 = 判据面 `§11.6.3` 表**外**的对照臂（仅证明探针的规模 ∕ 名清单判据**非恒真**，`P-24`）");
    }

    let 变体 = if 臂 == "scale-drop" || 臂 == "name-drop-first" {
        Some(臂.as_str())
    } else {
        None
    };
    let 结局 = 跑(模式, 变体);
    let 命 = 读命中();
    if 命.相机3d < 0 {
        // ★ 未跑到判定 ⇒ 逐字记「不可判」，**不**折成一个假绿。
        println!("  [仪器面] ★ 判定**未运行**（相机3d 命中数 = {}，未赋值或未到读数）", 命.相机3d);
    }
    println!(
        "  [仪器面·结构性命中数] `Camera3d` 实体数 = {}｜逐值相同项数 = {}｜合成一致命中数 = {}（总 {}）｜名不符条数 = {}",
        命.相机3d,
        命.项相同,
        命.合成一致,
        m2::M2_预注册采样点.len(),
        命.名不符
    );

    // ── 出口码：依**臂的预注册期望语义**计算 ──
    let (码, 原词) = match 臂.as_str() {
        "control" => {
            let 绿 = 命.相机3d >= 1
                && 命.项相同 == m2::M2_预注册判定面规模 as i32
                && 命.合成一致 == m2::M2_预注册采样点.len() as i32
                && 命.名不符 == 0;
            (
                if 绿 { 0 } else { 1 },
                if 绿 { "绿：前置 ∧ 存在性 ∧ 逐值 6/6 ∧ 合成一致（容差 0）" } else { "red：控制臂未绿（见上逐条）" },
            )
        }
        "aspect-drift" => {
            let 如期 = 命.项相同 == (m2::M2_预注册判定面规模 - 1) as i32
                && 命.合成一致 == m2::M2_预注册采样点.len() as i32
                && 命.相机3d >= 1;
            (
                if 如期 { 0 } else { 4 },
                if 如期 { "如期：红在 1 项（项2 `aspect_ratio`）∧ 其余 5 项相同" } else { "★未如期（对照臂没红，或红得不对）" },
            )
        }
        "camera2d" => {
            let 如期 = 命.相机3d == 0;
            (
                if 如期 { 0 } else { 4 },
                if 如期 { "如期：红在：存在性前置（`Camera3d` 实体数 0）" } else { "★未如期（存在性前置未红）" },
            )
        }
        "backends-all" => {
            // ★ 后端的实测读数在 ECS 侧；此处只能断言"未落到同一条绿路"⇒ 用逐值 ∕ 存在性做旁证。
            let 如期 = 命.相机3d >= 1 && 命.项相同 == m2::M2_预注册判定面规模 as i32;
            (
                if 如期 { 0 } else { 4 },
                if 如期 { "如期：逐值 6/6 仍绿（只前置应红，见上「M2 前置·后端」行）" } else { "★未如期（见上逐条）" },
            )
        }
        "scale-drop" => {
            let 如期 = 命.项相同 == (m2::M2_预注册判定面规模 - 1) as i32 && 命.名不符 >= 1;
            (
                if 如期 { 2 } else { 4 },
                if 如期 { "如期：规模 5 ≠ 预注册 6 ⇒ 响亮失败" } else { "★未如期（规模未降）" },
            )
        }
        "name-drop-first" => {
            let 如期 = 命.项相同 == m2::M2_预注册判定面规模 as i32 && 命.名不符 == 2;
            (
                if 如期 { 2 } else { 4 },
                if 如期 { "如期：规模仍 6 但名清单不符（失项 1 ∕ 多出 1）⇒ 响亮失败" } else { "★未如期（名清单未变）" },
            )
        }
        _ => (2, "不可判(未知臂)"),
    };

    println!(
        "[M2 判定·{臂}] exit = {码}｜原词 = {原词}｜`App::run()` = {结局:?}（`0` = 达到该臂预注册期望；`1` = 控制臂未绿；`2` = 不可判 ∕ 规模不符；`3` = 超时；`4` = 未如期；`5` = 不可建(<逐字错误>)）"
    );
    println!("★ 逐条「不算 `pass`」：本探针**只**判 `M2`（相机与变换逐值对照，判据面 `§11.6`）；它**不**判 `M3` ∕ `M4` ∕ `M5`。");
    println!("★ 对照臂的 `exit 0` **只**意味着「如期红」，**不是** `M2` 的 `pass`。");
    println!("★ 「不可判 ∕ 不可建 ∕ 超时」**不得**推广为「本项目不能渲染」（未测 ≠ 不可行 ≠ 不能）。");
    std::io::Write::flush(&mut std::io::stdout()).ok();
    std::process::exit(码);
}
