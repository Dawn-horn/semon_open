use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_egui::{egui, EguiContexts};

use crate::client::network_task::GUI指令;
use crate::common::协议版本;
use crate::client::ui::components::{
    注册页根, 注册卡片, 注册邮箱锚点, 注册密码锚点, 注册确认密码锚点,
    注册按钮, 返回登录按钮, 注册状态文本, 注册错误文本, 交互按钮, 眼睛类型,
};
use crate::client::ui::resources::{注册页面数据, 字体句柄, 网络通道};
use crate::client::ui::theme::*;
use crate::client::ui::widgets::button::{按钮样式, spawn_扁平按钮, 按钮数据, 常态配色};
use crate::client::ui::pages::overlay_common::{卡片尺寸, 居中卡片锚点, 内容区输入框宽, spawn_眼睛按钮, 眼睛按钮宽};
use super::super::UiPage;

// ═══════════════════════════════════════════
// 注册页混排布局常量（Phase 5，docs/design/phase5-overlay规格.md §3.3）
//
// 视觉由 bevy_ui 承载（整张扁平注册卡片），egui 仅绘制文本输入类控件
// （邮箱 / 密码 / 确认密码 3 个 TextEdit；密码两框的眼睛按钮为 bevy_ui Node，
// 绝对定位在锚点右缘，egui 只做文字输入层）。
// 锚点与 bevy_ui 卡片同源（`注册页_卡片尺寸`），窗口 resize 不错位（分辨率铁律）。
// ═══════════════════════════════════════════

/// 注册卡片默认尺寸（理想尺寸；窗口不足时收缩到下限）
const 卡片宽: f32 = 400.0;
const 卡片高: f32 = 480.0;
const 卡片边距: f32 = SPACING_MD; // 16
const 最小卡片宽: f32 = 260.0;
const 最小卡片高: f32 = 440.0;
/// 输入框锚点高（bevy_ui 预留框高度；egui TextEdit margin 与之匹配）
const 输入框高: f32 = 32.0;
/// 卡片内容区起点相对卡片左缘的 X 偏移：1px 边框 + 24px 内边距（Node 为 BorderBox）
const 内容区X偏移: f32 = 25.0;
/// egui 锚点相对卡片顶的 Y 偏移（flex 自上而下：标题28.8 → 标签16.8 → 锚点32，行距8）
const 邮箱输入框Y偏移: f32 = 87.0;
const 密码输入框Y偏移: f32 = 152.0;
const 确认密码输入框Y偏移: f32 = 217.0;

/// 注册卡片实际尺寸（bevy_ui 与 egui 锚点同源计算）
fn 注册页_卡片尺寸(窗口宽: f32, 窗口高: f32) -> (f32, f32) {
    卡片尺寸(卡片宽, 卡片高, 卡片边距, 最小卡片宽, 最小卡片高, 窗口宽, 窗口高)
}

/// 按当前窗口尺寸计算 egui 输入锚点坐标（与 bevy flexbox 居中同源，不 clamp 到 0）
/// 返回 (内容区横坐标, 邮箱Y, 密码Y, 确认密码Y, 输入框宽)
fn 注册页_锚点(窗口宽: f32, 窗口高: f32) -> (f32, f32, f32, f32, f32) {
    let (卡片实际宽, 卡片实际高) = 注册页_卡片尺寸(窗口宽, 窗口高);
    let (卡片横坐标, 卡片纵坐标) = 居中卡片锚点(窗口宽, 窗口高, 卡片实际宽, 卡片实际高);
    let 输入框宽 = 内容区输入框宽(卡片实际宽, 内容区X偏移);
    (
        卡片横坐标 + 内容区X偏移,
        卡片纵坐标 + 邮箱输入框Y偏移,
        卡片纵坐标 + 密码输入框Y偏移,
        卡片纵坐标 + 确认密码输入框Y偏移,
        输入框宽,
    )
}

/// State::注册页 进入时调用 — 用 bevy_ui 绘制整张扁平注册卡片
pub fn on_enter_注册页(
    mut commands: Commands,
    字体句柄: Res<字体句柄>,
    注册页面数据: Res<注册页面数据>,
    q_window: Query<&Window, With<PrimaryWindow>>,
) {
    let 字体 = 字体句柄.默认.clone();
    let (卡片初始宽, 卡片初始高) = q_window
        .single()
        .map(|窗口| 注册页_卡片尺寸(窗口.width(), 窗口.height()))
        .unwrap_or((卡片宽, 卡片高));
    commands
        .spawn((
            注册页根,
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
                    注册卡片,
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
                        Text::new("注册新账号"),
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
                    // 邮箱标签 + 锚点
                    card.spawn((
                        Text::new("邮箱"),
                        TextFont {
                            font: 字体.clone(),
                            font_size: FONT_BODY,
                            ..default()
                        },
                        TextColor(TEXT_SECONDARY),
                    ));
                    card.spawn((
                        注册邮箱锚点,
                        Node {
                            height: Val::Px(输入框高),
                            border: UiRect::all(Val::Px(1.0)),
                            border_radius: BorderRadius::all(Val::Px(BADGE_RADIUS)),
                            ..default()
                        },
                        BackgroundColor(SURFACE_HIGH),
                        BorderColor::all(BORDER_HIGH),
                    ));
                    // 密码标签 + 锚点
                    card.spawn((
                        Text::new("密码"),
                        TextFont {
                            font: 字体.clone(),
                            font_size: FONT_BODY,
                            ..default()
                        },
                        TextColor(TEXT_SECONDARY),
                    ));
                    // 密码输入锚点（Relative 供眼睛按钮 Absolute 定位；右缘 30px 为眼睛按钮区）
                    card.spawn((
                        注册密码锚点,
                        Node {
                            height: Val::Px(输入框高),
                            position_type: PositionType::Relative,
                            border: UiRect::all(Val::Px(1.0)),
                            border_radius: BorderRadius::all(Val::Px(BADGE_RADIUS)),
                            ..default()
                        },
                        BackgroundColor(SURFACE_HIGH),
                        BorderColor::all(BORDER_HIGH),
                    ))
                    .with_children(|框| {
                        spawn_眼睛按钮(框, 眼睛类型::注册密码);
                    });
                    // 确认密码标签 + 锚点
                    card.spawn((
                        Text::new("确认密码"),
                        TextFont {
                            font: 字体.clone(),
                            font_size: FONT_BODY,
                            ..default()
                        },
                        TextColor(TEXT_SECONDARY),
                    ));
                    // 确认密码输入锚点（同密码锚点：Relative + 右缘眼睛按钮）
                    card.spawn((
                        注册确认密码锚点,
                        Node {
                            height: Val::Px(输入框高),
                            position_type: PositionType::Relative,
                            border: UiRect::all(Val::Px(1.0)),
                            border_radius: BorderRadius::all(Val::Px(BADGE_RADIUS)),
                            ..default()
                        },
                        BackgroundColor(SURFACE_HIGH),
                        BorderColor::all(BORDER_HIGH),
                    ))
                    .with_children(|框| {
                        spawn_眼睛按钮(框, 眼睛类型::注册确认密码);
                    });
                    // 注册按钮（主按钮居中容器）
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
                        let 按钮 = spawn_扁平按钮(wrap, "注册", &字体, 按钮样式::主按钮, true);
                        wrap.commands().entity(按钮).insert(注册按钮);
                    });
                    // 状态文本（注册中叙述，由 注册页_状态同步系统 每帧回写）
                    card.spawn((
                        注册状态文本,
                        Text::new(注册页_状态文案(&注册页面数据)),
                        TextFont {
                            font: 字体.clone(),
                            font_size: FONT_BODY,
                            ..default()
                        },
                        TextColor(TEXT_SECONDARY),
                    ));
                    // 错误消息文本（DANGER，由 注册页_错误消息同步系统 每帧回写）
                    card.spawn((
                        注册错误文本,
                        Text::new(注册页_错误文案(&注册页面数据)),
                        TextFont {
                            font: 字体.clone(),
                            font_size: FONT_BODY,
                            ..default()
                        },
                        TextColor(DANGER),
                    ));
                    // 返回登录按钮（次按钮居中容器）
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
                        let 按钮 = spawn_扁平按钮(wrap, "返回登录", &字体, 按钮样式::次按钮, true);
                        wrap.commands().entity(按钮).insert(返回登录按钮);
                    });
                });
        });
}

/// 注册状态展示文案（注册中 / 就绪）
fn 注册页_状态文案(注册页面数据: &注册页面数据) -> String {
    if 注册页面数据.注册中 {
        "正在注册，请稍候…".to_string()
    } else {
        "创建账号后即可登录游戏".to_string()
    }
}

/// 注册页错误文案：`注册页面数据.错误消息`（无则空；红色 DANGER 展示）
fn 注册页_错误文案(注册页面数据: &注册页面数据) -> String {
    注册页面数据.错误消息.clone().unwrap_or_default()
}

/// 注册页状态同步 — 每帧从 `注册页面数据` 回写状态文本
pub fn 注册页_状态同步系统(
    注册页面数据: Res<注册页面数据>,
    mut q_status: Query<&mut Text, With<注册状态文本>>,
) {
    let 目标 = 注册页_状态文案(&注册页面数据);
    for mut text in &mut q_status {
        if text.0 != 目标 {
            text.0 = 目标.clone();
        }
    }
}

/// 注册页错误消息同步 — 每帧从 `注册页面数据.错误消息` 回写错误文本
pub fn 注册页_错误消息同步系统(
    注册页面数据: Res<注册页面数据>,
    mut q_error: Query<&mut Text, With<注册错误文本>>,
) {
    let 目标 = 注册页_错误文案(&注册页面数据);
    for mut text in &mut q_error {
        if text.0 != 目标 {
            text.0 = 目标.clone();
        }
    }
}

/// 注册页交互 System — 检测注册按钮 / 返回登录按钮点击
pub fn 注册页_交互系统(
    mut interaction_query: Query<
        (&Interaction, &Children),
        (Changed<Interaction>, With<交互按钮>),
    >,
    q_text: Query<&Text>,
    mut 注册页面数据: ResMut<注册页面数据>,
    网络通道: Res<网络通道>,
    mut next_page: ResMut<NextState<UiPage>>,
) {
    for (interaction, children) in &mut interaction_query {
        if *interaction != Interaction::Pressed {
            continue;
        }
        // 读取按钮文字，决定注册 / 返回登录（标签即契约）
        for child in children {
            if let Ok(text) = q_text.get(*child) {
                match text.0.as_str() {
                    "注册" => {
                        尝试注册(&mut 注册页面数据, &网络通道);
                        break;
                    }
                    "返回登录" => {
                        // 返回登录不清理表单（on_exit_注册页 统一清理，防明文残留）
                        next_page.set(UiPage::登录页);
                        break;
                    }
                    _ => {}
                }
            }
        }
        break;
    }
}

/// 注册表单客户端校验（纯逻辑，可单测）— 与旧 gui.rs `尝试注册` 同规则
/// 返回 None = 通过；Some(错误消息) = 不通过（内联 DANGER 展示，不发请求）
fn 校验注册表单(邮箱: &str, 密码: &str, 确认密码: &str) -> Option<&'static str> {
    if !邮箱.contains('@') || !邮箱.contains('.') {
        return Some("邮箱格式不正确，需包含 @ 和 .");
    }
    let 密码长度 = 密码.chars().count();
    if 密码长度 < 6 || 密码长度 > 64 {
        return Some("密码需 6-64 个字符");
    }
    if 密码.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Some("密码不能包含空格或控制字符");
    }
    if 密码 != 确认密码 {
        return Some("两次密码不一致");
    }
    None
}

/// 尝试注册：客户端校验 → 置注册中 → 发 GUI指令::注册
fn 尝试注册(注册页面数据: &mut 注册页面数据, 网络通道: &网络通道) {
    // 请求在途拦截（按钮禁用同步系统同样防住；此处兜底双击）
    if 注册页面数据.注册中 {
        return;
    }
    if let Some(错误) = 校验注册表单(&注册页面数据.邮箱, &注册页面数据.密码, &注册页面数据.确认密码) {
        注册页面数据.错误消息 = Some(错误.to_string());
        return;
    }
    注册页面数据.注册中 = true;
    注册页面数据.错误消息 = None;
    let _ = 网络通道.gui指令发送端.send(GUI指令::注册 {
        邮箱: 注册页面数据.邮箱.clone(),
        密码: 注册页面数据.密码.clone(),
        客户端版本: 协议版本::当前版本,
    });
    log::info!("已发送注册请求: {}", 注册页面数据.邮箱);
}

/// 注册页注册按钮禁用同步 — 按 `注册页面数据.注册中` 切换禁用态 + 「注册中…」
pub fn 注册页_按钮禁用同步系统(
    注册页面数据: Res<注册页面数据>,
    mut q_btn: Query<
        (&mut 按钮数据, &mut BackgroundColor, &mut BorderColor, &Children),
        With<注册按钮>,
    >,
    mut q_text: Query<&mut Text>,
    mut q_text_color: Query<&mut TextColor>,
) {
    let 注册中 = 注册页面数据.注册中;
    for (mut 数据, mut 底色, mut 边框色, children) in &mut q_btn {
        if 数据.禁用 == 注册中 {
            continue;
        }
        数据.禁用 = 注册中;
        let (新底色, 新边框, 文字色) = 常态配色(数据.样式, !注册中);
        底色.0 = 新底色;
        边框色.set_all(新边框);
        let 目标文字 = if 注册中 { "注册中…" } else { "注册" };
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

/// 注册页卡片尺寸同步 — 随窗口 resize 更新卡片 Node 宽高与按钮宽度（分辨率铁律）
pub fn 注册页_卡片尺寸同步系统(
    q_window: Query<&Window, With<PrimaryWindow>>,
    mut q_card: Query<&mut Node, With<注册卡片>>,
    mut q_btn: Query<&mut Node, (With<交互按钮>, Without<注册卡片>)>,
) {
    let Ok(窗口) = q_window.single() else {
        return;
    };
    let (卡片实际宽, 卡片实际高) = 注册页_卡片尺寸(窗口.width(), 窗口.height());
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
    // 卡片收缩时按钮同步收窄（默认 BUTTON_WIDTH=300，不超出卡片内容区）
    let 内容宽 = 卡片实际宽 - 2.0 * 内容区X偏移;
    let 按钮目标宽 = Val::Px(内容宽.min(BUTTON_WIDTH));
    for mut node in &mut q_btn {
        if node.width != 按钮目标宽 {
            node.width = 按钮目标宽;
        }
    }
}

/// State::注册页 退出时调用 — despawn 整个页面实体树 + 清空表单（防明文残留）
pub fn on_exit_注册页(
    mut commands: Commands,
    q_register: Query<Entity, With<注册页根>>,
    mut 注册页面数据: ResMut<注册页面数据>,
) {
    for entity in &q_register {
        commands.entity(entity).despawn_children().despawn();
    }
    // 清空表单与错误（edge case §3.7-7：返回登录再进注册，防明文残留 + 防旧错误串页）
    注册页面数据.邮箱.clear();
    注册页面数据.密码.clear();
    注册页面数据.确认密码.clear();
    注册页面数据.错误消息 = None;
}

/// 注册页 egui 输入 overlay（EguiPrimaryContextPass，run_if in_state(注册页)）
pub fn 注册页_egui_输入框(
    mut contexts: EguiContexts,
    mut 注册页面数据: ResMut<注册页面数据>,
    q_window: Query<&Window, With<PrimaryWindow>>,
) {
    let ctx = contexts.ctx_mut().expect("无法获取 egui 上下文");
    let Ok(窗口) = q_window.single() else {
        return;
    };
    let (内容横坐标, 邮箱输入框纵坐标, 密码输入框纵坐标, 确认密码输入框纵坐标, 输入框宽) =
        注册页_锚点(窗口.width(), 窗口.height());

    // 邮箱输入框
    egui::Area::new(egui::Id::new("注册页_邮箱输入框"))
        .order(egui::Order::Foreground)
        .constrain(false)
        .fixed_pos(egui::pos2(内容横坐标, 邮箱输入框纵坐标))
        .show(ctx, |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut 注册页面数据.邮箱)
                    .desired_width(输入框宽)
                    .margin(egui::Margin { left: 10, right: 10, top: 6, bottom: 6 })
                    .frame(false)
                    .hint_text("请输入邮箱"),
            );
        });

    // 密码输入框（眼睛按钮为 bevy_ui Node，绝对定位在锚点右缘 30px；egui 只做文字输入层）
    // TextEdit 宽 = 输入框宽 - 眼睛按钮宽，只覆盖输入区；右侧 30px 不被 egui 任何 widget
    // 覆盖（Area 无背景/交互，TextEdit 只占左段）→ bevy_ui 眼睛按钮可正常接收点击。
    egui::Area::new(egui::Id::new("注册页_密码输入框"))
        .order(egui::Order::Foreground)
        .constrain(false)
        .fixed_pos(egui::pos2(内容横坐标, 密码输入框纵坐标))
        .show(ctx, |ui| {
            let 显示密码 = 注册页面数据.显示密码;
            ui.add(
                egui::TextEdit::singleline(&mut 注册页面数据.密码)
                    .desired_width(输入框宽 - 眼睛按钮宽)
                    .margin(egui::Margin { left: 10, right: 4, top: 6, bottom: 6 })
                    .frame(false)
                    .password(!显示密码)
                    .hint_text("请输入密码"),
            );
        });

    // 确认密码输入框（同上，egui 只做文字输入层）
    egui::Area::new(egui::Id::new("注册页_确认密码输入框"))
        .order(egui::Order::Foreground)
        .constrain(false)
        .fixed_pos(egui::pos2(内容横坐标, 确认密码输入框纵坐标))
        .show(ctx, |ui| {
            let 确认显示密码 = 注册页面数据.确认显示密码;
            ui.add(
                egui::TextEdit::singleline(&mut 注册页面数据.确认密码)
                    .desired_width(输入框宽 - 眼睛按钮宽)
                    .margin(egui::Margin { left: 10, right: 4, top: 6, bottom: 6 })
                    .frame(false)
                    .password(!确认显示密码)
                    .hint_text("请再次输入密码"),
            );
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 校验注册_邮箱格式() {
        assert!(校验注册表单("abc", "123456", "123456").is_some());
        assert!(校验注册表单("abc@x", "123456", "123456").is_some());
        assert!(校验注册表单("a@b.c", "123456", "123456").is_none());
    }

    #[test]
    fn 校验注册_密码长度与字符() {
        assert_eq!(校验注册表单("a@b.c", "12345", "12345"), Some("密码需 6-64 个字符"));
        assert_eq!(校验注册表单("a@b.c", "123 456", "123 456"), Some("密码不能包含空格或控制字符"));
        // 恰好 6 位通过
        assert!(校验注册表单("a@b.c", "123456", "123456").is_none());
    }

    #[test]
    fn 校验注册_两次密码不一致() {
        assert_eq!(校验注册表单("a@b.c", "123456", "654321"), Some("两次密码不一致"));
    }
}
