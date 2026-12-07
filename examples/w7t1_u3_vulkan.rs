//! `U-3` 探针：**`wgpu` 能否选到 `VULKAN` 适配器**（★ 无窗口、只读、零依赖新增）。
//!
//! 归属：`t1`（波次 7 · 成员「渲染实现」）。★ **只放 `examples/`**（**位置控制**）。
//! ★ 走 `bevy` 的公开面：`bevy::render::settings::{Backends, WgpuSettings}` ＋
//!   `bevy::render::renderer::{RenderAdapterInfo, RenderInstance}`（与 `src/client/ui/mod.rs`
//!   把后端钉在 `VULKAN` 的**同一组类型**）⇒ `Cargo.toml` **零改动**。
//!
//! **口径（逐条写明，`P-19`；一切计数都给计数对象）**
//! * `U-3-A` **枚举面**：`RenderInstance::enumerate_adapters(Backends::all())` 的**条目数**
//!   （口径 = 适配器条目数）＋ 逐条 `get_info()` 的 `backend` ∕ `device_type` ∕ `name`。
//!   ★ 枚举**不花钱**（不建 device）⇒ 只报数，不建。
//! * `U-3-B` **选择面（主判据）**：`WgpuSettings { backends: Some(Backends::VULKAN), .. }`
//!   下 `RenderPlugin` 初始化后 `RenderAdapterInfo.get_info().backend` 的**逐字值**
//!   ⇒ 必须为 `Vulkan`（`§1.1`／`§1.2` 已把后端**钉在** `VULKAN`：选不到 = **结构性红灯**）。
//! * `U-3-C` **可失败对照臂**：同一探针把 `backends` 换成 `Some(Backends::DX12)`
//!   ⇒ 适配器自报的 `backend` **必须**随之变为 `Dx12`（否则「后端被钉住」这条读数**没有判别力**）。
//! * `U-3-D` **可失败对照臂**：`Some(Backends::empty())` ⇒ 初始化**必须失败**
//!   （否则「能不能选到某后端」这条读数**没有判别力**）。
//!
//! **判定用词（只给实测原词，`§6`：不算 `pass`）**：`可选(Vulkan)` ∕ `不可选(<逐字错误>)` ∕ `超时` ∕ `未测`。
//! ★ 逐条「**不算 `pass`**」：本探针**不**判 `M5`（`M5` 还要求**有窗口面**的成对两轮摘要）。
//! ★ **不得**推广为「本项目不能渲染」（`§6`：未测 ≠ 不可行 ≠ 不能）。

use bevy::app::TaskPoolPlugin;
use bevy::asset::AssetPlugin;
use bevy::image::ImagePlugin;
use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::render::renderer::{RenderAdapterInfo, RenderInstance};
use bevy::render::settings::{Backends, WgpuSettings};

/// 一次「设后端 ⇒ 建 render plugin ⇒ 读适配器自报的 backend」实验。
/// 返回 `Ok(backend 逐字)` 或 `Err(逐字原因)`。
///
/// ★ **不跑任何 schedule**（`finish()` ＋ `cleanup()` 即读）—— 这既是**有界控制**（无 loop、
///   无事件等待、无帧），也避开了「无窗口却跑 `camera_system`」所需的 `WindowResized` 消息面
///   （那与本项判据**无关**，只会污染读数）。
fn 选(标签: &str, backends: Backends) -> Result<String, String> {
    println!("  [{标签}] 设定 backends = {backends:?}");
    let mut app = App::new();
    // ★ 依赖闭包（**实测得来**，`P-18` 不粉饰）：`RenderPlugin` 初始化时**要求** `AssetServer`
    //   已在 world 里（否则逐字 panic：`Requested resource bevy_asset::server::AssetServer
    //   does not exist in the World`）⇒ 必须补 `AssetPlugin` 与图像资产面。
    //   ★ 这是**最小可运行闭包**：**不含** `WinitPlugin`（本探针无窗口 ⇒ `U-3` 与 `U-2` 的
    //   判定面**互不污染**，`U-3` 的读数**只**反映「wgpu 能否选到后端」）。
    app.add_plugins((
        TaskPoolPlugin::default(),
        AssetPlugin::default(),
        ImagePlugin::default(),
        RenderPlugin {
            render_creation: WgpuSettings {
                backends: Some(backends),
                ..default()
            }
            .into(),
            ..default()
        },
    ));

    let 结果 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        // ── 初始化（= 触发 wgpu 建 Instance ＋ 枚举 ＋ 选适配器 ＋ 建 device） ──
        app.finish();
        app.cleanup();
        // ★ `RenderInstance` ∕ `RenderAdapterInfo` 住在 **render world**（子 App）里。
        let render_app = app.sub_app(bevy::render::RenderApp);
        let inst = render_app.world().get_resource::<RenderInstance>();
        let info = render_app.world().get_resource::<RenderAdapterInfo>();
        match inst {
            Some(i) => {
                let a = i.enumerate_adapters(Backends::all());
                println!("  [{标签}] 枚举面（口径 = `RenderInstance::enumerate_adapters(Backends::all())` 条目数）= {}", a.len());
                for (k, ad) in a.iter().enumerate() {
                    let n = ad.get_info();
                    println!("    #{k} backend = {:?}｜device_type = {:?}｜name = 「{}」", n.backend, n.device_type, n.name);
                }
            }
            None => println!("  [{标签}] ★ `RenderInstance` 资源缺失（render world 未建起来）"),
        }
        // ★ 读「本次实际选定的适配器自报的 backend」——`RenderAdapterInfo` 是
        //   `Deref<Target = AdapterInfo>` 的 newtype（`WgpuWrapper`）⇒ 字段**直接可达**。
        match info {
            Some(i) => {
                println!(
                    "  [{标签}] 选定适配器：backend = {:?}｜name = 「{}」｜device_type = {:?}｜vendor = {}｜device = {}",
                    i.backend, i.name, i.device_type, i.vendor, i.device
                );
                Ok(format!("{:?}", i.backend))
            }
            None => Err("`RenderAdapterInfo` 资源缺失（适配器 ∕ device 未建成）".to_string()),
        }
    }));

    match 结果 {
        Ok(r) => r,
        Err(_) => Err("★ 初始化 panic（见上面的 panic 文本；★ 这是**该后端**的读数，不是通用失败）".to_string()),
    }
}

/// ★ **每个「臂」一个独立进程**（`P-14②` 意义上的**执行控制**）：`bevy` 的默认 panic 钩子
/// 会**直接终止进程**（`catch_unwind` **抓不住** ⇒ 实测：`Backends::empty()` 那臂在
/// **同一进程内**会把整轮读数一起带走）。⇒ 臂与臂**不得**同进程；由外层**逐臂**跑
/// `cargo run --example … -- --arm <臂>`（严格串行 ＋ 后台 job ＋ 墙钟超时 ＋ `job_kill`）。
fn 主() -> (String, i32) {
    // ★ 臂的选择走**环境变量**（`W7T1_ARM`），不走 CLI 参数 —— 实测 `cargo run … -- --arm vk`
    //   在 **PowerShell** 下参数未到达进程（读数 = 用法串 ⇒ `exit 2`）⇒ 换成不依赖 shell 引号
    //   规则的通路（执行控制的一部分）。
    let 臂 = std::env::var("W7T1_ARM").unwrap_or_default();
    match 臂.as_str() {
        // ── `U-3-B` 主判据：钉 `VULKAN` ──
        "vk" => {
            let r = 选("U-3-B 钉 VULKAN", Backends::VULKAN);
            println!("[U-3-B] 主判据 钉 VULKAN ⇒ {}", 词(r.as_ref()));
            match r {
                Ok(b) if b == "Vulkan" => ("可选(Vulkan)".to_string(), 0),
                Ok(b) => (format!("★ 选到了别的后端({b}) ⇒ 结构性红灯"), 1),
                Err(e) => (format!("不可选({e})"), 1),
            }
        }
        // ── `U-3-C` 可失败对照臂：钉 `DX12` ⇒ 自报 backend 必须随之变 ──
        "dx12" => {
            let r = 选("U-3-C 钉 DX12（可失败对照）", Backends::DX12);
            println!("[U-3-C] 对照臂 钉 DX12 ⇒ {}", 词(r.as_ref()));
            match r {
                Ok(b) if b == "Dx12" => ("可选(Dx12)（对照成立：后端设定真的生效）".to_string(), 0),
                Ok(b) => (format!("★ 对照失败：钉 DX12 却选到 {b}"), 1),
                Err(e) => (format!("不可选({e})（★ 对照未成立）"), 1),
            }
        }
        // ── `U-3-D` 可失败对照臂：空后端集 ⇒ **必须失败**（预期：进程被 bevy 的 panic 钩子终止） ──
        "empty" => {
            let r = 选("U-3-D 空后端集（可失败对照）", Backends::empty());
            println!("[U-3-D] 对照臂 空集 ⇒ {}", 词(r.as_ref()));
            // ★ 本臂**预期非 0 退出**：若它反而「成功」，说明读数无判别力 ⇒ 显式红（`exit 2`）。
            match r {
                Ok(b) => (format!("★ 对照失败：空后端集竟然选到 {b}（无判别力）"), 2),
                Err(_) => ("如期失败（有判别力）".to_string(), 0),
            }
        }
        _ => (
            "★ 用量：设环境变量 `W7T1_ARM={vk|dx12|empty}` 后 `cargo run --example w7t1_u3_vulkan`".to_string(),
            2,
        ),
    }
}

fn 词(r: Result<&String, &String>) -> String {
    match r {
        Ok(b) => format!("可选({b})"),
        Err(e) => format!("不可选({e})"),
    }
}

fn main() {
    println!("=== `U-3` 探针（`examples/w7t1_u3_vulkan.rs`；口径见文件头）===");
    println!("[环境] 平台 = {}｜bevy = 0.18.1｜wgpu = 27.0.1（经 `bevy::render` 面）", std::env::consts::OS);
    let (结论, 码) = 主();
    println!("[U-3 结论] wgpu 选到 = {结论}");
    println!("★ 逐条「不算 `pass`」：本探针**不**判 `M5`（`M5` 要求**有窗口面**成对两轮摘要）。");
    println!("★ 「不可选」**不得**推广为「本项目不能渲染」（`§6`：未测 ≠ 不可行 ≠ 不能）。");
    std::io::Write::flush(&mut std::io::stdout()).ok();
    // ★ 显式退码：让外层 job 的退出码**可判**。
    std::process::exit(码);
}

// ★ 本探针**不**另起线程、不自设线程超时：bevy 初始化在同线程执行 ⇒ panic 语义清晰；
//   **有界**由外层的后台 job ＋ 墙钟超时 ＋ `job_kill` 保证（执行控制，见回报）。
