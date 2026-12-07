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
use fundsp::prelude::*;
use std::f64::consts::TAU;

const SAMPLE_RATE: f64 = 44100.0;

// =============================================================================
// fundsp 0.14 自定义 AudioNode：扫频振荡器 + 五声音阶旋律音序器
// =============================================================================

/// 波形类型
#[derive(Clone, Copy)]
enum Waveform { Sine, Square, Saw }

/// 扫频振荡器 — 支持线性频率滑变
///
/// 在 start_hz 到 end_hz 之间线性插值频率，duration 秒内完成。
/// 通过 `An(SweepOscillator::new(...))` 包装后可与 fundsp 原生组合子混用。
#[derive(Clone)]
struct SweepOscillator {
    waveform: Waveform,
    start_hz: f64,
    end_hz: f64,
    duration: f64, // sweep 总时长
    phase: f64,
    sample_rate: f64,
    sample_index: u64,
}

impl SweepOscillator {
    fn new(waveform: Waveform, start_hz: f64, end_hz: f64, duration: f64) -> Self {
        Self {
            waveform,
            start_hz,
            end_hz,
            duration,
            phase: 0.0,
            sample_rate: SAMPLE_RATE,
            sample_index: 0,
        }
    }
}

impl AudioNode for SweepOscillator {
    const ID: u64 = 0x5357_4F53_5701_1400; // "SWOSW01"
    type Sample = f64;
    type Inputs = U0;
    type Outputs = U1;
    type Setting = ();

    fn reset(&mut self) {
        self.phase = 0.0;
        self.sample_index = 0;
    }

    fn set_sample_rate(&mut self, sample_rate: f64) {
        self.sample_rate = sample_rate;
    }

    fn tick(&mut self, _input: &Frame<f64, U0>) -> Frame<f64, U1> {
        let total_samples = (self.duration * self.sample_rate) as u64;
        if total_samples == 0 {
            return [0.0].into();
        }
        let progress = (self.sample_index as f64 / total_samples as f64).clamp(0.0, 1.0);
        let freq = self.start_hz + (self.end_hz - self.start_hz) * progress;

        let sample = match self.waveform {
            Waveform::Sine => (self.phase * TAU).sin(),
            Waveform::Square => {
                if (self.phase * 2.0).fract() < 0.5 { 1.0 } else { -1.0 }
            }
            Waveform::Saw => (self.phase.fract() - 0.5) * 2.0,
        };

        self.phase += freq / self.sample_rate;
        self.phase = self.phase.fract();
        self.sample_index += 1;
        [sample].into()
    }
}

/// 五声音阶 BPM 步进音序器
///
/// 双轨合成：正弦主旋律 + 方波低音线。
/// 16 拍循环，基于五声音阶（宫商角徵羽）的旋律序列。
#[derive(Clone)]
struct MelodySequencer {
    bpm: f64,
    beat_count: usize,
    pentatonic: [f64; 8],
    melody_pattern: [usize; 16],
    bass_pattern: [usize; 16],
    current_beat: usize,
    phase_melody: f64,
    phase_bass: f64,
    sample_rate: f64,
    sample_index: u64,
}

impl MelodySequencer {
    fn new(bpm: f64, beat_count: usize) -> Self {
        // 五声音阶频率映射（宫商角徵羽 + 高八度）
        let pentatonic = [
            261.63,  // C4 宫
            293.66,  // D4 商
            329.63,  // E4 角
            392.00,  // G4 徵
            440.00,  // A4 羽
            523.25,  // C5 少宫
            587.33,  // D5 少商
            659.25,  // E5 少角
        ];
        // 主旋律 16 拍序列（起伏的五声音阶乐句）
        let melody_pattern = [
            0, 3, 5, 3, 1, 4, 6, 4, 2, 5, 6, 7, 5, 4, 2, 0,
        ];
        // 低音线 16 拍序列（强调强拍上的根音）
        let bass_pattern = [
            0, 0, 0, 0, 2, 2, 2, 2, 3, 3, 3, 3, 2, 2, 1, 0,
        ];
        Self {
            bpm,
            beat_count,
            pentatonic,
            melody_pattern,
            bass_pattern,
            current_beat: 0,
            phase_melody: 0.0,
            phase_bass: 0.0,
            sample_rate: SAMPLE_RATE,
            sample_index: 0,
        }
    }
}

impl AudioNode for MelodySequencer {
    const ID: u64 = 0x4D45_4C4F_5351_3031; // "MELOSQ01"
    type Sample = f64;
    type Inputs = U0;
    type Outputs = U1;
    type Setting = ();

    fn reset(&mut self) {
        self.current_beat = 0;
        self.phase_melody = 0.0;
        self.phase_bass = 0.0;
        self.sample_index = 0;
    }

    fn set_sample_rate(&mut self, sample_rate: f64) {
        self.sample_rate = sample_rate;
    }

    fn tick(&mut self, _input: &Frame<f64, U0>) -> Frame<f64, U1> {
        let bytes_per_beat = (60.0 / self.bpm * self.sample_rate) as u64;
        if bytes_per_beat > 0 {
            self.current_beat = ((self.sample_index / bytes_per_beat) % self.beat_count as u64) as usize;
        }

        let melody_freq = self.pentatonic[self.melody_pattern[self.current_beat] % 8];
        let bass_freq = self.pentatonic[self.bass_pattern[self.current_beat] % 8];

        let melody = (self.phase_melody * TAU).sin() * 0.12;
        let bass = {
            let v = if (self.phase_bass * 2.0).fract() < 0.5 { 1.0 } else { -1.0 };
            v * 0.04
        };

        self.phase_melody += melody_freq / self.sample_rate;
        self.phase_melody = self.phase_melody.fract();
        self.phase_bass += bass_freq / self.sample_rate;
        self.phase_bass = self.phase_bass.fract();
        self.sample_index += 1;

        [(melody + bass).clamp(-1.0, 1.0)].into()
    }
}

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

#[derive(Message)]
pub struct SfxEvent(pub SfxId);

#[derive(Message)]
pub struct BgmEvent(pub BgmId);

// =============================================================================
// 桥接层
// =============================================================================

pub fn 合成到音频源(unit: &mut Box<dyn AudioUnit64>, 时长秒: f64) -> AudioSource {
    let 帧数 = (SAMPLE_RATE * 时长秒) as usize;
    unit.reset();
    let mut 样本: Vec<i16> = Vec::with_capacity(帧数);
    for _ in 0..帧数 {
        let s = unit.get_mono().clamp(-1.0, 1.0);
        样本.push((s * i16::MAX as f64) as i16);
    }
    let wav_bytes = 编码wavi16(&样本, 1);
    AudioSource {
        bytes: std::sync::Arc::from(wav_bytes.into_boxed_slice()),
    }
}

/// 将 16-bit PCM 样本编码为 WAV 格式字节（无外部依赖）
fn 编码wavi16(样本: &[i16], 声道数: u16) -> Vec<u8> {
    let 数据字节数 = (样本.len() * 2) as u32;
    let 采样率 = SAMPLE_RATE as u32;
    let mut wav = Vec::with_capacity(44 + 数据字节数 as usize);

    // RIFF 头部
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + 数据字节数).to_le_bytes());
    wav.extend_from_slice(b"WAVE");

    // fmt 子块
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM = 1
    wav.extend_from_slice(&声道数.to_le_bytes());
    wav.extend_from_slice(&采样率.to_le_bytes());
    wav.extend_from_slice(&(采样率 * 声道数 as u32 * 2).to_le_bytes());
    wav.extend_from_slice(&(声道数 * 2).to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());

    // data 子块
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&数据字节数.to_le_bytes());
    for s in 样本 {
        wav.extend_from_slice(&s.to_le_bytes());
    }
    wav
}

// =============================================================================
// SFX 合成器工厂 (9 种)
// 使用自定义 SweepOscillator AudioNode 恢复频率滑变效果
// =============================================================================

pub fn 构建命中音效() -> Box<dyn AudioUnit64> {
    let env = adsr_live(0.005, 0.05, 0.3, 0.1);
    // 计划: 方波+白噪, 200→80Hz sweep
    Box::new(env * (
        An(SweepOscillator::new(Waveform::Square, 200.0, 80.0, 0.2)) * 0.4
        + white() * 0.15
    ))
}

pub fn 构建超常发挥音效() -> Box<dyn AudioUnit64> {
    let env = adsr_live(0.01, 0.08, 0.5, 0.2);
    // 计划: 锯齿+正弦, 400→800Hz↑ sweep
    Box::new(env * (
        An(SweepOscillator::new(Waveform::Saw, 400.0, 800.0, 0.5)) * 0.25
        + sine_hz(900.0) * 0.15
    ))
}

pub fn 构建技能火音效() -> Box<dyn AudioUnit64> {
    let env = adsr_live(0.02, 0.1, 0.6, 0.15);
    // 计划: 白噪+粉噪, 500→2000Hz↑ sweep（附加锯齿扫频增强升感）
    Box::new(env * (
        white() * 0.4
        + pink::<f64, f64>() * 0.2
        + An(SweepOscillator::new(Waveform::Saw, 500.0, 2000.0, 0.4)) * 0.08
    ))
}

pub fn 构建技能冰音效() -> Box<dyn AudioUnit64> {
    let env = adsr_live(0.03, 0.15, 0.4, 0.3);
    // 计划: 正弦, 800→400Hz↓ sweep
    Box::new(env * An(SweepOscillator::new(Waveform::Sine, 800.0, 400.0, 0.6)) * 0.5)
}

pub fn 构建技能雷音效() -> Box<dyn AudioUnit64> {
    let env = adsr_live(0.005, 0.03, 0.2, 0.08);
    // 计划: 锯齿+白噪, 2000→100Hz↓ sweep
    Box::new(env * (
        An(SweepOscillator::new(Waveform::Saw, 2000.0, 100.0, 0.15)) * 0.3
        + white() * 0.2
    ))
}

pub fn 构建受伤音效() -> Box<dyn AudioUnit64> {
    let env = adsr_live(0.005, 0.06, 0.3, 0.15);
    // 计划: 方波, 300→100Hz↓ sweep
    Box::new(env * An(SweepOscillator::new(Waveform::Square, 300.0, 100.0, 0.3)) * 0.3)
}

pub fn 构建换场音效() -> Box<dyn AudioUnit64> {
    let env = adsr_live(0.2, 0.1, 0.7, 0.5);
    // 计划: 正弦, 200→400Hz↑ sweep
    Box::new(env * An(SweepOscillator::new(Waveform::Sine, 200.0, 400.0, 1.0)) * 0.4)
}

pub fn 构建ui点击音效() -> Box<dyn AudioUnit64> {
    let env = adsr_live(0.002, 0.01, 0.0, 0.02);
    // 计划: 正弦脉冲, 800Hz 固定
    Box::new(env * sine_hz(800.0) * 0.3)
}

pub fn 构建按钮hover音效() -> Box<dyn AudioUnit64> {
    let env = adsr_live(0.005, 0.02, 0.2, 0.03);
    // 计划: 正弦, 600Hz 固定
    Box::new(env * sine_hz(600.0) * 0.2)
}

// =============================================================================
// BGM 合成器工厂 — 五声音阶步进音序器
// =============================================================================

pub fn 构建bgm(bpm: f64, 循环拍数: usize) -> Box<dyn AudioUnit64> {
    Box::new(An(MelodySequencer::new(bpm, 循环拍数)))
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
    mut sfx_events: MessageReader<SfxEvent>,
    mut bgm_events: MessageReader<BgmEvent>,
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
            SfxId::Ui点击 => 构建ui点击音效(),
            SfxId::按钮Hover => 构建按钮hover音效(),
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

        let mut unit = 构建bgm(bpm, 16);
        let source = 合成到音频源(&mut unit, 60.0 / bpm * 16.0);
        let handle = asset_server.add(source);
        let entity = commands
            .spawn((AudioPlayer::new(handle), PlaybackSettings::LOOP))
            .id();
        *current_bgm = Some((ev.0, entity));
    }
}
