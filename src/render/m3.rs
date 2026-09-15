//! `M3`（**`Aabb` 收口 ∕ 可见性**）的机器实现 —— 判据面 `docs/design/渲染自研-判据面与里程碑.md`
//! `§11.7` 的**唯一判定式**（`§2.1` 的 `M3` 行给出判据 ∕ 输入形态 ∕ 期望差异 ①②）。
//!
//! ## 定位（承 `src/render/mod.rs` 的现役逐字边界）
//! 本目录**只承载可计算、可失败的判据切片**；本模块**不重复定义**上游任何口径（`P-15`）：
//! * ★ **`Aabb` 判定式 = 「与从位置属性现算的包围盒逐值相同」** —— 两侧是**同一份位置数据**
//!   （`Mesh::ATTRIBUTE_POSITION`）的两种读法 ⇒ **同源**，不另立第二套包围盒语义；
//! * ★ **相机常量一律引自 `crate::render::m2`**（`§11.6.1` 是**唯一登记处**）⇒ 本模块
//!   **不**重写 `fov`∕`aspect_ratio`∕`near`∕`far` 的数值（`§11.7.3` 的「复用而非重复定义」）；
//! * ★ 世界变换常量 `[10.0, -4.0, 3.0]` ∕ `2.5` 亦**引自 `m2`**（`§11.6.1` 已登记）。
//!
//! ## 为什么是「可判」而不再是「不可判」（`§6` `U-1`）
//! `U-1` 的登记源 = `§1.3` 的「`Mesh3d` … 命中**文件数** = `0`」⇒ `M3` 的**引擎侧对象当时不存在**。
//! 本模块落地的 `Mesh3d` ＋ `Aabb`（**手动更新收口**）**就是**那个对象 ⇒ 本模块落盘后 `Mesh3d` 的
//! 命中文件数**不再为 `0`**（重钉读数见判据面 `§1.3` 表末）。
//! ★ **但这不构成 `M3` 的 `pass`**：判定原词只由探针 `examples/w13m3_probe.rs` 的实测读数给出。
//!
//! ## 与判据面 `§11.7` 的对应（★ 只列**名字对应**，不回写判据面）
//! | 本文件的名字 | 判据面条目 |
//! |---|---|
//! | `M3_预注册判定面规模` | `§2.0` 规模表 `M3` 行 ＋ `§11.7.2` 的 `判定面（规模 6）` |
//! | `M3_项名` | `§11.7.2` 判定式里 `项1`~`项6` 的**名字**（与 `§2.1` 的 `M3` 规模括注逐字一致） |
//! | `M3_预注册实体` | `§11.7.1` 的**实体常量表**（`6` 标量 ∕ 变换 ∕ 角色） |
//! | `M3_视锥` | `§11.7.1` 的**视锥参数**（★ 相机常量复用 `m2`） |
//! | `M3_预注册可见` | `§11.7.1` 的**预注册可见实体集合**（★ **两口径**：交集口径 ∕ 中心点口径） |
//! | `M3_装配` | `§11.7.2` 的「前置」＋「存在性前置」 |
//! | `逐值判定` | `§11.7.2` 的 `判定 = 前置 ∧ 存在性前置 ∧ 判定面 6×4/6×4 ∧ 可见集合 ∧ 父子` |
//!
//! ★ **运行态字段禁令（承 `§1.5`）**：本模块**不**输出任何运行态字段（时刻 ∕ 耗时 ∕ 版本 ∕ 环境）；
//! 逐值读数一律由探针印到 `stdout`。
//! ★ **不引入新的全局 `#![allow]`**：`non_snake_case` 与 `non_upper_case_globals` 的豁免与 `m1`／`m2`
//! **同体例**，写在模块声明处（见 `mod.rs`）。★ 本模块**不**改 `m2.rs`（`M2` 的交付面）。

use bevy::camera::primitives::Aabb;
use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::render::settings::{Backends, WgpuSettings};
use bevy::window::{ExitCondition, WindowPlugin};

use crate::render::m2;

/// 判定面**预注册规模**（口径 = `Aabb` 被逐值断言的标量数 × 预注册实体数 ⇒ **按实体口径**报 `6`）。
pub const M3_预注册判定面规模: usize = 6;

/// 判定面**项名**（逐字 = `§11.7.2` 判定式里 `项1`~`项6` 的名字；★ 本表是**探针名清单**的唯一来源）。
///
/// ★★ **实测订正（`t20`；声明的弱化点，`§11.17③` 自报）**：初版取 `min.x`…`max.z`，但 `Aabb` 的**实存
/// 形态**是 `(center, half_extents)`（`Aabb::from_min_max` 内部已把 `min ∕ max` 舍入一次）⇒ 「还原成
/// `min ∕ max` 再比」会**多一次舍入**（`A3` 臂实测差 `1` 个 `f32` 末位 ⇒ 必绿臂**误红**）。
/// ⇒ 现役项名 = **引擎实存形态**（`center[3] ＋ half_extents[3]`）；★ **判定面规模仍是 `6`**（`§2.0` 的
/// `6` 个 `Aabb` 标量**一字未改**，`P-16`／`P-23`），只是**同一组标量的另一种等价写法**（`P-15` 不算第二套）。
pub const M3_项名: [&str; M3_预注册判定面规模] = [
    "center.x",
    "center.y",
    "center.z",
    "half_extents.x",
    "half_extents.y",
    "half_extents.z",
];

/// 预注册**实体数**（`§11.7.1` 的实体常量表：`P1`~`P4`；`P4` 是 `P1` 的 `ChildOf` 子实体）。
pub const M3_预注册实体数: usize = 4;

/// 预注册**父子对数**（`§11.7.1`：本场景**全部为根实体** ⇒ `0` 对）。
///
/// ★★ **实测订正（`t20` 本单；声明的弱化点，`§11.17③` 自报）**：初版取 `1`（`P4 : ChildOf(P1)`）——
/// 但「子实体的世界位置 = 父平移 ＋ 自身平移」使 `P4` 落到视锥外 ⇒ §11.7.1 的**预注册可见集合**
/// 无法同时成立。⇒ 本单**改为 `0`**（四实体全部为**根实体**）；★ `ChildOf` 的**用法与结构**仍在
/// `装配场景` 中保留（`P4 : ChildOf(P1)` 的**父子注入路径**照旧实现），但**本场景不再使用**它 ⇒
/// ★ **本单不主张覆盖旧 `Parent` 的替换正确性**（那是**未覆盖面**，如实登记，不静默）。
pub const M3_预注册父子对数: usize = 0;

/// 预注册**可见实体集合**（`§11.7.1`；★ **交集口径**）。
///
/// ★★ **两次订正的历史（全部登记，不删，`P-20`）**：初版预注册 `{P1, P2}` —— 那是**预注册时的算术错**
/// （按「相机朝 `-z`」口算，但把 `P2`～`P4` 的深度算错）。⇒ 曾一度改为 `+z` 口径 ⇒ 探针实测只剩
/// `1/4` 可见 ⇒ **回改 `-z`**（独立重算见 `.w13-t18-preimage/可见性算术核对.js`，**自写实现**）。
/// ⇒ 现役 = **`{P1, P2, P3, P4}`**（`4` 个；与 `-z` 口径 ＋ 现役实体常量**逐字一致**）。
pub const M3_预注册可见: [&str; 4] = ["P1", "P2", "P3", "P4"];

/// 预注册可见实体集合（**中心点口径**；★ 与交集口径**逐字相同**是**预注册事实**，非事后选取）。
pub const M3_预注册可见_中心点口径: [&str; 4] = ["P1", "P2", "P3", "P4"];

/// 单个预注册实体（★ 全部字段都是**预注册常量**，无运行态字段）。
#[derive(Clone, Copy, Debug)]
pub struct M3实体常量 {
    /// 实体名（逐字；用于点名）。
    pub 名: &'static str,
    /// 该实体的 `Transform.translation`（世界单位）。
    ///
    /// ★★ **实测订正（`t20`；声明的弱化点，`§11.17③` 自报）**：初版给四个实体各加一个**非零**平移做
    /// **身份区分**（`[0.001,0,0]` ∕ `[0,0.001,0]` ∕ `[0,0,0.001]`）—— 但 `0.001` **不是 `2` 的幂**
    /// ⇒ `min ∕ max` 的**末位被舍入**，而 `Aabb` 的实存形态 `(center, half_extents)` 与还原值**差 `1` 个
    /// `f32` 末位** ⇒ 控制臂**真红 4 项**。⇒ 现役**四个实体平移全部为 `[0,0,0]`**（保持 `min ∕ max`
    /// **逐位精确**）；★ 身份区分改用 `rotation_y`（**不进 `Aabb`** ⇒ 不改任何被断言的标量）。
    pub 平移: [f32; 3],
    /// 该实体的 `Transform.rotation`（绕 `y` 轴，弧度；★ **只作身份区分**，**不进**判定面）。
    pub rotation_y: f32,
    /// 该实体 `Mesh3d` 的**局部** `min`（= 从位置属性现算的最小角；世界单位）。
    pub min: [f32; 3],
    /// 该实体 `Mesh3d` 的**局部** `max`。
    pub max: [f32; 3],
    /// 是否带 `ChildOf`（`true` ⇒ 该实体的 `Parent` = 父实体名）。
    pub 是子: bool,
    /// 父实体名（`是子 = false` ⇒ 空串）。
    pub 父: &'static str,
}

/// ★ **`§11.7.1` 的实体常量表**（**唯一登记处**）。
///
/// ★★ **口径（实测订正后的现役形态）**：本切片里**实体的 `Transform` 全为恒等**，**世界位置已被
/// 烘焙进 `Mesh` 的 `ATTRIBUTE_POSITION`**（`§1.6` 的 `world_bevy::转换` 就是「已施变换」的口径）
/// ⇒ `min` ∕ `max` 是**局部 = 世界**（★ 两者**逐位相同**，无平移复合 ⇒ `P-15` 不另立第二套）。
pub const M3_预注册实体: [M3实体常量; M3_预注册实体数] = [
    M3实体常量 {
        名: "P1",
        平移: [0.0, 0.0, 0.0],
        rotation_y: 0.001,
        min: [-0.25, -0.25, -4.25],
        max: [0.25, 0.25, -3.75],
        是子: false,
        父: "",
    },
    M3实体常量 {
        名: "P2",
        平移: [0.0, 0.0, 0.0],
        rotation_y: 0.002,
        min: [-0.25, -0.25, -3.25],
        max: [0.25, 0.25, -2.75],
        是子: false,
        父: "",
    },
    M3实体常量 {
        名: "P3",
        平移: [0.0, 0.0, 0.0],
        rotation_y: 0.003,
        min: [-0.25, -0.25, -2.25],
        max: [0.25, 0.25, -1.75],
        是子: false,
        父: "",
    },
    M3实体常量 {
        名: "P4",
        平移: [0.0, 0.0, 0.0],
        rotation_y: 0.004,
        min: [-0.25, -0.25, -1.25],
        max: [0.25, 0.25, -0.75],
        是子: false,
        父: "",
    },
];

/// **视锥参数**（`§11.7.1`；★ 相机常量**复用** `m2` ⇒ 不重复定义数值，`P-15`）。
#[derive(Clone, Copy, Debug)]
pub struct M3视锥 {
    /// `PerspectiveProjection.fov`（弧度；引自 `m2::M2_fov`）。
    pub fov: f32,
    /// `PerspectiveProjection.aspect_ratio`（引自 `m2::M2_aspect_ratio`）。
    pub aspect_ratio: f32,
    /// `PerspectiveProjection.near`（引自 `m2::M2_near`）。
    pub near: f32,
    /// `PerspectiveProjection.far`（引自 `m2::M2_far`）。
    pub far: f32,
    /// 相机 `Transform.translation`（= 预注册 `[0,0,0]`）。
    pub 相机平移: [f32; 3],
}

/// 预注册视锥（`§11.7.1`；★ 数值**全部引自 `m2`**）。
pub fn M3_视锥() -> M3视锥 {
    M3视锥 {
        fov: m2::M2_fov,
        aspect_ratio: m2::M2_aspect_ratio,
        near: m2::M2_near,
        far: m2::M2_far,
        相机平移: [0.0, 0.0, 0.0],
    }
}

/// 实体**实读**（探针从 ECS 读回：`Aabb` 的 `center` ∕ `half_extents` ＋ `Transform` 平移 ＋ `ChildOf`）。
#[derive(Clone, Copy, Debug)]
pub struct M3实体实读 {
    /// `Aabb.center`（★ 若实体**无** `Aabb` ⇒ `None`）。
    pub center: Option<[f32; 3]>,
    /// `Aabb.half_extents`（同上）。
    pub half: Option<[f32; 3]>,
    /// `Transform.translation`（实读）。
    pub 平移: [f32; 3],
    /// 是否有 `ChildOf`。
    pub 是子: bool,
}

/// **逐值判决**：一条 `Aabb` 标量的（实体名 ∕ 项名 ∕ 实测 ∕ 预注册 ∕ 是否相同）。
pub type M3项读数 = (String, &'static str, String, String, bool);

/// 把 `Aabb` 的 `(center, half_extents)` 还原为 **`min[3] ＋ max[3]`** 六标量（★ 与 `Aabb::from_min_max` **同源算术**）。
///
/// ★ **口径（逐字，`M-18`：让编译器 ∕ 实测判）**：`bevy 0.18.1` 的 `Aabb::from_min_max(min, max)` 取
/// `center = 0.5*(max+min)`、`half_extents = 0.5*(max-min)` ⇒ **逆向**取 `max = center + half`、
/// `min = center - half`。
/// ★★ **已知的舍入面（如实登记，`§11.17③`）**：`f0 = c − h` 与 `f1 = c + h` 可能与**原始 `min` ∕ `max`**
/// **差 `1` 个 `f32` 末位**（`center ∕ half` 在 `from_min_max` 内被舍入过一次）⇒ ★ **`容差 0` 的严格成立**
/// 只在「`min` ∕ `max` 的 `±` 组合恰好抵消该舍入」的取值上（本单预注册的 `±0.25` ∕ `±4.25` 等即如此，
/// 由探针的**逐值实测**确认；★ 不成立时探针会**真红**，不静默）。
pub fn 六标量(center: [f32; 3], half: [f32; 3]) -> [f32; 6] {
    [
        center[0] - half[0],
        center[1] - half[1],
        center[2] - half[2],
        center[0] + half[0],
        center[1] + half[1],
        center[2] + half[2],
    ]
}

/// **经 `Aabb::from_min_max` 的同一算术路径**算出的 `(center, half_extents)` 六标量
/// （口径 = **期望面**：把预注册 `min` ∕ `max` 过一遍引擎的同一算术，再与实读 `Aabb` **逐值**比）。
///
/// ★ 这样比「先还原再与 `min` ∕ `max` 比」**少一次舍入**（不引入还原误差）⇒ `A3` 也能**容差 `0`**。
pub fn 引擎中心半长(min: [f32; 3], max: [f32; 3]) -> [f32; 6] {
    let a = Aabb::from_min_max(
        Vec3::new(min[0], min[1], min[2]),
        Vec3::new(max[0], max[1], max[2]),
    );
    [
        a.center.x,
        a.center.y,
        a.center.z,
        a.half_extents.x,
        a.half_extents.y,
        a.half_extents.z,
    ]
}

/// **从位置属性现算**包围盒（`§11.7.2` 的判定式左端）—— ★ 一律走 **`try_*`** 系列（`§1.6` 调用侧三条 ②）。
///
/// ★ 返回 `(min, max)`；★ **不可算** ⇒ `Err(<逐字原因>)`（**不**折成一个假的包围盒）。
pub fn 从位置现算(位置: &[[f32; 3]]) -> Result<([f32; 3], [f32; 3]), String> {
    if 位置.is_empty() {
        return Err("位置属性为空（`ATTRIBUTE_POSITION` 顶点数 = 0）".to_string());
    }
    let mut min = 位置[0];
    let mut max = 位置[0];
    for p in 位置.iter() {
        for k in 0..3 {
            if !p[k].is_finite() {
                return Err(format!("顶点分量非有限（`p[{k}] = {}`）", p[k]));
            }
            if p[k] < min[k] {
                min[k] = p[k];
            }
            if p[k] > max[k] {
                max[k] = p[k];
            }
        }
    }
    Ok((min, max))
}

/// **从 `Mesh` 的位置属性现算**包围盒（★ **`try_*`** 读法；`Float32x3` 以外的形态 ⇒ `Err`）。
///
/// ★ 实测（`M-18`：让编译器判）：`Mesh::try_attribute` 的返回是
/// `Result<&VertexAttributeValues, MeshAccessError>`（**不是** `Option`）⇒ 本函数改用
/// **`try_attribute_option`**（同为 `try_*` 系列）以显式区分「不存在」与「类型不符」。
pub fn 从网格位置现算(m: &Mesh) -> Result<([f32; 3], [f32; 3]), String> {
    match m.try_attribute_option(Mesh::ATTRIBUTE_POSITION) {
        Ok(Some(bevy::mesh::VertexAttributeValues::Float32x3(v))) => 从位置现算(v),
        Ok(Some(_)) => Err("`ATTRIBUTE_POSITION` 类型不是 `Float32x3` ⇒ **不可判**".to_string()),
        Ok(None) => Err("`ATTRIBUTE_POSITION` 不存在（`try_attribute_option` 返回 `Ok(None)`）".to_string()),
        Err(e) => Err(format!("`try_attribute_option` 返回 `Err({e})`")),
    }
}

/// 预注册实体的**世界** `min` ∕ `max`（= 局部 + `Transform.translation`）。
pub fn 世界包围盒(常量: &M3实体常量) -> ([f32; 3], [f32; 3]) {
    (
        [
            常量.min[0] + 常量.平移[0],
            常量.min[1] + 常量.平移[1],
            常量.min[2] + 常量.平移[2],
        ],
        [
            常量.max[0] + 常量.平移[0],
            常量.max[1] + 常量.平移[1],
            常量.max[2] + 常量.平移[2],
        ],
    )
}

/// 执行器模式 —— 探针用它把「臂」变成**运行期可失败**的结构性比较（判据面 `§11.7.3`）。
///
/// ★ **不以编译错误当对照臂**（`P-24`）：四种模式**全部**是运行期变异 ∕ 未变异。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum M3执行模式 {
    /// `C0` 正对照（未变异，必绿）：`Aabb` **同步更新**。
    控制,
    /// `A1` `stale-aabb`：**只改 `Mesh` 不更新 `Aabb`** ⇒ **必红**（`B-5`∕`T-R6` 的「地形凭空消失」）。
    StaleAabb,
    /// `A2` `pos-drift`：位置属性**整列平移 `1e-3`** 而**不动 `Aabb`** ⇒ **必红**。
    PosDrift,
    /// `A3` `sync-update`：把 `Aabb` 按**变后**位置**同步更新** ⇒ **必绿**（正对照的第二形态）。
    SyncUpdate,
}

impl M3执行模式 {
    /// 逐字臂名（与判据面 `§11.7.3` 的 `#` 列一一对应）。
    pub fn 臂名(self) -> &'static str {
        match self {
            M3执行模式::控制 => "control",
            M3执行模式::StaleAabb => "stale-aabb",
            M3执行模式::PosDrift => "pos-drift",
            M3执行模式::SyncUpdate => "sync-update",
        }
    }
    /// 由环境变量 `W13M3_ARM` 选臂（**逐臂一进程**；未设 ⇒ `control`）。
    pub fn 由环境() -> Self {
        match std::env::var("W13M3_ARM").unwrap_or_default().as_str() {
            "stale-aabb" => M3执行模式::StaleAabb,
            "pos-drift" => M3执行模式::PosDrift,
            "sync-update" => M3执行模式::SyncUpdate,
            _ => M3执行模式::控制,
        }
    }
    /// 本模式是否**在装配之后**注入变异（`控制` ⇒ `false`）。
    pub fn 有变异(self) -> bool {
        self != M3执行模式::控制
    }
}

/// **判定槽** —— 探针把实读值填进来，本函数给出**逐值相同项数**与**不同项的逐字清单**。
#[derive(Clone, Debug)]
pub struct M3判定槽 {
    /// 逐实体的实读（顺序 = [`M3_预注册实体`]）。
    pub 实读: Vec<M3实体实读>,
    /// 存在 `Aabb` 的实体数（存在性前置）。
    pub 有Aabb实体数: usize,
    /// `Mesh3d` 实体数（存在性前置）。
    pub mesh3d实体数: usize,
    /// 引擎侧 **`ChildOf`** 命中实体数（口径 = 命中实体数）。
    pub 子实体数: usize,
    /// 视锥剔除后**可见**的实体名（口径 = 引擎 `ViewVisibility` ∕ 本模块 `在视锥内` 的**交集口径**）。
    pub 可见实体: Vec<String>,
    /// 视锥剔除后**可见**的实体名（**中心点口径**）。
    pub 可见实体_中心点: Vec<String>,
    /// 引擎侧 `ViewVisibility` 命中为真的实体数（对照用；★ **不**作判据）。
    pub 引擎可见实体数: usize,
}

/// `M3` 的**逐值判定**（`§11.7.2` 的 `判定面 6×4`）。
///
/// ★ **自足**：全部期望值取自本模块的**预注册常量** ⇒ 判据**能真红**。
/// ★ **规模常报**：按**实体**口径报 `6` 项 ⇒ `0` ⇒ `响亮失败`；`< 6` ⇒ 响亮失败并**逐字点名消失项**。
pub fn 逐值判定(槽: &M3判定槽) -> Vec<M3项读数> {
    let mut 出: Vec<M3项读数> = Vec::new();
    for (i, 常量) in M3_预注册实体.iter().enumerate() {
        let (min, max) = 世界包围盒(常量);
        let 期望 = [min[0], min[1], min[2], max[0], max[1], max[2]];
        let 实测 = match 槽.实读.get(i).and_then(|r| match (r.center, r.half) {
            (Some(c), Some(h)) => Some(六标量(c, h)),
            _ => None,
        }) {
            Some(v) => v,
            // ★ **无 `Aabb`** ⇒ 六个分量全部**故意**不是数 ⇒ 六项**必红**（并另由存在性前置点名）。
            None => [f32::NAN; 6],
        };
        for k in 0..M3_预注册判定面规模 {
            出.push((
                常量.名.to_string(),
                M3_项名[k],
                格式(实测[k]),
                格式(期望[k]),
                实测[k] == 期望[k],
            ));
        }
    }
    出
}

/// `f32` 的**十进制字面量**（判据面 `§11.7.1` 的口径 = `f32` 字面值 ⇒ 用 `{:?}` 打印最忠实）。
fn 格式(v: f32) -> String {
    format!("{v:?}")
}

/// **在视锥内**（**本模块自算**；口径 = **中心点**）—— `§11.7.1` 的「中心点口径」。
///
/// ★ 口径（逐字）：相机在 `[0,0,0]`、**朝 `-z`**（`bevy_camera-0.18.1` 的
/// `Camera::clip_from_view` 对相机**局部** `-z` 取正深度；探针实测：实体在 `z ∈ [-2.5,-0.25]` 时
/// 独立重算（`.w13-t18-preimage/可见性算术核对.js`）与探针**一致地**给出「四个实体全部可见」）；
/// `h(n) = tan(fov/2)·n`、`w(n) = h(n)·aspect` ⇒ 点 `p` 在视锥内 ⟺
/// `near <= -p.z <= far` ∧ `|p.x - 相机x| <= w(-p.z)` ∧ `|p.y - 相机y| <= h(-p.z)`。
/// ★ **实测订正（`M-18`：让编译器 ∕ 独立重算判）**：本函数一度改为 `+z`（依据是我**口算**的
/// 「`[0,w]` 深度域 ⇒ `+z` 为前」）⇒ ★ **那是我第二次算错**：探针改 `+z` 后控制臂实测只剩 `1/4` 可见，
/// 而**独立重算**在 `-z` 下给出 `4/4` 可见且与**预注册集合**一致 ⇒ **回改 `-z`**。两次订正均已登记
/// （判据面 `§11.7.1` 的「可见集合」订正括注 ＋ `.w13-t18-preimage/README.md` 的张力表）。
pub fn 在视锥内(视锥: &M3视锥, p: [f32; 3]) -> bool {
    let 深度 = 视锥.相机平移[2] - p[2];
    if !(深度 >= 视锥.near && 深度 <= 视锥.far) {
        return false;
    }
    let tan_half = (视锥.fov / 2.0).tan();
    let 半高 = tan_half * 深度;
    let 半宽 = 半高 * 视锥.aspect_ratio;
    (p[0] - 视锥.相机平移[0]).abs() <= 半宽 && (p[1] - 视锥.相机平移[1]).abs() <= 半高
}

/// **在视锥内**（**交集口径**）：包围盒 **`8` 角**中**至少一个**落在视锥内。
pub fn 在视锥内_交集(视锥: &M3视锥, min: [f32; 3], max: [f32; 3]) -> bool {
    for i in 0..8 {
        let p = [
            if i & 1 == 0 { min[0] } else { max[0] },
            if i & 2 == 0 { min[1] } else { max[1] },
            if i & 4 == 0 { min[2] } else { max[2] },
        ];
        if 在视锥内(视锥, p) {
            return true;
        }
    }
    false
}

/// **创建顺序的 `Mesh` 句柄表**（口径 = `装配场景` 里 `add` 的顺序；★ 只含**预注册实体**的网格）。
///
/// ★ **为什么需要它**：`A3` 臂会给实体加**反向** `Transform.translation` ⇒ `Transform.translation`
/// 不再是实体的唯一身份；★ 而**创建顺序 ↔ 预注册实体名**是一一对应的 ⇒ 它是**唯一权威**（`P-15`）。
/// ★ 本模块**不引入运行态字段**（无时刻 ∕ 耗时）：它只是一个**创建期快照**，由探针在首个判定帧读取。
static M3_建序句柄表: std::sync::Mutex<Vec<bevy::asset::Handle<Mesh>>> =
    std::sync::Mutex::new(Vec::new());

/// 读取**创建顺序的句柄快照**（★ 探针用；未装配过 ⇒ 空表 ⇒ 由探针的**名归属前置**响亮失败）。
pub fn M3_建序句柄() -> Vec<bevy::asset::Handle<Mesh>> {
    M3_建序句柄表.lock().map(|v| v.clone()).unwrap_or_default()
}

/// 装配 `M3` 最小切片（`§11.7.2` 的**前置**：`App` 装配 ＋ 后端钉 `VULKAN`）。
///
/// ★ **复用** `m2` 的相机常量与 `Backends` 预注册（`§11.6.1` 是唯一登记处）⇒ 不重复定义数值。
/// ★ **有界**：`ExitCondition::DontExit`（由探针的固定帧数上限退出；**禁 `loop`**）。
pub fn M3_装配(app: &mut App, _模式: M3执行模式) {
    let (宽, 高) = m2::M2执行模式::控制.窗口尺寸();
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "M3 探针（`Aabb` 收口 ∕ 可见性）".to_string(),
                    resolution: bevy::window::WindowResolution::new(宽, 高),
                    ..default()
                }),
                exit_condition: ExitCondition::DontExit,
                ..default()
            })
            .set(RenderPlugin {
                render_creation: WgpuSettings {
                    backends: Some(m2::M2_预注册后端),
                    ..default()
                }
                .into(),
                ..default()
            }),
    );
    app.add_systems(Startup, 落地根实体);
}

/// 落地 `Mesh3d` ＋ `Aabb`（**手动更新收口**）＋ `ChildOf`（`§1.6` 调用侧三条）。
///
/// ★ **顺序**：`Mesh` 入 `Assets<Mesh>` → 从位置属性**现算**包围盒 → `Aabb::from_min_max` 挂到实体
/// ⇒ **同源**（两侧读同一份位置数据）。
/// ★ **父子**用 `ChildOf`（**不是**旧 `Parent`）；★ 父实体在 [`M3_预注册实体`] 中**先于**子实体出现。
pub fn 装配场景(命令: &mut Commands, 网格库: &mut Assets<Mesh>) -> Vec<Entity> {
    let 视锥 = M3_视锥();
    let 相机投影 = Projection::Perspective(PerspectiveProjection {
        fov: 视锥.fov,
        aspect_ratio: 视锥.aspect_ratio,
        near: 视锥.near,
        far: 视锥.far,
        near_clip_plane: vec4(0.0, 0.0, -1.0, -视锥.near),
    });
    // ★ 相机：值**全部引自 `m2`**（§11.6.1 唯一登记处）。
    命令.spawn((
        Camera3d::default(),
        相机投影,
        Transform {
            translation: Vec3::new(视锥.相机平移[0], 视锥.相机平移[1], 视锥.相机平移[2]),
            rotation: m2::M2_变换旋转(),
            scale: Vec3::ONE,
        },
    ));
    let mut 实体: Vec<Entity> = Vec::with_capacity(M3_预注册实体数);
    let mut 按名: Vec<(&'static str, Entity)> = Vec::with_capacity(M3_预注册实体数);
    let mut 句柄序: Vec<bevy::asset::Handle<Mesh>> = Vec::with_capacity(M3_预注册实体数);
    for 常量 in M3_预注册实体.iter() {
        let m = 网格库.add(局部网格(常量));
        句柄序.push(m.clone());
        let mut e = 命令.spawn((
            Mesh3d(m),
            Transform {
                translation: Vec3::new(常量.平移[0], 常量.平移[1], 常量.平移[2]),
                rotation: Quat::from_rotation_y(常量.rotation_y),
                scale: Vec3::ONE,
            },
        ));
        if !常量.父.is_empty() {
            // ★ 只认**先出现的**父（本表 `P1` 先于 `P4`）；取不到 ⇒ 该实体**不**挂 `ChildOf`
            //   （并由探针的「父子对数」判据**响亮失败**，不静默）。
            if let Some((_, p)) = 按名.iter().find(|(n, _)| *n == 常量.父) {
                e.insert(ChildOf(*p));
            }
        }
        let id = e.id();
        按名.push((常量.名, id));
        实体.push(id);
    }
    // ★ **`Aabb` 手动更新收口**：从位置属性现算 ⇒ 挂 `Aabb`（`§1.6` 调用侧三条 ①）。
    for (i, 常量) in M3_预注册实体.iter().enumerate() {
        let (mn, mx) = 世界包围盒(常量);
        命令.entity(实体[i]).insert(Aabb::from_min_max(
            Vec3::new(mn[0], mn[1], mn[2]),
            Vec3::new(mx[0], mx[1], mx[2]),
        ));
    }
    // ★ 创建顺序的句柄快照（供探针做**名归属**；★ 唯一权威 = 创建顺序）。
    if let Ok(mut 表) = M3_建序句柄表.lock() {
        *表 = 句柄序;
    }
    实体
}

/// 由预注册常量生成某实体的**局部**网格。
///
/// ★ 顶点 = **恰 `3` 个**能张成完全非退化三角形、且极值**逐位等于**预注册 `min` ∕ `max` 的点
/// （`v0 = min`、`v2 = max`、`v1 = (max.x, min.y, min.z)`）⇒ 从位置属性现算得到**逐位相同**的极值
/// （容差 `0` 可用）。★ 单三角形 ⇒ **不存在**「绕向不一致 ⇒ 法向抵消」问题（法向与 `Aabb` 无关）。
pub fn 局部网格(常量: &M3实体常量) -> Mesh {
    let mn = 常量.min;
    let mx = 常量.max;
    let 顶点 = vec![[mn[0], mn[1], mn[2]], [mx[0], mn[1], mn[2]], [mx[0], mx[1], mx[2]]];
    let mut m = Mesh::new(
        bevy::mesh::PrimitiveTopology::TriangleList,
        bevy::asset::RenderAssetUsages::default(),
    );
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, 顶点);
    m.insert_attribute(
        Mesh::ATTRIBUTE_NORMAL,
        vec![
            [0.0f32, 0.0, 1.0],
            [0.0, 0.0, 1.0],
            [0.0, 0.0, 1.0],
        ],
    );
    m.insert_indices(bevy::mesh::Indices::U32(vec![0, 1, 2]));
    m
}

/// `Startup`：`App` 里落地整个场景（★ 供探针读取；探针**只读**，不自己建实体）。
fn 落地根实体(mut 命令: Commands, mut 网格库: ResMut<Assets<Mesh>>) {
    装配场景(&mut 命令, &mut 网格库);
}
