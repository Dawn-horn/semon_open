use bevy::prelude::*;

use crate::client::ui::theme::*;

// ═══════════════════════════════════════════
// 扁平损伤徽章（规范 §2.4）
// ═══════════════════════════════════════════

/// 损伤程度（轻症/重症）
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum 损伤程度 {
    轻症,
    重症,
}

/// 生成扁平损伤徽章 — Node + BackgroundColor + Text（三通道辨识：文字前缀 + 底色 + 计数）
///
/// - 轻症：`WARNING` 橙底 + `TEXT_DARK` 深字，文案「轻:{名称} {计数}」
/// - 重症：`DANGER_FILL` 深红底 + `TEXT_ON_DANGER` 白字，文案「危:{名称} {计数}」
/// - 无辉光、无闪烁（不做红绿以外的循环动画，癫痫/眩晕风险控制）
pub fn spawn_损伤徽章(
    parent: &mut ChildSpawnerCommands,
    名称: &str,
    程度: 损伤程度,
    计数: u32,
    字体: &Handle<Font>,
) -> Entity {
    let (底色, 文字色, 前缀) = match 程度 {
        损伤程度::轻症 => (WARNING, TEXT_DARK, "轻"),
        损伤程度::重症 => (DANGER_FILL, TEXT_ON_DANGER, "危"),
    };
    let 文案 = format!("{前缀}:{名称} {计数}");

    let mut entity = parent.spawn((
        Node {
            padding: UiRect::axes(Val::Px(SPACING_SM), Val::Px(SPACING_XS)),
            border_radius: BorderRadius::all(Val::Px(BADGE_RADIUS)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(底色),
    ));

    let id = entity.id();
    entity.with_children(|inner| {
        inner.spawn((
            Text::new(文案),
            TextFont {
                font: 字体.clone(),
                font_size: FONT_BODY,
                ..default()
            },
            TextColor(文字色),
        ));
    });
    id
}
