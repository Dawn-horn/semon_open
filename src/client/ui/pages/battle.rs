use bevy::prelude::*;

use crate::client::network_task::GUI指令;
use crate::client::ui::animation::{spawn_转场遮罩, 实况播放器, 转场方向, 转场遮罩};
use crate::client::ui::components::{
    交互按钮, 战斗中出招按钮, 战斗中出招面板, 战斗中出招面板签名, 战斗中操作区, 战斗中根, 战斗中场地,
    战斗中渲染版本, 战斗中回合文本, 战斗中状态文本, 战斗中生灵卡, 战斗中怒气文本, 战斗中HP数值文本,
};
use crate::client::ui::resources::{字体句柄, 技巧缓存, 战斗结束信息, 战斗中数据, 网络通道};
use crate::client::ui::theme::*;
use crate::client::ui::widgets::button::{按钮数据, 按钮样式, spawn_扁平按钮, 常态配色};
use crate::client::ui::widgets::hp_bar::{spawn_hp条, Hp条数据};
use crate::common::types::{战斗生灵快照, 战斗行动, 提交出招请求};

use super::super::UiPage;

/// 战斗中页按钮标签（交互 System 按文字匹配；标签即契约，改动需同步两处）
pub const 按钮_放弃战斗: &str = "放弃战斗";
pub const 按钮_返回主页: &str = "返回主页";

/// 战场区内容最大宽度（与 生灵详情 卡片一致口径；Percent 布局 + 相对定位，符合分辨率铁律 §6）
const 战场最大宽度: f32 = 760.0;

/// State::战斗中页 进入时调用 — spawn 页面骨架（标题 / 战场区 / 操作区）
///
/// 战场区（`战斗中场地`）与 操作区（`战斗中操作区`）均为「渲染版本驱动」重建区：
/// 二者挂 `战斗中渲染版本(u64::MAX)` 保证首次进入必重建（数据可能已由网络桥接在切页前回填）；
/// 回合文本/状态文本位于两区外，由逐帧同步系统回写。
///
/// 阶段 1 动画：状态文本实体挂 `实况播放器`（实况事件滚动）；进入时 spawn 全屏
/// 淡入转场遮罩（alpha 1 → 0，根级实体，GlobalZIndex 置顶、不拦截交互）。
pub fn on_enter_战斗中(
    mut commands: Commands,
    战斗中数据: Res<战斗中数据>,
    字体句柄: Res<字体句柄>,
) {
    let 字体 = 字体句柄.默认.clone();

    commands
        .spawn((
            战斗中根,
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
                Text::new("PVE 战斗"),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_H1,
                    ..default()
                },
                TextColor(TEXT_PRIMARY),
            ));
            parent.spawn((
                战斗中回合文本,
                Text::new(format!("第 {} 回合", 战斗中数据.回合数)),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_H3,
                    ..default()
                },
                TextColor(TEXT_SECONDARY),
            ));
            // 状态文本（NPC 行动 / 实况播报 / 等待 NPC 行动 / 结束信息；场地外稳定节点，逐帧回写）
            // 阶段 1：挂 `实况播放器` 供实况事件逐条滚动
            parent.spawn((
                战斗中状态文本,
                实况播放器::default(),
                Text::new(状态文案(&战斗中数据)),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_BODY,
                    ..default()
                },
                TextColor(TEXT_SECONDARY),
            ));

            // ── 战场区（渲染版本驱动重建：双方在场生灵卡 + 出招面板 / 结束视图）──
            parent.spawn((
                战斗中场地,
                战斗中渲染版本(u64::MAX),
                Node {
                    width: Val::Percent(100.0),
                    max_width: Val::Px(战场最大宽度),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(SPACING_MD),
                    ..default()
                },
            ));

            // ── 操作区（渲染版本驱动重建：战斗中(有战斗id)=[放弃战斗]，结束视图=[返回主页]，占位态=无按钮）──
            parent.spawn((
                战斗中操作区,
                战斗中渲染版本(u64::MAX),
                Node {
                    flex_direction: FlexDirection::Row,
                    justify_content: JustifyContent::Center,
                    column_gap: Val::Px(SPACING_MD),
                    ..default()
                },
            ));
        });

    // 阶段 1 转场：进入 fade-in（全屏黑幕 alpha 1 → 0，根级实体；转场期间不拦截按钮）
    spawn_转场遮罩(&mut commands, 转场方向::淡入, 0.25, None);
}

/// 战斗场地期望在场身份（纯逻辑，单测覆盖）— 排序后的 (我方, 实例id) 列表
///
/// - 战斗进行中且双方在场 → `[(false, 敌方实例id), (true, 我方实例id)]`（`false < true` 排序）；
/// - 结束态 / 数据未齐（任一方不在场）→ 空。
fn 战斗期望身份(
    结束: bool,
    我方: Option<&战斗生灵快照>,
    敌方: Option<&战斗生灵快照>,
) -> Vec<(bool, u64)> {
    if 结束 {
        return Vec::new();
    }
    let (Some(我方), Some(敌方)) = (我方, 敌方) else {
        return Vec::new();
    };
    let mut 身份 = vec![(false, 敌方.实例id), (true, 我方.实例id)];
    身份.sort_unstable();
    身份
}

/// 战斗场地是否需重建（纯逻辑，单测覆盖）
///
/// P0（HP 平滑）核心判定：按「内容」而非「版本号」。原实现按 `战斗中数据.版本`
/// （每次回合结算 +1）重建整个场地，HP 条每次在权威终值重建 → bevy_tweening 补间
/// 永远无法跨回合播放（观感「受击后瞬移」）。本判定仅当内容确需刷新时重建：
/// - 结束态且场地仍有卡 → 清卡换结束视图（已换过则幂等不重建）；
/// - 场地完全为空 → 初始/数据未到占位；
/// - 战斗进行中且期望身份 ≠ 当前卡身份 → 换场/首次数据到达/占位补齐。
/// 纯数值变化（HP/怒气，版本 bump 但身份不变）→ 不重建，由 数值同步系统 逐帧回写、
/// `hp条更新系统` 补间平滑下降。
fn 战斗场地需重建(
    结束: bool,
    期望身份: &[(bool, u64)],
    当前身份: &[(bool, u64)],
    场地为空: bool,
) -> bool {
    (结束 && !当前身份.is_empty()) || 场地为空 || (!结束 && 期望身份 != 当前身份)
}

/// 战斗中页数据同步 System — 场地/操作区内容按需重建
///
/// 首次进入（场地空）与 换场/数据到达/战斗结束 时重建：
/// - 战斗进行中：双方在场行 + 出招面板（`战斗中出招面板`，内容由 `战斗中_出招面板同步系统` 构建）；
/// - 战斗结束：结束视图（胜利/战败 + 经验/能源/掉落），操作区仅保留「返回主页」；
/// - 无战斗数据（桥接切页但数据未到）：占位提示，操作区无按钮（防死按钮）。
///
/// P0（HP 平滑）：重建判定由「版本号」改为「内容」（`战斗场地需重建`）。同一对生灵
/// 的回合结算只更新 HP/怒气（数值同步系统逐帧回写 + hp条更新系统补间），不重建场地。
pub fn 战斗中_数据同步系统(
    mut commands: Commands,
    战斗中数据: Res<战斗中数据>,
    字体句柄: Res<字体句柄>,
    q_场地: Query<(Entity, &战斗中渲染版本), With<战斗中场地>>,
    q_操作区: Query<(Entity, &战斗中渲染版本), With<战斗中操作区>>,
    q_卡: Query<&战斗中生灵卡>,
    q_场地子: Query<&Children, With<战斗中场地>>,
) {
    let (Ok((场地, _场地版本)), Ok((操作区, _操作区版本))) = (q_场地.single(), q_操作区.single()) else {
        return;
    };
    let 结束 = 战斗中数据.结束信息.is_some();
    let 期望身份 = 战斗期望身份(结束, 战斗中数据.我方在场.as_ref(), 战斗中数据.敌方在场.as_ref());
    let mut 当前身份: Vec<(bool, u64)> = q_卡.iter().map(|卡| (卡.我方, 卡.实例id)).collect();
    当前身份.sort_unstable();
    let 场地为空 = q_场地子.get(场地).map(|c| c.is_empty()).unwrap_or(true);
    if !战斗场地需重建(结束, &期望身份, &当前身份, 场地为空) {
        return;
    }
    // 清空旧内容（despawn_children 级联子树）
    commands.entity(场地).despawn_children();
    commands.entity(操作区).despawn_children();
    let 字体 = 字体句柄.默认.clone();

    // ── 战场区内容 ──
    if let Some(结束) = &战斗中数据.结束信息 {
        commands.entity(场地).with_children(|parent| {
            spawn_结束视图(parent, 结束, &字体);
        });
    } else {
        match (&战斗中数据.我方在场, &战斗中数据.敌方在场) {
            (Some(我方), Some(敌方)) => {
                commands.entity(场地).with_children(|parent| {
                    // 双方在场生灵行（卡片并排，SpaceEvenly 相对居中）
                    parent
                        .spawn((
                            Node {
                                width: Val::Percent(100.0),
                                flex_direction: FlexDirection::Row,
                                justify_content: JustifyContent::SpaceEvenly,
                                align_items: AlignItems::FlexStart,
                                column_gap: Val::Px(SPACING_MD),
                                ..default()
                            },
                        ))
                        .with_children(|row| {
                            spawn_战斗生灵卡(row, 我方, true, &字体);
                            spawn_战斗生灵卡(row, 敌方, false, &字体);
                        });

                    // 出招面板容器（按钮内容由 出招面板同步系统 按签名构建/重建）
                    spawn_出招面板容器(parent, &字体);
                });
            }
            _ => {
                // 无战斗数据（直接进入 / 数据尚未到达）：占位提示
                commands.entity(场地).with_children(|parent| {
                    parent.spawn((
                        Text::new("等待战斗数据…"),
                        TextFont {
                            font: 字体.clone(),
                            font_size: FONT_BODY,
                            ..default()
                        },
                        TextColor(TEXT_DISABLED),
                    ));
                    spawn_出招面板容器(parent, &字体);
                });
            }
        }
    }

    // ── 操作区内容 ──
    // 战斗中（战斗id 已建立且结束信息 None）→ 仅 [放弃战斗]；结束视图（结束信息 Some）→ 仅 [返回主页]。
    // 占位态（战斗id=None、数据未到、结束信息 None）→ 无操作按钮（放弃按钮点击无效果，避免死按钮）。
    // 战斗中不允许直接返回主页：需要离开必须先放弃战斗 → 结束视图 → 返回主页
    // （on_exit_战斗中 在结束视图返回时触发，此时 结束信息 已 Some → 不重发放弃，见 on_exit 注释）。
    commands.entity(操作区).with_children(|parent| {
        if 战斗中数据.战斗id.is_some() && 战斗中数据.结束信息.is_none() {
            spawn_扁平按钮(parent, 按钮_放弃战斗, &字体, 按钮样式::危险, true);
        } else if 战斗中数据.结束信息.is_some() {
            spawn_扁平按钮(parent, 按钮_返回主页, &字体, 按钮样式::次按钮, true);
        }
    });

    commands
        .entity(场地)
        .insert(战斗中渲染版本(战斗中数据.版本));
    commands
        .entity(操作区)
        .insert(战斗中渲染版本(战斗中数据.版本));
}

/// 出招面板容器 — 挂在 场地下；内容（标题/按钮/提示）由 `战斗中_出招面板同步系统` 构建
fn spawn_出招面板容器(parent: &mut ChildSpawnerCommands, 字体: &Handle<Font>) {
    let _ = 字体;
    parent.spawn((
        战斗中出招面板,
        战斗中出招面板签名(u64::MAX),
        Node {
            width: Val::Percent(100.0),
            padding: UiRect::all(Val::Px(SPACING_MD)),
            border: UiRect::all(Val::Px(1.0)),
            border_radius: BorderRadius::all(Val::Px(CARD_RADIUS)),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: Val::Px(SPACING_SM),
            ..default()
        },
        BackgroundColor(SURFACE),
        BorderColor::all(BORDER),
    ));
}

/// 出招面板签名值 — 出招等待中 / 战斗已结束 / 我方当前怒气 的复合值
/// （怒气由实况实时变化，签名变化即重建面板按钮；等待/结束位防按钮误启用）
fn 出招面板签名值(等待中: bool, 已结束: bool, 怒气: u32) -> u64 {
    (等待中 as u64) << 40 | (已结束 as u64) << 39 | 怒气 as u64
}

/// 出招按钮是否可交互（客户端预检与服务端校验口径一致：怒气充足 + 未在等待回合结算 + 战斗未结束）
fn 出招可交互(怒气: u32, 消耗: u32, 等待中: bool, 已结束: bool) -> bool {
    !已结束 && !等待中 && 怒气 >= 消耗
}

/// 出招面板同步 System — 签名变化时重建面板内容（标题 / 技巧按钮行 / 提示）
///
/// 出招等待中 / 战斗结束 / 我方怒气（实况实时修改）任一变化即重建；不 bump 场地版本，
/// 避免整场重建导致 HP 条闪断。技巧按钮按 `技巧缓存` 名称与怒气消耗生成，
/// 怒气不足 / 等待中 / 已结束 → 禁用（不挂 Button/交互按钮，不可点击）。
pub fn 战斗中_出招面板同步系统(
    mut commands: Commands,
    战斗中数据: Res<战斗中数据>,
    技巧缓存: Res<技巧缓存>,
    字体句柄: Res<字体句柄>,
    q_面板: Query<(Entity, &战斗中出招面板签名), With<战斗中出招面板>>,
) {
    let Ok((面板, 签名)) = q_面板.single() else {
        return;
    };
    let 我方怒气 = 战斗中数据
        .我方在场
        .as_ref()
        .map(|s| s.当前怒气值)
        .unwrap_or(0);
    let 新签名 = 出招面板签名值(
        战斗中数据.出招等待中,
        战斗中数据.结束信息.is_some(),
        我方怒气,
    );
    if 签名.0 == 新签名 {
        return;
    }
    let 字体 = 字体句柄.默认.clone();
    commands.entity(面板).despawn_children();
    commands.entity(面板).with_children(|parent| {
        parent.spawn((
            Text::new("出招面板"),
            TextFont {
                font: 字体.clone(),
                font_size: FONT_H3,
                ..default()
            },
            TextColor(TEXT_PRIMARY),
        ));
        let Some(我方) = &战斗中数据.我方在场 else {
            parent.spawn((
                Text::new("等待战斗数据…"),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_BODY,
                    ..default()
                },
                TextColor(TEXT_DISABLED),
            ));
            return;
        };
        if 战斗中数据.结束信息.is_some() {
            parent.spawn((
                Text::new("战斗已结束"),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_BODY,
                    ..default()
                },
                TextColor(TEXT_SECONDARY),
            ));
            return;
        }
        if 我方.常用技巧.is_empty() {
            parent.spawn((
                Text::new("当前生灵没有可用技巧"),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_BODY,
                    ..default()
                },
                TextColor(TEXT_DISABLED),
            ));
        } else {
            parent
                .spawn((
                    Node {
                        flex_direction: FlexDirection::Row,
                        justify_content: JustifyContent::Center,
                        column_gap: Val::Px(SPACING_SM),
                        flex_wrap: FlexWrap::Wrap,
                        ..default()
                    },
                ))
                .with_children(|row| {
                    for 技巧id in &我方.常用技巧 {
                        let 名称 = 技巧缓存.名称(*技巧id);
                        let 消耗 = 技巧缓存.怒气消耗(*技巧id);
                        spawn_出招按钮(
                            row,
                            *技巧id,
                            &名称,
                            消耗,
                            我方.当前怒气值,
                            战斗中数据.出招等待中,
                            &字体,
                        );
                    }
                });
        }
        // 提示行（等待 NPC 行动 / 怒气不足提示 / 常规引导）
        if 战斗中数据.出招等待中 {
            parent.spawn((
                Text::new("等待 NPC 行动…"),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_BODY,
                    ..default()
                },
                TextColor(TEXT_SECONDARY),
            ));
        } else {
            let 有怒气不足 = 我方
                .常用技巧
                .iter()
                .any(|&id| 技巧缓存.怒气消耗(id) > 我方.当前怒气值);
            if 有怒气不足 {
                parent.spawn((
                    Text::new("怒气不足的技巧保持禁用，回合结束怒气恢复"),
                    TextFont {
                        font: 字体.clone(),
                        font_size: FONT_BODY,
                        ..default()
                    },
                    TextColor(TEXT_DISABLED),
                ));
            } else {
                parent.spawn((
                    Text::new("选择技巧出招"),
                    TextFont {
                        font: 字体.clone(),
                        font_size: FONT_BODY,
                        ..default()
                    },
                    TextColor(TEXT_DISABLED),
                ));
            }
        }
    });
    commands
        .entity(面板)
        .insert(战斗中出招面板签名(新签名));
}

/// 回合文本同步 System — 每帧从 `战斗中数据.回合数` 回写（场地外稳定节点）
pub fn 战斗中_回合文本同步系统(
    战斗中数据: Res<战斗中数据>,
    mut q_回合: Query<&mut Text, With<战斗中回合文本>>,
) {
    let 文案 = format!("第 {} 回合", 战斗中数据.回合数);
    for mut text in &mut q_回合 {
        if text.0 != 文案 {
            text.0 = 文案.clone();
        }
    }
}

/// 状态文本同步 System — 每帧从 `战斗中数据` 汇总状态（NPC 行动 / 实况播报 / 结束信息）
///
/// 阶段 1：实况事件逐条滚动播放中（`实况播放器` 序列非空且未播完）由 `实况播放系统`
/// 驱动文本，本系统跳过常规文案；播完交还。
pub fn 战斗中_状态文本同步系统(
    战斗中数据: Res<战斗中数据>,
    mut q_状态: Query<(&mut Text, Option<&实况播放器>), With<战斗中状态文本>>,
) {
    for (mut text, 播放器) in &mut q_状态 {
        if let Some(播放器) = 播放器 {
            if !播放器.摘要序列.is_empty() && !播放器.播完 {
                continue;
            }
        }
        let 文案 = 状态文案(&战斗中数据);
        if text.0 != 文案 {
            text.0 = 文案.clone();
        }
    }
}

/// 数值同步 System — 每帧将 战斗中数据 的 HP/怒气 回写至已生成的卡片
///
/// 我方/敌方卡按 `战斗中生灵卡.我方` 定位对应快照；HP 条通过 `Hp条数据`
/// （`hp条更新系统` 侦测变化后刷新 fill）驱动，怒气文本与 HP 数值文本直接回写。
/// 实况同步（`战斗中数据.应用实况`）修改在场快照 HP/怒气后，本系统下帧生效。
///
/// P0（HP 平滑）：场地不再每个回合重建后，HP 数值文本（"HP 当前/最大"）也由本系统
/// 逐帧回写（数值即时权威值，条由补间平滑），避免卡面数值停在上一回合。
pub fn 战斗中_数值同步系统(
    战斗中数据: Res<战斗中数据>,
    mut q_卡: Query<(&战斗中生灵卡, &Children)>,
    mut q_hp: Query<&mut Hp条数据>,
    mut q_数值文本: Query<(&mut Text, Option<&战斗中怒气文本>, Option<&战斗中HP数值文本>)>,
) {
    for (卡, children) in &mut q_卡 {
        let 在场 = if 卡.我方 {
            &战斗中数据.我方在场
        } else {
            &战斗中数据.敌方在场
        };
        let Some(在场) = 在场 else {
            continue;
        };
        for child in children {
            if let Ok(mut hp) = q_hp.get_mut(*child) {
                let 当前 = 在场.当前生命值 as f32;
                let 最大 = 在场.最大生命值 as f32;
                if (hp.当前 - 当前).abs() > f32::EPSILON || (hp.最大 - 最大).abs() > f32::EPSILON {
                    hp.当前 = 当前;
                    hp.最大 = 最大;
                }
            }
            if let Ok((mut text, 怒气标记, hp数值标记)) = q_数值文本.get_mut(*child) {
                if 怒气标记.is_some() {
                    let 文案 = format!("怒气 {}", 在场.当前怒气值);
                    if text.0 != 文案 {
                        text.0 = 文案;
                    }
                } else if hp数值标记.is_some() {
                    let 文案 = format!("HP {}/{}", 在场.当前生命值, 在场.最大生命值);
                    if text.0 != 文案 {
                        text.0 = 文案;
                    }
                }
            }
        }
    }
}

/// 战斗中页交互 System — 出招按钮（真实出招）/ 放弃战斗 / 返回主页
///
/// 出招按钮按 `战斗中出招按钮` 标记组件识别（不依赖文案），点击发送
/// `提交出招请求{战斗id, 行动: 使用技巧{技巧id}}` 并置 `出招等待中`（防重复点击，
/// 直到收到 回合结算 / 出招失败 才复位）；禁用态按钮无 `交互按钮` 标记，不会进入本查询。
pub fn 战斗中_交互系统(
    mut commands: Commands,
    mut q_按钮: Query<(Entity, &Interaction, &Children), (Changed<Interaction>, With<交互按钮>)>,
    q_出招: Query<&战斗中出招按钮>,
    q_text: Query<&Text>,
    q_遮罩: Query<Entity, With<转场遮罩>>,
    mut 战斗中数据: ResMut<战斗中数据>,
    网络通道: Res<网络通道>,
) {
    for (entity, interaction, children) in &mut q_按钮 {
        if *interaction != Interaction::Pressed {
            continue;
        }
        // 出招按钮：按标记识别（防与文字匹配冲突；客户端预检通过才发送）
        if let Ok(出招) = q_出招.get(entity) {
            let 怒气 = 战斗中数据
                .我方在场
                .as_ref()
                .map(|s| s.当前怒气值)
                .unwrap_or(0);
            if 出招可交互(
                怒气,
                出招.怒气消耗,
                战斗中数据.出招等待中,
                战斗中数据.结束信息.is_some(),
            ) {
                if let Some(战斗id) = 战斗中数据.战斗id {
                    let _ = 网络通道
                        .gui指令发送端
                        .send(GUI指令::提交出招(提交出招请求 {
                            战斗id,
                            行动: 战斗行动::使用技巧 { 技巧id: 出招.技巧id },
                        }));
                    战斗中数据.出招等待中 = true;
                    // 记录出招时刻的数据版本：`提交出招结果(成功)` 到达时若版本已推进
                    // （回合结算已应用），不得重新置 出招等待中（P0 死锁修复，见 ui/mod.rs）。
                    战斗中数据.出招时版本 = Some(战斗中数据.版本);
                }
            }
            continue;
        }
        // 普通按钮：按文字匹配
        for child in children {
            if let Ok(text) = q_text.get(*child) {
                match text.0.as_str() {
                    按钮_放弃战斗 => {
                        if let Some(战斗id) = 战斗中数据.战斗id {
                            // 防重复：放弃请求在途（放弃中战斗id 已置位）时不重发，
                            // 避免服务端第二次 `处理放弃战斗` 返回 false 弹「放弃战斗失败」噪音。
                            if 战斗中数据.放弃中战斗id.is_none() {
                                战斗中数据.放弃中战斗id = Some(战斗id);
                                let _ = 网络通道
                                    .gui指令发送端
                                    .send(GUI指令::放弃战斗 { 战斗id });
                            }
                        }
                    }
                    按钮_返回主页 => {
                        // 阶段 1 转场：淡出黑幕（alpha 0 → 1）盖满后由 `转场遮罩系统` 切回主页。
                        // 先清掉既有遮罩（如进入 fade-in 未完成），防叠层；转场期间不拦截交互。
                        for 旧遮罩 in &q_遮罩 {
                            commands.entity(旧遮罩).despawn();
                        }
                        spawn_转场遮罩(&mut commands, 转场方向::淡出, 0.3, Some(UiPage::主页));
                    }
                    _ => {}
                }
                break;
            }
        }
    }
}

/// State::战斗中页 退出时调用 — 清理战斗状态 + despawn 页面实体树
///
/// P0（T9-5）：离开页面时若战斗尚未结束（结束信息 None，如连接断开 → 回登录页），
/// 通知服务端释放战斗锁（`用户战斗状态` 残留会导致后续 `发起PVE挑战` 被服务端拒
/// 「您已经在战斗中」，且 PVE 房间无等待行动超时清理，锁会持续到服务器重启）。
/// 结束视图（结束信息 Some）经「返回主页」退出时不重发放弃（服务端已结算）。
/// 随后重置客户端战斗状态，防止旧战斗数据污染下一次挑战。
pub fn on_exit_战斗中(
    mut commands: Commands,
    q_root: Query<Entity, With<战斗中根>>,
    q_遮罩: Query<Entity, With<转场遮罩>>,
    mut 战斗中数据: ResMut<战斗中数据>,
    mut PVE状态: ResMut<crate::client::ui::resources::PVE状态>,
    网络通道: Res<网络通道>,
) {
    if let Some(战斗id) = 战斗中数据.战斗id {
        if 战斗中数据.结束信息.is_none() {
            let _ = 网络通道
                .gui指令发送端
                .send(GUI指令::放弃战斗 { 战斗id });
        }
    }
    战斗中数据.重置();
    PVE状态.战斗id = None;
    PVE状态.请求中 = false;
    // 主页 PVE 状态栏不再展示已离开战斗的进行中/结束文案
    PVE状态.状态文本 = String::new();
    for entity in &q_root {
        commands.entity(entity).despawn();
    }
    // 清理残留转场遮罩（进入 fade-in 未完成即离开页面；淡出遮罩已完成并自我 despawn，
    // 此处查询不到，不重复 despawn）
    for entity in &q_遮罩 {
        commands.entity(entity).despawn();
    }
}

// ═══════════════════════════════════════════
// 战场区生成
// ═══════════════════════════════════════════

/// 生成单张在场生灵卡：名称 + 等级 / HP 条 / HP 数值 / 怒气（我方 SUCCESS 绿、敌方 DANGER 红）
fn spawn_战斗生灵卡(
    parent: &mut ChildSpawnerCommands,
    快照: &战斗生灵快照,
    我方: bool,
    字体: &Handle<Font>,
) {
    let 显示名 = 快照
        .昵称
        .clone()
        .unwrap_or_else(|| format!("#{}", 快照.模板编号));
    let 阵营名 = if 我方 { "我方" } else { "敌方" };

    parent
        .spawn((
            战斗中生灵卡 {
                实例id: 快照.实例id,
                我方,
            },
            Node {
                width: Val::Percent(40.0),
                padding: UiRect::all(Val::Px(SPACING_MD)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(CARD_RADIUS)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexStart,
                row_gap: Val::Px(SPACING_SM),
                ..default()
            },
            BackgroundColor(SURFACE),
            BorderColor::all(if 我方 { BORDER_HIGH } else { BORDER }),
        ))
        .with_children(|card| {
            card.spawn((
                Text::new(format!("{阵营名} · {显示名}[Lv{}]", 快照.成长度)),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_H3,
                    ..default()
                },
                TextColor(TEXT_PRIMARY),
            ));
            // HP 条（宽度 = 卡内容区 100%；fill 我方绿 / 敌方红，低血切 DANGER_FILL）
            spawn_hp条(card, Val::Percent(100.0), 快照.当前生命值 as f32, 快照.最大生命值 as f32, 我方);
            card.spawn((
                战斗中HP数值文本,
                Text::new(format!("HP {}/{}", 快照.当前生命值, 快照.最大生命值)),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_BODY,
                    ..default()
                },
                TextColor(TEXT_SECONDARY),
            ));
            card.spawn((
                战斗中怒气文本,
                Text::new(format!("怒气 {}", 快照.当前怒气值)),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_BODY,
                    ..default()
                },
                TextColor(TEXT_SECONDARY),
            ));
        });
}

/// 生成单个出招按钮（紧凑扁平按钮 + `战斗中出招按钮` 标记）
///
/// 可交互（怒气充足且非等待）时挂 `Button` + `交互按钮`；禁用态不注册交互，
/// 按钮标签附「（怒气不足）」提示。
fn spawn_出招按钮(
    parent: &mut ChildSpawnerCommands,
    技巧id: u32,
    名称: &str,
    怒气消耗: u32,
    我方怒气: u32,
    等待中: bool,
    字体: &Handle<Font>,
) {
    let 怒气足够 = 我方怒气 >= 怒气消耗;
    let 可交互 = 出招可交互(我方怒气, 怒气消耗, 等待中, false);
    let 标签 = if !怒气足够 {
        format!("{名称} · {怒气消耗}怒（怒气不足）")
    } else {
        format!("{名称} · {怒气消耗}怒")
    };
    let (底色, 边框色, 文字色) = 常态配色(按钮样式::次按钮, 可交互);
    let mut entity = parent.spawn((
        Node {
            height: Val::Px(36.0),
            padding: UiRect::horizontal(Val::Px(SPACING_MD)),
            border: UiRect::all(Val::Px(1.0)),
            border_radius: BorderRadius::all(Val::Px(BUTTON_RADIUS)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(底色),
        BorderColor::all(边框色),
        按钮数据 {
            样式: 按钮样式::次按钮,
            禁用: !可交互,
        },
        战斗中出招按钮 {
            技巧id,
            名称: 名称.to_string(),
            怒气消耗,
        },
    ));
    if 可交互 {
        entity.insert(Button);
        entity.insert(交互按钮);
    }
    entity.with_children(|inner| {
        inner.spawn((
            Text::new(标签),
            TextFont {
                font: 字体.clone(),
                font_size: FONT_BODY,
                ..default()
            },
            TextColor(文字色),
        ));
    });
}

/// 生成战斗结束视图：胜利/战败横幅 + 奖励（经验/能源/掉落） + 离开提示
fn spawn_结束视图(parent: &mut ChildSpawnerCommands, 结束: &战斗结束信息, 字体: &Handle<Font>) {
    let (标题, 颜色) = if 结束.玩家胜利 {
        ("胜利！", SUCCESS)
    } else {
        ("战败", DANGER)
    };
    parent.spawn((
        Text::new(标题),
        TextFont {
            font: 字体.clone(),
            font_size: FONT_H1,
            ..default()
        },
        TextColor(颜色),
    ));
    parent.spawn((
        Text::new(format!("获得经验 {}", 结束.获得经验值)),
        TextFont {
            font: 字体.clone(),
            font_size: FONT_H3,
            ..default()
        },
        TextColor(TEXT_PRIMARY),
    ));
    parent.spawn((
        Text::new(format!("获得能源 {:.1}", 结束.获得能源)),
        TextFont {
            font: 字体.clone(),
            font_size: FONT_H3,
            ..default()
        },
        TextColor(TEXT_PRIMARY),
    ));
    parent.spawn((
        Text::new(掉落文案(结束)),
        TextFont {
            font: 字体.clone(),
            font_size: FONT_BODY,
            ..default()
        },
        TextColor(TEXT_SECONDARY),
    ));
    parent.spawn((
        Text::new("战斗已结束，点击下方「返回主页」离开"),
        TextFont {
            font: 字体.clone(),
            font_size: FONT_BODY,
            ..default()
        },
        TextColor(TEXT_DISABLED),
    ));
}

/// 掉落物品文案（协议 `掉落物品: Option<Vec<u32>>`；暂无物品名表，先以 id 展示）
fn 掉落文案(结束: &战斗结束信息) -> String {
    if 结束.掉落物品.is_empty() {
        "无掉落物品".to_string()
    } else {
        format!(
            "掉落物品：{}",
            结束
                .掉落物品
                .iter()
                .map(|id| format!("#{id}"))
                .collect::<Vec<_>>()
                .join("、")
        )
    }
}

/// 状态栏文案：结束信息 > 实况事件播报 > 等待 NPC 行动 > NPC 行动理由 > 默认
fn 状态文案(数据: &战斗中数据) -> String {
    if let Some(结束) = &数据.结束信息 {
        return format!(
            "战斗结束：{} · 获得经验 {} · 获得能源 {:.1}",
            胜败文案(结束.玩家胜利),
            结束.获得经验值,
            结束.获得能源,
        );
    }
    if let Some(实况) = &数据.最新实况 {
        if !实况.事件.is_empty() {
            // 取最近 1~2 条事件作为播报（事件列表按时间顺序，取末尾）
            let 最近: Vec<&String> = 实况.事件.iter().rev().take(2).collect();
            let 播报 = 最近.iter().rev().map(|s| s.as_str()).collect::<Vec<_>>().join(" · ");
            return 播报;
        }
    }
    // T9-6：出招后等待服务端回合结算（NPC 行动 + 结算推送）的过渡提示
    if 数据.出招等待中 {
        return "等待 NPC 行动…".to_string();
    }
    if let Some(理由) = &数据.npc行动理由 {
        return format!("NPC 决策：{理由}");
    }
    if 数据.战斗id.is_some() {
        "等待行动…".to_string()
    } else {
        "无进行中的战斗".to_string()
    }
}

fn 胜败文案(胜利: bool) -> &'static str {
    if 胜利 { "胜利" } else { "战败" }
}

// ═══════════════════════════════════════════
// 单元测试：协议消费数据结构映射 + 出招面板状态逻辑
// （以 battle_core.rs / npc_battle_core.rs 真实协议为准，不猜测字段）
// ═══════════════════════════════════════════

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::ui::resources::{伤害记录, 回合伤害摘要};
    use crate::common::types::{
        临时属性修正, 属相, 战斗结束原因, 战斗实况快照, 技巧结算结果, 回合结算结果,
        PVE战斗结束推送,
    };
    use std::collections::HashMap;

    fn 快照(实例id: u64, 当前生命值: u32) -> 战斗生灵快照 {
        战斗生灵快照 {
            实例id,
            模板编号: 1,
            昵称: Some(format!("生灵{实例id}")),
            属相: 属相::普,
            成长度: 15,
            最大生命值: 100,
            当前生命值,
            当前怒气值: 30,
            群类_物理: 10,
            群类_能量: 10,
            群类_物甲: 10,
            群类_能抗: 10,
            群类_敏捷: 10,
            常用技巧: vec![101, 102],
            损伤值表: HashMap::new(),
            重症状态表: HashMap::new(),
            临时属性修正: 临时属性修正 { 物甲减少: 0, 能抗减少: 0, 敏捷减少: 0 },
            能力值表: [10; 5],
            能力等级表: HashMap::new(),
            持续效果列表: Vec::new(),
            连击计数表: HashMap::new(),
            已使用必杀技: false,
        }
    }

    fn 空技巧结算() -> 技巧结算结果 {
        技巧结算结果 {
            使用方实例id: 0,
            技巧id: 0,
            命中: false,
            伤害: 0,
            克制倍率: 1.0,
            stab加成: false,
            免疫: false,
            损伤值变化: Vec::new(),
            新触发轻症: Vec::new(),
            新触发重症: Vec::new(),
            效果触发信息: Vec::new(),
            超常发挥: false,
            力竭触发: None,
            延迟效果: Vec::new(),
            中断伤害: 0,
            中断先出手: false,
        }
    }

    fn 回合结算(战斗id: u64, 回合数: u32, 甲hp: u32, 乙hp: u32) -> 回合结算结果 {
        回合结算结果 {
            战斗id,
            回合数,
            先手方实例id: 1,
            先手结算: 空技巧结算(),
            后手结算: None,
            回合结束状态: Vec::new(),
            双方快照: (快照(1, 甲hp), 快照(2, 乙hp)),
            实况快照列表: Vec::new(),
            npc行动理由: None,
        }
    }

    fn 实况(战斗id: u64, 甲hp: u32, 乙hp: u32) -> 战斗实况快照 {
        战斗实况快照 {
            战斗id,
            回合数: 1,
            时点: crate::common::types::战斗时点::技巧结算完成时,
            甲方hp: 甲hp,
            甲方最大hp: 100,
            甲方怒: 40,
            乙方hp: 乙hp,
            乙方最大hp: 100,
            乙方怒: 20,
            事件: vec!["我方对敌方造成 30 点伤害".to_string()],
        }
    }

    fn 结束推送(战斗id: u64, 胜利: bool, 经验: u64, 能源: f32, 掉落: Vec<u32>) -> PVE战斗结束推送 {
        PVE战斗结束推送 {
            战斗id,
            结束原因: if 胜利 { 战斗结束原因::PVE玩家获胜 } else { 战斗结束原因::PVE玩家战败 },
            胜利方用户id: None,
            玩家胜利: Some(胜利),
            获得经验值: Some(经验),
            获得能源: Some(能源),
            掉落物品: Some(掉落),
        }
    }

    /// 带伤害的回合结算（用于 `回合伤害摘要` 提取测试）
    #[allow(clippy::too_many_arguments)]
    fn 带伤害结算(
        战斗id: u64,
        回合数: u32,
        先手方实例id: u64,
        先手伤害: u32,
        先手超常: bool,
        后手: Option<(u64, u32, bool)>, // (使用方实例id, 伤害, 超常发挥)
        甲实例id: u64,
        乙实例id: u64,
    ) -> 回合结算结果 {
        let 先手结算 = 技巧结算结果 {
            使用方实例id: 先手方实例id,
            伤害: 先手伤害,
            超常发挥: 先手超常,
            ..空技巧结算()
        };
        let 后手结算 = 后手.map(|(id, 伤害, 超常)| 技巧结算结果 {
            使用方实例id: id,
            伤害,
            超常发挥: 超常,
            ..空技巧结算()
        });
        回合结算结果 {
            战斗id,
            回合数,
            先手方实例id,
            先手结算,
            后手结算,
            回合结束状态: Vec::new(),
            双方快照: (快照(甲实例id, 100), 快照(乙实例id, 100)),
            实况快照列表: Vec::new(),
            npc行动理由: None,
        }
    }

    // ── 阶段 1 动画：回合伤害摘要（伤害数字产出数据源）──

    #[test]
    fn 回合伤害摘要_先后手归属正确() {
        // 甲方实例id=1 = 我方；先手=我方打 42，后手=敌方打 67
        let 摘要 = 回合伤害摘要::从结算(&带伤害结算(9001, 2, 1, 42, false, Some((2, 67, false)), 1, 2));
        assert_eq!(摘要.战斗id, 9001);
        assert_eq!(摘要.回合数, 2);
        assert_eq!(摘要.伤害记录.len(), 2);
        assert_eq!(摘要.伤害记录[0], 伤害记录 { 我方: true, 伤害: 42, 超常发挥: false });
        assert_eq!(摘要.伤害记录[1], 伤害记录 { 我方: false, 伤害: 67, 超常发挥: false });
    }

    #[test]
    fn 回合伤害摘要_先手秒杀后手none() {
        // 后手 None（先手秒杀）→ 仅 1 条记录
        let 摘要 = 回合伤害摘要::从结算(&带伤害结算(9001, 3, 2, 99, false, None, 1, 2));
        assert_eq!(摘要.伤害记录.len(), 1);
        // 先手=敌方(2) → 我方=false
        assert_eq!(摘要.伤害记录[0], 伤害记录 { 我方: false, 伤害: 99, 超常发挥: false });
    }

    #[test]
    fn 回合伤害摘要_伤害0不产出记录() {
        let 摘要 = 回合伤害摘要::从结算(&带伤害结算(9001, 1, 1, 0, false, Some((2, 0, false)), 1, 2));
        assert!(摘要.伤害记录.is_empty(), "伤害为 0 不应产出伤害数字记录");
    }

    #[test]
    fn 回合伤害摘要_超常发挥标记() {
        let 摘要 = 回合伤害摘要::从结算(&带伤害结算(9001, 4, 1, 85, true, None, 1, 2));
        assert_eq!(摘要.伤害记录.len(), 1);
        assert!(摘要.伤害记录[0].超常发挥);
        assert_eq!(摘要.伤害记录[0].伤害, 85);
    }

    #[test]
    fn 应用回合结算_填充最近回合摘要() {
        let mut 数据 = 战斗中数据::default();
        数据.应用回合结算(&带伤害结算(9001, 2, 1, 42, false, Some((2, 67, false)), 1, 2));
        let 摘要 = 数据.最近回合摘要.as_ref().expect("应用回合结算应填充最近回合摘要");
        assert_eq!(摘要.战斗id, 9001);
        assert_eq!(摘要.回合数, 2);
        assert_eq!(摘要.伤害记录.len(), 2);
        // 重置清空
        数据.重置();
        assert!(数据.最近回合摘要.is_none());
    }

    /// 协议序：回合0快照（战斗状态推送）先于 发起PVE挑战响应 到达
    #[test]
    fn 回合0快照_先于发起响应到达时也能写入() {
        let mut 数据 = 战斗中数据::default();
        // PVE状态.战斗id 尚未设置（发起响应未到），但 结算.战斗id 自带战斗id
        数据.应用回合结算(&回合结算(9001, 0, 100, 100));
        assert_eq!(数据.战斗id, Some(9001));
        assert_eq!(数据.回合数, 0);
        assert_eq!(数据.我方在场.as_ref().unwrap().实例id, 1);
        assert_eq!(数据.敌方在场.as_ref().unwrap().实例id, 2);
        assert_eq!(数据.我方在场.as_ref().unwrap().当前生命值, 100);
        assert_eq!(数据.敌方在场.as_ref().unwrap().当前生命值, 100);
        assert!(数据.结束信息.is_none());
    }

    #[test]
    fn 回合结算_后续回合覆盖快照与回合数() {
        let mut 数据 = 战斗中数据::default();
        数据.应用回合结算(&回合结算(9001, 0, 100, 100));
        数据.应用回合结算(&回合结算(9001, 3, 62, 45));
        assert_eq!(数据.回合数, 3);
        assert_eq!(数据.我方在场.as_ref().unwrap().当前生命值, 62);
        assert_eq!(数据.敌方在场.as_ref().unwrap().当前生命值, 45);
        assert_eq!(数据.版本, 2);
    }

    #[test]
    fn 实况_同步实时hp怒气但版本不变() {
        let mut 数据 = 战斗中数据::default();
        数据.应用回合结算(&回合结算(9001, 1, 80, 80));
        let 版本前 = 数据.版本;
        数据.应用实况(&实况(9001, 50, 0));
        assert_eq!(数据.我方在场.as_ref().unwrap().当前生命值, 50);
        assert_eq!(数据.敌方在场.as_ref().unwrap().当前生命值, 0);
        assert_eq!(数据.我方在场.as_ref().unwrap().当前怒气值, 40);
        assert_eq!(数据.最新实况.as_ref().unwrap().甲方hp, 50);
        // 实况不触发场地重建（版本不变），由数值同步系统逐帧回写
        assert_eq!(数据.版本, 版本前);
    }

    #[test]
    fn 战斗结束_写入结束信息并bump版本() {
        let mut 数据 = 战斗中数据::default();
        数据.应用回合结算(&回合结算(9001, 5, 0, 100));
        数据.应用战斗结束(&结束推送(9001, true, 10, 20.0, vec![]));
        let 结束 = 数据.结束信息.as_ref().expect("结束信息应写入");
        assert!(结束.玩家胜利);
        assert_eq!(结束.获得经验值, 10);
        assert!((结束.获得能源 - 20.0).abs() < f32::EPSILON);
        assert_eq!(数据.版本, 2);
    }

    #[test]
    fn 战斗结束_战败推送映射() {
        let mut 数据 = 战斗中数据::default();
        数据.应用战斗结束(&结束推送(9001, false, 5, 0.0, vec![]));
        let 结束 = 数据.结束信息.unwrap();
        assert!(!结束.玩家胜利);
        assert_eq!(结束.获得经验值, 5);
    }

    #[test]
    fn 重置_清空全部战斗数据() {
        let mut 数据 = 战斗中数据::default();
        数据.应用回合结算(&回合结算(9001, 2, 55, 66));
        数据.应用战斗结束(&结束推送(9001, true, 10, 20.0, vec![]));
        assert!(数据.战斗id.is_some());
        数据.重置();
        assert_eq!(数据.战斗id, None);
        assert_eq!(数据.回合数, 0);
        assert!(数据.我方在场.is_none());
        assert!(数据.敌方在场.is_none());
        assert!(数据.最新实况.is_none());
        assert!(数据.结束信息.is_none());
        assert!(!数据.出招等待中);
        assert_eq!(数据.版本, 0);
    }

    // ── T9-6：出招等待中 / 结束信息清理 / 掉落物品 ──

    #[test]
    fn 出招等待中_提交后置真_回合结算复位() {
        let mut 数据 = 战斗中数据::default();
        数据.出招等待中 = true; // 模拟 战斗中_交互系统 点击出招后置位
        数据.应用回合结算(&回合结算(9001, 1, 80, 80));
        assert!(!数据.出招等待中, "回合结算到达后应复位出招等待");
        // 战斗结束同样复位
        数据.出招等待中 = true;
        数据.应用战斗结束(&结束推送(9001, true, 10, 20.0, vec![]));
        assert!(!数据.出招等待中, "战斗结束到达后应复位出招等待");
    }

    #[test]
    fn 回合结算_清除上一场战斗的迟到结束信息() {
        let mut 数据 = 战斗中数据::default();
        // 上一场 1001 结束信息残留（放弃后返回主页再开新战）
        数据.应用战斗结束(&结束推送(1001, false, 5, 0.0, vec![]));
        assert!(数据.结束信息.is_some());
        // 新战斗 1002 回合0 到达 → 结束信息应被清除（否则结束态错误展示旧战斗结果）
        数据.应用回合结算(&回合结算(1002, 0, 100, 100));
        assert!(数据.结束信息.is_none(), "新战斗回合结算应清除旧结束信息");
        assert_eq!(数据.战斗id, Some(1002));
    }

    #[test]
    fn 战斗结束_掉落物品映射与文案() {
        let mut 数据 = 战斗中数据::default();
        数据.应用战斗结束(&结束推送(9001, true, 10, 20.0, vec![7, 9]));
        let 结束 = 数据.结束信息.as_ref().unwrap();
        assert_eq!(结束.掉落物品, vec![7, 9]);
        let 文案 = 掉落文案(结束);
        assert!(文案.contains("#7"), "掉落文案应含物品 id: {文案}");
        assert!(文案.contains("#9"));
    }

    #[test]
    fn 掉落文案_无掉落时显示无掉落() {
        let 结束 = 战斗结束信息 {
            玩家胜利: true,
            获得经验值: 10,
            获得能源: 20.0,
            掉落物品: vec![],
        };
        assert_eq!(掉落文案(&结束), "无掉落物品");
    }

    #[test]
    fn 出招可交互_怒气等待与结束判定() {
        // 怒气充足 + 非等待 + 非结束 → 可交互
        assert!(出招可交互(30, 20, false, false));
        // 怒气不足 → 禁用
        assert!(!出招可交互(10, 20, false, false));
        // 等待回合结算 → 禁用（防重复点击）
        assert!(!出招可交互(30, 20, true, false));
        // 战斗结束 → 禁用
        assert!(!出招可交互(30, 20, false, true));
        // 怒气恰好等于消耗 → 可交互
        assert!(出招可交互(20, 20, false, false));
    }

    #[test]
    fn 出招面板签名_随等待结束怒气变化() {
        let 基础 = 出招面板签名值(false, false, 30);
        assert_eq!(基础, 出招面板签名值(false, false, 30));
        // 怒气变化 → 签名变化（实况实时怒气驱动按钮重建）
        assert_ne!(基础, 出招面板签名值(false, false, 40));
        // 等待中 → 签名变化
        assert_ne!(基础, 出招面板签名值(true, false, 30));
        // 战斗结束 → 签名变化
        assert_ne!(基础, 出招面板签名值(false, true, 30));
    }

    /// 状态文案：结束信息优先于实况/NPC 理由
    #[test]
    fn 状态文案_结束信息优先() {
        let mut 数据 = 战斗中数据::default();
        数据.应用战斗结束(&结束推送(9001, true, 10, 20.0, vec![]));
        let 文案 = 状态文案(&数据);
        assert!(文案.contains("胜利"), "结束态应显示胜利: {文案}");
        assert!(文案.contains("经验 10"));
        assert!(文案.contains("能源 20.0"));
    }

    #[test]
    fn 状态文案_实况播报与默认态() {
        let mut 数据 = 战斗中数据::default();
        assert_eq!(状态文案(&数据), "无进行中的战斗");
        数据.战斗id = Some(9001);
        assert_eq!(状态文案(&数据), "等待行动…");
        数据.应用实况(&实况(9001, 50, 70));
        assert!(状态文案(&数据).contains("造成 30 点伤害"));
    }

    #[test]
    fn 状态文案_出招等待中显示等待npc行动() {
        let mut 数据 = 战斗中数据::default();
        数据.战斗id = Some(9001);
        数据.出招等待中 = true;
        assert_eq!(状态文案(&数据), "等待 NPC 行动…");
        // 实况播报优先于等待提示（出招后服务端逐时点推送实况）
        数据.应用实况(&实况(9001, 80, 50));
        assert!(状态文案(&数据).contains("造成 30 点伤害"));
    }

    #[test]
    fn 状态文案_npc行动理由() {
        let mut 数据 = 战斗中数据::default();
        数据.战斗id = Some(9001);
        数据.npc行动理由 = Some("选择了克制技巧".to_string());
        assert!(状态文案(&数据).contains("NPC 决策：选择了克制技巧"));
    }

    // ── T9-5：放弃中标记（防重复 + ack 关联）──
    // 注：`本地放弃结束` 本地兜底已随第四轮原生修复移除（服务端先推送 PVE战斗结束、
    // 后发 ack，同一 TCP 流有序 → ack 到达时权威结束推送必已写入），结束态完全由
    // 权威推送驱动；连接异常由 `连接健康检查` 3s 拆断兜底。见 mod.rs 放弃战斗结果 分支注释。

    #[test]
    fn 放弃中标记_首次置位后续不重发() {
        // 模拟 战斗中_交互系统 的 放弃战斗 点击逻辑：在途时不重发
        let mut 数据 = 战斗中数据::default();
        数据.战斗id = Some(9001);
        // 首次点击：置位并（示意）发指令
        if 数据.放弃中战斗id.is_none() {
            数据.放弃中战斗id = Some(9001);
        }
        assert_eq!(数据.放弃中战斗id, Some(9001));
        // 重复点击：放弃中已置位 → 不再变更（不发指令）
        if 数据.放弃中战斗id.is_none() {
            数据.放弃中战斗id = Some(9001);
        }
        assert_eq!(数据.放弃中战斗id, Some(9001), "重复点击不应重置放弃中标记");
        // 战斗id 为 None 时点击无效（按钮本就不展示，防御性验证）
        let mut 无战斗 = 战斗中数据::default();
        if 无战斗.战斗id.is_some() && 无战斗.放弃中战斗id.is_none() {
            无战斗.放弃中战斗id = Some(9001);
        }
        assert_eq!(无战斗.放弃中战斗id, None);
    }

    #[test]
    fn 放弃中标记_结束推送到达清除() {
        let mut 数据 = 战斗中数据::default();
        数据.应用回合结算(&回合结算(9001, 0, 100, 100));
        数据.放弃中战斗id = Some(9001);
        数据.应用战斗结束(&结束推送(9001, false, 5, 0.0, vec![]));
        assert!(数据.结束信息.is_some());
        assert_eq!(数据.放弃中战斗id, None, "结束推送到达后清除放弃中标记");
    }

    #[test]
    fn 放弃中标记_重置清除() {
        let mut 数据 = 战斗中数据::default();
        数据.战斗id = Some(9001);
        数据.放弃中战斗id = Some(9001);
        数据.重置();
        assert_eq!(数据.放弃中战斗id, None);
        assert_eq!(数据.战斗id, None);
    }

    // ── P0（HP 平滑）：战斗场地按需重建判定 ──

    /// 核心修复：同一对生灵的回合结算（HP/怒气变化、版本 bump）不应重建场地 ——
    /// 只有不重建，HP 条实体才会保留、`hp条更新系统` 补间才能跨回合平滑播放。
    #[test]
    fn 战斗场地需重建_纯数值变化不重建() {
        // 战斗进行中（非结束）、双方在场身份不变、场地非空 → 不重建
        let 期望 = 战斗期望身份(false, Some(&快照(1, 60)), Some(&快照(2, 40)));
        let 当前 = vec![(false, 2), (true, 1)]; // 场地现有卡（同身份）
        assert_eq!(期望, 当前);
        assert!(!战斗场地需重建(false, &期望, &当前, false));
    }

    /// 结束态且场地仍有卡 → 重建（清卡换结束视图）；已换过（无卡）→ 幂等不重建
    #[test]
    fn 战斗场地需重建_结束态重建且幂等() {
        let 期望 = vec![]; // 结束态期望身份为空
        let 当前 = vec![(false, 2), (true, 1)]; // 场地还有卡
        assert!(战斗场地需重建(true, &期望, &当前, false));
        // 已重建为结束视图（无卡）→ 不重复重建（防每帧重建闪烁）
        assert!(!战斗场地需重建(true, &期望, &vec![], false));
    }

    /// 换场（在场生灵实例id 变化）→ 重建
    #[test]
    fn 战斗场地需重建_换场重建() {
        let 期望 = 战斗期望身份(false, Some(&快照(1, 100)), Some(&快照(9, 100)));
        let 当前 = vec![(false, 2), (true, 1)]; // 旧敌方实例id=2，新=9
        assert!(战斗场地需重建(false, &期望, &当前, false));
    }

    /// 首次数据到达（期望非空 vs 场地无卡）→ 重建；场地空 → 重建（占位/初始）
    #[test]
    fn 战斗场地需重建_首次数据与空场地() {
        // 数据已到但场地尚无卡 → 重建（补齐卡）
        let 期望 = 战斗期望身份(false, Some(&快照(1, 100)), Some(&快照(2, 100)));
        assert!(战斗场地需重建(false, &期望, &vec![], false));
        // 场地完全为空（数据未到占位）→ 重建
        assert!(战斗场地需重建(false, &vec![], &vec![], true));
        // 占位态（数据未到、场地已有占位内容非空）→ 不重建
        assert!(!战斗场地需重建(false, &vec![], &vec![], false));
    }

    /// 期望身份：结束/数据未齐 → 空；双方在场 → 排序后的 (false 敌方, true 我方)
    #[test]
    fn 战斗期望身份_结束与数据未齐为空() {
        assert_eq!(战斗期望身份(true, Some(&快照(1, 100)), Some(&快照(2, 100))), vec![]);
        // 我方数据未到 → 空（占位态）
        assert_eq!(战斗期望身份(false, None, Some(&快照(2, 100))), vec![]);
        assert_eq!(战斗期望身份(false, Some(&快照(1, 100)), None), vec![]);
        // 双方在场 → 敌方(false) 在前、我方(true) 在后（排序稳定）
        assert_eq!(
            战斗期望身份(false, Some(&快照(1, 100)), Some(&快照(2, 100))),
            vec![(false, 2), (true, 1)]
        );
    }
}
