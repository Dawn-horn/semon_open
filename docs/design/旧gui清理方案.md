# 旧 GUI（src/client/gui.rs）清理方案 — 调研报告

> 状态：**调研完成，未实施清理**（等待用户拍板后另派实施任务）
> 作者：程基岩（工程）｜日期：2026-08-16｜分支：DH开发
> 范围：src/client/gui.rs 3028 行、src/client/battle_anim.rs 351 行，及其 feature 门控影响
> 关联文档：`docs/design/login-state-audit.md`、`docs/design/phase5-overlay规格.md`、`docs/design/ak-flat-ui-spec.md`

---

## 1. 结论速览（TL;DR）

| 项 | 结论 |
|---|---|
| 旧 gui.rs 在 **client+new-ui**（默认 feature）下 | 编译但仍保留，**运行时零执行**（`客户端启动` 首行即转发 `启动新UI` 并 return） |
| 旧 gui.rs 在 **client（无 new-ui）** 下 | 是唯一可用客户端（旧 egui 客户端），**可回退但已是 dead-end** |
| `登录状态` 枚举 | **必须保留**——新 UI 5 个文件依赖它，且目前定义在 gui.rs（耦合点） |
| battle_anim.rs | **新 UI 无实际引用**（ui/animation.rs 仅有注释提及思路），仅旧 gui.rs 使用 → 可随旧 gui 移除或标注死代码 |
| simple-easing 依赖 | 仅旧 gui.rs:1149 使用（伤害数字缓动），新 UI 未用 → 移除旧 gui 后可删依赖 |
| 待用户拍板 | ① 旧客户端（client 无 new-ui）是否保留回退？② 是否彻底删除 gui.rs/battle_anim.rs？③ `登录状态` 迁移位置 |

---

## 2. Feature 门控现状（src/client/mod.rs + Cargo.toml）

```toml
[features]
default = ["server", "client", "tls", "new-ui"]
client  = ["dep:bevy", "dep:bevy_egui", "dep:egui", "dep:fundsp", "dep:simple-easing"]
new-ui  = ["dep:bevy_tweening"]   # 注意：new-ui 不启用 client
```

```rust
// src/client/mod.rs
#[cfg(feature = "client")] mod gui;          // L1-2  旧 UI 全量编译
#[cfg(feature = "client")] mod battle_anim;  // L5-6
#[cfg(feature = "new-ui")]  pub mod ui;       // L9-10 新 UI
#[cfg(feature = "client")] pub use gui::{客户端应用, 客户端启动};   // L13-14
#[cfg(feature = "client")] pub use battle_anim::战斗动画状态;        // L17-18
```

**入口链**：`main.rs run_client/run_hybrid → 客户端启动(&配置)`；
`客户端启动`（gui.rs:929）内：
```rust
#[cfg(feature = "new-ui")]    { crate::client::ui::启动新UI(配置); return; }   // L930-934
#[cfg(not(feature = "new-ui"))] { ...旧 egui App 构建... }                      // L935-969
```

### Feature 组合矩阵

| 组合 | gui.rs | battle_anim.rs | ui/（新 UI） | 结果 |
|---|---|---|---|---|
| server only | 不编译 | 不编译 | 不编译 | 正常（服务器） |
| client（无 new-ui） | **编译+运行（旧客户端）** | 编译+使用 | 不编译 | 旧 egui 客户端可用 |
| client + new-ui（默认） | 编译、**运行时死代码** | 编译、**运行时死代码** | 编译+运行 | 新 UI 生效；旧代码是纯负担 |
| new-ui only（无 client） | 不编译 | 不编译 | **编译失败** ⚠️ | 见 §4.1 耦合问题 |

---

## 3. 可移除清单（new-ui 下无引用的旧代码）

> 判定标准：在 `client + new-ui` 组合下，运行时不被任何路径调用，且新 UI（src/client/ui/**）无 import 引用。

### 3.1 整文件可移除

| 文件 | 行数 | 理由 |
|---|---|---|
| `src/client/battle_anim.rs` | 351 | 唯一使用者是 gui.rs（战斗动画状态/转场类型/转场状态）；新 UI 动画由 `src/client/ui/animation.rs` 独立承载，ui/animation.rs 仅注释提到「复用 battle_anim 思路」，**无真实 import**。`pub use battle_anim::战斗动画状态`（mod.rs:18）无其他消费者。 |

### 3.2 gui.rs 内部可移除（随 gui.rs 删除或 `cfg(not(new-ui))` 门控）

| 段 | 位置 | 说明 |
|---|---|---|
| `客户端应用` struct 全量字段 | L26-119 | 旧 UI 状态容器；新 UI 用 Resource 体系（会话数据/登录输入数据/PVE状态 等） |
| `页面类型` enum | L129-143 | 旧 UI 内部私有枚举 |
| `校验昵称` | L145-164 | 旧昵称弹窗校验；新 UI 昵称弹窗（Phase 5）若需同规则应**先提取到 common** |
| `格式化时间戳` | L166-175 | 旧 UI 展示用 |
| `加载技巧缓存` / `加载生灵名称缓存` | L178-259 | 新 UI 已有同职责实现：resources.rs `加载技巧缓存`/`加载生灵模板缓存`（不同模块同名词，无冲突） |
| `impl 客户端应用`（新建/获取生灵名称/轮询网络消息/尝试登录/退出登录） | L261-912 | 旧 UI 逻辑 |
| `Default for 客户端应用` | L914-918 | 同上 |
| `客户端启动` 的 `#[cfg(not(feature = "new-ui"))]` 分支 | L935-969 | 旧 egui App 构建（该分支不编译时造成 gui.rs 顶部 unused import 警告，见 §4.2） |
| `加载字体系统`（Bevy system） | L972-977 | 新 UI 用 `ui::加载egui字体系统`（同为 fonts.rs 封装） |
| `ui更新系统` | L984-1253 | 旧 UI 每帧渲染主循环（菜单栏/中央面板/昵称弹窗/初始生灵弹窗/伤害数字绘制） |
| **14 个渲染函数** | L1256-2445 | 渲染登录页/主页/个人中心/设置页/注册页面/生灵列表页/生灵详情页/携行队伍管理页/星域探索页/PVE挑战页/玩家搜索页/战斗主界面/战斗结束弹窗/挑战邀请弹窗 |
| `探索方向按钮` helper | L2017-2029 | 渲染星域探索页内部 helper |
| gui.rs `#[cfg(test)] mod tests` | L2523-3028 | 26 项 test/proptest，见 §5.2 迁移评估 |

### 3.3 依赖可移除（随旧 gui 删除）

| 依赖 | 位置 | 说明 |
|---|---|---|
| `simple-easing`（Cargo.toml client feature） | 仅 gui.rs:1149 | 伤害数字上浮缓动；新 UI 用 bevy_tweening，无此依赖 |

---

## 4. 保留清单（新 UI 仍在使用，**不得误删**）

| 文件/符号 | 新 UI 引用点 | 说明 |
|---|---|---|
| `登录状态` enum（gui.rs:121-127） | ui/mod.rs:10, ui/resources.rs:1, ui/pages/login.rs:5, ui/pages/pve_challenge.rs:3, ui/pages/profile.rs:3 | **目前定义在 gui.rs** → 清理 gui.rs 前必须先迁移（§4.1） |
| `fonts.rs` / `加载自定义字体` | gui.rs:976 + ui/mod.rs:305-307 | 新旧两套都调，egui 中文字体加载 |
| `audio.rs`（SfxEvent/BgmEvent/SfxId/BgmId/音频播放系统） | gui.rs:965-967 + ui/mod.rs:267-273 | 新旧共用 |
| `network_task.rs`（GUI指令/网络事件/运行网络任务/熔断器） | gui.rs + ui/mod.rs + main.rs | 网络层，与 UI 无关，必留 |
| `common/config.rs` | 新旧共用 | 配置/加密；Phase 5 任务 A 新增 `更新已保存账号` 也在此 |

### 4.1 ⚠️ 关键耦合：`登录状态` 定义在 gui.rs，新 UI 依赖它

- ui/ 5 个文件 `use crate::client::gui::登录状态;`
- gui 模块 gate 在 `client`，而 `new-ui` feature **不含** `client`
- ⇒ **静态推导**：`--no-default-features --features new-ui` 必然编译失败（ui 找不到 gui::登录状态）
  （待验证：可用 `cargo check --no-default-features --features new-ui` 实测确认；结论不影响清理方向）
- **清理前置步骤**：把 `登录状态` 从 gui.rs 迁出。候选位置：
  - `client/mod.rs`（推荐）：`client` feature 下新旧 UI 都可见；`ui/` 的 import 改为 `crate::client::登录状态`
  - `client/ui/mod.rs`：仅 new-ui 可见——若旧客户端（client 无 new-ui）保留，则不可行
  - `common/`（如 types.rs）：跨 server/client 可见，但 UI 域概念放 common 略重
- 迁移后 `ui/` 不再依赖 gui.rs，`new-ui` 与 `client` 解耦（new-ui 仍依赖 bevy/bevy_egui/egui/fundsp 等具体依赖，但不再依赖旧 gui 源码）

### 4.2 现有告警即死代码证据

`cargo check --all-targets`（默认 features）已报 4 条 gui.rs unused import 警告：
`Backends/RenderPlugin/WgpuSettings/PresentMode/EguiPlugin`（gui.rs:4-8）——
原因正是 `#[cfg(not(feature = "new-ui"))]` 分支未编译，这些 import 只服务于旧分支。
→ 这是「旧 gui 在 new-ui 下无意义」的编译器级证据。

---

## 5. 测试资产评估

### 5.1 gui.rs tests（L2523-3028）26 项

| 测试组 | 价值 | 迁移建议 |
|---|---|---|
| 熔断器测试（test_circuit_breaker_initial_state / blocks_during_cooldown / prop_failure_counter / prop_circuit_breaker_open / prop_half_open_transitions / prop_circuit_breaker_config） | 高（测 network_task 的熔断器，与 UI 无关） | **迁往 network_task.rs tests**（network_task 已有 test 模块 L980） |
| 退出登录导航/按钮禁用（test_logout_navigates_to_login / test_login_button_disabled_while_loading / prop_logout_clears_state） | 中（旧 UI 语义） | 旧客户端删除则随删；若保留旧客户端则保留 |
| 账号下拉/邮箱变更（prop_combobox_entry_completeness / prop_password_account_display_marker / prop_select_account_state_consistency / prop_email_change_clears_password_and_checkbox / test_no_accounts_uses_plain_text_edit） | 中（旧 egui 登录页交互） | 旧客户端删除则随删 |
| 昵称校验（prop_昵称校验_合法字符串通过 / prop_昵称校验_非法首末字符拒绝） | **高**（Phase 5 昵称弹窗会复用同规则） | **提取 `校验昵称` 到 common 并保留测试** |
| 时间戳格式化（prop_时间戳格式化_正值符合格式 / prop_时间戳格式化_零值返回未知） | 低 | 随删或随函数迁移 |
| 技巧选择列表增删一致性（prop_技巧选择列表增删一致性） | 中 | 若新 UI 调整技巧弹窗有同逻辑可迁移；否则随删 |

### 5.2 config.rs 已有测试

登录保存相关属性测试已存在且通过：
`prop_multi_account_serialization_roundtrip`、`prop_config_persistence_roundtrip`、
`prop_clear_saved_password_when_not_remembered`、`prop_missing_saved_accounts_defaults_to_empty`。
**Phase 5 任务 A 新增**：`更新已保存账号`（去重置顶/上限）+ 4 项单测、ui/mod.rs `计算登录后保存账号` + 4 项单测——均已通过。

---

## 6. 建议方案（三选一，待拍板）

### 方案 A：保守「门控 + 解耦」（推荐作为中间态，风险最低）
1. 迁移 `登录状态` 到 `client/mod.rs`（解除 new-ui→gui 耦合，顺带修复 new-ui-only 编译失败）
2. gui.rs 整个旧实现加 `#[cfg(not(feature = "new-ui"))]` 门控（旧客户端回退仍在，new-ui 下不再编译旧代码 → 消 4 条 unused import 警告、省编译时间）
3. battle_anim.rs 标注「死代码（仅旧 gui 使用）」注释，暂不删（保留回退）
4. 保留 simple-easing 依赖

### 方案 B：彻底移除（需用户拍板「放弃旧 egui 客户端回退」）
1. 同 A-1 迁移 `登录状态`
2. 迁移高价值测试（熔断器→network_task；校验昵称→common 若 Phase 5 需要）
3. 删除 `gui.rs`、`battle_anim.rs`；mod.rs 移除对应 re-export（客户端应用/客户端启动/战斗动画状态）
4. `main.rs`：run_client/run_hybrid 直接调用 `client::ui::启动新UI`（new-ui 成为客户端必需 feature）
5. Cargo.toml：client feature 去掉 `dep:simple-easing`；建议 client feature 改为包含 `new-ui`（或文档声明 client 必配 new-ui）
6. **后果**：client（无 new-ui）将无可用客户端 UI——需确认无回退需求

### 方案 C：折中「彻底移除 + 薄入口」
- 同 B 删除旧 gui，但保留 `客户端启动` 作为薄转发（恒调 `启动新UI`），main.rs 改动最小；
- `登录状态` 迁移到 `client/mod.rs`；client feature 隐含 new-ui（`client = [..., "new-ui"]`）避免非法组合。

**工程建议**：先做 A（低成本、立刻消警告、解除耦合），是否推进 B/C 由用户按「旧客户端是否还有验收/对照价值」拍板。

---

## 7. 移除顺序与验证步骤（方案 B 示例，每步独立可回退）

> 每步执行后：`cargo check --all-targets`（独立 CARGO_TARGET_DIR 见项目约定）+ 相关 `cargo test --lib <filter>`。
> ⚠️ 用户约束：禁 `cargo build`、禁全量 `cargo test`。

| 步骤 | 动作 | 验证 |
|---|---|---|
| 0 | 基线：当前默认 features 全绿 | `cargo check --all-targets` 通过（仅预存警告） |
| 1 | 迁移 `登录状态` → `client/mod.rs`；改 ui/* 5 处 import；gui.rs 引用改 `use crate::client::登录状态` | check 绿；`cargo test --lib client::ui::tests` 绿 |
| 2 | 迁移熔断器测试 → network_task.rs tests；提取 `校验昵称`→common（若 Phase 5 需要）+ 迁测试 | `cargo test --lib client::network_task` 绿 |
| 3 | **（用户拍板 B/C 后）** 删除 gui.rs、battle_anim.rs；mod.rs 移除 re-export；main.rs 直调 启动新UI（或 C 的薄入口） | check 绿（应同时消 4 条 unused import 警告） |
| 4 | Cargo.toml：client 去 `dep:simple-easing`；client 隐含 new-ui | `cargo check --no-default-features --features client` 绿（此时即新 UI 客户端） |
| 5 | 组合回归：default / client / server | 三组 `cargo check` 绿 + 关键单测过滤跑 |

---

## 8. 待拍板项（回传 team-lead / 用户）

1. **旧 egui 客户端（client 无 new-ui）是否保留回退？**
   - 保留 → 方案 A（门控 + 解耦），不删旧代码
   - 不保留 → 方案 B（彻底删）或 C（薄入口）
2. **battle_anim.rs 处置**：新 UI 无引用，随旧 gui 删除（B/C）或标注死代码（A）
3. **`登录状态` 迁移位置**：建议 `client/mod.rs`（新旧 UI 均可见且不污染 common）
4. **Phase 5 昵称弹窗是否复用旧 `校验昵称` 规则**：若要复用，须在删除前提取到 common（文策渊 overlay 规格可确认）
5. **new-ui-only 编译失败**（§4.1）是否在本轮顺手修复（迁移 登录状态 即修复）——建议是

---

## 9. 附带信息：Phase 5 任务 A 关联

本次调研同时完成「登录成功保存配置」实现（与清理无冲突，均在 common/config.rs + ui/mod.rs）：
- config.rs 新增 `保存账号上限 = 10` + 纯函数 `更新已保存账号`（去重/置顶/截断）+ 4 单测
- ui/mod.rs 新增 `计算登录后保存账号` / `登录成功后保存配置`，在 `网络事件::登录成功` 分支调用（失败静默降级）+ 4 单测
- 全部 `cargo check --all-targets` 通过；`cargo test --lib common::config::tests::更新账号`、`cargo test --lib client::ui::tests::登录保存` 均绿
