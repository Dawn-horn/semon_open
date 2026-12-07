use bevy::prelude::*;

use crate::client::network_task::GUI指令;
use crate::common::creature::{属相转索引, 属相转字符串};
use crate::common::types::{属相, 生灵实例};
use crate::client::ui::components::{
    交互按钮, 生灵列表根, 生灵列表滚动容器, 生灵列表提示文本, 生灵行, 生灵列表渲染版本,
};
use crate::client::ui::resources::{
    字体句柄, 当前生灵数据, 生灵列表数据, 生灵模板缓存, 实例最大生命值, 网络通道,
};
use crate::client::ui::theme::*;
use crate::client::ui::widgets::button::{按钮样式, spawn_扁平按钮};
use crate::client::ui::widgets::hp_bar::{spawn_hp条, spawn_hp数值};

use super::super::UiPage;

/// 生灵列表页按钮标签（交互 System 按文字匹配跳转；标签即契约，改动需同步两处）
pub const 按钮_返回主页: &str = "返回主页";

/// State::生灵列表 进入时调用 — spawn 页面骨架（标题 / 提示 / 滚动容器 / 返回按钮）
///
/// 每次进入都向服务端重新请求列表（服务端权威）；已缓存数据先展示，
/// 响应到达后由 `生灵列表_数据同步系统`（版本变化）重建列表行。
pub fn on_enter_生灵列表(
    mut commands: Commands,
    网络通道: Res<网络通道>,
    生灵列表数据: Res<生灵列表数据>,
    字体句柄: Res<字体句柄>,
) {
    let 字体 = 字体句柄.默认.clone();
    let _ = 网络通道.gui指令发送端.send(GUI指令::请求生灵列表);

    commands
        .spawn((
            生灵列表根,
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
                Text::new("我的生灵"),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_H1,
                    ..default()
                },
                TextColor(TEXT_PRIMARY),
            ));
            // ── 提示文本（加载中/条目数，由同步系统回写）──
            parent.spawn((
                生灵列表提示文本,
                Text::new(if 生灵列表数据.已加载 {
                    String::new()
                } else {
                    "正在加载生灵列表…".to_string()
                }),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_BODY,
                    ..default()
                },
                TextColor(TEXT_SECONDARY),
            ));
            // ── 滚动容器：固定高度 + Overflow::scroll_y（验证标准 3.1：30 条滚动流畅）──
            parent.spawn((
                生灵列表滚动容器,
                生灵列表渲染版本(u64::MAX), // 首次进入必重建
                Node {
                    width: Val::Px(BUTTON_WIDTH + SPACING_LG),
                    height: Val::Px(430.0),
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

/// 生灵列表数据同步 System — `生灵列表数据.版本` 变化时重建滚动容器下的列表行
///
/// 重建依据：滚动容器上的 `生灵列表渲染版本` 与数据版本不一致即重建。
/// 首次进入（版本 u64::MAX）与响应到达（桥接 +1）都会触发；版本一致则跳过（不干扰 hover/点击）。
pub fn 生灵列表_数据同步系统(
    mut commands: Commands,
    生灵列表数据: Res<生灵列表数据>,
    模板缓存: Res<生灵模板缓存>,
    字体句柄: Res<字体句柄>,
    q_container: Query<(Entity, &生灵列表渲染版本), With<生灵列表滚动容器>>,
    q_rows: Query<Entity, With<生灵行>>,
    mut q_提示: Query<&mut Text, With<生灵列表提示文本>>,
) {
    let Ok((容器, 已渲染版本)) = q_container.single() else {
        return;
    };
    if 已渲染版本.0 == 生灵列表数据.版本 {
        return;
    }
    let 字体 = 字体句柄.默认.clone();

    // 清空旧行（despawn 级联子树）
    for e in &q_rows {
        commands.entity(e).despawn();
    }
    // 提示文本
    for mut t in &mut q_提示 {
        t.0 = if !生灵列表数据.已加载 {
            "正在加载生灵列表…".to_string()
        } else if 生灵列表数据.生灵列表.is_empty() {
            "暂无生灵，快去捕获吧！".to_string()
        } else {
            format!("共 {} 只生灵（可滚动）", 生灵列表数据.生灵列表.len())
        };
    }

    if 生灵列表数据.已加载 {
        let 列表 = 生灵列表数据.生灵列表.clone();
        commands.entity(容器).with_children(|parent| {
            for 实例 in &列表 {
                spawn_生灵行(parent, 实例, &模板缓存, &字体);
            }
        });
    }
    commands.entity(容器).insert(生灵列表渲染版本(生灵列表数据.版本));
}

/// 列表行 hover 反馈（行不挂 按钮数据，自建轻量悬停：底色 OVERLAY）
pub fn 生灵行悬停系统(
    mut q: Query<
        (&Interaction, &mut BackgroundColor),
        (Changed<Interaction>, With<生灵行>),
    >,
) {
    for (interaction, mut bg) in &mut q {
        bg.0 = match *interaction {
            Interaction::Hovered | Interaction::Pressed => OVERLAY,
            _ => SURFACE_HIGH,
        };
    }
}

/// 生灵列表交互 System — 点击行 → 设当前生灵 + 请求详情 + 切详情页；返回主页
pub fn 生灵列表_交互系统(
    mut q_rows: Query<(&Interaction, &生灵行), (Changed<Interaction>, With<交互按钮>)>,
    mut q_buttons: Query<
        (&Interaction, &Children),
        (Changed<Interaction>, With<交互按钮>, Without<生灵行>),
    >,
    q_text: Query<&Text>,
    网络通道: Res<网络通道>,
    mut 当前生灵数据: ResMut<当前生灵数据>,
    mut next_page: ResMut<NextState<UiPage>>,
    state: Res<State<UiPage>>,
) {
    if *state.get() != UiPage::生灵列表 {
        return;
    }
    // 生灵行点击 → 详情
    for (interaction, 行) in &mut q_rows {
        if *interaction != Interaction::Pressed {
            continue;
        }
        当前生灵数据.实例id = Some(行.实例id);
        let _ = 网络通道.gui指令发送端.send(GUI指令::请求生灵详情(行.实例id));
        next_page.set(UiPage::生灵详情);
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

/// State::生灵列表 退出时调用 — despawn 整棵页面实体树（Bevy 0.18 despawn 级联子树）
pub fn on_exit_生灵列表(
    mut commands: Commands,
    q_root: Query<Entity, With<生灵列表根>>,
) {
    for entity in &q_root {
        commands.entity(entity).despawn();
    }
}

/// 生成扁平生灵行卡片：名称 + 属相徽章 + HP 条 + 成长度（规范 §2：Node+BackgroundColor+Border）
fn spawn_生灵行(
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

    let mut row = parent.spawn((
        生灵行 { 实例id: 实例.实例id },
        Button,
        交互按钮,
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
    ));

    row.with_children(|inner| {
        // ── 行首：名称 + 属相徽章（生灵实例无等级字段，徽章仅显示属相）──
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
                head.spawn((
                    Node {
                        padding: UiRect::axes(Val::Px(SPACING_SM), Val::Px(SPACING_XS)),
                        border_radius: BorderRadius::all(Val::Px(BADGE_RADIUS)),
                        ..default()
                    },
                    BackgroundColor(属相底色.with_alpha(0.22)),
                ))
                .with_children(|badge| {
                    badge.spawn((
                        Text::new(属相名(属相)),
                        TextFont {
                            font: 字体.clone(),
                            font_size: FONT_BODY,
                            ..default()
                        },
                        TextColor(属相底色),
                    ));
                });
            });
        // ── HP 条 + 数值（战斗外满血，当前=最大）──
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
        // ── 成长度（独立小字行，成长度是 u32 成长值，不是等级）──
        inner.spawn((
            Text::new(format!("成长度：{}", 实例.成长度)),
            TextFont {
                font: 字体.clone(),
                font_size: FONT_BODY,
                ..default()
            },
            TextColor(TEXT_SECONDARY),
        ));
    });
}

/// 属相 → 主题属相色（13 属相，低饱和辅助色）
fn 属相色_取色(a: 属相) -> Color {
    属相色[属相转索引(&a)]
}

/// 属相 → 中文名
fn 属相名(a: Option<属相>) -> String {
    a.map(|x| 属相转字符串(&x).to_string())
        .unwrap_or_else(|| "未知".to_string())
}
