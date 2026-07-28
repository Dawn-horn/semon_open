use bevy::prelude::*;
use crate::client::ui::components::设置页根;
use crate::client::ui::resources::字体句柄;
use crate::client::ui::theme::*;

/// State::设置页 进入时调用 — spawn 空骨架页面
pub fn on_enter_设置页(mut commands: Commands, 字体句柄: Res<字体句柄>) {
    let 字体 = 字体句柄.默认.clone();
    commands
        .spawn((
            设置页根,
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(DEEP_SPACE),
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new("设置页"),
                TextFont {
                    font: 字体,
                    font_size: FONT_H1,
                    ..default()
                },
                TextColor(TEXT_PRIMARY),
            ));
        });
}

/// State::设置页 退出时调用 — despawn 整个页面实体树
pub fn on_exit_设置页(
    mut commands: Commands,
    q_settings: Query<Entity, With<设置页根>>,
) {
    for entity in &q_settings {
        commands.entity(entity).despawn_descendants().despawn();
    }
}
