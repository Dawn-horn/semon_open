use bevy::prelude::*;

use crate::client::ui::theme::*;

// ═══════════════════════════════════════════
// 扁平 HP 条（规范 §2.3）
// ═══════════════════════════════════════════

/// HP 条数据组件 — 战斗页 HP 插值 System 通过修改 `当前/最大` 驱动 `Hp条更新系统`
#[derive(Component)]
pub struct Hp条数据 {
    pub 我方: bool,
    pub 当前: f32,
    pub 最大: f32,
}

/// 内层 fill 标记（供 `Hp条更新系统` 定位）
#[derive(Component)]
pub struct Hp条填充;

/// 生成扁平 HP 条：外层轨道（HP_TRACK，高 10px、圆角 2px）+ 内层 fill（百分比宽）
/// 我方 fill=`SUCCESS`（偏蓝绿），敌方 fill=`DANGER`；低血量（<30%）fill 切 `DANGER_FILL` 静态纯色。
/// 纯 Node 实现，无 shader（v4.2 风险表 #1 的 Node.width 百分比方案直接采用）。
pub fn spawn_hp条(
    parent: &mut ChildSpawnerCommands,
    width: Val,
    当前: f32,
    最大: f32,
    我方: bool,
) -> Entity {
    let 比例 = 血量比例(当前, 最大);
    let fill色 = hp填充色(比例, 我方);

    let mut entity = parent.spawn((
        Hp条数据 { 我方, 当前, 最大 },
        Node {
            width,
            height: Val::Px(10.0),
            border_radius: BorderRadius::all(Val::Px(2.0)),
            overflow: Overflow::clip(),
            ..default()
        },
        BackgroundColor(HP_TRACK),
    ));

    let id = entity.id();
    entity.with_children(|inner| {
        inner.spawn((
            Hp条填充,
            Node {
                width: Val::Percent(比例 * 100.0),
                height: Val::Percent(100.0),
                border_radius: BorderRadius::all(Val::Px(2.0)),
                ..default()
            },
            BackgroundColor(fill色),
        ));
    });
    id
}

/// HP 数值区：固定宽度容器内 "HP" 居左 + 数值居右（SpaceBetween）
///
/// 数值独立成 Text 并置于固定宽度容器（64px，恰好容纳 "HP" + 4 位数值，
/// 按 HarmonyOS Sans SC Semibold @14px 度量，宁小勿大留余量），
/// 避免 "HP 123" 单 Text 在 3 位数值时被 Flex 折行（规范 §2.3，与 HP 条同风格）。
pub fn spawn_hp数值(
    parent: &mut ChildSpawnerCommands,
    字体: &Handle<Font>,
    数值: u32,
) {
    parent
        .spawn((
            Node {
                width: Val::Px(64.0),
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            },
        ))
        .with_children(|hptext| {
            hptext.spawn((
                Text::new("HP"),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_BODY,
                    ..default()
                },
                TextColor(TEXT_SECONDARY),
            ));
            hptext.spawn((
                Text::new(数值.to_string()),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_BODY,
                    ..default()
                },
                TextColor(TEXT_SECONDARY),
            ));
        });
}

/// HP 条更新 System — `Hp条数据` 变化时同步 fill 宽度与颜色（静态插值目标，非脉冲动画）
pub fn Hp条更新系统(
    mut 条: Query<(&Hp条数据, &Children), Changed<Hp条数据>>,
    mut 填充: Query<(&mut Node, &mut BackgroundColor), With<Hp条填充>>,
) {
    for (数据, children) in &mut 条 {
        let 比例 = 血量比例(数据.当前, 数据.最大);
        let fill色 = hp填充色(比例, 数据.我方);
        for child in children {
            if let Ok((mut node, mut bg)) = 填充.get_mut(*child) {
                node.width = Val::Percent(比例 * 100.0);
                bg.0 = fill色;
            }
        }
    }
}

fn 血量比例(当前: f32, 最大: f32) -> f32 {
    if 最大 > 0.0 {
        (当前 / 最大).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// 低血量（<30%）→ `DANGER_FILL` 静态纯色（无闪烁，见规范 §2.3）
fn hp填充色(比例: f32, 我方: bool) -> Color {
    if 比例 < 0.3 {
        DANGER_FILL
    } else if 我方 {
        SUCCESS
    } else {
        DANGER
    }
}
