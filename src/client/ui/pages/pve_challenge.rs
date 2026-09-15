use bevy::prelude::*;

use crate::client::登录状态;
use crate::client::network_task::GUI指令;
use crate::common::creature::属相转索引;
use crate::common::types::{属相, 生灵实例, 战斗规模, 发起PVE挑战请求};
use crate::client::ui::components::{
    交互按钮, PVE参战容器, PVE参战行, PVE参战渲染版本, PVE挑战根, PVE挑战提示文本,
    PVE挑战状态文本, PVE规模按钮, PVE难度按钮, PVE首发勾选框, PVE首发勾选文本,
};
use crate::client::ui::resources::{
    字体句柄, PVE数据, PVE状态, 会话数据, 生灵列表数据, 生灵模板缓存, 网络通道, 队伍数据,
};
use crate::client::ui::theme::*;
use crate::client::ui::widgets::button::{按钮样式, spawn_扁平按钮};
use crate::client::ui::widgets::toast::通知类型;

use super::super::{UiPage, PVE消息};

/// PVE 挑战页按钮标签（交互 System 按文字匹配；标签即契约，改动需同步两处）
pub const 按钮_发起挑战: &str = "发起挑战";
pub const 按钮_返回主页: &str = "返回主页";

/// 协议支持的难度列表（与 server/npc_battle_core.rs `Npc难度配置::从字符串` 一致）
const 难度列表: [&str; 3] = ["简单", "普通", "困难"];
/// 协议支持的战斗规模列表（与 server/battle_core.rs 规模校验一致：1/4/6 只）
const 规模列表: [战斗规模; 3] = [战斗规模::一对一, 战斗规模::四对四, 战斗规模::六对六];

/// PVE 挑战请求超时上限 — `请求中` 持续置位超过该时长即自动复位（最后防线，非主修复）。
/// 第三轮验收（P0-1/P0-2 原生修复）：`请求中` 卡 true 的根因是「指令发送失败无回传通道」，
/// 已由 `网络事件::指令发送失败` + `已断开` 原生闭环（发送失败立即复位并拆断连接）。
/// 第四轮（P0 原生修复）：请求-响应超时已建模为「连接健康检查」（network_task.rs
/// `请求响应下行超时`=3s：有业务请求在途时 3s 无下行 = 连接异常 → 主动拆断回登录页），
/// 与心跳/断开机制统一。本超时**未被完全取代**：健康检查的 `有在途请求` 标记会被任何
/// 下行消息（含心跳）清除——「连接仍活但服务端仅丢该次响应」时（服务端继续回心跳 →
/// 在途标记被心跳清除 → 连接回到 30s 空闲超时 → 心跳每 30s 续命 → 永不拆断），
/// 30s UI 复位是唯一恢复路径（本系统与 `on_enter_pve挑战` 的 `请求中=false` 相互配合）。
const PVE请求超时上限: std::time::Duration = std::time::Duration::from_secs(30);

/// 规模 → 期望参战生灵数量（服务端 battle_core.rs 校验规则，客户端预检同源）
fn 规模期望数量(规模: &战斗规模) -> usize {
    match 规模 {
        战斗规模::一对一 => 1,
        战斗规模::四对四 => 4,
        战斗规模::六对六 => 6,
    }
}

/// 规模 → 中文名
fn 规模名称(规模: &战斗规模) -> &'static str {
    match 规模 {
        战斗规模::一对一 => "一对一",
        战斗规模::四对四 => "四对四",
        战斗规模::六对六 => "六对六",
    }
}

/// 行主体点击：一级选中（高亮）toggle — 2026-08-14 用户验收规格（决策① + 首发唯一化纠正）
///
/// | 当前态 | 非 1v1（四对四/六对六） | 1v1（一对一） |
/// |--------|----------------------|--------------|
/// | 未选中 | 选中（仅高亮） | 单选替换：旧清空，新选中即首发（绑定） |
/// | 已选中 | 取消选中（若该行是首发，首发一并取消，规格5） | 取消（高亮与首发一并取消） |
///
/// 勾选视觉由 `pve挑战_勾选框同步系统` 从 Resource 回写。
fn 行点击迁移(
    规模: &战斗规模,
    选中参战: &mut Vec<u64>,
    首发参战: &mut Option<u64>,
    实例id: u64,
) {
    if *规模 == 战斗规模::一对一 {
        // 1v1：参战上限 1，唯一选中即首发（绑定）；点另一只 = 替换
        if 选中参战.contains(&实例id) {
            选中参战.clear();
            *首发参战 = None;
        } else {
            选中参战.clear();
            选中参战.push(实例id);
            *首发参战 = Some(实例id);
        }
        return;
    }
    if 选中参战.contains(&实例id) {
        // 取消选中：勾选（首发）一并取消（规格5）
        选中参战.retain(|&id| id != 实例id);
        if *首发参战 == Some(实例id) {
            *首发参战 = None;
        }
    } else {
        // 选中（高亮），非 1v1 不自动设首发
        选中参战.push(实例id);
    }
}

/// 勾选框点击：二级首发（✓+高亮）toggle — 2026-08-14 用户验收规格
/// （决策①：独立勾选控件 + 首发唯一化纠正：首发 = 唯一 1 只，代表第一个出战的生灵）
///
/// | 当前态 | 非 1v1（四对四/六对六） | 1v1（一对一） |
/// |--------|----------------------|--------------|
/// | 未高亮 | 自动补高亮 + 设为首发（顶替旧首发） | 首发（与行点击等价：单选替换） |
/// | 已高亮未首发 | 设为首发（顶替旧首发） | —（1v1 无此态） |
/// | 已是首发 | 取消打勾（降级为仅高亮，Q3 口径） | 取消（与行点击等价） |
///
/// 首发唯一：设新首发时旧首发自动取消勾选（Option 顶替）；不按规模限数量（永远 1 只），
/// 首发不参与数量校验（数量校验基准 = 高亮/参战，见 `发起pve挑战`）。
/// 不变量：`首发 ⊆ 高亮`（Some(id) ⇒ id ∈ 选中参战）；`|首发| ≤ 1`（唯一）。
fn 勾选框点击迁移(
    规模: &战斗规模,
    选中参战: &mut Vec<u64>,
    首发参战: &mut Option<u64>,
    实例id: u64,
) {
    // 1v1：高亮必打勾、替换/取消一并 —— 勾选框与行点击等价（绑定）
    if *规模 == 战斗规模::一对一 {
        行点击迁移(规模, 选中参战, 首发参战, 实例id);
        return;
    }
    if 选中参战.contains(&实例id) {
        if *首发参战 == Some(实例id) {
            // 已是首发：取消打勾 → 降级为仅高亮（Q3：不整行取消）
            *首发参战 = None;
        } else {
            // 已高亮未首发：设为首发（顶替旧首发）
            *首发参战 = Some(实例id);
        }
    } else {
        // 未高亮即点勾选框：自动补高亮（打勾前提）并设为首发（顶替旧首发）
        选中参战.push(实例id);
        *首发参战 = Some(实例id);
    }
}

/// State::PVE挑战 进入时调用 — spawn 页面（标题 / 难度与规模选择 / 参战生灵 / 状态区 / 操作区）
///
/// 进入时向服务端重新请求生灵列表（名称/HP 解析需要，服务端权威）；
/// 参战列表容器带 `PVE参战渲染版本(u64::MAX, u64::MAX)` 保证首次进入必重建。
///
/// P0（第二轮验收）+ 第三轮修正：进入即复位 `PVE状态.请求中` —— 请求中 的唯一置位点在
/// `发起pve挑战`，复位点全部依赖网络事件（发起响应/战斗结束/放弃 ack/已断开）或
/// `OnExit(战斗中页)`。第三轮原生修复已补上「指令发送失败 → 立即复位 + 拆断」闭环
/// （`网络事件::指令发送失败` / `已断开`），本复位降级为跨页面残留的防御，**并不可冗余**：
/// 连接健康检查只保证坏连接必拆断（3s 无下行），不保证好连接必有响应——「响应丢失但
/// 服务端继续回心跳」时 `请求中` 可在活连接上残留（见 `PVE请求超时上限` 注释），
/// 此时用户重进本页 = 新一轮挑战意图，立即清掉旧在途标记（否则需等 30s 超时）。
/// `PVE状态.战斗id` 不清，保留 mod.rs `属于当前PVE` 对迟到结束推送的防御性匹配；
/// `pve请求超时检测系统` 兜底同页等待。
pub fn on_enter_pve挑战(
    mut commands: Commands,
    网络通道: Res<网络通道>,
    mut PVE数据: ResMut<PVE数据>,
    mut PVE状态: ResMut<PVE状态>,
    会话数据: Res<会话数据>,
    字体句柄: Res<字体句柄>,
) {
    PVE状态.请求中 = false;
    // lead 拍板 1（PVE 默认首发对齐，携行队伍系统规格 §5.2）：队伍页槽位 1 = 首发。
    // 进入挑战页时若 `首发参战` 尚未显式设置（跨页面保留的选择态），默认取
    // `会话数据.携行队伍.first()`（队伍非空时），并补入 `选中参战`
    // （维持「首发 ⊆ 高亮」不变量）；用户仍可在挑战页用勾选框覆盖默认值。
    if PVE数据.首发参战.is_none() {
        if let Some(&首发id) = 会话数据.携行队伍.first() {
            PVE数据.首发参战 = Some(首发id);
            if !PVE数据.选中参战.contains(&首发id) {
                PVE数据.选中参战.push(首发id);
            }
        }
    }
    let 字体 = 字体句柄.默认.clone();
    let _ = 网络通道.gui指令发送端.send(GUI指令::请求生灵列表);

    commands
        .spawn((
            PVE挑战根,
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                padding: UiRect::axes(Val::Px(SPACING_MD), Val::Px(SPACING_SM)),
                row_gap: Val::Px(SPACING_SM),
                ..default()
            },
            BackgroundColor(BG_BASE),
        ))
        .with_children(|parent| {
            // ── 标题区 ──
            parent.spawn((
                Text::new("PVE 挑战"),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_H1,
                    ..default()
                },
                TextColor(TEXT_PRIMARY),
            ));
            // 大陆信息（MVP 固定大陆 1；探索定位 Phase 3+ 接入后改为动态）
            parent.spawn((
                Text::new(format!("所在大陆：{} · 探索定位 Phase 3+ 接入", PVE数据.大陆id)),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_BODY,
                    ..default()
                },
                TextColor(TEXT_SECONDARY),
            ));

            // ── 难度 / 规模 选择（并排两组，扁平按钮组 + 选中高亮）──
            parent
                .spawn((
                    Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Row,
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::FlexStart,
                        column_gap: Val::Px(SPACING_XL),
                        ..default()
                    },
                ))
                .with_children(|row| {
                    // 难度组
                    row.spawn((
                        Node {
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            row_gap: Val::Px(SPACING_SM),
                            ..default()
                        },
                    ))
                    .with_children(|group| {
                        group.spawn((
                            Text::new("难度"),
                            TextFont {
                                font: 字体.clone(),
                                font_size: FONT_H3,
                                ..default()
                            },
                            TextColor(TEXT_SECONDARY),
                        ));
                        group
                            .spawn((
                                Node {
                                    flex_direction: FlexDirection::Row,
                                    column_gap: Val::Px(SPACING_SM),
                                    ..default()
                                },
                            ))
                            .with_children(|btns| {
                                for 难度 in 难度列表 {
                                    spawn_pve难度按钮(btns, 难度, &字体, &PVE数据.难度);
                                }
                            });
                    });
                    // 规模组
                    row.spawn((
                        Node {
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            row_gap: Val::Px(SPACING_SM),
                            ..default()
                        },
                    ))
                    .with_children(|group| {
                        group.spawn((
                            Text::new("战斗规模"),
                            TextFont {
                                font: 字体.clone(),
                                font_size: FONT_H3,
                                ..default()
                            },
                            TextColor(TEXT_SECONDARY),
                        ));
                        group
                            .spawn((
                                Node {
                                    flex_direction: FlexDirection::Row,
                                    column_gap: Val::Px(SPACING_SM),
                                    ..default()
                                },
                            ))
                            .with_children(|btns| {
                                for 规模 in 规模列表 {
                                    spawn_pve规模按钮(btns, &规模, &字体, &PVE数据.规模);
                                }
                            });
                    });
                });

            // ── 参战生灵确认：提示 + 滚动容器（行由 数据同步系统 按版本重建）──
            parent.spawn((
                PVE挑战提示文本,
                Text::new(参战提示文案(&PVE数据, false)),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_BODY,
                    ..default()
                },
                TextColor(TEXT_SECONDARY),
            ));
            parent.spawn((
                PVE参战容器,
                PVE参战渲染版本(u64::MAX, u64::MAX), // 首次进入必重建
                Node {
                    width: Val::Px(BUTTON_WIDTH + SPACING_LG),
                    height: Val::Px(150.0),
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

            // ── 战斗状态区：状态文本（桥接回写） + 战斗中页衔接提示 ──
            parent.spawn((
                PVE挑战状态文本,
                Text::new(PVE状态.状态文本.clone()),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_BODY,
                    ..default()
                },
                TextColor(TEXT_SECONDARY),
            ));
            parent.spawn((
                Text::new("发起成功后自动进入战斗中页"),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_BODY,
                    ..default()
                },
                TextColor(TEXT_DISABLED),
            ));

            // ── 操作区 ──
            spawn_扁平按钮(parent, 按钮_发起挑战, &字体, 按钮样式::主按钮, true);
            spawn_扁平按钮(parent, 按钮_返回主页, &字体, 按钮样式::次按钮, true);
        });
}

/// 数据同步 System — 生灵列表或队伍版本变化时重建参战选择行，并清洗选中项
///
/// 重建依据：`PVE参战渲染版本`（生灵列表版本, 队伍数据版本）与当前不一致即重建。
/// 名称/属相/HP 需 `生灵列表数据`（异步到达），故两个版本都纳入判断。
/// 同时把 `PVE数据.选中参战` 中已不在当前携行队伍的实例 id 清洗掉、把 `首发参战`
/// （唯一值）中不在携行队伍/不再选中的实例清空（服务端权威队伍），并维持
/// 1v1「高亮必打勾」绑定不变量。
pub fn pve挑战_数据同步系统(
    mut commands: Commands,
    mut PVE数据: ResMut<PVE数据>,
    生灵列表数据: Res<生灵列表数据>,
    队伍数据: Res<队伍数据>,
    会话数据: Res<会话数据>,
    模板缓存: Res<生灵模板缓存>,
    字体句柄: Res<字体句柄>,
    q_container: Query<(Entity, &PVE参战渲染版本), With<PVE参战容器>>,
    q_rows: Query<Entity, With<PVE参战行>>,
    mut q_提示: Query<&mut Text, With<PVE挑战提示文本>>,
) {
    let Ok((容器, 已渲染版本)) = q_container.single() else {
        return;
    };
    let 当前版本 = (生灵列表数据.版本, 队伍数据.版本);
    if 已渲染版本.0 == 当前版本.0 && 已渲染版本.1 == 当前版本.1 {
        return;
    }
    let 字体 = 字体句柄.默认.clone();

    // 清洗选中项：只保留当前携行队伍中的实例（队伍以服务端权威为准）
    let 队伍ids: Vec<u64> = 会话数据.携行队伍.clone();
    PVE数据.选中参战.retain(|id| 队伍ids.contains(id));
    // 首发唯一值清洗：首发不在携行队伍 / 不再选中（首发⊆高亮不变量）时清空
    if let Some(首发id) = PVE数据.首发参战 {
        if !队伍ids.contains(&首发id) || !PVE数据.选中参战.contains(&首发id) {
            PVE数据.首发参战 = None;
        }
    }
    // 1v1：高亮必打勾（绑定不变量，规模切换/数据清洗后维持；多选时取第一个，发起拦截数量不符）
    if PVE数据.规模 == 战斗规模::一对一 {
        PVE数据.首发参战 = PVE数据.选中参战.first().copied();
    }

    // 清空旧行
    for e in &q_rows {
        commands.entity(e).despawn();
    }
    // 提示文本
    for mut t in &mut q_提示 {
        t.0 = if !生灵列表数据.已加载 {
            "正在加载生灵列表…".to_string()
        } else if 队伍ids.is_empty() {
            "携行队伍为空，请先到「携行队伍」添加生灵".to_string()
        } else {
            参战提示文案(&PVE数据, true)
        };
    }

    if !队伍ids.is_empty() {
        let 全部实例 = 生灵列表数据.生灵列表.clone();
        commands.entity(容器).with_children(|parent| {
            for id in &队伍ids {
                if let Some(实例) = 全部实例.iter().find(|i| i.实例id == *id) {
                    spawn_pve参战行(
                        parent,
                        实例,
                        &模板缓存,
                        &字体,
                        PVE数据.选中参战.contains(id),
                        PVE数据.首发参战 == Some(*id),
                    );
                } else {
                    spawn_pve未知参战行(
                        parent,
                        *id,
                        &字体,
                        PVE数据.选中参战.contains(id),
                        PVE数据.首发参战 == Some(*id),
                    );
                }
            }
        });
    }
    commands
        .entity(容器)
        .insert(PVE参战渲染版本(当前版本.0, 当前版本.1));
}

/// 挑战状态文本同步 System — 每帧从 `PVE状态.状态文本` 回写（桥接响应到达时更新）
pub fn pve挑战_状态同步系统(
    PVE状态: Res<PVE状态>,
    mut q_status: Query<&mut Text, With<PVE挑战状态文本>>,
) {
    for mut text in &mut q_status {
        if text.0 != PVE状态.状态文本 {
            text.0 = PVE状态.状态文本.clone();
        }
    }
}

/// PVE 挑战页交互 System — 难度/规模/参战行/首发勾选框选择 + 发起挑战 + 返回主页
///
/// 选择类按钮（难度/规模/参战行/勾选框）不挂 按钮数据（避免 hover 配色与选中高亮冲突），
/// 按下时直接刷新本组全部按钮的选中视觉。
///
/// 参战行双区域独立交互（2026-08-14 用户验收规格，决策①）：
/// - 点击行主体 = 一级「选中（高亮）」toggle；取消选中时勾选一并取消。
/// - 点击行内勾选框 = 二级「首发（✓+高亮）」toggle；非 1v1 取消打勾只降级为高亮（Q3）。
/// - 1v1 下高亮必打勾，行与勾选框等价（绑定），取消一并取消。
/// 行底色/边框随点击即时刷新；勾选框 ✓ 视觉由 `pve挑战_勾选框同步系统` 从
/// `PVE数据.首发参战` 回写（本系统与勾选同步系统均在 Update，注册顺序保证同帧生效）。
pub fn pve挑战_交互系统(
    mut q_难度: Query<(&Interaction, &PVE难度按钮), (Changed<Interaction>, With<交互按钮>)>,
    mut q_规模: Query<(&Interaction, &PVE规模按钮), (Changed<Interaction>, With<交互按钮>)>,
    mut q_行: Query<(&Interaction, &PVE参战行), (Changed<Interaction>, With<交互按钮>)>,
    // 首发勾选框独立交互（点击 = 二级首发 toggle；勾选框节点挂 Button + 交互按钮）
    mut q_勾选按钮: Query<(&Interaction, &PVE首发勾选框), (Changed<Interaction>, With<交互按钮>)>,
    mut q_按钮: Query<
        (&Interaction, &Children),
        (
            Changed<Interaction>,
            With<交互按钮>,
            Without<PVE难度按钮>,
            Without<PVE规模按钮>,
            Without<PVE参战行>,
            Without<PVE首发勾选框>,
        ),
    >,
    // 排除提示文本实体：避免与下方 `q_提示`（&mut Text）在 Text 上读写冲突（Bevy 查询不变量）
    q_text: Query<&Text, Without<PVE挑战提示文本>>,
    // 视觉刷新查询（三组互斥：各自 With 自身标记 + Without 另两组标记，
    // 避免同系统内 &mut BackgroundColor/&mut BorderColor 查询冲突 panic）
    mut q_难度视觉: Query<
        (&PVE难度按钮, &mut BackgroundColor, &mut BorderColor),
        (Without<PVE规模按钮>, Without<PVE参战行>),
    >,
    mut q_规模视觉: Query<
        (&PVE规模按钮, &mut BackgroundColor, &mut BorderColor),
        (Without<PVE难度按钮>, Without<PVE参战行>),
    >,
    mut q_行视觉: Query<
        (&PVE参战行, &mut BackgroundColor, &mut BorderColor),
        (
            Without<PVE难度按钮>,
            Without<PVE规模按钮>,
            Without<PVE首发勾选框>,
        ),
    >,
    mut q_提示: Query<&mut Text, With<PVE挑战提示文本>>,
    会话数据: Res<会话数据>,
    mut PVE数据: ResMut<PVE数据>,
    mut PVE状态: ResMut<PVE状态>,
    网络通道: Res<网络通道>,
    mut pve消息: MessageWriter<PVE消息>,
    mut next_page: ResMut<NextState<UiPage>>,
) {
    // 难度选择
    for (interaction, 难度按钮) in &mut q_难度 {
        if *interaction != Interaction::Pressed {
            continue;
        }
        PVE数据.难度 = 难度按钮.难度.clone();
        // 刷新本组全部按钮的选中视觉（选中 ACCENT 底高亮）
        for (按钮, mut 底色, mut 边框色) in &mut q_难度视觉 {
            let (新底色, 新边框) = 难度按钮配色(&按钮.难度, &PVE数据.难度);
            底色.0 = 新底色;
            边框色.set_all(新边框);
        }
    }
    // 规模选择（切换后立即刷新期望数量提示；切到 1v1 维持「高亮必打勾」绑定）
    for (interaction, 规模按钮) in &mut q_规模 {
        if *interaction != Interaction::Pressed {
            continue;
        }
        PVE数据.规模 = 规模按钮.规模.clone();
        if PVE数据.规模 == 战斗规模::一对一 {
            // 1v1：高亮必打勾，唯一参战即首发（多选时取第一个，发起拦截数量不符）
            PVE数据.首发参战 = PVE数据.选中参战.first().copied();
        }
        for (按钮, mut 底色, mut 边框色) in &mut q_规模视觉 {
            let (新底色, 新边框) = 规模按钮配色(&按钮.规模, &PVE数据.规模);
            底色.0 = 新底色;
            边框色.set_all(新边框);
        }
        for mut t in &mut q_提示 {
            t.0 = 参战提示文案(&PVE数据, true);
        }
    }
    // 参战行主体点击：一级「选中（高亮）」toggle；1v1 下单选替换且与首发绑定
    for (interaction, 行) in &mut q_行 {
        if *interaction != Interaction::Pressed {
            continue;
        }
        // reborrow 为 &mut PVE数据，便于对 规模/选中参战/首发参战 做同一次调用的跨字段拆分借用
        let PVE数据 = &mut *PVE数据;
        行点击迁移(
            &PVE数据.规模,
            &mut PVE数据.选中参战,
            &mut PVE数据.首发参战,
            行.实例id,
        );
        刷新行视觉与提示(&mut q_行视觉, &mut q_提示, PVE数据);
    }
    // 首发勾选框点击：二级「首发（✓+高亮）」toggle（唯一 1 只；非 1v1 取消打勾降级为高亮，Q3）
    for (interaction, 勾选按钮) in &mut q_勾选按钮 {
        if *interaction != Interaction::Pressed {
            continue;
        }
        let PVE数据 = &mut *PVE数据;
        勾选框点击迁移(
            &PVE数据.规模,
            &mut PVE数据.选中参战,
            &mut PVE数据.首发参战,
            勾选按钮.实例id,
        );
        刷新行视觉与提示(&mut q_行视觉, &mut q_提示, PVE数据);
    }
    // 操作按钮（发起挑战 / 返回主页）
    for (interaction, children) in &mut q_按钮 {
        if *interaction != Interaction::Pressed {
            continue;
        }
        for child in children {
            if let Ok(text) = q_text.get(*child) {
                match text.0.as_str() {
                    按钮_发起挑战 => {
                        发起pve挑战(&mut *PVE状态, &*会话数据, &mut *PVE数据, &*网络通道, &mut pve消息)
                    }
                    按钮_返回主页 => next_page.set(UiPage::主页),
                    _ => {}
                }
                break;
            }
        }
    }
}

/// 刷新全部参战行视觉（底色/边框；选中/首发均高亮，差异由勾选框承载）与提示文案
///
/// 勾选框 ✓ 视觉由 `pve挑战_勾选框同步系统` 从 Resource 回写，此处不处理。
fn 刷新行视觉与提示(
    q_行视觉: &mut Query<
        (&PVE参战行, &mut BackgroundColor, &mut BorderColor),
        (
            Without<PVE难度按钮>,
            Without<PVE规模按钮>,
            Without<PVE首发勾选框>,
        ),
    >,
    q_提示: &mut Query<&mut Text, With<PVE挑战提示文本>>,
    PVE数据: &mut PVE数据,
) {
    for (行按钮, mut 底色, mut 边框色) in q_行视觉 {
        let (新底色, 新边框) = 参战行配色(
            PVE数据.选中参战.contains(&行按钮.实例id),
            PVE数据.首发参战 == Some(行按钮.实例id),
        );
        底色.0 = 新底色;
        边框色.set_all(新边框);
    }
    for mut t in q_提示 {
        t.0 = 参战提示文案(PVE数据, true);
    }
}

/// 首发勾选框视觉同步 System — 每帧从 `PVE数据.首发参战` 回写勾选框视觉
///
/// 勾选态（✓ 显隐 + 勾选框底色/边框）由 Resource 驱动，行点击 / 规模切换后
/// 下一帧自动生效；独立成系统以控制 `pve挑战_交互系统` 的 SystemParam 数量
/// （Bevy 函数系统参数上限 16）与查询互斥面。
pub fn pve挑战_勾选框同步系统(
    PVE数据: Res<PVE数据>,
    mut q_勾选框: Query<(&PVE首发勾选框, &mut BackgroundColor, &mut BorderColor, &Children)>,
    mut q_勾选文本: Query<&mut Visibility, With<PVE首发勾选文本>>,
) {
    for (勾选框, mut 勾选底色, mut 勾选边框, 勾选子) in &mut q_勾选框 {
        let 首发 = PVE数据.首发参战 == Some(勾选框.实例id);
        勾选底色.0 = if 首发 { ACCENT } else { SURFACE_HIGH };
        勾选边框.set_all(if 首发 { BORDER_HIGH } else { BORDER });
        for 子实体 in 勾选子 {
            if let Ok(mut 可见) = q_勾选文本.get_mut(*子实体) {
                *可见 = if 首发 { Visibility::Visible } else { Visibility::Hidden };
            }
        }
    }
}

/// 构造参战生灵列表：首发排到第一位（服务端以列表首位为出战首位）
///
/// 协议 `发起PVE挑战请求` 无首发字段（common/types.rs 结构不变）；服务端
/// `处理发起pve挑战`（battle_core.rs）按列表顺序构建参战快照并令
/// `玩家在场索引 = 0`、`已参战索引: vec![0]`，因此「首发」= 列表第一位。
/// 若 `首发参战` 为 Some(id) 将其排到第一位（其余按原顺序）；None 时按
/// `选中参战` 原顺序返回。不变量 `首发 ⊆ 高亮` 由调用方保证。
fn 参战生灵按首发排序(选中参战: &[u64], 首发参战: Option<u64>) -> Vec<u64> {
    match 首发参战 {
        Some(首发id) => {
            let mut 结果 = Vec::with_capacity(选中参战.len());
            结果.push(首发id);
            结果.extend(选中参战.iter().copied().filter(|&id| id != 首发id));
            结果
        }
        None => 选中参战.to_vec(),
    }
}

/// 发起 PVE 挑战 — 构造 `发起PVE挑战请求`（大陆id/难度/规模/参战生灵）并发送
///
/// 客户端预检（与服务端 battle_core.rs 校验同源）：未登录 / 请求在途 / 未选参战 /
/// 参战数量与规模不符（一对一 1 只、四对四 4 只、六对六 6 只）时不发指令，以状态文本 + Toast 呈现。
///
/// 首发通过参战列表首位承载（协议无首发字段，服务端 battle_core.rs 以列表首位为
/// 出战首位，`玩家在场索引 = 0` 消费）：构造请求时若 `首发参战` 为 Some(id) 将其
/// 排到 `参战生灵` 第一位（其余按原顺序），None 时按 `选中参战` 原顺序发送。
fn 发起pve挑战(
    PVE状态: &mut PVE状态,
    会话数据: &会话数据,
    PVE数据: &mut PVE数据,
    网络通道: &网络通道,
    pve消息: &mut MessageWriter<PVE消息>,
) {
    if 会话数据.登录状态 != 登录状态::已登录 {
        PVE状态.状态文本 = "未登录，无法发起 PVE 挑战".to_string();
        pve消息.write(PVE消息 {
            类型: 通知类型::警示,
            标题: "PVE 挑战".into(),
            详情: "请先登录后再发起 PVE 挑战".into(),
        });
        return;
    }
    if PVE状态.请求中 {
        pve消息.write(PVE消息 {
            类型: 通知类型::信息,
            标题: "PVE 挑战".into(),
            详情: "PVE 挑战请求已在途，请等待响应".into(),
        });
        return;
    }
    let 期望数量 = 规模期望数量(&PVE数据.规模);
    if PVE数据.选中参战.is_empty() {
        PVE状态.状态文本 = "请先选择参战生灵".to_string();
        pve消息.write(PVE消息 {
            类型: 通知类型::警示,
            标题: "PVE 挑战".into(),
            详情: "请先勾选参战生灵".into(),
        });
        return;
    }
    if PVE数据.选中参战.len() != 期望数量 {
        let 提示 = format!(
            "{} 需要 {期望数量} 只参战生灵，当前已选 {} 只",
            规模名称(&PVE数据.规模),
            PVE数据.选中参战.len()
        );
        PVE状态.状态文本 = 提示.clone();
        pve消息.write(PVE消息 {
            类型: 通知类型::警示,
            标题: "PVE 挑战".into(),
            详情: 提示,
        });
        return;
    }

    let 请求 = 发起PVE挑战请求 {
        大陆id: PVE数据.大陆id,
        难度: PVE数据.难度.clone(),
        战斗规模: PVE数据.规模.clone(),
        参战生灵: 参战生灵按首发排序(&PVE数据.选中参战, PVE数据.首发参战),
    };
    let _ = 网络通道.gui指令发送端.send(GUI指令::发起PVE挑战(请求));
    // 新挑战：清掉旧战斗 id，进入「匹配中」过渡态（防重复点击由 请求中 承载）
    PVE状态.战斗id = None;
    PVE状态.请求中 = true;
    PVE状态.状态文本 = "PVE 挑战已发起，匹配中…".to_string();
    pve消息.write(PVE消息 {
        类型: 通知类型::信息,
        标题: "PVE 挑战".into(),
        详情: format!("已发起 PVE 挑战（{} · {}）", PVE数据.难度, 规模名称(&PVE数据.规模)),
    });
}

/// 参战提示文案（已选 x 只 · 首发状态 / 规模需 z 只；1v1 显示绑定说明）
///
/// 双区域独立交互（决策① + 首发唯一化）：点击行 = 一级选中（高亮）；
/// 点击行内勾选框 = 二级首发（✓+高亮，唯一 1 只）。
fn 参战提示文案(PVE数据: &PVE数据, 已加载: bool) -> String {
    let 期望数量 = 规模期望数量(&PVE数据.规模);
    if !已加载 {
        return "正在加载生灵列表…".to_string();
    }
    if PVE数据.规模 == 战斗规模::一对一 {
        format!(
            "已选 {} 只 · 一对一 需 1 只 · 选中即首发，点另一只替换，点已选行取消",
            PVE数据.选中参战.len()
        )
    } else {
        let 首发提示 = if PVE数据.首发参战.is_some() {
            "已设首发"
        } else {
            "未设首发"
        };
        format!(
            "已选 {} 只 · {首发提示} · {} 需 {期望数量} 只 · 点击行选中，勾选框设首发",
            PVE数据.选中参战.len(),
            规模名称(&PVE数据.规模)
        )
    }
}

/// State::PVE挑战 退出时调用 — despawn 整棵页面实体树
pub fn on_exit_pve挑战(
    mut commands: Commands,
    q_root: Query<Entity, With<PVE挑战根>>,
) {
    for entity in &q_root {
        commands.entity(entity).despawn();
    }
}

/// PVE 挑战请求超时判定（纯函数，供单元测试）
///
/// `请求中=true` 且已等待时长 ≥ 上限 → 判定为超时，应复位。
fn 是否请求超时(请求中: bool, 已等待: Option<std::time::Duration>, 上限: std::time::Duration) -> bool {
    请求中 && 已等待.is_some_and(|d| d >= 上限)
}

/// PVE 挑战请求超时兜底 System — `请求中` 卡 true 超过 `PVE请求超时上限` 即复位并提示
///
/// 第三轮修正（P0-1/P0-2 原生修复后）：本系统**只覆盖「发送成功但响应不归」**的最后防线——
/// 「发送失败」已由 `网络事件::指令发送失败` + `已断开` 原生闭环（立即复位并拆断连接）。
/// 第四轮（P0 原生修复）：请求-响应超时已由 network_task.rs 连接健康检查原生建模
/// （有业务请求在途时 3s 无下行 → 主动拆断回登录页），**但未被完全取代**——健康检查的
/// `有在途请求` 标记被任何下行（含心跳）清除：服务端仅丢该次响应、继续回心跳时，
/// 连接保持「健康」永不拆断，`请求中` 唯一恢复路径即本系统的 30s 复位（见 `PVE请求超时上限`）。
/// 独立成系统（Update 无条件运行，`!请求中` 时零开销早退），不依赖
/// `pve挑战_交互系统` 的 SystemParam 槽位。
pub fn pve请求超时检测系统(
    mut 上次发起时刻: Local<Option<std::time::Instant>>,
    mut PVE状态: ResMut<PVE状态>,
    mut pve消息: MessageWriter<PVE消息>,
) {
    if !PVE状态.请求中 {
        // 无在途请求：清掉计时起点，下次发起重新计时
        *上次发起时刻 = None;
        return;
    }
    let 起点 = *上次发起时刻.get_or_insert_with(std::time::Instant::now);
    if 是否请求超时(PVE状态.请求中, Some(起点.elapsed()), PVE请求超时上限) {
        log::warn!("PVE 挑战请求超时（超过 {:?}），复位请求中（响应丢失且连接仍存活）", PVE请求超时上限);
        *上次发起时刻 = None;
        PVE状态.请求中 = false;
        PVE状态.状态文本 = "PVE 挑战请求超时，请重新发起".to_string();
        pve消息.write(PVE消息 {
            类型: 通知类型::警示,
            标题: "PVE 挑战".into(),
            详情: "请求超时，请重新发起挑战".to_string(),
        });
    }
}

// ═══════════════════════════════════════════
// 选择按钮 / 参战行 生成与配色
// ═══════════════════════════════════════════

/// 难度按钮配色：选中 ACCENT 底（钢蓝灰），未选中 SURFACE 底
fn 难度按钮配色(难度: &str, 当前难度: &str) -> (Color, Color) {
    if 难度 == 当前难度 {
        (ACCENT, BORDER_HIGH)
    } else {
        (SURFACE, BORDER)
    }
}

/// 规模按钮配色：同难度
fn 规模按钮配色(规模: &战斗规模, 当前规模: &战斗规模) -> (Color, Color) {
    if 规模 == 当前规模 {
        (ACCENT, BORDER_HIGH)
    } else {
        (SURFACE, BORDER)
    }
}

/// 参战行配色：选中/首发均高亮（ACCENT 底），未选中 SURFACE_HIGH 底
///
/// 首发与选中的差异由勾选框 ✓ 承载（行底色相同）：
/// 一级「选中」= 高亮 + 空勾选框；二级「首发」= 高亮 + 勾选框打勾。
fn 参战行配色(选中: bool, 首发: bool) -> (Color, Color) {
    if 选中 || 首发 {
        (ACCENT, BORDER_HIGH)
    } else {
        (SURFACE_HIGH, BORDER)
    }
}

/// 生成难度选项按钮（扁平按钮组，选中高亮）
fn spawn_pve难度按钮(
    parent: &mut ChildSpawnerCommands,
    难度: &str,
    字体: &Handle<Font>,
    当前难度: &str,
) {
    let (底色, 边框) = 难度按钮配色(难度, 当前难度);
    parent
        .spawn((
            Button,
            交互按钮,
            PVE难度按钮 {
                难度: 难度.to_string(),
            },
            Node {
                width: Val::Px(92.0),
                height: Val::Px(40.0),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(BUTTON_RADIUS)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(底色),
            BorderColor::all(边框),
        ))
        .with_children(|inner| {
            inner.spawn((
                Text::new(难度),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_BODY,
                    ..default()
                },
                TextColor(TEXT_PRIMARY),
            ));
        });
}

/// 生成战斗规模选项按钮（扁平按钮组，选中高亮）
fn spawn_pve规模按钮(
    parent: &mut ChildSpawnerCommands,
    规模: &战斗规模,
    字体: &Handle<Font>,
    当前规模: &战斗规模,
) {
    let (底色, 边框) = 规模按钮配色(规模, 当前规模);
    parent
        .spawn((
            Button,
            交互按钮,
            PVE规模按钮 {
                规模: 规模.clone(),
            },
            Node {
                width: Val::Px(92.0),
                height: Val::Px(40.0),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(BUTTON_RADIUS)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(底色),
            BorderColor::all(边框),
        ))
        .with_children(|inner| {
            inner.spawn((
                Text::new(规模名称(规模)),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_BODY,
                    ..default()
                },
                TextColor(TEXT_PRIMARY),
            ));
        });
}

/// 生成参战生灵选择行：勾选框 + 名称 + 属相徽章 + 成长度（单行紧凑布局）
///
/// 三级交互视觉（2026-08-14 用户验收规格）：
/// - 未选中：无高亮无勾选（SURFACE_HIGH 底 + 空勾选框）
/// - 选中（一级）：仅高亮（ACCENT 底 + 空勾选框）
/// - 首发（二级）：高亮 + 勾选（ACCENT 底 + 勾选框打勾，仅非 1v1 生效）
///
/// 勾选框的 ✓ 文本始终 spawn（`PVE首发勾选文本` 标记），由 `pve挑战_交互系统`
/// 以 `Visibility` 控制显隐，保证点击后「高亮→打勾」即时反馈。
fn spawn_pve参战行(
    parent: &mut ChildSpawnerCommands,
    实例: &生灵实例,
    模板缓存: &生灵模板缓存,
    字体: &Handle<Font>,
    选中: bool,
    首发: bool,
) {
    let 显示名 = 实例
        .昵称
        .clone()
        .unwrap_or_else(|| 模板缓存.名称(实例.模板编号));
    let 属相 = 模板缓存.属相(实例.模板编号);
    let (底色, 边框) = 参战行配色(选中, 首发);

    parent
        .spawn((
            PVE参战行 {
                实例id: 实例.实例id,
            },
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
            BackgroundColor(底色),
            BorderColor::all(边框),
        ))
        .with_children(|inner| {
            // 左：勾选框 + 名称
            inner
                .spawn((
                    Node {
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(SPACING_SM),
                        ..default()
                    },
                ))
                .with_children(|left| {
                    // 勾选框 = 独立交互区域（决策①）：挂 Button + 交互按钮，
                    // 点击 → `pve挑战_交互系统` 走 勾选框点击迁移（二级首发 toggle）。
                    // 作为子 Button 会拦截指针事件，行主体不会同时触发（Bevy Button Block）。
                    left.spawn((
                        PVE首发勾选框 {
                            实例id: 实例.实例id,
                        },
                        Button,
                        交互按钮,
                        Node {
                            width: Val::Px(18.0),
                            height: Val::Px(18.0),
                            border: UiRect::all(Val::Px(1.0)),
                            border_radius: BorderRadius::all(Val::Px(2.0)),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        BackgroundColor(if 首发 { ACCENT } else { SURFACE_HIGH }),
                        BorderColor::all(if 首发 { BORDER_HIGH } else { BORDER }),
                    ))
                    .with_children(|勾选框| {
                        // √ 文本始终 spawn，勾选框同步系统按首发态切 Visibility（初始态与首发一致）
                        // 字形说明：字体 HarmonyOS_SansSC_Semibold.ttf 无 U+2713(✓)，用 U+221A(√) 替代（2026-08-14 用户验收）
                        勾选框.spawn((
                            PVE首发勾选文本,
                            Text::new("√"),
                            TextFont {
                                font: 字体.clone(),
                                font_size: FONT_BODY,
                                ..default()
                            },
                            TextColor(TEXT_DARK),
                            if 首发 { Visibility::Visible } else { Visibility::Hidden },
                        ));
                    });
                    left.spawn((
                        Text::new(显示名),
                        TextFont {
                            font: 字体.clone(),
                            font_size: FONT_H3,
                            ..default()
                        },
                        TextColor(TEXT_PRIMARY),
                    ));
                });
            // 右：属相徽章 + 成长度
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
                    if let Some(a) = 属相 {
                        let 属相强调色 = 属相色_取色(a.clone());
                        let 属相显示名 = 属相名(a);
                        right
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
                                    TextFont {
                                        font: 字体.clone(),
                                        font_size: FONT_BODY,
                                        ..default()
                                    },
                                    TextColor(属相强调色),
                                ));
                            });
                    }
                    right.spawn((
                        Text::new(format!("成长度 {}", 实例.成长度)),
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

/// 未知参战行（生灵列表尚未到达或数据缺失时占位；仍可勾选）
fn spawn_pve未知参战行(
    parent: &mut ChildSpawnerCommands,
    实例id: u64,
    字体: &Handle<Font>,
    选中: bool,
    首发: bool,
) {
    let (底色, 边框) = 参战行配色(选中, 首发);
    parent
        .spawn((
            PVE参战行 { 实例id },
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
            BackgroundColor(底色),
            BorderColor::all(边框),
        ))
        .with_children(|inner| {
            inner
                .spawn((
                    Node {
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(SPACING_SM),
                        ..default()
                    },
                ))
                .with_children(|left| {
                    // 勾选框 = 独立交互区域（决策①）：挂 Button + 交互按钮（同 spawn_pve参战行）
                    left.spawn((
                        PVE首发勾选框 { 实例id },
                        Button,
                        交互按钮,
                        Node {
                            width: Val::Px(18.0),
                            height: Val::Px(18.0),
                            border: UiRect::all(Val::Px(1.0)),
                            border_radius: BorderRadius::all(Val::Px(2.0)),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        BackgroundColor(if 首发 { ACCENT } else { SURFACE_HIGH }),
                        BorderColor::all(if 首发 { BORDER_HIGH } else { BORDER }),
                    ))
                    .with_children(|勾选框| {
                        // √ 文本始终 spawn，勾选框同步系统按首发态切 Visibility（初始态与首发一致）
                        勾选框.spawn((
                            PVE首发勾选文本,
                            Text::new("√"),
                            TextFont {
                                font: 字体.clone(),
                                font_size: FONT_BODY,
                                ..default()
                            },
                            TextColor(TEXT_DARK),
                            if 首发 { Visibility::Visible } else { Visibility::Hidden },
                        ));
                    });
                    left.spawn((
                        Text::new(format!("#{实例id}")),
                        TextFont {
                            font: 字体.clone(),
                            font_size: FONT_BODY,
                            ..default()
                        },
                        TextColor(TEXT_SECONDARY),
                    ));
                });
            inner.spawn((
                Text::new("数据加载中…"),
                TextFont {
                    font: 字体.clone(),
                    font_size: FONT_BODY,
                    ..default()
                },
                TextColor(TEXT_DISABLED),
            ));
        });
}

fn 属相色_取色(a: 属相) -> Color {
    属相色[属相转索引(&a)]
}

fn 属相名(a: 属相) -> String {
    crate::common::creature::属相转字符串(&a).to_string()
}

// ═══════════════════════════════════════════
// 单元测试：参战行双区域独立交互状态机
// （2026-08-14 用户验收规格 + 决策①独立勾选控件 + 首发唯一化纠正）
// 行主体点击 = 一级「选中（高亮）」；勾选框点击 = 二级「首发（✓+高亮，唯一 1 只）」
// ═══════════════════════════════════════════

#[cfg(test)]
mod tests {
    use super::*;

    fn 初始() -> (Vec<u64>, Option<u64>) {
        (Vec::new(), None)
    }

    /// 按 (实例id, 是否勾选框点击) 执行一次操作
    fn 执行(规模: &战斗规模, 选中: &mut Vec<u64>, 首发: &mut Option<u64>, id: u64, 勾选框: bool) {
        if 勾选框 {
            勾选框点击迁移(规模, 选中, 首发, id);
        } else {
            行点击迁移(规模, 选中, 首发, id);
        }
    }

    #[test]
    fn 非1v1_行点击首次仅高亮不打勾() {
        // 规格①：点击行 → 只高亮（一级选中态），不设首发
        let (mut 选中, mut 首发) = 初始();
        行点击迁移(&战斗规模::四对四, &mut 选中, &mut 首发, 1);
        assert_eq!(选中, vec![1]);
        assert_eq!(首发, None, "一级选中态不应设首发");
    }

    #[test]
    fn 非1v1_行点击取消选中连带取消首发() {
        // 规格⑤：已高亮的取消选中时，勾选也要一起取消
        let (mut 选中, mut 首发) = 初始();
        执行(&战斗规模::四对四, &mut 选中, &mut 首发, 1, false);
        执行(&战斗规模::四对四, &mut 选中, &mut 首发, 2, false);
        执行(&战斗规模::四对四, &mut 选中, &mut 首发, 1, true); // 勾选 1 设首发
        assert_eq!(首发, Some(1));
        行点击迁移(&战斗规模::四对四, &mut 选中, &mut 首发, 1); // 取消选中 1
        assert_eq!(选中, vec![2], "取消选中 1");
        assert_eq!(首发, None, "首发一并取消（规格5）");
    }

    #[test]
    fn 非1v1_勾选框在已高亮基础上设首发() {
        // 规格②：打勾 + 高亮 = 首发（仅非 1v1）
        let (mut 选中, mut 首发) = 初始();
        执行(&战斗规模::四对四, &mut 选中, &mut 首发, 1, false);
        执行(&战斗规模::四对四, &mut 选中, &mut 首发, 2, false);
        勾选框点击迁移(&战斗规模::四对四, &mut 选中, &mut 首发, 1);
        assert_eq!(选中, vec![1, 2]);
        assert_eq!(首发, Some(1), "已高亮的 1 设为首发");
    }

    #[test]
    fn 非1v1_勾选框取消打勾降级为仅高亮() {
        // Q3 口径：取消打勾 = 只降级为高亮，不整行取消
        let (mut 选中, mut 首发) = 初始();
        执行(&战斗规模::四对四, &mut 选中, &mut 首发, 1, false);
        执行(&战斗规模::四对四, &mut 选中, &mut 首发, 1, true); // 设首发
        assert_eq!(选中, vec![1]);
        assert_eq!(首发, Some(1));
        勾选框点击迁移(&战斗规模::四对四, &mut 选中, &mut 首发, 1);
        assert_eq!(选中, vec![1], "取消打勾不整行取消，高亮保留");
        assert_eq!(首发, None, "降级为一级（仅高亮）");
    }

    #[test]
    fn 非1v1_未高亮点勾选框自动补高亮再设首发() {
        // 打勾以高亮为前提：未高亮时点勾选框自动补高亮并设首发
        let (mut 选中, mut 首发) = 初始();
        勾选框点击迁移(&战斗规模::六对六, &mut 选中, &mut 首发, 9);
        assert_eq!(选中, vec![9]);
        assert_eq!(首发, Some(9), "自动补高亮并设首发");
    }

    #[test]
    fn 非1v1_设新首发顶替旧首发() {
        // 首发唯一化：设新首发时旧首发自动顶替（旧勾选取消、新行打勾）
        let (mut 选中, mut 首发) = 初始();
        执行(&战斗规模::四对四, &mut 选中, &mut 首发, 1, false);
        执行(&战斗规模::四对四, &mut 选中, &mut 首发, 2, false);
        执行(&战斗规模::四对四, &mut 选中, &mut 首发, 1, true); // 1 首发
        assert_eq!(首发, Some(1));
        勾选框点击迁移(&战斗规模::四对四, &mut 选中, &mut 首发, 2); // 2 顶替
        assert_eq!(首发, Some(2), "旧首发 1 被顶替");
        assert_eq!(选中, vec![1, 2], "高亮集合不受顶替影响");
        勾选框点击迁移(&战斗规模::四对四, &mut 选中, &mut 首发, 1); // 1 再顶替回
        assert_eq!(首发, Some(1), "再次顶替");
    }

    #[test]
    fn 一对一_行点击选中即首发绑定() {
        // 规格③：1v1 高亮必打勾，两者绑定
        let (mut 选中, mut 首发) = 初始();
        行点击迁移(&战斗规模::一对一, &mut 选中, &mut 首发, 7);
        assert_eq!(选中, vec![7]);
        assert_eq!(首发, Some(7), "1v1 点击行即高亮+打勾");
    }

    #[test]
    fn 一对一_点另一只替换旧清空() {
        // 1v1 单选替换：点 B 替换 A（旧清空、新选中即首发）
        let (mut 选中, mut 首发) = 初始();
        执行(&战斗规模::一对一, &mut 选中, &mut 首发, 7, false);
        行点击迁移(&战斗规模::一对一, &mut 选中, &mut 首发, 8);
        assert_eq!(选中, vec![8], "旧 7 清空");
        assert_eq!(首发, Some(8), "新 8 选中即首发");
    }

    #[test]
    fn 一对一_行点击取消也一起取消() {
        // 规格③：取消也一起取消
        let (mut 选中, mut 首发) = 初始();
        执行(&战斗规模::一对一, &mut 选中, &mut 首发, 7, false);
        行点击迁移(&战斗规模::一对一, &mut 选中, &mut 首发, 7);
        assert!(选中.is_empty());
        assert_eq!(首发, None, "取消勾选=取消选中，绑定取消");
    }

    #[test]
    fn 一对一_勾选框与行点击等价() {
        // 决策①：1v1 下点行或点勾选框都是高亮+✓绑定，替换/取消一起
        let (mut 选中, mut 首发) = 初始();
        执行(&战斗规模::一对一, &mut 选中, &mut 首发, 3, true);
        assert_eq!(选中, vec![3]);
        assert_eq!(首发, Some(3), "勾选框点击=高亮+首发");
        执行(&战斗规模::一对一, &mut 选中, &mut 首发, 3, true);
        assert!(选中.is_empty());
        assert_eq!(首发, None, "勾选框取消=一并取消");
    }

    #[test]
    fn 取消仅影响目标行不影响其它行() {
        // 规格④：未选中的生灵无高亮无勾选；取消一个不影响其余
        let (mut 选中, mut 首发) = 初始();
        执行(&战斗规模::四对四, &mut 选中, &mut 首发, 1, false);
        执行(&战斗规模::四对四, &mut 选中, &mut 首发, 2, false);
        执行(&战斗规模::四对四, &mut 选中, &mut 首发, 1, true); // 1 设首发
        执行(&战斗规模::四对四, &mut 选中, &mut 首发, 1, false); // 行点击取消 1
        assert_eq!(选中, vec![2]);
        assert_eq!(首发, None, "取消 1 后首发清空");
        // 2 仍为「仅高亮未设首发」的一级态
        assert!(选中.contains(&2) && 首发 != Some(2));
    }

    #[test]
    fn 不变量_首发恒为选中子集且唯一() {
        // 遍历混合操作序列（行点击/勾选框点击），验证 首发⊆高亮 且 |首发|≤1
        let (mut 选中, mut 首发) = 初始();
        let 操作序列: [(u64, bool); 10] = [
            (1, false), (2, false), (3, false), (1, true), (4, false),
            (2, true), (1, false), (3, true), (5, false), (5, true),
        ];
        for (id, 勾选框) in 操作序列 {
            执行(&战斗规模::六对六, &mut 选中, &mut 首发, id, 勾选框);
            // 不变量1：首发 ⊆ 高亮（Some(id) ⇒ id ∈ 选中参战）
            if let Some(s) = 首发 {
                assert!(选中.contains(&s), "首发 {s} 必须同时被选中");
            }
            // 不变量2：|首发| ≤ 1 —— Option 天然保证
        }
    }

    #[test]
    fn 一对一_首发恒等于唯一选中() {
        // 1v1 单选替换：混合操作后 高亮.len()≤1 且 首发 = 唯一选中
        let (mut 选中, mut 首发) = 初始();
        let 操作序列: [(u64, bool); 6] = [
            (1, false), (1, false), (2, true), (2, false), (3, true), (3, true),
        ];
        for (id, 勾选框) in 操作序列 {
            执行(&战斗规模::一对一, &mut 选中, &mut 首发, id, 勾选框);
            assert!(选中.len() <= 1, "1v1 单选替换：|高亮|≤1");
            assert_eq!(选中.first().copied(), 首发, "1v1 下高亮必打勾：首发=唯一选中");
        }
    }

    // ── 请求构造：首发通过参战列表首位承载（服务端 在场索引=0 消费） ──

    #[test]
    fn 请求参战_首发排首位其余保持原序() {
        // 首发在中位 → 排到第一位，其余按原顺序
        let 结果 = 参战生灵按首发排序(&[3, 1, 2], Some(1));
        assert_eq!(结果, vec![1, 3, 2], "首发 1 排首位，3、2 保持原序");
    }

    #[test]
    fn 请求参战_首发已在首位保持不动() {
        // 首发已在首位 → 幂等
        let 结果 = 参战生灵按首发排序(&[1, 3, 2], Some(1));
        assert_eq!(结果, vec![1, 3, 2], "首发已在首位时幂等");
    }

    #[test]
    fn 请求参战_首发在末尾也能排到首位() {
        // 首发在末尾 → 仍排到首位，其余原序
        let 结果 = 参战生灵按首发排序(&[2, 3, 1], Some(1));
        assert_eq!(结果, vec![1, 2, 3], "末尾首发排到首位，其余原序");
    }

    #[test]
    fn 请求参战_未设首发按原顺序() {
        // None → 原顺序发送，不调整
        let 结果 = 参战生灵按首发排序(&[5, 9, 7], None);
        assert_eq!(结果, vec![5, 9, 7], "None 时原顺序发送");
    }

    // ── 第二轮验收 P0-1：请求中 超时兜底判定（纯函数） ──

    #[test]
    fn 请求超时_未在请求中不超时() {
        assert!(!是否请求超时(false, Some(std::time::Duration::from_secs(60)), std::time::Duration::from_secs(30)));
    }

    #[test]
    fn 请求超时_无起点不超时() {
        // 尚未记录发起时刻（本地计时起点缺失）→ 不触发（避免误伤刚发起的一帧）
        assert!(!是否请求超时(true, None, std::time::Duration::from_secs(30)));
    }

    #[test]
    fn 请求超时_未达上限不超时() {
        assert!(!是否请求超时(true, Some(std::time::Duration::from_secs(29)), std::time::Duration::from_secs(30)));
    }

    #[test]
    fn 请求超时_达到上限即超时() {
        assert!(是否请求超时(true, Some(std::time::Duration::from_secs(30)), std::time::Duration::from_secs(30)));
        assert!(是否请求超时(true, Some(std::time::Duration::from_secs(31)), std::time::Duration::from_secs(30)));
    }
}
