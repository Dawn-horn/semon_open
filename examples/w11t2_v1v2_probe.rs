//! 波次 11 · `t2` 探针：判据面 `§4` 的 `V-1` ∕ `V-2` **可计算出口** ＋ `F-3` 出口（**判据面自印锚**）
//!
//! 归属：`t2`（波次 11 ·「在册出口 ④⑤ 落地」单）。★ **只放 `examples/`**（**位置控制**，判据面 `§11.5`
//! 第 `1` 条）；★ `src/**` **零字节**；★ **零依赖新增**（只用仓内既有 `sha2` 与世界核公开面）。
//!
//! ## 判据面的对应（★ 逐条指向条目名，不自造第二套命名，`P-15`）
//! * 判据 ∕ 阈值 ∕ 臂 ∕ 口径的**唯一权威源 = 判据面 `docs/design/渲染自研-判据面与里程碑.md` `§12`**
//!   （本单**追加**；`P-16`：**先于任何读数**落盘）。本文件**运行时读取**该 `§12.1` 机器可读块，
//!   **不**另立第二套默认值 ⇒ 判据面与探针**两处不一致即响亮失败**（`§12.5`）。
//! * `F-3` 出口（在册队列 ⑤）：本文件在**任何读数之前**调用 `判据面锚::打印`（共享模块
//!   `examples/w11t2_common/anchor.rs`）**自印判据面现役锚** ⇒ 「**判据文本先于读数**」由**转述**
//!   升为**可复算**（复算 = 同一条命令 ＋ `Get-FileHash` 逐位比对）。
//! * `U-4` 出口（在册队列 ④）：`V-1` = 天穹 ∕ 曲率参数的**数值表摘要**（`§12.2` 的判据 `V1-I`~`V1-IV`）；
//!   `V-2` = **逐面带号计数 ＋ 带色值集合**（`§12.2` 的判据 `V2-I`~`V2-III`）。
//!
//! ## 口径（逐条写明，`P-19`；一切计数都给计数对象 —— 与 `§12.4` 逐字一致）
//! * `V1 项数` = 被写入摘要的 `f64` 值个数（出现点口径）。
//! * `暴露面总数` = 面出现点数；`逐带面数` = 每个带号下的**面出现点数**；`带号集合` = 不同值集合。
//! * `带色值集合` ∕ `规格侧色值集合` = 色值三元组的**不同值**集合。
//!
//! ## 臂（环境变量 `W11T2_ARM`；默认 `all` = **八臂**逐臂串行跑在同一进程内）
//! ★ 臂的**权威源** = 判据面 `§12.3`（`t2` 的 `6` 臂；**当时值**）＋ `§13.2`（`t7` 追加的 `A6` ∕ `A7`）
//! ⇒ **现役臂数 = `8`**（判据面 `W11T7_ARMS_TOTAL`，**两处一致由 `②·c` 前置断言**）。
//! ★ 本探针**无窗口 ∕ 无 `App`** ⇒ 不需要「每臂一个进程」（`§11.5` 的「每进程只许建一次 `winit`」约束
//! 在本探针上**不适用**，逐字登记）。
//! 每臂结论判据 = 「**该臂达到其预注册期望**」⇒ **八臂全达** ⇒ 进程 `exit 0`。
//!
//! ## `t7` 增量（判据面 `§13`；★ 承 `t6` 的 finding `F-1`）
//! * **`V2-III` 降为信息项**（`§13.3`）：两侧**同源** ⇒ **对表值零判别力** ⇒ **不构成验证、不算 `pass`**
//!   ⇒ 它**不进**控制臂绿判；`A3` 臂**保留**（★ 其红**只**证明比较器对**计算侧**注入敏感）。
//! * **新增 `A6` ∕ `A7`**（`§13.2`）：`href-zero`（关掉 `H_ref` 邻域取最大）⇒ 带号 ∕ 逐带面数**必变**；
//!   `cliff-outside`（崖线移出判定面）⇒ 暴露面总数**必 ≠** 基值。
//! * **保序判据**（`§13.5`）：控制臂断言 `§13.1` 的 `W11T7_BASE_*` 四项（`V2` 面 `726`、带号集合
//!   `[1,2,4,5]`、逐带面数 `461,73,147,45`、`V1` 项数 `168`）。
//! * ★ **只读披露**：`examples/w11t2_common/anchor.rs` 的**键命中数清单**（`§12.1` 的 `25` 键）**本单未动**
//!   （该文件属本单**只读对象**）⇒ 探针自印的「键命中数 `25/25`」**不覆盖** `§13.1` 的 `8` 键；
//!   ★ `§13.1` 键的**缺键保护**改由本文件的解析器承担（缺键 ⇒ `Err` ⇒ **响亮失败** `exit 2`）。
//!
//! ## 有界（`§12.6③(c)` 的解释性落地，逐字登记）
//! 固定 `2` 轮 ＋ 固定采样规模（`V1_TABLE_ITEMS` 项 ∕ `V2_WINDOW³` 场）＋ 进程内墙钟预算；
//! **禁 `loop`**、禁无限等待；外层另有后台 job ＋ 超时 ＋ `job_kill`。
//! ★ **「固定帧数」在本探针上以「固定轮数 ＋ 固定采样规模」等价落地**（本探针**不建 `App`**）。
//!
//! ## 判定用词（只给实测原词）
//! 绿 = `成立`；红 = `红在：<项名>`；不可判 = `不可判(<原因>)`；另有 `超时`。
//! ★ **不得**把「不可判 ∕ 不可建 ∕ 不可选 ∕ 超时」推广为「本项目不能渲染」（判据面 `§6`：未测 ≠ 不可行 ≠ 不能）。

// ★ 标识符按判据面 `§12.2` 的条目名逐字转写（`V1-I` ∕ `V2-II`…）⇒ 就地豁免 `non_snake_case`，**不**改名
//   （与仓内既存体例一致：`src/render/mod.rs` 对 `m1` 同样就地豁免）。
#![allow(non_snake_case)]

// ★ 共享模块（单一实现点，`P-15`）：两个探针各自只用到其中一部分 ⇒ 逐模块豁免 `dead_code`。
#[allow(dead_code)]
#[path = "w11t2_common/anchor.rs"]
mod 判据面锚;


use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

use semon::world::field::{地形源, 密度场};
use semon::world::世界核参数;

// ═════════════════════ 预注册（★ 唯一权威源 = 判据面 `§12`；此处只镜像臂枚举） ═════════════════════

/// 臂总数（★ 现役口径 = 探针臂枚举的条数 = `8` = `§12.3` 的 `6`（**`t2` 当时值**）＋ `§13.2` 的 `2`）。
const 臂总数: usize = 8;
/// 臂名（逐字；`§12.3` 的 `6` 臂**不重排**，`§13.2` 的 `A6` ∕ `A7` **追加在末位**）。
const 臂名: [&str; 臂总数] = [
    "C0-control",
    "A1-daytime-shift",
    "A2-band-shift",
    "A3-color-swap",
    "A4-anchor-mutate",
    "A5-anchor-missing",
    "A6-href-zero",
    "A7-cliff-outside",
];
/// 每臂**预期是否必红**（`§12.3` 的 `5` 红 ＋ `§13.2` 的 `2` 红 = `7` 红 ∕ `1` 绿）。
const 臂预期红: [bool; 臂总数] = [false, true, true, true, true, true, true, true];
/// 进程内墙钟预算（★ 外层另有后台 job ＋ 超时 ＋ `job_kill`）。
const 墙钟预算: Duration = Duration::from_secs(120);

// ═════════════════════ 小工具 ═════════════════════

fn 纳秒(基: Instant) -> u128 {
    基.elapsed().as_nanos()
}

fn 摘要(字节: &[u8]) -> String {
    判据面锚::十六进制(&Sha256::digest(字节))
}

fn smoothstep(低: f64, 高: f64, x: f64) -> f64 {
    if 高 <= 低 {
        return if x < 低 { 0.0 } else { 1.0 };
    }
    let t = ((x - 低) / (高 - 低)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// 三元组 → `#rrggbb`（口径 = 八位小写十六进制；**不做** `5 bit/通道` 量化，`§12.1` 末条）。
fn 色串(c: (u8, u8, u8)) -> String {
    format!("#{:02x}{:02x}{:02x}", c.0, c.1, c.2)
}

// ═════════════════════ `§12.1` 机器可读块解析 ═════════════════════

/// 判据面 `§12.1` 的键值（★ 探针**唯一**参数来源；缺键 ⇒ `Err` ⇒ 响亮失败）。
struct 判据面键 {
    v1_items: usize,
    v1_daytimes: Vec<f64>,
    v1_radii: Vec<f64>,
    v1_day_len: f64,
    v1_atmo_radius: f64,
    v1_sky_lo: f64,
    v1_sky_hi: f64,
    v1_curve_coeff: f64,
    v1_horizon_exp: f64,
    v1_mie_exp: f64,
    v1_mie_gain: f64,
    v1_twilight_gain: f64,
    v2_window: usize,
    v2_href_delta: f64,
    v2_cliff_x: f64,
    v2_valley: f64,
    v2_plateau: f64,
    v2_transition_w: f64,
    v2_band_set: Vec<u8>,
    v2_band_color: BTreeMap<u8, (u8, u8, u8)>,
    /// `§13.1`：臂 `A6` 的 `V2_HREF_DELTA` 注入值（`0` = **关掉** `H_ref` 邻域取最大）
    t7_delta_zero: f64,
    /// `§13.1`：臂 `A7` 的 `V2_CLIFF_X` 注入值（`23` = 崖线**移出判定面**）
    t7_cliff_outside: f64,
    /// `§13.1` 保序基值：暴露面总数（口径 = **面出现点**）
    t7_base_faces: usize,
    /// `§13.1` 保序基值：带号集合（**不同值**，升序）
    t7_base_band_set: Vec<u8>,
    /// `§13.1` 保序基值：逐带面数（按带号**升序**，与 `t7_base_band_set` **逐位对应**）
    t7_base_band_counts: Vec<usize>,
    /// `§13.1` 保序基值：`V1` 表项数
    t7_base_v1_items: usize,
    /// `§13.1`：判据面登记的**新增臂数**（`W11T7_ARMS`）
    t7_arms: usize,
    /// `§13.1`：判据面登记的**现役臂总数**（`W11T7_ARMS_TOTAL`）
    t7_arms_total: usize,
}

/// 取 `KEY = VALUE` 的 `VALUE`（口径 = **首个**匹配行的值；找不到 ⇒ `Err`）。
fn 取值(文本: &str, 键: &str) -> Result<String, String> {
    for 行 in 文本.lines() {
        let 行 = 行.trim();
        if let Some(余) = 行.strip_prefix(键) {
            let 余 = 余.trim_start();
            if let Some(值) = 余.strip_prefix('=') {
                return Ok(值.trim().to_string());
            }
        }
    }
    Err(format!("判据面 `§12.1` 缺键 `{键}`"))
}

fn 数(文本: &str, 键: &str) -> Result<f64, String> {
    取值(文本, 键)?
        .parse::<f64>()
        .map_err(|e| format!("键 `{键}` 的值不是数（{e}）"))
}

fn 整(文本: &str, 键: &str) -> Result<usize, String> {
    取值(文本, 键)?
        .parse::<usize>()
        .map_err(|e| format!("键 `{键}` 的值不是非负整数（{e}）"))
}

fn 数列表(文本: &str, 键: &str) -> Result<Vec<f64>, String> {
    let 原 = 取值(文本, 键)?;
    let mut 出 = Vec::new();
    for 段 in 原.split(',') {
        let 段 = 段.trim();
        if 段.is_empty() {
            continue;
        }
        出.push(
            段.parse::<f64>()
                .map_err(|e| format!("键 `{键}` 的项 `{段}` 不是数（{e}）"))?,
        );
    }
    if 出.is_empty() {
        return Err(format!("键 `{键}` 的列表为空（判定面规模 = 0 ⇒ 响亮失败）"));
    }
    Ok(出)
}

fn 带列表(文本: &str, 键: &str) -> Result<Vec<u8>, String> {
    let 原 = 取值(文本, 键)?;
    let mut 出 = Vec::new();
    for 段 in 原.split(',') {
        let 段 = 段.trim();
        if 段.is_empty() {
            continue;
        }
        出.push(
            段.parse::<u8>()
                .map_err(|e| format!("键 `{键}` 的带号 `{段}` 不是 `u8`（{e}）"))?,
        );
    }
    出.sort_unstable();
    出.dedup();
    if 出.is_empty() {
        return Err(format!("键 `{键}` 的带号集合为空（规模 = 0 ⇒ 响亮失败）"));
    }
    Ok(出)
}

fn 色(文本: &str, 带: u8) -> Result<(u8, u8, u8), String> {
    let 键 = format!("V2_BAND_COLOR_{带}");
    let 原 = 取值(文本, &键)?;
    let 片: Vec<&str> = 原.split(',').map(|s| s.trim()).collect();
    if 片.len() != 3 {
        return Err(format!("键 `{键}` 不是 `r,g,b` 三元组（实测 {} 段）", 片.len()));
    }
    let mut 出 = [0u8; 3];
    for (k, s) in 片.iter().enumerate() {
        出[k] = s
            .parse::<u8>()
            .map_err(|e| format!("键 `{键}` 的第 {} 段 `{s}` 不是 `u8`（{e}）", k + 1))?;
    }
    Ok((出[0], 出[1], 出[2]))
}

fn 解析键(文本: &str) -> Result<判据面键, String> {
    let 平移 = std::env::var("W11T2_ARM").unwrap_or_else(|_| "all".to_string());
    let _ = &平移; // ★ 臂只影响计算，不影响参数解析（参数一律来自判据面）
    let v2_band_set = 带列表(文本, "V2_BAND_SET")?;
    let mut v2_band_color = BTreeMap::new();
    for 带 in &v2_band_set {
        v2_band_color.insert(*带, 色(文本, *带)?);
    }
    // ★ `§13.1`（`t7`）：保序基值 ＋ 新臂注入值（缺键 ⇒ 本函数返回 `Err` ⇒ 调用侧**响亮失败**）
    let t7_base_band_set = 带列表(文本, "W11T7_BASE_BAND_SET")?;
    let t7_base_band_counts: Vec<usize> = 数列表(文本, "W11T7_BASE_BAND_COUNTS")?
        .into_iter()
        .map(|v| v as usize)
        .collect();
    Ok(判据面键 {
        v1_items: 整(文本, "V1_TABLE_ITEMS")?,
        v1_daytimes: 数列表(文本, "V1_DAYTIME_SAMPLES")?,
        v1_radii: 数列表(文本, "V1_RADII")?,
        v1_day_len: 数(文本, "V1_DAY_LEN")?,
        v1_atmo_radius: 数(文本, "V1_ATMO_RADIUS")?,
        v1_sky_lo: 数(文本, "V1_SKY_SMOOTHSTEP_LO")?,
        v1_sky_hi: 数(文本, "V1_SKY_SMOOTHSTEP_HI")?,
        v1_curve_coeff: 数(文本, "V1_CURVE_COEFF")?,
        v1_horizon_exp: 数(文本, "V1_SKY_HORIZON_EXP")?,
        v1_mie_exp: 数(文本, "V1_SKY_MIE_EXP")?,
        v1_mie_gain: 数(文本, "V1_SKY_MIE_GAIN")?,
        v1_twilight_gain: 数(文本, "V1_SKY_TWILIGHT_GAIN")?,
        v2_window: 整(文本, "V2_WINDOW")?,
        v2_href_delta: 数(文本, "V2_HREF_DELTA")?,
        v2_cliff_x: 数(文本, "V2_CLIFF_X")?,
        v2_valley: 数(文本, "V2_VALLEY")?,
        v2_plateau: 数(文本, "V2_PLATEAU")?,
        v2_transition_w: 数(文本, "V2_TRANSITION_W")?,
        v2_band_set,
        v2_band_color,
        t7_delta_zero: 数(文本, "W11T7_DELTA_ZERO")?,
        t7_cliff_outside: 数(文本, "W11T7_CLIFF_OUTSIDE")?,
        t7_base_faces: 整(文本, "W11T7_BASE_FACES")?,
        t7_base_band_set,
        t7_base_band_counts,
        t7_base_v1_items: 整(文本, "W11T7_BASE_V1_ITEMS")?,
        t7_arms: 整(文本, "W11T7_ARMS")?,
        t7_arms_total: 整(文本, "W11T7_ARMS_TOTAL")?,
    })
}

// ═════════════════════ `V-1`：数值表摘要（`§12.2`） ═════════════════════

/// 构造定长数值表（`§12.2` 的 7 个量；`时段平移` = 臂 `A1` 的注入）。
fn 构造V1表(键: &判据面键, 时段平移: bool) -> Vec<f64> {
    let mut 出: Vec<f64> = Vec::with_capacity(键.v1_items);
    for d0 in &键.v1_daytimes {
        let d = if 时段平移 { d0 + 1.0 } else { *d0 };
        let 相位 = (d / 键.v1_day_len).fract();
        let 太阳 = (2.0 * std::f64::consts::PI * 相位).sin();
        for r in &键.v1_radii {
            let r = *r;
            出.push(相位);
            出.push(太阳);
            出.push((r / 键.v1_atmo_radius).clamp(0.0, 1.0).powf(键.v1_horizon_exp));
            出.push(太阳.clamp(0.0, 1.0).powf(键.v1_mie_exp) * 键.v1_mie_gain);
            出.push(1.0 - 太阳.abs() * 键.v1_twilight_gain);
            出.push(键.v1_curve_coeff * r * r);
            出.push(smoothstep(键.v1_sky_lo, 键.v1_sky_hi, r));
        }
    }
    出
}

/// 定长头部 ＋ 逐项 `f64` 小端位型（口径 = `§12.2`；★ 头部是**常量**，非运行态字段）。
fn 表字节(表: &[f64]) -> Vec<u8> {
    let mut 出 = format!("W11-V1-TABLE/v1\n{}\n", 表.len()).into_bytes();
    出.reserve(表.len() * 8);
    for v in 表 {
        出.extend_from_slice(&v.to_le_bytes());
    }
    出
}

struct V1读数 {
    摘要1: String,
    摘要2: String,
    项数1: usize,
    项数2: usize,
    起1: u128,
    止1: u128,
    起2: u128,
    止2: u128,
}

/// `V-1` 两轮：**两轮各自独立构造表**（`§12.2`）。
fn 跑V1(键: &判据面键, 基: Instant, 第2轮平移: bool) -> V1读数 {
    let 起1 = 纳秒(基);
    let 表1 = 构造V1表(键, false);
    let 止1 = 纳秒(基);
    let 起2 = 纳秒(基);
    let 表2 = 构造V1表(键, 第2轮平移);
    let 止2 = 纳秒(基);
    V1读数 {
        摘要1: 摘要(&表字节(&表1)),
        摘要2: 摘要(&表字节(&表2)),
        项数1: 表1.len(),
        项数2: 表2.len(),
        起1,
        止1,
        起2,
        止2,
    }
}

/// 判 `V1-I` ∕ `V1-II` ∕ `V1-III`；返回 `(I, II, III, 逐项读数词)`。
fn 判V1(读: &V1读数, 预注册项数: usize) -> (bool, bool, bool, String) {
    let i = 读.摘要1 == 读.摘要2;
    let ii = 读.起1 != 读.起2 && 读.止1 != 读.止2;
    let iii = 读.项数1 == 预注册项数 && 读.项数2 == 预注册项数;
    let 词 = format!(
        "V1-I {}（轮1 = {}｜轮2 = {}）｜V1-II {}（起1 {} ns ∕ 起2 {} ns）｜V1-III {}（规模 {}/{} 与 {}/{}）",
        if i { "绿" } else { "★红" },
        读.摘要1,
        读.摘要2,
        if ii { "绿" } else { "★红" },
        读.起1,
        读.起2,
        if iii { "绿" } else { "★红" },
        读.项数1,
        预注册项数,
        读.项数2,
        预注册项数
    );
    (i, ii, iii, 词)
}

// ═════════════════════ `V-2`：逐面带号计数 ＋ 带色值集合（`§12.2`） ═════════════════════

/// 预注册测试场景的地形源（`§12.6③(c)`；★ 承 `§8` 的陡崖过渡宽 `≥ 0.6` 格，**不得**数学阶跃）。
#[derive(Clone, Copy)]
struct 陡崖地形 {
    谷底: f32,
    台面: f32,
    崖线: f32,
    过渡宽: f32,
}

impl 地形源 for 陡崖地形 {
    fn 高度(&self, x: f32, z: f32) -> f32 {
        let t = ((x - (self.崖线 - self.过渡宽 * 0.5)) / self.过渡宽).clamp(0.0, 1.0);
        let 基线 = self.谷底 + (self.台面 - self.谷底) * t;
        // `z` 向的**缓变**（幅度 0.6 格 < 过渡宽）⇒ 使 `H_ref` 与同列 `H` 出现差异（同一列参照的语义）
        let 波 = 0.6 * ((z - 8.0) / 8.0).clamp(0.0, 1.0);
        基线 + 波
    }
}

/// `H_ref(x,z) = max(H(x,z), H(x±δ,z), H(x,z±δ))`（规格 `§3.3`：`δ ∈ (0.5,1)`；本单取 `§12.1` 的键值）。
fn href(地形: &陡崖地形, x: f32, z: f32, 偏移: f32) -> f32 {
    let mut 最大 = 地形.高度(x, z);
    for (dx, dz) in [(偏移, 0.0), (-偏移, 0.0), (0.0, 偏移), (0.0, -偏移)] {
        let v = 地形.高度(x + dx, z + dz);
        if v > 最大 {
            最大 = v;
        }
    }
    最大
}

/// 层序（`§12.2`；★ 探针**自写**规格 `§3.3` 的规则 —— 世界核**不产出面级带号**，见 `§12.6①`）。
fn 层序(d_band: f32, y: f32) -> u8 {
    if d_band >= 3.0 {
        if y < 10.0 { 4 } else { 5 }
    } else if d_band >= 1.0 {
        2
    } else if d_band >= 0.0 {
        1
    } else {
        0
    }
}

struct V2读数 {
    逐带面数: BTreeMap<u8, usize>,
    面总数: usize,
    带号集合: Vec<u8>,
    算侧色: Vec<(u8, u8, u8)>,
    规侧色: Vec<(u8, u8, u8)>,
}

/// `V-2` 的**注入**（★ **每臂一处**，只影响本臂；`C0` 用 `Default` ⇒ 全 `false` ∕ `None` ⇒ **未变异**）。
#[derive(Clone, Copy, Default)]
struct 注入 {
    /// 臂 `A2`：`层序` 返回值整体 `+1`
    带号平移: bool,
    /// 臂 `A3`：计算侧色表首带色值 `+1`
    首带色值加一: bool,
    /// 臂 `A6`（`§13.2`）：`V2_HREF_DELTA` 覆盖值（`0` = **关掉** `H_ref` 邻域取最大）
    偏移覆盖: Option<f32>,
    /// 臂 `A7`（`§13.2`）：`V2_CLIFF_X` 覆盖值（崖线**移出判定面**）
    崖线覆盖: Option<f32>,
}

/// 跑 `V-2`（`注入` = 该臂的注入；★ 无注入 ⇒ 与 `§13.1` 保序基值**同源参数**）。
fn 跑V2(键: &判据面键, 注入: 注入) -> V2读数 {
    let n = 键.v2_window;
    let 偏移 = 注入.偏移覆盖.unwrap_or(键.v2_href_delta as f32);
    let 地形 = 陡崖地形 {
        谷底: 键.v2_valley as f32,
        台面: 键.v2_plateau as f32,
        崖线: 注入.崖线覆盖.unwrap_or(键.v2_cliff_x as f32),
        过渡宽: 键.v2_transition_w as f32,
    };
    let 参数 = 世界核参数 {
        窗口: [n as u32, n as u32, n as u32],
        ..Default::default()
    };
    let 场 = 密度场::新建([n as u32, n as u32, n as u32], &地形, &参数);

    let 实心 = |i: usize, j: usize, k: usize| -> bool {
        场.采样([i as f32 + 0.5, j as f32 + 0.5, k as f32 + 0.5]) > 0.0
    };

    let mut 逐带面数: BTreeMap<u8, usize> = BTreeMap::new();
    let mut 面总数 = 0usize;
    // ★ 固定区间（**无 `loop`**）；边界层不入判定面（`§12.2` 的口径）
    for i in 1..(n - 1) {
        for k in 1..(n - 1) {
            let h_ref = href(&地形, i as f32 + 0.5, k as f32 + 0.5, 偏移);
            for j in 1..(n - 1) {
                if !实心(i, j, k) {
                    continue;
                }
                let y = j as f32 + 0.5;
                let mut 带 = 层序(h_ref - y, y);
                if 注入.带号平移 {
                    带 = 带.saturating_add(1);
                }
                for (ii, jj, kk) in [
                    (i + 1, j, k),
                    (i - 1, j, k),
                    (i, j, k + 1),
                    (i, j, k - 1),
                    (i, j + 1, k),
                ] {
                    if !实心(ii, jj, kk) {
                        *逐带面数.entry(带).or_insert(0) += 1;
                        面总数 += 1;
                    }
                }
            }
        }
    }

    let 带号集合: Vec<u8> = 逐带面数.keys().copied().collect();
    let mut 算侧色: Vec<(u8, u8, u8)> = Vec::new();
    for (序, 带) in 带号集合.iter().enumerate() {
        let mut c = 键
            .v2_band_color
            .get(带)
            .copied()
            .unwrap_or((0, 0, 0));
        if 注入.首带色值加一 && 序 == 0 {
            c = (c.0.saturating_add(1), c.1, c.2);
        }
        算侧色.push(c);
    }
    let mut 规侧色: Vec<(u8, u8, u8)> = 键
        .v2_band_set
        .iter()
        .map(|带| 键.v2_band_color.get(带).copied().unwrap_or((0, 0, 0)))
        .collect();
    算侧色.sort_unstable();
    算侧色.dedup();
    规侧色.sort_unstable();
    规侧色.dedup();

    V2读数 {
        逐带面数,
        面总数,
        带号集合,
        算侧色,
        规侧色,
    }
}

/// 判 `V2-I` ∕ `V2-II` ∕ `V2-III`；返回 `(I, II, III, 逐项读数词)`。
///
/// ★★ **`V2-III` 的效力（`§13.3`，`t6` 的 `F-1` 第 `1` 条）**：它**已降为信息项** ——
/// 两侧**同源**（同 = 「同一张 `§12.1` 表 → 去重升序」）⇒ **对表值零判别力** ⇒
/// **不构成验证、不算 `pass`**。⇒ 本函数**仍返回**该布尔（供 `A3` 臂证明「比较器对**计算侧**注入敏感」），
/// ★ 但调用侧**不得**把它计入**控制臂的绿判**（绿判 = `V1-I`~`V1-III` ∧ `V2-I` ∧ `V2-II` ∧ **保序**）。
fn 判V2(读: &V2读数, 预注册带号: &[u8]) -> (bool, bool, bool, String) {
    let i = 读.面总数 > 0;
    let ii = 读.带号集合 == 预注册带号;
    let iii = 读.算侧色 == 读.规侧色;
    let 带数: Vec<String> = 读
        .逐带面数
        .iter()
        .map(|(带, 数)| format!("带{带}={数}"))
        .collect();
    let 算串: Vec<String> = 读.算侧色.iter().map(|c| 色串(*c)).collect();
    let 规串: Vec<String> = 读.规侧色.iter().map(|c| 色串(*c)).collect();
    let 词 = format!(
        "V2-I {}（暴露面总数 = {}，口径 = 面出现点）｜逐带面数 = [{}]｜V2-II {}（带号集合 = {:?}，预注册 = {:?}）｜V2-III {} = 信息项（★ **不构成验证·不算 `pass`**；`§13.3`：两侧**同源** ⇒ **对表值零判别力**）｜带色值集合 = [{}]，规格侧 = [{}]",
        if i { "绿" } else { "★红" },
        读.面总数,
        带数.join("、"),
        if ii { "绿" } else { "★红" },
        读.带号集合,
        预注册带号,
        if iii { "同" } else { "★异" },
        算串.join(" "),
        规串.join(" ")
    );
    (i, ii, iii, 词)
}

// ═════════════════════ 臂 ═════════════════════

struct 臂结局 {
    名: String,
    预期红: bool,
    成立: bool,
    读数: String,
}

/// 一条臂（★ 现役臂的**权威源 = `§12.3` 的 `6` 臂 ＋ `§13.2` 的 `A6` ∕ `A7`**，共 `8`）。
fn 跑一条臂(
    号: usize,
    键: &判据面键,
    判据面字节: &[u8],
    判据面摘要: &str,
    基: Instant,
) -> 臂结局 {
    let 名 = 臂名[号].to_string();
    let 预期红 = 臂预期红[号];
    match 号 {
        // ── `C0` 控制臂：未变异 ⇒ 必绿 ──
        0 => {
            let v1 = 跑V1(键, 基, false);
            let (a1, a2, a3, c1) = 判V1(&v1, 键.v1_items);
            let v2 = 跑V2(键, 注入::default());
            // ★ `§13.3`：`V2-III` = **信息项** ⇒ 其布尔**不进**控制臂绿判（此处显式丢弃）
            let (b1, b2, _v2iii信息项, c2) = 判V2(&v2, &键.v2_band_set);
            // ★ `§13.5` 保序判据（四项；口径 = `§13.1` 的 `W11T7_BASE_*`）
            let 逐带面数: Vec<usize> = 键
                .t7_base_band_set
                .iter()
                .map(|带| v2.逐带面数.get(带).copied().unwrap_or(0))
                .collect();
            let 保序面 = v2.面总数 == 键.t7_base_faces;
            let 保序带集 = v2.带号集合 == 键.t7_base_band_set;
            let 保序计数 = 逐带面数 == 键.t7_base_band_counts;
            let 保序规模 =
                v1.项数1 == 键.t7_base_v1_items && v1.项数2 == 键.t7_base_v1_items;
            let 保序 = 保序面 && 保序带集 && 保序计数 && 保序规模;
            let 成立 = a1 && a2 && a3 && b1 && b2 && 保序;
            臂结局 {
                名,
                预期红,
                成立,
                读数: format!(
                    "锚装载 = 成功（摘要 {}，{} B）｜{c1}｜{c2}｜★ 保序（`§13.5`，**判据**）{}：暴露面 {} == 基值 {}（{}）｜带号集合 == 基值（{}）｜逐带面数 {:?} == 基值 {:?}（{}）｜V1 项数 == 基值 {}（{}）",
                    判据面摘要,
                    判据面字节.len(),
                    if 保序 { "绿" } else { "★红" },
                    v2.面总数,
                    键.t7_base_faces,
                    if 保序面 { "同" } else { "★异" },
                    if 保序带集 { "同" } else { "★异" },
                    逐带面数,
                    键.t7_base_band_counts,
                    if 保序计数 { "同" } else { "★异" },
                    键.t7_base_v1_items,
                    if 保序规模 { "同" } else { "★异" }
                ),
            }
        }
        // ── `A1` `daytime-shift`：**第 `2` 轮**时段 `+1` ⇒ V1-I 必红 ──
        1 => {
            let v1 = 跑V1(键, 基, true);
            let (a1, _a2, a3, c1) = 判V1(&v1, 键.v1_items);
            let 成立 = !a1 && a3;
            臂结局 {
                名,
                预期红,
                成立,
                读数: format!("（注入隔离在轮2）{c1}｜V1-III 仍须绿 = {}", if a3 { "绿" } else { "★红" }),
            }
        }
        // ── `A2` `band-shift`：`层序` 返回值整体 `+1` ⇒ V2-II 必红 ──
        2 => {
            let v2 = 跑V2(
                键,
                注入 {
                    带号平移: true,
                    ..Default::default()
                },
            );
            let (b1, b2, _b3, c2) = 判V2(&v2, &键.v2_band_set);
            let 成立 = b1 && !b2;
            臂结局 {
                名,
                预期红,
                成立,
                读数: format!("{c2}｜V2-I 仍须绿 = {}", if b1 { "绿" } else { "★红" }),
            }
        }
        // ── `A3` `color-swap`：计算侧首带色值 `+1` ⇒ 色值比较**信号**必红 ──
        3 => {
            let v2 = 跑V2(
                键,
                注入 {
                    首带色值加一: true,
                    ..Default::default()
                },
            );
            let (b1, b2, b3, c2) = 判V2(&v2, &键.v2_band_set);
            let 成立 = b1 && b2 && !b3;
            臂结局 {
                名,
                预期红,
                成立,
                读数: format!(
                    "{c2}｜V2-II 仍须绿 = {}｜★ 本臂的「红」**只**证明**比较器对计算侧注入敏感**；★ **不**证明该比较对 `§12.1` 表值有判别力（`§13.3`）",
                    if b2 { "绿" } else { "★红" }
                ),
            }
        }
        // ── `A4` `anchor-mutate`：内存翻一位 ⇒ 锚摘要必变（必红） ──
        4 => match 判据面锚::翻一位(判据面字节) {
            Ok(变异) => {
                let 变异摘要 = 摘要(&变异);
                let 成立 = 变异摘要 != 判据面摘要 && 变异 != *判据面字节;
                臂结局 {
                    名,
                    预期红,
                    成立,
                    读数: format!(
                        "现役摘要 = {判据面摘要}｜内存变异摘要 = {变异摘要}｜必红 = {}（★ 不写盘）",
                        if 成立 { "成立" } else { "★失败（摘要未变 ⇒ 摘要与内容无关）" }
                    ),
                }
            }
            Err(e) => 臂结局 {
                名,
                预期红,
                成立: false,
                读数: format!("不可判({e})"),
            },
        },
        // ── `A5` `anchor-missing`：判据面路径 → 不存在 ⇒ 锚装载必**响亮失败** ──
        5 => {
            let 假路径 = "docs/design/该路径不存在-w11t2-对照臂.md";
            let 结果 = 判据面锚::锚_文件(假路径, &判据面锚::判据面键, 判据面锚::判据面节标记);
            let 成立 = 结果.is_err();
            臂结局 {
                名,
                预期红,
                成立,
                读数: format!(
                    "取不到目标 ⇒ 响亮失败 = {}｜逐字 = {}｜★ 内层码 = {}（取不到目标不得静默放行，`P-24④`）",
                    if 成立 { "成立" } else { "★失败" },
                    结果.err().unwrap_or_else(|| "（无错 ⇒ 未响亮失败）".to_string()),
                    if 成立 { 2 } else { 0 }
                ),
            }
        }
        // ── `A6` `href-zero`（`§13.2`）：**关掉** `H_ref` 邻域取最大 ⇒ 带号 ∕ 逐带面数必变（几何不变） ──
        6 => {
            let v2 = 跑V2(
                键,
                注入 {
                    偏移覆盖: Some(键.t7_delta_zero as f32),
                    ..Default::default()
                },
            );
            let (b1, _b2, _b3, c2) = 判V2(&v2, &键.v2_band_set);
            let 逐带面数: Vec<usize> = 键
                .t7_base_band_set
                .iter()
                .map(|带| v2.逐带面数.get(带).copied().unwrap_or(0))
                .collect();
            let 几何不变 = v2.面总数 == 键.t7_base_faces;
            let 计数变 = 逐带面数 != 键.t7_base_band_counts;
            let 带集变 = v2.带号集合 != 键.t7_base_band_set;
            let 成立 = b1 && 几何不变 && (计数变 || 带集变);
            臂结局 {
                名,
                预期红,
                成立,
                读数: format!(
                    "`V2_HREF_DELTA` 强置为 {}（**关掉**邻域取最大）｜{c2}｜暴露面 {} == 基值 {}（几何不变 = {}）｜逐带面数 {:?} vs 基值 {:?}（变 = {}）｜带号集合变 = {}",
                    键.t7_delta_zero,
                    v2.面总数,
                    键.t7_base_faces,
                    几何不变,
                    逐带面数,
                    键.t7_base_band_counts,
                    计数变,
                    带集变
                ),
            }
        }
        // ── `A7` `cliff-outside`（`§13.2`）：崖线**移出判定面** ⇒ 暴露面总数必 ≠ 基值 ──
        7 => {
            let v2 = 跑V2(
                键,
                注入 {
                    崖线覆盖: Some(键.t7_cliff_outside as f32),
                    ..Default::default()
                },
            );
            let (b1, _b2, _b3, c2) = 判V2(&v2, &键.v2_band_set);
            let 面变 = v2.面总数 != 键.t7_base_faces;
            let 成立 = b1 && 面变;
            臂结局 {
                名,
                预期红,
                成立,
                读数: format!(
                    "`V2_CLIFF_X` 强置为 {}（崖线移出判定面）｜{c2}｜暴露面 {} ≠ 基值 {} = {}",
                    键.t7_cliff_outside, v2.面总数, 键.t7_base_faces, 面变
                ),
            }
        }
        _ => 臂结局 {
            名,
            预期红,
            成立: false,
            读数: format!("不可判(未知臂 {号})；判据面 `§12.3` ∕ `§13.2` 共 `{臂总数}` 臂：{}", 臂名.join(" ∕ ")),
        },
    }
}

// ═════════════════════ `main` ═════════════════════

fn 用量() {
    println!(
        "★ 用量：`cargo run --example w11t2_v1v2_probe`（默认 `W11T2_ARM=all` = **八臂**逐臂串行）｜单臂 = 设 `W11T2_ARM=<{}>`",
        臂名.join("|")
    );
}

fn main() {
    println!("=== 波次 11 `t2` 探针（`examples/w11t2_v1v2_probe.rs`；判据面 `§12` 的 `V-1` ∕ `V-2` 可计算出口 ＋ `F-3` 自印锚）===");
    println!(
        "[环境] 平台 = {}｜★ **不建 `App`**（`§12.6③(c)`：`V-1` 的可计算出口逐字要求「不依赖渲染」）｜有界 = 固定 `2` 轮 ＋ 固定采样规模 ＋ 进程内墙钟预算 {:?}（外层另有后台 job ＋ 超时 ＋ `job_kill`）",
        std::env::consts::OS,
        墙钟预算
    );

    let 基 = Instant::now();

    // ── ① `F-3` 出口：**一切读数之前**自印判据面现役锚（运行时算 `SHA256`） ──
    println!("── ① `F-3` 出口：判据面现役锚（**运行时自印**；`§12.6` 的 `P-16` 先后关系靠它**可复算**） ──");
    let 判据面字节 = match 判据面锚::读文件(判据面锚::判据面相对路径) {
        Ok(b) => b,
        Err(e) => {
            println!("[判定] 不可判({e})｜exit = 2");
            std::process::exit(2);
        }
    };
    let 判据面 = 判据面锚::锚(
        判据面锚::判据面相对路径,
        &判据面字节,
        &判据面锚::判据面键,
        判据面锚::判据面节标记,
    );
    判据面锚::打印("判据面（`§12` 预注册）", &判据面);
    match 判据面锚::源文件锚(file!()) {
        Ok(读) => 判据面锚::打印("本探针源文件", &读),
        Err(e) => println!("  [判据面锚·本探针源文件] ★ 取不到（{e}）—— 记为**信息项**，不减判据"),
    }
    if 判据面.键命中数 != 判据面.键总数 {
        println!(
            "[判定] 不可判(判据面 `§12.1` 键命中 {}/{} ⇒ 缺键)｜exit = 2",
            判据面.键命中数, 判据面.键总数
        );
        std::process::exit(2);
    }
    if 判据面.节命中行数 == 0 {
        println!("[判定] 不可判(判据面无 `## §12` 节 ⇒ 预注册块不在本锚内)｜exit = 2");
        std::process::exit(2);
    }

    // ── ② 解析 `§12.1`（★ 探针**唯一**参数来源；缺键 ⇒ 响亮失败） ──
    let 文本 = String::from_utf8_lossy(&判据面字节).to_string();
    let 键 = match 解析键(&文本) {
        Ok(k) => k,
        Err(e) => {
            println!("[判定] 不可判({e})｜exit = 2");
            std::process::exit(2);
        }
    };
    println!(
        "── ② `§12.1` 机器可读块装载：`V1_TABLE_ITEMS` = {}｜`V1_DAYTIME_SAMPLES` = {:?}｜`V1_RADII` = {:?}｜`V2_WINDOW` = {}｜`V2_BAND_SET` = {:?}（★ 缺键 ∕ 规模 0 ⇒ 响亮失败） ──",
        键.v1_items, 键.v1_daytimes, 键.v1_radii, 键.v2_window, 键.v2_band_set
    );
    if 键.v1_items == 0 || 键.v2_window < 4 {
        println!("[判定] 不可判(判定面规模 = 0 ⇒ 响亮失败)｜exit = 2");
        std::process::exit(2);
    }

    // ── ②·b `V2` 判定面规模**前置**（`§12.2` 判据 `V2-I` 的括注：**0 ⇒ 响亮失败**，`P-23`） ──
    let 前置 = 跑V2(&键, 注入::default());
    println!(
        "── ②·b `V2` 判定面规模前置：暴露面总数 = {}（口径 = 面出现点；**0 ⇒ 响亮失败**）；逐带面数 = [{}]（★ 保序基值 `§13.1` = {:?}） ──",
        前置.面总数,
        前置
            .逐带面数
            .iter()
            .map(|(带, 数)| format!("带{带}={数}"))
            .collect::<Vec<String>>()
            .join("、"),
        键.t7_base_band_counts
    );
    if 前置.面总数 == 0 {
        println!("[判定] 不可判(`V2` 暴露面总数 = 0 ⇒ 判定面规模 0 ⇒ 响亮失败)｜exit = 2");
        std::process::exit(2);
    }

    // ── ②·c 臂数**两处一致**（`§13.1`：判据面键 vs 代码枚举；`§5.1` 的「两处一致」体例） ──
    if 键.t7_arms_total != 臂总数 || 键.t7_arms != 臂总数.saturating_sub(6) {
        println!(
            "[判定] 不可判(臂数两处不一致：判据面 `W11T7_ARMS_TOTAL` = {} ∕ `W11T7_ARMS` = {}；代码 = {} ∕ {})｜exit = 2",
            键.t7_arms_total,
            键.t7_arms,
            臂总数,
            臂总数.saturating_sub(6)
        );
        std::process::exit(2);
    }
    println!(
        "── ②·c 臂数两处一致：判据面 `W11T7_ARMS_TOTAL` = {} == 代码 `{臂总数}`｜判据面 `W11T7_ARMS` = {} == 代码新增 `{}` ──",
        键.t7_arms_total,
        键.t7_arms,
        臂总数.saturating_sub(6)
    );

    // ── ③ 臂选择（默认 `all`；★ 臂名与预注册的唯一权威源 = `§12.3`） ──
    let 指定 = std::env::var("W11T2_ARM").unwrap_or_else(|_| "all".to_string());
    let 选臂: Vec<usize> = if 指定 == "all" {
        (0..臂总数).collect()
    } else {
        match 臂名.iter().position(|n| *n == 指定) {
            Some(号) => vec![号],
            None => {
                用量();
                println!("[判定] 不可判(未知臂 `{指定}`)｜exit = 2");
                std::process::exit(2);
            }
        }
    };

    println!(
        "── ③ 臂（判据面 `§12.3` 的 `6` 臂 ＋ `§13.2` 的 `2` 臂；现役臂数 = `{臂总数}` == `W11T7_ARMS_TOTAL` = `{}`；预期必红 `7` ∕ 必绿 `1`） ──",
        键.t7_arms_total
    );
    let mut 绿 = 0usize;
    let mut 红 = 0usize;
    let mut 达 = 0usize;
    let mut 未达: Vec<String> = Vec::new();
    for 号 in &选臂 {
        if 基.elapsed() > 墙钟预算 {
            println!("  [有界] 墙钟预算 {:?} 到达（臂号 {号}）⇒ 结论记「超时」｜exit = 3", 墙钟预算);
            std::process::exit(3);
        }
        let 结局 = 跑一条臂(*号, &键, &判据面字节, &判据面.摘要, 基);
        if 结局.预期红 {
            红 += 1;
        } else {
            绿 += 1;
        }
        if 结局.成立 {
            达 += 1;
        } else {
            未达.push(结局.名.clone());
        }
        println!(
            "  [臂·{}] 预期 = {}｜实测 = {}｜对照{}",
            结局.名,
            if 结局.预期红 { "**必红**" } else { "**必绿**" },
            结局.读数,
            if 结局.成立 { "**成立**" } else { "★**失败**" }
        );
    }

    println!(
        "[汇总] 臂 = {}（预期必红 {} ∕ 预期必绿 {}）｜对照成立 = {}/{}｜★ **现役八臂**（`§12.3` 的 `6` ＋ `§13.2` 的 `2`）跑同一判定面 ⇒ 对照规模 ≠ 0（`§11.17`）",
        选臂.len(),
        红,
        绿,
        达,
        选臂.len()
    );
    let 码 = if 达 == 选臂.len() { 0 } else { 1 };
    if 码 == 1 {
        println!("  ★ 未达预期的臂：{}", 未达.join("、"));
    }
    println!("[判定] 判定面锚 = {}（{} B，运行时自印）｜exit = {码}", 判据面.摘要, 判据面.字节);
    println!("★ 逐条「不算 `pass`」（判据面 `§12.5`）：判据面不可读 ∕ 缺键 ⇒ `不可判` ⇒ **不算 `pass`**；带号集合 ≠ 预注册集合 ⇒ **不算 `pass`**；带色值集合 ≠ 规格侧集合 ⇒ **不算 `pass`**；规模 `0` ⇒ **响亮失败**。");
    println!("★★ 「不算 `pass`」（判据面 `§13.3` ∕ `§13.4`，`t6` 的 `F-1` 闭环）：**`V2-III` 两侧同源 ⇒ 对表值零判别力 ⇒ 不构成验证、不算 `pass`，降为信息项**（`§13.3`；`A3` 臂的「红」**只**证明比较器对**计算侧**注入敏感）；**`V2_HREF_DELTA` ∕ `V2_CLIFF_X` 的取值敏感度 = 信息项 · 不算 `pass`**（`§13.4`；`A6` ∕ `A7` 只证其**代码路径**承载读数）。");
    println!("★ 保序（判据面 `§13.5`）：`V2-I` ∕ `V2-II` 与 `A3` 臂**未动**；保序基值（`§13.1` 的 `W11T7_BASE_*`）由**控制臂**逐项断言 ⇒ 与 `t2` 定稿读数**逐位相同**才绿。");
    println!("★ 不覆盖（判据面 `§12.6①`）：本探针**不判**任何**引擎侧可见性**（`§6` 的 `U-1` 仍逐条「不算 `pass`」），**不判** `M2` ∕ `M3` ∕ `M4`；★ 世界核**不产出面级带号** ⇒ 逐面带号由本探针**自写**规格 `§3.3` 的 `层序` 规则计算。");
    println!("★ **不得**把「不可判 ∕ 不可建 ∕ 不可选 ∕ 超时」推广为「本项目不能渲染」（未测 ≠ 不可行 ≠ 不能）。");
    std::io::Write::flush(&mut std::io::stdout()).ok();
    std::process::exit(码);
}
