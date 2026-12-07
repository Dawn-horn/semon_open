use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_egui::{egui, EguiContexts};

use crate::client::network_task::GUI指令;
use crate::client::ui::components::{
    昵称弹窗根, 昵称输入锚点, 昵称确认按钮, 昵称错误文本, 昵称提示文本, 交互按钮,
};
use crate::client::ui::resources::{昵称弹窗数据, 字体句柄, 网络通道};
use crate::client::ui::theme::*;
use crate::client::ui::widgets::button::{按钮样式, spawn_扁平按钮, 按钮数据, 常态配色};
use crate::client::ui::widgets::modal::spawn_弹窗_内容;
use crate::client::ui::pages::overlay_common::居中卡片锚点;

// ═══════════════════════════════════════════
// 昵称弹窗（全局 overlay，非页面）— docs/design/phase5-overlay规格.md §4
//
// 触发：登录成功且 用户信息.昵称 为空 → 强制设置（无「稍后」）。
// 事件直连触发（不再轮询）：真实协议顺序为——
//   服务端 core.rs:467 先发 登录响应、:474 后推 用户信息响应；
//   客户端 network_task.rs:456 先发 登录成功 事件、:463 才进入 已连接循环 收 用户信息已更新。
// mpsc FIFO ⇒ UI 事件顺序确定（登录成功 → 用户信息已更新），
// 在 ui/mod.rs `网络事件::用户信息已更新` 分支直连触发，不会漏触发
// （早期注释声称顺序写反，已纠正）。
// 遮罩复用 `spawn_弹窗_内容`（× 为纯装饰 Text 无交互），Block 拾取禁导航。
// ═══════════════════════════════════════════

/// 弹窗面板固定 480 宽；高度由内容自适应 ≈260（推算值，锚点按此近似）
const 弹窗宽: f32 = 480.0;
const 弹窗高: f32 = 260.0;
const 内容区X偏移: f32 = 25.0; // 1px 边框 + 24px 内边距
/// 昵称输入锚点相对面板顶的 Y 偏移（面板：padding24 + 标题21.6 + 分隔线17 + 提示16.8 + 标签16.8 + 行距8×4）
const 昵称输入框Y偏移: f32 = 112.0;

/// 昵称弹窗锚点：面板固定 480×260 居中（窗口过小时居中溢出，egui constrain(false) 对齐）
fn 昵称弹窗_锚点(窗口宽: f32, 窗口高: f32) -> (f32, f32, f32) {
    let (面板横坐标, 面板纵坐标) = 居中卡片锚点(窗口宽, 窗口高, 弹窗宽, 弹窗高);
    (
        面板横坐标 + 内容区X偏移,
        面板纵坐标 + 昵称输入框Y偏移,
        弹窗宽 - 2.0 * 内容区X偏移,
    )
}

/// 昵称弹窗管理（Update 无条件）— 按 `显示弹窗` spawn/despawn 弹窗树 + 回写错误文本
pub fn 昵称弹窗_管理系统(
    mut commands: Commands,
    昵称弹窗数据: Res<昵称弹窗数据>,
    字体句柄: Res<字体句柄>,
    q_弹窗: Query<Entity, With<昵称弹窗根>>,
    mut q_error: Query<&mut Text, With<昵称错误文本>>,
) {
    let 已生成 = !q_弹窗.is_empty();
    if 昵称弹窗数据.显示弹窗 && !已生成 {
        let 字体 = 字体句柄.默认.clone();
        // 弹窗根须有全屏 Node：子遮罩 `spawn_弹窗_内容` 是 100%×100% Percent 尺寸，
        // 无 Node 根时父尺寸为 0 → 子遮罩无法解析 → 整棵弹窗树不渲染（用户实测问题）
        commands
            .spawn((
                昵称弹窗根,
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    ..default()
                },
            ))
            .with_children(|root| {
            spawn_弹窗_内容(root, "设置昵称", &字体, |panel, 字体| {
                // 提示文本
                panel.spawn((
                    昵称提示文本,
                    Text::new("首次登录请先设置昵称，1-20 个字符"),
                    TextFont {
                        font: 字体.clone(),
                        font_size: FONT_BODY,
                        ..default()
                    },
                    TextColor(TEXT_SECONDARY),
                ));
                // 标签
                panel.spawn((
                    Text::new("昵称"),
                    TextFont {
                        font: 字体.clone(),
                        font_size: FONT_BODY,
                        ..default()
                    },
                    TextColor(TEXT_SECONDARY),
                    Node {
                        margin: UiRect::top(Val::Px(SPACING_SM)),
                        ..default()
                    },
                ));
                // 输入锚点（bevy_ui 视觉框；egui 昵称 TextEdit 对齐绘制）
                panel.spawn((
                    昵称输入锚点,
                    Node {
                        height: Val::Px(32.0),
                        margin: UiRect::top(Val::Px(SPACING_SM)),
                        border: UiRect::all(Val::Px(1.0)),
                        border_radius: BorderRadius::all(Val::Px(BADGE_RADIUS)),
                        ..default()
                    },
                    BackgroundColor(SURFACE_HIGH),
                    BorderColor::all(BORDER_HIGH),
                ));
                // 错误文本（由 昵称弹窗_管理系统 回写）
                panel.spawn((
                    昵称错误文本,
                    Text::new(""),
                    TextFont {
                        font: 字体.clone(),
                        font_size: FONT_BODY,
                        ..default()
                    },
                    TextColor(DANGER),
                    Node {
                        margin: UiRect::top(Val::Px(SPACING_SM)),
                        ..default()
                    },
                ));
                // 确认按钮（设置中禁用 + 「设置中…」由 昵称弹窗_按钮禁用同步系统 切换）
                panel.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(BUTTON_HEIGHT),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        margin: UiRect::top(Val::Px(SPACING_SM)),
                        ..default()
                    },
                ))
                .with_children(|wrap| {
                    let 按钮 = spawn_扁平按钮(wrap, "确认", 字体, 按钮样式::主按钮, true);
                    wrap.commands().entity(按钮).insert(昵称确认按钮);
                });
            });
        });
    } else if !昵称弹窗数据.显示弹窗 && 已生成 {
        for e in &q_弹窗 {
            commands.entity(e).despawn();
        }
    }

    // 错误文本每帧回写（弹窗存在时生效；无弹窗则无实体，早退）
    let 目标 = 昵称弹窗数据.错误消息.clone().unwrap_or_default();
    for mut text in &mut q_error {
        if text.0 != 目标 {
            text.0 = 目标.clone();
        }
    }
}

/// 昵称弹窗交互 System — 确认按钮点击 → 客户端校验 → 发 GUI指令::设置昵称
pub fn 昵称弹窗_交互系统(
    mut interaction_query: Query<
        (&Interaction, &Children),
        (Changed<Interaction>, With<交互按钮>, With<昵称确认按钮>),
    >,
    mut 昵称弹窗数据: ResMut<昵称弹窗数据>,
    网络通道: Res<网络通道>,
) {
    for (interaction, _children) in &mut interaction_query {
        if *interaction != Interaction::Pressed {
            continue;
        }
        if 昵称弹窗数据.设置中 {
            continue; // 请求在途，重复点击拦截
        }
        // 客户端校验（与 core.rs:983 服务端校验昵称 同规则；empty/长度 先于 common 校验拦下）
        let 昵称 = 昵称弹窗数据.昵称.trim().to_string();
        if 昵称.is_empty() {
            昵称弹窗数据.错误消息 = Some("昵称不能为空".to_string());
            continue;
        }
        let 长度 = 昵称.chars().count();
        if 长度 < 1 || 长度 > 20 {
            昵称弹窗数据.错误消息 = Some("昵称长度必须在 1 到 20 个字符之间".to_string());
            continue;
        }
        if let Some(错误) = crate::common::validation::校验昵称(&昵称) {
            昵称弹窗数据.错误消息 = Some(错误.to_string());
            continue;
        }
        昵称弹窗数据.设置中 = true;
        昵称弹窗数据.错误消息 = None;
        let _ = 网络通道.gui指令发送端.send(GUI指令::设置昵称(昵称));
        log::info!("已发送设置昵称请求");
        break;
    }
}

/// 昵称弹窗确认按钮禁用同步 — 按 `昵称弹窗数据.设置中` 切换禁用态 + 「设置中…」
pub fn 昵称弹窗_按钮禁用同步系统(
    昵称弹窗数据: Res<昵称弹窗数据>,
    mut q_btn: Query<
        (&mut 按钮数据, &mut BackgroundColor, &mut BorderColor, &Children),
        With<昵称确认按钮>,
    >,
    mut q_text: Query<&mut Text>,
    mut q_text_color: Query<&mut TextColor>,
) {
    let 设置中 = 昵称弹窗数据.设置中;
    for (mut 数据, mut 底色, mut 边框色, children) in &mut q_btn {
        if 数据.禁用 == 设置中 {
            continue;
        }
        数据.禁用 = 设置中;
        let (新底色, 新边框, 文字色) = 常态配色(数据.样式, !设置中);
        底色.0 = 新底色;
        边框色.set_all(新边框);
        let 目标文字 = if 设置中 { "设置中…" } else { "确认" };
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

/// 昵称弹窗 egui 输入 overlay（EguiPrimaryContextPass，无条件 — 全局弹窗不受页面状态限制）
pub fn 昵称弹窗_egui_输入框(
    mut contexts: EguiContexts,
    mut 昵称弹窗数据: ResMut<昵称弹窗数据>,
    q_window: Query<&Window, With<PrimaryWindow>>,
) {
    if !昵称弹窗数据.显示弹窗 {
        return; // 弹窗未显示时不绘制（避免空 Area 残留）
    }
    let ctx = contexts.ctx_mut().expect("无法获取 egui 上下文");
    let Ok(窗口) = q_window.single() else {
        return;
    };
    let (内容横坐标, 昵称输入框纵坐标, 输入框宽) = 昵称弹窗_锚点(窗口.width(), 窗口.height());
    egui::Area::new(egui::Id::new("昵称弹窗_昵称输入框"))
        .order(egui::Order::Foreground)
        .constrain(false)
        .fixed_pos(egui::pos2(内容横坐标, 昵称输入框纵坐标))
        .show(ctx, |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut 昵称弹窗数据.昵称)
                    .desired_width(输入框宽)
                    .margin(egui::Margin { left: 10, right: 10, top: 6, bottom: 6 })
                    .frame(false)
                    .hint_text("请输入昵称"),
            );
        });
}
