# WRSK / STARFORGE 资产与程序化建模管线审计

> 审计目标：为「WRSK 网页体素游戏 → Semon（Rust + Bevy 0.18.1）」的资产迁移评估成本。
> 审计方式：**只读**。全部结论来自 `read` / `grep` / `glob` 与只读脚本采样；未编译、未运行游戏、未修改任何既有文件。
> 审计范围：`wrsk/js/models.js`（11 MB，仅 grep/定点采样）、`wrsk/js/modellib.js`、`wrsk/js/textures.js`、`wrsk/js/audio.js`、`wrsk/js/SVGLoader.js`（**只看调用方**）、`wrsk/css/style.css`、`wrsk/index.html`。
> 排除项：`wrsk/js/three.min.js`、`GLTFLoader.js`、`SVGLoader.js` 内部实现（第三方库），以及 `wrsk/js/models.js` 的 base64 正文（仅解码头与 JSON chunk）。
>
> **行号约定**：正文中 `文件:行号` 均指当前工作区中的实际行号，可直接 `read` 复核。附录 A 给出可复现的取证命令。

---

## 0. 结论速览

| 编号 | 资产类别 | 规模（实测） | 承载位置 | 迁移方式 | 工作量 |
|---|---|---|---|---|---|
| A1 | 外部 GLB 精模 | 7 个 / 8.29 MB 二进制 / 11.05 MB base64 | `models.js`（24 行） | 离线还原成 `.glb` + `bevy_gltf` | 小→中 |
| A2 | 体素方块图集 | 59 个 16×16 tile → 256×256 图集 | `textures.js:17-413` | 离线烘焙 PNG + 移植 `uvRect` | 小 |
| A3 | 物品图标 | 42 个 32×32（20 块体 + 22 手绘） | `textures.js:418-607` | 离线烘焙图标图集 PNG | 小 |
| A4 | SVG→挤出 3D 人物/道具 | 5 处调用点，63 条 `<path>` | creatures/factory/player/space.js | lyon 重写，或离线烘焙 glTF | 中 |
| A5 | SVG 剖面→车削 | 5 条 profile | `space.js:636-649` | Rust 手写 lathe（~40 行） | 小 |
| A6 | 声明式空间站零件 | 81 个零件对象、43 个 `sym:1` | `space.js:650-667` 及数据表 | **已是数据**，转 RON + 30 行生成器 | 小 |
| A7 | 程序化音频 | 42 单发 + 5 循环 + 4 音阶，0 音频文件 | `audio.js` | fundsp 移植（项目 A 已有该约定） | 中 |
| A8 | 运行期 canvas 贴图 | 约 22 处 `CanvasTexture` | 全项目分散 | 就地改写为 Bevy 图像/着色器 | 中 |
| A9 | UI（HTML/CSS） | 518 行 CSS / 39,498 字符 / 206 id + 371 class / 13 keyframes | `style.css`、`index.html` | bevy_ui **重写**（非移植） | 大 |
| A10 | 第三方库 | three.min 589 KB + GLTFLoader 94 KB + SVGLoader 63 KB | `wrsk/js/` | 丢弃，换 `bevy_gltf` + `lyon` | — |

**一句话结论**：WRSK 的**二进制资产迁移量极小**（`wrsk/` 下除了 `models.js` 内嵌的 7 个 GLB，没有任何 `.png/.jpg/.mp3/.ogg/.ttf` 文件——已实测枚举为空），真正的迁移成本集中在 **UI 重写（大）**、**音频合成移植（中）**、**SVG→3D 视觉等价（中）**三处；`models.js` 的 11 MB 有 76% 是三个 2048² PNG，属于可离线优化掉的冗余，不是必须搬运的资产。

---

## 1. `models.js` 的性质

### 1.1 顶层结构（全文只有 24 行）

| 项 | 实测值 | 证据 |
|---|---|---|
| 文件大小 | 11,053,643 B（10.54 MiB） | 文件属性 |
| 总行数 | **24** | `read` 全量 |
| 头部注释 | 第 1–8 行，声明 7 个模型的 CC0 来源 | `models.js:1-8` |
| 顶层声明 | **1 个**：`const MODELS_B64 = {` | `models.js:9` |
| 顶层键 | **7 个**（每键占 2 行：键名 1 行 + base64 字面量 1 行） | `models.js:10,12,14,16,18,20,22` |
| 收尾 | `};` | `models.js:24` |
| 函数 / 分支 / 表达式 | **0 / 0 / 0** | 全文 grep `function`、`if`、`=>` 均无命中 |
| 是否 DATA 表 | **是**，纯字面量对象，无任何计算 | `models.js:9-24` |
| 是否代码 DSL | **否**，无 builder、无 schema、无嵌套结构 | 同上 |
| 全局符号数 | **1**（`MODELS_B64`；脚本顶层 `const` → 词法全局，**不挂到 `window`**） | 消费方用 `typeof MODELS_B64 === 'undefined'` 探测，见 `modellib.js:23` |

**结构形态**（`models.js:9-13` 摘录）：

```js
const MODELS_B64 = {
ship:
"Z2xURgIAAAAwaAAAlAoAAEpTT047…",     // ← 第 11 行，base64 有效字符 35,564（含引号与行尾逗号共 35,567）
crab:
"Z2xURgIAAAA4WQMAMI8AAEpTT057…",
```

即「键名一行、base64 一行」交替。**这种排版是 11 MB 文件只有 24 行的直接原因**：单个模型的内容全部挤在一行里（`models.js:19` 单行 2,703,523 字符）。

### 1.2 逐模型体积与内容（解码 base64 头部 + GLB JSON chunk 实测）

| 键 | 行号 | base64 字符 | GLB 字节 | JSON chunk | nodes | prims | 顶点 | 三角面 | 动画 | 蒙皮 | 内嵌 PNG | PNG 尺寸 | PNG 字节 | 生成器 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `ship` | 10–11 | 35,564 | 26,672 | 2,708 | 2 | 4 | 2,416 | 384 | 0 | 0 | 0 | — | 0 | UniGLTF-1.27（`KHR_materials_unlit`） |
| `crab` | 12–13 | 292,600 | 219,448 | 36,656 | 14 | 4 | 2,455 | 3,624 | **10** | 1 | 0 | — | 0 | FBX2glTF v0.9.7 |
| `strider` | 14–15 | 1,343,420 | 1,007,564 | **238,808** | 64 | 7 | 4,276 | 2,096 | **26** | 1 | 0 | — | 0 | FBX2glTF v0.9.7 |
| `blob` | 16–17 | 232,528 | 174,396 | 15,312 | 19 | 2 | 2,912 | 1,440 | **4** | 1 | 0 | — | 0 | FBX2glTF v0.9.7 |
| `ship_striker` | 18–19 | 2,703,520 | 2,027,640 | 1,636 | 1 | 1 | 4,911 | 4,530 | 0 | 0 | **1** | **2048×2048** | 1,841,630 | Khronos glTF Blender I/O v1.5.17 |
| `ship_dispatcher` | 20–21 | 3,164,568 | 2,373,424 | 1,620 | 1 | 1 | 1,169 | **748** | 0 | 0 | **1** | **2048×2048** | 2,329,866 | Khronos glTF Blender I/O v1.5.17 |
| `ship_insurgent` | 22–23 | 3,280,696 | 2,460,520 | 1,636 | 1 | 1 | 7,648 | 8,292 | 0 | 0 | **1** | **2048×2048** | 2,164,364 | Khronos glTF Blender I/O v1.5.17 |
| **合计** | | **11,052,896** | **8,289,664** | 298,376 | 102 | 20 | **25,787** | **21,114** | **40** | 3 | **3** | | **6,335,860** | |

结构开销 = 11,053,643 − 11,052,896 = **747 B**（注释、键名、逗号、换行）。也就是说该文件 **99.993% 是数据**。

**单模型平均体积** = 11,053,643 ÷ 7 = **1,579,092 B ≈ 1.51 MiB/模型**（中位数 292,600 字符；体量高度偏斜，被 3 艘 Quaternius 船拉高）。

### 1.3 为什么是 11 MB（三个可分离的成因）

1. **base64 固有膨胀 ×1.333**（11,052,896 ÷ 8,289,664 = 1.3333）——内嵌进 JS 字面量的代价，本身可接受。
2. **三个 2048×2048 PNG 占全部 GLB 字节的 76.4%**（6,335,860 ÷ 8,289,664）。
   - `ship_dispatcher` 只有 **748 个三角面**，却带 2,329,866 B 的 2048² 贴图；
   - 3 张 2048² 贴图 RGBA8 解码后 = **48 MB 显存**（RGB8 为 36 MB）。
   - 这是**最不值得搬运的部分**：为 13,570 个三角面（三船合计）付 6 MB 源码 + 48 MB 显存。
3. **`strider` 的 JSON chunk 高达 238,808 B**：FBX2glTF 输出**带缩进的多行 JSON**，26 条动画的 sampler/accessor 元数据全部展开——而这些动画**在游戏里被丢弃**（见 §2.3）。同一模型有效顶点仅 4,276、三角面仅 2,096。

> 补充：`crab`/`strider`/`blob`/`ship` 的 GLB 内**没有 images 数组**（例如 `crab`：219,448 − 36,656 − 20 = 182,772 ≈ buffer 182,764，差 8 B 为 GLB chunk 填充；其余三者同样只差 8 B），即这 4 个模型是纯材质色/顶点色，无贴图。贴图仅存在于 3 艘 Quaternius 船。

### 1.4 消费方式（谁在用）

| 模型 | 消费点 | 用途 |
|---|---|---|
| `ship` | `main.js:363`（大小 5.2）、`main.js:1954`（4.6）、`space.js:514`（5.2）、`space.js:1301-1302`（5.6） | 玩家默认矿船 + 访客船 |
| `ship_striker` / `ship_dispatcher` / `ship_insurgent` | `space.js:1246`（`SHIP_MODEL_NAMES`）、`space.js:1296`（`VISITOR_MODELS`）、`space.js:1301` | 空间站访客 NPC 舰 |
| `crab` / `strider` / `blob` | `creatures.js:14-18`（`GLB_MAP`）、`creatures.js:22-29` | 16 种生态动物按 `data.js:227-242` 的 `type` 字段映射到这 3 个模型，再按生态色 `tint` |

即 **7 个模型覆盖了全部「非方块」实体**：玩家船、3 种 NPC 船、3 种生物原型。

---

## 2. `modellib.js` 的 API 与 `models.js` 的关系

`modellib.js` 全文 **101 行 / 3,975 B**，是唯一的 GLB 消费封装。

### 2.1 暴露 API（`modellib.js:98-101`）

```js
return { init, has, get };
…
window.ModelLib = ModelLib;
ModelLib.init();   // 页面加载即解析
```

| API | 语义 | 证据 |
|---|---|---|
| `init()` | 幂等（`inited` 标志，`modellib.js:20-21`）；把 `MODELS_B64` 每个键 base64→`GLTFLoader.parse`，结果存 `ready[name] = { group, box, maxDim }` | `modellib.js:19-47` |
| `has(name)` | 先 `init()`，返回模板是否就绪 | `modellib.js:49` |
| `get(name, size, opts)` | 返回克隆包装 `Group`，`null` 表示失败（调用方回退体素模型） | `modellib.js:56-96` |

**启动即全量解析**：`modellib.js:101` 在脚本求值时同步调用 `init()`，配合 `index.html:351-352` 的 `<script src="js/models.js">` + `<script src="js/modellib.js">`，意味着 **10.5 MB 的 base64 + 7.9 MB 的 GLB 解析全部发生在首屏**，早于 `index.html:365-381` 的版本自检。`MODELS_B64` 字符串在整个会话中**不会被释放**。

### 2.2 模型 → THREE 对象的构造过程（`modellib.js:27-46` + `56-96`）

**① 解析与「扁平化」（`modellib.js:28-43`）**

```js
gltf.scene.traverse(o => {
  if (o.isMesh || o.isSkinnedMesh){
    const m = new THREE.Mesh(o.geometry, o.material);   // 丢弃骨骼层级
    o.getWorldPosition(m.position);                      // 但烘焙世界变换
    o.getWorldQuaternion(m.quaternion);
    o.getWorldScale(m.scale);
    g.add(m);                                            // 全部挂到同一个 Group
  }
});
const box = new THREE.Box3().setFromObject(g);
ready[name] = { group: g, box, maxDim: Math.max(size.x,size.y,size.z) || 1 };
```

关键设计：**把整棵节点树拍平成「静态 Mesh 列表 + 世界变换」**，并预先算好 `Box3` 与最长边 `maxDim`。

**② 取用时的克隆与材质替换（`modellib.js:56-96`）**

| 步骤 | 行为 | 行号 |
|---|---|---|
| 克隆 | `t.group.clone()`，模板本身永不复用 | 61 |
| 材质转换 | `MeshStandardMaterial → MeshLambertMaterial`；颜色 `convertLinearToSRGB()` | 62-72 |
| 贴图 | 复用 `src.map`，并强制 `map.encoding = LinearEncoding`（注释：避免 sRGB 双重解码变暗） | 73-76 |
| 顶点色 | `if (src.vertexColors) m.vertexColors = true` | 77 |
| 生态染色 | `tint` 时 `m.color.lerp(new THREE.Color(opts.tint), 0.55)`（**硬编码 0.55 混合比**） | 78 |
| 归一化 | `s = size / t.maxDim`，`pivot.scale.setScalar(s)` —— **按最长边等比缩放到 `size` 世界单位** | 84, 93 |
| 朝向修正 | `pivot.rotation.y = opts.yaw || 0`（使模型「前方」=−Z） | 88 |
| 落地对齐 | `inner.position.set(-c.x, opts.ground === false ? -c.y : -t.box.min.y, -c.z)` —— 默认最低点落在 y=0，`ground:false` 时几何中心在原点 | 92 |

**③ 返回结构**：`wrap(Group) → pivot(Group, yaw+scale) → inner(克隆的扁平 Group, 居中位移)`，见 `modellib.js:85-95`。

**材质缓存的作用域缺陷**：`const matCache = new Map()` 定义在 `get()` **函数体内**（`modellib.js:63`），因此**每次 `get()` 都新建一套材质实例**，克隆之间不共享材质。`index.html:302` 允许「NPC 飞船数量」设到 20 ⇒ 最多 20 套独立 `MeshLambertMaterial`（`map` 是共享的，只重复材质对象）。迁移到 Bevy 时这是「自动消失」的问题（`Assets<StandardMaterial>` 天然去重），但反向说明当前实现并未做实例化优化。

### 2.3 重要事实：动画与蒙皮被永久丢弃

| 事实 | 证据 |
|---|---|
| 把 `SkinnedMesh` 转成静态 `Mesh`（绑定姿态） | `modellib.js:31-38`，注释明说「蒙皮网格一并转为静态网格（绑定姿态渲染，克隆安全、无需动画系统）」 |
| 全项目**没有任何** `AnimationMixer` / `clipAction` / `gltf.animations` 使用 | 对全部一方 JS grep `AnimationMixer|SkinnedMesh|gltf\.animations|clipAction`，**唯一命中是 `modellib.js:32` 的这一行判断** |
| 结果 | `crab` 的 10 条、`strider` 的 26 条、`blob` 的 4 条动画（共 **40 条**）随 1,401,408 B（1.34 MB）GLB 一起下载、解析、然后从不上播 |

**迁移含义（正向）**：不需要在 Bevy 里接 `AnimationPlayer`/`AnimationGraph`，图省事。**迁移含义（负向）**：生物只有「平移 + 整体朝向」动画（由 `creatures.js` 的体素逻辑驱动），如果 Semon 想要真正的四足/软体骨骼动画，这 40 条 clip 是目前唯一现成素材，需在还原 `.glb` 时保留。

---

## 3. 贴图管线（`textures.js`）

### 3.1 是否全程序化？——**是，100% canvas，零图片文件**

| 项 | 实测 | 证据 |
|---|---|---|
| 文件规模 | 27,501 B / 607 行 | 文件属性 + 换行计数 |
| 外部图片引用 | **0**（无 `.png/.jpg`、无 `url(`、无 `new Image(`、无 `fetch`） | 全一方 JS + CSS grep 无命中 |
| 随机数 | `mulberry32(seed)` 自带 PRNG，逐 tile 用 `seed = i*7919+13` 播种 ⇒ **确定性可复现** | `textures.js:7-15`, `48` |
| 画布 | `document.createElement('canvas')` | `textures.js:19` |

### 3.2 图集还是独立纹理？——**两级并存**

**① 主图集（体素方块）**：单张 `256×256` canvas，`TS=16, COLS=16`，全部 tile 顺序写入，最后包成一张 `THREE.CanvasTexture`：

```js
const TS = 16, COLS = 16;                               // textures.js:18
canvas.width = TS * COLS; canvas.height = TS * COLS;     // → 256 × 256  (textures.js:20)
const texture = new THREE.CanvasTexture(canvas);         // textures.js:380
texture.magFilter = THREE.NearestFilter;                 // textures.js:381-383
texture.minFilter = THREE.NearestFilter; generateMipmaps = false;
```

**② 按需切出的独立单 tile 纹理**：`tileTexture(name, rx, ry)`（`textures.js:387-398`）用 `drawImage` 从图集裁 16×16 到新 canvas，包独立纹理并设 `RepeatWrapping` + `repeat.set(rx,ry)`，带 `tileTexCache`；`tileCanvas(name)`（`textures.js:399-404`）返回裸 canvas 供图标合成用。用途：机器/空间站材质需要重复平铺（如 `space.js:624-625` 的 `Tex.tileTexture('metal',3,3)`）。

**③ UV 查表**：`uvRect(name)`（`textures.js:407-411`）从 `index[name]` 反算 `{u0,v0,u1,v1}` —— 这是体素网格烘焙 UV 的唯一入口，**迁移时必须原样移植**（含 `v = 1 - (row+1)/COLS` 的翻转约定）。

### 3.3 数量与像素量级

| 项 | 实测 | 证据 |
|---|---|---|
| tile 定义数 | **59**（`tile('name', …)` 出现 59 次） | `textures.js:58-378` |
| 图集容量上限 | `COLS=16` ⇒ 16×16 = **256 tile**，当前用满 4 行（59/16） | `textures.js:18`，`46` |
| 图集像素 | 256×256 = **65,536 px**；实际绘制 59×256 = **15,104 px** | 计算 |
| tile 命名分类 | 基础地形 18（grass/dirt/stone/sand/gravel/log/leaves/planks/water/ice/snow/basalt/alien/barrier…）、星球类型 13（crystal/mush/ash/amber/rust/salt/obsidian/redmoss/hive/murk/glow_shroom）、矿石 6（`orePainter` 参数化：coal/iron/copper/titanium/uranium/gold）、植物 3（sodium/oxygen/carbon，十字面片）、功能方块 19（glass/lamp/metal/vent/furnace/belt/belt_turn/wind_pole/miner/assembler/solar/chest/refinery/reactor/launchpad/storage…） | `textures.js:58-378` |
| tile 被 `data.js` 的 `tiles:{…}` 引用的唯一名 | **55 个**（引用名集合 − 定义名集合 = **空集**，即无「引用了未定义的 tile」） | `data.js` 抽取 `tiles:{…}` 去重；`textures.js:58-378` |
| 定义了但 `data.js` 未引用的 tile | **4 个**：`gravel`、`furnace_on`、`belt_turn`、`wind_pole` | 集合差 `定义 − data.js 引用` |
| 上述 4 个中，被 `data.js` 之外的一方 JS 引用的 | **3 个**：`gravel` → `space.js:1888`（小行星材质）、`furnace_on` → `factory.js:28`（熔炉工作时贴图 + `emissiveMap`）、`wind_pole` → `factory.js:80`（风机塔身） | 逐名 grep |
| **真正无任何引用** | **1 个：`belt_turn`**（`textures.js:311-324`）——全 `wrsk/` 树 grep `belt_turn` 仅命中它自身的定义行 | grep `belt_turn`（simple match，全树）→ 唯一命中 `wrsk/js/textures.js:311`；转弯功能实际由几何实现（`factory.js:247-323` 的 `beltTexMat`/`rebuildBeltVisual` + `index.html:81`/`ui.js:881` 的「自动转弯」说明） |

### 3.4 物品图标（`Icons`，`textures.js:418-607`）

| 项 | 实测 | 证据 |
|---|---|---|
| 尺寸 | 32×32 canvas，惰性生成 + `cache` | `textures.js:419`, `421`, `585-599` |
| 图标总数 | **42** = `ITEMS` 全量（20 个 `iconBlock` + 22 个 `iconFn`） | `data.js` 计数，`textures.js:585-596` 的分派逻辑 |
| 绘制族 | 4 类：`blockIcon`（等距方块，`425-452`）、`flatIcon`（十字面片平铺，`453-458`）、`ingotIcon`（锭，`460-468`）、`crystalIcon`（晶体，`470-477`）、`chunkIcon`（矿石碎块，`479-485`） | `textures.js:425-485` |
| 手绘 `painters` 键 | **24**（`textures.js:486-583`） | 脚本计数 |
| 像素量级 | 42 × 32² = **43,008 px**（按需生成，非一次性） | 计算 |
| DOM 消费 | `Icons.img()` 返回**克隆 canvas** 供多处插入 DOM | `textures.js:600-605`；调用方 `ui.js:11` 处、`player.js:2` 处、`main.js`/`factory.js` 各 1 处 |

---

## 4. SVG→3D 管线的使用点与占比

### 4.1 调用点全清单（**5 个 SVG 源、5 个构建函数**）

| # | SVG 源 | 视口 | `<path>` 数 | 构建函数 | 几何 | 位置 |
|---|---|---|---|---|---|---|
| 1 | `VILLAGER_SVG` | `0 0 48 104` | 16 | `buildVillagerTemplate` | `ExtrudeGeometry` | `creatures.js:71-99`, `101-133` |
| 2 | `BOT_SVG` | `0 0 64 80` | 7 | （伐木机器人） | `ExtrudeGeometry` | `factory.js:589-604`, `610-635` |
| 3 | `TOOL_SVG` | `0 0 120 60` | 13 | `buildToolSVG` | `ExtrudeGeometry` | `player.js:227-252`, `253-290` |
| 4 | `staffSVG(c)` | `0 0 48 104` | 16 | `buildStaffFigure` | `ExtrudeGeometry` | `space.js:669-692`, `693-720` |
| 5 | `GARAGE_SVG` | `0 0 64 96` | 11 | `buildGarageKiosk` | `ExtrudeGeometry` | `space.js:2084-2095`, `2097-2121` |
| | **合计** | | **63** | | | |

统一管线（以 `buildStaffFigure` 为例，`space.js:696-717`）：

```js
const data = new THREE.SVGLoader().parse(staffSVG(c));       // ① 字符串 → path 列表
for (const path of data.paths){
  const fill = path.userData.style.fill;                     // ② 用填充色当语义标签
  const shapes = THREE.SVGLoader.createShapes(path);         // ③ path → Shape
  const geo = new THREE.ExtrudeGeometry(shapes, { depth, bevelEnabled:false, curveSegments:8 });  // ④ 挤出
  geo.translate(-24, 0, zOff);                               // ⑤ 把 SVG 坐标平移到原点
  wrap.add(new THREE.Mesh(geo, matFor(fill)));               // ⑥ 每个 fill 一个 Mesh
}
wrap.scale.set(s, -s, s);                                    // ⑦ SVG y 向下 → 世界 y 向上
wrap.position.y = 100 * s;                                   // ⑧ 贴地
```

**关键设计特征（决定迁移方式）**：

1. **`fill` 颜色被当作文档语义使用**——按 `fill` 查深度表（`creatures.js:108-111`、`player.js:265`）、查 Z 偏移（`creatures.js:113`、`space.js:707`）、决定发光材质（`space.js:2106`、`player.js:263`）。即**颜色即 schema**，迁移时不能只搬几何，必须同时搬这张「颜色→参数」表。
2. **`scale(s, -s, s)` 的负 Y**（`creatures.js:128`、`factory.js:631`、`player.js:281`、`space.js:715`、`space.js:2114`）翻转绕序 —— 在 Bevy 中负缩放会翻转三角形朝向，需要显式 `cull_mode: None` 或预先镜像顶点。
3. **比例常数是魔法数**：`staff` 0.0176（`space.js:714`）、`villager` 0.0172（`creatures.js:114` 注释「全高约 1.75 格」）、`garage` 0.034（`space.js:2113`）、`tool` 0.0052（`player.js:280`）。
4. **`staffSVG(c)` 是参数化的**（8 个颜色字段），5 个岗位各一套配色，定义在 `STAFF_DEFS`（`space.js:722-733`）——**这意味着不能只烘焙 1 个模型，需 5 个变体，或保留参数化**。
5. **`LATHE_PROFILES` 是「SVG 剖面字符串」而非真 SVG**：`space.js:636-642` 定义 5 条 profile（`'0,-64 26,-58 …'`，x=半径 y=高度），`latheFromProfile`（`space.js:643-649`）解析成 `Vector2` 后走 `LatheGeometry`。这是**最容易移植的部分**（纯数值，无解析器）。注意注释里的「SVG 剖面」措辞有误导性（`space.js:618`、`635`）——它不是 SVG 路径语法。

### 4.2 占比

| 项 | SVG 相关行数 | 文件总行数 | 占比 |
|---|---|---|---|
| `creatures.js` | 16 条 `<path>` + 构建函数 ≈ 65 行 | 377 | ~17% |
| `factory.js` | 7 条 + 构建 ≈ 50 行 | 1,110 | ~4.5% |
| `player.js` | 13 条 + 构建 ≈ 65 行 | 992 | ~6.5% |
| `space.js` | 11 条 + 2 个构建 + 5 条 lathe profile ≈ 120 行 | 2,495 | ~4.8% |
| **SVGLoader.js 库本体** | 64,644 B（不可用于 Bevy） | — | 第三方 |

> 行数按「换行符计数」口径实测（文件均以换行结尾）；第一轮测绘中 `textures.js` 记为 608、`player.js` 记为 993，与本口径差 1，属计数方法差异，非内容差异。

**结论：SVG 管线在代码量上占比很小（<8%），但它是 5 类「有人形轮廓的可见物件」的唯一来源**——村民、空间站 5 名职员、停机坪驾驶员、伐木机器人、手持采矿枪、换船电脑。这些是**视觉识别度最高**的资产，因此「占比小 ≠ 迁移可省略」。

### 4.3 声明式空间站零件（**已数据化，是迁移红利**）

`space.js:618-620` 注释明确两种生成方式，第二种是**声明式零件 JSON**：

```js
// ② 声明式零件 JSON（每件：g 形状 / p 位置 / s 尺寸 / r 旋转 / m 材质 / sym 对称）
// 所有位置与尺寸吸附 1 单位栅格；sym:1 的零件强制生成 x 镜像副本（左右对称）
const SGRID = 1;
const q1 = v => Math.round(v / SGRID) * SGRID;              // space.js:621-622
```

`buildParts`（`space.js:650-667`）只支持 3 种几何：`box` / `cyl` / `lathe`（`space.js:654-656`），并做栅格吸附 + `sym` 镜像：

```js
m.position.set(q1(d.p[0]) * (mirror ? -1 : 1), q1(d.p[1]), q1(d.p[2]));      // 659
if (d.r) m.rotation.set(d.r[0], d.r[1]*(mirror?-1:1), d.r[2]*(mirror?-1:1)); // 660
d._m = make(false); if (d.sym) d._sm = make(true);                            // 664-665
```

| 项 | 实测 | 证据 |
|---|---|---|
| 零件对象数 | **81** | grep `{\s*g:\s*'(box|cyl|lathe)'` |
| `sym:1`（镜像）零件数 | **43**（53%） | grep `sym:\s*1` |
| `buildParts` 调用点 | **2**（space.js:889、space.js:1347） | grep |
| 材质表 | `STATION_MATS()` 共 10 个材质，其中 2 个复用图集 tile（`metal`、`metal_dark`，`space.js:624-625`），其余为纯色 | `space.js:623-634` |

**注意副作用**：`space.js:664-665` 在构建时**把 `_m`/`_sm` 写回静态数据表 `d`**——数据被构建过程污染。Rust 移植时应改为纯函数式生成。

---

## 5. 音频管线

### 5.1 程序化合成 or 文件？——**100% WebAudio 程序化合成，零音频文件**

| 项 | 实测 | 证据 |
|---|---|---|
| 文件规模 | 293 行 / 16,435 B | 文件属性 |
| 头部声明 | 「WebAudio 程序化音效 + 氛围音乐引擎（全部合成，无外部素材）」 | `audio.js:3` |
| 音频文件 | **0**（`wrsk/` 下无 `.mp3/.ogg/.wav`，已全树枚举） | 枚举为空 |
| 图元 | `osc(type,freq,t0,dur,gain,dest,freqEnd)`（`audio.js:31-39`）、`noise(...)`（`48-57`）、`env(...)` 包络（`26-30`） | |
| 噪声源 | `ctx.createBuffer(1, sampleRate*2, sampleRate)` 就地生成白噪，缓存复用 | `audio.js:40-47` |
| 母线 | `master`(0.7) → `sfxBus`(0.9) / `musBus`(0.45) | `audio.js:16-18` |

### 5.2 数量与类型

| 类别 | 数量 | 明细 |
|---|---|---|
| 单发音效 `S.<name>` | **42** | 完整名单（脚本提取，`audio.js:61-154`，按功能分组、互不重叠）：<br>**UI 5** — uiClick, uiOpen, uiClose, uiError, hover<br>**采集/建造/移动 8** — pickup, craft, place, dig, breakBlk, step, jump, land<br>**生存 3** — hurt, hazBeep, recharge<br>**机器/容器 2** — insert, openChest<br>**任务与科技 4** — questDone, questNew, research, machinePlace<br>**经济 3** — coin, buy, dock<br>**扫描 2** — scan, scanHit<br>**舰船与太空 12** — laserHit, shipDamage, alarm, takeoff, landShip, pulseStart, pulseEnd, shoot, explode, reentry, enemyShoot, hullHit<br>**访客船 3** — visitorWhoosh, visitorLand, visitorLift<br>合计 5+8+3+2+4+3+2+12+3 = **42** |
| 持续循环 `loops.*` | **5** | `laser`（`179-190`）、`jet`（`191-198`）、`engine`（`199-211`，带 `set('speed')` 参数化）、`pulse`（`212-220`）、`warp`（`222-236`） |
| 参数化音量音效 | **5** | `visitorWhoosh/Land/Lift`、`enemyShoot`（`v` 距离衰减）、`hullHit`（`v`）；见 `audio.js:132-154` |
| 氛围音乐 | 4 音阶 | `planet`(C 大调)/`space`(A 小调)/`station`(D)/`danger`，`audio.js:242-247`；`padNote`(`248-258`) + `pluck`(`259-265`) + `tick` 900 ms 定时器（`266-281`） |

### 5.3 消费强度（决定移植优先级）

| 文件 | `Sound.*` 调用次数 |
|---|---|
| `main.js` | **102** |
| `ui.js` | 47 |
| `station.js` | 25 |
| `player.js` | 24 |
| `space.js` | 18 |
| `creatures.js` | 1 |

**移植含义**：调用点共 **217 处**，说明 `Sound.play(name, ...)` 是一个覆盖面极广的接口。**只要保持 `play(name)` 的签名与 42 个名字不变**，Bevy 侧只需实现一个等价的合成后端（项目 A 已用 `fundsp` 做程序化合成，见 `okf/音频.md:4`：*「fundsp 程序化合成 + Bevy AudioPlugin —— 零外部音频资产的音效/BGM 方案」*），**调用点零改动**（仅 `Sound` → Rust 资源）。这是本次迁移中「性价比最高」的一项。

**需要保留的参数化**：`engine.set('speed', v)`（`audio.js:209`，把速度映射到滤波器截止频率与振荡器频率）、`visitor*(v)` 的距离衰减。若改为预渲染 WAV，这两个参数化能力会丢失。

---

## 6. 可移植性矩阵

> 「工作量」为**量级估计**（小 / 中 / 大 / 重写），基于本报告实测的代码规模、调用点数量与 API 复杂度；「建议」为推荐路线。

| # | 资产 | 现状证据 | 迁移到 Bevy 的方式 | 工作量 | 建议与理由 |
|---|---|---|---|---|---|
| **1** | **7 个 GLB 精模**（8.29 MB） | `models.js:9-24`；`modellib.js:19-47` | **离线还原**：脚本读 `MODELS_B64` → `atob` → 写 `.glb` 到 `assets/models/`；运行时 `AssetServer::load` + `bevy_gltf`；再用一个 normalize 系统复刻 `modellib.get()` 的「最长边缩放 + 居中 + 贴地 + yaw + tint」 | **小**（还原）→ **中**（复刻 get 语义） | **先做瘦身再搬**：3 张 2048² 贴图对 748~8,292 面的模型过度，建议离线降到 256²（或调色板/KTX2+BC7），可把 6.34 MB → ~0.2 MB、48 MB 显存 → ~0.75 MB。`KHR_materials_unlit`（`ship`）在 Bevy 需换 `unlit: true` |
| **2** | **7 个模型的 40 条动画 + 3 个蒙皮** | `modellib.js:31-38` 拍平；全项目无 `AnimationMixer` | ① 保持丢弃 → **零成本**；② 若要加强生物表现，需 `AnimationPlayer` + `AnimationGraph` 并重做状态机 | **丢弃：0** / 启用：**中** | 现状是「付了 1.34 MB GLB（1.87 MB base64）下载+解析成本却从不上播」。**先决策**：迁移时若确定不用动画，还原 `.glb` 时可先剥离动画以再省体积（`strider` 的 238,808 B JSON chunk 几乎全是动画元数据）；若想用，`crab`(10)/`strider`(26)/`blob`(4) 是现成素材 |
| **3** | **方块图集**（59 tile / 256×256） | `textures.js:17-413` | **离线烘焙**：用 headless 浏览器/node-canvas 跑一次 `Tex.canvas` → 导出 `atlas.png` + `{name: index}` 映射（RON）；Rust 侧移植 `uvRect()`（`textures.js:407-411`）供体素网格烘焙 UV | **小** | `mulberry32` 是确定性 PRNG（`textures.js:7-15`），一次烘焙结果与运行时**逐像素一致**——不需要在 Rust 里重写 59 个绘制函数。注意 `NearestFilter + generateMipmaps:false`（`textures.js:381-383`）要在 Bevy 用 `ImageSampler::nearest()` 对齐，否则像素风糊掉 |
| **4** | **按需单 tile 纹理** | `tileTexture()` `textures.js:387-398` | 同一张图集 + 每材质独立的 `uv_transform`（repeat） | **小** | Bevy `StandardMaterial::uv_transform` 直接对应 `RepeatWrapping + repeat.set(rx,ry)`；**不需要**为每种重复度另切纹理 |
| **5** | **42 个物品图标** | `textures.js:418-607` | 离线烘焙成一张 336×192（7×6）图标图集 PNG + `name→index` RON；Bevy UI 用 `ImageNode` + `TextureAtlas` | **小** | 42 个 32² 图标合成单图 ≈ 64 KB PNG，比 42 个独立文件更好管理。`Icons.img()` 的「克隆 canvas 供多处插入 DOM」（`textures.js:600-605`）在 Bevy 中天然无意义（`ImageNode` 可共享句柄） |
| **6** | **SVG→挤出 人形/道具**（5 源 / 63 path） | `creatures.js:71-133`、`factory.js:589-635`、`player.js:227-290`、`space.js:669-720`、`space.js:2084-2121` | **两条路**：<br>① **离线烘焙**：headless 浏览器里跑这 5 段构建代码，导出 `.glb`/`.obj`（staff 需 5 个配色变体）→ `bevy_gltf`；<br>② **Rust 重写**：用 `lyon`（`lyon_svg` 解析 path + `lyon_tessellation` 三角化）+ `bevy_mesh` 沿 Z 挤出，逐 `fill` 查表给深度/Z 偏移 | ①**小–中** ②**中** | 推荐 **①离线烘焙**：这 5 类物体是静态的（仅整体上下浮动/旋转），视觉等价性最高、代码量最小。**但必须保留**「`fill` 颜色 → `{depth, zOffset, 材质类型}`」这三张表（`creatures.js:108-113`、`player.js:263-265`、`space.js:704-711`、`space.js:2106`），否则侧面厚度与「眼睛只在前脸」的正面性会丢失。若必须保留 5 套职员配色的参数化，则对 5 个岗位各烘焙一次即可（`STAFF_DEFS` 仅 5 条，`space.js:722-733`） |
| **7** | **SVG 剖面 → 车削**（5 条） | `LATHE_PROFILES` `space.js:636-642`；`latheFromProfile` `space.js:643-649` | Rust 手写 lathe：`Vec<Vec2>` + 绕 Y 轴 N 段环生成三角带（~40 行） | **小** | 纯数值、无解析器依赖。**不要**为它引入 SVG 库。注意 `LATHE_PROFILES` 注释自称「SVG 剖面」但格式是 `'x,y x,y …'` 自定义串（`space.js:635`），不是 SVG 语法 |
| **8** | **声明式空间站零件**（81 件 / 43 镜像） | `space.js:618-667`、`889`、`1347` | 数据表原样转 RON（`g/p/s/r/m/sym` 六字段）；Rust 写 `build_parts` 生成 `Mesh3d` 子实体，box/cyl/lathe 三种 | **小** | **本次迁移最大红利**：资产已经是数据。只需注意两点：第 1，`q1()` 的 `SGRID=1` 栅格吸附要保留（`space.js:621-622`）；第 2，不要复刻 `d._m = …` 对数据表的写入（`space.js:664-665`） |
| **9** | **程序化音频**（42 + 5 + 4） | `audio.js:61-236` | 保持 `play(name)` 接口，用 `fundsp` 重写 `osc`/`noise`/`env` 三个图元，42 条配方逐条转 graph；5 个循环转带参数的 `Net`（对应 `set()`） | **中** | 项目 A 已有既有约定（`okf/音频.md`、`okf/项目结构.md:166`：`audio.rs` = fundsp 程序化音效合成），**风格一致、复用现成基础设施**。217 个调用点因接口不变而零改动。**不建议**改成 42 个音频文件——会丢掉 `engine`/`visitor*` 的参数化 |
| **10** | **运行期 canvas 贴图**（约 22 处） | `space.js:37-107`（太阳表面/日冕）、`space.js:566-599`（星系精灵）、`space.js:751-757`（终端行情大屏）、`space.js:1666-1684`（云壳）、`main.js:235-266`、`main.js:1929`、`main.js:2286`、`main.js:2459-2463`、`player.js:105/216-223/410-412`、`ui.js:1025-1055`、`net.js:202-206`、`factory.js:925-927` | 逐处改写：UI 类（行情屏、星图）→ Bevy UI `ImageNode`/自定义材质；世界类（太阳、云、星系精灵）→ `bevy_image` 程序化生成 + `StandardMaterial`/自定义 `ShaderMaterial` | **中** | 22 处分散，但每处都是**自包含的小函数**，可逐个搬运；风险点是 `space.js` 的滚动行情大屏依赖每帧 `texture.needsUpdate = true`（CPU→GPU 上传），Bevy 侧应改为 `Image` 更新或直接当作 UI 文本 |
| **11** | **UI（HTML/CSS）** | `style.css` 518 行 / 39,498 字符 / **206 个 id 选择器 + 371 个 class 选择器 + 13 个 @keyframes + 395 个规则块**；`index.html` 384 行、18 个面板区 | **重写**为 `bevy_ui`（或沿用项目 A 的 `bevy_egui` 路径） | **大 / 重写** | 这是**唯一无法「移植」只能「重写」**的部分。`index.html` 已列出完整信息架构（启动/加载/HUD/背包/合成/机器/科技树/贸易/创造/星球地图/星系图/存档/联机/暂停/设置/对话框），可作为**需求清单**。项目 A 已有 `docs/design/ak-flat-ui-spec.md`（31 KB）等扁平化 UI 规格，**建议映射到该设计系统而非照抄 CSS**。CSS 里无 `url()`、无 `@font-face`（`style.css` 全文 0 个 url 引用），所以没有字体/图片资产需要搬 |
| **12** | **字体** | `style.css:6-7`：`--font:'Segoe UI',system-ui,sans-serif`；`--mono:'Consolas','Courier New',monospace` | 无资产可搬；Bevy UI 需自带 CJK 字体 | **0（资产）** | WRSK 全用**系统字体**，所以「WRSK 字体迁移」不存在。但 Semon 的 UI 大量中文 + 等宽数字（CSS 中 `font-family` 声明 46 处，其中 `var(--mono)` **36 处**、`var(--font)` 9 处），需沿用项目 A 已有的 HarmonyOS Sans SC 嵌入字体（`src/…/fonts.rs:10`、`src/…/mod.rs:104`） |
| **13** | **第三方库**（three.min 589 KB / GLTFLoader 94 KB / SVGLoader 63 KB） | `index.html:348-350` | **丢弃** | — | `bevy_gltf` 替代 GLTFLoader；SVG 需求用 `lyon` 或离线烘焙替代（见 #6） |

### 6.1 迁移批次建议

| 批次 | 内容 | 依据 |
|---|---|---|
| P0（1–2 天） | #8 空间站零件表 → RON；#7 lathe；#3 图集离线烘焙 + `uvRect` 移植 | 全为「小」，且都是数据/纯数值，无外部依赖 |
| P1（3–5 天） | #1 GLB 还原 + 瘦身（2048²→256²）；#5 图标烘焙；#2 动画取舍决策 | 需要一次性离线脚本，之后是纯加载 |
| P2（1–2 周） | #9 音频 fundsp 移植；#6 SVG 离线烘焙（含 5 套职员配色） | 中等，可独立并行；接口不变 ⇒ 调用点零改动 |
| P3（2–4 周） | #11 UI 重写；#10 运行期贴图逐处改写 | 唯一的大块；建议以 `index.html` 为需求清单、对接 `ak-flat-ui-spec.md` |

---

## 7. 仓库卫生

### 7.1 实测清单

| 项 | 实测 | 证据 |
|---|---|---|
| `wrsk/` 总体积 | **12,554,085 B ≈ 11.97 MiB** | 递归求和 |
| `wrsk/js/models.js` 占比 | 11,053,643 / 12,554,085 = **88.0%** | 计算 |
| `wrsk/` 下二进制文件 | **0 个**（枚举 `.png/.jpg/.jpeg/.gif/.svg/.mp3/.ogg/.wav/.glb/.gltf/.fbx/.obj/.ttf/.otf/.woff`） | 全树枚举为空 |
| `wrsk.rar` | **7,685,606 B ≈ 7.33 MiB**，RAR4 魔数 `Rar!` + `0x1A 0x07 0x00` | 字节读 |
| `wrsk.rar` 内容 | **同一份 `wrsk/` 树**（可提取到 `wrsk/js/main.js`、`wrsk/js/models.js`、`wrsk/js/textures.js`、`wrsk/css/style.css`、`wrsk/index.html`、`wrsk/game.html`、`wrsk/server.ps1` 等 20+ 条目名），且归档根**另有一个 `index.html`** | Latin-1 扫描可打印串 |
| `wrsk.rar` 时间戳 | 2026-07-24 18:19:26，**晚于** `wrsk/` 内所有源文件（最新 `wrsk/index.html` 2026-07-19 05:58） | 时间戳排序 |
| `.gitignore` 状态 | `/.gitignore` 末行 `/wrsk.rar` —— **已忽略版本控制**，但仍留在工作区 | `.gitignore` |
| 重复字体 | `fonts/HarmonyOS_SansSC_Semibold.ttf` 与 `assets/fonts/HarmonyOS_SansSC_Semibold.ttf`：**同大小 8,409,696 B，同 SHA256 `794EACA447316607A98D46B9D3269271C285A19DFD26CAD608E3E52368EB855E`** | `Get-FileHash` |
| 字体引用情况 | `fonts/` **在用**：`src/…/fonts.rs:10`（`#[folder = "fonts/"]`，rust-embed）+ `src/…/mod.rs:104`（`include_bytes!("../../../fonts/HarmonyOS_SansSC_Semibold.ttf")`）。`assets/fonts/` **全仓零引用** | grep `assets/fonts` 全仓（排除 target）**0 命中** |
| `assets/` 目录 | 仅两项内容：`assets/fonts/HarmonyOS_SansSC_Semibold.ttf`（8.0 MB，死）+ `assets/ui/shaders/_deprecated/neon_border.wgsl`（1,198 B，在 `_deprecated` 下） | 枚举 |
| 重复 HTML | `wrsk/index.html` 与 `wrsk/game.html`：**同大小 19,580 B，同 SHA256 `EA3B5AAE7135BA2B8F2FD876C5DDA6ACEBAFA454D01F9E17982153FC9D6D6B6D`** | `Get-FileHash` |
| `game.html` 引用 | 全仓（`.md/.js/.html/.ps1/.bat/.txt`，排除 target）grep `game.html` → **0 命中** | grep |
| 空文件 | `wrsk/点击index.html启动游戏.txt` = **0 B** | 文件属性 |
| 顶层目录体积（排除 target） | `.git` 20.71 MB、`wrsk` 11.97 MB、`fonts` 8.02 MB、`assets` 8.02 MB、`src` 1.68 MB、`.workbuddy` 1.04 MB、`okf` 0.48 MB、`docs` 0.34 MB、`data` 0.23 MB | 递归求和 |

### 7.2 处置建议

| 建议 | 对象 | 预计回收 | 风险 |
|---|---|---|---|
| **1. 删除 `assets/fonts/HarmonyOS_SansSC_Semibold.ttf`** | 全仓零引用的重复字体 | **8.02 MiB** | **低**：`fonts/` 是编译期唯一来源（rust-embed + include_bytes 均指 `fonts/`），删 `assets/fonts/` 不影响构建。但需确认 Bevy **运行时**不通过 `AssetServer` 按字符串路径加载字体（本仓 grep `assets/fonts` 与 `asset_server.load` 均无命中，符合「字体是 egui 注入 / include_bytes 嵌入」的现状） |
| **2. `wrsk.rar` 移出工作区**（移入备份区或外部存储） | 已 gitignore 的归档 | **7.33 MiB** | **低**：与工作区 `wrsk/` 内容重复，且时间戳更晚 ⇒ 无独有信息价值。若担心它含归档根的额外 `index.html`，删除前先确认根 `index.html` 是否与 `wrsk/index.html` 相同 |
| **3. 删除 `wrsk/game.html`** | 与 `index.html` 字节相同的孤儿副本 | 19.6 KiB | **低**：全仓零引用；真正入口是 `index.html`（`wrsk/启动联机主机.bat` 也不引用 `game.html`，`server.ps1` 同理） |
| **4. 删除 `wrsk/点击index.html启动游戏.txt`** | 0 字节的「说明文件」 | 0 B | 无。若其用于「双击打开目录」的口语提示，说明内容已丢失，建议改为真正的 `README.md` |
| **5. 拆分 `models.js`** | 24 行 / 10.5 MB 单行字面量 | 不回收但**大幅改善可维护性** | **低**：将 7 个 GLB 还原为 `assets/models/*.glb`，`models.js` 只保留一张 `MODEL_FILES` 名表；顺带解决「单行 3.28 M 字符导致所有 diff/编辑器/`grep` 上下文失效」的问题 |
| **6. 修正 `index.html:40` 的素材声明** | 「所有素材程序化生成」 | — | **低**：与 `models.js:2-7`（7 个外部 CC0 GLB 内嵌 base64）直接矛盾，见发现 `ASSET-04` |
| **7. 为 `wrsk/` 加体积护栏** | 单文件 10.5 MB 入库 | — | 建议 `.gitignore` 或 CI 检查「单文件 > 2 MB 需说明」；当前 `wrsk/js/models.js` 占 web 包 88% |

---

## 8. 发现清单

| ID | 严重度 | 标题 | 证据（文件:行号 / 实测值） |
|---|---|---|---|
| **ASSET-01** | high | `models.js` 是可被移出代码的单体数据文件：11,053,643 B 占 `wrsk/` 总体积的 88.0%、全文仅 24 行、99.993% 为 base64 字面量；且在首屏同步解析（`modellib.js:101`） | `wrsk/js/models.js:9-24`；`wrsk/js/modellib.js:19-47, 101`；`wrsk/index.html:351-352`；实测 11,053,643 / 12,554,085 = 88.0%；结构开销仅 747 B；`MODELS_B64` 全程不释放 |
| **ASSET-02** | high | 3 张 2048×2048 PNG 占用 6,335,860 B（占所有 GLB 字节 76.4%）与约 48 MB RGBA 显存，服务对象仅 13,570 个三角面；`ship_dispatcher` 尤甚：748 面配 2,329,866 B / 2048² 贴图 | 解码 GLB 后读 PNG IHDR：`ship_striker` 2048×2048 / 1,841,630 B；`ship_dispatcher` 2048×2048 / 2,329,866 B（tris=748）；`ship_insurgent` 2048×2048 / 2,164,364 B；`wrsk/js/models.js:18-23` |
| **ASSET-03** | medium | 40 条动画与 3 个蒙皮随 GLB 一起分发、解析，然后被永久丢弃：`modellib.js` 把 `SkinnedMesh` 拍平为绑定姿态静态 `Mesh`，全项目无任何 `AnimationMixer`/`clipAction`/`gltf.animations` 使用 | `wrsk/js/modellib.js:30-38`（含注释「蒙皮网格一并转为静态网格…无需动画系统」）；全一方 JS grep `AnimationMixer|clipAction|gltf\.animations` → 唯一命中是 `modellib.js:32`；动画数实测 `crab`=10、`strider`=26、`blob`=4，共 40；三者合计 GLB 1,401,408 B（base64 1,868,548 B）；`strider` 的 JSON chunk 因此膨胀到 238,808 B，而有效几何仅 2,096 三角面 |
| **ASSET-04** | medium | 文档/入口声明与代码不符：`index.html` 启动页宣称「所有素材程序化生成」，但 `models.js` 头部明确列出 7 个内嵌外部 CC0 模型（Kenney Space Kit、Quaternius Ultimate Spaceships、Crab/Deer/Slime） | `wrsk/index.html:40`（`<div class="boot-ver">…所有素材程序化生成</div>`）对比 `wrsk/js/models.js:1-8`（「外部 CC0 模型内嵌 base64」并逐条给出 kenney.nl / quaternius.com / poly.pizza 链接）与 `wrsk/js/creatures.js:13`（「外部精模映射（CC0）」） |
| **ASSET-05** | low | `textures.js` 存在 3 处无引用的绘制资产：`Icons.painters` 中 `glass_item`、`stone_item` 两个绘制器无人调用（有效 22/24），以及 tile `belt_turn` 全树无引用（有效 58/59） | 绘制器：`wrsk/js/textures.js:544-545`；`data.js` 的 `iconFn` 取值集合 22 项不含这两者，`textures.js:595` 的分派只认 `painters[def.iconFn]`。tile：`wrsk/js/textures.js:311-324`；全 `wrsk/` 树 grep `belt_turn` **唯一命中即该定义行**；转弯实为几何实现（`wrsk/js/factory.js:247-323`、`wrsk/js/ui.js:881`） |
| **ASSET-06** | high | 仓库根存在字节相同的重复字体（各 8,409,696 B），其中 `assets/fonts/` 一份**全仓零引用**，属 8.02 MiB 死重量 | `fonts/HarmonyOS_SansSC_Semibold.ttf` 与 `assets/fonts/HarmonyOS_SansSC_Semibold.ttf` 同 SHA256 `794EACA4…855E`；在用路径为 `src/…/fonts.rs:10`（`#[folder = "fonts/"]`）与 `src/…/mod.rs:104`（`include_bytes!("../../../fonts/HarmonyOS_SansSC_Semibold.ttf")`）；全仓（排除 `target/`）grep `assets/fonts` → **0 命中** |
| **ASSET-07** | high | `wrsk.rar`（7,685,606 B = 7.33 MiB）是同一份 `wrsk/` 树的归档副本，时间戳晚于所有源文件却留在工作区；它已列入 `.gitignore`，但体积相当于 web 游戏自身的 61% | RAR4 魔数 `Rar!␚␇␀`；扫描到条目名 `wrsk/js/models.js`、`wrsk/js/main.js`、`wrsk/css/style.css`、`wrsk/index.html`、`wrsk/game.html`、`wrsk/server.ps1` 等 20+ 项；归档根另含一个 `index.html`；mtime 2026-07-24 18:19:26 vs `wrsk/index.html` 2026-07-19 05:58:05；`.gitignore` 末行 `/wrsk.rar` |
| **ASSET-08** | medium | `wrsk/index.html` 与 `wrsk/game.html` 字节完全相同（各 19,580 B），且 `game.html` 在全仓无任何引用；另有 0 字节的 `wrsk/点击index.html启动游戏.txt` | 两文件同 SHA256 `EA3B5AAE…6B6D`；全仓（`.md/.js/.html/.ps1/.bat/.txt`，排除 target）grep `game.html` → 0 命中；`wrsk/点击index.html启动游戏.txt` 长度 0 |
| **ASSET-09** | info | WRSK 的**二进制资产面为零**：`wrsk/` 下不存在任何 `.png/.jpg/.gif/.svg/.mp3/.ogg/.wav/.glb/.gltf/.fbx/.obj/.ttf/.otf/.woff` 文件；唯一的外部素材字节是内嵌在 `models.js` 里的 7 个 GLB | 全树按扩展名枚举 → 空；`wrsk/js/textures.js:19,380,391,401,421`（全 canvas）；`wrsk/js/audio.js:40-47`（就地生成白噪）；`wrsk/css/style.css:6-7`（系统字体 `'Segoe UI'` / `'Consolas'`）；CSS 全文 `url(` 引用数为 **0** |
| **ASSET-10** | medium | 真正的迁移成本在 UI：`style.css` 518 行 / 39,498 字符 / 395 个规则块 / 206 个 id 选择器 / 371 个 class 选择器 / 13 个 `@keyframes` / 0 个 `@media`，与 `index.html` 的 18 个面板区块共同构成纯 DOM 信息架构 ⇒ 只能重写，无法移植 | `wrsk/css/style.css`（全文实测计数）；`wrsk/index.html:13-330`（启动/加载/帮助/HUD/背包/机器/科技树/贸易/创造/星球地图/星系图/存档/联机/暂停/设置/对话框/转场）；可复用资产：`docs/design/ak-flat-ui-spec.md`（31,092 B） |
| **ASSET-11** | low | 「最大迁移红利」与「一个易踩的坑」：空间站资产已是声明式数据（81 个零件、43 个对称镜像），可近乎零成本转 RON；但同一处代码在构建时把 `_m`/`_sm` **写回静态数据表**，污染数据并破坏可重入性 | 红利：`wrsk/js/space.js:618-620`（注释明示两种生成方式与字段语义）、`650-667`（`buildParts` 仅 3 种几何）、实测 81 个零件 / 43 个 `sym:1`；坑：`wrsk/js/space.js:664-665`（`d._m = make(false); if (d.sym) d._sm = make(true);`） |
| **ASSET-12** | low | `modellib.get()` 的材质缓存作用域在函数体内，导致每个克隆各建一套材质，克隆之间不共享；配合设置项「NPC 飞船数量」上限 20，最多产生 20 套等价材质 | `wrsk/js/modellib.js:63`（`const matCache = new Map();` 位于 `get` 内）；`wrsk/js/modellib.js:64-82`；`wrsk/index.html:302`（`<input id="setNpc" min="0" max="20">`）。迁移到 Bevy 后 `Assets<StandardMaterial>` 天然去重，此项自动消失 |

---

## 附录 A：取证命令（可复现）

以下命令均为**只读**，未修改任何文件。

**A1 — `models.js` 逐模型元数据（base64 → GLB 头 → JSON chunk）**

```powershell
$p="C:\Users\Administrator\Game\test\semon-n\wrsk\js\models.js"
$lines=[System.IO.File]::ReadAllLines($p)
foreach($i in 10,12,14,16,18,20,22){
  $key=$lines[$i-1].Trim().TrimEnd(':')
  $s=($lines[$i] -replace '[^A-Za-z0-9+/=]','')      # 关键：必须剥掉行尾逗号/引号
  $b=[System.Convert]::FromBase64String($s)
  $jsonLen=[System.BitConverter]::ToUInt32($b,12)
  $o=([System.Text.Encoding]::UTF8.GetString($b,20,$jsonLen))|ConvertFrom-Json
  "{0,-16} GLB={1,9} json={2,6} nodes={3} meshes={4} imgs={5}" -f $key,[System.BitConverter]::ToUInt32($b,8),$jsonLen,@($o.nodes).Count,@($o.meshes).Count,@($o.images).Count
}
```

> 注意：`$lines[$i].Trim().Trim('"')` 是**错误**写法——行尾是 `",`（引号在逗号前），`Trim('"')` 不会剥掉引号，导致除最后一项外全部 `FromBase64String` 抛 `FormatException`。必须用正则 `-replace '[^A-Za-z0-9+/=]',''`。

**A2 — 内嵌 PNG 尺寸（读 IHDR）**

```powershell
$binOff = 20 + $jsonLen                                   # GLB header(12) + chunk header(8)
$bv = $o.bufferViews[[int]$o.images[0].bufferView]
$imgOff = $binOff + 8 + [int]$bv.byteOffset               # +8 = BIN chunk header
$w = [int]$b[$imgOff+16]*16777216 + [int]$b[$imgOff+17]*65536 + [int]$b[$imgOff+18]*256 + [int]$b[$imgOff+19]
$h = [int]$b[$imgOff+20]*16777216 + [int]$b[$imgOff+21]*65536 + [int]$b[$imgOff+22]*256 + [int]$b[$imgOff+23]
```

**A3 — tile 与 painters 计数**

```powershell
$t=[System.IO.File]::ReadAllText("…\wrsk\js\textures.js")
([regex]::Matches($t,"(?m)^\s*tile\('([^']+)'")).Count      # → 59
([regex]::Matches($t,'(?m)^\s{4}([a-z_0-9]+)\(\)\{')).Count  # → 24 (painters)
```

**A4 — 重复资产哈希**

```powershell
Get-FileHash "…\fonts\HarmonyOS_SansSC_Semibold.ttf","…\assets\fonts\HarmonyOS_SansSC_Semibold.ttf" -Algorithm SHA256
Get-FileHash "…\wrsk\index.html","…\wrsk\game.html" -Algorithm SHA256
```

**A5 — `wrsk.rar` 内容（无 RAR 工具时的替代取证）**

```powershell
$b=[System.IO.File]::ReadAllBytes("…\wrsk.rar")
[System.Text.Encoding]::ASCII.GetString($b,0,8)              # → "Rar!…"
$lat=[System.Text.Encoding]::GetEncoding(28591).GetString($b)
[regex]::Matches($lat,'[\x20-\x7E]{6,}') | ForEach-Object { $_.Value } |
  Where-Object { $_ -match '\.(js|html|css|ps1|bat|txt|json|md)$' } | Sort-Object -Unique
```

> 本机 `tar.exe`（bsdtar）在沙箱下被拒绝执行（`Access is denied`），故未做完整归档解包；上述「可打印串扫描」足以证明 `wrsk.rar` 含 `wrsk/` 全树条目名。

---

## 附录 B：本次审计的显式边界

1. **未运行、未编译 WRSK 或 Semon**。所有数值（字节数、行数、选择器数、三角面数、动画数）均来自静态读取与 base64/GLB 头部解码，未做运行时验证。
2. **`models.js` 的 base64 正文未被完整解读**：每个模型只解出 GLB 头（12 B）+ JSON chunk + BIN chunk 中 3 张 PNG 的 IHDR 头（前 24 B）。顶点/三角面数取自 accessor 的 `count` 字段，而非实际遍历 buffer；因此「顶点/三角面」是元数据声明值，不是重新统计值。
3. **未审计三个第三方库内部实现**（`three.min.js`、`GLTFLoader.js`、`SVGLoader.js`），仅在「调用方」意义上引用其 API（`SVGLoader.parse`、`SVGLoader.createShapes`、`GLTFLoader.parse`）。
4. **`wrsk.rar` 未解包**（本机无可用 RAR 解压器，`tar.exe` 被沙箱拒绝）；其内容结论基于魔数与可打印条目名扫描，**未逐一比对归档内文件与工作区文件是否字节一致**——只证明了「归档包含同名条目」。
5. **`ASSET-05`（无引用的绘制资产）的结论口径**：`painters` 死代码与 `belt_turn` 均以「全 `wrsk/` 树字符串 grep」为判据，属**保守下界**；若有运行时字符串拼接引用（本报告未发现此类写法），可能低估。tile 差集已按脚本精确计算（`定义集 − data.js 引用集 = {gravel, furnace_on, belt_turn, wind_pole}`），其中前三者已逐名确认为其它文件所用，只有 `belt_turn` 全树无引用。
6. **工作量量级（小/中/大/重写）是判断，不是实测**；其依据是本报告给出的代码规模、调用点数量与 API 复杂度，已在 §6 各行注明。
7. **未审查 `wrsk/js/data.js` 的玩法数据**（BLOCKS/ITEMS/RECIPES/TECH/QUESTS/BIOMES/TRADE_GOODS）——该部分属于第一轮测绘与后续「玩法数据迁移」主题，本报告仅在需要证明「贴图/图标被哪些名字引用」时引用其计数。
