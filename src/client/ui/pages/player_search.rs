use bevy::prelude::*;
use bevy::ui::Overflow;
use bevy::window::PrimaryWindow;
use bevy_egui::{egui, EguiContexts};

use crate::client::network_task::GUI指令;
use crate::common::types::{玩家在线状态, 玩家搜索结果, 战斗规模, 发起挑战请求, 搜索玩家请求};
use crate::client::ui::components::{
    玩家搜索根, 搜索卡片, 搜索输入锚点, 搜索按钮, 搜索提示文本, 搜索结果容器, 搜索渲染版本,
    搜索行, 挑战按钮, 搜索消息文本, 搜索返回按钮, 交互按钮,
};
use crate::client::ui::resources::{搜索数据, 会话数据, 字体句柄, 网络通道};
use crate::client::ui::theme::*;
use crate::client::ui::widgets::button::{按钮样式, spawn_扁平按钮, 按钮数据, 常态配色};
use crate::client::ui::pages::overlay_common::{卡片尺寸, 居中卡片锚点, 内容区输入框宽};
use super::super::UiPage;

// ═══════════════════════════════════════════
// 玩家搜索页（Phase 5，docs/design/phase5-overlay规格.md §5）
// 提交式搜索：点击「搜索」才发请求（无防抖）；结果列表 bevy_ui；仅搜索框 egui。
// ═══════════════════════════════════════════

const 卡片宽: f32 = 400.0;
const 卡片高: f32 = 460.0;
const 卡片边距: f32 = SPACING_MD;
const 最小卡片宽: f32 = 260.0;
const 最小卡片高: f32 = 420.0;
const 输入框高: f32 = 32.0;
const 内容区X偏移: f32 = 25.0;
/// 搜索输入框相对卡片顶的 Y 偏移（标题 H2 28.8 后直接搜索框：24+1+28.8+8）
const 搜索输入框Y偏移: f32 = 62.0;

/// 搜索结果列表高度（固定 220，scroll_y 滚动）
const 结果列表高: f32 = 220.0;

fn 搜索页_卡片尺寸(窗口宽: f32, 窗口高: f32) -> (f32, f32) {
    卡片尺寸(卡片宽, 卡片高, 卡片边距, 最小卡片宽, 最小卡片高, 窗口宽, 窗口高)
}

/// 返回 (内容区横坐标, 搜索输入框纵坐标, 输入框宽)
fn 搜索页_锚点(窗口宽: f32, 窗口高: f32) -> (f32, f32, f32) {
    let (卡片实际宽, 卡片实际高) = 搜索页_卡片尺寸(窗口宽, 窗口高);
    let (卡片横坐标, 卡片纵坐标) = 居中卡片锚点(窗口宽, 窗口高, 卡片实际宽, 卡片实际高);
    let 输入框宽 = 内容区输入框宽(卡片实际宽, 内容区X偏移);
    (
        卡片横坐标 + 内容区X偏移,
        卡片纵坐标 + 搜索输入框Y偏移,
        输入框宽,
    )
}

/// State::玩家搜索页 进入时调用 — spawn 搜索卡片（标题 / 输入锚点 / 搜索按钮 / 结果列表）
pub fn on_enter_玩家搜索(
    mut commands: Commands,
    字体句柄: Res<字体句柄>,
    搜索数据: Res<搜索数据>,
    会话数据: Res<会话数据>,
    q_window: Query<&Window, With<PrimaryWindow>>,
) {
    let 字体 = 字体句柄.默认.clone();
    let (卡片初始宽, 卡片初始高) = q_window
        .single()
        .map(|窗口| 搜索页_卡片尺寸(窗口.width(), 窗口.height()))
        .unwrap_or((卡片宽, 卡片高));
    commands
        .spawn((
            玩家搜索根,
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(BG_BASE),
        ))
        .with_children(|parent| {
            parent
                .spawn((
                    搜索卡片,
                    Node {
                        width: Val::Px(卡片初始宽),
                        height: Val::Px(卡片初始高),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Stretch,
                        padding: UiRect::all(Val::Px(SPACING_LG)),
                        border: UiRect::all(Val::Px(1.0)),
                        border_radius: BorderRadius::all(Val::Px(CARD_RADIUS)),
                        row_gap: Val::Px(SPACING_SM),
                        ..default()
                    },
                    BackgroundColor(SURFACE),
                    BorderColor::all(BORDER_HIGH),
                ))
                .with_children(|card| {
                    // 标题
                    card.spawn((
                        Text::new("搜索玩家"),
                        TextFont {
                            font: 字体.clone(),
                            font_size: FONT_H2,
                            ..default()
                        },
                        TextColor(TEXT_PRIMARY),
                        Node {
                            align_self: AlignSelf::Center,
                            ..default()
                        },
                    ));
                    // 搜索输入锚点（egui 搜索框对齐）
                    card.spawn((
                        搜索输入锚点,
                        Node {
                            height: Val::Px(输入框高),
                            border: UiRect::all(Val::Px(1.0)),
                            border_radius: BorderRadius::all(Val::Px(BADGE_RADIUS)),
                            ..default()
                        },
                        BackgroundColor(SURFACE_HIGH),
                        BorderColor::all(BORDER_HIGH),
                    ));
                    // 搜索按钮（主按钮居中；搜索中禁用 + 「搜索中…」）
                    card.spawn((
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Px(BUTTON_HEIGHT),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                    ))
                    .with_children(|wrap| {
                        let 按钮 = spawn_扁平按钮(wrap, "搜索", &字体, 按钮样式::主按钮, true);
                        wrap.commands().entity(按钮).insert(搜索按钮);
                    });
                    // 搜索提示文本（初始 / 搜索中 / 空结果 / 无队伍 说明）
                    card.spawn((
                        搜索提示文本,
                        Text::new(搜索页_提示文案(&搜索数据, &会话数据)),
                        TextFont {
                            font: 字体.clone(),
                            font_size: FONT_BODY,
                            ..default()
                        },
                        TextColor(TEXT_SECONDARY),
                    ));
                    // 搜索结果容器（scroll_y，版本标记重建行）
                    card.spawn((
                        搜索结果容器,
                        搜索渲染版本(0),
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Px(结果列表高),
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(SPACING_XS),
                            overflow: Overflow::scroll_y(),
                            ..default()
                        },
                    ));
                    // 搜索消息文本（发起挑战结果内联；Toast 为主）
                    card.spawn((
                        搜索消息文本,
                        Text::new(搜索数据.消息.clone().unwrap_or_default()),
                        TextFont {
                            font: 字体.clone(),
                            font_size: FONT_BODY,
                            ..default()
                        },
                        TextColor(TEXT_SECONDARY),
                    ));
                    // 返回主页按钮
                    card.spawn((
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Px(BUTTON_HEIGHT),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                    ))
                    .with_children(|wrap| {
                        let 按钮 = spawn_扁平按钮(wrap, "返回主页", &字体, 按钮样式::次按钮, true);
                        wrap.commands().entity(按钮).insert(搜索返回按钮);
                    });
                });
        });
}

/// 提示文案：搜索中 / 无队伍 / 初始 / 空结果
fn 搜索页_提示文案(搜索数据: &搜索数据, 会话数据: &会话数据) -> String {
    if 搜索数据.搜索中 {
        return "正在搜索…".to_string();
    }
    if 会话数据.携行队伍.is_empty() {
        return "请先在携行队伍管理中选择参战生灵".to_string();
    }
    if !搜索数据.结果.is_empty() {
        return "仅可搜索在线玩家".to_string();
    }
    if 搜索数据.版本 > 0 {
        return "暂无搜索结果 · 仅可搜索在线玩家".to_string();
    }
    "输入用户 ID 或昵称搜索在线玩家".to_string()
}

/// 搜索页交互 System — 搜索 / 返回主页（行内挑战按钮由 `搜索页_挑战按钮系统` 按组件处理）
pub fn 搜索页_交互系统(
    mut interaction_query: Query<
        (&Interaction, &Children),
        (Changed<Interaction>, With<交互按钮>, Without<挑战按钮>),
    >,
    q_text: Query<&Text>,
    mut 搜索数据: ResMut<搜索数据>,
    网络通道: Res<网络通道>,
    mut next_page: ResMut<NextState<UiPage>>,
) {
    for (interaction, children) in &mut interaction_query {
        if *interaction != Interaction::Pressed {
            continue;
        }
        for child in children {
            if let Ok(text) = q_text.get(*child) {
                match text.0.as_str() {
                    "搜索" => 尝试搜索(&mut 搜索数据, &网络通道),
                    "返回主页" => next_page.set(UiPage::主页),
                    _ => {}
                }
                break;
            }
        }
    }
}

/// 提交式搜索：空关键词拦截（服务端 contains("") 恒真返回前 20 人怪癖）
fn 尝试搜索(搜索数据: &mut 搜索数据, 网络通道: &网络通道) {
    if 搜索数据.搜索中 {
        return;
    }
    let 关键词 = 搜索数据.关键词.trim().to_string();
    if 关键词.is_empty() {
        搜索数据.消息 = Some("请输入搜索关键词".to_string());
        return;
    }
    搜索数据.搜索中 = true;
    搜索数据.消息 = None;
    let 请求 = 搜索玩家请求 { 关键词: 关键词.clone() };
    let _ = 网络通道.gui指令发送端.send(GUI指令::搜索玩家(请求));
    log::info!("已发送搜索玩家请求: {}", 关键词);
}

/// 搜索页交互 — 行内挑战按钮专用（携带 用户id，按 挑战按钮 组件定位）
pub fn 搜索页_挑战按钮系统(
    mut interaction_query: Query<
        (&Interaction, &挑战按钮),
        (Changed<Interaction>, With<交互按钮>),
    >,
    mut 搜索数据: ResMut<搜索数据>,
    会话数据: Res<会话数据>,
    网络通道: Res<网络通道>,
) {
    for (interaction, 按钮) in &mut interaction_query {
        if *interaction != Interaction::Pressed {
            continue;
        }
        if 搜索数据.搜索中 {
            continue;
        }
        if 会话数据.携行队伍.is_empty() {
            搜索数据.消息 = Some("请先在携行队伍管理中选择参战生灵".to_string());
            continue;
        }
        let _ = 网络通道.gui指令发送端.send(GUI指令::发起挑战(发起挑战请求 {
            目标用户id: Some(按钮.用户id),
            目标昵称: None,
            战斗规模: 战斗规模::一对一,
            参战生灵: 会话数据.携行队伍.clone(),
        }));
        搜索数据.消息 = None;
        log::info!("已发送发起挑战请求: 目标用户id={}", 按钮.用户id);
    }
}

/// 搜索页搜索按钮禁用同步 — 按 `搜索数据.搜索中` 切换禁用态 + 「搜索中…」
pub fn 搜索页_按钮禁用同步系统(
    搜索数据: Res<搜索数据>,
    mut q_btn: Query<
        (&mut 按钮数据, &mut BackgroundColor, &mut BorderColor, &Children),
        With<搜索按钮>,
    >,
    mut q_text: Query<&mut Text>,
    mut q_text_color: Query<&mut TextColor>,
) {
    let 搜索中 = 搜索数据.搜索中;
    for (mut 数据, mut 底色, mut 边框色, children) in &mut q_btn {
        if 数据.禁用 == 搜索中 {
            continue;
        }
        数据.禁用 = 搜索中;
        let (新底色, 新边框, 文字色) = 常态配色(数据.样式, !搜索中);
        底色.0 = 新底色;
        边框色.set_all(新边框);
        let 目标文字 = if 搜索中 { "搜索中…" } else { "搜索" };
        for child in children {
            if let Ok(mut text) = q_text.get_mut(*child) {
                text.0 = 目标文字.to_string();
            }
            if let Ok(mut color) = q_text_color.get_mut(*child) {
                color.0 = 文字色;
            }
        }
    }
}

/// 搜索页提示同步 — 每帧回写提示文本（初始/搜索中/空结果/无队伍）
pub fn 搜索页_提示同步系统(
    搜索数据: Res<搜索数据>,
    会话数据: Res<会话数据>,
    mut q_tip: Query<&mut Text, With<搜索提示文本>>,
) {
    let 目标 = 搜索页_提示文案(&搜索数据, &会话数据);
    for mut text in &mut q_tip {
        if text.0 != 目标 {
            text.0 = 目标.clone();
        }
    }
}

/// 搜索页消息同步 — 每帧回写消息文本（发起挑战结果内联）
pub fn 搜索页_消息同步系统(
    搜索数据: Res<搜索数据>,
    mut q_msg: Query<&mut Text, With<搜索消息文本>>,
) {
    let 目标 = 搜索数据.消息.clone().unwrap_or_default();
    for mut text in &mut q_msg {
        if text.0 != 目标 {
            text.0 = 目标.clone();
        }
    }
}

/// 搜索页数据同步 — 版本变化时重建结果行（昵称 + 状态 + 挑战按钮）
///
/// 可挑战 = 状态==空闲 && 携行队伍非空（非空闲/空队伍 → 按钮禁用，不挂 交互按钮）
pub fn 搜索页_数据同步系统(
    mut commands: Commands,
    搜索数据: Res<搜索数据>,
    会话数据: Res<会话数据>,
    字体句柄: Res<字体句柄>,
    mut q_容器: Query<(Entity, &mut 搜索渲染版本), With<搜索结果容器>>,
) {
    let Ok((容器, mut 渲染版本)) = q_容器.single_mut() else {
        return;
    };
    if 渲染版本.0 == 搜索数据.版本 {
        return;
    }
    渲染版本.0 = 搜索数据.版本;
    // 重建全部行
    commands.entity(容器).despawn_children();
    let 字体 = 字体句柄.默认.clone();
    let 队伍非空 = !会话数据.携行队伍.is_empty();
    commands.entity(容器).with_children(|parent| {
        for 结果 in &搜索数据.结果 {
            spawn_搜索行(parent, 结果, &字体, 队伍非空);
        }
    });
}

/// 生成单个搜索结果行（昵称 + 状态徽章 + 发起挑战按钮）
///
/// 行内按钮为 300px 宽（BUTTON_WIDTH），与 昵称/状态 同排会溢出 350px 内容区——
/// 故行内改为**上下两段**：上段 昵称+状态（SpaceBetween），下段居中挑战按钮。
fn spawn_搜索行(
    parent: &mut ChildSpawnerCommands,
    结果: &玩家搜索结果,
    字体: &Handle<Font>,
    队伍非空: bool,
) {
    let 可挑战 = matches!(结果.状态, 玩家在线状态::空闲) && 队伍非空;
    let (状态文字, 状态色) = match 结果.状态 {
        玩家在线状态::空闲 => ("空闲", NEUTRAL),
        玩家在线状态::战斗中 => ("战斗中", WARNING),
    };
    parent
        .spawn((
            搜索行 { 用户id: 结果.用户id },
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                padding: UiRect::all(Val::Px(SPACING_XS)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(CARD_RADIUS)),
                ..default()
            },
            BackgroundColor(SURFACE),
            BorderColor::all(BORDER),
        ))
        .with_children(|row| {
            // 上段：昵称 + 状态（SpaceBetween）
            row.spawn((
                Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Row,
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                },
            ))
            .with_children(|top| {
                top.spawn((
                    Text::new(结果.昵称.clone()),
                    TextFont {
                        font: 字体.clone(),
                        font_size: FONT_H3,
                        ..default()
                    },
                    TextColor(TEXT_PRIMARY),
                ));
                // 状态徽章（文字为主通道 + 颜色辅助）
                top.spawn((
                    Text::new(状态文字),
                    TextFont {
                        font: 字体.clone(),
                        font_size: FONT_BODY,
                        ..default()
                    },
                    TextColor(状态色),
                ));
            });
            // 下段：发起挑战按钮（可挑战 = 空闲 && 队伍非空；300px 居中）
            let 按钮 = spawn_扁平按钮(row, "发起挑战", 字体, 按钮样式::次按钮, 可挑战);
            row.commands().entity(按钮).insert(挑战按钮 { 用户id: 结果.用户id });
        });
}

/// 搜索页卡片尺寸同步 — 随窗口 resize 更新卡片与按钮宽度
pub fn 搜索页_卡片尺寸同步系统(
    q_window: Query<&Window, With<PrimaryWindow>>,
    mut q_card: Query<&mut Node, With<搜索卡片>>,
    mut q_btn: Query<&mut Node, (With<交互按钮>, Without<搜索卡片>)>,
) {
    let Ok(窗口) = q_window.single() else {
        return;
    };
    let (卡片实际宽, 卡片实际高) = 搜索页_卡片尺寸(窗口.width(), 窗口.height());
    for mut node in &mut q_card {
        let 目标宽 = Val::Px(卡片实际宽);
        let 目标高 = Val::Px(卡片实际高);
        if node.width != 目标宽 {
            node.width = 目标宽;
        }
        if node.height != 目标高 {
            node.height = 目标高;
        }
    }
    let 内容宽 = 卡片实际宽 - 2.0 * 内容区X偏移;
    let 按钮目标宽 = Val::Px(内容宽.min(BUTTON_WIDTH));
    for mut node in &mut q_btn {
        if node.width != 按钮目标宽 {
            node.width = 按钮目标宽;
        }
    }
}

/// State::玩家搜索页 退出时调用 — despawn 页面树（搜索数据跨页保留：回主页再进时结果仍在）
pub fn on_exit_玩家搜索(
    mut commands: Commands,
    q_search: Query<Entity, With<玩家搜索根>>,
) {
    for entity in &q_search {
        commands.entity(entity).despawn_children().despawn();
    }
}

/// 搜索页 egui 输入 overlay（EguiPrimaryContextPass，run_if in_state(玩家搜索页)）
pub fn 搜索页_egui_输入框(
    mut contexts: EguiContexts,
    mut 搜索数据: ResMut<搜索数据>,
    q_window: Query<&Window, With<PrimaryWindow>>,
) {
    let ctx = contexts.ctx_mut().expect("无法获取 egui 上下文");
    let Ok(窗口) = q_window.single() else {
        return;
    };
    let (内容横坐标, 搜索输入框纵坐标, 输入框宽) = 搜索页_锚点(窗口.width(), 窗口.height());
    egui::Area::new(egui::Id::new("搜索页_搜索输入框"))
        .order(egui::Order::Foreground)
        .constrain(false)
        .fixed_pos(egui::pos2(内容横坐标, 搜索输入框纵坐标))
        .show(ctx, |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut 搜索数据.关键词)
                    .desired_width(输入框宽)
                    .margin(egui::Margin { left: 10, right: 10, top: 6, bottom: 6 })
                    .frame(false)
                    .hint_text("输入用户 ID 或昵称"),
            );
        });
}
