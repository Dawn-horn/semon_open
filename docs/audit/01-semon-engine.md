# Semon 客户端引擎能力与网络架构现状审计

> 审计编号前缀：`SEMON-E-`
> 对象：项目 A「Semon / 星域探索」（Rust + Bevy 0.18.1），根目录 `C:/Users/Administrator/Game/test/semon-n`
> 目的：回答"当前客户端工程能否承载一个实时 3D 无缝宇宙"这一前提问题
> 方法：**只读**审计。用 read / grep / glob 采样；**未执行** `cargo build` / `cargo test` / `cargo check`（遵守项目铁律，见 §6.1）
> 产出：本文件（唯一新建文件）

---

## 0. 审计范围与证据基线

### 0.1 代码规模（实测，行数含空行）

| 模块组 | 文件数 | 总行数 |
|---|---:|---:|
| `src/client/**`（含 `ui/`） | 32 | 14,889 |
| ├ `src/client/ui/**` | 25 | 13,098 |
| `src/server/**` | 29 | 15,386 |
| `src/common/**` | 7 | 3,417 |
| `src/main.rs` + `src/lib.rs` | 2 | 149 |
| **`src/` 合计** | **68** | **33,841** |

另有 `examples/*.rs` 5 个、`build.rs` 1 个（未计入上表）。

### 0.2 本次实际读取/检索的关键文件

- `Cargo.toml`、`.gitignore`、`build.rs`、`version.rc`
- `src/main.rs`、`src/lib.rs`
- `src/client/mod.rs`、`src/client/network_task.rs`（全文）、`src/client/fonts.rs`、`src/client/audio.rs`（音频系统段）
- `src/client/ui/mod.rs`（全文）、`src/client/ui/resources.rs`（全文）、`src/client/ui/pages/mod.rs`、`pages/home.rs`、`pages/settings.rs`
- `src/common/{types,network,tls,config}.rs`
- `src/server/{mod,core,db}.rs`
- 知识库：`.workbuddy/memory/MEMORY.md`、`okf/客户端/Bevy新UI重构计划.md`、`okf/系统架构/开发路线.md`、`okf/系统架构/开发方向决策记录.md`、`okf/探索系统/探索引擎.md`
- 外部权威参照（**只读**，用于判定 `default-features = true` 的真实含义）：
  - `C:\Users\Administrator\.cargo\registry\src\mirrors.tuna.tsinghua.edu.cn-e791a3f93f26854f\bevy-0.18.1\Cargo.toml`
  - `...\bevy_internal-0.18.1\src\default_plugins.rs`
  - `...\bevy_internal-0.18.1\Cargo.toml`
  - `...\bevy_camera-0.18.1`、`...\bevy_render-0.18.1\src\camera.rs`

### 0.3 与文档的关系（重要）

审计遵守"**文档与代码不一致时以代码为准，并把不一致本身记为发现**"。本文所有"已实现"判断均以 `.rs` 源码为准；知识库文档仅作为**待核对的声明**引用，并逐条标注不一致（见 §9）。

---

## 1. 结论速览

| # | 结论 | 强度 |
|---|---|---|
| 1 | 当前客户端是**纯 2D UI 应用**：全库 74 个 `.rs` 中 `Camera3d` / `Mesh3d` / `StandardMaterial` / `SceneRoot` / `PointLight` / `Gltf` / `ButtonInput` **全部 0 命中**；唯一相机是 `Camera2d` | **确定** |
| 2 | 但**引擎层 3D 能力已经编译进来了**（Bevy 0.18.1 `default-features = true` = `2d + 3d + ui`，`DefaultPlugins` 已注册 `PbrPlugin` / `GltfPlugin` / `LightPlugin` / `MeshPlugin` / `CameraPlugin` / `CorePipelinePlugin` / `PostProcessPlugin`）。缺的是**应用层 100% 的接入代码** | **确定** |
| 3 | 客户端没有任何输入系统（无键鼠/手柄读取），交互仅靠 `bevy_ui::Interaction`（146 处）与 egui 文本输入（9 处 `egui::Area::new`） | **确定** |
| 4 | 客户端没有时间步策略（无 `FixedUpdate` / `Time<Fixed>`），`Res<Time>` 仅用于 UI 补间与 Toast 计时 | **确定** |
| 5 | 协议规模：`消息类型` **61 个变体**、`网络事件` **47 个**、`GUI指令` **23 个**、`指令类型` **22 个**；帧协议 = 4 字节大端长度 + bincode，上限 10 MiB | **确定** |
| 6 | **TLS 是死代码**：`features.tls` 默认开启、`Tls配置.启用` 存在，但 `连接服务器_tls` / `接受tls连接` / `确保证书就绪` 全库无调用点 → 实际是**明文 TCP**，登录密码明文上线 | **确定（安全相关）** |
| 7 | 服务端权威模型是**回合/请求-响应 + 单向推送**，不是 tick/snapshot 世界权威；**没有任何 3D 位姿或世界状态同步** | **确定** |
| 8 | 工程侧：`wrsk/` **未**被 Rust 项目打包（`src/` 中 0 处 `wrsk` / `rust-embed` 指向它）；仅字体与一份默认生灵 SQL 被嵌入 | **确定** |
| 9 | 编码规范：`edition = "2024"`；中文标识符**全面使用**（1,373 处 item 声明以中文起头），但**模块名/文件名全英文**（0 处 `mod 中文`） | **确定** |
| 10 | 测试策略：**全部内联** `#[cfg(test)]`（17 个测试模块 / 317 个 `#[test]` / 104 个 `proptest!`）；`tests/` 目录**无任何 `.rs`**（只有 markdown 与 `ci-draft/`）；`proptest-regressions/` 有 4 个回归种子文件 | **确定** |

---

## 2. Bevy 集成现状（最关键）

### 2.1 版本与 feature 配置

`Cargo.toml:48`：

```toml
bevy = { version = "0.18", optional = true, default-features = true }
```

`Cargo.lock` 实测解析到 **bevy 0.18.1**。

**`default-features = true` 到底启用了什么？**（以本机 vendor 的 bevy 0.18.1 manifest 为准，非推测）

`bevy-0.18.1/Cargo.toml:2432`：

```toml
default = [
    "2d",
    "3d",
    "ui",
]
```

`bevy-0.18.1/Cargo.toml:2322-2352`：

```toml
3d = [ "default_app", "default_platform", "3d_bevy_render", "ui", "scene", "audio", "picking" ]
3d_api = [ "common_api", "bevy_light", "bevy_mikktspace", "ktx2", "morph_animation",
           "morph", "smaa_luts", "tonemapping_luts", "zstd_rust" ]
3d_bevy_render = [ "3d_api", "bevy_render", "bevy_core_pipeline", "bevy_gizmos_render",
                   "bevy_anti_alias", "bevy_gltf", "bevy_pbr", "bevy_post_process", "gltf_animation" ]
```

`bevy-0.18.1/Cargo.toml:2301-2309`（`2d`）与 `:2454-2466`（`default_platform`）另外展开 `bevy_sprite` / `bevy_render` / `bevy_sprite_render` / `bevy_winit` / `bevy_gilrs` / `multi_threaded` / `sysinfo_plugin` / `default_font` 等。

**结论（可核验）**：`default-features = true` 让 Semon 的客户端**已经编译并链接**了完整的 3D 渲染栈（PBR、GLTF、灯光、网格、后处理、抗锯齿、gizmos、动画、拾取），外加 2D 精灵、音频、状态机、多线程渲染。

> 注：`Cargo.lock` 中同时出现 `bevy_feathers` / `bevy_dev_tools`（对应 `experimental_bevy_feathers` / `dev` feature），说明 **`Cargo.lock` 是 feature 无关的，不能用来证明 feature 已启用**。本节结论只依据 `bevy-0.18.1/Cargo.toml` 的 feature 展开。

### 2.2 App 里注册了哪些插件

`src/client/ui/mod.rs:76-99`：

| 注册项 | 位置 | 说明 |
|---|---|---|
| `App::new()` | `ui/mod.rs:76` | |
| `DefaultPlugins.set(WindowPlugin{...})` | `ui/mod.rs:78-85` | 标题 `"Semon 客户端"`、`WindowResolution::new(800, 600)`、`PresentMode::Fifo` |
| `.set(RenderPlugin{ render_creation: WgpuSettings{ backends: Some(Backends::VULKAN) } })` | `ui/mod.rs:86-92` | **渲染后端硬绑定 Vulkan** |
| `EguiPlugin::default()` | `ui/mod.rs:96` | |
| `TweeningPlugin`（bevy_tweening 0.15） | `ui/mod.rs:99` | |
| `app.init_state::<UiPage>()` | `ui/mod.rs:112` | |
| 字体：`include_bytes!` + `Assets<Font>::add` + `字体句柄` Resource | `ui/mod.rs:102-109` | 构建期同步加载 |
| 26 个 `Resource` 插入 | `ui/mod.rs:114-177` | 见 §3.4 |
| `.add_systems(...)` × **99** 处 | `ui/mod.rs:179-370` | 见 §3.3 |

**`DefaultPlugins` 实际展开了哪些插件**（`bevy_internal-0.18.1/src/default_plugins.rs:3-95`，在 `2d+3d+ui` 全开下）：

```
PanicHandlerPlugin, LogPlugin, TaskPoolPlugin, FrameCountPlugin, TimePlugin,
TransformPlugin, DiagnosticsPlugin, InputPlugin, WindowPlugin, AccessibilityPlugin,
TerminalCtrlCHandlerPlugin, AssetPlugin, ScenePlugin, WinitPlugin, RenderPlugin,
ImagePlugin, MeshPlugin, CameraPlugin, LightPlugin, PipelinedRenderingPlugin,
CorePipelinePlugin, PostProcessPlugin, AntiAliasPlugin, SpritePlugin,
SpriteRenderPlugin, TextPlugin, UiPlugin, UiRenderPlugin, PbrPlugin, GltfPlugin,
AudioPlugin, GilrsPlugin, AnimationPlugin, GizmoPlugin, GizmoRenderPlugin,
StatesPlugin, DefaultPickingPlugins
```

> 关键含义：`PbrPlugin`（`default_plugins.rs:69`）、`GltfPlugin`（`:73`）、`LightPlugin`（`:48`）、`MeshPlugin`（`:44`）、`CameraPlugin`（`:46`）、`CorePipelinePlugin`（`:53`）、`PostProcessPlugin`（`:55`）、`AntiAliasPlugin`（`:57`）**都已注册**。3D 管线是活的，只是没有任何实体去用。

### 2.3 是否存在 3D 场景 / 3D 相机 / AssetServer / 时间步 / 输入系统

| 能力 | 是否存在 | 证据 |
|---|:--:|---|
| 3D 场景 | **无** | 全库无 `SceneRoot` / `Handle<Scene>` / `DynamicScene`；`ScenePlugin` 虽由 `DefaultPlugins` 注册但无使用点 |
| 3D 相机 | **无** | 全库 `Camera3d` **0 命中**。唯一相机：`ui/mod.rs:387-391` `commands.spawn((Camera2d, PrimaryEguiContext));` |
| 网格/材质/灯光 | **无** | `Mesh3d` / `MeshMaterial3d` / `StandardMaterial` / `PointLight` / `DirectionalLight` / `AmbientLight` **0 命中** |
| `Transform`（3D 变换） | **无实际使用** | 仅 2 处注释提及（`ui/components.rs:279-280`、`pages/team.rs:287`）；实际用 `GlobalTransform` + `ComputedNode` 做 UI 锚点对齐；UI 旋转用 `UiTransform`（`overlay_common.rs:168-179`） |
| `AssetServer` | **有，但仅程序化音频** | 唯一使用点 `audio.rs:378-380` 的参数 + `:399`/`:416` `asset_server.add(source)`。全库 **无 `asset_server.load(...)`**，即无任何磁盘资产加载路径 |
| 时间步 | **无策略** | 全库 `FixedUpdate` / `Time<Fixed>` / `Time<Virtual>` **0 命中**；`Res<Time>` 仅 4 处：`ui/animation.rs:136,207,325` + `ui/mod.rs:496`（`Toast计时系统`） |
| 输入系统 | **无** | 全库 `ButtonInput` / `KeyCode` / `KeyboardInput` / `MouseButton` / `MouseMotion` / `MouseWheel` / `Gamepad` **0 命中**；`InputPlugin` / `GilrsPlugin` 已由 `DefaultPlugins` 注册但无消费者 |

全库检索命令（只读）：对 `src/`、`examples/`、`build.rs` 共 **74 个 `.rs`** 检索
`Camera3d|Mesh3d|StandardMaterial|MeshMaterial3d|SceneRoot|GltfAssetLabel|PointLight|DirectionalLight|AmbientLight|FixedUpdate|ButtonInput<` → **命中 0**。

### 2.4 明确结论

> **当前客户端是"纯 2D UI 应用"。**
>
> - **已具备**：Bevy 0.18.1 完整引擎（含 3D 渲染/资产/场景/音频/动画/输入插件）、ECS 调度、状态机、`bevy_ui` 2D UI、`bevy_egui` 文本输入、`bevy_tweening`、`fundsp` 程序化音频、窗口与事件循环。
> - **不具备**：任何 3D 场景实体、3D 相机、网格/材质/灯光、磁盘资产加载、固定时间步、输入映射、渲染分层、性能采样。
>
> 换言之：**"能不能渲染 3D"= 能（依赖与插件就位）；"有没有 3D" = 没有（应用层代码 0 行）。** 承载 3D 世界的工作量集中在**应用层从零搭建**，而非更换引擎或补依赖。

---

## 3. 客户端结构

### 3.1 文件与 LOC 清单

**顶层客户端（非 UI）**

| 文件 | LOC | 职责 |
|---|---:|---|
| `src/client/network_task.rs` | 1,301 | 网络任务（连接/注册/登录/已连接循环/心跳/健康检查/熔断/重连/消息分发） |
| `src/client/audio.rs` | 422 | `fundsp` 程序化音效与 BGM + `音频播放系统` |
| `src/client/fonts.rs` | 45 | `rust-embed` 嵌入字体 → 注入 egui 字体表 |
| `src/client/mod.rs` | 23 | 模块导出 + `pub enum 登录状态` |

**UI 基建**

| 文件 | LOC | 职责 |
|---|---:|---|
| `src/client/ui/mod.rs` | 1,269 | 唯一入口 `启动新UI` + App 注册 + 网络桥接 + 窗口关闭/退出处理 + 7 个单元测试 |
| `src/client/ui/resources.rs` | 621 | 26 个 `Resource` + 2 个 DB 只读缓存加载器 + 2 个 HP 公式 |
| `src/client/ui/components.rs` | 596 | 114 个 `#[derive(Component)]` 标记组件（页面根/弹窗根/按钮/数据组件） |
| `src/client/ui/animation.rs` | 420 | 伤害数字产出/生命周期、实况播放、转场遮罩 |
| `src/client/ui/theme.rs` | 86 | 扁平色板/字号/间距常量 |

**页面（`ui/pages/`）**

| 页面文件 | LOC | 对应 `UiPage` 变体 |
|---|---:|---|
| `team.rs` | 2,186 | `携行队伍管理` |
| `pve_challenge.rs` | 1,406 | `PVE挑战` |
| `battle.rs` | 1,361 | `战斗中页` |
| `creature_detail.rs` | 954 | `生灵详情` |
| `register.rs` | 526 | `注册页` |
| `login.rs` | 503 | `登录页` |
| `player_search.rs` | 501 | `玩家搜索页` |
| `creatures.rs` | 328 | `生灵列表` |
| `home.rs` | 321 | `主页` |
| `overlay_common.rs` | 330 | （共享）卡片尺寸/锚点同源函数 + 眼睛按钮 |
| `nickname.rs` | 251 | （全局 overlay）昵称弹窗 |
| `challenge_invite.rs` | 206 | （全局 overlay）挑战邀请弹窗 |
| `profile.rs` | 161 | `个人中心` |
| `initial_creature.rs` | 149 | （全局 overlay）初始生灵弹窗 |
| `settings.rs` | 122 | `设置页` |
| `pages/mod.rs` | 65 | 模块声明 + System re-export |

**Widgets（`ui/widgets/`）**：`hp_bar.rs` 229、`button.rs` 175、`modal.rs` 107、`toast.rs` 102、`injury_badge.rs` 58、`info_card.rs` 55、`mod.rs` 10。

### 3.2 页面状态机

`src/client/ui/mod.rs:28-46`：

```rust
#[derive(States, Debug, Clone, PartialEq, Eq, Hash, Default)]
pub enum UiPage {
    #[default] 登录页,
    主页, 个人中心, 设置页,
    生灵列表, 生灵详情, 携行队伍管理,
    PVE挑战, 战斗中页,
    注册页, 玩家搜索页,
}
```

- **11 个页面变体**（`#[default]` 不是变体）。1 个 `#[derive(States)]`，注册于 `ui/mod.rs:112` `app.init_state::<UiPage>()`。
- 3 个**全局 overlay 弹窗**（昵称 / 初始生灵 / 挑战邀请）**不是** `UiPage` 变体，而是无条件下运行的 `Update` 系统按 Resource 布尔值 spawn（`ui/mod.rs:262-279`）。
- 切换入口：`ResMut<NextState<UiPage>>`（如 `ui/mod.rs:658` 登录成功 → `主页`；`:736` 断开 → `登录页`；`:759` 发起 PVE 成功 → `战斗中页`；`:1047` 注册成功 → `登录页`）。
- 生命期：`OnEnter` spawn 实体树，`OnExit` `despawn_descendants().despawn()`（例：`pages/settings.rs:115-122`）。

### 3.3 网络桥接机制

**通道建立**（`ui/mod.rs:56-61`）：两条 `tokio::sync::mpsc::unbounded_channel`

```rust
let (gui发送端, gui接收端) = mpsc::unbounded_channel::<GUI指令>();
let (事件发送端, 事件接收端) = mpsc::unbounded_channel::<网络事件>();
tokio::spawn(运行网络任务(地址克隆, gui接收端, 事件发送端));
```

**桥接系统**（`ui/mod.rs:608-1168`，注册于 `ui/mod.rs:358` 的 `PreUpdate`）：

- 参数分组 `Phase5桥接资源`（`ui/mod.rs:599-606`）—— 注释说明分组原因是 **Bevy 系统参数上限 16**。
- 排空循环 + **单帧 2048 条上限**（`ui/mod.rs:635-641`）：

```rust
let mut 已处理 = 0usize;
while let Ok(事件) = 网络通道.网络事件接收端.try_recv() {
    已处理 += 1;
    if 已处理 > 2048 { log::warn!("网络事件单帧处理超过上限（2048），本帧提前结束排空"); break; }
    match 事件 { ... }
}
```

- 桥接只做"事件 → Resource / `MessageWriter<PVE消息>`（Toast）/ `NextState`"，不直接操作 UI 实体 → 由 `Update` 阶段的同步系统读 Resource 重建（纯 ECS 单向数据流）。
- **未接线的事实**：`网络事件::旅行结果` / `派出探测舱结果` / `探索移动结果` / `探索事件触发` / `剧情对话结果` / `救援结果` / `玩家资源已更新` / `退出探索结果` 在 `ui/mod.rs` 中**无匹配分支**，落入兜底 `其他事件 => log::debug!("未处理的网络事件: {:?}", 其他事件)`（`ui/mod.rs:1163-1165`）。见发现 `SEMON-E-20`。
- **AI 占位符**：`ui/mod.rs:1-16` 的 import 仅涉及 `bevy::asset::Assets`、`bevy::text::Font`、`bevy::ui::FocusPolicy`、`bevy_egui`、`bevy_tweening` —— **无任何 `bevy::render` / `bevy::pbr` / `bevy::camera` 引用**。

### 3.4 Resource 清单（26 个，均在 `ui/resources.rs`）

| # | Resource | 行 | 关键字段/说明 |
|---:|---|---:|---|
| 1 | `网络通道` | 14 | `gui指令发送端` / `网络事件接收端` |
| 2 | `会话数据` | 21 | 会话令牌 / 登录状态 / 熔断冷却剩余 / 用户信息 / 携行队伍 / 有进行中对局 |
| 3 | `PVE状态` | 39 | 状态文本 / 战斗id / 请求中 |
| 4 | `PVE数据` | 52 | 难度 / 规模 / 大陆id / 选中参战 / 首发参战 |
| 5 | `战斗中数据` | 163 | 战斗id / 回合数 / 双方在场 / 最新实况 / 结束信息 / 出招等待中 / 版本 … |
| 6 | `服务器配置` | 257 | `地址`（只读展示） |
| 7 | `登录输入数据` | 263 | 邮箱 / 密码 / 记住登录 / 显示密码 |
| 8 | `登录页面数据` | 273 | 登录状态 / 错误消息 |
| 9 | `设置数据` | 280 | 自动连接 |
| 10 | `动画状态` | 286 | 总帧数 / 当前帧索引 / 帧累计时间 |
| 11 | `字体句柄` | 294 | `Handle<Font>` |
| 12 | `生灵列表数据` | 304 | 列表 / 已加载 / 版本 |
| 13 | `当前生灵数据` | 315 | 实例id |
| 14 | `生灵详情数据` | 321 | 实例 / 已解锁技巧 / 版本 |
| 15 | `调整技巧数据` | 331 | 显示弹窗 / 选中技巧 / 等待中 |
| 16 | `候选筛选数据` | 342 | 关键词 / 属相 / 阶段 / 成长度区间 / 筛选版本 |
| 17 | `队伍抽屉数据` | 359 | 打开 |
| 18 | `队伍数据` | 367 | 消息 / 保存中 / 待确认队伍 / 版本 |
| 19 | `生灵模板缓存` | 383 | 名称 / 属相 / 群类_生存（读 `data/生灵.db`） |
| 20 | `克制矩阵资源` | 456 | 读 `config/属相.txt` |
| 21 | `技巧缓存` | 467 | 读 `data/生灵.db` 技巧表 |
| 22 | `注册页面数据` | 552 | 邮箱/密码/确认/注册中/错误/两个掩码布尔 |
| 23 | `昵称弹窗数据` | 568 | 显示弹窗 / 昵称 / 错误 / 设置中 |
| 24 | `搜索数据` | 581 | 关键词 / 结果 / 消息 / 搜索中 / 版本 |
| 25 | `初始生灵弹窗数据` | 596 | 显示弹窗 / 选择中 / 错误 |
| 26 | `挑战邀请数据` | 607 | 邀请 / 收到时刻（`Instant`，30s 倒计时） |

> 观察：**26 个 Resource 中没有一个是"世界/场景/相机/资产/输入/时间"类**。全部是会话、页面表单、缓存与战斗回合数据 —— 与"纯 UI 应用"判定一致。

### 3.5 输入与交互现状

| 交互方式 | 计数 | 证据 |
|---|---:|---|
| `bevy_ui::Interaction` 引用 | 146 | 全库；典型用法 `ui/mod.rs:187-194`（按钮交互 + 禁用态同步，显式 `.after()` 排序） |
| `egui::Area::new` | 9 | `login.rs` 3 + `register.rs` 3 + `nickname.rs` 1 + `player_search.rs` 1 + `team.rs` 1 |
| Bevy 原生键鼠/手柄输入 | 0 | 见 §2.3 |

- 文本输入全部走 egui overlay，注册在 `EguiPrimaryContextPass`（`ui/mod.rs:200,244,261,272,323`），注释说明：在 `Update` 直接画会 panic（`No fonts available until first call to Context::run()`）。
- 交互系统显式排序密集（如 `ui/mod.rs:187-193` `.after(pages::登录页_交互系统).after(widgets::button::按钮悬停系统)`），说明**帧内顺序是手工维护的隐式契约**。

---

## 4. 网络协议规模

### 4.1 消息类型枚举

`src/common/types.rs:88-162` `pub enum 消息类型` —— **61 个变体**（实测计数）。

分组：

| 分组 | 变体数 | 代表 |
|---|---:|---|
| 账号/会话/心跳 | 11 | `登录请求` `登录响应` `注册请求` `注册响应` `重连请求` `重连响应` `心跳(u64)` `用户信息请求` `用户信息响应` `设置昵称请求` `设置昵称响应` |
| 生灵 | 8 | `捕获生灵请求/响应` `选择初始生灵请求/响应` `生灵列表请求/响应` `生灵详情请求/响应` |
| 通用 | 3 | `退出` `错误(String)` `查询进行中对局请求/响应`（后者属末尾追加） |
| PVP 战斗 | 19 | `发起挑战请求/响应` `挑战邀请推送` `响应挑战请求/响应` `提交出招请求/响应` `战斗状态推送` `战斗实况同步` `战斗结束推送` `放弃战斗请求/响应` `设置携行队伍请求/响应` `搜索玩家请求/响应` `挑战已取消推送` `调整常用技巧请求/响应` |
| PVE 战斗 | 4 | `发起PVE挑战请求/响应` `PVE战斗状态推送` `PVE战斗结束推送` |
| 探索（旅行/移动/剧情/资源） | 18 | `旅行请求/响应` `派出探测舱请求/响应` `探索移动请求/响应` `探索事件触发推送` `剧情对话请求/响应` `救援请求/响应` `玩家资源请求/响应` `退出探索请求/响应` |

- 协议版本：`协议版本 { 主版本: 1, 次版本: 0 }`（`types.rs:15`），客户端登录时携带（`network_task.rs:409-413`）。
- 枚举**只能追加**：`types.rs:159-161` 注释明确 "新增消息放在枚举末尾（bincode 按判别值序列化，追加不破坏既有协议）" —— 这是当前唯一的协议演进机制，**没有版本协商后的字段级兼容策略**。

### 4.2 帧协议

`src/common/network.rs`：

| 项 | 值 | 行 |
|---|---|---|
| 序列化 | `bincode 1.3`（`Serialize` derive） | `network.rs:72`, `:118` |
| 帧头 | `(len as u32).to_be_bytes()` 4 字节大端 | `network.rs:81` |
| 帧体 | 原始 bincode 字节 | `network.rs:89-91` |
| 最大消息 | `10 * 1024 * 1024` = 10 MiB（收发双向校验） | `network.rs:11`, `:75-79`, `:106-110` |
| 读超时 | 30 s（长度与体各自独立超时） | `network.rs:9`, `:102`, `:115` |
| 写超时 | 10 s | `network.rs:10`, `:84`, `:89` |
| 粘包处理 | `read_exact` 定长读，天然按帧切分 | `network.rs:99-115` |
| TCP_NODELAY | 客户端 `network.rs:25-27`、服务端 `core.rs:273-274` | |

> 注意：单一连接上 bincode 反序列化失败即返回 `序列化错误`（`network.rs:123-126`）。服务端对该错误**不拆连接**（`core.rs:849-851` "收到损坏消息…不中断连接，继续处理后续消息"），但此时已无法知悉坏帧边界 —— 实际可能**帧错位**（见 `SEMON-E-11` 相邻风险，未在本次审计中构造复现）。

### 4.3 心跳

| 侧 | 周期 | 超时 | 证据 |
|---|---:|---:|---|
| 客户端发 | 20 s（`interval`，首次立即触发被消费） | — | `network_task.rs:613-614`, `:624-631` |
| 服务端发 | 30 s（默认，可配） | 60 s（默认，可配） | `core.rs:202-205`, `:874-932`；默认值 `core.rs:50-53` / `config.rs:127-133` |
| 服务端配置来源 | `服务器配置{心跳间隔, 连接超时}` ← `应用配置.服务器.心跳间隔秒数/连接超时秒数` | | `main.rs:52-58` |
| 客户端下行健康检查 | 有在途请求 3 s 无下行 → 主动拆断；空闲 30 s | | `network_task.rs:20-22`, `:616-618`, `:633-673` |

**客户端心跳 20 s vs 服务端心跳 30 s 不对称**，且客户端**不校验服务端心跳的时间戳**（`network_task.rs:861-864` 仅 `debug!` 后返回 true）。连接存活性实际上由"任意下行消息"与"服务端 60 s 超时 + `shutdown()`"共同决定（`core.rs:906-915`）。

### 4.4 TLS

- `Cargo.toml:12` `tls = ["dep:tokio-rustls", "dep:rustls", "dep:rcgen", "dep:rustls-pemfile"]`，且 `Cargo.toml:7` `default = [..., "tls", ...]` → **默认编译进 TLS**。
- `src/common/tls.rs` 提供 `生成自签名证书` / `加载证书` / `创建服务端tls接受器` / `创建客户端tls连接器` / `服务端名称()`（硬编码 `"localhost"`，`tls.rs:159-162`）/ `确保证书就绪`。
- `src/common/network.rs:35-53` `连接服务器_tls`，`:57-66` `接受tls连接`。
- **调用点检索结果：0**。全库检索 `连接服务器_tls|接受tls连接|确保证书就绪|创建客户端tls连接器|创建服务端tls接受器`，命中全部落在 `common/network.rs` 与 `common/tls.rs` 的**定义处**，无任何调用者。
- 实际链路：客户端 `network_task.rs:291`（注册）/ `:383`（登录）/ `:497`（重连）均调 `连接服务器(&服务器地址)` → 明文 `TcpStream`；服务端 `core.rs:376` `network::接收消息(流)` 直接读明文 `TcpStream`。
- `config/配置文件.toml:1-4` `[TLS] 启用 = false`。
- 客户端 `连接服务器_tls` 的 `else` 分支（TLS 未启用时）直接 `Err("TLS 未启用")`，且注释自述"实际不会进入此分支"（`network.rs:47-52`）。
- 明文载荷包含密码：`network_task.rs:409-413` `登录请求(登录信息{邮箱, 密码, 客户端版本})`，密码源为 `ui/mod.rs:67-70` 的 `解密密码(密文)` 或登录页用户输入。

→ 记为发现 `SEMON-E-12`（TLS 死代码）与 `SEMON-E-13`（明文凭据）。

### 4.5 熔断器

`src/client/network_task.rs:26-103`：三态 `关闭 / 开启{触发时间} / 半开`，`记录失败` / `记录成功` / `允许连接` / `剩余冷却秒数`。

- 实例化：`network_task.rs:273` `let mut cb = 熔断器::新建(3, Duration::from_secs(30));` —— **阈值与冷却硬编码**。
- 检查点：登录前的 `允许连接()`（`:280-284`，熔断中直接回 `熔断已触发` 并 `continue`）；TCP 连接失败（`:390-393`、`:399-402`）；登录失败（`:448-451`）。
- 触发后上报 `网络事件::熔断已触发 { 剩余秒数 }` → `ui/mod.rs:709-711` 写入 `会话数据.熔断冷却剩余`。
- **`会话数据.熔断冷却剩余` 无 UI 消费者**：`ui/resources.rs:24` 定义该字段，`ui/mod.rs:710` 写入，但全库无读取该字段的 UI 代码。
- 配置项 `客户端节配置.熔断阈值` / `熔断冷却秒数`（`config.rs:225-228`，`config/配置文件.toml:7-8` = 3 / 30）**从未被读取** → 见 `SEMON-E-14`。

### 4.6 服务端权威模型

**结论：混合作权威（服务端权威）+ 单连接请求-响应 + 单向推送；不是"世界模拟权威"。**

| 维度 | 现状 | 证据 |
|---|---|---|
| 连接 | 每客户端 1 条 TCP；登录后进入 `处理客户端消息` 单循环 | `core.rs:261-363`, `:567-872` |
| 客户端身份 | `连接键 = 用户信息.id.to_string()`，后续请求用 `用户名.parse::<u64>()` 取用户 id | `core.rs:286`, `:659` 等 |
| 会话令牌 | 签发（`core.rs:441-448`, `:459-467`）但**从不校验** | `SEMON-E-12` |
| 权威数据 | 用户/生灵/携行队伍/探索进度/能源/事件链记忆全部服务端 SQLite 持有 | `db.rs:37-55`, `:77`；`exploration_db.rs` |
| 战斗 | 完全服务端权威：`战斗处理器` 在 `battle_core.rs`（5,694 行）内结算并**主动推送** `战斗状态推送` / `战斗实况同步` / `PVE战斗结束推送` | `battle_core.rs:2645`, `:2806`；客户端注释 `ui/mod.rs:580-590`、`resources.rs:151-161` |
| 顺序保证 | 依赖"同一条 TCP 流有序 + 客户端 mpsc FIFO"作为时序契约（多处注释显式声明） | `ui/mod.rs:582-586`, `:908-914`, `:929-935`, `:960-963` |
| 世界状态 | **无**。没有 tick、没有快照/增量、没有位姿（position/rotation/velocity）、没有空间索引 | 协议 61 变体全为回合/格子/请求-响应 |
| 探索移动粒度 | 1 次请求 = 1 格（八方向，含对角 ×1.4 消耗） | `exploration_core.rs:264`；`okf/探索系统/探索引擎.md:56-72` |
| 客户端"位置" | 只有服务端会话里的 `探索位置`（格子坐标），无连续坐标 | `types.rs:271-277`（`探索位置`）、`:1178-1188`（`格子{x坐标,y坐标,高度:f32}`） |

→ 记为发现 `SEMON-E-21`。

---

## 5. 服务端结构

### 5.1 处理器清单与 LOC

**入口与传输层**

| 文件 | LOC | 内容 |
|---|---:|---|
| `src/server/core.rs` | 1,102 | `服务器核心`（8 个字段）、`启动`（accept 循环）、`处理连接`、`验证登录`、`处理客户端消息`（24 个显式 dispatch 臂 + 兜底）、`发送响应给用户`、`心跳检查循环`、`等待所有连接关闭`、3 个**未被调用**的会话 API |
| `src/server/mod.rs` | 16 | 13 个模块声明 |

**业务处理器**

| 文件 | LOC | 关键入口 |
|---|---:|---|
| `src/server/battle_core.rs` | 5,694 | `处理发起挑战:2371`、`处理响应挑战:2479`、`处理发起PVE挑战:2645`、`处理提交出招:2806`、`处理放弃战斗:3121`、`处理搜索玩家:3318`、`处理设置携行队伍:3365`、`查询进行中对局:258`、`处理玩家重连:348`、`重推对局快照给用户` |
| `src/server/exploration_core.rs` | 879 | `处理探索移动请求:264`、`处理旅行请求:403`、`处理派出探测舱请求:536`、`处理救援请求:617`、`处理剧情对话请求:702`、`处理玩家资源请求:719`、`处理退出探索请求:730` |
| `src/server/skill_designer.rs` | 748 | 技巧自动设计器（离线/内容生成路径） |
| `src/server/creature_core.rs` | 731 | `处理捕获请求:174`、`处理选择初始生灵:254`、`处理列表请求:333`、`处理详情请求:342`、`处理调整常用技巧请求:375` |
| `src/server/npc_battle_core.rs` | 639 | 6.2.1 NPC 战斗处理器 |
| `src/server/npc_ai.rs` | 418 | 6.2.1 NPC AI（三档策略） |
| `src/server/skill_rating/mod.rs` + `registry.rs` + `uv_core.rs` + 5 个 `handlers_*` | 519 + 70 + 157 + 544 | 技巧强度评分引擎（SPI） |
| `src/server/effects/mod.rs` + 5 个 `handlers_*` | 71 + 710 | 事件驱动效果管线 |

**数据层**

| 文件 | LOC | 内容 |
|---|---:|---|
| `src/server/db.rs` | 355 | 用户库 + r2d2 连接池 + 建表/迁移 |
| `src/server/creature_db.rs` | 1,130 | 生灵模板/技巧缓存 + 实例 DAO + `include_str!("default_creature_db.sql")`（`:445`） |
| `src/server/star_region_db.rs` | 794 | 星域/星球/大陆/格子/事件/事件链/剧情节点缓存（只读查询 `:431-467`） |
| `src/server/exploration_db.rs` | 549 | 探索进度/能源/事件链记忆/已触发剧情 |
| `src/server/battle_db.rs` | 260 | 携行队伍存取 |

### 5.2 并发模型

| 机制 | 实现 | 证据 |
|---|---|---|
| 运行时 | `#[tokio::main]`（默认 multi-thread） | `main.rs:13` |
| 连接并发 | **每连接 1 个 `tokio::spawn` 任务** | `core.rs:232-236` |
| 连接配额 | `Semaphore::new(配置.最大连接数)`（默认 1000），accept 前 `acquire_owned` | `core.rs:180`, `:209-215` |
| 活跃连接表 | `Arc<Mutex<HashMap<String, 活跃连接>>>`（`tokio::sync::Mutex`），key = 用户 id | `core.rs:82`, `:299-301` |
| 单连接内共享 | `活跃连接.流: Arc<Mutex<TcpStream>>`，被"消息任务"与"心跳任务"共享（注释 `core.rs:61-69` 论证其必要性） | `core.rs:70` |
| 战斗推送连接池 | `Arc<DashMap<String, 活跃连接推送句柄>>` | `core.rs:152` |
| 关闭广播 | `broadcast::channel::<bool>(16)` + `ctrl_c()` select | `core.rs:196`, `:244-250`, `:864-867` |
| 心跳任务 | 独立 `tokio::spawn`，30 s tick：先移除超时连接并 `shutdown()` 流，再给全部剩余连接发心跳 | `core.rs:203-205`, `:874-932` |
| 请求处理 | **单连接内串行**：`循环 { select! { 读消息 => 分发 => await 处理器 => 发送响应 } }` —— 一个慢处理器阻塞该连接的所有后续请求 | `core.rs:578-869` |
| 数据竞争防护 | 旧连接清理时用 `Arc::ptr_eq` 归属校验，避免误删同 user id 的新连接 | `core.rs:316-342` |

**要点**：没有工作窃取式任务池、没有 per-request 超时、没有背压（推送直接写 socket）。在线战斗推送走 `DashMap` 句柄直接写另一个连接的流（`core.rs:152` + `battle_core` 侧）。

### 5.3 数据库层

| 项 | 值 | 证据 |
|---|---|---|
| 引擎 | SQLite（`rusqlite` `bundled`） | `Cargo.toml:28` |
| 连接池 | `r2d2` + `r2d2_sqlite`，`max_size(8)` | `Cargo.toml:29-30`；`db.rs:98-101` |
| 用户库路径 | `data/用户.db`（服务端/混合模式） | `main.rs:60`, `:95` |
| 建表 | `用户`、`生灵` 两张主表；迁移走 `ALTER TABLE ... ADD COLUMN`（忽略已存在错误） | `db.rs:37-55`, `:63-74` |
| 探索表 | 4 张，`exploration_db::探索数据库::建表语句()` 在 `初始化表` 中一并执行 | `db.rs:76-78` |
| 生灵库 | `data/生灵.db`（模板/技巧/效果），启动时 `确保生灵数据库存在` + 缓存加载 | `core.rs:100-115` |
| 星域库 | `data/星域.db`（星域/星球/大陆/格子/事件/事件链/剧情/地形能耗） | `core.rs:119-137` |
| 只读缓存 | 星域与生灵模板**全量载入内存** `RwLock<HashMap<...>>` | `core.rs:105-137` |
| 客户端只读访问 | 客户端直接以 `SQLITE_OPEN_READ_ONLY` 打开 `data/生灵.db`，绕过服务端读模板/技巧 | `ui/resources.rs:410`, `:494` |
| 测试用内存库 | `数据库::内存数据库()`（`max_size(1)`） | `db.rs:109-119` |
| 事务 | `db.rs` 内**未见显式 `transaction()`**；探索库批量写见 `exploration_db.rs`（未逐行审计） | — |

**注**：客户端与服务端**同进程读同一个 `data/生灵.db` 文件**（混合模式下尤其），无跨进程写保护 —— 这是本地部署可接受、但分布式部署会失效的耦合。

---

## 6. 工程约束

### 6.1 `.workbuddy/memory/MEMORY.md` 构建/测试铁律（逐条引用）

`MEMORY.md` 共 7 行，含 3 条"项目铁律（用户强制，必须遵守）"：

> **1. UI 分辨率与比例支持（2026-08-13 用户指令）**：用户界面需要**最大范围的分辨率支持和比例支持**。所有 UI（bevy_ui 与 egui overlay）不得使用固定像素坐标锚定导致窗口 resize 后错位；egui 锚点必须随窗口尺寸动态计算。窗口拖动改变分辨率时，界面元素必须保持正确位置与比例。
> —— `MEMORY.md:5`

> **2. 战斗流程参考源（2026-08-14 用户指令）**：**旧 egui 客户端的 PVE 战斗流程（gui.rs）完成度很低，不得作为参考**。战斗相关实现必须以**服务端战斗核心（battle_core.rs 5409 行 + npc_battle_core.rs 639 行，197 测试全绿）的协议 + v4.3 计划**为准，重新设计客户端 UI，不照搬旧 gui.rs 的残缺实现。
> —— `MEMORY.md:6`

> **3. 构建/测试限制（2026-08-16 初始 + 2026-08-17 两次升级）**：**任何人（子代理 + 主进程）禁止 `cargo build`、禁止全量 `cargo test`（无过滤）、禁止 `cargo check --all-targets`（全目标编译太慢）**；只允许**单条** cargo check（指定单一目标，如 `cargo check --lib` 或 `cargo check --bin semon`）与**单条/过滤**的 cargo test（如 `cargo test <测试名> --lib`）。全量验证（build + 全量 test + --all-targets）**只由用户侧执行**。构建/测试需独立 `CARGO_TARGET_DIR=C:\Users\Administrator\.cache\semon-verify`（默认 target 被 rust-analyzer 占用）。
> —— `MEMORY.md:7`

**本次审计的合规性**：全程**未执行** `cargo build` / `cargo test` / `cargo check`；未写入任何已存在文件；未使用 `Get-Content` 打印中文正文（仅用 read 工具与结构化计数）。

**两个可核查的偏差**：

1. 铁律 2 引用 `battle_core.rs 5409 行`，实测为 **5,694 行**（`MEMORY.md` 是 2026-08-14 快照，代码已增长）；`npc_battle_core.rs 639 行`实测 **639 行**（一致）。
2. 铁律 2 中的"197 测试全绿"与 **实测 317 个 `#[test]`**（另有 104 个 `proptest!` 块）不一致 —— 数字来源不同（可能只统计了服务端或旧时点），属记忆文档与代码的规模漂移。同项目另一处文档 `okf/系统架构/开发路线.md:36` 写的是"193 测试全绿"。

另：`.gitignore:16-17` 明确 `/.workbuddy` → **该铁律文件不在版本控制内**（"Agent workspace memory (not part of the repo)"）。它对协作/CI 不具备可分发约束力。

### 6.2 `wrsk/` 是否被 Rust 项目打包

**结论：否。**

检索 `src/`（68 个 `.rs`）中 `rust-embed|rust_embed|include_str!|include_bytes!|wrsk|RustEmbed`，命中 5 处，**全部与 wrsk 无关**：

| 位置 | 内容 |
|---|---|
| `src/server/creature_db.rs:445` | `include_str!("default_creature_db.sql")` |
| `src/client/fonts.rs:3,6,9` | 注释 + `use rust_embed::RustEmbed;` + `#[derive(RustEmbed)]`（`#[folder = "fonts/"]`，`fonts.rs:10`） |
| `src/client/ui/mod.rs:104` | `include_bytes!("../../../fonts/HarmonyOS_SansSC_Semibold.ttf")` |

- `Cargo.toml` 无任何 `include`/`exclude`/`build` 指向 `wrsk/`。
- `.gitignore:20` 单独忽略 `/wrsk.rar`（7.7 MB），且工作区根存在 `wrsk.rar`；`wrsk/` 目录本身是独立的 Three.js 项目。
- **两个项目在代码层零耦合**：Rust 侧不引用 wrsk 的任何文件；wrsk 侧（第一方 JS）不引用 Rust 侧任何产物。
- 打包现状（对照 `okf/系统架构/开发路线.md:109-112` C3 计划"资源嵌入：字体/配置模板/生灵数据库"）：
  - 字体：**已嵌入**（且**两份**：`fonts.rs` 的 `rust-embed` + `ui/mod.rs:104` 的 `include_bytes!`；`fonts/HarmonyOS_SansSC_Semibold.ttf` = 8,409,696 B，另有同大小副本 `assets/fonts/...`）
  - 生灵数据库：**以 SQL 脚本嵌入**（`creature_db.rs:445`），非 `.db` 文件
  - 配置模板：**未嵌入**（`config.rs:269-284` 运行时 `std::fs::read_to_string("config/配置文件.toml")`，失败即用默认值）

### 6.3 其他工程事实

| 项 | 值 | 证据 |
|---|---|---|
| `build.rs` | Windows 下 `embed_resource::compile("version.rc", NONE)` 编译版本资源 | `build.rs:1-7` |
| `version.rc` | `FILEVERSION 0,1,0,0`；图标行被注释掉（`/* IDI_ICON1 ICON "logo.ico" */`） | `version.rc:1-3` |
| release profile | `opt-level = 3`、`lto = true` | `Cargo.toml:67-69` |
| `rustfmt.toml` / `clippy.toml` / `rust-toolchain.toml` / `.cargo/config.toml` | **全部不存在** | 路径探测 |
| `CARGO_TARGET_DIR` 覆盖 | 无（`.cargo/config.toml` 不存在）；铁律要求的独立 target 目录靠**手工设环境变量** | `MEMORY.md:7` |
| `proptest-regressions/` | 4 个回归种子：`common/config.txt`、`server/{battle_core,battle_db,creature_db}.txt` | 目录列表 |
| 日志 | `main.rs:16` `env_logger::init()` 先于 `App::new()`；`DefaultPlugins` 又含 `LogPlugin`（`default_plugins.rs:7-8`）→ 第二次 `set_logger` 失败（bevy 侧静默） | `main.rs:16`, `ui/mod.rs:76` |
| 客户端阻塞模型 | `启动新UI()` 内 `app.run()` 阻塞；调用方 `run_client()`/`run_hybrid()` 位于 `#[tokio::main]` 异步上下文 → 阻塞 1 个 tokio worker | `main.rs:13,68-77,80-127`；`ui/mod.rs:371` |
| 客户端机器指纹 | 密码加密密钥派生自 Windows `MachineGuid`（`reg query` 子进程），失败回退可执行文件路径哈希 | `config.rs:18-79` |
| `config/配置文件.toml` | `[TLS] 启用=false`；`[客户端] 熔断阈值=3 / 熔断冷却秒数=30`；`[显示] 分辨率="800x450"`；`[网络] 127.0.0.1:9060`；含一条 `[[客户端.已保存账号]]`（邮箱 + AES-GCM 密文） | `config/配置文件.toml:1-26` |
| `[显示]` 段无效 | `应用配置` 只有 `网络/服务器/客户端/TLS` 四个字段（`config.rs:145-155`），无 `显示`；serde 默认忽略未知字段 → 分辨率配置**静默失效**；实际窗口尺寸硬编码 800×600 | `config.rs:145-155`, `ui/mod.rs:81` |
| `.git` 可核查性 | `git` 因 *dubious ownership*（目录属 `BUILTIN/Administrators`）拒绝执行 → **本次未能核实任何文件的版本控制状态**（含 `config/配置文件.toml` 是否入库） | 命令输出（审计限制，如实记录） |

---

## 7. 编码规范

### 7.1 edition / 工具链

- `Cargo.toml:4` `edition = "2024"`（Rust 2024 edition，需较新工具链）。
- 无 `rust-toolchain.toml` → **不锁定编译器版本**（2024 edition 需要 rustc ≥ 1.85）。
- 无 `rustfmt.toml` → 格式化为默认风格（实测中文标识符 + 4 空格缩进一致）。
- 无 `clippy.toml` → clippy 默认 lint 集；代码中大量 `#[allow(dead_code)]`（如 `core.rs:74,83,88`、`db.rs:261`）。

### 7.2 中文标识符范围

| 维度 | 实测 | 说明 |
|---|---:|---|
| 中文起头的 item 声明（`fn/struct/enum/trait/const/static/type`，含 `pub`/`async` 修饰） | **1,373** | 覆盖 `src/` 全部 68 个文件，客户端与服务端一致 |
| 中文 `mod` 声明 | **0** | 模块名与文件名**全英文**（`ui`、`pages`、`network_task`、`battle_core`…） |
| 结构体字段/枚举变体中文 | 全面 | 例 `消息类型::设置昵称响应 { 成功, 消息, 昵称 }`（`types.rs:99`）、`活跃连接 { 流, 用户信息, 邮箱, 最后心跳 }`（`core.rs:70-77`） |
| 函数参数/局部变量中文 | 全面 | 例 `fn 处理连接(mut 流: TcpStream, 活跃连接池: ..., ...)`（`core.rs:261-271`） |

**惯例边界（可核查结论）**：项目采用 **"标识符全中文、模块/文件/外部 API 名全英文"** 的双轨约定；中文标识符不进入 `mod`/文件名/`Cargo.toml`。Rust 对 UTF-8 标识符的原生支持被充分利用（含 `#[serde(rename = "中文")]` 用于 TOML 配置键，`tls.rs:20-27`、`config.rs:147-154`）。

### 7.3 测试策略

| 项 | 实测 | 证据 |
|---|---:|---|
| `#[cfg(test)]` 模块 | **17** | 分布：`types` 相关、`common/config.rs:314`、`common/creature.rs`、`common/validation.rs`、`client/network_task.rs:988`、`client/ui/mod.rs:1174`、`server/db.rs:241`、`server/battle_core.rs`、`battle_db.rs`、`creature_db.rs`、`exploration_core.rs`、`exploration_db.rs`、`npc_ai.rs`、`npc_battle_core.rs`、`skill_rating/*`、`star_region_db.rs` 等 |
| `#[test]` | **317** | 全库计数 |
| `proptest! { ... }` 块 | **104** | 全库计数（属性测试随处可见，如 `network_task.rs:996,1039,1064`、`config.rs:333,345,363`、`db.rs:248`） |
| `tests/` 集成测试（`.rs`） | **0** | `tests/` 仅 `qa-pve-challenge-selection.md`、`测试基线报告.md`、`ci-draft/{ci.yml,run_all_tests.ps1}` |
| 回归种子 | 4 | `proptest-regressions/{common/config.txt, server/battle_core.txt, server/battle_db.txt, server/creature_db.txt}` |
| 测试配置 | 部分用例显式 `#![proptest_config(...with_cases(100))]` | `config.rs:334,346` |
| 测试内构造真实资源 | 有：`数据库::内存数据库()` | `db.rs:297,308,330,343` |

**结论**：测试**全部内联**（colocated unit + property 测试），**无 `tests/` 集成测试层**。这意味着：跨 crate 边界/端到端行为（真实 TCP、Bevy App 启动、UI 状态切换）**没有自动化测试载体** —— 与本次 3D 相关的"客户端真实渲染"验证需求直接相关（见 §8 第 9 项）。

---

## 8. 能力缺口清单（实时 3D 无缝宇宙 → 逐项"缺 / 已有"）

| # | 能力 | 状态 | 已有部分 | 缺失部分（证据） |
|---:|---|---|---|---|
| 1 | **3D 渲染管线**（PBR/网格/材质/光照/后处理） | **引擎已有、应用层缺** | `bevy_pbr`/`bevy_gltf`/`bevy_light`/`bevy_mesh`/`bevy_core_pipeline`/`bevy_post_process`/`bevy_anti_alias` 全 enabled（`bevy-0.18.1/Cargo.toml:2322-2352`），`PbrPlugin`/`GltfPlugin`/`LightPlugin`/`MeshPlugin` 已注册（`bevy_internal-0.18.1/src/default_plugins.rs:44,48,53,55,69,73`） | 应用层 0 行：`Mesh3d`/`MeshMaterial3d`/`StandardMaterial`/`PointLight`/`DirectionalLight` 全库 0 命中 |
| 2 | **3D 相机** | **缺** | `CameraPlugin` 已注册 | 无 `Camera3d`；唯一相机 `Camera2d`（`ui/mod.rs:390`）；无 `Projection`/`RenderLayers`/相机 order 配置 |
| 3 | **相机控制**（轨道/自由/跟随/惯性） | **缺** | bevy 的 `free_camera` feature **未启用**（不在 `default = 2d+3d+ui`；`bevy-0.18.1/Cargo.toml:2490`） | 无任何相机控制器组件/系统 |
| 4 | **资产加载**（gltf/mesh/texture/ktx2/scene） | **缺** | `AssetPlugin`+`ImagePlugin` 已注册；`ktx2`/`zstd_rust`/`morph`/`gltf_animation` 已 enabled；`AssetServer` 已被注入 | 全库 **无 `asset_server.load`**；`assets/` 目录下只有 1 份字体副本 + 1 个废弃 `neon_border.wgsl`（`assets/ui/shaders/_deprecated/`）；无 `AssetPlugin` 的路径/模式配置 |
| 5 | **场景/世界序列化**（`.scn.ron`、`DynamicScene`） | **缺** | `ScenePlugin` 已注册 | 无 `SceneRoot`/`DynamicScene`/`Scene` 使用点 |
| 6 | **时间步策略**（固定/可变/插值） | **缺** | `TimePlugin` 已注册；已有 `Res<Time>` 读取（4 处，仅 UI） | 无 `FixedUpdate`、无 `Time<Fixed>`、无 `insert_resource(Time::<Fixed>::from_hz(..))`；`Time<Virtual>` 未配置 pause/scale |
| 7 | **输入映射**（键鼠/手柄/动作绑定） | **缺** | `InputPlugin`+`GilrsPlugin` 已注册（`default_plugins.rs:14,76`） | `ButtonInput`/`KeyCode`/`MouseMotion`/`Gamepad` 全库 0 命中；无输入抽象层/动作映射表 |
| 8 | **窗口与相机管理**（多窗口/多相机/分层/分辨率策略） | **缺** | 单窗口 + `WindowPlugin` 已配（标题/800×600/Fifo） | 硬编码 800×600 与 Fifo（`ui/mod.rs:81-82`）；`config` 的 `[显示]分辨率` 无结构体字段而静默失效（`config.rs:145-155`）；**单一相机同时承载 bevy_ui 与 egui**（`ui/mod.rs:390` `PrimaryEguiContext`）→ 3D 世界与 UI 若要分层/分相机需重建；无 RenderLayers/`Camera.order`/viewport 配置 |
| 9 | **性能采样**（帧时间/CPU-GPU/内存/实体数） | **部分已有** | `DiagnosticsPlugin`+`FrameCountPlugin`+`sysinfo_plugin` 由 `DefaultPlugins` 提供（`default_plugins.rs:10,13`；`sysinfo_plugin` 见 `bevy-0.18.1/Cargo.toml:2465`） | 无自定义采样/埋点；`bevy_dev_tools` **未启用**（`dev` feature 不在 default，`bevy-0.18.1/Cargo.toml:2468-2472`）→ 无屏幕内诊断浮层；无 `tracing`/profiler 集成；**无 `tests/` 集成测试承接性能回归**（§7.3） |
| 10 | **3D 空间/世界数据模型**（坐标、区块、体素、包围体） | **缺** | 服务端有 2D 格子：`格子{x坐标:i32, y坐标:i32, 高度:f32, 地形类型, 事件id}`（`types.rs:1178-1188`）、`大陆{宽度,高度}`（`:1167-1176`） | 无 3D/连续坐标、无区块/体素/LOD、无空间索引、无包围体/视锥数据结构；`高度` 是 `f32` 但仅用于 2D 移动消耗（`okf/探索系统/探索引擎.md:64-72`） |
| 11 | **3D 世界的网络同步**（tick/快照/增量/插值/预测/回滚） | **缺** | 有 4 MiB 级 bincode 帧与 47 个 `网络事件` 的请求-响应/推送通道 | 协议 61 变体**无一条**携带位姿/速度/时间戳/帧号/tick；无 delta 压缩、无感兴趣管理、无客户端预测/回滚；服务端单连接内**串行**处理（`core.rs:578-869`），无 tick 循环 |
| 12 | **音频空间化**（3D 定位音源） | **部分已有** | `AudioPlugin` enabled；`fundsp` 程序化 SFX/BGM 已实现（`audio.rs:378-422`），`AudioPlayer::new` + `PlaybackSettings::LOOP` | 无 `SpatialListener`/`SpatialAudioBundle`/衰减曲线；无 3D 位置绑定 |
| 13 | **物理/碰撞**（刚体、体素碰撞、地面检测） | **缺** | — | 无 `bevy_rapier`/`avian`/`bevy_xpbd` 依赖（`Cargo.toml:16-64` 无）、无自定义碰撞代码；`Cargo.lock` 亦无物理 crate |
| 14 | **渲染后端回退** | **缺** | 硬绑 Vulkan（`ui/mod.rs:88` `backends: Some(Backends::VULKAN)`），注释称"Vulkan 后端 + Fifo" | 无 DX12/Metal/GL 回退；无 GPU 能力探测/降级路径 |
| 15 | **多线程渲染 / Pipelined rendering** | **已有** | `PipelinedRenderingPlugin`（`default_plugins.rs:49-51`，条件 `not(wasm32) && multi_threaded`），`multi_threaded` 在 `default_platform` | — |
| 16 | **UI 与游戏状态解耦** | **已有（可复用）** | `UiPage` 11 态 + `NextState` 导航（`ui/mod.rs:112`）；`Resource` 单向数据流；mpsc 桥接 + 单帧 2048 上限（`:635-641`） | 但所有 Resource 均为 2D 会话/表单/回合语义（§3.4），**无一个可承载世界状态** |

### 8.1 缺口严重性排序（面向"实时 3D 无缝宇宙"）

1. **`SEMON-E-11` / §8-11 网络同步模型**（最高）：不是"补几个消息类型"的量级 —— 现有服务端是 **1 请求 = 1 格移动** 的回合模型，要承载实时 3D 宇宙需要引入 tick/权威快照/位置增量/边界同步，等于**重做服务端实时层**。
2. **§8-1/2/4/5 渲染与资产接入**（高但工作量可控）：依赖与插件已就位，属**纯应用层新建**，无需改引擎。
3. **`SEMON-E-02` 时间步 + `SEMON-E-03` 输入**（高）：实时世界的两个前置件，当前 0 行。
4. **§8-10 世界数据模型**（高）：服务端目前只有 2D 格子表，无区块/体素/连续坐标 —— 与项目 B（WRSK）已有的体素体系无任何复用通道。
5. **§8-9 性能采样 + §7.3 无集成测试**（中）：3D 性能回归**当前无法自动化验证**，只能人工看帧。

---

## 9. 文档与代码不一致清单（发现）

| # | 文档声明 | 代码实际 | 证据 |
|---|---|---|---|
| D1 | `okf/客户端/Bevy新UI重构计划.md:193-195` 调度图含 "`PostUpdate: bevy_bloom — 仅世界 3D Camera`"；`:568-581` 给出 `commands.spawn((Camera3d::default(), Camera { hdr: true, ..default() }, BloomSettings::default()))` 的"战斗页 3D Camera" | 全库 `Camera3d` **0 命中**；无 `BloomSettings`；`PostUpdate` 无任何自定义系统（唯一 `PostUpdate` 提及是注释 `ui/mod.rs:322`） | 全库 74 个 `.rs` 检索 |
| D2 | 同上 `:939` 目录结构列 `pages/exploration.rs`（标注 ⏸ 暂缓） | 文件**不存在**（`ui/pages/` 无 `exploration.rs`） | 实际目录列表 |
| D3 | 同上 `:948` 列 `ui/shaders/`（⚠️ 已废弃） | 目录**不存在**于 `src/client/ui/`；仅 `assets/ui/shaders/_deprecated/neon_border.wgsl` 存在 | 实际目录列表 |
| D4 | 同上 `:27,61,599` 称 egui 共 **8 处 Area**（登录 3 / 注册 3 / 昵称 1 / 搜索 1） | 实测 `egui::Area::new` **9 处**：login 3 / register 3 / nickname 1 / player_search 1 / **team 1**（`队伍页_egui_搜索框`，`team.rs`）——文档漏算队伍页 | 计数 |
| D5 | `MEMORY.md:6` `battle_core.rs 5409 行` | 实测 **5,694 行** | 行数统计 |
| D6 | `MEMORY.md:6` "197 测试全绿"；`okf/系统架构/开发路线.md:36` 与 `okf/系统架构/开发方向决策记录.md:330` 则为"193 测试全绿" | 实测 `#[test]` **317** 个、`proptest!` **104** 块 | 计数 |
| D7 | `okf/系统架构/开发方向决策记录.md:45` "当前技术栈更适合轻量 UI 和简单 **2D 表现**"；`:57-63`/`:291-301` 明确"完整星图 / 星球建设 / 大规模多人同图探索"**暂缓**；`README.md:687` "完整星图主界面"仍是未勾选 `[ ]` | 与代码一致（确为 2D UI + 2D 格子探索） | 一致性确认（**非**不一致，列入以说明"3D 方向在既有决策中是被显式暂缓的"） |
| D8 | `okf/系统架构/开发路线.md:42,120,126,156` 称 A 线（Bevy UI 重构）Phase 1-5 **全部完成** | 与代码基本一致（11 页 + 5 弹窗均在）；但同文档 `:98` C1 切片范围含"星域探索（会话/移动已就绪）"，而客户端**未接线**探索指令/事件（见 D9） | 见下 |
| D9 | `network_task.rs` 已实现探索全链路（`GUI指令::旅行/派出探测舱/探索移动/救援/请求玩家资源/退出探索` + `网络事件::旅行结果/…/退出探索结果`），服务端 `exploration_core.rs` 也已实现 7 个处理器 | 但 **UI 桥接无对应分支**（落入 `ui/mod.rs:1163-1165` 兜底 `其他事件 => debug!`），**无任何页面发送这些指令**；主页「星域探索」按钮为**禁用态**（`pages/home.rs:84` 传 `false`）+ 文案"星域探索将在后续版本开放"（`:119`） | `ui/mod.rs:642-1166`、`home.rs:84,119` |

> D9 是本报告中最典型的"**文档/协议层就绪 ≠ 代码接线**"案例：探索系统在**协议与处理器层是通的**，在**客户端表现层是 0**。

---

## 10. 发现汇总（SEMON-E-*）

| ID | 严重度 | 标题 | 关键证据 |
|---|---|---|---|
| SEMON-E-01 | **high** | 客户端为纯 2D UI 应用，零 3D 代码 | 74 个 `.rs` 中 `Camera3d`/`Mesh3d`/`StandardMaterial`/`SceneRoot`/`Light`/`ButtonInput` 全 0 命中；`ui/mod.rs:390` 唯一相机为 `Camera2d` |
| SEMON-E-02 | **high** | 3D 渲染栈已在依赖层启用、应用层完全未使用（"能力在，接入为 0"） | `bevy-0.18.1/Cargo.toml:2432-2436,2322-2352`；`bevy_internal-0.18.1/src/default_plugins.rs:44,48,53,55,69,73` |
| SEMON-E-03 | **high** | 无任何输入系统（键鼠/手柄）→ 3D 相机/角色控制无输入源 | `ButtonInput`/`KeyCode`/`MouseMotion`/`Gamepad` 0 命中；交互仅 `Interaction`（146 处）+ egui（9 处 Area） |
| SEMON-E-04 | **high** | 无时间步策略（无固定步长/插值配置） | `FixedUpdate`/`Time<Fixed>` 0 命中；`Res<Time>` 仅 `ui/animation.rs:136,207,325`、`ui/mod.rs:496`（UI 补间/Toast） |
| SEMON-E-05 | **high** | 无磁盘资产加载路径（`AssetServer` 仅用于运行时程序化音频） | 全库无 `asset_server.load`；`audio.rs:399,416` 为唯一 `AssetServer` 用法 |
| SEMON-E-06 | **medium** | 渲染后端硬绑定 Vulkan，无回退/能力探测 | `ui/mod.rs:86-92` `backends: Some(Backends::VULKAN)` |
| SEMON-E-07 | **medium** | 窗口参数硬编码 800×600/Fifo，且 `config` 的分辨率配置静默失效 | `ui/mod.rs:79-84`；`config/配置文件.toml:16-17` `[显示]分辨率="800x450"` vs `config.rs:145-155` 无 `显示` 字段 |
| SEMON-E-08 | **low** | 无性能采样/调试浮层（`bevy_dev_tools` 未启用），3D 性能无自动化回归载体 | `bevy-0.18.1/Cargo.toml:2468-2472`（`dev` 不在 default）；`tests/` 无 `.rs`（§7.3） |
| SEMON-E-09 | **medium** | 无 3D 空间/世界数据模型（服务端只有 2D 格子 + `高度:f32`） | `types.rs:1178-1188`（`格子`）、`:1167-1176`（`大陆{宽度,高度}`）；`okf/探索系统/探索引擎.md:56-72` 八方向格子移动 |
| SEMON-E-10 | **medium** | 单一 `Camera2d` 同时承载 bevy_ui 与 egui，无渲染分层/多相机管理 | `ui/mod.rs:387-391` `spawn((Camera2d, PrimaryEguiContext))`；无 `Camera.order`/`RenderLayers`/viewport 配置 |
| SEMON-E-11 | **high** | 服务端为请求-响应 + 单向推送权威模型，**无 tick/快照/位姿同步**；单连接内串行处理 | `core.rs:578-869`（单循环串行）；`exploration_core.rs:264`（1 请求=1 格）；协议 61 变体无 tick/位置字段（`types.rs:88-162`） |
| SEMON-E-12 | **high**（安全） | 会话令牌签发后**从不校验**，鉴权实际依赖 TCP 连接身份 | `core.rs:441-448,459-467`（签发）；`创建会话:949`/`销毁会话_by_用户名:957`/`查询会话:962` **全库无调用点**；请求用 `用户名.parse::<u64>()`（`core.rs:659` 等） |
| SEMON-E-13 | **high**（安全） | TLS 是死代码 → 实际明文 TCP，登录密码明文上行 | `Cargo.toml:7,12` 默认启用 tls；`network.rs:35,57` + `tls.rs` 定义处**无调用者**；`network_task.rs:291,383,497` 调明文 `连接服务器`；`:409-413` 明文 `登录请求{邮箱,密码}` |
| SEMON-E-14 | **medium** | 熔断阈值/冷却配置项从未被读取（硬编码 3/30 s），且 `熔断冷却剩余` 无 UI 消费者 | `config.rs:225-228` vs `network_task.rs:273`；`resources.rs:24` 定义 → `ui/mod.rs:710` 写入 → 无读取方 |
| SEMON-E-15 | **low** | 无 `tests/` 集成测试层；测试全部内联；无 rustfmt/clippy/toolchain 配置 | 17 个 `#[cfg(test)]`、317 `#[test]`、104 `proptest!`；`tests/` 仅 markdown + `ci-draft/`；配置探测全 False |
| SEMON-E-16 | **low** | 双 logger 初始化（`env_logger` + bevy `LogPlugin`），第二次 `set_logger` 静默失败 | `main.rs:16`；`default_plugins.rs:7-8` |
| SEMON-E-17 | **low** | 同一字体被重复嵌入 2 次、磁盘另有副本（8.4 MB × 3） | `fonts.rs:9-11`（`rust-embed` `fonts/`）+ `ui/mod.rs:104`（`include_bytes!`）+ `assets/fonts/HarmonyOS_SansSC_Semibold.ttf` |
| SEMON-E-18 | **low** | 文档声称 egui 8 处 Area，实测 9 处（漏算 `team.rs` 搜索框） | `Bevy新UI重构计划.md:27,61,599` vs `egui::Area::new` ×9 |
| SEMON-E-19 | **medium** | 文档把"世界 3D 相机 / `Camera3d` / `BloomSettings` / `ui/shaders/` / `pages/exploration.rs`"当作既有或已规划落地项描述，代码中全部不存在 | `Bevy新UI重构计划.md:193-195,568-581,939,948` vs 全库 0 命中与目录实测 |
| SEMON-E-20 | **medium** | 探索协议全链路已在 `network_task.rs` + 服务端实现，但客户端 **UI 未接线**（落入兜底 debug 分支，主页按钮禁用） | `ui/mod.rs:1163-1165`；`home.rs:84,119`；`network_task.rs:127-132,253-260,770-799,911-942` |
| SEMON-E-21 | **medium** | 客户端与服务端同进程直读同一 SQLite 文件（`data/生灵.db`），无跨进程写保护 | `ui/resources.rs:410,494`（客户端只读打开）；`core.rs:100-115`（服务端读写同一路径） |
| SEMON-E-22 | **low** | `config/配置文件.toml` 内含一条已保存账号（邮箱 + AES-GCM 密文），`.gitignore` 未排除 `config/`；**版本控制状态未核实**（git 因 dubious ownership 拒绝执行） | `config/配置文件.toml:12-14`；`.gitignore:1-20`；git 命令失败输出 |
| SEMON-E-23 | **low**（风险） | 反序列化失败时服务端不断连、客户端仅记错，已丢失帧边界 → 理论上可帧错位（**未构造复现**） | `core.rs:848-861`（`序列化错误` 不 break）；`network.rs:123-126` |

---

## 11. 面向"承载 Bevy 3D 世界"的评估结论

**问题**："能否把实时 3D 无缝宇宙跑在 Semon 客户端里？"

**分层回答**：

1. **渲染引擎层：可以直接承载。** Bevy 0.18.1 的完整 3D 栈（PBR / GLTF / 光照 / 后处理 / 抗锯齿 / 动画 / gizmos / 多线程 pipelined rendering）**已经编译进当前二进制并已注册插件**。无需换引擎、无需加渲染依赖。唯一已知的渲染层摩擦点是 **Vulkan 硬绑定**（`SEMON-E-06`）与 **HDR 图像加载 feature 未开**（`hdr = ["bevy_image/hdr"]`，`bevy_internal-0.18.1/Cargo.toml:254`，不在默认集合）。

2. **应用层：几乎从零开始。** 需要新建：3D 相机与控制器、资产加载与场景装配、固定时间步、输入映射、世界/区块/坐标模型、性能采样。当前 33,841 行 `src/` 里，**可复用的 3D 相关代码为 0 行**；可复用的是通用设施：ECS 调度与 26 个 Resource 模式、`UiPage` 状态机、mpsc 桥接 + 单帧上限、`bevy_ui`+egui 混排、`fundsp` 音频、`rust-embed` 资源嵌入。

3. **网络与权威层：这是真正的阻塞点。** 服务端是 **1 请求 = 1 格移动** 的回合/格子模型（`exploration_core.rs:264`、`types.rs:88-162`），协议中**没有任何位姿/时间戳/tick/快照/增量字段**；单连接内串行处理（`core.rs:578-869`）。要跑实时 3D 无缝世界，需要在服务端新增实时同步层（tick、权威状态、兴趣管理、增量与预测），这**不是协议追加几个变体就能解决的量级**。

4. **既有决策与该方向冲突（须由人类决策）。** `okf/系统架构/开发方向决策记录.md:45,57-63,291-301` 明确"当前技术栈更适合轻量 UI 和简单 2D 表现"，并把"完整星图 / 星球建设 / 大规模多人同图探索"列入**暂缓**；`README.md:687`"完整星图主界面"仍是未勾选待办。**当前工程状态与既有 2D/PVE 优先决策是自洽的**；引入实时 3D 宇宙属于**方向级变更**，建议由主理人显式拍板后再评估排期（本审计不代做该决策）。

5. **跨项目复用提示（供决策参考）**：项目 B（`wrsk/`）已具备 Three.js 体素世界、区块流式加载、LOD、皮肤接管等第一方实现，但其语言/运行时（JS + Three.js）与 Semon 客户端（Rust + Bevy ECS）**完全不同**，**不存在代码级复用通道**；只能复用**算法与数据设计**（如区块尺寸、LOD 策略、握手高度换算、存档格式）。且两项目**当前零耦合**（`SEMON-E` §6.2：`src/` 对 `wrsk` 的引用为 0）。

---

## 附录 A：本次审计使用的关键检索式（可复现）

```powershell
# 3D / 输入能力 全库检索（0 命中）
Get-ChildItem -Recurse -Path . -Filter *.rs |
  Where-Object { $_.FullName -notmatch '\\target\\' } |
  Select-String -Pattern 'Camera3d|Mesh3d|StandardMaterial|MeshMaterial3d|SceneRoot|GltfAssetLabel|PointLight|DirectionalLight|AmbientLight|FixedUpdate|ButtonInput<'

# TLS 调用点检索（仅定义处命中）
Get-ChildItem -Recurse src -Filter *.rs |
  Select-String -Pattern '连接服务器_tls|接受tls连接|确保证书就绪|创建客户端tls连接器|创建服务端tls接受器'

# wrsk 打包检索（0 命中 wrsk）
Get-ChildItem -Recurse src -Filter *.rs |
  Select-String -Pattern 'rust-embed|rust_embed|include_str!|include_bytes!|wrsk|RustEmbed'

# 枚举变体计数（UTF-8 严格读取，排除注释/空行）
$lines = Get-Content -LiteralPath 'src\common\types.rs' -Encoding utf8   # 89..161 → 61
```

## 附录 B：未验证项（如实声明）

1. **未编译**：全部结论来自源码静态阅读，**未执行** `cargo build/check/test`（铁律禁止）。因此"能否编译通过""API 是否真实可用"未经运行时确认。
2. **未核实版本控制状态**：`git` 因 *dubious ownership* 拒绝执行，无法确认任何文件是否被跟踪（影响 `SEMON-E-22`）。
3. **未审计第三方库内部**：`three.min.js`、`GLTFLoader.js`、`SVGLoader.js`、`models.js`（11 MB）按任务约定不在本报告范围（本报告仅涉及 Rust 项目）。
4. **未逐行审计巨型文件**：`battle_core.rs`（5,694 行）、`wrsk/js/main.js`（3,841 行）等按需采样，未穷尽内部逻辑；本报告对它们的结论仅限已引用的行段。
5. **`SEMON-E-23`（帧错位）为静态推理，未构造复现**。
6. **`exploration_db.rs` 事务/并发写语义**未逐行审计（仅确认表结构由 `db.rs:77` 统一建表）。
