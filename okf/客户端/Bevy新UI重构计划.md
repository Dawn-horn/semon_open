---
type: 客户端设计
description: 客户端 UI 从 egui 迁移到 Bevy 0.18 原生 UI 的重构计划与执行现状（Phase 1-5 全部完成，11 页 + 昵称弹窗，gui.rs/battle_anim.rs 已删除，new-ui 唯一客户端）
lang: zh
title: Bevy 新 UI 重构计划
tags: [客户端, Bevy, bevy_ui, egui, 重构, 扁平化]
relates:
  - 界面与交互.md
  - 网络层.md
  - 动画增强计划.md
  - ../src/client/ui/mod.rs
  - ../src/client/ui/pages/battle.rs
  - ../../docs/design/ak-flat-ui-spec.md
  - ../../docs/design/phase5-overlay规格.md
generated:
  by: agent/文策渊
  at: '2026-08-15T00:00:00+08:00'
status: stable
---

# Bevy 新 UI 重构计划 v5.0

> **目标**: 将客户端 UI 从 egui immediate mode 全面迁移到 Bevy ECS 原生 UI 系统。
>
> **原则**: 纯 Bevy 优先，仅不可替代的功能保留 egui。
>
> **v5.0 现状更新（2026-08-17）**: **Phase 1-5 全部完成**——注册页/昵称弹窗/玩家搜索页/初始生灵弹窗/挑战邀请弹窗 + 密码框眼睛按钮（bevy_ui Node）+ 登录成功保存配置全部落地；`gui.rs`/`battle_anim.rs` 已删除（2026-08-16 用户拍板），`new-ui` 唯一客户端（无 feature 分支）；UiPage 状态机 11 页（+注册页/玩家搜索页）；egui 收敛为 8 处 Area（登录 3 / 注册 3 / 昵称 1 / 搜索 1，全部文本输入/checkbox 输入层，显示密码切换由 bevy_ui 眼睛按钮承载）。目录结构（§11）已按 `src/client/ui/` 实际文件更新。
>
> **v4.4 现状更新（2026-08-15）**: 基于真实代码全面核对——**Phase 1-3、登录衔接、Phase 4 战斗中页（B1）均已落地**；星域探索（B2）暂缓/后期重做；Phase 5（注册/昵称/搜索 egui overlay + 旧代码清理 + 性能验收 + 测试迁移）待排期。目录结构（§11）已按 `src/client/ui/` 实际文件更新；UiPage 状态机（§4.1）已同步为实际 9 页。本文档 v4.1-v4.3 为历史决策记录，保留供追溯。
>
> **v4.3 更新（2026-08-11）**: 视觉方向变更：霓虹 → 明日方舟扁平化（用户决策）。设计依据 `docs/design/ak-flat-ui-spec.md`；霓虹 UiMaterial / `发光脉冲` / 时间同步 System 全部**标注废弃移除**（保留历史），组件改用 `BackgroundColor` + `Border`/`BorderColor` + `BorderRadius` 扁平写法，颜色改为深灰中性系。涉及 §1/§3.2/§4.5/§5.1/§5.3/§5.5/§6.2/§7/§8/§9.2/§10.1/§11。时间线依据文策渊 T2-2 评估压缩（Phase 1 1-1.5 周，总工期约 9-12 周）。
>
> **2026-08-13 前置依赖修正（T6-3）**: 登录衔接排期提前——**登录页 egui overlay（邮箱/密码输入 + 登录按钮）从 Phase 5 前置到当前 Sprint**（Phase 2 后即做，**T6-2 已实现**）。理由：登录是所有页面的前置依赖（config 自动连接=false 时玩家无法登录 → 主页/个人中心/PVE 均不可达），原排期把登录放在 Phase 5 会造成新 UI 登录死锁。Phase 5 仅保留：注册页 overlay、昵称输入 overlay、搜索输入 overlay、旧代码清理、性能验收、测试迁移。涉及 §5.3/§6.2/§10.5。**（v5.0：以上 Phase 5 内容已全部完成。）**
>
> **2026-08-13 分辨率铁律（T6-7）**: 用户铁律「**用户界面需要最大范围的分辨率支持和比例支持**」——所有 UI（bevy_ui 与 egui overlay）**不得固定像素锚定导致 resize 错位**；egui 锚点必须随窗口尺寸动态计算（bevy_ui 与 egui **同源函数**）；卡片尺寸随窗口收缩（理想尺寸 + min(窗口-边距)），窗口小于内容时允许溢出或收缩而非错位。登录页已落地（T6-5/T6-6：`登录页_卡片尺寸`/`登录页_锚点`/`Area::constrain(false)`/`登录页_卡片尺寸同步系统`，src/client/ui/pages/login.rs）。设计依据 `docs/design/ak-flat-ui-spec.md` §6。涉及 §5.3/§9.1。
>
> **v4.2 更新（2026-08-10）**: 基于真实代码与依赖源逐节校准到 **Bevy 0.18.1**。
> 校准依据：① `src/client/ui/mod.rs`、`pages/login.rs`、`pages/home.rs`、`shaders/mod.rs`、`theme.rs` 中**已验证可编译（目标版本下）**的 0.18 写法；② `~/.cargo/registry/src/.../bevy-0.18.1` 及 `bevy_ui-0.18.1`、`bevy_text-0.18.1`、`bevy_app-0.18.1`、`bevy_tweening-0.15.0` 源码核对。
> ⚠️ 凡 0.18 API 无法在本机依赖源码中确认的章节，一律标注 **「待验证」**，不做猜测。
>
> **版本现实（2026-08-11 已解决）**: 当前 `Cargo.toml` 已统一到 `bevy = "0.18"`（解析 0.18.1），`bevy_egui 0.39.1` + `egui 0.33.3` 配套，双版本并存已消除（`cargo tree -i bevy@0.15.1` 为空）。本文档按 **目标版本 Bevy 0.18.1** 撰写并已落地；执行记录见 **§12 版本漂移处置方案**。

---

## 〇、执行现状总览（v5.0，2026-08-17）

> 以 `src/client/ui/` 实际代码为准核对。新 UI 由 `src/client/ui/mod.rs::启动新UI()` 承载（`main.rs` 在 client 特性下直调，**唯一入口，无 feature 分支**）；页面状态机 `UiPage` 共 **11 页**；网络桥接（PreUpdate）、窗口关闭处理、退出终止网络任务均已在 mod.rs 实现。`gui.rs`/`battle_anim.rs` 已删除（2026-08-16 用户拍板）；`登录状态` 迁移至 `src/client/mod.rs`（pub enum，cfg client）；`校验昵称` 提取至 `src/common/validation.rs`。

| 阶段 | 内容 | 状态 | 依据 |
|------|------|:----:|------|
| Phase 1：基础设施 | theme.rs / components.rs / resources.rs / widgets / 网络桥接 / 初始化相机 / Toast 根 / 字体句柄 | ✅ 已完成 | `src/client/ui/mod.rs`、`theme.rs`、`components.rs`、`resources.rs`、`widgets/*` |
| 登录衔接（前置） | 登录页 bevy_ui 卡片 + egui 输入 overlay（邮箱/密码/记住登录）+ 密码框眼睛按钮 + 自动登录 + 分辨率铁律 | ✅ 已完成 | `pages/login.rs`（T6-0/T6-2/T6-4/T6-5/T6-6 + v5.0 眼睛按钮） |
| Phase 2：展示页 | 主页 / 个人中心 / 设置页 | ✅ 已完成 | `pages/home.rs`、`profile.rs`、`settings.rs` |
| Phase 3a：列表/详情/队伍 | 生灵列表 / 生灵详情（含调整技巧弹窗）/ 携行队伍管理 | ✅ 已完成 | `pages/creatures.rs`、`creature_detail.rs`、`team.rs`（T7-1） |
| Phase 3b：PVE 挑战页 | 难度/规模/参战生灵三级交互 + 发起预检 + 请求超时兜底 + 首发排序 | ✅ 已完成 | `pages/pve_challenge.rs`（T8-1、2026-08-14 用户验收规格） |
| Phase 4：战斗中页（B1） | 双方在场卡 + HP 条 + 出招面板 + 放弃/结束/返回三分支操作区 + 实况/回合流转 + 结束视图 | ✅ 已完成 | `pages/battle.rs`（T9-1/T9-5/T9-6、P0 原生修复） |
| Phase 4：星域探索（B2） | 地图格子 + 方向按钮 + 能源/旅行 | ⏸ 暂缓/后期重做 | 主页「星域探索」按钮为禁用态（`home.rs`「星域探索将在后续版本开放」） |
| Phase 5：注册+收尾 | 注册页/昵称弹窗/玩家搜索页/初始生灵弹窗/挑战邀请弹窗 + 眼睛按钮 + 登录成功保存配置 + 旧代码清理（gui.rs/battle_anim.rs 删除）+ 单轨唯一客户端 | ✅ 已完成（2026-08-17） | `pages/register.rs`、`nickname.rs`、`player_search.rs`、`initial_creature.rs`、`challenge_invite.rs`、`overlay_common.rs`；`common/config.rs`、`common/validation.rs` |

**关键结论**：
1. **主体迁移已完成**——11 个页面全部为 bevy_ui 原生实现，egui 仅保留文本输入类控件（**8 处 Area**：登录 邮箱/密码/记住登录、注册 邮箱/密码/确认密码、昵称 1、搜索 1；显示密码切换由 bevy_ui 眼睛按钮承载）。
2. **星域探索不在当前 11 页中**——B2 从 v4.3 时间线的「Phase 4 战斗+探索」中拆出暂缓，后期随探索系统一起重做。
3. **battle_anim.rs 已删除（2026-08-16 用户拍板）**——P1 动画能力（伤害数字产出/生命周期/实况播放/转场遮罩）由 `ui/animation.rs` 承接；HP 插值由 `widgets/hp_bar.rs`（bevy_tweening）承载；屏幕震动未吸收（P3 扩展路径：`ui/animation.rs` 新增震动组件/系统，算法参考 git 历史 battle_anim.rs）。动画增强计划 v3.1 另述。

---

## 一、方案可行性验证总结

| # | 技术方案 | 状态 | 验证结果（0.18.1） | 说明 |
|---|---------|------|---------|------|
| 1 | bevy_ui Flex/Grid 布局 | ✅ 可行 | Bevy 0.18.1 内置 `Display::Flex` / `Display::Grid`（基于 Taffy） | 替代 egui `Ui::horizontal/vertical` |
| 2 | BorderRadius 圆角 | ✅ 可行 | `BorderRadius::all(Val::Px(n))`，支持四角独立 | 已在 `home.rs` 按钮使用 |
| 3 | Outline 边框 | ✅ 可行 | 0.18.1 内置 `Outline`（width/offset/color） | UI 元素描边 |
| 4 | ScrollPosition 滚动 | ✅ 可行 | 0.18.1 内置 `ScrollPosition` 组件 | 生灵列表/技巧列表滚动 |
| 5 | Button + Interaction | ✅ 可行 | 自动注入 `Interaction`（hover/press/none）；`Changed<Interaction>` 过滤 | 已在 `主页_交互系统` 验证 |
| 6 | Text 多段渲染 | ✅ 可行 | `Text::new` + `TextFont` + `TextColor` + `TextLayout` 三件套 | 已在 login/home 验证；0.15.1 亦同构 |
| 7 | ~~UiMaterial 霓虹 shader~~ | ⚠️ 已废弃（v4.3 移除） | ~~`MaterialNode<M>` + WGSL fragment shader（`AsBindGroup` 派生）~~ | 扁平化后改 Node+Border，无需 shader；历史实现曾验证可行（`shaders/mod.rs`） |
| 7b | 扁平化组件（Node+Border） | ✅ 可行 | `BackgroundColor` + `Border`/`BorderColor` + `BorderRadius`（0.18 内置） | **当前方案**: 设计依据 `docs/design/ak-flat-ui-spec.md` §2 |
| 8 | bevy_bloom (UI) | ❌ 不采用 | UI Camera 默认非 HDR，为相机级后处理 | 改用 #7 UiMaterial |
| 9 | bevy_bloom (世界) | ⚠️ 待验证 | bevy_bloom 为**独立社区 crate**，非 bevy feature；0.18 兼容版本待确认 | 战斗粒子特效辉光 |
| 10 | 文本输入 | ❌ 不可行（保持 egui） | 0.18.1 无 `EditableText` 组件（源码未见；该能力后续版本才有） | **必须保留 egui** |
| 11 | bevy_simple_text_input | ⚠️ 不推荐 | 仅单行、无 IME、无密码掩码、无选择 | 不如 egui 完善 |
| 12 | bevy_tweening 动画 | ✅ 可行 | **v0.15.0 依赖 Bevy 0.18.1**（cargo tree 已核实）；动画组件为 `TweenAnim` | UI 转场/元素动画 |
| 13 | State 页面导航 | ✅ 可行 | `init_state::<UiPage>()` + `OnEnter/OnExit/Update` + `NextState` | 已在 `mod.rs` 验证 |
| 14 | ECS 页面架构 | ✅ 可行 | 页面 = 实体树 + 标记组件，切换 = despawn/spawn | 替代 immediate mode |

### 核心结论

- **扁平化方案（v4.3）**: 弃用霓虹 UiMaterial，全部组件用 `BackgroundColor` + `Border`/`BorderColor` + `BorderRadius` 实现（明日方舟扁平风格，深灰中性色板）。设计依据 `docs/design/ak-flat-ui-spec.md`。~~霓虹方案（不依赖 bevy_bloom，用 UiMaterial 逐元素模拟辉光）已废弃（v4.3 移除），历史实现位于 `assets/ui/shaders/neon_border.wgsl` + `src/client/ui/shaders/mod.rs`。~~
- **文本输入保留 egui**: 登录/注册/昵称/搜索场景必须保留 egui。
- **bevy_tweening**: `0.15.0` **依赖 Bevy 0.18.1**（不是 0.15！v4.1 的"兼容 Bevy 0.15"说法错误，已更正）。

---

## 二、现状分析：`客户端应用` 64 字段 → ECS 拆分（历史）

> **v5.0 标注（2026-08-17）**: 本节为迁移蓝图（v4.1 内容），`gui.rs` 已于 2026-08 删除——`客户端应用` 巨型 Resource 已不存在，12 页面/弹窗均已由 `src/client/ui/` 的 ECS 页面/弹窗承载。以下字段映射表**已落地**，保留作追溯与字段命名参考；`登录状态` 现位于 `src/client/mod.rs`（pub enum，cfg client）。

当前（历史）`gui.rs` (~3000 行) 核心是一个 64 字段的巨型 `客户端应用` Resource。12 个页面 + 3 个弹窗通过 `match self.当前页面` 分发。`轮询网络消息` 处理 44 种 `网络事件` 并直接写 `self` 字段。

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

### 3.1 技术栈（v5.0：按最终 Cargo.toml）

> v5.0（2026-08-17）：`new-ui` 保留为 **client 别名**（兼容历史 feature 名），`simple-easing` 已删除；唯一客户端无 feature 分支。最终形态：

```toml
[features]
default = ["server", "client", "tls", "new-ui"]
server = []
client = ["dep:bevy", "dep:bevy_egui", "dep:egui", "dep:fundsp", "dep:bevy_tweening"]   # 新 UI 客户端（唯一客户端；含引擎依赖 + bevy_tweening）
hybrid = ["server", "client"]
tls = ["dep:tokio-rustls", "dep:rustls", "dep:rcgen", "dep:rustls-pemfile"]
new-ui = ["client"]              # 兼容别名（旧 gui.rs/battle_anim.rs 已删除）

[dependencies]
bevy = { version = "0.18", optional = true, default-features = true }  # 0.18.1
bevy_egui = { version = "0.39", optional = true }   # 配套 Bevy 0.18 / egui 0.33
egui = { version = "0.33", optional = true }        # 保留（仅文本输入层）
bevy_tweening = { version = "0.15", optional = true }  # 依赖 Bevy 0.18.1（HP 插值/动画）
fundsp = { version = "0.14", optional = true }      # 音频
```

> 编译模式：`cargo run --features client --no-default-features` = 纯客户端；`cargo run`（default） = server+client+tls。`new-ui` 不引入任何额外依赖，仅是 `client` 别名。

### 3.2 System 调度图（0.18.1 校准）

**重要修正（v4.2）**：Bevy 默认 Main schedule 顺序为
`First → PreUpdate → StateTransition → RunFixedMainLoop → Update → SpawnScene → PostUpdate → Last`
（`bevy_app-0.18.1/src/main_schedule.rs` 已核实）。因此 **`OnEnter/OnExit` 在 `StateTransition` 中执行，位于 `PreUpdate` 之后、`Update` 之前**，并非 v4.1 所述"在 PostUpdate"。

```
PreUpdate:
  └── 网络消息轮询（try_recv → 写入 Resource / 战斗动画状态）   ← 已在 mod.rs 验证：网络桥接系统

StateTransition:                                    ← OnEnter/OnExit 在此执行（默认）
  └── 页面切换（on_enter → spawn 实体树 / on_exit → despawn）

Update:
  ├── [egui 输入 SystemSet]     — egui Window overlay 渲染（登录/注册/昵称/搜索，EguiPrimaryContextPass）
  ├── [页面交互 SystemSet]      — 按钮 Interaction 检测 + GUI指令 发送（.run_if(in_state(...))）
  ├── [动画驱动 SystemSet]
  │     ├── HP条插值 System    — widgets/hp_bar.rs（bevy_tweening，after AnimationSystem::AnimationUpdate）
  │     ├── 伤害数字产出/生命周期 System — ui/animation.rs（战斗中页）
  │     ├── 实况播放 System     — ui/animation.rs（帧索引推进，after 状态文本同步）
  │     ├── 转场遮罩 System      — ui/animation.rs（战斗页进出全屏 alpha，无条件运行）
  │     └── Toast 滑入/淡出
  └── 音频 System               — fundsp BGM/Sfx 写入                  ← 已在 mod.rs 验证

PostUpdate:
  └── bevy_bloom                — 仅世界 3D Camera（不做 UI 辉光）⚠️ 待验证
```

**关键约束**:
- `网络消息轮询` 在 `PreUpdate`，天然先于 `Update` 的页面交互 System（同一帧读到最新数据）✅ 已验证
- `OnEnter/OnExit` 在 `StateTransition`（PreUpdate 与 Update 之间），与页面交互 System 不同帧竞争 ✅ 已修正
- `[动画驱动 SystemSet]` 在页面交互之后执行，渲染前完成最后一帧插值

### 3.3 页面生命周期

```
Bevy State::on_enter(页面A)
  ├── init Resource<页面A数据>（如不存在）
  ├── commands.spawn(页面A根实体)
  │     └── with_children { 标题/内容/操作区 实体树 }
  └── 注册特殊 System（如 egui 输入区域）

Bevy State::on_exit(页面A)
  └── commands.entity(根).despawn_descendants().despawn()
      （子实体连带销毁，Resource 保留或清空视情况定）
```

> v4.2 修正：despawn 使用 `.despawn_descendants().despawn()`（0.16+ 推荐写法，已在 login/home 验证）；v4.1 的 `despawn_recursive()` 在新版本中已不推荐。

---

## 四、Bevy UI 核心设计

### 4.1 状态分层（0.18.1 校准）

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

// ====== Bevy State 机（0.18.1：init_state 注册，已在 mod.rs 验证） ======
// v5.0：实际落地 11 页（src/client/ui/mod.rs `UiPage`）——注册页/玩家搜索页为 Phase 5 追加；
// 星域探索 B2 暂缓（不在状态机）。
#[derive(States, Debug, Clone, PartialEq, Eq, Hash, Default)]
enum UiPage {
    #[default]
    登录页, 主页, 个人中心, 设置页,
    生灵列表, 生灵详情, 携行队伍管理,
    PVE挑战, 战斗中页,
    // Phase 5 overlay：注册页 / 玩家搜索页（追加在枚举末尾，无破坏）
    注册页, 玩家搜索页,
}
// 注册：
// app.init_state::<UiPage>()
//    .add_systems(OnEnter(UiPage::登录页), on_enter_登录页)
//    .add_systems(OnExit(UiPage::登录页), on_exit_登录页)
//    .add_systems(Update, update_登录页.run_if(in_state(UiPage::登录页)))

// 弹窗 SubStates（⚠️ 待验证：0.18.1 SubStates 的 #[source] 写法细节）
#[derive(SubStates, Debug, Clone, PartialEq, Eq, Hash)]
#[source(UiPage = UiPage::主页)]
enum 主页面弹窗 { 无, 昵称设置, 初始生灵选择 }

#[derive(SubStates, Debug, Clone, PartialEq, Eq, Hash)]
#[source(UiPage = UiPage::战斗中)]
enum 战斗弹窗 { 无, 调整技巧, 战斗结束, 挑战邀请 }
```

> **跨页面弹窗策略（v5.0 已落地）**: 昵称设置 / 初始生灵选择 / 挑战邀请 弹窗为**全局 overlay**（`pages/nickname.rs` / `initial_creature.rs` / `challenge_invite.rs`），非 UiPage 页面、不绑 SubStates——`Update` 阶段检查弹窗数据非空时 spawn 弹窗实体，覆盖在当前页面之上。**架构教训**：弹窗根必须带 `Node { width: Val::Percent(100.0), height: Val::Percent(100.0) }`——子遮罩 `spawn_弹窗_内容` 是 100%×100% Percent 尺寸，无 Node 根时父尺寸为 0 → 整棵弹窗树不渲染（用户实测问题，昵称/初始生灵/挑战邀请三弹窗根均已补 Node）。

### 4.2 页面 System 标准模板（0.18.1 校准，对照已验证代码）

> **设计意图**: 为 AI 提供统一模板，确保所有页面（v5.0：11 页 + 全局弹窗）遵循相同生命周期。每个 AI 生成的文件只需填充 `/* 页面特定内容 */`。
> v4.2 校准点：`Text::new + TextFont + TextColor` 三件套、`BorderRadius::all`、`despawn_descendants().despawn()` 均来自 `src/client/ui/pages/login.rs` / `home.rs` 已验证写法。

```rust
// ====== 文件: src/client/ui/pages/<模块名>.rs ======
use bevy::prelude::*;

/// 标记组件
#[derive(Component)] struct <页面名>根;

/// 按钮标记组件（按需定义）
#[derive(Component)] struct <页面名>_<操作>按钮;

/// 进入页面：spawn 实体树
fn on_enter_<页面名>(
    mut commands: Commands,
    会话: Res<会话数据>,
    mut <页面名>数据: ResMut<<页面名>数据>,
    字体句柄: Res<字体句柄>,
) {
    let 字体 = 字体句柄.默认.clone();
    commands
        .spawn((
            <页面名>根,
            Node {
                width: Val::Percent(100.0), height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(DEEP_SPACE),
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new("标题"),
                TextFont { font: 字体.clone(), font_size: FONT_H1, ..default() },
                TextColor(TEXT_PRIMARY),
            ));
            // 1. 标题区（含返回按钮 + 标题文本）
            // 2. 内容区（含滚动容器）
            // 3. 操作区（含确认/取消等按钮）
            /* 页面特定内容 */
        });
}

/// 退出页面：despawn 所有实体（0.18 推荐写法）
fn on_exit_<页面名>(mut commands: Commands, q: Query<Entity, With<<页面名>根>>) {
    for e in &q { commands.entity(e).despawn_descendants().despawn(); }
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

> v4.2：链路结构与 v4.1 一致；`网络消息轮询` 在 `PreUpdate`、`处理登录成功` 在 `Update`、`OnEnter/OnExit` 在 `StateTransition`（位于 PreUpdate 与 Update 之间）——时序保证不变。`src/client/ui/mod.rs` 的 `网络桥接系统` 已按此实现。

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
          网络事件::登录成功 { 会话令牌, .. } => {
              会话数据.会话令牌 = Some(会话令牌);
              会话数据.登录状态 = 登录状态::已登录;
              todo_events.send(登录成功事件);   // 不直接改 State，通过 Event 解耦
          }
          网络事件::登录失败 { 原因 } => { 登录页面数据.登录状态 = 登录状态::未登录; 登录页面数据.错误消息 = Some(原因); }
          网络事件::连接失败 { 原因 } | 连接超时 => { /* 同上 */ }
          // ... 其他事件
      }
  }
      │
      ▼
【System: 处理登录成功】 (Update 阶段)
  fn 处理登录成功(mut events: EventReader<登录成功事件>, mut next_page: ResMut<NextState<UiPage>>) {
      for _ in events.read() { next_page.set(UiPage::主页); }
  }
      │
      ▼
【Bevy State 机器】 (StateTransition，位于 PreUpdate 与 Update 之间)
  UiPage 从 登录页 → 主页
  → on_exit(UiPage::登录页): despawn_descendants().despawn()
  → on_enter(UiPage::主页): spawn 主页实体树
```

**关键时序保证**:
1. `网络消息轮询` 在 `PreUpdate`，`处理登录成功` 在 `Update`，`OnEnter/OnExit` 在 `StateTransition`——同一帧内自然串行
2. 网络事件写 Resource，UI System 读 Resource —— 纯 ECS，无竞态
3. State 切换不直接写在网络轮询中——通过 Event 解耦，保证逻辑清晰

### 4.4 转场动画实现（0.18.1 校准，⚠️ 部分待验证）

Bevy State 切换是瞬时的（`on_exit` 立即 despawn）。新方案：

```
方案: 两阶段转场
  1. 触发页面切换时 → spawn "转场遮罩" 实体（全屏黑色 Node，透明度 0→1，bevy_tweening 300ms）
  2. 动画完成回调 → 执行 State 切换（next_page.set(...)）
  3. 新页面 on_enter → 新页面实体 spawn 时透明度 0→1（淡入，300ms）

实现（⚠️ bevy_tweening 0.15.0 的动画组件为 TweenAnim，v4.1 的 Animator 已更正）:
  fn 触发转场(目标页面: UiPage, mut commands: Commands, mut next_page: ResMut<NextState<UiPage>>) {
      let transition_entity = commands.spawn((
          Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
          BackgroundColor(Color::BLACK.with_alpha(0.0)),
          ZIndex::Global(1000),
          转场遮罩,
          TweenAnim::new(Tween::new(            // ⚠️ 组件名与构造方式待最终编译验证
              EaseFunction::CubicInOut,
              Duration::from_millis(300),
              转场 { opacity: 1.0 },            // 需实现 Lens<转场数据>
          )),
      )).id();
      // 动画完成后通过 callback 切 State（TweenCompleted 事件，⚠️ 待验证）
  }
```

> **待验证项**：`TweenAnim` 组件的公开构造 API（源码中 `Tween::new(ease_method, duration, lens)` 已核实存在；`TweenAnim` 为 `#[derive(Component)]` 组件但构造细节需以 crates.io 文档为准）。实现前请查 `bevy_tweening 0.15.0` 官方示例。

### 4.5 标记组件清单（完整）

| 分类 | 组件 | 用途 |
|------|------|------|
| **页面根**（11个） | `登录页根`~`战斗中根` + `注册页根` + `搜索页根` | on_exit despawn 查询 |
| **弹窗根**（5个） | `昵称弹窗根`、`初始生灵弹窗根`、`调整技巧弹窗根`、`战斗结束弹窗根`、`挑战邀请弹窗根` | 弹窗 despawn 查询（昵称/初始生灵/挑战邀请为全局 overlay，根带全屏 Node——无 Node 根整树不渲染，v5.0 架构教训） |
| **egui 输入区**（8 处 Area / 7 个输入锚点） | `邮箱输入区域`（登录/注册各 1）、`密码输入区域`（登录/注册各 1）、`确认密码输入区域`（注册）、`昵称输入区域`（弹窗）、`搜索输入区域`（搜索页）、`记住登录` checkbox 锚点（登录） | egui 位置锚定（`overlay_common.rs` 同源函数，分辨率铁律） |
| **眼睛按钮**（3个） | `眼睛按钮(眼睛类型)` + `眼睛睁眼图标`/`眼睛闭眼图标` | 密码可见切换——bevy_ui Node（`overlay_common.rs::spawn_眼睛按钮`，30×32 Absolute right0 + FocusPolicy::Block）；睁眼=圆环+瞳孔 / 闭眼=圆环+瞳孔+45°斜线（`UiTransform::from_rotation(Rot2)`）；egui 密码 TextEdit 只留输入层（宽=输入框宽-30） |
| **数据组件** | `按钮数据`（含 `按钮样式`，v4.3 扁平化新增）、`HP条数据`、`损伤徽章数据`、`入场动画`、`生灵卡片`、`玩家搜索结果行`、`携行队伍栏位`、`探索地图格子`、`实况序列行` | System 驱动写入，驱动 UI 渲染；~~`发光脉冲`~~ 已废弃（v4.3 移除：扁平化无脉冲），~~`霓虹按钮`~~ → `按钮样式` |
| **按钮标记**（30+个） | `登录按钮`、`注册按钮`、`捕获生灵按钮`、`提交出招按钮`、`放弃战斗按钮`、`昵称确认按钮`、`接受挑战按钮`、`拒绝挑战按钮`等 | 按钮交互 System 的 Query 过滤器 |

每页面平均 3-6 个按钮标记组件，总计约 60+ 标记组件。全部在 `src/client/ui/components.rs` 中统一定义。

### 4.6 滚动容器（0.18.1 校准 — Overflow API 已核实）

Bevy 0.18.1 的 Overflow API（`bevy_ui-0.18.1/src/ui_node.rs` 已核实存在 `Overflow` 与 `OverflowAxis`）：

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

### 5.1 ~~霓虹发光 UiMaterial~~ ⚠️ 已废弃（v4.3 移除）→ 扁平化视觉（无 shader）

> **v4.3 变更**：本方案已废弃（用户决策：霓虹 → 明日方舟扁平化）。全部组件改用 `BackgroundColor` + `Border`/`BorderColor` + `BorderRadius` 扁平写法，详见 `docs/design/ak-flat-ui-spec.md` §2；`neon_border.wgsl`、`霓虹材质`、`霓虹材质Plugin`、`时间同步系统` 移除（或移入 `assets/ui/shaders/_deprecated/` 留档）。**以下代码仅作决策历史保留，不得再作为新代码依据。**

不依赖 `bevy_bloom` 做 UI 辉光（UI Camera 非 HDR）。通过 `UiMaterial` trait 自定义 WGSL fragment shader，在节点边缘外侧计算距离并做 alpha 渐变。

```rust
// ====== CPU 侧: src/client/ui/shaders/mod.rs（已验证，0.18.1） ======
use bevy::prelude::*;
use bevy::render::render_resource::*;

#[derive(AsBindGroup, Asset, TypePath, Debug, Clone)]
pub struct 霓虹材质 {
    #[uniform(0)]
    pub 辉光颜色: LinearRgba,
    #[uniform(0)]
    pub radius: f32,
    #[uniform(0)]
    pub opacity: f32,
    #[uniform(0)]
    pub time_offset: f32,
    #[uniform(0)]
    pub pulse_freq: f32,
    #[uniform(0)]
    pub time: f32,
}

impl UiMaterial for 霓虹材质 {
    fn vertex_shader() -> ShaderRef {
        // 复用 Bevy 内置 UI 顶点着色器
        ShaderRef::Default
    }
    fn fragment_shader() -> ShaderRef {
        "ui/shaders/neon_border.wgsl".into()
    }
}
```

> v4.2 修正：v4.1 的 `#[derive(Clone, UiOdr)]` + `type Data = 霓虹材质` 是旧 API，已替换为实际代码的 `AsBindGroup + Asset + TypePath` 派生 + `#[uniform(0)]` 字段（0.18.1 已验证）。

```wgsl
// ====== GPU 侧: assets/ui/shaders/neon_border.wgsl（已存在，实际路径） ======

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) world_position: vec3<f32>,
    @location(1) uv: vec2<f32>,
};

// 绑定组布局由 AsBindGroup 自动生成（所有 #[uniform(0)] 字段合并进一个 uniform buffer）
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

**使用**（已在 `home.rs` 验证）:
```rust
let 材质 = materials.add(霓虹材质 { 辉光颜色: NEON_CYAN_LINEAR, radius: 0.12, opacity: 0.85, time_offset: 0.0, pulse_freq: 2.0, time: 0.0 });
commands.spawn((Button, MaterialNode(材质), Node { /* ... */ }, BorderRadius::all(Val::Px(8.0))));
```

**脉冲同步 System**（已在 `shaders/mod.rs` 验证）:
```rust
fn 时间同步系统(time: Res<Time<Real>>, mut materials: ResMut<Assets<霓虹材质>>) {
    let t = time.elapsed_secs();
    for (_id, material) in materials.iter_mut() { material.time = t; }
}
```

### 5.2 bevy_bloom — 仅用于世界 3D Camera（⚠️ 待验证）

- UI 不使用 bloom（UI Camera 非 HDR）
- 世界 3D Camera（战斗/探索页）可选启用 bloom 做战斗粒子特效辉光

```rust
// 战斗页 3D Camera
commands.spawn((Camera3d::default(), Camera { hdr: true, ..default() }, BloomSettings::default()));
// 常规 UI Camera（0.18.1：Camera2d 为单元结构体，无需括号）
commands.spawn(Camera2d);
```

> v4.2 修正：`Camera2d::default()` → `Camera2d`（单元结构体，已在 `mod.rs` 的 `初始化相机` 验证）。
> **待验证**：`BloomSettings` 在 bevy 0.18.1 的路径与是否仍随 `default-features` 附带；bevy_bloom 0.18 兼容版本需确认。

### 5.3 egui 保留范围与 bevy_ui 混排

| 职责 | 实现 | 理由 |
|------|------|------|
| 面板/卡片/列表/布局 | bevy_ui | flexbox 布局强于 egui |
| 按钮 + hover/press | bevy_ui Button + Interaction | 原生 Interaction 组件 |
| ~~霓虹发光/脉冲~~（v4.3 移除） | ~~bevy_ui UiMaterial~~ | 扁平化：按钮/边框用 bevy_ui Node+Border（`docs/design/ak-flat-ui-spec.md` §2） |
| 进度条 (HP条) | bevy_ui Node 宽度动态调整 | GPU 加速 |
| 损伤徽章 | bevy_ui Node + Text + BackgroundColor | 文字（"轻:1"/"危:3"）+ 底色（橙/深红）三通道辨识，无需 shader |
| Toast 通知 | bevy_ui Entity + tweening | 独立生命周期 |
| Modal 遮罩弹窗 | bevy_ui 遮罩实体 + 弹出实体 | ZIndex 层级管理 |
| **文本输入框** | **egui overlay** | IME/光标/选区/复制粘贴（**登录/注册/昵称/搜索 均已实现（Phase 5）**；设置页编辑未做，见下） |
| **密码输入** | **egui overlay** | 同上 + 掩码（**登录/注册 均已实现**；掩码切换由 bevy_ui 眼睛按钮承载，egui 只留 TextEdit 输入层） |
| **显示密码切换** | **bevy_ui 眼睛按钮** | **v5.0 新增**：密码框锚点内 Absolute right0 30×32 + `FocusPolicy::Block` 的 bevy_ui Node（`overlay_common.rs::spawn_眼睛按钮`）；睁眼=圆环+瞳孔 / 闭眼=圆环+瞳孔+45°斜线（`UiTransform::from_rotation(Rot2)`）；egui 密码 TextEdit 只占左段（`desired_width = 输入框宽 - 30`）——「egui 只作输入层」架构原则（登录/注册页共用） |
| **egui overlay 锚点** | **随窗口尺寸动态计算** | **铁律（2026-08-13）**：不得固定像素锚定导致 resize 错位；锚点与 bevy_ui **同源函数**（`overlay_common.rs::卡片尺寸`/`居中卡片锚点`/`内容区输入框宽`，登录页为落地范例），`Area::constrain(false)` 允许溢出负坐标，两图层始终对齐（登录/注册/昵称/搜索均复用 `overlay_common.rs`，src/client/ui/pages/） |

> **v5.0 egui 保留范围定稿（2026-08-17）**：egui 共 **8 处 Area**、7 个 TextEdit 输入锚点 + 1 个 checkbox（登录页记住登录）——登录 3（邮箱/密码/记住登录）、注册 3（邮箱/密码/确认密码）、昵称 1、搜索 1。显示密码切换（登录 1 + 注册 2 = 3 个）为 bevy_ui 眼睛按钮，**不再占用 egui**。设置页（服务器地址/自动连接）为 **bevy_ui 只读展示**，编辑未实现（原 Phase 5 内容，现不在已交付范围）。

> ⚠️ **版本风险（重要）**：`bevy_egui 0.33` 明确依赖 bevy 0.15（动画增强计划 G2 已记录）。将 bevy 升到 0.18 后，**bevy_egui 必须同步升级**（0.34+），否则 `client` feature 无法编译。升级前需确认：① bevy_egui 0.34+ 是否存在；② 其对应 egui 版本；③ `EguiContexts`/`bevy_asset_id_to_egui_tex_id` 等 API 是否变化。若找不到兼容版本，备选方案：egui 独立于 bevy 运行（不经 bevy_egui 桥接），仅在每帧绘制时与 bevy 交换输入事件——实现成本较高，**待验证后决策**。

**egui 与 bevy_ui 位置对齐**:

```rust
// ⚠️ 铁律（2026-08-13）：egui 锚点必须随窗口尺寸动态计算，不得固定像素锚定。
// 登录页范例（src/client/ui/pages/login.rs）：`登录页_锚点(窗口.width(), 窗口.height())`
// 与 bevy_ui 卡片同源 `登录页_卡片尺寸`（bevy flexbox 居中 = (窗口-卡片)/2，不 clamp 到 0），
// egui 用 `Area::constrain(false)` 保持同一溢出行为，窗口 resize 后两图层不错位。
fn 登录页_egui_输入框(mut ctx: EguiContexts, 登录输入数据: Res<登录输入数据>, q_window: Query<&Window, With<PrimaryWindow>>) {
    let Ok(窗口) = q_window.single() else { return; };
    let (内容横坐标, 邮箱输入框纵坐标, 密码输入框纵坐标, 记住登录纵坐标, 输入框宽) =
        登录页_锚点(窗口.width(), 窗口.height());
    egui::Area::new(egui::Id::new("登录页_邮箱输入框"))
        .constrain(false)
        .fixed_pos(egui::pos2(内容横坐标, 邮箱输入框纵坐标))
        .show(ctx.ctx_mut(), |ui| {
            ui.add(egui::TextEdit::singleline(&mut 登录输入数据.邮箱)
                .desired_width(输入框宽).frame(false));
            // ...
        });
}
```

> **铁律（2026-08-13）**: egui 锚点必须随窗口尺寸动态计算（bevy_ui 与 egui **同源函数**），不得固定像素锚定——窗口 resize 后两图层仍对齐不错位。egui 坐标空间 = bevy 窗口逻辑像素（bevy_egui 以 scale_factor 作 pixels_per_point，DPI 由 bevy_egui 处理，**勿手动乘 DPI**）。设计依据 `docs/design/ak-flat-ui-spec.md` §6；登录页为落地范例。

### 5.4 Tweening 动画（0.18.1 校准 — bevy_tweening 0.15.0）

```rust
// HP条平滑动画（纯 Bevy，无需 tweening）
fn hp条_动画系统(mut q_hp: Query<(&mut Node, &HP条数据), With<HP条标记>>, time: Res<Time>) {
    for (mut node, data) in &mut q_hp {
        let 目标比例 = data.当前值 as f32 / data.最大值 as f32;
        let 当前比例 = node.width.match_单位();
        let 新比例 = lerp(当前比例, 目标比例, time.delta_seconds() * 3.0);
        node.width = Val::Percent(新比例 * 100.0);
    }
}

// Toast 滑入/淡出动画（bevy_tweening 0.15.0，⚠️ 组件名/构造以最终编译为准）
commands.spawn((
    ToastEntity,
    Node { /* 初始位置在屏幕外 */ ..default() },
    TweenAnim::new(Tween::new(
        EaseFunction::CubicOut,
        Duration::from_millis(500),
        位置 { y: 0.0 },  // 目标位置，需实现 Lens
    )),
));
```

> v4.2 修正：动画组件由 `Animator` → `TweenAnim`（bevy_tweening 0.15.0 源码已核实 `Tween::new(ease_method, cycle_duration, lens)` 签名存在、组件为 `TweenAnim`）。**待验证**：`TweenAnim::new` 公开构造与 `TweeningPlugin` 注册方式（`app.add_plugins(TweeningPlugin)` 已在 `plugin.rs` 确认导出）。

### 5.5 战斗界面特殊处理

> **v5.0 状态**：本节的「旧实现（egui）」为迁移前历史；「新实现（bevy_ui）」已落地于 `pages/battle.rs` + `widgets/hp_bar.rs`（HP 条 Node.width 百分比 + `Hp条数据` 驱动 + bevy_tweening 补间）。伤害数字/实况序列播放/转场遮罩**已由 `ui/animation.rs` 激活**（注册于 mod.rs，见动画增强计划 v3.1）；battle_anim.rs 已删除，P3 屏幕震动为扩展路径。

战斗页最大的迁移难点——当前依赖 egui `ctx.animate_value_with_time` 做 HP 平滑、`ctx.request_repaint()` 做序列帧播放、`layer_painter` 做伤害数字。

| 功能 | 旧实现（egui） | 新实现（bevy_ui） |
|------|--------------|-----------------|
| HP 条平滑动画 | `ctx.animate_value_with_time(id, target)` | System 手动插值 `lerp(当前, 目标, dt*速度)` |
| 实况序列播放 | `动画状态.尝试推进帧()` + `request_repaint()` | System `Time` 驱动帧索引推进，写 `实况序列行` 组件 |
| 伤害数字 | `layer_painter` 手绘 | `Text` Entity + tweening 上浮动画 |
| 损伤徽章 | egui 形状 | `Node` + `Text` + `BackgroundColor`（"轻:1"/"危:3" 文字 + 橙/深红底，三通道辨识，v4.3 扁平化） |

**HP 条插值 System 详细设计**（`time.elapsed_secs()` 在 0.18.1 为 `Time` 方法，已验证）:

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
        for (entity, mut hp_data, mut node, mut bg) in &mut q_hp {
            let 目标值 = /* 动画状态.目标我方hp or 目标敌方hp */;
            hp_data.当前值 = lerp(hp_data.当前值, 目标值, time.delta_seconds() * 5.0);
            let 比例 = hp_data.当前值 / hp_data.最大值;
            node.width = Val::Percent(比例 * 100.0);

            // 低血量：静态深红（v4.3 扁平化，不做闪烁；闪烁在无辉光下辨识差且有光敏风险）
            if 比例 < 0.3 {
                *bg = BackgroundColor(DANGER_FILL);
            }
        }
    }
}
```

---

## 六、迁移策略（5 Phase 路线图）

### 6.1 实施原则

1. **单轨唯一客户端**: 旧 egui UI（`gui.rs`）已删除（2026-08-16 用户拍板），`new-ui` 唯一客户端——`客户端启动()` 唯一入口直接转入 `启动新UI()`，无 feature 分支切换
2. **逐页迁移**: 完成一页、测试一页、交付一页（Phase 1-5 已全部完成）
3. **不变更网络层**: `network_task.rs` 和 `GUI指令`/`网络事件` 枚举保持不变（v4.4：仅 T9-7 追加 `查询进行中对局` 指令/事件；`指令发送失败` 回传通道为 P0 原生修复新增；Phase 5 追加 注册/设置昵称/选择初始生灵/搜索玩家/发起挑战/响应挑战 的桥接臂）
4. **战斗动画引擎**: ~~保留 `battle_anim.rs`~~（v4.4 已否一次，改用 `resources.rs` 独立占位 `动画状态`）——**v5.0 最终裁决：`battle_anim.rs` 已删除**，P1 能力由 `ui/animation.rs` 承接（伤害数字产出/生命周期/实况播放/转场遮罩），HP 插值由 `widgets/hp_bar.rs`（bevy_tweening）承载；P3 屏幕震动扩展路径 = `ui/animation.rs` 新增震动组件/系统（算法参考 git 历史 battle_anim.rs）。见 `okf/客户端/动画增强计划.md` v3.1。

### 6.2 时间线

| 阶段 | 内容 | 时间（v4.3 压缩） | 状态（v4.4） |
|------|------|------|--------|
| **Phase 1**: 基础设施 | theme.rs（深灰中性系扁平色板）+ 扁平按钮 demo + 标记组件定义（`按钮样式`）+ App 注册骨架 + 页面切换系统 + 网络桥接 | **1-1.5 周**（原 2-3 周） | ✅ 已完成 |
| **Phase 2**: 展示页 | 主页 + 个人中心 + 设置页（纯信息展示，交互简单） | 1-1.5 周（原 1.5-2 周） | ✅ 已完成 |
| **登录衔接（前置）** | 登录页 egui overlay（邮箱/密码输入 + 登录按钮） | 当前 Sprint（Phase 2 后即做；2026-08-13 前置依赖修正，T6-2 已实现） | ✅ 已完成（T6-0 自动登录 / T6-4 错误消息 bevy_ui / T6-5/T6-6 分辨率铁律） |
| **Phase 3**: 列表/详情页 | 生灵列表 + 生灵详情 + 携行队伍管理 + PVE + 搜索（滚动 + 表单 + 调整弹窗） | 2-2.5 周（原 2.5-3.5 周） | ✅ 已完成（3a 生灵列表/详情/队伍 T7-1；3b PVE 挑战 T8-1；玩家搜索 Phase 5 完成） |
| **Phase 4**: 战斗+探索 | 战斗中（HP条/徽章/状态栏/实况序列/伤害数字，扁平化写法）+ 星域探索（地图格子 + 方向按钮） | 2.5-3.5 周（原 3-4 周） | ⏸ 部分完成：**战斗中页（B1）✅ 已完成**（T9-1/T9-5/T9-6 + P0 原生修复）；**星域探索（B2）⏸ 暂缓/后期重做** |
| **Phase 5**: 注册+收尾（原"登录+注册+收尾"，登录已前置） | egui 文本输入 overlay（注册页/昵称/搜索）+ 旧代码清理 + 性能验收 + 测试迁移 | 2-2.5 周（原 2-3 周） | ✅ **已完成（2026-08-17）**：注册/昵称/搜索/初始生灵/挑战邀请 overlay + 眼睛按钮 + 登录保存配置 + gui.rs/battle_anim.rs 删除 + new-ui 唯一客户端 |
| **合计** | | **约 9-12 周**（原 11-15.5 周；v4.3 依据文策渊 T2-2 评估，Phase 1 1-1.5 周；含约 0.5 周缓冲，具体以排期为准） | **主体已全部落地**（Phase 1-5 + 登录衔接 + 战斗中页 B1）；剩余 B2 星域探索暂缓 |

> **2026-08-13 前置依赖修正（T6-3）**: 登录页 egui overlay 从 Phase 5 前置到当前 Sprint（Phase 2 后即做，T6-2 已实现）——原 Phase 5 内容"egui 文本输入 overlay"改为仅含注册页/昵称/搜索，登录不再占用 Phase 5 工期；登录工作量计入当前 Sprint，总工期估算不变（约 9-12 周）。
>
> **v4.3 压缩依据**: 文策渊 T2-2 评估——扁平化移除霓虹 shader/材质/脉冲系统后，Phase 1 不再需要 shader 调参与材质管线，基础设施工作量显著下降；各阶段区间为估计值，实际以主理人排期为准。

### 6.3 Phase 衔接

```
Phase 1 ──→ Phase 2 ──→ Phase 3 ──→ Phase 4 ──→ Phase 5（✅ 全部完成）
  │             │            │            │            │
  │  唯一入口：main.rs → 启动新UI()（无 feature 分支，gui.rs 已删）
  │
  └── 新增依赖 + theme.rs + App 框架 (main.rs 改动 <20 行)
```

> **当前进度（v5.0 更新）**：`src/client/ui/` 已完整落地 mod.rs（App 注册 + 网络桥接 + 初始化相机 + Toast 根 + 自动登录 + 窗口关闭处理 + 退出终止网络任务）、theme.rs、components.rs、resources.rs、animation.rs、pages/（11 页 + 全局弹窗 overlay）、widgets/（button/hp_bar/info_card/injury_badge/modal/toast）。**v4.4 起可编译运行，v5.0 起为唯一客户端**（`cargo build` 通过；default features 下 11 页 + 弹窗可用）。`assets/ui/shaders/neon_border.wgsl` 已废弃（扁平化移除，可移入 `_deprecated/` 留档）。

---

## 七、分工：AI 负责 vs 人类负责

| AI 负责 | 人类负责 |
|---------|---------|
| 所有页面 `on_enter`/`on_exit`/`update` System 的 Rust 代码生成 | 扁平化视觉验收（对比度、状态辨识、圆角/描边参数主观校准，依据 ak-flat-ui-spec.md §5） |
| 组件定义、Resource 定义、State 定义 | 最终 UI 视觉验收 |
| System 注册、调度配置 | bevy_bloom 参数调整（仅世界相机） |
| egui/bevy_ui 坐标对齐调参 | 战斗中 HP 条插值速度的主观感觉校准 |
| boilerplate 代码（一个页面说 "和登录页结构一样" 时 AI 批量生成） | 文本输入框 IME 兼容性测试 |
| **bevy 0.18 API 适配与编译修复** | **bevy_egui 0.34 兼容性决策（升级 or 独立 egui）** |

---

## 八、风险与缓解

| # | 风险 | 概率 | 影响 | 缓解措施 |
|---|------|------|------|---------|
| 1 | 战斗中 HP 条动画性能不达标 | 低（v4.3 已缓解） | 高 | 扁平化后 HP 条即 `Node.width` 百分比方案（无逐像素 shader），实体数更少；仍保留性能预算（战斗页实体数 <200） |
| 2 | bevy_ui 滚动列表不流畅 | 中 | 中 | `ScrollPosition` 已验证可用；如不流畅可用 `Visibility` toggle 替代虚拟滚动 |
| 3 | egui/bevy_ui 坐标对齐问题 | 中 | 低 | 仅 8 个 egui Area（登录3/注册3/昵称1/搜索1），全部 full-width 同源锚点（`overlay_common.rs`），对齐容错大；显示密码切换为 bevy_ui 眼睛按钮（`desired_width = 输入框宽-30` 避免覆盖） |
| 4 | **Bevy 版本不一致（0.15 直接依赖 vs 0.18 传递依赖）** | ~~高~~ 已消除 | 高 | **v4.2 新增**：统一 Cargo.toml 直接依赖到 0.18（diff 见构建环境.md §5.2）；升级 bevy_egui；工具链修复后立即做首次真实编译（**已落地**：0.18.1 / bevy_egui 0.39.1 / egui 0.33.3） |
| 5 | **bevy_egui 0.33 与 bevy 0.18 不兼容** | ~~高~~ 已消除 | 高 | **v4.2 新增**：升级 bevy_egui 至兼容版本；备选独立 egui 方案（待验证）（**已落地**：bevy_egui 0.39 配套 0.18） |
| 6 | 开发周期超预期 | 低（v5.0） | 中 | 逐页交付；~~旧 egui 一直可用~~ → **v5.0：gui.rs 已删、无回退，风险已消除** |
| 7 | `客户端应用` ~3000行改不动 | — | — | 这是重构动机而非风险——**v5.0 已随 gui.rs 删除解决** |
| 8 | UI 实体数膨胀 | 低 | 低 | 战斗中约100-150 Entity，总 App <800 Entity，远低于 Bevy 性能瓶颈 |
| 9 | **0.18 API 未覆盖点（bevy_bloom / tweening / SubStates）** | 中 | 中 | **v4.2 新增**：文档标注「待验证」，实现前查 crates.io 最新示例 |

---

## 九、Bevy UI 开发约法

### 9.1 布局规则

1. **百分比 > 固定 px**。`Val::Percent` 自适应窗口缩放，优于 `Val::Px(固定值)`。
2. **flexbox 天然居中**。主轴 `justify_content: JustifyContent::Center`，交叉轴 `align_items: AlignItems::Center`。
3. **Grid 做平铺列表**。`Display::Grid` + `GridTemplateColumns`/`GridTemplateRows` 适合生灵卡片网格。

> **铁律（2026-08-13）**: 所有 UI（bevy_ui 与 egui overlay）不得固定像素锚定导致 resize 错位；布局用比例/相对定位（`Val::Percent`/`Val::Px` 配合 min/max 收缩），egui 锚点随窗口尺寸动态计算（bevy_ui 与 egui 同源函数）。详见 `docs/design/ak-flat-ui-spec.md` §6。

### 9.2 颜色格式（0.18.1 校准 — 对照 theme.rs 已验证）

```
Bevy 0.18.1 UI:
  BackgroundColor(Color::srgb(r, g, b))     // sRGB 编码（const 可用）
  TextColor(Color::srgb(r, g, b))            // 同上
  UiMaterial uniform:
    LinearRgba::new(r, g, b, a)              // 线性空间（shader 用，AsBindGroup）

主题色（src/client/ui/theme.rs，v4.3 已替换为深灰中性系，详见 docs/design/ak-flat-ui-spec.md §1）:

⚠️ 已废弃（v4.3 移除）旧霓虹色板（仅历史参考，不得再使用）:
  DEEP_SPACE    → Color::srgb(0.04, 0.06, 0.12)   （废弃）
  SURFACE       → Color::srgb(0.08, 0.12, 0.20)   （废弃）
  SURFACE_HIGH  → Color::srgb(0.12, 0.18, 0.28)   （废弃）
  OVERLAY       → Color::srgb(0.16, 0.24, 0.36)   （废弃）
  NEON_CYAN     → Color::srgb(0.0, 0.8, 1.0)      （废弃）
  NEON_BLUE     → Color::srgb(0.2, 0.4, 1.0)      （废弃）
  NEON_PINK     → Color::srgb(1.0, 0.2, 0.6)      （废弃）
  NEON_*_LINEAR → LinearRgba::new(...)（uniform 用，废弃）

当前色板（v4.3，深灰中性系）:
  BG_BASE       → Color::srgb(0.06, 0.06, 0.07)   // 页面主背景
  SURFACE       → Color::srgb(0.11, 0.11, 0.12)   // 面板/卡片/弹窗底
  SURFACE_HIGH  → Color::srgb(0.16, 0.16, 0.18)   // 浮层/输入框底/hover
  OVERLAY       → Color::srgb(0.21, 0.21, 0.24)   // 弹窗面板/高亮浮层
  BORDER        → Color::srgb(0.28, 0.28, 0.31)   // 分隔线/装饰
  BORDER_HIGH   → Color::srgb(0.42, 0.42, 0.46)   // 交互组件边界（AA 1.4.11）
  ACCENT        → Color::srgb(0.42, 0.58, 0.72)   // 钢蓝灰主强调（选中/克制/我方）
  ACCENT_ALT    → Color::srgb(0.76, 0.62, 0.38)   // 暖金副强调（高亮/稀有度）
  WHITE_BTN     → Color::srgb(0.92, 0.92, 0.92)   // 主按钮底白
  SUCCESS       → Color::srgb(0.45, 0.62, 0.48)   // 我方/成功（偏蓝绿）
  DANGER        → Color::srgb(0.78, 0.36, 0.32)   // 敌方/危险/免疫
  DANGER_FILL   → Color::srgb(0.55, 0.18, 0.16)   // 深红底（徽章/低血）
  WARNING       → Color::srgb(0.78, 0.56, 0.32)   // 警示/轻症
  NEUTRAL       → Color::srgb(0.60, 0.60, 0.62)   // 普通/中性
  TEXT_PRIMARY  → Color::srgb(0.88, 0.88, 0.88)
  TEXT_SECONDARY→ Color::srgb(0.62, 0.62, 0.64)
  TEXT_DISABLED → Color::srgb(0.38, 0.38, 0.40)
  TEXT_DARK     → Color::srgb(0.08, 0.08, 0.09)   // 浅色底文字
  TEXT_ON_DANGER→ Color::srgb(0.95, 0.95, 0.95)
  HP_TRACK      → Color::srgb(0.15, 0.15, 0.17)
  属相色        → [Color; 13]（低饱和，顺序=属相顺序，见 ak-flat-ui-spec.md §1.3）
```

### 9.3 文本字体加载（0.18.1 校准 — 对照 mod.rs 已验证）

```rust
// 构建期同步加载，放入 Assets<Font>，句柄存 Resource
let 字体数据: &[u8] = include_bytes!("../../../fonts/HarmonyOS_SansSC_Semibold.ttf");
let 字体 = Font::try_from_bytes(字体数据.to_vec()).expect("无法解析嵌入字体");
let handle = app.world_mut().resource_mut::<Assets<Font>>().add(字体);
app.insert_resource(字体句柄 { 默认: handle });
// 使用：
// TextFont { font: 句柄, font_size: 36.0, ..default() }
```

### 9.4 UI 图片（⚠️ ImageNode 待编译验证）

```rust
// 生灵头像/属相图标等图片资源
let icon = asset_server.load("texture/xxx.png");
commands.spawn((ImageNode::new(icon), Node { width: Val::Px(64.0), height: Val::Px(64.0), ..default() }));
```

> 0.18.1 中 `ImageNode` 组件存在（bevy_ui widget/image.rs），具体字段以编译为准。

---

## 十、里程碑与可自动化验证检查点

### 10.1 Phase 1 验证

| # | 操作序列 | 预期结果 | 可自动化? |
|---|---------|---------|----------|
| 1.1 | `cargo build`（默认 features：server+client+tls+new-ui） | 编译通过（唯一客户端） | ✅ CI |
| 1.2 | ~~启动 App，无 `new-ui` feature~~ | **v5.0 删除**（gui.rs 已删，无旧 egui 路径） | — |
| 1.3 | 启动 App（默认 features） | 新扁平 UI 可用（无辉光/无脉冲，深灰中性底），**11 页 + 昵称弹窗**可 State 切换 | ⚠️ 手动 |

> ⚠️ v4.2 前置条件：1.1 之前必须先修复构建环境（`docs/architecture/构建环境.md`）并统一 bevy 版本到 0.18。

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

### 10.5 Phase 5 验证（v5.0：已全部通过/落地）

| # | 操作序列 | 预期结果 | 可自动化? |
|---|---------|---------|----------|
| 5.1 | ~~登录页输入邮箱 → 粘贴 (Ctrl+V) → 删除 (Ctrl+A + Backspace)~~ | IME/粘贴/选区正常 | ⚠️ 手动（**已随登录衔接前置修正提前验证，2026-08-13，见 §10.6**） |
| 5.2 | 网络断开后 → 自动回到登录页 | 复位全状态 + 回登录页（gui.rs 已删，无旧路径） | ✅ 集成测试 |
| 5.3 | `cargo test` 通过 | 所有 proptest + 集成测试通过 | ✅ CI |
| 5.4 | 登录页/注册页：点击密码框眼睛按钮 → 掩码切换 | 睁眼=圆环+瞳孔 / 闭眼=圆环+瞳孔+45°斜线；点击后 egui TextEdit 下一帧切换 password(true/false)；图标同帧回写（v5.0 眼睛按钮） | ✅ 集成测试 |
| 5.5 | 注册成功 → 回登录页预填邮箱/密码 | 注册页清空、登录页预填，Toast「注册成功·请登录新账号」（网络桥接 `注册成功` 分支） | ✅ 集成测试 |
| 5.6 | 新账号登录成功（昵称为空）→ 昵称弹窗强制弹出 | 登录成功 + 用户信息昵称空 → 强制设置（无「稍后」）；预填「玩家{id}」；提交经 `common/validation.rs::校验昵称`（与 core.rs:983 同规则） | ✅ 集成测试 |
| 5.7 | 登录成功（已保存账号）→ 配置持久化 | `登录成功后保存配置`：去重/置顶/上限 10/截断；记住登录=保存密文、取消=仅邮箱清密码（用户拍板） | ✅ 单测 + 集成 |
| 5.8 | 玩家搜索页：输入关键词 → 搜索 → 结果行 → 发起挑战 | 提交式搜索 + 结果行 + 行内发起挑战；挑战已发出 Toast；接收方 30s 倒计时自关（服务端 60s 口径差异 P2） | ✅ 集成测试 |
| 5.9 | 旧代码清理验收 | `gui.rs`/`battle_anim.rs` 已删除；`登录状态` 迁移 `src/client/mod.rs`；`校验昵称` 提取 `src/common/validation.rs`；new-ui 唯一客户端编译通过 | ✅ rg + cargo build |

### 10.6 登录衔接（前置）验证（2026-08-13 新增）

> 登录页 egui overlay 已前置到当前 Sprint（T6-2 已实现）；原 §10.5 的 5.1（登录输入框 IME/粘贴/选区）已提前验证，本节补充登录链路完整验证。

| # | 操作序列 | 预期结果 | 可自动化? |
|---|---------|---------|----------|
| 6.1 | 登录页输入邮箱/密码 → 点击登录按钮 | 输入框可见、密码掩码正常；点击后发送登录指令，无 panic | ✅ 集成测试 |
| 6.2 | 登录成功 → 自动切到主页 | UiPage 登录页 → 主页，主页实体树正常渲染 | ✅ 集成测试 |
| 6.3 | 登录失败（错误密码）→ 错误消息显示 | 错误消息展示，停留登录页可重试 | ✅ 集成测试 |

---

## 十一、目录结构（v5.0：标注已实现 vs 计划）

```
src/client/
├── audio.rs                        # ✅ 已实现：fundsp 音频（SfxEvent/BgmEvent/音频播放系统）
├── fonts.rs                        # ✅ 已实现：字体嵌入（HarmonyOS Sans SC）
├── network_task.rs                 # ✅ 已实现：网络任务（已连接循环/熔断/重连/健康检查/查询进行中对局）
├── ui/                             # ✅ 新 UI（唯一客户端；main.rs 在 client 特性下直调 启动新UI，无 feature 分支）
│   ├── mod.rs                      # ✅ App 注册 + 网络桥接（PreUpdate）+ 初始化相机 + Toast 根 + 自动登录 + 窗口关闭处理 + 退出终止网络任务 + 登录成功后保存配置 + 眼睛按钮系统注册
│   ├── theme.rs                    # ✅ 深灰中性扁平色板/字号/间距/尺寸（明日方舟风）
│   ├── components.rs               # ✅ 标记组件定义（11 页根 + 弹窗根 + 眼睛按钮 + 交互按钮 + 战斗/PVE/列表/详情/队伍 标记）
│   ├── resources.rs                # ✅ Resource 定义（网络通道/会话数据/PVE状态/PVE数据/战斗中数据/动画状态/注册页面数据/昵称弹窗数据/搜索数据/初始生灵弹窗数据/挑战邀请数据/缓存）
│   ├── animation.rs                # ✅ 动画（伤害数字产出/生命周期/实况播放/转场遮罩——承接 battle_anim.rs P1 能力）
│   ├── pages/
│   │   ├── mod.rs                  # ✅ 页面模块 + System re-export
│   │   ├── login.rs                # ✅ 登录页（bevy_ui 卡片 + egui 邮箱/密码/记住登录 overlay + 密码框眼睛按钮 + 分辨率铁律 T6-5/T6-6）
│   │   ├── home.rs                 # ✅ 主页（入口 + 用户信息 + PVE 状态栏 + 重连按钮 T9-7）
│   │   ├── profile.rs              # ✅ 个人中心（昵称/注册时间/用户ID + 退出登录）
│   │   ├── settings.rs             # ✅ 设置页（服务器地址/自动连接只读展示，无 egui 依赖）
│   │   ├── creatures.rs            # ✅ 生灵列表（滚动容器 + 行点击进详情）
│   │   ├── creature_detail.rs      # ✅ 生灵详情（属性/技巧/克制/损伤 + 调整技巧弹窗）
│   │   ├── team.rs                 # ✅ 携行队伍管理（勾选 + 保存/移除）
│   │   ├── pve_challenge.rs        # ✅ PVE 挑战页（难度/规模/参战三级交互 + 预检 + 超时兜底 + 首发排序）
│   │   ├── battle.rs               # ✅ 战斗中页（双方在场卡 + HP 条 + 出招面板 + 三分支操作区 + 结束视图）
│   │   ├── register.rs             # ✅ 注册页（bevy_ui 卡片 + egui 3 TextEdit + 密码/确认密码眼睛按钮）
│   │   ├── player_search.rs        # ✅ 玩家搜索页（提交式搜索 + 结果行 + 行内发起挑战 + egui 搜索框）
│   │   ├── nickname.rs             # ✅ 昵称弹窗（全局 overlay，登录成功且昵称为空强制设置，无「稍后」）
│   │   ├── initial_creature.rs     # ✅ 初始生灵弹窗（全局 overlay，新账号 onboarding）
│   │   ├── challenge_invite.rs     # ✅ 挑战邀请弹窗（全局 overlay，接收方 30s 倒计时自关）
│   │   ├── overlay_common.rs       # ✅ Phase 5 共享锚点/卡片尺寸（分辨率铁律同源函数）+ 密码框眼睛按钮（bevy_ui Node，30×32 + FocusPolicy::Block）
│   │   └── exploration.rs          # ⏸ B2 暂缓（星域探索，地图格子）
│   ├── widgets/
│   │   ├── mod.rs                  # ✅
│   │   ├── button.rs               # ✅ 扁平按钮工厂（Node+Border+hover/press/禁用态）
│   │   ├── hp_bar.rs               # ✅ HP 条（Node.width 百分比 + Hp条数据/Hp条更新系统 + bevy_tweening 补间）
│   │   ├── info_card.rs            # ✅ 信息卡片
│   │   ├── injury_badge.rs         # ✅ 损伤徽章
│   │   ├── modal.rs                # ✅ Modal 弹窗（spawn_弹窗_内容；弹窗根须带全屏 Node）
│   │   └── toast.rs                # ✅ Toast（生命周期计时）
│   └── shaders/                    # ⚠️ v4.3 废弃：霓虹材质/时间同步 System 移除
└── mod.rs                          # ✅ 唯一客户端：pub mod ui（cfg client）+ 登录状态（pub enum，旧 gui.rs 迁移）+ pub use audio/fonts
```

> 补充：`src/common/validation.rs` = **校验昵称**（2026-08-16 旧 GUI 清理从 gui.rs 提取，客户端/服务端可复用；服务端 core.rs 规则同源但措辞不同未合并）；`src/common/config.rs` = 登录保存配置（`更新已保存账号` 去重/置顶/上限 10/截断）。

---

## 十二、版本漂移处置方案（Sprint 0 决策项）

> **v5.0 标注**：本节为历史处置记录（§12.1 选项 A 已执行完毕，见下方处置状态）；其中 2026-08-11 的「迁移工作量 ③ `client/gui.rs` 中 bevy_egui 调用点适配」已随 gui.rs 删除（2026-08-16）成为历史。
>
> ✅ **处置状态（2026-08-11）：已执行选项 A**（T1-1 落地，T1-2 回归验证）。
> 实际落地版本：`bevy = 0.18.1` / `bevy_egui = 0.39.1` / `egui = 0.33.3`（⚠️ **egui 最终为 0.33 而非本节下方原表格中的 0.34**——bevy_egui 0.39.1 只配套 egui 0.33，官方 CHANGELOG 核实）。
> 验证结果：`cargo build` 0 error；`cargo tree -i bevy@0.15.1` / `egui@0.34.3` 均为空；客户端 9 文件（audio/gui/ui 等）完成 Message/WindowResolution/BorderRadius/despawn_children 适配。

> **历史背景（已确认）**：`Cargo.toml:46` 声明 `bevy = "0.15"`，`Cargo.lock` 同时存在 bevy 0.15.1 与 0.18.1；commit `1d95330` 自述"通过修改 Cargo.lock 引入 0.18.1，保留 0.15.1 多版本并存"。依赖链：`semon → bevy 0.15.1`（直接）；`semon → bevy_tweening 0.15.0 → bevy 0.18.1`（传递）。
> **触发条件**：`src/client/ui/` 按 0.18 API 编写，但**当前未真正调用 bevy_tweening 的类型**（仅 `battle_anim.rs` 注释提及）——一旦按 §4.4/§5.4 开始写 tweening 动画，0.15.1 与 0.18.1 类型不匹配必然编译失败。
> **配套版本（已核实，bevy_egui 官方 CHANGELOG）**：bevy_egui **0.39.0（2026-01）起配套 Bevy 0.18**（0.38→egui 0.33；0.39 同步升级 egui）。

### 12.1 ✅ 选项 A：统一升级到 Bevy 0.18.x 配套版本（推荐 ✅ 已执行）

| 项 | 内容 | 实际落地（2026-08-11） |
|----|------|------|
| Cargo.toml 改动 | `bevy 0.15 → 0.18`；`bevy_egui 0.33 → 0.39`；`egui 0.31 → 0.34`（以 bevy_egui 0.39 实际要求为准）；`bevy_tweening 0.15` **保持不变**（已依赖 0.18.1） | ✅ `bevy 0.18` / `bevy_egui 0.39` / `egui 0.33`（⚠️ 0.34 → **0.33** 修正）；bevy_tweening 保持 0.15.0 |
| Cargo.lock | `cargo update` 自动重算，不手动改 | ✅ 已重算（Cargo.lock 双版本条目清除） |
| 对 tweening 动画计划 | ✅ 完全解锁：§4.4/§5.4 的 `TweenAnim`/`Tween` 直接可用 0.15.0 API，无版本障碍 | ✅ 无版本障碍 |
| 迁移工作量 | ① Cargo.toml 3 行；② `client/gui.rs` 中 bevy_egui 调用点适配（0.35 起 `EguiContext` 挂到 Camera 实体，需查 0.39 迁移说明）；③ `src/client/ui/` 无需大改（已按 0.18 写）；④ 工具链修复后全量编译验证 | ✅ 已落地：egui 引用统一为 `bevy_egui::egui::`（battle_anim/fonts/gui 3 文件）；`ctx_mut()` 增加 expect；Message 化（audio/gui/ui）等 9 文件适配；build 0 error |
| 风险 | bevy_egui 0.39 API 变化（`EguiContext`/`EguiPickingOrder` 等）需适配；egui 版本跳级（0.31→0.34）的 `gui.rs` 旧代码可能需小幅调整 | ✅ 风险已落地处理：egui 实际为 0.33（非 0.34），`gui.rs` 编译通过 |

### 12.2 选项 B：退回 Bevy 0.15 并改写 UI 代码（不推荐）

| 项 | 内容 |
|----|------|
| Cargo.toml 改动 | `bevy 0.15` 保持；`bevy_egui 0.33`/`egui 0.31` 保持；**`bevy_tweening` 降到兼容 0.15 的旧版本**（0.15.0 依赖 0.18，必须降级） |
| 对 tweening 动画计划 | 需按 0.15 生态的 bevy_tweening 旧 API（如 `Animator`）重写 §4.4/§5.4；且与 commit `1d95330` 既定的"升级 0.18.1"方向相悖 |
| 迁移工作量 | ① 新 UI 代码按 0.15 API 改写（Text/MaterialNode 等 API 在 0.15.1 同样存在，改写面可控）；② bevy_tweening 降级后动画代码重写；③ 后续升级仍要做一遍选项 A |
| 风险 | 开历史倒车；当前 0.18 方向的代码/文档/验证全部作废重来 |

### 12.3 选项 C：保持现状 + 标记风险（不推荐，阻塞开发）

| 项 | 内容 |
|----|------|
| Cargo.toml 改动 | 无（继续多版本并存） |
| 对 tweening 动画计划 | ❌ **阻塞**：§4.4/§5.4 的动画功能无法开发（类型不匹配必然编译失败）；后续任何依赖 0.18 独有 API 的 UI 代码都有编译风险 |
| 迁移工作量 | 零改动，但 Phase 1 之后的全部动画/转场工作被卡死；bevy_egui 0.33 与 bevy 0.15 配对虽可用，但 UI 主体已按 0.18 编写，属于"看起来能编译、一碰就炸" |

### 12.4 推荐结论

✅ **选项 A（已执行）**。理由：
1. 代码方向（`src/client/ui/`、本文档 v4.2、commit `1d95330`）已整体面向 0.18，A 是唯一不推翻既定方向的选择；
2. bevy_tweening 0.15.0 已配套 0.18.1，动画计划零阻碍；
3. bevy_egui 0.39 官方已发布（2026-01），配套版本明确，风险可控。

**✅ 执行记录（2026-08-11，T1-1 完成 + T1-2 回归）**：
1. ✅ 修复构建环境（`docs/architecture/构建环境.md`：PATH 冲突，`export PATH="/c/msys64/mingw64/bin:/c/msys64/usr/bin:$PATH"`）；
2. ✅ 更新 `Cargo.toml`（bevy 0.18 / bevy_egui 0.39 / egui 0.33 三行），lock 重算；
3. ✅ 全量 `cargo build` + `cargo test`，处理 bevy_egui 调用点适配（egui 引用统一为 `bevy_egui::egui::`）+ 事件 Message 化等 9 文件；
4. ⚠️ egui 文本输入 overlay 编译通过；新 UI 霓虹 demo 需图形环境人工验证（未执行）。

> ✅ 本方案已执行完毕；后续 egui 版本修正（0.34 → 0.33）已在 §12 头部与 §12.1 表格中标注。
