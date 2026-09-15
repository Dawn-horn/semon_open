# 「把 WRSK 无缝宇宙迁移到 Bevy 技术栈」可行性评估

> 审计编号前缀：`BEVY-`
> 对象：项目 B「WRSK / STARFORGE」（Three.js r128 网页体素游戏，`wrsk/`）→ 项目 A「Semon / 星域探索」（Rust + Bevy 0.18.1，根目录）
> 方法：**只读**审计。用 `read` / `grep` / `glob` 与只读 PowerShell 统计采样；**未执行** `cargo build` / `cargo test` / `cargo check`（遵守项目铁律，见 §5-R1 与附录 B），**未修改任何既有文件**，本文件为唯一新建文件。
> 事实基线：本报告实际 `read` 了三份上游产出 —— `docs/audit/01-wrsk-assets.md`（495 行）、`docs/audit/01-semon-world.md`（516 行）、`docs/audit/01-semon-engine.md`（686 行）。第一轮测绘事实被引用时**均重新复核**；复核结果与上游不一致处，在正文中显式标注（见 §1.1、§3.1、§8 的「复核修正」条目）。
> 排除项：`wrsk/js/three.min.js`、`GLTFLoader.js`、`SVGLoader.js` 内部实现（第三方库）；`wrsk/js/models.js`（11 MB）仅读头部与 grep 采样，**未整体读取**。
> 行号约定：正文中 `文件:行号` 均指当前工作区实际行号，可直接 `read` 复核。附录 A 给出可复现的取证命令。

---

## 0. 结论速览

| # | 结论 | 强度 |
|---|---|---|
| 1 | **可行，但不是「迁移」而是「用 Rust 重写一遍」**：第一方 JS 13,436 行中，引擎强耦合、必须逐逻辑重设计的约 **10,514 行（78%）**；真正能「离线转资产 / 半自动移植」的只有约 1,060 行（纹理与静态数据） | 确定 |
| 2 | **成本量级：43–62 人周（≈0.86–1.24 人年）**做完整等价；**10–14.5 人周**做单星球可玩闭环；**18–26 人周**做「单星球观感等价」。不确定度 ±50% | 估计 |
| 3 | **最重的三张牌，按风险排序**：① 自研着色器（9 处，无机械等价物）② 权威/网络模型不可调和（Semon 是 1 请求=1 格，WRSK 是客户端实时模拟）③ 「5 个独立 WebGLRenderer 混排 DOM 面板」→ Bevy 单窗口单设备 | 确定 |
| 4 | **Bevy 0.18.1 的引擎能力不是瓶颈**：`default-features = true` 已展开 `2d + 3d + ui`，`bevy_pbr` / `bevy_gltf` / `bevy_render` / `bevy_asset` / `bevy_core_pipeline` / `bevy_image` / `bevy_mesh` / `bevy_light` 全部启用（`bevy-0.18.1/Cargo.toml:2432-2436,2314-2352,2414-2425`）。**不需要新增任何渲染/资产 crate** | 确定 |
| 5 | **迁移真正需要的五个新能力里，三个项目里已经有等价物**：并行（`rayon` 已是直接依赖）、持久化（`serde`/`bincode`/`rusqlite`/`toml` 已在）、程序化贴图（`image 0.25.10` 已在 `Cargo.lock`）。真正「缺」的只有**体素网格化**与**噪声**，而这两者在 WRSK 里本来都是自写代码（`world.js:8-35`、`world.js:568-573`），**可以零新 crate 直译** | 确定 |
| 6 | **一条硬性资产约束**：`bevy_gltf 0.18.1` **不支持** `KHR_draco_mesh_compression` / `EXT_meshopt_compression` / `KHR_texture_basisu` / `EXT_texture_webp` / `KHR_mesh_quantization`（`bevy_gltf-0.18.1/src/lib.rs:104,105,121,123,124,125`）。想用压缩扩展给 3 张 2048² 贴图瘦身的路线**被引擎堵死** | 确定 |
| 7 | **`models.js` 的 11 MB 不是迁移成本**：全文 24 行、99.993% 是 base64、其中 76.4% 是三张 2048² PNG。它是**可离线加工的数据文件**，不是要移植的代码 | 确定 |
| 8 | **上游 01-semon-engine.md §11 有一处结论需更正**：它称「HDR 图像加载 feature 未开，不在默认集合」。实测 `common_api`（`bevy-0.18.1/Cargo.toml:2414-2425`）**显式包含 `hdr` 与 `png`**，而 `common_api` 由 `ui_api` → `ui` → `default` 必然带入。HDR 是**已启用**的 | 确定 |
| 9 | **前置门禁（最重要）**：`docs/architecture/构建环境.md:17-21` 记录 `cargo build` 因 `build.rs` 的 windres 预处理失败而**当前失败**，并称升级 Bevy 0.18.1 后「客户端代码从未成功编译过」；同一文档 `:3` 与 `:392` 又称「已修复 / `cargo build` 0 error」。**在未确认可编译基线之前启动 3D 迁移，风险不可估** | 确定（文档自相矛盾，本会话无法用编译验证，见 §5-R1） |
| 10 | **方向级冲突已存在于书面决策中**：`okf/系统架构/开发方向决策记录.md:45` 定调「当前技术栈更适合轻量 UI 和简单 2D 表现」，`:59` 暂缓「建设整颗星球」，`:63` 暂缓「大规模多人同图探索」；`README.md` 全文 **0 处**提及 `wrsk` / `Three.js` / `3D` / `体素`（实测） | 确定 |

**一句话结论**：把 WRSK 搬到 Bevy，**技术上没有引擎级障碍，成本上是一次 40 人周量级的重写，决策上是一次方向级变更**。建议走「独立 Bevy 原型 crate → 单星球体素闭环」的最小实验路径（§6 路径 A），并把「资产与静态数据离线转出」（路径 C）当作它的第 0 阶段——后者本身零渲染风险，且与任何既有决策都不冲突。

---

## 1. 体量估算

### 1.1 第一方 JS 的 LOC 与分布（实测复核）

统计口径：`wrsk/js/` 下排除 `three.min.js` / `GLTFLoader.js` / `SVGLoader.js` / `models.js` 后的 13 个文件。

| 文件 | 行数 | 字节 | 角色 | 模块级导出 |
|---|---:|---:|---|---|
| `main.js` | 3,841 | 188,184 | 唯一状态机 + 无缝交接 + 存档 + 飞船/星系/云/天穹驱动 | `Game`（:7） |
| `space.js` | 2,495 | 124,574 | 星系生成 / 星球 LOD / 球面映射 / 空间站 / 星图 / 离屏肖像 | `Space`（:7） |
| `ui.js` | 1,561 | 72,530 | 全部面板与 HUD（含星系图 3D 视图） | `UI`（:7） |
| `factory.js` | 1,110 | 48,367 | 机器 / 传送带 / 配方 / 电力 / 物品流 | `Factory`（:8） |
| `player.js` | 992 | 39,854 | FPS 控制器 / 挖掘建造 / 工具 / 危害 | `Player`（:7） |
| `world.js` | 962 | 42,923 | 体素区块生成 / 网格化 / 流式加载 / RLE 存档 / Perlin | `World`（:37） |
| `textures.js` | 607 | 27,501 | 程序化像素图集 + 物品图标 | `Tex`（:17）、`Icons`（:418） |
| `station.js` | 424 | 19,245 | 站内行动 / 访客船 | `Station`（:10） |
| `creatures.js` | 377 | 15,207 | 16 种生态动物 + 外部精模映射 | `Creatures`（:7） |
| `data.js` | 360 | 37,247 | **17 张静态数据表** | 见 §1.2 |
| `net.js` | 313 | 11,822 | WebSocket 联机中继（客户端侧） | `Net`（:8） |
| `audio.js` | 293 | 16,435 | 程序化音效/BGM 合成 | `Sound`（:7） |
| `modellib.js` | 101 | 3,975 | 唯一 GLB 消费封装 | `ModelLib`（:8） |
| **合计** | **13,436** | **647,864** | | **13 个模块对象** |

**复核修正（口径）**：上游第一轮测绘记为 **13,449 行**，本次 `ReadAllLines` 计数为 **13,436 行**，差 13 = 文件数，成因是「文件以换行结尾」时按换行符计数会多 1 行/文件。两者不冲突，本报告统一用 `ReadAllLines`（13,436）。
上游记 `world.js` 963 行、`textures.js` 608 行、`player.js` 993 行，本次分别 962 / 607 / 992，同一成因。

**体量对照（易被忽略的数字）**：

| 项 | 字节 | 备注 |
|---|---:|---|
| 第一方 JS 13 文件 | 647,864 | 真正要重写的「代码」 |
| 第三方库 3 文件 | 764,639 | `three.min.js` 603,445 + `GLTFLoader.js` 96,550 + `SVGLoader.js` 64,644，**全部丢弃** |
| `models.js` | 11,053,643 | 数据文件，非代码（§1.3） |
| `index.html` | 19,580（384 行） | 18 个面板区，可当 UI 需求清单 |
| `css/style.css` | 39,771（518 行） | 395 规则块 / 206 id + 371 class / 13 keyframes，**只能重写** |

即：**去掉第三方库与 `models.js` 后，WRSK 的"代码"总共只有 0.62 MiB**。这是一个好消息——真正的成本不在「读懂的代码太多」，而在「引擎语义要整段重写」。

**工程形态（对迁移有利）**：`wrsk/` 下**没有 `package.json`、没有任何构建步骤**（实测），全部模块是浏览器全局 `<script>` 顺序加载的 IIFE，模块边界就是 13 个 const 对象。这意味着**依赖图是扁平的、可枚举的**，Rust 侧可以按模块一对一建文件：

```
13 个模块对象：Game / World / Space / Player / Factory / Station / UI / Sound / Tex / Icons / ModelLib / Net / Creatures
```

**跨模块耦合矩阵（实测计数，`(?<![A-Za-z_$.])Xxx\.` 口径）**：

| 文件 | `THREE.` | `World.` | `Factory.` | `Space.` | `Player.` | `Game.` | `UI.` | `Sound.` | `Tex.` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `main.js` | **242** | **95** | 25 | **171** | **145** | 0 | **127** | **107** | 2 |
| `space.js` | **227** | **0** | 0 | 0 | 12 | 8 | 6 | 20 | 5 |
| `ui.js` | 45 | 1 | 7 | 1 | 51 | 47 | 0 | 48 | 0 |
| `factory.js` | 111 | 16 | 0 | 0 | 3 | 0 | 0 | 0 | 17 |
| `world.js` | 28 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 5 |
| `player.js` | 99 | 14 | 2 | 0 | 0 | 8 | 11 | 24 | 3 |
| `textures.js` | 7 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 10 |
| `station.js` | 12 | 0 | 0 | 22 | 30 | 2 | 20 | 25 | 0 |
| `audio.js` | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| `creatures.js` | 33 | 6 | 0 | 0 | 2 | 0 | 0 | 1 | 0 |
| `net.js` | 15 | 6 | 9 | 5 | 3 | 23 | 0 | 0 | 0 |
| `modellib.js` | 13 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| `data.js` | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |

**三个可直接用于排期的读数**：

1. **`world.js` 与 `audio.js` 是零耦合孤岛**（对其它模块 0 引用）→ 这两个模块可以**独立开工、独立验收**，是原型期最安全的第一批。
2. **`space.js` 是"第二座孤岛"**：对 `World.` 引用 **0**、对 `BLOCKS.` 引用 **0**（复核确认），只通过 12 处 `Player.` / 8 处 `Game.` 与外界接触 → 它几乎是一个自包含的渲染子系统，可独立重写。
   > 复核：上游说「`space.js` 对 `World.`/`BLOCKS.` 引用 0」。朴素正则 `World\.` 会误命中 `dirWorld.`（`space.js:122` 出现 5 次），真正模块引用确为 **0**；`BLOCKS.` 亦为 **0**。上游结论成立。
3. **`main.js` 是唯一的中枢与瓶颈**：242 处 `THREE.` + 127 处 `UI.` + 145 处 `Player.` + 171 处 `Space.` + 95 处 `World.`。它同时承担状态机、页面装配、存档、跨模块胶水 → **迁移时它是最后一个能搬的模块，也是进度唯一的关键路径**。

### 1.2 静态数据面：13 个模块 + 17 张表

`data.js` 的**全部顶层声明（实测 17 个）**：

| # | 表 | 行 | 规模 | 迁移方式 |
|---:|---|---:|---|---|
| 1 | `BLOCKS` | 10 | 51 项 | → RON / Rust 常量 |
| 2 | `BLOCK_BY_ID` | 65 | 派生索引（id→key） | → Rust `HashMap`/`Vec` 索引，可由 1 生成 |
| 3 | `ITEMS` | 70 | 42 项 | → RON |
| 4 | `RECIPES` | 122 | 34 项 | → RON |
| 5 | `RECIPE_BY_ID` | 164 | 派生索引 | → 由 4 生成 |
| 6 | `FUEL_VALUE` | 167 | 燃料热值表 | → RON |
| 7 | `TECH` | 171 | 13 项 | → RON |
| 8 | `BIOMES` | 189 | **16 项**（复核确认） | → RON |
| 9 | `CREATURE_TYPES` | 220 | 4 项（crab/strider/blob/drone 体型） | → RON |
| 10 | `TRADE_GOODS` | 245 | **23 项**（单个字符串数组，`data.js:245`） | → `[&str; 23]` |
| 11 | `STATION_BLUEPRINTS` | 246 | 4 项 | → RON |
| 12 | `QUESTS` | 255 | **21 项**（`id: '` 命中 21；另有 6 处嵌套 `id:`） | → RON |
| 13 | `DEFAULT_PLANETS` | 294 | 默认行星表 | → RON |
| 14 | `DEFAULT_STATION` | 301 | 默认站 | → RON |
| 15 | `HOME_GALAXY_SEED` | 304 | 常量 | → const |
| 16 | `GALAXY_PREFIX` | 312 | 星系名前缀 | → const |
| 17 | `GALAXY_SUFFIX` | 313 | 星系名后缀 | → const |

**复核修正（补充）**：上游第一轮测绘列出 7 张静态表（BLOCKS/ITEMS/RECIPES/TECH/QUESTS/BIOMES/TRADE_GOODS），**实际顶层声明有 17 个**——多出的 10 个中，`BLOCK_BY_ID`/`RECIPE_BY_ID` 是派生索引（可生成），其余 8 个（`FUEL_VALUE`/`CREATURE_TYPES`/`STATION_BLUEPRINTS`/`DEFAULT_PLANETS`/`DEFAULT_STATION`/`HOME_GALAXY_SEED`/`GALAXY_PREFIX`/`GALAXY_SUFFIX`）是**真实存在的独立数据面**，迁移时必须一并搬走，否则新游戏初始化与星系命名会缺失。
另：上游称「无 `PLANET_TYPES` 表」成立——行星类型由 `data.js` 的 `BIOMES` 16 项承担，星系由 `generateGalaxy(seed)` 程序化生成。

**结论**：数据面工作量被低估过。它不是「7 张表」，而是 **17 个顶层声明 + 13 个模块对象**。好处是转换可脚本化（JS 字面量 → RON/JSON 的结构差异很小，`data.js` 只有 4 个 `function`、4 个 `if`，**零引擎依赖、零 THREE 引用**）。

### 1.3 `models.js`（11 MB）的性质对迁移成本的影响

| 事实 | 实测值 | 证据 |
|---|---|---|
| 文件大小 / 行数 | 11,053,643 B / **24 行** | 文件属性 + `read` |
| 顶层声明 | **1 个**：`const MODELS_B64 = {` | `models.js:9` |
| 顶层键 | **7 个**（键名 1 行 + base64 1 行交替） | `models.js:10,12,14,16,18,20,22` |
| 结构开销（注释/键名/逗号/换行） | **747 B** ⇒ **99.993% 是数据** | 计算 |
| 解码后 GLB 总量 | 8,289,664 B | 上游实测（本次未重复解码 base64 正文） |
| 其中三张 2048² PNG | **6,335,860 B = 全部 GLB 字节的 76.4%**，解码后约 **48 MB RGBA 显存** | 上游实测 |
| 这三个模型服务的几何量 | 13,570 三角面（三船合计）；`ship_dispatcher` 仅 **748 面**配 2,329,866 B 贴图 | 上游实测 |
| 40 条动画 + 3 个蒙皮 | 随 GLB 分发、解析、**从不上播**（`modellib.js:31-38` 把 `SkinnedMesh` 拍平成静态网格；全项目 `AnimationMixer`/`clipAction`/`gltf.animations` **0 引用**） | 上游实测，本次复核 `AnimationMixer` 全一方 JS **0 命中** |
| 全项目是否引用它 | 是：`modellib.js:23` 探测 `typeof MODELS_B64`，`index.html:351-352` 以 `<script>` 同步加载 → **首屏同步解析 10.5 MB base64 + 7.9 MB GLB** | 上游实测 |

**对迁移成本的影响（三条，方向各不相同）**：

1. **不构成代码迁移成本**：`models.js` 是纯 `DATA` 表（0 函数 / 0 分支 / 0 表达式），Rust 侧**一行都不用翻译**。它的正确处置是：写一个一次性离线脚本把 7 个 base64 还原成 `assets/models/*.glb`，然后 `models.js` 消失。这属于「可离线转资产」类别，估算 0.5 人日。
2. **但它决定了资产管线的形态**（这才是成本所在）：
   - Bevy 侧用 `bevy_gltf` 直接加载 `.glb`，`KHR_materials_unlit`（`ship` 用的）**官方支持**（`bevy_gltf-0.18.1/src/lib.rs:113`、`src/mod.rs:1391` `unlit: material.unlit()`）→ 无需改模型。
   - 必须用一个 Rust 「normalize 系统」复刻 `modellib.get()` 的 5 步语义：最长边等比缩放（`modellib.js:84/93` `s = size / t.maxDim`）、`yaw`（`:88`）、贴地对齐（`:92` `ground === false ? -c.y : -t.box.min.y`）、居中、生态染色 `m.color.lerp(tint, 0.55)`（`:78`，**硬编码 0.55**）。估 1 人日。
   - **不要照搬**它手工做的颜色空间转换：`MeshStandardMaterial → MeshLambertMaterial` + `convertLinearToSRGB()`（`modellib.js:62-72`）+ 强制 `map.encoding = LinearEncoding`（`:73-76`）。这是 Three.js **r128** 时代的 sRGB 手工管理残留（r128 尚未有现代色彩管理），Bevy 由渲染管线代管 → 照搬会二次转换。
3. **它带来一个必须先拍板的取舍**：40 条动画 + 3 个蒙皮（`crab` 10 / `strider` 26 / `blob` 4）当前是「付了 1.34 MB GLB（1.87 MB base64）的下载与解析成本却从不上播」。迁移时二选一：
   - **剥离**：还原 `.glb` 时去掉动画/skin → 体积再降（`strider` 的 JSON chunk 有 238,808 B 几乎全是动画元数据），成本 **0**；
   - **启用**：需要在 Bevy 里接 `AnimationPlayer` + `AnimationGraph` 并重做生物状态机（当前生物只有「平移 + 整体朝向」动画，见 `creatures.js`），成本 **中**，且这 40 条 clip 是全项目唯一的骨骼动画素材。
   → 建议按「剥离」进 MVP，把「启用」作为独立决策项（§7-D5）。

**另有一个仓库卫生问题会被迁移放大**：`wrsk.rar` 7.33 MiB（同一份 `wrsk/` 树的归档副本，时间戳晚于所有源文件）、`wrsk/game.html`（与 `index.html` 字节相同的孤儿副本）、`assets/fonts/HarmonyOS_SansSC_Semibold.ttf`（8.02 MiB 全仓零引用的重复字体）。这三项合计约 **15.4 MiB** 的死重，迁移时**不应**带进 Rust 仓库（上游 `ASSET-06/07/08` 已详述）。

### 1.4 Rust 重写的人周量级区间

**口径声明（重要）**：
- 1 人周 = 5 工作日；区间为**量级估计，不是实测**，不确定度 **±50%**。
- 依据 = §1.1 的 LOC / 耦合计数 + §2 逐 API 的映射难度判定；**未做任何原型编码或编译验证**，因此不含「编译期 API 摩擦」这一项实际开销（本项目该开销可能很大，见 §5-R1）。
- 折算生产率：13,436 ÷ (43…62) ≈ **217–312 等效 JS 行 / 人周**。对一个「语言不同 + 引擎不同 + 并发模型不同（rAF 回调 → ECS 系统）」的重写，这个速率是偏保守的合理值。
- 多人并行按 **×0.6–0.75** 折算（集成成本），即 43–62 人周在 3 人小队下约需 **19–31 周**日历时间。

#### A. 「必须重写」——引擎强耦合，需逐逻辑重新设计（合计 ≈ 31–43.5 人周）

| 模块 | LOC | 人周 | 重写难点的具体依据 |
|---|---:|---:|---|
| `main.js` 的非 UI 部分 | ~3,240 | **10–14** | 唯一状态机（9 个赋值态，`state = '…'`）+ 入星/出星无缝交接（继承位置/完整姿态含滚转/速度/当地时间）+ 存档/读档 + 飞船档案与仓库 + 云层/天穹/昼夜驱动。耦合面最大：242 `THREE.` / 171 `Space.` / 145 `Player.` / 127 `UI.` / 95 `World.` / 25 `Factory.` |
| `space.js` | 2,495 | **8–12** | 星系程序化生成 + 行星 LOD 立方体球面四叉树（`space.js:230-308`）+ `buildLodTile` 手工网格（`:184-229`）+ 球面↔体素映射 + 81 零件空间站 + 3 处自研 shader + 离屏肖像烘焙（`:947-990`）+ 星图。227 处 `THREE.` |
| `factory.js` | 1,110 | **3–4** | 机器状态机（6 个 `switch`）+ 传送带可视化（`factory.js:247-323`）+ 34 条配方的输入输出 + 全局标量电力 + 物品流。111 处 `THREE.` |
| `player.js` | 992 | **2.5–3.5** | FPS 控制器与碰撞（`player.js:149-175` 自写 AABB + 体素查询）+ DDA 挖掘/建造 + 工具/射线（`:480/741/924`）+ 危害系统 |
| `world.js` | 962 | **3–4** | 区块生成（16×16×64 = 16,384 格，`world.js:38-39`）+ 逐格逐面网格化（`:568-573/584-588`）+ 远景模拟地形（`:797-811`）+ 流式加载与卸载 + RLE 稀疏存档（`:907-913`）+ 自写 Perlin（`:8-35`）+ 6 盏区块灯池（`:923-929`） |
| `creatures.js` | 377 | **1.5–2** | 16 种生态动物 + 3 个 GLB 原型映射（`creatures.js:14-18`）+ SVG 村民模板（`:71-133`） |
| `station.js` | 424 | **1.5–2** | 站内行动 + 访客 NPC 舰 + 交易交互 + 停机坪逻辑 |
| `net.js` | 313 | **1–2** | WebSocket 中继语义**不能照搬**（见 §4-1/4-4），需重新选型；但消息面很小（`blk`/`mac`/`pos`/`init`/`need-init` 等，`net.js:112-119`） |

#### B. 「必须重写」——UI（与引擎无关，但只能重写，合计 ≈ 6.5–10 人周）

| 项 | 规模 | 人周 | 依据 |
|---|---:|---:|---|
| `ui.js` | 1,561 行 | **4–6** | 76 处 `$('id')`、51 处 `innerHTML`、46 处 `classList`、48 处 `Sound.`；含**星系图 3D 视图**（`ui.js:1150-1400`，独立 renderer） |
| `main.js` 的 UI 部分 | ~600 行（DOM 触点行 301 为**下界**） | **1.5–2** | 139 处 `$('id')`、13 处 `innerHTML`、73 处 `classList`、18 处 `addEventListener` |
| `index.html`（18 面板区，384 行）+ `css/style.css`（518 行 / 395 规则块 / 206 id + 371 class / 13 keyframes） | 902 行 | **1–2** | 信息架构可直接作为**需求清单**；CSS 无 `url()`、无 `@font-face` → **零资产可搬**，纯视觉规范 |

> 全项目 DOM 触点合计（实测）：`$('id')` **215**、`document.` **184**、`innerHTML` **64**、`classList` **128**、`addEventListener` **24**。其中 `ui.js` + `main.js` 占 `$()` 的 100%（76+139）、`innerHTML` 的 100%（51+13）。**UI 重写不存在「移植」选项。**
> 上游 `ASSET-10` 的判定（「只能重写，无法移植」）成立，本报告补充：可复用的既有资产是 `docs/design/ak-flat-ui-spec.md`（31,092 B）与 `docs/design/phase5-overlay规格.md`（44,415 B）等扁平化 UI 规格，**建议映射到该设计系统而非照抄 CSS**。

#### C. 「可离线转资产 / 可半自动移植」（合计 ≈ 3.5–6.3 人周）

真正能从 JS 里「自动/半自动」拿出来的只有这一档。判据：这些模块**不含引擎行为语义**，只含确定性数据或确定性绘制。

| 项 | 依据 | 手段 | 人周 |
|---|---|---|---:|
| `textures.js` 59 个 16×16 tile + 42 个 32×32 图标 | `textures.js:7-15` `mulberry32` 是**确定性 PRNG**，逐 tile 用 `seed = i*7919+13` 播种；图集是单张 256×256 canvas（`:18-20,380`） | 用 headless 浏览器/node-canvas **跑一次** → 导出 `atlas.png` + `{name→index}` RON + 图标图集 PNG；Rust 侧只移植 `uvRect()`（`:407-411`，含 `v = 1 - (row+1)/COLS` 翻转约定）。**不需要重写 59 个绘制函数** | **0.5–1** |
| `data.js` 17 个顶层表 | `data.js` 只有 4 个 `function`、4 个 `if`、0 处 `THREE.` | 脚本化字面量转换 → RON / Rust 常量 | **0.5–1** |
| 7 个 GLB（含瘦身） | `models.js:9-24` | 离线 base64→`.glb`；三张 2048² 贴图降到 256²–512²；按决策剥离动画 | **1–1.5** |
| SVG→挤出 5 源 / 63 path | `creatures.js:71-133`、`factory.js:589-635`、`player.js:227-290`、`space.js:669-720`、`space.js:2084-2121` | 离线烘焙 glTF（staff 需 5 个配色变体，`STAFF_DEFS` 见 `space.js:722-733`）；**必须同时搬走 `fill` 颜色 → {深度, Z 偏移, 材质类型} 三张表** | **1–2** |
| 空间站 81 个声明式零件 / 43 个 `sym:1` 镜像 | `space.js:618-667` | **本次迁移最大红利**：已是数据（`g/p/s/r/m/sym` 六字段）→ 转 RON + ~30 行生成器 | **0.3–0.5** |
| `LATHE_PROFILES` 5 条剖面 | `space.js:636-649` | 纯数值（`'x,y x,y …'`），Rust 手写 lathe（绕 Y 生成三角带，~40 行）。**不要引入 SVG 库**——注释自称「SVG 剖面」但格式不是 SVG 语法（`space.js:635`） | **0.2** |

#### D. 「接口不变可直译」（≈ 1.5–2.5 人周）

| 项 | 依据 | 人周 |
|---|---|---:|
| `audio.js` → `fundsp` | 42 个单发音效 + 5 个循环 + 4 个氛围音阶，全部 WebAudio 程序化合成，**0 音频文件**。全项目 `Sound.*` 调用点 **217 处**（`main.js` 107 / `ui.js` 48 / `station.js` 25 / `player.js` 24 / `space.js` 20 / `creatures.js` 1）。项目 A 已有既有约定（`src/client/audio.rs` + `fundsp 0.14` 已是直接依赖，`Cargo.toml:53`） | **1.5–2.5** |

> **性价比最高的一项**：只要保持 `play(name)` 接口与 42 个名字不变，**217 个调用点在 Rust 侧几乎零改动**（仅 `Sound.` → 一个 Resource）。**不建议**改成预渲染音频文件——会丢失 `engine.set('speed', v)`（把速度映射到滤波截止与振荡器频率）与 `visitorWhoosh/Land/Lift/enemyShoot/hullHit` 的距离衰减参数化。

#### 汇总三级量级

| 档次 | 范围 | 人周 | 说明 |
|---|---|---:|---|
| **MVP 档** | 单星球可玩闭环：`world.js` + `player.js` + 相机/输入/主循环/最小 HUD + 本地存档 + 图集烘焙 | **10–14.5** | 能回答「Bevy 上体素手感如何」 |
| **单星球等价档** | 上述 + `space.js` 的星球 LOD/大气/天穹部分 + 纹理全量 + 生物 + 存档完整 | **18–26** | 能回答「观感能否对齐 WRSK」 |
| **完整等价档** | A+B+C+D 全部（含太空、空间站、星图、UI 全量、联机、音频） | **43–62** | ≈ **0.86–1.24 人年** |

**明确的不确定性来源**（按影响从大到小）：
1. **编译期 API 摩擦未计入**。项目 A 当前可能连 0.18.1 基线都未编译成功（§5-R1），若属实，实际成本会显著上浮。
2. **自研 shader 的 WGSL 重写与视觉对齐**（§2 第 3/11 行）没有可类比的历史数据；但它是「一次不成功就要反复调」的典型，±100% 波动可能都在这 9 处里。
3. **`main.js` 的拆分边界靠估**。本报告用「DOM 触点行数」把 `main.js` 切成 UI ~600 行 / 非 UI ~3,240 行，这是**下界口径**（DOM 触点行 ≠ UI 代码行），真实 UI 占比可能更高 → 结果是把成本从 B 档挪到 A 档，总量不变。
4. **多人并行效率系数（0.6–0.75）** 是经验值，本项目无历史多人数据。

---

## 2. 技术映射表（Three.js **r128** → Bevy 0.18.1）

> `three.min.js` 的 `REVISION` 实测为 **`"128"`**（`three.min.js` 内 `const e="128"` 且 `REVISION=e`）→ **r128**，2021 年版本，早于 Three.js 的现代色彩管理（r152+）。这一点直接影响若干行的「坑」判定。
> 「调用点」列给出实测计数与代表性行号，可直接 `read` 复核。

| # | Three.js r128 API | 调用点（实测） | Bevy 0.18.1 对应物 | 可行性 | 备注 / 坑 |
|---|---|---|---|---|---|
| 1 | `new THREE.BufferGeometry()` + `setAttribute('position'\|'normal'\|'uv'\|'color')` + `setIndex` | **手工网格 11 处**：`world.js:568-573`（区块 solid）、`:584-588`（水面）、`:797-811`（远景地形）、`space.js:222-225`（LOD tile）、`space.js:1767-1778`（星空）、`space.js:1915-1917`（行星环）、`main.js:308-315`、`main.js:3034-3035`（曲速尘埃）、`ui.js:1184-1185`、`ui.js:1233-1234`、`ui.js:1263` | `Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::…)` + `insert_attribute(Mesh::ATTRIBUTE_POSITION/NORMAL/UV_0/COLOR, …)` + `insert_indices(Indices::U32(…))` | **直接对应** | ① Bevy 需显式声明 topology 与 asset usage；② 索引必须给 `u16`/`u32`（three 会自动挑）；③ **无自动法线/UV**，`:801-803` 的 `nor` 数组逻辑与本项目 `compute_normals` 都要自己搬或自己算；④ 每帧重建区块网格必须走 `Assets<Mesh>::insert`（有锁 + GPU 上传），**没有 three 那种"直接改 attribute 数组"的廉价路径** → 这是 §5-R2 性能风险的技术根因 |
| 2 | `MeshLambertMaterial`（**71**）/ `MeshBasicMaterial`（**46**）；`MeshStandardMaterial` **0** | 几乎全部 mesh；`world.js:102-103`（`solidMat`/`waterMat`）、`space.js:167`（`lodMat`）、`main.js:178`（天穹）、`main.js:207`（云团） | `StandardMaterial`（字段实测：`bevy_pbr-0.18.1/src/pbr_material.rs:43` `base_color`、`:142` `perceptual_roughness`、`:153` `metallic`、`:192` `reflectance`、`:674` `unlit`、`:682` `alpha_mode`、`:647` `double_sided`、`:668` `cull_mode`、`:787` `uv_transform`） | **直接对应，但有渲染差异** | ① Bevy **没有 Lambert 材质**。Lambert = 纯漫反射；`StandardMaterial` 是能量守恒 PBR，即使 `roughness=1.0` 仍有镜面项 → 需把 `reflectance` 调低并接受观感差异，或自研 `Material` 扩展（新增工作量）；② `MeshBasicMaterial` → `unlit: true`（`pbr_material.rs:674`），语义精确对应；③ `vertexColors`（**6** 处，如 `space.js:167`）→ Bevy 在 mesh 含 `ATTRIBUTE_COLOR` 时自动乘 `base_color`，无需开关；④ `transparent`(**68**)/`depthWrite`(**39**)/`side:`(**20**) → `alpha_mode` / **（Bevy 无 `depth_write` 直控，须靠 `AlphaMode` + 透明排序策略）** / `double_sided`+`cull_mode` |
| 3 | `ShaderMaterial`（**3**）+ `onBeforeCompile`（**6**，含 `customProgramCacheKey` 2 处） | **自研 shader 共 9 处**：`main.js:152-177`（参数化天穹：米氏前向散射 + 晨昏染色 + 地平线带 + 高空渐入太空黑）、`space.js:1712`、`space.js:1838`（全息扫描壳）、`world.js:82-101`（`applyCurve`：顶点球面曲率下压 + 扫描脉冲波前 + 全息网格）、`world.js:816-817`、`space.js:168-175`（LOD 块沿径向下沉 = 皮肤挖空）、`space.js:1805`；`customProgramCacheKey`：`world.js:100`、`space.js:175` | 自研：`impl Material` + `#[derive(AsBindGroup)]` + `MaterialPlugin`；顶点/片元全写 **WGSL** | **需自研（本次最重的一张牌）** | ① **Bevy 没有 three 的「字符串替换内置 shader chunk」机制**：`world.js:94-98` 的 `replace('#include <common>', …)` / `replace('#include <begin_vertex>', …)` / `replace('#include <fog_fragment>', …)` **无任何等价物**，必须把顶点位移与边缘淡出整段写进自己的 WGSL 材质；② 好消息：这些 GLSL 片段本体都很小（`world.js:93-99`、`space.js:171-173` 各 3–9 行），语义清晰、常量明确，可逐行翻译；③ `customProgramCacheKey` 概念消失（Bevy 材质实例 ≈ 管线变体）；④ three 的**全局共享 uniform 对象**模式（`world.js:71-74` 的 `curveU`/`scanPU` 被所有地形材质共享）→ Bevy 需改为 Resource/Component 注入；⑤ 依赖 three 内置 chunk 的「软」行为（如 `#include <fog_fragment>` 之后追加）在自研材质里**必须自己实现雾**（Bevy 的 `DistanceFog` 是相机级，材质级雾效开关需自研） |
| 4 | `CanvasTexture`（**20**）+ `document.createElement('canvas')` 程序化绘制 | `textures.js:19-20,380`（256² 图集）、`space.js:37-107`（太阳表面/日冕）、`space.js:566-599`（星系精灵）、`space.js:751-757`（终端行情大屏）、`space.js:1666-1684`（云壳）、`main.js:235-266`、`main.js:1929`、`main.js:2286`、`main.js:2459-2463`、`player.js:105/216-223/410-412`、`ui.js:1025-1055`、`net.js:202-206`、`factory.js:925-927` | `Image`（`bevy_image`，`ImageSampler::nearest()` 见 `bevy_image-0.18.1/src/image.rs:635`）+ 手写像素写入；**或**离线烘焙 PNG 后 `asset_server.load` | **可离线转资产（推荐），运行时程序化生成则需自研** | ① Bevy **无 canvas 2D API**：`fillRect`/`arc`/`lineTo`/`getImageData` 全部要手写像素循环；② 但 WRSK 的图集是**确定性 PRNG 驱动**（`textures.js:7-15` `mulberry32`），**一次离线烘焙 = 运行时逐像素一致**，所以最优解是烘焙而非重写；③ `NearestFilter + generateMipmaps:false`（`textures.js:381-383`）必须映到 `ImageSampler::nearest()`，否则像素风糊掉；④ 按需重复平铺 `tileTexture(name, rx, ry)`（`:387-398`，用 `RepeatWrapping` + `repeat.set(rx,ry)`）→ `StandardMaterial::uv_transform`（`pbr_material.rs:787`），**不需要为每种重复度另切纹理**；⑤ 注意 `space.js:751-757` 的滚动行情大屏靠每帧 `texture.needsUpdate = true`（CPU→GPU 上传），Bevy 侧应改为 `Image` 定向更新或直接用 UI 文本 |
| 5 | `THREE.Sprite`（**63**）/ `SpriteMaterial`（**19**） | 全部在 **3D 场景**内作公告板：`main.js:326/349/352`（恒星日冕）、`space.js:598`（星系精灵）、`space.js:1788/1792`（太阳辉光）、`space.js:2166/2173`（天体光晕）、`ui.js:1194/1201/1205/1215/1237/1241/1268`（星图）、`net.js:206`（玩家名牌）、`player.js:314/352`（枪口/命中辉光）、`factory.js:1037`（传送带上的物品） | **Bevy 没有 3D 公告板原语**。`Sprite` 组件是 **2D-only**（配 2D 相机）。3D 场景需：四边形 `Mesh3d` + 每帧朝向相机的自定义系统，或 quad + billboard 顶点位移的自研材质 | **需自研** | 19 处 `SpriteMaterial` 普遍带 `transparent: true, depthWrite: false, fog: false`（`space.js:598/1788` 等）→ Bevy 需 `AlphaMode::Blend` + **逐材质关闭雾效**（`DistanceFog` 是相机级组件，材质级开关要自研）。估 ~80 行公告板系统 + 每类 sprite 一个材质 |
| 6 | `THREE.Group` 层级（**65**）+ `.add()`（**316**） | `world.js:921` 世界组、`space.js:943` 站体组、`modellib.js:85-95` 的 `wrap→pivot→inner` 三层、`main.js` 各处页面装配 | `ChildOf(entity)`（`bevy_ecs-0.18.1/src/hierarchy.rs:110`）+ `Children`（`:155`）；`commands.spawn((…, ChildOf(parent)))` | **直接对应** | ① **0.18 的 API 名是 `ChildOf`**（不是旧版 `Parent`），照抄老教程会编译失败；② `group.remove(x)`（`world.js:940`）、`group.clear()`（`world.js:943`、`factory.js:1094`）→ `despawn()` / `remove_children`/迭代 despawn；③ 局部/全局变换 = `Transform`/`GlobalTransform`，语义与 three 的 `position/rotation/scale` 一致；④ **欧拉角序是已知易错点**：three 的 `setFromEuler` 默认 `XYZ`（内旋），glam 的 `EulerRot::XYZ` 是外旋 → 涉及 `main.js:2519` 附近的 `_mQ.setFromEuler(...)` 与多处 `rotation.set(...)`（`space.js:660`）时**必须逐处核对**，否则空间站镜像零件的旋转会歪 |
| 7 | `World.raycast`（**自研 DDA**，`world.js:874`；调用 `player.js:480/741/924`）+ `THREE.Raycaster`（**2**：`ui.js:1308` 星系图拾取、`main.js:2519` 地图 hover） | `world.js:874` `function raycast(origin, dir, maxDist = 6)` | 体素 DDA：**需自研**（Bevy 无内置世界射线；`bevy_picking` 是实体/UI 拾取，不含体素网格）；UI/实体拾取：`bevy_picking`（`picking` feature 已由 `default` 启用，`DefaultPickingPlugins` 已注册） | **一半直接对应，一半需自研** | **有利事实**：地形拾取本来**就不是** three 的 `Raycaster`，而是 `world.js` 里的手写 DDA → 这是**可直接译为 Rust 的引擎无关算法**（约 100 行），不受引擎差异影响。真正要换掉的只有 UI 星系图拾取（`ui.js:1308`）与地图 hover（`main.js:2519`），这两处可直接用 `bevy_picking` |
| 8 | `GLTFLoader`（3 处：`modellib.js:23,28`、`index.html:351-352`） | 7 个内嵌 GLB | `AssetServer::load("models/x.glb")` + `SceneRoot(handle)` + `GltfAssetLabel::Scene(0)`；`KHR_materials_unlit` **官方支持**（`bevy_gltf-0.18.1/src/lib.rs:113`，`src/mod.rs:1391`） | **直接对应** | ① **前置工程缺口**：Semon 全库当前 **`asset_server.load` 0 命中**（上游 `SEMON-E-05`），`assets/` 下只有 1 份死字体 + 1 个 `_deprecated/neon_border.wgsl` → 必须先建资产目录与加载管线；② `modellib.get()` 的 5 步归一化（§1.3）要用一个 Rust 系统复刻；③ **不要照搬** r128 的手工 sRGB 转换（`modellib.js:62-76`） |
| 9 | `SVGLoader.parse` + `createShapes` + `ExtrudeGeometry`（5 源 / 63 path） | `creatures.js:71-133`（16 path）、`factory.js:589-635`（7）、`player.js:227-290`（13）、`space.js:669-720`（16）、`space.js:2084-2121`（11） | **无内置 SVG**。(a) **离线烘焙 `.glb` + `bevy_gltf`**（推荐）；(b) 新增 `lyon`（`lyon_svg` + `lyon_tessellation` + `lyon_path`）+ 手写沿 Z 挤出 | **可离线转资产 / 需自研** | ① 这 5 类物件是**静态的**（仅整体上下浮动/旋转），离线烘焙视觉等价性最高、代码量最小；② **必须一起搬走两张语义表**：`fill` 颜色→深度（`creatures.js:108-111`、`player.js:265`）、`fill` 颜色→Z 偏移与发光（`creatures.js:113`、`space.js:707`、`space.js:2106`、`player.js:263`）。**颜色即 schema**，只搬几何会丢侧面厚度与「眼睛只在前脸」的正面性；③ `wrap.scale.set(s, -s, s)` 的负 Y（`creatures.js:128`、`factory.js:631`、`player.js:281`、`space.js:715`、`space.js:2114`）会翻转绕序 → 需 `cull_mode: None`（`pbr_material.rs:668`）或预镜像顶点；④ 比例常数是魔法数：staff `0.0176`（`space.js:714`）、villager `0.0172`（`creatures.js:114`）、garage `0.034`（`space.js:2113`）、tool `0.0052`（`player.js:280`）；⑤ `staffSVG(c)` 是参数化的（8 个颜色字段，`STAFF_DEFS` 5 套配色 `space.js:722-733`）→ 烘 5 个变体或保留参数化 |
| 10 | `PointLight`（**6**）/ `DirectionalLight`（**6**）/ `AmbientLight`（**5**）/ `HemisphereLight`（**1**） | `world.js:926` 区块灯池（`new THREE.PointLight(0xffd9a0, 0, 11, 2)`，6 盏，`world.js:923-929`）、`space.js:955-956`、`main.js:1936-1938`、`main.js:2450-2451`、`space.js:2166` | `PointLight` / `DirectionalLight` / `AmbientLight`（**0.18 是相机上的 Component**，`bevy_light-0.18.1/src/ambient_light.rs:12`，带 `#[require(Camera)]`，用于覆盖全局 `GlobalAmbientLight` Resource）；`HemisphereLight` 无对应 | **基本直接对应** | ① `AmbientLight` 在 0.18 的定位是「挂在相机上、覆盖全局默认」→ **照抄旧教程 `insert_resource(AmbientLight{..})` 会失效**；② 区块灯池（6 盏，distance 11 / decay 2）在 Bevy 的 clustered forward 下有每视图灯数上限，大量点光会引发重新分簇 → 建议改为**把光照烘焙进方块顶点色**或 emissive，而不是一个灯一个实体；③ 阴影参数（`space.js:963-968` 的 `shadow.mapSize(1024)` 与正交范围 `±210`）→ `DirectionalLightShadowMap` / `CascadeShadowConfig`；④ `HemisphereLight`(1 处) 需用两盏方向光或自研近似 |
| 11 | `THREE.Fog`（**2**）+ 自研天穹 `ShaderMaterial`（`main.js:152-177`，`side: BackSide, depthWrite:false, fog:false`，球体 `SphereGeometry(870, 32, 20)`，`main.js:178`） | `main.js` 天穹；`space.js` / `main.js` 场景雾 | 雾：`DistanceFog` 组件 + `FogFalloff`（`bevy_pbr-0.18.1/src/fog.rs:52/99`）；天穹：见备注 | **雾：直接对应；天穹：需自研** | ① WRSK 的天空**不是 skybox**，而是**参数化大气 shader**（`main.js:159-173`：`mix(uHorizon,uZenith,pow(h,0.48))` + 米氏前向散射 `pow(s,6.0)*0.26` + 晨昏系数 `1-|uSunDir.y|*3.2` + 霞光染色 + 高空 `*= 1-uSpace` 渐入太空黑），且与昼夜 `dayTime`、升空进度联动（uniform `uDay`/`uSpace`，`main.js:149-151`）。Bevy 有 `Skybox`（`bevy_core_pipeline-0.18.1/src/mod.rs:86`，立方体贴图）但那是**静态环境贴图**，套上去会直接丢失这层表现 → **应走自研材质**（其 GLSL 只有 ~15 行，翻译成本低，但需要挂到球体并接昼夜参数） |
| 12 | `WebGLRenderTarget`（**1**：`space.js:951`，256×256，站体伪 3D 肖像，含真实投影阴影与观察者视角取景，`space.js:947-990`） | `space.js:947-990` | `Camera` 的 `RenderTarget::Image(ImageRenderTarget { … })`（`bevy_camera-0.18.1/src/camera.rs:813/817`）+ 一次性离屏渲染；产物作为 UI `ImageNode` 或 sprite 贴图 | **直接对应** | ① 该次烘焙**临时开启阴影并重编译站体材质**（`space.js:962-973`：`renderer.shadowMap.enabled = true` + 逐 mesh `material.needsUpdate = true`），Bevy 侧需第二套 `RenderLayers` + 独立光照，渲染完停用；② Bevy 需显式管理「只渲一次」（否则每帧都渲）；③ 这条**比 three 更干净**——three 要手工保存/恢复 render target 与清屏色（`space.js:980-984`），Bevy 天然多相机 |

### 2.1 补充映射行（不属任务点名，但直接影响成本）

| # | API | 调用点 | Bevy 对应物 | 可行性 | 备注 |
|---|---|---|---|---|---|
| 13 | `InstancedMesh`（**1**） | `main.js:205-212`（70 团地面云 → `items` 展开后 ~200+ 实例；`inst.frustumCulled = false`） | `Mesh3d` + `InstanceMaterialData`（bevy_pbr 的自定义实例化，需自研 `Material` 扩展）或每实例实体 | **需自研** | 地形/云/传送带物品都适合实例化。注意 `EXT_mesh_gpu_instancing` glTF 扩展 Bevy **不支持**（`bevy_gltf-0.18.1/src/lib.rs:124`），但这里不是 glTF，是代码实例化 |
| 14 | `THREE.Points` / `PointsMaterial`（**14 / 4**） | `ui.js:1186`、`space.js:1779`（星场，`vertexColors`）、`main.js:316`（夜空星）、`main.js:3036-3037`（曲速尘埃，带自维护的寿命数组 `main.js:3038-3039`） | `PrimitiveTopology::PointList` 的 `Mesh3d`，或实例化 billboard quad | **半对应** | Bevy 支持 `PointList`，但**点大小与 `sizeAttenuation:false` 无直接参数**（需自研 shader）；`main.js:3034-3039` 还是**每帧原地改 position 数组**的粒子系统 → 建议统一改为实例化 quad + 一个自研材质 |
| 15 | `LatheGeometry`（**1**）+ `LATHE_PROFILES`（5 条） | `space.js:636-649`（`latheFromProfile`）、`space.js:654-656`（声明式零件的 `lathe` 形状） | 手写 lathe：`Vec<Vec2>` 绕 Y 轴生成三角带（~40 行）；或离线烘焙 | **直接对应（手写）** | 纯数值、无解析器依赖。**不要为它引入 SVG 库**（`space.js:635` 的注释措辞有误导性） |
| 16 | `LineSegments` / `LineBasicMaterial`（**4 / 4**） | `ui.js:1233-1234`（星系连线）、`ui.js:1263`（导航路线）、星系图 | `Mesh3d` + `PrimitiveTopology::LineList`；调试线可用 `Gizmos`（`bevy_gizmos` 已启用） | **直接对应** | 持续存在的线用 `LineList`（`Gizmos` 适合每帧重画的调试内容） |
| 17 | 色彩空间与渲染排序 | `modellib.js:62-76`（`convertLinearToSRGB()` + 强制 `map.encoding = LinearEncoding`）；`transparent` **68** / `depthWrite` **39** / `side:` **20**；`renderOrder`（`main.js:179` `-6`、`main.js:210` `1`） | Bevy 的线性工作空间 + `AlphaMode` + `Camera.order` / `RenderLayers` | **有坑** | ① **r128 的手工 sRGB 管理在 Bevy 里由管线代管 → 照搬会二次转换、颜色变暗**（这正是 `modellib.js:74` 注释里描述的 bug，迁移时会以反方向复现）；② `renderOrder` 无直接对应 → 需用 `RenderLayers`、`Camera.order` 或透明排序策略替代 |

**映射表小结（按可行性分档）**：

| 档位 | 行 | 数量 |
|---|---|---|
| **直接对应** | 1, 6, 8, 10, 12, 15, 16（+2 的部分语义） | 7 |
| **直接对应但有明显渲染差异/坑** | 2, 7（一半）, 11（雾）, 14, 17 | 5 |
| **需自研（无等价物）** | 3（最重）, 5, 7（体素 DDA 可直译，但需自研）, 11（天穹）, 13, 14（部分） | 6 |
| **可离线转资产（推荐）** | 4, 9 | 2 |

---

## 3. Bevy 0.18 能力缺口核实

> 方法：实际读 `Cargo.toml`（项目）、`Cargo.lock`（项目）、`bevy-0.18.1/Cargo.toml`（vendor manifest，本机 registry）与 `bevy_internal-0.18.1/Cargo.toml`。**未运行 cargo**（沙箱拒绝执行 `cargo.exe`/`rustc.exe`，且项目铁律禁止）→ feature 解析结论来自**清单的确定性 feature 代数**，不是 cargo 实际解析输出。

### 3.1 当前工程实际启用了哪些 bevy feature

**入口事实**：
- `Cargo.toml:48`：`bevy = { version = "0.18", optional = true, default-features = true }`
- `Cargo.toml:10`：`client = ["dep:bevy", "dep:bevy_egui", "dep:egui", "dep:fundsp", "dep:bevy_tweening"]`；`default = ["server","client","tls","new-ui"]` → `bevy` 默认随 `client` 启用
- `Cargo.lock:536-537`：解析到 **`bevy 0.18.1`**
- vendor manifest `bevy-0.18.1/Cargo.toml:2432-2436`：`default = ["2d","3d","ui"]`
- `bevy-0.18.1/Cargo.toml:4529-4531`：`[dependencies.bevy_internal] default-features = false` → **只转发 bevy 自己列出的 feature**，`bevy_internal` 的默认集不参与

**展开链（逐条可核）**：

| 层 | 位置 | 内容 |
|---|---|---|
| `default` | `bevy-0.18.1/Cargo.toml:2432-2436` | `2d`, `3d`, `ui` |
| `common_api` | `:2414-2425` | `bevy_animation`, `bevy_camera`, `bevy_color`, `bevy_gizmos`, **`bevy_image`**, **`bevy_mesh`**, `bevy_shader`, `bevy_text`, **`hdr`**, **`png`** |
| `default_app` | `:2437-2446` | `async_executor`, **`bevy_asset`**, `bevy_input_focus`, `bevy_log`, `bevy_state`, `bevy_window`, `custom_cursor`, `reflect_auto_register` |
| `default_platform` | `:2454-2466` | `std`, `bevy_gilrs`, `bevy_winit`, `default_font`, **`multi_threaded`**, `webgl2`, `x11`, `wayland`, `sysinfo_plugin` |
| `3d_api` | `:2331-2341` | `common_api`, **`bevy_light`**, `bevy_mikktspace`, **`ktx2`**, `morph_animation`, `morph`, `smaa_luts`, `tonemapping_luts`, **`zstd_rust`** |
| `3d_bevy_render` | `:2342-2352` | `3d_api`, **`bevy_render`**, **`bevy_core_pipeline`**, `bevy_gizmos_render`, `bevy_anti_alias`, **`bevy_gltf`**, **`bevy_pbr`**, `bevy_post_process`, `gltf_animation` |
| `3d` | `:2322-2330` | `default_app`, `default_platform`, `3d_bevy_render`, `ui`, `scene`, `audio`, `picking` |
| `2d` | `:2301-2309` | `default_app`, `default_platform`, `2d_bevy_render`, `ui`, `scene`, `audio`, `picking` |
| `ui` | `:2570-2578` | `default_app`, `default_platform`, `ui_api`, `ui_bevy_render`, `scene`, `audio`, `picking` |
| `ui_api` | `:2579-2583` | `default_app`, **`common_api`**, `bevy_ui` |
| `audio` | `:2363-2366` | `bevy_audio`, **`vorbis`** |

**结论：迁移所需的渲染与资产能力全部已启用**

| 能力 | 状态 | 证据 |
|---|---|---|
| `bevy_pbr`（PBR 材质、灯光、雾、集群光照） | ✅ 已启用 | `bevy-0.18.1/Cargo.toml:2349` |
| `bevy_gltf`（glTF 加载 + 动画） | ✅ 已启用（+`gltf_animation`） | `:2348`, `:2351` |
| `bevy_render` + `bevy_core_pipeline` + `bevy_post_process` + `bevy_anti_alias` | ✅ 已启用 | `:2344-2347`, `:2350` |
| `bevy_asset`（`AssetServer`） | ✅ 已启用 | `:2439` |
| `bevy_image`（`Image`/`ImageSampler`）+ **`png`** 格式 | ✅ 已启用 | `:2418`, `:2423` |
| **`hdr`** 图像加载 | ✅ **已启用**（见下方复核修正） | `:2422` |
| `ktx2` / `zstd_rust`（KTX2 + zstd 解码） | ✅ 已启用 | `:2335`, `:2340` |
| `bevy_mesh`（手工构建 `Mesh`） | ✅ 已启用 | `:2419` |
| `bevy_light`（`PointLight`/`DirectionalLight`/`AmbientLight`） | ✅ 已启用 | `:2333` |
| `bevy_camera`（含 `RenderTarget::Image`） | ✅ 已启用 | `:2416` |
| `bevy_gizmos` + `bevy_gizmos_render` | ✅ 已启用 | `:2417`, `:2346` |
| `multi_threaded`（Pipelined rendering） | ✅ 已启用 | `:2461` |
| `picking`（`bevy_picking` + `DefaultPickingPlugins`） | ✅ 已启用 | `:2521` 经 `3d`/`2d`/`ui` |
| `morph` + `morph_animation` + `gltf_animation` | ✅ 已启用 | `:2336-2337`, `:2351` |

> **复核修正（对上游 `01-semon-engine.md` §11）**：该报告称「**HDR 图像加载 feature 未开**（`hdr = ["bevy_image/hdr"]`，`bevy_internal-0.18.1/Cargo.toml:254`，不在默认集合）」。实际上该 feature 定义（`bevy-0.18.1/Cargo.toml:2497` `hdr = ["bevy_internal/hdr"]`）**被 `common_api` 显式引用**（`:2422`），而 `common_api` 由 `ui_api`（`:2581`）→ `ui`（`:2573`）→ `default`（`:2435`）**必然带入**。因此 **`hdr` 在默认 feature 集合里，HDR 图像加载是可用的**。上游结论只看了 `bevy_internal` 的默认集，漏掉了 bevy 门面层的 `common_api` 转发链。
> 同理，上游未提到 **`png`**（`:2423`）也在 `common_api` 里 → **PNG 加载开箱可用**，这对本报告的资产方案（§6 路径 C 产出 PNG）是关键前提。

### 3.2 未启用、但迁移可能想要的 feature

| Feature | 定义位置 | 用途 | 本迁移是否需要 |
|---|---|---|---|
| `basis-universal` | `:2367` | `.basis` 压缩纹理 | 可选（若坚持压贴图）。**注意**：即使启用，glTF 的 `KHR_texture_basisu` 扩展仍不支持（§3.4） |
| `wav` | `:2592` | `.wav` 音频解码 | **注意**：默认只启用了 `vorbis`（`:2366`）→ **`.ogg` 可播、`.wav` 不可播**。若把音频改成预渲染文件，必须显式加 `wav` 或统一转 ogg |
| `flac` | `:2488` | FLAC | 否 |
| `jpeg` / `webp` / `gif` / `dds` / `exr` / `zlib` / `zstd_c` | bevy_image features（`bevy_image-0.18.1/Cargo.toml`）+ bevy `:2429,:2485,:2494,:2598,:2600,:2601` | 其它图像格式 | **PNG + KTX2 + HDR 已够**；若要 JPEG 缩略图需加 `jpeg` |
| `meshlet` | `:2507` | 虚拟几何 | 否（体素不用 meshlet） |
| `free_camera` | `:2490` | 内置自由相机控制器 | 可选，但 WRSK 的控制器有自己的手感（`player.js:149-175`）→ 建议自研 |
| `dev`（`bevy_dev_tools` + `file_watcher`） | `:2468-2472` | 屏幕内诊断浮层、资产热重载 | **建议启用**：3D 性能只能人工看帧（`tests/` 无 `.rs`，上游 `SEMON-E-08`）；热重载能在无 `cargo build` 的铁律下极大加速 shader/资产迭代 |
| `experimental_bevy_feathers` / `experimental_bevy_ui_widgets` | `:2479-2483` | 官方 UI 组件库 | 可选（UI 要重写，可评估） |
| `trace_tracy` / `dynamic_linking` / `asset_processor` / `bevy_ci_testing` | `:2565,:2474,:2357` | 性能追踪、动态链接、资产预处理、CI | `dynamic_linking` 可显著缩短链接时间（对编译成本敏感的本项目有价值），但会改变产物形态 |

### 3.3 迁移需新增的 crate 清单（含「Semon 现有依赖是否已有等价物」）

| 需求 | 候选 crate | Semon 现状（实测） | 结论 |
|---|---|---|---|
| **噪声**（Perlin/FBM） | `noise` / `fastnoise-lite` | `Cargo.lock` 中 `noise`/`fastnoise` **各 0 命中**；但 `rand 0.8` 是直接依赖（`Cargo.toml:37`） | **不需要新 crate**。WRSK 的噪声是**自写 20 行 Perlin**（`world.js:8-35`：`perm[512]` + `fade` + `grad2` + `fbm2`），可直译为 Rust（~40 行）。引入 `noise` 反而会得到与 WRSK **不同的地形**，破坏「观感等价」目标 |
| **体素网格化** | `block-mesh` / `fast-surface-nets` / `bevy_voxel_world` | **0 命中**；bevy 无线框/网格化原语 | **建议先自写**。WRSK 的网格化已是自写逐格逐面（`world.js:568-573`），可直译；引入第三方体素 crate 会把「区块尺寸 / LOD / 存档格式 / 光照」全部绑定到别人的抽象上，与既有 962 行世界逻辑正面冲突。后续优化（greedy meshing）在自写路径上可控 |
| **程序化贴图** | `image` + `bevy_image` | **`image 0.25.10` 已在 `Cargo.lock:4021`**（经 bevy 的传递依赖）；`bevy_image` 已由 default feature 启用 | **只需把 `image` 提为直接依赖**（零新解析），或完全走 `bevy_image::Image`。若采用离线烘焙方案，则连这一步都不需要 |
| **并行任务** | `rayon` / `bevy_tasks` | **`rayon = "1.10"` 是直接依赖**（`Cargo.toml:38`，lock 解析 `1.11.0`）；`bevy_tasks` 随 default；`multi_threaded` 已启用 | **已有等价物**（区块生成/网格化可直接用 rayon 或 `bevy_tasks`） |
| **持久化** | `serde` + `bincode` / `rusqlite` / `toml` | **四者全是直接依赖**（`Cargo.toml:18,20,26,28`）；`r2d2`+`r2d2_sqlite` 亦在（`:29-30`） | **已有等价物**。真正的缺口不是库，而是**「谁是真相、存在哪」**（§4-3），以及 WRSK 存档格式的**版本校验缺失**必须补上（§8 BEVY-14） |
| **2D 矢量/挤出**（仅当选「Rust 重写 SVG 管线」） | `lyon`（`lyon_svg`+`lyon_tessellation`+`lyon_path`） | 无 | 推荐离线烘焙 → **不引入** |
| **物理/碰撞** | `avian3d` / `bevy_rapier3d` | `Cargo.lock` 中 `rapier`/`avian` **各 0 命中**；无 `bevy_xpbd` | **不必引入**。WRSK 的玩家碰撞是**自写 AABB + 体素查询**（`player.js:149-175`），DDA 拾取也是自写（`world.js:874`）。引入物理引擎会强制重写「体素步进 / 挖掘判定 / 传送带物品落位 / 落地对齐」全部手感逻辑，是**负收益** |
| **天空/大气** | `bevy_atmosphere` | 无 | **不建议**：WRSK 的大气是手工调出来的参数化 shader（`main.js:159-173`），第三方库给的是物理散射模型，参数对不上 → 自研材质 |
| **存档版本迁移** | 自研（serde + 显式 `version` 字段） | serde 已有 | 自研；必须补 WRSK 缺的版本校验 |

**汇总**：迁移**不需要新增任何渲染/资产/并行/持久化 crate**；唯一可能需要新增的是 `lyon`（若拒绝离线烘焙）——而本报告建议不引入。这是个意外的好消息，意味着 §5-R1（编译成本）的增量主要来自**自研 WGSL 与代码量**，而非依赖膨胀。

### 3.4 glTF 扩展支持硬边界（Bevy 0.18.1 官方支持表）

来源：`bevy_gltf-0.18.1/src/lib.rs:100-127`（官方"Supported KHR Extensions"表）。

| 扩展 | 支持 | 对本迁移的含义 |
|---|:--:|---|
| `KHR_materials_unlit` | ✅ | **`ship` 模型用的就是它**（上游实测 `models.js` 的 `ship` 生成器 `UniGLTF-1.27` 带 `KHR_materials_unlit`）→ 无需改模型，`bevy_gltf` 直接出 `unlit: true`（`src/mod.rs:1391`） |
| `KHR_lights_punctual` | ✅ | 模型自带灯光可直接用（WRSK 的 GLB 无灯光，不影响） |
| `KHR_texture_transform` | ✅ **但仅 `base_color_texture`** | 若有模型用 UV 变换做平铺，只有 base color 那一路生效（已知 upstream issue #15310） |
| `KHR_materials_emissive_strength` / `ior` / `volume` | ✅ | 可用 |
| `KHR_materials_specular` / `transmission` / `anisotropy` / `clearcoat` | ✅ **需额外 feature**（`pbr_specular_textures` / `pbr_transmission_textures` / `pbr_anisotropy_texture` / `pbr_multi_layer_material_textures`，`bevy_gltf-0.18.1/Cargo.toml` 的 `[features]`） | 当前**未启用**；WRSK 的模型不用这些 |
| **`KHR_draco_mesh_compression`** | ❌ | **给网格瘦身的路走不通**（WRSK 网格本来就小：三船合计 13,570 面，瓶颈是贴图不是网格） |
| **`EXT_meshopt_compression`** | ❌ | 同上 |
| **`KHR_texture_basisu`** | ❌（`*` Bevy 支持 ktx2 **格式**但不支持该扩展**语法**，见 upstream issue #19104） | **想用 KTX2 给 3 张 2048² 贴图瘦身，不能在 glTF 里直接引用** → 只能把 `.ktx2` 作为独立资产 `asset_server.load` 后手工赋给 `StandardMaterial::base_color_texture` |
| **`EXT_texture_webp`** | ❌（同上星号） | 同上 |
| **`KHR_mesh_quantization`** | ❌ | 不能用量化顶点 |
| `EXT_mesh_gpu_instancing` | ❌ | 实例化只能在代码侧做（`main.js:205` 的云团属此列） |
| `KHR_materials_variants` / `sheen` / `iridescence` / `dispersion` / `KHR_animation_pointer` | ❌ | 与本迁移无关 |

**这条约束直接决定 §7-D6 的选项集合**：资产瘦身的可行手段只剩「离线降分辨率」「独立 KTX2 手工绑定」「剥离动画」，**不存在「用压缩扩展一劳永逸」这条路**。

---

## 4. 架构冲突分析

前提对照（两侧都是实测事实）：

| 维度 | Semon（Rust + Bevy 0.18.1） | WRSK（Three.js r128） |
|---|---|---|
| 客户端形态 | **纯 2D UI 应用**：74 个 `.rs` 中 `Camera3d`/`Mesh3d`/`StandardMaterial`/`SceneRoot`/`Light`/`ButtonInput`/`FixedUpdate` **全 0 命中**；唯一相机 `Camera2d`（`src/client/ui/mod.rs:390`） | 实时 3D 体素游戏，单 canvas + 4 个附加 canvas |
| 权威 | **服务端权威** + 单连接请求-响应 + 单向推送（`src/server/core.rs:578-869` 单循环串行） | **客户端全权**：模拟全在浏览器，`wrsk/server.ps1` 是纯广播中继（233 行，实测 `权威`/`验证`/`save`/`tick`/`SQLite` **各 0 命中**） |
| 时间尺度 | **1 请求 = 1 格移动**（`src/server/exploration_core.rs:264`）；协议 61 个 `消息类型` 变体**无一条含位姿/tick/快照/时间戳**（`src/common/types.rs:88-162`） | 每帧可变步长 + **10 Hz 位姿广播**（`net.js:262` `if (posTimer > 0.1)`） |
| 存档 | 服务端 SQLite（`data/用户.db` 等），服务端为唯一真相 | `localStorage`（`starforge_index` + `starforge_sv_*`），**主机内存为真相**，`init` 包只带主机已加载且 modified 的区块（`net.js:101`） |
| 3D 代码 | **0 行**（能力在、接入为 0，上游 `SEMON-E-01/02`） | 13,436 行第一方 JS，全部为 3D 服务 |

### 4.1 权威性冲突（冲突级别：**不可调和，必须二选一**）

- **Semon 的权威是不可让渡的**：用户/生灵/队伍/战斗/探索进度/能源全部由服务端 SQLite 持有，战斗结算完全服务端权威（`battle_core.rs`），客户端只做表现。
- **WRSK 的权威在客户端**：`World.set`/`Factory.place` 直接在本地生效，然后 `broadcast` 出去（`net.js:169-182`）；服务端 `server.ps1` 只转发，**不校验、不持久化、无 tick**（实测）。
- **冲突点**：把 WRSK 的体素世界塞进 Semon 的权威模型，等于要求服务端权威一个**每帧可变、连续坐标、需要流式区块**的世界 → 需要 tick 循环、权威快照、位姿同步、感兴趣管理、预测/回滚。上游 `SEMON-E-11` 已判定这「不是协议追加几个变体就能解决的量级」。
- **反向也成立**：接受 WRSK 的客户端权威，就与 Semon 现有安全模型正面冲撞——当前**会话令牌签发后从不校验**（`core.rs:441-448` 签发，`创建会话`/`查询会话` 全库无调用点，上游 `SEMON-E-12`）、**TLS 是死代码**（`common/network.rs:35,57` + `common/tls.rs` 无调用者，实际明文 TCP 上行密码，`SEMON-E-13`）。在这个基线上引入客户端权威的体素世界，等于把「谁都能改世界」写进设计。
- **结论**：这是本迁移的**第一号阻塞项**。可行解只有三个（§7-D3）：单机优先（不接 Semon 服务端）/ 客户端权威 + 服务端只存种子（照搬 WRSK）/ 服务端权威（重做实时层，成本最高）。

### 4.2 时间尺度冲突（冲突级别：**高**）

- Semon：回合/格子模型。探索移动是「1 次请求 = 1 格（八方向，对角 ×1.4 消耗）」（`exploration_core.rs:264`），服务端**单连接内串行**处理（`core.rs:578-869`），一个慢处理器阻塞该连接的全部后续请求。
- WRSK：`requestAnimationFrame` 驱动，一帧内完成 输入→模拟→碰撞→网格重建预算→渲染；联机侧 10 Hz 广播位姿（`net.js:262`），客户端之间靠插值显示。
- **冲突点**：Semon 的「格」与 WRSK 的「连续浮点坐标」不是同一个尺度空间。Semon 的 `格子{x坐标:i32, y坐标:i32, 高度:f32}`（`types.rs:1179-1188`）连 `高度` 都**从不参与任何计算**（上游 `SEMON-W-009`）。要把体素世界接进这套模型，要么把体素坐标降维成格子（丢失无缝宇宙的全部价值），要么新增一套连续坐标权威（§4.1）。
- **附带的客户端侧冲突**：Semon 客户端**没有任何时间步策略**（`FixedUpdate`/`Time<Fixed>` 0 命中，`Res<Time>` 仅 4 处且全用于 UI 补间/Toast，上游 `SEMON-E-04`），也**没有任何输入系统**（`ButtonInput`/`KeyCode`/`MouseMotion`/`Gamepad` 0 命中，交互仅靠 `Interaction` 146 处 + egui，上游 `SEMON-E-03`）。实时体素世界的两个前置件都是 0 行。

### 4.3 存档「双份真相」冲突（冲突级别：**高**）

| 项 | Semon | WRSK |
|---|---|---|
| 存储 | SQLite（`rusqlite bundled` + `r2d2`，`Cargo.toml:28-30`），`data/用户.db` 等 | `localStorage`（`main.js:24,61,2052,2062-2068,2073,2077,2112,2124,2135,2180`） |
| 真相 | 服务端 | **主机内存**（成员收到的是 `init` 快照，之后靠增量消息追） |
| 版本 | 表结构靠 `ALTER TABLE ADD COLUMN` 迁移（`db.rs:63-74`） | 存档写入 `v: 2`（`main.js:2084`），**读档不校验版本**（`main.js:2134-2157` 直接取 `d.*`；全文件无 `d.v` 读取） |
| 地形 | 无体素地形（2D 格子表） | 按「改动过的整块区块 RLE」存原始方块数字 id（`world.js:907-913` `serialize()` 只输出 `{seed, mods}`） |
| 机器 | 不适用 | 以**字符串类型反查方块**：`factory.js:1085` `Object.keys(BLOCKS).find(k => BLOCKS[k].machine === s.type)` → `:1086` 传给 `place` → `factory.js:359-361` `const def = BLOCKS[blockKey]; … type: def.machine` → **blockKey 为 `undefined` 时立即抛 `TypeError`**（实测代码链完整，无空值保护） |
| 容量 | 无实际上限（磁盘） | 受浏览器配额限制——代码自己处理了失败：`main.js:2128` `catch(e){ UI.bigMessage('存档失败','浏览器存储空间不足，请删除旧档') }` |

**冲突点**：
1. **谁是真相对不上**。WRSK 的「主机内存即权威」在 Semon 里是「服务端 SQLite 即权威」。若选 §4.1 的「客户端权威」路线，则出现「本地文件（或 localStorage 等价物）与服务器 SQLite 双真相」，必须明确谁是权威、冲突怎么合。
2. **跨玩家地形不一致**。WRSK 的 `init` 只带**主机已加载且 modified** 的区块（`net.js:101` `mods: World.serialize().mods`，而 `serialize()` 只输出 `c.modified` 的区块，`world.js:910`）；成员若走到主机没加载过的区域，双方各自程序化生成 → **靠种子确定性保证一致**。Semon 的存档模型里没有「确定性程序化世界」这个概念。
3. **版本校验缺失会被继承**。WRSK 写 `v:2` 却不读（`main.js:2084` vs `:2134+`），读档遇到未知机器类型即 `TypeError`（`factory.js:1085` 链）。Rust 侧若照搬这套格式，会把「读档崩溃」带进来 → 必须改为 `Result` + 显式版本 + 未知类型降级。
4. **存档粒度差异**：WRSK 只存**改动过的区块**（稀疏差分），Semon 现存的是**服务端权威的玩家数据**（没有世界差分概念）。

### 4.4 网络协议冲突（冲突级别：**高**）

| 项 | Semon | WRSK |
|---|---|---|
| 传输 | 明文 TCP（TLS 死代码）；4 字节大端长度 + bincode，上限 10 MiB（`common/network.rs:11,75-115`） | WebSocket + **JSON 文本**（`net.js:78` `ws.send(JSON.stringify(msg))`） |
| 规模 | `消息类型` **61** 变体 / `网络事件` **47** / `GUI指令` **23** | 客户端消息类型：`need-init` / `init` / `pos` / `blk` / `mac` / `chat` 等（`net.js:112-119` 起） |
| 时序 | 单连接内串行 + mpsc FIFO 作为时序契约（`core.rs:578-869`） | 10 Hz 位姿广播，客户端插值 |
| 服务端 | 2196 行 `core.rs` + 处理器族，有连接配额（1000）、心跳、熔断、会话 | `server.ps1` **233 行**纯广播中继，无验证/无 tick/无持久化（实测关键词各 0 命中） |
| 反外挂 | 服务端权威（但有令牌不校验的洞） | **无** |

**冲突点**：两侧协议**没有任何共享层**——序列化、帧格式、消息语义、时序保证全不同。所谓「迁移网络层」实际是「重新设计一套网络层，再决定它属于谁」。若首版只做单机，这一栏可以整体延后（§6 路径 A 的建议）。

### 4.5 资源生命周期冲突（冲突级别：**中**，但最易出隐性 bug）

| 项 | Three.js / WRSK | Bevy 0.18 |
|---|---|---|
| 内存模型 | JS GC + 显式 `dispose()`；WRSK 有 **17 处 `.dispose()`**（如 `world.js:156`、`world.js:940-941`、`space.js:157`） | `Handle<T>` 引用计数 + `Assets<T>`；drop 最后一个 handle 即释放 |
| 区块卸载 | `group.remove(mesh)` + `geometry.dispose()` + `chunks = new Map()`（`world.js:937-947`） | `despawn()` 实体 + 让 `Mesh` handle 自然 drop；**若有不必要的强引用（如缓存里留 handle）则资产泄漏**且无 GC 兜底 |
| 资产解析 | `GLTFLoader.parse` 同步解析 → 模板 `group` 常驻，克隆取用（`modellib.js:61`） | 模板 = `Scene` 资产（异步 `AssetServer` 状态机），实例化需处理 `Loading`/`Failed` 状态 |
| Mesh 更新 | 直接改 `Float32Array` + 设 `needsUpdate`（`main.js:3034-3039` 的曲速尘埃即每帧改数组） | `Assets<Mesh>::insert` 会替换资产并触发重建（有锁）；高频改网格代价高 |
| Shader 编译 | three 的 `onBeforeCompile` + `customProgramCacheKey` 懒编译、可随时换（`world.js:100`） | 管线在 `Material` 首次出现时创建；**着色器变体会在运行中卡帧**（首次使用某材质时编译） |

**冲突点**：两种心智模型相反——three 是「我负责释放」，Bevy 是「别多留引用」。最易出 bug 的位置是**流式区块的 Mesh 生命周期**（`world.js:344` 的 `c = { … mesh: null, dirty: true }` 与 `world.js:156` 的卸载路径）：Rust 侧必须把「区块生成 → 网格资产 → 实体 → 卸载」画成一条明确的所有权链，否则会同时出现「泄漏」与「已释放仍被引用」两类问题。

### 4.6 窗口与 UI 混排冲突（冲突级别：**高**，且这是 WRSK 架构中最"反 Bevy"的一点）

**WRSK 实测有 5 个独立的 `WebGLRenderer`，其中 2 个嵌在 DOM UI 面板里**：

| # | 位置 | 用途 | 尺寸 |
|---|---|---|---|
| 1 | `main.js:11` | 主游戏画布 `$('game')` | 全窗口 |
| 2 | `main.js:1933` | **飞船预览**（嵌在 `#shipPrevWrap` DOM 面板里，`main.js:1926-1932` 动态建 canvas + `appendChild`） | 560×240 |
| 3 | `main.js:2445` | **星球地图** `$('mapCanvas')`（全屏地图覆盖层，带独立昼夜光照，`main.js:2447-2453`） | canvas 尺寸 |
| 4 | `ui.js:1157` | **星系图**（`renderer.domElement` 直接 `appendChild` 进 DOM 面板 `box`，`ui.js:1159`；并**自带一个 `window.addEventListener('resize')`**，`ui.js:1163`） | 面板尺寸 |
| 5 | `space.js:951` | 离屏 `WebGLRenderTarget`（站体肖像，非 renderer 但同为独立渲染通道） | 256×256 |

**冲突点**：
1. Bevy 是**单窗口 + 单 `wgpu` 设备 + 单渲染图**。DOM 面板里嵌 3D 视图在 Bevy 里**没有直接等价物**，只能：
   - (a) `Camera` + `RenderTarget::Image` → UI `ImageNode`（推荐，与 §2 第 12 行同一机制）；或
   - (b) 多相机 + `Camera.viewport` / `RenderLayers` + `Camera.order`。
   两者都要**重新设计相机架构**。
2. Semon 现况更糟：**单一 `Camera2d` 同时承载 bevy_ui 与 egui**（`src/client/ui/mod.rs:387-391` `commands.spawn((Camera2d, PrimaryEguiContext))`），且**无 `RenderLayers` / `Camera.order` / viewport 配置**（上游 `SEMON-E-10`）。引入 3D 必须**从相机分层开始重做**。
3. WRSK 的 UI 与 3D 是**双向耦合**的：UI 面板驱动 3D（星图旋转/拖拽/射线拾取，`ui.js:1281-1325` 直接操作 `renderer.domElement.getBoundingClientRect()`、`style.cursor`），3D 又回写 UI（`innerHTML`）。Bevy 里必须改为「Resource 单向数据流 + 独立相机」，即 `UiPage` 状态机模式（`ui/mod.rs:112`），不能照搬双向 DOM 操作。
4. **附带成本**：4 个附加渲染器各自有 resize/DPR/可见性管理（`ui.js:1158,1163`）。Bevy 侧这些会变成「RT 尺寸随 UI 面板动态变化」的一个系统，属新代码。

### 4.7 补充：主循环与输入模型冲突（冲突级别：**中**）

| 项 | WRSK | Semon |
|---|---|---|
| 主循环 | `requestAnimationFrame` 回调链（`ui.js:1160` 的 `raf` 字段、`space.js` 的 tick），可变 dt | `Update` 系统集；`FixedUpdate` **0 命中**（`SEMON-E-04`） |
| 暂停语义 | 由各子系统自己判断 `state`（如 `main.js` 状态机） | `Time<Virtual>` 未配置 pause/scale（`SEMON-E-04`） |
| 输入 | 直接监听 DOM 事件 + `requestPointerLock`（`main.js:600-606`） | `ButtonInput`/`KeyCode`/`MouseMotion` **0 命中**（`SEMON-E-03`）；交互靠 `Interaction`（146 处）+ egui（9 处 `Area`） |
| 焦点 | 浏览器 canvas 焦点即输入焦点 | **egui 会抢焦点**：文本输入全走 egui overlay（`login.rs` 3 + `register.rs` 3 + `nickname.rs` 1 + `player_search.rs` 1 + `team.rs` 1 = 9 处 `egui::Area::new`），且注释明确在 `Update` 直接画会 panic |

**冲突点**：UI 有键盘/鼠标焦点需求（egui 文本框），世界也有（WASD + 鼠标视角 + 左键挖掘）。Bevy 里必须显式设计「焦点归属」规则（egui 有焦点时世界输入必须让路），否则会出现「打字时人物也在走」。这是新代码，WRSK 侧不存在（DOM 天然分流）。

---

## 5. 风险登记册

> 「概率/影响」为判断（依据列已给出可核证据）；「缓解/降级」分两列：**缓解**=压低概率或影响，**降级**=接受损失换取可交付。

| ID | 风险 | 概率 | 影响 | 依据（可核） | 缓解 | 降级方案 |
|---|---|:--:|:--:|---|---|---|
| **R1** | **编译/工具链不可用**，迁移在不可编译基线上启动 | **高** | **高** | `docs/architecture/构建环境.md:17-19`：`cargo build` 因 `build.rs:5 embed_resource::compile("version.rc")` → `windres: preprocessing failed.` 而失败；`:51-54` 根因为 `cc1.exe` exit 127；`:21` 明确「升级 Bevy 0.18.1 提交之后，客户端代码从未成功编译过」。**同一文档 `:3` 与 `:392` 又称「已修复 / `cargo build` 0 error」→ 文档自相矛盾**（§8 BEVY-03）。本会话沙箱拒绝执行 `cargo.exe`/`rustc.exe`，无法验证。另：`rc.exe` 本机未找到（`windres` 与 `llvm-rc` 存在） | ① 把「**单目标 `cargo check` 通过**」设为 3D 工作的开工门禁（铁律允许单条 `cargo check --lib`，`MEMORY.md:7`）；② 用文档已提的 `SEMON_SKIP_RESOURCE=1` 式降级（`构建环境.md:301-324`）；③ 独立 `CARGO_TARGET_DIR`（文档建议 `C:\Users\Administrator\.cache\semon-verify`，本机已存在） | 3D 实验放在**独立 crate**（§6 路径 A），主 crate 编译问题不阻塞实验 |
| **R2** | **渲染性能不达标**（区块重建卡帧） | **中高** | **高** | WRSK 自己就已受限：每帧 `genBudget=4` / `meshBudget=2` **硬编码**，`buildChunkMesh` 逐格逐面 `getDef`（最坏 98,304 次 Map 查找/块，`world.js:568-573`），**无 greedy meshing**；默认 `MESH_R=16`/`GEN_R=17`≈20 MB 区块数据，拉满 64/65 ≈ **268 MiB**（`world.js:40,44-45`）。Bevy 侧网格重建要过 `Assets<Mesh>`（锁 + GPU 上传），比 three 的裸数组更贵 | ① Rust 侧先做三项必得优化：block 表换**数组索引**（消掉 Map 查找）、`Vec<u32>` 扁平缓冲、**greedy meshing**；② 区块生成/网格化丢给 `rayon`（已是直接依赖）或 `bevy_tasks`；③ 「每帧预算」改为**时间片预算**（如 4 ms/帧）而非固定块数 | 降 `MESH_R` 到 8–12、降低视距；或首版不做 LOD/远景模拟地形（`world.js:797-811` 那块先砍） |
| **R3** | **显存/资产体积爆炸** | **中** | **中** | 3 张 2048² PNG = 6,335,860 B 源码 + 约 48 MB RGBA 显存，只服务 21,114 三角面；`ship_dispatcher` 仅 **748 面**配 2,329,866 B。而 `bevy_gltf 0.18.1` **不支持** Draco/meshopt/basisu/webp 扩展（`bevy_gltf-0.18.1/src/lib.rs:104,105,121,123,124,125`）→ 压缩扩展路线被堵死 | 离线降分辨率（2048² → 256²/512²，按上游估算 6.34 MB → ~0.2 MB、48 MB → ~0.75 MB 显存）；或 KTX2 作为**独立资产**加载后手工赋 `base_color_texture`（`ktx2` feature 已启用，`:2335`） | 接受 48 MB 显存（现代 GPU 可承受） |
| **R4** | **自研 shader 重写后观感漂移**（"无缝"体验丢失） | **高** | **中高** | 9 处自定义 shader 无机械等价物（§2 第 3/11 行）。而 WRSK 的「无缝」很大程度**就是靠这些 shader**：球面曲率下压（`world.js:95` `transformed.y -= uCurveAmt * (dx²+dz²) * 0.002`）、皮肤挖空下沉（`space.js:173`）、天穹参数化大气（`main.js:159-173`）。3D 性能与观感**无自动化回归载体**（`tests/` 无 `.rs`，上游 `SEMON-E-08`/§7.3） | ① 重写 **WGSL 之前**先把这些 shader 的**数值语义文档化**（常量、`smoothstep` 窗口、与 `dayTime`/相机高度/升空进度的联动关系）；② 建「WRSK 截图 vs Bevy 截图」人工对照清单作为验收物；③ 建议启用 `dev` feature（`:2468`）拿到热重载，避免每次调 shader 都要重编 | 首版放弃球面曲率与皮肤挖空，改用更简单的「平面区块 + 大气雾过渡」，接受无缝感下降 |
| **R5** | **权威/网络模型不可调和** | **高** | **高** | §4.1/4.2/4.4。Semon：1 请求=1 格（`exploration_core.rs:264`）、协议无位姿/tick（`types.rs:88-162`）、单连接串行（`core.rs:578-869`）；WRSK：客户端权威 + 10 Hz 位姿广播（`net.js:262`）+ 纯中继（`server.ps1` 无验证/tick/save）。**且 Semon 当前的安全底座本身有洞**：会话令牌不校验（`SEMON-E-12`）、TLS 死代码 + 明文密码（`SEMON-E-13`） | 首版明确**单机**（不接 Semon 服务端、不做联机），把探索/星域留在现有 2D 侧；联机作为后续独立立项 | 照搬 WRSK 的客户端权威 + 中继模型（但须显式接受安全模型变更，并先修令牌校验与 TLS） |
| **R6** | **方向级决策冲突**（与既有书面决策矛盾） | **中** | **高** | `okf/系统架构/开发方向决策记录.md:45`「当前技术栈更适合轻量 UI 和简单 2D 表现」；`:59` 暂缓「建设整颗星球」；`:63` 暂缓「大规模多人同图探索」；`README.md:687`「完整星图主界面」仍是 `[ ]`。**`README.md` 全文 0 处提及 `wrsk`/`Three.js`/`3D`/`体素`**（实测） | 由主理人显式拍板（§7-D1）；拍板前只做**不冲突的**路径 C（资产/数据离线转出） | 若不做 3D，资产转出本身仍有价值（可服务 2D 侧的星球展示、图标、音频、空间站数据） |
| **R7** | **团队知识/测试载体缺口**：3D 无任何自动化验证手段 | **中** | **中** | 迁移要求同时掌握 three r128 渲染语义 + WGSL + Bevy ECS + 体素算法。项目现有 **317 个 `#[test]` + 104 个 `proptest!`** 全在服务端与 UI；`tests/` 目录**无任何 `.rs`**（上游 `SEMON-E-15`/§7.3）→ 3D 性能与观感只能人工看帧 | 把 Rust 侧的体素生成/网格化/RLE 存档/坐标换算写成**纯函数 + 单测**（铁律允许 `cargo test <名> --lib`，`MEMORY.md:7`）；这些恰是 §1.1 里零耦合的 `world.js` 部分 | 无单测，靠人工对照 |
| **R8** | **存档格式缺陷被继承**（读档崩溃） | **中** | **中** | `main.js:2084` 写 `v: 2`，而 `main.js:2134-2157` 读档**从不检查 `d.v`**；机器还原靠字符串反查且无空值保护：`factory.js:1085` `Object.keys(BLOCKS).find(k => BLOCKS[k].machine === s.type)` → `:1086` `place(...)` → `factory.js:359-361` `const def = BLOCKS[blockKey]; … type: def.machine` → 未命中即 `TypeError` | Rust 侧一律 `Result`、显式 `version` 字段、未知方块/机器类型**跳过 + 记日志**而非 panic；配 `serde` + 版本迁移函数 | 只支持同版本存档（拒绝加载未知版本，给用户明确提示） |
| **R9** | **窗口/UI 混排需重做相机架构** | **中** | **中** | WRSK 有 **5 个独立 `WebGLRenderer`**（`main.js:11,1933,2445`；`ui.js:1157`；`space.js:951`），其中 2 个嵌在 DOM 面板内（`main.js:1926-1932`、`ui.js:1159`），还各自管 resize（`ui.js:1163`）。Semon 现有单一 `Camera2d` 同时承载 bevy_ui + egui（`src/client/ui/mod.rs:387-391`），**无 `RenderLayers`/`Camera.order`/viewport**（`SEMON-E-10`） | 引入分层：`Camera3d`(order 0, 世界) + `Camera2d`(order 1, UI)；需要 3D 的 UI 面板走 `RenderTarget::Image` → `ImageNode`；egui 焦点与外世界输入做显式路由（§4.7） | 首版只做全屏 3D + 极简 HUD，UI 内 3D 视图（星图/船预览/星球地图）整体延后 |
| **R10** | **总排期超预期**（代码量被低估） | **高** | **中高** | 13,436 行第一方 JS 中，引擎强耦合、**必须重写**约 **10,514 行（78%）**；UI 层另需重写（`ui.js` 1,561 + `main.js` UI ~600 + CSS/HTML 902 行）。上游第一轮把数据面记为「7 张表」，实测**17 个顶层声明**（§1.2） | 严格按 §6 路径 A 的 MVP 档（10–14.5 人周）先落地闭环，把太空/空间站/星图/联机整段延后；每个阶段以「可运行 + 可截图」为验收 | 只做 §6 路径 C（资产/数据转出，3.5–6.3 人周），不做运行时 |
| **R11** | 工具链细节：Windows 资源编译与链接器 | **中** | **低-中** | `build.rs` 在 Windows 下强制 `embed_resource::compile("version.rc", NONE)`（`build.rs:1-7`），由 `windres` 或 `rc.exe` 执行；本机 **`rc.exe` 未找到**，`windres` 与 `llvm-rc` 存在；文档记录过 `cc1.exe` exit 127 的 PATH 顺序问题（`构建环境.md:58`）。`release` profile 开了 `lto = true`（`Cargo.toml:67-69`）→ 链接阶段昂贵 | 文档已给出降级开关（`构建环境.md:301-324`）；建议把「跳过资源嵌入」做成默认在开发 profile 生效 | 开发期不嵌版本资源，发布期单独处理 |

---

## 6. 推荐路径

### 路径 A（**推荐**）：独立 Bevy 原型 crate 起步 → 单星球体素闭环 → 再谈并入

**形态**：新建**独立 crate**（如 `crates/voxel/`，或干脆独立仓库），只依赖 `bevy`（default features）+ `rayon` + `rand`；**不改 `src/` 一行**，不接 Semon 服务端，不接现有 `UiPage` 状态机。

**范围（MVP 档，10–14.5 人周）**：
1. `world.js` → Rust：区块生成（含直译 Perlin `world.js:8-35`）、greedy meshing、流式加载、RLE 存档（补版本字段）。
2. `player.js` → Rust：FPS 控制器 + AABB 体素碰撞（`player.js:149-175`）、DDA 挖掘/建造（`world.js:874` 直译）。
3. `textures.js` → **离线烘焙** 256² 图集 PNG + `uvRect` 移植（`textures.js:407-411`）。
4. `data.js` 的 `BLOCKS`/`ITEMS`/`RECIPES`/`BIOMES` → RON。
5. 最小 HUD（准星 + 快捷栏）、单星球、存档/读档。
6. `main.js` 的最小状态机子集：`loading` / `planet` 两态。

**验收（可核查、无需编译即可部分自检）**：
- 单目标 `cargo check --lib` 通过（铁律允许）；
- 能在程序化星球上行走、挖掘、放置、退出重进后地形保持；
- 与 WRSK 的「同种子同地形」对照（用 `world.js` 的 Perlin 与常数直译，理论上可逐格比对）。

**为什么推荐**：
1. **它绕开了最硬的两个风险**：R1（主 crate 可能尚未编译成功，`构建环境.md:21`）与 R5（权威/网络不可调和，§4.1）。独立 crate 可用独立 `CARGO_TARGET_DIR` 与单目标 `cargo check`，不与 rust-analyzer 争 target，不触发铁律。
2. **它是唯一能回答关键问题的最小实验**：Bevy 上体素网格重建的性能（R2）与自研 shader 的观感上限（R4），只能在真机跑起来之后才知道；在 `main.js`/`ui.js` 那些高耦合模块上先花时间是本末倒置。
3. **它的产物无论如何都有用**：即使最终决定不做 3D，Rust 体素核心 + 烘焙好的资产仍是可复用资产。
4. **它与既有决策不冲突**：不经由 `README`/决策文档承诺的任何功能面，不需要先推翻 `开发方向决策记录.md:45/59/63`。

**成本**：10–14.5 人周（±50%），3 人小队约 5–8 周日历时间。

### 路径 B：直接在 semon 主 crate 里加 `bevy` 3D 模块（`src/client/world3d/`）

**形态**：与现有 `UiPage`/网络桥接同进程，目标 = 「在探索界面里嵌一个 3D 星球」。

**优点**：最快实现「2D UI 里嵌 3D 视图」这一表层集成；可复用 `fundsp` 音频、`rust-embed` 资产嵌入经验、已有的 26 个 Resource/99 处 `add_systems` 调度模式。

**代价（三堵墙，全部有据）**：
1. **相机架构要重构**：现为单一 `Camera2d` 同载 bevy_ui + egui（`src/client/ui/mod.rs:387-391`），无 `RenderLayers`/`order`（`SEMON-E-10`）。
2. **服务端承载不了位姿**：1 请求=1 格（`exploration_core.rs:264`），协议无 tick/位姿/快照（`types.rs:88-162`），单连接串行（`core.rs:578-869`）→ 只能做「单机 3D 预览」或触发 §4.1 的全量重做。
3. **编译成本与铁律**：主 crate 当前可能连 0.18.1 基线都未编译成功（R1），在其中加 3D 会同时放大编译时间与验证难度。

**适用**：只想要「一个 3D 预览窗口」的小目标；不适合承载「无缝宇宙」。
**成本**：与路径 A 的 MVP 相当，但**额外**要背 R1/R5/R9 三项风险 → 期望成本明显更高。

### 路径 C：保持 JS，只做数据/资产生成器

**形态**：承认 `wrsk/` 是这套体素体验的唯一实现，Rust 侧只接收**离线产物**：
7 个瘦身后的 `.glb`（含 SVG 烘焙的 5 类人形/道具 + 5 套职员配色）、256² 方块图集 PNG、图标图集 PNG、空间站 81 零件 RON、`data.js` 的 17 张表 RON、42 个音效的语义规格（供将来 fundsp 实现）。

**成本**：3.5–6.3 人周（§1.4 的 C 档）。
**优点**：零渲染风险、零引擎语义风险、**与任何既有决策都不冲突**；资产本身可服务 2D 侧（星球展示卡片、物品图标、音效、空间站数据）。
**缺点**：不解决「无缝宇宙能不能跑在 Bevy 上」这个问题。

### 推荐组合

> **C（第 0 阶段，3.5–6.3 人周，可与其它工作并行）→ A（10–14.5 人周，需 R1 门禁通过后开工）→ 人类复核后再评估 B 或完整档。**

理由：
- C 是 A 的**前置件**（A 需要图集、RON、GLB），提前做不浪费；
- A 是唯一能回答「Bevy 能不能做出 WRSK 的手感」与「团队能否承受编译/调试成本」的最小实验；
- B（以及 43–62 人周的完整档）应当**在 A 证明渲染与手感可行、且人类明确改变方向之后**才启动——否则就是在 §4.1 未决策、R1 未解决的前提下投入最大的一块成本。

---

## 7. 必须由用户拍板的决策点

| ID | 决策点 | 选项 | 不决策的后果 | 关联 |
|---|---|---|---|---|
| **D1** | **方向**：是否把「实时 3D 无缝宇宙」纳入近期路线？ | (a) 纳入（接受方向级变更）(b) 不纳入，只做路径 C (c) 先做 A 作为可行性实验再定 | 所有 3D 相关排期都踩空；`README.md` 全文 0 处提 `wrsk`/3D，无任何书面承接 | §0-10, R6, `开发方向决策记录.md:45/59/63` |
| **D2** | **载体** | (a) 独立 crate（推荐）(b) 主 crate 内 `src/client/world3d/` (c) 完全独立仓库 | 决定 R1/R5/R9 三项风险是否被引入第一个里程碑 | §6 路径 A/B |
| **D3** | **权威与联机** | (a) 首版单机（推荐）(b) 客户端权威 + 服务端只存种子（照搬 WRSK）(c) 服务端权威（需重做实时层） | 不决策就无法确定网络层是「延后」还是「重写」；且 (b) 会先撞上令牌不校验/TLS 死代码 | §4.1/4.2/4.4, `SEMON-E-11/12/13` |
| **D4** | **存档** | (a) 保留 WRSK 语义改为本地文件（JSON/bincode），补版本字段 (b) 走服务端 SQLite (c) 双轨 | 存档格式是「世界差分」还是「玩家数据」取决于 D3；不决策会同时做出两套 | §4.3, R8 |
| **D5** | **动画与蒙皮**：40 条 clip（crab 10 / strider 26 / blob 4）+ 3 个蒙皮 | (a) 剥离（省 1.34 MB GLB，成本 0）(b) 启用（需 `AnimationPlayer`/`AnimationGraph` + 重做生物状态机） | 影响 GLB 还原脚本与资产体积；现状是「下载解析了但从不上播」 | §1.3 |
| **D6** | **资产瘦身**：3 张 2048² PNG（6.34 MB 源码 / 约 48 MB 显存 / 服务 13,570 面） | (a) 原样搬运 (b) 离线降到 256²–512²（推荐）(c) 独立 KTX2 + 手工绑 `base_color_texture` | 直接影响显存与 §5-R3；**注意压缩扩展路线被 `bevy_gltf 0.18.1` 堵死** | §3.4, R3 |
| **D7** | **SVG 管线**（5 源 / 63 path，人形轮廓视觉识别度最高） | (a) 离线烘焙 glTF（推荐，须同时搬 `fill`→参数两张表）(b) Rust 引入 `lyon` 保留参数化（含 5 套 `STAFF_DEFS` 配色） | 决定是否引入新 crate，以及「5 套职员配色」是烘 5 个变体还是保留参数 | §2 第 9 行 |
| **D8** | **音频** | (a) `fundsp` 移植（推荐，与项目 A 既有约定一致，217 调用点零改动）(b) 预渲染音频文件 | 若选 (b)：**默认 feature 只有 `vorbis`，`.wav`/`.flac` 未启用**，必须转 ogg 或加 feature；且会丢失 `engine.set('speed')` 与 `visitor*(v)` 参数化 | §1.4-D, §3.2 |
| **D9** | **UI 策略** | (a) 以 `index.html` 18 面板区为需求清单 + `docs/design/ak-flat-ui-spec.md` 为设计系统重写 (b) 照抄 CSS 视觉 | UI 是**只能重写**的部分（215 处 `$()` / 518 行 CSS / 395 规则块）；不决策会导致两套视觉规范并存 | §1.4-B, `ASSET-10` |
| **D10** | **编译基线门禁**：是否接受「先修工具链 + 把『单目标 `cargo check` 通过』设为 3D 工作开工条件」？ | (a) 接受（推荐）(b) 不接受，直接开工 | `构建环境.md` 内部自相矛盾（`:17-21` 说失败 / `:3,:392` 说已修复），本会话无法用编译验证 → 在未知基线上估算 3D 工期是无效估算 | §5-R1, §8 BEVY-03 |
| **D11** | **辅 feature**：是否启用 `dev`（`bevy_dev_tools` + `file_watcher`）与 `multi_threaded` 之外的调试能力？ | (a) 启用 `dev`（热重载，对无法 `cargo build` 的现状价值高，但增加编译量）(b) 不启用 | 影响 shader/资产迭代速度（§5-R4）与性能观测手段（`tests/` 无 `.rs`） | §3.2, R4/R7 |

---

## 8. 发现清单（BEVY-*）

| ID | 严重度 | 标题 | 证据（文件:行号 / 实测值） |
|---|---|---|---|
| **BEVY-01** | **high** | 迁移本质是「重写」而非「移植」：第一方 JS 13,436 行中引擎强耦合、必须重写的约 10,514 行（78%）；可离线转资产/半自动移植的仅约 1,060 行 | `wrsk/js/` 13 文件实测 13,436 行（`ReadAllLines` 口径）；§1.4 A 档合计（main 非 UI 3,240 + space 2,495 + factory 1,110 + player 992 + world 962 + creatures 377 + station 424 + net 313）= 9,913 行，加 main.js UI 归 B 档后 A 档 ≈ 10,514 行 |
| **BEVY-02** | **high** | 9 处自研着色器**无机械等价物**：`ShaderMaterial` 3 处 + `onBeforeCompile` 6 处；Bevy 没有 three 的「替换内置 shader chunk」机制，须整段重写 WGSL 并自研 `Material` | `main.js:152-177`（参数化天穹）、`space.js:1712`、`space.js:1838`；`world.js:82-101`（`replace('#include <common>',…)` + `replace('#include <begin_vertex>',…)`，`:93-99`）、`world.js:816-817`、`space.js:168-175`（`space.js:173` 同样 replace）、`space.js:1805`；`customProgramCacheKey`：`world.js:100`、`space.js:175` |
| **BEVY-03** | **blocker** | **构建基线状态不明且文档自相矛盾**：同一份 `docs/architecture/构建环境.md` 既记录 `cargo build` 当前失败、升级 0.18.1 后客户端从未成功编译（`:17-21`），又在页首与结论表称「已修复 / `cargo build` 0 error」（`:3`、`:392`）。本会话沙箱拒绝执行 `cargo.exe`/`rustc.exe`，无法验证。任何 3D 迁移排期若建立在此基线上都是无效估算 | `docs/architecture/构建环境.md:3`（`✅ 已修复 / 已验证`）vs `:17`（`cargo build` → ❌ 失败）vs `:21`（「升级提交之后，客户端代码从未成功编译过」）vs `:392`（「`cargo build` 0 error」）；本会话 `cargo --version` 返回 `Access is denied`；`rc.exe` 本机未找到，`windres`/`llvm-rc` 存在 |
| **BEVY-04** | **high** | 方向级冲突已写入书面决策：既有决策文档定调「更适合轻量 UI 和简单 2D 表现」并显式暂缓「建设整颗星球」「大规模多人同图探索」；`README.md` 全文 0 处提及 wrsk/Three.js/3D/体素 | `okf/系统架构/开发方向决策记录.md:45`（原话）、`:57-63`（暂缓清单，含 `:59` 建设整颗星球、`:63` 大规模多人同图探索）；`README.md` 全文 grep `wrsk\|Three\.js\|3D\|体素` → **0 命中** |
| **BEVY-05** | **high** | 权威与时间尺度**不可调和**：Semon 是服务端权威 + 1 请求=1 格回合制、协议无位姿/tick；WRSK 是客户端全权实时模拟 + 10 Hz 位姿广播 + 纯中继服务端（无验证/无 tick/无持久化） | `src/server/exploration_core.rs:264`（1 请求 1 格）；`src/common/types.rs:88-162`（61 变体，无位姿/tick/快照字段）；`src/server/core.rs:578-869`（单连接串行）；`wrsk/js/net.js:262`（`posTimer > 0.1`）；`wrsk/server.ps1` 233 行，实测 `权威`/`验证`/`save`/`tick`/`SQLite` 各 **0 命中**（仅 `Broadcast` 4 处） |
| **BEVY-06** | **high** | 「5 个独立 WebGLRenderer，其中 2 个嵌在 DOM UI 面板里」→ 单窗口单 wgpu 设备的 Bevy 必须重做相机架构；而 Semon 现为单一 `Camera2d` 同载 bevy_ui+egui 且无 `RenderLayers`/`Camera.order` | 5 处渲染通道：`main.js:11`（主画布）、`main.js:1926-1933`（船预览 560×240，`appendChild` 进 `#shipPrevWrap`）、`main.js:2445`（`#mapCanvas` 星球地图）、`ui.js:1157-1163`（星系图，`appendChild` 进 DOM 面板 + 自带 resize 监听）、`space.js:951`（256² 离屏 RT）；`src/client/ui/mod.rs:387-391`（唯一 `Camera2d` + `PrimaryEguiContext`） |
| **BEVY-07** | high | **存档双份真相**：WRSK 的真相在主机内存 + `localStorage`（`v:2` 写入却**读档不校验**），初始包只带主机已加载且 modified 的区块；Semon 的真相在服务端 SQLite。迁移必须先定权威归属 | `wrsk/js/main.js:2084`（`v: 2`）vs `:2134-2157`（读档直接取 `d.*`，全文件无 `d.v` 读取）；`main.js:2052/2112/2124`（`starforge_index` + `starforge_sv_*`）；`net.js:101`（`mods: World.serialize().mods`）+ `world.js:910`（只序列化 `c.modified`）；`main.js:2128`（自己处理「浏览器存储空间不足」）；Semon 侧 `Cargo.toml:28-30`（rusqlite + r2d2） |
| **BEVY-08** | **medium** | 资产瘦身的压缩扩展路线**被引擎堵死**：`bevy_gltf 0.18.1` 不支持 Draco / meshopt / basisu / webp / quantization 扩展（`KHR_texture_transform` 也仅 base_color 一路生效） | `bevy_gltf-0.18.1/src/lib.rs:104`（draco ❌）、`:105`（meshopt ❌）、`:121`（basisu ❌\*）、`:123`（webp ❌\*）、`:124`（EXT_mesh_gpu_instancing ❌）、`:125`（mesh_quantization ❌）、`:118`（texture_transform ✅ 但 `:126` 注明仅 `base_color_texture`） |
| **BEVY-09** | **medium** | `models.js` 的 11 MB 是**数据不是代码**（24 行 / 99.993% base64 / 76.4% 为三张 2048² PNG / 40 条动画被永久丢弃），其成本在资产管线而非翻译 | `wrsk/js/models.js:9-24`（1 个顶层 const / 7 键）；`modellib.js:31-38`（`SkinnedMesh` 拍平为静态 Mesh）、`:101`（首屏同步 `init()`）；全一方 JS `AnimationMixer`/`clipAction`/`gltf.animations` **0 命中**；上游实测三 PNG 合计 6,335,860 B / 约 48 MB RGBA 显存 / 服务 13,570 三角面 |
| **BEVY-10** | **medium** | **Bevy 0.18.1 的引擎能力不是瓶颈**：`default-features = true` 已展开 `2d+3d+ui`，`bevy_pbr`/`bevy_gltf`/`bevy_render`/`bevy_asset`/`bevy_core_pipeline`/`bevy_image`/`bevy_mesh`/`bevy_light`/`bevy_camera`/`ktx2`/`multi_threaded`/`picking` **全部已启用**，且 PNG 与 HDR 图像加载开箱可用 | `Cargo.toml:48`（`default-features = true`）、`:10`（`client` 含 `dep:bevy`）；`Cargo.lock:536-537`（bevy 0.18.1）；`bevy-0.18.1/Cargo.toml:2432-2436`（`default = ["2d","3d","ui"]`）、`:2414-2425`（`common_api` 含 `bevy_image`/`bevy_mesh`/**`hdr`**/**`png`**）、`:2331-2341`（`3d_api` 含 `bevy_light`/`ktx2`/`zstd_rust`）、`:2342-2352`（`3d_bevy_render` 含 `bevy_render`/`bevy_core_pipeline`/`bevy_gltf`/`bevy_pbr`）、`:2439`（`bevy_asset`）、`:2461`（`multi_threaded`）；`:4529-4531`（`bevy_internal` 的 `default-features = false`，故上表即完整转发集） |
| **BEVY-11** | **medium** | **复核修正上游结论**：`01-semon-engine.md` §11 称「HDR 图像加载 feature 未开，不在默认集合」，实为**已启用**——`common_api` 显式包含 `hdr`，而 `common_api` 经 `ui_api`→`ui`→`default` 必然带入 | 更正对象：`docs/audit/01-semon-engine.md:647`。证据：`bevy-0.18.1/Cargo.toml:2422`（`common_api` 列 `hdr`）、`:2579-2583`（`ui_api` 含 `common_api`）、`:2570-2578`（`ui` 含 `ui_api`）、`:2432-2436`（`default` 含 `ui`）、`:2497`（`hdr = ["bevy_internal/hdr"]`） |
| **BEVY-12** | **medium** | 迁移所需的五个新能力里，**三个项目里已有等价物**：并行（`rayon` 直接依赖）、持久化（`serde`/`bincode`/`rusqlite`/`toml` 直接依赖）、程序化贴图（`image 0.25.10` 已在 lock）。真正缺的「体素网格化」与「噪声」在 WRSK 里本来就是自写代码，可零新 crate 直译 | `Cargo.toml:18,20,26,28,37,38`；`Cargo.lock:4021`（`image 0.25.10`）、`:5779`（`rayon 1.11.0`）；`Cargo.lock` 中 `noise`/`fastnoise`/`rapier`/`avian`/`voxel`/`meshopt` **各 0 命中**；`wrsk/js/world.js:8-35`（自写 Perlin：perm+fade+grad2+fbm2）、`:568-573`（自写逐面网格化） |
| **BEVY-13** | **medium** | 数值移植的最大陷阱：**常量 `0.004` 在第一方 JS 中硬编码 49 处**，且 `LON_PER_BLOCK` 已定义（`main.js:1195`）却只被部分复用；另有**两套基准面**——`world.js:38` 的 `SEA = 20`（水平面）与 `main.js:1257` 的 `SEA_Y = 16`（映射到球面的体素高度，注释明确「略低于海平面20，防止球体穿透水面」）。把两者混为一谈会直接破坏入星/出星的无缝交接 | `0.004` 实测分布：`space.js:22` / `main.js:20` / `data.js:5` / `player.js:1` / `world.js:1`（共 49 处，不含 `three.min.js` 的 1 处）；`main.js:1195`（`LON_PER_BLOCK = 0.004`）、`:1315`（`voxelScale = radius * 0.004`）、`:1316`（`handoffDist = (HANDOFF_Y - SEA_Y) * voxelScale`）；`world.js:38`（`const CHUNK = 16, WORLD_H = 64, SEA = 20`）vs `main.js:1257`（`const SEA_Y = 16`）> 上游第一轮记为「37 处」，本次实测 49 处（口径差异，可能只统计了 `* 0.004`/`/ 0.004` 形式） |
| **BEVY-14** | **medium** | 迁移会继承两个存档缺陷：① 存档写入 `v: 2` 但读档**从不校验版本**；② 机器还原用字符串反查且**无空值保护**，未命中即抛 `TypeError` | ① `main.js:2084`（`v: 2`）vs `:2134-2157`（无 `d.v` 检查）；② `factory.js:1085`（`Object.keys(BLOCKS).find(k => BLOCKS[k].machine === s.type)`）→ `:1086`（传给 `place`）→ `factory.js:359-361`（`const def = BLOCKS[blockKey]; … type: def.machine`，`blockKey` 为 `undefined` 时即抛） |
| **BEVY-15** | **medium** | UI 层**不存在移植选项**，只能重写：全项目 215 处 `$('id')`、64 处 `innerHTML`、128 处 `classList`、24 处 `addEventListener`，加 518 行 CSS / 395 规则块 / 206 id + 371 class / 13 keyframes；且 CSS 零 `url()`/零 `@font-face`（说明零资产可搬，纯视觉规范） | 实测分布（`$()` / `innerHTML` / `classList` / `addEventListener`）：`main.js` 139/13/73/18、`ui.js` 76/51/46/6、`player.js` 0/0/4/0、`station.js` 0/0/5/0；`wrsk/css/style.css` 518 行 / 39,771 B；`wrsk/index.html` 384 行 / 19,580 B（18 面板区） |
| **BEVY-16** | **low** | 数据面被低估：`data.js` 实际有 **17 个顶层声明**（上游第一轮记 7 张表），多出的 8 个独立数据面（`FUEL_VALUE`/`CREATURE_TYPES`/`STATION_BLUEPRINTS`/`DEFAULT_PLANETS`/`DEFAULT_STATION`/`HOME_GALAXY_SEED`/`GALAXY_PREFIX`/`GALAXY_SUFFIX`）若不搬，新游戏初始化与星系命名会缺失 | `data.js` 顶层 `const` 行号：10/65/70/122/164/167/171/189/220/245/246/255/294/301/304/312/313；`BIOMES` 实测 **16 项**（`:190-215`），`TRADE_GOODS` 实测 **23 项**（`:245`），`QUESTS` 实测 21 项（`id: '` 命中 21） |
| **BEVY-17** | **low** | 两个项目当前**零代码耦合**，且 WRSK 未被 Rust 项目打包；迁移是「从零引入」而不是「接线」 | `src/` 68 个 `.rs` 中 `wrsk` 引用实测 **0 命中**；`wrsk/js` 13 个一方文件中无任何 Rust 产物引用；`wrsk/` 下**无 `package.json`**（无构建步骤，模块是全局 IIFE）；`okf/`、`README.md` 全文无 wrsk 提及 |
| **BEVY-18** | **low** | 仓库卫生：迁移不应带入 3 项死重（`wrsk.rar` 7.33 MiB 归档副本 / `game.html` 与 `index.html` 字节相同的孤儿 / 重复字体 8.02 MiB 全仓零引用），合计约 15.4 MiB | 上游 `ASSET-06`（同 SHA256 `794EACA4…855E`，各 8,409,696 B；在用路径为 `src/…/fonts.rs:10` 与 `src/…/ui/mod.rs:104`）、`ASSET-07`（`wrsk.rar` 7,685,606 B，RAR4 魔数，时间戳晚于所有源文件，已 gitignore）、`ASSET-08`（`index.html` 与 `game.html` 同 SHA256 `EA3B5AAE…6B6D`，各 19,580 B；`wrsk/点击index.html启动游戏.txt` = 0 B） |
| **BEVY-19** | **low** | 死状态可删：`'docked'`/`'launching'` 在 WRSK 中**只被读取、从未被赋值**，`main.js:2082` 的 `STATION_STATES` 6 个名字全部不可达 → 迁移时可整段删除，不要跟着搬 | 只读点：`main.js:1204/2106/2905`、`ui.js:1505`、`net.js:253/271`；`main.js:2082`（`['station','docked','dockAnim','stationed','stationWalk','undockAnim']`，其中后 5 个无赋值点）；赋值点仅 9 态（`state = 'menu'/'loading'/'planet'/'seated'/'atmo'/'atmoland'/'space'/'warping'/'station'`） |
| **BEVY-20** | **info** | Three.js 版本为 **r128**（2021），早于现代色彩管理；`modellib.js` 的手工 sRGB/Linear 处理是 r128 残留，在 Bevy 里**不得照搬**（会反方向二次转换） | `three.min.js` 内 `const e="128"` 且 `REVISION=e`（实测正则命中 `REVISION=e`）；`modellib.js:62-72`（`MeshStandardMaterial→MeshLambertMaterial` + `convertLinearToSRGB()`）、`:73-76`（强制 `map.encoding = LinearEncoding`） |

---

## 附录 A：本次审计的关键取证命令（只读，可复现）

```powershell
# A1 — 第一方 JS 清单与 LOC（排除 3 个第三方库 + models.js）
Get-ChildItem wrsk\js -Filter *.js |
  Where-Object { $_.Name -notin @('three.min.js','GLTFLoader.js','SVGLoader.js','models.js') } |
  ForEach-Object { "{0} = {1}" -f $_.Name, ([System.IO.File]::ReadAllLines($_.FullName)).Count }

# A2 — 跨模块耦合矩阵（注意负向后视，否则 dirWorld. 会污染 World. 计数）
$t=[System.IO.File]::ReadAllText('wrsk\js\space.js')
([regex]::Matches($t,'(?<![A-Za-z_$.])World\.')).Count      # → 0（朴素 'World\.' 会得到 5，全是 dirWorld.）

# A3 — 模块级导出与静态表枚举（全项目 13 模块 + 17 表）
foreach($f in (Get-ChildItem wrsk\js -Filter *.js | Where-Object { $_.Name -notin @('three.min.js','GLTFLoader.js','SVGLoader.js','models.js') })){
  $A=[System.IO.File]::ReadAllLines($f.FullName)
  for($i=0;$i -lt $A.Count;$i++){ if($A[$i] -match '^const\s+([A-Za-z_][A-Za-z0-9_]*)'){ "{0,-15} {1,5}: {2}" -f $f.Name,($i+1),$Matches[1] } }
}

# A4 — Three.js r128 API 使用计数（含 ShaderMaterial / onBeforeCompile / WebGLRenderTarget / InstancedMesh）
$pats=@('ShaderMaterial','onBeforeCompile','WebGLRenderTarget','InstancedMesh','Raycaster','new THREE\.Sprite\(',
        'MeshLambertMaterial','MeshBasicMaterial','MeshStandardMaterial','CanvasTexture','ExtrudeGeometry','LatheGeometry')
foreach($p in $pats){ $n=0; foreach($f in (Get-ChildItem wrsk\js -Filter *.js | Where-Object { $_.Name -notin @('three.min.js','GLTFLoader.js','SVGLoader.js','models.js') })){ $n+=([regex]::Matches([System.IO.File]::ReadAllText($f.FullName),$p)).Count }; "{0,-22} {1}" -f $p,$n }

# A5 — 渲染器实例与 DOM 触点（5 个 renderer；215 处 $()）
Get-ChildItem wrsk\js -Filter *.js | Where-Object { $_.Name -ne 'three.min.js' } |
  Select-String -Pattern 'new THREE\.WebGLRenderer'

# A6 — bevy feature 展开（项目 + vendor manifest）
Select-String -Path Cargo.toml        -Pattern 'bevy = |default = |client = '
Select-String -Path Cargo.lock        -Pattern 'name = "bevy"','name = "image"','name = "rayon"'
$R='C:\Users\Administrator\.cargo\registry\src\mirrors.tuna.tsinghua.edu.cn-e791a3f93f26854f'
Select-String -Path "$R\bevy-0.18.1\Cargo.toml" -Pattern '^default = \[','^common_api = \[','^ui_api = \[','^3d_api = \[','^3d_bevy_render = \[','^hdr = ','^png = '
Select-String -Path "$R\bevy_gltf-0.18.1\src\lib.rs" -Pattern 'KHR_|EXT_'

# A7 — 存档版本与机器反查链（v:2 写入 vs 无校验读取）
Select-String -Path wrsk\js\main.js -Pattern 'v: 2','localStorage','starforge'
Select-String -Path wrsk\js\factory.js -Pattern 'Object\.keys\(BLOCKS\)','const def = BLOCKS\[blockKey\]'
```

## 附录 B：本次审计的显式边界与未验证项

1. **未编译、未运行任何代码**。全部结论来自静态读取与只读统计。**未执行** `cargo build` / `cargo test` / `cargo check`（项目铁律 `MEMORY.md:7` 禁止，且本会话沙箱对 `cargo.exe`/`rustc.exe` 返回 `Access is denied`）。因此「能否编译通过」「Bevy API 在 0.18.1 下的实际可用性」**未经运行期确认** —— 这是 `BEVY-03`（blocker）的直接成因。
2. **feature 解析结论来自清单的确定性 feature 代数，不是 cargo 实际解析输出**（因无法运行 cargo）。证据为 `bevy-0.18.1/Cargo.toml` 的 feature 定义与 `bevy_internal` 的 `default-features = false` 转发关系；若 cargo 的 feature 统一行为有本报告未考虑的细节，`BEVY-10/11` 需相应下调。
3. **未解读 `models.js` 的 base64 正文**。本报告对 7 个 GLB 的字节数、三角面数、PNG 尺寸、动画数**沿用上游 `01-wrsk-assets.md` 的实测值**（其附录 A1/A2 给出了解码脚本），本次仅复核了文件大小、行数、顶层结构与「全项目无 AnimationMixer」这一条。
4. **未审计三个第三方库内部实现**（`three.min.js` / `GLTFLoader.js` / `SVGLoader.js`），仅统计其调用点。`three.min.js` 的 `REVISION` 由正则提取（`REVISION=e`，配合 `const e="128"`）→ **r128 的结论强度为高但非官方版本文件核对**。
5. **人周估算（§1.4）是判断，不是实测**。其依据已逐行列出（LOC + 耦合计数 + §2 的映射难度分档）；不确定度 ±50%，且**未计入编译期 API 摩擦**这一项在本项目可能显著的开销。
6. **`main.js` 的 UI/非 UI 拆分靠估**（~600 / ~3,240）。手法是「含 `$(`/`classList`/`innerHTML`/`document.`/`addEventListener`/`.style.`/`createElement` 的行数」作为**下界**（实测 `main.js` 301 行 / `ui.js` 284 行）——`ui.js` 的 UI 标记大量以模板字符串经 `innerHTML` 注入（51 处），因此该口径对 `ui.js` 明显低估。此项只影响 A/B 两档之间的分摊，不影响总量。
7. **`0.004` 硬编码计数与上游「37 处」不一致**（本次 49 处，不含 `three.min.js`）。属口径差异（上游可能只统计了 `* 0.004` / `/ 0.004` 形式），已在 `BEVY-13` 中标注。
8. **未核实版本控制状态**：`git` 在既往审计中因 *dubious ownership* 拒绝执行（`docs/audit/01-semon-engine.md:522`），本报告亦未使用 git；`wrsk.rar` / `game.html` / 重复字体等卫生项的判断沿用上游的字节与哈希证据。
9. **未评估美术/策划侧工作量**：本报告只估「把现有 WRSK 搬过去」的工程成本，不含任何新增美术、关卡、数值设计。
