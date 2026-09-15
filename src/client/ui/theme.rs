use bevy::prelude::*;

// ═══════════════════════════════════════════
// 色彩（Color::srgb 编码，用于 Bevy UI 组件）
// 深灰中性系 · 明日方舟扁平化（v1.0，依据 docs/design/ak-flat-ui-spec.md）
// ═══════════════════════════════════════════
// ── 背景层级 ──
pub const BG_BASE: Color = Color::srgb(0.06, 0.06, 0.07);        // 页面主背景（纯中性近黑灰，替代 DEEP_SPACE）
pub const BG_STARFIELD: Color = Color::srgb(0.03, 0.04, 0.08);   // 可选：全屏沉浸背景（配静态星图）
pub const SURFACE: Color = Color::srgb(0.11, 0.11, 0.12);        // 面板/卡片/弹窗底
pub const SURFACE_HIGH: Color = Color::srgb(0.16, 0.16, 0.18);   // 浮层/输入框底/hover 底
pub const OVERLAY: Color = Color::srgb(0.21, 0.21, 0.24);        // 弹窗面板/高亮浮层

// ── 描边 ──
pub const BORDER: Color = Color::srgb(0.28, 0.28, 0.31);         // 分隔线/弱装饰（仅内容分隔，禁用于交互边界）
pub const BORDER_HIGH: Color = Color::srgb(0.42, 0.42, 0.46);    // 交互组件边界（AA 1.4.11）

// ── 强调（低饱和，替代霓虹三色）──
pub const ACCENT: Color = Color::srgb(0.42, 0.58, 0.72);         // 钢蓝灰：选中/焦点/克制/我方主强调（替代 NEON_CYAN）
pub const ACCENT_ALT: Color = Color::srgb(0.76, 0.62, 0.38);     // 暖金：高亮/稀有度/次级 CTA（替代 NEON_BLUE）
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
// v1.1：槽位小按钮 / 筛选按钮字号（紧凑化，防换行省宽）
pub const FONT_SMALL: f32 = 12.0;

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
