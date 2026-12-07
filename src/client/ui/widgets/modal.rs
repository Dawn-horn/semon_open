use bevy::prelude::*;

use crate::client::ui::theme::*;

// ═══════════════════════════════════════════
// 扁平弹窗（规范 §2.5）
// ═══════════════════════════════════════════

/// 生成扁平弹窗 — 全屏遮罩（`BG_BASE.with_alpha(0.6)`，`GlobalZIndex(1000)`）+ 面板
///
/// 面板：`SURFACE` 底 + `BORDER` 1px 描边 + 圆角 4px + padding 24；
/// 标题 `TEXT_PRIMARY` H3 + 标题下 1px `BORDER` 分隔线；右上角「×」关闭（hover 变色由调用方接入）。
/// 遮罩作为页面根的子节点，页面 OnExit despawn 时随树一并清理。
/// 返回遮罩实体 id。
pub fn spawn_弹窗(
    parent: &mut ChildSpawnerCommands,
    标题: &str,
    字体: &Handle<Font>,
) -> Entity {
    spawn_弹窗_内容(parent, 标题, 字体, |_panel, _字体| {})
}

/// 带自定义内容的扁平弹窗 — 在标题与分隔线之后追加调用方内容（如技巧多选列表）
///
/// `内容构建` 接收面板的 `ChildSpawnerCommands`（可直接 spawn 行/按钮/文本）。
/// 返回遮罩实体 id（调用方可插入标记组件，便于后续按标记 despawn）。
pub fn spawn_弹窗_内容(
    parent: &mut ChildSpawnerCommands,
    标题: &str,
    字体: &Handle<Font>,
    内容构建: impl FnOnce(&mut ChildSpawnerCommands, &Handle<Font>),
) -> Entity {
    let mut overlay = parent.spawn((
        Node {
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(BG_BASE.with_alpha(0.6)),
        GlobalZIndex(1000),
    ));

    let id = overlay.id();
    overlay.with_children(|inner| {
        inner
            .spawn((
                Node {
                    width: Val::Px(480.0),
                    flex_direction: FlexDirection::Column,
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(Val::Px(CARD_RADIUS)),
                    padding: UiRect::all(Val::Px(SPACING_LG)),
                    ..default()
                },
                BackgroundColor(SURFACE),
                BorderColor::all(BORDER),
            ))
            .with_children(|panel| {
                // 标题行：标题 + 右上角关闭「×」
                panel
                    .spawn((
                        Node {
                            width: Val::Percent(100.0),
                            flex_direction: FlexDirection::Row,
                            justify_content: JustifyContent::SpaceBetween,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                    ))
                    .with_children(|title_row| {
                        title_row.spawn((
                            Text::new(标题),
                            TextFont {
                                font: 字体.clone(),
                                font_size: FONT_H3,
                                ..default()
                            },
                            TextColor(TEXT_PRIMARY),
                        ));
                        title_row.spawn((
                            Text::new("×"),
                            TextFont {
                                font: 字体.clone(),
                                font_size: FONT_H3,
                                ..default()
                            },
                            TextColor(TEXT_SECONDARY),
                        ));
                    });
                // 标题分隔线（1px BORDER）
                panel.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(1.0),
                        margin: UiRect::vertical(Val::Px(SPACING_SM)),
                        ..default()
                    },
                    BackgroundColor(BORDER),
                ));
                // 调用方自定义内容
                内容构建(panel, 字体);
            });
    });
    id
}
