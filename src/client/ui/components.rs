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

#[derive(Component)]
pub struct 个人中心根;

// ═══════════════════════════════════════════
// 按钮类型
// ═══════════════════════════════════════════

/// 交互按钮标记（可交互扁平按钮由 widgets/button.rs 工厂插入；页面交互 System 按此识别）
/// 扁平化后按钮样式/禁用态由 `widgets::button::按钮数据` 承载，本标记仅用于「点击后触发页面行为」。
#[derive(Component)]
pub struct 交互按钮;
