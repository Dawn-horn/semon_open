//! 战斗动画状态管理模块
//!
//! 替代原 egui Painter 手绘方案，Bevy 架构下动画由 ECS System 驱动。
//! 此模块定义动画数据结构，供 `客户端应用` 和未来 Bevy System 共同使用。
//!
//! ## 架构演进
//! ```
//!  旧方案 (eframe):
//!    客户端应用.update() → ctx.animate_value() → Painter 手绘
//!
//!  新方案 (Bevy):
//!    客户端应用.动画状态 (Resource 内嵌)
//!      ├── HP/怒气平滑值 → egui ProgressBar + animate_value
//!      ├── 伤害数字队列 → Bevy System 驱动渲染
//!      ├── 实况快照序列 → 帧切换定时器
//!      └── 屏幕震动 → Transform 偏移
//!
//!  未来 (Bevy 完整能力):
//!     添加 bevy_hanabi 粒子特效
//!     添加程序化音频合成（Bevy 内置 AudioPlugin + fundsp DSP 库，零外部资产）✅ 已实施
//!     添加 bevy_tweening 缓动
//!     添加 bevy_spritesheet 精灵动画
//! ```

use bevy_egui::egui::{self, Color32, Pos2};
use rand::Rng;
use std::time::Instant;

// =============================================================================
// 数据结构
// =============================================================================

/// 战斗动画状态 —— 替代原计划中的所有动画相关字段。
///
/// 嵌入到 `客户端应用` 中，通过 Bevy System 每帧更新。
/// 后期可独立为 Bevy Resource，由专门的动画 System 驱动。
#[derive(Clone, Debug)]
pub struct 战斗动画状态 {
    // ── HP/怒气平滑显示值 ──
    pub 显示我方hp: f32,
    pub 显示敌方hp: f32,
    pub 显示我方怒: f32,
    pub 显示敌方怒: f32,

    // ── 伤害数字 ──
    pub 伤害数字队列: Vec<伤害数字>,

    // ── 实况快照序列 ──
    pub 实况序列: Vec<crate::common::types::战斗实况快照>,
    pub 当前帧索引: usize,
    pub 帧切换时间: Instant,
    /// 帧间隔（秒），默认 0.25
    pub 帧间隔秒: f32,
    pub 序列播完: bool,

    // ── 屏幕震动 ──
    pub 震动开始: Option<Instant>,
    pub 震动时长: f32,
    pub 震动幅度: f32,

    // ── HP 动画目标值 ──
    pub 目标我方hp: f32,
    pub 目标敌方hp: f32,
    pub 上一帧我方hp: f32,
    pub 上一帧敌方hp: f32,

    // ── 转场 ──
    pub 转场状态: Option<转场状态>,
}

/// 浮动伤害数字（类似 RPG 风格）。
#[derive(Clone, Debug)]
pub struct 伤害数字 {
    /// 显示文本（如 "-42" / "暴击! -85"）
    pub 文本: String,
    /// 文字颜色
    pub 颜色: Color32,
    /// 出生位置（egui 坐标系）
    pub 位置: Pos2,
    /// 出生时间戳
    pub 出生时间: Instant,
    /// 存活秒数
    pub 存活秒: f32,
    /// 文字字号
    pub 字号: f32,
}

// =============================================================================
// impl 战斗动画状态
// =============================================================================

impl 战斗动画状态 {
    /// 创建初始动画状态。
    ///
    /// HP/怒气从 0 开始，由 `animate_value` 平滑追赶真实值。
    pub fn 新建() -> Self {
        Self {
            显示我方hp: 0.0,
            显示敌方hp: 0.0,
            显示我方怒: 0.0,
            显示敌方怒: 0.0,
            伤害数字队列: Vec::new(),
            实况序列: Vec::new(),
            当前帧索引: 0,
            帧切换时间: Instant::now(),
            帧间隔秒: 0.25,
            序列播完: true,
            震动开始: None,
            震动时长: 0.3,
            震动幅度: 8.0,
            目标我方hp: 0.0,
            目标敌方hp: 0.0,
            上一帧我方hp: 0.0,
            上一帧敌方hp: 0.0,
            转场状态: None,
        }
    }

    // ── 伤害数字 ──────────────────────────────────────────

    /// 生成一个伤害数字并加入队列。
    ///
    /// # Arguments
    /// * `文本` - 伤害文本（支持 "暴击! -85" 等多词组合）
    /// * `位置` - 出生位置（屏幕坐标）
    /// * `颜色` - 文字颜色（普通伤害白/暴击红/治疗绿）
    /// * `存活秒` - 飘浮持续时间，默认 0.8
    /// * `字号` - 文字大小，默认 24.0
    pub fn 生产伤害数字(
        &mut self,
        文本: impl Into<String>,
        位置: Pos2,
        颜色: Color32,
        存活秒: f32,
        字号: f32,
    ) {
        let mut rng = rand::thread_rng();
        let 抖动位置 = egui::pos2(
            位置.x + rng.gen_range(-4.0..4.0),
            位置.y + rng.gen_range(-4.0..4.0),
        );
        self.伤害数字队列.push(伤害数字 {
            文本: 文本.into(),
            颜色,
            位置: 抖动位置,
            出生时间: Instant::now(),
            存活秒,
            字号,
        });
    }

    // ── HP 目标 ──────────────────────────────────────────

    /// 设定 HP 动画目标值。
    ///
    /// ⚠️ 覆盖新值前，先将当前目标值备份到上一帧，
    /// 供网络事件处理时计算 HP 差值生成伤害数字。
    pub fn 设定hp目标(&mut self, 我方: f32, 敌方: f32) {
        self.上一帧我方hp = self.目标我方hp;
        self.上一帧敌方hp = self.目标敌方hp;
        self.目标我方hp = 我方;
        self.目标敌方hp = 敌方;
    }

    /// 清理已过期的伤害数字。
    pub fn 清理过期伤害数字(&mut self) {
        let 当前 = Instant::now();
        self.伤害数字队列.retain(|d| {
            当前.duration_since(d.出生时间).as_secs_f32() < d.存活秒
        });
    }

    // ── 实况序列 ──────────────────────────────────────────

    /// 加载一批新的实况快照并开始逐帧播放。
    ///
    /// # Arguments
    /// * `序列` - 服务端推送的 `Vec<战斗实况快照>`
    /// * `帧间隔秒` - 每帧显示时长，默认 0.25
    pub fn 加载实况序列(
        &mut self,
        序列: Vec<crate::common::types::战斗实况快照>,
        帧间隔秒: f32,
    ) {
        self.实况序列 = 序列;
        self.当前帧索引 = 0;
        self.帧切换时间 = Instant::now();
        self.帧间隔秒 = 帧间隔秒;
        self.序列播完 = self.实况序列.is_empty();
    }

    /// 尝试推进到下一帧。返回 `true` 表示刚切换了一帧。
    pub fn 尝试推进帧(&mut self) -> bool {
        if self.序列播完 {
            return false;
        }
        let 距今 = self.帧切换时间.elapsed().as_secs_f32();
        if 距今 >= self.帧间隔秒 {
            self.当前帧索引 += 1;
            self.帧切换时间 = Instant::now();
            if self.当前帧索引 >= self.实况序列.len() {
                self.当前帧索引 = self.实况序列.len().saturating_sub(1);
                self.序列播完 = true;
            }
            true
        } else {
            false
        }
    }

    /// 获取当前播放的实况快照。
    pub fn 当前快照(&self) -> Option<&crate::common::types::战斗实况快照> {
        if self.实况序列.is_empty() {
            None
        } else {
            self.实况序列.get(self.当前帧索引)
        }
    }

    // ── 屏幕震动 ──────────────────────────────────────────

    /// 触发屏幕震动效果。
    ///
    /// # Arguments
    /// * `时长` - 震动持续时间（秒），默认 0.3
    /// * `幅度` - 震幅（像素），默认 8.0
    pub fn 触发震动(&mut self, 时长: f32, 幅度: f32) {
        self.震动开始 = Some(Instant::now());
        self.震动时长 = 时长;
        self.震动幅度 = 幅度;
    }

    /// 计算当前震动的偏移量 `(dx, dy)`。
    ///
    /// 使用 `sin` 振荡 + 指数衰减。返回 `None` 表示震动已结束。
    pub fn 当前震动偏移(&self) -> Option<(f32, f32)> {
        let 开始 = self.震动开始?;
        let 距今 = 开始.elapsed().as_secs_f32();
        if 距今 >= self.震动时长 {
            return None;
        }
        let 进度 = 距今 / self.震动时长;           // 0 → 1
        let 衰减 = 1.0 - 进度;                     // 1 → 0 (线性衰减)
        let 频率 = 30.0;                           // 30Hz 震动
        let 偏移量 = self.震动幅度 * 衰减;

        let 相位 = 距今 * 频率 * std::f32::consts::TAU;
        let dx = 偏移量 * (相位 * 1.3).sin();
        let dy = 偏移量 * (相位 * 1.7 + 1.0).sin();

        Some((dx, dy))
    }
}

// =============================================================================
// 转场类型
// =============================================================================

#[derive(Clone, Debug)]
pub enum 转场类型 {
    FadeIn,
    FadeOut,
}

#[derive(Clone, Debug)]
pub struct 转场状态 {
    pub 类型: 转场类型,
    pub 进度: f32,
    pub 开始时间: std::time::Instant,
    pub 持续秒: f32,
}

// =============================================================================
// 测试
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_新建动画状态() {
        let 状态 = 战斗动画状态::新建();
        assert_eq!(状态.显示我方hp, 0.0);
        assert!(状态.伤害数字队列.is_empty());
        assert!(状态.序列播完);
        assert!(状态.震动开始.is_none());
    }

    #[test]
    fn test_伤害数字_生命周期() {
        let mut 状态 = 战斗动画状态::新建();
        状态.生产伤害数字("-42", Pos2::new(100.0, 100.0), Color32::WHITE, 0.5, 24.0);
        assert_eq!(状态.伤害数字队列.len(), 1);

        // 立即清理不应移除（刚出生）
        状态.清理过期伤害数字();
        assert_eq!(状态.伤害数字队列.len(), 1);
    }

    #[test]
    fn test_实况序列_播放() {
        use crate::common::types::{战斗实况快照, 战斗时点};

        let 快照 = 战斗实况快照 {
            战斗id: 1,
            回合数: 1,
            时点: 战斗时点::命中判定后,
            甲方hp: 80,
            甲方最大hp: 100,
            甲方怒: 30,
            乙方hp: 60,
            乙方最大hp: 100,
            乙方怒: 20,
            事件: vec!["命中".into()],
        };

        let mut 状态 = 战斗动画状态::新建();
        状态.加载实况序列(vec![快照.clone(), 快照.clone()], 0.0);

        assert!(!状态.序列播完);
        assert_eq!(状态.当前帧索引, 0);

        // 帧间隔为 0，应能连续推进
        assert!(状态.尝试推进帧());
        assert_eq!(状态.当前帧索引, 1);
        // 推进到最后一帧（索引 = len-1）时仍在显示该帧，序列尚未播完；
        // 若此刻就标记播完，真实播放循环（gui.rs 以 !序列播完 为显示门控）
        // 会在同一帧内跳过最后一帧的渲染。
        assert!(!状态.序列播完);

        // 再次推进越过序列尾部才标记播完；索引钳制在最后一帧（len-1）
        assert!(状态.尝试推进帧());
        assert_eq!(状态.当前帧索引, 1);
        assert!(状态.序列播完);

        // 播完后不再推进
        assert!(!状态.尝试推进帧());
    }

    #[test]
    fn test_震动_生命周期() {
        let mut 状态 = 战斗动画状态::新建();
        状态.触发震动(0.3, 10.0);
        assert!(状态.震动开始.is_some());

        // 刚触发应有偏移
        let 偏移 = 状态.当前震动偏移();
        assert!(偏移.is_some());
    }
}
