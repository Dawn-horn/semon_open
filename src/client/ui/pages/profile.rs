use bevy::prelude::*;

use crate::client::登录状态;
use crate::client::network_task::GUI指令;
use crate::client::ui::components::{个人中心根, 交互按钮};
use crate::client::ui::resources::{网络通道, 会话数据, 登录页面数据, 字体句柄};
use crate::client::ui::theme::*;
use crate::client::ui::widgets::button::{按钮样式, spawn_扁平按钮};
use crate::client::ui::widgets::info_card::spawn_信息卡片;

use super::super::UiPage;

/// 个人中心按钮标签（交互 System 按文字匹配；标签即契约，改动需同步两处）
pub const 按钮_退出登录: &str = "退出登录";
pub const 按钮_返回主页: &str = "返回主页";

/// State::个人中心 进入时调用 — spawn 个人中心（昵称 / 注册时间 / 退出登录）
pub fn on_enter_个人中心(
    mut commands: Commands,
    会话数据: Res<会话数据>,
    字体句柄: Res<字体句柄>,
) {
    let 字体 = 字体句柄.默认.clone();

    commands
        .spawn((
            个人中心根,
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
                Text::new("个人中心"),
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

            // ── 内容区：用户信息卡片 ──
            spawn_信息卡片(parent, &字体, "昵称", &昵称文本(&会话数据));
            spawn_信息卡片(parent, &字体, "注册时间", &注册时间文本(&会话数据));
            spawn_信息卡片(parent, &字体, "用户 ID", &用户id文本(&会话数据));

            // ── 操作区 ──
            parent.spawn(Node {
                height: Val::Px(SPACING_MD),
                ..default()
            });
            spawn_扁平按钮(parent, 按钮_退出登录, &字体, 按钮样式::危险, true);
            spawn_扁平按钮(parent, 按钮_返回主页, &字体, 按钮样式::次按钮, true);
        });
}

/// 昵称展示文本：用户信息未获取时显示占位
fn 昵称文本(会话数据: &会话数据) -> String {
    match &会话数据.用户信息 {
        Some(信息) if !信息.昵称.is_empty() => 信息.昵称.clone(),
        _ => "未设置".to_string(),
    }
}

/// 注册时间展示文本：Unix 秒 → `YYYY-MM-DD`（与旧 egui `格式化时间戳` 一致）
fn 注册时间文本(会话数据: &会话数据) -> String {
    match &会话数据.用户信息 {
        Some(信息) => 格式化时间戳(信息.创建时间),
        None => "未获取".to_string(),
    }
}

/// 用户 ID 展示文本
fn 用户id文本(会话数据: &会话数据) -> String {
    match &会话数据.用户信息 {
        Some(信息) => 信息.id.to_string(),
        None => "未获取".to_string(),
    }
}

/// 时间戳格式化（复用旧 egui 逻辑：<=0 或非法 → "未知"）
fn 格式化时间戳(时间戳: i64) -> String {
    if 时间戳 <= 0 {
        return "未知".to_string();
    }
    use chrono::{TimeZone, Utc};
    match Utc.timestamp_opt(时间戳, 0) {
        chrono::LocalResult::Single(dt) => dt.format("%Y-%m-%d").to_string(),
        _ => "未知".to_string(),
    }
}

/// 个人中心交互 System — 退出登录 / 返回主页
pub fn 个人中心_交互系统(
    mut interaction_query: Query<
        (&Interaction, &Children),
        (Changed<Interaction>, With<交互按钮>),
    >,
    q_text: Query<&Text>,
    网络通道: ResMut<网络通道>,
    mut 会话数据: ResMut<会话数据>,
    mut 登录页面数据: ResMut<登录页面数据>,
    mut next_page: ResMut<NextState<UiPage>>,
    state: Res<State<UiPage>>,
) {
    // 确保只在个人中心状态下响应
    if *state.get() != UiPage::个人中心 {
        return;
    }

    for (interaction, children) in &mut interaction_query {
        if *interaction != Interaction::Pressed {
            continue;
        }
        for child in children {
            if let Ok(text) = q_text.get(*child) {
                match text.0.as_str() {
                    按钮_退出登录 => {
                        // 通知服务器断开连接（尽力而为）
                        let _ = 网络通道.gui指令发送端.send(GUI指令::退出);
                        // 本地清理会话并回登录页（网络任务在退出后不会推送 已断开）
                        会话数据.会话令牌 = None;
                        会话数据.登录状态 = 登录状态::未登录;
                        会话数据.用户信息 = None;
                        // 同步重置登录页状态，避免登录页残留「已登录」文案
                        登录页面数据.登录状态 = 登录状态::未登录;
                        登录页面数据.错误消息 = None;
                        next_page.set(UiPage::登录页);
                    }
                    按钮_返回主页 => next_page.set(UiPage::主页),
                    _ => {}
                }
                break;
            }
        }
    }
}

/// State::个人中心 退出时调用 — despawn 整个页面实体树
pub fn on_exit_个人中心(
    mut commands: Commands,
    q_profile: Query<Entity, With<个人中心根>>,
) {
    for entity in &q_profile {
        commands.entity(entity).despawn_children().despawn();
    }
}
