# `tools/galaxy-db-gen/` —— `data/星域.db` 的**建库源**（★ `t243`／T-28 `N6b`）

> **治的缺口**：全库**没有**任何建库脚本（`rg -c 'CREATE TABLE' src/server/star_region_db.rs` = **0 命中行**），
> `data/星域.db` 不存在 ⇒ 探索链路在真实环境下 100% 不可达，且失败被静默降级为「空缓存 + 服务正常启动」。
> 本目录补上**唯一的建库源**：**seed 确定性、可复现**的生成器 ＋ **可响亮失败**的独立核对 ＋ 带 `SHA256` 的 manifest。
> **零新依赖**：只用 node 内置 `fs`/`path`/`crypto`/`child_process` ＋ 本机 `sqlite3.exe` ＋（核对用）本机 `python`(`tomllib`)。

## 一、命令（三条都可直接跑）

```powershell
node tools/galaxy-db-gen/gen.js             # 建库 ＋ 写 manifest（种子 20260913，版本 t243-T1）
node tools/galaxy-db-gen/gen.js --repro     # 连跑两轮 ⇒ data/星域.db 的 SHA256 必须逐位相同（两轮墙钟必须不同）
node tools/galaxy-db-gen/gen.js --control   # 判别力对照：种子 +1 ⇒ 摘要必须变（末了恢复规范态）
node tools/galaxy-db-gen/verify.js          # 独立核对（sqlite3 只读 ＋ Python tomllib）
node tools/galaxy-db-gen/verify.js --control# 判别力对照：删列／删行／坏字面值／坏哈希 ⇒ 必须各自红（只在副本上动刀）
```

退出码：`0` = 成功／对照全符预期；`3` = **响亮失败**；`1` = 用法错。

## 二、列契约**从代码派生**，不手抄（`P-19`）

`contract.js` 读 `src/server/star_region_db.rs`，逐表取两件事：

1. **列名与顺序** ← `连接.prepare("SELECT … FROM <表>")` 的列表（逐字）；
2. **类型与可空性** ← 同函数里 `let <名>: <T> = 行.get(<i>)` 的 `T`（下标 `i` 决定它对应第几列）。

映射：`u32/u64/i32/i64 → INTEGER`；`f32/f64 → REAL`；`String → TEXT`；`Option<T>` ⇒ **可空**，内层同上。
**主键 = 该表 SELECT 的第 1 列**。解析结果**必须恰为 9 张表、49 列**，否则**响亮失败**（`P-23`：判定面规模必须被断言）。

## 三、可复现口径（与 `wrsk/model-preview/repro.js` 同源）

* 产物（`.db` / `.manifest.json`）**不含任何运行态字段**（无时刻、无耗时、无绝对路径）；`种子 = 20260913`、`版本 = t243-T1` 是**固定常量**；
* DDL 与 `INSERT` 顺序固定、随机数来自**确定性 PRNG**（mulberry32）⇒ **同一种子 ⇒ 字节逐位相同**（`--repro` 实证）；
* 各表行数是**经 `sqlite3` 实读**的 `COUNT(*)`（不采信内存里的计划值）；
* ★ **改种子 ⇒ 摘要必变**（`--control` 实证）⇒ 该判据**非恒真**。

## 四、★ 两条本机环境坑（**都是实跑出来的**，`AGENTS.md §1` 同族）

1. **含中文的 SQL 不能当命令行参数**：参数被本机码页转码 ⇒ 实测 `Error: in prepare, no such table: <乱码>`（退出码非 0）。
   ⇒ **SQL 一律落 `.sql` 文件**再 `.read`（文件字节 UTF-8，CLI 按 UTF-8 解析）。见 `sqlite.js`。
2. ★★ **含中文的库名不能当命令行参数**：CLI 会把 `data/星域.db` 写成**字面 `U+FFFD×4 + .db`** 的**另一个文件**
   （实测：`data/` 出现该乱码名文件 290816 B，而 `Test-Path 'data/星域.db'` = `False`；node 的 fs 与 CLI **各看一个文件**）。
   ⇒ **建库**：先建到 **ASCII 临时名**，再用 **node 的 fs** 改名到中文目标；**查询**：对真实文件建 **ASCII 硬链接别名**（同 inode、不复制）。

> 附一条 **SQLite 语义事实（实测）**：`INTEGER PRIMARY KEY` 是 rowid 的别名 ⇒ `PRAGMA table_info.notnull` 对**主键列报 0**
> （即使语义上非空）⇒ 核对脚本**不把主键列纳入可空性比对**，只断言「它就是主键」（否则会把**正确的库**判红 —— 那是判据错，不是产物错）。

## 五、核对脚本 `verify.js` 的判据（判定面规模**必报**，`P-23`）

| 编号 | 判据 |
|---|---|
| `V-1` | 实际表集合**恰为** 9 张（多一张/少一张都红） |
| `V-2` | 逐表**列名与顺序**与代码派生契约**逐列一致** |
| `V-3` | 逐表**声明类型**（`PRAGMA table_info.type`）类型类一致（INTEGER/REAL/TEXT） |
| `V-4` | **非主键列**可空性一致 ＋ **主键列** == 契约第 1 列 |
| `V-5`／`V-5b` | 逐表行数 == manifest；MVP 硬要求（星域 1／星球 2／大陆 2／格子 8192／能耗 7） |
| `V-6` | **引用抽查** 10 条（LEFT JOIN 孤儿数必须为 0） |
| `V-7` | 字面值集合：地形/事件类型 ⊆ 代码枚举（地形表须**覆盖全部 7 种**） |
| `V-8` | 格子坐标 ∈ [0,64)²、`(大陆id,x,y)` 全局唯一、行数 = Σ大陆面积 |
| `V-9` | TOML 单元格用 **Python `tomllib`**（独立于 Rust `toml` crate 的实现）解析 ＋ **形状**符合 serde 结构 |
| `V-10` | manifest 自洽：`SHA256`／字节数／种子与版本／逐表列数 |

`verify.js` 的契约解析是**独立实现**（按 `加载<表>表` **函数块**切分），与 `contract.js`（整文件扫 SELECT 字面）**不同路径** ⇒ 两者一致才有意义。

## 六、边界（**未做／未验证**，不得被读强）

1. ★ **Rust 侧 `toml::from_str` 的反序列化未验证**：本单**未跑 `cargo`**（成员沙箱禁 `rustc`）⇒ 只证明了「Python `tomllib` 能解析且形状符合 serde 结构」，
   **不等于**「Rust `toml` crate 一定能反序列化成 `触发条件`／`对话条目`／`后续效果`」。⇒ 需主线跑一次编译环 ＋ 启动日志（看 `解析…失败` warn）才算闭环。
2. **`事件.事件类型` 只用到 2 类**（拾取／遭遇战），另 2 类（剧情节点／补给站）**本 MVP 未用**；`格子.初始迷雾` **全为 1**（揭开 3×3 由运行期逻辑做）。
3. **`事件链节点.节点id` 取全局主键**：MVP 只有 1 条链 ⇒ 无冲突；多条链若各自从 1 编号会撞主键（**留待规格裁定**）。
4. **`格子` 无体素/群系列**：`大陆.生态系统预留` 存了 biome 键（`temperate`／`volcanic`），格子级群系**无处安放**（既有 schema 事实）。
5. **未改任何 Rust**：`星域缓存::加载` 的「库不存在 ⇒ 静默空缓存」语义**仍在**（`src/**` 不在本单 `inScope`）。

## 七、产物与锚

| 产物 | 口径 |
|---|---|
| `data/星域.db` | 9 表；1 星域／2 星球／2 大陆（各 64×64）／**8192** 格／7 行能耗表／1 事件链／2 事件／2 事件链节点／2 剧情节点 |
| `data/星域.db.manifest.json` | 种子 ＋ 版本 ＋ 各表行数 ＋ 数据库 `SHA256`／字节 ＋ 逐表列数 ＋ 口径自述 |

【`M-12` 窗口性承诺（逐字）】「**在 `t243` 窗口内我只写 `tools/galaxy-db-gen/` 与 `data/星域.db`／`data/星域.db.manifest.json`；不写任何其它文件。**」
【逐字停止声明】「**我已停止编辑 `tools/galaxy-db-gen/` 与 `data/星域.db*` 之外的文件。**」
