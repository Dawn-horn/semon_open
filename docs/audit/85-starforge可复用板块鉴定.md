# starforge（旧 Rust/Bevy 工程）可复用板块鉴定

> **鉴定对象**：`C:\Users\Administrator\Game\test\wrsk\starforge`（**第三方/旁支旧工程**，与本仓 `wrsk/` 的 Three.js 原型**不是同一个对象**）。
> **鉴定目的**：为本项目「星域探索」（Rust edition 2024 ＋ Bevy 0.18.1）判断：**哪些板块能复用、哪些必须放弃、差异在哪**。
> **★ 报告等级（逐字）**：**阅读级（源码阅读）—— 本报告不含任何运行级证据**。
> ⇒ 未跑 `cargo`（未 `build`／未 `check`／未 `test`／未 `clippy`）；未跑 `starforge.exe`；**未触碰 `target/`**（仅读文件名/大小/`mtime` 三项属性，未进入内容）；未看任何渲染结果。
> **★ 判定强度上限**：本报告所有「可复用性」档位都是**静态阅读结论**，**不是**「已编译通过」或「已跑通」。凡缺证据处一律进 **§5 不可判出口**。

---

## §0 口径与规模

### 0.1 实际读了哪些文件（逐条路径；全部为**完整读取**，除注明「部分」者）

**被鉴定对象（starforge）**：

| # | 路径 | 读法 |
|---|---|---|
| 1 | `starforge\Cargo.toml` | 全文 |
| 2 | `starforge\crates\core\Cargo.toml` | 全文 |
| 3 | `starforge\crates\world\Cargo.toml` | 全文 |
| 4 | `starforge\crates\player\Cargo.toml` | 全文 |
| 5 | `starforge\rust-toolchain.toml` | 全文 |
| 6 | `starforge\.gitignore` | 全文 |
| 7 | `starforge\.github\workflows\ci.yml` | 全文 |
| 8 | `starforge\src\main.rs` | 全文 |
| 9 | `starforge\src\assets.rs` | 全文 |
| 10 | `starforge\crates\world\src\lib.rs` | 全文 |
| 11 | `starforge\crates\world\src\chunk.rs` | 全文 |
| 12 | `starforge\crates\world\src\voxel_field.rs` | 全文 |
| 13 | `starforge\crates\world\src\noise.rs` | 全文 |
| 14 | `starforge\crates\world\src\marching_cubes.rs` | 全文 |
| 15 | `starforge\crates\world\src\chunk_gen.rs` | 全文 |
| 16 | `starforge\crates\world\src\streaming.rs` | 全文 |
| 17 | `starforge\crates\world\src\mesh.rs` | 全文 |
| 18 | `starforge\crates\world\src\biome.rs` | 全文 |
| 19 | `starforge\crates\world\src\vegetation.rs` | 全文 |
| 20 | `starforge\crates\player\src\lib.rs` | 全文 |
| 21 | `starforge\crates\player\src\config.rs` | 全文 |
| 22 | `starforge\crates\player\src\controller.rs` | 全文 |
| 23 | `starforge\crates\player\src\collision.rs` | 全文 |
| 24 | `starforge\crates\player\src\gathering.rs` | 全文 |
| 25 | `starforge\crates\core\src\lib.rs` | 全文 |
| 26 | `starforge\crates\core\src\blocks.rs` | 部分（结构体/表头/测试名） |
| 27 | `starforge\crates\core\src\biomes.rs` | 部分（同上） |
| 28 | `starforge\crates\core\src\items.rs` | 部分（同上） |
| 29 | `starforge\crates\core\src\creatures.rs` | 部分（同上） |
| 30 | `starforge\crates\core\src\planets.rs` | 全文（较短） |
| 31 | `starforge\crates\core\src\recipes.rs` | 部分（同上） |
| 32 | `starforge\crates\world\src\mc_tables.rs` | 部分（头部 ＋ `EDGE_TABLE`／`HALF_TRI_TABLE`／`FULL_TRI_TABLE`／`get_tri_table`／`CORNER_OFFSETS`／`EDGE_CORNERS` 各定义处） |
| 33 | `starforge\crates\world\src\tri_table_data.rs` | 部分（头部，确认是 `[[i8;16];128]` 字面量表） |
| 34 | `starforge\err.txt` | 全文 |
| 35 | `starforge\test_err.txt` | 全文（按 UTF-8 读；`read` 工具报「binary file」） |
| 36 | `starforge\test_final.txt` | 前 60 行 |
| 37 | `starforge\test_out.txt` | 全文 |
| 38 | `starforge\test_output.txt` | 全文 |
| 39 | `starforge\test_lib_output.txt` | 全文 |
| 40 | `starforge\clippy_err.txt` | 全文 |
| 41 | `starforge\clippy3.txt` | 全文 |
| 42 | `starforge\clippy_output.txt` | 全文 |
| 43 | `starforge\clip2.txt` | 前 60 行 |

**判据面（本项目规格；**只读**，**零改动**）：**

| # | 路径 | 读法 |
|---|---|---|
| 44 | `docs\design\S0-数据面冻结契约.md` | 全文 |
| 45 | `docs\design\世界核MVP-接口契约.md` | §0／§1.1／§1.2／§1.3／§1.5／§1.6／§2.1／§2.2／§5 逐节 |
| 46 | `docs\design\三角形-四面体世界落地方案.md` | §2（2.0–2.3）／§4.1／§4.2 逐节 |
| 47 | `docs\design\密度场与种子链规格.md` | §2.1／§2.2／§2.9／§2.10／§3.1／§3.2／§3.3／§5.2／§5.3／§5.7／§6.3 逐节 |
| 48 | `docs\design\G-7-真实感地形生成落地方案.md` | §3.2／§四（落地批次）逐节 |
| 49 | `docs\audit\02-bevy-port.md` | 头部 ＋ §0（结论速览） |
| 50 | `AGENTS.md`（根） | 全文（经会话注入） |

★ **读了但**未作为判据使用：`docs\audit\85-*` 之外的同目录既有报告（仅列目录，未读内容）。

### 0.2 没读的与原因

| 未读对象 | 原因 |
|---|---|
| `starforge\target\**`（15.7 GB） | **任务明令禁止触碰**；只取 4 个 `.exe`／`.rlib`／`.d` 的**属性**（名称、字节、`mtime`）作**时间线证据**，**未读内容、未执行** |
| `starforge\Cargo.lock`（127 620 B） | 与「哪些代码形态可复用」无因果；且**未构建** ⇒ 锁文件不能证明「能编译」。**不进判据** |
| `starforge\build_errors.txt`／`clippy_out.txt`／`fmt_err.txt` | 三次取字节均为 **0 B**（空文件）⇒ **无信息**（`P-21`：**「空」是当时值**） |
| `starforge\extract_models.ps1`（1 687 B） | PowerShell 资产导出脚本，与 Rust 板块复用性无关；**未读** |
| `starforge\test_final.txt` 第 60 行之后 | 前 60 行已给出结论所需信息（`dead_code` 警告清单 ＋ 编译顺序） |
| `starforge\clip2.txt` 第 60 行之后 | 同上（`clippy --workspace` 警告，非判据） |
| `wrsk\**`（本项目探针，含 `tetra-*/README.md`、`world-parity/README.md`、`terrain-lab`） | **只列了文件树与 6 个 README 头部**；★ 本报告的「本项目路线」一律**引用 `docs/design/**` 的规格正文**，**不引用探针 README**（避免跨载体升级证据等级，`P-18`） |
| 本项目 `src\**` | 只在**目录/文件清单**层面看了一眼（`src\world\{carrier,dig,extract,field,mod}.rs` 的文件名与字节）；**未读内容** ⇒ 凡涉及「本项目实现现状」的判断，本报告**一律不写**（只写规格要求） |
| `okf\**`、`docs\audit\00`–`84`、`docs\architecture\**` | 与本鉴定无直接因果；**未读** |
| `.agent-teams\**` | 项目纪律明令**不得人工读取** |

★ **重要澄清（防混淆）**：`docs\audit\02-bevy-port.md` 等既有报告里的 `STARFORGE` = **`wrsk/` 的 Three.js r128 网页工程**；本报告的 `starforge` = **`C:\Users\Administrator\Game\test\wrsk\starforge` 的 Rust/Bevy workspace**。**两者是不同对象**，本报告不引用前者作为后者的证据。

### 0.3 规模（计数口径逐条写死，`P-19`）

| 量 | 读数 | 口径 |
|---|---|---|
| 源面文件数 | **50** | **文件个数**（`-Recurse -File`，排除 `target\`） |
| 源面字节合计 | **337 249 B** | **文件字节求和**（同上判定面） |
| `.rs` 文件数 | **26** | **文件个数** |
| `.rs` 字节合计 | **179 187 B** | **文件字节求和** |
| crate 数 | **4** | **workspace `members` 条目数**（`.`, `crates/core`, `crates/world`, `crates/player`） |
| 根目录散落日志/错误文件数 | **17** | **根目录一层 `.txt` 文件个数**（含 3 个 0 B 文件） |
| 锚（唯一 `SHA256`） | `starforge\Cargo.toml` = `A419B96D018A0FB3F9D6D81B3F81D8203549C41252574C6EAD37D30015F0B04F`（`len=64` ✓）／**1360** B | **文件字节 ＋ `Get-FileHash -Algorithm SHA256`** |

★ **本报告不登记行号**（本项目纪律：`P-20`）⇒ 引用一律「**文件 ＋ 标识符／模式串**」。

---

## §1 starforge 现状判定

### 1.1 工程结构（**读得的事实**）

- 形态 = **Rust workspace**：`Cargo.toml` 的 `[workspace]` ＋ `members = [".", "crates/core", "crates/world", "crates/player"]`（4 成员）；`resolver = "2"`；`edition = "2021"`（**本仓是 2024**）。
- 依赖（`[workspace.dependencies]`）＝ `bevy "=0.15.2"`（**精确钉版**，`default-features = false`）／`glam 0.29`／`noise 0.9`／`rand 0.8`／`bevy_rapier3d 0.28`／`bevy_egui 0.31`／`bincode 1`／`serde 1`／`serde_json 1`／`base64 0.22`／`log 0.4`。
- 分层：`crates/core` =「**零引擎依赖纯数据层**」（其 `Cargo.toml` 只依赖 `serde`；`lib.rs` 逐字写「严禁引入 bevy、glam、rapier 或任何渲染/物理/噪声库」）｜`crates/world` = 地形生成 ＋ Bevy ECS 桥接 ＋ Rapier 碰撞体｜`crates/player` = 控制/碰撞/采集（依赖 `bevy_egui` ＋ `bevy_rapier3d`）。
- **无 `.git`**（`Test-Path .git` = `False`）⇒ **无提交历史**，`git` 无法作为「哪一版是最后一版」的证据。
- **有 CI 定义但无 `.git`**：`.github\workflows\ci.yml` 定义 `cargo fmt --check`／`cargo clippy --workspace --all-targets --all-features`／`cargo test --all-features`／`cargo build --release`，且 `RUSTFLAGS: "-D warnings"` ⇒ **该 CI 从未在本仓可运行**（无远端/无历史）。
- 工具链 = `rust-toolchain.toml` 的 `channel = "stable"`（**浮动**，非钉版）。
- 清单里有两个「已登记未用」的依赖：`bincode`、`base64` 中 `bincode` **全源 0 命中**（见 §2 §2.8）。

### 1.2 入口与运行形态（**读得的事实**）

- 入口 `src\main.rs::fn main`：`DefaultPlugins` ＋ `WorldPlugin` ＋ `PlayerPlugin` ＋ `RapierPhysicsPlugin::<NoUserData>::default()` ＋ `EguiPlugin`。
- 启动态 = **`GameState { #[default] Running }` 单变体**（注释逐字写「Phase 2+ 将扩展 `Menu → Loading → Planet → Atmo → Space → Docked → Warp`」）⇒ **状态机是空壳**。
- 渲染后端**被强制指定**：`WgpuSettings { backends: Some(Backends::VULKAN | Backends::GL) }`（注释归因「DX12 swapchain state-transition bug（`INVALID_SUBRESOURCE_STATE`）」）＋ `RenderPlugin { render_creation: wgpu_settings.into() }`。
- 窗口/输入：`handle_mouse_lock`（LMB/RMB 锁定光标、`ESC` 释放）＋ `handle_exit`（仅在 `cursor_released` 条件下 `ESC` 退出）。
- 相机/玩家是**同一个实体**：`Camera3d` ＋ `FlyCamera` ＋ `FpsController` ＋ `Grounded` ＋ `GatheringState` ＋ `RigidBody::KinematicVelocityBased` ＋ `Collider::capsule_y(0.85, 0.35)` ＋ `KinematicCharacterController`（`offset: CharacterLength::Absolute(0.01)`, `slide: true`）。
- 自述阶段（`main.rs` 模块文档）：Phase 0 ✅／Phase 1a ✅／Phase 1b ✅（MC 全管线）／Phase 1c L2（M3.1-M3.5）**待实现**；`crates\player\src\lib.rs` 的模块表把 `gathering` 标成 🔜，而 `main.rs` 窗口标题写 "Phase 1c — Player (M3.1-M3.5 WIP)"。

### 1.3 构建状态：**停在一个「编译期已修、但最后一次留档是失败」的中间态 —— 结论 = 不可判**

**注意：判定 stop 状态时出现三路互相矛盾的静态证据 —— 这正是不能给出「能编译/报错态」断言的原因。**

| 证据 | 读数 | 方向 |
|---|---|---|
| `err.txt`（`mtimeUtc` = `2026-07-26T16:24:31Z`，**是所有 `.txt` 里最后一个被写的**） | `error[E0308]: mismatched types` @ `crates\player\src\gathering.rs`：`egui::ProgressBar::new(progress as f64)` —— `expected f32, found f64`；尾部逐字 `error: could not compile starforge-player (lib) due to 1 previous error` | ⇒ **失败** |
| **现役源** `crates\player\src\gathering.rs`（`mtimeUtc` = `2026-07-26T16:24:35Z`，**比 `err.txt` 晚 4 s**；`SHA256` = `BADCC909B01B520520150E776B0716BF8069D4464EFB9E5CFBD20AA0C6C686FF`） | 该处逐字已是 `egui::ProgressBar::new(progress)`（**无 `as f64`**） | ⇒ **该错已被修** |
| `target\debug\deps\libstarforge_player-07e16fe19552536c.rlib`（12 404 514 B，`mtimeUtc` = `2026-07-26T16:26:24Z`）＋ 同名 `.rmeta`（`16:26:22Z`） | **存在一个晚于该错误的、目标为 `starforge-player` 的成功编译产物** | ⇒ **失败之后确实又有一次成功编译**（**等级 = 文件属性级，非运行级**） |
| `test_out.txt`／`test_output.txt`／`test_lib_output.txt` | 逐字含 `test result: ok. 25 passed; 0 failed`（两个文件）／`26 passed; 0 failed`（`test_lib_output.txt`） | ⇒ **`crates/world` 侧曾全绿**；★ **但这三条是 `.txt` 留档，不是本会话复跑**（`P-18`：**不得**升级为「现在也绿」） |

⇒ **判定（逐字）**：**starforge 的「现在能不能编译」= 不可判**。可判的只有两条：
1. **最后一次留档的编译结果是失败**（`err.txt`，`mtime` 最晚）；
2. **该失败点是 `crates\player\src\gathering.rs` 的一处 `f32/f64` 类型错，且现役源已不含该错**（并有一个 2 分钟后生成的 `starforge-player` `.rlib` 与之相容）。
⇒ ★ **不得**把「有 `target\debug\starforge.exe`」当成「现在能构建」的证据（见 1.4）。

### 1.4 「源面停更、`target/` 里有一个更晚的 `starforge.exe`」怎么读

| 事实 | 读数 |
|---|---|
| 源面最后改动 | `2026-07-26T16:24:35Z`（`crates\player\src\gathering.rs`） |
| 产物 `target\debug\starforge.exe` | 49 640 448 B，`mtimeUtc` = **`2026-07-27T01:35:58Z`**（**晚约 9 h 11 min**）；同名 `target\debug\starforge.d` = `2026-07-27T01:35:59Z` |
| 另一产物 `target\release\starforge.exe` | 27 835 392 B，`mtimeUtc` = `2026-07-26T11:36:29Z`（**早于源面停更 4 h 48 min**） |

★ **纪律性读法**：`mtime` **不是锚**（项目纪律：**mtime 变动 ≠ 内容变动**，且**只有 `SHA256` 是锚**）。该 `.exe` **晚于源面停更**，说明「曾有一次链接成功」；但：
- **不能**说明它对应现役源（**未运行、未比对**）；
- **不能**说明它现在还能跑（**未执行**，且任务明令禁止执行）；
- ⇒ 本报告对该 `.exe` 的结论只有一条：**它在盘，属「2026-07-27 的一次链接产物」，其可运行性 = 不可判**。

### 1.5 §1 小结（**一句话状态判定**）

> **starforge = 一个「Phase 1b/1c 之间的半成品 Rust/Bevy 0.15.2 workspace」**：地形侧（noise→voxel→MC→streaming→biome→vegetation）**代码完整、自带 25~26 条单测留档全绿**；玩家侧（M3.1–M3.5）**最后留档为编译失败、失败点已在源上修掉；无 `.git`、无 CI 可跑、`target/` 15.7 GB 且含一个晚 9 h 的 `.exe`**。⇒ **它不是「已停产的成品」，而是「停在修改中途、缺少构建能力验证的开发快照」**。

---

## §2 逐板块鉴定表（**核心**）

> **档位定义（本报告自定，逐字说明，防歧义）**：
> - **可直接复用** = 该文件**不依赖 bevy／bevy_egui／bevy_rapier3d／`noise` crate 的 API 面**，语义（单位/坐标/符号约定）与本项目规格**无冲突** ⇒ 可近乎原样搬入（仍**必须**过本仓编译，见 §5）。
> - **需改造后可复用** = 依赖旧引擎 API（Bevy 0.15.2 / egui 0.29 / Rapier 0.28）或需按本仓命名/单位/精度改签，**算法内核值得保留**。
> - **不可用** = 与本项目**表示层或语义层或确定性契约**冲突（**不是**「代码质量差」）。
> - ★ **凡证据不足 ⇒ 归「不可判」**（归入 §5），**不**升档。
>
> **★ 全表前提（行业级硬事实，本报告的唯一「外部知识」）**：本项目 = **Bevy 0.18.1 ＋ bevy_egui 0.39 ＋ egui 0.33**（`Cargo.toml`）；starforge = **Bevy 0.15.2 ＋ bevy_egui 0.31 ＋ egui 0.29 ＋ bevy_rapier3d 0.28**。⇒ **任何依赖这些 crate API 的文件，都不可能「直接复用」**（跨 3 个 Bevy 小版本的 API 破坏），本表**不再逐行重复这条理由**，只在「迁移要改什么」列写**具体**改动点。

### 2.1 世界/区块表示与生成（`crates/world`）——**本表最重的一块**

| # | 板块名 | 承载文件 ＋ 关键标识符 | 它做什么 | 可复用性 | 证据（模式串／结构；等级 = 阅读级） | 迁移到本项目要改什么 |
|---|---|---|---|---|---|---|
| 1 | **区块坐标与人造生命周期标记** | `crates\world\src\chunk.rs`：`CHUNK_SIZE = 16`｜`ChunkCoord{x,y,z:i32}`＋`from_world`／`world_origin`／`world_origin_vec3`／`chebyshev_distance`｜`ChunkPending`／`ChunkRendered`／`ChunkMeshRoot` | 世界坐标 ↔ 离散区块坐标（`floor(p/16)`）；三个空标记组件驱动「待生成→已生成→可整体卸载」 | **需改造后可复用**（`ChunkCoord` 一族）／**不可用**（三个标记） | `ChunkCoord` 只依赖 `bevy::prelude::Component + Reflect` 与 `glam::Vec3`（`derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Component, Reflect)`）；`CHUNK_SIZE` 只读 `VOXEL_SIZE` | ★ **不变量冲突**：本项目 `[DEC] §3.11 D2` = **立方格 ＋ Kuhn/Freudenthal 6 四面体**，且 `世界核MVP-接口契约 §0.2` 定义**世界坐标单位 = 格（`1 格 = 1.0`）**；starforge 的 `VOXEL_SIZE = 1.0` 与 `CHUNK_SIZE = 16` **数值上相容**，但**只有 `ChunkCoord` 的坐标换算逻辑**可留，`Component/Reflect` 派生与三个标记语义必须按本仓「材料化窗口」（窗口 ≠ 区块）重写 |
| 2 | **体素标量场 ＋ 配置** | `crates\world\src\voxel_field.rs`：`VoxelFieldConfig{seed,frequency,amplitude,octaves,lacunarity,persistence,cave_threshold,surface_level,y_scale}`｜`VoxelField{stride,densities:Vec<f32>}`＋`new`／`get`／`set`／`fill_from_noise`／`fill_from_params`／`fill_from_params_blended` | `(CHUNK_SIZE+1)³` 密度网格；按世界原点逐点采样噪声填充；含「逐体素生物群系混合」变体 | **不可用**（作为**世界表示**）／**仅可借鉴**（作为**局部稠密缓存**） | `VoxelField::get/set` 用 `densities[y*stride*stride + z*stride + x]`；`fill_from_params_blended` 逐点调 `crate::biome::world_temp_humidity` ＋ `blended_density_params`；★ `cave_threshold` **在写配置里但生成器从不消费**（`noise.rs` 逐字 `当前噪声生成器未使用此字段`／`TODO(M2.7)`） | ★ **冲突在三处**：① **缓存 ≠ 表示** —— 本项目的表示是「**每格 1 bit 实体性 ＋ 每格 1 B 损伤 ＋ 隐式 6 四面体**」（`[TET] §2.2`），**稠密 `f32` 场既不是表示也不是权威**；② `surface_level` 与 `d ≥ 0` 的**判据形式不同**；③ `blended_density_params` 引入**sin/cos ＋ f32**（见行 6）。**可留的只有**：`VoxelField` 的**线性索引约定**（`(y,z,x)`）与「stride = 尺寸+1」的**采样点＝格点**约定（与 `[DFIELD] §3.2`「采样点 = 整数格点」**方向一致**） |
| 3 | **MC 等值面提取（算法）** | `crates\world\src\marching_cubes.rs`：`VOXEL_SIZE = 1.0`｜`McMesh{positions,normals,colors,indices}`｜`extract_mesh(grid,&surface_level)`／`polygonize_cube`／`vertex_color` | 遍历 `(stride-1)³` 个 cube；8 角点符号 → `cube_index`；查表取 12 边交点（线性插值）；**每 cube 一个中心差分梯度**作 3 顶点共享法线；顶点色 = 高度带 ＋ 坡度 | **不可用**（交付基线冲突） | `polygonize_cube` 内 `let t = (surface_level - v0) / (v1 - v0)`；`grad_x = ((cv[1]+cv[3]+cv[5]+cv[7]) - (cv[0]+cv[2]+cv[4]+cv[6])) / (4.0*VOXEL_SIZE)`；`vertex_color` 三段硬编码阈值 `height < 0.2` / `< 0.5` | ★ **判定面**：本项目交付基线 = **`dual提取`（整格 DC/QEF）**（`契约 §1.5` 逐字 `pub fn dual提取`），且**载体是 Kuhn 六四面体**、提取走 **marching tetrahedra 位移**（`[TET] §2.2`：「顶点位置 = 格点 + marching tetrahedra 位移」）⇒ **MC over cubic 的 15 种歧义 case 处理与本项目无关**；本项目另要求 **`开放边 = 0`／`非流形棱`／`法向偏差p95`／`顶点场残差p95`** 四个报告量（`契约 §1.5 提取报告`），starforge **一个都没有**。★ **仅可借鉴**：「**每 cube 一个梯度 → 3 顶点共享**」这一**法线平滑**技巧（`dual提取` 侧同样需要面法向） |
| 4 | **MC 查找表** | `crates\world\src\mc_tables.rs`：`EDGE_TABLE: [u16;256]`｜`HALF_TRI_TABLE: [[i8;16];128]`（`include!("tri_table_data.rs")`）｜`FULL_TRI_TABLE`（`LazyLock`，`128..255` 由 `HALF_TRI_TABLE[255-i]` **补位**得到）｜`get_tri_table`／`CORNER_OFFSETS: [(f32,f32,f32);8]`／`EDGE_CORNERS: [(usize,usize);12]` ＋ `crates\world\src\tri_table_data.rs`（字面量表） | Lorensen–Cline 1987 的 256 case 拓扑表，半表 ＋ 互补推导 | **不可用** | `mc_tables.rs` 头逐字 `Public domain — sourced from Paul Bourke's polygonization code`；`FULL_TRI_TABLE` 逐字 `table[..128].copy_from_slice(&HALF_TRI_TABLE);` ＋ `let mut comp = HALF_TRI_TABLE[255 - i];` | 本项目**不用立方体 MC 表**（载体是四面体，单胞 16 配置、**拓扑唯一**，`[TET] §4.2`）⇒ 表整块无用途。★ **可能的例外**：若本项目的 `primal回落提取` 需要 2-2 面歧义配对表（`契约 §1.5 二二歧义规则`），starforge **没有**该表 ⇒ **无贡献** |
| 5 | **MC mesh → Bevy `Mesh` 转换** | `crates\world\src\mesh.rs`：`mc_mesh_to_bevy_mesh(&McMesh) -> Mesh` | 填 `ATTRIBUTE_POSITION/NORMAL/UV_0/COLOR` ＋ `Indices::U32`；UV 用 `[p[0]*0.25, p[2]*0.25]` 的平面映射 | **需改造后可复用**（结构可留） | 逐字 `mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, ...)`；注释逐字 `UV 为简单平面映射（Phase 0 PoC）` | ★ **本项目接缝明确禁止**：`契约 §5.2` 要求核输出 `网格{顶点:Vec<[f32;3]>, 面:Vec<[u32;3]>}` 为**纯数据**，转换**只能**发生在 `src\world_bevy.rs`（`#[cfg(feature = "client")]` 门控）；且本项目出**面级材质带 `u8`**（`契约 §5.3`）、**不出顶点色** ⇒ 本文件的**属性装配顺序**可留，**顶点色＋UV 两段必须删** |
| 6 | **生物群系判定 ＋ 噪声参数混合** | `crates\world\src\biome.rs`：`BiomeQuery{biome,blend_weight}`｜`world_temp_humidity(wx,wz,seed)`｜`find_biome(temp,hum)`｜`biome_density_params`／`blended_density_params` | 用 **sin/cos** 造 2D 温湿度场 → 取温度-湿度空间**最近 3 个**群系 → 按 `1/(dist+1e-6)` **反比加权**混合 `frequency/amplitude/base_density/y_scale` | **不可用**（★ 用户前提的核心重合点） | 逐字 `let temp = (wx.mul_add(scale, s).sin().mul_add(0.5, 0.5)).clamp(0.0, 1.0);` ＋ `let hum = (wz.mul_add(scale, s * 1.7).cos()...)`；`let weight = 1.0 / (dist + epsilon);`；`let top_n = 3.min(distances.len());` | ★★ **直接撞本项目确定性契约**（`[DFIELD] §5.7`）：**①** 生成路径**禁止 `sin/cos/tan/exp/log/pow`**（libm 实现差异）⇒ `world_temp_humidity` **正面违反**；**②** 生成路径**必须用 f64 中间量、禁止 f32 累加** ⇒ 本函数全 f32 **违反**；**③** 逐点最邻近 + 浮点加权 ⇒ **不确定的归约顺序**（`§5.7` 第 4 条禁止）。★ **仅可借鉴**：「**按温湿度二维空间选群系**」这一**分类思路**与 `S0` 的 `TEX/UI` 无关，但与 `[DFIELD] §3.3 band 枚举`「新暴露面按材质带取色」**方向可对齐**；**混合算子本身**必须换成**整数/有理多项式**（`§5.7` 第 3 条：Perlin `fade(t)=t³(t(6t−15)+10)`、`smoothstep`、`mix32`、`mulberry32`） |
| 7 | **地表高度搜索（列采样器）** | `crates\world\src\noise.rs`：`SURFACE_STEP = 0.5`｜`find_surface_height(wx,wz,search_base_y,&NoiseGenerator,DensityParams) -> Option<f32>` | 从 `search_base_y + CHUNK_SIZE + 80`（`.min(256.0)`）向下按 0.5 步长采样密度列，找 air→solid 过零点并**线性插值** | **需改造后可复用**（算法形态） | 逐字 `let max_y = (search_base_y + CHUNK_SIZE as f32 + SEARCH_EXTRA).min(256.0);`／`let min_y = (search_base_y - 5.0).max(-20.0);`／`if density >= 0.0 && last_density < 0.0`；文档逐字 `每次调用最多采样 … ≈ 200 个密度值` | ★ 与本项目 `LOD-03`（`surfaceHeightSmooth(x,z)` vs `columnTopVoxel(x,z)+0.5`，`1e6` 采样、差 `≤ 1 格` @ `99.9%` 分位）**同一问题域**；但：**①** 本项目的符号约定是 `d ≥ 0` **在格点上**判实体、`D_surf = H(x,z) − y`（`[DFIELD] §2.1`）⇒ **应直接由 `D_surf` 解析求根**（单调、可闭式），**不需要 0.5 步长的数值扫描**；**②** 硬编码 `256.0` / `-20.0` 与本项目 `WORLD_H ≥ 128`（`§2.10`）**不同口径**，**不得**照搬夹取范围。★ **可留**：`乘步长向下 + 线性插值 + 返回 Option` 的**接口形态** |
| 8 | **区块生成桥（数据流编排）** | `crates\world\src\chunk_gen.rs`：`MAX_CHUNKS_PER_FRAME = 4`｜`setup_world`｜`build_pending_chunks`｜`spawn_chunk_mesh_child` | `ChunkPending` → `VoxelField::fill_from_params_blended` → `extract_mesh` → `mc_mesh_to_bevy_mesh` → 子实体（`Mesh3d` ＋ `MeshMaterial3d` ＋ `ChunkMeshRoot` ＋ `Collider::trimesh`）；空网格仍标 `ChunkRendered` | **需改造后可复用**（编排骨架）／★ **两处细节 = 反面教材** | 逐字 `let trimesh_collider = Collider::trimesh(vertices, indices);`；逐字 `MeshMaterial3d(materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 1.0, ..default() }))`；逐字 `commands.entity(entity).remove::<ChunkPending>().insert(ChunkRendered).add_child(mesh_entity);` | ★ **反面教材 1（显存）**：**每个区块**都 `materials.add(...)` **新建一个材质**（内容恒定 `WHITE/roughness 1.0`）⇒ 材质数 = 区块数；正解 = 建**一个** `Handle<StandardMaterial>` 到处 `clone`。★ **反面教材 2（物理）**：每块 `Collider::trimesh`（`crates\world\Cargo.toml` 内声明 `bevy_rapier3d.workspace = true`）。★ **编排骨架可留**：「**上限节流 ＋ 空网格短路仍标完成**」是防重复处理的正确写法。**必须改**：`add_child` → `ChildOf`；`remove/insert` 标记 → 与本仓状态机对齐 |
| 9 | **区块流式加载/卸载** | `crates\world\src\streaming.rs`：`UNLOAD_BUFFER_CHUNKS = 2.0`｜`MAX_SPAWN_PER_FRAME = 16`｜`StreamConfig{load_radius,unload_radius_world}`｜`stream_chunks`／`unload_distant_chunks` | 按相机所在 `ChunkCoord` 在 `x/z ∈ [-r,r]`、**`y ∈ [-1,1]`** 生成 `ChunkPending`；超 `unload_radius_world`（欧氏²）则 `despawn_recursive` | **需改造后可复用**（骨架） | 逐字 `for dy in -1..=1`；逐字 `if dist_sq > unload_sq { commands.entity(entity).despawn_recursive(); }`；逐字 `load_radius` = **曼哈顿距离口径**注释 vs `unload_radius_world` = **欧氏距离口径** 注释 | ★ **两处口径不一致（本文件自述即如此）**：加载半径注释写 Manhattan、卸载半径是欧氏 ⇒ 若照搬必须**先统一口径**（`P-19`：计数/口径必连）；★ **`y ∈ [-1,1]` 只流 3 层**（注释自认「Full 3D streaming is deferred to Phase 2+」）⇒ 与本项目「材料化窗口随玩家/视线按需下移」（`[DFIELD] §2.10`）**不是同一机制**；★ `despawn_recursive` 在 Bevy 0.18 已由**递归 despawn 语义**取代 ⇒ 必改 |
| 10 | **植被/资源节点放置** | `crates\world\src\vegetation.rs`：`NODES_PER_CHUNK = 6`｜`NODE_SIZE = 0.4`｜`VegetationPlanted`／`ResourceNode{node_type:BlockId}`｜`plant_resource_nodes`／`pick_resource_type`／`node_color_for_type` | 对已渲染区块随机取 6 个 `(x,z)` → 查地表高度 → 按群系选 `BlockId` → spawn `Cuboid` 立方体挂在区块下 | **不可用**（随机源 ＋ 领域错位） | 逐字 `let mut rng = rand::thread_rng();`（**每帧新建**）＋ `rng.gen_range(1.0..chunk_extent - 1.0)`；`pick_resource_type` 里逐字 `Desert \| Beach \| Savannah => { if rng.gen_bool(0.6) { BlockId::PlantFiber } ... }` | ★ **冲突两处**：**① 随机源**：`thread_rng()` 是**不可寻址/不可复现**的**流**，正面违反 `[DFIELD] §5.2`「`mix32` 可寻址派生，不是流」与 `§5.3` 盐值登记表；**② 领域**：本项目 `[DFIELD] §6.3 R6` 明令**结构物不得用块内压印**，必须改为「**世界坐标纯函数（声明式节点）**」⇒「区块内随机 6 个点」**结构性错误**。★ **可留**：`VegetationPlanted` 式「**一次性幂等标记**」防重复放置的写法 |

### 2.2 渲染与相机/光照/材质

| # | 板块名 | 承载文件 ＋ 关键标识符 | 它做什么 | 可复用性 | 证据（等级 = 阅读级） | 迁移要改什么 |
|---|---|---|---|---|---|---|
| 11 | **光照 ＋ 相机初始化** | `src\main.rs`：`setup_scene` | 生成 `DirectionalLight{illuminance:12000.0, shadows_enabled:true}`（欧拉 `YXZ, -0.8, -0.6, 0.0`）＋ `PointLight{intensity:3000.0, range:60.0}` ＋ `Camera3d` 实体 | **需改造后可复用**（参数值） | 逐字 `DirectionalLight { illuminance: 12000.0, shadows_enabled: true, ..default() }`／`PointLight { intensity: 3000.0, range: 60.0, ..default() }` | 纯 `f32` 参数**不受 API 版本影响**，可留作**起手值**；★ 但本项目是「星域/行星」尺度，`range: 60.0` 的点光与**行星尺度**不匹配 ⇒ 只能当**微缩原型**参数。**必须改**：`Camera3d` 与玩家实体的耦合（见行 18） |
| 12 | **顶点色渲染路径** | `marching_cubes.rs::vertex_color` ＋ `chunk_gen.rs::spawn_chunk_mesh_child`（`base_color: Color::WHITE` 让顶点色直通） | 用 **CPU 逐顶点色**表达材质（低处绿→中灰→高白、陡坡偏灰） | **不可用**（本项目要**面级材质带**） | 逐字 `[0.20f32.mul_add(slope_factor, 0.10), 0.55f32.mul_add(slope_factor, 0.15), ...]`；注释逐字 `Use white base_color so that vertex colors ... pass through unmuted` | 本项目 `契约 §5.3` 明令「**核只出几何 + 面级带号**，不出材质资源」⇒ 材质由 `[DFIELD] §3.3` 的 `BAND_*`（`u8`）在 adapter 侧决定。★ **注意**：`颜色由 CPU 逐顶点算` 这一路线会导致**顶点去重失效**（同位置不同色 ⇒ 不能合并顶点），对本项目要求的 `顶点数`（去重出现点）判据**直接有害** |
| 13 | **渲染后端强制降级** | `src\main.rs::main` | `Backends::VULKAN \| Backends::GL`（注释归因 DX12 `INVALID_SUBRESOURCE_STATE`） | **仅可借鉴思路** | 逐字 `let wgpu_settings = WgpuSettings { backends: Some(Backends::VULKAN \| Backends::GL), ..default() };` | ★ 这是 **Bevy 0.15 时代的 Windows 规避手段**；`RenderPlugin { render_creation: ... }` 在 0.18 的类型已变。**不可判**它在本仓是否仍必要（**没跑过渲染**，见 §5）⇒ **不得**照搬，**不得**据此断言本仓有同类问题 |

### 2.3 LOD 与实例化 ⇒ **该板块在 starforge 中不存在**

| # | 板块名 | 承载 | 判定 | 证据 | 迁移 |
|---|---|---|---|---|---|
| 14 | **LOD（级数/切换距离/远场地块）** | —— | **不可判（对象不存在）** | 本会话 count-only 复核（口径 = **命中行数**，区分大小写）：`lod` = **1** —— 且该 1 条是 `marching_cubes.rs` 的**英文词内命中**（逐字 `not 0, not exploding`）；大小写敏感重跑 `LOD` = **0**、`buildLodTile` = **0**、`surfaceHeightSmooth` = **0**、`mapHeightAt` = **0**、`mapColorRGB` = **0**（★ 全部为**当时值**，`P-21`）。⇒「**无 LOD 实体**」成立；`streaming.rs` 只有**按距离整体卸载**，无分级简化 | ★ **无任何可复用物**。本项目 `S0` 的 `LOD-01`~`LOD-04`（`LOD-01` 取值**未裁**、`LOD-02 ≤ 1.5 格 @ AC-25`、`LOD-03 AC-24`、`LOD-04 三路公共输入 `d'``）**必须自建** |
| 15 | **实例化 / 材质批处理** | `chunk_gen.rs::spawn_chunk_mesh_child` | **不可用（反模式）** | 逐字 `MeshMaterial3d(materials.add(StandardMaterial { ... }))` 在**每个区块**执行一次 ⇒ 材质句柄数随区块数增长 | 本项目应走**共享 `Handle`** 路线；★ 但**本报告不发明本项目实现**（`src/**` 未读），只登记为「starforge 此处不可照搬」 |

### 2.4 噪声 / 种子链

| # | 板块名 | 承载文件 ＋ 关键标识符 | 它做什么 | 可复用性 | 证据（等级 = 阅读级） | 迁移要改什么 |
|---|---|---|---|---|---|---|
| 16 | **3D 噪声密度场生成器** | `crates\world\src\noise.rs`：`NoiseGenerator{terrain:Fbm<Perlin>,cave_seed,cave_frequency}`｜`new(seed,octaves,lacunarity,persistence)`｜`density(wx,wy,wz,DensityParams)`｜`DensityParams{frequency,amplitude,base_density,cave_threshold,y_scale}`｜`HEIGHT_ATTEN_BASE/RANGE_1/RANGE_2/FACTOR` | `Fbm<Perlin>`（`noise` crate）＋ 高度衰减项 ＋ 群系 `base_density` 偏移，输出有符号密度 | **不可用**（依赖 ＋ 语义 ＋ 确定性） | 逐字 `let height_atten = HEIGHT_ATTEN_BASE - (wy / HEIGHT_ATTEN_RANGE_1) * HEIGHT_ATTEN_BASE - (wy / HEIGHT_ATTEN_RANGE_2) * HEIGHT_ATTEN_FACTOR;`；★ 逐字 `terrain.frequency = 1.0 + seed_frac;`（`seed_frac = (seed % 100_000) as f64 / 100_000.0`）；★ 模块文档逐字解释为何**不能用 `Worley`**（`Rc<dyn Fn>` ⇒ `!Send`）⇒ **洞穴系统被整体搁置**（`cave_threshold` 全链路**无人消费**） | ★★ **四重冲突**：**① 依赖**：外部 `noise` crate 的 `Perlin`／`Fbm` 实现**不受本仓控制**，而 `[DFIELD] §5.7` 第 3 条要求「噪声原语必须以**整数 + 有理多项式**实现」并**逐字点名** `fade(t)=t³(t(6t−15)+10)`／`smoothstep`／三线性／`mix32`／`mulberry32` ⇒ **不得**替换为「数学等价但字位不同」的实现 ⇒ **第三方 crate = 天然不可控**；**② 精度**：本文件 `density` 用 `f64` 中间量（**这一条恰好方向正确**），但输入 `wx/wy/wz` 是 `f32`、`params.frequency` 是 `f32` ⇒ 生成路径**在入口就丢了 f64**（`§5.7` 第 1 条）；**③ 语义**：本项目 `[DFIELD] §2.1` 的 `density = max(floor_d, min(D_surf, D_cave, D_over))`，而 starforge 是 `terrain_val*amplitude + height_atten + base_density`（**无基岩地板、无覆盖层、无独立水场**）⇒ **合成公式整体不同**；**④ 种子风格**：`seed` 直接进 `Fbm::new(seed)`，**无 `mix32`／无盐值分层**（`§5.2`／`§5.3`）⇒ 无法满足「任意窗口独立生成」与「跨端逐位一致」 |

### 2.5 资产与着色器管线

| # | 板块名 | 承载文件 ＋ 关键标识符 | 它做什么 | 可复用性 | 证据（等级 = 阅读级） | 迁移要改什么 |
|---|---|---|---|---|---|---|
| 17 | **自写 GLB v2 二进制定制解析器** | `src\assets.rs`：`DecodedGlb{positions,normals,indices,uvs}`｜`GlbReader{data,pos}`＋`read_u32/read_u16/read_u8/skip/slice`｜`decode_glb_base64`／`decode_b64`／`decode_from_binary`／`extract_mesh_data`／`read_accessor_data` | 手解 `glTF` 魔数/JSON chunk/`BIN` chunk，按 `accessors`/`bufferViews` 取 `POSITION`/`NORMAL`/`TEXCOORD_0`/`INDICES` | **需改造后可复用**（★ 但**本项目多半不该用**） | 逐字 `if magic != 0x4654_6C67`（`"glTF"` LE）／`if json_chunk_type != 0x4E4F_534A`（`"JSON"`）／`if bin_chunk_type != 0x004E_4942`（`"BIN\0"`）；★ 整个模块 `#![allow(dead_code)]`，模块头逐字 `Entire module is dead code until Phase 2 creature/station model loading.`；★ `test_final.txt`／`clip2.txt` 逐字留下 `warning: struct 'DecodedGlb' is never constructed`／`function 'decode_glb_base64' is never used` ⇒ **它从未被调用** | ★ **本项目已定不同路线**：`docs\audit\02-bevy-port.md §0` 结论 6 记录「`bevy_gltf 0.18.1` 不支持 `KHR_draco_mesh_compression` 等压缩扩展」；本仓 `Cargo.toml` `bevy` `default-features = true`（含 `bevy_gltf`）⇒ **正经路线是 `bevy_gltf`**，本手写解析器**无迁移价值**（且**不支持**材质/节点树/动画/多 primitive）。★ **唯一可借鉴**：「**GLB 二进制布局常量**（magic/chunk type 的小端值）」可作为**校验用**参考 |
| 18 | **着色器管线（自定义 `wgsl` / `Material` 扩展 / 后处理）** | —— | **不可判（对象不存在）** | 全 26 个 `.rs` 内 `.wgsl`／`Shader`／`MaterialPlugin`／`AsBindGroup`／`ComputedVisibility` **均 0 命中**（口径 = **命中行数**；**当时值**）；`src\` 下只有 `assets.rs` ＋ `main.rs` **两个文件**（`Get-ChildItem -Recurse -File`，排除 `target\`） | ★ **无任何可复用物**。本项目若要自定义材质/着色器（`S0` 的 `TEX-*` 规格面），**必须自建** |

### 2.6 玩家 / 控制与碰撞（`crates/player`、`bevy_rapier3d`）——**本表复用价值最高的一块**

| # | 板块名 | 承载文件 ＋ 关键标识符 | 它做什么 | 可复用性 | 证据（等级 = 阅读级） | 迁移要改什么 |
|---|---|---|---|---|---|---|
| 19 | **玩家参数集中配置** | `crates\player\src\config.rs`：`PlayerConfig`（`fly_speed 15.0`／`mouse_sensitivity 0.003`／`walk_speed 6.0`／`sprint_speed 10.0`／`gravity -20.0`／`jump_force 8.0`／`jetpack_force 15.0`／`jetpack_max_speed 20.0`／`eye_height 1.6`／`collision_radius 0.4`／`step_height 1.0`／`surface_sample_step 0.25`／`gather_range 8.0`／`gather_cast_time 0.8`） | 单一 `Resource` 承载全部玩家常量 | **可直接复用**（★ 仅指**纯 `f32` 数据 ＋ 默认值**） | 全文件只 `use bevy::prelude::*`，只用 `#[derive(Resource, Debug, Clone)]` ＋ `impl Default`；**无任何引擎 API 调用**、无坐标变换、无时间/事件 | ★ **唯一改动 = `use` 路径**（`Resource` 派生在 0.18 仍在）。★ 但**数值语义要按本仓单位复核**（`契约 §0.2`：`1 格 = 1.0`）；★ `surface_sample_step`／`collision_radius`／`step_height` 的**命中行数** = **2 ／ 3 ／ 3**，**全部落在 `config.rs` 自身**（`surface_sample_step`：声明行 ＋ 字面量行；`collision_radius`：一行**文档注释** ＋ 声明行 ＋ 字面量行）⇒ **在 `controller.rs`／`collision.rs`／`gathering.rs` 内 0 命中**，即**无消费者**（**当时值**）⇒ 属**预留字段**，搬入时**要么补齐消费点、要么删**（防「定义了但不用」的技术债） |
| 20 | **Rapier 角色控制（KCC）** | `src\main.rs::setup_scene`（组件装配）＋ `crates\player\src\controller.rs::fps_move`（逐帧 `kcc.translation = Some(movement)`） | `RigidBody::KinematicVelocityBased` ＋ `Collider::capsule_y(0.85, 0.35)` ＋ `KinematicCharacterController{offset: CharacterLength::Absolute(0.01), slide: true}`；**XZ 由自身积分，Y 由密度场解析地表** | **需改造后可复用**（★ 组件装配形态） | 逐字 `Collider::capsule_y(0.85, 0.35)`（注释 `约 1.7m 高`）／`offset: CharacterLength::Absolute(0.01)`／`kcc.translation = Some(movement);`；`collision.rs` 里 `if *mode == ControllerMode::Fps { return; }`（**明确把 FPS 的 Y 交给 KCC**） | ★ **Rapier 0.28 → 0.32 级 API 变更**（`KinematicCharacterController` 字段/`CharacterLength`/`Efx` 等在 `bevy_rapier3d` 0.28→0.32 间有改动）⇒ **必须逐个字段复核**；★ **本报告不发明本仓物理方案**（`src/**` 未读）；★ **可留**：「胶囊 ＋ KCC ＋ 由密度场解析 Y」这一**纵深防御式装配**（把「地形跟随」与「碰撞滑动」分成两条路径）是**值得保留的设计判断** |
| 21 | **重力 / 地面检测（非 Rapier 路径）** | `crates\player\src\collision.rs`：`Grounded{surface_y:f32}`（默认 `f32::NAN`）｜`CollisionConfig{max_fall_speed,ground_check_offset,surface_search_range}`｜`apply_gravity`／`update_grounded_state` | 用 `find_surface_height` 解析脚下地表高度 → 贴地 clamp 或施加重力；`Changed<Transform>` 过滤静止帧 | **需改造后可复用** | 逐字 `if foot_y <= surface_y + 0.01 { transform.translation.y = surface_y + collision_config.ground_check_offset; }`；逐字 `Query<(&mut Grounded, &Transform), Changed<Transform>>`；★ **`Grounded.surface_y = f32::NAN` 当「未定」哨兵** | ★ 本项目 `[DFIELD] §3.8` 明文有「**哨兵 / 未初始化 / 降级（原样保留）**」一节 ⇒ **NaN 哨兵风格与之一致**，可留；★ 但**地表查询函数必须换成核的 `采样`／`梯度`**（`契约 §1.3`）而不是 `starforge_world::find_surface_height`；★ `apply_gravity` 与 `fps_move` **各写一遍**地表查询逻辑（重复）⇒ 搬入时应合并为单一查询 |
| 22 | **射线-AABB 命中（采集）** | `crates\player\src\gathering.rs`：`GatheringState{cast_time,target,active}`｜`gather_ray`｜`NODE_HALF_EXTENT = 0.5`｜`ray_aabb_intersect(origin,dir,aabb_min,aabb_max) -> Option<f32>` | slab 法 ray-AABB；取最近命中；**持续命中同一目标**才累加 `cast_time`；满则 despawn 节点；egui `Area` 画进度条 | **需改造后可复用**（★ `ray_aabb_intersect` 最干净） | 逐字 `let inv_dir = Vec3::new(if dir.x.abs() > f32::EPSILON { 1.0 / dir.x } else { f32::MAX }, ...)`／`if tmax < 0.0 \|\| tmin > tmax { return None; }`／`Some(if tmin < 0.0 { tmax } else { tmin })`；文档逐字 `Source: "An Efficient and Robust Ray–Box Intersection Algorithm" (Williams et al.)`；逐字 `if state.target != Some(entity) { state.target = Some(entity); state.cast_time = 0.0; }` | ★ **`ray_aabb_intersect` 是纯数学函数** ⇒ 与引擎版本**无关**，可**整段搬**（唯一改动：`Vec3` 来源）；★ `gather_ray` 本身要改三处：**①** `cam_query.get_single()` → `single()`（Bevy 0.16+ API）；**②** `commands.entity(entity).despawn_recursive()` → 0.18 的 despawn 形态；**③** `egui_ctxs.ctx_mut()` 返回类型在 `bevy_egui 0.31→0.39` 间有变（**必须实测编译**）。★ **架构冲突**：本项目的采集目标若来自**密度场派生的声明式节点**（`[DFIELD] §6.3 R6`），则 `ResourceNode` **实体集合**这一前提要被替换（拾取应打**核的场/网格**，而非打实体） |
| 23 | **双控制器切换（飞行/地面）** | `crates\player\src\controller.rs`：`ControllerMode{Fly,Fps}`｜`FlyCamera`／`FpsController`｜`toggle_controller_mode`（F3）／`fly_camera_move`／`fly_camera_look`／`fps_move`／`jump_jetpack`／`fps_look`／`forward_on_xz`／`right_on_xz` | 一套 yaw/pitch（`EulerRot::YXZ`，pitch 夹 `[-1.5,1.5]`）驱动两种运动模式；共享鼠标视角 | **需改造后可复用** | 逐字 `transform.rotation = Quat::from_euler(EulerRot::YXZ, fps.yaw, fps.pitch, 0.0);`／`fly_cam.pitch = fly_cam.pitch.clamp(-1.5, 1.5);`／`motion_evr.clear();`（模式不匹配时**必须清事件**，否则切换后视角跳变）；逐字 `movement.y = surface_y + collision_config.ground_check_offset - pos.y;`（**渲染相机 Transform 与 Rapier 物理体的 KCC 各改一次 Y**） | ★ **两处理念值得保留**：**①** `motion_evr.clear()` 的**事件排空纪律**；**②** pitch 夹紧与 `YXZ` 顺序（注释逐字说明「保证水平移动不受俯仰影响」）。★ **必须改**：0.18 的 `get_single_mut()` → `single_mut()`；`MouseMotion` 事件读法在 0.18 是 **`MessageReader`**（`EventReader` 已更名）⇒ 全文件事件读取点都要改；★ **Y 双写**问题（相机 `Transform` 与物理体各改一次）在 0.18 需重新裁定权威 |

### 2.7 UI / 调试面板（`bevy_egui`）

| # | 板块名 | 承载文件 ＋ 关键标识符 | 判定 | 证据（等级 = 阅读级） | 迁移要改什么 |
|---|---|---|---|---|---|
| 24 | **egui 即时模式 UI** | `crates\player\src\gathering.rs::gather_ray` 内 `egui::Area::new("gather_progress".into()).fixed_pos(...)` ＋ `egui::ProgressBar::new(progress).desired_height(12.0).text(...)`；插件注册在 `src\main.rs`（`EguiPlugin`） | **仅可借鉴思路**（唯一一处 UI，无面板/无调试工具） | 逐字 `egui::Area::new("gather_progress".into())`；逐字 `ui.visuals_mut().widgets.inactive.bg_fill = egui::Color32::from_rgba_premultiplied(40, 40, 40, 180);`；★ **`err.txt` 逐字记录该行曾编译失败**：`egui::ProgressBar::new(progress as f64)` → `expected f32, found f64` | ★ `bevy_egui 0.31 → 0.39`（`egui 0.29 → 0.33`）跨 4 个小版本 ⇒ **`EguiContexts`／`ctx_mut()` 的签名与返回类型必须复核**；★ **starforge 无任何调试面板**（无 FPS 表、无场可视化、无区块边界显示）⇒ 「调试面板」这一板块 **starforge 无贡献**；★ 本项目 `S0` 的 `UI-01`~`UI-05`（图标/图例规格化、`.png = 0`、字体不进规格化）与本模块**无关** |

### 2.8 序列化与存档（`bincode` / `serde_json`）

| # | 板块名 | 承载 | 判定 | 证据（等级 = 阅读级） | 迁移要改什么 |
|---|---|---|---|---|---|
| 25 | **存档/读档（世界 delta、玩家、槽位）** | —— | **不可判（对象不存在）** | ★ **硬账**：全 26 个 `.rs` 内 **`bincode` 0 命中**（口径 = **命中行数**；**当时值**）—— 尽管 `Cargo.toml` 的 `[workspace.dependencies]` 声明了 `bincode = "1"`；★ 全源 `serde` 的**唯一实际消费者**是 `src\assets.rs` 的 `serde_json::from_str::<serde_json::Value>`（**解 GLB 的 JSON chunk**，与存档无关）；★ `crates\core` 各 `Def` 结构体**只有 `derive(Serialize, Deserialize)`**，**无任何调用点**；★ 全源 0 命中 `SaveGame`／`load`／`save`（存档语义） | ★ **starforge 的存档面 = 空**。本项目 `S0` 的 `L3 编辑层（稀疏 delta / 可序列化 / 权威）`（`[TET] §2.3`）＋ 服务端 SQLite/`bincode 2.0.1` 权威（本仓 `Cargo.toml`）**必须自建**；★ **唯一可留**：`crates\core` 的「**零引擎依赖数据层**」分层**思想**（见行 26），它天然适合当存档的纯数据类型载体 |

### 2.9 性能设施（调度 / 并行 / 预算）

| # | 板块名 | 承载 | 判定 | 证据（等级 = 阅读级） | 迁移要改什么 |
|---|---|---|---|---|---|
| 26 | **每帧预算/节流** | `chunk_gen.rs::MAX_CHUNKS_PER_FRAME = 4`；`streaming.rs::MAX_SPAWN_PER_FRAME = 16`；`vegetation.rs::MAX_CHUNKS_PER_FRAME = 2` | **需改造后可复用**（预算常量＋短路写法） | 逐字 `if processed >= MAX_CHUNKS_PER_FRAME { break; }`（三处同形）；注释逐字解释 **4:1 比例**「spawning a ChunkPending entity is cheap, while MC mesh generation is expensive」 | ★ **可留**：「**廉价阶段配额 > 昂贵阶段配额**，用 pending 队列当缓冲」的**背压思路**；★ **必须改**：本项目的预算要挂在**服务端/核的窗口材料化**上，而不是 Bevy 的 `Update` 系统（`契约 §0.1`：核**不做 ECS 调度**） |
| 27 | **并行 / 异步计算** | —— | **不可判（对象不存在）** | 本会话 count-only 复核（口径 = **命中行数**）：`AsyncComputeTaskPool` = **2** —— 且两条**都在文档注释里**（`chunk_gen.rs` 逐字 `Phase 2+ will move MC extraction to AsyncComputeTaskPool`；`marching_cubes.rs` 逐字 `MC 构建在 AsyncComputeTaskPool 中异步执行`）⇒ **是计划，不是实现**；`par_iter` = **0**／`rayon` = **0**／`thread::` = **0**（当时值）。★ 反向证据：`noise.rs` 的文档反而在解释「**为什么不能用 `Worley`**（`Rc<dyn Fn>` ⇒ `!Send`）」 | ★ starforge **全程单线程同步**在 `Update` 里做 MC 提取 ⇒ **无可复用的并行设施**。★ 本项目 `[DFIELD] §5.7` 第 4 条**禁止**无序并行归约/atomic（确定性要求）⇒ 本项目的并行面**本来就要特殊设计**，starforge 的经验**不适用** |

### 2.10 附带板块：`crates/core`（纯数据层）

| # | 板块名 | 承载文件 ＋ 关键标识符 | 判定 | 证据（等级 = 阅读级） | 迁移要改什么 |
|---|---|---|---|---|---|
| 28 | **纯数据定义层（分层范式）** | `crates\core\src\`：`lib.rs`（模块图）｜`blocks.rs`：`BlockId`（13 变体：`Stone/Dirt/Sand/IronOre/CopperOre/GoldOre/RareOre/CoalOre/Ice/Snow/Wood/PlantFiber/Crystal`）＋`BlockDef{id,name,gather_time,drop_item,drop_count,hardness}`＋`BLOCK_DEFS: LazyLock<Vec<BlockDef>>`＋`block_defs()`｜`biomes.rs`：`BiomeId`（含 `Plains/Desert/Tundra/Crystal/Toxic/Forest/Jungle/Taiga/Mountain/Volcanic/Ocean/River/FrozenOcean/Beach/Savannah/Swamp/Void`）＋`BiomeDef`＋`biome_defs()`｜`items.rs`：`ItemId`／`Rarity`／`ItemDef`／`item_defs()`｜`creatures.rs`／`planets.rs`：`PlanetDef`（`radius/gravity/has_atmosphere/has_water/dominant_biome/resource_richness/has_station/orbit_radius/orbit_period/rotation_period`）＋`default_planets()`｜`recipes.rs`：`Recipe`＋`all_recipes()`／`match_recipe()` | **需改造后可复用**（★ **只留「范式」，不留「内容」**） | ★ `crates\core\Cargo.toml` **只依赖 `serde`**（`[dependencies] serde.workspace = true`），逐字满足「零引擎依赖」；`lib.rs` 逐字 `[lints.rust] unsafe_code = "deny"` ＋ `#![deny(missing_docs)]`；`BLOCK_DEFS` 用 `LazyLock<Vec<BlockDef>>` 做**全局静态缓存** | ★★ **本项目 `S0` 数据面已冻结 33 行字段**（`S0-数据面冻结契约.md` §3：`UNIT/COL/SIZ/ANC/LOD/UI/TEX/MUS` 8 组）⇒ **starforge 的具体枚举/字段/数值与 `S0` 对不上**（例如 `S0-MUS-01` 的乐器闭集 `{sine,square,triangle,sawtooth,noise}`、`S0-UI-01/02` 的 `42/59` 计数——starforge **一个都没有**）⇒ **不得**搬具体表。★ **可留的只有范式三条**：**①** 「**纯数据 crate 不依赖引擎**」（与本项目 `契约 §5.1`「核不得依赖 `bevy_*`」**同构**）；**②** 「**enum ＋ 定义表函数 ＋ `LazyLock` 静态缓存**」的**双重访问级别**；**③** `#![deny(missing_docs)]` ＋ `unsafe_code = "deny"` 的**强制文档纪律**（★ **精确口径**：`#![deny(missing_docs)]` **只在 `crates\core\src\lib.rs`**；`crates\world\src\lib.rs` 与 `crates\player\src\lib.rs` 是 `#![warn(missing_docs)]` —— **`deny` 与 `warn` 强度不同，不得混称**） |

---

## §3 与本项目的差异清单（★ 用户前提的落地）

> 逐条写「**starforge 怎么做** vs **本项目路线/规格怎么做** ⇒ **差异性质**」⇒ **结论**。
> **差异性质** ∈ {**表示层**（世界是什么）｜**语义层**（数值/公式/单位是什么）｜**渲染层**（怎么画）｜**工程层**（怎么组织/怎么保证一致性）}。
> ★ 本项目侧的证据**一律指 `docs/design/**`**（规格正文），**不指探针 README**（`P-18`）。

| # | 维度 | starforge 怎么做（证据） | 本项目路线/规格怎么做（证据） | 差异性质 | **结论** |
|---|---|---|---|---|---|
| **D-1** | **世界载体** | **立方体素 cube ＋ Marching Cubes**：`VoxelField`（`(16+1)³` 稠密 `f32`）＋ `mc_tables::EDGE_TABLE/HALF_TRI_TABLE`（Lorensen–Cline）＋ `extract_mesh` | **立方格 ＋ Kuhn/Freudenthal 6 四面体**（隐式，不存储）＋ **`dual提取`（整格 DC/QEF）**：`契约 §0.3` 不变量 2「**载体不换**」；`[TET] §2.2`「每格 → **6 个共形四面体**，**不存储**，由格坐标现推」 | **表示层** | **需重写**（★ **这是最大的一条**）。四面体单胞拓扑唯一（16 配置），与 MC 的 256 case/15 歧义**不是同一算法族**；且「隐式复形」要求「**第 (i,j,k) 格的 6 个四面体是谁**」是**格坐标的纯函数**（`[TET] §2.0`），starforge **无此概念** |
| **D-2** | **实体性判定** | `val < surface_level` 决定 cube 角点符号（`polygonize_cube`），`surface_level` 从 `VoxelFieldConfig` 传入（默认 `0.0`） | `实体(格) := d'(格质心) > 0`（`契约 §0.3` 不变量 1）；`实体 ⟺ density ≥ 0`（`[DFIELD] §2.1`）；★★ 且**渲染面与布尔边界必须读同一个合成场 `d'`** | **语义层** | **需重写**。★ 差异不只在阈值：本项目要求的是「**唯一场**」这一**可证不变式**（`AC-51/AC-52/AC-55`），而 starforge 的渲染面**只有** MC 网格，**没有**独立的布尔边界可对照 ⇒ **连"两者一致"这件事都无法在 starforge 里表达** |
| **D-3** | **密度/高度公式** | `density = Fbm3(Perlin)·amplitude + height_atten(wy) + base_density`（`noise.rs::density`） | `D_surf = H(x,z) − y`；`D_cave = S_CAVE·caveBias`（有符号）；`floor_d = (Y_BEDROCK+0.5) − y`；`density = max(floor_d, min(D_surf, D_cave, D_over))`（`[DFIELD] §2.1`） | **语义层** | **需重写**。三项**结构性缺失**：**①** starforge **无基岩地板项**（`floor_d`）；**②** **无覆盖层 `D_over`**（`§4` 覆盖层抽象接口）；**③** **洞穴项根本未实现**（`cave_threshold` 全链路无人消费，`noise.rs` 逐字 `TODO(M2.7)`）⇒ starforge 里**没有任何洞穴** |
| **D-4** | **洞穴与"能否挖穿"** | 无（见 D-3）；`cave_threshold` 字段在 `VoxelFieldConfig`／`DensityParams` 里传，但 `density` 从不读 | 洞穴必须在**任意深度**可掏空（`§2.1` 主线裁决：加法式是**致命符号错误**，因为 `caveBias ≥ 0` ⇒ 洞穴处密度**更大**）；基岩不可挖穿由一个**场内部**的 `max(floor_d, ...)` 保证 | **语义层** | **需重写**。★ 这条正是本项目**明确作废过**的路线（`§2.1` 逐字记录「原加法式有两个错误」）⇒ starforge 若照搬会比较的**恰好是被否定的那一支** |
| **D-5** | **等值面提取器（交付基线）** | `extract_mesh`：MC，顶点 = **cube 棱的线性插值**，法线 = **每 cube 一个中心差分梯度**，色 = 高度/坡度三段硬编码 | `dual提取`（整格 DC/QEF）为**交付基线**；`primal回落提取` 为**回落位**（仅用于不连续处，且**必须**成文二二歧义规则 ＋ 报两次独立运行的三角数，`契约 §1.5`＋`[DFIELD] AC-59`） | **表示层 ＋ 算法层** | **需重写**。★ 本项目的 `提取报告` 字段（`三角数`／`顶点数`／`开放边`／`非流形棱`／`法向偏差p95`／`顶点场残差p95`／`轴向六向命中率`／`对角八向命中率`／`提取方式`）starforge **一个都没有** ⇒ **无法作为对照侧参照物**（`契约 §2.2` 的 A/B/C 组对照里没有 starforge 的位置） |
| **D-6** | **确定性（种子链）** | `seed` 直接进 `Fbm::<Perlin>::new(seed)`，`terrain.frequency = 1.0 + (seed % 100_000)/100_000`；**无 `mix32`／无盐值分层／无 `GENERATOR_VERSION`** | `mix32(seed ^ salt)` **可寻址派生**（`§5.2` 逐字给出 splitmix32 finalizer 实现）；**5 个旧盐值禁止改动**（`§5.3` 登记表：`0xCAFE01/02/03`、`0xABCD`、`0x51CA`、`0x0DE5`、`0x57A7C7`）；`GENERATOR_VERSION` 语义（`§5.4`） | **工程层（跨端一致性）** | **不可用／需重写**。★ 逐字理由：`§5.2` 要求「**不用 `mulberry32` 做派生**，它是**流**（顺序消费）」；starforge 的 `Fbm::new(seed)` 是**第三方 crate 内部流**，**既不可寻址也无盐值分层** ⇒ 无法满足「任意窗口独立生成」与「联机交换 `(worldSeed, GENERATOR_VERSION, planetSeed, planetId)` 后 CRC32 比对」（`§6.5`） |
| **D-7** | **跨平台浮点契约** | 生成路径**广泛使用 `f32`** ＋ `sin/cos`（`world_temp_humidity`）＋ **`mul_add`（FMA）**（`polygonize_cube`／`noise.rs::density` 的注释逐字 `c - a*b form, mul_add inapplicable` 反证同文件他处已用 `mul_add`） | `§5.7` 第 1 条：**必须 f64 中间量，禁止 `f32` 累加**；第 2 条：**禁止 `sin/cos/tan/exp/log/pow`**；第 3 条：**噪声原语必须整数 ＋ 有理多项式**；第 4 条：**禁止 FMA 重结合** | **工程层（逐位确定性）** | **不可用**（★ 不是「改写一下」的量级：`world_temp_humidity` 用三角函数**造基础场**，等于把禁止的原语放在了生成路径的**入口**；而 `mul_add` 是**显式要求 FMA 指令**，方向与「禁止 FMA 重结合」**相反**） |
| **D-8** | **区块/窗口语义** | `ChunkCoord`（16³ 固定块）＋ 三种标记（`ChunkPending/ChunkRendered/ChunkMeshRoot`）＋ `streaming`（相机跟随、`y ∈ [-1,1]`、欧氏卸载半径） | **材料化窗口**（`[TET] §4.5`）：窗口随玩家/视线**按需扩展**；实体性/材质带是**世界坐标纯函数**（不得读窗口/区块状态，`[DFIELD] §3.1`）；`不变量 C`：**破坏清空集 ∩ 窗口边界单元集 = ∅**（`§6.1` 新增第 ④ 条） | **表示层 ＋ 工程层** | **需重写**。★ 关键不可调和点：starforge 的区块**是**生成与存储的单位（`VoxelField` 按 `ChunkCoord` 填），而本项目的**窗口只是缓存范围**、语义必须**与窗口无关**（否则跨窗口不一致）⇒ 「块内封闭压印会立刻撕裂跨界特性」（`§6.1` 第 ③ 条逐字） |
| **D-9** | **地表高度采样接口** | `find_surface_height`（0.5 步长**数值扫描**，夹在 `[-20, 256]`） | `[DFIELD] §3.4 列采样器`；`§3.5 mapHeightAt`（远场 LOD 高度采样器）；`LOD-03` = `surfaceHeightSmooth(x,z)` vs `columnTopVoxel(x,z)+0.5`，`1e6` 采样、`99.9%` 分位差 `≤ 1 格`（`AC-24`） | **语义层** | **仅可借鉴思路**（`Option<f32>` ＋ 线性插值的**接口形态**）；**须重写**（本项目 `D_surf = H(x,z) − y` 在白噪声外**单调**，可解析求根；且夹取范围与 `WORLD_H ≥ 128` 口径不同） |
| **D-10** | **LOD 与远场** | **完全没有**（0 命中）；只有整体卸载 | `LOD-01`（级数/距离，**取值未裁**）／`LOD-02`（**交界高度差 ≤ 1.5 格 ＋ 无空帧**，`AC-25`）／`LOD-03`（`AC-24`）／`LOD-04`（`d'` 为**渲染/布尔/远场三路公共输入**；反例判据「**远场无洞、近场有洞**」不得出现） | **渲染层 ＋ 工程层** | **不可用（无对象）**。本项目 LOD 面**必须自建**，starforge **零贡献** |
| **D-11** | **材质/颜色** | **CPU 逐顶点色**（`vertex_color` 高度三段 ＋ 坡度），材质恒为 `WHITE` | **面级材质带 `u8`**（`BAND_EMPTY/TOPSOIL/SUBSOIL/SAND/DEEP/ROCK/BEDROCK` 7 类，`[DFIELD] §3.3`）；`契约 §5.3`「核只出几何 ＋ 面级带号，**不出材质资源**」；★ 且**近场网格与远场贴图必须用同一个 `band` 函数**（`AC-46`） | **渲染层** | **需重写**。★ 逐顶点色与「**去重顶点计数**」判据（`契约 §1.5 顶点数 = 去重后的顶点`）**直接冲突**：同位置顶点若因高度/坡度取不同色 ⇒ **无法合并**；材质带是**面级**属性 ⇒ 顶点可安全去重 |
| **D-12** | **碰撞与物理** | `bevy_rapier3d 0.28`：`RigidBody::KinematicVelocityBased` ＋ `Collider::capsule_y` ＋ `KinematicCharacterController`；**每个区块** `Collider::trimesh` | 本项目 `Cargo.toml` **无 `bevy_rapier3d`**；★ 本报告**未读** `src/**` ⇒ **本项目的物理路线本报告不作断言** | **工程层** | **无法定论（本报告口径外）**。可说的只有：**①** Rapier 0.28 API 与 0.18 时代生态**不匹配**；**②** 「每区块一个 trimesh 碰撞体」在**可破坏**世界（`场减法破坏` 会让网格变化）下**必须丢弃**（碰撞体每次破坏都要重建） |
| **D-13** | **存档与权威** | **无存档代码**（`bincode` 0 命中）；`crates/core` 的 `Def` 有 `derive(Serialize)` 但**无调用点** | 服务端权威 ＋ `L3 编辑层（稀疏 delta / 可序列化 / 权威）`（`[TET] §2.3`）；`契约 §5.4`：**核在服务端运行并持有权威网格**，客户端网格是派生数据，可用 `规范化摘要` 逐字节校验 | **工程层** | **不可用（无对象）**。本项目存档面**必须自建**；★ **但**「核输出纯数据、可跨端用摘要校验」这一**方向**与 starforge 的 `crates/core` 分层**思想同构** ⇒ 见 §4① |
| **D-14** | **依赖与引擎版本** | `bevy =0.15.2`（**精确钉版**）／`bevy_egui 0.31`／`bevy_rapier3d 0.28`／`edition 2021`／`noise 0.9` | `bevy 0.18`（`Cargo.toml`）／`bevy_egui 0.39`／`egui 0.33`／`edition 2024`；★ **无 `noise` crate**（0 命中） | **工程层** | **需改造后可复用**（★ **只有不依赖引擎 API 的纯函数级代码**）。★ 已登记的 Bevy 0.18 坑（`契约 §5.3`）：**`Aabb` 必须手动更新**、**取网格用 `try_*`**、**父子关系用 `ChildOf(entity)`** —— starforge 用的全是**旧形态**（`add_child`／`set_parent`／`get_single_mut`／`EventReader`） |
| **D-15** | **伪影：同一材质的 N 份重复** | 每区块 `materials.add(StandardMaterial{...})`（内容恒定） | ——（本项目规格未规定；属**实现质量**） | **工程层** | **不要复用**（照搬会随区块数线性膨胀材质资源） |
| **D-16** | **伪影：不可寻址随机构造** | `vegetation.rs` 每帧 `rand::thread_rng()` ＋ `gen_range`；`world_temp_humidity` 用 `sin/cos` | `§5.2`「**可寻址派生，不是流**」；`§6.3 R6`：结构物必须是**世界坐标纯函数（声明式节点）** | **工程层** | **不要复用**（这是本项目**明文禁止**的模式） |

### §3 小结（回应「可能无法完全使用」）

> **用户前提成立，而且可以量化**：在 §2 的 28 个板块中，**「不可用」＝ 12 项**（体素场表示、MC 提取、MC 表、生物群系混合、LOD(不存在)、实例化、顶点色渲染、噪声生成器、GLB 手写解析、着色器管线(不存在)、存档(不存在)、并行(不存在)），**「需改造后可复用」＝ 11 项**，**「可直接复用」＝ 1 项**（`crates\player\src\config.rs` 的**纯数据**），**「仅可借鉴思路」＝ 2 项**（渲染后端降级、egui 进度条片段），**「不可判」＝ 2 项**（构建状态、本仓物理路线）。
> ★ **分界线极其清晰**：**凡"世界是什么"的模块（载体/提取/密度/种子）全部不可用**；**凡"与引擎无关的纯数学/纯数据"模块（ray-AABB、参数表、数据分层范式、节流常量）可用或可改造**。这与「starforge 的无缝宇宙实现方式与本项目路线有巨大区别」完全一致。

---

## §4 建议

### ① 本项目**应当复用**的最小清单（按**性价比**排序；每条注明「**接缝在哪**」）

| 排序 | 复用物（路径 ＋ 标识符） | 档位 | **接缝（接入点）** | 为什么排这个位置 |
|---|---|---|---|---|
| **R-1** | `crates\player\src\gathering.rs::ray_aabb_intersect`（slab 法 ray-AABB，含「起点在盒内返回 `tmax`」分支） | **可直接复用** | 落点 = 本项目的**拾取/交互**层（不在核内；`契约 §0.1` 明列「输入」属 adapter/外层） | **纯数学、零引擎语义、零浮点契约风险**（只是一次判定，不进生成路径 ⇒ 不违反 `§5.7`），且**算法已被本文件文档署名**（Williams et al.）⇒ 性价比最高 |
| **R-2** | `crates\world\src\vegetation.rs::VegetationPlanted` 的「**一次性幂等标记**」写法 | **仅可借鉴思路**（约 5 行） | 落点 = 本项目**任何"只许做一次"的后处理**（如某区块的边界提取完成标记） | 成本 ≈ 0，防重复处理；★ **但必须换掉它的随机源**（`thread_rng()` 禁用） |
| **R-3** | `crates\player\src\config.rs::PlayerConfig` 的**字段形态与默认值**（**不是**文件本身） | **可直接复用（数据面）** | 落点 = 本项目 adapter 侧的玩家参数 `Resource` | 纯 `f32` ＋ `impl Default`，跨引擎版本安全；★ 搬入时**删掉无消费者的预留字段**（`surface_sample_step` 等）或**补齐消费点** |
| **R-4** | `crates\world\src\chunk_gen.rs::MAX_CHUNKS_PER_FRAME` / `streaming.rs::MAX_SPAWN_PER_FRAME` 的「**廉价配额 > 昂贵配额 ＋ pending 队列当缓冲**」 | **仅可借鉴思路** | 落点 = 本项目**材料化窗口的预算控制**（★ **不得**做成 Bevy `Update` 系统，见 `契约 §0.1`） | 背压思路正确；★ **反面**：starforge 把它做成了 ECS 系统 ⇒ 与本项目「核不做 ECS 调度」冲突，只能取思路 |
| **R-5** | `crates\core\` 的**三条范式**：**①** 纯数据 crate 不依赖引擎；**②** `enum ＋ 定义表函数 ＋ LazyLock` 双重访问级别；**③** `#![deny(missing_docs)]` ＋ `unsafe_code = "deny"` | **仅可借鉴思路** | 落点 = 本项目 `src\world\**` 的**分层纪律**（与 `契约 §5.1`「核不得依赖 `bevy_*`」同构） | ★ **只留范式，不留内容**：`BlockId`/`BiomeId`/`PlanetDef` 的具体表**与 `S0` 的 33 行字段对不上**（`S0-MUS/UI/TEX` 三组 starforge 完全没有） |
| **R-6** | `crates\player\src\collision.rs::Grounded{surface_y:f32}` 的 **`f32::NAN` 哨兵** ＋ `Query<..., Changed<Transform>>` 过滤 | **需改造后可复用** | 落点 = 本项目**地表查询缓存**（查询函数换成核的 `采样`／`梯度`） | 与 `[DFIELD] §3.8`「**哨兵 / 未初始化 / 降级（原样保留）**」**风格一致**；`Changed<>` 过滤避免每帧查询 |
| **R-7** | `src\main.rs::setup_scene` 的光照**参数值**（`illuminance 12000.0`／`intensity 3000.0`） | **仅可借鉴思路** | 落点 = 本项目微缩原型的**起手光照** | 纯 `f32`，但**行星尺度下 `range: 60.0` 与 `illuminance` 需重定** ⇒ 只能当起点 |

★ **★ 唯一「整文件可直接搬」的只有 R-1 的那个纯函数**。其余全部是「数据/常量/思路」级复用 —— 这正是「两个工程的世界观不同」的正常结果。

### ② **只借鉴思路**的清单（**不得搬代码**）

1. **「廉价阶段高配额、昂贵阶段低配额，pending 队列当缓冲」的背压结构**（`MAX_SPAWN_PER_FRAME = 16` vs `MAX_CHUNKS_PER_FRAME = 4`，注释逐字解释 4:1 比例）。
2. **「空结果也标记完成」防重复处理**（`chunk_gen.rs`：`if mc_mesh.indices.is_empty() { ...remove::<ChunkPending>().insert(ChunkRendered); continue; }`）。
3. **每 cube 一个中心差分梯度 → 3 顶点共享**（法线平滑技巧，`polygonize_cube`）。
4. **`motion_evr.clear()` 的事件排空纪律**（模式不匹配时**必须清事件**，否则切换后视角跳变，`controller.rs`）。
5. **`pitch.clamp(-1.5, 1.5)` ＋ `EulerRot::YXZ`** 的 gimbal-lock 规避与「水平移动不受俯仰影响」的口径（注释逐字）。
6. **「XZ 自行积分 ＋ Y 交给 KCC」的纵深防御式拆分**（`fps_move` 与 `collision.rs` 的分工）。
7. **渲染后端强制 `VULKAN | GL`** 这一 Windows 规避**思路**（★ **但不得照搬**：其成因是 Bevy 0.15/DX12 时代，本仓 0.18 是否仍有该问题 = **不可判**，见 §5）。
8. **`despawn_recursive` 式「父实体带子网格一起卸载」的层级组织**（★ 0.18 API 形态已变）。

### ③ **明确不要复用**的清单及理由（★ 尤其与「方块→节点/顶点」表示冲突者）

| # | 不要复用的对象 | 理由（逐条对 `docs/design/**`） |
|---|---|---|
| **N-1** | `crates\world\src\voxel_field.rs`（`VoxelField` 作为世界表示） | ★ **表示层正面冲突**：本项目载体 = **立方格 ＋ Kuhn 6 四面体（隐式）**（`契约 §0.3` 不变量 2），存储 = **每格 `实体性` bit ＋ `损伤` 1 B**（`[TET] §2.2`）；稠密 `f32` 场**既不是表示也不是权威** |
| **N-2** | `crates\world\src\marching_cubes.rs`（`extract_mesh`／`polygonize_cube`） | ★ 交付基线是 **`dual提取`（整格 DC/QEF）**（`契约 §1.5`）；且 MC 的**每 cube 独立顶点**会与「`顶点数` = **去重后**顶点」（`契约 §1.5`）**天然对立** |
| **N-3** | `crates\world\src\mc_tables.rs` ＋ `tri_table_data.rs` | 立方体 MC 拓扑表（256 case）**在四面体载体下无用途**；本项目 `primal回落提取` 需要的是**2-2 面歧义配对表**（`契约 §1.5 二二歧义规则`），starforge **没有**该表 |
| **N-4** | `crates\world\src\noise.rs`（`NoiseGenerator` ＋ `DensityParams`） | ★ **三重冲突**：**①** 依赖 `noise` crate 的 Perlin（`§5.7` 第 3 条要求**整数+有理多项式**、**不得**用「数学等价但字位不同」的实现）；**②** 合成公式与 `[DFIELD] §2.1` **不同**（无 `floor_d`／无 `D_over`／无洞穴）；**③** 种子无 `mix32`／无盐值分层（`§5.2`／`§5.3`） |
| **N-5** | `crates\world\src\biome.rs::world_temp_humidity`（**sin/cos ＋ f32**） | ★★ **与 `§5.7` 第 1/2 条逐字对撞**（禁止 `sin/cos`、必须 f64 中间量）；且「逐点最邻近 ＋ 浮点加权」的归约顺序**不确定**（`§5.7` 第 4 条）。★ 连**思路**都要换源（本项目用 `mix32` ＋ 有理多项式噪声） |
| **N-6** | `marching_cubes.rs::vertex_color`（CPU 逐顶点色） | ★ 本项目材质是**面级材质带 `u8`**（`[DFIELD] §3.3`；`契约 §5.3`「核只出几何 ＋ 面级带号」）；★ 且**逐顶点色会让顶点无法去重**，直接损害 `顶点数` 判据 |
| **N-7** | `chunk_gen.rs` 里**每区块** `materials.add(StandardMaterial{...})` | ★ 材质句柄数随区块数线性增长（内容恒定）；应共享 `Handle` |
| **N-8** | `chunk_gen.rs` 里每区块 `Collider::trimesh` | ★ 本项目是**可破坏**世界（`场减法破坏`，`契约 §1.6`）；网格一变碰撞体就失效 ⇒ 「一次生成、永不更新」的 trimesh 前提**不成立** |
| **N-9** | `vegetation.rs::plant_resource_nodes`（**每帧 `rand::thread_rng()` ＋ 区块内随机点**） | ★★ 违反 `§5.2`「**可寻址派生，不是流**」＋ `§6.3 R6`「结构物必须改为**世界坐标纯函数（声明式节点）**」 |
| **N-10** | `streaming.rs` 的 `ChunkCoord` 三标记 ＋ `despawn_recursive` 流式语义 | ★ 本项目窗口**只是材料化范围**，语义**必须与窗口无关**（`[DFIELD] §3.1`）；★ 且 `chunkgen`/`streaming` 的「区块 = 存储单位」与 `L3 编辑层（稀疏 delta）`（`[TET] §2.3`）**不是同一套** |
| **N-11** | `src\assets.rs`（手写 GLB 解析器） | ★ 它是 **`#![allow(dead_code)]` 且从未被调用**（留档警告可证）；本仓 `bevy` `default-features = true` ⇒ **应走 `bevy_gltf`**；手写版**不支持材质/节点树/动画/多 primitive** |
| **N-12** | `crates\core\src\*Def` 的**具体枚举与字段** | ★ 与 `S0-数据面冻结契约.md` 的 **33 行 8 组字段对不上**（`S0-MUS` 乐器闭集、`S0-UI-01/02` 的 `42/59` 计数、`S0-TEX-*` 的贴图规格、`S0-COL/SIZ/ANC/LOD` 的规格字段 —— starforge **均无**）⇒ 搬表会产生**第二套权威**（违反 `P-15` 一名一义） |
| **N-13** | `err.txt`／`test_*.txt`／`clippy_*.txt` 的**结论** | ★ 它们是**历史留档**（`mtime` 最晚 `2026-07-26T16:24:31Z`），且 `err.txt` 的失败点**现役源已不含**；★ `test_*` 的 `25/26 passed` **不是本会话复跑**（`P-18`：**不得**升级为「现在也绿」） |
| **N-14** | `target\debug\starforge.exe`（49 640 448 B，`2026-07-27T01:35:58Z`）的**可运行性** | ★ **禁止执行**（任务明令）；且**未比对**其对应源码版本 ⇒ 其行为**不能作为任何板块是否可用的证据** |

### ④ 若继续研究，下一步该读哪些文件／做什么实验（**只列可执行的**）

> ★ 全部标注：**能做的 / 不能做的**。★ 本项目的**成员沙箱禁 `rustc`** ⇒ 任何 `cargo` 类实验**必须由主线（有构建权限者）执行**。

**A. 只读，立即可做（零风险）**

1. **读 `crates\core\src\biomes.rs` 全文** —— 目前只读结构体名，未核 `BiomeDef` 的字段全表与 `17` 种定义的数值域。**目的**：判断「温湿度二维分类」是否可作为 `[DFIELD] §3.3 band` 的**参考**（**只作参考，不作判据**）。
2. **读 `starforge\Cargo.lock` 中 `bevy`/`egui`/`rapier` 的精确版本行**（**只看这几行**，不整读 127 KB）。**目的**：核实 §2 表头「0.15.2 ／ egui 0.29.1 ／ rapier 0.28」这一**跨版本结论的锚**（`err.txt` 的 note 行逐字给出 `egui-0.29.1`，可作交叉验证）。
3. **按 `rg -c` 复算本报告 §2 的所有「0 命中」项**（`LOD`／`lod`／`wgsl`／`Shader`／`MaterialPlugin`／`bincode`／`AsyncComputeTaskPool`／`par_iter`／`rayon`／`save`／`load`）。**目的**：把这些**否定式断言**从「当时值」升为「本会话当场值」（`P-21`：否定式断言必须当场重跑）。
4. **逐文件取 `SHA256`**（26 个 `.rs` ＋ 4 个 `Cargo.toml`）。**目的**：把本报告的证据从「路径＋标识符」升为「路径＋标识符＋`SHA256`」（`P-20`：**只有 `SHA256` 是锚**）。**本报告只给了 7 个锚**。
5. **读 `starforge\extract_models.ps1`**（1 687 B，**本次未读**）。**目的**：确认 starforge 是否真做过「从网页工程抽 GLB 模型」这一步 —— 若有，则 `src\assets.rs` 的存在理由与我判断的「死代码」不同。

**B. 需要构建权限（主线执行；★ 成员沙箱禁 `rustc`）**

6. **`cargo check -p starforge-core`（★ 只读式验证，不跑 `target\`）**。**目的**：判定 §5 的 `Un-2`（`&'static str` ＋ `#[derive(Deserialize)]` 是否能编译）。★ **本报告不下结论的正是这一条**；★ **必须**在一个**副本/临时目录**里做，**不得**写 `starforge\target\`（任务明令禁触碰 `target/`）—— 若无法在不触碰 `target/` 的前提下构建，则**放弃该实验并如实登记为不可判**。
7. **`cargo check -p starforge-player` ＋ `cargo check -p starforge`**。**目的**：把 §1.3 的「构建状态 = 不可判」**升级为可判**（当前只有 `err.txt` 历史留档 ＋ 一个 `.rlib` 的存在）。★ 同样受限：**不得**触碰 `target/`。

**C. 本仓侧的接缝实验（与本报告的复用结论直接相关）**

8. **读本仓 `src\world\mod.rs` 的公共面**，核对 `契约 §1.1` 的 **9 个预固定名**是否在位。**目的**：确认 R-1（`ray_aabb_intersect`）等**非核**复用物的**合法落点**（`契约 §5.1` 机器可检：`src\world\{mod,field,carrier,extract,dig}.rs` 内 `use bevy` = 0）。
9. **读本仓 `src\world_bevy.rs`**。**目的**：确认唯一允许的 Bevy 接缝的**现役形态**（`契约 §5.3` 三条：`Aabb` 手动更新／`try_*` 取网格／`ChildOf`）；R-1 与 R-3 都应落在此侧或更外，**不得**落进核。
10. **对本项目规格做一次「starforge 反例对照」**：把 §3 的 D-1~D-8 逐条转成**可失败的检查项**（例如「生成路径内 `sin|cos|tan|exp|log|pow` 命中数 = 0」、「生成路径内 `mul_add` 命中数 = 0」、「`bincode` 之外是否出现第二套存档权威」）。**目的**：把「不要复用 starforge 的某模式」从**散文警告**变成**机器可判门禁**。★ **须预注册判定面规模**（`P-23`），且**须有可失败对照**（`P-24`）。

**D. 明确**不**该做的（防返工）**

- **不要**尝试「把 starforge 的 `crates/world` 改造成本项目世界核」—— §3 的 D-1~D-8 显示这不是改造，是**换算法族**（MC/cubic ↔ Kuhn-tet/dual ＋ 完全不同的 `density` 合成）。
- **不要**拿 starforge 的 `test_*.txt` 里的 `25/26 passed` 当**本项目**任何东西的证据（不同 crate、不同世界表示、且**非本会话复跑**）。

---

## §5 不可判出口

> **逐字纪律**：**下表每一条都不算通过。**
> 本报告**没有**验证到下列各项；它们的判定需要**运行级证据**或**本报告口径外的信息**。★ **一律逐字写「不算通过」。**

| # | 不可判项 | 缺什么证据（要什么才算判） | 逐字声明 |
|---|---|---|---|
| **Un-1** | **starforge 现在能否编译** | 一次**现役源**上的 `cargo check`（或 `build`）读数 ＋ 退出码。本报告只有：`err.txt`（**历史留档，失败**）＋ 一个 `starforge-player.rlib` 的**存在**（`mtime` 晚 2 min）＋ 现役源已**不含**该失败行。★ **三条方向不一致 ⇒ 不可判** | **不算通过** |
| **Un-2** | **`crates\core` 的 `#[derive(Deserialize)]` ＋ `&'static str` 字段是否能编译** | 一次 `cargo check -p starforge-core`。★ 静态阅读只能指出**风险模式**（`blocks.rs` / `biomes.rs` / `items.rs` / `creatures.rs` / `planets.rs` 的 `name: &'static str` 等字段上带 `Deserialize` 派生）；**本报告不下「必然编译失败」的结论**，也**不得**被转述为「已知会失败」 | **不算通过** |
| **Un-3** | **`target\debug\starforge.exe`（49 640 448 B，`2026-07-27T01:35:58Z`）能否运行、跑起来是什么样** | **禁止执行**（任务明令）⇒ 本会话**结构上无法**获得该证据。★ 也**未比对**它对应的源码版本 | **不算通过** |
| **Un-4** | **任何渲染结果**（地形长什么样、顶点色对不对、光照/阴影是否正确、LOD 有无接缝） | **未跑 exe、未截图、未看**。★ starforge 的留档里**也没有**截图/图像产物可读 | **不算通过** |
| **Un-5** | **`test_out.txt` 的 `25 passed; 0 failed` ＋ `test_lib_output.txt` 的 `26 passed; 0 failed` 是否反映现役源** | 本会话**未复跑**（且**不得**跑）。★ 两个文件条数不同（25 vs 26），本报告**不解释**该差异（缺 `mtime` 之外的信息） | **不算通过** |
| **Un-6** | **starforge 的 25/26 条单测是否覆盖了「世界表示」的语义正确性** | 只读了**测试名**（如 `marching_cubes::tests::flat_plane_vertex_heights`／`sphere_triangle_count_reasonable`／`voxel_field::tests::fill_from_params_deterministic`），**未逐条读测试体、未复跑**。★ 「有测试名」**不等于**「语义已验证」 | **不算通过** |
| **Un-7** | **本项目 `src\**` 的现状**（现有实现到底走到哪、有无 rapier、`world_bevy.rs` 长什么样） | 本报告**只在文件清单层面**看过 `src\world\{carrier,dig,extract,field,mod}.rs` 的**文件名与字节数**，**未读内容**。★ ⇒ 本报告**不**断言本项目实现现状，**只**引用 `docs/design/**` 的**规格要求** | **不算通过** |
| **Un-8** | **§2 的「可复用/需改造/不可用」三档是否成立** | 三档是**静态阅读判断**，**未经编译、未经运行**。★ 尤其「需改造后可复用」档（Bevy 0.15→0.18 的 API 破坏点）**必须实测编译**才算确认；本报告只点名了**已知的**落点（`get_single_mut`／`EventReader`／`add_child`／`despawn_recursive`／`ctx_mut`／Rapier 字段），**未穷举** | **不算通过** |
| **Un-9** | **starforge 与 Bevy 0.18.1 的兼容性** | 未做过任何 0.18 侧的编译尝试。★ 版本对应关系（`bevy_rapier3d 0.28` ↔ Bevy 0.15.2、`bevy_egui 0.31` ↔ `egui 0.29.1`）中，`egui 0.29.1` 有 `err.txt` 的 path 行**直接证据**，其余为**版本号常识**，**未在库内核实** | **不算通过** |
| **Un-10** | **「本项目路线」的完整口径** | 本报告只读了 4 个 `docs\design\**` 文件的**若干节**（见 §0.1），**未通读** `Bevy移植落地计划.md`（193 KB）／`决策记录（已定稿）.md`（121 KB）／`世界核MVP-接口契约.md`（74 KB）全文。★ 若这些文件里有与本报告结论冲突的条款，本报告**未覆盖** | **不算通过** |
| **Un-11** | **本项目是否已就 starforge 做过任何决定** | 已做**一次**只读检索：`starforge` 在 `AGENTS.md`（1 命中）与 `docs\audit\0*`／`docs\design\生成逻辑-*` 中有命中，但**均指 `wrsk/` 的 Three.js 工程**（如 `AGENTS.md` 逐字「`wrsk/` \| STARFORGE 原型（Three.js r128 voxel）」）。★ 本报告**不排除**还有其他载体提到「Rust/Bevy 版 starforge」；★ 该检索是**当时值**（`P-21`） | **不算通过** |
| **Un-12** | **§2 所有「0 命中」结论的现役性** | 全部是**当时值**（`P-21`：否定式断言与文件当前状态绑定）。★ 本报告**未**为它们做「当场重跑 ＋ 时间锚」的完整留痕（只在 §2 各格内标了「当时值」）。★ **要作现役事实引用，必须当场重跑** | **不算通过** |
| **Un-13** | **`starforge` 的源面「无 `.git`」是否等于「从未纳入版本控制」** | 只有 `Test-Path .git` = `False` 一条读数。★ 不排除它曾是更大仓库的子目录（`extract_models.ps1` 的存在暗示有上游）；**未查父目录** | **不算通过** |
| **Un-14** | **本报告的「不可用」判定是否等于「代码质量差」** | **不是**。★ §2 的「不可用」全部指**表示/语义/确定性冲突**，**不含**任何对代码质量的评价；★ 反向亦成立：`crates\world` 的 25 条单测留档全绿，说明其**自身目标**内是自洽的 | **不算通过**（此条为**口径声明**，不是判定，故亦不构成任何通过） |

---

## 附录 A：本报告用到的工具与命令（可复现）

```powershell
# 规模（口径 = 文件个数 / 文件字节求和；排除 target\）
Get-ChildItem -Path <starforge> -Recurse -File -Force | Where-Object { $_.FullName -notlike '*\target\*' } | Measure-Object -Property Length -Sum
# 锚（唯一 SHA256；len=64 自检）
Get-FileHash <path> -Algorithm SHA256
# 时间线（mtime 只作线索，不作锚）
(Get-Item <path>).LastWriteTimeUtc; (Get-Item <path>).Length
# 0 命中计数（口径 = 命中行数；count-only）
rg -c "<模式串>" <文件或目录>
```

★ **未执行**：`cargo`（任何子命令）／`starforge.exe`／`rustc`／任何写入 `starforge` 或 `target\` 的命令。

## 附录 B：写入面与停止声明

- **本报告的唯一写入面** = `docs\audit\85-starforge可复用板块鉴定.md`（本文件，**新增**）。
- **未改动**：`starforge\**`（**零字节**，含 `target\`）｜`docs\design\**`｜`src\**`｜`okf\**`｜`docs\audit\00`–`84`｜`AGENTS.md` 各族｜`Cargo.*`。
- ★ **逐字停止声明**：**「已停止编辑 `docs\audit\85-starforge可复用板块鉴定.md`」** —— 后续改动须持**新任务 id**。
