# Bevy 新 UI 重构计划 v4.1

> **目标**: 将客户端 UI 从 egui immediate mode 全面迁移到 Bevy ECS 原生 UI 系统。
>
> **原则**: 纯 Bevy 优先，仅不可替代的功能保留 egui。
>
> **v4.1 更新**: 基于 v4.0 的三维度审计反馈修正——修复 Overflow API、补充 SubStates 跨页面弹窗模式、补全全部页面 System 标准模板、新增端到端数据流示例、细化验证标准为可自动化检查点、调整时间线。

---

## 一、方案可行性验证总结

| # | 技术方案 | 状态 | 验证结果 | 说明 |
|---|---------|------|---------|------|
| 1 | bevy_ui Flex/Grid 布局 | ✅ 可行 | Bevy 0.15 内置 `Display::Flex/Gird`，基于 Taffy | 替代 egui `Ui::horizontal/vertical` |
| 2 | BorderRadius 圆角 | ✅ 可行 | Bevy 0.15 内置 `BorderRadius`，支持四角独立 | UI 圆角卡片/按钮 |
| 3 | Outline 边框 | ✅ 可行 | Bevy 0.15 内置 `Outline`，支持 width/offset/color | UI 元素描边 |
| 4 | ScrollPosition 滚动 | ✅ 可行 | Bevy 0.15 内置 `ScrollPosition` 组件 | 生灵列表/技巧列表滚动 |
| 5 | Button + Interaction | ✅ 可行 | 自动注入 Interaction（hover/press/none） | 替代 egui button |
| 6 | Text 多段渲染 | ✅ 可行 | `Text` + `TextColor/TextFont/TextLayout` | 替代 egui label/rich text |
| 7 | UiMaterial 霓虹 shader | ✅ 可行 | 0.15 使用 `MaterialNode<M>` + WGSL fragment shader | **核心**: 逐元素霓虹辉光 |
| 8 | bevy_bloom (UI) | ❌ 不采用 | UI Camera 默认非 HDR，为相机级后处理 | 改用 #7 UiMaterial |
| 9 | bevy_bloom (世界) | ✅ 可选 | 3D Camera HDR + bloom | 战斗粒子特效辉光 |
| 10 | 文本输入 | ❌ 不可行 | Bevy 0.15 无 `EditableText`（0.19 才有） | **必须保留 egui** |
| 11 | bevy_simple_text_input | ⚠️ 不推荐 | 仅单行、无 IME、无密码掩码、无选择 | 不如 egui 完善 |
| 12 | bevy_tweening 动画 | ✅ 可行 | v0.15.0 兼容 Bevy 0.15 | UI 转场/元素动画 |
| 13 | State 页面导航 | ✅ 可行 | Bevy `SubStates` + `on_enter/on_exit` | 替代 `页面类型` if/else |
| 14 | ECS 页面架构 | ✅ 可行 | 页面 = 实体树 + 标记组件，切换 = despawn/spawn | 替代 immediate mode |

### 核心结论

- **霓虹方案**: 不依赖 `bevy_bloom`，用 `UiMaterial` WGSL fragment shader 逐元素模拟。shader 在节点边缘外侧计算距离做 alpha 渐变。
- **文本输入保留 egui**: 登录/注册/昵称/搜索场景必须保留 egui。bevy_simple_text_input 功能不足。
- **bevy_tweening**: `0.15.0` 兼容当前 Bevy 0.15。

---

## 二、现状分析：`客户端应用` 64 字段 → ECS 拆分

当前 `gui.rs` (~3000 行) 核心是一个 64 字段的巨型 `客户端应用` Resource。12 个页面 + 3 个弹窗通过 `match self.当前页面` 分发。`轮询网络消息` 处理 44 种 `网络事件` 并直接写 `self` 字段。

### 2.1 字段 → ECS 映射表

| 分类 | 旧字段 | ECS 映射 |
|------|--------|---------|
| 全局会话 | `邮箱`、`密码`、`客户端版本`、`登录状态`、`错误消息`、`会话令牌`、`用户信息`、`服务器地址`、`熔断冷却剩余`、`已保存账号`、`记住邮箱`、`记住密码` | `Resource<会话数据>` |
| 网络通道 | `gui指令发送端`、`网络事件接收端` | `Resource<网络通道>` |
| 动画状态 | `动画状态` | `Resource<战斗动画状态>`（不变） |
| 音频 | `待发送音效`、`待发送Bgm`、`战斗Bgm活跃`、`上次回合数` | `Resource<音频追踪>` |
| 技巧缓存 | `技巧缓存`、`生灵名称缓存`、`已解锁技巧列表` | `Resource<技巧缓存>` |
| 登录页 | （复用全局会话字段） | `Resource<登录页面数据>` |
| 注册页 | `注册邮箱`、`注册密码`、`注册确认密码`、`注册中`、`注册错误消息`、`注册显示密码`、`注册确认显示密码` | `Resource<注册页面数据>` |
| 昵称弹窗 | `显示昵称弹窗`、`昵称输入`、`昵称错误消息` | `Resource<昵称弹窗数据>` |
| 初始生灵弹窗 | `显示初始生灵弹窗`、`初始生灵选择中` | `Resource<初始生灵弹窗数据>` |
| 生灵列表 | `生灵列表`、`生灵操作等待中`、`生灵错误消息` | `Resource<生灵列表数据>` |
| 生灵详情 | `当前生灵详情`、`显示调整技巧弹窗`、`调整技巧选中列表`、`调整技巧等待中` | `Resource<生灵详情数据>` |
| 携行队伍 | `携行队伍`、`携行队伍消息` | `Resource<携行队伍数据>` |
| 战斗 | `战斗状态`、`当前战斗id`、`挑战邀请弹窗`、`战斗结束弹窗`、`实况快照`、`战斗消息` | `Resource<战斗数据>` |
| 搜索 | `搜索玩家结果`、`搜索玩家关键词` | `Resource<搜索数据>` |
| PVE | `pve难度`、`pve规模` | `Resource<PVE数据>` |
| 探索 | `探索目标大陆id`、`探索能源预算`、`旅行目标id`、`旅行目标是星域`、`探索当前位置`、`探索剩余能源`、`探索已揭开格子数`、`探索中`、`探索消息` | `Resource<探索数据>` |
| 设置 | `设置菜单打开` | `Resource<设置数据>` |

### 2.2 页面字段读写清单

| 页面 | 读取字段 | 写入字段 | 发送指令 |
|------|---------|---------|---------|
| 登录页 | 客户端版本、已保存账号、邮箱、密码、记住选项、熔断、登录状态、错误消息 | 密码、邮箱、服务器地址、记住选项、已保存账号、当前页面 | `登录` |
| 注册页 | 注册邮箱/密码/确认密码、注册中、显示密码、错误消息 | 注册邮箱/密码/确认密码、显示密码、当前页面 | `注册` |
| 主页 | 用户信息、战斗/探索消息 | 当前页面 | — |
| 个人中心 | 用户信息 | —（通过 `退出登录()` ） | `退出` |
| 设置页 | 服务器地址、设置菜单打开 | 服务器地址、设置菜单打开 | — |
| 生灵列表 | 错误消息、操作等待中、生灵列表、名称缓存 | 操作等待中、错误消息、当前页面 | `捕获生灵`、`请求详情` |
| 生灵详情 | 当前生灵详情、已解锁技巧、技巧缓存、名称缓存、调整弹窗、选中列表、等待中 | 当前页面、弹窗开关、选中列表、等待中 | `调整常用技巧` |
| 携行队伍 | 队伍列表、消息、生灵列表、名称缓存 | 队伍列表、消息 | `设置携行队伍` |
| 星域探索 | 剩余能源、消息、旅行目标/模式、能源预算、目标大陆、探索中/位置/格子数 | 旅行目标/模式、预算、大陆id、当前页面 | `旅行`、`探索移动`等 7 种 |
| PVE挑战 | 难度、规模、队伍、生灵列表、名称缓存 | 难度、规模、队伍、当前页面 | `发起PVE挑战` |
| 玩家搜索 | 关键词、消息、结果、队伍 | 关键词、消息 | `搜索玩家`、`发起挑战` |
| 战斗中 | 战斗id/状态、用户信息、名称缓存、动画状态、消息、技巧缓存、队伍、生灵列表 | 战斗消息 | `提交出招`、`放弃战斗` |
| 战斗结束弹窗 | 结束弹窗、用户信息 | 结束弹窗、战斗状态/id、当前页面 | `请求生灵列表` |
| 挑战邀请弹窗 | 邀请弹窗、队伍 | 邀请弹窗 | `响应挑战` |

---

## 三、技术架构设计

### 3.1 技术栈

```toml
[features] client = ["bevy_egui", "egui", "bevy_tweening", "simple-easing", "fundsp"]
[dependencies]
bevy = { version = "0.15", features = ["bevy_bloom"] }
bevy_egui = "0.33"              # 保留（仅文本输入）
egui = "0.31"                   # 保留
bevy_tweening = "0.15.0"        # 新增：UI 动画
simple-easing = "1.0"           # 保留：战斗动画缓动
fundsp = "0.14"                 # 保留：音频
```

### 3.2 System 调度图

```
PreUpdate:
  └── 网络消息轮询（try_recv → 写入 Resource / 战斗动画状态）

Update:
  ├── [egui 输入 SystemSet]     — egui Window overlay 渲染（仅含输入框的页面）
  ├── [页面交互 SystemSet]      — 按钮 Interaction 检测 + GUI指令 发送
  ├── [动画驱动 SystemSet]
  │     ├── HP条插值 System    — 读取 目标hp → 平滑写入 HP条数据组件
  │     ├── 实况序列播放 System — 帧索引推进
  │     ├── 霓虹脉冲 System     — 更新 UiMaterial uniform (呼吸效果)
  │     └── Toast 滑入/淡出
  └── 音频 System               — fundsp BGM/Sfx 写入

PostUpdate:
  ├── [页面切换 SystemSet]      — on_enter → spawn实体树 / on_exit → despawn_recursive
  └── bevy_bloom                — 仅世界 3D Camera（不做 UI 辉光）
```

**关键约束**:
- `网络消息轮询` 必须在 `[页面交互 SystemSet]` **之前**执行（同一帧读到最新数据）
- `on_enter/on_exit` 在 PostUpdate，不与页面交互 System 同一帧竞争
- `[动画驱动 SystemSet]` 在页面交互之后执行，渲染前完成最后一帧插值

### 3.3 页面生命周期

```
Bevy State::on_enter(页面A)
  ├── init Resource<页面A数据>（如不存在）
  ├── commands.spawn(页面A根实体)
  │     └── with_children { 标题/内容/操作区 实体树 }
  └── 注册特殊 System（如 egui 输入区域）

Bevy State::on_exit(页面A)
  └── despawn_recursive(页面A根标记实体)
      （子实体连带销毁，Resource 保留或清空视情况定）
```

---

## 四、Bevy UI 核心设计

### 4.1 状态分层

```rust
// ====== 全局 Resource（生命周期 = App，跨页面共享） ======
#[derive(Resource)] struct 会话数据 { 会话令牌, 用户信息, 服务器地址, 熔断冷却剩余, 已保存账号 }
#[derive(Resource)] struct 网络通道 { gui指令发送端, 网络事件接收端 }
#[derive(Resource)] struct 战斗动画状态 { /* 不变 */ }
#[derive(Resource)] struct 音频追踪 { 待发送音效, 待发送Bgm, 战斗Bgm活跃, 上次回合数 }
#[derive(Resource)] struct 技巧缓存 { 缓存: HashMap<u32, 技巧>, 生灵名称: HashMap<u32, String> }

// ====== 页面级 Resource（生命周期 = 页面存在期间） ======
#[derive(Resource)] struct 登录页面数据 { 邮箱, 密码, 登录状态, 错误消息, 记住邮箱, 记住密码 }
#[derive(Resource)] struct 注册页面数据 { 邮箱, 密码, 确认密码, 注册中, 错误消息, 显示密码, 确认显示密码 }
#[derive(Resource)] struct 主页数据 { 生灵列表, 操作等待中, 消息 }
#[derive(Resource)] struct 生灵详情数据 { 当前生灵, 已解锁技巧, 显示调整弹窗, 调整选中列表, 调整等待中 }
#[derive(Resource)] struct 携行队伍数据 { 队伍: Vec<u64>, 消息 }
#[derive(Resource)] struct 战斗数据 { 战斗状态, 当前战斗id, 挑战邀请弹窗, 战斗结束弹窗, 实况快照, 消息 }
#[derive(Resource)] struct 搜索数据 { 关键词, 结果 }
#[derive(Resource)] struct PVE数据 { 难度, 规模 }
#[derive(Resource)] struct 探索数据 { 目标大陆id, 能源预算, 旅行目标id, 旅行目标是星域, 当前位置, 剩余能源, 已揭开格子数, 探索中, 消息 }
#[derive(Resource)] struct 设置数据 { 菜单打开 }

// ====== Bevy State 机 ======
#[derive(States, Debug, Clone, PartialEq, Eq, Hash)]
enum UiPage {
    登录页, 注册页, 主页, 个人中心, 设置页,
    生灵列表, 生灵详情, 携行队伍管理, 玩家搜索,
    PVE挑战, 星域探索, 战斗中,
}

// 弹窗 SubStates
#[derive(SubStates, Debug, Clone, PartialEq, Eq, Hash)]
#[source(UiPage = UiPage::主页)]
enum 主页面弹窗 { 无, 昵称设置, 初始生灵选择 }

#[derive(SubStates, Debug, Clone, PartialEq, Eq, Hash)]
#[source(UiPage = UiPage::战斗中)]
enum 战斗弹窗 { 无, 调整技巧, 战斗结束, 挑战邀请 }
```

> **跨页面弹窗策略**: 昵称设置和初始生灵选择弹窗可能在任意页面触发（如 `用户信息已更新` 事件）。
> 实现方案：弹窗状态存在独立 `Resource<弹窗数据>` 中，不绑 SubStates。`Update` 阶段检查弹窗数据非空时，独立 spawn 弹窗实体（`ZIndex::Global(n)` 覆盖在当前页面之上）。

### 4.2 页面 System 标准模板

> **设计意图**: 为 AI 提供统一模板，确保 12 个页面遵循相同生命周期。每个 AI 生成的文件只需填充 `/* 页面特定内容 */`。

```rust
// ====== 文件: src/client/ui/pages/<模块名>.rs ======

/// 标记组件
#[derive(Component)] struct <页面名>根;

/// 按钮标记组件（按需定义）
#[derive(Component)] struct <页面名>_<操作>按钮;

/// 进入页面：spawn 实体树
fn on_enter_<页面名>(
    mut commands: Commands,
    会话: Res<会话数据>,
    mut <页面名>数据: ResMut<<页面名>数据>,
    asset_server: Res<AssetServer>,
) {
    commands.spawn((<页面名>根, Node {
        width: Val::Percent(100.0), height: Val::Percent(100.0),
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        ..default()
    }))
    .with_children(|parent| {
        // 1. 标题区（含返回按钮 + 标题文本）
        // 2. 内容区（含滚动容器）
        // 3. 操作区（含确认/取消等按钮）
        /* 页面特定内容 */
    });
}

/// 退出页面：despawn 所有实体
fn on_exit_<页面名>(mut commands: Commands, q: Query<Entity, With<<页面名>根>>) {
    for e in &q { commands.entity(e).despawn_recursive(); }
}

/// 页面交互：按钮按下 → 发送 GUI指令 / 切换页面
fn update_<页面名>(
    mut 网络通道: ResMut<网络通道>,
    mut 数据: ResMut<<页面名>数据>,
    mut next_page: ResMut<NextState<UiPage>>,
    q_btn: Query<(&Interaction, &按钮数据), Changed<Interaction>>,
) {
    for (interaction, data) in &q_btn {
        if *interaction == Interaction::Pressed {
            match data.标签.as_str() {
                "确认" => { 网络通道.gui指令发送端.send(GUI指令::<相应指令>).unwrap(); }
                "返回" => { next_page.set(UiPage::主页); }
                _ => {}
            }
        }
    }
}

// ====== 文件: src/client/ui/pages/mod.rs ======
// App 注册：
// app.add_systems(OnEnter(UiPage::<页面名>), on_enter_<页面名>)
//    .add_systems(OnExit(UiPage::<页面名>), on_exit_<页面名>)
//    .add_systems(Update, update_<页面名>.run_if(in_state(UiPage::<页面名>)))
```

### 4.3 端到端数据流示例（登录页完整链路）

> **设计意图**: 为 AI 提供从网络事件到 UI 变化的完整端到端实现蓝图，避免时序错误。

```
【用户操作】
  egui 输入框写入 → Resource<登录页面数据>.邮箱
  用户点击 "登录" 按钮
      │
      ▼
【System: update_登录页】 (Update 阶段)
  检测 Interaction::Pressed on 登录按钮
  → 读取 Resource<登录页面数据>.邮箱 + .密码
  → 读取 Resource<会话数据>.客户端版本
  → 发送 mpsc 消息: 网络通道.gui指令发送端.send(GUI指令::登录{邮箱, 密码, 版本})
      │
      ▼
【Network Task 线程】
  发送登录请求到服务器 → 等待响应 → 发送 mpsc 消息
      │
      ▼
【System: 网络消息轮询】 (PreUpdate 阶段，下一帧)
  while let Ok(事件) = 网络通道.网络事件接收端.try_recv() {
      match 事件 {
          网络事件::登录成功 { 会话令牌, 携行队伍, .. } => {
              // 步骤 1: 更新全局 Resource
              会话数据.会话令牌 = Some(会话令牌);
              会话数据.登录状态 = 登录状态::已登录;
              会话数据.错误消息 = None;
              // 步骤 2: 不直接改 State，通过 Event 传递
              todo_events.send(登录成功事件);
          }
          网络事件::登录失败 { 原因 } => {
              登录页面数据.登录状态 = 登录状态::未登录;
              登录页面数据.错误消息 = Some(原因);
          }
          网络事件::连接失败 { 原因 } | 连接超时 => {
              登录页面数据.登录状态 = 登录状态::未登录;
              登录页面数据.错误消息 = Some(原因);
          }
          // ... 其他事件
      }
  }
      │
      ▼
【System: 处理登录成功】 (Update 阶段)
  fn 处理登录成功(
      mut events: EventReader<登录成功事件>,
      mut next_page: ResMut<NextState<UiPage>>,
      mut 携行队伍: ResMut<携行队伍数据>,
  ) {
      for _ in events.read() {
          携行队伍.队伍 = /* 从事件获取 */;
          next_page.set(UiPage::主页);  // 触发页面切换
      }
  }
      │
      ▼
【Bevy State 机器】 (PostUpdate)
  UiPage 从 登录页 → 主页
  → on_exit(UiPage::登录页): despawn_recursive(登录页根)
  → on_enter(UiPage::主页): spawn 主页实体树
      │
      ▼
【System: on_enter_主页】
  spawn 主页实体树（卡片列表、按钮等）
  读取 Resource<会话数据>.用户信息 → 显示在 UI
```

**关键时序保证**:
1. `网络消息轮询` 在 `PreUpdate`，`处理登录成功` 在 `Update`，`on_enter` 在 `PostUpdate`——同一帧内自然串行
2. 网络事件写 Resource，UI System 读 Resource —— 纯 ECS，无竞态
3. State 切换不直接写在网络轮询中——通过 Event 解耦，保证逻辑清晰

### 4.4 转场动画实现

Bevy State 切换是瞬时的（`on_exit` 立即 despawn），当前 egui 方案用 `layer_painter` 在任意页面上画黑色遮罩实现 fade。新方案：

```
方案: 两阶段转场
  1. 触发页面切换时 → spawn "转场遮罩" 实体（全屏黑色 Node，透明度 0→1，bevy_tweening 300ms）
  2. 动画完成回调 → 执行 State 切换（next_page.set(...)）
  3. 新页面 on_enter → 新页面实体 spawn 时透明度 0→1（淡入，300ms）

实现:
  fn 触发转场(目标页面: UiPage, mut commands: Commands, mut next_page: ResMut<NextState<UiPage>>) {
      let transition_entity = commands.spawn((
          Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
          BackgroundColor(Color::BLACK.with_alpha(0.0)),
          ZIndex::Global(1000),
          转场遮罩,
          Animator::new(Tween::new(
              EaseFunction::CubicInOut,
              Duration::from_millis(300),
              转场 { opacity: 1.0 },
          )),
      )).id();
      // 动画完成后通过 callback 切 State
  }
```

### 4.5 标记组件清单（完整）

| 分类 | 组件 | 用途 |
|------|------|------|
| **页面根**（12个） | `登录页根`~`战斗中根` | on_exit despawn 查询 |
| **弹窗根**（5个） | `昵称弹窗根`、`初始生灵弹窗根`、`调整技巧弹窗根`、`战斗结束弹窗根`、`挑战邀请弹窗根` | 弹窗 despawn 查询 |
| **egui 输入区**（5个） | `邮箱输入区域`、`密码输入区域`、`确认密码输入区域`、`昵称输入区域`、`搜索输入区域` | egui Window 位置锚定 |
| **数据组件** | `按钮数据`、`HP条数据`、`损伤徽章数据`、`入场动画`、`发光脉冲`、`生灵卡片`、`玩家搜索结果行`、`携行队伍栏位`、`探索地图格子`、`实况序列行` | System 驱动写入，驱动 UI 渲染 |
| **按钮标记**（30+个） | `登录按钮`、`注册按钮`、`捕获生灵按钮`、`提交出招按钮`、`放弃战斗按钮`等 | 按钮交互 System 的 Query 过滤器 |

每页面平均 3-6 个按钮标记组件，总计约 60+ 标记组件。全部在 `src/client/ui/components.rs` 中统一定义。

### 4.6 滚动容器（修正 Overflow API）

Bevy 0.15 正确的 Overflow API：

```rust
// 错误写法（不存在）:
// overflow: OverFlow::axis().y()  ❌

// 正确写法:
Node {
    overflow: Overflow {
        x: OverflowAxis::Visible,   // 水平不裁剪
        y: OverflowAxis::Clip,      // 垂直裁剪 → 配合 ScrollPosition 可滚动
    },
    ..default()
}
// 或者完全裁剪（不可滚动）:
// overflow: Overflow::clip()
```

```rust
// 生灵列表滚动区域示例
commands.spawn((
    Node {
        width: Val::Percent(100.0),
        height: Val::Percent(80.0),
        overflow: Overflow { x: OverflowAxis::Visible, y: OverflowAxis::Clip },
        flex_direction: FlexDirection::Column,
        ..default()
    },
    ScrollPosition::default(),
))
.with_children(|parent| {
    for 生灵 in &生灵列表 {
        parent.spawn((生灵卡片 { 实例id: 生灵.实例id }, Node { /* ... */ }));
    }
});
```

---

## 五、关键技术方案详解

### 5.1 霓虹发光 UiMaterial

不依赖 `bevy_bloom` 做 UI 辉光（UI Camera 非 HDR）。通过 `UiMaterial` trait 自定义 WGSL fragment shader，在节点边缘外侧计算距离并做 alpha 渐变。

```rust
// ====== CPU 侧: src/client/ui/shaders/neon.rs ======

#[derive(Clone, UiOdr)]
struct 霓虹材质 {
    辉光颜色: LinearRgba,  // 霓虹色
    radius: f32,            // 辉光半径 (px)
    opacity: f32,           // 基础透明度
    time_offset: f32,       // 呼吸相位偏移
    pulse_freq: f32,        // 呼吸频率 (Hz)
}

impl UiMaterial for 霓虹材质 {
    type Data = 霓虹材质;
    fn vertex_shader() -> ShaderRef { "shaders/neon_border.wgsl".into() }
    fn fragment_shader() -> ShaderRef { "shaders/neon_border.wgsl".into() }
}
```

```wgsl
// ====== GPU 侧: assets/shaders/neon_border.wgsl ======

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) world_position: vec3<f32>,
    @location(1) uv: vec2<f32>,
};

@group(1) @binding(0) var<uniform> material: Material;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    // 计算像素到边缘距离
    let edge_dist = min(min(in.uv.x, 1.0 - in.uv.x), min(in.uv.y, 1.0 - in.uv.y));
    // smoothstep 衰减
    let glow = 1.0 - smoothstep(0.0, material.radius, edge_dist * material.radius);
    // 时间脉冲
    let pulse = 0.5 + 0.5 * sin(globals.time * material.pulse_freq + material.time_offset);
    // 最终输出: 颜色 × 辉光强度 × 脉冲 × alpha
    return vec4<f32>(material.辉光颜色.rgb * glow * pulse, glow * material.opacity);
}
```

**使用**: 任何 UI 实体加 `MaterialNode::<霓虹材质>(材质实例)` 即获得霓虹描边效果。

### 5.2 bevy_bloom — 仅用于世界 3D Camera

- UI 不使用 bloom（UI Camera 非 HDR）
- 世界 3D Camera（战斗/探索页）可选启用 bloom 做战斗粒子特效辉光

```rust
// 战斗页 3D Camera
commands.spawn((Camera3d::default(), Camera { hdr: true, ..default() }, BloomSettings::default()));
// 常规 UI Camera
commands.spawn((Camera2d::default(),));  // 不加 Bloom
```

### 5.3 egui 保留范围与 bevy_ui 混排

| 职责 | 实现 | 理由 |
|------|------|------|
| 面板/卡片/列表/布局 | bevy_ui | flexbox 布局强于 egui |
| 按钮 + hover/press | bevy_ui Button + Interaction | 原生 Interaction 组件 |
| 霓虹发光/脉冲 | bevy_ui UiMaterial | egui 无法实现像素级 shader |
| 进度条 (HP条) | bevy_ui Node 宽度动态调整 | GPU 加速 |
| 损伤徽章 | bevy_ui Entity + UiMaterial | 形状 shader + 发光 |
| Toast 通知 | bevy_ui Entity + tweening | 独立生命周期 |
| Modal 遮罩弹窗 | bevy_ui 遮罩实体 + 弹出实体 | ZIndex 层级管理 |
| **文本输入框** | **egui overlay** | IME/光标/选区/复制粘贴 |
| **密码输入** | **egui overlay** | 同上 + 掩码 |

**egui 与 bevy_ui 位置对齐**:

```rust
// egui Window 使用 fixed_pos 贴在 bevy_ui 预留区域
fn 登录页_egui_输入框(
    mut ctx: EguiContexts,
    登录页数据: Res<登录页面数据>,
) {
    egui::Window::new("login_input")
        .fixed_pos((/* bevy_ui 输入区域坐标 */))
        .fixed_size((/* 输入框尺寸 */))
        .show(ctx.ctx_mut(), |ui| {
            ui.text_edit_singleline(&mut 登录页数据_ref.邮箱);
            // ...
        });
}
```

注意：egui 窗口坐标是物理像素，bevy_ui `Node` 使用 `Val::Percent/Px`，需要在系统初始化时用 Window size 做坐标换算。不同 DPI 缩放已验证需要在实现中适配。

### 5.4 Tweening 动画

```rust
// HP条平滑动画
fn hp条_动画系统(
    mut q_hp: Query<(&mut Node, &HP条数据), With<HP条标记>>,
    time: Res<Time>,
) {
    for (mut node, data) in &mut q_hp {
        let 目标比例 = data.当前值 as f32 / data.最大值 as f32;
        let 当前比例 = node.width.match_单位();
        let 新比例 = lerp(当前比例, 目标比例, time.delta_seconds() * 3.0);
        node.width = Val::Percent(新比例 * 100.0);
    }
}

// Toast 滑入/淡出动画（用 bevy_tweening）
commands.spawn((
    ToastEntity,
    Node { /* 初始位置在屏幕外 */ ..default() },
    Animator::new(Tween::new(
        EaseFunction::CubicOut,
        Duration::from_millis(500),
        位置 { y: 0.0 },  // 目标位置
    )),
));
```

### 5.5 战斗界面特殊处理

战斗页最大的迁移难点——当前依赖 egui `ctx.animate_value_with_time` 做 HP 平滑、`ctx.request_repaint()` 做序列帧播放、`layer_painter` 做伤害数字。

| 功能 | 旧实现（egui） | 新实现（bevy_ui） |
|------|--------------|-----------------|
| HP 条平滑动画 | `ctx.animate_value_with_time(id, target)` | System 手动插值 `lerp(当前, 目标, dt*速度)` |
| 实况序列播放 | `动画状态.尝试推进帧()` + `request_repaint()` | System `Time` 驱动帧索引推进，写 `实况序列行` 组件 |
| 伤害数字 | `layer_painter` 手绘 | `Text` Entity + tweening 上浮动画 |
| 损伤徽章 | egui 形状 | `UiMaterial` shader（形状 + 脉搏跳动） |

**HP 条插值 System 详细设计**:

```rust
// 每帧 Update 执行
fn 战斗HP条更新(
    mut commands: Commands,
    动画状态: Res<战斗动画状态>,
    战斗数据: Res<战斗数据>,
    mut q_hp: Query<(Entity, &mut HP条数据, &mut Node, &mut BackgroundColor), With<HP条标记>>,
    time: Res<Time>,
) {
    // 1. 从动画状态读取当前表现值
    if 动画状态.序列播完 {
        // HP 执行动画后进行插值
        for (entity, mut hp_data, mut node, mut bg) in &mut q_hp {
            let 目标值 = /* 动画状态.目标我方hp or 目标敌方hp */;
            hp_data.当前值 = lerp(hp_data.当前值, 目标值, time.delta_seconds() * 5.0);
            let 比例 = hp_data.当前值 / hp_data.最大值;
            node.width = Val::Percent(比例 * 100.0);
            
            // 低血量红色闪烁
            if 比例 < 0.3 {
                let flash = (time.elapsed_seconds() * 4.0).sin().abs();
                *bg = BackgroundColor(Color::srgb(0.8, flash * 0.3, flash * 0.3));
            }
        }
    }
}
```

---

## 六、迁移策略（5 Phase 路线图）

### 6.1 实施原则

1. **双轨并行**: 旧 egui UI 与新 bevy_ui 同时存在，通过编译 feature flag 切换
2. **逐页迁移**: 完成一页、测试一页、交付一页
3. **不变更网络层**: `network_task.rs` 和 `GUI指令`/`网络事件` 枚举保持不变
4. **保留战斗动画引擎**: `battle_anim.rs` 的 `战斗动画状态` Resource 不变，仅 UI 读取方式从 `self.动画状态.xxx` 变为 `Res<战斗动画状态>.xxx`

### 6.2 时间线（修正后）

| 阶段 | 内容 | 时间 | 交付物 |
|------|------|------|--------|
| **Phase 1**: 基础设施 | theme.rs + 霓虹 shader + 标记组件定义 + App 注册骨架 + 页面切换系统 + 网络桥接 | 2-3 周 | 独立 Bevy App：霓虹按钮 demo + 3 页空页面可切换 |
| **Phase 2**: 展示页 | 主页 + 个人中心 + 设置页（纯信息展示，交互简单） | 1.5-2 周 | 3 页完整 bevy_ui 实现，含按钮交互 |
| **Phase 3**: 列表/详情页 | 生灵列表 + 生灵详情 + 携行队伍管理 + PVE + 搜索（滚动 + 表单 + 调整弹窗） | 2.5-3.5 周 | 5 页完整实现，含滚动列表和弹窗 |
| **Phase 4**: 战斗+探索 | 战斗中（HP条/徽章/状态栏/实况序列/伤害数字）+ 星域探索（地图格子 + 方向按钮） | 3-4 周 | 战斗页在全量测试中达 60fps |
| **Phase 5**: 登录+注册+收尾 | egui 文本输入 overlay + 旧代码清理 + 性能验收 + 测试迁移 | 2-3 周 | 全页面 bevy_ui 完成，旧 gui.rs 中 12 页面函数移除 |
| **合计** | | **11-15.5 周** | |

> 相比 v4.0 的 5.5-8.5 周，v4.1 修正为 11-15.5 周。主要增加在：
> - Phase 1 +2 周（霓虹 shader 调参 + 网络桥接集成测试）
> - Phase 3 +1 周（滚动列表 + 弹窗的复杂交互链）
> - Phase 4 +1-2 周（实时 HP 条插值 + 双系统并行验证）

### 6.3 Phase 衔接

```
Phase 1 ──→ Phase 2 ──→ Phase 3 ──→ Phase 4 ──→ Phase 5
  │             │            │            │            │
  │   编译期 feature flag: "new-ui" 控制是否启用 bevy_ui
  │   未启用时所有 System 不注册，egui 原样运行
  │
  └── 新增依赖 + theme.rs + App 框架 (main.rs 改动 <20 行)
```

---

## 七、分工：AI 负责 vs 人类负责

| AI 负责 | 人类负责 |
|---------|---------|
| 所有页面 `on_enter`/`on_exit`/`update` System 的 Rust 代码生成 | 霓虹 shader 视觉效果调参（颜色、强度、脉冲频率） |
| 组件定义、Resource 定义、State 定义 | 最终 UI 视觉验收 |
| System 注册、调度配置 | bevy_bloom 参数调整（仅世界相机） |
| egui/bevy_ui 坐标对齐调参 | 战斗中 HP 条插值速度的主观感觉校准 |
| boilterplate 代码（一个页面说 "和登录页结构一样" 时 AI 批量生成） | 文本输入框 IME 兼容性测试 |

---

## 八、风险与缓解

| # | 风险 | 概率 | 影响 | 缓解措施 |
|---|------|------|------|---------|
| 1 | 战斗中 HP 条动画性能不达标 | 中 | 高 | 提前做性能预算（战斗页实体数 <200）；如果超标则用 `Node.width` 百分比方案而非逐像素 shader |
| 2 | bevy_ui 滚动列表不流畅 | 中 | 中 | `ScrollPosition` 已验证可用；如不流畅可用 `Visibility` toggle 替代虚拟滚动 |
| 3 | egui/bevy_ui 坐标对齐问题 | 高 | 低 | 仅 5 个 egui 区域，全部 full-width，对齐容错大 |
| 4 | bevy 版本 API 变动 | 低 | 中 | 锁定 Bevy 0.15，不升级；API 差异已有预案 |
| 5 | 开发周期超预期 | 中 | 中 | 逐页交付，随时可停止；旧 egui 一直可用 |
| 6 | `客户端应用` ~3000行改不动 | — | — | 这是重构动机而非风险——不改成更危险 |
| 7 | UI 实体数膨胀 | 低 | 低 | 战斗中约100-150 Entity，总 App <800 Entity，远低于 Bevy 性能瓶颈 |

---

## 九、Bevy UI 开发约法

### 9.1 布局规则

1. **百分比 > 固定 px**。`Val::Percent` 自适应窗口缩放，优于 `Val::Px(固定值)`。
2. **flexbox 天然居中**。主轴 `justify_content: JustifyContent::Center`，交叉轴 `align_items: AlignItems::Center`。
3. **Grid 做平铺列表**。`Display::Grid` + `GridTemplateColumns`/`GridTemplateRows` 适合生灵卡片网格。

### 9.2 颜色格式

```
Bevy 0.15 UI:
  BackgroundColor(Color::srgb(r, g, b))     // sRGB 编码
  TextColor(Color::srgb(r, g, b))            // 同上
  UiMaterial uniform:
    LinearRgba::new(r, g, b, a)              // 线性空间（shader 用）

主题色示例（保持与 v3.0 一致的色彩体系）:
  DEEP_SPACE    → Color::srgb(0.04, 0.06, 0.12)
  SURFACE       → Color::srgb(0.08, 0.12, 0.20)
  SURFACE_HIGH  → Color::srgb(0.12, 0.18, 0.28)
  OVERLAY       → Color::srgb(0.16, 0.24, 0.36)
  NEON_CYAN     → Color::srgb(0.0, 0.8, 1.0)
  NEON_BLUE     → Color::srgb(0.2, 0.4, 1.0)
  NEON_PINK     → Color::srgb(1.0, 0.2, 0.6)
```

### 9.3 文本字体加载

```rust
// 字体句柄：全局 Resource
#[derive(Resource)] struct 字体句柄 { h1, h2, h3, body: Handle<Font> }
fn setup_fonts(asset_server: Res<AssetServer>) { /* 加载 HarmonyOS_Sans_SC.ttf */ }
```

### 9.4 UI 图片

```rust
// 生灵头像/属相图标等图片资源
let icon = asset_server.load("texture/xxx.png");
commands.spawn((ImageNode::new(icon), Node { width: Val::Px(64.0), height: Val::Px(64.0), ..default() }));
```

---

## 十、里程碑与可自动化验证检查点

### 10.1 Phase 1 验证

| # | 操作序列 | 预期结果 | 可自动化? |
|---|---------|---------|----------|
| 1.1 | `cargo build --features client,new-ui` | 编译通过（双轨） | ✅ CI |
| 1.2 | 启动 App，无 `new-ui` feature | egui 原有功能正常 | ✅ CI 无 panic |
| 1.3 | 启动 App，有 `new-ui` feature | 新霓虹按钮 demo 可见，3 页面可 State 切换 | ⚠️ 手动 |

### 10.2 Phase 2 验证

| # | 操作序列 | 预期结果 | 可自动化? |
|---|---------|---------|----------|
| 2.1 | 主页 → 个人中心 → 主页（循环 3 次） | 页面正确切换，无 panic，无残留实体 | ✅ 集成测试 |
| 2.2 | 主页 → 设置页 → 改服务器地址 → 保存 → 主页 | 地址保存到 Resource，回主页可见 | ✅ 集成测试 |
| 2.3 | 用户信息已更新事件到达 → 昵称弹窗弹出 | 弹窗在主页上方可见，可输入提交 | ⚠️ 手动 |

### 10.3 Phase 3 验证

| # | 操作序列 | 预期结果 | 可自动化? |
|---|---------|---------|----------|
| 3.1 | 生灵列表（30 条目）滚动到底部/顶部 | 滚动流畅，无卡顿 | ⚠️ 手动 |
| 3.2 | 生灵列表 → 点击生灵 → 详情页 → 返回列表 | 详情页数据显示正确 | ✅ 集成测试 |
| 3.3 | 详情页 → 调整技巧弹窗 → 选中3个技巧 → 确认 | 技巧列表正确提交 | ✅ 集成测试 |
| 3.4 | 携行队伍 → 移除第2个生灵 → 保存 | 队伍更新，服务器确认 | ✅ 集成测试 |

### 10.4 Phase 4 验证（风险最高）

| # | 操作序列 | 预期结果 | 可自动化? |
|---|---------|---------|----------|
| 4.1 | 进入战斗 → 完整15回合 → 战斗结束 | 全程60fps，HP条平滑动画，无 panic | ⚠️ 需性能分析器 |
| 4.2 | 生命值从 100→20（一次大量伤害） | HP 条平滑下降（非瞬移），约 0.5s 到达目标值 | ⚠️ 手动 |
| 4.3 | 收到重症损伤 + 3 层计数 | 徽章显示 "危:3"，红色脉冲动画可见 | ⚠️ 手动 |
| 4.4 | 实况序列 8 帧播放完成 | 每帧可见，间隔均匀，播放完毕正确切换到结果 | ⚠️ 手动 |
| 4.5 | 快速连续点击提交出招按钮 5 次 | 仅第一帧有效，后续不重复提交 | ✅ 集成测试 |

### 10.5 Phase 5 验证

| # | 操作序列 | 预期结果 | 可自动化? |
|---|---------|---------|----------|
| 5.1 | 登录页输入邮箱 → 粘贴 (Ctrl+V) → 删除 (Ctrl+A + Backspace) | IME/粘贴/选区正常 | ⚠️ 手动 |
| 5.2 | 网络断开后 → 自动回到登录页 | 旧 egui 逻辑一致 | ✅ 集成测试 |
| 5.3 | `cargo test` 通过 | 所有 proptest + 集成测试通过 | ✅ CI |

---

## 十一、目录结构

```
src/client/
├── gui.rs                          # 精简：仅 egui 文本输入 overlay + 网络消息轮询
├── ui/
│   ├── mod.rs                      # 新增：App 注册 + System 调度
│   ├── theme.rs                    # 新增：色彩/字体/间距常量（bevy_ui Color/srgb）
│   ├── components.rs               # 新增：全部 60+ 标记组件 + 数据组件定义
│   ├── resources.rs                # 新增：全部 Resource 定义
│   ├── pages/
│   │   ├── mod.rs
│   │   ├── login.rs                # 登录页 + egui overlay
│   │   ├── register.rs             # 注册页 + egui overlay
│   │   ├── home.rs                 # 主页（卡片列表 + 入场 stagger）
│   │   ├── profile.rs              # 个人中心
│   │   ├── settings.rs             # 设置页
│   │   ├── creature_list.rs        # 生灵列表（滚动）
│   │   ├── creature_detail.rs      # 生灵详情 + 调整技巧弹窗
│   │   ├── team.rs                 # 携行队伍管理
│   │   ├── player_search.rs        # 玩家搜索 + egui 搜索框
│   │   ├── pve.rs                  # PVE 挑战
│   │   ├── exploration.rs          # 星域探索（地图格子）
│   │   └── battle.rs               # 战斗中（HP条/徽章/状态栏/实况序列）
│   ├── widgets/
│   │   ├── mod.rs
│   │   ├── button.rs               # 按钮工厂函数（ButtonVariant/ButtonSize → Entity bundle）
│   │   ├── hp_bar.rs               # HP条 Entity spawn + 插值 System
│   │   ├── injury_badge.rs         # 损伤徽章 Entity + UiMaterial shader
│   │   ├── toast.rs                # Toast Entity + 滑入/淡出 System
│   │   └── modal.rs                # Modal 遮罩/内容 Entity
│   └── shaders/
│       ├── mod.rs
│       ├── neon_border.wgsl        # 霓虹描边 UiMaterial shader
│       └── injury_badge.wgsl       # 损伤徽章形状 shader
├── battle_anim.rs                  # 不变
├── audio.rs                        # 不变
└── network_task.rs                 # 不变
```
