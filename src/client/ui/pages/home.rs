use bevy::prelude::*;

use crate::client::ui::components::{主页根, 主页用户信息文本, 交互按钮, PVE状态文本};
use crate::client::ui::resources::{会话数据, PVE状态, 字体句柄};
use crate::client::ui::theme::*;
use crate::client::ui::widgets::button::{按钮样式, spawn_扁平按钮};

use super::super::UiPage;

/// 主页按钮标签（交互 System 按文字匹配跳转；标签即契约，改动需同步两处）
pub const 按钮_个人中心: &str = "个人中心";
pub const 按钮_设置: &str = "设置";
pub const 按钮_PVE挑战: &str = "PVE 挑战";
pub const 按钮_星域探索: &str = "星域探索";
// T7-1 Phase 3a：主页入口（生灵列表 / 携行队伍管理）
pub const 按钮_生灵列表: &str = "生灵列表";
pub const 按钮_携行队伍: &str = "携行队伍";

/// State::主页 进入时调用 — spawn 完整主页（标题区 / 内容区 / 操作区，v4.3 §4.2 模板）
pub fn on_enter_主页(
    mut commands: Commands,
    会话数据: Res<会话数据>,
    PVE状态: Res<PVE状态>,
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

            // ── 内容区：用户信息卡片（值由 主页_用户信息同步系统 每帧回写，用户信息登录后异步推送）──
            spawn_主页用户信息卡片(parent, &字体, &会话数据);

            // ── 操作区 ──
            spawn_扁平按钮(parent, 按钮_个人中心, &字体, 按钮样式::主按钮, true);
            spawn_扁平按钮(parent, 按钮_设置, &字体, 按钮样式::次按钮, true);
            // T6-0 打通 PVE 入口（主页 → PVE挑战 页）；T8-1 起进入正式页面选择难度/规模/参战生灵后发起
            spawn_扁平按钮(parent, 按钮_PVE挑战, &字体, 按钮样式::次按钮, true);
            spawn_扁平按钮(parent, 按钮_星域探索, &字体, 按钮样式::次按钮, false);
            // T7-1 Phase 3a: 生灵列表 / 携行队伍管理 入口
            spawn_扁平按钮(parent, 按钮_生灵列表, &字体, 按钮样式::次按钮, true);
            spawn_扁平按钮(parent, 按钮_携行队伍, &字体, 按钮样式::次按钮, true);

            // ── PVE 状态栏（文本由 主页_PVE状态同步系统 每帧回写）──
            parent.spawn((
                PVE状态文本,
                Text::new(PVE状态.状态文本.clone()),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_BODY,
                    ..default()
                },
                TextColor(TEXT_SECONDARY),
                Node {
                    margin: UiRect::top(Val::Px(SPACING_XS)),
                    ..default()
                },
            ));

            parent.spawn((
                Text::new("星域探索将在后续版本开放"),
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

/// 用户信息展示文本：登录后显示「昵称（ID xx）」，未获取时显示占位
fn 用户信息文案(会话数据: &会话数据) -> String {
    match &会话数据.用户信息 {
        Some(信息) if !信息.昵称.is_empty() => format!("{}（ID {}）", 信息.昵称, 信息.id),
        Some(信息) => format!("ID {}", 信息.id),
        None => "未获取".to_string(),
    }
}

/// 生成主页用户信息卡片：标签「用户」+ 值（`主页用户信息文本` 标记，供同步系统每帧回写）
fn spawn_主页用户信息卡片(
    parent: &mut ChildSpawnerCommands,
    字体: &Handle<Font>,
    会话数据: &会话数据,
) {
    parent
        .spawn((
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
        ))
        .with_children(|card| {
            card.spawn((
                Text::new("用户"),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_BODY,
                    ..default()
                },
                TextColor(TEXT_SECONDARY),
            ));
            card.spawn((
                主页用户信息文本,
                Text::new(用户信息文案(会话数据)),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_H3,
                    ..default()
                },
                TextColor(TEXT_PRIMARY),
            ));
        });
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
        // 读取按钮文字，决定跳转目标 / 行为
        for child in children {
            if let Ok(text) = q_text.get(*child) {
                match text.0.as_str() {
                    // T8-1：PVE 按钮改为进入 PVE挑战 页（难度/规模/参战生灵选择后页面内发起）
                    按钮_个人中心 => next_page.set(UiPage::个人中心),
                    按钮_设置 => next_page.set(UiPage::设置页),
                    按钮_PVE挑战 => next_page.set(UiPage::PVE挑战),
                    按钮_生灵列表 => next_page.set(UiPage::生灵列表),
                    按钮_携行队伍 => next_page.set(UiPage::携行队伍管理),
                    _ => {}
                }
                break;
            }
        }
    }
}

/// 主页 PVE 状态栏同步 — 每帧从 `PVE状态` 资源回写状态文本（状态由网络桥接更新）
pub fn 主页_PVE状态同步系统(
    PVE状态: Res<PVE状态>,
    mut q_status: Query<&mut Text, With<PVE状态文本>>,
) {
    for mut text in &mut q_status {
        if text.0 != PVE状态.状态文本 {
            text.0 = PVE状态.状态文本.clone();
        }
    }
}

/// 主页用户信息同步 — 每帧从 `会话数据.用户信息` 回写用户信息文本
/// （用户信息在登录成功后由服务器异步推送，on_enter 时可能尚未到达）
pub fn 主页_用户信息同步系统(
    会话数据: Res<会话数据>,
    mut q_info: Query<&mut Text, With<主页用户信息文本>>,
) {
    let 目标 = 用户信息文案(&会话数据);
    for mut text in &mut q_info {
        if text.0 != 目标 {
            text.0 = 目标.clone();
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
