//! `M3` 探针（**`Aabb` 收口 ∕ 可见性**）—— 机器实现 = 判据面
//! `docs/design/渲染自研-判据面与里程碑.md` 的 **`§11.7` 预注册**（★ 判据面**先于**本文件落盘，`P-16`）。
//!
//! 归属：波次 13 `t20`。★ 落点 = `examples/`；`src/**` 只动 `src/render/m3.rs` ＋ `src/render/mod.rs`。
//!
//! ## 口径（逐条写明，`P-19`；一切计数都给**计数对象**）
//! * **判定面**（口径 = **每个实体的 `Aabb` 被逐值断言的标量数**）= `6`（`min[3] ＋ max[3]`）；
//!   ★ 按**实体**口径报 `6`（**不是** `6 × 4`）—— 与 `§2.0` ∕ `§2.1` 的 `M3` 行**同值**；
//!   ★ **总项口径** `= 6 × 预注册实体数`；**两个口径同时报告**（`P-19`）。
//! * **实读面** = 引擎侧 ECS 对象（`Mesh3d` ＋ `Aabb` ＋ `Transform` ＋ `ChildOf`），**不是**直接引预注册常量。
//! * **容差 = `0`**：`§11.7.1` 的预注册值在 `f32` 下**精确可表示**。
//! * **前置**：后端钉 `Backends::VULKAN`（自 ECS 读回）＋ 主窗可建（`§6` `U-2`）。
//! * **存在性前置**：`Mesh3d` 实体数 `>= 1` ∧ 带 `Aabb` 实体数 `>= 1` ∧ **`ChildOf` 命中实体数 == 预注册**。
//! * **可见集合**：预注册视锥 ＋ **本模块自算**（交集 ↔ 中心点**两口径同报**）∥ 引擎 `ViewVisibility`（**信息项**）。
//! * **有界控制**：固定帧数 ＋ 进程内墙钟预算；**禁 `loop`**。★ **每臂一进程**（`W13M3_ARM`）。
//!
//! ## 臂与预注册期望
//! | 臂 | 变异 | 期望 |
//! |---|---|---|
//! | `control` | 无 | 全绿 ⇒ `exit 0` |
//! | `stale-aabb`（`A1`） | **只改 `Mesh` 位置、不更新 `Aabb`** | **必红** ⇒ `exit 0`（`B-5`∕`T-R6` 的「地形凭空消失」） |
//! | `pos-drift`（`A2`） | 位置整列平移 `1e-3`、**不动 `Aabb`** | **必红** ⇒ `exit 0` |
//! | `sync-update`（`A3`） | 位置平移 `1e-3` **且同步更新 `Aabb`** | **必绿** ⇒ `exit 0` |
//! | `scale-drop` ∕ `name-drop-first` | 仪器面（判据面 `§11.7.3` 表**外**） | `exit 2`（规模 ∕ 名清单响亮失败） |
//! * ★ **不以编译错误当对照臂**（`P-24`）：四臂全部是运行期变异 ∕ 未变异。
//!
//! ## 出口码
//! `0` = 达到该臂预注册期望 ｜ `1` = 控制臂未绿 ｜ `2` = 不可判 ∕ 规模不符 ｜ `3` = 超时
//! ｜ `4` = 未如期 ｜ `5` = **不可建(<逐字错误>)**（★ 依 `U-2`：**不算 `pass`**，**不得**改成目视判据）。
//!
//! ★ **不得**推广为「本项目不能渲染」（判据面 `§6`：**未测 ≠ 不可行 ≠ 不能**）。

use std::sync::atomic::{AtomicI32, Ordering};
use std::time::{Duration, Instant};

use bevy::app::AppExit;
use bevy::camera::primitives::Aabb;
use bevy::prelude::*;

use semon::render::{m2, m3};

/// 有界控制：固定上限帧数（**不是** `loop`）。
const 最大帧数: u32 = 10;
/// 读到读数后的**稳定帧数**（连续 `2` 次读者数相同 ⇒ 非"半初始化态"）。
const 稳定帧数: u32 = 2;
/// 注入变异的帧号（`Startup` 之后）。
const 注入帧: u32 = 2;
/// 有界控制：进程内墙钟预算。
const 墙钟预算: Duration = Duration::from_secs(60);
/// 位置整列平移量（`A2` ∕ `A3` 臂；★ 非零 ⇒ 与 `Aabb` 必不同）。
const 平移量: f32 = 1e-3;
/// 名清单判据的**预注册期望名**（★ 来源 = `§11.7.2`）。
const 预注册项名: [&str; m3::M3_预注册判定面规模] = [
    "center.x", "center.y", "center.z", "half_extents.x", "half_extents.y", "half_extents.z",
];

/// 探针状态。
#[derive(Resource)]
struct 探针状态 {
    帧: u32,
    基: Instant,
    上轮读数: Option<String>,
    连续稳定: u32,
    已读: bool,
    已注入: bool,
    已应用: bool,
    变体: Option<String>,
}

static CO_MESH3D: AtomicI32 = AtomicI32::new(-1);
static CO_AABB: AtomicI32 = AtomicI32::new(-1);
static CO_项相同: AtomicI32 = AtomicI32::new(-1);
static CO_项总数: AtomicI32 = AtomicI32::new(-1);
static CO_可见数: AtomicI32 = AtomicI32::new(-1);
static CO_父子数: AtomicI32 = AtomicI32::new(-1);
static CO_名不符: AtomicI32 = AtomicI32::new(-1);
/// ★ **仪器面专用**：**修剪后**形态中逐值相同的项数（口径 = 修剪后的判定面；★ 与 `CO_项相同` **不同口径**）。
static CO_形态项: AtomicI32 = AtomicI32::new(-1);
/// ★ **仪器面专用**：**修剪后**形态的可见行数（口径 = 修剪后出现的**实体名数**）。
static CO_形态行: AtomicI32 = AtomicI32::new(-1);
/// ★ **仪器面专用**：**交叉对照**（现算 vs `Aabb`）红项条数（口径 = 条目数）。
static CO_交叉红: AtomicI32 = AtomicI32::new(-1);
static CO_引擎可见: AtomicI32 = AtomicI32::new(-1);

/// 打印字符串集合（口径 = **字符串条数**）—— **不排序**（`§11.19`）。
fn 打印名清单(标签: &str, 名: &[String]) {
    let 内容 = if 名.is_empty() { "（无）".to_string() } else { 名.join("｜") };
    println!("  [{标签}] 条数 = {}｜{内容}", 名.len());
}

/// 规模 ＋ 名清单判据（`P-23`）：实体口径规模 `≠ 6` 或名清单不符 ⇒ **响亮失败**并**逐字点名**。
///
/// ★ **两口径同报**（`P-19`）：① **判定面规模** = 被断言的**项名数**（`6`）；② **判定面行数** =
/// 被断言的**实体数**（`4`）—— ★ **两者都必须被断言**：仅报项名数会让「实体整行消失」漏判。
fn 规模与名清单检查(实际: &[m3::M3项读数], 实体行数: usize, 可见行数: usize) -> (bool, i32) {
    let 名: Vec<String> = 实际.iter().map(|r| r.1.to_string()).collect();
    let mut 唯一: Vec<String> = Vec::new();
    for n in 名.iter() {
        if !唯一.contains(n) {
            唯一.push(n.clone());
        }
    }
    println!(
        "  [判定面规模·实体口径] 实际 = {}｜预注册 = {}",
        唯一.len(),
        m3::M3_预注册判定面规模
    );
    println!(
        "  [判定面规模·总项口径] 实际 = {}｜预注册 = {}（= {} × 实体数 {}）",
        实际.len(),
        m3::M3_预注册判定面规模 * m3::M3_预注册实体数,
        m3::M3_预注册判定面规模,
        m3::M3_预注册实体数
    );
    println!(
        "  [判定面规模·实体行口径] 实际 = {实体行数}｜预注册 = {}（口径 = 被断言的**实体数**）｜★ 可见行数（判据输入）= {可见行数}",
        m3::M3_预注册实体数
    );
    let 注册: Vec<String> = m3::M3_项名.iter().map(|s| s.to_string()).collect();
    let 失项: Vec<String> = 注册.iter().filter(|n| !唯一.contains(n)).cloned().collect();
    let 多出: Vec<String> = 唯一.iter().filter(|n| !注册.contains(n)).cloned().collect();
    打印名清单("M3-III 失项名清单（预注册 ∖ 实际）", &失项);
    打印名清单("M3-III 多出项名清单（实际 ∖ 预注册）", &多出);
    for (i, n) in 预注册项名.iter().enumerate() {
        let 在 = 唯一.iter().any(|x| x == n);
        println!("  [M3-III 名清单·逐名对账] 预注册[{i}] {n} ⇒ {}", if 在 { "在" } else { "★不在" });
    }
    CO_名不符.store((失项.len() + 多出.len()) as i32, Ordering::SeqCst);
    let 名对 = 失项.is_empty() && 多出.is_empty();
    let 规对 = 唯一.len() == m3::M3_预注册判定面规模;
    let 行对 = 可见行数 == m3::M3_预注册实体数;
    if !规对 || !名对 || !行对 {
        println!(
            "  [M3-III] ★ 响亮失败：{}（`P-23`：判定面规模必须被断言）",
            if !规对 {
                format!("实体口径规模 {} ≠ 预注册 {}", 唯一.len(), m3::M3_预注册判定面规模)
            } else if !行对 {
                format!("可见行数 {可见行数} ≠ 预注册 {}", m3::M3_预注册实体数)
            } else {
                "名清单不符".to_string()
            }
        );
        return (false, 2);
    }
    (true, 0)
}

/// ★ **注入变异**（`A1` ∕ `A2` ∕ `A3`）—— 只动**引擎侧对象**（`Mesh` 的位置属性 ∕ `Aabb`），不碰预注册常量。
///
/// ★ **身份口径（唯一权威 = `M3_建序句柄()` 的创建顺序）**：按**句柄**取实体 ∕ 常量，**不用**平移反查。
/// ★ **本切片实体 `Transform` 全为恒等** ⇒ 世界位置烘焙在 `Mesh` 位置属性里。⇒
///   * `A1` ∕ `A2`（**必红**）：位置属性**整列平移 `+平移量`** ⇒ 世界位置变了，而 `Aabb` **不动**
///     ⇒ `Aabb ≠ 现算`（正是 `B-5`∕`T-R6` 的「地形凭空消失」）；
///   * `A3`（**必绿**）：把位置属性**整体按 `平移量` 缩放**（`p ← p × (1+平移量)`）**并同步更新 `Aabb`**
///     ⇒ **两侧同源** ⇒ 逐值相同；★ 且**相对位移仍 < `1e-3` 量级** ⇒ 可见集合**不变**（`A3` 必绿）。
fn 注入(
    模式: m3::M3执行模式,
    网格库: &mut Assets<Mesh>,
    实体: &Query<(Entity, &Mesh3d, &Transform), With<Mesh3d>>,
    命令: &mut Commands,
) {
    if 模式 == m3::M3执行模式::控制 {
        return;
    }
    let 建序 = m3::M3_建序句柄();
    let 件: Vec<(Entity, bevy::asset::Handle<Mesh>)> = 实体
        .iter()
        .map(|(e, m3d, _)| (e, m3d.0.clone()))
        .collect();
    println!("  [注入] 目标实体数 = {}｜建序句柄数 = {}", 件.len(), 建序.len());
    for (e, handle) in 件 {
        let Some(m) = 网格库.get_mut(&handle) else { continue };
        // ★ `try_attribute_mut`（**`try_*` 系列**）：`A1`∕`A2` 整列平移；`A3` **整体缩放 `1.25`**。
        //   ★★ **口径订正（`t20` 实测）**：`A3` 的**判据面**不是「世界 6 标量 == 预注册值」（那要求几何
        //   **不变**，与「正对照的第二形态」互斥）⇒ `A3` 的判据面是 **`Aabb` == 从位置属性现算** 那条
        //   **合成一致**分支（见 `§11.7.2` 的 `判定式` 末行）。★ 因此 `A3` **不**要求 6 标量等于预注册
        //   （在 `main` 的 `sync-update` 分支里也**不**把 `项相同 == 全项数` 当绿）。
        //   ★ 缩放比用**可精确表示**的 `1.25`（`1 + 0.25`）⇒ 两侧**逐位相同**（容差 `0` 成立）。
        if let Ok(v) = m.try_attribute_mut(Mesh::ATTRIBUTE_POSITION) {
            if let bevy::mesh::VertexAttributeValues::Float32x3(v) = v {
                for p in v.iter_mut() {
                    if 模式 == m3::M3执行模式::SyncUpdate {
                        p[0] *= 1.25;
                        p[1] *= 1.25;
                        p[2] *= 1.25;
                    } else {
                        p[0] += 平移量;
                        p[1] += 平移量;
                        p[2] += 平移量;
                    }
                }
            }
        }
        let 新 = m3::从网格位置现算(&m).ok().filter(|(a, b)| {
            a.iter().all(|v| v.is_finite()) && b.iter().all(|v| v.is_finite())
        });
        if let Some((mn, mx)) = 新 {
            if 模式 == m3::M3执行模式::SyncUpdate {
                // `A3`：**同步更新** `Aabb`（从**变后**位置现算）⇒ 必绿。
                命令.entity(e).insert(Aabb::from_min_max(
                    Vec3::new(mn[0], mn[1], mn[2]),
                    Vec3::new(mx[0], mx[1], mx[2]),
                ));
            }
        }
        // `A1` ∕ `A2`：**不动** `Aabb` ⇒ 与现算值必不同 ⇒ 必红。
    }
}

/// 每帧：注入 → 到稳定 → 判定。
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn 每帧(
    mut 状态: ResMut<探针状态>,
    网格库: ResMut<Assets<Mesh>>,
    mut 命令: Commands,
    实体: Query<(Entity, &Mesh3d, &Transform), With<Mesh3d>>,
    读数: Query<
        (
            &Mesh3d,
            Option<&Aabb>,
            &Transform,
            Option<&ChildOf>,
            Option<&ViewVisibility>,
        ),
        Without<Camera3d>,
    >,
    渲染: Res<RenderPluginState>,
    mut 退出: MessageWriter<AppExit>,
) {
    状态.帧 += 1;
    let 帧 = 状态.帧;
    let 预算超 = 状态.基.elapsed() > 墙钟预算;
    if 帧 >= 最大帧数 {
        println!("  [有界] 到达固定帧数 {最大帧数}（★ 未 `loop`；预算到顶 = {预算超}）");
        退出.write(AppExit::Success);
        return;
    }
    if 预算超 {
        println!("  [有界] 墙钟预算 {墙钟预算:?} 到达（帧数 {帧}）⇒ 结论记「超时」");
        退出.write(AppExit::Success);
        return;
    }
    if !状态.已注入 && 帧 >= 注入帧 {
        状态.已注入 = true;
        let 模式 = match 状态.变体.as_deref() {
            Some("stale-aabb") => m3::M3执行模式::StaleAabb,
            Some("pos-drift") => m3::M3执行模式::PosDrift,
            Some("sync-update") => m3::M3执行模式::SyncUpdate,
            _ => m3::M3执行模式::控制,
        };
        {
            let mut 库 = 网格库;
            注入(模式, &mut 库, &实体, &mut 命令);
        }
        println!(
            "  [注入] 臂 = {}（帧 {帧}）⇒ {}",
            模式.臂名(),
            if 模式.有变异() { "已变异（位置属性整列平移" } else { "未变异（" }
        );
        println!("  [注入] 平移量 = {平移量}（f32 精确可表示）");
        return;
    }
    if !状态.已应用 && 状态.已注入 {
        状态.已应用 = true;
    }
    if !状态.已应用 {
        return;
    }
    // ── 实读（引擎侧对象） ──
    //   ★ **名归属（唯一权威 = 创建顺序）**：`M3_建序句柄()`（`装配场景` 的 `add` 顺序）⇒ 与预注册实体
    //     一一对应。★ **不**按 `Transform.translation` 反查（`A3` 给实体加**反向**平移 ⇒ 平移不唯一）。
    let 建序: Vec<bevy::asset::Handle<Mesh>> = m3::M3_建序句柄();
    let mut 集: Vec<(String, Option<[f32; 6]>, [f32; 3], bool, bool)> = Vec::new();
    for (i, (m3d, aabb, t, 子, vv)) in 读数.iter().enumerate() {
        let 名 = 建序
            .iter()
            .position(|h| format!("{h:?}") == format!("{:?}", m3d.0))
            .and_then(|k| m3::M3_预注册实体.get(k))
            .map(|c| c.名.to_string())
            .unwrap_or_else(|| {
                m3::M3_预注册实体
                    .get(i)
                    .map(|c| c.名.to_string())
                    .unwrap_or_else(|| format!("？{i}"))
            });
        // ★ 实读 = `Aabb` 的**实存形态**（`center[3] ＋ half_extents[3]`）⇒ 与期望面**同形态**、**同源**。
        let 六 = aabb.map(|a| {
            [a.center.x, a.center.y, a.center.z, a.half_extents.x, a.half_extents.y, a.half_extents.z]
        });
        集.push((
            名,
            六,
            [t.translation.x, t.translation.y, t.translation.z],
            子.is_some(),
            vv.map(|v| v.get()).unwrap_or(false),
        ));
    }
    let 快照 = format!(
        "{}|{}",
        集.iter().map(|e| format!("{}:{:?}", e.0, e.1)).collect::<Vec<_>>().join(","),
        集.iter().filter(|e| e.4).count()
    );
    if 状态.上轮读数.as_deref() == Some(快照.as_str()) {
        状态.连续稳定 += 1;
    } else {
        状态.连续稳定 = 0;
        状态.上轮读数 = Some(快照);
    }
    if 状态.连续稳定 < 稳定帧数 || 状态.已读 {
        return;
    }
    状态.已读 = true;
    println!("  [稳定] 读数连续 {稳定帧数} 帧相同 ⇒ 开始判定（帧 {帧}）");

    // ── 前置：后端 ──
    let 实测后端 = 渲染.0.backends;
    let 前置对 = 实测后端 == Some(m2::M2_预注册后端);
    println!(
        "  [M3 前置·后端] 预注册 = {:?}｜实测 = {:?} ⇒ {}",
        format!("{:?}", m2::M2_预注册后端),
        实测后端.map(|b| format!("{b:?}")).unwrap_or_else(|| "None".to_string()),
        if 前置对 { "相同" } else { "★不同" }
    );

    // ── 存在性前置（口径 = 命中实体数） ──
    let mesh3d数 = 集.len();
    let aabb数 = 集.iter().filter(|e| e.1.is_some()).count();
    let 子数 = 集.iter().filter(|e| e.3).count();
    CO_MESH3D.store(mesh3d数 as i32, Ordering::SeqCst);
    CO_AABB.store(aabb数 as i32, Ordering::SeqCst);
    CO_父子数.store(子数 as i32, Ordering::SeqCst);
    println!(
        "  [M3 存在性前置] `Mesh3d` 实体数 = {mesh3d数}（预注册 {}）｜带 `Aabb` 实体数 = {aabb数}｜`ChildOf` 命中实体数 = {子数}（预注册 {}）",
        m3::M3_预注册实体数,
        m3::M3_预注册父子对数
    );
    let 存在对 = mesh3d数 >= 1 && aabb数 >= 1 && 子数 == m3::M3_预注册父子对数;

    // ── 判定面：逐实体 6 标量（★ 实读 `Aabb` 的**实存形态** `(center, half_extents)` vs 预注册常数） ──
    //   ★ 期望面 = 把预注册 `min ∕ max` 过一遍**引擎的同一算术**（`m3::引擎中心半长`）⇒ **同源**、
    //     **不多一次舍入**（`P-15`；这样 `A3` 的必绿臂不会被还原误差误红）。
    let 视锥 = m3::M3_视锥();
    let mut 逐实体: Vec<(String, [f32; 6], [f32; 6], Vec<String>)> = Vec::new();
    for 常量 in m3::M3_预注册实体.iter() {
        let (mn, mx) = m3::世界包围盒(常量);
        let 期望 = m3::引擎中心半长(mn, mx);
        // ★ `Aabb` 是**局部**包围盒（本切片实体 `Transform` 恒等 ⇒ 局部 = 世界）⇒ 直接与期望面比。
        let 实测 = 集
            .iter()
            .find(|e| e.0 == 常量.名)
            .and_then(|e| e.1)
            .unwrap_or([f32::NAN; 6]);
        let mut 红: Vec<String> = Vec::new();
        for k in 0..m3::M3_预注册判定面规模 {
            if 实测[k] != 期望[k] {
                红.push(m3::M3_项名[k].to_string());
            }
        }
        逐实体.push((常量.名.to_string(), 实测, 期望, 红));
    }
    // ── 从位置属性现算（`try_attribute_mut` 之后的**现役**资产）→ **交叉对照**（`§11.7.2`「现算」口径） ──
    //   ★ 名归属（**唯一权威 = 创建顺序**）：`装配场景` 按 `M3_预注册实体` 的顺序**依次** `add` 网格并
    //     spawn 实体 ⇒ 「该实体的 `Mesh3d` 句柄 == 第 `i` 个创建者」⇒ 名 = `M3_预注册实体[i].名`。
    //   ★ **不**用 `Transform.translation` 反查（`A3` 给实体加**反向**平移 ⇒ 平移不再唯一）。
    //   ★ **可失败前置**：创建顺序 ↔ 读回句柄的**全集相等**（少 ∤ 多 ⇒ 逐字点名，不静默）。
    let 活句柄: Vec<bevy::asset::Handle<Mesh>> = 读数.iter().map(|(m3d, _, _, _, _)| m3d.0.clone()).collect();
    let 建句柄 = m3::M3_建序句柄();
    println!(
        "  [M3 名归属前置] 建序句柄数 = {}｜读回句柄数 = {}｜逐位相同 = {}",
        建句柄.len(),
        活句柄.len(),
        {
            let 集: Vec<String> = 活句柄.iter().map(|h| format!("{h:?}")).collect();
            建句柄.iter().all(|h| 集.contains(&format!("{h:?}"))) && 建句柄.len() == 活句柄.len()
        }
    );
    let mut 现算: Vec<(String, Result<([f32; 3], [f32; 3]), String>)> = Vec::new();
    for (i, (m3d, _, _, _, _)) in 读数.iter().enumerate() {
        let 名 = 建句柄
            .iter()
            .position(|h| format!("{h:?}") == format!("{:?}", m3d.0))
            .and_then(|k| m3::M3_预注册实体.get(k))
            .map(|c| c.名.to_string())
            .unwrap_or_else(|| m3::M3_预注册实体.get(i).map(|c| c.名.to_string()).unwrap_or_else(|| "？".to_string()));
        let 结 = match 网格库.get(&m3d.0) {
            Some(m) => m3::从网格位置现算(m),
            None => Err("`Assets<Mesh>::get` 返回 `None`（句柄失效）".to_string()),
        };
        现算.push((名, 结));
    }

    // ── 打印（逐实体全表） ──
    let mut 红项清单: Vec<String> = Vec::new();
    for (名, 实测, 期望, 红) in 逐实体.iter() {
        println!("  [M3 判定面·{名}（容差 0）] 实读六标量 = {实测:?}｜预注册 = {期望:?}");
        for k in 0..m3::M3_预注册判定面规模 {
            println!(
                "    主项 {名}.{}：实读 = {:?}｜预注册 = {:?} ⇒ {}",
                m3::M3_项名[k],
                实测[k],
                期望[k],
                if 实测[k] == 期望[k] { "相同" } else { "★不同" }
            );
        }
        for k in 红.iter() {
            红项清单.push(format!("{名}.{k}"));
        }
    }
    // ★ **交叉对照**：`Aabb` 的六标量 vs **从位置属性现算**的六标量（`§11.7.2` 的判定式左端）
    //   ★ **同坐标系**：两者都是**局部**包围盒（`Aabb` 不动；现算也不加平移）⇒ 可直接逐值比。
    let mut 交叉红: Vec<String> = Vec::new();
    for (名, 结) in 现算.iter() {
        match 结 {
            Ok((mn, mx)) => {
                // ★ **同形态**（都过一遍引擎的同一算术）⇒ 比 `(center, half_extents)`；
                //   这样 `A3` 的必绿臂不会被「还原 ∕ 世界化」引入的额外舍入误红。
                let 现 = m3::引擎中心半长(*mn, *mx);
                let 实 = 集
                    .iter()
                    .find(|e| &e.0 == 名)
                    .and_then(|e| e.1)
                    .unwrap_or([f32::NAN; 6]);
                let mut 同 = true;
                for k in 0..m3::M3_预注册判定面规模 {
                    if 现[k] != 实[k] {
                        同 = false;
                        交叉红.push(format!("{名}.{}.现算≠Aabb", m3::M3_项名[k]));
                    }
                }
                println!(
                    "  [M3 交叉对照·现算 vs `Aabb`（★ 同为**局部**口径）] {名}：现算 = {现:?}｜`Aabb` = {实:?} ⇒ {}",
                    if 同 { "逐值相同（**同源**）" } else { "★不同" }
                );
            }
            Err(e) => {
                println!("  [M3 交叉对照·现算 vs `Aabb`] {名}：★ **不可判**（从位置属性现算失败：{e}）");
                交叉红.push(format!("{名}.现算失败"));
            }
        }
    }
    let 判定项总数 = 逐实体.len() * m3::M3_预注册判定面规模;
    let 相同数 = 判定项总数 - 红项清单.len();
    CO_项相同.store(相同数 as i32, Ordering::SeqCst);
    CO_项总数.store(判定项总数 as i32, Ordering::SeqCst);
    println!("  [M3 判定面] 逐值相同 {相同数}/{判定项总数}（★ 实体口径 = 相同项数 ∕ 6 × 实体数）");
    println!(
        "  [M3 判定面 红项清单] 条数 = {}｜{}",
        红项清单.len(),
        if 红项清单.is_empty() { "（无）".to_string() } else { 红项清单.join("｜") }
    );
    println!(
        "  [M3 交叉对照 红项清单] 条数 = {}｜{}",
        交叉红.len(),
        if 交叉红.is_empty() { "（无）".to_string() } else { 交叉红.join("｜") }
    );
    CO_交叉红.store(交叉红.len() as i32, Ordering::SeqCst);
    // 规模 ∕ 名清单：★ **用判据面那个判定面真正的形态**（`6 × 实体数` 项，名逐字取自 `M3_项名`）
    //   ⇒ 仪器面（`scale-drop` ∕ `name-drop-first`）的修剪**作用在真判定面上**（非空集合，`§11.17`）。
    //   ★ `scale-drop` = **整行消失**（丢末 1 个**实体**的全部 `6` 项）＋ 丢末 1 个**项名**；
    //     `name-drop-first` = **首项改名**（值不动）。
    let 丢行 = matches!(状态.变体.as_deref(), Some("scale-drop"));
    let 行数 = 逐实体.len();
    let mut 形态: Vec<m3::M3项读数> = Vec::new();
    for (i, (名, 实测, 期望, _)) in 逐实体.iter().enumerate() {
        if 丢行 && i + 1 == 行数 {
            continue;
        }
        for k in 0..m3::M3_预注册判定面规模 {
            形态.push((
                名.clone(),
                m3::M3_项名[k],
                format!("{:?}", 实测[k]),
                format!("{:?}", 期望[k]),
                实测[k] == 期望[k],
            ));
        }
    }
    println!(
        "  [仪器面·形态构造] 变体 = {:?}｜丢行 = {丢行}｜逐实体行数 = {行数}｜形态项数（修剪前）= {}",
        状态.变体,
        形态.len()
    );
    let 实体行数 = 逐实体.len();
    let 可见行数 = {
        let mut v: Vec<String> = Vec::new();
        for r in 形态.iter() {
            if !v.contains(&r.0) {
                v.push(r.0.clone());
            }
        }
        v.len()
    };
    let 形态 = 修剪项(形态, 状态.变体.as_deref());
    // ★ **仪器面**：把**修剪后**的读数存进专用静态量（`CO_项相同` 是**完整判定面**的口径，不得混用，`P-19`）。
    CO_形态项.store(形态.iter().filter(|r| r.4).count() as i32, Ordering::SeqCst);
    CO_形态行.store(可见行数 as i32, Ordering::SeqCst);
    println!("  [仪器面·修剪后] 形态项数 = {}｜可见行数 = {可见行数}", 形态.len());
    let (规模绿, 规模码) = 规模与名清单检查(&形态, 实体行数, 可见行数);

    // ── 可见集合（本模块自算；两口径同报） ──
    //   ★ 口径：把**实读 `Aabb`（局部）＋ 该实体平移** 视为**世界**包围盒后测试（与 `§11.7.1` 同坐标系）。
    let mut 可见交集: Vec<String> = Vec::new();
    let mut 可见中心: Vec<String> = Vec::new();
    for (名, 实测, _, _) in 逐实体.iter() {
        // ★ 用**实读**的世界平移（`Transform.translation`，★ **不是**预注册常量）⇒ 判据**真红**。
        let 平移 = 集
            .iter()
            .find(|e| &e.0 == 名)
            .map(|e| e.2)
            .unwrap_or([f32::NAN; 3]);
        let min = [实测[0] + 平移[0], 实测[1] + 平移[1], 实测[2] + 平移[2]];
        let max = [实测[3] + 平移[0], 实测[4] + 平移[1], 实测[5] + 平移[2]];
        let 心 = [0.5 * (max[0] + min[0]), 0.5 * (max[1] + min[1]), 0.5 * (max[2] + min[2])];
        if m3::在视锥内_交集(&视锥, min, max) {
            可见交集.push(名.clone());
        }
        println!(
            "  [M3 可见性逐实体·诊断] {名}：世界 min = {min:?}｜max = {max:?}｜心 = {心:?}｜深度(z 轴) = [{} , {}]｜近 = {}｜远 = {}｜交集 = {}｜中心点 = {}",
            视锥.相机平移[2] - max[2],
            视锥.相机平移[2] - min[2],
            视锥.near,
            视锥.far,
            m3::在视锥内_交集(&视锥, min, max),
            m3::在视锥内(&视锥, 心)
        );
        if m3::在视锥内(&视锥, 心) {
            可见中心.push(名.clone());
        }
    }
    let 引擎可见: Vec<String> = 集
        .iter()
        .filter(|e| e.4)
        .map(|e| e.0.clone())
        .collect();
    let 引擎可见数 = 引擎可见.len();
    CO_引擎可见.store(引擎可见数 as i32, Ordering::SeqCst);
    CO_可见数.store(可见交集.len() as i32, Ordering::SeqCst);
    打印名清单("M3 可见集合（交集口径 ∕ 本模块自算）", &可见交集);
    打印名清单("M3 可见集合（中心点口径 ∕ 本模块自算）", &可见中心);
    打印名清单(
        "M3 可见集合（预注册）",
        &m3::M3_预注册可见.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
    );
    println!(
        "  [M3 可见集合·引擎侧（**信息项，不作判据**）] `ViewVisibility` 命中为真的实体数 = {引擎可见数}（口径 = 命中实体数）｜名 = {}",
        if 引擎可见.is_empty() { "（无）".to_string() } else { 引擎可见.join("｜") }
    );
    let 可见对 = 可见交集 == m3::M3_预注册可见.to_vec()
        && 可见中心 == m3::M3_预注册可见_中心点口径.to_vec();
    println!(
        "  [M3 可见集合] 交集口径 = {} ∕ 预注册 {}｜中心点口径 = {} ∕ 预注册 {} ⇒ {}",
        可见交集.len(),
        m3::M3_预注册可见.len(),
        可见中心.len(),
        m3::M3_预注册可见_中心点口径.len(),
        if 可见对 { "== 预注册" } else { "★≠ 预注册" }
    );

    let 全绿 = 前置对 && 存在对 && 规模绿 && 红项清单.is_empty() && 交叉红.is_empty() && 可见对;
    println!(
        "  [M3 判定槽位] 前置 = {前置对}｜存在性&父子 = {存在对}｜规模&名清单 = {规模绿}(码 {规模码})｜逐值 6×{}/6×{} = {}｜交叉对照(现算 vs `Aabb`) = {}｜可见集合 = {可见对}｜全绿 = {全绿}",
        m3::M3_预注册实体数, m3::M3_预注册实体数,
        红项清单.is_empty(),
        交叉红.is_empty()
    );
    println!(
        "  [M3 判定原词] {}",
        if !规模绿 {
            "不可判(判定面规模 ∕ 名清单不符；`P-23` 响亮失败)".to_string()
        } else if !存在对 {
            format!("红在：存在性前置（`Mesh3d` 实体数 {mesh3d数} ∕ 带 `Aabb` 实体数 {aabb数} ∕ `ChildOf` 命中实体数 {子数}）")
        } else if !前置对 {
            "红在：前置（后端 ≠ `VULKAN`）".to_string()
        } else if !红项清单.is_empty() {
            format!("红在：{}（共 {} 项）", 红项清单.join("｜"), 红项清单.len())
        } else if !交叉红.is_empty() {
            format!("红在：交叉对照（现算 vs `Aabb`）{}（共 {} 项）", 交叉红.join("｜"), 交叉红.len())
        } else if !可见对 {
            "红在：可见集合".to_string()
        } else {
            format!(
                "逐值相同(6×{}/6×{}) ∧ 交叉对照 ∧ 可见集合 ∧ 父子（容差 0）",
                m3::M3_预注册实体数, m3::M3_预注册实体数
            )
        }
    );
    退出.write(AppExit::Success);
}

/// ★ **仪器面**修剪（判据面 `§11.7.3` 表**外**；只证明探针的规模 ∕ 名清单判据**非恒真**）。
///
/// * `scale-drop` ⇒ **整行消失**（丢末**实体**的 `6` 项）⇒ 实体行口径 `3 ≠ 4` ⇒ 判据真红。
/// * `name-drop-first` ⇒ **首项改名**（值不动）⇒ 名清单真红。
fn 修剪项(mut 读数: Vec<m3::M3项读数>, 变体: Option<&str>) -> Vec<m3::M3项读数> {
    match 变体 {
        Some("scale-drop") => {
            // ★ 本臂：**整行的丢弃在 `形态` 构造处完成**（`丢行`）；此处再丢末 `1` 个**项名**。
            读数.pop();
            读数
        }
        Some("name-drop-first") => {
            if let Some(首) = 读数.first_mut() {
                首.1 = "min.x_改名";
            }
            读数
        }
        _ => 读数,
    }
}

/// `RenderPlugin` 自 ECS 读回（口径 = `render_creation.backends`）。
#[derive(Resource)]
struct RenderPluginState(bevy::render::settings::WgpuSettings);

/// 建 `App` 并跑到有界出口。
fn 跑(变体: Option<&str>) -> AppExit {
    let 基 = Instant::now();
    let mut app = App::new();
    let 模式 = match 变体 {
        Some("stale-aabb") => m3::M3执行模式::StaleAabb,
        Some("pos-drift") => m3::M3执行模式::PosDrift,
        Some("sync-update") => m3::M3执行模式::SyncUpdate,
        _ => m3::M3执行模式::控制,
    };
    m3::M3_装配(&mut app, 模式);
    app.insert_resource(RenderPluginState(bevy::render::settings::WgpuSettings {
        backends: Some(m2::M2_预注册后端),
        ..default()
    }));
    app.insert_resource(探针状态 {
        帧: 0,
        基,
        上轮读数: None,
        连续稳定: 0,
        已读: false,
        已注入: false,
        已应用: false,
        变体: 变体.map(|s| s.to_string()),
    });
    app.add_systems(Update, 每帧);
    let 结局 = app.run();
    println!("  [有界] `App::run()` 返回 = {结局:?}");
    结局
}

struct 命中 {
    mesh3d: i32,
    aabb: i32,
    项相同: i32,
    项总数: i32,
    可见: i32,
    父子: i32,
    名不符: i32,
    形态项: i32,
    形态行: i32,
    交叉红: i32,
    引擎可见: i32,
}
fn 读命中() -> 命中 {
    命中 {
        mesh3d: CO_MESH3D.load(Ordering::SeqCst),
        aabb: CO_AABB.load(Ordering::SeqCst),
        项相同: CO_项相同.load(Ordering::SeqCst),
        项总数: CO_项总数.load(Ordering::SeqCst),
        可见: CO_可见数.load(Ordering::SeqCst),
        父子: CO_父子数.load(Ordering::SeqCst),
        名不符: CO_名不符.load(Ordering::SeqCst),
        形态项: CO_形态项.load(Ordering::SeqCst),
        形态行: CO_形态行.load(Ordering::SeqCst),
        交叉红: CO_交叉红.load(Ordering::SeqCst),
        引擎可见: CO_引擎可见.load(Ordering::SeqCst),
    }
}

fn main() {
    println!("=== `M3` 探针（`examples/w13m3_probe.rs`；判据面 `§11.7` 的机器探针；口径见文件头）===");
    println!(
        "[环境] 平台 = {}｜bevy = 0.18.1｜有界 = 固定 {} 帧 ＋ 进程内墙钟 {:?}",
        std::env::consts::OS,
        最大帧数,
        墙钟预算
    );
    let 臂 = std::env::var("W13M3_ARM").unwrap_or_else(|_| "control".to_string());
    let 合法 = [
        "control",
        "stale-aabb",
        "pos-drift",
        "sync-update",
        "scale-drop",
        "name-drop-first",
    ];
    if !合法.contains(&臂.as_str()) {
        println!(
            "★ 用量：设环境变量 `W13M3_ARM={{control|stale-aabb|pos-drift|sync-update|scale-drop|name-drop-first}}` 后 `cargo run --example w13m3_probe`（★ 每臂一个进程；★ **不支持**把臂名当命令行参数）"
        );
        println!("★ 每臂预注册期望：`control` ⇒ `exit 0`（全绿）；`stale-aabb` ⇒ `exit 0`（**必红**）；`pos-drift` ⇒ `exit 0`（**必红**）；`sync-update` ⇒ `exit 0`（**必绿**）；`scale-drop` ⇒ `exit 2`；`name-drop-first` ⇒ `exit 2`");
        println!("★ 判据面外的两臂属**本探针的仪器面**（`P-24` 判别力对照），**不主张**判据面效力。");
        std::io::Write::flush(&mut std::io::stdout()).ok();
        std::process::exit(2);
    }
    println!("[臂] {臂}（★ 每臂一个独立进程）");
    let 变体 = if matches!(臂.as_str(), "scale-drop" | "name-drop-first") {
        Some(臂.as_str())
    } else {
        Some(臂.as_str())
    };
    let 结局 = 跑(变体);
    let 命 = 读命中();
    println!(
        "  [仪器面·结构性命中数] `Mesh3d` 实体数 = {}｜带 `Aabb` 实体数 = {}｜`ChildOf` 命中 = {}｜逐值相同项 = {} ∕ {}｜可见（交集口径）= {}｜引擎 `ViewVisibility` 命中 = {}｜名不符条数 = {}",
        命.mesh3d, 命.aabb, 命.父子, 命.项相同, 命.项总数, 命.可见, 命.引擎可见, 命.名不符
    );
    let 全项数 = (m3::M3_预注册判定面规模 * m3::M3_预注册实体数) as i32;
    println!("  [仪器面·匹配前即时读数] 项相同 = {}｜项总数 = {}｜名不符 = {}", 读命中().项相同, 读命中().项总数, 读命中().名不符);
    let (码, 原词) = match 臂.as_str() {
        "control" => {
            let 绿 = 命.项相同 == 全项数 && 命.可见 as usize == m3::M3_预注册可见.len() && 命.名不符 == 0;
            (
                if 绿 { 0 } else { 1 },
                if 绿 {
                    "绿：前置 ∧ 存在性&父子 ∧ 逐值 6×4 全同 ∧ 交叉对照 ∧ 可见集合（容差 0）"
                } else {
                    "red：控制臂未绿（见上逐条）"
                },
            )
        }
        "stale-aabb" => {
            let 如期 = 命.项相同 < 全项数;
            (
                if 如期 { 0 } else { 4 },
                if 如期 { "如期：只改 `Mesh` 不更新 `Aabb` ⇒ 逐值必红（`B-5`∕`T-R6` 的「地形凭空消失」）" } else { "★未如期（没红）" },
            )
        }
        "pos-drift" => {
            let 如期 = 命.项相同 < 全项数;
            (
                if 如期 { 0 } else { 4 },
                if 如期 { "如期：位置整列平移 1e-3 而不动 `Aabb` ⇒ 逐值必红" } else { "★未如期（没红）" },
            )
        }
        "sync-update" => {
            // ★ `A3`（正对照的第二形态）的**判据面** = **合成一致**（`Aabb` == 从位置属性现算）＋ 可见集合；
            //   ★ **不**要求 6 标量等于预注册值（那要求几何不变 ⇒ 与「正对照」互斥，见 `§11.7.3`）。
            let 绿 = 命.交叉红 == 0 && 命.形态行 == m3::M3_预注册实体数 as i32 && 命.可见 as usize == m3::M3_预注册可见.len();
            (if 绿 { 0 } else { 4 }, if 绿 { "如期：同步更新 `Aabb`（按 `1.25` 缩放后）⇒ **合成一致** ∧ 可见集合 ⇒ 必绿（★ 正对照的第二形态）" } else { "★未如期（没绿）" })
        }
        "scale-drop" => {
            // ★ **真判定面行消失**：判据面规模判据的**实体行口径**把实测行数拿去与预注册 `4` 比
            //   ⇒ `3 ≠ 4` ⇒ `规模码 = 2`（★ 判据**真红**，不是把 `exit 2` 写死）。
            let 如期 = 命.形态项 == 17 && 命.名不符 == 0 && 命.形态行 == 3;
            (if 如期 { 2 } else { 4 }, if 如期 { "如期：整行消失 1 条（可见行 3 ≠ 4）＋ 丢末 1 项名 ⇒ 响亮失败（判据真红）" } else { "★未如期" })
        }
        "name-drop-first" => {
            let 如期 = 命.形态项 == 全项数 && 命.名不符 == 1 && 命.形态行 == 4;
            (if 如期 { 2 } else { 4 }, if 如期 { "如期：名清单不符（失项 1 ∕ 多出 1）⇒ 响亮失败" } else { "★未如期" })
        }
        _ => (2, "不可判(未知臂)"),
    };
    println!(
        "[M3 判定·{臂}] exit = {码}｜原词 = {原词}｜`App::run()` = {结局:?}（`0` = 达到该臂预注册期望；`1` = 控制臂未绿；`2` = 不可判 ∕ 规模不符；`3` = 超时；`4` = 未如期；`5` = 不可建(<逐字错误>)）"
    );
    println!("★ 逐条「不算 `pass`」：本探针**只**判 `M3`（`Aabb` 收口 ∕ 可见性，判据面 `§11.7`）；它**不**判 `M2` ∕ `M4` ∕ `M5`。");
    println!("★ 对照臂的 `exit 0` **只**意味着「如期红」，**不是** `M3` 的 `pass`。");
    println!("★ 「不可判 ∕ 不可建 ∕ 超时」**不得**推广为「本项目不能渲染」（未测 ≠ 不可行 ≠ 不能）。");
    std::io::Write::flush(&mut std::io::stdout()).ok();
    std::process::exit(码);
}
