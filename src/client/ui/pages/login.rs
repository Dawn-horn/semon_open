use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_egui::{egui, EguiContexts};

use crate::client::登录状态;
use crate::client::network_task::GUI指令;
use crate::common::协议版本;
use crate::client::ui::components::{
    登录页根, 登录状态文本, 登录错误文本, 邮箱输入锚点, 密码输入锚点, 记住登录锚点, 登录按钮, 登录卡片,
    登录页注册入口按钮, 眼睛类型,
    交互按钮,
};
use crate::client::ui::resources::{字体句柄, 登录页面数据, 登录输入数据, 网络通道};
use crate::client::ui::theme::*;
use crate::client::ui::widgets::button::{按钮样式, spawn_扁平按钮, 按钮数据, 常态配色};
use crate::client::ui::pages::overlay_common::{spawn_眼睛按钮, 眼睛按钮宽};

use super::super::UiPage;

// ═══════════════════════════════════════════
// 登录页混排布局常量（T6-4 / T6-5 / T6-6）
//
// 视觉由 bevy_ui 承载（整张扁平登录卡片），egui 仅绘制文本输入类控件
// （邮箱输入框 / 密码输入框（眼睛按钮为 bevy_ui Node，egui 只做文字输入层） / 记住登录 checkbox）。
// T6-5：egui 坐标不再写死 800×600——每帧读取窗口实际尺寸动态计算锚点。
// T6-6：卡片尺寸随窗口收缩（bevy_ui 与 egui 同源 `登录页_卡片尺寸`）——
// 窗口小于卡片时两边用同一公式，去掉「clamp 到 0」（bevy flexbox 居中允许溢出到负坐标，
// egui 用 constrain(false) 保持一致），彻底消除小窗口错位。
// egui 坐标空间 = bevy 窗口逻辑像素（bevy_egui 以 scale_factor 作 pixels_per_point，DPI 由 bevy_egui 处理）。
// ═══════════════════════════════════════════

/// 登录卡片默认尺寸（窗口足够大时的理想尺寸）
const 卡片宽: f32 = 400.0;
/// Phase 5：卡片高 +64（新增「注册新账号」入口按钮 56 + 行距 8）
const 卡片高: f32 = 424.0;
/// 卡片距窗口边缘的最小边距（窗口尺寸 - 2×边距 作为卡片收缩上限）
const 卡片边距: f32 = SPACING_MD; // 16
/// 卡片收缩下限（窄/矮窗口仍保留可用面积；窗口小于「下限+2×边距」时卡片溢出，
/// 两图层同源公式仍对齐，仅部分元素越出窗口）
const 最小卡片宽: f32 = 260.0;
const 最小卡片高: f32 = 404.0;
/// 输入框锚点高（bevy_ui 预留框高度；egui TextEdit margin 与之匹配）
const 输入框高: f32 = 32.0;
/// 记住登录行高（bevy_ui 预留行）
const 记住行高: f32 = 20.0;
/// 卡片内容区起点相对卡片左缘的 X 偏移：1px 边框 + 24px 内边距（Node 为 BorderBox）
const 内容区X偏移: f32 = 25.0;
/// egui 锚点相对卡片顶的 Y 偏移（由卡片内 flex 布局，Text line_height = 1.2 × font_size 推算）
const 邮箱输入框Y偏移: f32 = 87.0;
const 密码输入框Y偏移: f32 = 151.0;
const 记住登录Y偏移: f32 = 191.0;

/// 登录卡片实际尺寸（bevy_ui 与 egui 锚点同源计算）：
/// 默认 卡片宽×卡片高；窗口小于「尺寸 + 2×边距」时收缩，下限 最小卡片宽/高。
fn 登录页_卡片尺寸(窗口宽: f32, 窗口高: f32) -> (f32, f32) {
    let 宽 = (卡片宽.min(窗口宽 - 2.0 * 卡片边距)).max(最小卡片宽);
    let 高 = (卡片高.min(窗口高 - 2.0 * 卡片边距)).max(最小卡片高);
    (宽, 高)
}

/// 按当前窗口尺寸计算 egui 输入锚点坐标：登录卡片在 bevy_ui 中居中
/// （与 `登录页_卡片尺寸` 同源，bevy flexbox 居中 = (窗口-卡片)/2，本函数完全一致，
/// 不 clamp 到 0——bevy 允许卡片溢出到负坐标，egui 侧用 `Area::constrain(false)` 保持一致）。
/// 返回 (内容区横坐标, 邮箱输入框纵坐标, 密码输入框纵坐标, 记住登录纵坐标, 输入框宽度)。
fn 登录页_锚点(窗口宽: f32, 窗口高: f32) -> (f32, f32, f32, f32, f32) {
    let (卡片实际宽, 卡片实际高) = 登录页_卡片尺寸(窗口宽, 窗口高);
    let 卡片横坐标 = (窗口宽 - 卡片实际宽) / 2.0;
    let 卡片纵坐标 = (窗口高 - 卡片实际高) / 2.0;
    let 输入框宽 = 卡片实际宽 - 2.0 * 内容区X偏移; // 2×(1px 边框 + 24px 内边距)
    (
        卡片横坐标 + 内容区X偏移,
        卡片纵坐标 + 邮箱输入框Y偏移,
        卡片纵坐标 + 密码输入框Y偏移,
        卡片纵坐标 + 记住登录Y偏移,
        输入框宽,
    )
}

/// State::登录页 进入时调用 — 用 bevy_ui 绘制整张扁平登录卡片
/// （居中卡片 + 标题 + 标签 + 输入框锚点 + 登录按钮 + 状态/错误文本）；
/// 仅文本输入框（邮箱/密码）与记住登录 checkbox 由 `登录页_egui_输入框` 对齐锚点绘制（混排设计 v4.3 §5.3）。
/// T6-6：卡片宽高按当前窗口自适应（`登录页_卡片尺寸`），窗口 resize 后由
/// `登录页_卡片尺寸同步系统` 更新；与 egui 锚点同源，小窗口不错位。
///
/// 卡片内容区（BorderBox：默认 400×360，1px 边框 + 24px 内边距 → 内容 350 宽）flex 布局：
/// 标题(28.8) → 邮箱标签(16.8) → 邮箱锚点(32) → 密码标签(16.8) → 密码锚点(32)
/// → 记住登录(20) → 登录按钮(56) → 状态文本(16.8) → 错误文本(16.8)，行距 8；
/// 由此推算三个 egui 锚点相对卡片顶的 Y 偏移：87 / 151 / 191（实际坐标由 `登录页_锚点` 按窗口尺寸动态计算）。
pub fn on_enter_登录页(
    mut commands: Commands,
    字体句柄: Res<字体句柄>,
    登录页面数据: Res<登录页面数据>,
    q_window: Query<&Window, With<PrimaryWindow>>,
) {
    let 字体 = 字体句柄.默认.clone();
    // 初始卡片尺寸 = 当前窗口自适应值（窗口未就绪时回退默认 卡片宽×卡片高）
    let (卡片初始宽, 卡片初始高) = q_window
        .single()
        .map(|窗口| 登录页_卡片尺寸(窗口.width(), 窗口.height()))
        .unwrap_or((卡片宽, 卡片高));
    commands
        .spawn((
            登录页根,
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
            // ── 扁平登录卡片（SURFACE 底 + BORDER_HIGH 1px + 圆角 4px，规范 §2）──
            parent
                .spawn((
                    登录卡片,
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
                        Text::new("账号登录"),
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
                    // 邮箱标签
                    card.spawn((
                        Text::new("邮箱"),
                        TextFont {
                            font: 字体.clone(),
                            font_size: FONT_BODY,
                            ..default()
                        },
                        TextColor(TEXT_SECONDARY),
                    ));
                    // 邮箱输入框锚点（bevy_ui 视觉框；egui TextEdit 对齐绘制，透明底）
                    card.spawn((
                        邮箱输入锚点,
                        Node {
                            height: Val::Px(输入框高),
                            border: UiRect::all(Val::Px(1.0)),
                            border_radius: BorderRadius::all(Val::Px(BADGE_RADIUS)),
                            ..default()
                        },
                        BackgroundColor(SURFACE_HIGH),
                        BorderColor::all(BORDER_HIGH),
                    ));
                    // 密码标签
                    card.spawn((
                        Text::new("密码"),
                        TextFont {
                            font: 字体.clone(),
                            font_size: FONT_BODY,
                            ..default()
                        },
                        TextColor(TEXT_SECONDARY),
                    ));
                    // 密码输入框锚点（Relative 供眼睛按钮 Absolute 定位；右缘 30px 为眼睛按钮区）
                    card.spawn((
                        密码输入锚点,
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
                        spawn_眼睛按钮(框, 眼睛类型::登录密码);
                    });
                    // 记住登录锚点（透明占位行；egui checkbox 对齐绘制）
                    card.spawn((
                        记住登录锚点,
                        Node {
                            height: Val::Px(记住行高),
                            ..default()
                        },
                    ));
                    // 登录按钮（扁平主按钮居中容器：宽度 100% 随卡片收缩自动跟随；
                    // 禁用态/「登录中…」文字由 登录页_按钮禁用同步系统 切换；
                    // 按钮自身宽度由 登录页_卡片尺寸同步系统 在卡片收缩时同步缩小）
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
                        let 按钮 = spawn_扁平按钮(wrap, "登录", &字体, 按钮样式::主按钮, true);
                        wrap.commands().entity(按钮).insert(登录按钮);
                    });
                    // 登录状态文本（登录中/成功过渡/失败/未登录状态叙述，由 登录页_状态同步系统 每帧回写）
                    card.spawn((
                        登录状态文本,
                        Text::new(登录页_状态文案(&登录页面数据)),
                        TextFont {
                            font: 字体.clone(),
                            font_size: FONT_BODY,
                            ..default()
                        },
                        TextColor(TEXT_SECONDARY),
                    ));
                    // 错误消息文本（红色 DANGER，由 登录页_错误消息同步系统 每帧回写）
                    card.spawn((
                        登录错误文本,
                        Text::new(登录页_错误文案(&登录页面数据)),
                        TextFont {
                            font: 字体.clone(),
                            font_size: FONT_BODY,
                            ..default()
                        },
                        TextColor(DANGER),
                    ));
                    // Phase 5：「注册新账号」入口（次按钮；点击跳转注册页）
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
                        let 按钮 = spawn_扁平按钮(wrap, "注册新账号", &字体, 按钮样式::次按钮, true);
                        wrap.commands().entity(按钮).insert(登录页注册入口按钮);
                    });
                });
        });
}

/// 登录状态展示文案：未登录 / 登录中 / 登录失败 / 已登录
/// （具体原因/提示由红色 `登录错误文本` 承载，避免两行重复）
fn 登录页_状态文案(登录页面数据: &登录页面数据) -> String {
    match 登录页面数据.登录状态 {
        登录状态::登录中 => "正在连接服务器并登录，请稍候…".to_string(),
        登录状态::已登录 => "登录成功，正在进入主页…".to_string(),
        登录状态::登录失败 => "登录失败，请检查后重试".to_string(),
        登录状态::未登录 => "未登录 · 等待登录".to_string(),
    }
}

/// 登录页错误文案：`登录页面数据.错误消息`（无则空；红色 DANGER 展示）
fn 登录页_错误文案(登录页面数据: &登录页面数据) -> String {
    登录页面数据.错误消息.clone().unwrap_or_default()
}

/// 登录页状态同步 — 每帧从 `登录页面数据` 回写状态文本（状态由 `启动自动登录`/网络桥接更新）
pub fn 登录页_状态同步系统(
    登录页面数据: Res<登录页面数据>,
    mut q_status: Query<&mut Text, With<登录状态文本>>,
) {
    let 目标 = 登录页_状态文案(&登录页面数据);
    for mut text in &mut q_status {
        if text.0 != 目标 {
            text.0 = 目标.clone();
        }
    }
}

/// 登录页错误消息同步 — 每帧从 `登录页面数据.错误消息` 回写错误文本（红色 DANGER）
pub fn 登录页_错误消息同步系统(
    登录页面数据: Res<登录页面数据>,
    mut q_error: Query<&mut Text, With<登录错误文本>>,
) {
    let 目标 = 登录页_错误文案(&登录页面数据);
    for mut text in &mut q_error {
        if text.0 != 目标 {
            text.0 = 目标.clone();
        }
    }
}

/// 登录页交互 System — 检测 bevy_ui 扁平按钮点击
/// （登录按钮触发登录；Phase 5 起「注册新账号」入口跳转注册页）
pub fn 登录页_交互系统(
    mut interaction_query: Query<
        (&Interaction, &Children),
        (Changed<Interaction>, With<交互按钮>),
    >,
    q_text: Query<&Text>,
    mut 登录页面数据: ResMut<登录页面数据>,
    登录输入数据: Res<登录输入数据>,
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
                    "注册新账号" => {
                        next_page.set(UiPage::注册页);
                        break;
                    }
                    "登录" => 处理登录点击(&mut 登录页面数据, &登录输入数据, &网络通道),
                    _ => {}
                }
                break;
            }
        }
        break;
    }
}

/// 登录点击：置登录中 → 发 GUI指令::登录（表单校验 + 状态机）
fn 处理登录点击(
    登录页面数据: &mut 登录页面数据,
    登录输入数据: &登录输入数据,
    网络通道: &网络通道,
) {
    // 登录中/已登录（过渡帧）忽略重复点击（按钮禁用态由 登录页_按钮禁用同步系统 同步）
    if matches!(登录页面数据.登录状态, 登录状态::登录中 | 登录状态::已登录) {
        return;
    }
    // 表单非空校验：空表单点击给出提示（不再依赖 egui 的 可登录 禁用逻辑）
    if 登录输入数据.邮箱.trim().is_empty() || 登录输入数据.密码.is_empty() {
        登录页面数据.错误消息 = Some("请输入邮箱和密码".into());
        return;
    }
    // 与 T6-1 自动登录同款指令：置「登录中」→ 发 GUI指令::登录
    登录页面数据.登录状态 = 登录状态::登录中;
    登录页面数据.错误消息 = None;
    let _ = 网络通道.gui指令发送端.send(GUI指令::登录 {
        邮箱: 登录输入数据.邮箱.clone(),
        密码: 登录输入数据.密码.clone(),
        客户端版本: 协议版本::当前版本,
    });
    log::info!("已发送手动登录请求: {}", 登录输入数据.邮箱);
}

/// 登录页登录按钮禁用同步 — 按 `登录页面数据.登录状态` 切换禁用态
/// （底色/边框/文字色复用 widgets/button.rs 扁平配色 + 「登录」↔「登录中…」文字）
pub fn 登录页_按钮禁用同步系统(
    登录页面数据: Res<登录页面数据>,
    mut q_btn: Query<
        (&mut 按钮数据, &mut BackgroundColor, &mut BorderColor, &Children),
        With<登录按钮>,
    >,
    mut q_text: Query<&mut Text>,
    mut q_text_color: Query<&mut TextColor>,
) {
    let 正在登录 = matches!(登录页面数据.登录状态, 登录状态::登录中 | 登录状态::已登录);
    for (mut 数据, mut 底色, mut 边框色, children) in &mut q_btn {
        if 数据.禁用 == 正在登录 {
            continue;
        }
        数据.禁用 = 正在登录;
        let (新底色, 新边框, 文字色) = 常态配色(数据.样式, !正在登录);
        底色.0 = 新底色;
        边框色.set_all(新边框);
        let 目标文字 = if 正在登录 { "登录中…" } else { "登录" };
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

/// 登录页卡片尺寸同步 — 随窗口 resize 更新登录卡片 Node 宽高与登录按钮宽度
/// （T6-6：卡片随窗口收缩，bevy_ui 与 egui 锚点同源 `登录页_卡片尺寸`，小窗口不错位；
///  卡内输入锚点/标签/容器为 Stretch/Percent 自动跟随，仅卡片自身与固定宽按钮需显式更新）
pub fn 登录页_卡片尺寸同步系统(
    q_window: Query<&Window, With<PrimaryWindow>>,
    mut q_card: Query<&mut Node, With<登录卡片>>,
    // 登录按钮 + 注册新账号入口按钮（Phase 5）随卡片收缩同步收窄
    mut q_btn: Query<
        &mut Node,
        (Or<(With<登录按钮>, With<登录页注册入口按钮>)>, Without<登录卡片>),
    >,
) {
    let Ok(窗口) = q_window.single() else {
        return; // 主窗口尚未就绪，下一帧再试
    };
    let (卡片实际宽, 卡片实际高) = 登录页_卡片尺寸(窗口.width(), 窗口.height());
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
    // 卡片收缩时登录按钮同步收窄（默认 BUTTON_WIDTH=300，不超出卡片内容区）
    let 内容宽 = 卡片实际宽 - 2.0 * 内容区X偏移;
    let 按钮目标宽 = Val::Px(内容宽.min(BUTTON_WIDTH));
    for mut node in &mut q_btn {
        if node.width != 按钮目标宽 {
            node.width = 按钮目标宽;
        }
    }
}

/// State::登录页 退出时调用 — despawn 整个页面实体树
pub fn on_exit_登录页(
    mut commands: Commands,
    q_login: Query<Entity, With<登录页根>>,
) {
    for entity in &q_login {
        commands.entity(entity).despawn_children().despawn();
    }
}

/// 登录页 egui 输入 overlay（EguiPrimaryContextPass，run_if in_state(登录页)）
///
/// 混排设计（v4.3 §5.3 + T6-4）：bevy_ui 绘制整张扁平登录卡片，egui **仅**保留文本输入类控件
/// ——邮箱输入框、密码输入框、记住登录 checkbox。按钮与错误消息均已迁至 bevy_ui。
/// T6-5/T6-6：锚点每帧按窗口尺寸动态计算（`登录页_锚点` 与 bevy 卡片同源 `登录页_卡片尺寸`）；
/// `Area::constrain(false)` 允许负坐标（窗口小于最小卡片时 bevy flexbox 居中溢出到负坐标，
/// egui 不二次钳制，两图层完全对齐）。
/// TextEdit 使用 frame(false) 透明底，视觉框由下方 bevy_ui 锚点 Node（SURFACE_HIGH + BORDER_HIGH）提供。
pub fn 登录页_egui_输入框(
    mut contexts: EguiContexts,
    mut 登录输入数据: ResMut<登录输入数据>,
    q_window: Query<&Window, With<PrimaryWindow>>,
) {
    let ctx = contexts.ctx_mut().expect("无法获取 egui 上下文");
    let Ok(窗口) = q_window.single() else {
        return; // 主窗口尚未就绪，下一帧再试
    };
    // 窗口逻辑像素 = egui 坐标空间（bevy_egui 用 scale_factor 作 pixels_per_point，DPI 安全）
    let (内容横坐标, 邮箱输入框纵坐标, 密码输入框纵坐标, 记住登录纵坐标, 输入框宽) =
        登录页_锚点(窗口.width(), 窗口.height());

    // 邮箱输入框（对齐 邮箱输入锚点；singleline + hint，透明底）
    egui::Area::new(egui::Id::new("登录页_邮箱输入框"))
        .order(egui::Order::Foreground)
        .constrain(false)
        .fixed_pos(egui::pos2(内容横坐标, 邮箱输入框纵坐标))
        .show(ctx, |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut 登录输入数据.邮箱)
                    .desired_width(输入框宽)
                    .margin(egui::Margin { left: 10, right: 10, top: 6, bottom: 6 })
                    .frame(false)
                    .hint_text("请输入邮箱"),
            );
        });

    // 密码输入框（眼睛按钮为 bevy_ui Node，绝对定位在锚点右缘 30px；egui 只做文字输入层）
    // TextEdit 宽 = 输入框宽 - 眼睛按钮宽，只覆盖输入区；右侧 30px 不被 egui 任何 widget
    // 覆盖（Area 无背景/交互，TextEdit 只占左段）→ bevy_ui 眼睛按钮可正常接收点击。
    egui::Area::new(egui::Id::new("登录页_密码输入框"))
        .order(egui::Order::Foreground)
        .constrain(false)
        .fixed_pos(egui::pos2(内容横坐标, 密码输入框纵坐标))
        .show(ctx, |ui| {
            let 显示密码 = 登录输入数据.显示密码;
            ui.add(
                egui::TextEdit::singleline(&mut 登录输入数据.密码)
                    .desired_width(输入框宽 - 眼睛按钮宽)
                    .margin(egui::Margin { left: 10, right: 4, top: 6, bottom: 6 })
                    .frame(false)
                    .password(!显示密码)
                    .hint_text("请输入密码"),
            );
        });

    // 记住登录（输入类控件，egui 合理；对齐 记住登录锚点；持久化到配置属 Phase 5）
    egui::Area::new(egui::Id::new("登录页_记住登录"))
        .order(egui::Order::Foreground)
        .constrain(false)
        .fixed_pos(egui::pos2(内容横坐标, 记住登录纵坐标))
        .show(ctx, |ui| {
            ui.checkbox(&mut 登录输入数据.记住登录, "记住登录");
        });
}
