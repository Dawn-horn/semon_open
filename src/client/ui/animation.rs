//! 战斗中页动画系统（阶段 1 核心激活，Bevy 0.18 原生 bevy_ui）
//!
//! 覆盖动画增强计划 v3.0 §阶段1 的 4 项能力（除 HP 补间在 `widgets/hp_bar.rs`）：
//! - **伤害数字**：回合结算到达 → 对应生灵卡（我方/敌方）下 spawn Text 实体，
//!   absolute 定位，生命周期组件驱动上浮 + 渐隐 + despawn（§3.2）；
//! - **实况快照播放**：`战斗中数据.最新实况` 变化 → 事件摘要逐条滚动（§3.3）；
//! - **转场遮罩**：战斗页进入 fade-in / 结束视图返回 fade-out，全屏 Node + alpha，
//!   GlobalZIndex 置顶、FocusPolicy::Pass 不拦截交互（§3.4）。
//!
//! 本模块为纯 ECS 系统 + 纯逻辑函数（后者全部可单测），不持有权威数据；
//! 权威数据源仍为 `战斗中数据` Resource（`resources.rs`），本模块只消费其表现层信号。

use bevy::prelude::*;
use bevy::ui::FocusPolicy;
use rand::Rng;

use crate::client::ui::components::{战斗中生灵卡, 战斗中状态文本};
use crate::client::ui::resources::{战斗中数据, 字体句柄};
use crate::client::ui::theme::{FONT_H1, FONT_H3};
use crate::client::ui::UiPage;
use crate::common::types::{战斗实况快照, 战斗时点};

// ═══════════════════════════════════════════
// 伤害数字实体
// ═══════════════════════════════════════════

/// 伤害数字实体 — 挂在对应生灵卡下，absolute 定位；生命周期驱动上浮 + 渐隐后 despawn
#[derive(Component)]
pub struct 伤害数字实体 {
    /// 出生后累计秒数（由 `伤害数字生命周期系统` 每帧累加）
    pub 出生累计秒: f32,
    /// 存活秒数（默认 0.9）
    pub 存活秒: f32,
    /// 初始垂直偏移（卡内坐标，0 = 卡顶）
    pub 初始top: f32,
    /// 上浮像素总量（负方向）
    pub 上浮像素: f32,
}

/// 生成单个伤害数字（挂在生灵卡下；`parent` 为卡实体子生成器）
///
/// 文本格式：普通 "-42"，超常发挥 "超常发挥! -42"（红字 + 大字号）；
/// 水平位置卡内居中附近 + 随机 ±4px 抖动（沿用旧 battle_anim.rs `生产伤害数字` 思路，
/// 坐标从 egui Pos2 改为卡内 absolute 定位；旧文件已删，实现参考 git 历史）。
pub fn spawn_伤害数字(
    parent: &mut ChildSpawnerCommands,
    伤害: u32,
    超常发挥: bool,
    字体: &Handle<Font>,
) {
    let 文本 = 伤害数字文本(伤害, 超常发挥);
    let (字号, 颜色) = if 超常发挥 {
        (FONT_H1, Color::srgb(0.95, 0.35, 0.30))
    } else {
        (FONT_H3 + 2.0, Color::srgb(0.98, 0.92, 0.92))
    };
    let mut rng = rand::thread_rng();
    let 抖动x = rng.gen_range(-4.0..4.0);
    parent.spawn((
        伤害数字实体 {
            出生累计秒: 0.0,
            存活秒: 0.9,
            初始top: 8.0,
            上浮像素: 46.0,
        },
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(8.0),
            left: Val::Px(110.0 + 抖动x),
            ..default()
        },
        Text::new(文本),
        TextFont {
            font: 字体.clone(),
            font_size: 字号,
            ..default()
        },
        TextColor(颜色),
        FocusPolicy::Pass,
    ));
}

/// 伤害数字文本（纯逻辑，单测覆盖）
pub fn 伤害数字文本(伤害: u32, 超常发挥: bool) -> String {
    if 超常发挥 {
        format!("超常发挥! -{伤害}")
    } else {
        format!("-{伤害}")
    }
}

/// 伤害数字产出 System — 回合结算到达时在对应生灵卡下 spawn 伤害数字
///
/// 数据源：`战斗中数据.最近回合摘要`（由 `应用回合结算` 填充，含
/// `先手结算.伤害/超常发挥`、`后手结算.伤害/超常发挥` 与 我方/敌方归属）。
/// 以 (战斗id, 回合数) 指纹去重，避免 数据同步系统 重建卡片后重复产出；
/// 战斗结束态（场地已重建为结束视图）不再产出。
pub fn 伤害数字产出系统(
    mut commands: Commands,
    战斗中数据: Res<战斗中数据>,
    字体句柄: Res<字体句柄>,
    q_卡: Query<(Entity, &战斗中生灵卡, &Children)>,
    mut 已处理: Local<Option<(u64, u32)>>,
) {
    let Some(摘要) = &战斗中数据.最近回合摘要 else {
        return;
    };
    let 指纹 = (摘要.战斗id, 摘要.回合数);
    if *已处理 == Some(指纹) {
        return;
    }
    // 无论是否产出，先记录已处理（防止结束态/空伤害重复扫描）
    *已处理 = Some(指纹);
    // 结束态：场地已重建为结束视图，无卡可挂，跳过
    if 战斗中数据.结束信息.is_some() || 摘要.伤害记录.is_empty() {
        return;
    }
    let 字体 = 字体句柄.默认.clone();
    for 记录 in &摘要.伤害记录 {
        let Some(卡) = q_卡
            .iter()
            .find(|(_, 卡, _)| 卡.我方 == 记录.我方)
            .map(|(e, _, _)| e)
        else {
            continue;
        };
        commands.entity(卡).with_children(|parent| {
            spawn_伤害数字(parent, 记录.伤害, 记录.超常发挥, &字体);
        });
    }
}

/// 伤害数字生命周期 System — 上浮（cubic_out）+ 渐隐 + 过期 despawn
pub fn 伤害数字生命周期系统(
    mut commands: Commands,
    time: Res<Time>,
    mut q: Query<(Entity, &mut 伤害数字实体, &mut Node, &mut TextColor)>,
) {
    let dt = time.delta_secs();
    for (entity, mut 数字, mut node, mut color) in &mut q {
        数字.出生累计秒 += dt;
        let 比例 = (数字.出生累计秒 / 数字.存活秒.max(0.001)).min(1.0);
        if 比例 >= 1.0 {
            commands.entity(entity).despawn();
            continue;
        }
        // cubic_out：先快后慢上浮
        let 缓动 = 1.0 - (1.0 - 比例).powi(3);
        node.top = Val::Px(数字.初始top - 数字.上浮像素 * 缓动);
        // 渐隐
        color.0.set_alpha(1.0 - 比例);
    }
}

// ═══════════════════════════════════════════
// 实况快照播放（状态文本事件滚动）
// ═══════════════════════════════════════════

/// 实况播放器 — 挂在 战斗中状态文本 实体上；驱动实况事件逐条滚动
///
/// 复用旧 battle_anim.rs `加载实况序列/尝试推进帧/当前快照` 思路（旧文件已删，参考 git 历史）：
/// 新实况到达 → 加载事件摘要序列 → 按帧间隔（0.25s）推进 → 序列播完交还常规状态文案。
#[derive(Component)]
pub struct 实况播放器 {
    /// 已加载实况指纹（战斗id, 回合数, 时点, 事件串）——检测新实况
    pub 已加载指纹: Option<(u64, u32, 战斗时点, String)>,
    /// 待滚动摘要序列（当前实况各事件）
    pub 摘要序列: Vec<String>,
    /// 当前滚动索引
    pub 当前索引: usize,
    /// 上次切换秒（Bevy Time.elapsed_secs）
    pub 上次切换秒: f32,
    /// 帧间隔秒
    pub 帧间隔秒: f32,
    /// 序列是否已播完（播完 → 交还常规状态文案）
    pub 播完: bool,
}

impl Default for 实况播放器 {
    fn default() -> Self {
        Self {
            已加载指纹: None,
            摘要序列: Vec::new(),
            当前索引: 0,
            上次切换秒: 0.0,
            帧间隔秒: 0.25,
            播完: true,
        }
    }
}

/// 实况指纹（纯逻辑，单测覆盖）——同一快照稳定、不同快照变化
pub fn 实况指纹(快照: &战斗实况快照) -> (u64, u32, 战斗时点, String) {
    (快照.战斗id, 快照.回合数, 快照.时点, 快照.事件.join("|"))
}

/// 实况事件摘要列表（纯逻辑，单测覆盖）——事件文本逐条滚动
pub fn 实况摘要列表(快照: &战斗实况快照) -> Vec<String> {
    快照.事件.clone()
}

/// 实况播放 System — 消费 `战斗中数据.最新实况`，事件逐条滚动到状态文本
///
/// 注册在 `战斗中_状态文本同步系统` 之后：播放中由本系统驱动状态文本，
/// 状态文本同步系统检测到 `实况播放器` 活跃时跳过常规文案；播完交还。
pub fn 实况播放系统(
    time: Res<Time>,
    战斗中数据: Res<战斗中数据>,
    mut q: Query<(&mut Text, &mut 实况播放器), With<战斗中状态文本>>,
) {
    let Ok((mut text, mut 播放器)) = q.single_mut() else {
        return;
    };
    let now = time.elapsed_secs();

    // ① 新实况到达 → 加载摘要序列
    if let Some(快照) = &战斗中数据.最新实况 {
        let 指纹 = 实况指纹(快照);
        if 播放器.已加载指纹.as_ref() != Some(&指纹) {
            播放器.已加载指纹 = Some(指纹);
            播放器.摘要序列 = 实况摘要列表(快照);
            播放器.当前索引 = 0;
            播放器.上次切换秒 = now;
            播放器.播完 = 播放器.摘要序列.is_empty();
        }
    }

    // ② 序列为空 / 已播完 → 交还常规状态文案（战斗中_状态文本同步系统）
    if 播放器.摘要序列.is_empty() || 播放器.播完 {
        return;
    }

    // ③ 按帧间隔推进（支持一帧跨多帧：累计计时推进）
    let mut 已播秒 = now - 播放器.上次切换秒;
    while 已播秒 >= 播放器.帧间隔秒 && 播放器.当前索引 + 1 < 播放器.摘要序列.len() {
        播放器.当前索引 += 1;
        播放器.上次切换秒 += 播放器.帧间隔秒;
        已播秒 = now - 播放器.上次切换秒;
    }

    // ④ 写当前事件摘要
    if let Some(摘要) = 播放器.摘要序列.get(播放器.当前索引) {
        if text.0 != *摘要 {
            text.0 = 摘要.clone();
        }
    }

    // ⑤ 最后一帧显示满帧间隔 → 播完
    if 播放器.当前索引 + 1 >= 播放器.摘要序列.len()
        && now - 播放器.上次切换秒 >= 播放器.帧间隔秒
    {
        播放器.播完 = true;
    }
}

// ═══════════════════════════════════════════
// 转场遮罩（全屏 Node + alpha）
// ═══════════════════════════════════════════

/// 转场方向
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum 转场方向 {
    /// 进入：alpha 1 → 0（黑幕淡出，露出页面）
    淡入,
    /// 退出：alpha 0 → 1（页面淡出到黑幕）
    淡出,
}

/// 转场遮罩 — 全屏绝对定位 Node，GlobalZIndex 置顶，FocusPolicy::Pass 不拦截交互
#[derive(Component)]
pub struct 转场遮罩 {
    pub 方向: 转场方向,
    /// 进度 0..=1（由 `转场遮罩系统` 每帧推进）
    pub 进度: f32,
    /// 持续秒
    pub 持续秒: f32,
    /// 完成后要切换的页面（淡出用；淡入为 None 直接 despawn）
    pub 完成后切页: Option<UiPage>,
}

/// 生成转场遮罩（根级实体，不挂页面树下——淡出遮罩须在页面 despawn 后仍存活）
pub fn spawn_转场遮罩(
    commands: &mut Commands,
    方向: 转场方向,
    持续秒: f32,
    完成后切页: Option<UiPage>,
) {
    commands.spawn((
        转场遮罩 {
            方向,
            进度: 0.0,
            持续秒,
            完成后切页,
        },
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            ..default()
        },
        BackgroundColor(Color::BLACK.with_alpha(if 方向 == 转场方向::淡入 { 1.0 } else { 0.0 })),
        GlobalZIndex(10000),
        FocusPolicy::Pass,
    ));
}

/// 推进转场进度（纯逻辑，单测覆盖）
pub fn 推进转场(进度: f32, dt: f32, 持续秒: f32) -> (f32, bool) {
    let 新进度 = 进度 + dt / 持续秒.max(0.001);
    let 完成 = 新进度 >= 1.0;
    (新进度.min(1.0), 完成)
}

/// 转场遮罩 alpha（纯逻辑，单测覆盖）
pub fn 转场alpha(方向: 转场方向, 进度: f32) -> f32 {
    match 方向 {
        转场方向::淡入 => 1.0 - 进度,
        转场方向::淡出 => 进度,
    }
}

/// 转场遮罩 System — 每帧推进 alpha；完成时切页（淡出）+ despawn（淡入）
pub fn 转场遮罩系统(
    mut commands: Commands,
    time: Res<Time>,
    mut q: Query<(Entity, &mut 转场遮罩, &mut BackgroundColor)>,
    mut next_page: ResMut<NextState<UiPage>>,
) {
    let dt = time.delta_secs();
    for (entity, mut 遮罩, mut bg) in &mut q {
        let (进度, 完成) = 推进转场(遮罩.进度, dt, 遮罩.持续秒);
        遮罩.进度 = 进度;
        bg.0.set_alpha(转场alpha(遮罩.方向, 进度));
        if 完成 {
            if let Some(页) = 遮罩.完成后切页.clone() {
                log::info!("战斗转场完成，切换页面: {:?}", 页);
                next_page.set(页);
            }
            commands.entity(entity).despawn();
        }
    }
}

// ═══════════════════════════════════════════
// 单元测试（纯逻辑；Bevy 系统集成不强制单测）
// ═══════════════════════════════════════════

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::types::战斗实况快照;

    fn 快照(战斗id: u64, 回合数: u32, 时点: 战斗时点, 事件: Vec<String>) -> 战斗实况快照 {
        战斗实况快照 {
            战斗id,
            回合数,
            时点,
            甲方hp: 100,
            甲方最大hp: 100,
            甲方怒: 30,
            乙方hp: 60,
            乙方最大hp: 100,
            乙方怒: 20,
            事件,
        }
    }

    #[test]
    fn 伤害数字文本_普通与超常() {
        assert_eq!(伤害数字文本(42, false), "-42");
        assert_eq!(伤害数字文本(67, true), "超常发挥! -67");
        assert_eq!(伤害数字文本(0, false), "-0");
    }

    #[test]
    fn 推进转场_进度与完成() {
        // 0.5s / 1.0s → 进度 0.5 未完成
        let (进度, 完成) = 推进转场(0.0, 0.5, 1.0);
        assert!((进度 - 0.5).abs() < 1e-5);
        assert!(!完成);
        // 超过 1.0 → 钳制到 1.0 并完成
        let (进度, 完成) = 推进转场(0.5, 1.0, 1.0);
        assert_eq!(进度, 1.0);
        assert!(完成);
        // 持续秒为 0（防御）不 panic
        let (进度, 完成) = 推进转场(0.0, 0.1, 0.0);
        assert_eq!(进度, 1.0);
        assert!(完成);
    }

    #[test]
    fn 转场alpha_淡入淡出() {
        // 淡入：alpha 1 → 0
        assert!((转场alpha(转场方向::淡入, 0.0) - 1.0).abs() < 1e-5);
        assert!((转场alpha(转场方向::淡入, 1.0) - 0.0).abs() < 1e-5);
        assert!((转场alpha(转场方向::淡入, 0.5) - 0.5).abs() < 1e-5);
        // 淡出：alpha 0 → 1
        assert!((转场alpha(转场方向::淡出, 0.0) - 0.0).abs() < 1e-5);
        assert!((转场alpha(转场方向::淡出, 1.0) - 1.0).abs() < 1e-5);
    }

    #[test]
    fn 实况指纹_同快照稳定不同变化() {
        let a = 快照(1, 2, 战斗时点::命中判定后, vec!["命中".into()]);
        let b = 快照(1, 2, 战斗时点::命中判定后, vec!["命中".into()]);
        assert_eq!(实况指纹(&a), 实况指纹(&b));
        let c = 快照(1, 2, 战斗时点::伤害计算后, vec!["造成 30 点伤害".into()]);
        assert_ne!(实况指纹(&a), 实况指纹(&c));
        let d = 快照(2, 2, 战斗时点::命中判定后, vec!["命中".into()]);
        assert_ne!(实况指纹(&a), 实况指纹(&d));
    }

    #[test]
    fn 实况摘要列表_事件透传() {
        let 快照1 = 快照(1, 3, 战斗时点::技巧结算完成时, vec!["小火龙 使用 火花".into(), "造成 67 伤害".into()]);
        assert_eq!(实况摘要列表(&快照1), vec!["小火龙 使用 火花", "造成 67 伤害"]);
        let 空 = 快照(1, 3, 战斗时点::回合开始前, vec![]);
        assert!(实况摘要列表(&空).is_empty());
    }
}
