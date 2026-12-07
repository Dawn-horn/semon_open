use bevy::prelude::*;

use crate::client::network_task::GUI指令;
use crate::client::ui::components::{
    初始生灵弹窗根, 初始生灵选项按钮, 初始生灵提示文本, 交互按钮,
};
use crate::client::ui::resources::{初始生灵弹窗数据, 字体句柄, 网络通道};
use crate::client::ui::theme::*;
use crate::client::ui::widgets::modal::spawn_弹窗_内容;

// ═══════════════════════════════════════════
// 初始生灵选择弹窗（全局 overlay）— 新账号 onboarding
//
// 触发：登录成功且 生灵列表 为空（无参战生灵）→ 强制选择第一只生灵。
// 选项与旧 gui.rs `选择你的初始生灵` 一致：1=妙蛙种子 / 2=小火龙 / 3=杰尼龟 / 69=皮卡丘。
// 事件直连触发（不再轮询）：依赖链确定——bridge 在 `登录成功` 分支发 `请求生灵列表`
// （ui/mod.rs），服务端响应 `生灵列表已更新` 必在已登录之后到达；mpsc FIFO ⇒ 无乱序窗口。
// 在 ui/mod.rs `生灵列表已更新` 分支直连触发（保持「昵称弹窗优先」守卫）；
// 昵称弹窗显示中错过时，由 `昵称已更新` 分支（弹窗关闭后）补触发。
// ═══════════════════════════════════════════

/// 初始生灵选项（模板编号, 名称, 描述）— 与旧 gui.rs 一致
const 初始生灵选项: [(u32, &str, &str); 4] = [
    (1, "妙蛙种子", "木属相，擅长吸取和毒粉"),
    (2, "小火龙", "火属相，擅长火焰攻击和剑舞"),
    (3, "杰尼龟", "水属相，擅长水系攻击和防御"),
    (69, "皮卡丘", "雷属相，速度快，擅长电击"),
];

/// 初始生灵弹窗管理（Update 无条件）— 按 `显示弹窗` spawn/despawn + 回写提示文本
pub fn 初始生灵_管理系统(
    mut commands: Commands,
    初始生灵弹窗数据: Res<初始生灵弹窗数据>,
    字体句柄: Res<字体句柄>,
    q_弹窗: Query<Entity, With<初始生灵弹窗根>>,
    mut q_tip: Query<&mut Text, With<初始生灵提示文本>>,
) {
    let 已生成 = !q_弹窗.is_empty();
    if 初始生灵弹窗数据.显示弹窗 && !已生成 {
        let 字体 = 字体句柄.默认.clone();
        // 弹窗根须有全屏 Node：子遮罩 `spawn_弹窗_内容` 是 100%×100% Percent 尺寸，
        // 无 Node 根时父尺寸为 0 → 子遮罩无法解析 → 整棵弹窗树不渲染（用户实测问题）
        commands
            .spawn((
                初始生灵弹窗根,
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    ..default()
                },
            ))
            .with_children(|root| {
            spawn_弹窗_内容(root, "选择你的初始生灵", &字体, |panel, 字体| {
                panel.spawn((
                    初始生灵提示文本,
                    Text::new("欢迎来到生灵世界，请选择你的第一只生灵伙伴："),
                    TextFont {
                        font: 字体.clone(),
                        font_size: FONT_BODY,
                        ..default()
                    },
                    TextColor(TEXT_SECONDARY),
                ));
                for (编号, 名称, 描述) in 初始生灵选项 {
                    panel
                        .spawn((
                            初始生灵选项按钮 { 模板编号: 编号 },
                            交互按钮,
                            Button,
                            Node {
                                width: Val::Percent(100.0),
                                flex_direction: FlexDirection::Row,
                                justify_content: JustifyContent::SpaceBetween,
                                align_items: AlignItems::Center,
                                padding: UiRect::all(Val::Px(SPACING_SM)),
                                margin: UiRect::top(Val::Px(SPACING_SM)),
                                border: UiRect::all(Val::Px(1.0)),
                                border_radius: BorderRadius::all(Val::Px(BADGE_RADIUS)),
                                ..default()
                            },
                            BackgroundColor(SURFACE),
                            BorderColor::all(BORDER),
                        ))
                        .with_children(|row| {
                            row.spawn((
                                Text::new(名称),
                                TextFont {
                                    font: 字体.clone(),
                                    font_size: FONT_H3,
                                    ..default()
                                },
                                TextColor(TEXT_PRIMARY),
                            ));
                            row.spawn((
                                Text::new(描述),
                                TextFont {
                                    font: 字体.clone(),
                                    font_size: FONT_BODY,
                                    ..default()
                                },
                                TextColor(TEXT_SECONDARY),
                            ));
                        });
                }
            });
        });
    } else if !初始生灵弹窗数据.显示弹窗 && 已生成 {
        for e in &q_弹窗 {
            commands.entity(e).despawn();
        }
    }

    // 提示文本：选择中 → 「正在获取生灵…」；错误消息 → DANGER 红字
    let 目标 = if 初始生灵弹窗数据.选择中 {
        "正在获取生灵…".to_string()
    } else {
        初始生灵弹窗数据.错误消息.clone().unwrap_or_else(|| {
            "欢迎来到生灵世界，请选择你的第一只生灵伙伴：".to_string()
        })
    };
    for mut text in &mut q_tip {
        if text.0 != 目标 {
            text.0 = 目标.clone();
        }
    }
}

/// 初始生灵弹窗交互 System — 选项行点击 → 发 GUI指令::选择初始生灵(编号)
pub fn 初始生灵_交互系统(
    mut interaction_query: Query<
        (&Interaction, &初始生灵选项按钮),
        (Changed<Interaction>, With<交互按钮>),
    >,
    mut 初始生灵弹窗数据: ResMut<初始生灵弹窗数据>,
    网络通道: Res<网络通道>,
) {
    for (interaction, 按钮) in &mut interaction_query {
        if *interaction != Interaction::Pressed {
            continue;
        }
        if 初始生灵弹窗数据.选择中 {
            continue; // 请求在途，重复点击拦截
        }
        初始生灵弹窗数据.选择中 = true;
        初始生灵弹窗数据.错误消息 = None;
        let _ = 网络通道.gui指令发送端.send(GUI指令::选择初始生灵(按钮.模板编号));
        log::info!("已发送选择初始生灵请求: 模板编号={}", 按钮.模板编号);
    }
}
