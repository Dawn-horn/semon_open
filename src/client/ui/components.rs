use bevy::prelude::*;

// ═══════════════════════════════════════════
// 页面根标记（OnEnter spawn，OnExit 按此 despawn）
// ═══════════════════════════════════════════
#[derive(Component)]
pub struct 主页根;

#[derive(Component)]
pub struct 登录页根;

#[derive(Component)]
pub struct 设置页根;

// ═══════════════════════════════════════════
// 按钮类型
// ═══════════════════════════════════════════

/// 霓虹装饰按钮（绑定 UiMaterial shader，带呼吸脉冲）
#[derive(Component)]
pub struct 霓虹按钮 {
    pub 颜色: LinearRgba,
    pub pulse_freq: f32,
}

/// 普通交互按钮（点击后触发 State 跳转）
#[derive(Component)]
pub struct 交互按钮;
