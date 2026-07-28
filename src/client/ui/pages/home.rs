use bevy::prelude::*;
use crate::client::ui::components::{主页根, 交互按钮};
use crate::client::ui::shaders::霓虹材质;
use crate::client::ui::theme::*;

/// State::主页 进入时调用 — spawn 全功能主页（标题 + 3 霓虹按钮 + 版本信息）
pub fn on_enter_主页(
    mut commands: Commands,
    mut materials: ResMut<Assets<霓虹材质>>,
) {
    // 预创建三种霓虹材质实例
    let 氰材质 = materials.add(霓虹材质 {
        辉光颜色: NEON_CYAN_LINEAR,
        radius: 0.12,
        opacity: 0.85,
        time_offset: 0.0,
        pulse_freq: 2.0,
        time: 0.0,
    });
    let 蓝材质 = materials.add(霓虹材质 {
        辉光颜色: NEON_BLUE_LINEAR,
        radius: 0.12,
        opacity: 0.85,
        time_offset: 1.0,
        pulse_freq: 3.0,
        time: 0.0,
    });
    let 粉材质 = materials.add(霓虹材质 {
        辉光颜色: NEON_PINK_LINEAR,
        radius: 0.12,
        opacity: 0.85,
        time_offset: 2.0,
        pulse_freq: 1.5,
        time: 0.0,
    });

    commands
        .spawn((
            主页根,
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
            BackgroundColor(DEEP_SPACE),
        ))
        .with_children(|parent| {
            // ── 标题 ──
            parent.spawn((
                Text::new("Semon 客户端"),
                TextFont {
                    font_size: FONT_H1,
                    ..default()
                },
                TextColor(NEON_CYAN),
                Node {
                    margin: UiRect::bottom(Val::Px(SPACING_XL)),
                    ..default()
                },
            ));

            // ── 按钮 1: 前往设置页（霓虹 CYAN） ──
            spawn_霓虹按钮(parent, 氰材质, "前往设置页", |parent| {
                parent.spawn(交互按钮);
            });

            // ── 按钮 2: 前往登录页（霓虹 BLUE） ──
            spawn_霓虹按钮(parent, 蓝材质, "前往登录页", |parent| {
                parent.spawn(交互按钮);
            });

            // ── 按钮 3: 无操作（霓虹 PINK） ──
            spawn_霓虹按钮(parent, 粉材质, "无操作", |_| {});

            // ── 版本信息 ──
            parent.spawn((
                Text::new("v0.1.0"),
                TextFont {
                    font_size: FONT_BODY,
                    ..default()
                },
                TextColor(TEXT_PRIMARY),
                Node {
                    margin: UiRect::top(Val::Px(SPACING_XL)),
                    ..default()
                },
            ));
        });
}

/// 生成单个霓虹按钮
fn spawn_霓虹按钮(
    parent: &mut ChildBuilder,
    材质: Handle<霓虹材质>,
    文字: &str,
    附加组件: impl Fn(&mut ChildBuilder),
) {
    let mut entity = parent.spawn((
        Button,
        MaterialNode(材质),
        Node {
            width: Val::Px(BUTTON_WIDTH),
            height: Val::Px(BUTTON_HEIGHT),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BorderRadius::all(Val::Px(BUTTON_RADIUS)),
    ));
    entity.with_children(|inner| {
        inner.spawn((
            Text::new(文字),
            TextFont {
                font_size: FONT_H3,
                ..default()
            },
            TextColor(TEXT_PRIMARY),
        ));
        附加组件(inner);
    });
}

use super::super::UiPage;

/// 主页交互 System — 检测按钮点击并触发 State 跳转
pub fn 主页_交互系统(
    mut interaction_query: Query<
        (&Interaction, &Children),
        (Changed<Interaction>, With<交互按钮>),
    >,
    q_text: Query<&Text>,
    mut next_page: ResMut<NextState<UiPage>>,
    state: Res<State<UiPage>>,
) {
    // 确保只在主页状态下响应
    if *state.get() != UiPage::主页 {
        return;
    }

    for (interaction, children) in &mut interaction_query {
        if *interaction != Interaction::Pressed {
            continue;
        }
        // 读取按钮文字，决定跳转目标
        for child in children {
            if let Ok(text) = q_text.get(*child) {
                match text.0.as_str() {
                    "前往设置页" => next_page.set(UiPage::设置页),
                    "前往登录页" => next_page.set(UiPage::登录页),
                    _ => {}
                }
                break;
            }
        }
    }
}

/// State::主页 退出时调用 — despawn 整个页面实体树
pub fn on_exit_主页(
    mut commands: Commands,
    q_home: Query<Entity, With<主页根>>,
) {
    for entity in &q_home {
        commands.entity(entity).despawn_descendants().despawn();
    }
}
