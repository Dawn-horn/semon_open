use bevy::prelude::*;

use crate::client::ui::theme::*;

// ═══════════════════════════════════════════
// 扁平信息卡片（展示页通用：主页/个人中心/设置页）
// ═══════════════════════════════════════════

/// 生成信息展示卡片：SURFACE 底 + 弱描边 + 圆角，标签（左，次级色）与值（右，主文本色）左右布局。
/// 纯 Node 实现，无 shader（扁平化规范 §2）。
pub fn spawn_信息卡片(
    parent: &mut ChildSpawnerCommands,
    字体: &Handle<Font>,
    标签: &str,
    值: &str,
) -> Entity {
    let mut entity = parent.spawn((
        Node {
            width: Val::Px(BUTTON_WIDTH),
            padding: UiRect::all(Val::Px(SPACING_MD)),
            border: UiRect::all(Val::Px(1.0)),
            border_radius: BorderRadius::all(Val::Px(CARD_RADIUS)),
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            column_gap: Val::Px(SPACING_MD),
            ..default()
        },
        BackgroundColor(SURFACE),
        BorderColor::all(BORDER),
    ));

    let id = entity.id();
    entity.with_children(|inner| {
        inner.spawn((
            Text::new(标签),
            TextFont {
                font: 字体.clone(),
                font_size: FONT_BODY,
                ..default()
            },
            TextColor(TEXT_SECONDARY),
        ));
        inner.spawn((
            Text::new(值),
            TextFont {
                font: 字体.clone(),
                font_size: FONT_H3,
                ..default()
            },
            TextColor(TEXT_PRIMARY),
        ));
    });
    id
}
