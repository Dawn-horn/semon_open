//! `U-2` 探针：**本机／成员沙箱能否创建窗口**（走 `bevy` 自己的窗口面：`DefaultPlugins` ⇒ `WinitPlugin`）。
//!
//! 归属：`t1`（波次 7 · 成员「渲染实现」）。★ **只放 `examples/`**（**位置控制**）；
//! ★ **零依赖新增** —— 一律走 `bevy` 的公开面（`bevy::winit` 是 `bevy_winit`，其**不**再导出
//! `winit` 本身 ⇒ 本探针**不**直接 `use winit`，改用 `App` ＋ `DefaultPlugins`）。
//! ★ **臂选择走环境变量** `W7T1_U2_ARM`（`win` ∕ `nowin`）：`winit` 的**事件循环每进程只许建一次**
//!   ⇒ 两个用例**必须各起一个进程**（实测：同进程第二例逐字 panic
//!   `Failed to build event loop: RecreationAttempt`）。
//!
//! **口径（逐条写明，`P-19`；一切计数都给计数对象）**
//! * `U-2-A` **运行态可达**：`App::run()` **返回** ⇒ 逐字报 `AppExit`。
//! * `U-2-B` **窗口可建**（主判据）：`Query<(), With<RawHandleWrapper>>` 的**实体数**
//!   （口径 = 带 `RawHandleWrapper` 组件的实体条数；★ `bevy 0.18` 的窗口句柄**不再是**线程局部
//!   `WINIT_WINDOWS` 资源，而是**挂在窗口实体上的组件** —— 后者已按实测**改正**）＋ 该句柄的
//!   `get_window_handle()` 的**逐字 `Debug`**（口径 = 原始 OS 句柄存在性）＋ 窗口自报的
//!   `resolution`（物理）∕ `scale_factor`。
//! * `U-2-C` **可失败对照臂**（`W7T1_U2_ARM=nowin`）：`WindowPlugin { primary_window: None }`
//!   ⇒ 上述**实体数必须为 `0`**（否则「窗口可建」这条读数**没有判别力**）。
//! * `U-2-D` **有界控制**：固定 `MAX_FRAMES` 次 `Update` 后写 `AppExit`；另设**墙钟兜底**
//!   （帧在 `Update` 期计时 ⇒ 不依赖"事件一定来"）。兜底触发 ⇒ 逐字记 **`超时`**。
//!
//! **判定用词（只给实测原词，`§6`：不算 `pass`）**：`可建` ∕ `不可建(<逐字错误>)` ∕ `超时` ∕ `未测`。
//! ★ 逐条「**不算 `pass`**」：本探针**不**判 `M5`；`U-2` 的判据面出口是 `§6`。
//! ★ **不得**推广为「本项目不能渲染」（`§6`：未测 ≠ 不可行 ≠ 不能）。

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use bevy::app::AppExit;
use bevy::prelude::*;
use bevy::window::{ExitCondition, PrimaryWindow, RawHandleWrapper, WindowPlugin};

const MAX_FRAMES: u32 = 5;
const WALL_BUDGET: Duration = Duration::from_secs(20);

#[derive(Resource)]
struct 计数 {
    帧: u32,
    起: Instant,
    用例: &'static str,
    超时: Arc<AtomicBool>,
}

fn 逐帧(mut c: ResMut<计数>, mut exit: MessageWriter<AppExit>) {
    c.帧 += 1;
    println!("  [帧 {}] 墙钟 = {:.2}s", c.帧, c.起.elapsed().as_secs_f64());
    if c.帧 >= MAX_FRAMES {
        println!("  [有界] 到达固定帧数 {MAX_FRAMES} ⇒ 写 AppExit::Success");
        exit.write(AppExit::Success);
    } else if c.起.elapsed() > WALL_BUDGET {
        c.超时.store(true, Ordering::SeqCst);
        println!("  [有界] 墙钟兜底 {:?} 到达（帧数 {}）⇒ 写 AppExit::Success（结论记「超时」）", WALL_BUDGET, c.帧);
        exit.write(AppExit::Success);
    }
}

fn 报窗口(c: Res<计数>, 句柄: Query<(), With<RawHandleWrapper>>, 主窗: Query<&Window, With<PrimaryWindow>>) {
    let 句柄条数 = 句柄.iter().count();
    let 窗面 = 主窗.iter().next().map(|w| {
        format!(
            "resolution = {}x{}｜scale_factor = {}",
            w.resolution.physical_width(),
            w.resolution.physical_height(),
            w.resolution.scale_factor()
        )
    });
    println!(
        "  [U-2-B·{}] 带 `RawHandleWrapper` 的实体数（口径 = `Query<(), With<RawHandleWrapper>>` 的实体条数）= {}｜主窗 = {}",
        c.用例,
        句柄条数,
        窗面.unwrap_or_else(|| "（无 PrimaryWindow 实体）".to_string())
    );
}

/// 单独报一次原始 OS 句柄（口径 = `RawWindowHandle` ∕ `RawDisplayHandle` 的**变体名**）。
fn 报句柄(c: Res<计数>, 句柄: Query<&RawHandleWrapper>) {
    let mut 文本 = Vec::new();
    for h in 句柄.iter() {
        // ★ 实测纠正（`P-18`）：`get_window_handle()` ∕ `get_display_handle()` 在 `bevy 0.18`／
        //   `raw-window-handle 0.6` 下**不是 `unsafe fn`**（编译器逐字 `unnecessary unsafe block`）
        //   ⇒ 按实测去掉 `unsafe` 块。
        let wh = h.get_window_handle();
        let dh = h.get_display_handle();
        // ★ `bevy` **不**再导出 `raw_window_handle` 的变体类型（实测：`bevy::window::RawWindowHandle`
        //   不存在）⇒ 只报**逐字 `Debug`**（`{wh:?}`）；★ 注意它会打印**原始指针值** ⇒ 那是**运行态**读数，
        //   只进 `output` 的 evidence 段，**不**当锚（`P-20`：只有 `SHA256` 是锚）。
        文本.push(format!("window_handle = {wh:?}｜display_handle = {dh:?}"));
    }
    println!(
        "  [U-2-B′·{}] 原始句柄读数（口径 = `get_window_handle()` ∕ `get_display_handle()` 的**逐字 `Debug`**，条数 = 句柄实体数）= {}｜{}",
        c.用例,
        文本.len(),
        if 文本.is_empty() { "（无句柄实体）".to_string() } else { 文本.join(" ∕ ") }
    );
}

fn 跑(用例: &'static str, 建主窗: bool) -> (String, bool) {
    println!("=== `U-2` 探针 · 用例 {用例}（建主窗 = {建主窗}）===");
    let mut app = App::new();
    // ★ **实测纠正**（`P-18` 不粉饰）：`DefaultPlugins` **不含** `ScheduleRunnerPlugin`
    //   ⇒ 对 `.set(ScheduleRunnerPlugin::default())` 的调用会逐字 panic
    //   `bevy_app::schedule_runner::ScheduleRunnerPlugin does not exist in this PluginGroup`。
    //   本探针要的「能建窗口」正是 `WinitPlugin`（在 `DefaultPlugins` 内）提供的 ⇒ 只设 `WindowPlugin`。
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: if 建主窗 { Some(Window::default()) } else { None },
        exit_condition: ExitCondition::DontExit,
        ..default()
    }));
    // ★ **实测纠正**（`P-18` 不粉饰）：`App::run()` **消费** app（其签名取 `self`）⇒
    //   运行**之后**再 `app.world().resource::<计数>()` 会逐字 panic
    //   `Requested resource w7t1_u2_window::计数 does not exist in the World`。
    //   ⇒ 兜底标记用 **`Arc<AtomicBool>`** 在 app **之外**观察。
    let 超时 = Arc::new(AtomicBool::new(false));
    app.insert_resource(计数 { 帧: 0, 起: Instant::now(), 用例, 超时: 超时.clone() });
    app.add_systems(Update, (逐帧, 报窗口, 报句柄));
    let 结局 = app.run();
    let 超时 = 超时.load(Ordering::SeqCst);
    println!("  [U-2-A] App::run() 返回 = {结局:?}｜墙钟兜底触发 = {超时}");
    (format!("{结局:?}"), 超时)
}

fn main() {
    println!("=== `U-2` 探针（`examples/w7t1_u2_window.rs`；口径见文件头）===");
    println!("[环境] 平台 = {}｜bevy = 0.18.1｜winit = 0.30.x（经 bevy 内部）｜有界 = 固定 {MAX_FRAMES} 帧 ＋ 墙钟 {WALL_BUDGET:?}", std::env::consts::OS);

    let 臂 = std::env::var("W7T1_U2_ARM").unwrap_or_else(|_| "win".to_string());
    let (结局, 超时) = match 臂.as_str() {
        "win" => 跑("U-2-A/B 建主窗", true),
        "nowin" => 跑("U-2-C 不建主窗（可失败对照臂）", false),
        _ => {
            println!("★ 用量：`W7T1_U2_ARM={{win|nowin}}` ⇒ 每次一个进程（winit 事件循环每进程只许建一次）");
            std::process::exit(2);
        }
    };

    let 词 = if 超时 {
        "超时"
    } else if 臂 == "win" {
        "可建"
    } else {
        "可建（对照臂：本条只作判别力对照，不当 `U-2` 的判定）"
    };
    println!("[U-2 结论·{臂}] App::run() = {结局} ⇒ {词}");
    println!("★ 逐条「不算 `pass`」：本探针不判 `M5`（`U-2` 还要「并跑 `wgpu`」——那一半见 `w7t1_u3_vulkan.rs`）。");
    println!("★ 也**不得**推广为「本项目不能渲染」——「未测 ≠ 不可行 ≠ 不能」。");
    std::io::Write::flush(&mut std::io::stdout()).ok();
    std::process::exit(if 超时 { 3 } else { 0 });
}
