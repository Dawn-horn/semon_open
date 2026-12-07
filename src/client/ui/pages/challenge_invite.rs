use bevy::prelude::*;

use crate::client::network_task::GUI指令;
use crate::common::types::{响应挑战请求, 战斗规模};
use crate::client::ui::components::{
    挑战邀请弹窗根, 挑战邀请文本, 挑战倒计时文本, 接受挑战按钮, 拒绝挑战按钮, 交互按钮,
};
use crate::client::ui::resources::{挑战邀请数据, 会话数据, 字体句柄, 网络通道};
use crate::client::ui::theme::*;
use crate::client::ui::widgets::button::{按钮样式, spawn_扁平按钮};
use crate::client::ui::widgets::modal::spawn_弹窗_内容;

// ═══════════════════════════════════════════
// PVP 挑战邀请弹窗（接收方，全局 overlay）
//
// bridge `挑战邀请` 事件 → `挑战邀请数据.邀请` → 本系统 spawn 弹窗；
// 30s 倒计时自动失效（服务端对超时挑战向**发起方**推 `挑战已取消推送`，
// 接收方本弹窗到期自关、不发送任何响应——服务端已移除挑战）。
// ═══════════════════════════════════════════

/// 邀请有效期（秒）— 与服务端 battle_core.rs `清理超时挑战` 阈值一致
const 邀请有效秒: f32 = 30.0;

fn 规模文字(规模: &战斗规模) -> &'static str {
    match 规模 {
        战斗规模::一对一 => "1v1",
        战斗规模::四对四 => "4v4",
        战斗规模::六对六 => "6v6",
    }
}

/// 挑战邀请弹窗管理（Update 无条件）— 按 `挑战邀请数据.邀请` spawn/despawn + 倒计时 + 超时自关
pub fn 挑战邀请_管理系统(
    mut commands: Commands,
    mut 挑战邀请数据: ResMut<挑战邀请数据>,
    会话数据: Res<会话数据>,
    字体句柄: Res<字体句柄>,
    q_弹窗: Query<Entity, With<挑战邀请弹窗根>>,
    // 单查询 + Option 标记：避免两个 `&mut Text` 查询在 Bevy 冲突检测下的歧义
    mut q_texts: Query<
        (&mut Text, Option<&挑战邀请文本>, Option<&挑战倒计时文本>),
        Or<(With<挑战邀请文本>, With<挑战倒计时文本>)>,
    >,
) {
    let 已生成 = !q_弹窗.is_empty();
    if let Some(邀请) = &挑战邀请数据.邀请 {
        // 超时自关（不发送响应；服务端已移除挑战并向发起方推送取消）
        let 剩余 = 邀请有效秒 - 挑战邀请数据.收到时刻.elapsed().as_secs_f32();
        if 剩余 <= 0.0 {
            log::info!("挑战邀请超时自动失效: 挑战id={}", 邀请.挑战id);
            挑战邀请数据.邀请 = None;
            return;
        }
        if !已生成 {
            // spawn 弹窗
            let 字体 = 字体句柄.默认.clone();
            let 队伍非空 = !会话数据.携行队伍.is_empty();
            let 规模 = 规模文字(&邀请.战斗规模);
            let 邀请文案 = format!(
                "玩家「{}」向你发起了 {} 挑战！\n挑战ID: {}",
                邀请.发起方昵称, 规模, 邀请.挑战id
            );
            // 弹窗根须有全屏 Node：子遮罩 `spawn_弹窗_内容` 是 100%×100% Percent 尺寸，
            // 无 Node 根时父尺寸为 0 → 子遮罩无法解析 → 整棵弹窗树不渲染（用户实测问题）
            commands
                .spawn((
                    挑战邀请弹窗根,
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Percent(100.0),
                        ..default()
                    },
                ))
                .with_children(|root| {
                spawn_弹窗_内容(root, "收到挑战邀请", &字体, |panel, 字体| {
                    panel.spawn((
                        挑战邀请文本,
                        Text::new(邀请文案),
                        TextFont {
                            font: 字体.clone(),
                            font_size: FONT_BODY,
                            ..default()
                        },
                        TextColor(TEXT_PRIMARY),
                    ));
                    panel.spawn((
                        挑战倒计时文本,
                        Text::new(""),
                        TextFont {
                            font: 字体.clone(),
                            font_size: FONT_BODY,
                            ..default()
                        },
                        TextColor(WARNING),
                        Node {
                            margin: UiRect::top(Val::Px(SPACING_XS)),
                            ..default()
                        },
                    ));
                    // 操作区：接受（队伍非空才可交互）/ 拒绝 —— 按钮 300px 宽，垂直堆叠
                    panel.spawn((
                        Node {
                            width: Val::Percent(100.0),
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            row_gap: Val::Px(SPACING_XS),
                            margin: UiRect::top(Val::Px(SPACING_MD)),
                            ..default()
                        },
                    ))
                    .with_children(|ops| {
                        let 接受 = spawn_扁平按钮(ops, "接受", 字体, 按钮样式::主按钮, 队伍非空);
                        ops.commands().entity(接受).insert(接受挑战按钮);
                        let 拒绝 = spawn_扁平按钮(ops, "拒绝", 字体, 按钮样式::次按钮, true);
                        ops.commands().entity(拒绝).insert(拒绝挑战按钮);
                    });
                    if !队伍非空 {
                        panel.spawn((
                            Text::new("请先设置携行队伍才能接受挑战"),
                            TextFont {
                                font: 字体.clone(),
                                font_size: FONT_BODY,
                                ..default()
                            },
                            TextColor(WARNING),
                            Node {
                                margin: UiRect::top(Val::Px(SPACING_XS)),
                                ..default()
                            },
                        ));
                    }
                });
            });
        }
        // 邀请文本 + 倒计时文本回写
        let 规模 = 规模文字(&邀请.战斗规模);
        let 目标邀请 = format!(
            "玩家「{}」向你发起了 {} 挑战！\n挑战ID: {}",
            邀请.发起方昵称, 规模, 邀请.挑战id
        );
        let 秒 = 剩余.ceil().max(0.0) as u32;
        let 目标倒计时 = format!("剩余 {秒} 秒（超时自动失效）");
        for (mut text, invite_marker, count_marker) in &mut q_texts {
            if invite_marker.is_some() {
                if text.0 != 目标邀请 {
                    text.0 = 目标邀请.clone();
                }
            } else if count_marker.is_some() && text.0 != 目标倒计时 {
                text.0 = 目标倒计时.clone();
            }
        }
    } else if 已生成 {
        for e in &q_弹窗 {
            commands.entity(e).despawn();
        }
    }
}

/// 挑战邀请弹窗交互 System — 接受 / 拒绝
pub fn 挑战邀请_交互系统(
    mut interaction_query: Query<
        (&Interaction, &Children),
        (Changed<Interaction>, With<交互按钮>, With<接受挑战按钮>),
    >,
    mut interaction_reject: Query<
        (&Interaction, &Children),
        (Changed<Interaction>, With<交互按钮>, With<拒绝挑战按钮>),
    >,
    mut 挑战邀请数据: ResMut<挑战邀请数据>,
    会话数据: Res<会话数据>,
    网络通道: Res<网络通道>,
) {
    let Some(邀请) = 挑战邀请数据.邀请.clone() else {
        return;
    };
    for (interaction, _children) in &mut interaction_query {
        if *interaction != Interaction::Pressed {
            continue;
        }
        // 接受：参战生灵 = 携行队伍（服务端校验；空队伍按钮已禁用，双保险）
        if 会话数据.携行队伍.is_empty() {
            continue;
        }
        let _ = 网络通道.gui指令发送端.send(GUI指令::响应挑战(响应挑战请求 {
            挑战id: 邀请.挑战id,
            接受: true,
            参战生灵: Some(会话数据.携行队伍.clone()),
        }));
        挑战邀请数据.邀请 = None;
        log::info!("已接受挑战: 挑战id={}", 邀请.挑战id);
        return;
    }
    for (interaction, _children) in &mut interaction_reject {
        if *interaction != Interaction::Pressed {
            continue;
        }
        let _ = 网络通道.gui指令发送端.send(GUI指令::响应挑战(响应挑战请求 {
            挑战id: 邀请.挑战id,
            接受: false,
            参战生灵: None,
        }));
        挑战邀请数据.邀请 = None;
        log::info!("已拒绝挑战: 挑战id={}", 邀请.挑战id);
        return;
    }
}
