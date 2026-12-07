use bevy::prelude::*;

use crate::client::ui::components::交互按钮;
use crate::client::ui::theme::*;

// ═══════════════════════════════════════════
// 扁平按钮（规范 §2.1）
// ═══════════════════════════════════════════

/// 按钮样式：扁平化三档（明日方舟式）
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum 按钮样式 {
    /// 主按钮：白底深字（明日方舟标志性主 CTA）
    主按钮,
    /// 次按钮：灰底白字 + 弱描边
    次按钮,
    /// 危险按钮：红描边红字，底仍灰
    危险,
}

/// 按钮数据组件 — 驱动 hover/press 配色
#[derive(Component)]
pub struct 按钮数据 {
    pub 样式: 按钮样式,
    pub 禁用: bool,
}

/// 生成自适应宽度扁平按钮 — 同 `spawn_扁平按钮`，仅 `width: Percent(100)`（跟随父容器宽度）。
/// 用途：抽屉/侧栏/卡片内 CTA（如携行队伍页抽屉内「返回主页」），固定 300px 会在窄容器溢出。
pub fn spawn_自适应扁平按钮(
    parent: &mut ChildSpawnerCommands,
    文字: &str,
    字体: &Handle<Font>,
    样式: 按钮样式,
    可交互: bool,
) -> Entity {
    let (底色, 边框色, 文字色) = 常态配色(样式, 可交互);

    let mut entity = parent.spawn((
        Node {
            width: Val::Percent(100.0),
            height: Val::Px(BUTTON_HEIGHT),
            border: UiRect::all(Val::Px(1.0)),
            border_radius: BorderRadius::all(Val::Px(BUTTON_RADIUS)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(底色),
        BorderColor::all(边框色),
        按钮数据 { 样式, 禁用: !可交互 },
    ));

    if 可交互 {
        entity.insert(Button);
        entity.insert(交互按钮);
    }

    let id = entity.id();
    entity.with_children(|inner| {
        inner.spawn((
            Text::new(文字),
            TextFont {
                font: 字体.clone(),
                font_size: FONT_H3,
                ..default()
            },
            TextColor(文字色),
        ));
    });
    id
}

/// 生成单个扁平按钮（Node + BackgroundColor + Border + BorderColor，无 shader）
///
/// - `可交互=false` 时为禁用态：底变暗 + 文字灰 + 弱描边（双通道），不挂 `Button`/`交互按钮`，
///   不注册交互（规范 §2.1「禁用态不注册交互」）。
/// - `可交互=true` 时插入 `Button`（hover/press 由 `按钮悬停系统` 驱动）与 `交互按钮` 标记
///   （供页面交互 System 识别）。
pub fn spawn_扁平按钮(
    parent: &mut ChildSpawnerCommands,
    文字: &str,
    字体: &Handle<Font>,
    样式: 按钮样式,
    可交互: bool,
) -> Entity {
    let (底色, 边框色, 文字色) = 常态配色(样式, 可交互);

    let mut entity = parent.spawn((
        Node {
            width: Val::Px(BUTTON_WIDTH),
            height: Val::Px(BUTTON_HEIGHT),
            border: UiRect::all(Val::Px(1.0)),
            border_radius: BorderRadius::all(Val::Px(BUTTON_RADIUS)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(底色),
        BorderColor::all(边框色),
        按钮数据 { 样式, 禁用: !可交互 },
    ));

    if 可交互 {
        entity.insert(Button);
        entity.insert(交互按钮);
    }

    let id = entity.id();
    entity.with_children(|inner| {
        inner.spawn((
            Text::new(文字),
            TextFont {
                font: 字体.clone(),
                font_size: FONT_H3,
                ..default()
            },
            TextColor(文字色),
        ));
    });
    id
}

/// 扁平按钮 hover/press 统一配色 System（禁用态跳过）
pub fn 按钮悬停系统(
    mut query: Query<
        (&Interaction, &按钮数据, &mut BackgroundColor, &mut BorderColor),
        Changed<Interaction>,
    >,
) {
    for (interaction, 数据, mut 底色, mut 边框色) in &mut query {
        if 数据.禁用 {
            continue;
        }
        let (新底色, 新边框) = match *interaction {
            Interaction::Pressed => 按下配色(数据.样式),
            Interaction::Hovered => 悬停配色(数据.样式),
            Interaction::None => {
                let (底色, 边框色, _) = 常态配色(数据.样式, true);
                (底色, 边框色)
            }
        };
        底色.0 = 新底色;
        边框色.set_all(新边框);
    }
}

/// 常态配色（禁用态：明度差 + 文字灰 + 弱描边，双通道，不用灰度滤镜）
/// `pub(crate)`：登录页按钮禁用同步系统（pages/login.rs）复用同一套配色切换禁用态
pub(crate) fn 常态配色(样式: 按钮样式, 可交互: bool) -> (Color, Color, Color) {
    if !可交互 {
        return (Color::srgb(0.13, 0.13, 0.15), BORDER, TEXT_DISABLED);
    }
    match 样式 {
        按钮样式::主按钮 => (WHITE_BTN, BORDER_HIGH, TEXT_DARK),
        按钮样式::次按钮 => (SURFACE, BORDER, TEXT_PRIMARY),
        按钮样式::危险 => (SURFACE, DANGER, DANGER),
    }
}

fn 悬停配色(样式: 按钮样式) -> (Color, Color) {
    match 样式 {
        按钮样式::主按钮 => (WHITE_BTN_HOVER, BORDER_HIGH),
        按钮样式::次按钮 => (SURFACE_HIGH, BORDER_HIGH),
        按钮样式::危险 => (SURFACE_HIGH, DANGER),
    }
}

fn 按下配色(样式: 按钮样式) -> (Color, Color) {
    match 样式 {
        按钮样式::主按钮 => (WHITE_BTN_PRESS, BORDER_HIGH),
        按钮样式::次按钮 => (OVERLAY, BORDER_HIGH),
        按钮样式::危险 => (OVERLAY, DANGER),
    }
}
