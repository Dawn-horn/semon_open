//! 音频增强模块 — fundsp 程序化合成 + Bevy AudioPlugin 播放
//!
//! 全部音效/BGM 通过 fundsp DSP 库在运行时合成 PCM 波形，零外部音频资产文件。
//!
//! ## 架构
//! ```
//! 战斗事件 / UI 事件
//!   │
//!   ▼
//! SfxEvent / BgmEvent  (Bevy Event)
//!   │
//!   ▼
//! 音频播放系统 (Update)
//!   ├─→ 匹配 SfxId/BgmId → fundsp 合成器工厂函数
//!   ├─→ 合成到音频源() 桥接：f64 样本 → Bevy AudioSource
//!   └─→ commands.spawn(AudioPlayer) → rodio 后端混音
//! ```

use bevy::audio::{AudioPlayer, AudioSource, PlaybackSettings};
use bevy::prelude::*;
use fundsp::prelude64::*;

const SAMPLE_RATE: f64 = 44100.0;

// =============================================================================
// 标识枚举
// =============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SfxId {
    命中, 超常发挥, 技能火, 技能冰, 技能雷, 受伤, 换场, Ui点击, 按钮Hover,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BgmId { 大厅, 战斗 }

// =============================================================================
// Bevy Events
// =============================================================================

#[derive(Event)]
pub struct SfxEvent(pub SfxId);

#[derive(Event)]
pub struct BgmEvent(pub BgmId);

// =============================================================================
// 桥接层
// =============================================================================

pub fn 合成到音频源(unit: &mut Box<dyn AudioUnit64>, 时长秒: f64) -> AudioSource {
    let 帧数 = (SAMPLE_RATE * 时长秒) as usize;
    unit.reset();
    let mut 样本: Vec<f32> = Vec::with_capacity(帧数);
    for _ in 0..帧数 {
        样本.push(unit.get_mono() as f32);
    }
    AudioSource { samples: 样本 }
}

// =============================================================================
// SFX 合成器工厂 (9 种)
// =============================================================================

pub fn 构建命中音效() -> Box<dyn AudioUnit64> {
    let env = adsr_live(0.005, 0.05, 0.3, 0.1);
    let tone = |t: f64| {
        let p = (t / 0.2).min(1.0);
        square_hz(200.0 + (80.0 - 200.0) * p) * 0.4 + white() * 0.15
    };
    Box::new(env * tone)
}

pub fn 构建超常发挥音效() -> Box<dyn AudioUnit64> {
    let env = adsr_live(0.01, 0.08, 0.5, 0.2);
    let tone = |t: f64| {
        let p = (t / 0.5).min(1.0);
        let f = 400.0 + 400.0 * p;
        saw_hz(f) * 0.25 + sine_hz(f * 1.5) * 0.15
    };
    Box::new(env * tone)
}

pub fn 构建技能火音效() -> Box<dyn AudioUnit64> {
    let env = adsr_live(0.02, 0.1, 0.6, 0.15);
    let tone = |_t: f64| white() * 0.4 + brown() * 0.2;
    Box::new(env * tone)
}

pub fn 构建技能冰音效() -> Box<dyn AudioUnit64> {
    let env = adsr_live(0.03, 0.15, 0.4, 0.3);
    let tone = |t: f64| {
        let p = (t / 0.6).min(1.0);
        sine_hz(800.0 + (400.0 - 800.0) * p) * 0.5
    };
    Box::new(env * tone)
}

pub fn 构建技能雷音效() -> Box<dyn AudioUnit64> {
    let env = adsr_live(0.005, 0.03, 0.2, 0.08);
    let tone = |t: f64| {
        let p = (t / 0.15).min(1.0);
        saw_hz(2000.0 + (100.0 - 2000.0) * p) * 0.3 + white() * 0.2
    };
    Box::new(env * tone)
}

pub fn 构建受伤音效() -> Box<dyn AudioUnit64> {
    let env = adsr_live(0.005, 0.06, 0.3, 0.15);
    let tone = |t: f64| {
        let p = (t / 0.3).min(1.0);
        square_hz(300.0 + (100.0 - 300.0) * p) * 0.3
    };
    Box::new(env * tone)
}

pub fn 构建换场音效() -> Box<dyn AudioUnit64> {
    let env = adsr_live(0.2, 0.1, 0.7, 0.5);
    let tone = |t: f64| {
        let p = (t / 1.0).min(1.0);
        sine_hz(200.0 + 200.0 * p) * 0.4
    };
    Box::new(env * tone)
}

pub fn 构建Ui点击音效() -> Box<dyn AudioUnit64> {
    let env = adsr_live(0.002, 0.01, 0.0, 0.02);
    Box::new(env * (sine_hz(800.0) * 0.3))
}

pub fn 构建按钮Hover音效() -> Box<dyn AudioUnit64> {
    let env = adsr_live(0.005, 0.02, 0.2, 0.03);
    Box::new(env * (sine_hz(600.0) * 0.2))
}

// =============================================================================
// BGM 合成
// =============================================================================

/// 五声音阶 Hz（C4=261.63 为宫）
const 五声音阶: [f64; 8] = [
    261.63, 293.66, 329.63, 392.00, 440.00, 523.25, 587.33, 659.25,
];

/// 合成 BGM：五声音阶音符序列 + 低音线
pub fn 构建BGM(bpm: f64, 循环拍数: usize) -> Box<dyn AudioUnit64> {
    let 拍长秒 = 60.0 / bpm;
    let 循环秒 = 拍长秒 * 循环拍数 as f64;
    // 简单旋律线：按五声音阶顺序 + 低八度低音线
    let melody = move |t: f64| {
        let beat = (t / 拍长秒) as usize % 循环拍数;
        let idx = beat % 五声音阶.len();
        let freq = 五声音阶[idx];
        sine_hz(freq) * 0.15 + sine_hz(freq * 0.5) * 0.08 // 低八度和弦
    };
    Box::new(melody)
}

// =============================================================================
// SFX 时长映射
// =============================================================================

impl SfxId {
    /// 返回该音效的推荐合成时长（秒）
    pub fn 时长秒(self) -> f64 {
        match self {
            SfxId::命中 => 0.2,
            SfxId::超常发挥 => 0.5,
            SfxId::技能火 => 0.4,
            SfxId::技能冰 => 0.6,
            SfxId::技能雷 => 0.15,
            SfxId::受伤 => 0.3,
            SfxId::换场 => 1.0,
            SfxId::Ui点击 => 0.03,
            SfxId::按钮Hover => 0.06,
        }
    }
}

// =============================================================================
// Bevy System：音频播放
// =============================================================================

/// 核心音频 System。
///
/// 监听 `SfxEvent` 和 `BgmEvent`，择机触发 fundsp 合成并 spawn AudioPlayer。
/// 建议注册为 `.add_systems(Update, 音频播放系统.after(ui更新系统))`。
pub fn 音频播放系统(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut sfx_events: EventReader<SfxEvent>,
    mut bgm_events: EventReader<BgmEvent>,
    mut current_bgm: Local<Option<(BgmId, Entity)>>,
) {
    // ── SFX ──
    for ev in sfx_events.read() {
        let mut unit: Box<dyn AudioUnit64> = match ev.0 {
            SfxId::命中 => 构建命中音效(),
            SfxId::超常发挥 => 构建超常发挥音效(),
            SfxId::技能火 => 构建技能火音效(),
            SfxId::技能冰 => 构建技能冰音效(),
            SfxId::技能雷 => 构建技能雷音效(),
            SfxId::受伤 => 构建受伤音效(),
            SfxId::换场 => 构建换场音效(),
            SfxId::Ui点击 => 构建Ui点击音效(),
            SfxId::按钮Hover => 构建按钮Hover音效(),
        };
        let source = 合成到音频源(&mut unit, ev.0.时长秒());
        let handle = asset_server.add(source);
        commands.spawn(AudioPlayer::new(handle));
    }

    // ── BGM ──
    for ev in bgm_events.read() {
        let bpm = match ev.0 {
            BgmId::战斗 => 120.0,
            BgmId::大厅 => 80.0,
        };
        // 停止旧 BGM
        if let Some((_, entity)) = *current_bgm {
            commands.entity(entity).despawn();
        }

        let mut unit = 构建BGM(bpm, 16);
        let source = 合成到音频源(&mut unit, 60.0 / bpm * 16.0);
        let handle = asset_server.add(source);
        let entity = commands
            .spawn(AudioPlayer::new(handle).with_settings(PlaybackSettings::LOOP))
            .id();
        *current_bgm = Some((ev.0, entity));
    }
}
