//! `M5` 探针：**有窗口面成对两轮摘要**（机器实现 = 判据面
//! `docs/design/渲染自研-判据面与里程碑.md` 的 `§11` 预注册；★ 判据面**先于**本文件落盘）。
//!
//! 归属：`t2`（波次 9 · 成员「渲染实现」）。★ **只放 `examples/`**（**位置控制**）；`src/**` **零字节**。
//! ★ **零依赖新增** —— 一律走 `bevy` 与 `semon` 的公开面。
//!
//! ## 口径（逐条写明，`P-19`；一切计数都给**计数对象**）
//! * `M5-A` **窗口面前置**：主窗实体存在（口径 = `Query<(), With<RawHandleWrapper>>` 的**实体条数**）
//!   ＋ 主窗自报 `resolution` ∕ `scale_factor`；后端设定 = 钉 `Backends::VULKAN`（与判据面 `§1.2` 同）。
//! * `M5-I` **成对两轮摘要（主判据）**：`7` 项（口径 = **被逐位比较的摘要项数**）轮1 == 轮2
//!   **逐位**相同；★ 两轮**各自独立跑**（`dual提取` ∕ `转换` ∕ 入 `Assets<Mesh>` 各两次）。
//!   ★ 摘要项一律**从资产库（`Assets<Mesh>`）回读**（引擎侧对象），**不是**源数组。
//!   ★ 前 `3` 项 = `SHA256(属性规范化字节串)`，构造规则**唯一权威源** = 判据面 `§3.4`
//!   （本文件**自写**该构造，**不调用** `render::m1` 的 `规范化字节串_*` ⇒ 可作 `§3.4` 的
//!   **独立重写级**对账：与 `§3.4` 登记的 `E1`~`E7` 逐位比对）。
//! * `M5-II` **判别力前提**：两轮**时刻必须不同**（口径 = **同进程** `Instant` 读数，纳秒；
//!   同值 ⇒ 恒真、无判别力 ⇒ **响亮失败**）。★ `P-17`：本机时钟曾跳变 ⇒ **不用**系统时钟。
//! * `M5-III` **判定面规模**（`P-23`）：实测规模 == `7`；`0` ⇒ **响亮失败**；`< 7` ⇒ 响亮失败并点名称失项。
//!   ★ **波次 13 `t2`（承波次 12 `t5` 的 `F-2`）**：本节现役字面已**本体改写**为「规模 `≠ 7` ⇒ 响亮失败 ∧
//!   **逐字给出失项名清单**（预注册 `7` 名 ∖ 实际名集合）∧ **逐字给出多出项名清单** ∧ **两条名清单**」
//!   ⇒ 本探针**真印**三条清单（`[M5-III 失项名清单]` ∕ `[M5-III 多出项名清单]` ∕ `[M5-III 名清单·逐名对账]`），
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
// ★ 实测（`P-18` 不粉饰）：`VertexAttributeValues` 与 `Indices` **不在** `bevy::prelude` 里
//   （`src/render/m1.rs` 同样显式导入）⇒ 必须自 `bevy::mesh` 显式引。
use bevy::mesh::{Indices, Mesh, VertexAttributeValues};
use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::render::settings::{Backends, WgpuSettings};
use bevy::window::{ExitCondition, PrimaryWindow, RawHandleWrapper, WindowPlugin};
use sha2::{Digest, Sha256};

use semon::render::m1;
use semon::world::extract::dual提取;
use semon::world_bevy::{世界变换, 转换};

/// 判定面规模**预注册**（判据面 `§11.2`：= 属性摘要 `3` ＋ 提取报告整数 `4`）
const 预注册规模: usize = 7;
/// 有界控制：固定上限帧数（**不是** `loop`）
const 最大帧数: u32 = 6;
/// 有界控制：进程内墙钟预算（外层另有后台 job ＋ 超时 ＋ `job_kill`）
const 墙钟预算: Duration = Duration::from_secs(60);
/// 摘要项名（与判据面 `§2.1` 的 `M1` 行 ∕ `§3.2` 判据 `B` 逐字一致，`P-15` 不另立第二套）
const 摘要项名: [&str; 预注册规模] = [
    "位置摘要",
    "法向摘要",
    "索引摘要",
    "三角数",
    "顶点数",
    "开放边",
    "非流形棱",
];

/// ★ 波次 13 `t2`：判据 `III` 的**两个名清单**（判据面 `§11.1` 现役字面）。
/// 口径（`P-19`）：**项名**（不是项值）；★ 空集合**逐字**返 `（无）`（**不得**返空串 ⇒ 空串会被读成"漏印"）。
/// ★ **自足性**：输入是 `(预注册名, 实际名)` 两个切片 ⇒ 即使预注册名数组 ∕ 实际名集合被改，本函数仍**照实**求差
/// （`P-24`：判据必须能**真红**，不得依赖"上游一定是对的"）。
fn 名清单(预注册名: &[&str], 实际名: &[String]) -> (Vec<String>, Vec<String>) {
    let 失项: Vec<String> = 预注册名
        .iter()
        .filter(|n| !实际名.iter().any(|m| m == *n))
        .map(|n| (*n).to_string())
        .collect();
    let 多出: Vec<String> = 实际名
        .iter()
        .filter(|m| !预注册名.iter().any(|n| n == &m.as_str()))
        .cloned()
        .collect();
    (失项, 多出)
}
/// 格式标记的**常量**基线（判据面 `§3.4`；★ 常量 ∕ **非运行态字段**）
const 格式标记: &str = "W6-M1-ATTR/v1";
/// 判据面 `§3.4` 登记的端到端已知值向量 `E1`~`E7`（来源 = `t2`，等级 = **可复现**）
/// ★ 本文件**自写**字节串构造后与之比对 ⇒ 对 `§3.4` 的那一步是**独立重写级**对账。
const 期望E1位置摘要: &str = "3e4f51d0b6b84158059adce25017965b1f9b8fe36a1a2fa2bad6a6589386ad7e";
const 期望E2法向摘要: &str = "9b66eb0ff00228d33e81057bae50753d007176859fcc94d4af4250368cf41e3f";
const 期望E3索引摘要: &str = "0f9b9ba0824278fff6fd9526c6565a7a74d3327ba059626b193f2c9415731f9b";
const 期望E4三角数: &str = "1308";
const 期望E5顶点数: &str = "656";
const 期望E6开放边: &str = "0";
const 期望E7非流形棱: &str = "0";

// ═════════════════════ 属性规范化字节串（判据面 `§3.4` 的**自写**实现） ═════════════════════

fn 十六进制(字节: &[u8]) -> String {
    let mut 串 = String::with_capacity(字节.len() * 2);
    for b in 字节 {
        串.push_str(&format!("{b:02x}"));
    }
    串
}

fn 摘要(字节串: &[u8]) -> String {
    十六进制(&Sha256::digest(字节串))
}

/// 定长头部：`format!("{}\n{}\n{}\n", 格式标记, 属性名, 元素数)`（★ 含**尾部** `\n`）
fn 头部(标记: &str, 名: &str, 元素数: usize) -> Vec<u8> {
    format!("{标记}\n{名}\n{元素数}\n").into_bytes()
}

/// `f32×3` 属性：逐元素、分量顺序 `[0],[1],[2]`，各写 `f32::to_bits()` 的**小端** `4` 字节
fn 三f32字节串(标记: &str, 名: &str, 值: &[[f32; 3]]) -> Vec<u8> {
    let mut 出 = 头部(标记, 名, 值.len());
    出.reserve(值.len() * 12);
    for v in 值 {
        for k in 0..3 {
            出.extend_from_slice(&v[k].to_bits().to_le_bytes());
        }
    }
    出
}

/// `u32` 索引：逐元素小端 `4` 字节；★ **不按三元组分组** —— 顺序 = 核的面顺序**展平**
fn 索引字节串(标记: &str, 值: &[u32]) -> Vec<u8> {
    let mut 出 = 头部(标记, "INDICES", 值.len());
    出.reserve(值.len() * 4);
    for v in 值 {
        出.extend_from_slice(&v.to_le_bytes());
    }
    出
}

// ═════════════════════ 回读（一律走 `try_*` 系列，判据面 `§1.6` 调用侧 ②） ═════════════════════

fn 读位置(mesh: &Mesh) -> Result<Vec<[f32; 3]>, String> {
    match mesh.try_attribute(Mesh::ATTRIBUTE_POSITION) {
        Ok(VertexAttributeValues::Float32x3(v)) => Ok(v.clone()),
        Ok(_) => Err("`ATTRIBUTE_POSITION` 取到了但不是 `Float32x3`".to_string()),
        Err(e) => Err(format!("`Mesh` 取不到 `ATTRIBUTE_POSITION`（{e:?}）")),
    }
}

fn 读法向(mesh: &Mesh) -> Result<Vec<[f32; 3]>, String> {
    match mesh.try_attribute(Mesh::ATTRIBUTE_NORMAL) {
        Ok(VertexAttributeValues::Float32x3(v)) => Ok(v.clone()),
        Ok(_) => Err("`ATTRIBUTE_NORMAL` 取到了但不是 `Float32x3`".to_string()),
        Err(e) => Err(format!("`Mesh` 取不到 `ATTRIBUTE_NORMAL`（{e:?}）")),
    }
}

fn 读索引(mesh: &Mesh) -> Result<Vec<u32>, String> {
    match mesh.try_indices() {
        Ok(Indices::U32(v)) => Ok(v.clone()),
        Ok(Indices::U16(v)) => Ok(v.iter().map(|x| *x as u32).collect()),
        Err(e) => Err(format!("`Mesh` 取不到索引（{e:?}）")),
    }
}

// ═════════════════════ 一轮 ═════════════════════

struct 一轮 {
    项: Vec<(String, String)>,
    起ns: u128,
    止ns: u128,
}

/// **跑一轮**（判据面 `§11.1`）：两轮**各自独立**跑 `dual提取` ∕ `转换` ∕ 入 `Assets<Mesh>`。
#[allow(clippy::too_many_arguments)]
fn 跑一轮(
    轮次: u8,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    commands: &mut Commands,
    基: Instant,
    用时刻标记: bool,
    注入帧差: bool,
    冻结: bool,
    轮1时刻: Option<(u128, u128)>,
) -> Result<一轮, String> {
    let mut 起ns = 基.elapsed().as_nanos();
    // ① 场（与判据面 `§2.1` 的 `M1` 行「输入形态」列**同 `(P, W)`**；入口 = `render::m1`）
    let 场数据 = m1::场();
    // ② 提取（交付基线 = dual）
    let (核网格, 报告) = dual提取(&场数据, &m1::参数());
    // ③ 适配：核网格 → 引擎 `Mesh`
    let mesh = 转换(&核网格, &世界变换::default())
        .map_err(|e| format!("`转换` 返回 `Err({e})`（判据面 `§11.4`：**不算 `pass`**）"))?;
    // ④ 入资产库（**引擎侧对象**），并挂成可见 3D 实体
    let 句柄 = meshes.add(mesh);
    let 回读 = meshes
        .get(&句柄)
        .ok_or_else(|| "资产库回读失败（`Assets<Mesh>::get` 返回 `None`）".to_string())?;
    let mut 位置 = 读位置(回读)?;
    let 法向 = 读法向(回读)?;
    let 索引 = 读索引(回读)?;
    commands.spawn((
        Mesh3d(句柄),
        MeshMaterial3d(materials.add(StandardMaterial::default())),
        Transform::default(),
    ));

    // ── 臂 `A2`：注入一帧差异（★ 只改**本轮回读副本**的第一个顶点，**不动**资产库里的网格） ──
    if 注入帧差 && 轮次 == 2 {
        if let Some(v) = 位置.first_mut() {
            v[0] += 1e-3;
        }
        println!(
            "  [A2 注入一帧差异] 第 `2` 轮**回读之后**首个顶点 `x += 1e-3` 格 ⇒ 实读首顶点 = {:?}（★ 资产库里的网格未动）",
            位置.first()
        );
    }

    let mut 止ns = 基.elapsed().as_nanos();
    // ── 臂 `A3`：冻结时钟（两轮取**同一**读数） ──
    if 冻结 && 轮次 == 2 {
        if let Some((a, b)) = 轮1时刻 {
            println!("  [A3 冻结时钟] 第 `2` 轮时刻**强置**为轮1的时刻（起 {a} ns ∕ 止 {b} ns）⇒ 判据 `II` 必红");
            起ns = a;
            止ns = b;
        }
    }

    // ── 臂 `A1`：运行态字段注入（格式标记后附**该轮时刻**） ──
    let 标记 = if 用时刻标记 {
        format!("{格式标记}|t={起ns}")
    } else {
        格式标记.to_string()
    };
    if 用时刻标记 {
        println!("  [A1 注入运行态字段] 本题格式标记（本应恒为常量）= 「{标记}」");
    }

    let 项 = vec![
        (
            摘要项名[0].to_string(),
            摘要(&三f32字节串(&标记, "POSITION", &位置)),
        ),
        (
            摘要项名[1].to_string(),
            摘要(&三f32字节串(&标记, "NORMAL", &法向)),
        ),
        (摘要项名[2].to_string(), 摘要(&索引字节串(&标记, &索引))),
        (摘要项名[3].to_string(), 报告.三角数.to_string()),
        (摘要项名[4].to_string(), 报告.顶点数.to_string()),
        (摘要项名[5].to_string(), 报告.开放边.to_string()),
        (摘要项名[6].to_string(), 报告.非流形棱.to_string()),
    ];

    // ★ 波次 12 `t5`（在册⑥）`M5` 补臂：**规模缺项**（`scale-drop` ∕ `scale-drop-all`）。
    //   ★ 上面 `7` 项构造 ∕ `M5` 判定式（`判定()`）**一字未动**；★ 丢弃**只**在本臂发生（既有四臂 `缺点数 = 0` ⇒ `项` 原样）。
    //   ★ 丢弃**发生在本行之后**（下方各打印与 `判定` 一律按**真实规模**读数）⇒ 无第二套口径。
    let 项 = match 臂缺点数() {
        0 => 项,
        缺点 => {
            let 保留 = 项.len().saturating_sub(缺点);
            let 取后缀 = 臂丢弃取后缀();       // ★ 波次 13 `t2`：默认（既有形态）取**前缀** ⇒ 丢**末**项
            println!(
                "  [臂·scale-drop] 追加臂（在册⑥）：项构造后**丢弃{} {缺点} 项** ⇒ 本轮规模 {} → {保留}（★ 判据 `III` 应**响亮失败**）",
                if 取后缀 { "首" } else { "末" },
                项.len()
            );
            if 取后缀 {
                项.into_iter().skip(缺点).collect()      // 丢**首**项（本单判别力对照专用）
            } else {
                项.into_iter().take(保留).collect()      // 丢**末**项（既有 `scale-drop` 形态，逐字等价）
            }
        }
    };

    println!(
        "  [轮{}] 起 = {} ns｜止 = {} ns｜规模 = {}/{}｜采样面：位置 {} ∕ 法向 {} ∕ 索引 {}（口径 = 元素数；观察面）",
        轮次,
        起ns,
        止ns,
        项.len(),
        预注册规模,
        位置.len(),
        法向.len(),
        索引.len()
    );
    println!("  [核报告] 三角数 = {}｜顶点数 = {}｜开放边 = {}｜非流形棱 = {}（口径 = 提取报告同名字段）", 报告.三角数, 报告.顶点数, 报告.开放边, 报告.非流形棱);

    Ok(一轮 { 项, 起ns, 止ns })
}

/// ★ 波次 12 `t5`（在册⑥）`M5` **补臂**：新增臂 `scale-drop`（丢末 `1` 项）∕ `scale-drop-all`（丢全部 `7` 项）
/// 的**缺项数**（口径 = 从构造好的 `7` 项里**丢弃**的项数；`0` = 既有四臂 ⇒ 行为**一字未动**）。
/// ★ 本函数是**纯新增**：不改 `M5` 判定式（`判定()`），也不改既有臂的注入逻辑。
/// ★ **波次 13 `t2`**：追加 `scale-drop-first`（丢**首** `1` 项）—— 只为本单的**判别力对照**构造（见
/// `.w13-t2-preimage/README.md`）：把**被丢弃的项换一项**（末项 → 首项）⇒ 失项名清单**必须随之改变**
/// （`位置摘要` ≠ `非流形棱`），用以证明新判据**非恒真**（`P-24`）。★ 三臂**同为** `1`／`7`／`1` 的"缺项"形态，
/// 不引入第二套判定式（判定式只有 `判定()` 一处）。
fn 臂缺点数() -> usize {
    match std::env::var("W9T2_M5_ARM").unwrap_or_default().as_str() {
        "scale-drop" => 1,
        "scale-drop-first" => 1,
        "scale-drop-all" => 预注册规模,
        _ => 0,
    }
}

/// ★ 波次 13 `t2`：**丢弃哪若干项**（口径 = 保序取前缀）。★ 与 `臂缺点数()` **同源**（只此一处决定丢弃面），
/// 默认（既有臂 ＋ `scale-drop`）＝ 取**前缀 `7 − 缺点数`** ⇒ `scale-drop` 丢的是**末项**（`非流形棱`），
/// 与波次 12 `t5` 的既有形态**逐字等价**；只有 `scale-drop-first` 改为**取后缀** ⇒ 丢的是**首项**（`位置摘要`）。
fn 臂丢弃取后缀() -> bool {
    std::env::var("W9T2_M5_ARM").unwrap_or_default().as_str() == "scale-drop-first"
}

// ═════════════════════ 判定（判据面 `§11.1` 的判据 `I`／`II`／`III`） ═════════════════════

/// 返回 `(判定词, 退出码)`；★ 判定词**只给实测原词**。
fn 判定(轮1: &一轮, 轮2: &一轮, 臂: &str) -> (String, i32) {
    let 规模 = 轮1.项.len();
    println!(
        "  [M5-III 判定面规模] 实测 = {规模}（预注册 {预注册规模}）｜口径 = **被逐位比较的摘要项数**（属性摘要 `3` ＋ 提取报告整数 `4`）"
    );
    if 规模 != 预注册规模 {
        // ★ 波次 13 `t2`（承波次 12 `t5` 的 `F-2` finding）：**判定式本体改写** —— 规模 ≠ 预注册时
        //   **必须真点名**（判据面 `§11.1` 判据 `III` 的现役字面：失项名清单 ＋ 多出项名清单 ＋ 两条名清单）。
        //   ★ 旧形态（**当时值**，只印标签「点名消失 ∕ 多出项」、**无名清单**）**已不满足**现役字面。
        //   ★ 口径（`P-19`）：三条清单的**计数对象 = 项名**（不是项值）；★ 空集合逐字印 `（无）`（不得空行）。
        //   ★ 集合构造：`实际名` 取**实测** `项` 的**名字**（**不是**下标）⇒ 换丢弃项时清单随之改变（非恒真）。
        let 实际名: Vec<String> = 轮1.项.iter().map(|(n, _)| n.clone()).collect();
        let (失项名, 多出项名) = 名清单(&摘要项名, &实际名);
        let 列举 = |v: &[String]| -> String {
            if v.is_empty() { "（无）".to_string() } else { v.join("、") }
        };
        println!(
            "  [M5-III 失项名清单] {}/{} 名：{}（口径 = **项名**；= 预注册 {} 名 ∖ 实际名集合）",
            失项名.len(),
            预注册规模,
            列举(&失项名),
            预注册规模
        );
        println!(
            "  [M5-III 多出项名清单] {} 名：{}（口径 = **项名**；= 实际名集合 ∖ 预注册 {} 名）",
            多出项名.len(),
            列举(&多出项名),
            预注册规模
        );
        println!(
            "  [M5-III 名清单·逐名对账] 预注册（{}）= [{}]｜实际（{}）= [{}]",
            预注册规模,
            摘要项名.join("、"),
            实际名.len(),
            列举(&实际名)
        );
        let 词 = if 多出项名.is_empty() {
            format!(
                "不可判(判定面规模 {规模} ≠ 预注册 {预注册规模}：失项名清单 = {})",
                列举(&失项名)
            )
        } else {
            format!(
                "不可判(判定面规模 {规模} ≠ 预注册 {预注册规模}：失项名清单 = {}；多出项名清单 = {})",
                列举(&失项名),
                列举(&多出项名)
            )
        };
        println!("  [M5-III] ★ 响亮失败：{词}");
        return (词, 2);
    }

    let mut 不同: Vec<String> = Vec::new();
    for k in 0..规模 {
        let 名 = &轮1.项[k].0;
        let v1 = &轮1.项[k].1;
        let v2 = 轮2
            .项
            .iter()
            .find(|(n, _)| n == 名)
            .map(|(_, v)| v.clone())
            .unwrap_or_else(|| "<缺项>".to_string());
        let 同 = *v1 == v2;
        println!("    {名}: 轮1 = {v1}｜轮2 = {v2}｜{}", if 同 { "相同" } else { "★不同" });
        if !同 {
            不同.push(名.clone());
        }
    }

    // 判据 `II`：两轮时刻**必须不同**（起点与终点都不同）
    let 时刻不同 = 轮1.起ns != 轮2.起ns && 轮1.止ns != 轮2.止ns;
    println!(
        "  [M5-II 判别力前提] 轮1 起 = {} ns ∕ 止 = {} ns｜轮2 起 = {} ns ∕ 止 = {} ns ⇒ 时刻不同 = {}",
        轮1.起ns, 轮1.止ns, 轮2.起ns, 轮2.止ns, 时刻不同
    );
    if !时刻不同 {
        println!("  [M5-II] ★ 两轮落在**同一时刻读数** ⇒ 判据恒真、无判别力 ⇒ **响亮失败**（`§1.5` 的 `G-2` 前提）");
    }

    // 判据 `I` 的条数读数（口径 = 相同项数 ∕ 判定面规模；★ 命中 > 0 必须报）
    println!(
        "  [M5-I 成对逐位相同] 相同 = {}/{}｜不同 = {}｜清单 = {}",
        规模 - 不同.len(),
        规模,
        不同.len(),
        if 不同.is_empty() {
            "（无）".to_string()
        } else {
            不同.join("、")
        }
    );

    let 绿成立 = 不同.is_empty() && 时刻不同;
    let 绿词 = if 绿成立 {
        format!("两轮逐位相同({规模}/{规模})")
    } else if !不同.is_empty() {
        format!("红在：{}", 不同.join("、"))
    } else {
        "红在：两轮时刻（判据 `II`）".to_string()
    };

    // ── 臂判定（判据面 `§11.3` 的预注册期望；★ 逐字报「红在哪一项」） ──
    match 臂 {
        "control" => {
            if 绿成立 {
                println!("  [臂·control 控制臂] 必绿 ⇒ **成立**：{绿词}");
                (绿词, 0)
            } else {
                println!("  [臂·control 控制臂] ★ **对照失败**（控制臂未绿）：{绿词}");
                (绿词, 1)
            }
        }
        "runtime-field" => {
            let 预期 = ["位置摘要", "法向摘要", "索引摘要"];
            let 成立 = 时刻不同
                && 不同.len() == 预期.len()
                && 预期.iter().all(|n| 不同.iter().any(|d| d == n));
            println!(
                "  [臂·runtime-field(`A1`)] 预期红在 `位置摘要` ∧ `法向摘要` ∧ `索引摘要`（`3` 项）⇒ 实测 {}｜对照{}",
                不同.len(),
                if 成立 { "**成立**" } else { "★ **失败**" }
            );
            (format!("红在：{}", if 不同.is_empty() { "（无）".to_string() } else { 不同.join("、") }), if 成立 { 0 } else { 2 })
        }
        "frame-delta" => {
            let 成立 = 时刻不同 && 不同.len() == 1 && 不同[0] == "位置摘要";
            println!(
                "  [臂·frame-delta(`A2`)] 预期红在 `位置摘要`（`1` 项）且其余 `6` 项不变 ⇒ 实测 {}｜对照{}",
                不同.len(),
                if 成立 { "**成立**" } else { "★ **失败**" }
            );
            (format!("红在：{}", if 不同.is_empty() { "（无）".to_string() } else { 不同.join("、") }), if 成立 { 0 } else { 2 })
        }
        "frozen-clock" => {
            let 成立 = 不同.is_empty() && !时刻不同;
            println!(
                "  [臂·frozen-clock(`A3`)] 预期：`7` 项摘要仍相同 ∧ 「两轮时刻必须不同」红 ⇒ 实测 不同 = {}｜时刻不同 = {时刻不同}｜对照{}",
                不同.len(),
                if 成立 { "**成立**" } else { "★ **失败**" }
            );
            ("红在：两轮时刻（判据 `II`）".to_string(), if 成立 { 0 } else { 2 })
        }
        _ => ("不可判(未知臂)".to_string(), 2),
    }
}

// ═════════════════════ App ═════════════════════

#[derive(Resource)]
struct 探针状态 {
    帧: u32,
    基: Instant,
    臂: String,
    轮1: Option<一轮>,
    轮2: Option<一轮>,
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
        let 结果 = 跑一轮(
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
        let 结果 = 跑一轮(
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
        let (词, 码) = 判定(轮1, 轮2, &状态.臂);
        println!("  [判定] {词}｜exit = {码}");
        状态.码.store(码, Ordering::SeqCst);

        // ★ 波次 12 `t5`（在册⑥）：**规模异常臂**（`scale-drop` ∕ `scale-drop-all`）⇒ 判据 `III` 已在上一行
        //   **响亮失败**（码 = `{码}`）⇒ 此处**按该码立即退出**：下方 `E1`~`E7` 对账的下标固定为 `0..预注册规模`
        //   （`7`），在**短** `项` 上会越界 panic ⇒ ★ 「**不得**以编译错误 ∕ panic 当臂」（判据面 `§11.3`）
        //   正是为此：本早退**只**在本臂发生，且发生在**判定之后** ⇒ **不改**判定结果。
        if 轮1.项.len() != 预注册规模 {
            println!(
                "  [臂·scale-drop] ★ 规模异常臂：判据 `III` 已**响亮失败**（本轮规模 {} ≠ 预注册 {预注册规模}）⇒ 按 `M5` 判定码 `{码}` **立即退出**（★ 下方 `E1`~`E7` 对账的下标固定 `0..{预注册规模}`，本臂不适用；★ 该早退不改变判定）",
                轮1.项.len()
            );
            std::io::Write::flush(&mut std::io::stdout()).ok();
            println!("[E1~E7 对账] 跳过（规模异常臂 ⇒ 判定后早退，见判据面 §11.4 F-4 登记）");
            std::process::exit(码);
        }

        // ── 与判据面 `§3.4` 登记的 `E1`~`E7` 对账（★ 本文件**自写**字节串构造 ⇒ 独立重写级） ──
        let 期望 = [
            期望E1位置摘要,
            期望E2法向摘要,
            期望E3索引摘要,
            期望E4三角数,
            期望E5顶点数,
            期望E6开放边,
            期望E7非流形棱,
        ];
        let 对账: Vec<String> = (0..预注册规模)
            .map(|k| {
                format!(
                    "{}: {}",
                    摘要项名[k],
                    if 轮1.项[k].1 == 期望[k] { "同" } else { "★异" }
                )
            })
            .collect();
        println!("  [§3.4 `E1`~`E7` 对账·自写实现（独立重写级）] {}", 对账.join("｜"));
        if 状态.臂 == "control" {
            let 全同 = (0..预注册规模).all(|k| 轮1.项[k].1 == 期望[k]);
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
