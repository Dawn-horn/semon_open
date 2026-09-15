# Semon 客户端 UI 扁平化视觉规范（明日方舟风格）

> **文档性质**: 设计规范（不直接改代码）
> **版本**: v1.0（2026-08-11）
> **2026-08-13 补充**: 新增 §6「分辨率与比例支持」（项目铁律）——所有 UI 不得固定像素锚定导致 resize 错位；egui 锚点随窗口尺寸动态计算（bevy_ui 与 egui 同源函数）。
> **状态**: 待主理人审批
> **依据**: 用户反馈「UI 风格可以模仿明日方舟的扁平化，现在的太闪了」；Bevy 新 UI 重构计划 v4.2；`src/client/ui/theme.rs`、`pages/home.rs`、`components.rs`、`shaders/mod.rs`、`assets/ui/shaders/neon_border.wgsl` 现状；玩法设计 `属相克制矩阵.md`、`损伤状态.md`
> **适用范围**: 客户端 Bevy UI（`src/client/ui/`，`new-ui` feature 下 12 页面 + 5 弹窗 + 6 组件）
> **关联文档**: `okf/客户端/Bevy新UI重构计划.md`（建议修订为 v4.3，见 §4）

---

## 0. 设计原则（视觉锚点）

| # | 原则 | 明日方舟参考依据 | 对现有霓虹的替代 |
|---|------|----------------|----------------|
| 1 | **中性底，无蓝紫科技感** | 终端/主界面为近黑深灰，面板为中性灰 | 替换 `DEEP_SPACE` 深蓝黑 → 纯中性深灰 |
| 2 | **低饱和强调，克制使用** | 强调色为钢蓝灰/暖金，饱和度低、面积小 | 替换三霓虹高饱和色 → 1-2 个低饱和强调色 |
| 3 | **硬边卡片，1px 描边** | 卡片/按钮均带可见硬边框，圆角 2-4px 近乎直角 | 替换辉光描边 → 纯色 1px `Border` |
| 4 | **清晰信息层级** | 文字层级用明度差而非发光 | 替换辉光层级 → 明度 + 字号 + 分隔线 |
| 5 | **无辉光、无大面积渐变、无脉冲** | 状态变化靠颜色/描边/文字，不动画呼吸 | 移除 `neon_border.wgsl` 与 `发光脉冲` |
| 6 | **极简线稿图标** | 图标为单色线稿（低饱和），不做立体/发光 | 图标资源统一线稿风格（本项目后期） |

> **宇宙探索主题适配**: 「宇宙感」从**背景**承接（全屏静态星图 `ImageNode` + 中性深灰 `BG_BASE` 叠加），**不**从 UI 面板的辉光承接。面板/卡片一律中性灰——这正是明日方舟"背景是主题插画、UI 是中性终端"的做法。

---

## 1. 色彩令牌替换方案（theme.rs 完整替换色板）

### 1.1 替换总览

| 现有令牌 | 现状值（srgb） | 替换令牌 | 新值（srgb） | 用途 |
|---------|---------------|---------|-------------|------|
| `DEEP_SPACE` | (0.04, 0.06, 0.12) | `BG_BASE` | (0.06, 0.06, 0.07) | 页面主背景，纯中性近黑灰 |
| — | — | `BG_STARFIELD` | (0.03, 0.04, 0.08) | 可选：全屏沉浸背景（配静态星图），UI 面板不直接用 |
| `SURFACE` | (0.08, 0.12, 0.20) | `SURFACE` | (0.11, 0.11, 0.12) | 面板/卡片/弹窗底 |
| `SURFACE_HIGH` | (0.12, 0.18, 0.28) | `SURFACE_HIGH` | (0.16, 0.16, 0.18) | 浮层/输入框底/hover 底 |
| `OVERLAY` | (0.16, 0.24, 0.36) | `OVERLAY` | (0.21, 0.21, 0.24) | 弹窗面板/高亮浮层；遮罩用 `BG_BASE.with_alpha(0.6)` |
| `NEON_CYAN` | (0.0, 0.8, 1.0) | `ACCENT` | (0.42, 0.58, 0.72) | 主强调：选中/焦点/链接/克制优势（钢蓝灰） |
| `NEON_BLUE` | (0.2, 0.4, 1.0) | `ACCENT_ALT` | (0.76, 0.62, 0.38) | 副强调：高亮/稀有度/次级 CTA（暖金） |
| `NEON_PINK` | (1.0, 0.2, 0.6) | — | — | **删除**（装饰性第三强调色，扁平化不需要） |
| `NEON_*_LINEAR` | 线性空间 uniform | — | — | **删除**（shader 移除后无 uniform 消费方） |
| `TEXT_PRIMARY` | (0.9, 0.95, 1.0) | `TEXT_PRIMARY` | (0.88, 0.88, 0.88) | 主文字（米白灰，明日方舟主文字） |

### 1.2 新增令牌

**描边（1px 边框）**

| 令牌 | 值（srgb） | 用途 |
|------|-----------|------|
| `BORDER` | (0.28, 0.28, 0.31) | 内容分隔线/弱装饰（对比 ~1.9:1，不用于交互边界） |
| `BORDER_HIGH` | (0.42, 0.42, 0.46) | **交互组件边界**（按钮/卡片/输入框，对 SURFACE 对比 3.2:1，满足 WCAG 1.4.11） |

**语义色（阵营/状态，非装饰强调）**

| 令牌 | 值（srgb） | 语义 | 说明 |
|------|-----------|------|------|
| `SUCCESS` | (0.45, 0.62, 0.48) | 我方/成功/治疗 | 偏蓝绿的苔绿，红绿盲下与敌方红不易混淆 |
| `DANGER` | (0.78, 0.36, 0.32) | 敌方/危险/免疫 | 低饱和红棕，作文字/描边（对 BG_BASE 4.6:1） |
| `DANGER_FILL` | (0.55, 0.18, 0.16) | 深红底（徽章/低血） | 配 `TEXT_ON_DANGER` 白字（7.4:1） |
| `WARNING` | (0.78, 0.56, 0.32) | 警示/抵抗/轻症 | 低饱和橙，配 `TEXT_DARK` 深字（6.5:1） |
| `NEUTRAL` | (0.60, 0.60, 0.62) | 普通/无属相 | 中性灰 |

**文本**

| 令牌 | 值（srgb） | 用途 |
|------|-----------|------|
| `TEXT_PRIMARY` | (0.88, 0.88, 0.88) | 主文字（对 BG_BASE 14.5:1，AAA） |
| `TEXT_SECONDARY` | (0.62, 0.62, 0.64) | 次文字/说明（对 BG_BASE 7.2:1，AA） |
| `TEXT_DISABLED` | (0.38, 0.38, 0.40) | 禁用文字（WCAG 对禁用态组件豁免 AA，见 §5.2） |
| `TEXT_DARK` | (0.08, 0.08, 0.09) | 浅色底文字（白按钮/橙徽章） |
| `TEXT_ON_DANGER` | (0.95, 0.95, 0.95) | 深红底徽章白字（≈TEXT_PRIMARY，可复用） |

**HP 条**

| 令牌 | 值（srgb） | 用途 |
|------|-----------|------|
| `HP_TRACK` | (0.15, 0.15, 0.17) | HP 条轨道底 |

**圆角（明日方舟近乎直角）**

| 令牌 | 值 | 用途 |
|------|----|------|
| `BUTTON_RADIUS` | **2.0**（原 8.0） | 按钮 |
| `CARD_RADIUS` | 4.0 | 卡片/弹窗 |
| `BADGE_RADIUS` | 2.0 | 徽章/输入框 |

### 1.3 完整 theme.rs 替换代码（可直接落地）

```rust
use bevy::prelude::*;

// ═══════════════════════════════════════════
// 色彩（Color::srgb 编码，用于 Bevy UI 组件）
// 深灰中性系 · 明日方舟扁平化（v1.0）
// ═══════════════════════════════════════════
// ── 背景层级 ──
pub const BG_BASE: Color = Color::srgb(0.06, 0.06, 0.07);        // 页面主背景（纯中性近黑灰）
pub const BG_STARFIELD: Color = Color::srgb(0.03, 0.04, 0.08);   // 可选：全屏沉浸背景（配静态星图）
pub const SURFACE: Color = Color::srgb(0.11, 0.11, 0.12);        // 面板/卡片/弹窗底
pub const SURFACE_HIGH: Color = Color::srgb(0.16, 0.16, 0.18);   // 浮层/输入框底/hover 底
pub const OVERLAY: Color = Color::srgb(0.21, 0.21, 0.24);        // 弹窗面板/高亮浮层

// ── 描边 ──
pub const BORDER: Color = Color::srgb(0.28, 0.28, 0.31);         // 分隔线/弱装饰
pub const BORDER_HIGH: Color = Color::srgb(0.42, 0.42, 0.46);    // 交互组件边界（AA 1.4.11）

// ── 强调（低饱和，替代霓虹三色）──
pub const ACCENT: Color = Color::srgb(0.42, 0.58, 0.72);         // 钢蓝灰：选中/焦点/克制/我方主强调
pub const ACCENT_ALT: Color = Color::srgb(0.76, 0.62, 0.38);     // 暖金：高亮/稀有度/次级 CTA
pub const WHITE_BTN: Color = Color::srgb(0.92, 0.92, 0.92);      // 主按钮底白
pub const WHITE_BTN_HOVER: Color = Color::srgb(0.95, 0.95, 0.95);
pub const WHITE_BTN_PRESS: Color = Color::srgb(0.84, 0.84, 0.84);

// ── 语义色（敌方/我方/状态）──
pub const SUCCESS: Color = Color::srgb(0.45, 0.62, 0.48);        // 我方/成功（偏蓝绿）
pub const DANGER: Color = Color::srgb(0.78, 0.36, 0.32);         // 敌方/危险/免疫（红棕，文字用）
pub const DANGER_FILL: Color = Color::srgb(0.55, 0.18, 0.16);    // 深红底（徽章/低血）
pub const WARNING: Color = Color::srgb(0.78, 0.56, 0.32);        // 警示/抵抗/轻症（橙，配深字）
pub const NEUTRAL: Color = Color::srgb(0.60, 0.60, 0.62);        // 普通/中性

// ── 文本 ──
pub const TEXT_PRIMARY: Color = Color::srgb(0.88, 0.88, 0.88);
pub const TEXT_SECONDARY: Color = Color::srgb(0.62, 0.62, 0.64);
pub const TEXT_DISABLED: Color = Color::srgb(0.38, 0.38, 0.40);
pub const TEXT_DARK: Color = Color::srgb(0.08, 0.08, 0.09);
pub const TEXT_ON_DANGER: Color = Color::srgb(0.95, 0.95, 0.95);

// ── HP 条 ──
pub const HP_TRACK: Color = Color::srgb(0.15, 0.15, 0.17);

// ── 属相色（13 属相，低饱和，辅助标识；主信息 = 文字）──
// 顺序与 `属相克制矩阵.md` 的 `属相顺序` 一致：水木火土金气雷冰蛊岩毒斗普
pub const 属相色: [Color; 13] = [
    Color::srgb(0.30, 0.45, 0.65), // 0 水（深蓝）
    Color::srgb(0.32, 0.50, 0.38), // 1 木（墨绿）
    Color::srgb(0.68, 0.38, 0.26), // 2 火（砖红，偏橙）
    Color::srgb(0.55, 0.45, 0.30), // 3 土（土黄）
    Color::srgb(0.62, 0.56, 0.40), // 4 金（冷金）
    Color::srgb(0.45, 0.55, 0.55), // 5 气（灰青）
    Color::srgb(0.42, 0.42, 0.68), // 6 雷（靛蓝）
    Color::srgb(0.50, 0.64, 0.74), // 7 冰（冰蓝）
    Color::srgb(0.48, 0.36, 0.45), // 8 蛊（紫褐）
    Color::srgb(0.50, 0.46, 0.42), // 9 岩（岩灰）
    Color::srgb(0.40, 0.55, 0.28), // 10 毒（毒绿，偏黄）
    Color::srgb(0.62, 0.33, 0.28), // 11 斗（朱红，偏深）
    Color::srgb(0.62, 0.62, 0.62), // 12 普（中性灰）
];

// ═══════════════════════════════════════════
// 字号（不变）
// ═══════════════════════════════════════════
pub const FONT_H1: f32 = 36.0;
pub const FONT_H2: f32 = 24.0;
pub const FONT_H3: f32 = 18.0;
pub const FONT_BODY: f32 = 14.0;

// ═══════════════════════════════════════════
// 间距（8px 网格，不变）
// ═══════════════════════════════════════════
pub const SPACING_XS: f32 = 4.0;
pub const SPACING_SM: f32 = 8.0;
pub const SPACING_MD: f32 = 16.0;
pub const SPACING_LG: f32 = 24.0;
pub const SPACING_XL: f32 = 48.0;

// ═══════════════════════════════════════════
// 尺寸（圆角改为明日方舟式近直角）
// ═══════════════════════════════════════════
pub const BUTTON_WIDTH: f32 = 300.0;
pub const BUTTON_HEIGHT: f32 = 56.0;
pub const BUTTON_RADIUS: f32 = 2.0;
pub const CARD_RADIUS: f32 = 4.0;
pub const BADGE_RADIUS: f32 = 2.0;
```

> 迁移说明：`DEEP_SPACE` 更名为 `BG_BASE` 属**推荐**做法（名称不再携带"深空"语义，避免未来误用蓝黑色）。当前仅 3 个页面引用（`home.rs` 用 `DEEP_SPACE`、`mod.rs`/`pages` 模板用 `DEEP_SPACE`/`TEXT_PRIMARY`），重命名成本低。若为最小 diff 也可保留旧常量名仅改值，但**不推荐**（`DEEP_SPACE` 名会诱导后续页面重新引入蓝黑底）。

### 1.4 克制矩阵配色（4 档倍率）

| 倍率 | 语义 | 配色方案 | 说明 |
|------|------|---------|------|
| 2.0× | 克制 | `ACCENT` 蓝字/蓝底 | 主信息是"2.0×"数字，颜色仅辅助 |
| 1.0× | 普通 | `NEUTRAL` 灰 | — |
| 0.5× | 抵抗 | `WARNING` 橙 | 配 `TEXT_DARK` 深字 |
| 0.0× | 免疫 | `DANGER` 红 | 配斜杠或"免疫"文字标注 |

### 1.5 浅色变体（可选，仅用于结算/登录等强调页）

若个别页面（如战斗结算）需要明日方舟式**浅色底**，使用以下独立令牌（不混入主色板）：

| 令牌 | 值（srgb） | 用途 |
|------|-----------|------|
| `L_BG` | (0.86, 0.86, 0.85) | 浅背景 |
| `L_SURFACE` | (0.95, 0.95, 0.94) | 浅面板 |
| `L_BORDER` | (0.60, 0.60, 0.60) | 浅描边 |
| `L_TEXT_PRIMARY` | (0.12, 0.12, 0.13) | 浅底主文字 |
| `L_TEXT_SECONDARY` | (0.40, 0.40, 0.42) | 浅底次文字 |
| `L_ACCENT` | (0.30, 0.45, 0.60) | 浅底强调 |
| `L_DANGER` | (0.60, 0.25, 0.22) | 浅底危险 |
| `L_SUCCESS` | (0.30, 0.50, 0.35) | 浅底成功 |
| `L_WARNING` | (0.62, 0.42, 0.18) | 浅底警示 |

> **默认不启用**浅色变体；主视觉为深灰中性系（承接宇宙探索主题）。浅色变体须等 12 页面主色板落地后再评估。

---

## 2. 组件风格规范（扁平化写法）

通用实现说明：全部组件用 **Node + BackgroundColor + Border/BorderColor + BorderRadius** 即可，**不需要任何 shader**。Bevy 0.18 的 `Border`（`UiRect::all(Val::Px(1.0))`）+ `BorderColor`、`Outline` 均为内置（v4.2 §1 已核实），具体字段写法以程基岩编译为准。

### 2.1 按钮 Button

| 维度 | 霓虹写法（现状） | 扁平化写法（目标） |
|------|----------------|------------------|
| 常态 | `MaterialNode(霓虹材质)`，辉光描边 + 呼吸脉冲 | 主按钮：`WHITE_BTN` 白底 + `TEXT_DARK` 深字 + `BORDER_HIGH` 1px 边；次按钮：`SURFACE` 底 + `TEXT_PRIMARY` 字 + `BORDER` 边 |
| hover | 脉冲频率/透明度变化（无明确反馈） | 主按钮：`WHITE_BTN_HOVER` 微亮；次按钮：底变 `SURFACE_HIGH` + 边变 `BORDER_HIGH` |
| 按下 | 无（shader 不响应 Interaction） | 主按钮：`WHITE_BTN_PRESS` 变暗；次按钮：底变 `OVERLAY` |
| 禁用 | 无（仍发光） | 底 `SURFACE_HIGH` 降为 `srgb(0.13,0.13,0.15)` + 文字 `TEXT_DISABLED` + 边 `BORDER`；禁用态不注册交互（不挂 `Button` 或过滤 Interaction） |
| 圆角 | 8px | **2px**（近直角，明日方舟标志） |

实现（示意，`widgets/button.rs` 工厂）：

```rust
fn spawn_扁平按钮(
    parent: &mut ChildSpawnerCommands,
    文字: &str, 字体: &Handle<Font>, 样式: 按钮样式, 禁用: bool,
) {
    let (bg, bd, tc) = match 样式 {
        按钮样式::主按钮 => (WHITE_BTN, BORDER_HIGH, TEXT_DARK),
        按钮样式::次按钮 => (SURFACE, BORDER, TEXT_PRIMARY),
        按钮样式::危险 => (SURFACE, DANGER, DANGER),   // 描边+文字红，底仍灰
    };
    parent.spawn((
        Button,
        Node {
            width: Val::Px(BUTTON_WIDTH),
            height: Val::Px(BUTTON_HEIGHT),
            border: UiRect::all(Val::Px(1.0)),
            border_radius: BorderRadius::all(Val::Px(BUTTON_RADIUS)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(bg),
        BorderColor(bd),
        按钮数据 { 样式, 禁用 },
    )).with_children(|inner| {
        inner.spawn((
            Text::new(文字),
            TextFont { font: 字体.clone(), font_size: FONT_H3, ..default() },
            TextColor(tc),
        ));
    });
}
```

hover/press 由统一 System 驱动（`Query<(&Interaction, &按钮数据, &mut BackgroundColor, &mut BorderColor), Changed<Interaction>>`，按下/悬停变色；`禁用=true` 时跳过）。**禁用态用"明度差 + 文字灰"双通道**，不用灰度滤镜——灰度在色觉障碍下更难辨认，且明日方舟禁用态本身就是"变灰变暗"。

### 2.2 卡片 Card（生灵卡片/列表行/携行栏位）

| 维度 | 霓虹写法 | 扁平化写法 |
|------|---------|-----------|
| 常态 | 辉光边框 | `SURFACE` 底 + `BORDER` 1px + 圆角 4px |
| hover | 脉冲增强 | 底微亮 `SURFACE_HIGH` + 边 `BORDER_HIGH` |
| 选中 | 发光 | `BorderColor(ACCENT)` + 左侧 3px 竖强调条（子 Node，`ACCENT`）——明日方舟选中卡常用左缘强调条 |
| 分隔 | — | 卡内元素间用 1px `BORDER` 分隔线（`Node { height: Val::Px(1.0) }` + `BackgroundColor(BORDER)`），替代渐变/投影 |

实现要点：强调条用 3px 宽子节点实现，不依赖 shader；选中态至少两个通道（边框色 + 左缘条），色觉障碍可辨。

### 2.3 HP 条

| 维度 | 霓虹写法 | 扁平化写法 |
|------|---------|-----------|
| 结构 | 渐变 + 辉光 | 外层轨道 `HP_TRACK`（高 10px、圆角 2px）+ 内层 fill `Val::Percent(比例*100)` |
| 我方 | 蓝/青发光 | fill `SUCCESS`（偏蓝绿） |
| 敌方 | 粉/紫发光 | fill `DANGER` |
| 低血量（<30%） | 红色闪烁（v4.2 §5.5 现有逻辑） | fill 切换为 `DANGER_FILL` **静态纯色**，无闪烁；可用一次 0.3s 插值变色（不是循环脉冲） |
| 分段 | — | 可选：fill 内每 25% 处加 1px `BG_BASE` 竖线模拟明日方舟分段条 |
| 动画 | — | 保留 v4.2 §5.5 的 `lerp(当前, 目标, dt*速度)` 插值 System（这是动效，不是霓虹，保留） |

数值文本 `120/120` 是主信息通道，颜色是辅助。HP 条实现 = 外层 Node + 内层 Node，**无 shader**（v4.2 风险表 #1 的"Node.width 百分比方案"直接采用，天然低性能风险）。

### 2.4 损伤徽章 Injury Badge（轻症/重症）

| 维度 | 霓虹写法（v4.2 §5.5：shader 形状 + 脉搏跳动） | 扁平化写法 |
|------|---------------------------------------------|-----------|
| 轻症 | 发光 + 呼吸 | 底 `WARNING` 橙 + 字 `TEXT_DARK` 深色，文案"轻:1"（轻症名 + 计数） |
| 重症 | 红色脉冲 | 底 `DANGER_FILL` 深红 + 字 `TEXT_ON_DANGER` 白，文案"危:3" |
| 辨识通道 | 仅颜色/动画 | **三通道**：① 文字前缀（"轻"/"危"）+ 计数；② 底色红/橙；③ 可选线稿图标（ImageNode，后续资产） |
| 结构 | UiMaterial 形状 shader | `Node`（padding 4/8、圆角 2px）+ `BackgroundColor` + `Text` + `TextColor` |

> 无辉光下，重症辨识完全靠「深红底 + 白字 + 危:数字」——比霓虹时代更清晰。**不做**「红绿」之外的闪烁动画（癫痫/眩晕用户风险）。

### 2.5 弹窗 Modal

| 维度 | 霓虹写法 | 扁平化写法 |
|------|---------|-----------|
| 遮罩 | 深蓝半透明 | `BG_BASE.with_alpha(0.6)` 全屏 Node，`ZIndex::Global(1000)` |
| 面板 | 辉光边框 | `SURFACE` 底 + `BORDER` 1px + 圆角 4px + padding 24 |
| 标题 | 发光标题 | `TEXT_PRIMARY` H3 + 标题下 1px `BORDER` 分隔线 |
| 关闭 | — | 右上角"×"（Text 或线稿图标），hover 变 `ACCENT` |

Bevy 无 box-shadow；明日方舟弹窗本就少投影，用 1px 硬边 + 遮罩即可建立层级。

### 2.6 Toast

| 维度 | 霓虹写法 | 扁平化写法 |
|------|---------|-----------|
| 容器 | 辉光 | `SURFACE_HIGH` 底 + `BORDER` 1px + 圆角 4px |
| 语义条 | — | 左侧 3px 竖条：成功 `SUCCESS` / 失败 `DANGER` / 警示 `WARNING` / 信息 `ACCENT` |
| 文字 | 发光 | `TEXT_PRIMARY` 正文 + `TEXT_SECONDARY` 次要行 |
| 动画 | 辉光渐入 | **保留** bevy_tweening 滑入/淡出（位置/透明度动效，与扁平不冲突；v4.2 §5.4 方案不变） |

---

## 3. 霓虹 shader 处置建议

### 3.1 结论：**移除（弃用）**

| 决策 | 内容 |
|------|------|
| 处置 | 删除 `assets/ui/shaders/neon_border.wgsl` 的注册与消费；`src/client/ui/shaders/mod.rs` 中的 `霓虹材质`、`霓虹材质Plugin`、`时间同步系统` 整体移除 |
| 理由 1 | 用户反馈"太闪"——霓虹辉光 + 呼吸脉冲是直接诱因，扁平化后无消费场景 |
| 理由 2 | 扁平化所有组件用 Node/BgColor/Border 即可实现，像素 shader 无必要 |
| 理由 3 | UiMaterial 每元素一个材质句柄 + 每帧 uniform 同步（时间同步 System）有 CPU/内存/句柄管理成本；移除后 `mod.rs` 的 `add_plugins(shaders::霓虹材质Plugin)` 一并删除，编译面缩小 |
| 理由 4 | 若未来世界 3D 战斗需要粒子辉光，走 `bevy_bloom`（仅世界相机，v4.2 §5.2 保留），与 UI 无关 |

### 3.2 移除动作清单（改代码时执行，本次不动）

| 文件 | 动作 |
|------|------|
| `assets/ui/shaders/neon_border.wgsl` | 删除（或移入 `assets/ui/shaders/_deprecated/` 留档） |
| `src/client/ui/shaders/mod.rs` | 删除 `霓虹材质`、`霓虹材质Plugin`、`时间同步系统`；`shaders` 目录清空后移除模块声明 |
| `src/client/ui/mod.rs` | 删除 `pub mod shaders;` 与 `app.add_plugins(shaders::霓虹材质Plugin)` |
| `src/client/ui/pages/home.rs` | `spawn_霓虹按钮` 改写为 `spawn_扁平按钮`（§2.1），删除 3 个霓虹材质实例 |
| `src/client/ui/components.rs` | 删除 `霓虹按钮` 标记组件；新增 `按钮样式` 数据组件 |
| `src/client/ui/theme.rs` | 删除 `NEON_*`、`NEON_*_LINEAR`，替换为 §1.3 色板 |

### 3.3 备用分支（非默认）

若主理人希望保留 1-2 处"宇宙高光"点缀（如战斗入场、探索解锁瞬间）：
- 最低限度：**降级为无脉冲纯色描边**——把 `pulse_freq/time` 从材质中移除，radius 收敛到 1-2px 静态描边，等于扁平描边；
- 仍建议**先移除**，等 12 页面全部扁平化后再按需评估，避免半霓虹半扁平的视觉分裂。

---

## 4. Bevy新UI重构计划.md 修订清单（v4.2 → v4.3）

以下为修订建议，供主理人/程基岩更新 `okf/客户端/Bevy新UI重构计划.md` 时逐条处理：

| # | 章节 | 现状（v4.2） | 修订为 |
|---|------|-------------|--------|
| 1 | 头部 | 版本 v4.2 | v4.3，更新说明：扁平化视觉（明日方舟风格），依据 docs/design/ak-flat-ui-spec.md |
| 2 | §1 表格 #7 | "UiMaterial 霓虹 shader ✅ 可行，核心" | "扁平化 UI（Node+Border，弃用霓虹）✅"；#7 行改为非核心 |
| 3 | §1 核心结论 | "霓虹方案…已落地" 整段 | 替换为"扁平化方案：移除 UiMaterial，全部组件用 Node+Border 实现" |
| 4 | §3.2 调度图 | `霓虹脉冲 System — 更新 UiMaterial uniform (呼吸效果)` | 删除该行；`[动画驱动 SystemSet]` 仅保留 HP 条插值/实况序列/Toast |
| 5 | §4.5 标记组件清单 | 数据组件含 `发光脉冲`；按钮标记隐含霓虹 | 删除 `发光脉冲`；`霓虹按钮` → `按钮样式`（数据组件）；损伤徽章不再依赖 shader |
| 6 | §5.1 整节 | "霓虹发光 UiMaterial（核心，已验证）" | 整节替换为"扁平化视觉（无 shader）"，指向本规范 §1/§2；删除霓虹材质 CPU/GPU 代码示例 |
| 7 | §5.3 职责表 | "霓虹发光/脉冲 \| bevy_ui UiMaterial"；"损伤徽章 \| bevy_ui Entity + UiMaterial" | 改"扁平按钮/边框 \| bevy_ui Node+Border"；"损伤徽章 \| bevy_ui Node+Text+BackgroundColor" |
| 8 | §5.5 战斗界面表 | "损伤徽章 \| UiMaterial shader（形状+脉搏跳动）" | 改"Node+Text+BackgroundColor（三通道辨识）"，文案见本规范 §2.4 |
| 9 | §9.2 颜色格式 | 主题色列出 DEEP_SPACE/SURFACE/…/NEON_*_LINEAR | 替换为 §1.3 新色板；删除 NEON_*_LINEAR 段 |
| 10 | §10.1 Phase 1 验证 1.3 | "新霓虹按钮 demo 可见" | "新扁平按钮 demo 可见（无辉光/无脉冲）" |
| 11 | §11 目录结构 | `shaders/` ✅ 已存在 | 标注 `shaders/` 移除或 `_deprecated`；新增 `widgets/button.rs` 等为扁平化工厂 |
| 12 | §七 分工表 | 人类负责"霓虹 shader 视觉效果调参（颜色、强度、脉冲频率）" | 改"扁平化视觉验收（对比度、状态辨识、圆角/描边参数主观校准）" |
| 13 | §八 风险 #1 | HP 条性能：若超标用 Node.width 百分比 | 扁平化后 HP 条即 Node.width 方案，风险降级（实体数更少）；可保留该条但标注"已缓解" |

> 建议在修订头部追加一行：**"本次修订（v4.3）：扁平化视觉，弃用霓虹 UiMaterial；设计依据 docs/design/ak-flat-ui-spec.md"**。

---

## 5. 可访问性检查

### 5.1 目标分级：**Standard（AA 级）**

| 级别 | 要求 | Semon 目标 |
|------|------|-----------|
| Basic | 可运行 | — |
| **Standard** | WCAG 2.1 AA：正文 ≥4.5:1、大字/UI 组件边界 ≥3:1、非颜色单通道状态传达 | ✅ 本规范达标基线 |
| Comprehensive | AAA + 动画关闭 + 全键盘 | 后续评估 |
| Exemplary | 沉浸式自适应 | 不设目标 |

> **UX 规格约束**：文策渊产出的 UX 规格必须引用本分级（Standard）；涉及颜色/状态传达的 UI 决策不得低于本规范。

### 5.2 关键对比度表（深灰中性系）

| 前景 | 背景 | 对比度 | 达标 |
|------|------|--------|------|
| `TEXT_PRIMARY` | `BG_BASE` | ≈14.5:1 | AAA ✅ |
| `TEXT_PRIMARY` | `SURFACE` | ≈12.9:1 | AAA ✅ |
| `TEXT_SECONDARY` | `BG_BASE` | ≈7.2:1 | AA ✅ |
| `TEXT_DISABLED` | `SURFACE` | ≈2.8:1 | 禁用态豁免 AA（WCAG 1.4.3 例外）⚠️ 组件轮廓仍需 ≥3:1 |
| `TEXT_DARK` | `WHITE_BTN` | ≈15.3:1 | AAA ✅ |
| `TEXT_DARK` | `WARNING` | ≈6.5:1 | AA ✅ |
| `TEXT_ON_DANGER` | `DANGER_FILL` | ≈7.4:1 | AAA ✅ |
| `ACCENT` | `BG_BASE` | ≈5.9:1 | AA ✅ |
| `DANGER` | `BG_BASE` | ≈4.6:1 | AA ✅ |
| `SUCCESS` | `BG_BASE` | ≈5.7:1 | AA ✅ |
| `BORDER_HIGH` | `SURFACE` | ≈3.2:1 | AA 1.4.11（组件边界）✅ |
| `BORDER` | `SURFACE` | ≈1.9:1 | ❌ 仅作内容分隔线/装饰（1.4.11 不适用于纯装饰），**交互边界禁用** |

> 色值已按该表校准；实现时若改动任一色值，须重新验证上表。

### 5.3 状态辨识（无辉光下的区分手段）

| 场景 | 依赖通道 | 说明 |
|------|---------|------|
| 损伤徽章 轻症/重症 | 文字（"轻:1"/"危:3"）+ 底色（橙/深红） | 三通道（+图标），色盲可读文字 |
| 敌方/我方 | 颜色（红/蓝绿）+ 文字标签（"敌方"/"我方"）+ HP 数值 | 红绿盲友好：我方偏蓝绿、敌方偏红棕，不纯靠红绿 |
| 克制/抵抗/免疫 | 倍率数字（2.0×/1.0×/0.5×/0.0×）+ 颜色 | **数字是主通道**，颜色是辅助 |
| 按钮禁用 | 明度差（底变暗）+ 文字灰 | 双通道，不做灰度滤镜 |
| 低血量 | fill 变 `DANGER_FILL` + 数值文本 | 静态色 + 数值，不做闪烁 |

### 5.4 属相色板注意

- 13 属相色均为低饱和，火/斗（红系）、木/毒（绿系）相近，**必须**配属相名文字与线稿图标（后续资产），禁止仅以色块传达属相；
- 属相色块统一加 1px `BORDER_HIGH` 描边（个别深色块对 `SURFACE` 对比不足 3:1，描边提升边界辨识）。

---

## 6. 分辨率与比例支持（项目铁律，2026-08-13）

> **铁律原文（用户指令 2026-08-13）**: 用户界面需要最大范围的分辨率支持和比例支持。
>
> 触发背景：实测发现窗口 resize 后 UI 错位——登录页 egui 输入框以固定像素坐标 `fixed_pos` 锚定，窗口缩放后不再对齐 bevy_ui 卡片。由此立下铁律：**所有 UI（bevy_ui 与 egui overlay）不得使用固定像素坐标锚定导致 resize 后错位**。

### 6.1 设计约束（所有页面/组件必须遵守）

| # | 约束 | 说明 |
|---|------|------|
| 1 | 布局用比例/相对定位 | bevy_ui 用 `Val::Percent` / `Val::Px` 配合 min/max 收缩；页面根用 `Val::Percent(100.0)`，卡片等用「理想尺寸 + min(窗口-边距)」收缩公式 |
| 2 | 禁止固定像素锚定 | 不得写死某窗口尺寸（如 800×600）下的固定坐标；任何锚点必须随窗口尺寸动态计算 |
| 3 | egui overlay 锚点动态计算 | egui 坐标空间 = bevy 窗口逻辑像素；锚点须与 bevy_ui **同源函数**计算（同一个卡片尺寸函数喂给两边），DPI 由 bevy_egui 的 pixels_per_point 处理，勿手动乘 DPI |
| 4 | 卡片尺寸随窗口收缩 | 理想尺寸 + `min(理想, 窗口 - 2×边距)`，并设收缩下限；窗口小于「下限 + 2×边距」时允许溢出或收缩，**而非错位** |
| 5 | 溢出允许、不错位 | 窗口小于内容时 bevy flexbox 居中允许溢出到负坐标；egui 侧用 `Area::constrain(false)` 保持一致，**不二次 clamp 到 0** |
| 6 | resize 实时跟随 | 卡片尺寸用同步 System 随窗口 resize 更新（bevy_ui Node 与 egui 锚点同一帧取同一窗口尺寸） |

### 6.2 工程实现范例（登录页，src/client/ui/pages/login.rs）

铁律已由登录页混排落地（T6-5/T6-6）：

- **`登录页_卡片尺寸(窗口宽, 窗口高)`**：bevy_ui 与 egui 共用的**同源尺寸函数**——`宽 = (卡片宽.min(窗口宽 - 2×卡片边距)).max(最小卡片宽)`，高同理。窗口小于「尺寸 + 2×边距」时收缩到下限；窗口再小则两图层同源溢出，仍对齐。
- **`登录页_锚点(窗口宽, 窗口高)`**：每帧按窗口实际尺寸计算 egui 输入框锚点——`(窗口 - 卡片)/2 + 内容区偏移`，与 bevy flexbox 居中完全一致；**不 clamp 到 0**（允许负坐标）。
- **`Area::constrain(false)`**：egui 侧不二次钳制，与 bevy 溢出行为一致。
- **`登录页_卡片尺寸同步系统`**：随 resize 更新卡片 Node 宽高与按钮宽度；卡内锚点/标签为 Stretch/Percent 自动跟随。

后续所有页面（含 egui overlay：注册/昵称/搜索）必须复用此模式，禁止退回固定像素锚定。

### 6.3 验收准则

任意窗口尺寸（含小于内容尺寸）下：

- bevy_ui 层与 egui overlay 层对齐、不错位（拖动 resize 过程中同步跟随，无跳变）；
- 无固定像素坐标锚定残留（代码审查：锚点函数必须接收窗口尺寸参数）；
- 高 DPI / 不同 scale_factor 下同样对齐（bevy_egui 已按 scale_factor 换算，勿手动乘 DPI）。

---

## 7. 待审批项 / 风险提示

**待用户拍板**：
1. 主视觉采用**深灰中性系**（推荐，承接宇宙主题）而非灰白浅色系；
2. shader 处置：**直接移除**（推荐）vs 移入 `_deprecated/` 留档（零成本，建议二选一）；
3. 是否保留 1-2 处无脉冲静态描边作为"宇宙高光"点缀（默认不做）；
4. 主按钮风格：白底深字（明日方舟标志，推荐）vs 深底蓝灰强调字。

**风险/注意**：
- 若 `BORDER`（0.28）被误用于交互组件边界，AA 1.4.11 不达标——边界一律用 `BORDER_HIGH`；
- Bevy 0.18 `Border`/`BorderColor`/`Outline` 字段写法以程基岩编译为准（v4.2 已核实存在，具体 API 需确认）；
- 色彩改动后，`gui.rs` 旧 egui 侧（Color32 直写）不在本次范围，但视觉一致性验收时应一并对照。

---

## 8. 引用文档与现状文件

- `src/client/ui/theme.rs`（本次替换对象）
- `src/client/ui/pages/home.rs`（霓虹按钮 demo，本次改写对象）
- `src/client/ui/components.rs`（`霓虹按钮` 标记，本次删除）
- `src/client/ui/shaders/mod.rs` + `assets/ui/shaders/neon_border.wgsl`（本次移除）
- `okf/客户端/Bevy新UI重构计划.md` v4.2（§4 修订清单）
- `okf/玩法设计/属相克制矩阵.md`、`okf/玩法设计/损伤状态.md`（13 属相、5 损伤语义）
