# 对抗校验报告（verifier / `VER-`）

> **角色**：对抗校验员。职责是**独立复核、证伪与纠偏**，不附和上游结论。
> **对象**：`docs/audit/` 下的上游产物（`01-wrsk-assets.md`、`01-semon-world.md`、`01-semon-engine.md`、`02-node-refactor.md`、`02-bevy-port.md`、`02-integration.md`，以及本次核查中在工作区发现的**未被列入任务清单**的 `00-审计总报告.md`、`01-wrsk-runtime-findings.md`）。
> **方法**：只读。用 `read` / `grep` / `glob` 与只读 PowerShell 计数独立取证；**未执行** `cargo build` / `cargo test` / `cargo check`（项目铁律），**未运行** WRSK 或任何 JS，**未修改任何既有文件**。本文件为本次任务唯一新建文件。
> **行号约定**：正文中 `文件:行号` 均为本工作区实际行号，可直接 `read` 复核。附录 A 给出本次全部取证命令（可复现）。
> **判定口径**：
> - `confirmed` = 独立取证与断言一致；
> - `confirmed (附修正)` = 结论方向成立，但断言/证据链中存在需更正的表述；
> - `refuted` = 独立取证与断言不符；
> - `unverifiable` = 本会话能力/授权范围内无法判定。

---

## 0. 执行摘要

### 0.1 verdict 统计

| verdict | 数量 | 涉及编号 |
|---|---:|---|
| `confirmed` | **20** | 1a–1c、2a–2c、3a–3c、4a、4d、5a–5c、6a–6c、7a、7b、8c |
| `confirmed (附修正)` | **3** | 4c、7c、8a |
| `refuted` | **3** | **4b**（"LOD 回绘依赖体素"）、**8b**（BEVY-03"构建环境文档自相矛盾"）、**9-01**（"近场皮肤 ≈1,300 行"） |
| `unverifiable` | **1** | 9-07（`belt_turn`/`painters` 死代码的运行时可达性） |
| **合计** | **27** | 另有 9-02～9-06、9-08 共 6 项次要矛盾/推断，见 §3 |

### 0.2 三条最重要的纠偏（对上游结论的修正）

1. **`BEVY-03`（blocker）不成立 → 应降级为 medium。** 上游（`02-bevy-port.md:578`、并被 `00-审计总报告.md:31` 提升为"三个 blocker"之一）称 `docs/architecture/构建环境.md` **自相矛盾**（`:3`/`:392` 说"已修复"vs `:17-21` 说"当前失败"）。实测该文档**内部自洽**：`:13` 已在失败表标题上标注"（⚠️ 已修复，见 §1.4）"，`:21` 是**历史窗口**的陈述（"升级提交之后…从未成功编译过"），`§1.4`（2026-08-11）给出根因（PATH 顺序→PortableGit DLL 抢占 `cc1.exe`）、修复方式与"`cargo build` 0 error"的回归结果，`§七` 风险表 `:392` 再次确认"T1-1 已处理…`cargo build` 0 error"。**真正残留的缺口是另一条**：`:393` 记录**测试代码**因 TLS 提交 `8be887f` 引入 `tls`/`重连令牌` 字段未同步而 E0063 编译失败、阻塞全部测试入口（标注"待工程侧修复"）。上游把"文档写清了历史与现状"误读为"文档自相矛盾"，并把一个可读的缺口升级成 blocker。

2. **`NODE-02`/`00-总报告 §4.1` 的证据链有一环不成立**：其称 `mapHeightAt`/`mapColorRGB`"**已经在太空态、零区块加载的情况下**被 `paintGlobe`/`displaceGlobe`/`updateLOD` 直接消费"。**采样器本身不含区块读取**这一点成立（见 §1 断言 4），但**"零区块加载"是错的**：调用路径上 `main.js:1486` 的 `prepPlanet(best.def.id)` 会执行 `World.init()`，`:1489-1490` 随之 `World.stream(...)` 生成区块，**都发生在 `:1494-1495`、`:1505` 消费采样器之前**。正确的表述是"采样器**不读**区块数据"（`mapHeightAt`/`mapColorRGB` 只访问 `noise`/`biome`/`BLOCKS`），而非"运行在零区块环境"。

3. **`00-总报告 §1.1` 把"重构改动面"误挂到"近场皮肤"上**：原文"真正与体素按构造绑定的只有**近场皮肤这一级**（约 1,300 行，占第一方 13,436 行的 9.7%）"。而 `02-node-refactor.md:142` 的 ≈1,300 行是**整个节点化重构的去重后改动面合计**（含 `world.js` 生成器/网格化 `≈700`、`main.js ≈490`、`player.js ≈210`、`factory.js ≈120`、`space.js ≈90`、`net.js ≈75`）。`02-node-refactor.md:110` 明确 **`#11 体素皮肤` 的重写量级是单点级、且 `#2 网格化` 与 `#5 挖掘/放置` 同为大/重写级**。因此 1,300 行 ≠ 近场皮肤规模。该误挂已进入顶层报告的头条判定。

### 0.3 结论稳固、可直接采信的部分

断言 1、2、3、5、6、7 与 8c 全部 `confirmed`：**"星域探索三重空壳"（无库→缓存恒空→无界面）是本次审计中最硬的结论**，其每一环都被本报告独立复现（目录枚举、`star_region_db.rs:26-48`、`core.rs:118-137`、`home.rs:84/119`、`ui/mod.rs:1163-1165`）。WRSK 侧的行数、`models.js` 的数据性质、`space.js` 对体素世界零引用，也全部逐一复现。

---

## 1. 逐条结论表

> 主表为判定速览；§1.1～§1.9 为逐条证据。

| # | 断言（摘） | verdict | 关键证据（本次独立取证） |
|---|---|---|---|
| 1a | `data/` 下不存在 `星域.db` | `confirmed` | `data/` 实测仅 3 文件：`生灵.db` 98,304 / `生灵参考.db` 90,112 / `用户.db` 53,248 B；全工作区（排除 `target/`）枚举 `*.db,*.sqlite,*.sqlite3` 结果相同 |
| 1b | 装载失败静默降级为空缓存 | `confirmed` | `star_region_db.rs:32-35` `Err(e) => { warn!; return Ok(Self::空缓存()) }`；`:45-48` 表不存在同样 `Ok(空缓存())`；`:74-87` 空缓存 10 字段全 `HashMap::new()`；故 `core.rs:121-135` 的 `Err(e)` 分支为**死代码** |
| 1c | 探索实际跑在空世界上（入口恒被拒） | `confirmed` | `exploration_core.rs:554-564` `大陆表.contains_key` 恒 false → `成功:false` "目标大陆不存在或星域数据未加载"；`:470`/`:480` 星域/星球验证同理；`:153` `unwrap_or(1.0)` 为唯一仍生效分支 |
| 2a | 主页「星域探索」按钮禁用 | `confirmed` | `home.rs:84` `spawn_扁平按钮(parent, 按钮_星域探索, &字体, 按钮样式::次按钮, false)`（同函数 `:80,81,83,86,87,89` 均传 `true`） |
| 2b | 无该页状态、无 `match` 分支、无页面文件 | `confirmed` | `home.rs:227-240` `match` 覆盖 7 个标签，**无** `按钮_星域探索 =>`，落 `_ => {}`；`ui/mod.rs:29-46` `UiPage` 11 变体无探索态；`src/client/ui/pages/` 实测 16 个 `.rs`，无 `exploration.rs` |
| 2c | 探索系统当前不可玩（客户端动作数 = 0） | `confirmed` | `home.rs:118-130` 文案"星域探索将在后续版本开放"（`TEXT_DISABLED`）；`ui/mod.rs:1163-1165` 兜底 `其他事件 => log::debug!("未处理的网络事件: {:?}", …)` |
| 3a | `Cargo.toml` bevy 配置 = `default-features = true` | `confirmed` | `Cargo.toml:48`；`Cargo.toml:10` `client = ["dep:bevy", …]`、`:7` `default` 含 `client` |
| 3b | 应用层无 3D 场景/3D 相机/网格/材质/灯光 | `confirmed` | 全 `src/` grep `Camera3d\|Mesh3d\|StandardMaterial\|MeshMaterial3d\|SceneRoot\|GltfAssetLabel\|PointLight\|DirectionalLight\|AmbientLight\|FixedUpdate\|ButtonInput<` → **命中 0**；唯一相机 `ui/mod.rs:390` `commands.spawn((Camera2d, PrimaryEguiContext))` |
| 3c | 无磁盘资产管线（"AssetServer 资产管线"不存在） | `confirmed` | `src/` grep `AssetServer\|asset_server` → 仅 `audio.rs:380/399/416`（`asset_server.add(source)` 程序化音频）；grep `asset_server.load` → **0 命中**。App 注册仅 `DefaultPlugins` + `EguiPlugin` + `TweeningPlugin`（`ui/mod.rs:78-99`） |
| 4a | 近场「体素皮肤」按构造绑定体素 | `confirmed` | `main.js:1324-1326` `previewGroup.clear(); previewGroup.add(World.group)`（注释"借用体素网格"）；`space.js:113-132` `setSurfaceHole`（`:124-125` LOD 块同步下沉）；`world.js:95` 顶点位移 `transformed.y = 16.0 + (transformed.y-16.0)*uCurveGrow` 与 `-= uCurveAmt*(dx²+dz²)*0.002`、`:100` `customProgramCacheKey = () => 'curve2'` |
| 4b | "LOD 回绘"依赖体素地形 | **`refuted`** | `world.js:755-762`（注释"纯噪声地表高度（**不生成区块**）"）、`:763-783`（"纯噪声地表颜色（**不生成区块**）"）只访问 `noise`/`biome`/`BLOCKS`；`space.js:184-229` `buildLodTile(p,key,hSampler,cSampler)` 只吃两个采样回调；`main.js:1494-1495,1505` 注入的正是这两个纯函数。LOD/整球浮雕层**不读区块数据** |
| 4c | `voxelScale`/`sphereDirToVoxel` 交接依赖体素 | `confirmed (附修正)` | 换算本身是纯数学（`main.js:1239-1248` `sphereDirToVoxelF`、`:1250-1255` `tangentFrame`），**但单位与基准是体素量纲**：`:1315` `voxelScale = radius*0.004`、`:1316` `handoffDist = (HANDOFF_Y-SEA_Y)*s`、`:1257-1259` `SEA_Y=16/HANDOFF_Y=104/EXIT_Y=175`、`:1553` `if (bestD < handoffDist(best)) enterPlanetSeamless(...)`。即依赖的是**体素坐标系契约**，不是体素地形数据 |
| 4d | "去掉方块"不是纯数据替换 | `confirmed` | 由 4a（重写级）+ 3 处坐标/基准契约（4c）+ `main.js:1397` `prepPlanet`（`World.init`）、`:1418` `World.stream`、`:1408/1415/1428` `World.topAt`、`:1406` `Factory.deserialize` 共同构成 |
| 5a | 第一方 JS LOC = 13,436 | `confirmed` | 本次 `ReadAllLines` 逐文件重算：main 3,841 / space 2,495 / ui 1,561 / factory 1,110 / player 992 / world 962 / textures 607 / station 424 / creatures 377 / data 360 / net 313 / audio 293 / modellib 101 = **13,436** |
| 5b | LOC 分布与上游一致 | `confirmed` | 逐文件数值与 `02-node-refactor.md:33-48`、`02-bevy-port.md:39-52` **完全一致**，无一处偏差 |
| 5c | `models.js` 是纯数据表（非代码生成模型） | `confirmed` | 11,053,643 B / **24 行**（字节级 LF 计数 = 24）；grep `function`/`if\s*\(`/`=>`/`for\s*\(`/`return` → **各 0 命中**；`\{\s*\n` → 1 命中（`const MODELS_B64 = {` 的开括号） |
| 6a | `GUI指令` 有 6 个探索变体 | `confirmed` | `network_task.rs:127-132`（旅行/派出探测舱/探索移动/救援/请求玩家资源/退出探索）、`:157-162`、`:187-192` 映射、`:770-796` 6 个发送分支 |
| 6b | `网络事件` 有 8 个探索变体并被生产 | `confirmed` | `network_task.rs:253-260` 定义；`:911-940` 生产（`旅行响应`→`旅行结果` 等 8 条） |
| 6c | UI 层未接线（零消费方） | `confirmed` | 全 `src/client/` grep 这 8 个变体 → **命中全部落在 `network_task.rs`**，`ui/` 下零命中；`ui/mod.rs:1163-1165` 兜底 |
| 7a | 世界模型 = 星域→星球→大陆→格子(+事件/事件链/剧情节点) | `confirmed` | `types.rs:1147/1154/1163/1168/1179/1192/1219/1239/1248/1256/1266/1274/1288/1316`；`地形类型` **7 变体**（`:1192-1200`）、`事件类型` **4 变体**（`:1219-1224`） |
| 7b | 回合制离散探索（无高度、无连续坐标） | `confirmed` | `types.rs:271` `探索位置`（`大陆id/x/y`，无高度）、`:279` `移动方向` 8 变体；`exploration_core.rs:100-123` 固定 3×3 迷雾、`:147-164` 对角 ×1.4。`格子.高度:f32` **全 `exploration_core.rs` grep `高度` 仅命中 `大陆高度`（尺寸）与测试夹具 `:765/781`**，无一处参与计算 |
| 7c | 与 WRSK 连续体素世界语义不兼容、需显式映射层 | `confirmed (附修正)` | 结构差异成立（体素连续浮点 + 每帧 rAF + `net.js:262` `if (posTimer > 0.1)` 10 Hz 位姿广播 vs 1 请求 = 1 格）。修正：`02-node-refactor.md §3.3` 自己证明 `格子 ≡ radius 0 的 FeatureNode`，故**不是"无法映射"，而是"只能有损映射"**（16 群系→7 地形，`02-integration.md §3-3` 已列） |
| 8a | node-refactor 最关键建议（P0 节点门面层）的事实前提 | `confirmed (附修正)` | 前提"`space.js` 对体素世界零引用"**成立**：naive `World\.` = 5，负向后视 `(?<![A-Za-z_$.])World\.` = **0**（5 处全是 `dirWorld.`）；`BLOCKS.` = 0、`BLOCK_BY_ID` = 0。修正：其配套证据"零区块加载"不成立（见 §0.2-2） |
| 8b | bevy-port 最关键建议的开工门禁（R1/BEVY-03 blocker） | **`refuted`** | 见 §0.2-1：`构建环境.md:13` 显式标注失败表为历史、`:21` 限定历史窗口、`§1.4`+`:392` 给出修复与 0 error 回归。文档**自洽**；残留缺口是 `:393` 的**测试代码 E0063**（非"客户端从未编译"） |
| 8c | integration 最关键建议（(b) 数据层优先）的事实前提 | `confirmed` | 头号技术前提"行星地形种子不可复现"**成立**：`main.js:415` 与 `:1281` 均为 `World.init(pd.biome, (Math.random() * 1e9) | 0, null)`；且 seed 只在生成后经 `main.js:1264-1268` 写入 `visitedPlanets[pid].seed`。另其"`星球` 表 SELECT 为显式列清单 → 加列零代码改动"**成立**：`star_region_db.rs:114` `SELECT 星球id, 所属星域id, 名称, 描述, 解锁条件 FROM 星球` |

---

### 1.1 断言 1 详证（`data/星域.db` 不存在 → 空缓存 → 空世界）

```
$ Get-ChildItem -Force -Recurse data
data\生灵.db       98304
data\生灵参考.db   90112
data\用户.db       53248
```

全工作区（排除 `target/`）`*.db,*.sqlite,*.sqlite3` 枚举 → 同上 3 项，**无 `星域.db`**。

装载分支（`src/server/star_region_db.rs`）：

```rust
26:  pub fn 加载(路径: &str) -> 结果<Self> {
27:      let 连接 = match Connection::open_with_flags(路径, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY) {
31:          Ok(c) => c,
32:          Err(e) => {
33:              log::warn!("打开星域数据库失败: {}，初始化为空缓存", e);
34:              return Ok(Self::空缓存());          // ← 返回 Ok，不是 Err
35:          }
36:      };
45:      if !表存在 {
46:          log::warn!("星域数据库为空或星域表不存在，初始化为空缓存");
47:          return Ok(Self::空缓存());
48:      }
```

`core.rs:119-137` 的 `match 星域缓存::加载("data/星域.db")` 因此永远走 `Ok(c)`（`:120`），`:121-135` 的 `Err(e) => …空缓存…` 是**死代码**——上游 `01-semon-world.md §2.2`、`02-integration.md §1.3` 对此的描述**完全正确**。

空缓存的直接后果（独立复核，非引用）：

| 入口 | 代码 | 空缓存下 |
|---|---|---|
| 派出探测舱 | `exploration_core.rs:554-564` | `大陆表.contains_key(&请求.目标大陆id)` 恒 false → `成功:false`、`消息:"目标大陆不存在或星域数据未加载"`（字面复核） |
| 旅行（星域） | `:468-477` | `星域表.contains_key(id)` 恒 false → `Ok(false)` |
| 旅行（星球） | `:478-493` | `星球表.get(id)` 恒 `None` → `Ok(false)` |
| 移动能耗 | `:153` | `地形能源消耗表.get(地形).copied().unwrap_or(1.0)` → 7 种地形全部退化为 1.0 |

**判定：`confirmed`（1a/1b/1c）。** 补充：`star_region_db.rs:788-793` 的单测把 `Ok(空缓存())` 固化为预期行为这一点由上游给出，本次未逐行复核该测试体（见 §4 residual）。

---

### 1.2 断言 2 详证（客户端无星域探索界面）

- `home.rs:84`：`spawn_扁平按钮(parent, 按钮_星域探索, &字体, 按钮样式::次按钮, false);` —— 同段 `:80/81/83/86/87/89` 全部传 `true`，**只有星域探索传 `false`**。
- `home.rs:206-210` 交互查询带 `With<交互按钮>`；`:227-240` 的 `match` 无 `按钮_星域探索` 分支 → 双重不可达。
- `home.rs:118-130`：`Text::new("星域探索将在后续版本开放")` + `TextColor(TEXT_DISABLED)`。
- `ui/mod.rs:29-46`：`UiPage` = 登录页/主页/个人中心/设置页/生灵列表/生灵详情/携行队伍管理/PVE挑战/战斗中页/注册页/玩家搜索页（**11 个**，无探索态）。
- `src/client/ui/pages/` 实测 16 个 `.rs`：`battle / challenge_invite / creatures / creature_detail / home / initial_creature / login / mod / nickname / overlay_common / player_search / profile / pve_challenge / register / settings / team` —— **无 `exploration.rs`**（与 `01-semon-engine.md` D2 一致）。
- `ui/mod.rs:1163-1165`：`其他事件 => { log::debug!("未处理的网络事件: {:?}", 其他事件); }`。

**判定：`confirmed`（2a/2b/2c）。**

---

### 1.3 断言 3 详证（无 3D / 无资产管线）

`Cargo.toml:48`：`bevy = { version = "0.18", optional = true, default-features = true }`。
bevy 0.18.1 门面（本机 vendor `bevy-0.18.1/Cargo.toml`）实测：

- `:2432-2436` `default = ["2d", "3d", "ui"]`
- `:2322-2330` `3d = [default_app, default_platform, 3d_bevy_render, ui, scene, audio, picking]`
- `:2342-2352` `3d_bevy_render = [3d_api, bevy_render, bevy_core_pipeline, bevy_gizmos_render, bevy_anti_alias, bevy_gltf, bevy_pbr, bevy_post_process, gltf_animation]`
- `:2414-2425` `common_api = [bevy_animation, bevy_camera, bevy_color, bevy_gizmos, bevy_image, bevy_mesh, bevy_shader, bevy_text, hdr, png]`
- `:2454-2466` `default_platform` 含 `multi_threaded`、`sysinfo_plugin`

→ **引擎层 3D 能力确实已启用**（`02-bevy-port.md` BEVY-10 成立）；**应用层 0 行**：

```
$ grep -r 'Camera3d|Mesh3d|StandardMaterial|MeshMaterial3d|SceneRoot|GltfAssetLabel|
           PointLight|DirectionalLight|AmbientLight|FixedUpdate|ButtonInput<|asset_server\.load' src/
src\client\ui\mod.rs:390: commands.spawn((Camera2d, PrimaryEguiContext));
（唯一命中，其余全部 0）
```

`AssetServer` 全库仅 `audio.rs:380`（参数）、`:399`/`:416`（`asset_server.add(source)`），**无 `.load()`**。

**判定：`confirmed`（3a/3b/3c）。** 措辞修正："没有 3D 相机/场景"成立；"没有 AssetServer 资产管线"应精确表述为"`AssetServer` 资源存在但**只有内存 `add` 路径、无磁盘加载路径**"，这与上游 `SEMON-E-05` 一致。

---

### 1.4 断言 4 详证（"无缝"与体素的关系）—— **本次最需要纠偏的一条**

断言原话把三个东西并列为"无缝深度依赖体素地形"的证据：**LOD 回绘 / 体素皮肤 / `voxelScale`+`sphereDirToVoxel` 交接**。逐项复核：

**① 体素皮肤 —— 依赖成立（`confirmed`）**

```js
main.js:1324   if (World.group.parent !== previewGroup){
main.js:1325     previewGroup.clear();
main.js:1326     previewGroup.add(World.group);   // 借用体素网格（太空态不渲染 planetScene）
```
`space.js:113-132` `setSurfaceHole(pid, amt, dirWorld)` 只操作 uniform（`:118` `p.holeU.amt.value`、`:124-125` `lodHoleU`），它溶解的是球面贴图、**由体素网格接管**；`world.js:95` 的曲率顶点位移以 `16.0` 为枢轴、`:98` 按 `smoothstep(0.0, 3600.0, …)` 径向淡出、`:100` `customProgramCacheKey = () => 'curve2'`。这一级**按构造即体素**，上游 `NODE-01` 判定正确。

**② LOD 回绘 —— 依赖不成立（`refuted`）**

```js
world.js:755   // 纯噪声地表高度（不生成区块）：整球浮雕位移用；水面返回海平面
world.js:756   function mapHeightAt(x, z){ … heightAt(…) … }
world.js:763   // 纯噪声地表颜色（不生成区块）：把整颗星球的体素地形"模拟渲染"到球面贴图
```
两个函数只访问 `noise` / `biome` / `BLOCKS` / `tileAvgColor`，**不访问 `chunks`**；对照 `world.js:742-754` 的 `surfaceColorAt`，其 `:744` `if (!chunks.get(ckey(cf(x), cf(z)))) return null;` **才是**真正的体素回流通道。
`space.js:184-229` `buildLodTile(p, key, hSampler, cSampler)` 的签名即证明：它只接收两个采样回调（`:201` `hSampler(wx,wz)`、`:211` `cSampler(wx,wz)`），`main.js:1505` 注入 `World.mapHeightAt` / `World.mapColorRGB`。
→ **"整球回绘 + 浮雕 + 四叉树 LOD"这一层不含任何区块读取**；它对体素的唯一残留依赖是 `mapColorRGB` 内部经 `BLOCKS[biome.grass]` + `tileAvgColor` 取得颜色（**方块表依赖，不是区块数据依赖**，可纯数据替换）。

**③ `voxelScale` / `sphereDirToVoxel` 交接 —— 换算纯数学，但量纲是体素（`confirmed (附修正)`）**

```js
main.js:1239  function sphereDirToVoxelF(planet, dir){ … return { x: lon / 0.004, z: lat / 0.004 }; }
main.js:1257  const SEA_Y = 16;      // 与球面表面对应的体素高度（略低于海平面20…）
main.js:1258  const HANDOFF_Y = 104;
main.js:1259  const EXIT_Y = 175;
main.js:1315  function voxelScale(planet){ return planet.def.radius * 0.004; }
main.js:1316  function handoffDist(planet){ return (HANDOFF_Y - SEA_Y) * voxelScale(planet); }
main.js:1553  if (bestD < handoffDist(best)) enterPlanetSeamless(best.def.id);
```
交接触发点、缩比、高度基准全部以**体素单位**定义、且 `SEA_Y=16` 与 `world.js:38` 的 `SEA=20` 是两个不同量（上游 `BEVY-13` 已指出）。
→ 该层**不读体素地形数据**，但**不能脱离体素坐标系契约**：节点地形的零高度面必须落在 `SEA_Y=16`，否则 LOD/浮雕/皮肤整体错位一层。

**④ 结论：`去掉方块不是纯数据替换` —— `confirmed`。**
理由不是"三级都依赖体素"，而是：**最内一级（近场皮肤 + 曲率着色器 + `setSurfaceHole`）是重写级**，且**换系契约以体素量纲写死**。上游 `NODE-02` 的措辞（"已经节点化"）对第 ①② 级成立，对其余部分过度概括。

---

### 1.5 断言 5 详证（LOC 与 `models.js` 性质）

```
audio.js        293      creatures.js    377      data.js         360
factory.js    1,110      main.js       3,841      modellib.js     101
net.js          313      player.js       992      space.js      2,495
station.js      424      textures.js     607      ui.js         1,561
world.js        962
FIRST-PARTY TOTAL (ReadAllLines) = 13,436
```
（排除 `three.min.js` 6 行 / 603,445 B、`GLTFLoader.js` 3,629 行、`SVGLoader.js` 2,619 行、`models.js` 24 行。）

`models.js` 结构采样（**未整体读取**）：
```
bytes = 11,053,643     LF count = 24
grep 'function' 0 | 'if\(' 0 | '=>' 0 | 'for(' 0 | 'return' 0 | '\{\s*\n' 1
```
→ 唯一的 `{` 换行是 `const MODELS_B64 = {` 的开括号；文件是**键名一行 / base64 一行交替**的纯字面量对象。上游 `ASSET-01`、`BEVY-09` 的"数据非代码"判定独立成立。

**判定：`confirmed`（5a/5b/5c）。** 与上游唯一差别：上游 `02-node-refactor.md:50` 说与第一轮 13,449 差 13（换行口径），本次 `ReadAllLines` 复现 13,436，该解释成立。

---

### 1.6 断言 6 详证（探索收发通路已具备，UI 未接线）

```
network_task.rs:127-132   GUI指令::{旅行, 派出探测舱, 探索移动, 救援, 请求玩家资源, 退出探索}
network_task.rs:157-162   （指令类型枚举同名 6 项）
network_task.rs:187-192   GUI指令 → 指令类型 映射
network_task.rs:770-796   6 个发送分支（发送并上报(…消息类型::*请求…)）
network_task.rs:253-260   网络事件::{旅行结果, 派出探测舱结果, 探索移动结果, 探索事件触发, 剧情对话结果, 救援结果, 玩家资源已更新, 退出探索结果}
network_task.rs:911-940   8 条生产（消息类型::*响应 → 网络事件::*）
```
消费方检索：全 `src/client/` 对这 8 个变体的命中**全部位于 `network_task.rs`**（定义处 + 生产处），`src/client/ui/**` **零命中**。

**判定：`confirmed`（6a/6b/6c）。** 这条同时确认了 `SEMON-E-20`/`D9` 的"协议层就绪 ≠ 代码接线"判定。

---

### 1.7 断言 7 详证（格子 + 事件链 + 剧情的回合制离散模型）

层级与枚举行号逐一复核：`星域 1147 / 星球 1154 / 星球解锁条件 1163 / 大陆 1168 / 格子 1179 / 地形类型 1192 / 事件类型 1219 / 事件 1239 / 事件链 1248 / 事件链节点 1256 / 触发条件 1266 / 后续效果 1274 / 剧情节点 1288 / 事件链记忆条目 1316`；`探索位置 271`、`移动方向 279`。

`地形类型` 7 变体（`:1193-1199` 平原/山地/水域/森林/沙漠/岩浆/海洋）与 `事件类型` 4 变体（`:1220-1223` 遭遇战/拾取/剧情节点/补给站）**逐字确认**。

"无高度、无连续坐标"：全 `exploration_core.rs` grep `高度` 的命中只有 `:59/62/63`（`大陆高度` = 地图尺寸）、`:105/114/115`、`:208/209`、`:287/299/357`、`:685`，以及**测试夹具** `:765` `高度: 3`、`:781` `高度: 0.0`。**无一处读取 `格子.高度` 参与计算**（`SEMON-W-009` 成立）。

**判定：`confirmed`（7a/7b），`confirmed (附修正)`（7c）。** 7c 的修正见主表：语义鸿沟真实存在，但 `02-node-refactor.md §3.3` 自身给出了 `格子 ≡ radius 0 节点` 的映射模板，故准确表述是"**必须引入有损映射层**"而非"不可兼容"。

---

### 1.8 断言 8 详证（三份差距分析各自最关键建议的前提）

**8a｜`02-node-refactor.md`——最关键建议 = P0「节点门面层」（§5.1、§5.4 P0）**

前提复核：
- "`space.js` 对 `World.` 引用为 0" → **成立**。naive `World\.` = 5，`(?<![A-Za-z_$.])World\.` = **0**（5 处为 `space.js:122` 附近的 `dirWorld.`）；`BLOCKS.` = 0、`BLOCK_BY_ID` = 0。
- "`mapHeightAt`/`mapColorRGB` 无区块依赖" → **成立**（`world.js:755-783`）。
- "已在太空态**零区块加载**下被消费" → **不成立**（§0.2-2：`main.js:1486` `prepPlanet` → `World.init`，`:1490` `World.stream`，**先于** `:1494-1495/:1505`）。
- 建议本身的可行性（迁 `doScan`/`minerTick`/`shipScanPOI`/`findLogInColumn`）：本次**未逐行复核这 4 个消费点**（见 §4 residual）。

**判定：`confirmed (附修正)`** —— 建议的事实基础（`space.js` 零耦合 + 采样器可替换）成立，但一条支撑证据的表述错误，不影响建议方向。

**8b｜`02-bevy-port.md`——最关键建议 = 路径 A「独立 Bevy 原型 crate」，其开工门禁 = R1/BEVY-03**

`BEVY-03`（severity `blocker`，并被 `00-审计总报告.md:31` 列为三大 blocker 之一）的核心事实断言是"**同一份文档自相矛盾**"。实测 `docs/architecture/构建环境.md`：

| 行 | 原文 | 性质 |
|---|---|---|
| `:3` | `> 状态：✅ 已修复 / 已验证（2026-08-11，T1-1/T1-2 回归验证通过）` | 文档头状态 |
| `:13` | `### 1.1 历史现状：两条构建路径均失败（⚠️ 已修复，见 §1.4）` | **显式标注为历史** |
| `:17-19` | 失败表（`cargo build` ❌ … `windres: preprocessing failed.`） | 历史诊断 |
| `:21` | `…该时间点恰好早于 commit 1d95330（"升级 Bevy 至 0.18.1"）…升级提交之后，客户端代码从未成功编译过` | **限定历史窗口**的诊断 |
| `:56-70` | `### 1.4 ✅ 根因确认与修复（2026-08-11）`：根因 = PATH 顺序（PortableGit DLL 抢占 `cc1.exe`），修复 = `export PATH=/c/msys64/mingw64/bin:…`；验证 = `cargo build` **0 error** | **修复与回归** |
| `:392` | `客户端代码 0.18 编译验证 … ✅ T1-1 已处理：audio/gui/ui 等 9 个文件完成 Message/WindowResolution/BorderRadius/despawn_children 适配，cargo build 0 error` | 现状 |
| `:393` | `测试代码编译缺口 … config.rs/network_task.rs 测试模块中的结构体字面量缺 tls/重连令牌 字段 … 阻塞全部测试入口 … ⚠️ 待工程侧修复` | **真正残留的缺口** |

→ 文档的时间线是**清晰的**（§1.1 历史 → §1.4 修复 → §七 现状），不存在"同一文档既说失败又说成功却不说明"的自相矛盾。**`BEVY-03` 的核心事实断言 `refuted`。**

其**残留的真实不确定性**（应保留但降级）：该"0 error"回归结论注明日期 `2026-08-11`，此后代码持续增长（`battle_core.rs` 已达 5,694 行、`src/` 33,841 行），且文档 `§5.2` 的 diff 仍停留在 `bevy 0.15 → 0.18` 迁移语境、`:69` 仍以 `bevy@0.15.1`/`egui@0.34.3` 为对照 → **基线结论有时间衰减**，本会话又受铁律禁止无法编译复核。故正确判定是 **"medium：既有书面验证但未在本会话复核"**，而非 blocker。

**判定：`refuted`。** 建议方向的其余部分（绕开主 crate、单目标 `cargo check` 门禁）本身仍合理，只是其"blocker"标签失去依据。

**8c｜`02-integration.md`——最关键建议 = (b) 数据层优先 + 打包只读 2D 探索页**

前提复核（`§4.3` 明示为"前置硬条件"的两项）：
1. **seed 确定性重构** → **成立**：`main.js:415` 与 `:1281` 均为 `World.init(pd.biome, (Math.random() * 1e9) | 0, null)`（两处独立确认）；`main.js:1264-1268` 表明 seed 仅在生成**之后**随存档落盘。故"直接照搬 ⇒ 每次重跑世界不同"成立。
2. **静默降级修正** → **成立**（断言 1b）。
3. 附带主张"加 seed 列零代码改动"→ **成立**：`star_region_db.rs:114` 是显式列清单 SELECT，只按列名取值（`:119-123` `行.get(0..4)`）。

**判定：`confirmed`。**

---

## 2. corrections（对上游结论的修正清单）

| ID | 对象 | 上游原话（摘要） | 实测 | 建议处置 |
|---|---|---|---|---|
| **C-1** | `02-bevy-port.md:578`（BEVY-03，blocker）；`00-审计总报告.md:31` | "构建基线状态不明且**文档自相矛盾**"（引 `构建环境.md:3 vs :17 vs :21 vs :392`） | 文档**自洽**：`:13` 标注失败表为历史、`:21` 限定历史窗口、`§1.4`+`:392` 给出修复与 0 error；真正缺口是 `:393` 测试代码 E0063 | **BEVY-03 由 blocker 降为 medium**；改为"既有 0 error 回归结论（2026-08-11）在本会话未复核，且早于后续代码增长"；`00-审计总报告 §1.2` 的"三个 blocker"应改为**两个 blocker + 一个 medium 门禁** |
| **C-2** | `00-审计总报告.md:21` | "真正与体素按构造绑定的只有**近场皮肤这一级**（约 1,300 行，占 13,436 的 9.7%）" | ≈1,300 行是 `02-node-refactor.md:142` 的**整体重构改动面合计**（含网格化 ≈700、main ≈490、player ≈210 等），**不是**近场皮肤规模；`02-node-refactor.md:110/127-130` 明确 `#11 体素皮肤` 为单点重写、`#2/#5` 才是大/重写级 | 改为"整体改动面 ≈1,300 行（9.7%）中，**按构造绑定体素**的是近场皮肤 + 曲率着色器 + `setSurfaceHole` 小块（重写级），其余为换结构/换格式" |
| **C-3** | `01-semon-engine.md §7.3`（`:550`） | "`#[cfg(test)]` 模块 **17**" | 全 `src/` 68 个 `.rs` 实测 `#[cfg(test)]` **26** 处，且 26 处**全部**紧跟 `mod`；`#[test]` 317、`proptest!` 104 与上游一致 | 数字改为 26（口径差异或旧快照），其余测试统计不变 |
| **C-4** | `02-bevy-port.md:422` | 对照表"Semon 服务端 | **2196 行 `core.rs`** + 处理器族" | 实测 `src/server/core.rs` = **1,102 行**（与 `01-semon-engine.md §5.1` 的 1,102 一致） | 修正为 1,102（表格笔误，不影响结论） |
| **C-5** | 断言 4 / `NODE-02` / `00-总报告 §4.1` | "LOD 回绘"依赖体素；采样器"在**零区块加载**下"运行 | LOD/整球浮雕层只吃 sampler（`world.js:755-783` + `space.js:184-229`）；调用路径中 `main.js:1486 prepPlanet`→`World.init`、`:1490 World.stream` **先于** `:1494-1495/:1505` 消费采样器 | 精确表述为"采样器**不读**区块数据"，删除"零区块加载"；"LOD 回绘依赖体素"应删除或改为"**弱依赖**：仅 `paintSurfaceRegion` 经 `surfaceColorAt`（`world.js:744`）要求区块驻留" |
| **C-6** | `01-wrsk-assets.md`（第一轮，"37 处"）vs `02-node-refactor.md:78`（"约 39 处坐标换算"）vs `02-bevy-port.md:588`（"49 处"） | 三份文档给出三个数 | 本次实测 `0.004` 纯字面量 = **49**（main 20 / space 22 / data 5 / player 1 / world 1，其中 `world.js:68` 确为注释）；`space.js` 中 `LON_PER_BLOCK` = **0** 次；按行计 `space.js` 为 20 行 22 次 | 以 49（字面量）/≈39（坐标换算用途）为准；建议在 `01-wrsk-assets.md` 加勘误，避免第一轮读者取到 37 |
| **C-7** | `00-审计总报告.md:63-73` | "分册之间存在**有意的**互相纠偏，这是对抗校验的产物，不是矛盾" | 方向正确但**定性过宽**：HDR（`:73`）确实是"第二分册纠正第一分册"；而 `0.004` 处数（`:68`）是**第一轮 37 → 第二轮两个分册各自给出 39 与 49**，属**同一量在分册间未收敛**，事后才在总报告汇总 | 措辞降级为"分册间存在的纠偏**与尚未收敛的口径**均已在下表列明" |
| **C-8** | `01-semon-world.md §5.2(f)` / `01-semon-engine.md` D9 / 断言 6 | "8 类探索网络事件零消费方" | **成立**且已独立复现（`src/client/ui/**` 零命中） | 无需修正；此处记录为"已交叉验证"（同一事实被 2 份上游 + 本次共 3 路独立确认） |
| **C-9** | `02-node-refactor.md §5.2-3` / `§6 D6`；`02-bevy-port.md:404` | "存档写 `v:2` 却**从不校验**" | 本次未独立复核 `main.js:2084` / `:2134-2157` 的 `d.v` 读取缺失 | 列为**承袭未复核**（见 §4 residual）；结论可信但证据强度为"单路" |

---

## 3. 上游文档中证据不足 / 过度推断 / 互相矛盾之处（重点）

> 除 §2 的 C-1～C-9 外，另列以下 8 项。分级为 `confirmed`（矛盾/推断属实）/ `refuted`（指控不成立）/ `unverifiable`。

| ID | 类型 | 内容 | 本次判定 | 依据 |
|---|---|---|---|---|
| **9-01** | 过度推断 | `00-总报告 §1.1` 把整体改动面 ≈1,300 行等同于"近场皮肤这一级" | **`refuted`** | 见 C-2 |
| **9-02** | 互相矛盾 | `02-bevy-port.md:422` 称 `core.rs` **2196 行**，与 `01-semon-engine.md §5.1` 的 **1,102** 行及实测 **1,102** 行冲突 | **`confirmed`（矛盾属实）** | `ReadAllLines(src/server/core.rs)` = 1,102 |
| **9-03** | 互相矛盾（三值） | `0.004` 处数：37（`01-wrsk-assets`）/ 约 39（`02-node-refactor`）/ 49（`02-bevy-port`） | **`confirmed`（矛盾属实）** | 实测 49 字面量；上游三者口径未统一 |
| **9-04** | 计数错误 | `01-semon-engine.md §7.3` 称 `#[cfg(test)]` **17** 个 | **`confirmed`（错误属实）** | 实测 26（全部紧跟 `mod`） |
| **9-05** | 推断过头（severity 虚高） | `BEVY-03` blocker 建立在"文档自相矛盾"上；实际文档自洽 | **`refuted`** | 见 C-1 |
| **9-06** | 证据不足（单路） | `01-semon-world.md §2.2` 称 `core.rs` 的 `Err(e)` 分支"**永远不会触发**"——属**正确**，但其论据（`星域缓存::加载` 自己吞错）依赖"`SQLITE_OPEN_READ_ONLY` 不带 `CREATE` 时打开不存在的文件必然失败"这一 **SQLite 语义**，上游未给出该语义的依据 | **`confirmed`（结论对，证据链需补）** | `star_region_db.rs:27-35` 代码路径成立；SQLite 语义本身本次**未运行验证**（无 sqlite3 客户端），见 §4 |
| **9-07** | 证据不足 | `ASSET-05` 的"无引用资产"（`belt_turn`、`painter` 死代码）以**字符串 grep**为判据 | **`unverifiable`** | 本次独立复现 `belt_turn` 全 `wrsk/`（排除 `docs/audit/`）**仅 1 命中 = `textures.js` 定义行**，与上游一致；但"运行时是否经字符串拼接引用"无法静态排除（上游也已声明为保守下界） |
| **9-08** | 任务清单不完整 | 本次任务指定读 **6** 份上游文档，但 `docs/audit/` 实际存在 **8** 份（另有 `00-审计总报告.md` 486 行 / 44,285 B、`01-wrsk-runtime-findings.md` 83 行 / 17,366 B）。`01-wrsk-runtime-findings.md` 是**第一轮三路测绘的发现归档**（`W-SPACE-*`/`W-WORLD-*`/`W-GAME-*`），含 `02-*` 分册"未逐条收录"的运行时缺陷 | **`confirmed`（清单缺口属实）** | `Get-ChildItem docs/audit` 枚举；`:4` 自述"三份原始报告在传输中越过了显示上限被截断，故此处以发现表形式完整落盘" |

### 3.1 对 `01-wrsk-runtime-findings.md` 的抽样交叉验证（该文档不在任务清单内，故只抽样）

| 项 | 该文档主张 | 本次复核 | 判定 |
|---|---|---|---|
| `W-SPACE-2` | `0.004` 两层共约 39 处（`space.js` 约 22、`main.js` 约 20） | 实测 `space.js` 22 / `main.js` 20 | `confirmed` |
| `W-SPACE-4` | `space.js` 对 `World.`/`BLOCKS.` 引用为 0，体素仅经 4 个 sampler 回调注入 | 负向后视 `World\.` = 0；`main.js:1494/1495/1500/1505` 4 个回调 | `confirmed` |
| `W-SPACE-5` | 状态机 `launching`/`docked` 从未赋值；赋值 15 处、状态值 8 + `menu` | 主文件 `state = '<lit>'` **真实赋值 15 处**（`398,444,850,869,913,1082,1110,1148,1426,1664,1694,1728,2166,2928,3125`；`main.js:786` 的 `g.userData.state = 'idle'` 是假阳性）；`launching` 赋值 0 次 / 字面量 3；`docked` main×1 + ui×1、赋值均 0 | `confirmed`（`NODE-13`/`BEVY-19` 同结论成立） |
| `W-GAME-1`/`W-GAME-2` | 存档绑 `BLOCKS` id + machine 字符串；`v:2` 不校验 | 本次**未独立复核** | `unverifiable`（见 §4） |
| `W-WORLD-1` | 视距拉满 ≈268 MiB | 纯算术推断，未计时 | 承袭，未复核 |

**注意**：`W-SPACE-5` 的"15 处"经本次独立复算**成立**（我的首轮正则因 `g.userData.state` 假阳性得 17，剔除后为 15）——这是本次校验中发现并自我纠正的一处，说明该文档的计数口径可靠。

---

## 4. residualUncertainty（本次审计**无法确认**的事项）

| # | 事项 | 为何无法确认 | 影响 |
|---|---|---|---|
| **U-1** | **编译/测试基线**（`cargo build`/`check`/`test` 是否通过） | 项目铁律明文禁止 `cargo build` / 全量 `cargo test` / `cargo check --all-targets`；本机 target 被 rust-analyzer 占用 | **所有"API 可用性"类结论（`02-bevy-port.md §2` 映射表、`BEVY-10/11` 的 feature 解析）未经 cargo 实解析**。本次仅复核了 vendor manifest 的 feature 代数（确定性），未复核 cargo 的实际统一行为。`BEVY-03` 降级为 medium 后，**开工门禁仍应由用户侧单目标 `cargo check` 落实** |
| **U-2** | **SQLite 行为语义**：`SQLITE_OPEN_READ_ONLY` 打开不存在的文件必然失败 | 本会话无 sqlite3 客户端、禁用编译；仅凭调用方代码（`star_region_db.rs:27-35`）判定 | 断言 1b 的"文件不存在→`Err`→`Ok(空缓存())`"链条：**目录实测与代码分支均已复核**，唯一未运行验证的是 SQLite 自身的返回码。**该链条有三重独立一致性**（本次目录枚举 + 代码分支 + 上游三份文档），可信度高 |
| **U-3** | **`用户.db` 内是否已有数据行**；`星域.db` 是否曾在 git 历史中存在 | 无 sqlite3 客户端；`git` 在既往审计中因 *dubious ownership* 被拒，本次未尝试 | 不影响断言 1（当前磁盘状态即为运行期状态）；但"从未被创建过"的**历史性**陈述仍属推断 |
| **U-4** | **`02-node-refactor.md §2` 的 22 项依赖表与 §2.2 行数折算** | 该表覆盖 `main.js:3186-3243` `doScan`、`factory.js:826-847` `minerTick`、`factory.js:672-682` `findLogInColumn`、`network` 猴补丁等**本次未逐行读取**的行段 | `NODE-04`/`NODE-06`/`NODE-09`/`NODE-10`/`NODE-14` 仍为**单路证据**；`≈1,300 行改动面` 与 `P0 ≈250 行` 是**估算**（上游已自述估算） |
| **U-5** | **`v:2` 存档版本不校验、`factory.js:1085` 反查抛 `TypeError`** | 本次未读 `main.js:2079-2157` 与 `factory.js:1075-1091` | `NODE-05`/`BEVY-14`/`R8` 承袭；`02-bevy-port.md §4.3` 与 `01-wrsk-runtime-findings.md W-GAME-1/2` 两路一致，可信度中等偏高 |
| **U-6** | **`models.js` 内 7 个 GLB 的字节数/三角面/PNG 尺寸/动画数** | 任务禁令：11 MB 文件禁止整体读取；本次仅做结构与 grep 采样 | `ASSET-01/02/03`、`BEVY-09` 的**量化细节**（8,289,664 B、6,335,860 B、40 条动画、48 MB 显存）全部**承袭 `01-wrsk-assets.md`**，本次**未解码 base64 复核**。"纯数据表"这一**性质**判定已独立确认，"具体数值"未确认 |
| **U-7** | **人周估算（`43–62 / 18–26 / 10–14.5`）与"改动面 ≈1,300 行"** | 估算，非实测；上游自述 ±50% | 只能作为量级参考；且 `BEVY-03` 降级后，其"编译期 API 摩擦未计入"这一上浮项的性质从"可能已发生"变为"可能未发生" |
| **U-8** | **任何运行时表现**（无缝观感、`fade`/`grow` 与交接的实际先后、性能、`doScan` 的 1.06M 次调用） | 未运行 WRSK，未在浏览器打开 | `02-node-refactor.md §4.5` 的"皮肤已长满"结论**本次仅复核了其算术前提**（`main.js:1315-1316` 与 `:1330-1331` 的常数、`:1553` 的触发条件与 `handoffDist` 一致 → 算术成立），**渲染顺序未验证** |
| **U-9** | **`wrsk.rar` 内容、重复字体/`game.html` 哈希、`assets/fonts/` 零引用** | 本次未做哈希/归档复核 | `ASSET-06/07/08`、`BEVY-18` 全部承袭 |
| **U-10** | **`01-semon-engine.md` 的 `AssetServer`/`Resource`/`add_systems` 等规模计数之外的正交结论**（如"UI 有 egui 抢焦点问题"、"Vulkan 硬绑定"） | 本次按任务聚焦 9 条断言，未做全量复核 | `ui/mod.rs:86-92`（Vulkan）本次已顺带复核；其余承袭 |
| **U-11** | **`src/server/star_region_db.rs:788-793` 单测固化 `Ok(空缓存())`** | 未读该测试体 | `SEMON-W-001` 的"行为被测试固化"子论断承袭 |
| **U-12** | **`tests/` 无 `.rs`** | **本次已复核**：`tests/` 仅 `ci-draft/{ci.yml,run_all_tests.ps1}` + `qa-pve-challenge-selection.md` + `测试基线报告.md` | 无残余不确定性（列此仅为与上游 `SEMON-E-15` 对齐） |

---

## 5. 审计可信度总评

### 5.1 分层结论

| 层 | 内容 | 可信度 | 是否可直接采信 |
|---|---|---|---|
| **A. 已多路交叉验证** | ① `data/星域.db` 不存在（目录枚举 + 全库枚举 + 上游 3 份 + 本次 = 4 路）；② `star_region_db.rs` 静默降级 → `core.rs` 死分支（代码 2 处 + 上游 2 份 + 本次 = 5 路）；③ 客户端零探索界面（`home.rs:84/119` + `match` + `UiPage` + `pages/` 目录 + 兜底分支 = 5 项独立证据）；④ `src/` 零 3D 代码（全库 grep 0 命中）；⑤ 第一方 JS 13,436 行（本次逐文件重算，与两份上游完全一致）；⑥ `space.js` 对体素世界零引用（本次负向后视正则 = 0）；⑦ 8 个探索网络事件零 UI 消费方（本次全 `src/client/` grep） | **很高** | **✅ 直接采信**："星域探索三重空壳"、WRSK 体量与耦合结构 |
| **B. 已复核但需改述** | 断言 4（无缝×体素）、7c（语义兼容性）、8a（node-refactor 前提）、`0.004` 口径、`#[cfg(test)]` 计数 | **高** | **✅ 采信结论，采用本报告 §2 的修正表述** |
| **C. 单路证据，结论合理** | `NODE-04/05/06/07/09/10/13/14/15`、`BEVY-05/06/07/13/14/15/19/20`、`ASSET-01/02/03/05/06/07/08`、`SEMON-W-003…015`、`SEMON-E-*`（除已复核者） | **中** | **⚠️ 可作决策输入，不宜作为验收判据** |
| **D. 估算** | 人周区间、`≈1,300 行改动面`、`P0 ≈250 行`、`1.06M 次 World.get`、`48 MB 显存`、`268 MiB` 区块内存 | **中低** | **⚠️ 仅作量级参考**（上游自述 ±50%，且部分为复杂度推断而非基准） |
| **E. 未验证** | 编译/测试状态、任何运行时表现、GLB 内部量化细节、SQLite 行为语义 | **不可评估** | **❌ 不得作为排期或验收依据**；须由用户侧在执行允许窗口时补齐 |

### 5.2 哪些结论可以直接采信

1. **Semon 侧"三重空壳"** —— 数据层无库、运行时缓存恒空、表现层无界面。这是本次审计**证据最厚**的结论，且**三条链完全独立**（缺库、缺 UI、缺消费端，任一单独成立即导致不可玩）。
2. **`README.md:644/646/649/654/655/656/657/679/680/686` 的 `[x]` 与代码不符** —— 本次逐行复核 README 原文（738 行）与对应代码，**README 的措辞与上游引用完全一致**，而代码实现缺失（着陆条件、自动救援、事件分发、探索页面）。这是本次最"锐利"的文档-代码落差，可直接对外引用。
3. **WRSK 第一方 JS 的体量与耦合结构** —— 13,436 行、`models.js` 为纯数据、`space.js` 零体素耦合、`server.ps1` 233 行纯中继（实测 `权威/验证/save/tick/SQLite` 各 0、`Broadcast` 4）。这些是**可复现的静态事实**。
4. **Bevy 0.18.1 引擎层 3D 能力已启用**（`default = 2d+3d+ui`、`common_api` 含 `hdr`/`png`）—— 本次直接读 vendor manifest 确认，且**`01-semon-engine.md §11` 的"HDR 未启用"确系错误**，`02-bevy-port.md` 的更正正确。

### 5.3 哪些需要用户自行复核（或由用户侧执行）

1. **编译基线**：请在被允许的窗口执行**单目标** `cargo check --lib`（铁律允许）与 `cargo test <名> --lib`（铁律允许），确认 `构建环境.md:392` 的"0 error"在**当前**代码规模下仍成立；同时确认 `:393` 的测试代码 E0063 是否已修。**这是唯一会实质改变成本估算的一项。**
2. **`星域.db` 的建/弃决策**：这既是 blocker 也是产品决策（`02-integration.md §7`）。技术侧建议同时落地"可观测降级"（把 `Ok(空缓存())` 改为显式降级标志），否则同类静默失败必然复发。
3. **`00-审计总报告.md` 的三处需勘误后再作为对外结论**：§1.1 的"近场皮肤 ≈1,300 行"（C-2）、§1.2 的"三个 blocker"中含 `BEVY-03`（C-1）、§2.3 的"有意纠偏"定性（C-7）。该文档**不在本次任务清单内**，其勘误需由总报告作者执行。
4. **任务清单本身的完整性**：`docs/audit/` 有 8 份上游产物，本次只被指定 6 份（9-08）。`01-wrsk-runtime-findings.md` 载有 `02-*` 分册未收录的运行时缺陷（GPU 泄漏、`topAt` 绕过预算、联机面过窄等），**建议纳入后续审计与排期的输入**。
5. **GLB 量化细节**：若要用 `ASSET-02`（48 MB 显存、6.34 MB 贴图）支撑瘦身决策，建议由能运行解码脚本的一方复核 `01-wrsk-assets.md` 附录 A1/A2 的解码结果。

### 5.4 对本次审计方法本身的自省

- **对抗校验的边界**：本次校验**无法跳出静态阅读**（禁编译、禁运行），因此它能把"文档-文档矛盾""文档-代码矛盾""计数不一致""severity 虚高"查出来（这正是本次三条最重要纠偏的来源），但**不能查"代码-运行时矛盾"**。凡是需要运行才能判定的结论（性能、观感、SQLite 行为、cargo 解析），本轮一律进 `residualUncertainty`，不做强度提升。
- **一处自我纠正**：`W-SPACE-5` 的状态赋值计数，我的首轮正则因 `main.js:786` 的 `g.userData.state = 'idle'` 假阳性得 17，剔除后**确认为 15**，与上游一致。记录此事以说明：**计数类断言对正则口径极其敏感**，上游 `BEVY-13` 附录 A2 专门提示"朴素 `World\.` 会误命中 `dirWorld.`"是必要的工程谨慎，本次采纳了同一手法。
- **"上游说 X，本次未复核"不是"上游错了"**：§3/§4 中大量条目是**承袭未复核**（如 GLB 解码、`v:2` 校验、22 项依赖表）。把它们标为 `unverifiable`/承袭，是为了让下游知道**证据强度**，而不是质疑结论本身。

---

## 附录 A：本次全部取证命令（只读，可复现）

**A1 — `data/` 与全库 db 枚举（断言 1a）**
```powershell
Get-ChildItem -Force -Recurse data | Select-Object FullName,Length
Get-ChildItem -Recurse -Force -Include *.db,*.sqlite,*.sqlite3 |
  Where-Object { $_.FullName -notmatch '\\target\\' } | Select-Object FullName,Length
```

**A2 — 第一方 JS LOC / `models.js` 性质（断言 5）**
```powershell
$p="C:\Users\Administrator\Game\test\semon-n\wrsk\js"
foreach($f in Get-ChildItem $p -Filter *.js | Sort-Object Name){
  $l=[System.IO.File]::ReadAllLines($f.FullName)
  "{0,-16} lines={1,7} bytes={2,9}" -f $f.Name,$l.Count,$f.Length
}
$b=[System.IO.File]::ReadAllBytes("$p\models.js")
"bytes=$($b.Length)  LF=$(($b | Where-Object {$_ -eq 10}).Count)"
$t=[System.IO.File]::ReadAllText("$p\models.js")
foreach($pat in @('function','if\s*\(','=>','\bfor\s*\(','\breturn\b','\{\s*\n')){
  "{0,-14} {1}" -f $pat, ([regex]::Matches($t,$pat)).Count }
```

**A3 — 跨模块耦合（负向后视）/ `0.004` / `LON_PER_BLOCK`（断言 4、8a、C-6）**
```powershell
$p="C:\Users\Administrator\Game\test\semon-n\wrsk\js"
foreach($f in @('space.js','main.js','net.js','ui.js','world.js','factory.js','player.js','data.js')){
  $t=[System.IO.File]::ReadAllText("$p\$f")
  "{0,-12} naive={1,4} negLB={2,4} BLOCKS.={3,4} 0.004={4,3} LON_PER_BLOCK={5,3}" -f $f,
    ([regex]::Matches($t,'World\.')).Count,
    ([regex]::Matches($t,'(?<![A-Za-z_$.])World\.')).Count,
    ([regex]::Matches($t,'(?<![A-Za-z_$.])BLOCKS\.')).Count,
    ([regex]::Matches($t,'0\.004')).Count,
    ([regex]::Matches($t,'LON_PER_BLOCK')).Count }
```

**A4 — 状态机幽灵状态与真实赋值点（9-§3.1）**
```powershell
$p="C:\Users\Administrator\Game\test\semon-n\wrsk\js"
$lines=[System.IO.File]::ReadAllLines("$p\main.js")
for($i=0;$i -lt $lines.Count;$i++){ if($lines[$i] -match "state\s*=\s*'"){ "{0,5}: {1}" -f ($i+1),$lines[$i].Trim() } }
# 剔除 main.js:786 的 g.userData.state = 'idle' 后 = 15 处
```

**A5 — `server.ps1` 权威性（断言 8b 之外的 BEVY-05 前提）**
```powershell
$f="C:\Users\Administrator\Game\test\semon-n\wrsk\server.ps1"
$l=[System.IO.File]::ReadAllLines($f); "lines=$($l.Count)"
$t=[System.IO.File]::ReadAllText($f)
foreach($k in @('权威','验证','save','tick','SQLite','Broadcast')){ "{0} = {1}" -f $k,([regex]::Matches($t,$k)).Count }
# → lines=233; 权威/验证/save/tick/SQLite 各 0; Broadcast=4
```

**A6 — Rust 测试规模（C-3）**
```powershell
$rs = Get-ChildItem C:\Users\Administrator\Game\test\semon-n\src -Recurse -Filter *.rs
$t=0;$pr=0;$m=0;$tot=0
foreach($f in $rs){ $x=[System.IO.File]::ReadAllText($f.FullName)
  $t+=([regex]::Matches($x,'#\[test\]')).Count
  $pr+=([regex]::Matches($x,'proptest!\s*\{')).Count
  $m+=([regex]::Matches($x,'#\[cfg\(test\)\]\s*\r?\n\s*mod\s')).Count
  $tot+=([System.IO.File]::ReadAllLines($f.FullName)).Count }
"files=$($rs.Count) lines=$tot test=$t proptest=$pr cfgtest_mod=$m"
# → files=68 lines=33841 test=317 proptest=104 cfgtest_mod=26（上游称 17）
```

**A7 — bevy feature 代数（断言 3a、C-1 之外的 BEVY-10/11）**
```powershell
$R='C:\Users\Administrator\.cargo\registry\src\mirrors.tuna.tsinghua.edu.cn-e791a3f93f26854f'
# bevy-0.18.1/Cargo.toml: default=:2432, common_api=:2414, 3d=:2322, 3d_api=:2331,
#   3d_bevy_render=:2342, default_platform=:2454（含 multi_threaded/sysinfo_plugin）,
#   ui=:2570, ui_api=:2579, hdr=:2497, png=:2527
# bevy_internal-0.18.1/Cargo.toml: hdr=:254, png=:324（无 default 块）
```

**A8 — 构建环境文档的时间线（C-1，核心纠偏）**
```powershell
# read docs/architecture/构建环境.md  →  :3 / :13 / :17-21 / :56-70 / :388-394
# 关键：:13「（⚠️ 已修复，见 §1.4）」；:21 限定历史窗口；§1.4 给根因+修复+回归；
#       :392「cargo build 0 error」；:393「测试代码 E0063 … 待工程侧修复」
```

**A9 — 探索链路（断言 1c、6、7b）**
```powershell
# 工具侧：read src/server/exploration_core.rs offset=546 limit=32   → :554-564 大陆表拒绝
#         read src/server/exploration_core.rs offset=462 limit=40   → :468-493 旅行验证
#         read src/server/exploration_core.rs offset=145 limit=20   → :153 unwrap_or(1.0)
#         read src/client/ui/mod.rs offset=1152 limit=22            → :1163-1165 兜底
#         grep src/client  pattern="旅行结果|派出探测舱结果|探索移动结果|探索事件触发|剧情对话结果|救援结果|玩家资源已更新|退出探索结果"
#         read src/client/network_task.rs offset=125 limit=70 / offset=765 limit=35 / offset=905 limit=40
#         grep src/server/exploration_core.rs pattern="高度"
```

**A10 — 未引用资产（9-07）**
```powershell
$p="C:\Users\Administrator\Game\test\semon-n"
$all = Get-ChildItem $p -Recurse -File -Include *.js,*.html,*.css,*.ps1,*.md |
  Where-Object { $_.FullName -notmatch '\\target\\|\\docs\\audit\\' }
foreach($f in $all){ $n=([regex]::Matches([System.IO.File]::ReadAllText($f.FullName),'belt_turn')).Count
  if($n -gt 0){ "{0}: {1}" -f $f.FullName.Replace($p,''),$n } }
# → \wrsk\js\textures.js: 1（仅定义行）
```

---

## 附录 B：本次审计的显式边界

1. **未编译、未运行任何代码**：全程未执行 `cargo build` / `cargo test` / `cargo check`（项目铁律）；未在浏览器打开 WRSK；未运行任何 JS 片段；未使用 `Get-Content` 打印中文正文。
2. **未修改任何既有文件**；本次**唯一新建文件**为本报告 `docs/audit/03-verification.md`。
3. **`wrsk/js/models.js`（11 MB）未被整体读取**：仅做字节计数、换行计数与 6 组正则采样；其 base64 正文与 GLB 内部量化细节未解读（见 U-6）。
4. **三个第三方库内部实现未审计**：`three.min.js`、`GLTFLoader.js`、`SVGLoader.js` 仅在"行数/字节数/被调用点"意义上引用。
5. **未复核的行段已在 §4 明确列出**；凡未列出者，其证据均已在本报告中给出可执行的复核命令（附录 A）。
6. **`unverifiable` 不是"存疑"**：它表示**本会话的授权与能力边界**（禁编译/禁运行/无 sqlite3），不表示上游结论错误。
