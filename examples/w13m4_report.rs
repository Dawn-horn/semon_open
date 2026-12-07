//! `M4` 报告工具（**性能预算 —— 逐字「不作门禁」**）—— 机器实现 = 判据面
//! `docs/design/渲染自研-判据面与里程碑.md` 的 **`§11.8` 预注册**（★ 判据面**先于**本文件落盘，`P-16`）。
//!
//! 归属：波次 13 `t24`（成员「指令面订正」）。★ 落点 = `examples/`；`src/**` **零字节**。
//!
//! ## ★★ 本工具**没有** `pass` ∕ `fail`
//! `M4` 逐字「**不作门禁**」（`docs/AGENTS.md §6`：**成本 ∕ 性能量退出门禁，只作报告项**）⇒ ★ 本文件
//! **不引入任何阈值**；`exit 0` **只**表示「**报告完成**」，**不**表示 `pass`。
//!
//! ## 口径（逐条写明，`P-19`）
//! * **报告项（口径 = 报告条目数）= `2`**：`帧时间 p95`（毫秒）／ `块尺寸`（像素）。
//! * **`帧时间 p95`**：口径 = **被计时的帧**的帧时间（**相邻 `Update` 的墙钟差**，首帧不计）**升序排序后**
//!   取**秩规则 `floor(0.95 · (n − 1))`（`0`-based）** 的那一个（★ 与 `§1.7` 同口径，`P-15`）。
//! * **`块尺寸`**：口径 = **引擎侧 `RenderDevice`** 报出的 **`max_texture_dimension_2d`**（**实测**）。
//! * **规模常报**：常报**判定面规模 = 报告条目数**（= `2`）；★ **`0` ⇒ 响亮失败**；★ **`< 2` ⇒ 响亮失败并逐字点名消失项**。
//! * **有界**：固定帧数上限 `120` ＋ 进程内墙钟预算 `60 s`；**禁 `loop`**（帧循环有硬上限）。
//! * ★ **驱动方式（实测口径）**：用 `App::finish()` ＋ `App::update()` **手动推进**帧循环（★ 不用 `App::run()`
//!   —— 它**消费** `app` ⇒ 之后读不到 `RenderDevice` ⇒ 拿不到 `块尺寸`）。★ 这**不**改变任何报告口径。
//!
//! ## 臂（环境变量 `W13M4_ARM`；★ **每臂一个进程** —— `winit` 建窗 ∕ `wgpu` 初始化按进程一次）
//! | 臂 | 变异 | 预注册期望（`§11.8.2`） |
//! |---|---|---|
//! | `report`（默认） | 无 | 规模 `2/2` ⇒ `exit 0`（★ **只是报告完成**） |
//! | `drop-item` | 丢 `块尺寸`（规模 `1`） | **响亮失败 ＋ 逐字点名「块尺寸」** ⇒ `exit 2` |
//! | `extreme-ftime` | `帧时间 p95` **内存内置换**为极端值 | ★ **红项数 `0`**（**判据不红**）、仅**报告值**改变 ⇒ `exit 0` |
//!
//! ## 出口码（逐条写明）
//! * `0` = **报告完成**（★ **不是** `pass`）。
//! * `2` = **规模不符**（`0` ∕ `< 2`）⇒ **响亮失败**（`P-23`）。
//! * `3` = 超时（进程内墙钟预算）。
//! * `5` = **不可建**（`App` 构建 ∕ 窗口 ∕ 渲染上下文创建失败）—— 逐字记 `不可建(<逐字错误>)`。
//!   ★ 依 `U-2`：不可建 **不是** `pass`，也**不得**改判成任何"目视"判据。

use std::time::{Duration, Instant};

use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::render::settings::{Backends, WgpuSettings};
use bevy::window::{ExitCondition, WindowPlugin};

/// 预注册**帧数上限**（`§11.8.1`）。
const 帧数上限: u32 = 120;
/// 预注册**进程内墙钟预算**（`§11.8.1`）。
const 墙钟预算: Duration = Duration::from_secs(60);
/// 预注册**窗口尺寸**（`§11.8.1`）。
const 窗口宽: u32 = 960;
const 窗口高: u32 = 640;
/// 预注册**报告项名**（逐字 = `§11.8.2` 的表；★ 本表是**报告项名清单**的唯一来源）。
const 报告项名: [&str; 2] = ["帧时间 p95", "块尺寸"];
/// ★ **逐字**标注（`§11.8.2` 要求句；与 `§2.1` 的 `M4` 行同字面）。
const 不作门禁标注: &str = "★ 报告项：不算 `pass`";

/// `帧时间 p95` 的**秩规则**（`§11.8.1`：`floor(0.95 · (n − 1))`，`0`-based）。
///
/// ★ `n = 0` ⇒ 返回 `None`（★ **不得**折成一个假的数值；⇒ 该报告项**不可报**，由规模 ∕ 点名机制暴露）。
fn p95秩(n: usize) -> Option<usize> {
    if n == 0 {
        return None;
    }
    Some(((0.95_f64 * (n as f64 - 1.0)).floor()) as usize)
}

/// 计算 `p95`（**毫秒**；口径 = 升序排序后按秩规则取一个）。
fn 帧时间p95(样本: &[f64]) -> Option<f64> {
    let 秩 = p95秩(样本.len())?;
    let mut 排 = 样本.to_vec();
    排.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    Some(排[秩])
}

/// 报告项读数（名 ∕ 值字符串 ∕ 单位）。
struct 报告项(&'static str, String, &'static str);

/// 建 `App`（★ 只加**预注册场景**所需：固定窗口 ＋ 钉 `VULKAN` ＋ 固定相机）。
fn 建app() -> App {
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "M4 报告工具（性能预算 —— 不作门禁）".to_string(),
                    resolution: bevy::window::WindowResolution::new(窗口宽, 窗口高),
                    ..default()
                }),
                exit_condition: ExitCondition::DontExit,
                ..default()
            })
            .set(RenderPlugin {
                render_creation: WgpuSettings {
                    backends: Some(Backends::VULKAN),
                    ..default()
                }
                .into(),
                ..default()
            }),
    );
    app.add_systems(Startup, 落地固定相机);
    app
}

/// `Startup`：落地**固定相机**（`§11.8.1` 的相机常量；★ 复用 `§11.6.1` 的投影数值）。
fn 落地固定相机(mut 命令: Commands) {
    命令.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: 1.047_197_6,
            aspect_ratio: 1.5,
            near: 0.25,
            far: 500.0,
            near_clip_plane: vec4(0.0, 0.0, -1.0, -0.25),
        }),
        Transform {
            translation: Vec3::new(0.0, 0.0, 0.0),
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
        },
    ));
}

/// 读 `块尺寸`（口径 = **引擎侧 `RenderDevice`** 的 `max_texture_dimension_2d`；★ **实测**）。
///
/// ★ 返回 `(值, 来源逐字)`；★ 取不到 ⇒ `(0, "不可读(<逐字原因>)")` —— **不静默**。
fn 读块尺寸(世界: &World) -> (u32, &'static str) {
    match 世界.get_resource::<bevy::render::renderer::RenderDevice>() {
        Some(d) => (
            d.limits().max_texture_dimension_2d,
            "引擎侧 `RenderDevice::limits().max_texture_dimension_2d`",
        ),
        None => (0, "不可读（`RenderDevice` 资源不存在）"),
    }
}

fn main() {
    println!("=== `M4` 报告工具（`examples/w13m4_report.rs`；判据面 `§11.8` 的机器实现；口径见文件头）===");
    println!(
        "[环境] 平台 = {}｜bevy = 0.18.1｜预注册场景 = 窗口 {窗口宽}×{窗口高} ＋ 固定相机 ＋ 帧数上限 {帧数上限} ＋ 墙钟预算 {墙钟预算:?}",
        std::env::consts::OS
    );
    println!("{不作门禁标注}");
    println!("★ 逐字：`M4` = **性能预算 —— 逐字「不作门禁」**（`docs/AGENTS.md §6`：成本 ∕ 性能量退出门禁，**只作报告项**）⇒ 本工具**没有** `pass` ∕ `fail`；`exit 0` **只**表示「**报告完成**」。");

    let 臂 = std::env::var("W13M4_ARM").unwrap_or_else(|_| "report".to_string());
    let 合法 = ["report", "drop-item", "extreme-ftime", "bogus"];
    if !合法.contains(&臂.as_str()) {
        println!("★ 用量：设环境变量 `W13M4_ARM={{report|drop-item|extreme-ftime}}` 后 `cargo run --example w13m4_report`（★ 每臂一个进程；★ **不支持**把臂名当命令行参数）");
        println!("★ 每臂预注册期望（`§11.8.2`）：`report` ⇒ `exit 0`（规模 `2/2`，★ 只是**报告完成**）；`drop-item` ⇒ `exit 2`（规模 `1 ≠ 2`，**响亮失败并点名「块尺寸」**）；`extreme-ftime` ⇒ `exit 0`（★ **红项数 `0`**、仅报告值改变 ⇒ 证明**不作门禁**）");
        std::io::Write::flush(&mut std::io::stdout()).ok();
        std::process::exit(2);
    }
    println!("[臂] {臂}（★ 每臂一个独立进程）");

    // ── 建 `App` 并**手动推进**帧循环（★ 不用 `App::run()`：它消费 `app` ⇒ 之后读不到 `RenderDevice`） ──
    let 基 = Instant::now();
    let mut app = 建app();
    app.finish();
    app.cleanup();
    let mut 上帧 = Instant::now();
    let mut 样本: Vec<f64> = Vec::new();
    let mut 到顶 = false;
    let mut 超时 = false;
    let mut 帧: u32 = 0;
    while 帧 < 帧数上限 {
        if 基.elapsed() > 墙钟预算 {
            超时 = true;
            break;
        }
        app.update();
        let 现 = Instant::now();
        let 差 = 现.duration_since(上帧).as_secs_f64() * 1000.0;
        上帧 = 现;
        if 帧 > 0 {
            样本.push(差);
        }
        帧 += 1;
        if 帧 >= 帧数上限 {
            到顶 = true;
        }
    }
    println!(
        "  [预注册场景] 帧数上限 = {帧数上限}｜实计样本数 = {}｜到顶 = {到顶}｜超时 = {超时}（★ 口径 = **被计时的帧**：相邻 `Update` 的墙钟差，**首帧不计**）",
        样本.len()
    );
    let (块尺寸值, 块尺寸源) = 读块尺寸(app.world());
    println!("  [报告项·块尺寸口径] 来源 = {块尺寸源}｜值 = {块尺寸值} 像素（★ **实测**读数，非默认值 ∕ 非硬编码）");

    // ── 报告项（★ 规模 = 报告条目数） ──
    let 帧p95 = 帧时间p95(&样本);
    let mut 项: Vec<报告项> = Vec::new();
    match 帧p95 {
        Some(v) => 项.push(报告项(报告项名[0], format!("{v:.4}"), "毫秒")),
        None => println!(
            "  [报告项·{}] ★ **不可报**（`n = 0` ⇒ 秩规则无定义；`P-23`：规模 `0` ⇒ 响亮失败）",
            报告项名[0]
        ),
    }
    项.push(报告项(报告项名[1], format!("{块尺寸值}"), "像素"));

    // ── 仪器面①：缺项臂（丢 `块尺寸`） ──
    if 臂 == "drop-item" {
        项.retain(|r| r.0 != 报告项名[1]);
        println!(
            "  [仪器面·缺项臂] 已丢「{}」⇒ 规模应为 `1`（★ **不得**静默少报）",
            报告项名[1]
        );
    }
    // ── 仪器面②：把 `帧时间 p95` 内存内置换为极端值 ──
    if 臂 == "extreme-ftime" {
        for r in 项.iter_mut() {
            if r.0 == 报告项名[0] {
                let 原 = r.1.clone();
                r.1 = "1.0e9".to_string();
                println!(
                    "  [仪器面·极端帧时间臂] 「{}」原文 = {原} ⇒ **内存内置换**为 {}",
                    报告项名[0], r.1
                );
            }
        }
        println!("      ★ 只改**报告值**；★ `M4` **无** `pass` ∕ `fail` ⇒ 期望**红项数 `0`**");
    }

    // ── 常报规模 ＋ 逐字点名 ──
    let 注册: Vec<&str> = 报告项名.to_vec();
    let 实际: Vec<String> = 项.iter().map(|r| r.0.to_string()).collect();
    let 失项: Vec<String> = 注册
        .iter()
        .filter(|n| !实际.iter().any(|a| a == *n))
        .map(|n| n.to_string())
        .collect();
    let 多出: Vec<String> = 实际
        .iter()
        .filter(|a| !注册.iter().any(|n| *n == a.as_str()))
        .cloned()
        .collect();
    println!("  [报告面板]");
    for (i, r) in 项.iter().enumerate() {
        println!("     报告项[{}] {} = {} {}（★ 不作门禁）", i + 1, r.0, r.1, r.2);
    }
    println!(
        "  [判定面规模·报告条目口径] 实际 = {}｜预注册 = {}（★ 口径 = **报告条目数**；规模 `0` ⇒ 响亮失败）",
        项.len(),
        注册.len()
    );
    println!(
        "  [M4-III 失项名清单（预注册 ∖ 实际）] 条数 = {}｜{}",
        失项.len(),
        if 失项.is_empty() { "（无）".to_string() } else { 失项.join("｜") }
    );
    println!(
        "  [M4-III 多出项名清单（实际 ∖ 预注册）] 条数 = {}｜{}",
        多出.len(),
        if 多出.is_empty() { "（无）".to_string() } else { 多出.join("｜") }
    );
    for (i, n) in 注册.iter().enumerate() {
        let 在 = 实际.iter().any(|a| a == n);
        println!("  [M4-III 名清单·逐名对账] 预注册[{i}] {n} ⇒ {}", if 在 { "在" } else { "★不在" });
    }

    // ── ★ `M4` **没有**判据 ⇒ 红项数**恒为 `0`**（★ **预注册事实**，非「没检查」） ──
    let 红项数: usize = 0;
    println!("  [M4 判据] ★ **无**（`M4` 逐字「不作门禁」⇒ **没有 `pass` ∕ `fail`**、**没有判定面红项**）⇒ 红项数 = {红项数}（★ 此 `0` = **预注册事实**：`M4` 本就不参与判定）");

    // ── 出口码（★ **不是** `pass` ∕ `fail`） ──
    let 规模对 = 项.len() == 注册.len();
    if !规模对 {
        println!(
            "  [M4] ★ **响亮失败**：报告条目规模 {} ≠ 预注册 {} ⇒ 逐字点名消失项 = {}（`P-23`）",
            项.len(),
            注册.len(),
            if 失项.is_empty() { "（无）".to_string() } else { 失项.join("｜") }
        );
    }
    let (码, 原词) = if 超时 {
        (3, "超时（进程内墙钟预算到达）—— **不算 `pass`**")
    } else if !到顶 {
        (5, "不可建(<逐字错误>)（主窗 ∕ 渲染上下文未建成）—— **不算 `pass`**（`§6` `U-2`）")
    } else if !规模对 {
        (
            2,
            if 臂 == "drop-item" {
                "如期：缺项臂 ⇒ 规模 `1 ≠ 2` ⇒ 响亮失败并点名「块尺寸」"
            } else {
                "★ 规模不符（`0` ∕ `< 2`）⇒ 响亮失败"
            },
        )
    } else if 臂 == "extreme-ftime" {
        (
            0,
            "如期：把 `帧时间 p95` 置极端值 ⇒ ★ **红项数 `0`**（判据不红）、仅报告值改变 ⇒ 证明「`M4` 不作门禁」",
        )
    } else {
        (0, "报告完成（★ **不是** `pass`：`M4` 无 `pass` ∕ `fail`）")
    };
    println!(
        "[M4 报告·{臂}] exit = {码}｜原词 = {原词}（`0` = **报告完成**（★ 非 `pass`）；`2` = 规模不符 ⇒ 响亮失败；`3` = 超时；`5` = 不可建）"
    );
    println!("{不作门禁标注}");
    println!("★ 逐条「不算 `pass`」：本工具**只报** `M4` 的 `2` 条报告项（`§11.8`）；它**不**判 `M2` ∕ `M3` ∕ `M5`；★ **本工具输出不含任何阈值**。");
    println!("★ 「不可判 ∕ 不可建 ∕ 超时」**不得**推广为「本项目不能渲染」（未测 ≠ 不可行 ≠ 不能）。");
    std::io::Write::flush(&mut std::io::stdout()).ok();
    std::process::exit(码);
}
