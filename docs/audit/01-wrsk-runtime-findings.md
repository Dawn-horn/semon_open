# WRSK 运行时测绘发现（第一轮，`W-SPACE-*` / `W-WORLD-*` / `W-GAME-*`）

> **性质**：本文件是审计第一轮「WRSK 太空层 / 体素地表层 / 玩法数据层」三路测绘的**发现归档**。
> 三份原始报告在传输中越过了显示上限被截断，故此处以发现表形式完整落盘，避免审计证据丢失。
> **编号口径**：为与后续分册（`NODE-` / `BEVY-` / `INT-` / `SEMON-W-` / `SEMON-E-` / `ASSET-`）区分，第一轮的三组发现统一加 `W-` 前缀。
> **取证方式**：只读 `read` / `grep` / `glob`；未执行 `cargo build` / `cargo test` / `cargo check`；未运行任何 JS。
> **交叉分册**：与 `02-node-refactor.md`（方块→节点）、`02-bevy-port.md`（迁移 Bevy）并读；本文件保留的是那两份分册**未逐条收录**的运行时缺陷与结构性事实。

---

## 一、太空层与无缝衔接（`W-SPACE-*`）

**模块规模**：`space.js` 2,495 行 / 84 个函数 / 31 个模块级 `let`；`main.js` 3,841 行 / 142 个函数 / 73 个模块级 `let` + 50 个 `const`；`station.js` 424 行 / 14 个函数。

| ID | 严重度 | 标题 | 证据 |
|---|---|---|---|
| **W-SPACE-1** | high | 星球数据**双源真相**：可变全局 `SYSTEM_PLANETS` 与 `Space.planets` 烘焙副本并存，且索引与 id 混用（等价仅因 `id: i` 写死） | `data.js:302`（`let SYSTEM_PLANETS`，被 `setGalaxy` `:357-359` / `resetGalaxy` `:306-309` 原地重写）；`space.js:1800`（`init()` 烘焙）；`main.js:2162` 调 `Space.enter(currentPlanet)` 而 `space.js:1937` 用数组下标；`main.js:1127` 又用 `find(p => p.def.id === pid)`；`data.js:337`（`id: i`） |
| **W-SPACE-2** | high | 核心尺度常量 `0.004` 在两层共约 39 处硬编码（`space.js` 约 22、`main.js` 约 20，扣除非坐标用途），已命名的 `LON_PER_BLOCK` 是 `main.js` 私有且 `space.js` 引用 0 次 | `main.js:1195`（定义）、`main.js` 20 处裸值；`space.js:187/199/203/212/323/329/343/359/367/370/400/403/411/466/468/470/493/498/500` |
| **W-SPACE-3** | high | 每次曲速/换星球**重建场景而不释放 GPU 资源**：`disposeScene()` 只做 `scene.remove` + 置 `null`，从不 `dispose()` 几何/材质/`CanvasTexture`，也不处理 `p.lodTiles` | `space.js:1944-1966`、`:2070-2071`（曲速时 `disposeScene(); init();`）、`init()` `:1755-1932`（新建 3000 点星空 + 恒星球 + 每行星 3 层球体 + 3 张画布贴图 + 90 簇小行星）；`main.js` 全文仅 3 处 `dispose`（`:3086`/`:3105` 跃迁尘、`:1274` 是 `world.dispose`）；`main.js:100` `buildPlanetScene` 同样不释放 |
| **W-SPACE-4** | high | 「无缝」控制器**完全融在 `main.js`**，未成模块；`space.js` 对 `World.`/`BLOCKS.` 引用为 **0**，体素数据仅经 4 个 sampler 回调注入 | `main.js:1063/1064/1494/1495/1500/1505`（`mapColorAt`/`mapHeightAt`/`mapColorRGB`/`surfaceColorAt` 回调）；`main.js` 中 `World.*` 95 处、`Space.*` 171 处；`seamlessApproach` `:1464-1554`、`enterPlanetSeamless` `:1378-1462`、`updateAtmo` `:938-1070` 与状态机同住一个 3,841 行闭包 |
| **W-SPACE-5** | medium | 状态机注释与实现不一致，`launching` 是死状态、`launchAnim` 是死变量 | `main.js:72` 注释 `menu \| planet \| space \| docked`；实际赋值 15 处、实际状态值 8 个 + 初值 `menu`；`'docked'` 从未赋值；`'launching'` 从未赋值 ⇒ `main.js:2905-2922` 整段不可达（若可达 `:2906` `launchAnim.t += dt` 即空引用） |
| **W-SPACE-6** | medium | **时间模型双源**：`dayTime` 累加时钟与由星球自转几何反推的本地时钟并存，周期常数分列两处、仅靠注释约定同步 | `main.js:75`（声明）、`:2188`（`dayTime += dt/DAY_LEN`）、`:76`（`DAY_LEN=480`）；`main.js:1207-1212`（`localDayTime()`）、`space.js:2225-2229`（`p.mesh.rotation.y += dt*(2π/PLANET_DAY)`）、`space.js:12`（`PLANET_DAY=480`）；HUD 时钟走后者（`main.js:2360-2361`）；存档恢复需重算（`main.js:1392`） |
| **W-SPACE-7** | medium | 入星/出星的**球面↔体素逆映射是两处独立手写公式**，仅靠人工保持等价；`clamp` 边界 `±1.15` 在 7 处重复维护 | 出星 `main.js:1130-1134`（手写 `lon = x*0.004 + rot.y`、`lat = clamp(z*0.004, ±1.15)`）；入星 `main.js:1385-1396`（走 `sphereDirToVoxelF` `:1239-1248`）；边界重复于 `:1131/1235/1240/2266/2439/2650/2697` 与 `WRAP_Z` `:964` |
| **W-SPACE-8** | medium | 太空层直接依赖 `window` 全局（`Player` / `Sound` / `UI` / `Game`），未走注入；太空致死被刻意关闭 | `space.js` 引用 `Player` 14 处：`:2262`（`Player.countItem('tritium')`）、`:2268`（`removeItem`）、`:2297`/`:1548`（`Player.damage` 与 `Player.stats.hp`）、`:2397-2398`（`addItem`）；`:2297`、`:1548` 注释明示 HP+盾压到 1 即停 |
| **W-SPACE-9** | medium | 空间站行走**复用星球 FPS 的同一 `Player` 单例**，站内与地表状态互相污染 | `station.js:227-228`（写 `Player.yaw`/`Player.pitch`）、`:310-313`（扣 `Player.stats.jet`）、`:327`（`Player.pos.copy(w.pos)`）；同一 `Player` 也是星球态主控（`main.js:2823-2832` 用 `Player.pos` 驱动 `World.stream`） |
| **W-SPACE-10** | low | 遗留状态与缺省 `null` 保护：`npcShips` 死数组；`nearestTarget`/`aheadInfo` 直接解引用 `station`，而 `disposeScene` 后 `station = null` | `space.js:17`（`let npcShips = []`，注释「兼容遗留」，仅 `:1949`/`:1954` 出现）；`space.js:2437`、`:2467`（无 `null` 检查）；`space.js:1957`（`station = null`） |
| **W-SPACE-11** | low | 区块加载代理判定是**隐式的跨模块不变量**，注释声称与实现不完全对应 | `space.js:478-486`（用区块中心一列 `((wx>>4)<<4)+8` 的 sampler 结果代表整个 16×16 区块已加载）、`:499`（据此跳过）、注释 `:460`（声称「只绘制完整区块」）；该代理仅在 `world.js:342-345` 原子写入整块时成立，两模块间**无契约声明** |

**太空实体与更新入口（测绘事实）**：恒星 `space.js:1785`（`SphereGeometry(SUN_R=450)`）+ `:1788-1795` 双层日冕精灵，更新 `:2284` 自转 / `:2286-2291` 不可穿越 / `:2292-2300` 高温扣血；背景星空 `:1779`（`mulberry32(777)`，3000 点）；行星 `:1800-1877`（`planetTexture` + `SphereGeometry(radius,64,32)` + 大气光晕 `1.23R` + 扫描全息罩）；空间站 `buildStation` `:800`、`tickStation` `:1178`（由 `:2337` 与 `main.js:3111` **两处驱动**）、碰撞 `resolveStationCollision` `:1113`；小行星 `:1887-1905`（`mulberry32(4242)`，90 簇）；访客舰队 `spawnVisitors` `:1378` → `spawnOneVisitor` `:1358`，更新 `tickVisitors` `:1434-1563`（cruise/dockin/parked/dockout/combat + 补员）；弹幕 `fireBolt` `:2190` ← `shoot` `:2202`，更新 `:2357-2414` 与 `:1535-1553`。

**星系生成（测绘事实）**：`HOME_GALAXY_SEED = 7777`（`data.js:304`）；`generateGalaxy(seed)`（`data.js:319-354`）产出 4~7 颗行星、位置 `dist ∈ [800,3200]`、`el ±350`、`radius ∈ [105,175]`、`id = i`；16 群系池、30 名字池去重；保证至少一颗富碳星球；空间站位置随机；市场波动写入 `market`。

---

## 二、体素地表层（`W-WORLD-*`）

**模块规模**：`world.js` 962 行 / 51 个函数（平均 18.9 行）；最大函数 `genChunk` `:340-481`（142 行）、`buildChunkMesh` `:507-597`（91 行）、`stampRuin` `:284-330`（47 行）。

| ID | 严重度 | 标题 | 证据 |
|---|---|---|---|
| **W-WORLD-1** | high | 区块数据**无逐出策略**，视距拉满时内存量级失控 | `world.js:40`（`CHUNK=16, WORLD_H=64, CHUNK_CELLS=16384`）、`:344`（`new Uint8Array(16384)`）；默认 `GEN_R=17` → 1,225 块 ≈ 20.1 MB；`setViewDist` 拉满 `GEN_R=65` → 17,161 块 ≈ **268 MiB**（`world.js:43-46`） |
| **W-WORLD-2** | high | 区块生成/网格化预算**硬编码且不随视距与速度自适应**，高速飞行地形必然落后 | `world.js:625`（`genBudget=4`）、`:626`（`meshBudget=2`，硬编码），`:627-644` 按切比雪夫环由近及远消耗；`main.js:956-961` 大气内速度上限 110 格/s（`main.js:1442` 亦设 110）≈ 7 区块列/s，而预算仅 240 块/s；初始填充 `pregen(radius=4)` 仅覆盖 9×9 区块 |
| **W-WORLD-5** | high | `buildChunkMesh` **逐格逐面 `getDef`**，无邻块缓存、无 greedy meshing | `world.js:516-518`（三重循环 16,384 格）、`:543`（每格对 6 面各调一次 `getDef`，最坏 **98,304 次 Map 查找/块**）、`:551-562`（每面即时 push）、`:601-607`（每新建块 `clone` 一份地形材质） |
| **W-WORLD-6** | high | `topAt` **无条件同步 `genChunk`**，可绕过流式预算在任意距离生成区块 | `world.js:717-725`（首行即 `genChunk(cf(x),cf(z))`，再从 `y=63` 逐格 `getDef`，O(64) 次、无高度图缓存）；调用点 `main.js:2546-2551`（地图选点标记，任意远坐标）、`creatures.js:296`（**每生物每帧**）、`factory.js:673/710`、`main.js:973/1073` |
| **W-WORLD-7** | medium | `Factory.tick` **全量遍历机器且无距离门控**，远处机器持续改写世界 | `factory.js:882-916`（`for..of machines.values()`）、`:826-841`（`minerTick` 每 tick 读 `World.getDef`，每 300 次沉积调 `World.set` 换岩石，不判距离） |
| **W-WORLD-8** | medium | 机器被「体素 id + `Factory.machines`」**双表示**；`net.js` 包装 `World.set` 丢参并双广播 | `factory.js:375`（`place` 内 `World.set`）、`:386`（`remove` 内 `World.set`）、`world.js:522`（`if (def.machine) continue` 使机器隐形但仍有碰撞，`player.js:548`）；`net.js:165-170`（包装丢第 5 参 `silent`，且放机器同时广播 `blk` 与 `mac`） |
| **W-WORLD-9** | medium | `tickFar` **每顶点重复计算两次高度**；模拟地形与真实地形语义不同 | `world.js:844-852`（每帧最多 10 行 × 129 列，每顶点先 `mapHeightAt` 再 `mapColorRGB`，后者内部**又调 `heightAt`**）；`heightAt` `:187-193` 含 5+3+2 个 `fbm2` 倍频；`mapColorRGB`/`mapHeightAt` 只由 `biome.grass/water/海平面` 决定，不反映洞穴、树木与玩家改动 |
| **W-WORLD-10** | low | `heightAt` **不含 biome**：同种子在不同生态星球得到完全相同的地形形态 | `world.js:187-193`（只读 `noise.fbm2`，全程不引用 `biome`）；`biome` 仅在 `genChunk` 决定方块种类（`:360-361`）、海滩（`:364`/`:376`）与水位 `SEAB`（`:363`） |
| **W-WORLD-11** | low | UI/注释宣称「无限」视距与代码的**有界实现**不符 | `main.js:28`（注释「拉满 = 无限（64 区块渐进生成）」）、`main.js:3704`（显示「∞ 无限」）、`wrsk/game.html:312` 与 `wrsk/index.html:312`（文案）；而 `world.js:43-46` 只是把 `MESH_R` 固定为 64 |
| **W-WORLD-12** | low | 代码卫生：恒真条件、`fadeIns` 无清理、入口 HTML 完全重复 | `world.js:634`（`(!c.mesh && c.dirty \|\| c.dirty)` 由吸收律恒等于 `c.dirty`）、`:937-947`（`dispose()` 未清空 `fadeIns` `:600`）；`wrsk/index.html` 与 `wrsk/game.html` 字节完全相同（见 `ASSET-08`） |

**体素表示（测绘事实）**：`Uint8Array(CHUNK_CELLS=16384)`，`lidx = (y*16+z)*16+x`；区块 key `"cx,cz"`，`cf = floor(v/16)`；`World` 对外导出 **31 个符号**（`world.js:949-960`），被 **6 个文件、131 处**调用；存档格式 `{seed, mods:{"cx,cz":[run,val,…]}}`（仅 `modified` 区块），`serialize()` 每次全量扫描。

---

## 三、玩法数据、工厂、存档与联机（`W-GAME-*`）

**静态数据规模（实测）**：`BLOCKS` 51、`ITEMS` 42、`RECIPES` 34、`TECH` 13、`QUESTS` 21、`BIOMES` 16、`TRADE_GOODS` 23；无 `PLANET_TYPES` 表（星系由 `generateGalaxy` 程序化生成）。方块字段：`id/name/hard/tiles(6 向)/solid/transparent/fancy/ore/glow/cross/machine/lowbox/liquid/drops`。`factory.js` 共 **14 类机器**，`tick` 0.1 s。

| ID | 严重度 | 标题 | 证据 |
|---|---|---|---|
| **W-GAME-1** | **blocker** | 存档持久契约**绑定 `BLOCKS` 数字 id 与 machine 字符串**，反查全无校验 | `world.js:897-912`（整块 `Uint8Array` RLE 落盘）、`:165`（`getDef` 用 `BLOCK_BY_ID[...] \|\| BLOCKS.air` **静默降级**）、`:521`（`BLOCK_BY_ID[id]` 无兜底）；`factory.js:1085`（`Object.keys(BLOCKS).find(k => BLOCKS[k].machine === s.type)` 找不到即 `undefined` → `:359` `BLOCKS[blockKey]` 抛 `TypeError`） |
| **W-GAME-2** | high | 存档写了 `v:2` 却**从不校验，无版本迁移机制** | `main.js:2084`（`v: 2`）、`:2134-2156`（`loadFrom` 全程不读该字段，缺失项一律 `\|\|默认值`）；全仓唯一迁移是 `main.js:2052-2070`（单槽 `starforge_save1` → `starforge_sv_legacy`） |
| **W-GAME-3** | high | 任一次改动都使**整块 16,384 格区块全量 RLE**，叠加 `localStorage` 单条 JSON 有配额风险 | `world.js:166-173`（任何 `set` 置 `c.modified`）、`:908-911`（整块 `rleEncode`，与改动格数无关）；`main.js:2124`（整档 `JSON.stringify` 进 `localStorage`）、`:2128`（已预置「存储空间不足」提示）、`:2090`（`galaxyArchives` 跨星系累积） |
| **W-GAME-4** | high | 联机**无权威、无持久化**；`init` 只含主机当前已加载区块，换星球不重发，角色无仲裁 | `wrsk/server.ps1:113-117`（`Broadcast` 原样转发）、`:203-233`（主循环不保存任何世界状态）；`net.js:92-103`（`buildInit` 只带 `World.serialize().mods`）、`:106-108`（`onWorldReady` 仅 `main.js:496`/`:2176` 触发）；主/客角色由客户端按钮决定（`net.js:59-68`） |
| **W-GAME-5** | high | 联机同步面**过窄**：科技/任务/背包/星币/市场与机器运行态不同步，`pending` 队列无上限 | `net.js:112-123`（仅 6 种消息）、`:93-103`（`init` 不含 `techState`/`questIdx`/`flags`/背包/`credits`/`market`）；机器运行态只在 `init` 一次性下发；`pos` 以 10 Hz 广播（`:262`）；`pendingBlk`/`pendingMac` 按星球无上限累积（`:132-133`、`:143`） |
| **W-GAME-6** | medium | 联机世界与单机存档**完全解耦**：访客可把主机世界存成自己的独立档 | `main.js:504`（`joinGame` 置 `activeSaveKey=null`）、`:510-516`（重置科技/任务/背包/星币）、`:519-522`（把主机 `init` 的 `mods`/`machines` 写进 `visitedPlanets`）、`:2131`（`save()` 可写入访客自己的槽位）；`server.ps1` 无任何落盘 |
| **W-GAME-7** | high | **玩法全链以方块为根**：去方块化后采集/配方/科技/任务/经济同时失效 | `data.js:12-63`（`BLOCKS.drops` 是全部资源唯一根，`drops:` 实测 49 处）、`:124-162`（34 配方原料）、`:172-184`（13 科技消耗）、`:256-289`（21 任务中 7 条 `collect` + 6 条 `place`）、`:245`（23 商品）；`factory.js:828-841`（`minerTick` 读下方方块 `ore`）、`:745-769`（`lumberbot` 读 `log`/`leaves`） |
| **W-GAME-8** | medium | **电力是全局标量、物流靠同层整数网格邻接**，缺少空间化模型 | `factory.js:882-905`（tick 内对 `machines` 全表求和得 `sat`，无电网/无缆线/无距离衰减；太阳能仅按 `dayFactor` `:887`，风机按海拔 `:876-880`）；机器一律 `key(x,y,z)`（`:9`、`:16`），邻接仅同层或 `y-1` 四方向（`:454-461`） |
| **W-GAME-9** | medium | `saveBeaconState` **缺 `worldLoadedFor` 守卫**，可把当前星球地形写进另一颗星球的档案 | `main.js:1261-1270`（无条件写 `visitedPlanets[pid]`）对比 `main.js:2079-2081`（`buildSaveData` 明确要求 `worldLoadedFor === currentPlanet`）；调用点 `player.js:905`、`ui.js:643/658` 依赖 `pid = currentPlanet` 默认值 |
| **W-GAME-10** | medium | WRSK **全仓零文档**，且同一系统在不同表里命名不一致 | `docs/`、`okf/`、`README.md` grep `WRSK\|STARFORGE\|wrsk` **0 命中**；`data.js:178`（`TECH.power.name = '清洁能源'`）vs `data.js:272`（任务描述写「光伏能源」）vs `data.js:248`（蓝图名「蓝图：光伏能源」） |
| **W-GAME-11** | medium | 单项改动缺少**不可变快照**语义：`serialize()` 每次全量扫描所有区块，代价随视距增长 | `world.js:907-913`（遍历全部 `chunks` 挑 `modified`）；`main.js:2124`（整档重排） |

---

## 四、把这批发现折算成"重构必须处理的东西"

| 类别 | 发现 | 归属分册 |
|---|---|---|
| **方块→节点 必须先做的清理** | `W-SPACE-2`/`W-SPACE-7`（坐标常量与互逆映射收敛）、`W-GAME-1`/`W-GAME-2`（存档版本与反查加固）、`W-WORLD-8`（机器双表示） | `02-node-refactor.md` §2.3、§6 D5/D6 |
| **迁移 Bevy 之前必须修的运行时缺陷** | `W-SPACE-3`（GPU 泄漏）、`W-WORLD-1`/`W-WORLD-2`/`W-WORLD-5`（内存与网格化瓶颈）、`W-WORLD-6`（`topAt` 绕过预算）、`W-GAME-4`/`W-GAME-5`（联机面） | `02-bevy-port.md` §5 R2/R8 |
| **与最终目标无关但会在集成时放大** | `W-SPACE-9`（`Player` 单例跨状态共享）、`W-SPACE-8`（`window` 全局耦合）、`W-GAME-9`（竞态写档） | `02-integration.md` §5 |
| **只需清理、无架构影响** | `W-SPACE-5`/`W-SPACE-10`（死状态与 `null` 保护）、`W-WORLD-11`/`W-WORLD-12`（文案与死条件）、`W-GAME-10`（命名一致） | 本文件 |
