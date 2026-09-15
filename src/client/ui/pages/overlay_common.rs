//! Phase 5 overlay 共享锚点计算（分辨率铁律同源，docs/design/ak-flat-ui-spec.md §6）
//!
//! 登录页（pages/login.rs）的「同源卡片尺寸 + 动态锚点 + `Area::constrain(false)`」模式泛化：
//! 注册页 / 昵称弹窗 / 玩家搜索页 共用本模块函数，保证 bevy_ui 卡片与 egui 输入锚点
//! 在任何窗口尺寸下同源计算、不错位。各 overlay 再包一层页内常量与 Y 偏移
//! （`<页>_卡片尺寸(窗口宽,窗口高)` / `<页>_锚点(窗口宽,窗口高)`）。
//!
//! 另含密码框内嵌眼睛按钮的 **bevy_ui 实现**（HTML 主流密码组件 Bootstrap/shadcn/Tailwind
//! 模式）：眼睛按钮是输入框锚点内的绝对定位 Node（30×32 右缘点击区），图标用 Node
//! 圆角/描边绘制（项目字体不含 emoji，禁止 emoji 字符）；egui 侧**只**保留 TextEdit
//! 文字输入层（宽 = 输入框宽 - 眼睛按钮宽），不再绘制任何装饰/按钮。

use bevy::prelude::*;
use bevy::ui::FocusPolicy;

use crate::client::ui::components::{眼睛按钮, 眼睛类型, 眼睛睁眼图标, 眼睛闭眼图标};
use crate::client::ui::resources::{登录输入数据, 注册页面数据};
use crate::client::ui::theme::*;

/// 卡片尺寸：理想尺寸 + min(窗口-2×边距) + 收缩下限（登录页_卡片尺寸 泛化）
pub fn 卡片尺寸(
    理想宽: f32, 理想高: f32, 边距: f32, 最小宽: f32, 最小高: f32,
    窗口宽: f32, 窗口高: f32,
) -> (f32, f32) {
    (
        (理想宽.min(窗口宽 - 2.0 * 边距)).max(最小宽),
        (理想高.min(窗口高 - 2.0 * 边距)).max(最小高),
    )
}

/// bevy flexbox 居中 = (窗口 - 卡片)/2，不 clamp 到 0（登录页_锚点 泛化；
/// egui 侧用 `Area::constrain(false)` 保持负坐标一致）
pub fn 居中卡片锚点(窗口宽: f32, 窗口高: f32, 卡片宽: f32, 卡片高: f32) -> (f32, f32) {
    ((窗口宽 - 卡片宽) / 2.0, (窗口高 - 卡片高) / 2.0)
}

/// 输入框宽 = 卡片宽 - 2×(1px 边框 + 24px 内边距)
pub fn 内容区输入框宽(卡片宽: f32, 内容区X偏移: f32) -> f32 {
    卡片宽 - 2.0 * 内容区X偏移
}

// ═══════════════════════════════════════════
// 密码框内嵌眼睛按钮（bevy_ui Node，HTML 主流密码组件模式）
// ═══════════════════════════════════════════

/// 密码框内嵌眼睛按钮宽（输入框内右侧 30px 点击区；egui TextEdit desired_width = 输入框宽 - 本值）
pub const 眼睛按钮宽: f32 = 30.0;

/// 眼睛按钮高 = 输入框锚点视觉框高（登录/注册页 输入框高 均 32px）
const 眼睛按钮高: f32 = 32.0;

/// 密码输入框锚点内生成眼睛按钮（bevy_ui Node）— 调用方须保证锚点 Node 为
/// `position_type: PositionType::Relative`。
///
/// 布局：按钮 `Absolute + right: 0` 贴锚点右缘（30×32 点击区），`FocusPolicy::Block`
/// 拦截点击；egui 密码 TextEdit desired_width = 输入框宽 - 眼睛按钮宽，右侧 30px 不被
/// egui 任何 widget 覆盖（Area 无交互/无背景，TextEdit 只占左段）→ bevy_ui 按钮可正常
/// 接收点击（这是「egui 只做文字输入层」架构的正确性点）。
///
/// 图标：睁眼/闭眼两个子图标**都** spawn，由 `眼睛图标同步系统` 按掩码布尔切换
/// `Visibility`；图标色 = theme TEXT_SECONDARY，居中于 30×32 按钮区。
pub fn spawn_眼睛按钮(parent: &mut ChildSpawnerCommands, 类型: 眼睛类型) -> Entity {
    let mut btn = parent.spawn((
        眼睛按钮(类型),
        Button,
        Interaction::default(),
        FocusPolicy::Block,
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(0.0),
            right: Val::Px(0.0),
            width: Val::Px(眼睛按钮宽),
            height: Val::Px(眼睛按钮高),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
    ));
    let id = btn.id();
    btn.with_children(|inner| {
        // 睁眼图标（显示密码中）：12×12 容器 flex 居中 → 外环（12×12 描边圆环）+ 瞳孔（4×4 实心）
        // 绝对定位重叠于按钮区中心（30×32）：left=(30-12)/2=9, top=(32-12)/2=10
        inner
            .spawn((
                眼睛睁眼图标,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(9.0),
                    top: Val::Px(10.0),
                    width: Val::Px(12.0),
                    height: Val::Px(12.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
            ))
            .with_children(|睁眼容器| {
                睁眼容器
                    .spawn((
                        Node {
                            width: Val::Px(12.0),
                            height: Val::Px(12.0),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border: UiRect::all(Val::Px(1.5)),
                            border_radius: BorderRadius::all(Val::Percent(50.0)),
                            ..default()
                        },
                        BorderColor::all(TEXT_SECONDARY),
                    ))
                    .with_children(|外环| {
                        外环.spawn((
                            Node {
                                width: Val::Px(4.0),
                                height: Val::Px(4.0),
                                border_radius: BorderRadius::all(Val::Percent(50.0)),
                                ..default()
                            },
                            BackgroundColor(TEXT_SECONDARY),
                        ));
                    });
            });
        // 闭眼图标（掩码中）：睁眼形状（外环+瞳孔）叠加 45° 斜线 = HTML eye-off 图标
        // 绝对定位与睁眼完全重叠于按钮区中心（30×32）：left=(30-12)/2=9, top=(32-12)/2=10
        inner
            .spawn((
                眼睛闭眼图标,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(9.0),
                    top: Val::Px(10.0),
                    width: Val::Px(12.0),
                    height: Val::Px(12.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
            ))
            .with_children(|闭眼容器| {
                // 外环（与睁眼同款描边圆环）
                闭眼容器
                    .spawn((
                        Node {
                            width: Val::Px(12.0),
                            height: Val::Px(12.0),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border: UiRect::all(Val::Px(1.5)),
                            border_radius: BorderRadius::all(Val::Percent(50.0)),
                            ..default()
                        },
                        BorderColor::all(TEXT_SECONDARY),
                    ))
                    .with_children(|外环| {
                        // 瞳孔（与睁眼同款实心圆）
                        外环.spawn((
                            Node {
                                width: Val::Px(4.0),
                                height: Val::Px(4.0),
                                border_radius: BorderRadius::all(Val::Percent(50.0)),
                                ..default()
                            },
                            BackgroundColor(TEXT_SECONDARY),
                        ));
                    });
                // 45° 斜线划过眼睛（eye-off 语义）：16×2 细线居中旋转，
                // 相对 12×12 容器：left=(12-16)/2=-2, top=(12-2)/2=5
                // 注意：bevy_ui 0.18 节点旋转用 UiTransform（非 Transform 组件）
                闭眼容器.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(-2.0),
                        top: Val::Px(5.0),
                        width: Val::Px(16.0),
                        height: Val::Px(2.0),
                        border_radius: BorderRadius::all(Val::Px(1.0)),
                        ..default()
                    },
                    UiTransform::from_rotation(Rot2::radians(std::f32::consts::FRAC_PI_4)),
                    BackgroundColor(TEXT_SECONDARY),
                ));
            });
    });
    id
}

/// 眼睛类型 → 对应 Resource 掩码布尔（登录页 / 注册页 共享路由）
fn 眼睛按钮显示中(登录输入数据: &登录输入数据, 注册页面数据: &注册页面数据, 类型: 眼睛类型) -> bool {
    match 类型 {
        眼睛类型::登录密码 => 登录输入数据.显示密码,
        眼睛类型::注册密码 => 注册页面数据.显示密码,
        眼睛类型::注册确认密码 => 注册页面数据.确认显示密码,
    }
}

/// 眼睛类型 → 写回对应 Resource 掩码布尔（点击后切换）
fn 切换眼睛掩码(登录输入数据: &mut 登录输入数据, 注册页面数据: &mut 注册页面数据, 类型: 眼睛类型) {
    match 类型 {
        眼睛类型::登录密码 => 登录输入数据.显示密码 = !登录输入数据.显示密码,
        眼睛类型::注册密码 => 注册页面数据.显示密码 = !注册页面数据.显示密码,
        眼睛类型::注册确认密码 => 注册页面数据.确认显示密码 = !注册页面数据.确认显示密码,
    }
}

/// 眼睛图标同步系统（Update，无条件注册）— 按对应掩码布尔切换每个眼睛按钮下
/// 睁眼/闭眼图标的 `Visibility`：显示密码中 = 睁眼可见、闭眼隐藏；掩码中反之。
/// 无眼睛按钮实体时早退（登录/注册页未激活）。
pub fn 眼睛图标同步系统(
    登录输入数据: Res<登录输入数据>,
    注册页面数据: Res<注册页面数据>,
    q_btn: Query<(&眼睛按钮, &Children)>,
    mut q_icon: Query<(&mut Visibility, Option<&眼睛睁眼图标>, Option<&眼睛闭眼图标>)>,
) {
    for (按钮, children) in &q_btn {
        let 显示中 = 眼睛按钮显示中(&登录输入数据, &注册页面数据, 按钮.0);
        for &child in children {
            let Ok((mut visibility, 睁眼, 闭眼)) = q_icon.get_mut(child) else {
                continue;
            };
            // 睁眼 = 显示中可见；闭眼 = 掩码中可见（睁眼/闭眼各一，互斥）
            let 目标可见 = if 睁眼.is_some() {
                显示中
            } else if 闭眼.is_some() {
                !显示中
            } else {
                continue;
            };
            let 目标 = if 目标可见 {
                Visibility::Visible
            } else {
                Visibility::Hidden
            };
            if *visibility != 目标 {
                *visibility = 目标;
            }
        }
    }
}

/// 眼睛按钮交互系统（Update，无条件注册）— `Pressed` 点击 → 切换对应 Resource 掩码布尔
/// （egui 密码 TextEdit 下一帧按新值决定 password(true/false)，图标同步系统同帧回写）。
/// 无眼睛按钮实体时早退（登录/注册页未激活）。
pub fn 眼睛按钮交互系统(
    mut 登录输入数据: ResMut<登录输入数据>,
    mut 注册页面数据: ResMut<注册页面数据>,
    mut q_btn: Query<(&Interaction, &眼睛按钮), Changed<Interaction>>,
) {
    for (interaction, 按钮) in &mut q_btn {
        if *interaction != Interaction::Pressed {
            continue;
        }
        切换眼睛掩码(&mut 登录输入数据, &mut 注册页面数据, 按钮.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 卡片尺寸_窗口充足取理想值() {
        assert_eq!(卡片尺寸(400.0, 480.0, 16.0, 260.0, 440.0, 800.0, 600.0), (400.0, 480.0));
    }

    #[test]
    fn 卡片尺寸_窗口缩小收缩但保下限() {
        // 窗口 300×340：宽 = max(min(400, 300-32), 260) = max(268, 260) = 268；
        // 高 = max(min(480, 340-32), 440) = max(308, 440) = 440（触发下限）
        assert_eq!(卡片尺寸(400.0, 480.0, 16.0, 260.0, 440.0, 300.0, 340.0), (268.0, 440.0));
        // 窗口小于下限+2×边距 → 溢出到负坐标（不 clamp，铁律）
        assert_eq!(卡片尺寸(400.0, 480.0, 16.0, 260.0, 440.0, 200.0, 200.0), (260.0, 440.0));
    }

    #[test]
    fn 居中锚点_与输入框宽() {
        assert_eq!(居中卡片锚点(800.0, 600.0, 400.0, 480.0), (200.0, 60.0));
        // 窗口小于卡片 → 负坐标（egui 用 constrain(false) 保持一致）
        assert_eq!(居中卡片锚点(200.0, 200.0, 260.0, 440.0), (-30.0, -120.0));
        assert_eq!(内容区输入框宽(400.0, 25.0), 350.0);
        assert_eq!(内容区输入框宽(260.0, 25.0), 210.0);
    }

    // ── 眼睛按钮掩码路由（纯函数，防类型 → 布尔映射回归）──

    fn 登录数据(显示密码: bool) -> 登录输入数据 {
        登录输入数据 {
            邮箱: String::new(),
            密码: String::new(),
            记住登录: false,
            显示密码,
        }
    }

    fn 注册数据(显示密码: bool, 确认显示密码: bool) -> 注册页面数据 {
        注册页面数据 {
            邮箱: String::new(),
            密码: String::new(),
            确认密码: String::new(),
            注册中: false,
            错误消息: None,
            显示密码,
            确认显示密码,
        }
    }

    #[test]
    fn 眼睛路由_登录密码() {
        let mut 登录 = 登录数据(false);
        let mut 注册 = 注册数据(true, true);
        assert!(!眼睛按钮显示中(&登录, &注册, 眼睛类型::登录密码));
        切换眼睛掩码(&mut 登录, &mut 注册, 眼睛类型::登录密码);
        assert!(登录.显示密码);
        assert!(注册.显示密码, "登录密码切换不影响注册密码");
        assert!(注册.确认显示密码, "登录密码切换不影响确认密码");
    }

    #[test]
    fn 眼睛路由_注册密码与确认密码() {
        let mut 登录 = 登录数据(false);
        let mut 注册 = 注册数据(false, false);
        assert!(!眼睛按钮显示中(&登录, &注册, 眼睛类型::注册密码));
        切换眼睛掩码(&mut 登录, &mut 注册, 眼睛类型::注册密码);
        assert!(注册.显示密码);
        assert!(!注册.确认显示密码, "注册密码切换不影响确认密码");
        assert!(!登录.显示密码, "注册密码切换不影响登录密码");
        切换眼睛掩码(&mut 登录, &mut 注册, 眼睛类型::注册确认密码);
        assert!(注册.确认显示密码);
        assert!(注册.显示密码, "确认密码切换不影响注册密码");
    }
}
