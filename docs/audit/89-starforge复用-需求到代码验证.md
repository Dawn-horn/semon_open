# `starforge` 复用前置 · **需求→代码验证**（`t6` 交付；★ 本单**不写实现／adapter**、**不给「可复用」工程结论**）

> **归属**：`t6`（成员「复用核验」；★ **非作者**）｜ **kind** = `verification`｜ ★ 本文件 = 「需求→代码」验证的**载体**（纯新增：本单**未改**任何既有载体）。
> **依据（逐字）**：主上硬前置「**正式复用前需要做需求-代码验证**」⇒ 任何 `starforge` 代码／结构在通过本验证前**不得**进入本项目（**含**唯一「整件可搬」的 `C-01`；其 adapter 落地须**另立单**）。
> **判定对象**：**`starforge` 现役源码**（**真实根** = `C:\Users\Administrator\Game\test\wrsk\starforge`，★ **只读**，含 `target/` **禁写**）｜**需求面输入** = `docs/audit/88-starforge复用-需求与判定面.md`（**现役锚见 §2**；★ 其登记的收工锚已漂移 ⇒ 见 §6 `E-9`／§7 `I-1`）｜**鉴定输入** = `docs/audit/85-starforge可复用板块鉴定.md`（等级 = **阅读级**，引用带原词）。
> ★ **等级纪律（`P-18`）**：本文件自己的读数是 **`starforge` 只读面 ＋ 副本内 `cargo`** 的读数，等级 = **可复现**（同命令重跑即得）；★ **不是**「独立复算」，**不是**「独立重写」；引用 `85-…md` 一律带「**阅读级（源码阅读），不含运行级证据**」。
> ★ **逐字**：本文件**不构成任何「可复用」结论** —— 它只回答「`88-…md §4` 给每个候选的那组需求项，**`starforge` 现役源码满足与否**」。判决（可否正式复用）归 `captain`／主上。

---

## 1 口径与判定规则（**看到数据之前**预注册；`P-16`）

| # | 规则 | 落法 |
|---|---|---|
| 1 | **判定对象** | 一律 = **`starforge` 现役源码**（不是「本项目将要写的实现」）；★ 每条判定给**模式串 ＋ 读数**（口径 = **命中行数**）＋ 文件 ＋ 锚 |
| 2 | **判定词三选一**（逐字） | **`满足需求项`** ／ **`不满足`** ／ **`不可判`**；★ 三词之外**不得**使用（工具逐字校验，见 §9） |
| 3 | **`满足需求项`** | 该条要求**在 `starforge` 现役源码上成立**，且**不依赖**目标实现／编译／运行／渲染级读数 |
| 4 | **`不满足`** | `starforge` 现役源码与该条要求**冲突**（给模式串 ＋ 读数） |
| 5 | **`不可判`** | 该条需要**目标实现／编译／运行／渲染级**证据，而该证据**在本单不存在或不可得** ⇒ 一律登记入 §6 出口（**逐条「不算 `pass`」**） |
| 6 | **候选级判定** | **最严优先**：任一 `不满足` ⇒ **`不满足`**；否则任一 `不可判` ⇒ **`不可判`**；否则 **`满足需求项`** |
| 7 | **计数口径（`P-19`）** | 每个计数同行写计数对象：模式串读数 = **命中行数**；需求项计数 = **需求项条数**；候选 = **候选条数**；判定面 = **可判定单元数** |
| 8 | **否定式断言（`P-21`）** | 凡「`0` 命中／缺席」一律标**当时值** ＋ 口径 ＋ 读数时刻（本单读数时刻 = **§2 的 `T_a`／`T_b`**） |
| 9 | **锚（`P-20`）** | 只认 `SHA256`（`len=64`，工具输出粘贴）＋ 字节；**不登记行号／行数**；历史值标「当时值」并指向现役 |
| 10 | **不给工程结论** | 本文件**不写**「可以复用／已复用」；★ 「编译绿」「判据在册」「登记」**都不是** `pass`（§6） |
| 11 | **不写 `starforge`** | 任何字节（含 `target/`）；★ 编译只在**副本**（落 `%TEMP%`）内做 ⇒ 见 §5 |

---

## 2 判据面（`P-17` **开工当场重钉** ＋ **≥ `60` s 复读**）

> ★ **`P-17` 是 `verification` 单的硬要求** ⇒ 本节登记 **`T_a`／`T_b` 两读**（这与 `P-20`「不登记时间」的**张力**按本仓先例处置：**逐文件 `mtimeUtc` 台账移入 `t6` 的 `output` 第 `1` 段**，本文件只留**时刻 ＋ 间隔 ＋ 聚合摘要 ＋ 逐文件 `SHA256`＋字节**）。
> ★ **排序口径必须先鉴定**（`docs/AGENTS.md §11.19`）：本单聚合摘要的**排序口径 = `[System.StringComparer]::Ordinal`（序数）**，**不是** `Sort-Object`（文化敏感）⇒ 该摘要**可当锚**。

- **`T_a`（读数 1）** = `2026-09-14T13:03:33Z`（`…13:03:33.9494797Z`）｜**`T_b`（读数 2）** = `2026-09-14T13:06:05Z`（`…13:06:05.6787846Z`）⇒ **间隔 = `152.7` s（≥ `60` s ✓）**。
- **两读口径** = 逐文件 `相对路径|SHA256|字节|mtimeUtc` 行集合（**排除 `target/`**；口径 = **文件个数 `50`／字节合计 `337249`**）。
- **两读比对**：`Compare-Object` 的**差异行数 = `0`**（口径 = 差异行数）⇒ **`mtime` 与内容逐位相同 ⇒ 冻结成立**。
- **两读聚合摘要**（对序数排序后拼接文本算 `SHA256`）：`T_a` = **`50DF6D3D30056A57BD7B30F722569C79DE0A656C6C0F7E6DAF8BE97F80DB1192`**｜`T_b` = **逐位相同**（同值）。
- **写入窗口声明（逐字）**：`T_a` 与 `T_b` 之间，**本单未写 `starforge`（含 `target/`）任何字节**；★ 本单写入面 = 本文件 ＋ `docs/audit/checks-89/复用需求到代码.check.js`（＋ 支撑产物落 `%TEMP%`，**仓外**）。
- **存在性判据（★ 三条，不用 glob）**：① `fs.existsSync`／`Test-Path -LiteralPath` 对**非 glob 绝对路径** = **存在**；② 源面规模 = **`50` 文件／`337249` B**（口径 = 文件个数／字节求和；排除 `target/`）；③ `Cargo.toml` 锚 = `A419B96D018A0FB3F9D6D81B3F81D8203549C41252574C6EAD37D30015F0B04F`／`1360` B（★ 与 `88-…md §1.2` 的 `A-STAR` **逐位相同**）⇒ **对象同一性成立**（★ 本单**未用** `Test-Path '…/**'`（glob）当存在性判据）。

**逐文件现役锚（`T_b` 读数；口径 = 文件字节 ＋ `SHA256`，`len=64`）：**

```text
ANCHOR Cargo.toml = A419B96D018A0FB3F9D6D81B3F81D8203549C41252574C6EAD37D30015F0B04F 1360
ANCHOR rust-toolchain.toml = 2C6C06DAAE576901D5AE1824046862ED1AA59615827DE79D9C5E72F5A282183E 69
ANCHOR crates/core/Cargo.toml = C75D81532F98535415CA10B2CD63766F4320448064A965A79657088D12F141B3 244
ANCHOR crates/world/Cargo.toml = 887B8169D4D55CB7AB153363B71DEB8FE8F99F3FBB38F106179DC6ED171B780B 425
ANCHOR crates/player/Cargo.toml = 4601319DCBC4FE0EE66791993BB594BE4A7ACD80C97D506A751EC86372BF0B60 465
ANCHOR crates/core/src/lib.rs = 2A9A871BAB4C6AF8C5BEBA64BFEFDE9E445DCB1F98DFD389492D79A1C35C2560 1685
ANCHOR crates/core/src/blocks.rs = CFE6DDB200FFC4DA0DA85BDDE1088775185C35F9004C49ACF99DEB16D557CA2B 5422
ANCHOR crates/world/src/lib.rs = 11673D5FB8D0FD47BBDC6B369020D042AD167294957F63C8B6DD208BDCF29B5C 3843
ANCHOR crates/world/src/chunk.rs = 66B13F2F2B039C2B2891C476FA0A8F126C9D6B0221A879987E915B9BB9F2114D 5412
ANCHOR crates/world/src/mesh.rs = 35DF84123CDCAB1EBE6B0EEF410D4849C4D8B758E40A4FDE3054CDE1A58F3FE4 1503
ANCHOR crates/world/src/noise.rs = CBED2F29D0D6C1EC42BE8526A350932CECF7C272D9CF1A1FC4601C3BD6A81299 13325
ANCHOR crates/world/src/chunk_gen.rs = 55E292154DE3D6B8891ED206EB700B16CE40DC239D3E13208182AA4A486C88C1 8397
ANCHOR crates/world/src/streaming.rs = 710E04C047FD133AD8EA46F7A5F08CD676E66D5F779FF9CB2969FD43E8853389 8098
ANCHOR crates/world/src/vegetation.rs = 035953FC6E30AA876ADFD9CA5E78EDAFB49F9B9EC136FA087494D2E80E273172 10435
ANCHOR crates/world/src/voxel_field.rs = 66BA5E963FDE019229F3CF8A846A84325784E6B8751826E62B70EAC83C7D80D7 8131
ANCHOR crates/world/src/marching_cubes.rs = 464AC940CF13AF99E4C8CD30468F0EEDCEDD7236071BE48AA0F6374894A694A6 14012
ANCHOR crates/world/src/mc_tables.rs = CC48474F8C3DA5675312C0083E0D321AB0CA1CDBF5ECAB3ABF00555DE6FAE65E 3815
ANCHOR crates/world/src/biome.rs = 6CB144D048D43B06935FC56147C64E4BB91B10BD84CE478DF365E6280F6094D5 7041
ANCHOR crates/player/src/lib.rs = DB3D3524B7A6875CDD7735BB722E066A8E69D5D9B686E5F29679EED3DC94E071 2901
ANCHOR crates/player/src/gathering.rs = BADCC909B01B520520150E776B0716BF8069D4464EFB9E5CFBD20AA0C6C686FF 6706
ANCHOR crates/player/src/config.rs = 7F5599FC21B209974CC88C149DC86FD1F1776E1A5D12699B1EDF095F6B12A42E 3008
ANCHOR crates/player/src/controller.rs = FEFF9B25C744B108C07B792BC288F6918D89A5E20F50B8D644C6AA6DD2FD6A2B 14225
ANCHOR crates/player/src/collision.rs = 28FCBCB01776E1D75FBE916C9DAD5171B5CEDE5201FAB29F97B8994CFC646E24 6805
ANCHOR src/main.rs = 23F58671F7524687F9A8C32590B5F90310499FB9E069B152C410FA3DFCDF9FE9 7951
ANCHOR repo:docs/audit/88-starforge复用-需求与判定面.md = C297EC899A0ACD9B792EF782D93C65C74A26B6F09B09658B53C4AE73ED552E0A 76487
```

★ **锚数 = `25`**（口径 = `ANCHOR` 行数；★ `starforge` 侧 `24` ＋ 仓内 `1`）。★ 所有锚 = **`T_a`／`T_b` 两读一致**的现役值；★ 未列入本表的 `starforge` 文件**本单不引用其内容**（只进 §2 的源面规模计数）。

---

## 3 判定面规模**独立复算**（`P-23`；★ 不读 `checks-88` 的任何常量）

> **口径**：本工具（`docs/audit/checks-89/复用需求到代码.check.js`）**自写解析器**，对 `88-…md` 现役内容独立复算；★ **不复用** `checks-88` 的 `ROSTER`／`REG`／正则常量（P-18：复算作者的脚本 ≠ 独立验证 ⇒ 本单**自写**）。

| # | 量 | 口径（逐字） | 实测 | 预注册 | 判定 |
|---|---|---|---|---|---|
| `S-1` | 候选节数 | `88-…md` 中 `^### 4.N ` **节数** | **`12`** | `12`（`88 §7 JUDGE_CANDIDATES`） | ✅ 一致（缺一 ⇒ 点名消失项） |
| `S-2` | `§6` 对撞行数 | `§6` 表中 `^\| \*\*\`D-[1-8]\`\*\* ` **行数** | **`8`** | `8`（`JUDGE_COLLISION_ROWS`） | ✅ 一致 |
| `S-3` | **判定面规模** | 可判定单元数 = `S-1 ＋ S-2` | **`20`** | `20`（`JUDGE_SURFACE_SIZE`） | ✅ 一致；★ **`0` ⇒ 响亮失败；`< 20` ⇒ 响亮失败并点名**（工具实现） |
| `S-4` | `§3` 共同条款行数 | `§3` 节内 `^\| \*\*` **表行数** | **`22`** | `22`（`JUDGE_COMMON_CLAUSES`） | ✅ 一致 |
| `S-5` | 本单候选条数 | `C-01`~`C-12` **候选条数** | **`12`** | `12` | ✅ 一致 |
| `S-6` | 本单证据条数 | `CLAIM` **行数** ＝ 工具规格条数 | **`48`** | `48` | ✅ 一致（★ 每候选 ≥ `1` 条，工具逐条点名缺失） |
| `S-7` | 本单锚条数 | `ANCHOR` **行数** | **`25`** | 下限 `19` | ✅ 达标 |

★ **规模断言（逐字）**：`S-1`~`S-7` **全部非 `0`**；**实测 == 预注册**；★ 若 `S-3 < 20` ⇒ 本工具 `exit 3` 并**点名消失的候选节**（`C-02 ChunkCoord` 一类）——★ 该行为由 `--control` 的 `C2` 臂**实测**（见 §9）。
★ **判定面限定（逐字）**：本单判定面 = **`12` 个候选**（`§4`）；★ `88-…md §6` 的 `8` 个对撞行**只作规模复算对象**（其判据实例在目标侧不存在 ⇒ §6 `E-7`）；★ `88-…md §9` 的 `10` 条出口**不在本单判定面内**（§6 `E-8`）。

---

## 4 逐候选「需求→代码」判定（`C-01`~`C-12`）

> ★ **每节的判定对象 = `starforge` 现役源码**；★ **需求项编号 `R-n` 只按 `88-…md §4.N Q5` 的**条序**引用**（条目名不复制，`P-15`）。
> ★ 每节末尾的 `CLAIM` 块 = 该节证据的**机器可读登记**（口径 = **命中行数**；`--` 后为排除项）；★ 由 `checks-89` **独立重算**并与本文件逐条对照（不符 ⇒ `exit 4` 并点名）。

### 4.1 `C-01` — `ray_aabb_intersect`（slab 法 ray-AABB）

- **候选件锚**：`crates/player/src/gathering.rs` = `BADCC909B01B520520150E776B0716BF8069D4464EFB9E5CFBD20AA0C6C686FF`／`6706` B（★ 本单 `T_a`／`T_b` 两读逐位相同）。
- **需求项逐条判定**（口径 = 需求项条数 `4`）：

| # | 需求项（条目名） | 判定 | 证据（模式串 ＋ 读数，口径 = 命中行数） |
|---|---|---|---|
| `R-1` | 不得落进核（核不得依赖 `bevy_*`） | **满足需求项** | 现役落点在 `crates/player`（**非核**）；核侧 `use bevy` = **`0`**（见 `C-12 CORE_NO_BEVY`）｜★ **前置**：签名用 `Vec3`（引擎类型）⇒ 搬入须 **adapter 类型桥**（`88 §5 C-01` 前置②）——**不改本条判定** |
| `R-2` | 生成路径禁三角／禁 FMA；`f32` 不得充当生成路径中间量 | **满足需求项** | `gathering.rs` 面三角原语 = **`0`**、`mul_add|fma(` = **`0`**（当时值，口径 = 命中行数）⇒ 该函数**不含**违规原语；★ 适用域 = **拾取判定**（非生成路径） |
| `R-3` | 拾取面**不得**假设「一次生成、永不更新」的 AABB 前提（须与 `d'` 同源） | **不满足** | ★ ① `gathering.rs` 面 `density|find_surface_height` = **`0`** ⇒ 与 `d'`/核**无任何连接**；② `NODE_HALF_EXTENT` = **`3`**（命中行数）＋逐字 `const NODE_HALF_EXTENT: f32 = 0.5;`／`let aabb_min = node_transform.translation - Vec3::splat(NODE_HALF_EXTENT);` ⇒ 拾取用**静态 `1m³` AABB** 前提（正是该条排除的形态） |
| `R-4` | 搬入**必须过本仓编译** | **不可判** | 目标侧落点**不存在**（`src/world_assets/**` 无该函数实例、adapter 单未立）⇒ 无编译对象（§6 `E-1`）｜★ 本单**可给**的是 `starforge` 自身的副本内编译读数（§5），**不得**升级为「本仓编译级证据」 |

- **`Q6` 判据面（本单可判部分）**：`E-01-A`~`D` 的**判据实例在目标侧不存在** ⇒ **不可判**（§6 `E-2`）；★ 源码面**可判**的一条：`E-01-C`（退化方向不得产 `NaN`／`Inf`）的**风险来源**在源码面**不存在** —— 逐字 `if dir.x.abs() > f32::EPSILON { 1.0 / dir.x } else { f32::MAX }`（三分量同形）＋ `tmax < 0.0 || tmin > tmax → None` ⇒ 除零被守卫、无 `NaN` 直源（★ 这是**源码面**读数，**不是**运行级验证）。
- **需求项计数**：满足 **`2`** ／ 不满足 **`1`** ／ 不可判 **`1`**（口径 = 需求项条数）。
- ★ **候选级判定** = 不满足

```text
CLAIM C-01 NO_TRIG RE_TRIG crates/player/src/gathering.rs = 0
CLAIM C-01 NO_FMA RE_FMA crates/player/src/gathering.rs = 0
CLAIM C-01 EQ_BRANCH RE_EQ_BRANCH crates/player/src/gathering.rs = 1
CLAIM C-01 NO_FIELD_LINK RE_FIELD_LINK crates/player/src/gathering.rs = 0
CLAIM C-01 STATIC_AABB RE_NODE_HALF crates/player/src/gathering.rs = 3
```

### 4.2 `C-02` — `ChunkCoord`（区块坐标换算）

- **候选件锚**：`crates/world/src/chunk.rs` = `66B13F2F2B039C2B2891C476FA0A8F126C9D6B0221A879987E915B9BB9F2114D`／`5412` B。
- **需求项逐条判定**（口径 = 需求项条数 `5`）：

| # | 需求项（条目名） | 判定 | 证据（模式串 ＋ 读数） |
|---|---|---|---|
| `R-1` | 换算不得引入**第二套单位** | **满足需求项** | `VOXEL_SIZE` 命中 **`7`** 行（`chunk.rs`；其定义在 `marching_cubes.rs` 逐字 `pub const VOXEL_SIZE: f32 = 1.0;`）⇒ `chunk_extent = CHUNK_SIZE as f32 * VOXEL_SIZE = 16.0`，**与「`1` 格 = `1.0`」一致**（无第二套单位） |
| `R-2` | 区块只能是**缓存范围**，不得成为**语义单位** | **不满足** | `ChunkCoord` 逐字 `#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Component, Reflect)]`（`Component, Reflect` 命中 **`1`**）⇒ 区块是**实体/存储单位**；`VoxelField` 的 `stride` 与 MC 输入同源 `CHUNK_SIZE`（`chunk_gen.rs` 逐字 `let stride = CHUNK_SIZE + 1;`）⇒ **固定 `16³` 块 = 生成/存储单位**（D-8 的不可调和点） |
| `R-3` | 若引入区块索引：必须与格坐标**互推**且**不得进入** `d'`／`band` 求值路径 | **不满足** | 互推形态存在（`from_world`：`.floor()` 命中 **`3`**；`world_origin` 纯函数）；★ 但 `chunk_gen.rs` 逐字 `let origin_vec3 = coord.world_origin_vec3();` ⇒ **区块原点被喂进**采样路径（`fill_from_params_blended(origin_vec3, …)`）⇒ 按该条**逐字**（「不得进入求值路径」）判 **不满足**（★ 性质 = **坐标基准**，非语义读取 —— 登记入 §7 `I-3`，**不改判定**） |
| `R-4` | 不得把「固定 `16³` 块 = 存储单位」语义带入 | **不满足** | 同 `R-2`：`CHUNK_SIZE = 16`＋`stride = CHUNK_SIZE + 1`＋区块实体三标记（`ChunkPending`／`ChunkRendered`／`ChunkMeshRoot`）⇒ 现役**正是**该语义 |
| `R-5` | 若用于**破坏**路径：`触窗清空集 = ∅` | **不可判** | `starforge` 无破坏/清空路径实例（`触窗|清空|破坏|destruct` 在源面 = **`1`** 命中行，且该行是**词「销毁节点」的注释**，非实现）⇒ 无对象可判（§6 `E-1`） |

- **需求项计数**：满足 **`1`** ／ 不满足 **`3`** ／ 不可判 **`1`**（口径 = 需求项条数）。
- ★ **候选级判定** = 不满足

```text
CLAIM C-02 FLOOR RE_FLOOR crates/world/src/chunk.rs = 3
CLAIM C-02 BEVY_COMPONENT_DERIVE RE_COMPONENT_REFLECT crates/world/src/chunk.rs = 1
CLAIM C-02 VOXEL_SIZE_REF RE_VOXEL_SIZE crates/world/src/chunk.rs = 7
```

### 4.3 `C-03` — `mc_mesh_to_bevy_mesh`（网格属性装配顺序）

- **候选件锚**：`crates/world/src/mesh.rs` = `35DF84123CDCAB1EBE6B0EEF410D4849C4D8B758E40A4FDE3054CDE1A58F3FE4`／`1503` B。
- **需求项逐条判定**（口径 = 需求项条数 `4`）：

| # | 需求项（条目名） | 判定 | 证据（模式串 ＋ 读数） |
|---|---|---|---|
| `R-1` | 转换**只能**发生在 `src/world_bevy.rs`（`#[cfg(feature = "client")]` 门控） | **不满足** | 现役在 `crates/world/src/mesh.rs`（world crate，**无 feature 门控**）：`cfg(feature` 命中 = **`0`** ⇒ 无任何 `client` 门控 |
| `R-2` | `ATTRIBUTE_COLOR` ＋ `UV` 两段**必须删** | **不满足** | 逐字 `mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);`／`mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, mc_mesh.colors.clone());` ⇒ `ATTRIBUTE_COLOR` = **`1`**、`ATTRIBUTE_UV_0` = **`1`**（当时值） |
| `R-3` | 颜色**不得**在**顶点着色路径**决定（远近场同一 `band` 函数） | **不满足** | 逐顶点色：`marching_cubes.rs` 逐字 `out.colors.push(vertex_color((v0.y / max_h).clamp(0.0, 1.0), slope));`（三段同理）＋ `mesh.rs` 直接装配 ⇒ 颜色在**顶点**路径决定 |
| `R-4` | `顶点数` = **去重后**顶点（与逐顶点色路径**直接冲突**） | **不满足** | `marching_cubes.rs` 每个 cube 独立 `push` 顶点并顺序生成索引（逐字 `out.indices.push(base_idx); out.indices.push(base_idx + 1); out.indices.push(base_idx + 2);`）⇒ **无去重**；逐顶点色（`R-3`）使共享位置也无法合并 |

- **需求项计数**：满足 **`0`** ／ 不满足 **`4`** ／ 不可判 **`0`**（口径 = 需求项条数）。
- ★ **候选级判定** = 不满足

```text
CLAIM C-03 ATTR_COLOR RE_ATTR_COLOR crates/world/src/mesh.rs = 1
CLAIM C-03 ATTR_UV0 RE_ATTR_UV0 crates/world/src/mesh.rs = 1
CLAIM C-03 NO_CLIENT_GATE RE_CFG_FEATURE crates/world/src/mesh.rs = 0
```

### 4.4 `C-04` — `find_surface_height`（列采样器接口形态）

- **候选件锚**：`crates/world/src/noise.rs` = `CBED2F29D0D6C1EC42BE8526A350932CECF7C272D9CF1A1FC4601C3BD6A81299`／`13325` B。
- **需求项逐条判定**（口径 = 需求项条数 `5`）：

| # | 需求项（条目名） | 判定 | 证据（模式串 ＋ 读数） |
|---|---|---|---|
| `R-1` | 本项目**可闭式求根**，**不得**照搬 `0.5` 步长扫描 | **不满足** | 逐字 `pub const SURFACE_STEP: f32 = 0.5;`（`SURFACE_STEP: f32 = 0.5` 命中 **`1`**）＋ 逐字 `let wy = (step as f32).mul_add(-SURFACE_STEP, max_y);` ⇒ **照搬**步长扫描＋线性插值 |
| `R-2` | 硬编码 `256.0`／`-20.0` 的夹取范围**不得**照搬（口径不同） | **不满足** | 逐字 `let max_y = (search_base_y + CHUNK_SIZE as f32 + SEARCH_EXTRA).min(256.0);`／`let min_y = (search_base_y - 5.0).max(-20.0);` ⇒ `min(256.0)|max(-20.0)` 命中 = **`2`**（当时值） |
| `R-3` | 接口**必须**与**列采样器**同零集 | **不可判** | 本项目列采样器（`[DFIELD] §3.4／§3.5`）**尚不存在** ⇒ 无对照对象（§6 `E-1`）｜★ 源码面**内部**自洽（`R-4`）**不能**替代该条 |
| `R-4` | 过零判定**必须**用 `≥`（零值算实体），**不得**用 `>` | **满足需求项** | 逐字 `if density >= 0.0 && last_density < 0.0 {`（`density >= 0.0` 命中 **`1`**）⇒ 过零用 **`≥`** ✓ ｜★ 信息项：**注释**写 `>`（逐字 `密度 > 0 → 固体（地形）`）⇒ 文档/代码口径不一（§7 `I-4`，**不改本条判定**） |
| `R-5` | 求根路径**不得**引入 `sin/cos`／`f32` 累加 | **不满足** | ① 全程 `f32`：逐字 `pub fn find_surface_height(wx: f32, wz: f32, search_base_y: f32, …) -> Option<f32>` ＋ `let mut last_density = noise_gen.density(...)`（`density` 面 8 处 `f64` **只在** `NoiseGenerator` 内部，`find_surface_height` 本体为 `f32`）⇒ **`f32` 中间量/累加**成立；② `mul_add` 命中 = **`3`**（含**实际调用** `mul_add(-SURFACE_STEP, max_y)`／`mul_add(t, wy)`）⇒ 与 `[DFIELD] §5.7` 第 `4` 条（禁 FMA 重结合）**方向一致地冲突** |

- **需求项计数**：满足 **`1`** ／ 不满足 **`3`** ／ 不可判 **`1`**（口径 = 需求项条数）。
- ★ **候选级判定** = 不满足

```text
CLAIM C-04 SURFACE_STEP_HALF RE_SURFACE_STEP crates/world/src/noise.rs = 1
CLAIM C-04 CLAMP_RANGE RE_CLAMP crates/world/src/noise.rs = 2
CLAIM C-04 ZERO_GE RE_GE_ZERO crates/world/src/noise.rs = 1
CLAIM C-04 FMA RE_FMA crates/world/src/noise.rs = 3
```

### 4.5 `C-05` — `build_pending_chunks` / `spawn_chunk_mesh_child`（材料化编排骨架）

- **候选件锚**：`crates/world/src/chunk_gen.rs` = `55E292154DE3D6B8891ED206EB700B16CE40DC239D3E13208182AA4A486C88C1`／`8397` B（系统注册面：`crates/world/src/lib.rs` = `11673D5F…`／`3843` B）。
- **需求项逐条判定**（口径 = 需求项条数 `5`）：

| # | 需求项（条目名） | 判定 | 证据（模式串 ＋ 读数） |
|---|---|---|---|
| `R-1` | 核**不做 ECS 调度** ⇒ **不得**做成 Bevy `Update` 系统 | **不满足** | 现役**就是** `Update` 系统：`crates/world/src/lib.rs` 逐字 `app.add_systems(Update,`（其文档表逐字 `| Update | build_pending_chunks | M2.1-M2.4 MC mesh gen |`），签名带 `Commands`／`Res`／`ResMut`／`Query` |
| `R-2` | 「**空结果也标完成**」**必须**保留（防重复处理） | **满足需求项** | 逐字 `if mc_mesh.indices.is_empty() { commands.entity(entity).remove::<ChunkPending>().insert(ChunkRendered); continue; }`（`indices.is_empty()` 命中 **`2`**：实现点 ＋ 单测点） |
| `R-3` | `add_child` 形态**必须**改（Bevy `0.18` ＝ `ChildOf(entity)`） | **不满足** | 逐字 `.add_child(mesh_entity);`（`add_child` 命中 **`1`**）⇒ 旧形态在位（★ 现役依赖 `bevy = "=0.15.2"`：`crates/world/Cargo.toml`） |
| `R-4` | 可破坏世界 ⇒ **每区块 `trimesh`** 前提**不成立** | **不满足** | 逐字 `let trimesh_collider = Collider::trimesh(vertices, indices);`（`Collider::trimesh` 命中 **`2`**：注释 ＋ 实现）⇒ **每区块** trimesh（网格一变碰撞体失效） |
| `R-5` | 材质：**不得**每区块新建材质 | **不满足** | 逐字 `MeshMaterial3d(materials.add(StandardMaterial {`（`materials.add` 命中 **`1`**）⇒ 句柄数随区块数**线性增长** |

- **需求项计数**：满足 **`1`** ／ 不满足 **`4`** ／ 不可判 **`0`**（口径 = 需求项条数）。
- ★ **候选级判定** = 不满足

```text
CLAIM C-05 EMPTY_GUARD RE_EMPTY_GUARD crates/world/src/chunk_gen.rs = 2
CLAIM C-05 TRIMESH_PER_CHUNK RE_TRIMESH crates/world/src/chunk_gen.rs = 2
CLAIM C-05 MATERIAL_PER_CHUNK RE_MATERIALS_ADD crates/world/src/chunk_gen.rs = 1
CLAIM C-05 ADD_CHILD RE_ADD_CHILD crates/world/src/chunk_gen.rs = 1
```

### 4.6 `C-06` — `StreamConfig` / `stream_chunks` / `unload_distant_chunks`（窗口范围骨架）

- **候选件锚**：`crates/world/src/streaming.rs` = `710E04C047FD133AD8EA46F7A5F08CD676E66D5F779FF9CB2969FD43E8853389`／`8098` B。
- **需求项逐条判定**（口径 = 需求项条数 `5`）：

| # | 需求项（条目名） | 判定 | 证据（模式串 ＋ 读数） |
|---|---|---|---|
| `R-1` | 窗口**只是材料化范围**（语义不得读窗口/区块状态） | **不满足** | 现役窗口 = **区块流式生成**（`ChunkPending` 实体生成）；且 `find_surface_height` 的**搜索基准**是入参（玩家位置相关）⇒ 同一 `(x,z)` 的**地表读数可随窗口变**（`R-4` 同源证据） |
| `R-2` | **加载半径／卸载半径必须同一距离口径**（照搬前必须先统一） | **不满足** | 逐字 `pub load_radius: i32,` 文档 `Chunks within this Manhattan-distance radius are loaded.` vs `pub unload_radius_world: f32,` 文档 `Chunks beyond this Euclidean-distance radius (in world units) are unloaded.` ⇒ 实现：`for dx in -r..=r`（命中 **`1`**；切比雪夫/曼哈顿族）vs `let dist_sq = cam_pos.distance_squared(origin);`（命中 **`1`**；欧氏）⇒ **两套口径并存** |
| `R-3` | 「只流 `3` 层 `y ∈ [-1,1]`」**不是**本项目机制 | **不满足** | 逐字 `for dy in -1..=1 {`（`for dy in -1..=1` 命中 **`1`**） |
| `R-4` | Bevy `0.18` ⇒ `despawn_recursive` 形态已变 | **不满足** | `despawn_recursive` 命中 **`3`**（`streaming.rs` 内；含实现点与文档点）⇒ 旧形态在位 |
| `R-5` | 窗口扩张/卸载**不得**依赖无序并行归约 | **满足需求项** | `crates/world` 面 `atomic|par_iter|rayon` = **`0`**（当时值，口径 = 命中行数；★ 全仓该模式命中 `10` 行**全部在 `Cargo.lock`** ⇒ §7 `I-5`） |

- **需求项计数**：满足 **`1`** ／ 不满足 **`4`** ／ 不可判 **`0`**（口径 = 需求项条数）。
- ★ **候选级判定** = 不满足

```text
CLAIM C-06 Y_LAYER_3 RE_Y_LAYER crates/world/src/streaming.rs = 1
CLAIM C-06 MANHATTAN_LOAD RE_DX_LOOP crates/world/src/streaming.rs = 1
CLAIM C-06 EUCLID_UNLOAD RE_DIST_SQ crates/world/src/streaming.rs = 1
CLAIM C-06 DESPAWN_RECURSIVE RE_DESPAWN_REC crates/world/src/streaming.rs = 3
```

### 4.7 `C-07` — `setup_scene` 的**光照参数值**

- **候选件锚**：`src/main.rs` = `23F58671F7524687F9A8C32590B5F90310499FB9E069B152C410FA3DFCDF9FE9`／`7951` B。
- **需求项逐条判定**（口径 = 需求项条数 `4`）：

| # | 需求项（条目名） | 判定 | 证据（模式串 ＋ 读数） |
|---|---|---|---|
| `R-1` | 参数可留，**耦合必须改**（`Camera3d` 与玩家实体分离） | **不满足** | **结构化读数**：含 `Camera3d::default()` **且**含 `KinematicCharacterController` 的 `commands.spawn(( … ))` **块数 = `1`**（口径 = 块数）⇒ 相机、`FlyCamera`／`FpsController`／`Grounded`／`GatheringState`、`RigidBody::KinematicVelocityBased`、`Collider::capsule_y`、`KinematicCharacterController` **同实体装配**（该条要求拆分） |
| `R-2` | 尺度口径：`range: 60.0` **只能**当**微缩原型**起手值（不得当行星尺度取值） | **满足需求项** | `illuminance: 12000.0|intensity: 3000.0|range: 60.0` 命中 = **`2`**（当时值）；★ **尺度声称面**：`行星|planet` 在 `src/main.rs` 命中 = **`0`**（当时值）⇒ **无**把原型参数当行星尺度的声称（该条**只禁升格声称**，**不**要求现役补写标注 —— ★ 补标注属 `88 §5 C-07` 的**前置**） |
| `R-3` | 光照参数**不得**冒充「单位/尺度」裁定（`S0` 不得拍任何尺度数） | **满足需求项** | 同 `R-2` 证据（`RE_PLANET` = **`0`**；参数只以 `f32` 字面出现在装配处）⇒ 现役**未**把参数表述为尺度裁定 |
| `R-4` | **不得**把「参数值可用」**升级**为「渲染路径已可用」 | **不可判** | 渲染级证据（光照观感／截图）在本单**不可得**（§6 `E-3`）⇒ **不给**任何渲染结论 |

- **需求项计数**：满足 **`2`** ／ 不满足 **`1`** ／ 不可判 **`1`**（口径 = 需求项条数）。
- ★ **候选级判定** = 不满足

```text
CLAIM C-07 LIGHT_VALUES RE_LIGHT_VALUES src/main.rs = 2
CLAIM C-07 NO_PLANET_SCALE_CLAIM RE_PLANET src/main.rs = 0
CLAIM C-07 CAM_KCC_SAME_SPAWN BLOCK_CAM_KCC src/main.rs = 1
```

### 4.8 `C-08` — `PlayerConfig`（纯数据类型）

- **候选件锚**：`crates/player/src/config.rs` = `7F5599FC21B209974CC88C149DC86FD1F1776E1A5D12699B1EDF095F6B12A42E`／`3008` B。
- **需求项逐条判定**（口径 = 需求项条数 `4`）：

| # | 需求项（条目名） | 判定 | 证据（模式串 ＋ 读数） |
|---|---|---|---|
| `R-1` | 数值语义要按本仓单位（`1 格 = 1.0`）复核 | **满足需求项** | `f32` 字段行 = **`14`**、默认值行 = **`14`**（口径 = 行数）⇒ 纯数据、无坐标变换；字段单位一律「单位/秒／无量纲」⇒ 与「`1` 格 = `1.0`」**无换算冲突**｜★ 尺度取值**未裁**（信息项） |
| `R-2` | 无消费者字段处置：**要么补齐消费点、要么删**（「定义了但不用」不得进仓） | **不满足** | ★ 三个已知无消费者字段（`surface_sample_step`／`collision_radius`／`step_height`）**在 `config.rs` 之外**的命中行数 = **`0`**（当时值，**排除** `crates/player/src/config.rs` 后整 `crates/` 面计数）⇒ 现役正是「定义了但不用」的**待处置**态 |
| `R-3` | 搬入**必须**过本仓编译（`Resource` 派生在 `0.18` 仍在） | **不可判** | 目标侧无该类型实例 ⇒ 无编译对象（§6 `E-1`）｜★ 旁证（**不得**升级）：`starforge` 自身副本内 `cargo check` 绿（§5）＋ `Resource` 派生在**现役 `0.15.2`** 下有效；**`0.18.1` 未实测**（§6 `E-4`） |
| `R-4` | 若参数与碰撞/尺寸相关，**必须**与 `manifest.json` 的逐模型 `包围盒.size` **逐位一致**（`7/7`） | **不可判** | 目标侧 `src/world_assets/manifest.json` **现役不存在**（本单实测 `Test-Path -LiteralPath` = `False`，当时值）⇒ 无对照对象（§6 `E-6`） |

- **需求项计数**：满足 **`1`** ／ 不满足 **`1`** ／ 不可判 **`2`**（口径 = 需求项条数）。
- ★ **候选级判定** = 不满足

```text
CLAIM C-08 FIELD_COUNT RE_F32_FIELDS crates/player/src/config.rs = 14
CLAIM C-08 DEFAULT_COUNT RE_F32_DEFAULTS crates/player/src/config.rs = 14
CLAIM C-08 NO_CONSUMER RE_CONSUMER crates - crates/player/src/config.rs = 0
```

### 4.9 `C-09` — Rapier 角色控制装配（KCC）

- **候选件锚**：`src/main.rs` = `23F58671…`／`7951` B ＋ `crates/player/src/controller.rs` = `FEFF9B25C744B108C07B792BC288F6918D89A5E20F50B8D644C6AA6DD2FD6A2B`／`14225` B。
- **需求项逐条判定**（口径 = 需求项条数 `5`）：

| # | 需求项（条目名） | 判定 | 证据（模式串 ＋ 读数） |
|---|---|---|---|
| `R-1` | ★ 依赖面：引入 `bevy_rapier3d` = **新增依赖**，**必须先裁** | **不满足** | 本项目侧：`bevy_rapier3d` 在**本仓** `Cargo.toml` 命中 = **`0`**（当时值）⇒ 与 `88 §4.9 Q5-1` 的「无 `bevy_rapier3d`」**一致**；`starforge` 侧：`crates/player/Cargo.toml` 命中 = **`1`**、`src/main.rs`（`KinematicCharacterController|CharacterLength|RigidBody::KinematicVelocityBased`）命中 = **`3`** ⇒ 引入即**新增依赖**，而 `85-…md §3 D-12` 逐字「本项目的物理路线本报告不作断言」（**阅读级**）⇒ **未裁** ⇒ 按该条**判不满足**（★ 物理路线裁定不在本单权限：§6 `E-10`） |
| `R-2` | 物理接线**不得**进核 | **满足需求项** | `crates/core` 面 `bevy_rapier3d` = **`0`**（当时值；核 Cargo.toml 仅 `serde`）⇒ 核内无物理接线 |
| `R-3` | 「未接地」状态**必须**有确定哨兵语义 | **满足需求项** | `crates/player/src/collision.rs` 逐字 `Self { surface_y: f32::NAN }`（`f32::NAN` 命中 **`3`**）⇒ 未初始化/无表面时写 `NaN`（「未知」而非「已接地」） |
| `R-4` | ★ **Y 双写问题** ⇒ 权威**必须唯一** | **不可判** | 需**帧级**观测（同一帧内某世界量的写入点计数）；源码面两侧证据（**互引不合并**）：① `fps_move` 逐字 `kcc.translation = Some(movement);`（物理侧提交）；② `apply_gravity` 逐字 `transform.translation.y = …`（直写 `Transform.y`，带 `ControllerMode::Fly` 早退守卫）；③ `RigidBody::KinematicVelocityBased` 仍会把物理体位置**写回** `Transform` ⇒ **静态阅读不足以证「单一权威」**（§6 `E-5`） |
| `R-5` | 跨版本 API（`CharacterLength`／`Efx` 等）**必须**实测编译 | **不可判** | 目标侧 `0.18.1` 面**未测**；★ 可给的是 `starforge` 自带 `0.15.2` 依赖下的副本内编译绿（§5）—— ★ **不得**升级为「跨版本已实测」（§6 `E-4`） |

- **需求项计数**：满足 **`2`** ／ 不满足 **`1`** ／ 不可判 **`2`**（口径 = 需求项条数）。
- ★ **候选级判定** = 不满足

```text
CLAIM C-09 KCC_ASSEMBLY RE_KCC src/main.rs = 3
CLAIM C-09 NO_RAPIER_IN_CORE RE_RAPIER crates/core = 0
CLAIM C-09 STARFORGE_RAPIER_DEP RE_RAPIER crates/player/Cargo.toml = 1
CLAIM C-09 SEMON_NO_RAPIER RE_RAPIER semon:Cargo.toml = 0
```

### 4.10 `C-10` — `Grounded` ＋ `Changed<Transform>` 过滤

- **候选件锚**：`crates/player/src/collision.rs` = `28FCBCB01776E1D75FBE916C9DAD5171B5CEDE5201FAB29F97B8994CFC646E24`／`6805` B。
- **需求项逐条判定**（口径 = 需求项条数 `4`）：

| # | 需求项（条目名） | 判定 | 证据（模式串 ＋ 读数） |
|---|---|---|---|
| `R-1` | ★ `f32::NAN` 哨兵**风格一致，可留** | **满足需求项** | `f32::NAN` 命中 = **`3`**（`Grounded` 默认值 ＋ 无表面分支 ＋ 文档）；`Changed<Transform>` 命中 = **`2`** ⇒ 过滤在位 |
| `R-2` | 查询函数**必须**换成核的采样／梯度，**不得**用 `starforge_world::find_surface_height` | **不满足** | 逐字 `let surface_y = starforge_world::find_surface_height(`（`collision.rs` 面 `find_surface_height` 命中 **`5`**：文档 1 ＋ 调用 2 ＋ …）⇒ 仍用 `starforge_world` 的列扫描 |
| `R-3` | ★ **重复查询合并**（`apply_gravity` 与 `fps_move` **各写一遍** ⇒ 应合并为单一查询） | **不满足** | 调用点跨文件分布：`collision.rs` 命中 **`5`** ＋ `controller.rs` 命中 **`1`**（当时值，口径 = 命中行数）⇒ **两处实现点未合并** |
| `R-4` | 地表查询**必须与窗口无关** | **不满足** | 搜索基准是**入参**（逐字 `let search_base = pos.y + collision_config.surface_search_range;`）＋ 夹取上限 `min(256.0)`／下限 `max(-20.0)`（见 `C-04`）⇒ **同一 `(x,z)` 的读数依赖窗口/搜索基准**（多过零点地形下可给不同结果） |

- **需求项计数**：满足 **`1`** ／ 不满足 **`3`** ／ 不可判 **`0`**（口径 = 需求项条数）。
- ★ **候选级判定** = 不满足

```text
CLAIM C-10 NAN_SENTINEL RE_NAN crates/player/src/collision.rs = 3
CLAIM C-10 DUP_QUERY_COLLISION RE_FIND_SURFACE crates/player/src/collision.rs = 5
CLAIM C-10 DUP_QUERY_CONTROLLER RE_FIND_SURFACE crates/player/src/controller.rs = 1
CLAIM C-10 CHANGED_FILTER RE_CHANGED crates/player/src/collision.rs = 2
```

### 4.11 `C-11` — 每帧预算 / 节流常量

- **候选件锚**：`crates/world/src/chunk_gen.rs` = `55E29215…`／`8397` B ＋ `crates/world/src/streaming.rs` = `710E04C0…`／`8098` B ＋ `crates/world/src/vegetation.rs` = `035953FC6E30AA876ADFD9CA5E78EDAFB49F9B9EC136FA087494D2E80E273172`／`10435` B。
- **需求项逐条判定**（口径 = 需求项条数 `4`）：

| # | 需求项（条目名） | 判定 | 证据（模式串 ＋ 读数） |
|---|---|---|---|
| `R-1` | 预算**必须**挂在核/窗口的材料化上，**不得**挂 Bevy `Update` | **不满足** | `crates/world/src/lib.rs` 逐字 `app.add_systems(Update,` 下挂 `stream_chunks`／`build_pending_chunks`／`unload_distant_chunks`（其文档表逐字 `| Update | … |`）；预算在系统体内逐字 `if processed >= MAX_CHUNKS_PER_FRAME { break; }` ⇒ 挂在 **`Update`** |
| `R-2` | 预算**不得**用并行计数器实现（`atomic` 禁用） | **满足需求项** | `crates/world` 面 `atomic|par_iter|rayon` = **`0`**（当时值）⇒ 无并行归约计数器 |
| `R-3` | 预算量**只作报告项**，**不得**当验收门禁（成本/性能量退出门禁） | **满足需求项** | 本单检查件（`docs/audit/checks-89/复用需求到代码.check.js`）的判定面**不含**任何预算量断言（断言面 = `CLAIM`／`ANCHOR`／判定面规模，见 §9）⇒ 未把预算量作门禁｜★ 与「**降级/报告 ≠ `pass`**」同族（§6） |
| `R-4` | 背压比例：廉价配额 ≥ 昂贵配额（`4:1` 思路保留） | **满足需求项** | 逐字常量读数：`const MAX_SPAWN_PER_FRAME: usize = 16;`（廉价，`streaming.rs`）vs `const MAX_CHUNKS_PER_FRAME: usize = 4;`（昂贵，`chunk_gen.rs`）⇒ `16 ≥ 4` ✓；★ 计数证据：`MAX_SPAWN_PER_FRAME` 命中 **`4`** 行、`MAX_CHUNKS_PER_FRAME`（`chunk_gen.rs`）命中 **`3`** 行、同名常量在 `vegetation.rs` 命中 **`2`** 行 |

- ★ **口径风险（登记，不改判定）**：`MAX_CHUNKS_PER_FRAME` **同名两值**（`chunk_gen.rs` = `4`；`vegetation.rs` = `2`）⇒ 违反「口径唯一性」（`docs/AGENTS.md §4`）**风险**，需改造前先统一（§7 `I-6`）。
- **需求项计数**：满足 **`3`** ／ 不满足 **`1`** ／ 不可判 **`0`**（口径 = 需求项条数）。
- ★ **候选级判定** = 不满足

```text
CLAIM C-11 MAX_CHUNKS_CHUNK_GEN RE_MAX_CHUNKS crates/world/src/chunk_gen.rs = 3
CLAIM C-11 MAX_CHUNKS_VEGETATION RE_MAX_CHUNKS crates/world/src/vegetation.rs = 2
CLAIM C-11 MAX_SPAWN_STREAMING RE_MAX_SPAWN crates/world/src/streaming.rs = 4
CLAIM C-11 NO_ATOMIC RE_ATOMIC crates/world = 0
```

### 4.12 `C-12` — `crates/core` 纯数据分层范式

- **候选件锚**：`crates/core/src/lib.rs` = `2A9A871BAB4C6AF8C5BEBA64BFEFDE9E445DCB1F98DFD389492D79A1C35C2560`／`1685` B ＋ `crates/core/Cargo.toml` = `C75D81532F98535415CA10B2CD63766F4320448064A965A79657088D12F141B3`／`244` B。
- **需求项逐条判定**（口径 = 需求项条数 `4`）：

| # | 需求项（条目名） | 判定 | 证据（模式串 ＋ 读数） |
|---|---|---|---|
| `R-1` | 核**不得依赖 `bevy_*`**（与「纯数据 crate 不依赖引擎」同构，**可留**） | **满足需求项** | `crates/core` 面 `use bevy` = **`0`**（当时值）；`crates/core/Cargo.toml` 面 `serde` = **`1`**（唯一依赖）⇒ 零引擎依赖 ✓ |
| `R-2` | ★ **内容不得搬**（搬表 = 制造第二套权威） | **不满足** | `crates/core` 面 `osc(|waveform|instrument|svg|texture|tile|icon|乐器|贴图|图标` = **`0`**（当时值）⇒ `S0` 的 **`MUS`／`UI`／`TEX` 三组在候选侧完全缺失**（而候选侧**确有**具体表：`LazyLock` 命中 **`9`** 行／**命中 `4` 个文件**）⇒ 与 `S0` 的 `33` 行／`8` 组**不同源**（照搬 = 第二套权威） |
| `R-3` | 文档纪律强度**不得混称**：`#![deny(missing_docs)]` 只在 `crates/core/src/lib.rs`；`world`／`player` 是 `warn` | **满足需求项** | `deny(missing_docs)` 命中 = **`1`**（仅 `crates/core/src/lib.rs`）；`warn(missing_docs)` 命中 = **`1`**（`crates/world/src/lib.rs`）＋ **`1`**（`crates/player/src/lib.rs`）⇒ **`deny` 载体数 = `1`、`warn` 载体数 = `2`**，**逐文件在册**、未混称 ✓ |
| `R-4` | 若引入定义表，**必须**与 `S0` 的 `33` 行**对齐而不另立** | **不满足** | 候选侧定义表 = **`6` 个模块**（`lib.rs` 逐字 `pub mod blocks/items/biomes/creatures/planets/recipes`）；与 `S0` 的 `8` 组（`UNIT`／`COL`／`SIZ`／`ANC`／`LOD`／`UI`／`TEX`／`MUS`）**轴不同**（候选 = 内容轴；`S0` = 数据面轴）＋ 缺 `MUS`／`UI`／`TEX`（见 `R-2`）⇒ **未对齐** |

- **需求项计数**：满足 **`2`** ／ 不满足 **`2`** ／ 不可判 **`0`**（口径 = 需求项条数）。
- ★ **候选级判定** = 不满足

```text
CLAIM C-12 CORE_NO_BEVY RE_USE_BEVY crates/core = 0
CLAIM C-12 CORE_DEPS_SERDE RE_SERDE crates/core/Cargo.toml = 1
CLAIM C-12 DENY_DOCS RE_DENY_DOCS crates/core/src/lib.rs = 1
CLAIM C-12 WARN_DOCS RE_WARN_DOCS crates/world/src/lib.rs = 1
CLAIM C-12 WARN_DOCS_PLAYER RE_WARN_DOCS crates/player/src/lib.rs = 1
CLAIM C-12 NO_MUS_UI_TEX RE_MUS_UI_TEX crates/core = 0
CLAIM C-12 LAZYLOCK RE_LAZYLOCK crates/core = 9
```

---

## 5 `cargo` 级**如实二分**（★ 不默认任何前提；★ 只在**副本**内跑）

> ★ **前提实测（逐字，本单当场）**：`cargo --version` ⇒ `cargo 1.93.1 (083ac5135 2025-12-15)`，**`exit 0`**；`rustc --version` ⇒ `rustc 1.93.1 (01f6ddf75 2026-02-11)`，**`exit 0`** ⇒ ★ **我所在的沙箱 _能跑_ `cargo`／`rustc`**。★ 逐字登记：这与 `88-…md §10`／`S0-数据面冻结契约 §9` 中「**成员侧沙箱禁 `rustc`**」的**当时说法不同**（订正 `2026-09-15`：该「当时说法」**已证伪** ⇒ **现役口径 = 成员能否编译每单当场实测并声明**（能／不能 ＋ 证据），**不得默认任何一侧**；**现役锚 = 根 `AGENTS.md`（`2026-09-15` 订正 → `236BC5247FA3AFE1809799CF4CAE7FD53B5ACAD34140D112F940F84E4D91F393`／`31397` B）**；本条**实测读数**（`cargo 1.93.1`／`rustc 1.93.1`，各 `exit 0`，等级 = 可复现）**仍是本文件自己的证据**，不因订正而升级为他处证据） ⇒ 本单**按实测**报（§7 `I-7`；★ 该差异**只影响前提陈述**，不影响任何判据）。

- **副本**：`%TEMP%\sf89copy`（`robocopy /E /XJ /XD target`；`ROBOCOPY_EXIT=1` ＝ 有复制项）⇒ 副本源面 = **`50` 文件／`337249` B**（与 §2 只读根**逐位一致**；★ `target/` **未**复制）。
- **禁用面声明（逐字）**：★ **未写 `starforge`（含 `target/`）任何字节**；★ **未跑 `starforge` 自带 `target/` 内的任何 `exe`**；★ 全部构建产物落 `%TEMP%\sf89copy\target\`（仓外）。

| # | 命令（副本内，`cwd = %TEMP%\sf89copy`） | 退出码 | 逐字读数 |
|---|---|---|---|
| `V-1` | `cargo check --offline -p starforge-core` | **`0`** | `Finished \`dev\` profile [optimized + debuginfo] target(s) in 7.25s` |
| `V-2` | `cargo test --offline -p starforge-core --lib` | **`0`** | `test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s` |
| `V-3` | `cargo check --offline --workspace` | **`0`** | `Finished \`dev\` profile [optimized + debuginfo] target(s) in 1m 07s`（墙钟 `67.4` s；★ 日志含 `Checking starforge-world`／`Checking starforge-player`／`Checking starforge`） |

- **如实二分（逐字）**：**① 副本内可跑** ⇒ 已给逐字读数（上表）⇒ ★ **`88-…md §9` 的 `U-1`（「`starforge` 现在能否编译」）在 _副本_ 面上 _部分闭合_**（等级 = **可复现**：同命令重跑即得）；★ **仍不算 `pass`**，理由三条：**（a）** 副本 ≠ 原目录（虽**逐文件哈希相同**，但 `target/` 未复制、构建脚本/工具链环境可能不同）；**（b）** 读数绑定 `starforge` 自带依赖（`bevy = "=0.15.2"`；`Cargo.toml` 锚 `A419B96D…`）⇒ 与**本项目 `0.18.1`** 的**跨版本面完全未测**（§6 `E-4`）；**（c）** 「编译绿」**不构成**「满足需求项」的证据（§1 规则 10）。
- ★ **等级（`P-18`）**：`V-1`~`V-3` = **可复现**（我在副本内实测）；★ **不是**「独立复算」，**不是**「独立重写」；★ 引用时**必须**同时带「**副本内**」与「**离线 `--offline`**」两个限定词。

---

## 6 不可判出口（**逐条**；★ `§6`：**登记 ≠ `pass`**）

> ★ **逐字**：下表**每一条**都是 **`不算 \`pass\``**；★ 它们**不得**被转述为「已降级通过」「已豁免」「已知缺陷可接受」。

| # | 不可判项（缺什么证据） | 归属候选 | 逐字声明 |
|---|---|---|---|
| `E-1` | **目标侧实现不存在**：`88 §4` 各候选的判据**有定义、无实例**（`src/world_assets/**` 等实现侧由另一条线产出；adapter 单未立） | 全部 `12` | **不算 `pass`** |
| `E-2` | **运行级判据**：`E-01-A`~`D`（`N ≥ 1000` 射线表）、`E-02-A`~`C`（`1e4` 坐标表）、`E-03-A`（去重顶点数）、`E-04-A`（零值点表）、`E-05`~`E-11` 的运行读数 | 全部 | **不算 `pass`** |
| `E-3` | **渲染级**：`C-07` 的光照观感／LOD 接缝／顶点色（需运行 ＋ 截图；`starforge` 留档无图像产物） | `C-07` | **不算 `pass`** |
| `E-4` | **跨版本编译**：本项目 `bevy 0.18.1`（本仓 `Cargo.toml` 逐字 `bevy = { version = "0.18", optional = true, default-features = true }`；`client` feature）面**未测** —— §5 的绿是 `0.15.2` | `C-08`／`C-09`／全部搬入项 | **不算 `pass`** |
| `E-5` | **Y 权威唯一**（`C-09 R-4`）：需帧级写入点观测（`KinematicVelocityBased` 的 `Transform` 回写与 `apply_gravity` 直写并存于不同模式） | `C-09` | **不算 `pass`** |
| `E-6` | **`manifest.json` 对照**（`C-08 R-4`）：目标侧 `src/world_assets/manifest.json` **现役不存在**（当时值） | `C-08` | **不算 `pass`** |
| `E-7` | **`D-1`~`D-8` 的「可作门禁」提案落地**：需目标侧实现才可判（`88 §6` 的 `8` 行只在本单 `§3 S-2` 计入规模） | —（规模面） | **不算 `pass`** |
| `E-8` | **`88-…md §9` 的 `U-1`~`U-10` 承接方**：本单只闭合 `U-1` 的**副本面**（§5），其余逐条仍在册 | — | **不算 `pass`** |
| `E-9` | ★ **`88-…md` 现役锚漂移**：其 `§10.2` 登记的读件锚 = `5A71FB00…`／`76353` B（**当时值**），现役 = `C297EC89…`／`76487` B（**＋ `134` B**）⇒ 成因**未鉴定**，需 `captain` 处置（重钉或另单） | —（输入面） | **不算 `pass`** |
| `E-10` | **物理路线裁定**（是否引入 `bevy_rapier3d`）：`85-…md §3 D-12` 逐字「本项目的物理路线本报告不作断言」（**阅读级**）⇒ 裁定权不在本单 | `C-09` | **不算 `pass`** |
| `E-11` | **`85-…md` 的档位**：一律 **阅读级 · 当时形态 · 非要求** ⇒ **不得**升级为运行级／编译级（`P-18`） | 全部 | **不算 `pass`** |
| `E-12` | **「可复用／已复用」工程结论**：本单**不给**（判决归 `captain`／主上） | 全部 | **不算 `pass`** |
| `E-13` | **`C-04 R-3`**（与列采样器同零集）：本项目列采样器不存在 ⇒ 无对照对象 | `C-04` | **不算 `pass`** |
| `E-14` | **`C-02 R-5`**（破坏路径 `触窗清空集 = ∅`）：`starforge` 无破坏路径实例 | `C-02` | **不算 `pass`** |

---

## 7 信息项（★ **不构成判据**，`§6`：信息项 ≠ 门禁）

| # | 信息项（口径必写；★ 全部标**当时值**＝ §2 的 `T_a`／`T_b`） |
|---|---|
| `I-1` | ★ **`88-…md` 锚漂移**（与 `E-9` 同源）：`§10.2` 登记 `5A71FB005726DDF5EF71C4262D5DF914BAA3BFE5DE1C425E36F8BC013DAD3698`／`76353` B vs 现役 `C297EC899A0ACD9B792EF782D93C65C74A26B6F09B09658B53C4AE73ED552E0A`／`76487` B；★ **结构未变**（现役：`553` 行（LF）／`11` 个 `## `／`20` 个 `### `／候选节 `12`／`§6` 对撞行 `8`／`§3` 条款 `22`）⇒ ★ 本单的**判定面复算不受影响**；★ **不指控任何写者**（成因未鉴定） |
| `I-2` | `88-…md` 的收工锚另一项 `checks-88/复用需求面.check.js` = `88396280D109A0A109CD5576780BA7BDC9F06E0CD36A079ED425BFDBAE7C7742`／`14709` B（本单复算**逐位相符**） |
| `I-3` | `C-02 R-3` 的**性质注记**：区块原点进入采样路径的形态是「**坐标基准**」（`world_origin_vec3()` 作为采样点世界坐标原点），**不是**「语义读区块状态」⇒ 判定按逐字**不满足**，但性质在此登记，供裁定者区分 |
| `I-4` | **文档/代码 `>`／`≥` 口径不一**（`C-04 R-4` 旁证）：`noise.rs` 注释逐字 `密度 > 0 → 固体（地形）`、`marching_cubes.rs` 注释逐字 `密度 > 0 = 固体内部`，而代码过零判定用 `density >= 0.0`、MC 分类用 `val < surface_level`（等价于 `≥` 为实体）⇒ ★ **同一原语上 `>` 与 `≥` 混用**（D-2 的实害形态之一） |
| `I-5` | `atomic|par_iter|rayon` 在**全仓**命中 **`10`** 行，**全部落在 `Cargo.lock`**（口径 = 命中行数）⇒ `.rs` 源面 = **`0`**；★ 引用「无 `atomic`」时**必须**带「源面」限定，否则口径混读（`P-19`） |
| `I-6` | `MAX_CHUNKS_PER_FRAME` **同名两值**（`chunk_gen.rs` = `4`；`vegetation.rs` = `2`）⇒ 口径唯一性**风险**（需改造前统一并登记） |
| `I-7` | ★ **沙箱前提更正**：本单实测 `cargo`／`rustc` **可跑**（`V-1`~`V-3`）⇒ 「成员侧沙箱禁 `rustc`」的**当时说法**在**本成员本会话**下不成立；★ 该更正**不改变**任何判据，只改前提陈述 |
| `I-8` | `CLAIM` 的计数口径含**注释/文档行**（例：`Collider::trimesh` = `2` 含实现与文档各一）⇒ ★ 引用时必须带「**命中行数**」原词；★ 本单对**判定性**证据另附**逐字源码行引用**（见 §4 各节） |
| `I-9` | `88-…md §2.2` 的 `X-1`~`X-4`（计数口径不闭合）本单处置见 §8 |
| `I-10` | `85-…md §0.1` 的行数三口径互不相等（`88 §1.3` 已登记）⇒ 本单**不引用**其行数 |

---

## 8 与 `88-…md` 的 `X-1`~`X-4`（计数口径不闭合）的**处置关系**

| # | `88-…md` 的登记 | 本单处置（★ 只作**登记／引用**，**不改** `88-…md` 任何字节） |
|---|---|---|
| `X-1` | 「**可直接复用** = `1` 项」与其 `§2` 档位定义**不闭合**（口径差异 = 整件可搬的函数数 vs 含数据/范式的条款数） | ★ **本单判定面给出实害证据**：`88 §2` 标「可直接复用」的两项 —— `C-01`（`R-3` **不满足**）与 `C-08`（`R-2` **不满足**）—— 在**需求项**层面**各有一条不满足** ⇒ ★ **「可直接复用（阅读级）」≠「满足本项目需求项」**（`P-18`：不得跨级引用）；★ 该结论**不构成**对 `85-…md` 的缺陷指控（其档位 = **阅读级 · 当时形态 · 非要求**） |
| `X-2` | 「仅可借鉴」`2` 项 vs `§4②` 的 `8` 条（计数对象不同） | ★ **不在本单判定面内**（`88 §2.3` 已登记不混入候选）⇒ 本单**不判**（出口 `E-7`／`E-8`）；★ 要借鉴 ⇒ 须另立**新 `task id`** |
| `X-3` | 「不可判」`2` 项 vs `§5` 的 `14` 条 `Un-n`（计数对象不同） | ★ 本单在 §6 采用 `88-…md §9` 的 `10` 条出口 ＋ 本节 `E-1`~`E-14`（**更宽不更窄**）；★ `85-…md §5` 的 `14` 条 `Un-n` 逐条**不在本单判定面内**（出口 `E-8`） |
| `X-4` | 四档之和 `12＋11＋1＋2＋2 = 28`（**档位块数**）自洽 | ★ 本单**不重算**档位块（口径 = 板块条数，**不在本单判定面**）；★ 本单复算的是**判据面**（`§3 S-1`~`S-4`：`12`／`8`／`20`／`22`）⇒ 两者**计数对象不同，不得混读**（`P-19`） |

★ **逐字**：`X-1`~`X-4` **一律作信息项**（`88 §2.2` 自己的定性）⇒ 本单**不据此**下任何缺陷判定，**也不**把它们读成 `pass`（§6）。

---

## 9 常设检查件（`docs/audit/checks-89/复用需求到代码.check.js`；断言式 ＋ `--control`）

| 命令（逐字） | 语义 | 期望 |
|---|---|---|
| `node docs/audit/checks-89/复用需求到代码.check.js` | **主判据**：① 复算 `88-…md` 判定面规模（`12`／`8`／`20`／`22`）；② 审 `89-…md` 的 `12` 候选节 ＋ 判定原词三选一 ＋ 每候选 `≥1` 条 `CLAIM`；③ 逐条重算 `48` 条 `CLAIM` 读数；④ 逐条重算 `25` 条 `ANCHOR` | 干净态 ⇒ **`exit 0`**；打印**判定面规模** ＋ `CLAIM`/`ANCHOR` 规模 ＋ 逐项失败点名 |
| `node docs/audit/checks-89/复用需求到代码.check.js --control` | **可失败对照 `5` 臂**（★ **全部在内存副本上做、不写盘**） | `C1`（删 `89` 一整个候选节）／`C2`（删 `88` 一整个候选节 `4.2`）／`C3`（**内存变异候选实现**：`gathering.rs` 的 `Some(if tmin < 0.0 { tmax } else { tmin })` → `Some(tmin)` ⇒ `C-01/EQ_BRANCH` 判据必须变红）／`C4`（改 `89` 一条 `ANCHOR` 的 `SHA256` 末位）**必红且点名** ＋ `C5`（未变异控制组）**必绿 `exit 0`** ⇒ 本命令 `exit 0`；任一臂不达预期 ⇒ `exit 5` |
| `node docs/audit/checks-89/复用需求到代码.check.js --measure` | 只印**工具侧实测**（`CLAIM_SPECS` 读数 ＋ 锚候选 ＋ 源面规模）；★ **不是判据**（便于粘贴与复核） | `exit 0` |

**退出码语义（逐字，不得混读）**：`0` = 断言全成立；`2` = **响亮失败**（判定面规模 `0`／被检文件缺）；`3` = 结构失败（候选节不足／缺判定原词／缺 `CLAIM`／`88-…md` 规模 `<` 预注册）；`4` = 登记不符（`CLAIM` ≠ 实测 ／ `ANCHOR` ≠ 现役 ／ 锚数不足）；`5` = **对照臂未达预期**。★ **读 `exit` 不能代替读逐项分解**。★ **优先级口径**：`2 > 3 > 4`。

**已知边界（`P-24` 附款体例：逐字声明适用范围）**：

1. **只读** `89-…md`／`88-…md` ＋ `starforge`（只读）＋ 本仓只读载体 ⇒ **不读自身源码当判定面**（无自指面）；
2. **不跑 `cargo`**（编译级读数只在 §5 正文，且绑定**副本**前提）；
3. **不判**「能否复用」（`E-12`）；
4. **不校验** `88-…md` 各候选的 `10` 栏标记完备性（那是 `checks-88` 的判定面）；
5. **不校验** `85-…md` 的档位（阅读级输入）；
6. ★ **`ANCHOR` 是**当时值**断言**：`starforge` 或 `88-…md` **被写** ⇒ 本门禁**响亮变红**（这是**设计**，不是缺陷）；要恢复绿 ⇒ 重钉锚并**可见变更**；
7. ★ `--measure` 的输出**不得**当判据（`§6`：信息项 ≠ 门禁）。

### 9.1 本单**当场读数**（命令逐字 ＋ 退出码；★ 口径 = 本单写完之后重跑的现役件）

- **主判据**：`node docs/audit/checks-89/复用需求到代码.check.js` ⇒ **`exit 0`**；stdout 逐字含：`\`88-…md\` 判定面复算（口径 = 可判定单元数） = 20（候选节 12 ＋ §6 对撞行 8）／预注册 20；§3 共同条款 22／预注册 22`、`\`89-…md\` 候选节 = 12／预注册 12｜\`CLAIM\`（登记 vs 工具规格） = 48／48｜\`ANCHOR\` = 25／下限 19`、`「不算 \`pass\`」出现次数 = 16（口径 = 出现次数）`、`判定 = PASS`。
- **可失败对照**：`node docs/audit/checks-89/复用需求到代码.check.js --control` ⇒ **`exit 0`**；`5` 臂逐字：`C1` = `exit 3`（点名 `\`89-…md\` 候选节 11 < 预注册 12；消失候选 = 4.2(C-02 ChunkCoord)` ＋ `无 \`CLAIM\` 证据行的候选 1 个：4.2`）、`C2` = `exit 3`（点名 `\`88-…md\` 判定面 19 < 预注册 20`）、`C3` = `exit 4`（**内存变异候选实现**后点名 `\`CLAIM C-01/EQ_BRANCH\` 读数 1 ≠ 实测 0`；★ `内存变异成功 = true；未写盘`）、`C4` = `exit 4`（点名 `\`ANCHOR Cargo.toml\` 现役 …B04F ≠ 登记 …B040`）、`C5` = `exit 0`（控制组）⇒ `不符预期 = 0（口径 = 臂数）`。
- **`--measure`（信息项）**：`node docs/audit/checks-89/复用需求到代码.check.js --measure` ⇒ **`exit 0`**；逐字含 `源面文件数 = 50／源面字节 = 337249（口径 = 文件个数／字节求和；已排除 target/）`＋ `48` 条 `CLAIM` 实测 ＋ 锚候选清单。
- ★ **等级（`P-18`）**：以上 = **本单当场实测**，等级 = **可复现**（同命令重跑即得）；★ **不是**「独立复算」，**更不是**「独立重写」—— ★ 复算 `88-…md` 判定面规模的那部分**是本工具自写解析器**，但**它复算的是 `88-…md` 的完备性**（这一点是**独立重写**等级）；`CLAIM`／`ANCHOR` 的重算是**同库函数重跑**（`可复现`）。
- ★ **判定面限定（逐字）**：本门禁**只**覆盖 `89-…md` 的结构完备性 ＋ `48` 条 `CLAIM` ＋ `25` 条 `ANCHOR` ＋ `88-…md` 的规模复算；★ **不覆盖**：`starforge` 的**行为**（运行级）、`88-…md` 各候选的 `10` 栏标记完备性、`85-…md` 档位、任何渲染结果（§6 `E-2`／`E-3`）。

---

## 10 判定与停止声明

- **判定（逐字）**：本单对 `88-…md §2` 的 **`12` 个候选（`C-01`~`C-12`）** 逐条按 `§4` 的需求项判定，**判定面规模复算 = `20`（`12 ＋ 8`）／共同条款 `22`**（`§3`，**独立复算**）；**需求项总计 `53` 条**：**`满足需求项` `17`** ／ **`不满足` `28`** ／ **`不可判` `8`**（口径 = 需求项条数；逐候选计数见 `§4`）；★ **候选级判定**：**`不满足` `12` 条**（`满足需求项` `0`／`不可判` `0`）—— ★ **逐字**：这是**候选级「最严优先」**的读数，**不构成**「可否复用」的工程结论（`E-12`），**也不构成**对 `85-…md` 档位的指控（`E-11`）。
- **本单自报的判据缺陷／口径边界（`§11.17` 体例）**：① `I-1`（`88-…md` 锚漂移 ⇒ 本单 ANCHOR 用**现役值**，漂移登记入 `E-9`）；② `I-8`（`CLAIM` 读数含注释行 ⇒ 必定性证据另附逐字源码引用）；③ `I-5`（`atomic` 的仓级 `10` 命中全在 `Cargo.lock` ⇒ 必须带「源面」限定，否则口径混读）。
- **写入面**（⊆ `inScope`）：`docs/audit/89-starforge复用-需求到代码验证.md`（本文件，**新增**）｜`docs/audit/checks-89/复用需求到代码.check.js`（**新增**）。
- **未写（逐字）**：`starforge/**`（**零字节**，含 `target/`；只读操作 = `fs.existsSync`／`Get-ChildItem`／`Get-FileHash`／`rg -c`／`read`）｜`src/**`｜`docs/design/**`｜`okf/**`｜`docs/audit/85-starforge可复用板块鉴定.md`｜`docs/audit/88-starforge复用-需求与判定面.md`｜`docs/audit/05-*`；**未写任何实现／adapter 代码**；**未跑 `starforge` 的 `exe`**（★ `cargo` 只在 `%TEMP%` 副本内跑，见 §5）。
- **★ 逐字停止声明**：「**已停止编辑 `docs/audit/89-starforge复用-需求到代码验证.md` 与 `docs/audit/checks-89/复用需求到代码.check.js`**」（窗口内任何人再写 ⇒ 该轮 `verdict` 作废重跑，`P-14①`；后续改动须持**新 `task id`**，`P-14②`）。
- **待裁定（本单只登记、不擅自改）**：① `E-9`／`I-1` 的 `88-…md` 锚漂移处置（重钉锚 或 另立更正单）；② `E-10` 的物理路线裁定（是否引入 `bevy_rapier3d`）；③ `I-6` 的同名常量两值统一；④ `C-01` 的 adapter 落地单（★ 主上硬前置：**未过本验证前不得进入本项目**）。
