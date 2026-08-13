use bevy::prelude::*;

use crate::client::ui::components::{主页根, 交互按钮};
use crate::client::ui::resources::{会话数据, 字体句柄};
use crate::client::ui::theme::*;
use crate::client::ui::widgets::button::{按钮样式, spawn_扁平按钮};
use crate::client::ui::widgets::info_card::spawn_信息卡片;

use super::super::UiPage;

/// 主页按钮标签（交互 System 按文字匹配跳转；标签即契约，改动需同步两处）
pub const 按钮_个人中心: &str = "个人中心";
pub const 按钮_设置: &str = "设置";
pub const 按钮_PVE挑战: &str = "PVE 挑战";
pub const 按钮_星域探索: &str = "星域探索";

/// State::主页 进入时调用 — spawn 完整主页（标题区 / 内容区 / 操作区，v4.3 §4.2 模板）
pub fn on_enter_主页(
    mut commands: Commands,
    会话数据: Res<会话数据>,
    字体句柄: Res<字体句柄>,
) {
    let 字体 = 字体句柄.默认.clone();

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
            BackgroundColor(BG_BASE),
        ))
        .with_children(|parent| {
            // ── 标题区 ──
            parent.spawn((
                Text::new("主页"),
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
            parent.spawn((
                Text::new("Semon 客户端 · 宇宙探索精灵养成"),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_BODY,
                    ..default()
                },
                TextColor(TEXT_SECONDARY),
                Node {
                    margin: UiRect::bottom(Val::Px(SPACING_LG)),
                    ..default()
                },
            ));

            // ── 内容区：用户信息卡片 ──
            spawn_信息卡片(
                parent,
                &字体,
                "用户 ID",
                &用户ID文本(&会话数据),
            );

            // ── 操作区 ──
            spawn_扁平按钮(parent, 按钮_个人中心, &字体, 按钮样式::主按钮, true);
            spawn_扁平按钮(parent, 按钮_设置, &字体, 按钮样式::次按钮, true);
            // PVE / 星域探索：页面属 Phase 3/4，暂以禁用态占位（扁平双通道变灰，不注册交互）
            spawn_扁平按钮(parent, 按钮_PVE挑战, &字体, 按钮样式::次按钮, false);
            spawn_扁平按钮(parent, 按钮_星域探索, &字体, 按钮样式::次按钮, false);
            parent.spawn((
                Text::new("PVE 挑战 / 星域探索将在后续版本开放"),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_BODY,
                    ..default()
                },
                TextColor(TEXT_DISABLED),
                Node {
                    margin: UiRect::top(Val::Px(SPACING_XS)),
                    ..default()
                },
            ));

            // ── 版本信息 ──
            parent.spawn((
                Text::new("v0.1.0"),
                TextFont {
                    font: 字体,
                    font_size: FONT_BODY,
                    ..default()
                },
                TextColor(TEXT_SECONDARY),
                Node {
                    margin: UiRect::top(Val::Px(SPACING_XL)),
                    ..default()
                },
            ));
        });
}

/// 用户 ID 展示文本：登录后显示 id，未获取时显示占位
fn 用户ID文本(会话数据: &会话数据) -> String {
    match &会话数据.用户信息 {
        Some(信息) => 信息.id.to_string(),
        None => "未获取".to_string(),
    }
}

/// 主页交互 System — 检测可交互扁平按钮点击并触发 State 跳转
/// （`交互按钮` 标记由 widgets/button.rs 工厂在 `可交互=true` 时插入；
///  禁用按钮无此标记，不会进入本查询）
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
                    按钮_个人中心 => next_page.set(UiPage::个人中心),
                    按钮_设置 => next_page.set(UiPage::设置页),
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
        commands.entity(entity).despawn_children().despawn();
    }
}
