use bevy::prelude::*;

use crate::client::ui::components::{设置页根, 交互按钮};
use crate::client::ui::resources::{服务器配置, 设置数据, 字体句柄};
use crate::client::ui::theme::*;
use crate::client::ui::widgets::button::{按钮样式, spawn_扁平按钮};
use crate::client::ui::widgets::info_card::spawn_信息卡片;

use super::super::UiPage;

/// 设置页按钮标签（交互 System 按文字匹配；标签即契约，改动需同步两处）
pub const 按钮_返回主页: &str = "返回主页";

/// State::设置页 进入时调用 — spawn 设置页（服务器地址 / 自动连接只读展示）
///
/// 编辑（文本输入 / 勾选）依赖 egui overlay，属 Phase 5；此处仅展示当前值。
pub fn on_enter_设置页(
    mut commands: Commands,
    服务器配置: Res<服务器配置>,
    设置数据: Res<设置数据>,
    字体句柄: Res<字体句柄>,
) {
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
                padding: UiRect::all(Val::Px(SPACING_LG)),
                row_gap: Val::Px(SPACING_MD),
                ..default()
            },
            BackgroundColor(BG_BASE),
        ))
        .with_children(|parent| {
            // ── 标题区 ──
            parent.spawn((
                Text::new("设置"),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_H1,
                    ..default()
                },
                TextColor(TEXT_PRIMARY),
                Node {
                    margin: UiRect::bottom(Val::Px(SPACING_SM)),
                    ..default()
                },
            ));

            // ── 内容区：只读展示卡片 ──
            spawn_信息卡片(parent, &字体, "服务器地址", &服务器配置.地址);
            spawn_信息卡片(
                parent,
                &字体,
                "自动连接",
                if 设置数据.自动连接 { "已开启" } else { "未开启" },
            );
            parent.spawn((
                Text::new("编辑服务器地址与自动连接将在后续版本开放"),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_BODY,
                    ..default()
                },
                TextColor(TEXT_DISABLED),
            ));

            // ── 操作区 ──
            parent.spawn(Node {
                height: Val::Px(SPACING_MD),
                ..default()
            });
            spawn_扁平按钮(parent, 按钮_返回主页, &字体, 按钮样式::次按钮, true);
        });
}

/// 设置页交互 System — 返回主页
pub fn 设置页_交互系统(
    mut interaction_query: Query<
        (&Interaction, &Children),
        (Changed<Interaction>, With<交互按钮>),
    >,
    q_text: Query<&Text>,
    mut next_page: ResMut<NextState<UiPage>>,
    state: Res<State<UiPage>>,
) {
    // 确保只在设置页状态下响应
    if *state.get() != UiPage::设置页 {
        return;
    }

    for (interaction, children) in &mut interaction_query {
        if *interaction != Interaction::Pressed {
            continue;
        }
        for child in children {
            if let Ok(text) = q_text.get(*child) {
                match text.0.as_str() {
                    按钮_返回主页 => next_page.set(UiPage::主页),
                    _ => {}
                }
                break;
            }
        }
    }
}

/// State::设置页 退出时调用 — despawn 整个页面实体树
pub fn on_exit_设置页(
    mut commands: Commands,
    q_settings: Query<Entity, With<设置页根>>,
) {
    for entity in &q_settings {
        commands.entity(entity).despawn_children().despawn();
    }
}
