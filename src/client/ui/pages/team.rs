use bevy::prelude::*;

use crate::client::network_task::GUI指令;
use crate::common::creature::属相转索引;
use crate::common::types::{属相, 生灵实例, 设置携行队伍请求};
use crate::client::ui::components::{
    交互按钮, 队伍列表容器, 队伍提示文本, 队伍渲染版本, 队伍行, 队伍移除按钮, 携行队伍根,
};
use crate::client::ui::resources::{
    字体句柄, 会话数据, 生灵列表数据, 生灵模板缓存, 实例最大生命值, 网络通道, 队伍数据,
};
use crate::client::ui::theme::*;
use crate::client::ui::widgets::button::{按钮样式, spawn_扁平按钮};
use crate::client::ui::widgets::hp_bar::{spawn_hp条, spawn_hp数值};
use crate::client::ui::widgets::toast::通知类型;

use super::super::{UiPage, PVE消息};

/// 携行队伍管理页按钮标签（交互 System 按文字匹配；标签即契约，改动需同步两处）
pub const 按钮_返回主页: &str = "返回主页";
/// 队伍行内「移除」按钮标签（按文字匹配识别，点击触发移除并保存）
pub const 按钮_移除: &str = "移除";
/// 携行队伍最大数量
pub const 队伍上限: usize = 6;

/// State::携行队伍管理 进入时调用 — spawn 页面骨架（标题 / 队伍列表 / 返回主页）
///
/// 队伍行数据来自 `会话数据.携行队伍`（服务端权威），名称/属相/HP 从
/// `生灵列表数据` + `生灵模板缓存` 解析；进入时重新请求生灵列表以便解析名称。
pub fn on_enter_携行队伍管理(
    mut commands: Commands,
    网络通道: Res<网络通道>,
    会话数据: Res<会话数据>,
    字体句柄: Res<字体句柄>,
) {
    let 字体 = 字体句柄.默认.clone();
    // 重新请求生灵列表（名称/HP 解析需要；服务端权威）
    let _ = 网络通道.gui指令发送端.send(GUI指令::请求生灵列表);

    commands
        .spawn((
            携行队伍根,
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
                Text::new("携行队伍管理"),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_H1,
                    ..default()
                },
                TextColor(TEXT_PRIMARY),
            ));
            // ── 提示文本（队伍数量 / 服务器确认消息，由同步系统回写）──
            parent.spawn((
                队伍提示文本,
                Text::new(format!(
                    "已选 {}/{} 只生灵",
                    会话数据.携行队伍.len(),
                    队伍上限
                )),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_BODY,
                    ..default()
                },
                TextColor(TEXT_SECONDARY),
            ));
            // ── 队伍列表容器（固定高度 + 滚动；移除按钮点击后立即发更新请求）──
            parent.spawn((
                队伍列表容器,
                队伍渲染版本(u64::MAX, u64::MAX), // 首次进入必重建
                Node {
                    width: Val::Px(BUTTON_WIDTH + SPACING_LG),
                    height: Val::Px(300.0),
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::all(Val::Px(SPACING_SM)),
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(Val::Px(CARD_RADIUS)),
                    row_gap: Val::Px(SPACING_SM),
                    overflow: Overflow::scroll_y(),
                    ..default()
                },
                BackgroundColor(SURFACE),
                BorderColor::all(BORDER),
            ));
            parent.spawn(Node {
                height: Val::Px(SPACING_XS),
                ..default()
            });
            // ── 操作区 ──
            spawn_扁平按钮(parent, 按钮_返回主页, &字体, 按钮样式::次按钮, true);
        });
}

/// 队伍数据同步 System — 队伍版本或生灵列表版本变化时重建队伍行
///
/// 重建依据：`队伍渲染版本`（队伍版本, 生灵列表版本）与当前不一致即重建。
/// 名称/属相/HP 需 `生灵列表数据`（异步到达），故两个版本都纳入判断。
pub fn 队伍_数据同步系统(
    mut commands: Commands,
    队伍数据: Res<队伍数据>,
    生灵列表数据: Res<生灵列表数据>,
    会话数据: Res<会话数据>,
    模板缓存: Res<生灵模板缓存>,
    字体句柄: Res<字体句柄>,
    q_container: Query<(Entity, &队伍渲染版本), With<队伍列表容器>>,
    q_rows: Query<Entity, With<队伍行>>,
    mut q_提示: Query<&mut Text, With<队伍提示文本>>,
) {
    let Ok((容器, 已渲染版本)) = q_container.single() else {
        return;
    };
    let 当前版本 = (队伍数据.版本, 生灵列表数据.版本);
    if 已渲染版本.0 == 当前版本.0 && 已渲染版本.1 == 当前版本.1 {
        return;
    }
    let 字体 = 字体句柄.默认.clone();

    // 清空旧行
    for e in &q_rows {
        commands.entity(e).despawn();
    }
    // 提示文本（数量 + 服务器确认消息）
    for mut t in &mut q_提示 {
        let 基础 = format!("已选 {}/{} 只生灵", 会话数据.携行队伍.len(), 队伍上限);
        t.0 = match &队伍数据.消息 {
            Some(m) => format!("{基础} · {m}"),
            None => 基础,
        };
    }

    let 队伍ids = 会话数据.携行队伍.clone();
    let 全部实例 = 生灵列表数据.生灵列表.clone();
    if !队伍ids.is_empty() {
        commands.entity(容器).with_children(|parent| {
            for id in &队伍ids {
                if let Some(实例) = 全部实例.iter().find(|i| i.实例id == *id) {
                    spawn_队伍行(parent, 实例, &模板缓存, &字体);
                } else {
                    spawn_未知队伍行(parent, *id, &字体);
                }
            }
        });
    }
    commands
        .entity(容器)
        .insert(队伍渲染版本(当前版本.0, 当前版本.1));
}

/// 队伍交互 System — 「移除」按钮点击 → 立即发 设置携行队伍请求（服务器权威确认）
///
/// 移除在本地预览，待服务器确认后由桥接系统回写 `会话数据.携行队伍`；
/// 请求在途（`队伍数据.保存中`）时忽略重复点击，防重放。
pub fn 队伍_交互系统(
    mut q_移除: Query<(&Interaction, &队伍移除按钮), (Changed<Interaction>, With<交互按钮>)>,
    mut q_buttons: Query<
        (&Interaction, &Children),
        (Changed<Interaction>, With<交互按钮>, Without<队伍移除按钮>),
    >,
    q_text: Query<&Text>,
    网络通道: Res<网络通道>,
    会话数据: Res<会话数据>,
    mut 队伍数据: ResMut<队伍数据>,
    mut pve消息: MessageWriter<PVE消息>,
    mut next_page: ResMut<NextState<UiPage>>,
    state: Res<State<UiPage>>,
) {
    if *state.get() != UiPage::携行队伍管理 {
        return;
    }
    for (interaction, 移除) in &mut q_移除 {
        if *interaction != Interaction::Pressed {
            continue;
        }
        if 队伍数据.保存中 {
            continue; // 有在途请求，防重复提交
        }
        // 防呆：队伍只剩 1 只时禁止移除，避免发空列表被服务器拒绝导致「点了没效果+闪回」
        if 会话数据.携行队伍.len() <= 1 {
            pve消息.write(PVE消息 {
                类型: 通知类型::警示,
                标题: "携行队伍".into(),
                详情: "队伍至少需要 1 只生灵".into(),
            });
            continue;
        }
        // 计算移除后的候选队伍
        let 新队伍: Vec<u64> = 会话数据
            .携行队伍
            .iter()
            .copied()
            .filter(|&id| id != 移除.实例id)
            .collect();
        if 新队伍.len() == 会话数据.携行队伍.len() {
            continue; // 未找到该生灵，忽略
        }
        let _ = 网络通道.gui指令发送端.send(GUI指令::设置携行队伍(设置携行队伍请求 {
            生灵列表: 新队伍.clone(),
        }));
        队伍数据.保存中 = true;
        队伍数据.待确认队伍 = Some(新队伍);
        队伍数据.消息 = Some("正在提交队伍更新…".to_string());
        pve消息.write(PVE消息 {
            类型: 通知类型::信息,
            标题: "携行队伍".into(),
            详情: "已请求移除生灵，等待服务器确认".into(),
        });
    }
    // 扁平按钮（返回主页）
    for (interaction, children) in &mut q_buttons {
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

/// State::携行队伍管理 退出时调用 — despawn 整棵页面实体树
pub fn on_exit_携行队伍管理(
    mut commands: Commands,
    q_root: Query<Entity, With<携行队伍根>>,
) {
    for entity in &q_root {
        commands.entity(entity).despawn();
    }
}

/// 生成扁平队伍行：名称 + 属相徽章 + HP 条 + 移除按钮
fn spawn_队伍行(
    parent: &mut ChildSpawnerCommands,
    实例: &生灵实例,
    模板缓存: &生灵模板缓存,
    字体: &Handle<Font>,
) {
    let 显示名 = 实例
        .昵称
        .clone()
        .unwrap_or_else(|| 模板缓存.名称(实例.模板编号));
    let 属相 = 模板缓存.属相(实例.模板编号);
    let 属相底色 = 属相.clone().map(属相色_取色).unwrap_or(NEUTRAL);
    let 最大hp = 实例最大生命值(实例, 模板缓存);

    parent
        .spawn((
            队伍行 { 实例id: 实例.实例id },
            Node {
                width: Val::Percent(100.0),
                padding: UiRect::axes(Val::Px(SPACING_MD), Val::Px(SPACING_SM)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(BUTTON_RADIUS)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(SPACING_XS),
                ..default()
            },
            BackgroundColor(SURFACE_HIGH),
            BorderColor::all(BORDER),
        ))
        .with_children(|inner| {
            // 行首：名称 + 移除按钮（属相徽章独立成行，见下）
            inner
                .spawn((
                    Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Row,
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                ))
                .with_children(|head| {
                    head.spawn((
                        Text::new(显示名),
                        TextFont {
                            font: 字体.clone(),
                            font_size: FONT_H3,
                            ..default()
                        },
                        TextColor(TEXT_PRIMARY),
                    ));
                    // 移除按钮（交互 System 按 队伍移除按钮 标记识别）
                    head.spawn((
                        Button,
                        交互按钮,
                        队伍移除按钮 { 实例id: 实例.实例id },
                        Node {
                            padding: UiRect::axes(Val::Px(SPACING_SM), Val::Px(SPACING_XS)),
                            border: UiRect::all(Val::Px(1.0)),
                            border_radius: BorderRadius::all(Val::Px(BUTTON_RADIUS)),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        BackgroundColor(SURFACE),
                        BorderColor::all(DANGER),
                    ))
                    .with_children(|btn| {
                        btn.spawn((
                            Text::new(按钮_移除),
                            TextFont {
                                font: 字体.clone(),
                                font_size: FONT_BODY,
                                ..default()
                            },
                            TextColor(DANGER),
                        ));
                    });
                });
            // HP 条（战斗外满血）
            inner
                .spawn((
                    Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(SPACING_SM),
                        ..default()
                    },
                ))
                .with_children(|hprow| {
                    // HP 条 72%（配合 64px 数值区，总宽不超卡片内容区）
                    spawn_hp条(hprow, Val::Percent(72.0), 最大hp as f32, 最大hp as f32, true);
                    spawn_hp数值(hprow, 字体, 最大hp);
                });
            // 成长度（独立小字行，成长度是 u32 成长值，不是等级）
            inner.spawn((
                Text::new(format!("成长度：{}", 实例.成长度)),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_BODY,
                    ..default()
                },
                TextColor(TEXT_SECONDARY),
            ));
            // 属相徽章
            if let Some(a) = 属相 {
                inner
                    .spawn((
                        Node {
                            padding: UiRect::axes(Val::Px(SPACING_SM), Val::Px(SPACING_XS)),
                            border_radius: BorderRadius::all(Val::Px(BADGE_RADIUS)),
                            align_self: AlignSelf::FlexStart,
                            ..default()
                        },
                        BackgroundColor(属相底色.with_alpha(0.22)),
                    ))
                    .with_children(|badge| {
                        badge.spawn((
                            Text::new(属相名(a)),
                            TextFont {
                                font: 字体.clone(),
                                font_size: FONT_BODY,
                                ..default()
                            },
                            TextColor(属相底色),
                        ));
                    });
            }
        });
}

/// 未知队伍行（生灵列表尚未到达或数据缺失时占位）
fn spawn_未知队伍行(
    parent: &mut ChildSpawnerCommands,
    实例id: u64,
    字体: &Handle<Font>,
) {
    parent
        .spawn((
            队伍行 { 实例id },
            Node {
                width: Val::Percent(100.0),
                padding: UiRect::axes(Val::Px(SPACING_MD), Val::Px(SPACING_SM)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(BUTTON_RADIUS)),
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(SURFACE_HIGH),
            BorderColor::all(BORDER),
        ))
        .with_children(|inner| {
            inner.spawn((
                Text::new(format!("#{实例id}")),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_BODY,
                    ..default()
                },
                TextColor(TEXT_SECONDARY),
            ));
            inner
                .spawn((
                    Button,
                    交互按钮,
                    队伍移除按钮 { 实例id },
                    Node {
                        padding: UiRect::axes(Val::Px(SPACING_SM), Val::Px(SPACING_XS)),
                        border: UiRect::all(Val::Px(1.0)),
                        border_radius: BorderRadius::all(Val::Px(BUTTON_RADIUS)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(SURFACE),
                    BorderColor::all(DANGER),
                ))
                .with_children(|btn| {
                    btn.spawn((
                        Text::new(按钮_移除),
                        TextFont {
                            font: 字体.clone(),
                            font_size: FONT_BODY,
                            ..default()
                        },
                        TextColor(DANGER),
                    ));
                });
        });
}

fn 属相色_取色(a: 属相) -> Color {
    属相色[属相转索引(&a)]
}

fn 属相名(a: 属相) -> String {
    crate::common::creature::属相转字符串(&a).to_string()
}
