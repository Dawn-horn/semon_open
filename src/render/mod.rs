//! 渲染面（`② 渲染自研线`）—— **最小可判切片**的落地目录（`t3`）。
//!
//! ## 边界（机器可检）
//! - 本目录**只承载可计算、可失败的判据切片**。★ **不以目视 ∕ 截图为判据**：`read_image`
//!   是**按模型路由**的能力（`src/AGENTS.md §1` 第 `13` 条）⇒ 需要"看"的量一律先做成
//!   可计算量（网格 ∕ 顶点集 ∕ 摘要）。
//! - 引擎门控**随** `crate::world_bevy`：整目录仅由 `src/lib.rs` 的
//!   `#[cfg(feature = "client")] pub mod render;` 挂载 ⇒ `--no-default-features --features server`
//!   下本目录**不参与编译**（与 `src/world/**` 的"核可独立 `cargo test`"不冲突）。
//! - ★ **本目录不重复定义**上游任何口径（`P-15` 一名一义）：网格 ∕ 摘要 ∕ 提取报告一律
//!   引自 `crate::world`，核 → 引擎的转换一律引自 `crate::world_bevy`。
//!   ★ 唯一**新增**的口径是 `m1` 的「属性规范化字节串」（判据面 `§3.2` 未给出该字节串的
//!   构造 ⇒ 在 `m1` 内**逐字登记为「契约外补充」**，不冒充上游口径）。
//!
//! ## 内容
//! - `m1`：判据面 `docs/design/渲染自研-判据面与里程碑.md` `§3.2` 的**唯一判定式**
//!   `M1(参数元组 P, 窗口 W)` 的**机器实现** —— 判据 `A`~`E` 逐条 ＋ 可失败对照 `5` 臂
//!   （`P-24`）＋ 正对照 `2` 臂。

/// ★ 本模块的标识符按判据面 `§3.2` 的**条目名逐字转写**（`判据A` ∕ `判据B` … `判据E`）——
/// 大写后缀会触发 `non_snake_case` 检查 ⇒ 在此**就地豁免**，**不**改名
/// （`P-15`：不另立第二套命名；改名会让"实现 ↔ 条目"的对应凭空多一层转写）。
#[allow(non_snake_case)]
pub mod m1;
/// ★ `m2`（波次 13 `t14`；判据面 `§11.6`）—— 与 `m1` **同体例**（逐字条目名 ⇒ 就地豁免 `non_snake_case`，**不**改名）。
/// ★ `non_upper_case_globals` 一并豁免：`§11.6.1` 的预注册项名**逐字**是小写形态
/// （`fov` ∕ `aspect_ratio` ∕ `near` ∕ `far`），实现侧常量沿用同一后缀 ⇒ 改名会破坏
/// 「预注册项名 ↔ 实现常量」的一一对应（`P-15`）。★ 本行**不引入新的全局 `#![allow]`**。
#[allow(non_snake_case, non_upper_case_globals)]
pub mod m2;
/// ★ `m3`（波次 13 `t20`；判据面 `§11.7`）—— 与 `m1`／`m2` **同体例**（逐字条目名 ⇒ 就地豁免，**不**改名）。
/// ★ 预注册项名 `center.x`∕`center.y`∕`center.z`∕`half_extents.x`∕`half_extents.y`∕`half_extents.z`
/// 的**分量后缀**是小写形态 ⇒ 实现侧常量沿用同一后缀，改名会破坏「预注册项名 ↔ 实现常量」的一一对应（`P-15`）。
#[allow(non_snake_case, non_upper_case_globals)]
pub mod m3;
/// ★ `m5`（波次 13 续做新队 `t15`；判据面 `§11.1`~`§11.4`）—— 与 `m1`／`m2`／`m3` **同体例**
/// （判据面条目名 ∕ 预注册项名**逐字**作标识符 ⇒ 就地豁免 `non_snake_case` ∕ `non_upper_case_globals`，**不**改名）。
/// ★ 载体 = 有窗口面 `M5` 的**计算逻辑**（属性规范化字节串 ∕ 资产库回读 ∕ `一轮` ∕ `跑一轮` ∕ 判定 `I`/`II`/`III`
/// ∕ 臂注入），由探针 `examples/w9t2_m5_probe.rs` **迁入**（B 路线 B1）；★ **不含** `App::run()` ∕ `winit`
/// 窗口 ∕ `exit()` —— 那些**留在**探针（判据面 `§11.5` 位置控制）。
#[allow(non_snake_case, non_upper_case_globals)]
pub mod m5;
/// ★ `surface_nets`（波次 13 续做新队 `t18`；② Bevy 移植主体 ①）—— **Surface Nets 核心算法**
/// （体素密度场 → 流形网格：每 `cell` 一顶点 ∕ 零交边中点平均 ∕ 逐零交边连四边形 ∕ 三角化；
/// 天然流形 ⇒ 非流形边 = `0`）。★ **纯 Rust ∕ 零 `bevy` 依赖**（独立可测试：`rustc --test` 直跑 5/5；
/// `cargo test --lib render::surface_nets`）。★ **不含** `App` ∕ `ECS` ∕ `Mesh`（那些在调用侧）。
pub mod surface_nets;
/// ★ `density`（波次 13 续做新队 `t21`；② Bevy 移植主体 ②）—— **密度场接口**（`SDF` 约定：正 = 固体 ∕
/// 负 = 空气）＋ 手写 **3D Perlin** `fBm` 噪声（`NoiseDensity`：频率 ∕ 振幅 ∕ octaves 可配 ∕ 零外部 crate）
/// ＋ 桥接 `sample_to_array`（行主序 ⇒ 直接传 `surface_nets::extract`）。★ 纯 Rust ∕ 零 bevy 依赖。
pub mod density;
/// ★ `chunk`（波次 13 续做新队 `t22`；② Bevy 移植主体 ③）—— **分块系统**（`ChunkCoord` ∕
/// `CHUNK_DIMS = [32,32,32]` ∕ `extract_chunk(_lod)` ∕ `Lod` 3 级）。★ **共享面设计**：采样维度 =
/// `CHUNK_DIMS + 2` ⇒ 相邻块共享面密度**逐位相同** ⇒ Surface Nets 提取面一致 ⇒ 无缝；
/// 四边形按「4 cell 全在采样范围」所有权规则恰被一块发出 ⇒ 无裂缝 ∕ 无重复。★ 纯 Rust ∕ 零 bevy 依赖。
pub mod chunk;
/// ★ `plugin`（波次 13 续做新队 `t16`；② Bevy 移植 · B2）—— 渲染插件**骨架**（★ 纯工程结构）：
/// `RenderPlugin` 的 `build()` 目前只做空注册（`app.add_systems(Update, ())` 空集 ⇒ 零运行时影响），
/// `M1`~`M5` 的 `System` 由后续单（B3+）逐里程碑填入。★ 本件**只在 `client` feature 下编译**
/// （外层 `render` 门控 ＋ 本行内层 `cfg` 双保险，与既有门控一致）；**不改** `Cargo.toml`。
#[cfg(feature = "client")]
pub mod plugin;
#[cfg(feature = "client")]
pub use plugin::RenderPlugin;
/// ★ `app`（`t2` · Phase 1「看得见」地形上屏 MVP）—— Bevy `App` **装配面**：窗口 `1280×720` ∕
/// 三维相机（`[-20,15,-20]` 朝原点）∥ 平行光 ∕ 环境光 ∕ 自研渲染插件 ⇒ 详见该件文档；
/// 地形提取 ∕ 网格 ∕ 飞行相机 ∕ 截图**留在调用侧** `examples/render_demo.rs`（位置控制）。
/// ★ 门控与 `plugin` 一致（内层 `cfg` 双保险）。★ `t4`（captain 追授）：本段措辞订正 ——
/// 本文件代码区不得含 `m1` 结构门禁的任何缺席针字面（引擎类型名一律用中文表述）。
#[cfg(feature = "client")]
pub mod app;
