# 将 WRSK 无缝宇宙从「方块」重构为「节点」——影响面、方案与工作量

> **审计编号前缀**：`NODE-`
> **对象**：项目 B「WRSK / STARFORGE」（Three.js 网页体素游戏，`wrsk/`）→ 目标宿主 项目 A「Semon / 星域探索」（Rust + Bevy 0.18.1，仓库根）
> **任务原话**：「将 wrsk 的无缝宇宙内容重构为『节点』而非『方块』形式」，最终目标是把它接入 Semon/星域探索作为世界基底。
> **方法**：**只读**审计。全部结论来自 `read` / `grep` / `glob` 与只读 PowerShell 计数；**未执行** `cargo build` / `cargo test` / `cargo check`（项目铁律禁止）；**未运行**游戏或任何 JS。
> **唯一新建文件**：本文件（`docs/audit/02-node-refactor.md`）。未修改任何既有文件。
> **行号口径**：文中 `文件:行号` 均为当前工作区实际行号，可直接 `read` 复核。行数统计口径为 `[System.IO.File]::ReadAllLines().Count`。
> **上游事实基础（已实际 read）**：`docs/audit/01-wrsk-assets.md`（495 行）、`docs/audit/01-semon-world.md`（516 行）、`docs/audit/01-semon-engine.md`（686 行）。
> **第三方库排除**：`wrsk/js/three.min.js`、`GLTFLoader.js`、`SVGLoader.js` 内部实现不审计；`wrsk/js/models.js`（11 MB）仅 grep 采样，未整体读取。

---

## 0. 结论速览（TL;DR）

| # | 结论 | 强度 |
|---|---|---|
| **1** | **「无缝」不依赖体素，只依赖三件事**：① 一个全域连续、无副作用的地表采样函数 `(x,z)→(height,color)`；② 一条随距离单调放大的「表示层级阶梯」（整球浮雕 → 四叉树 LOD → 近场皮肤）；③ 一组可逆的换系换算契约（`SEA_Y=16 / HANDOFF_Y=104 / EXIT_Y=175 / 0.004` + 切平面基）。体素只是**近场特写这一级**的当前实现 | **确定**（§4） |
| **2** | 该判断不是推测：**代码里已经有一半按这个结构写好了**。`mapHeightAt` / `mapColorRGB` 被注明「纯噪声地表高度/颜色（不生成区块）」（`world.js:755, 763`），并且**在太空态、零区块加载的情况下**被 `paintGlobe` / `displaceGlobe` / `updateLOD` 直接消费（`main.js:1494-1495, 1505`）。即"去体素化"的第一刀早已切好，残留的只是近场 | **确定** |
| **3** | 真正被体素**硬绑定**的只有 5 处：`previewGroup` 把 `World.group`（区块网格）直接换个父节点挂到太空场景（`main.js:1324-1326`）、表皮溶解 `setSurfaceHole`（`space.js:113-132`）、曲率着色器（`world.js:67-111`，枢轴硬编码 `16.0`）、玩家碰撞/射线（`player.js:541-554, 474-487, 853-925`）、存档 RLE（`world.js:897-913`） | **确定** |
| **4** | 真实改动面约 **1,300 行**（占第一方 13,436 行的 **9.7%**）；而"节点化红利面"约 12,100 行（采样函数、LOD、声明式结构物、机器节点语义、空间站零件、GLB 模型、程序化贴图/音频、太空层）**不需要按体素改写**（§2.2 汇总） | **估算**（依据逐行定位，见 §1.1、§2） |
| **5** | 但**最终目标当前没有可落地的宿主**：Semon 侧「世界基底」是**空的**（`data/星域.db` 不存在、缓存恒空，`01-semon-world.md §2`），客户端**零 3D 代码**（`Camera3d`/`Mesh3d` 全库 0 命中，`01-semon-engine.md §2.4`），且服务端是「1 请求 = 1 格移动」的回合模型、协议无位姿/tick（`01-semon-engine.md §8-11`）。**"节点"恰好是两端唯一能共享的语义**——因为 Semon 自己的数据模型就是 星域→星球→大陆→格子(+事件) | **确定**（含上游证据） |
| **6** | 因此推荐路径是**渐进式（门面节点）→ 中观地物节点**，并把"节点"首先定义为**跨项目的接口**而不是 WRSK 内部的数据结构替换。理由：0 风险起步、可给 Semon 交付一个能落库的语义层、且不牺牲现有玩法 | **判断**（§5.4） |

---

## 1. 证据基线与复核

### 1.1 本报告实测的代码规模与跨模块耦合矩阵

**第一方 JS 逐文件实测**（`wrsk/js/`，排除 3 个第三方库与 `models.js`）：

| 文件 | 行数 | 字节 | 职责 |
|---|---:|---:|---|
| `main.js` | 3,841 | 188,184 | 唯一状态机 + 场景装配 + 无缝交接 + 存档 + 扫描/地图 |
| `space.js` | 2,495 | 124,574 | 太空场景 / 星球 LOD / 整球回绘 / 空间站 / 舰船 / 访客 |
| `ui.js` | 1,561 | 72,530 | DOM 面板（背包/合成/机器/科技/贸易…） |
| `factory.js` | 1,110 | 48,367 | 机器/传送带/电力/伐木机器人 |
| `player.js` | 992 | 39,854 | 玩家移动/碰撞/挖掘/放置/掉落/装备 |
| `world.js` | 962 | 42,923 | **体素世界核心**：生成/网格化/流式/射线/存档/采样器 |
| `textures.js` | 607 | 27,501 | 程序化图集与图标（100% canvas） |
| `station.js` | 424 | 19,245 | 空间站内步行/停靠流程 |
| `creatures.js` | 377 | 15,207 | 生态生物 + 村民 |
| `data.js` | 360 | 37,247 | **静态数据**：BLOCKS/ITEMS/RECIPES/TECH/BIOMES/QUESTS/星系生成 |
| `net.js` | 313 | 11,822 | WebSocket 联机（广播中继） |
| `audio.js` | 293 | 16,435 | 程序化音效/BGM |
| `modellib.js` | 101 | 3,975 | GLB 解析封装 |
| **合计（13 文件）** | **13,436** | **——** | |

> 与第一轮测绘的 13,449 行差 **13 行**，恰好等于 13 个文件的换行口径差（第一轮未逐文件列明）；本报告一律以上表为准。

**跨模块引用实测**（`\bWorld\.[A-Za-z_]+` / `\bSpace\.[A-Za-z_]+` / `\bFactory\.[A-Za-z_]+` / `\bBLOCKS\b` / `\bBLOCK_BY_ID\b` 计数）：

| 文件 | `World.*` | `Space.*` | `Factory.*` | `BLOCKS` | `BLOCK_BY_ID` |
|---|---:|---:|---:|---:|---:|
| `main.js` | **95** | **171** | 25 | 4 | 2 |
| `factory.js` | 16 | 0 | 0 | **10** | 0 |
| `player.js` | 14 | 0 | 2 | 4 | 0 |
| `creatures.js` | 6 | 0 | 0 | 0 | 0 |
| `net.js` | 6 | 5 | 9 | 0 | 0 |
| `ui.js` | 1 | 1 | 7 | 0 | 0 |
| `data.js` | 0 | 0 | 0 | 7 | 2 |
| **`world.js`** | 0 | 0 | 0 | **38** | 2 |
| **`space.js`** | **0** | 0 | 0 | **0** | **0** |
| `station.js` | 0 | 22 | 0 | 0 | 0 |
| `audio.js` / `modellib.js` / `textures.js` | 0 | 0 | 0 | 1 | 0 |

**三条可直接读出的结构性事实**：

1. **`space.js` 对体素世界零引用**（`World.*` / `BLOCKS` / `BLOCK_BY_ID` 全部为 **0**）。太空层与体素层之间只存在 4 个**函数式采样回调**注入：`paintGlobe(pid, World.mapColorAt, …)`、`displaceGlobe(pid, World.mapHeightAt, …)`、`updateLOD(pid, World.mapHeightAt, World.mapColorRGB, …)`、`paintSurfaceRegion(pid, …, World.surfaceColorAt, …)`（`main.js:1494-1505`）。**这是"节点化"能够低成本发生的原因，也是本任务的既有技术前提。**
2. **耦合全部汇聚在 `main.js`**（`World.*` 95 处 + `Space.*` 171 处）。任何地表表示替换都必然穿过 `main.js`。
3. `world.js` 自身 38 处 `BLOCKS` 引用 —— 体素生成的全部语义（草/土/石/矿/水/基岩/装饰）都直连方块表。

### 1.2 需要更正/补充第一轮测绘的两处

| 项 | 第一轮记述 | 本报告实测 | 判定 |
|---|---|---|---|
| `0.004` 硬编码处数 | 「两层共 37 处硬编码（LON_PER_BLOCK 已定义但未被复用）」 | `0.004` 字面量：`main.js` **20**、`space.js` **22**、`player.js` **1**、`world.js` **1**（注释）、`data.js` **5**（生态花率，非坐标换算）。`LON_PER_BLOCK` 仅在 `main.js` 出现 **12** 次（定义于 `main.js:1195`），`space.js` **0** 次 | **方向一致、口径不同**：上表为纯字面量计数；扣除 `main.js:1176`（透明度阈值 0.004）、`player.js:664`（值 0.004 的动画幅度）、`space.js:2336`（灯光相位）与 `data.js` 的 5 处生态参数后，**坐标换算用途约 39 处**。第一轮的"37"与本口径同量级。核心结论不变且更强：**`LON_PER_BLOCK` 是 `main.js` 私有常量，`space.js` 全程硬编码裸 `0.004`，两层从未共享该常量** |
| `space.js` 对体素的引用 | 「引用数为 0」 | 复核**成立**（`World.`/`BLOCKS.`/`BLOCK_BY_ID` 均 0） | ✅ 确认 |

### 1.3 状态机实测（供后续改造面定位）

`main.js:72` 注释声明 `let state = 'menu'; // menu | planet | space | docked`。
实测 `state = '…'` 赋值点共 **15** 处（`main.js:398, 444, 850, 869, 913, 1082, 1110, 1148, 1426, 1664, 1694, 1728, 2166, 2928, 3125`；其中 850/1110 同属 `seated`、444/869 同属 `planet`、913/1426 同属 `atmo`、1148/1728/2166 同属 `space`、1664/1694 同属 `warping`），**实际被赋值的状态值只有 8 个**：`loading / planet / seated / atmo / atmoland / space / warping / station`（加初值 `menu` 共 9 个，与第一轮一致）。

**但字符串 `'launching'` / `'docked'` / `'dockAnim'` / `'stationed'` / `'stationWalk'` / `'undockAnim'` 在条件判断中被引用却从未被赋值**（实测字面量计数：`docked` main.js×1 + ui.js×1；`launching` main.js×3 + net.js×2；`dockAnim`/`stationed`/`stationWalk`/`undockAnim` 各 main.js×1）。典型处：`main.js:2082` 的 `STATION_STATES` 数组含 `'docked','dockAnim','stationed','stationWalk','undockAnim'`（5 个中有 4 个是幽灵状态）、`main.js:2106`（`'launching'`）、`net.js:253`（`'launching'`）、`net.js:271`（`'launching'`）。

→ 记为 **NODE-13**：状态机存在 6 个幽灵状态字面量。**重构前若按注释理解状态机会高估改造面**；地表表示替换只在 `planet / seated / atmo / atmoland / space` 五态间发生。

---

## 2. 方块依赖面穷举表

**量级口径**：`小` = <150 行；`中` = 150~500 行；`大` = 500~1500 行；`重写` = 该子系统的语义本身必须重新设计（不是代码搬运）。

### 2.1 主表

| # | 子系统 | 证据（文件:行号 + 符号） | 可节点化替代？ | 需要的等价能力 | 返工量级 |
|---|---|---|---|---|---|
| **1** | **区块数据与流式加载** | `world.js:38-39`（`CHUNK=16, WORLD_H=64, CHUNK_CELLS=16384`）、`:59`（`chunks = new Map()`，"cx,cz"→`{cx,cz,data,mesh,waterMesh,dirty,modified}`）、`:113-115`（`ckey/lidx/cf`）、`:344`（`new Uint8Array(CHUNK_CELLS)`）、`:622-654`（`stream`，`:625` `genBudget=4, meshBudget=2` 硬编码）、`:656-679`（`pregen`） | **是**（换结构） | 稀疏节点集合 + 空间哈希（按区域/网格分桶）取代 `Map<key, Uint8Array>`；区域级流式加载取代按帧限额的区块生成（生成成本从 ~1 万格/块降到节点数级） | **中** |
| **2** | **网格化（区块→三角面）** | `world.js:490-497`（`FACES` 六面常量）、`:498-505`（`tileFor` 顶/侧/前贴图选择）、`:507-597`（`buildChunkMesh`）、`:541-550`（逐面 `getDef` 邻接剔除，最坏 98304 次 Map 查找/块）、`:599-620`（`startFadeIn`）、`:575/590`（`boundingSphere.radius += 60` 曲率余量） | **是**（但外观改变） | 若地形改高度场/隐式面 → `marching cubes` / `surface nets` + 材质分层；若保留方块外观 → 节点绘制用**实例化预制件**（实例化方块/岩石/植被），不再有"面剔除"问题 | **大**（或 **重写** 若地形不再是块状） |
| **3** | **碰撞** | `player.js:111-114`（`solidAt`：`getDef` + `!cross && !liquid`）、`:541-554`（`collides` 对 `[px±W]×[py,py+H]×[pz±W]` 立方体格点三重循环逐格 `getDef`）、`:595-615`（轴分离解算 + 贴地 `+= 0.05` 循环）、`:150-156/159-160`（掉落物重力支撑 `solidAt`） | **是** | ① 地形：解析/半解析高度场碰撞（或节点半径场）；② 实体物件：节点 AABB/OBB + 空间哈希宽相；③ 低矮机器 `lowbox` 站上语义（`:550`）需保留 | **中** |
| **4** | **射线（拾取/交互/激光）** | `world.js:874-894`（`raycast`：Amanatides-Woo DDA 体素遍历，含 `face` 法向返回）、调用点 `player.js:480`（放置目标）、`:741`（激光束截断，`maxDist=22`）、`:924`（`lookTarget`，`maxDist=5`） | **是** | 节点集合的 ray-vs-AABB/OBB（含最近命中排序）；地形用 ray-vs-高度场（步进求根）或 ray-vs-SDF；仍需返回 `face` 法向以复用放置偏移逻辑（`player.js:482`） | **中** |
| **5** | **挖掘 / 放置** | `player.js:853-884`（`breakBlock`：`World.set(...,0)`、上方十字植物连掉 `:876-880`、机器拆解 `:860-872`）、`:885-893`（`dropsOf` 概率掉落）、`:895-918`（`tryPlace`：机器走 `Factory.place`，方块走 `World.set`，`:905` beacon 触发存档）、`:474-487`（`placeTarget` 占用/自身重叠校验） | **部分** | 若节点化：放置 = 实例化节点（保留"摆放"手感），挖掘 = 节点状态/耐久递减或删除。**失去**：任意地形雕刻、洞穴掏空、方块级建筑。需要一套等价"可修改地表"的表达（或明确放弃） | **重写**（玩法核心语义变更） |
| **6** | **掉落与配方（资源唯一根）** | `data.js:12-63`（51 个 `BLOCKS[].drops`，实测 `drops:` 出现 49 次）、`:70-117`（42 ITEMS）、`:122-163`（34 RECIPES，全部以 `drops` 产出物为原料）、`:167`（`FUEL_VALUE`）、`:171-185`（13 TECH，消耗项 13/13 直连物品）、`:255-290`（21 QUESTS，其中 13 条 `type:collect/place` 直绑方块/物品） | **是**（数据层天然适配） | 把"哪个方块掉什么"改写成"哪个**节点类型**产出什么"；`ITEMS`/`RECIPES`/`TECH` **三张表可以一行不改**（它们只认 item 名，不认方块）。**注意**：`RECIPES` 中 `furnace_b` 的原料是 `stone:12`，而 `stone` 的唯一来源是挖 `stone` 方块 → 需保证节点世界仍产出同名 item | **中**（数据迁移） |
| **7** | **存档 RLE（改动区块）** | `world.js:897-906`（`rleEncode`：`[run,value,…]` 对 16384 字节数组）、`:907-913`（`serialize` 只存 `c.modified` 的块）、`:348-358`（`genChunk` 里 RLE 还原）、`:914-936`（`init(biomeKey, seed, mods)`）；`main.js:447-456`（`savePlanetState`）、`:1264-1268`（`visitedPlanets[pid].mods`）、`:2079-2102`（`buildSaveData`，**`:2084` 写入 `v:2`**）、`:2134-2155`（`loadFrom`）；`net.js:101`（init 包带 `mods`） | **是**（换格式） | 节点 delta 存档（`{planetSeed, nodeEdits:{key→state}, builtNodes:[…]}`）。**必须同时引入版本校验**：实测全库 `d.v` / `version` / `saveVersion` **0 命中**（`main.js` grep 无匹配），即 `:2084` 写的 `v:2` **从不被读取**——换格式会导致旧档被静默当新档解析 | **中**（+ 见 NODE-05） |
| **8** | **地表高度/颜色采样（sampler 契约）** | `world.js:187-193`（`heightAt`：`fbm2` 三层叠加，纯噪声）、`:756-762`（`mapHeightAt`：**"纯噪声地表高度（不生成区块）"**，水面返海平面）、`:764-779`（`mapColorRGB`：**"纯噪声地表颜色（不生成区块）"**）、`:780-783`（`mapColorAt`→`'rgb()'`）、`:727-741`（`tileAvgColor` 贴图均色缓存）、`:742-754`（`surfaceColorAt`：**需要区块已加载**，`:744` 无区块即 `return null`） | **是** | **这是整个替换的枢纽**。`mapHeightAt`/`mapColorRGB` **已经完全不含体素**（只读 `noise` + `biome`），节点世界只需保持同签名 `(x,z)→number` 与 `(x,z)→[r,g,b]`。`surfaceColorAt` 的"未加载返 null"语义需替换为"节点区域未驻留返 null" | **小**（前两函数零改动） |
| **9** | **整球贴图回绘** | `space.js:388-424`（`paintGlobe`：等距圆柱逐 texel 调 `sampler(lon/0.004, z)`，逐行摊销，两套画布 clean/display）、`:433-457`（`restoreGlobe`）、`:314-349`（`polarK`/`poleRef`/`ringAvg*` 极区收敛） | **是**（已解耦） | 无新能力：只要求 sampler 全域可用。**唯一硬编码契约**：`:400` 的 `z = lat / 0.004`（经度系数与体素 x 同源） | **小** |
| **10** | **地表精绘（区块对齐）** | `space.js:462-508`（`paintSurfaceRegion`：`:466` `blocksPerTexel=(2π/W)/0.004`、`:478-486` `chunkLoaded` 以 16×16 区块为单位判定"整块加载"、`:499` 区块未加载则跳过、`:492` 极冠保护） | **是**（换门禁） | 把"区块是否加载"换成"节点区域是否驻留"；仍保留"只在完整驻留区内绘制"的边界对齐思想（否则贴图边缘会东一块西一块） | **小** |
| **11** | **体素皮肤（"贴图变方块"）** | `main.js:1306-1351`（`previewGroup`/`updateSurfacePreview`；**`:1324-1326` 把 `World.group` 直接从 `planetScene` 挪到 `Space.scene` 的 `previewGroup`**；`:1330-1331` `fade=clamp((340-bestD)/50)`、`grow=clamp((330-bestD)/165,.08,1)`；`:1343-1349` 切平面基矩阵；`:1350` `World.setCurve(…)`）、`:1352-1359`（`detachPreview`）、`space.js:113-132`（`setSurfaceHole` 表皮溶解 + `:124-125` LOD 块同步下沉）、`main.js:1361-1371`（`ensureSpaceMatWarm` 预编译着色器） | **否**（此处按构造即体素） | 需要"局部表示的可生长替身"：一个能在太空态渲染、可随距离 `grow`、能被 `setSurfaceHole` 同款溶解的近场节点补丁（node patch）。这是**唯一真正的技术缺口** | **重写** |
| **12** | **曲率着色器（平面→球面）** | `world.js:67-111`（`curveU` 六 uniform；`:95` 顶点位移 `transformed.y -= uCurveAmt*(dx²+dz²)*0.002`，并 `transformed.y = 16.0 + (transformed.y-16.0)*uCurveGrow` **枢轴硬编码 `16.0` = `SEA_Y`**；`:98` 片元边缘径向淡出 + 扫描脉冲全息网格；`:100` `customProgramCacheKey='curve2'`）、`:102-103`（注入 `solidMat`/`waterMat`）、`:785-861`（远景模拟地形网格同样 `applyCurve`，`:813`） | **是**（可能直接删除） | 若节点地形的几何本身就是球面采样（如 `buildLodTile` 的 cube→sphere 投影做法），则不需要"把平面弯成球"的补丁 —— **净收益**。若仍要平面局部几何，则需复刻同款 uniforms（含 `16.0` 枢轴） | **小**（删除）或 **中**（复刻） |
| **13** | **立方体球面 LOD 四叉树** | `space.js:137-160`（`CUBE_FACES`、`LOD_MAX/SUB/FAR/BUDGET/GRID/RANGE` + `setLodQuality` 三档）、`:177-183`（`cubeDir`）、`:184-229`（`buildLodTile`：`hSampler(wx,wz)` + `cSampler` 逐顶点、`:199` `wx=lon/0.004`、**`:208` `r = R + (h - 16 - 0.5 - skirt)*s` 枢轴 16**、`:206-207` 裙边 4）、`:230-308`（`updateLOD` 递归细分 + 背面/远端剔除 + 每帧构建限额 + 祖先块兜底）、`:166-175`（`lodHoleU` 皮肤区下沉 15%）、`:425-430`（`clearLodTiles`） | **是**（已解耦） | 完全保留：它只吃 sampler。只需保证节点世界的 `hSampler/cSampler` 与之同基准（`h` 以 `SEA_Y=16` 为零点） | **小** |
| **14** | **机器放置与矿脉开采** | `factory.js:357-378`（`place`：`:375` `World.set(x,y,z,def.id)` 把机器写进体素）、`:379-389`（`remove`：`:386` `World.set(…,0)`）、`:826-847`（`minerTick`：`:828` `World.getDef(m.x,m.y-1,m.z)` 必须 `below.ore`、`:836` `below.drops[0]` 取产出、`:841` 采空 300 次后 `World.set(...,stone.id)` 复原）、`:1075-1091`（`serialize`/`deserialize`，**`:1085` `Object.keys(BLOCKS).find(k=>BLOCKS[k].machine===s.type)` 找不到即 `undefined` → `BLOCKS[undefined]` 抛 TypeError**）；`world.js:408-433`（矿脉在区块内随机播撒，带 `yMin/yMax/size/exp` 与 `biome.oreMul` 缩放）、`:391-399`（地表矿露头 + 氚晶簇）；`ui.js:491-495`（机器面板读"下方方块是否矿脉"） | **是**（红利最大） | 矿脉本就是"节点"语义：`{type:ore, item, yMin, yMax, richness, remaining}`。机器只需从"查下方一格方块"改为"查覆盖它的节点"。`POWER_USE`/`POWER_GEN`（`factory.js:353-354`）与矿脉无关，可原样保留 | **小→中** |
| **15** | **物流（传送带 / 伐木机器人）** | `factory.js:16-17`（`key(x,y,z)` 字符串键 + `DIRS` 四方向）、`:224`（`nb(idx,dy)` 同层整数邻居）、`:456`（`nb` 带 `y-1` 下探）、`:465-487`（`tryOutput` 四面输出）、`:490-508`（输入面/防回流）、`:510-547`（`beltTick` 与 `BELT_SPEED/GAP`）、`:221-246`（`computeBeltShape` 坡度/转弯几何）、`:663-812`（伐木机器人：`SCAN_OFFS` 半径 32 圆盘、`findLogInColumn` 读 `World.topAt` + `getDef===log.id` 连续树干） | **是** | 保持"整数格邻接 + 物品 token"模型不变，把格坐标锚定到节点局部格。**唯一体素耦合**：`findLogInColumn`（`:672-682`）需要"树"成为一个节点（树干成为节点属性），不能靠扫方块 | **中** |
| **16** | **电力** | `factory.js:14`（`let power = {gen,use,sat}` 单对象）、`:882-905`（`tick` 全表求和 `gen`/`use` → `sat = min(1, gen/use)`）、`:826-846`（`minerTick(m,dt,sat)` 按满足率调速）、`:848-872`（`crafterTick(...,sat)`）、`data.js:107/110/112/113`（机器描述里的 kW 值） | **无需替代** | **无**：电力是**全局标量**，没有电网、没有距离、没有连通性判定。节点化对它零影响（同时也说明"工厂拟真度"本来就很低，节点化不会损失太多） | **0（不动）** |
| **17** | **结构 stamp（村庄/遗迹）** | `world.js:202-245`（`genStructures`：宜居→3 座拓荒者村落（4~6 木屋围绕村心灯柱），危险→3 处遗迹三形态 `先民石环/哨戒方尖碑/崩塌回廊`；全部种子确定性、间距去重）、`:246-249`（`sput`）、`:250-276`（`stampHut` 5×5 小屋：地基填平/地板/掏空/门窗/屋顶）、`:277-283`（`stampVillageCenter`）、`:284-330`（`stampRuin` 三种形态逐列确定性）、`:331-338`（`stampStructures`）、`:478`（在 `genChunk` 末尾调用） | **是**（已是节点） | **这些结构物本就是声明式节点数据**（`{type,x,z,kind,name,huts,h,seed}`），只是被"stamp 成方块"。节点化后**直接删除约 89 行压印代码**，保留 `structures` 列表即可（消费方 `main.js:3255/3301`、`creatures.js:161-175` 已经在用它，无需改动） | **小**（净减代码） |
| **18** | **生物群系生成** | `data.js:189-217`（16 个 BIOMES：`grass/dirt/deep` 方块键、`trees/flowers/oreMul/crystals/mushroom/seaLift/dry` 生成参数、`sky/fog/haz/hazRate/tint` 表现参数）、`:220-242`（`CREATURE_TYPES` + 每生态一种生物）、`world.js:360-407`（按 biome 逐列填充地层/水/花草/露头/氚晶簇）、`:384-386`（水面填充）、`:435-477`（树/巨菌，含跨界树冠 ±2）、`:149-155`（`isCave` 双噪声面交叉隧道 + 奶酪洞） | **部分** | `biome` 的**表现参数（sky/fog/tint/haz）与生态参数（oreMul/flowers/crystals）完全可复用**；需要新写的是 "biome → 节点表"映射（该生态生成哪些矿点/植被/聚落/遗迹及其密度）。洞穴系统在节点地形下需重新定义（或转为"洞窟节点"） | **中** |
| **19** | **扫描 / 兴趣点** | `main.js:3186-3243`（`doScan`：三层循环 `x∈[px±R]` × `z∈[pz±R]` × `y∈[py-24,py+16]` 逐格 `BLOCK_BY_ID[World.get(x,y,z)]`；`R` 随科技 24→48→80，**R=80 时约 161×161×41 ≈ 1.06M 次 `World.get`/次扫描**；`:3222-3227` 同类 6 格内聚簇去重，上限 24 个标记）、`:3210` 用 `World.WORLD_H` 夹取、`:3238` 记录 `blockId` 以便"被挖走后标记消散"（`:3346-3347` 复查 `World.get`）、`:3246-3278`（`shipScanPOI` 走 `World.structures`）、`:3292-3312`（`addSpacePoi` 同样走 `World.structures`） | **是**（强正向） | 节点空间索引直接 range query，复杂度从 `O(R³)` 降到 `O(命中节点数)`；"矿石被采完则标记消散"由节点 `remaining` 驱动更自然 | **小** |
| **20** | **联机方块广播** | `net.js:77-79`（`broadcast` 裸 `ws.send`）、`:92-104`（`buildInit`：`seed/planet/dayTime/creative/dropMult/galaxySeed/**World.serialize().mods**/**Factory.serialize()**`）、`:125-134`（`onBlk`→`World.set`）、`:135-145`（`onMac`→`Factory.place/remove`）、**`:162-185`（`ensurePatched`：猴补丁替换 `World.set` 与 `Factory.place/remove` 以广播变更）**、`:249-256`（`pos` 消息）、`:257-293`（远程化身插值 + 8 s 超时隐藏） | **是**（需新增节点通道） | 节点变更需一条与 `blk` 平行的 `nod` 消息，并且**节点 API 必须同样被猴补丁覆盖**。**已发现的既有缺陷会放大**：`Factory.place` 内部调用 `World.set`（`factory.js:375`），而 `World.set` 也被补丁（`net.js:166`）→ **一次放机器同时广播 `mac` 与 `blk` 两条消息**（拆机器同理，`factory.js:386` + `net.js:179`）。节点化后消息种类增多，该冗余会放大带宽与乱序风险 | **中**（协议）/ **大**（若要引入权威） |
| **21** | **生物 / 村民落位** | `creatures.js:161-175`（村民按 `World.structures` 布点，`:175` `World.topAt` 求地面）、`:224` / `:283` / `:296`（巡游/悬浮均以 `World.topAt` 为地面） | **是** | 只需地面高度函数（`topAt` 的等价物 = "地表高度节点/高度场"）。`World.structures` 已经是节点数据 | **小** |
| **22** | **星图 / 地图标记** | `main.js:2688-2700`（`updatePlanetMap` 用 `World.mapColorRGB` 逐经度画 3D 星球图，`:2697` `wz = lat/0.004`）、`:2551`（添加标记时 `World.topAt`）、`:2437-2442`（`markDir` 经纬换算）、`:2587-2636`（`mapRefPos`/标记投影） | **是**（`mapColorRGB` 那条已经解耦） | 同 #8：`topAt` 换地表高度函数；`mapColorRGB` 零改动 | **小** |

### 2.2 返工量级汇总

| 量级 | 项 | 数量 |
|---|---|---:|
| **0 / 小** | #8 采样器契约、#9 整球回绘、#10 地表精绘、#12 曲率着色器、#13 LOD 四叉树、#14 机器/矿脉、#16 电力、#17 结构 stamp、#19 扫描、#21 生物落位、#22 星图 | **11** |
| **中** | #1 区块数据、#3 碰撞、#4 射线、#6 掉落/配方数据、#7 存档、#15 物流、#18 群系生成、#20 联机 | **8** |
| **大** | #2 网格化 | **1** |
| **重写** | #5 挖掘/放置、#11 体素皮肤 | **2** |

**折算到代码行**（按第 1.1 节逐文件行号段估算）：

| 文件 | 与体素硬绑定的行段 | 行数 | 说明 |
|---|---|---:|---|
| `world.js` | `:38-59, 113-183, 246-338, 340-433, 490-679, 874-913` | **≈ 700** | 其中采样器 `:187-193, 727-783`（≈ 70 行）**原样保留** |
| `main.js` | `:1306-1371, 1378-1462（仅 topAt/stream 调用点）, 2056-2180, 3186-3248, 3341-3360` | **≈ 490** | 太空层（`:1555-2055, 2181-2680`）不动 |
| `player.js` | `:111-114, 474-514, 541-554, 595-618, 853-925` | **≈ 210** | 相机/工具/生存/装备不动 |
| `factory.js` | `:357-389, 826-847, 1075-1091` | **≈ 120** | 视觉 builders（`:21-330` ≈ 300 行）与 tick 骨架保留 |
| `space.js` | `:113-132, 166-175, 462-508` | **≈ 90** | 星球/LOD/空间站/舰船主体不动 |
| `net.js` | `:92-104, 125-185` | **≈ 75** | 位置同步/化身不动 |
| **合计** | | **≈ 1,685 行**（去重后约 **1,300 行** 为"必须改"） | 占 13,436 行的 **9.7% ~ 12.5%** |

**→ 关键量化结论**：本重构的**真实改动面不足第一方代码的 1/8**；而"节点化红利面"（连续采样器、LOD 四叉树、声明式结构物、机器节点语义、空间站 81 个零件、7 个 GLB 模型、程序化贴图/音频、太空层约 1,900 行）**超过 12,000 行不需要按体素改写**。这与第一轮"资产二进制面几乎为零、真正成本在 UI 重写"的结论是同一量级的判断：**WRSK 的架构其实已经半节点化了。**

### 2.3 三个"隐含契约"——不是方块，但与方块一起被硬编码

以下三项**不属于方块依赖**，却与方块共用同一套硬编码常数；节点化时若不显式接管，会引入第二套坐标系：

| 契约 | 硬编码位置 | 值 | 若被忽略的后果 |
|---|---|---|---|
| **高度基准** | `main.js:1257-1259`（`SEA_Y=16` / `HANDOFF_Y=104` / `EXIT_Y=175`）；`space.js:208`（`r=R+(h-16-0.5-skirt)*s`）；`space.js:373`（`r=R+(h-16-1.5)*s`）；`world.js:95`（`transformed.y = 16.0 + (transformed.y-16.0)*uCurveGrow`）；`world.js:38`（`SEA=20`，注意与 `SEA_Y=16` **不是同一个量**） | 16 | 节点地形的 `h` 若不以 16 为零点，LOD 块/浮雕/皮肤会整体错位一层 |
| **经度-格换算** | `main.js:1195`（`LON_PER_BLOCK = 0.004`）；`space.js:199/400/468/493/498/500`（裸 `0.004`）；`main.js` 另有 19 处裸 `0.004` | 0.004 | 已在 §1.2 更正：**该常量从未跨文件共享**。节点化若不先抽成共享常量，`paintGlobe`/`paintSurfaceRegion`/`updateLOD`/球面↔体素互转会各自漂移 |
| **平面→球面弯曲** | `world.js:95`（`uCurveAmt*(dx²+dz²)*0.002`）、`:71`（`curveU`）、`:100`（`customProgramCacheKey`） | 0.002 / `'curve2'` | 节点地形若改用真球面采样，此 hack 可删；若沿用平面局部几何，必须复刻（含 `SEA_Y` 枢轴与 `boundingSphere.radius += 60` 的裁剪余量 `world.js:575/590`） |

---

## 3. 「节点」的四种解读

> 说明：任务给出的参考方向 (a)(b)(c) 分别对应下述 **A / B / C**；本报告额外给出 **D（门面节点）**，因为它是把 A/B/C 中的任意一种真正落地所需的**过渡形态**，而不是并列的第四种终态。

### 3.0 选择框架

判定"契合度"的唯一标准是任务给定的最终目标：**接入 Semon/星域探索作为世界基底**。因此契合度 = 「该解读产生的数据结构，能否被 Semon 现有的 星域→星球→大陆→格子(+事件) 模型直接承接，或低成本映射」。

Semon 侧可承接的**全部**字段（证据：`docs/audit/01-semon-world.md §1.2`，原始定义 `src/common/types.rs:1147-1188, 1219-1279`）：

| Semon 结构 | 关键字段 |
|---|---|
| `星域` | `星域id, 名称, 描述` |
| `星球` | `星球id, 所属星域id, 名称, 描述, 解锁条件{前置星球:Vec<u32>}` |
| `大陆` | `大陆id, 所属星球id, 名称, 描述, 宽度:u32, 高度:u32, 生态系统预留:String` |
| `格子` | `格子id, 所属大陆id, x:i32, y:i32, 地形类型(7 种), 高度:f32, 初始迷雾:bool, 事件id:Option<u32>` |
| `事件` | `事件id, 所属大陆id, 事件类型(遭遇战/拾取/剧情节点/补给站), 事件数据:toml::Value, 所属事件链id:Option<u32>` |
| `剧情节点` | `节点id, 所属星球id, 所属大陆id:Option<u32>, 节点名称, 触发条件(4 变体), 对话序列, 后续效果(4 变体), 前置节点id列表, 是否主线` |

**这张表就是答案的模板**：Semon 的"格子"= 一个带半径 0 的节点，"事件"= 挂在节点上的内容，"事件链"= 节点间的前置依赖边。任何把 WRSK 转成"节点"的方案，只要节点带上 `(坐标, 类型, 半径, 内容, 前置边)` 五元组，就能几乎无损地映射进上述 schema。

---

### A. 宏观节点图 —— 星系 / 星球 / 地点三级节点，地表不再体素化

**定义**：把整个宇宙建模为三（或四）级节点图：`星系 → 星球 → 地点(Site)`。玩家在真空中连续飞行（这一层保留），但一旦"进入星球"，落点是**地点节点**，地表以"地点场景"呈现，不存在体素地形。

**数据结构草案**

```ron
Galaxy       { seed: u64, name: String, systems: Vec<SystemNode> }
SystemNode   { id: u32, seed: u64, name: String, pos: [f32;3],
               star_class: u8, planets: Vec<PlanetNode> }
PlanetNode   { id: u32, system_id: u32, biome: BiomeId, radius: f32, orbit: f32,
               has_surface: bool, sites: Vec<SiteNode> }
SiteNode     { id: u32, planet_id: u32, kind: SiteKind,        // Landing|Ruins|Settlement|Station|Resource
               lon_lat: (f32, f32), radius: f32, yaw: f32,
               tier: u8, loadout: SceneId, links: Vec<(u32, LinkKind)> }
LinkKind     = Orbit | Road | TradeRoute
```

**保留的体验**：星系/星球/空间站全部结构（`space.js` 2,495 行几乎不动）；贸易、科技、曲速跃迁（`main.js:1555-1755`）；程序化星球贴图与 LOD（`paintGlobe`/`updateLOD` 只吃 sampler，`main.js:1494-1505`）；空间站 81 个声明式零件；7 个 GLB 模型；程序化音频。
**失去的体验**：挖掘、放置、流水线、洞穴探索 —— 即 `world.js` 的 700 行、`player.js` 的挖掘/碰撞、`factory.js` 的矿脉开采，以及由此支撑的 **21 条任务里的 13 条**（`data.js:255-290` 中 `type:collect|place` 者）与 **34 条配方**（`data.js:122-163`，原料最终全部来自 `drops`）。

**需改写模块清单**

| 模块 | 处置 | 量级 |
|---|---|---|
| `world.js` | **删除**（962 行），仅保留 `heightAt`/`mapHeightAt`/`mapColorRGB` 作为星球外观函数（≈70 行） | 重写 |
| `player.js` | 删除碰撞/挖掘/放置/掉落（≈210 行），保留相机/生存/装备/第一人称 | 大 |
| `factory.js` | **整体删除**（1,110 行，含 300 行视觉 builder —— 可转为地点场景道具） | 重写 |
| `main.js` | 删除 `previewGroup`/`updateSurfacePreview`（46 行）、`enterPlanetSeamless` 的体素部分、`updateMarkers` 矿石标记（≈180 行）、`atmo*` 地表飞行三态可简化；保留太空层/存档/UI 桥 | 大 |
| `space.js` | 保留；`paintSurfaceRegion`（47 行）与 `setSurfaceHole`（20 行）可弃 | 小 |
| `data.js` | 保留 BLOCKS（作为地点场景的道具目录）与 ITEMS；RECIPES/TECH/QUESTS 需重写 | 中 |
| `net.js` | 删除 `blk`/`mac` 两路广播，改为地点事件广播 | 中 |

**契合度：高（但对 WRSK 是身份级变更）**
理由：`Galaxy/SystemNode/PlanetNode/SiteNode` 与 Semon 的 `星域/星球/大陆` **一一对应**，`SiteNode` 可直接落成 `格子 + 事件`。但代价是 WRSK 从"体素生存建造"变成"节点探索"，`01-semon-world.md §6.1` 已经证明 Semon 的 PVE 接口目前仅以**硬编码 `大陆id: 1`** 挂着（`src/client/ui/resources.rs:81`），所以节点化后的 Semon 侧**不缺接口、缺内容** —— 这与本方向的产出一致。

**主要风险**：这不是"重构 WRSK"，而是"用 WRSK 的太空层做一个新游戏"。开发量最大、玩家可感知的损失最集中。

---

### B. 中观地物节点 —— 地表由矿点/聚落/遗迹/事件点等节点组成，节点有半径与影响域，节点间由道路/航线连接

**定义**：**保留连续地表高度场**（walkable ground），但把"地表上的内容"全部改为节点：矿点、聚落、遗迹、坠机点、事件点、生态聚落。节点有 `radius`（物理占地）与 `influence`（影响域，决定扫描可见性/资源丰度/危险度）。节点之间用道路/航线/传送带连成图。**没有逐方块地形**，但"能走的地"还在。

**数据结构草案**

```ron
Surface      { planet_id: u32, seed: u64,
               field: HeightField,             // (lon,lat) -> (h: f32, color: rgb8)   ← 复用 World.mapHeightAt/mapColorRGB
               nodes: SparseSet<FeatureNode>,
               index: SpatialHash<FeatureNode> }

FeatureNode  { id: u64, kind: FeatureKind,                    // Ore|Flora|Ruins|Settlement|Crash|Station|Event|Landmark
               pos: (f32 /*lon*/, f32 /*lat*/, f32 /*h*/),
               radius: f32, influence: f32,                    // 占地 / 影响域
               yield_table: Vec<(ItemId, u16, f32 /*chance*/)>,// 等价于 BLOCKS.drops
               state: u8, remaining: u32,                      // 可用次数（矿脉余量 300 的等价物）
               seed: u32, links: Vec<(NodeId, LinkKind)> }

LinkKind     = Road | AirRoute | Belt | TradeRoute | EventChain
```

**保留的体验**：探索循环完整（走/飞/扫描/发现/采集）；扫描与地图（`main.js:3186-3312`、`:2688-2700`）**变得更快更准**（节点索引 range query 取代 `O(R³)` 全格扫描）；生态与危险（`biome.haz/hazRate/sky/fog/tint` 全量复用，`data.js:189-217`）；任务线可 1:1 重写（"采集碳 ×15" → "在 3 个 Flora 节点采集碳 ×15"）；机器系统可原样保留但改锚点（`miner` 放在 Ore 节点上而不是"矿石方块上"）。
**失去的体验**：逐方块挖掘与自由建造（地形不能掏洞、不能搭房子）；方块美学（"贴图变方块"这一视觉签名不再成立，改为"贴图→节点地物浮现"）；精确的建筑摆位美学。

**需改写模块清单**

| 模块 | 处置 | 量级 |
|---|---|---|
| `world.js` | 生成器重写（`genChunk` 142 行 + `buildChunkMesh` 91 行 + `stamp*` 89 行 → 节点生成 + 空间哈希，约 250 行）；**采样器 70 行原样保留**；`raycast` 换 ray-vs-AABB(21 行)；`serialize` 换节点 delta(17 行) | 中（净减约 200 行） |
| `player.js` | `collides` 换高度场碰撞 + 节点 AABB（约 60 行）；`placeTarget` 换节点表面拾取（约 40 行）；`breakBlock` 换"节点采集 + 冷却"（约 40 行） | 中 |
| `factory.js` | `minerTick` 改读节点（15 行）；`findLogInColumn` 改为"树节点"（11 行删除）；`place/remove` 仍写节点索引（约 30 行）；视觉 builders 保留 | 中 |
| `main.js` | `previewGroup`/`setSurfaceHole` 换"节点补丁生长"（新写约 150 行）；`enterPlanetSeamless` 的 `topAt`→`field.h`、`stream`→节点区驻留（约 30 行）；`doScan` 换节点查询（约 40 行） | 中 |
| `space.js` | `paintSurfaceRegion` 的 chunk 门禁换"节点区驻留"（约 15 行）；`setSurfaceHole` 保留但作用于节点补丁 | 小 |
| `net.js` | 新增 `nod` 消息 + 补丁覆盖节点 API | 中 |
| `data.js` | `BLOCKS.drops` → `FeatureKind.yield_table`（49 条映射）；ITEMS/RECIPES/TECH 基本不动 | 中 |

**契合度：高（本报告推荐方向）**
理由（逐条可核）：
1. `FeatureKind` 的 8 个取值与 Semon `事件类型`（遭遇战/拾取/剧情节点/补给站，`types.rs:1219-1224`）可建立稳定映射（Ore/Flora→拾取；Ruins→剧情节点；Settlement→补给站；Crash→遭遇战）。
2. `radius` + `influence` 天然对应 Semon 的 `格子 + 3×3 迷雾揭开`（`exploration_core.rs:100-123`，固定 3×3）；一个 FeatureNode 的 `influence` 半径可以量化成"揭开的格子数"。
3. `links`（尤其 `EventChain`）**直接就是 Semon 的 `事件链` + `事件链节点.前置节点id列表`**（`types.rs:1248-1262`）—— 这是三方向中最强的一处同构。
4. 保留了 WRSK 的核心识别度（"在地表上走、挖、造机器"），不是身份级替换。

---

### C. 微观稀疏节点 —— 保留 3D 几何，但把密集体素改为稀疏节点/实例集合（含距离场或隐式表面）

**定义**：地形不再以 `Uint8Array(16384)` 逐格存储，而是 `隐式表面（SDF/高度场）+ 稀疏节点集合`。渲染用 surface nets / marching cubes 从隐式场提取表面，物件（方块、矿、树、机器）变成**实例化节点**。**可以**保留"放置一个东西"的手感（放置 = 插入实例节点），但**不再有"把一个格子挖成空气"的稠密编辑**（除非把编辑表达为对 SDF 的局部修饰）。

**数据结构草案**

```ron
NodeWorld { planet_id: u32, seed: u64,
            field: SdfField,                       // 隐式表面：heightAt 采样 + 洞穴 sdf + 曲率
            nodes: SpatialHash<Node>,              // 稀疏实例集合
            edits: HashMap<NodeKey, NodePatch> }    // 局部修饰（建造/挖掘的落点）

Node      { type: NodeType, pos: [f32;3], rot: u8, scale: f32,
            params: SmallVec<[u32; 4]>, state: u32, owner: Option<u32> }
NodeType  = Voxel(BlockId) | Ore(OreId) | Flora(FloraId) | Structure(PrefabId)
          | Machine(MachineType) | Belt(dir) | Light | Marker
```

**保留的体验**：3D 无缝宇宙（不变）；地表轮廓与地形起伏（`hSampler` 驱动，`updateLOD`/`displaceGlobe` 零改动）；机器与流水线（节点实例）；方块美学（`Voxel(BlockId)` 仍是节点类型之一，可以用实例化方块网格渲染）。
**失去的体验**：稠密体素的确定性存档（改用节点 delta，体积可小可大，取决于建造量）；逐面 UV 的精确方块贴图（改为图集实例化，视觉接近但不完全等价）；`buildChunkMesh` 的"面剔除 + 水/发光分网格"优化路径（由隐式面提取取代）。

**需改写模块清单**

| 模块 | 处置 | 量级 |
|---|---|---|
| `world.js` | 存储层全换（`chunks` Map → `SpatialHash`；`Uint8Array` → SDF 采样 + 节点集）；`buildChunkMesh` 换 surface nets；`isCave` → SDF 项；`stamp*` 删除 | 重写 |
| `player.js` | 碰撞（SDF 梯度 + 节点 AABB）、射线（SDF 步进 + 节点相交）、挖掘/放置（节点增删 + SDF 局部修饰） | 大 |
| `factory.js` | 网格邻接保持不变，但 `at(x,y,z)` 改为节点索引查询（`key` 字符串 → 空间哈希） | 中 |
| `main.js` | `previewGroup` 换节点补丁；`scan` 换节点查询；存档换节点 delta | 大 |
| `space.js` | 基本不动 | 小 |
| `net.js` | 节点增删改的消息 + 初始快照（比当前 `mods` 大得多，需考虑分块/增量） | 大 |

**契合度：低—中**
理由：技术纯度最高，但 (1) Semon 客户端**零 3D 代码**（`01-semon-engine.md §2.4`：`Camera3d`/`Mesh3d`/`StandardMaterial`/`SceneRoot` 全库 0 命中，唯一相机是 `Camera2d`），SDF/实例化渲染栈在 Semon 侧要**从零搭**，没有任何可复用；(2) Semon 服务端是 1 请求 = 1 格移动的回合模型、协议无位姿/tick（`01-semon-engine.md §4.6, §8-11`），稠密/连续的 3D 世界状态根本无法通过现有协议同步；(3) 开发量最大（`world.js` 重写 + 玩家三系统重写 + 网络增量层）。**它是"把 WRSK 做成更好的 WRSK"，不是"接入 Semon"。**

---

### D. 门面节点（兼容层）—— 方块仍是真相，节点是索引视图

**定义**：**不改变任何现有表示**，在 `world.js` 之上新增一层节点索引与节点 API；把上层对体素的**直读**（`World.get` / `World.getDef` / `BLOCKS[World.get(...)]`）逐步收敛到节点 API。方块依然是唯一真相，节点是**面向语义的查询视图**。

**数据结构草案**

```js
const World = { /* 现有全部 API 不变 */ };

// 新增：节点视图层（约 120 行）
const NodeIndex = {
  byChunk: new Map(),      // "cx,cz" -> NodeRef[]   （区块生成时惰性建立）
  byKind:  new Map(),      // NodeKind -> NodeRef[]
};
// NodeRef: { kind, x, y, z, blockId, payload }
//   kind ∈ {Ore, Flora, Liquid, Light, Machine, Structure, Solid}
// World.nodes(kind, x, z, r) -> NodeRef[]        // 半径查询（空间哈希）
// World.nodeAt(x, y, z)      -> NodeRef | null    // 单点查询
// World.nodeDirty(x, y, z)                        // 变更通知（供索引失效）
```

**保留的体验**：100% 现有玩法与视觉（零回归）。
**失去的体验**：无（但也没有真正"去体素化"—— 这是它的本分）。
**需改写模块清单**：仅 4 个消费点 + 1 个新增文件/模块。

| 消费点 | 现状 | 改为 |
|---|---|---|
| `main.js:3186-3243` `doScan` | `O(R³)` 全格 `World.get`（R=80 时 ≈1.06M 次） | `World.nodes('Ore', x, z, R)` |
| `main.js:3246-3278` / `:3292-3312` `shipScanPOI`/`addSpacePoi` | 已用 `World.structures` | 改为 `World.nodes('Structure', …)`（语义统一） |
| `factory.js:826-847` `minerTick` + `ui.js:491` 机器面板 | `World.getDef(x,y-1,z).ore` | `World.nodeAt(x,y-1,z)`，kind=`Ore` 才开采 |
| `factory.js:672-682` `findLogInColumn` | 逐格找连续 `log` | `World.nodes('Flora', x, z, 1)`（树干成为一条 Flora 记录） |
| `creatures.js:161-175` 村民布点 | 已用 `World.structures` | 同上（可选） |

**契合度：中（作为终态）；作为迁移载体：高**
理由：它 0 风险、可独立验证（同一扫描结果 / 同一采矿产出）、并且**立刻产出一个可以与 Semon schema 对照的节点模型**。它不解决"最终接入"问题，但它把"节点"从一个抽象口号变成一份**可测试的数据结构**。这也是本报告 §5.4 推荐的第一阶段。

---

### E. 四种解读横向对比

| 维度 | **A 宏观节点图** | **B 中观地物节点** | **C 微观稀疏节点** | **D 门面节点** |
|---|---|---|---|---|
| 地表是否还存在 | 否（地点场景） | 是（高度场，可走） | 是（隐式表面） | 是（体素，不变） |
| 3D 无缝宇宙 | 保留 | 保留 | 保留 | 保留 |
| 挖掘/建造 | 无 | 保留（节点级） | 保留（实例+局部修饰） | 不变 |
| 可被 Semon 承接 | **直接**（星球→大陆→格子） | **直接**（FeatureNode ≈ 格子+事件） | 否（需先有 3D + 实时同步层） | 间接（提供语义层） |
| 改动行数（估） | ≈1,100 删除 + 700 新写 | ≈700 改 + 250 新写 | ≈1,700 重写 | **≈250**（新增 120 + 迁移 130） |
| 玩家可感知损失 | 大（身份变更） | 中（建造受限） | 小 | 无 |
| 是否解决"最终目标" | 解决（但是另一个游戏） | **解决** | 不解决 | 铺垫 |
| 契合度 | **高** | **高** | 低—中 | 中 |

---

## 4. 「无缝」到底依赖什么

### 4.1 交接代码里没有任何一次方块读取

`enterPlanetSeamless`（`main.js:1378-1462`，85 行）对世界模块的全部调用如下（逐行列出）：

| 行 | 调用 | 语义 | 是否体素特有 |
|---|---|---|---|
| 1383 | `voxelScale(planet)` | `radius * 0.004`（`main.js:1315`） | 否（纯缩放） |
| 1385-1387 | `_pDir` / `sphereDirToVoxelF` / `alt = SEA_Y + (dist-R)/s` | 球面方向 → 经度格坐标；高度反解 | 否（纯换算，`main.js:1239-1248`） |
| 1391-1392 | `localTimeAtVoxelX` + `LON_PER_BLOCK` | 入点当地时间 | 否（纯换算） |
| 1394-1396 | `tangentFrame` + `makeBasis` + `setFromRotationMatrix` | 球面切平面基（体素轴↔太空轴） | 否（纯几何，`main.js:1250-1255`） |
| **1397** | `prepPlanet(pid)` | → `World.dispose()` + `World.init(biome, seed, mods)` | **是**（体素世界装载） |
| 1399 | `detachPreview()` | 把 `World.group` 退回 `planetScene` | **是**（`main.js:1352-1359`） |
| 1402 | `buildPlanetScene()` | 重建地表场景 | 部分（持有 `World.group`） |
| **1406** | `Factory.deserialize(saved.machines)` | 机器还原（`:1085` 反查 `BLOCKS`） | **是**（间接） |
| **1408 / 1415 / 1428** | `World.topAt(x, z)` | 地面高度（船只停泊点、最小入场高度） | **否**（= 地表高度函数） |
| **1418** | `World.stream(ex, ez)` | 预载入点周边 | **是**（区块流式） |
| 1434-1447 | 姿态/速度换算 | `qVox = qBasis⁻¹ · qSpace`；`atmo.speed = min(110, Space.speed/s)` | 否（纯换算） |
| **1457** | `World.biome.haz` | 音乐模式 | 否（群系参数） |

**结论（可核）**：85 行里有 **7 行**触及体素世界，且其中 3 行（`topAt`）只需要一个 `(x,z)→y` 的地表高度函数；1 行（`biome`）只需要群系参数；真正体素特有的是 `prepPlanet` / `stream` / `detachPreview` / `Factory.deserialize` **4 行**。

**出星方向对称成立**：`finishLaunch`（`main.js:1122-1157`，36 行）的全部世界读写是：`:1124` `savePlanetState()`（存档 → 体素 RLE 间接）、`:1130-1131` `shipMesh.position.x/z * 0.004 + planet.mesh.rotation.y` → 球面经纬（纯换算）、`:1134` 位置 = 球心 + 方向 × (R + (y−SEA_Y)·s)（纯换算）、`:1140-1143` 姿态精确映射、`:1145` 速度按 `s` 换算。**除存档外，零体素依赖。**

### 4.2 三级接管的依赖逐一拆解

"贴图变方块"由三级构成（第一轮测绘已识别：`paintGlobe`/`displaceGlobe` → `updateLOD`/`buildLodTile` → `previewGroup`/`setSurfaceHole`）。逐级判定：

| 级 | 代码 | 输入是什么 | 依赖体素？ | 判定 |
|---|---|---|---|---|
| **① 整球回绘 / 浮雕位移** | `space.js:388-424`（`paintGlobe`）、`:351-384`（`displaceGlobe`） | 只接收 sampler 函数；调用方传 `World.mapColorAt`（纯噪声色）与 `World.mapHeightAt`（纯噪声高）—— `main.js:1494-1495` | **否** | `world.js:755` 原文注释：「**纯噪声地表高度（不生成区块）**：整球浮雕位移用」；`world.js:763`：「**纯噪声地表颜色（不生成区块）**」。**这一级已经完全节点化，且已在太空态零区块加载下运行** |
| **② 立方体球面 LOD 四叉树** | `space.js:184-229`（`buildLodTile`）、`:230-308`（`updateLOD`） | 同样只接收 `hSampler`/`cSampler`（`main.js:1505` 传 `mapHeightAt`/`mapColorRGB`） | **否** | 返回的是"噪声高度场 + 群系色"的球面网格，不是体素网格。硬编码仅两处基准：`:199` `lon/0.004`、`:208` `(h-16-…)` |
| **③ 近场体素皮肤** | `main.js:1306-1351`（`previewGroup`）、`space.js:113-132`（`setSurfaceHole`）、`world.js:67-111`（曲率着色器） | **直接把 `World.group`（`buildChunkMesh` 产出的 `THREE.Mesh` 集合）换个父节点挂到 `Space.scene`** | **是（按构造）** | `main.js:1324-1326`：`previewGroup.add(World.group)` 并注释「借用体素网格（太空态不渲染 planetScene）」。**这是唯一无法靠"换 sampler"解决的级** |
| **①′ 地表精绘** | `space.js:462-508`（`paintSurfaceRegion`） | `World.surfaceColorAt` | **是（弱）** | `world.js:744`：区块未加载即 `return null`；`space.js:478-486/499` 以 16×16 区块为门禁。**它不画体素网格，只是"要求区块数据已驻留"** → 换成"节点区域已驻留"即可，属弱依赖 |

### 4.3 反例分析（三个尝试推翻"无缝不依赖体素"的论证）

**反例 1：如果地表采样函数被换掉（节点地形高度与体素高度不一致），无缝会破吗？**
会。但破裂点是**采样函数不连续/不一致**，不是"体素被换掉"。
证据：`handoffDist(planet) = (HANDOFF_Y - SEA_Y) * voxelScale = 88 * radius * 0.004`（`main.js:1316`）。入星时 `alt = SEA_Y + (dist - R)/s`（`:1387`）与 `shipMesh.position.y = max(alt, topAt+40)`（`:1429`）要求 **`topAt` 与 `alt` 使用同一高度基准**。若节点地形的高度场与 `mapHeightAt` 不一致，飞船入场即穿地或悬空。
**判定**：反例成立，但结论是"**必须保持同一个连续高度场**"，而非"必须是体素"。→ 支持 §4.4 契约 ①。

**反例 2：`previewGroup` 直接搬运体素网格（`main.js:1324-1326`），这不是铁证说明无缝依赖体素吗？**
部分成立，但可被"等价替身"反驳。
证据：`updateSurfacePreview` 做三件事 —— (a) 把 `World.group` 挂进 `Space.scene`（`:1324-1326`）；(b) 用 `fade`/`grow` 让它随距离"长出来"（`:1330-1331`，并写入着色器 uniform，`world.js:95`）；(c) `setSurfaceHole(pid, fade, dir)` 让球面贴图在正对方向溶解（`:1334`，`space.js:113-132`）。
**关键观察**：这三件事**都不读方块**。它们只要求"有一个可作为 `THREE.Group` 挂载、其顶点能被 `uCurveGrow` 收缩、并且能遮住球面贴图的局部几何"。
**判定**：这是**表示无关的接口**（"可生长的局部几何补丁"），体素网格只是当前唯一实现。→ 记为 **NODE-01（high）**：**无缝的第三级需要一个"节点补丁"替身；这是实现工作量，不是原理障碍。** 但必须承认：**替换它的工程量是本重构最集中的一块（重写级）**。

**反例 3：如果地表不再是方块，`World.set` 的猴补丁（`net.js:166`）与联机会不会静默失效？**
会，而且这是**真实风险**。
证据：`net.js:165-170` 用猴补丁包裹 `World.set` 来广播方块变更；`:171-184` 包裹 `Factory.place/remove`。任何绕过这两个入口的地表变更**不会被广播**。节点化后若新增 `NodeIndex.insert/remove` 而忘记补丁，联机将**静默不同步**（无报错、无日志）。附带发现：`Factory.place` 内部调用 `World.set`（`factory.js:375`），而两者都被补丁 → **一次放置机器会广播 `mac` + `blk` 两条消息**（拆除同理：`factory.js:386` + `net.js:179`）。
**判定**：反例成立，且**与体素无关**，是"变更入口的封闭性"问题。→ 记为 **NODE-10（medium）**。

### 4.4 结论：「无缝」的必要条件（四条契约）

| # | 契约 | 当前实现（证据） | 是否体素特有 |
|---|---|---|---|
| **①** | **全域连续、无副作用的地表采样函数**：`height(lon,lat) → f32`、`color(lon,lat) → rgb8`，且**不触发任何生成/分配** | `world.js:187-193`（`heightAt`）、`:756-762`（`mapHeightAt`）、`:764-783`（`mapColorRGB`/`mapColorAt`）。注释明确"不生成区块" | **否**。这是**真正的无缝根基** |
| **②** | **随距离单调放大的表示层级阶梯**（任何距离都有东西可画，且不出现空帧） | `main.js:1330-1331`（`fade=clamp((340-d)/50)`、`grow=clamp((330-d)/165,.08,1)`）；`main.js:1493-1507`（<700 回绘+浮雕；始终 `updateLOD`）；`space.js:230-308`（四叉树 + 祖先块兜底 + 每帧构建限额） | **否**。阶梯的每一级都只吃 sampler；只有最内一级（补丁）目前是体素网格 |
| **③** | **可逆的换系换算契约**：球面方向 ↔ 地表局部坐标、高度基准、缩比、速度/姿态继承 | `main.js:1239-1248`（`sphereDirToVoxelF`/`sphereDirToVoxel`）、`:1250-1255`（`tangentFrame`）、`:1288-1305`（`computeEntry`）、`:1315-1316`（`voxelScale`/`handoffDist`）、`:1257-1259`（`SEA_Y=16`/`HANDOFF_Y=104`/`EXIT_Y=175`）、`:1130-1134`/`:1385-1387`（互逆映射）、`:1145`/`:1442`（速度换算） | **否**。全为纯数学；唯一要求是"地表表示的零高度面对应 `SEA_Y=16`" |
| **④** | **同一高度基准**（`SEA_Y=16`）贯穿采样器、LOD、浮雕、皮肤 | `space.js:208`（`h-16-0.5-skirt`）、`:373`（`h-16-1.5`）、`world.js:95`（`transformed.y = 16.0 + …`）、`main.js:1257`（`SEA_Y=16`）、`main.js:1346`（`addScaledVector(_by, -SEA_Y)`） | **否**（是数值契约） |

**明确结论**：

> **无缝交接不本质依赖体素地形。它依赖"连续的采样函数 × 单调的表示阶梯 × 可逆的换系契约 × 统一的高度基准"。**
> 体素是"表示阶梯最内一级"的当前实现，且是三级中唯一未节点化的一级（①②级已在太空态零区块加载下运行）。
> 因此本任务的技术命题可以精确地重述为：
> **「把阶梯的最内一级从『体素网格』换成『节点补丁』，并保证四条契约不变」** —— 而不是"推翻体素"。

**代价与风险（不掩饰）**：
1. 第 ③ 级的替换是重写级（`previewGroup` + `setSurfaceHole` + 曲率着色器三处协同，`main.js:1306-1371` + `space.js:113-132` + `world.js:67-111`）。
2. 视觉签名会变：`grow` 的语义是"平面方块长高"，节点地物只能表现为"浮现/生长"，视觉等价性**不可能 1:1**。这属设计决策（§6 的 D4）。
3. `Factory.deserialize` 的反查脆弱性（`factory.js:1085`）会在节点化时被触发（机器类型不再等于方块 key）→ 记为 **NODE-14**。

### 4.5 几何验证：无缝触发点必然落在"皮肤已长满"的区间

可由代码算术直接验证（球半径实测区间 105~175，`data.js:295-299` 与 `:341`）：

```
voxelScale s      = radius * 0.004                     ∈ [0.42, 0.70]        (main.js:1315)
handoffDist       = (104 - 16) * s = 88 * s            ∈ [36.96, 61.60]      (main.js:1316)
fade  = clamp((340 - d)/50, 0, 1) = 1  当 d ≤ 290                             (main.js:1330)
grow  = clamp((330 - d)/165, .08, 1) = 1  当 d ≤ 165                          (main.js:1331)
入星触发：d < handoffDist ≤ 61.60 < 165  ⇒  fade = 1 且 grow = 1
```

**含义**：入星切换发生时，体素皮肤**在数值上必然处于"完全不透明 + 完全长成"状态**。也就是说，当前的无缝设计**不是**"贴图在切换瞬间变成方块"，而是"方块早已长满，此时才把相机交给体素世界"。
→ 这为节点化提供了一个**更宽松的实现约束**：节点补丁只需在 `d ≤ 165`（约 165 世界单位）之前完成生长即可，`fade` 只需在 `d ≤ 290` 前完成溶解。**该窗口对节点补丁完全可达**（因为它只需覆盖 ~165 单位半径的局部区域，而不是整颗星球）。

出星方向：`finishLaunch` 触发于 `shipMesh.position.y > EXIT_Y = 175`（`main.js:1066`），即海拔 `(175-16)*s ∈ [66.8, 111.3]` 世界单位；与入星触发高度 `88*s ∈ [37, 62]` 之间存在 `87*s ∈ [36.5, 60.9]` 单位的**几何迟滞带**，两侧不会抖动。

---

## 5. 迁移策略

### 5.1 渐进式（保留体素，先引入节点层）= 解读 D

**做法**：新增 `NodeIndex` + `World.nodes(kind, x, z, r)` / `World.nodeAt(x, y, z)`，把 4 个上层直读点（§3.D 表）迁移到节点 API。体素表示零改动。

**前置条件**
1. 定义 `NodeKind` 枚举与 `NodeRef` 结构（`{kind, x, y, z, blockId, payload}`）。
2. 在 `genChunk`（`world.js:340-481`）末尾建立区块级节点索引（此时矿脉/装饰/结构物均已知，成本可忽略）。
3. `World.set`（`world.js:166-183`）增加索引失效通知（与 `c.dirty = true` 的既有失效路径并列）。
4. 在 `net.js:162-185` 的猴补丁中一并覆盖节点 API（否则 NODE-10 复发）。

**风险**（全部可枚举、可缓解）
| 风险 | 严重度 | 缓解 |
|---|---|---|
| 索引与体素数据漂移（"双份真相"） | 中 | 索引标记为**纯派生视图**；任何索引查询必须可退化为 `World.get` 结果；加一致性断言（开发模式逐点比对） |
| 索引内存开销 | 低 | 只索引语义节点（矿/植物/机器/结构），**不索引普通土石**，量级约为区块体积的 10⁻³ |
| 索引建立拖慢区块生成 | 低 | 与 `genChunk` 共用已有随机数流，避免二次扫描 |

**可验证 MVP**（无需任何新资产，1 天内可完成并验证）
| 验收项 | 验证方式（对照现状） |
|---|---|
| 扫描结果一致 | 同一位置同一 `scanRange` 下，`doScan` 用节点索引与用 `O(R³)` 全格扫描产出**相同标记集合**（可在控制台断言） |
| 采矿产出一致 | `minerTick` 改为 `nodeAt` 后，同一矿脉 300 次开采的产出 item 与现版相同（`factory.js:836` 的 `drops[0]`） |
| 机器面板文案一致 | `ui.js:491-495` 的"正在开采 / 下方没有矿脉"分支不变 |
| 性能不回退 | R=80 扫描从 ≈1.06M 次 `World.get` 降到节点数级（可打印计数对照） |

**→ 这是本报告推荐的第一步。** 它同时交付了"一份能与 Semon schema 对照的节点数据结构"，而这正是最终目标所需的唯一东西。

### 5.2 替换式（地表改节点）

**做法**：直接实现解读 A 或 B，删除体素。

**前置条件**
1. 节点地形的渲染路径（高度场/隐式面网格 + 实例化物件）—— **必须新写**，无现成资产。
2. 节点补丁（替代 `previewGroup`）—— **必须新写**（§4.4 契约 ② 的最内一级）。
3. 新的存档格式（节点 delta）**并加版本校验**（当前 `v:2` 从不校验，`main.js:2084`）。
4. 新的地形碰撞/射线（`player.js`）。
5. `data.js` 的 `drops → yield_table` 迁移（49 条）。
6. 任务线重写（21 条中 13 条绑方块/放置）。
7. **Semon 侧宿主就绪**：至少要有 3D 相机（当前 0 行）、输入系统（`ButtonInput` 0 命中）、固定时间步（`FixedUpdate` 0 命中）—— 见 `01-semon-engine.md §8-1/2/3`。若宿主仍是纯 2D UI 应用，则"接入"无从发生。

**风险**
| 风险 | 严重度 |
|---|---|
| 破坏 21 条任务中的 13 条与 34 条配方（挖矿是全部资源的唯一根，`data.js:12-63`） | **高** |
| 失去建造玩法（WRSK 的核心识别度） | **高** |
| 存档断代且无版本校验 → 旧档静默污染（NODE-05） | 中 |
| 联机不同步（NODE-10 在更多变更入口上复发） | 中 |
| 宿主持久不可用（Semon 零 3D） | **高** |

**可验证 MVP**（建议极小切片）
单星球、无建造、无机器：玩家在高度场地表上行走（碰撞 OK）→ 走到一个 Ore 节点采集（item 进背包）→ 打造/起飞 → 冲出大气层（`EXIT_Y`）→ 太空看到该星球被 LOD/浮雕正确渲染 → 再入回同一地点（位置/姿态/速度/当地时间继承）。**验收点：往返一次无跳变、无穿地、无空帧。**

### 5.3 混合式（节点地形 + 局部体素建造体积）

**做法**：地形 = 节点（解读 B），但玩家周围保留一个有限体素"建造体积"（如 32³ 或 64³），使建造与挖掘手感完全保留在局部；离开体积时把改动**烘焙为节点/预制件**。

**前置条件**
1. B 的全部前置；
2. 一套"体素体积 ↔ 节点"的双向转换（烘焙与还原）；
3. 体积边界处的几何缝合（否则会看到"体素块嵌在节点地表里"的接缝）。

**风险**：边界接缝与转换语义（什么时候烘焙？烘焙后还能改回来吗？）；两套表示同时存在 → 存档、联机、扫描都要双路。**复杂度高于 5.1 与 5.2 之和**，但如果"建造"是必须保留的体验，这是唯一能同时满足的方案。

**可验证 MVP**：B 的 MVP + 在落点处放一个 32³ 体积，能在其中放置/挖掉方块并保存、重载后复原。

### 5.4 三方案对比与推荐路径

| 方案 | 前置条件数量 | 主要风险 | MVP 可验证性 | 改动量（估） | 对最终目标的推进 |
|---|---:|---|---|---:|---|
| **5.1 渐进式** | 4 | 索引漂移（中） | **强**（可与现状逐项对照） | **≈250 行** | 交付"节点语义层"（必要条件） |
| **5.2 替换式** | 7（含宿主 3 项） | 玩法断链 + 宿主不可用（高） | 中（需新写渲染/补丁） | ≈950 行改 + 250 新写 | 直接产出可落库的星球内容 |
| **5.3 混合式** | 9 | 双表示接缝（中高） | 弱（依赖两套都先能用） | ≈1,200 行 | 同 5.2 且保留建造 |

**推荐路径（分期，每期都有独立可验收产物）**

| 期 | 内容 | 验收 | 依赖 |
|---|---|---|---|
| **P0** | **节点门面层（5.1）**：`NodeIndex` + `nodes()`/`nodeAt()`；迁移 `doScan`、`minerTick`、`shipScanPOI`、`findLogColumn`；节点 API 纳入 `net.js` 猴补丁 | §5.1 的四项 MVP 验收全过；无行为回归 | 无 |
| **P1** | **节点语义对齐 Semon**：把 `NodeKind` / `radius` / `influence` / `links` 正式定义，并写出 `FeatureNode ↔ (格子 + 事件 + 事件链节点)` 的映射规范（模型草案见 §3.B）；同时向用户提出 §6 的 D1/D7 | 一份规范 + 一次映射演练（把一个 WRSK 星球的节点表导出成 Semon schema 的样例数据） | P0；**Semon 侧 `星域.db` 的存在性决策（`01-semon-world.md §8.4-1`）** |
| **P2** | **节点补丁（替代 `previewGroup`）**：实现"可生长的局部几何补丁"，接管 `main.js:1306-1371` 与 `space.js:113-132` 的角色，但地形内容来自 P1 的节点表 | 太空中从 340 单位逼近到 37 单位，全程无空帧、无接缝、无穿地；与现版体素皮肤做**并排视觉对照** | P1；无宿主要求（可在 WRSK 内验证） |
| **P3** | **地表替换（5.2/5.3）**：按用户在 D1/D3 的选择执行 | §5.2 或 §5.3 的 MVP | P2 + **Semon 3D 宿主（`01-semon-engine.md §8`）** |

**为什么不直接上 5.2**：Semon 当前**没有** 3D 相机、**没有**输入系统、**没有**固定时间步、**没有**磁盘资产加载（`01-semon-engine.md §8` 第 1/2/3/4 项），且服务端无 tick/位姿同步（§8-11）。在宿主具备"能渲染一个 3D 世界"的最低能力之前，替换地表只会产出一个**没有落脚点的半成品**。而 P0 的产物（节点数据结构 + 与 Semon schema 的映射规范）**不依赖宿主**，可以立即开始。

---

## 6. 必须由用户拍板的决策点

> 以下每项均为**方向级**决策，不在本审计的授权范围内（`01-semon-engine.md §11-4` 同样把"引入实时 3D 宇宙"标为需主理人显式拍板）。

| ID | 决策点 | 选项 | 影响 |
|---|---|---|---|
| **D1** | **「节点」的语义层级** | ① A 宏观节点图（地表不体素化）<br>② **B 中观地物节点（推荐）**<br>③ C 微观稀疏节点（SDF/实例）<br>④ D 门面节点（仅作过渡） | 决定 §3 的整条路线。①直接对接 Semon 但改变 WRSK 身份；②兼顾对接与玩法；③成本最高且 Semon 无 3D 宿主；④不解决终态但 0 风险 |
| **D2** | **宿主与语言** | ① 迁到 Semon（Rust + Bevy），节点数据以 RON/SQLite 落盘<br>② 留在 WRSK（Three.js），Semon 只消费导出的节点数据<br>③ 双端共享节点数据格式，各自渲染 | ①需先补 Bevy 的 3D 相机/输入/时间步/资产加载（`01-semon-engine.md §8` 第 1-4 项），并解决协议无 tick/位姿（§8-11）；②最快见效但"接入"只是数据接入；③工程量翻倍但风险最低 |
| **D3** | **「建造」是否保留** | ① 完全保留方块建造（→ 混合式 5.3）<br>② 只保留节点级放置（预制/机器，→ 中观 5.2）<br>③ 不保留建造 | 直接决定 §5 选 5.2 还是 5.3。另需知道：21 条任务中 13 条（`data.js:255-290`）与 34 条配方（`data.js:122-163`）以"放置/采集方块"为骨架 |
| **D4** | **「无缝」的验收标准** | ① 必须保留"贴图变方块"的字面视觉签名<br>② 允许改为"贴图→节点地物浮现"（只要无加载画面）<br>③ 只要求无加载画面，视觉过渡不约束 | ①把 §4.2 第③级的替换难度推到最高（要求节点补丁在视觉上模拟方块生长）；②释放该约束（P2 的验收可放宽）；③进一步降低 |
| **D5** | **地形高度与换算契约** | ① 锁定 `SEA_Y=16 / HANDOFF_Y=104 / EXIT_Y=175 / 0.004`，节点地形以 16 为零点<br>② 改用物理单位重新定义（需重写约 39 处坐标换算与 `space.js` 的 22 处裸 `0.004`）<br>③ 保留数值但抽成跨文件共享常量（`LON_PER_BLOCK` 推广到 `space.js`） | ①风险最低，但把"体素尺度的魔法数"永久固化；②彻底但会牵动太空层 1,900 行；③是①的安全版本，**建议至少执行③** |
| **D6** | **存档与联机权威** | ① 兼容旧档（写 `v3` + 读取时校验 + 提供 v2→v3 迁移）<br>② 断代换格式（旧档不可读，明确提示）<br>③ 联机从"广播中继"改为"权威服务器"（`server.ps1` 目前无权威、无持久化） | ①当前 `v:2` 从不被读取（实测 `d.v`/`version` 0 命中），换格式必然静默错读 → 无论选 ①②都必须**加上版本校验**；③是从根本上解决 NODE-10 的唯一途径，但工作量远超本次重构 |
| **D7** | **与 Semon schema 的对齐方式** | ① 节点即 Semon 的 `格子 + 事件`（直接落 `data/星域.db`）<br>② 节点为独立层，单向导出到 Semon<br>③ 不假设对齐，各自演进 | ①需要先解决 `星域.db` **不存在且无建库脚本**的问题（`01-semon-world.md SEMON-W-001`，当前服务器静默降级为空缓存）；②是本报告推荐的安全路线；③则"接入作为世界基底"没有实现路径 |
| **D8** | **地表活动范围** | ① 全域程序化可探索（保留 WRSK 的无限世界感）<br>② 仅节点圈定的落地区域可活动（Semon `大陆{宽度,高度}` 的天然映射）<br>③ 混合（节点为孤岛，孤岛之间可飞/开航线） | ①节点密度与索引规模最大；②可直接映射为 `大陆` 并复用 Semon 的 3×3 迷雾与格子移动（`exploration_core.rs:100-123`）；③是①与②的折中，也最像 Semon 的"格子 + 航线" |

---

## 7. 发现清单（NODE-*）

| ID | 严重度 | 标题 | 证据（文件:行号 / 实测值） |
|---|---|---|---|
| **NODE-01** | **blocker（就本任务而言）** | 「无缝」的第三级（近场皮肤）是唯一与体素按构造绑定的部分：`previewGroup` 把 `World.group`（区块网格）直接换父节点挂进太空场景，并由 `setSurfaceHole` 溶解球面贴图。节点化必须提供一个"可生长的局部几何补丁"替身 | `main.js:1306-1351`（`:1324-1326` `previewGroup.add(World.group)` 并注释「借用体素网格」）、`:1352-1359`、`:1330-1331`（`fade`/`grow`）、`space.js:113-132`（`setSurfaceHole`，`:124-125` LOD 块同步下沉）、`world.js:67-111`（曲率着色器，`:95` 枢轴 `16.0`） |
| **NODE-02** | high | 「去体素化」的第一刀在代码里早已切好但不完整：`mapHeightAt`/`mapColorRGB` 注释自称"纯噪声（不生成区块）"，并已在太空态零区块加载下被三级回绘/LOD 消费；唯一残留的体素回流通道是 `surfaceColorAt` 的"区块未加载返 null" | `world.js:755-762`（`mapHeightAt`）、`:763-783`（`mapColorRGB`/`mapColorAt`）、`:742-754`（`surfaceColorAt`，`:744` 区块判定）；`main.js:1494-1495`（`paintGlobe`/`displaceGlobe`）、`:1505`（`updateLOD`）、`:1500`（`paintSurfaceRegion`）；`space.js:478-486, 499`（区块门禁） |
| **NODE-03** | high | 无缝交接的数学对体素零依赖：`enterPlanetSeamless`（85 行）中仅 7 行触及世界模块，其中 3 行只需 `(x,z)→y` 高度函数、1 行只需群系参数，真正体素特有的只有 `prepPlanet`/`stream`/`detachPreview`/`Factory.deserialize` 4 行；出星方向 `finishLaunch` 除存档外亦零体素依赖 | `main.js:1378-1462`（逐行见 §4.1 表）、`:1122-1157`、`:1239-1248`、`:1250-1255`、`:1315-1316`、`:1257-1259` |
| **NODE-04** | high | 节点化会切断"资源唯一根"：51 个 `BLOCKS[].drops` 是全部 42 个 ITEMS 的来源，34 条配方与 13 项科技的消耗项全部直连它，21 条任务中 13 条绑定"采集/放置方块"。地表不再是方块 = 整条玩法链需要重新生根 | `data.js:10-64`（51 方块，`drops:` 实测 49 处）、`:65-66`（`BLOCK_BY_ID`）、`:70-117`（42 物品）、`:122-163`（34 配方）、`:171-185`（13 科技）、`:255-290`（21 任务） |
| **NODE-05** | medium | 存档格式为"仅改动过的整块区块 RLE"（16,384 字节/块），且**版本字段写入后从不校验**：`buildSaveData` 写 `v:2`，但全库 grep `d.v` / `version` / `saveVersion` **0 命中**。节点化换格式会导致旧档被静默按新格式解析（无报错） | `world.js:897-906`（`rleEncode`）、`:907-913`（`serialize`，只存 `c.modified`）、`:348-358`（还原）；`main.js:2084`（`v: 2`）、`:2079-2102`、`:2134-2155`（`loadFrom` 无版本分支）；`net.js:101`（init 包带 `mods`）；实测 grep 0 命中 |
| **NODE-06** | medium | **节点化最大红利**：矿脉与机器本就以"节点语义"存在 —— `minerTick` 只需"下方那一格是不是矿"（`below.ore` + `below.drops[0]`），电力是**全局标量**（无电网、无距离、无连通判定），物流是**同层整数格四方向邻接**。这三者几乎不需要为节点化改动 | `factory.js:826-847`（`:828` `getDef(m.x,m.y-1,m.z)`、`:836` `drops[0]`、`:841` 采空 300 后 `World.set(...,stone.id)`）、`:14`（`power` 单对象）、`:882-905`（全表求和求 `sat`）、`:16-17`（`key`/`DIRS`）、`:224`、`:465-487`；`ui.js:491-495`（机器面板同款判定）；`data.js:107,110,112,113` |
| **NODE-07** | medium | 结构物（村庄/遗迹）**已经是声明式节点数据**（`{type,x,z,kind,name,huts,h,seed}`，种子确定性、间距去重），却被迫以 ~89 行 `stamp*` 代码压印成方块。节点化可直接删除压印代码，而全部消费方（`World.structures`）无需改动 | `world.js:202-245`（`genStructures`）、`:246-249`（`sput`）、`:250-276`（`stampHut`）、`:277-283`、`:284-330`（`stampRuin` 三形态）、`:331-338`、`:478`（`genChunk` 末尾调用）、`:959`（`get structures()`）；消费方 `main.js:3255-3260`、`:3301-3311`、`creatures.js:161-175` |
| **NODE-08** | medium | LOD 四叉树与整球浮雕**只依赖 sampler，可近乎零改动**；但存在两处未文档化的硬编码基准 `16`（= `SEA_Y`），节点地形若不以 16 为零点会整体错位 | `space.js:184-229`（`:199` `wx=lon/0.004`；`:208` `r = R+(h-16-0.5-skirt)*s`）、`:230-308`、`:351-384`（`:373` `r = R+(h-16-1.5)*s`）、`main.js:1505`（传参）、`world.js:95`（`16.0`） |
| **NODE-09** | medium | 扫描对体素做 `O(R³)` 暴力遍历：`doScan` 三层循环逐格 `World.get`，`R` 可达 80（科技增幅后），单次扫描约 **1.06M 次** `World.get`（161×161×41）；节点索引可把它降到节点数量级。**这是节点化的正向性能论据** | `main.js:3186-3243`（`:3206-3210` 三层循环、`:3211` `BLOCK_BY_ID[World.get(...)]`、`:3181-3185` `scanRange` 24/48/80）、`:3222-3227`（6 格内聚簇去重，上限 24）、`:3346-3347`（"矿被挖走则标记消散"复查 `World.get`） |
| **NODE-10** | medium | 联机靠猴补丁广播地表变更，节点 API 若未纳入补丁会**静默不同步**；且已存在冗余：`Factory.place` 内部调用 `World.set`（两者都被补丁）→ 一次放机器广播 `mac` + `blk` 两条消息（拆机器同理） | `net.js:162-185`（`:166` 包裹 `World.set`、`:171-177` 包裹 `Factory.place`、`:178-184` 包裹 `Factory.remove`）、`:125-134`（`onBlk`）、`:135-145`（`onMac`）；`factory.js:375`（`place` 内 `World.set`）、`:386`（`remove` 内 `World.set`） |
| **NODE-11** | low | 曲率着色器是"把平面体素世界弯成球"的补丁（顶点位移 `uCurveAmt*(dx²+dz²)*0.002`，枢轴硬编码 `16.0`，并按 3600 做边缘径向淡出），并给包围球加 60 单位裁剪余量。节点地形若改用真球面采样，此 hack 可直接删除（净收益）；若沿用平面局部几何则必须复刻 | `world.js:67-111`（`:95` 顶点位移与 `16.0` 枢轴）、`:98`（`smoothstep(0.0, 3600.0, …)`）、`:100`（`customProgramCacheKey='curve2'`）、`:575` / `:590`（`boundingSphere.radius += 60`）、`:813`（远景网格同款） |
| **NODE-12** | medium | 最终目标当前没有可落地宿主：Semon 侧 `data/星域.db` **不存在且无任何建库脚本**，装载失败被静默降级为空缓存（服务器照常启动）；客户端**零 3D 代码**（`Camera3d`/`Mesh3d`/`StandardMaterial`/`SceneRoot` 全库 0 命中，唯一相机是 `Camera2d`）；服务端为 1 请求 = 1 格移动的回合模型，协议无 tick/位姿/快照。「节点」是两端唯一能共享的语义，但"接入"必须先解决上述三项 | 上游已核证据：`docs/audit/01-semon-world.md §2`（`star_region_db.rs:26-48` 返回 `Ok(空缓存())`、`core.rs:118-137` 降级分支永不触发）、§5（客户端无探索界面）；`docs/audit/01-semon-engine.md §2.4`、§8（§8-1/2/3/4 缺失，§8-11 为最高阻塞） |
| **NODE-13** | low | 状态机存在 6 个**幽灵状态字面量**：`'docked'/'launching'/'dockAnim'/'stationed'/'stationWalk'/'undockAnim'` 出现在条件判断中却从未被赋值（实测 `state = '…'` 赋值 **15** 处，实际状态值仅 8 个 + 初值 `menu`）。重构前若按注释（`main.js:72` 写 `menu | planet | space | docked`）理解状态机会高估改造面 | `main.js:72`（注释）、`:2082`（`STATION_STATES` 含 5 个，其中 4 个从未赋值）、`:2106`、`net.js:253`、`:271`；字面量计数：`docked` main×1+ui×1、`launching` main×3+net×2、`dockAnim`/`stationed`/`stationWalk`/`undockAnim` 各 main×1 |
| **NODE-14** | low | `Factory.deserialize` 以"机器类型 → 方块 key 反查"还原机器：`Object.keys(BLOCKS).find(k => BLOCKS[k].machine === s.type)`。节点化后机器类型不再等价于方块 key ⇒ `find` 返回 `undefined` ⇒ `BLOCKS[undefined].machine` 抛 TypeError（且无防御）。这是节点化必须同步修掉的脆弱点 | `factory.js:1082-1091`（`:1085` 反查、`:1086` `place(...,blockKey,…)`）、`place` 内 `factory.js:359`（`BLOCKS[blockKey]`）、`:361`（`def.machine`）；调用点 `main.js:1406`、`:1534` |
| **NODE-15** | low | 换算常数从未跨层共享：`LON_PER_BLOCK = 0.004` 定义在 `main.js:1195` 且在 `main.js` 内被引用，而 `space.js` 在 22 处（坐标换算约 19 处）**全部硬编码裸 `0.004`**，一次都未引用该常量。节点化若不先收敛该常量，会引入第二套坐标系 | `main.js:1195`（定义）、`:1198, 1211, 1392, 2194, 2265, 2301, 2328, 2538`（引用）；`space.js:187, 199, 203, 212, 323, 329, 343, 359, 367, 370, 400, 403, 411, 466, 468, 470, 493, 498, 500`（裸值）；实测 `LON_PER_BLOCK` 在 `space.js` 出现 **0** 次 |

---

## 附录 A：可复现的只读取证命令

以下命令均为**只读**，未修改任何文件。中文正文一律不经控制台打印。

**A1 — 第一方 JS 逐文件行数/字节（本报告 §1.1 口径：`ReadAllLines`）**

```powershell
$p="C:\Users\Administrator\Game\test\semon-n\wrsk\js"
foreach($f in Get-ChildItem $p -Filter *.js | Where-Object { $_.Name -notin @('three.min.js','GLTFLoader.js','SVGLoader.js','models.js') }){
  $l=[System.IO.File]::ReadAllLines($f.FullName)
  "{0,-14} lines={1,6} bytes={2,8}" -f $f.Name,$l.Count,$f.Length
}
# 注意：不要用 Get-Content | Measure-Object -Line —— 实测它把 main.js 算成 3685（漏空行），
#       ReadAllLines 为 3841，与第一轮测绘一致。
```

**A2 — 跨模块耦合矩阵（§1.1 表）**

```powershell
$p="C:\Users\Administrator\Game\test\semon-n\wrsk\js"
foreach($f in Get-ChildItem $p -Filter *.js | Where-Object { $_.Name -notin @('three.min.js','GLTFLoader.js','SVGLoader.js','models.js') }){
  $t=[System.IO.File]::ReadAllText($f.FullName)
  "{0,-14} World={1,4} Space={2,4} Factory={3,4} BLOCKS={4,3} BLOCK_BY_ID={5,3}" -f $f.Name,
    ([regex]::Matches($t,'\bWorld\.[A-Za-z_]+')).Count,
    ([regex]::Matches($t,'\bSpace\.[A-Za-z_]+')).Count,
    ([regex]::Matches($t,'\bFactory\.[A-Za-z_]+')).Count,
    ([regex]::Matches($t,'\bBLOCKS\b')).Count,
    ([regex]::Matches($t,'\bBLOCK_BY_ID\b')).Count
}
```

**A3 — `0.004` / `LON_PER_BLOCK` 计数（§1.2、NODE-15）**

```powershell
$p="C:\Users\Administrator\Game\test\semon-n\wrsk\js"
foreach($f in Get-ChildItem $p -Filter *.js | Where-Object { $_.Name -notin @('three.min.js','GLTFLoader.js','SVGLoader.js','models.js') }){
  $t=[System.IO.File]::ReadAllText($f.FullName)
  "{0,-14} 0.004={1,3}  LON_PER_BLOCK={2,2}" -f $f.Name,
    ([regex]::Matches($t,'0\.004')).Count, ([regex]::Matches($t,'LON_PER_BLOCK')).Count
}
```

**A4 — 存档版本字段是否被校验（NODE-05）**

```powershell
# 工具侧：grep  pattern="d\.v\b|\.v\s*[=!<>]|saveVersion|version"  path=wrsk/js/main.js
# 实测：0 命中 —— 即 main.js:2084 写入的 v:2 从未被读取
```

**A5 — 幽灵状态字面量计数（NODE-13）**

```powershell
$p="C:\Users\Administrator\Game\test\semon-n\wrsk\js"
foreach($s in @('docked','launching','dockAnim','stationed','stationWalk','undockAnim')){
  $n=0; $files=@()
  foreach($f in @('main.js','station.js','net.js','ui.js','space.js')){
    $c=([regex]::Matches([System.IO.File]::ReadAllText("$p\$f"),"'$s'")).Count
    if($c -gt 0){ $n+=$c; $files+="$f($c)" }
  }
  "{0,-14} total={1,3}  {2}" -f $s,$n,($files -join ' ')
}
# 对照：state = '…' 赋值点 grep  count → 15 处（实际状态值 8 个 + 初值 menu）
```

**A6 — 无缝交接的体素调用点核查（NODE-03）**

```powershell
# 工具侧：read main.js offset=1378 limit=85  → 逐行核对 World.* 调用（见 §4.1 表）
# 工具侧：read main.js offset=1122 limit=36  → finishLaunch
# 关键行：1130-1131（经纬换算）、1387（高度反解）、1418（stream）、1408/1415/1428（topAt）
```

---

## 附录 B：本报告的显式边界与未验证项

1. **未运行任何代码**。全部结论来自静态阅读与只读计数；**未执行** `cargo build` / `cargo test` / `cargo check`（项目铁律禁止），**未在浏览器中打开 WRSK**，**未运行任何 JS 片段**。因此"节点化后行为等价""性能提升多少"均为**基于代码结构的推断**，非实测。
2. **性能数字是复杂度推断，不是基准**。§2 表中 `doScan` 的"≈1.06M 次 `World.get`"是 `(2R+1)² × 41`（R=80）的算术结果，**未计时**；"节点索引降到节点数量级"是数据结构层面的必然，但未验证节点索引的实际规模与建立开销。
3. **`models.js` 未被整体读取**（11 MB）；本报告未依赖其内部内容，仅在需要引用模型消费点时引用上游 `01-wrsk-assets.md`。
4. **`ui.js`（1,561 行）与 `station.js`（424 行）未逐行审计** —— 仅在需要证明具体耦合点时定点引用（`ui.js:491-495` 机器面板；`station.js` 的 `Space.*` 引用计数）。因此 §2 的依赖表对 UI 层与空间站内步行流程**可能不完整**（但这两者与地表表示的相关性经抽样判定为低：`ui.js` 对 `World.*` 仅 1 处、`station.js` 对 `World.*` 为 0）。
5. **§2 的"返工量级"与 §2.2 的行数折算均为估算**（依据逐行定位的行号段长度），不是实测工时；量级定义已在 §2 开头声明。
6. **§3 的数据结构草案是设计提案，不是现有代码**。文中已明确标注"草案"；请勿把 §3 的 RON 片段当作已存在的定义（任务约束第 3 条）。
7. **上游两个 Semon 报告的结论被本报告引用但未被重新验证**：`01-semon-world.md`（`星域.db` 不存在、客户端无探索界面）与 `01-semon-engine.md`（纯 2D UI、零 3D、无 tick/位姿同步）的原始证据为 `src/**/*.rs` 行号，本报告**未重新 read 那些 Rust 文件**（本任务范围为 WRSK + 影响面评估）；引用时均标注了来源章节。
8. **未做视觉对照试验**。§4.5 的"皮肤已长满"结论是纯算术（`fade`/`grow` 阈值 vs `handoffDist`），未在运行中的游戏里观测；若实际渲染顺序或 `fade` 语义与代码字面不同，该结论需重新评估。
9. **`cargo`/`git` 等外部工具未使用**；本会话为子代理只读会话，未申请任何沙箱升级。
