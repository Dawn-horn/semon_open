//! `M5` 探针：**有窗口面成对两轮摘要**（机器实现 = 判据面
//! `docs/design/渲染自研-判据面与里程碑.md` 的 `§11` 预注册；★ 判据面**先于**本文件落盘）。
//!
//! 归属：`t2`（波次 9 · 成员「渲染实现」）。★ **只放 `examples/`**（**位置控制**）；`src/**` **零字节**。
//! ★ **零依赖新增** —— 一律走 `bevy` 与 `semon` 的公开面。
//! ★ **波次 13 续做新队 `t15`（② Bevy 移植 · 步骤 B1）时效订正**：本探针的**计算逻辑**（摘要 ∕ 提取 ∕
//!   逐位比较 ∕ 臂注入）已迁入 `semon::render::m5`（`src/render/m5.rs`，**逐字搬运**）；上行「`src/**`
//!   **零字节**」＝ **当时值**（`P-20`）。本文件保留 `App::run()` ∕ `winit` ∕ `exit()` ∕ `println!` 包装
//!   （判据面 `§11.5` 位置控制）。
//!
//! ## 口径（逐条写明，`P-19`；一切计数都给**计数对象**）
//! * `M5-A` **窗口面前置**：主窗实体存在（口径 = `Query<(), With<RawHandleWrapper>>` 的**实体条数**）
//!   ＋ 主窗自报 `resolution` ∕ `scale_factor`；后端设定 = 钉 `Backends::VULKAN`（与判据面 `§1.2` 同）。
//! * `M5-I` **成对两轮摘要（主判据）**：`7` 项（口径 = **被逐位比较的摘要项数**）轮1 == 轮2
//!   **逐位**相同；★ 两轮**各自独立跑**（`dual提取` ∕ `转换` ∕ 入 `Assets<Mesh>` 各两次）。
//!   ★ 摘要项一律**从资产库（`Assets<Mesh>`）回读**（引擎侧对象），**不是**源数组。
//!   ★ 前 `3` 项 = `SHA256(属性规范化字节串)`，构造规则**唯一权威源** = 判据面 `§3.4`
//!   （计算逻辑**自写**该构造，**不调用** `render::m1` 的 `规范化字节串_*` ⇒ 可作 `§3.4` 的
//!   **独立重写级**对账：与 `§3.4` 登记的 `E1`~`E7` 逐位比对）。
//! * `M5-II` **判别力前提**：两轮**时刻必须不同**（口径 = **同进程** `Instant` 读数，纳秒；
//!   同值 ⇒ 恒真、无判别力 ⇒ **响亮失败**）。★ `P-17`：本机时钟曾跳变 ⇒ **不用**系统时钟。
//! * `M5-III` **判定面规模**（`P-23`）：实测规模 == `7`；`0` ⇒ **响亮失败**；`< 7` ⇒ 响亮失败并点名称失项。
//!   ★ **波次 13 `t2`（承波次 12 `t5` 的 `F-2`）**：本节现役字面已**本体改写**为「规模 `≠ 7` ⇒ 响亮失败 ∧
//!   **逐字给出失项名清单**（预注册 `7` 名 ∖ 实际名集合）∧ **逐字给出多出项名清单** ∧ **两条名清单**」
//!   ⇒ 探针**真印**三条清单（`[M5-III 失项名清单]` ∕ `[M5-III 多出项名清单]` ∕ `[M5-III 名清单·逐名对账]`），
//!   空集合逐字印 `（无）`；★ 旧形态（只印标签「点名消失 ∕ 多出项」、无名清单）**已不满足**现役字面。
//! * `M5-IV` **有界控制**：固定 `最大帧数` ＋ 进程内墙钟预算；**禁 `loop`**、禁无限等待事件。
//!
//! ## 臂（环境变量 `W9T2_M5_ARM`；★ **每臂一个进程** —— `winit` 事件循环每进程只许建一次）
//! * `control`（默认）**控制臂**：未变异 ⇒ 必绿（`7/7` 相同 ∧ 时刻不同 ∧ 规模 `7`）。
//! * `runtime-field` **`A1`**：格式标记后附**该轮时刻** ⇒ `位置摘要` ∕ `法向摘要` ∕ `索引摘要` **必红**。
//! * `frame-delta` **`A2`**：第 `2` 轮**回读之后**首个顶点 `x += 1e-3` 格 ⇒ `位置摘要` **必红**，其余 `6` 项必须不变。
//! * `frozen-clock` **`A3`**：两轮时刻取同一读数 ⇒「两轮时刻必须不同」**必红**（摘要仍须 `7/7` 相同）。
//! * ★ **`scale-drop`（波次 12 `t5` 追加；在册⑥）**：单项**规模缺项**臂 —— 在 `7` 项**构造之后**丢弃末 `1` 项
//!   ⇒ 规模 `6` ⇒ 判据 `III`（`P-23`）**必红**（`不可判(判定面规模 6 ≠ 预注册 7…)`，`exit = 2`）。
//! * ★ **`scale-drop-all`（波次 12 `t5` 追加；在册⑥）**：**规模 `0`** 臂 —— 丢弃**全部** `7` 项 ⇒ 判据 `III` **必红**
//!   （`§11.2`：规模 `0` ⇒ **响亮失败**，`exit = 2`）。
//!   ★ 这两具臂**只**为「判定面规模 `0` ∕ `< 7` ⇒ 响亮失败」分支补**可失败对照**；★ `M5` 判定式与既有四臂
//!   （`control` ∕ `A1` ∕ `A2` ∕ `A3`）的注入逻辑**一字未动**（纯追加，见 `.w12-t5-preimage/README.md`）。
//! * ★ **`scale-drop-first`（波次 13 `t2` 追加）**：与 `scale-drop` **同形**（丢弃 `1` 项 ⇒ 规模 `6`），
//!   但丢的是**首项**（`位置摘要`）而非末项（`非流形棱`）—— ★ 用途 = 本单**判别力对照**：换一项 ⇒
//!   失项名清单**必须随之改变**（证明新判据**非恒真**，`P-24`）。★ 本臂**不在**判据面 `§11.3` 的预注册表内
//!   （表内只有 `A1`~`A5` ∩ `C0`）；它属**本单的对照仪器面**（`.w13-t2-preimage/`），**不主张**判据面效力。
//!
//! ## 判定用词（只给实测原词；判据面 `§11.4`：未达 ⇒ 逐字「不算 `pass`」）
//! * 绿：`两轮逐位相同(7/7)`；红：`红在：<项名清单>`；不可判：`不可判(<原因>)`；另有 `超时`。
//! ★ **不得**推广为「本项目不能渲染」（判据面 `§6`：**未测 ≠ 不可行 ≠ 不能**）。

// ★ 波次 11（`t2`）：`F-3` 出口（在册队列 ⑤）—— 判据面锚的**共享读取器**（单一实现点，`P-15`；
//   `V-1` ∕ `V-2` 探针 `examples/w11t2_v1v2_probe.rs` **共用同一份实现**）。
//   ★ 取不到判据面 ⇒ 该读取器**响亮失败**（`P-24④`），但**不改**本探针的 `M5` 判定（两个条目）。
#[allow(dead_code)]
#[path = "w11t2_common/anchor.rs"]
mod 判据面锚;

use std::sync::Arc;
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::{Duration, Instant};

use bevy::app::AppExit;
// ★ 实测（`P-18` 不粉饰）：`Mesh` **不在** `bevy::prelude` 稳定面 ⇒ 显式引（原三件 `Indices` ∕ `Mesh` ∕
//   `VertexAttributeValues` 中，后两件已随计算逻辑迁入 `semon::render::m5`；本文件只余 `Assets<Mesh>`
//   的类型参数需要 `Mesh`）。
use bevy::mesh::Mesh;
use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::render::settings::{Backends, WgpuSettings};
use bevy::window::{ExitCondition, PrimaryWindow, RawHandleWrapper, WindowPlugin};

use semon::render::m1;
use semon::render::m5;

/// 有界控制：固定上限帧数（**不是** `loop`）
const 最大帧数: u32 = 6;
/// 有界控制：进程内墙钟预算（外层另有后台 job ＋ 超时 ＋ `job_kill`）
const 墙钟预算: Duration = Duration::from_secs(60);

// ═════════════════════ App ═════════════════════

#[derive(Resource)]
struct 探针状态 {
    帧: u32,
    基: Instant,
    臂: String,
    轮1: Option<m5::一轮>,
    轮2: Option<m5::一轮>,
    句柄条数: usize,
    主窗: String,
    码: Arc<AtomicI32>,
}

fn 建相机(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(0.0, 18.0, 34.0).looking_at(Vec3::new(0.0, 0.0, 0.0), Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight {
            illuminance: 12_000.0,
            shadows_enabled: true,
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -1.0, 0.6, 0.0)),
    ));
}

fn 每帧(
    mut 状态: ResMut<探针状态>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
    句柄: Query<(), With<RawHandleWrapper>>,
    主窗: Query<&Window, With<PrimaryWindow>>,
    mut 退出: MessageWriter<AppExit>,
) {
    状态.帧 += 1;
    let 帧 = 状态.帧;

    if 帧 == 1 {
        状态.句柄条数 = 句柄.iter().count();
        状态.主窗 = 主窗
            .iter()
            .next()
            .map(|w| {
                format!(
                    "{}x{}｜scale_factor = {}",
                    w.resolution.physical_width(),
                    w.resolution.physical_height(),
                    w.resolution.scale_factor()
                )
            })
            .unwrap_or_else(|| "（无 PrimaryWindow 实体）".to_string());
        println!(
            "  [M5-A 窗口面前置] 带 `RawHandleWrapper` 的实体数（口径 = `Query<(), With<RawHandleWrapper>>` 的实体条数）= {}｜主窗 = {}｜后端设定 = 钉 `Backends::VULKAN`（与判据面 `§1.2` 同）",
            状态.句柄条数, 状态.主窗
        );
        println!(
            "  [输入形态] 窗口 `W` = {:?}｜球心 = {:?}｜半径 = {}｜场精度位 = {}｜提取 = {:?}｜最小挖除尺度 = {}｜世界变换 = default()（判据面 `§2.1` 的 `M1` 行「输入形态」列）",
            m1::M1_窗口,
            m1::M1_球心,
            m1::M1_半径,
            m1::参数().场精度位,
            m1::参数().提取,
            m1::参数().最小挖除尺度
        );
    }

    if 帧 == 2 {
        let 结果 = m5::跑一轮(
            1,
            &mut meshes,
            &mut materials,
            &mut commands,
            状态.基,
            状态.臂 == "runtime-field",
            false,
            false,
            None,
        );
        match 结果 {
            Ok(轮) => 状态.轮1 = Some(轮),
            Err(e) => {
                println!("  [轮1] ★ 不可判({e})");
                状态.码.store(2, Ordering::SeqCst);
            }
        }
    }

    if 帧 == 4 {
        let 轮1时刻 = 状态.轮1.as_ref().map(|r| (r.起ns, r.止ns));
        let 结果 = m5::跑一轮(
            2,
            &mut meshes,
            &mut materials,
            &mut commands,
            状态.基,
            状态.臂 == "runtime-field",
            状态.臂 == "frame-delta",
            状态.臂 == "frozen-clock",
            轮1时刻,
        );
        match 结果 {
            Ok(轮) => 状态.轮2 = Some(轮),
            Err(e) => {
                println!("  [轮2] ★ 不可判({e})");
                状态.码.store(2, Ordering::SeqCst);
            }
        }
    }

    if 帧 == 5 && 状态.轮1.is_some() && 状态.轮2.is_some() {
        let (轮1, 轮2) = (状态.轮1.as_ref().unwrap(), 状态.轮2.as_ref().unwrap());
        let (词, 码) = m5::判定(轮1, 轮2, &状态.臂);
        println!("  [判定] {词}｜exit = {码}");
        状态.码.store(码, Ordering::SeqCst);
        // ★ `t15`（B1）：`预注册规模` 已随计算逻辑迁入 `semon::render::m5` ⇒ 此处**局部绑定**（下方两条
        //   内联格式串 `{预注册规模}` 的捕获源；★ 探针内已无同名 `const` ⇒ 无 `P-22` 命名碰撞）。
        let 预注册规模 = m5::预注册规模;

        // ★ 波次 12 `t5`（在册⑥）：**规模异常臂**（`scale-drop` ∕ `scale-drop-all`）⇒ 判据 `III` 已在上一行
        //   **响亮失败**（码 = `{码}`）⇒ 此处**按该码立即退出**：下方 `E1`~`E7` 对账的下标固定为 `0..预注册规模`
        //   （`7`），在**短** `项` 上会越界 panic ⇒ ★ 「**不得**以编译错误 ∕ panic 当臂」（判据面 `§11.3`）
        //   正是为此：本早退**只**在本臂发生，且发生在**判定之后** ⇒ **不改**判定结果。
        if 轮1.项.len() != m5::预注册规模 {
            println!(
                "  [臂·scale-drop] ★ 规模异常臂：判据 `III` 已**响亮失败**（本轮规模 {} ≠ 预注册 {预注册规模}）⇒ 按 `M5` 判定码 `{码}` **立即退出**（★ 下方 `E1`~`E7` 对账的下标固定 `0..{预注册规模}`，本臂不适用；★ 该早退不改变判定）",
                轮1.项.len()
            );
            std::io::Write::flush(&mut std::io::stdout()).ok();
            println!("[E1~E7 对账] 跳过（规模异常臂 ⇒ 判定后早退，见判据面 §11.4 F-4 登记）");
            std::process::exit(码);
        }

        // ── 与判据面 `§3.4` 登记的 `E1`~`E7` 对账（★ `semon::render::m5` **自写**字节串构造 ⇒ 独立重写级） ──
        let 期望 = [
            m5::期望E1位置摘要,
            m5::期望E2法向摘要,
            m5::期望E3索引摘要,
            m5::期望E4三角数,
            m5::期望E5顶点数,
            m5::期望E6开放边,
            m5::期望E7非流形棱,
        ];
        let 对账: Vec<String> = (0..m5::预注册规模)
            .map(|k| {
                format!(
                    "{}: {}",
                    m5::摘要项名[k],
                    if 轮1.项[k].1 == 期望[k] { "同" } else { "★异" }
                )
            })
            .collect();
        println!("  [§3.4 `E1`~`E7` 对账·自写实现（独立重写级）] {}", 对账.join("｜"));
        if 状态.臂 == "control" {
            let 全同 = (0..m5::预注册规模).all(|k| 轮1.项[k].1 == 期望[k]);
            println!("  [§3.4 对账结论] 轮1 与 `§3.4` 登记的 `E1`~`E7` 逐位{}", if 全同 { "**全同**" } else { "★**不全同**（见上表逐项）" });
        }
    }

    // ── 有界出口（固定帧数 ＋ 墙钟预算；**无 `loop`**） ──
    if 帧 >= 最大帧数 {
        if 状态.码.load(Ordering::SeqCst) < 0 {
            println!("  [有界] 到达帧上限时判定尚未跑（缺轮）⇒ 记「不可判」");
            状态.码.store(2, Ordering::SeqCst);
        }
        println!("  [有界] 到达固定帧数 {最大帧数} ⇒ 写 `AppExit::Success`");
        退出.write(AppExit::Success);
    } else if 状态.基.elapsed() > 墙钟预算 {
        println!("  [有界] 墙钟预算 {墙钟预算:?} 到达（帧数 {帧}）⇒ 结论记「超时」");
        状态.码.store(3, Ordering::SeqCst);
        退出.write(AppExit::Success);
    }
}

fn 跑(臂: &str) -> i32 {
    let 基 = Instant::now();
    let 码 = Arc::new(AtomicI32::new(-1));
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "M5 探针（有窗口面成对两轮摘要）".to_string(),
                    resolution: bevy::window::WindowResolution::new(900, 600),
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
    app.insert_resource(探针状态 {
        帧: 0,
        基,
        臂: 臂.to_string(),
        轮1: None,
        轮2: None,
        句柄条数: 0,
        主窗: String::new(),
        码: 码.clone(),
    });
    app.add_systems(Startup, 建相机);
    app.add_systems(Update, 每帧);
    // ★ `App::run()` **消费** `app`（签名取 `self`）⇒ 退出码用 `Arc<AtomicI32>` 在 app 之外观察。
    let 结局 = app.run();
    println!("  [M5-A] `App::run()` 返回 = {结局:?}");
    let 码 = 码.load(Ordering::SeqCst);
    if 码 < 0 { 2 } else { 码 }
}

fn main() {
    println!("=== `M5` 探针（`examples/w9t2_m5_probe.rs`；判据面 `§11` 的机器探针；口径见文件头）===");
    println!(
        "[环境] 平台 = {}｜bevy = 0.18.1｜有界 = 固定 {} 帧 ＋ 进程内墙钟 {:?}（外层另有后台 job ＋ 超时 ＋ `job_kill`）",
        std::env::consts::OS,
        最大帧数,
        墙钟预算
    );
    // ★ 波次 11（`t2`）：`F-3` 出口 —— **运行时自印判据面现役锚**（在任何读数 ∕ 任何窗口 ∕ 任何臂之前）。
    //   ★ 该自印**不改**本探针的判定式：`§11` 的 `7` 项摘要 ∕ `3` 臂 ∕ 有界控制**一字未动**。
    match 判据面锚::打印文件锚(
        "M5 探针启动",
        判据面锚::判据面相对路径,
        &判据面锚::判据面键,
        判据面锚::判据面节标记,
    ) {
        Ok(_) => {}
        Err(_) => println!(
            "  [判据面锚·M5 探针启动] ★ 已记「不可判」；★ 逐字：本探针的 `M5` 判定**不因此改判**（`F-3` 与 `M5` 是判据面两个不同条目）"
        ),
    }
    let 臂 = std::env::var("W9T2_M5_ARM").unwrap_or_else(|_| "control".to_string());
    let 合法 = ["control", "runtime-field", "frame-delta", "frozen-clock"];
    // ★ 波次 12 `t5`（在册⑥）`M5` 补臂：臂白名单**只加不改** —— 影子绑定（★ 上一条 `合法` 数组**一字未动**）。
    let mut 合法 = 合法.to_vec();
    合法.push("scale-drop");
    合法.push("scale-drop-all");
    // ★ 波次 13 `t2`：判别力对照专用臂（`scale-drop` 的**换项**变体）—— 同样**只加不改**（影子绑定）。
    合法.push("scale-drop-first");
    if !合法.contains(&臂.as_str()) {
        println!(
            "★ 波次 12 `t5` 追加臂（在册⑥）：`scale-drop`（丢末 `1` 项 ⇒ 规模 `6`）∕ `scale-drop-all`（丢全部 `7` 项 ⇒ 规模 `0`）⇒ 二者**如期红**（判据 `III`「判定面规模 ≠ 预注册 `7`」**响亮失败**，`exit = 2`）；★ 下一行用量串**逐字未改**（`P-20`）"
        );
        let 用量 = "★ 用量：设环境变量 `W9T2_M5_ARM={control|runtime-field|frame-delta|frozen-clock}` 后 `cargo run --example w9t2_m5_probe`（★ 每臂一个进程：`winit` 事件循环每进程只许建一次）";
        println!("{用量}");
        // ★ 波次 13 `t8`：可发现面 = 可执行面（上一行用量串逐字未改，`P-20`）。
        println!("★ 波次 13 `t8` 追加臂提示（★ 上面用量串**逐字未改**，本行是**新增 1 行**）：`W9T2_M5_ARM='scale-drop'` ⇒ 期望 `exit = 2`｜`W9T2_M5_ARM='scale-drop-all'` ⇒ 期望 `exit = 2`｜`W9T2_M5_ARM='scale-drop-first'` ⇒ 期望 `exit = 2`（★ 三者均为「判据 `III` 规模项必红」的**如期失败**）；★ **每臂一个进程** ⇒ 逐臂各跑一次 `cargo run --example w9t2_m5_probe`（★ 臂由**环境变量**选择；★ **不支持**把臂名当命令行参数）");
        std::process::exit(2);
    }
    println!("[臂] {臂}（★ 每臂一个独立进程）");

    let 码 = 跑(&臂);

    println!("[M5 判定·{臂}] exit = {码}（`0` = 该臂**达到其预注册期望**；`1` = 控制臂未绿；`2` = 对照失败 ∕ 不可判；`3` = 超时）");
    println!("★ 逐条「不算 `pass`」：本探针**只**判 `M5`（有窗口面成对两轮摘要，判据面 `§11`）；它**不**判 `M2` ∕ `M3` ∕ `M4`。");
    println!("★ 「不可判 ∕ 不可建 ∕ 不可选 ∕ 超时」**不得**推广为「本项目不能渲染」（未测 ≠ 不可行 ≠ 不能）。");
    std::io::Write::flush(&mut std::io::stdout()).ok();
    std::process::exit(码);
}
