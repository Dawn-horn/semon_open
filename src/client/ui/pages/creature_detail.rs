use bevy::prelude::*;

use crate::client::network_task::GUI指令;
use crate::common::creature::{属相顺序, 属相转索引, 属相转字符串};
use crate::common::types::{
    精准度, 技巧, 技巧类型, 属相, 成长阶段, 损伤状态类型, 生灵实例, 重症阈值, 轻症阈值,
};
use crate::client::ui::components::{
    交互按钮, 调整技巧计数文本, 调整技巧弹窗, 调整技巧行, 调整技巧提示文本, 生灵详情内容,
    生灵详情根, 生灵详情渲染版本,
};
use crate::client::ui::resources::{
    克制矩阵资源, 字体句柄, 当前生灵数据, 调整技巧数据, 生灵详情数据, 生灵模板缓存,
    实例最大生命值, 网络通道,
};
use crate::client::ui::theme::*;
use crate::client::ui::widgets::button::{按钮样式, spawn_扁平按钮};
use crate::client::ui::widgets::hp_bar::{spawn_hp条, spawn_hp数值};
use crate::client::ui::widgets::injury_badge::{spawn_损伤徽章, 损伤程度};
use crate::client::ui::widgets::modal::spawn_弹窗_内容;

use super::super::UiPage;

/// 生灵详情页按钮标签（交互 System 按文字匹配；标签即契约，改动需同步两处）
pub const 按钮_返回列表: &str = "返回生灵列表";
pub const 按钮_调整技巧: &str = "调整常用技巧";
pub const 按钮_确认调整: &str = "确认调整";
pub const 按钮_取消调整: &str = "取消";

/// 常用技巧上限（与协议「常用技巧最多4个技巧ID」一致）
const 常用技巧上限: usize = 4;

/// State::生灵详情 进入时调用 — spawn 页面骨架（标题 / 内容滚动容器 / 返回列表）
///
/// 按 `当前生灵数据.实例id` 请求详情；内容由 `生灵详情_数据同步系统` 按版本重建。
/// 弹窗状态（显示/选中/等待）在进入时复位。
pub fn on_enter_生灵详情(
    mut commands: Commands,
    当前生灵数据: Res<当前生灵数据>,
    网络通道: Res<网络通道>,
    字体句柄: Res<字体句柄>,
    mut 调整技巧数据: ResMut<调整技巧数据>,
) {
    let 字体 = 字体句柄.默认.clone();
    // 复位弹窗状态（每次进入详情页重新开始）
    调整技巧数据.显示弹窗 = false;
    调整技巧数据.选中技巧.clear();
    调整技巧数据.等待中 = false;
    // 按当前选中生灵请求详情（数据未到前内容区显示加载中）
    if let Some(id) = 当前生灵数据.实例id {
        let _ = 网络通道.gui指令发送端.send(GUI指令::请求生灵详情(id));
    }

    commands
        .spawn((
            生灵详情根,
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
                Text::new("生灵详情"),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_H1,
                    ..default()
                },
                TextColor(TEXT_PRIMARY),
            ));
            // ── 内容滚动容器（数据到达后由同步系统重建，超长内容可滚动）──
            parent.spawn((
                生灵详情内容,
                生灵详情渲染版本(u64::MAX), // 首次进入必重建
                Node {
                    width: Val::Px(560.0),
                    height: Val::Px(390.0),
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::all(Val::Px(SPACING_MD)),
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(Val::Px(CARD_RADIUS)),
                    row_gap: Val::Px(SPACING_SM),
                    overflow: Overflow::scroll_y(),
                    ..default()
                },
                BackgroundColor(SURFACE),
                BorderColor::all(BORDER),
            ));
            // ── 操作区 ──
            spawn_扁平按钮(parent, 按钮_返回列表, &字体, 按钮样式::次按钮, true);
        });
}

/// 生灵详情数据同步 System — `生灵详情数据.版本` 变化时重建内容区
///
/// 数据实例 id 与当前选中不一致（如从生灵 A 切到 B 时 A 的响应仍在途）→ 显示加载中并重新请求。
/// 一致则重建完整详情：属性卡片 / 克制 / 损伤 / 已学技巧 / 常用技巧 / 调整按钮。
pub fn 生灵详情_数据同步系统(
    mut commands: Commands,
    生灵详情数据: Res<生灵详情数据>,
    模板缓存: Res<生灵模板缓存>,
    克制矩阵: Res<克制矩阵资源>,
    当前生灵数据: Res<当前生灵数据>,
    网络通道: Res<网络通道>,
    字体句柄: Res<字体句柄>,
    q_container: Query<(Entity, &生灵详情渲染版本), With<生灵详情内容>>,
) {
    let Ok((容器, 已渲染版本)) = q_container.single() else {
        return;
    };
    if 已渲染版本.0 == 生灵详情数据.版本 {
        return;
    }
    // 清空旧内容（despawn_children 级联子树）
    commands.entity(容器).despawn_children();
    let 字体 = 字体句柄.默认.clone();

    let 数据id = 生灵详情数据.实例.as_ref().map(|i| i.实例id);
    if 数据id != 当前生灵数据.实例id {
        // 数据未就绪或属于上一个生灵：显示加载中并重新请求
        if let Some(id) = 当前生灵数据.实例id {
            let _ = 网络通道.gui指令发送端.send(GUI指令::请求生灵详情(id));
        }
        commands.entity(容器).with_children(|parent| {
            parent.spawn((
                Text::new("正在加载生灵详情…"),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_BODY,
                    ..default()
                },
                TextColor(TEXT_SECONDARY),
            ));
        });
        commands
            .entity(容器)
            .insert(生灵详情渲染版本(生灵详情数据.版本));
        return;
    }

    if let Some(实例) = 生灵详情数据.实例.clone() {
        let 属相 = 模板缓存.属相(实例.模板编号);
        let 最大hp = 实例最大生命值(&实例, &模板缓存);
        let 常用技巧id = 实例.常用技巧.clone();
        commands.entity(容器).with_children(|parent| {
            // ── 名称 + 属相徽章 ──
            parent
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
                        Text::new(生灵显示名(&实例, &模板缓存)),
                        TextFont {
                            font: 字体.clone(),
                            font_size: FONT_H3,
                            ..default()
                        },
                        TextColor(TEXT_PRIMARY),
                    ));
                    if let Some(a) = 属相.clone() {
                        head.spawn((
                            Node {
                                padding: UiRect::axes(Val::Px(SPACING_SM), Val::Px(SPACING_XS)),
                                border_radius: BorderRadius::all(Val::Px(BADGE_RADIUS)),
                                ..default()
                            },
                            BackgroundColor(属相色_取色(a.clone()).with_alpha(0.22)),
                        ))
                        .with_children(|badge| {
                            badge.spawn((
                                Text::new(属相名(Some(a.clone()))),
                                TextFont {
                                    font: 字体.clone(),
                                    font_size: FONT_BODY,
                                    ..default()
                                },
                                TextColor(属相色_取色(a.clone())),
                            ));
                        });
                    }
                });
            // ── HP 条 + 数值 ──
            parent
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
                    // HP 条 78%（配合 64px 数值区，总宽不超卡片内容区）
                    spawn_hp条(hprow, Val::Percent(78.0), 最大hp as f32, 最大hp as f32, true);
                    spawn_hp数值(hprow, &字体, 最大hp);
                });
            // ── 属性卡片 ──
            spawn_属性卡片(parent, &字体, "模板编号", &实例.模板编号.to_string());
            spawn_属性卡片(parent, &字体, "成长阶段", &阶段名(&实例.成长阶段));
            spawn_属性卡片(parent, &字体, "成长度", &实例.成长度.to_string());
            spawn_属性卡片(parent, &字体, "经验值", &实例.经验值.to_string());
            spawn_属性卡片(parent, &字体, "孵化进度", &format!("{}/10", 实例.孵化进度));
            spawn_属性卡片(parent, &字体, "喜好", &format!("{} 号", 实例.喜好));
            spawn_属性卡片(
                parent,
                &字体,
                "天赋值",
                &格式六项(&实例.天赋值, "物/能/甲/抗/敏/生"),
            );
            spawn_属性卡片(
                parent,
                &字体,
                "练习度",
                &格式六项(&实例.练习度, "物/能/甲/抗/敏/生"),
            );
            // ── 克制 ──
            spawn_克制卡片(parent, &字体, &克制矩阵.0, 属相.clone());
            // ── 损伤状态 ──
            spawn_损伤区(parent, &实例, &字体);
            // ── 已学技巧 ──
            spawn_技巧区(parent, &生灵详情数据.已解锁技巧, &字体);
            // ── 常用技巧（当前）──
            spawn_常用技巧区(parent, &生灵详情数据.已解锁技巧, &常用技巧id, &字体);
            // ── 调整常用技巧按钮（蛋阶段不可调整）──
            if 实例.成长阶段 != 成长阶段::蛋 {
                parent.spawn(Node {
                    height: Val::Px(SPACING_XS),
                    ..default()
                });
                spawn_扁平按钮(parent, 按钮_调整技巧, &字体, 按钮样式::次按钮, true);
            }
        });
    }
    commands
        .entity(容器)
        .insert(生灵详情渲染版本(生灵详情数据.版本));
}

/// 生灵详情交互 System — 返回列表 / 打开调整技巧弹窗 / 弹窗内选择、确认、取消
pub fn 生灵详情_交互系统(
    mut q_buttons: Query<
        (&Interaction, &Children),
        (Changed<Interaction>, With<交互按钮>, Without<调整技巧行>),
    >,
    mut q_技巧行: Query<(&Interaction, &调整技巧行), (Changed<Interaction>, With<交互按钮>)>,
    q_text: Query<&Text>,
    网络通道: Res<网络通道>,
    生灵详情数据: Res<生灵详情数据>,
    当前生灵数据: Res<当前生灵数据>,
    mut 调整技巧数据: ResMut<调整技巧数据>,
    mut next_page: ResMut<NextState<UiPage>>,
    state: Res<State<UiPage>>,
) {
    if *state.get() != UiPage::生灵详情 {
        return;
    }
    // 弹窗内技巧选择行：切换勾选（上限 常用技巧上限）
    for (interaction, 行) in &mut q_技巧行 {
        if *interaction != Interaction::Pressed {
            continue;
        }
        let 已选中 = 调整技巧数据.选中技巧.contains(&行.技巧id);
        if 已选中 {
            调整技巧数据.选中技巧.retain(|&id| id != 行.技巧id);
        } else if 调整技巧数据.选中技巧.len() < 常用技巧上限 {
            调整技巧数据.选中技巧.push(行.技巧id);
        }
    }
    // 扁平按钮（返回列表 / 调整技巧 / 确认 / 取消）
    for (interaction, children) in &mut q_buttons {
        if *interaction != Interaction::Pressed {
            continue;
        }
        for child in children {
            if let Ok(text) = q_text.get(*child) {
                match text.0.as_str() {
                    按钮_返回列表 => next_page.set(UiPage::生灵列表),
                    按钮_调整技巧 => {
                        // 预选当前常用技巧
                        调整技巧数据.选中技巧 = 生灵详情数据
                            .实例
                            .as_ref()
                            .map(|i| i.常用技巧.clone())
                            .unwrap_or_default();
                        调整技巧数据.显示弹窗 = true;
                    }
                    按钮_确认调整 => {
                        if 调整技巧数据.等待中 {
                            break;
                        }
                        let Some(实例id) = 当前生灵数据.实例id else {
                            break;
                        };
                        let _ = 网络通道.gui指令发送端.send(GUI指令::调整常用技巧 {
                            实例id,
                            技巧列表: 调整技巧数据.选中技巧.clone(),
                        });
                        调整技巧数据.等待中 = true;
                    }
                    按钮_取消调整 => {
                        调整技巧数据.显示弹窗 = false;
                        调整技巧数据.选中技巧.clear();
                    }
                    _ => {}
                }
                break;
            }
        }
    }
}

/// 调整技巧弹窗管理 System — 按 `调整技巧数据.显示弹窗` spawn/despawn 弹窗
///
/// 弹窗内容：计数文本 + 技巧多选列表（滚动）+ 确认/取消按钮；
/// 遮罩 GlobalZIndex(1000) 阻断底层页面点击，勾选态由 `生灵详情_弹窗同步系统` 每帧同步。
pub fn 生灵详情_技巧弹窗系统(
    mut commands: Commands,
    调整技巧数据: Res<调整技巧数据>,
    生灵详情数据: Res<生灵详情数据>,
    字体句柄: Res<字体句柄>,
    q_root: Query<Entity, With<生灵详情根>>,
    q_modal: Query<Entity, With<调整技巧弹窗>>,
) {
    let 弹窗存在 = q_modal.iter().next().is_some();
    if !调整技巧数据.显示弹窗 {
        if 弹窗存在 {
            for e in &q_modal {
                commands.entity(e).despawn();
            }
        }
        return;
    }
    if 弹窗存在 {
        return; // 已存在，勾选态由同步系统更新
    }
    let Some(根) = q_root.iter().next() else {
        return;
    };
    let 字体 = 字体句柄.默认.clone();
    let 已解锁 = 生灵详情数据.已解锁技巧.clone();
    let 当前选中 = 调整技巧数据.选中技巧.clone();

    let mut 弹窗实体: Option<Entity> = None;
    commands.entity(根).with_children(|parent| {
        let overlay = spawn_弹窗_内容(parent, "调整常用技巧", &字体, |panel, 字体| {
            // ── 已选计数 ──
            panel.spawn((
                调整技巧计数文本,
                Text::new(format!("已选 {}/{}", 当前选中.len(), 常用技巧上限)),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_BODY,
                    ..default()
                },
                TextColor(TEXT_SECONDARY),
            ));
            // ── 技巧多选列表（滚动）──
            panel
                .spawn((
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(200.0),
                        flex_direction: FlexDirection::Column,
                        border: UiRect::all(Val::Px(1.0)),
                        border_radius: BorderRadius::all(Val::Px(BUTTON_RADIUS)),
                        padding: UiRect::all(Val::Px(SPACING_SM)),
                        row_gap: Val::Px(SPACING_XS),
                        overflow: Overflow::scroll_y(),
                        ..default()
                    },
                    BackgroundColor(BG_BASE.with_alpha(0.35)),
                    BorderColor::all(BORDER),
                ))
                .with_children(|list| {
                    if 已解锁.is_empty() {
                        list.spawn((
                            Text::new("暂无已学技巧"),
                            TextFont {
                                font: 字体.clone(),
                                font_size: FONT_BODY,
                                ..default()
                            },
                            TextColor(TEXT_DISABLED),
                        ));
                    } else {
                        for 技巧 in &已解锁 {
                            let 已选中 = 当前选中.contains(&技巧.id);
                            let 已满 = 当前选中.len() >= 常用技巧上限;
                            spawn_技巧行(list, 技巧, 已选中, 已选中 || !已满, 字体);
                        }
                    }
                });
            // ── 提示（等待中）──
            panel.spawn((
                调整技巧提示文本,
                Text::new(String::new()),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_BODY,
                    ..default()
                },
                TextColor(WARNING),
            ));
            // ── 确认 / 取消 ──
            panel
                .spawn((
                    Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Row,
                        justify_content: JustifyContent::SpaceBetween,
                        column_gap: Val::Px(SPACING_MD),
                        ..default()
                    },
                ))
                .with_children(|btns| {
                    spawn_弹窗按钮(btns, 按钮_确认调整, 字体);
                    spawn_弹窗按钮(btns, 按钮_取消调整, 字体);
                });
        });
        弹窗实体 = Some(overlay);
    });
    if let Some(overlay) = 弹窗实体 {
        commands.entity(overlay).insert(调整技巧弹窗);
    }
}

/// 弹窗同步 System — 每帧同步计数文本 / 行勾选高亮 / 等待提示
pub fn 生灵详情_弹窗同步系统(
    调整技巧数据: Res<调整技巧数据>,
    mut q_计数: Query<&mut Text, With<调整技巧计数文本>>,
    mut q_行: Query<(&调整技巧行, &mut BackgroundColor, &mut BorderColor)>,
    mut q_提示: Query<&mut Text, (With<调整技巧提示文本>, Without<调整技巧计数文本>)>,
) {
    for mut t in &mut q_计数 {
        t.0 = format!("已选 {}/{}", 调整技巧数据.选中技巧.len(), 常用技巧上限);
    }
    for (行, mut 底色, mut 边框) in &mut q_行 {
        let 已选中 = 调整技巧数据.选中技巧.contains(&行.技巧id);
        底色.0 = if 已选中 { OVERLAY } else { SURFACE_HIGH };
        边框.set_all(if 已选中 { ACCENT } else { BORDER });
    }
    for mut t in &mut q_提示 {
        t.0 = if 调整技巧数据.等待中 {
            "正在提交，请稍候…".to_string()
        } else {
            String::new()
        };
    }
}

/// State::生灵详情 退出时调用 — despawn 整棵页面实体树（弹窗随树级联清理）
pub fn on_exit_生灵详情(
    mut commands: Commands,
    q_root: Query<Entity, With<生灵详情根>>,
) {
    for entity in &q_root {
        commands.entity(entity).despawn();
    }
}

// ═══════════════════════════════════════════
// 详情内容构建辅助
// ═══════════════════════════════════════════

fn spawn_属性卡片(
    parent: &mut ChildSpawnerCommands,
    字体: &Handle<Font>,
    标签: &str,
    值: &str,
) {
    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                padding: UiRect::axes(Val::Px(SPACING_SM), Val::Px(SPACING_XS)),
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(BG_BASE.with_alpha(0.25)),
        ))
        .with_children(|card| {
            card.spawn((
                Text::new(标签),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_BODY,
                    ..default()
                },
                TextColor(TEXT_SECONDARY),
            ));
            card.spawn((
                Text::new(值),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_BODY,
                    ..default()
                },
                TextColor(TEXT_PRIMARY),
            ));
        });
}

/// 克制卡片：攻击方为生灵属相时，对 13 属相的克制倍率 → 强克（2.0）/ 乏力（0.5/0）
fn spawn_克制卡片(
    parent: &mut ChildSpawnerCommands,
    字体: &Handle<Font>,
    矩阵: &crate::common::creature::克制矩阵,
    属相: Option<属相>,
) {
    let Some(攻击属相) = 属相 else {
        return;
    };
    let mut 强克 = Vec::new();
    let mut 乏力 = Vec::new();
    for 防御属相 in 属相顺序 {
        let 倍率 = 矩阵.查询克制倍率(&攻击属相, &防御属相);
        if 倍率 >= 2.0 {
            强克.push(属相转字符串(&防御属相));
        } else if 倍率 <= 0.5 {
            乏力.push(属相转字符串(&防御属相));
        }
    }
    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                padding: UiRect::axes(Val::Px(SPACING_SM), Val::Px(SPACING_XS)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(SPACING_XS),
                ..default()
            },
            BackgroundColor(BG_BASE.with_alpha(0.25)),
        ))
        .with_children(|card| {
            card.spawn((
                Text::new("克制"),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_BODY,
                    ..default()
                },
                TextColor(TEXT_SECONDARY),
            ));
            card.spawn((
                Text::new(if 强克.is_empty() {
                    "攻击克制：无".to_string()
                } else {
                    format!("攻击克制（2.0×）：{}", 强克.join("、"))
                }),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_BODY,
                    ..default()
                },
                TextColor(SUCCESS),
            ));
            card.spawn((
                Text::new(if 乏力.is_empty() {
                    "攻击乏力：无".to_string()
                } else {
                    format!("攻击乏力（0.5×）：{}", 乏力.join("、"))
                }),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_BODY,
                    ..default()
                },
                TextColor(DANGER),
            ));
        });
}

/// 损伤状态区：损伤值表 → 损伤徽章（轻症/重症按阈值判定）
fn spawn_损伤区(
    parent: &mut ChildSpawnerCommands,
    实例: &生灵实例,
    字体: &Handle<Font>,
) {
    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                padding: UiRect::axes(Val::Px(SPACING_SM), Val::Px(SPACING_XS)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(SPACING_XS),
                ..default()
            },
            BackgroundColor(BG_BASE.with_alpha(0.25)),
        ))
        .with_children(|card| {
            card.spawn((
                Text::new("损伤状态"),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_BODY,
                    ..default()
                },
                TextColor(TEXT_SECONDARY),
            ));
            let 损伤列表: Vec<_> = 实例
                .损伤值表
                .iter()
                .filter(|(_, v)| **v >= 轻症阈值)
                .map(|(t, &v)| (t.clone(), v))
                .collect();
            if 损伤列表.is_empty() {
                card.spawn((
                    Text::new("无"),
                    TextFont {
                        font: 字体.clone(),
                        font_size: FONT_BODY,
                        ..default()
                    },
                    TextColor(TEXT_PRIMARY),
                ));
            } else {
                card.spawn((
                    Node {
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(SPACING_SM),
                        ..default()
                    },
                ))
                .with_children(|徽章行| {
                    for (类型, 值) in &损伤列表 {
                        let 程度 = if *值 >= 重症阈值 {
                            损伤程度::重症
                        } else {
                            损伤程度::轻症
                        };
                        spawn_损伤徽章(徽章行, 损伤名(类型), 程度, *值, 字体);
                    }
                });
            }
        });
}

/// 已学技巧区：每个技巧一张小卡片（名称/类型/属相/怒气消耗/精准度）
fn spawn_技巧区(
    parent: &mut ChildSpawnerCommands,
    已解锁: &[技巧],
    字体: &Handle<Font>,
) {
    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                padding: UiRect::axes(Val::Px(SPACING_SM), Val::Px(SPACING_XS)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(SPACING_XS),
                ..default()
            },
            BackgroundColor(BG_BASE.with_alpha(0.25)),
        ))
        .with_children(|card| {
            card.spawn((
                Text::new(format!("已学技巧（{}）", 已解锁.len())),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_BODY,
                    ..default()
                },
                TextColor(TEXT_SECONDARY),
            ));
            if 已解锁.is_empty() {
                card.spawn((
                    Text::new("暂无已学技巧"),
                    TextFont {
                        font: 字体.clone(),
                        font_size: FONT_BODY,
                        ..default()
                    },
                    TextColor(TEXT_PRIMARY),
                ));
            } else {
                for 技巧 in 已解锁 {
                    card.spawn((
                        Node {
                            width: Val::Percent(100.0),
                            padding: UiRect::all(Val::Px(SPACING_XS)),
                            border: UiRect::all(Val::Px(1.0)),
                            border_radius: BorderRadius::all(Val::Px(BUTTON_RADIUS)),
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(SPACING_XS),
                            ..default()
                        },
                        BackgroundColor(SURFACE_HIGH),
                        BorderColor::all(BORDER),
                    ))
                    .with_children(|技| {
                        技.spawn((
                            Text::new(&技巧.名称),
                            TextFont {
                                font: 字体.clone(),
                                font_size: FONT_BODY,
                                ..default()
                            },
                            TextColor(TEXT_PRIMARY),
                        ));
                        技.spawn((
                            Text::new(format!(
                                "{} · {} · 怒{} · 精准{}",
                                技巧类型名(&技巧.类型),
                                属相名(技巧.属相.clone()),
                                技巧.怒气消耗,
                                精准度名(&技巧.精准度),
                            )),
                            TextFont {
                                font: 字体.clone(),
                                font_size: FONT_BODY,
                                ..default()
                            },
                            TextColor(TEXT_SECONDARY),
                        ));
                    });
                }
            }
        });
}

/// 常用技巧（当前）：展示已选技巧名
fn spawn_常用技巧区(
    parent: &mut ChildSpawnerCommands,
    已解锁: &[技巧],
    常用技巧id: &[u32],
    字体: &Handle<Font>,
) {
    let 常用名: Vec<String> = 常用技巧id
        .iter()
        .filter_map(|id| 已解锁.iter().find(|t| t.id == *id))
        .map(|t| t.名称.clone())
        .collect();
    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                padding: UiRect::axes(Val::Px(SPACING_SM), Val::Px(SPACING_XS)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(SPACING_XS),
                ..default()
            },
            BackgroundColor(BG_BASE.with_alpha(0.25)),
        ))
        .with_children(|card| {
            card.spawn((
                Text::new("常用技巧"),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_BODY,
                    ..default()
                },
                TextColor(TEXT_SECONDARY),
            ));
            card.spawn((
                Text::new(if 常用名.is_empty() {
                    "未设置".to_string()
                } else {
                    常用名.join("、")
                }),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_BODY,
                    ..default()
                },
                TextColor(TEXT_PRIMARY),
            ));
        });
}

/// 弹窗内技巧选择行：已选中/可操作 → 挂 Button+交互按钮；不可操作（已满且未选中）→ 灰字禁用
fn spawn_技巧行(
    parent: &mut ChildSpawnerCommands,
    技巧: &技巧,
    已选中: bool,
    可操作: bool,
    字体: &Handle<Font>,
) {
    let (底色, 边框色, 文字色) = if 可操作 {
        (if 已选中 { OVERLAY } else { SURFACE_HIGH }, BORDER, TEXT_PRIMARY)
    } else {
        (SURFACE_HIGH, BORDER, TEXT_DISABLED)
    };
    let mut row = parent.spawn((
        调整技巧行 { 技巧id: 技巧.id },
        Node {
            width: Val::Percent(100.0),
            padding: UiRect::axes(Val::Px(SPACING_SM), Val::Px(SPACING_XS)),
            border: UiRect::all(Val::Px(1.0)),
            border_radius: BorderRadius::all(Val::Px(BUTTON_RADIUS)),
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(底色),
        BorderColor::all(边框色),
    ));
    if 可操作 {
        row.insert(Button);
        row.insert(交互按钮);
    }
    row.with_children(|inner| {
        inner.spawn((
            Text::new(&技巧.名称),
            TextFont {
                font: 字体.clone(),
                font_size: FONT_BODY,
                ..default()
            },
            TextColor(文字色),
        ));
        inner.spawn((
            Text::new(format!(
                "{} · 怒{}",
                技巧类型名(&技巧.类型),
                技巧.怒气消耗
            )),
            TextFont {
                font: 字体.clone(),
                font_size: FONT_BODY,
                ..default()
            },
            TextColor(if 可操作 { TEXT_SECONDARY } else { TEXT_DISABLED }),
        ));
    });
}

/// 弹窗内按钮（确认/取消，半宽）
fn spawn_弹窗按钮(
    parent: &mut ChildSpawnerCommands,
    文字: &str,
    字体: &Handle<Font>,
) {
    let 样式 = if 文字 == 按钮_确认调整 {
        按钮样式::主按钮
    } else {
        按钮样式::次按钮
    };
    parent
        .spawn((
            Button,
            交互按钮,
            Node {
                width: Val::Percent(48.0),
                height: Val::Px(40.0),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(BUTTON_RADIUS)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(match 样式 {
                按钮样式::主按钮 => WHITE_BTN,
                _ => SURFACE,
            }),
            BorderColor::all(match 样式 {
                按钮样式::主按钮 => BORDER_HIGH,
                _ => BORDER,
            }),
        ))
        .with_children(|inner| {
            inner.spawn((
                Text::new(文字),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_BODY,
                    ..default()
                },
                TextColor(match 样式 {
                    按钮样式::主按钮 => TEXT_DARK,
                    _ => TEXT_PRIMARY,
                }),
            ));
        });
}

// ═══════════════════════════════════════════
// 展示辅助
// ═══════════════════════════════════════════

fn 生灵显示名(实例: &生灵实例, 模板缓存: &生灵模板缓存) -> String {
    实例
        .昵称
        .clone()
        .unwrap_or_else(|| 模板缓存.名称(实例.模板编号))
}

fn 阶段名(阶段: &成长阶段) -> &'static str {
    match 阶段 {
        成长阶段::蛋 => "蛋",
        成长阶段::幼 => "幼",
        成长阶段::青 => "青",
        成长阶段::熟 => "熟",
        成长阶段::巅 => "巅",
    }
}

fn 属相色_取色(a: 属相) -> Color {
    属相色[属相转索引(&a)]
}

fn 属相名(a: Option<属相>) -> String {
    a.map(|x| 属相转字符串(&x).to_string())
        .unwrap_or_else(|| "无".to_string())
}

fn 技巧类型名(类型: &技巧类型) -> &'static str {
    match 类型 {
        技巧类型::攻法物理 => "物攻",
        技巧类型::攻法能量 => "能攻",
        技巧类型::妙窍 => "妙窍",
        技巧类型::必杀 => "必杀",
    }
}

fn 精准度名(精准度: &精准度) -> String {
    match 精准度 {
        精准度::数值(v) => v.to_string(),
        精准度::必中 => "必中".to_string(),
    }
}

fn 损伤名(类型: &损伤状态类型) -> &'static str {
    match 类型 {
        损伤状态类型::渗蚀 => "渗蚀",
        损伤状态类型::眠靡 => "眠靡",
        损伤状态类型::霜凝 => "霜凝",
        损伤状态类型::烬焰 => "烬焰",
        损伤状态类型::痹滞 => "痹滞",
    }
}

fn 格式六项(值: &[u32; 6], 标签: &str) -> String {
    format!("{}：{}", 标签, 值.iter().map(|v| v.to_string()).collect::<Vec<_>>().join("/"))
}
