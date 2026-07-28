use bevy::prelude::*;

// ═══════════════════════════════════════════
// 色彩（Color::srgb 编码，用于 Bevy UI 组件）
// ═══════════════════════════════════════════
pub const DEEP_SPACE: Color = Color::srgb(0.04, 0.06, 0.12);
pub const SURFACE: Color = Color::srgb(0.08, 0.12, 0.20);
pub const SURFACE_HIGH: Color = Color::srgb(0.12, 0.18, 0.28);
pub const OVERLAY: Color = Color::srgb(0.16, 0.24, 0.36);
pub const NEON_CYAN: Color = Color::srgb(0.0, 0.8, 1.0);
pub const NEON_BLUE: Color = Color::srgb(0.2, 0.4, 1.0);
pub const NEON_PINK: Color = Color::srgb(1.0, 0.2, 0.6);
pub const TEXT_PRIMARY: Color = Color::srgb(0.9, 0.95, 1.0);

// ═══════════════════════════════════════════
// 霓虹 LinearRgba（uniform shader 用，线性空间）
// ═══════════════════════════════════════════
pub const NEON_CYAN_LINEAR: LinearRgba = LinearRgba::new(0.0, 0.8, 1.0, 1.0);
pub const NEON_BLUE_LINEAR: LinearRgba = LinearRgba::new(0.2, 0.4, 1.0, 1.0);
pub const NEON_PINK_LINEAR: LinearRgba = LinearRgba::new(1.0, 0.2, 0.6, 1.0);

// ═══════════════════════════════════════════
// 字号
// ═══════════════════════════════════════════
pub const FONT_H1: f32 = 36.0;
pub const FONT_H2: f32 = 24.0;
pub const FONT_H3: f32 = 18.0;
pub const FONT_BODY: f32 = 14.0;

// ═══════════════════════════════════════════
// 间距（基于 8px 网格）
// ═══════════════════════════════════════════
pub const SPACING_XS: f32 = 4.0;
pub const SPACING_SM: f32 = 8.0;
pub const SPACING_MD: f32 = 16.0;
pub const SPACING_LG: f32 = 24.0;
pub const SPACING_XL: f32 = 48.0;

// ═══════════════════════════════════════════
// 按钮尺寸
// ═══════════════════════════════════════════
pub const BUTTON_WIDTH: f32 = 300.0;
pub const BUTTON_HEIGHT: f32 = 56.0;
pub const BUTTON_RADIUS: f32 = 8.0;
