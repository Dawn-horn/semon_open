use bevy::prelude::*;
use bevy_tweening::{lens::Lens, Tween, TweenAnim};
use std::time::Duration;

use crate::client::ui::theme::*;

// ═══════════════════════════════════════════
// 扁平 HP 条（规范 §2.3）
// ═══════════════════════════════════════════

/// HP 条数据组件 — 战斗页 HP 插值 System 通过修改 `当前/最大` 驱动 `hp条更新系统`
#[derive(Component)]
pub struct Hp条数据 {
    pub 我方: bool,
    pub 当前: f32,
    pub 最大: f32,
}

/// 内层 fill 标记（供 `hp条更新系统` 定位）
#[derive(Component)]
pub struct Hp条填充;

/// 自定义 Lens：补间 `Node.width`（Percent 百分比，0.0~1.0 比例）
///
/// bevy_tweening 0.15 未提供 Node.width 专用 Lens，自定义实现；
/// 由 `hp条更新系统` 在目标值变化时生成 `TweenAnim` 驱动 fill 平滑过渡。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NodeWidthLens {
    /// 起点比例（0.0~1.0，当前显示宽度）
    pub start: f32,
    /// 终点比例（0.0~1.0，目标宽度）
    pub end: f32,
}

impl Lens<Node> for NodeWidthLens {
    fn lerp(&mut self, mut target: Mut<'_, Node>, ratio: f32) {
        let 比例 = self.start + (self.end - self.start) * ratio;
        target.width = Val::Percent(比例.clamp(0.0, 1.0) * 100.0);
    }
}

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

/// 是否需要启动补间：起点与目标比例差异超过阈值（0.1%）才启动，否则直接落位。
///
/// 纯逻辑，单测覆盖：目标变化（受击）→ true（应启动补间）；微小差异 → false（不重启补间）。
pub fn 需启动补间(起点比例: f32, 目标比例: f32) -> bool {
    (起点比例 - 目标比例).abs() > 0.001
}

/// HP 条更新 System — `Hp条数据` 变化时启动补间驱动 fill 宽度（bevy_tweening 0.15）
///
/// 数值同步系统每帧写入目标值（回合结算/实况），本系统以**当前显示宽度**为起点、
/// 目标比例为终点启动 0.5s QuadraticOut 补间：受击后平滑下降而非瞬移；
/// 实况高频小改时重启动画平滑跟随（不跳变）。fill 颜色仍即时切换（低血变红）。
///
/// 补间起点读取 `Node.width` 而非 `Hp条数据.当前`：保证中途重定向时从当前显示值
/// 继续（`bevy_tweening` 的 `animator_system` 每帧改写 fill 宽度，插值中 `Hp条数据`
/// 保持权威目标值不变——表现值由补间承载，避免与数值同步系统竞争写同一字段）。
pub fn hp条更新系统(
    mut commands: Commands,
    mut 条: Query<(&Hp条数据, &Children), Changed<Hp条数据>>,
    mut 填充: Query<(&mut Node, &mut BackgroundColor), With<Hp条填充>>,
) {
    for (数据, children) in &mut 条 {
        let 目标比例 = 血量比例(数据.当前, 数据.最大);
        let fill色 = hp填充色(目标比例, 数据.我方);
        for child in children {
            if let Ok((mut node, mut bg)) = 填充.get_mut(*child) {
                bg.0 = fill色;
                // 当前显示宽度作为补间起点（平滑追赶；实况覆盖时重启动画而非跳变）
                let 起点比例 = match node.width {
                    Val::Percent(p) => (p / 100.0).clamp(0.0, 1.0),
                    _ => 目标比例,
                };
                if 需启动补间(起点比例, 目标比例) {
                    let 补间 = Tween::new(
                        EaseFunction::QuadraticOut,
                        Duration::from_millis(500),
                        NodeWidthLens { start: 起点比例, end: 目标比例 },
                    );
                    commands.entity(*child).insert(TweenAnim::new(补间));
                } else {
                    node.width = Val::Percent(目标比例 * 100.0);
                }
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

// ═══════════════════════════════════════════
// 单元测试（纯逻辑）
// ═══════════════════════════════════════════

#[cfg(test)]
mod tests {
    use super::*;

    /// 受击目标变化 → 应启动补间（HP 平滑的核心前提）
    #[test]
    fn 需启动补间_目标变化启动() {
        // 满血 100% 受击到 60% → 起点与目标差异显著 → 启动补间
        assert!(需启动补间(1.0, 0.6));
        // 反向（回复）：40% → 90% → 启动补间
        assert!(需启动补间(0.4, 0.9));
        // 微小受击（1 点/100 血 = 0.01）→ 超过 0.1% 阈值 → 仍启动（一次伤害结算一次动画）
        assert!(需启动补间(1.0, 0.99));
    }

    /// 起点与目标几乎一致（重建落位/无实际变化）→ 不重启补间
    #[test]
    fn 需启动补间_微小差异不重启() {
        // 完全相同 → 不启动
        assert!(!需启动补间(0.6, 0.6));
        // 0.0005 差异（< 0.001 阈值）→ 不启动（避免实况微扰重启动画）
        assert!(!需启动补间(0.6, 0.6005));
        assert!(!需启动补间(0.6005, 0.6));
    }

    /// 血量比例钳制到 [0,1]
    #[test]
    fn 血量比例_钳制与除零() {
        assert!((血量比例(50.0, 100.0) - 0.5).abs() < 1e-6);
        assert_eq!(血量比例(0.0, 100.0), 0.0);
        assert_eq!(血量比例(150.0, 100.0), 1.0); // 溢出钳制
        assert_eq!(血量比例(50.0, 0.0), 0.0); // 最大为 0 防御
        assert_eq!(血量比例(0.0, 0.0), 0.0);
    }
}
