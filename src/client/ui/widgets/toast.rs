use bevy::prelude::*;

use crate::client::ui::theme::*;

// ═══════════════════════════════════════════
// 扁平 Toast（规范 §2.6）
// ═══════════════════════════════════════════

/// 通知类型 — 左侧语义条颜色
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum 通知类型 {
    成功,
    失败,
    警示,
    信息,
}

/// Toast 自动消失计时组件 — 由 `spawn_toast` 自动挂载，`toast计时系统` 到期 despawn
#[derive(Component)]
pub struct Toast计时 {
    pub 计时器: Timer,
}

/// 生成扁平 Toast 容器 — `SURFACE_HIGH` 底 + `BORDER` 1px 描边 + 圆角 4px + 左侧 3px 语义条
/// 滑入/淡出动效由 bevy_tweening 在后续 Toast System 中接入（v4.2 §5.4 方案不变）
pub fn spawn_toast(
    parent: &mut ChildSpawnerCommands,
    类型: 通知类型,
    标题: &str,
    详情: &str,
    字体: &Handle<Font>,
) -> Entity {
    let 语义色 = match 类型 {
        通知类型::成功 => SUCCESS,
        通知类型::失败 => DANGER,
        通知类型::警示 => WARNING,
        通知类型::信息 => ACCENT,
    };

    let mut entity = parent.spawn((
        Node {
            width: Val::Px(320.0),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            border: UiRect::all(Val::Px(1.0)),
            border_radius: BorderRadius::all(Val::Px(CARD_RADIUS)),
            padding: UiRect::all(Val::Px(SPACING_SM)),
            ..default()
        },
        BackgroundColor(SURFACE_HIGH),
        BorderColor::all(BORDER),
    ));

    let id = entity.id();
    entity.with_children(|inner| {
        // 左侧 3px 语义条
        inner.spawn((
            Node {
                width: Val::Px(3.0),
                height: Val::Percent(100.0),
                margin: UiRect::right(Val::Px(SPACING_SM)),
                ..default()
            },
            BackgroundColor(语义色),
        ));

        // 标题 + 详情（明度差分级）
        inner
            .spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    ..default()
                },
            ))
            .with_children(|texts| {
                texts.spawn((
                    Text::new(标题),
                    TextFont {
                        font: 字体.clone(),
                        font_size: FONT_BODY,
                        ..default()
                    },
                    TextColor(TEXT_PRIMARY),
                ));
                texts.spawn((
                    Text::new(详情),
                    TextFont {
                        font: 字体.clone(),
                        font_size: FONT_BODY,
                        ..default()
                    },
                    TextColor(TEXT_SECONDARY),
                ));
            });
    });

    // Toast 4 秒后自动消失（MVP：文本反馈即可，Phase 4 再接动效）
    entity.insert(Toast计时 {
        计时器: Timer::from_seconds(4.0, TimerMode::Once),
    });
    id
}
