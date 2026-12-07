use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_egui::{egui, EguiContexts};

use crate::client::network_task::GUI指令;
use crate::common::creature::{属相转索引, 属相转字符串, 属相顺序};
use crate::common::types::{属相, 生灵实例, 设置携行队伍请求, 成长阶段};
use crate::client::ui::components::{
    交互按钮, 候选生灵区, 候选生灵容器, 候选生灵行, 候选生灵提示文本, 候选筛选搜索锚点,
    候选区返回按钮, 首发徽标, 清空筛选按钮, 筛选成长度按钮, 筛选阶段按钮, 筛选属相按钮,
    队伍槽位, 队伍槽位区, 队伍槽位容器, 队伍抽屉把手, 队伍抽屉遮罩, 队伍提示文本, 队伍主体区,
    队伍渲染版本, 队伍设为首发按钮, 队伍上移按钮, 队伍下移按钮, 队伍移除按钮, 携行队伍根,
};
use crate::client::ui::resources::{
    候选筛选数据, 字体句柄, 会话数据, 生灵列表数据, 生灵模板缓存, 网络通道, 队伍数据,
    队伍抽屉数据,
};
use crate::client::ui::theme::*;
use crate::client::ui::widgets::button::{按钮样式, spawn_自适应扁平按钮};
use crate::client::ui::widgets::toast::通知类型;

use super::super::{UiPage, PVE消息};

/// 携行队伍管理页按钮标签（交互 System 按文字匹配；标签即契约，改动需同步两处）
pub const 按钮_返回主页: &str = "返回主页";
/// 队伍槽位内「移除」按钮标签（按 队伍移除按钮 标记识别，标签仅作展示）
pub const 按钮_移除: &str = "移除";
/// 携行队伍最大数量（协议与服务端 battle_core.rs 校验一致：1~6）
pub const 队伍上限: usize = 6;
/// 队伍槽位卡固定高度（v1.3 单行紧凑卡：序号+首发+名称+属相徽章+按钮组一行；
/// 44px 恒单行无第二行，6 槽 + 5×4 gap = 284px，竖屏/矮窗更省空间）
const 槽位卡高度: f32 = 44.0;
/// 候选筛选搜索锚点高（bevy_ui 视觉框；egui TextEdit margin 与之匹配，同登录页 输入框高）
const 搜索框高: f32 = 32.0;
/// 筛选成长度预设档位（None = 全部；闭区间；90+ = 90..=u32::MAX）
const 成长度档: [Option<(u32, u32)>; 5] = [
    None,
    Some((0, 29)),
    Some((30, 59)),
    Some((60, 89)),
    Some((90, u32::MAX)),
];
const 成长度档名: [&str; 5] = ["全部", "0-29", "30-59", "60-89", "90+"];
/// v1.2 响应式断点：内容区宽（窗口宽 - 2×SPACING_LG）≥ 此值 → 左右分栏；
/// 窗口 ≥ 960 → 内容区 912 ≥ 856 恒不溢出（取整断点留余量，规格 §2.3）
const 响应式断点内容区宽: f32 = 856.0;
/// v1.4 抽屉宽度百分比（分辨率铁律：Percent 相对，不固定像素）
const 抽屉宽度百分比: f32 = 85.0;
/// 抽屉把手尺寸（宽 28 / 高 72，贴左缘垂直居中；28px 较 24px 更易发现）
const 把手宽度: f32 = 28.0;
const 把手高度: f32 = 72.0;
/// 抽屉 z 序常量（遮罩 200 < 面板 201 < 把手 202 < 全局浮层 1000）
const 抽屉遮罩_z: i32 = 200;
const 抽屉面板_z: i32 = 201;
const 抽屉把手_z: i32 = 202;

/// State::携行队伍管理 进入时调用 — spawn 页面骨架（标题 / 提示 / 左右分栏：左槽位区 + 右候选区）
///
/// 布局（携行队伍页左右布局与筛选规格 v1.1 §2）：根 Column（标题 + 提示）下为主体区 Row
/// （flex_grow 1）：左栏 Percent(40) min 360 = 队伍槽位容器（6 槽，不滚动）+ 返回主页按钮；
/// 右栏 Percent(60) min 480 = 筛选区（搜索锚点 + 三组单选 toggle + 清空）+ 候选提示文本 +
/// 候选生灵容器（scroll_y，flex_grow 1 占满剩余）。数据行由 `队伍_数据同步系统` 按
/// `队伍渲染版本(u64,u64,u64)` 重建；进入时重新请求生灵列表以便解析名称。
pub fn on_enter_携行队伍管理(
    mut commands: Commands,
    网络通道: Res<网络通道>,
    会话数据: Res<会话数据>,
    字体句柄: Res<字体句柄>,
) {
    let 字体 = 字体句柄.默认.clone();
    // 重新请求生灵列表（名称/属相/成长度解析需要；服务端权威）
    let _ = 网络通道.gui指令发送端.send(GUI指令::请求生灵列表);

    commands
        .spawn((
            携行队伍根,
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                padding: UiRect::all(Val::Px(SPACING_LG)),
                row_gap: Val::Px(SPACING_SM),
                ..default()
            },
            BackgroundColor(BG_BASE),
        ))
        .with_children(|parent| {
            // ── 顶部区：标题 + 提示文本（沿用 v1.0）──
            parent.spawn((
                Text::new("携行队伍管理"),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_H1,
                    ..default()
                },
                TextColor(TEXT_PRIMARY),
            ));
            // 提示文本（数量 + 槽位 1 = 首发 + 服务器消息，由同步系统回写）
            parent.spawn((
                队伍提示文本,
                Text::new(format!(
                    "已选 {}/{} 只 · 槽位 1 = 首发",
                    会话数据.携行队伍.len(),
                    队伍上限
                )),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_BODY,
                    ..default()
                },
                TextColor(TEXT_SECONDARY),
            ));
            // ── 主体区（v1.2 响应式：flex_direction 由 队伍页_响应式布局系统 每帧按窗口宽切换）──
            parent
                .spawn((
                    队伍主体区,
                    Node {
                        width: Val::Percent(100.0),
                        flex_grow: 1.0,
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(SPACING_MD),
                        ..default()
                    },
                ))
                .with_children(|主体| {
                    // ── 左栏：队伍槽位区（Row：Percent(40)/min 360；竖屏 v1.4 改 Absolute 抽屉）──
                    主体
                        .spawn((
                            队伍槽位区,
                            Node {
                                width: Val::Percent(40.0),
                                min_width: Val::Px(360.0),
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Px(SPACING_XS),
                                // v1.4 抽屉面板视觉基座：border/radius 恒存在（透明边框），
                                // 竖屏抽屉态由 `队伍抽屉_管理同步系统` insert SURFACE 底 +
                                // BORDER_HIGH 边、横屏复位透明（管理系统不写 Node 字段，见规格 §5.7）
                                border: UiRect::all(Val::Px(1.0)),
                                border_radius: BorderRadius::all(Val::Px(CARD_RADIUS)),
                                ..default()
                            },
                            BorderColor::all(Color::NONE),
                            // v1.4 P0 修复：抽屉面板（槽位区）恒挂 GlobalZIndex(201)，
                            // 高于遮罩 z200 → 抽屉内容不被遮罩盖住（点抽屉不会命中遮罩误关）；
                            // 横屏不 remove（同页内无 z 竞争，恒挂最简单且幂等）
                            GlobalZIndex(抽屉面板_z),
                        ))
                        .with_children(|左栏| {
                            // 队伍槽位容器：挂 队伍渲染版本(u64,u64,u64) 三元组
                            // = (队伍版本, 生灵列表版本, 筛选版本)；同步系统据此重建槽位区 + 候选区
                            左栏.spawn((
                                队伍槽位容器,
                                队伍渲染版本(u64::MAX, u64::MAX, u64::MAX), // 首次进入必重建
                                Node {
                                    width: Val::Percent(100.0),
                                    flex_direction: FlexDirection::Column,
                                    padding: UiRect::all(Val::Px(SPACING_SM)),
                                    border: UiRect::all(Val::Px(1.0)),
                                    border_radius: BorderRadius::all(Val::Px(CARD_RADIUS)),
                                    row_gap: Val::Px(SPACING_XS),
                                    ..default()
                                },
                                BackgroundColor(SURFACE),
                                BorderColor::all(BORDER),
                            ));
                            // 返回主页按钮（自适应宽度：横屏左栏 40% / 竖屏抽屉 85% 下均 Percent(100)
                            // 跟随容器，不再固定 300px——修复抽屉内按钮溢出/不贴边，2026-08-17）
                            spawn_自适应扁平按钮(左栏, 按钮_返回主页, &字体, 按钮样式::次按钮, true);
                        });
                    // ── 右栏：候选生灵区（Row：Percent(60)/min 480；Column：Percent(100)）──
                    主体
                        .spawn((
                            候选生灵区,
                            Node {
                                width: Val::Percent(60.0),
                                min_width: Val::Px(480.0),
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Px(SPACING_XS),
                                ..default()
                            },
                        ))
                        .with_children(|右栏| {
                            // ── 筛选区（固定；搜索锚点 + 三组单选 toggle + 清空）──
                            右栏
                                .spawn((
                                    Node {
                                        width: Val::Percent(100.0),
                                        flex_direction: FlexDirection::Column,
                                        padding: UiRect::all(Val::Px(SPACING_SM)),
                                        border: UiRect::all(Val::Px(1.0)),
                                        border_radius: BorderRadius::all(Val::Px(CARD_RADIUS)),
                                        row_gap: Val::Px(SPACING_XS),
                                        ..default()
                                    },
                                    BackgroundColor(SURFACE),
                                    BorderColor::all(BORDER),
                                ))
                                .with_children(|筛选区| {
                                    spawn_筛选区(筛选区, &字体);
                                });
                            // ── 候选提示文本（筛选后计数回写；在候选容器上方常驻）──
                            右栏.spawn((
                                候选生灵提示文本,
                                Text::new("正在加载生灵列表…"),
                                TextFont {
                                    font: 字体.clone(),
                                    font_size: FONT_BODY,
                                    ..default()
                                },
                                TextColor(TEXT_SECONDARY),
                            ));
                            // ── 候选生灵容器（scroll_y；flex_grow 1 占满右栏剩余高度）──
                            右栏.spawn((
                                候选生灵容器,
                                Node {
                                    width: Val::Percent(100.0),
                                    flex_grow: 1.0,
                                    flex_direction: FlexDirection::Column,
                                    padding: UiRect::all(Val::Px(SPACING_SM)),
                                    border: UiRect::all(Val::Px(1.0)),
                                    border_radius: BorderRadius::all(Val::Px(CARD_RADIUS)),
                                    row_gap: Val::Px(SPACING_SM),
                                    overflow: Overflow::scroll_y(),
                                    ..default()
                                },
                                BackgroundColor(SURFACE),
                                BorderColor::all(BORDER),
                            ));
                        });
                });
                // ── v1.4 候选区返回按钮（P2-3 拍板：改挂页面根下 → 窗口右上角、与标题同行，
                // 不再挂候选生灵区下，避免与搜索锚点重叠导致可点区缩半）──
                // 竖屏 absolute 小按钮（次按钮样式）；横屏由 队伍抽屉_管理同步系统 切 Visibility::Hidden。
                // 文本复用 按钮_返回主页 → `队伍_交互系统` 扁平按钮分支自动匹配跳转，零新增交互逻辑。
                // 初始 Hidden，管理系统首帧按断点设置。
                parent.spawn((
                    候选区返回按钮,
                    Button,
                    交互按钮,
                    Node {
                        position_type: PositionType::Absolute,
                        top: Val::Px(SPACING_LG),
                        right: Val::Px(SPACING_LG),
                        padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        border_radius: BorderRadius::all(Val::Px(BUTTON_RADIUS)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(SURFACE),
                    BorderColor::all(BORDER),
                    Visibility::Hidden,
                ))
                .with_children(|btn| {
                    btn.spawn((
                        Text::new(按钮_返回主页),
                        // NoWrap：返回按钮文字恒单行（v1.2 防换行）
                        TextLayout {
                            linebreak: LineBreak::NoWrap,
                            ..default()
                        },
                        TextFont {
                            font: 字体.clone(),
                            font_size: FONT_BODY,
                            ..default()
                        },
                        TextColor(TEXT_PRIMARY),
                    ));
                });
});
}

/// v1.2 响应式布局 System — 每帧按窗口宽切换主体区方向与两栏宽幅（规格 §2.3）
///
/// 内容区宽 = 窗口宽 - 2×SPACING_LG；内容区宽 ≥ 856（即窗口 ≥ 904，取整断点 960 留余量）
/// → 左右分栏：主体区 flex_direction = Row + column_gap MD + row_gap 0，
///   槽位区 PositionType::Relative + width Percent(40) + min_width Px(360)、
///   候选区 Percent(60) + min_width Px(480)；
/// 否则（窄窗口/竖屏）→ v1.4 抽屉化：主体区 Column，候选区 Percent(100) 独占，
///   槽位区 PositionType::Absolute 移出 flex 流（不占流 → 候选区位置天然不动），
///   left 随 `队伍抽屉数据.打开` 在 Percent(-85)/Percent(0) 间切换（Percent 分辨率铁律）、
///   width Percent(85) + top Percent(0) + height Percent(100)（= 主体区 = 窗口-标题区）。
/// 每帧直接写 Node 字段（三态幂等直写、无副作用），resize 跨断点即时切换；egui 搜索框锚点走
/// GlobalTransform 每帧查询，布局切换自动跟随（v1.1 Transform 方案红利）。
pub fn 队伍页_响应式布局系统(
    q_window: Query<&Window, With<PrimaryWindow>>,
    mut q_主体区: Query<
        &mut Node,
        (With<队伍主体区>, Without<队伍槽位区>, Without<候选生灵区>),
    >,
    mut q_槽位区: Query<
        &mut Node,
        (With<队伍槽位区>, Without<队伍主体区>, Without<候选生灵区>),
    >,
    mut q_候选区: Query<
        &mut Node,
        (With<候选生灵区>, Without<队伍主体区>, Without<队伍槽位区>),
    >,
    // v1.3 极矮窗：内容高 < 500 时隐藏 队伍提示文本 行（省 25px，列表保底）
    mut q_队伍提示可见: Query<&mut Visibility, With<队伍提示文本>>,
    // v1.4 竖屏抽屉状态（读 left 目标；写由 队伍抽屉_交互系统 负责）
    抽屉数据: Res<队伍抽屉数据>,
) {
    let Ok(窗口) = q_window.single() else {
        return; // 窗口尚未就绪（首帧），下一帧再试
    };
    let 内容区宽 = 窗口.width() - 2.0 * SPACING_LG;
    let Ok(mut 主体) = q_主体区.single_mut() else {
        return; // 页面尚未 spawn（on_enter 当帧之前），下一帧再试
    };
    if 响应式_是分栏(内容区宽) {
        // 左右分栏（v1.1 形态）
        主体.flex_direction = FlexDirection::Row;
        主体.column_gap = Val::Px(SPACING_MD);
        主体.row_gap = Val::Px(0.0);
        for mut 槽位区 in &mut q_槽位区 {
            // v1.4 横屏恢复 Relative + 40%/360，left/top/height 复位（三态幂等直写）
            槽位区.position_type = PositionType::Relative;
            槽位区.left = Val::Auto;
            槽位区.top = Val::Auto;
            槽位区.height = Val::Auto;
            槽位区.width = Val::Percent(40.0);
            槽位区.min_width = Val::Px(360.0);
        }
        for mut 候选区 in &mut q_候选区 {
            候选区.width = Val::Percent(60.0);
            候选区.min_width = Val::Px(480.0);
        }
    } else {
        // v1.4 竖屏抽屉化（候选区为主界面 + 槽位区左侧抽屉；规格 §0/§7 三态 Node 速查）
        主体.flex_direction = FlexDirection::Column;
        主体.column_gap = Val::Px(0.0);
        主体.row_gap = Val::Px(SPACING_MD);
        for mut 槽位区 in &mut q_槽位区 {
            槽位区.position_type = PositionType::Absolute;
            槽位区.left = if 抽屉数据.打开 {
                Val::Percent(0.0)
            } else {
                Val::Percent(-抽屉宽度百分比)
            };
            槽位区.top = Val::Percent(0.0);
            槽位区.width = Val::Percent(抽屉宽度百分比);
            槽位区.height = Val::Percent(100.0);
            槽位区.min_width = Val::Px(0.0);
        }
        for mut 候选区 in &mut q_候选区 {
            候选区.width = Val::Percent(100.0);
            候选区.min_width = Val::Px(0.0);
        }
    }
    // v1.3 极矮窗紧凑：内容高 = 窗口高 - 2×SPACING_LG < 500 → 隐藏提示行（每帧幂等）
    // 窗口高 < 548 触发（内容高 < 500），保证候选列表在矮窗下仍有空间
    let 内容区高 = 窗口.height() - 2.0 * SPACING_LG;
    let 目标可见 = if 内容区高 < 500.0 {
        Visibility::Hidden
    } else {
        Visibility::Visible
    };
    for mut v in &mut q_队伍提示可见 {
        if *v != 目标可见 {
            *v = 目标可见;
        }
    }
}

/// v1.4 队伍抽屉交互 System — 只改 `队伍抽屉数据` Resource，不改任何 Node（布局单一写入者 = 响应式系统）
///
/// - 每帧查窗口宽：横屏（内容区 ≥ 856）强制 `打开=false`（竖→横断点切换强制关闭，规格 §5.2）；
/// - 竖屏把手 Pressed → `打开` toggle（关闭态 `>` 点开、打开态 `<` 点关，等价遮罩关闭）；
/// - 竖屏遮罩 Pressed → `打开=false`（点遮罩即回主界面，非模态浮层语义，规格 §5.1）。
/// 调度 `.before(队伍页_响应式布局系统)`：当帧改状态 → 响应式系统同帧写 left。
pub fn 队伍抽屉_交互系统(
    q_window: Query<&Window, With<PrimaryWindow>>,
    mut 抽屉数据: ResMut<队伍抽屉数据>,
    mut q_把手: Query<&Interaction, (Changed<Interaction>, With<队伍抽屉把手>)>,
    mut q_遮罩: Query<&Interaction, (Changed<Interaction>, With<队伍抽屉遮罩>)>,
) {
    let Ok(窗口) = q_window.single() else {
        return; // 窗口尚未就绪（首帧），下一帧再试
    };
    // 横屏强制关闭（不变量：打开 == true ⇒ 窗口必为竖屏）
    if 响应式_是分栏(窗口.width() - 2.0 * SPACING_LG) {
        抽屉数据.打开 = false;
        return;
    }
    // 竖屏：把手 Pressed → 开合 toggle；遮罩 Pressed（仅打开态存在）→ 关闭
    for interaction in &mut q_把手 {
        if *interaction == Interaction::Pressed {
            抽屉数据.打开 = !抽屉数据.打开;
        }
    }
    for interaction in &mut q_遮罩 {
        if *interaction == Interaction::Pressed {
            抽屉数据.打开 = false;
        }
    }
}

/// v1.4 队伍抽屉管理同步 System — 按「断点 + 打开」幂等维护抽屉视觉组件生命周期
/// （遮罩 / 把手 / 槽位区面板视觉 / 候选区返回按钮可见性 / 把手箭头文本）
///
/// 职责（均 **不写槽位区 Node**，与响应式系统错开写目标，规格 §5.7）：
/// ① 遮罩 spawn/despawn：存在 ⇔ 竖屏 && 打开（全屏 absolute + BG_BASE alpha0.6 +
///    GlobalZIndex(200) + Button + 交互按钮，点击关闭由交互系统处理）；
/// ② 把手 spawn/despawn：存在 ⇔ 竖屏（absolute left -SPACING_LG 贴窗口左缘 + top 50% 半高
///    负 margin 垂直居中 + 24×72 + GlobalZIndex(202)，打开态 `<` / 关闭态 `>`）；
/// ③ 槽位区面板视觉：竖屏 insert SURFACE 底 + BORDER_HIGH 边，横屏复位透明
///    （border/radius 已在 on_enter 恒置，本系统只插组件/改颜色，不写 Node 字段）；
/// ④ 候选区返回按钮 Visibility：竖屏 Visible / 横屏 Hidden；
/// ⑤ 把手箭头文本 `>` ↔ `<` 切换（打开态存在，始终可点收起）。
/// 调度 `.after(队伍页_响应式布局系统)`：布局落定后处理实体生命周期。
pub fn 队伍抽屉_管理同步系统(
    mut commands: Commands,
    抽屉数据: Res<队伍抽屉数据>,
    字体句柄: Res<字体句柄>,
    q_window: Query<&Window, With<PrimaryWindow>>,
    q_根: Query<Entity, With<携行队伍根>>,
    q_遮罩: Query<Entity, With<队伍抽屉遮罩>>,
    q_把手: Query<Entity, With<队伍抽屉把手>>,
    // Option 承载：on_enter 已挂 BorderColor(透明)，BackgroundColor 未挂（横屏无底）
    mut q_槽位区面板: Query<
        (Entity, Option<&mut BackgroundColor>, Option<&mut BorderColor>),
        With<队伍槽位区>,
    >,
    mut q_返回按钮: Query<&mut Visibility, With<候选区返回按钮>>,
    q_把手子: Query<&Children, With<队伍抽屉把手>>,
    mut q_text: Query<&mut Text>,
) {
    let Ok(窗口) = q_window.single() else {
        return; // 窗口尚未就绪（首帧），下一帧再试
    };
    let Ok(根) = q_根.single() else {
        return; // 页面尚未 spawn（on_enter 当帧之前），下一帧再试
    };
    let 竖屏 = !响应式_是分栏(窗口.width() - 2.0 * SPACING_LG);
    let 需要遮罩 = 竖屏 && 抽屉数据.打开;
    let 需要把手 = 竖屏;
    let 字体 = 字体句柄.默认.clone();

    // ① 遮罩 spawn/despawn（存在 ⇔ 竖屏 && 打开）
    let 遮罩存在 = q_遮罩.iter().next().is_some();
    if 需要遮罩 && !遮罩存在 {
        commands.entity(根).with_children(|parent| {
            parent.spawn((
                队伍抽屉遮罩,
                Button,
                交互按钮,
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    ..default()
                },
                BackgroundColor(BG_BASE.with_alpha(0.6)),
                GlobalZIndex(抽屉遮罩_z),
            ));
        });
    } else if !需要遮罩 && 遮罩存在 {
        for e in &q_遮罩 {
            commands.entity(e).despawn();
        }
    }

    // ② 把手 spawn/despawn（存在 ⇔ 竖屏；打开态文本 `<`、关闭态 `>`）
    let 把手存在 = q_把手.iter().next().is_some();
    if 需要把手 && !把手存在 {
        let 箭头 = if 抽屉数据.打开 { "<" } else { ">" };
        commands.entity(根).with_children(|parent| {
            parent
                .spawn((
                    队伍抽屉把手,
                    Button,
                    交互按钮,
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(0.0), // absolute 相对父 padding box（=窗口区域）：left 0 = 贴窗口左缘
                        // ⚠️ 勿用负值：taffy 的 absolute inset 遵循 CSS 相对父 padding box，
                        // left:-24 会把把手推到窗口外（x=-24~0）不可见（2026-08-17 真机 bug 根因）
                        top: Val::Percent(50.0),
                        margin: UiRect::top(Val::Px(-把手高度 / 2.0)), // 72/2 半高负补偿
                        width: Val::Px(把手宽度),
                        height: Val::Px(把手高度),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border: UiRect::all(Val::Px(1.0)),
                        border_radius: BorderRadius::all(Val::Px(BUTTON_RADIUS)),
                        ..default()
                    },
                    BackgroundColor(SURFACE),
                    BorderColor::all(BORDER),
                    GlobalZIndex(抽屉把手_z),
                ))
                .with_children(|btn| {
                    btn.spawn((
                        Text::new(箭头),
                        // NoWrap：箭头字符恒单行
                        TextLayout {
                            linebreak: LineBreak::NoWrap,
                            ..default()
                        },
                        TextFont {
                            font: 字体.clone(),
                            font_size: FONT_H3,
                            ..default()
                        },
                        TextColor(TEXT_PRIMARY),
                    ));
                });
        });
    } else if !需要把手 && 把手存在 {
        for e in &q_把手 {
            commands.entity(e).despawn();
        }
    }

    // ③ 槽位区面板视觉：竖屏 SURFACE 底 + BORDER_HIGH 边；横屏复位透明（幂等）
    // （底 只读判断存在性，仅 边 需 &mut 改色）
    for (entity, 底, mut 边) in &mut q_槽位区面板 {
        if 竖屏 {
            if 底.is_none() {
                commands.entity(entity).insert(BackgroundColor(SURFACE));
            }
            if let Some(边) = 边.as_mut() {
                if 边.top != BORDER_HIGH {
                    边.set_all(BORDER_HIGH);
                }
            }
        } else {
            if 底.is_some() {
                commands.entity(entity).remove::<BackgroundColor>();
            }
            if let Some(边) = 边.as_mut() {
                if 边.top != Color::NONE {
                    边.set_all(Color::NONE);
                }
            }
        }
    }

    // ④ 候选区返回按钮 Visibility（竖屏 Visible / 横屏 Hidden）
    let 目标可见 = if 竖屏 {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    for mut v in &mut q_返回按钮 {
        if *v != 目标可见 {
            *v = 目标可见;
        }
    }

    // ⑤ 把手箭头文本切换（`>` 关闭态 ↔ `<` 打开态；把手存在才命中）
    let 目标箭头 = if 抽屉数据.打开 { "<" } else { ">" };
    for children in &q_把手子 {
        for child in children {
            if let Ok(mut text) = q_text.get_mut(*child) {
                if text.0.as_str() != 目标箭头 {
                    text.0 = 目标箭头.to_string();
                }
                break; // 把手仅一个 Text 子节点
            }
        }
    }
}

/// 队伍数据同步 System — 三元组（队伍版本, 生灵列表版本, 筛选版本）变化时重建槽位区 + 候选生灵区
///
/// 重建粒度（v1.1 §6.3）：槽位区只看前两元（队伍/列表变化才重建，避免筛选变化闪动操作按钮）；
/// 候选区看全部三元（筛选变化只重建候选区）。筛选 = 纯函数 `筛选候选生灵`
/// （全量 − 已在队伍 − 不满足筛选，AND 语义），提示文本按 v1.1 §4.4 回写。
pub fn 队伍_数据同步系统(
    mut commands: Commands,
    队伍数据: Res<队伍数据>,
    生灵列表数据: Res<生灵列表数据>,
    会话数据: Res<会话数据>,
    模板缓存: Res<生灵模板缓存>,
    候选筛选数据: Res<候选筛选数据>,
    字体句柄: Res<字体句柄>,
    q_槽位容器: Query<(Entity, &队伍渲染版本), With<队伍槽位容器>>,
    q_候选容器: Query<Entity, With<候选生灵容器>>,
    q_槽位: Query<Entity, With<队伍槽位>>,
    q_候选行: Query<Entity, With<候选生灵行>>,
    mut q_队伍提示: Query<&mut Text, (With<队伍提示文本>, Without<候选生灵提示文本>)>,
    mut q_候选提示: Query<&mut Text, (With<候选生灵提示文本>, Without<队伍提示文本>)>,
) {
    let Ok((槽位容器, 已渲染版本)) = q_槽位容器.single() else {
        return;
    };
    let Ok(候选容器) = q_候选容器.single() else {
        return;
    };
    let 当前三元组 = (队伍数据.版本, 生灵列表数据.版本, 候选筛选数据.筛选版本);
    let 需要重建槽位 = 已渲染版本.0 != 当前三元组.0 || 已渲染版本.1 != 当前三元组.1;
    let 需要重建候选 = 需要重建槽位 || 已渲染版本.2 != 当前三元组.2;
    if !需要重建槽位 && !需要重建候选 {
        return;
    }
    let 字体 = 字体句柄.默认.clone();

    let 队伍ids = 会话数据.携行队伍.clone();
    let 全部实例 = 生灵列表数据.生灵列表.clone();
    let 已加载 = 生灵列表数据.已加载;

    // ── 槽位区（前两元变化才重建：清空旧槽位 → 更新队伍提示 → 重建 6 槽）──
    if 需要重建槽位 {
        for e in &q_槽位 {
            commands.entity(e).despawn();
        }
        // 队伍提示文本（数量 + 槽位 1 = 首发 + 服务器确认/失败消息）
        for mut t in &mut q_队伍提示 {
            let 基础 = format!("已选 {}/{} 只 · 槽位 1 = 首发", 队伍ids.len(), 队伍上限);
            t.0 = match &队伍数据.消息 {
                Some(m) => format!("{基础} · {m}"),
                None => 基础,
            };
        }
        // 固定 6 槽（成员卡 / 未知占位 / 空槽占位）
        commands.entity(槽位容器).with_children(|parent| {
            for 索引 in 0..队伍上限 {
                spawn_队伍槽位(parent, 索引, &队伍ids, &全部实例, &模板缓存, &字体);
            }
        });
    }

    // ── 候选区（三元组变化都重建：队伍/列表变化 + 筛选变化）──
    if 需要重建候选 {
        for e in &q_候选行 {
            commands.entity(e).despawn();
        }
        let 候选 = 筛选候选生灵(&全部实例, &队伍ids, &候选筛选数据, &模板缓存);
        let 候选基数 = 全部实例
            .iter()
            .filter(|i| !队伍ids.contains(&i.实例id))
            .count();
        // 候选提示文本（v1.1 §4.4：加载中 / 全部在队伍 / 无匹配 / 共 N 候选 · 筛选后 M）
        for mut t in &mut q_候选提示 {
            t.0 = if !已加载 {
                "正在加载生灵列表…".to_string()
            } else if 候选基数 == 0 {
                "全部生灵已在队伍".to_string()
            } else if 候选.is_empty() {
                "没有符合条件的生灵（试试清空筛选）".to_string()
            } else {
                format!("共 {候选基数} 只候选 · 筛选后 {} 只", 候选.len())
            };
        }
        if 已加载 {
            commands.entity(候选容器).with_children(|parent| {
                for 实例 in &候选 {
                    spawn_候选生灵行(parent, 实例, &模板缓存, &字体);
                }
            });
        }
    }

    commands
        .entity(槽位容器)
        .insert(队伍渲染版本(当前三元组.0, 当前三元组.1, 当前三元组.2));
}

/// 候选生灵行 hover 反馈（候选行不挂 按钮数据，自建轻量悬停：底色 OVERLAY；仿 creatures.rs 生灵行悬停系统）
pub fn 候选行悬停系统(
    mut q: Query<
        (&Interaction, &mut BackgroundColor),
        (Changed<Interaction>, With<候选生灵行>),
    >,
) {
    for (interaction, mut bg) in &mut q {
        bg.0 = match *interaction {
            Interaction::Hovered | Interaction::Pressed => OVERLAY,
            _ => SURFACE_HIGH,
        };
    }
}

/// 队伍交互 System — 五种操作：候选选入 / 移除 / 上移 / 下移 / 设为首发 + 返回主页
///
/// 每次操作 = 一个 `设置携行队伍请求`（协议 生灵列表 = 槽位顺序，无需改动），
/// 走 §4.1 通用保存流程：本地预览（乐观更新 会话数据.携行队伍 + 版本+1）→ 发送 →
/// 在途标记（`队伍数据.保存中` 防重放）→ 服务端确认回写（桥接 `携行队伍已更新`）。
/// 失败路径由桥接 `设置携行队伍失败` 复位 保存中（lead 拍板：维持本地预览 + 提示重试）。
pub fn 队伍_交互系统(
    mut q_候选行: Query<(&Interaction, &候选生灵行), (Changed<Interaction>, With<交互按钮>)>,
    mut q_移除: Query<(&Interaction, &队伍移除按钮), (Changed<Interaction>, With<交互按钮>)>,
    mut q_上移: Query<(&Interaction, &队伍上移按钮), (Changed<Interaction>, With<交互按钮>)>,
    mut q_下移: Query<(&Interaction, &队伍下移按钮), (Changed<Interaction>, With<交互按钮>)>,
    mut q_设首发: Query<(&Interaction, &队伍设为首发按钮), (Changed<Interaction>, With<交互按钮>)>,
    // 扁平按钮（返回主页）：排除所有槽位/候选/筛选按钮标记 + v1.4 抽屉把手/遮罩
    // （防御性隔离：把手/遮罩挂 交互按钮 且各自带子 Text，避免文本匹配误入；规格 §3.1）
    mut q_按钮: Query<
        (&Interaction, &Children),
        (
            Changed<Interaction>,
            With<交互按钮>,
            Without<候选生灵行>,
            Without<队伍移除按钮>,
            Without<队伍上移按钮>,
            Without<队伍下移按钮>,
            Without<队伍设为首发按钮>,
            Without<筛选属相按钮>,
            Without<筛选阶段按钮>,
            Without<筛选成长度按钮>,
            Without<清空筛选按钮>,
            Without<队伍抽屉把手>,
            Without<队伍抽屉遮罩>,
        ),
    >,
    q_text: Query<&Text>,
    网络通道: Res<网络通道>,
    mut 会话数据: ResMut<会话数据>,
    mut 队伍数据: ResMut<队伍数据>,
    mut pve消息: MessageWriter<PVE消息>,
    mut next_page: ResMut<NextState<UiPage>>,
    state: Res<State<UiPage>>,
) {
    if *state.get() != UiPage::携行队伍管理 {
        return;
    }
    // ── 选入：候选生灵行点击 → 追加到队尾第一个空槽 ──
    for (interaction, 候选行) in &mut q_候选行 {
        if *interaction != Interaction::Pressed {
            continue;
        }
        if 队伍数据.保存中 {
            continue; // 有在途请求，防重复提交
        }
        match 加入生灵(&会话数据.携行队伍, 候选行.实例id) {
            Ok(新队伍) => {
                提交队伍更新(&mut *会话数据, &mut *队伍数据, &*网络通道, 新队伍);
            }
            Err(原因) => {
                // 满员（len>=6）/ 重复（防御）：警示且不发请求
                pve消息.write(PVE消息 {
                    类型: 通知类型::警示,
                    标题: "携行队伍".into(),
                    详情: 原因,
                });
            }
        }
    }
    // ── 移出：队伍移除按钮（防呆最少 1 只）──
    for (interaction, 移除) in &mut q_移除 {
        if *interaction != Interaction::Pressed {
            continue;
        }
        if 队伍数据.保存中 {
            continue;
        }
        match 移除生灵(&会话数据.携行队伍, 移除.实例id) {
            Ok(新队伍) => {
                提交队伍更新(&mut *会话数据, &mut *队伍数据, &*网络通道, 新队伍);
            }
            Err(原因) => {
                pve消息.write(PVE消息 {
                    类型: 通知类型::警示,
                    标题: "携行队伍".into(),
                    详情: 原因,
                });
            }
        }
    }
    // ── 上移：与前一槽交换（槽 1 不 spawn 按钮，防御性忽略越界）──
    for (interaction, 上移按钮) in &mut q_上移 {
        if *interaction != Interaction::Pressed {
            continue;
        }
        if 队伍数据.保存中 {
            continue;
        }
        let Some(索引) = 会话数据.携行队伍.iter().position(|&id| id == 上移按钮.实例id) else {
            continue; // 成员不在当前队伍（旧 UI 残留），忽略
        };
        let 新队伍 = 上移(&会话数据.携行队伍, 索引);
        if 新队伍 == 会话数据.携行队伍 {
            continue; // 已在首位，无变化
        }
        提交队伍更新(&mut *会话数据, &mut *队伍数据, &*网络通道, 新队伍);
    }
    // ── 下移：与后一槽交换（末位不 spawn 按钮）──
    for (interaction, 下移按钮) in &mut q_下移 {
        if *interaction != Interaction::Pressed {
            continue;
        }
        if 队伍数据.保存中 {
            continue;
        }
        let Some(索引) = 会话数据.携行队伍.iter().position(|&id| id == 下移按钮.实例id) else {
            continue;
        };
        let 新队伍 = 下移(&会话数据.携行队伍, 索引);
        if 新队伍 == 会话数据.携行队伍 {
            continue; // 已在末位，无变化
        }
        提交队伍更新(&mut *会话数据, &mut *队伍数据, &*网络通道, 新队伍);
    }
    // ── 设为首发：移到索引 0，其余保持相对顺序（槽 1 不 spawn 按钮）──
    for (interaction, 设首发按钮) in &mut q_设首发 {
        if *interaction != Interaction::Pressed {
            continue;
        }
        if 队伍数据.保存中 {
            continue;
        }
        let 新队伍 = 设为首发(&会话数据.携行队伍, 设首发按钮.实例id);
        if 新队伍 == 会话数据.携行队伍 {
            continue; // 已在首位，无变化
        }
        提交队伍更新(&mut *会话数据, &mut *队伍数据, &*网络通道, 新队伍);
    }
    // ── 扁平按钮（返回主页）──
    for (interaction, children) in &mut q_按钮 {
        if *interaction != Interaction::Pressed {
            continue;
        }
        for child in children {
            if let Ok(text) = q_text.get(*child) {
                match text.0.as_str() {
                    按钮_返回主页 => next_page.set(UiPage::主页),
                    _ => {}
                }
                break;
            }
        }
    }
}

/// 候选筛选交互 System — 三组单选 toggle（属相/阶段/成长度区间）+ 清空筛选按钮
///
/// 每组单选：点击已选中项 → 回到「全部」（None，toggle 语义）；选中新值覆盖旧值。
/// 任何条件变化 → `候选筛选数据.筛选版本` +1 → `队伍_数据同步系统` 重建候选行
/// （槽位区不看筛选版本，按钮不闪动）。清空筛选 = 关键词 + 三组全部重置 + 版本+1
/// （同步清空 上次关键词，避免 egui 侧再 bump 一次）。
pub fn 候选筛选_交互系统(
    mut q_属相: Query<(&Interaction, &筛选属相按钮), (Changed<Interaction>, With<交互按钮>)>,
    mut q_阶段: Query<(&Interaction, &筛选阶段按钮), (Changed<Interaction>, With<交互按钮>)>,
    mut q_成长: Query<(&Interaction, &筛选成长度按钮), (Changed<Interaction>, With<交互按钮>)>,
    mut q_清空: Query<&Interaction, (Changed<Interaction>, With<清空筛选按钮>)>,
    mut 筛选数据: ResMut<候选筛选数据>,
    state: Res<State<UiPage>>,
) {
    if *state.get() != UiPage::携行队伍管理 {
        return;
    }
    // ── 属相单选 toggle ──
    for (interaction, 按钮) in &mut q_属相 {
        if *interaction != Interaction::Pressed {
            continue;
        }
        if 筛选数据.属相 == 按钮.属相 {
            筛选数据.属相 = None; // 再点已选中项 → 回到全部
        } else {
            筛选数据.属相 = 按钮.属相.clone();
        }
        筛选数据.筛选版本 = 筛选数据.筛选版本.wrapping_add(1);
    }
    // ── 阶段单选 toggle ──
    for (interaction, 按钮) in &mut q_阶段 {
        if *interaction != Interaction::Pressed {
            continue;
        }
        if 筛选数据.阶段 == 按钮.阶段 {
            筛选数据.阶段 = None;
        } else {
            筛选数据.阶段 = 按钮.阶段;
        }
        筛选数据.筛选版本 = 筛选数据.筛选版本.wrapping_add(1);
    }
    // ── 成长度区间单选 toggle ──
    for (interaction, 按钮) in &mut q_成长 {
        if *interaction != Interaction::Pressed {
            continue;
        }
        if 筛选数据.成长度区间 == 按钮.区间 {
            筛选数据.成长度区间 = None;
        } else {
            筛选数据.成长度区间 = 按钮.区间;
        }
        筛选数据.筛选版本 = 筛选数据.筛选版本.wrapping_add(1);
    }
    // ── 清空筛选 ──
    for interaction in &mut q_清空 {
        if *interaction != Interaction::Pressed {
            continue;
        }
        筛选数据.关键词.clear();
        筛选数据.上次关键词.clear();
        筛选数据.属相 = None;
        筛选数据.阶段 = None;
        筛选数据.成长度区间 = None;
        筛选数据.筛选版本 = 筛选数据.筛选版本.wrapping_add(1);
    }
}

/// 候选筛选选中态同步 System — 从 `候选筛选数据` Resource 每帧回写筛选按钮选中态
///
/// 选中 = ACCENT 底 + ACCENT 边 + TEXT_DARK 字；未选中 = SURFACE 底 + BORDER 边 + TEXT_PRIMARY 字。
/// 回写不重建（重建会闪，回写不闪；v1.1 §4.2）。清空筛选按钮无选中态（恒未选中）。
pub fn 候选筛选_选中态同步系统(
    筛选数据: Res<候选筛选数据>,
    mut q_按钮: Query<
        (Entity, &mut BackgroundColor, &mut BorderColor, &Children),
        Or<(
            With<筛选属相按钮>,
            With<筛选阶段按钮>,
            With<筛选成长度按钮>,
            With<清空筛选按钮>,
        )>,
    >,
    q_属相: Query<&筛选属相按钮>,
    q_阶段: Query<&筛选阶段按钮>,
    q_成长: Query<&筛选成长度按钮>,
    mut q_文字色: Query<&mut TextColor>,
) {
    for (entity, mut 底色, mut 边框色, children) in &mut q_按钮 {
        let 选中 = if let Ok(按钮) = q_属相.get(entity) {
            筛选数据.属相 == 按钮.属相
        } else if let Ok(按钮) = q_阶段.get(entity) {
            筛选数据.阶段 == 按钮.阶段
        } else if let Ok(按钮) = q_成长.get(entity) {
            筛选数据.成长度区间 == 按钮.区间
        } else {
            false // 清空筛选按钮无选中态
        };
        let (目标底色, 目标边框, 目标文字) = if 选中 {
            (ACCENT, ACCENT, TEXT_DARK)
        } else {
            (SURFACE, BORDER, TEXT_PRIMARY)
        };
        if 底色.0 != 目标底色 {
            底色.0 = 目标底色;
        }
        if 边框色.top != 目标边框 {
            边框色.set_all(目标边框);
        }
        for child in children {
            if let Ok(mut 色) = q_文字色.get_mut(*child) {
                if 色.0 != 目标文字 {
                    色.0 = 目标文字;
                }
            }
        }
    }
}

/// 候选筛选 egui 搜索框 overlay（EguiPrimaryContextPass，run_if in_state(携行队伍管理)）
///
/// 混排铁律：文本输入类控件用 egui。锚点 = bevy_ui `候选筛选搜索锚点` Node 的
/// GlobalTransform + ComputedNode（每帧查询）：UI 布局在 PostUpdate 完成、egui 在
/// `EguiPrimaryContextPass`（bevy_egui 0.39 在 PostUpdate 的 ctx.run() 内）运行，时序正确，
/// 布局怎么改锚点都不错位（分辨率铁律，v1.1 §5.2）。
/// 锚点左上角（逻辑像素）：bevy UI Node 的 transform 原点在中心 → (x - 宽/2, y - 高/2)。
/// ComputedNode.size 在默认 UiScale=1 下即逻辑像素，与 bevy_egui 坐标空间（pixels_per_point
/// = 窗口 scale_factor）一致；若后续启用 UiScale != 1，需除以 ui_scale 再喂 egui。
/// 关键词变化（与 上次关键词 比对）→ 筛选版本+1（输入即过滤，本地零成本，无需防抖）。
pub fn 队伍页_egui_搜索框(
    mut contexts: EguiContexts,
    mut 筛选数据: ResMut<候选筛选数据>,
    q_锚点: Query<(&GlobalTransform, &ComputedNode), With<候选筛选搜索锚点>>,
    // v1.4 抽屉打开时早退：抽屉覆盖候选区期间不绘制 egui，从根上消除层序竞争（规格 §5.7）
    抽屉数据: Res<队伍抽屉数据>,
) {
    if 抽屉数据.打开 {
        return;
    }
    let ctx = contexts.ctx_mut().expect("无法获取 egui 上下文");
    let Ok((transform, node)) = q_锚点.single() else {
        return; // 页面尚未 spawn 锚点（on_enter 当帧），下一帧再试
    };
    let 左上角 = egui::pos2(
        transform.translation().x - node.size.x / 2.0,
        transform.translation().y - node.size.y / 2.0,
    );
    let 宽 = node.size.x;
    egui::Area::new(egui::Id::new("队伍页_候选搜索框"))
        .order(egui::Order::Foreground)
        .constrain(false) // 与登录页一致：不二次钳制（bevy flexbox 允许溢出到负坐标）
        .fixed_pos(左上角)
        .show(ctx, |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut 筛选数据.关键词)
                    .desired_width(宽)
                    .margin(egui::Margin { left: 10, right: 10, top: 6, bottom: 6 })
                    .frame(false) // 透明底，视觉框由 bevy_ui 锚点 Node 提供
                    .hint_text("搜索：生灵 id / 昵称 / 名称"),
            );
        });
    // 关键词变化检测 → 筛选版本+1（重建候选行）
    if 筛选数据.关键词 != 筛选数据.上次关键词 {
        筛选数据.上次关键词 = 筛选数据.关键词.clone();
        筛选数据.筛选版本 = 筛选数据.筛选版本.wrapping_add(1);
    }
}

/// State::携行队伍管理 退出时调用 — despawn 整棵页面实体树 + 复位抽屉状态
pub fn on_exit_携行队伍管理(
    mut commands: Commands,
    q_root: Query<Entity, With<携行队伍根>>,
    // v1.4 抽屉状态复位：遮罩/把手随根 despawn，`打开` 复位保证重进干净（规格 §4 状态机）
    mut 抽屉数据: ResMut<队伍抽屉数据>,
) {
    抽屉数据.打开 = false;
    for entity in &q_root {
        commands.entity(entity).despawn();
    }
}

// ═══════════════════════════════════════════
// 纯函数（可单测；参照 pve_challenge.rs 行点击迁移的可测模式）
// ═══════════════════════════════════════════

/// 加入生灵：追加到队尾第一个空槽（宝可梦语义）。Err = 满员 / 重复（防御）。
fn 加入生灵(队伍: &[u64], 实例id: u64) -> Result<Vec<u64>, String> {
    if 队伍.len() >= 队伍上限 {
        return Err("队伍已满（最多 6 只）".to_string());
    }
    if 队伍.contains(&实例id) {
        return Err("该生灵已在队伍中".to_string());
    }
    let mut 新队伍 = 队伍.to_vec();
    新队伍.push(实例id);
    Ok(新队伍)
}

/// 移除生灵：从队伍移除。Err = 至少一只 / 不存在。
fn 移除生灵(队伍: &[u64], 实例id: u64) -> Result<Vec<u64>, String> {
    if 队伍.len() <= 1 {
        return Err("队伍至少需要 1 只生灵".to_string());
    }
    if !队伍.contains(&实例id) {
        return Err("该生灵不在队伍中".to_string());
    }
    Ok(队伍
        .iter()
        .copied()
        .filter(|&id| id != 实例id)
        .collect())
}

/// 上移：与前一槽交换；索引 0 / 越界时返回原样（UI 层槽 1 不 spawn 按钮，此为防御）。
fn 上移(队伍: &[u64], 索引: usize) -> Vec<u64> {
    if 索引 == 0 || 索引 >= 队伍.len() {
        return 队伍.to_vec();
    }
    let mut 新队伍 = 队伍.to_vec();
    新队伍.swap(索引 - 1, 索引);
    新队伍
}

/// 下移：与后一槽交换；末位 / 越界时返回原样。
fn 下移(队伍: &[u64], 索引: usize) -> Vec<u64> {
    if 索引 + 1 >= 队伍.len() {
        return 队伍.to_vec();
    }
    let mut 新队伍 = 队伍.to_vec();
    新队伍.swap(索引, 索引 + 1);
    新队伍
}

/// 设为首发：移到索引 0，其余保持相对顺序；已在首位时幂等；不在队伍时原样返回（防御）。
fn 设为首发(队伍: &[u64], 实例id: u64) -> Vec<u64> {
    if !队伍.contains(&实例id) {
        return 队伍.to_vec();
    }
    if 队伍.first() == Some(&实例id) {
        return 队伍.to_vec();
    }
    let mut 新队伍: Vec<u64> = 队伍.iter().copied().filter(|&id| id != 实例id).collect();
    新队伍.insert(0, 实例id);
    新队伍
}

// ── v1.1 候选筛选纯函数（AND 语义，可单测）──

/// 候选 = 全量 − 已在队伍 − 不满足筛选（关键词/属相/阶段/成长度区间全部 AND）
fn 筛选候选生灵(
    全部: &[生灵实例],
    队伍ids: &[u64],
    筛选: &候选筛选数据,
    模板: &生灵模板缓存,
) -> Vec<生灵实例> {
    全部
        .iter()
        .filter(|实例| !队伍ids.contains(&实例.实例id))
        .filter(|实例| 匹配关键词(实例, 模板, &筛选.关键词))
        .filter(|实例| {
            筛选
                .属相
                .as_ref()
                .map_or(true, |a| 模板.属相(实例.模板编号).as_ref() == Some(a))
        })
        .filter(|实例| 筛选.阶段.map_or(true, |s| 实例.成长阶段 == s))
        .filter(|实例| 命中成长度区间(实例.成长度, 筛选.成长度区间))
        .cloned()
        .collect()
}

/// 关键词匹配：纯数字 → 实例id 前缀匹配；含非数字 → 昵称/模板名称 contains（忽略大小写，
/// to_lowercase）；空关键词 = 不过滤。
fn 匹配关键词(实例: &生灵实例, 模板: &生灵模板缓存, 关键词: &str) -> bool {
    let 关键词 = 关键词.trim();
    if 关键词.is_empty() {
        return true; // 空关键词 = 不过滤
    }
    if 关键词.chars().all(|c| c.is_ascii_digit()) {
        return 实例.实例id.to_string().starts_with(关键词);
    }
    let 小写关键词 = 关键词.to_lowercase();
    let 名称 = 实例
        .昵称
        .clone()
        .unwrap_or_else(|| 模板.名称(实例.模板编号));
    名称.to_lowercase().contains(&小写关键词)
}

/// 成长度区间包含判断（闭区间；None = 不过滤）
fn 命中成长度区间(成长度: u32, 区间: Option<(u32, u32)>) -> bool {
    match 区间 {
        None => true,
        Some((低, 高)) => 成长度 >= 低 && 成长度 <= 高,
    }
}

/// v1.2 响应式断点纯函数：内容区宽 ≥ 856 → 左右分栏（Row）；否则 → 上下堆叠（Column）。
/// 内容区宽 = 窗口宽 - 2×SPACING_LG；窗口 ≥ 960 → 内容区 912 ≥ 856 恒分栏不溢出（规格 §2.3）。
fn 响应式_是分栏(内容区宽: f32) -> bool {
    内容区宽 >= 响应式断点内容区宽
}

/// 通用保存流程（规格 §4.1）：
/// ① 本地预览：`会话数据.携行队伍 = 新队伍` + 版本+1 → 同步系统重建槽位/候选区；
/// ② 发送 `设置携行队伍请求`（生灵列表 = 槽位顺序）；
/// ③ 在途标记：`保存中 = true`、`待确认队伍 = Some(新队伍)`、消息 = 提交中。
/// 服务端确认/失败分别由桥接 `携行队伍已更新` / `设置携行队伍失败` 闭环。
fn 提交队伍更新(
    会话数据: &mut 会话数据,
    队伍数据: &mut 队伍数据,
    网络通道: &网络通道,
    新队伍: Vec<u64>,
) {
    // ① 本地预览（乐观更新，单一渲染来源 = 会话数据.携行队伍）
    会话数据.携行队伍 = 新队伍.clone();
    队伍数据.版本 = 队伍数据.版本.wrapping_add(1);
    // ② 发送请求（列表顺序 = 槽位顺序 = 战斗顺序）
    let _ = 网络通道
        .gui指令发送端
        .send(GUI指令::设置携行队伍(设置携行队伍请求 {
            生灵列表: 新队伍.clone(),
        }));
    // ③ 在途标记（防重放）
    队伍数据.保存中 = true;
    队伍数据.待确认队伍 = Some(新队伍);
    队伍数据.消息 = Some("正在提交队伍更新…".to_string());
}

// ═══════════════════════════════════════════
// 槽位 / 候选行 / 筛选区 生成
// ═══════════════════════════════════════════

/// 生成单个队伍槽位：有成员 → 成员卡；成员在队伍但数据未加载 → 未知占位卡；空 → 空槽占位
fn spawn_队伍槽位(
    parent: &mut ChildSpawnerCommands,
    索引: usize,
    队伍ids: &[u64],
    全部实例: &[生灵实例],
    模板缓存: &生灵模板缓存,
    字体: &Handle<Font>,
) {
    let Some(&实例id) = 队伍ids.get(索引) else {
        spawn_空槽位(parent, 索引, 字体);
        return;
    };
    if let Some(实例) = 全部实例.iter().find(|i| i.实例id == 实例id) {
        spawn_队伍成员槽(parent, 索引, 队伍ids.len(), 实例, 模板缓存, 字体);
    } else {
        spawn_未知队伍槽(parent, 索引, 队伍ids.len(), 实例id, 字体);
    }
}

/// 队伍成员槽：单行紧凑卡（v1.3 结构性防换行）——
/// `[序号][首发][名称 flex1 clip] [属相徽章] [移除][上移][下移][设首发]`
/// 左簇（序号+首发+名称）可收缩（min_width 0 + clip 截断）；属相徽章与操作按钮组
/// `flex_shrink 0` 固定不压缩 → 任意宽度下徽章与移除按钮恒同行，且仅一行无第二行。
/// 成长度移至候选行展示（v1.3 移除，候选行已有 `成长度 N`）。
fn spawn_队伍成员槽(
    parent: &mut ChildSpawnerCommands,
    索引: usize,
    队伍长度: usize,
    实例: &生灵实例,
    模板缓存: &生灵模板缓存,
    字体: &Handle<Font>,
) {
    let 显示名 = 实例
        .昵称
        .clone()
        .unwrap_or_else(|| 模板缓存.名称(实例.模板编号));
    let 属相 = 模板缓存.属相(实例.模板编号);
    let 是首发 = 索引 == 0;

    parent
        .spawn((
            队伍槽位 {
                索引: 索引 as u8,
                实例id: Some(实例.实例id),
            },
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(槽位卡高度),
                padding: UiRect::axes(Val::Px(SPACING_MD), Val::Px(SPACING_XS)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(BUTTON_RADIUS)),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(SPACING_SM),
                ..default()
            },
            BackgroundColor(SURFACE_HIGH),
            BorderColor::all(if 是首发 { BORDER_HIGH } else { BORDER }),
        ))
        .with_children(|inner| {
            // 左簇：序号 + 首发徽标 + 名称（flex_shrink 1 可收缩，名称超宽由 clip 截断；
            // v1.4 flex_grow 1 吃满剩余空间 → 徽章 + 按钮组被推到右端，消除右侧空隙，P8-F）
            inner
                .spawn((
                    Node {
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(SPACING_SM),
                        min_width: Val::Px(0.0),
                        flex_shrink: 1.0,
                        flex_grow: 1.0,
                        ..default()
                    },
                ))
                .with_children(|left| {
                    // 槽位序号（NoWrap 防换行）
                    left.spawn((
                        Text::new(format!("{}", 索引 + 1)),
                        TextLayout {
                            linebreak: LineBreak::NoWrap,
                            ..default()
                        },
                        TextFont {
                            font: 字体.clone(),
                            font_size: FONT_BODY,
                            ..default()
                        },
                        TextColor(TEXT_SECONDARY),
                    ));
                    // 首发徽标（仅槽 1）
                    if 是首发 {
                        left.spawn((
                            首发徽标,
                            Node {
                                padding: UiRect::axes(
                                    Val::Px(SPACING_SM),
                                    Val::Px(SPACING_XS),
                                ),
                                border_radius: BorderRadius::all(Val::Px(BADGE_RADIUS)),
                                ..default()
                            },
                            BackgroundColor(ACCENT),
                        ))
                        .with_children(|badge| {
                            badge.spawn((
                                Text::new("首发"),
                                TextLayout {
                                    linebreak: LineBreak::NoWrap,
                                    ..default()
                                },
                                TextFont {
                                    font: 字体.clone(),
                                    font_size: FONT_BODY,
                                    ..default()
                                },
                                TextColor(TEXT_DARK),
                            ));
                        });
                    }
                    // 名称（防溢出：min_width 0 允许收缩 + clip 截断，长名称不换行不溢出）
                    left.spawn((
                        Node {
                            min_width: Val::Px(0.0),
                            flex_shrink: 1.0,
                            overflow: Overflow::clip(),
                            ..default()
                        },
                    ))
                    .with_children(|名称容器| {
                        名称容器.spawn((
                            Text::new(显示名),
                            // NoWrap：长名称不软换行，超宽由外层容器 clip 裁掉（v1.2 根因修复）
                            TextLayout {
                                linebreak: LineBreak::NoWrap,
                                ..default()
                            },
                            TextFont {
                                font: 字体.clone(),
                                font_size: FONT_H3,
                                ..default()
                            },
                            TextColor(TEXT_PRIMARY),
                        ));
                    });
                });
            // 属相徽章（flex_shrink 0 固定不压缩，恒与操作按钮组同行；v1.3 结构性保证）
            if let Some(a) = 属相 {
                let 属相强调色 = 属相色_取色(a.clone());
                let 属相显示名 = 属相名(a);
                inner
                    .spawn((
                        Node {
                            padding: UiRect::axes(
                                Val::Px(SPACING_SM),
                                Val::Px(SPACING_XS),
                            ),
                            border_radius: BorderRadius::all(Val::Px(BADGE_RADIUS)),
                            flex_shrink: 0.0,
                            ..default()
                        },
                        BackgroundColor(属相强调色.with_alpha(0.22)),
                    ))
                    .with_children(|badge| {
                        badge.spawn((
                            Text::new(属相显示名),
                            // NoWrap：属相徽章文字恒单行（v1.2 根因修复）
                            TextLayout {
                                linebreak: LineBreak::NoWrap,
                                ..default()
                            },
                            TextFont {
                                font: 字体.clone(),
                                font_size: FONT_BODY,
                                ..default()
                            },
                            TextColor(属相强调色),
                        ));
                    });
            }
            // 操作按钮组（flex_shrink 0 固定不压缩，见 spawn_槽位操作按钮组）
            spawn_槽位操作按钮组(inner, 字体, 实例.实例id, 索引, 队伍长度);
        });
}

/// 未知队伍槽（成员在队伍但生灵列表未到达时占位；操作按钮仍可用）
fn spawn_未知队伍槽(
    parent: &mut ChildSpawnerCommands,
    索引: usize,
    队伍长度: usize,
    实例id: u64,
    字体: &Handle<Font>,
) {
    parent
        .spawn((
            队伍槽位 {
                索引: 索引 as u8,
                实例id: Some(实例id),
            },
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(槽位卡高度),
                padding: UiRect::axes(Val::Px(SPACING_MD), Val::Px(SPACING_XS)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(BUTTON_RADIUS)),
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(SURFACE_HIGH),
            BorderColor::all(BORDER),
        ))
        .with_children(|inner| {
            inner.spawn((
                Text::new(format!("{} · #{实例id}", 索引 + 1)),
                // NoWrap：未知槽文本恒单行（v1.2 根因修复）
                TextLayout {
                    linebreak: LineBreak::NoWrap,
                    ..default()
                },
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_BODY,
                    ..default()
                },
                TextColor(TEXT_SECONDARY),
            ));
            spawn_槽位操作按钮组(inner, 字体, 实例id, 索引, 队伍长度);
        });
}

/// 空槽位（虚线占位视觉：SURFACE 底 + BORDER 边 + 灰字；不挂 Button / 交互按钮）
fn spawn_空槽位(
    parent: &mut ChildSpawnerCommands,
    索引: usize,
    字体: &Handle<Font>,
) {
    parent
        .spawn((
            队伍槽位 {
                索引: 索引 as u8,
                实例id: None,
            },
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(槽位卡高度),
                padding: UiRect::axes(Val::Px(SPACING_MD), Val::Px(SPACING_XS)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(BUTTON_RADIUS)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(SURFACE),
            BorderColor::all(BORDER),
        ))
        .with_children(|inner| {
            inner.spawn((
                Text::new("空槽位 · 从右侧候选生灵添加"),
                // NoWrap：空槽提示恒单行（v1.2 根因修复）
                TextLayout {
                    linebreak: LineBreak::NoWrap,
                    ..default()
                },
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_BODY,
                    ..default()
                },
                TextColor(TEXT_DISABLED),
            ));
        });
}

/// 槽位内操作按钮组：移除（恒有）+ 上移（非槽 1）+ 下移（非末位）+ 设为首发（非槽 1）
fn spawn_槽位操作按钮组(
    parent: &mut ChildSpawnerCommands,
    字体: &Handle<Font>,
    实例id: u64,
    索引: usize,
    队伍长度: usize,
) {
    parent
        .spawn((
            Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(SPACING_XS),
                // v1.3：操作按钮组固定不压缩（flex_shrink 0），与属相徽章恒同行
                flex_shrink: 0.0,
                ..default()
            },
        ))
        .with_children(|btns| {
            spawn_槽位小按钮(btns, 字体, 按钮_移除, DANGER, 队伍移除按钮 { 实例id });
            if 索引 > 0 {
                spawn_槽位小按钮(btns, 字体, "上移", TEXT_SECONDARY, 队伍上移按钮 { 实例id });
            }
            if 索引 + 1 < 队伍长度 {
                spawn_槽位小按钮(btns, 字体, "下移", TEXT_SECONDARY, 队伍下移按钮 { 实例id });
            }
            if 索引 > 0 {
                spawn_槽位小按钮(btns, 字体, "设首发", TEXT_SECONDARY, 队伍设为首发按钮 { 实例id });
            }
        });
}

/// 槽位小按钮（紧凑 Button + 交互按钮 + 标记；交互 System 按标记识别，标签仅作展示；字号 12）
fn spawn_槽位小按钮<C: Component>(
    parent: &mut ChildSpawnerCommands,
    字体: &Handle<Font>,
    文字: &str,
    文字色: Color,
    标记: C,
) {
    parent
        .spawn((
            Button,
            交互按钮,
            标记,
            Node {
                // v1.3 紧凑：padding (6,2)，单行卡省宽
                padding: UiRect::axes(Val::Px(6.0), Val::Px(2.0)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(BUTTON_RADIUS)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(SURFACE),
            BorderColor::all(BORDER),
        ))
        .with_children(|btn| {
            btn.spawn((
                Text::new(文字),
                // NoWrap：槽位小按钮文字恒单行（v1.2 根因修复；操作按钮组 4 按钮共用本工厂）
                TextLayout {
                    linebreak: LineBreak::NoWrap,
                    ..default()
                },
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_SMALL,
                    ..default()
                },
                TextColor(文字色),
            ));
        });
}

/// 生成候选生灵行（v1.1）：#实例id + 名称 + 属相徽章（左） + 成长度 + 「+ 加入」（右）；点击加入队伍
fn spawn_候选生灵行(
    parent: &mut ChildSpawnerCommands,
    实例: &生灵实例,
    模板缓存: &生灵模板缓存,
    字体: &Handle<Font>,
) {
    let 显示名 = 实例
        .昵称
        .clone()
        .unwrap_or_else(|| 模板缓存.名称(实例.模板编号));
    let 属相 = 模板缓存.属相(实例.模板编号);

    parent
        .spawn((
            候选生灵行 { 实例id: 实例.实例id },
            Button,
            交互按钮,
            Node {
                width: Val::Percent(100.0),
                padding: UiRect::axes(Val::Px(SPACING_MD), Val::Px(SPACING_XS)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(BUTTON_RADIUS)),
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                column_gap: Val::Px(SPACING_SM),
                ..default()
            },
            BackgroundColor(SURFACE_HIGH),
            BorderColor::all(BORDER),
        ))
        .with_children(|inner| {
            // 左簇：#实例id + 名称（防溢出容器）+ 属相徽章
            inner
                .spawn((
                    Node {
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(SPACING_SM),
                        min_width: Val::Px(0.0),
                        flex_shrink: 1.0,
                        ..default()
                    },
                ))
                .with_children(|left| {
                    left.spawn((
                        Text::new(format!("#{}", 实例.实例id)),
                        // NoWrap：#实例id 恒单行（v1.2 防换行）
                        TextLayout {
                            linebreak: LineBreak::NoWrap,
                            ..default()
                        },
                        TextFont {
                            font: 字体.clone(),
                            font_size: FONT_BODY,
                            ..default()
                        },
                        TextColor(TEXT_SECONDARY),
                    ));
                    // 名称（min_width 0 + clip 截断，长名不溢出；NoWrap 保险：长昵称不软换行）
                    left.spawn((
                        Node {
                            min_width: Val::Px(0.0),
                            flex_shrink: 1.0,
                            overflow: Overflow::clip(),
                            ..default()
                        },
                    ))
                    .with_children(|名称容器| {
                        名称容器.spawn((
                            Text::new(显示名),
                            TextLayout {
                                linebreak: LineBreak::NoWrap,
                                ..default()
                            },
                            TextFont {
                                font: 字体.clone(),
                                font_size: FONT_H3,
                                ..default()
                            },
                            TextColor(TEXT_PRIMARY),
                        ));
                    });
                    if let Some(a) = 属相 {
                        let 属相强调色 = 属相色_取色(a.clone());
                        let 属相显示名 = 属相名(a);
                        left
                            .spawn((
                                Node {
                                    padding: UiRect::axes(
                                        Val::Px(SPACING_SM),
                                        Val::Px(SPACING_XS),
                                    ),
                                    border_radius: BorderRadius::all(Val::Px(BADGE_RADIUS)),
                                    ..default()
                                },
                                BackgroundColor(属相强调色.with_alpha(0.22)),
                            ))
                            .with_children(|badge| {
                                badge.spawn((
                                    Text::new(属相显示名),
                                    // NoWrap：属相徽章文字恒单行（v1.2 根因修复）
                                    TextLayout {
                                        linebreak: LineBreak::NoWrap,
                                        ..default()
                                    },
                                    TextFont {
                                        font: 字体.clone(),
                                        font_size: FONT_BODY,
                                        ..default()
                                    },
                                    TextColor(属相强调色),
                                ));
                            });
                    }
                });
            // 右簇：成长度 + 「+ 加入」
            inner
                .spawn((
                    Node {
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(SPACING_SM),
                        ..default()
                    },
                ))
                .with_children(|right| {
                    right.spawn((
                        Text::new(format!("成长度 {}", 实例.成长度)),
                        // NoWrap：候选行成长度恒单行（v1.2 防换行）
                        TextLayout {
                            linebreak: LineBreak::NoWrap,
                            ..default()
                        },
                        TextFont {
                            font: 字体.clone(),
                            font_size: FONT_BODY,
                            ..default()
                        },
                        TextColor(TEXT_SECONDARY),
                    ));
                    right.spawn((
                        Text::new("+ 加入"),
                        // NoWrap：加入按钮文字恒单行（v1.2 防换行）
                        TextLayout {
                            linebreak: LineBreak::NoWrap,
                            ..default()
                        },
                        TextFont {
                            font: 字体.clone(),
                            font_size: FONT_BODY,
                            ..default()
                        },
                        TextColor(TEXT_SECONDARY),
                    ));
                });
        });
}

// ═══════════════════════════════════════════
// v1.1 候选筛选区生成（搜索锚点 + 三组单选 toggle + 清空）
// ═══════════════════════════════════════════

/// 筛选区内容：搜索锚点（egui TextEdit 对齐绘制，透明底）+ 属相行 + 阶段行 + 成长行（含清空）
fn spawn_筛选区(parent: &mut ChildSpawnerCommands, 字体: &Handle<Font>) {
    // 搜索锚点（bevy_ui 视觉框 SURFACE_HIGH + BORDER_HIGH，同登录页输入框样式）
    parent.spawn((
        候选筛选搜索锚点,
        Node {
            width: Val::Percent(100.0),
            height: Val::Px(搜索框高),
            border: UiRect::all(Val::Px(1.0)),
            border_radius: BorderRadius::all(Val::Px(BADGE_RADIUS)),
            ..default()
        },
        BackgroundColor(SURFACE_HIGH),
        BorderColor::all(BORDER_HIGH),
    ));
    spawn_筛选属相行(parent, 字体);
    spawn_筛选阶段行(parent, 字体);
    spawn_筛选成长行(parent, 字体);
}

/// 属相行：全部 + 13 属相（顺序 = theme.rs 属相色 索引序，flex wrap）
fn spawn_筛选属相行(parent: &mut ChildSpawnerCommands, 字体: &Handle<Font>) {
    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                column_gap: Val::Px(SPACING_XS),
                row_gap: Val::Px(SPACING_XS),
                align_items: AlignItems::Center,
                ..default()
            },
        ))
        .with_children(|行| {
            spawn_筛选按钮(行, 字体, "全部", 筛选属相按钮 { 属相: None });
            for a in 属相顺序 {
                let 名 = 属相转字符串(&a).to_string();
                spawn_筛选按钮(行, 字体, &名, 筛选属相按钮 { 属相: Some(a) });
            }
        });
}

/// 阶段行：全部 + 蛋/幼/青/熟/巅
fn spawn_筛选阶段行(parent: &mut ChildSpawnerCommands, 字体: &Handle<Font>) {
    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                column_gap: Val::Px(SPACING_XS),
                row_gap: Val::Px(SPACING_XS),
                align_items: AlignItems::Center,
                ..default()
            },
        ))
        .with_children(|行| {
            spawn_筛选按钮(行, 字体, "全部", 筛选阶段按钮 { 阶段: None });
            for s in [
                成长阶段::蛋,
                成长阶段::幼,
                成长阶段::青,
                成长阶段::熟,
                成长阶段::巅,
            ] {
                spawn_筛选按钮(行, 字体, 阶段名(s), 筛选阶段按钮 { 阶段: Some(s) });
            }
        });
}

/// 成长行：全部 + 0-29/30-59/60-89/90+（闭区间）+ 清空筛选（右缘，DANGER 文字）
fn spawn_筛选成长行(parent: &mut ChildSpawnerCommands, 字体: &Handle<Font>) {
    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                column_gap: Val::Px(SPACING_XS),
                row_gap: Val::Px(SPACING_XS),
                align_items: AlignItems::Center,
                ..default()
            },
        ))
        .with_children(|行| {
            for (名称, 区间) in 成长度档名.iter().zip(成长度档.iter()) {
                spawn_筛选按钮(行, 字体, 名称, 筛选成长度按钮 { 区间: *区间 });
            }
            // 清空筛选（重置全部条件 + 关键词）
            spawn_筛选按钮(行, 字体, "清空筛选", 清空筛选按钮);
        });
}

/// 筛选小按钮（与槽位小按钮同款扁平样式，字号 FONT_SMALL；交互/选中态按标记识别）
fn spawn_筛选按钮<C: Component>(
    parent: &mut ChildSpawnerCommands,
    字体: &Handle<Font>,
    文字: &str,
    标记: C,
) {
    parent
        .spawn((
            Button,
            交互按钮,
            标记,
            Node {
                // v1.3 紧凑：padding (6,2)，筛选区行距收紧省高
                padding: UiRect::axes(Val::Px(6.0), Val::Px(2.0)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(BUTTON_RADIUS)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(SURFACE),
            BorderColor::all(BORDER),
        ))
        .with_children(|btn| {
            btn.spawn((
                Text::new(文字),
                // NoWrap：筛选/清空按钮文字恒单行（v1.2 防极端窄屏压缩换行，保险）
                TextLayout {
                    linebreak: LineBreak::NoWrap,
                    ..default()
                },
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_SMALL,
                    ..default()
                },
                TextColor(TEXT_PRIMARY),
            ));
        });
}

fn 阶段名(s: 成长阶段) -> &'static str {
    match s {
        成长阶段::蛋 => "蛋",
        成长阶段::幼 => "幼",
        成长阶段::青 => "青",
        成长阶段::熟 => "熟",
        成长阶段::巅 => "巅",
    }
}

fn 属相色_取色(a: 属相) -> Color {
    属相色[属相转索引(&a)]
}

fn 属相名(a: 属相) -> String {
    属相转字符串(&a).to_string()
}

// ═══════════════════════════════════════════
// 单元测试：队伍纯函数 + v1.1 候选筛选纯函数（中文断言，参照既有风格）
// ═══════════════════════════════════════════

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// 构造测试生灵实例（昵称可空；其余字段取最小默认）
    fn 测试实例(id: u64, 模板: u32, 昵称: Option<&str>, 阶段: 成长阶段, 成长度: u32) -> 生灵实例 {
        生灵实例 {
            实例id: id,
            模板编号: 模板,
            昵称: 昵称.map(|s| s.to_string()),
            成长阶段: 阶段,
            成长度,
            经验值: 0,
            孵化进度: 0,
            常用技巧: vec![],
            损伤值表: HashMap::new(),
            天赋值: [0; 6],
            练习度: [0; 6],
            喜好: 0,
        }
    }

    /// 构造测试模板缓存（模板1=炎甲兽/火，2=木灵龟/木，3=电光鼠/雷）
    fn 测试模板缓存() -> 生灵模板缓存 {
        let mut 模板 = 生灵模板缓存::default();
        模板.名称.insert(1, "炎甲兽".to_string());
        模板.属相.insert(1, 属相::火);
        模板.名称.insert(2, "木灵龟".to_string());
        模板.属相.insert(2, 属相::木);
        模板.名称.insert(3, "电光鼠".to_string());
        模板.属相.insert(3, 属相::雷);
        模板
    }

    // ── 加入生灵 ──
    #[test]
    fn 加入生灵_追加到队尾() {
        let 队伍 = vec![1, 2];
        let 新 = 加入生灵(&队伍, 3).unwrap();
        assert_eq!(新, vec![1, 2, 3], "新成员追加到队尾空位");
    }

    #[test]
    fn 加入生灵_满员拒绝() {
        let 队伍 = vec![1, 2, 3, 4, 5, 6];
        let err = 加入生灵(&队伍, 7).unwrap_err();
        assert!(err.contains("已满"), "满员必须拒绝且提示队伍已满");
    }

    #[test]
    fn 加入生灵_重复拒绝() {
        let 队伍 = vec![1, 2];
        assert!(加入生灵(&队伍, 2).is_err(), "重复成员防御性拒绝");
    }

    #[test]
    fn 加入生灵_空队伍追加() {
        let 队伍: Vec<u64> = vec![];
        let 新 = 加入生灵(&队伍, 1).unwrap();
        assert_eq!(新, vec![1]);
    }

    // ── 移除生灵 ──
    #[test]
    fn 移除生灵_正常移除() {
        let 队伍 = vec![1, 2, 3];
        let 新 = 移除生灵(&队伍, 2).unwrap();
        assert_eq!(新, vec![1, 3], "移除后其余保持相对顺序");
    }

    #[test]
    fn 移除生灵_最后一只拒绝() {
        let 队伍 = vec![1];
        let err = 移除生灵(&队伍, 1).unwrap_err();
        assert!(err.contains("至少需要 1 只"), "最少 1 只防呆");
    }

    #[test]
    fn 移除生灵_不存在拒绝() {
        let 队伍 = vec![1, 2];
        assert!(移除生灵(&队伍, 9).is_err(), "移除不在队伍中的生灵应拒绝");
    }

    // ── 上移 ──
    #[test]
    fn 上移_中间索引交换() {
        let 队伍 = vec![1, 2, 3, 4];
        assert_eq!(上移(&队伍, 2), vec![1, 3, 2, 4], "索引 2 与前一槽交换");
    }

    #[test]
    fn 上移_首位不变() {
        let 队伍 = vec![1, 2, 3];
        assert_eq!(上移(&队伍, 0), vec![1, 2, 3], "槽 1 上移 = 原样（UI 不 spawn 按钮）");
    }

    #[test]
    fn 上移_越界不变() {
        let 队伍 = vec![1, 2];
        assert_eq!(上移(&队伍, 5), vec![1, 2], "越界索引防御性原样返回");
    }

    // ── 下移 ──
    #[test]
    fn 下移_中间索引交换() {
        let 队伍 = vec![1, 2, 3, 4];
        assert_eq!(下移(&队伍, 1), vec![1, 3, 2, 4], "索引 1 与后一槽交换");
    }

    #[test]
    fn 下移_末位不变() {
        let 队伍 = vec![1, 2, 3];
        assert_eq!(下移(&队伍, 2), vec![1, 2, 3], "末位下移 = 原样（UI 不 spawn 按钮）");
    }

    #[test]
    fn 下移_越界不变() {
        let 队伍 = vec![1, 2];
        assert_eq!(下移(&队伍, 9), vec![1, 2], "越界索引防御性原样返回");
    }

    // ── 设为首发 ──
    #[test]
    fn 设为首发_移到首位其余保持相对顺序() {
        let 队伍 = vec![1, 2, 3, 4];
        assert_eq!(设为首发(&队伍, 3), vec![3, 1, 2, 4], "目标移到槽 1，其余保持相对顺序");
    }

    #[test]
    fn 设为首发_已在首位幂等() {
        let 队伍 = vec![3, 1, 2];
        assert_eq!(设为首发(&队伍, 3), vec![3, 1, 2], "已在首位 = 原样");
    }

    #[test]
    fn 设为首发_末尾成员移到首位() {
        let 队伍 = vec![1, 2, 3];
        assert_eq!(设为首发(&队伍, 3), vec![3, 1, 2], "末尾成员可一键设为首发");
    }

    #[test]
    fn 设为首发_不在队伍不变() {
        let 队伍 = vec![1, 2];
        assert_eq!(设为首发(&队伍, 9), vec![1, 2], "不在队伍防御性原样返回");
    }

    // ── 不变量：任意操作序列不引入重复、不超过上限、不为空 ──
    #[test]
    fn 不变量_混合操作后无重复且数量合法() {
        let mut 队伍 = vec![1, 2, 3];
        // 模拟完整操作序列：加入 → 上移 → 设为首发 → 移除 → 加入 → 下移
        队伍 = 加入生灵(&队伍, 4).unwrap();
        队伍 = 上移(&队伍, 2);
        队伍 = 设为首发(&队伍, 3);
        队伍 = 移除生灵(&队伍, 1).unwrap();
        队伍 = 加入生灵(&队伍, 5).unwrap();
        队伍 = 下移(&队伍, 0);
        assert!(!队伍.is_empty(), "队伍不为空（最少 1 只）");
        assert!(队伍.len() <= 队伍上限, "不超过 6 只");
        let mut 去重 = 队伍.clone();
        去重.dedup();
        assert_eq!(队伍.len(), 去重.len(), "队伍无重复");
    }

    // ── 匹配关键词（v1.1 §4.3）──
    #[test]
    fn 匹配关键词_纯数字前缀匹配实例id() {
        let 模板 = 测试模板缓存();
        let 实例 = 测试实例(101, 1, None, 成长阶段::幼, 10);
        assert!(匹配关键词(&实例, &模板, "10"), "纯数字 10 前缀匹配实例id 101");
        assert!(!匹配关键词(&实例, &模板, "102"), "10 不是 102 的前缀，不得误匹配");
    }

    #[test]
    fn 匹配关键词_非数字关键词不前缀匹配() {
        let 模板 = 测试模板缓存();
        let 实例 = 测试实例(101, 1, None, 成长阶段::幼, 10);
        assert!(!匹配关键词(&实例, &模板, "20"), "20 不是 101 的前缀");
    }

    #[test]
    fn 匹配关键词_昵称模糊匹配忽略大小写() {
        let 模板 = 测试模板缓存();
        let 实例 = 测试实例(1, 1, Some("Rocky"), 成长阶段::青, 30);
        assert!(匹配关键词(&实例, &模板, "rocky"), "昵称忽略大小写匹配");
        assert!(匹配关键词(&实例, &模板, "OCK"), "昵称子串匹配");
        assert!(!匹配关键词(&实例, &模板, "xyz"), "无关关键词不匹配");
    }

    #[test]
    fn 匹配关键词_模板名称匹配() {
        let 模板 = 测试模板缓存();
        let 实例 = 测试实例(1, 2, None, 成长阶段::蛋, 0);
        assert!(匹配关键词(&实例, &模板, "木灵"), "无昵称时按模板名称匹配");
        assert!(!匹配关键词(&实例, &模板, "电光"), "其他模板名称不匹配");
    }

    #[test]
    fn 匹配关键词_空关键词不过滤() {
        let 模板 = 测试模板缓存();
        let 实例 = 测试实例(1, 2, None, 成长阶段::蛋, 0);
        assert!(匹配关键词(&实例, &模板, ""), "空关键词不过滤");
        assert!(匹配关键词(&实例, &模板, "   "), "空白关键词按空处理");
    }

    // ── 命中成长度区间（v1.1 §4.3，闭区间）──
    #[test]
    fn 命中成长度区间_闭区间判断() {
        assert!(命中成长度区间(0, Some((0, 29))), "0 命中 0-29 下界");
        assert!(命中成长度区间(29, Some((0, 29))), "29 命中 0-29 上界");
        assert!(!命中成长度区间(30, Some((0, 29))), "30 超出 0-29 闭区间");
        assert!(命中成长度区间(90, Some((90, u32::MAX))), "90+ 档包含 90");
        assert!(!命中成长度区间(89, Some((90, u32::MAX))), "89 不满足 90+");
        assert!(命中成长度区间(60, Some((60, 89))), "60 命中 60-89 下界");
        assert!(命中成长度区间(89, Some((60, 89))), "89 命中 60-89 上界");
    }

    #[test]
    fn 命中成长度区间_无区间不过滤() {
        assert!(命中成长度区间(0, None), "None = 全部不过滤");
        assert!(命中成长度区间(u32::MAX, None), "任意成长度都命中");
    }

    // ── 筛选候选生灵（v1.1 §4.3，AND 语义）──
    #[test]
    fn 筛选候选生灵_排除已在队伍() {
        let 模板 = 测试模板缓存();
        let 全部 = vec![
            测试实例(1, 1, None, 成长阶段::幼, 10),
            测试实例(2, 2, None, 成长阶段::青, 40),
        ];
        let 筛选 = 候选筛选数据::default();
        let 候选 = 筛选候选生灵(&全部, &[1], &筛选, &模板);
        assert_eq!(候选.len(), 1, "已在队伍的生灵被排除");
        assert_eq!(候选[0].实例id, 2, "保留未在队伍的生灵");
    }

    #[test]
    fn 筛选候选生灵_数字关键词按实例id前缀过滤() {
        let 模板 = 测试模板缓存();
        let 全部 = vec![
            测试实例(101, 1, None, 成长阶段::幼, 10),
            测试实例(2, 2, None, 成长阶段::青, 40),
        ];
        let mut 筛选 = 候选筛选数据::default();
        筛选.关键词 = "10".to_string();
        let 候选 = 筛选候选生灵(&全部, &[], &筛选, &模板);
        assert_eq!(候选.len(), 1, "数字关键词按实例id前缀过滤");
        assert_eq!(候选[0].实例id, 101);
    }

    #[test]
    fn 筛选候选生灵_属相过滤() {
        let 模板 = 测试模板缓存();
        let 全部 = vec![
            测试实例(1, 1, None, 成长阶段::幼, 10),
            测试实例(2, 2, None, 成长阶段::青, 40),
        ];
        let mut 筛选 = 候选筛选数据::default();
        筛选.属相 = Some(属相::木);
        let 候选 = 筛选候选生灵(&全部, &[], &筛选, &模板);
        assert_eq!(候选.len(), 1, "只保留木属相生灵");
        assert_eq!(候选[0].实例id, 2);
    }

    #[test]
    fn 筛选候选生灵_阶段过滤() {
        let 模板 = 测试模板缓存();
        let 全部 = vec![
            测试实例(1, 1, None, 成长阶段::幼, 10),
            测试实例(2, 2, None, 成长阶段::青, 40),
        ];
        let mut 筛选 = 候选筛选数据::default();
        筛选.阶段 = Some(成长阶段::青);
        let 候选 = 筛选候选生灵(&全部, &[], &筛选, &模板);
        assert_eq!(候选.len(), 1, "只保留青阶段生灵");
        assert_eq!(候选[0].实例id, 2);
    }

    #[test]
    fn 筛选候选生灵_成长度区间过滤() {
        let 模板 = 测试模板缓存();
        let 全部 = vec![
            测试实例(1, 1, None, 成长阶段::幼, 10),
            测试实例(2, 2, None, 成长阶段::青, 40),
        ];
        let mut 筛选 = 候选筛选数据::default();
        筛选.成长度区间 = Some((30, 59));
        let 候选 = 筛选候选生灵(&全部, &[], &筛选, &模板);
        assert_eq!(候选.len(), 1, "只保留成长度 30-59 的生灵");
        assert_eq!(候选[0].实例id, 2, "成长度 40 命中 30-59 档");
    }

    #[test]
    fn 筛选候选生灵_多条件组合() {
        let 模板 = 测试模板缓存();
        let 全部 = vec![
            测试实例(1, 1, None, 成长阶段::幼, 10), // 火 幼 10
            测试实例(2, 2, None, 成长阶段::青, 40), // 木 青 40
            测试实例(3, 2, None, 成长阶段::青, 20), // 木 青 20
        ];
        let mut 筛选 = 候选筛选数据::default();
        筛选.属相 = Some(属相::木);
        筛选.阶段 = Some(成长阶段::青);
        筛选.成长度区间 = Some((30, 59));
        let 候选 = 筛选候选生灵(&全部, &[], &筛选, &模板);
        assert_eq!(候选.len(), 1, "属相 ∩ 阶段 ∩ 成长度 AND 组合");
        assert_eq!(候选[0].实例id, 2);
    }

    #[test]
    fn 筛选候选生灵_无匹配返回空() {
        let 模板 = 测试模板缓存();
        let 全部 = vec![测试实例(1, 1, None, 成长阶段::幼, 10)];
        let mut 筛选 = 候选筛选数据::default();
        筛选.成长度区间 = Some((90, u32::MAX));
        assert!(筛选候选生灵(&全部, &[], &筛选, &模板).is_empty(), "无匹配返回空列表");
    }

    #[test]
    fn 筛选候选生灵_默认条件返回全部候选() {
        let 模板 = 测试模板缓存();
        let 全部 = vec![
            测试实例(1, 1, None, 成长阶段::幼, 10),
            测试实例(2, 2, None, 成长阶段::青, 40),
        ];
        let 筛选 = 候选筛选数据::default();
        let 候选 = 筛选候选生灵(&全部, &[], &筛选, &模板);
        assert_eq!(候选.len(), 2, "无筛选条件时全部候选保留（M == N）");
    }

    // ── v1.2 响应式断点（规格 §2.3：内容区 ≥ 856 分栏；窗口 ≥ 960 恒不溢出）──
    #[test]
    fn 响应式断点_内容区856分栏_855堆叠() {
        assert!(响应式_是分栏(856.0), "内容区 856 → 左右分栏（边界含）");
        assert!(!响应式_是分栏(855.0), "内容区 855 → 上下堆叠（边界下）");
    }

    #[test]
    fn 响应式断点_窗口960内容区912恒分栏() {
        // 窗口 960 → 内容区 = 960 - 2×24 = 912 ≥ 856，恒分栏不溢出（取整断点留余量）
        assert!(响应式_是分栏(912.0), "窗口 960 内容区 912 恒左右分栏");
    }

    #[test]
    fn 响应式断点_窄窗口竖屏堆叠() {
        // 窗口 800×600（默认分辨率）→ 内容区 752 → 上下堆叠；480 竖屏 → 内容区 432 → 堆叠
        assert!(!响应式_是分栏(752.0), "窗口 800 内容区 752 → 上下堆叠");
        assert!(!响应式_是分栏(432.0), "480 竖屏内容区 432 → 上下堆叠");
    }
}
