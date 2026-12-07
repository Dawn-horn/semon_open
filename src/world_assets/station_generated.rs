//! **本文件由生成器实读 `wrsk/js/**` 产出 —— 不得手改**（手改必被 `--check` 与 `rustfmt`/编译环抓出）。
//!
//! 生成器：`tools/wrsk-export/gen_world_assets.js`（`node … ` 重跑；`--check` 比对字节）
//! 读数出处：`docs/design/S0-资产数据盘点基线.md`（t195，等级 = 可复现）＋ 决策记录 §3.12（t197 裁定）
//! 自包含：只依赖 `std`（**不引用**本仓内部模块 —— `world` / `common` / `server` 一个都不引）。
#![allow(dead_code)]

/// WRSK 全文件零件（源 `space.js` 内**所有** `g: '…'` 零件描述符，含循环展开）
///
/// **三个口径（P-19，必须分开读）**：
/// · **口径 A（源文本出现次数）**：`g: '` 在 `space.js` 全文件出现 **81** 次（`P` 区 65 ＋ 其它构建器 16）。
/// · **口径 B（`buildStation` 运行时零件数）**：**77** = 字面 61 ＋ 停机坪循环 12 ＋ 引导灯循环 4。
/// · **口径 C（全文件运行时零件数，= 本表条目数）**：**93** = 61 ＋ 12 ＋ 4 ＋ 其它构建器 16。
///
/// ⚠️ 计划/t195 的「81 = 静态 65 ＋ 展开 16」是**口径混算**：`65` 已经是**文本出现次数**（它内部含 4 处循环体写法），
///    再乘循环基数会重复计数 ⇒ 正确展开数是 **77**（详见本单回报的 F-1）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct 零件 {
    pub 源: &'static str,
    pub 构建器: &'static str,
    pub 形状: &'static str,
    pub 位置: &'static [f64],
    pub 尺寸: Option<&'static [f64]>,
    pub 旋转: Option<&'static [f64]>,
    pub 材质: &'static str,
    pub 剖面: Option<&'static str>,
    pub 段数: Option<f64>,
    pub 对称: bool,
    pub 门: bool,
    pub 航行灯: bool,
}

/// 车削剖面（源 `LATHE_PROFILES`，5 条；纯数值 `x,y x,y …`，**不是** SVG 语法）
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct 车削剖面 { pub 名: &'static str, pub 源键: &'static str, pub 点: &'static [[f64; 2]] }

pub static WRSK零件: &[零件] = &[
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[0.0, -2.0, 31.0], 尺寸: Some(&[80.0, 4.0, 102.0]), 旋转: None, 材质: "dark", 剖面: None, 段数: None, 对称: false, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[0.0, 32.0, 31.0], 尺寸: Some(&[80.0, 4.0, 102.0]), 旋转: None, 材质: "dark", 剖面: None, 段数: None, 对称: false, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[36.0, 15.0, 31.0], 尺寸: Some(&[8.0, 34.0, 102.0]), 旋转: None, 材质: "hull", 剖面: None, 段数: None, 对称: true, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[0.0, 15.0, -17.0], 尺寸: Some(&[80.0, 34.0, 6.0]), 旋转: None, 材质: "hull", 剖面: None, 段数: None, 对称: false, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[0.0, 24.0, 79.0], 尺寸: Some(&[80.0, 12.0, 6.0]), 旋转: None, 材质: "hull", 剖面: None, 段数: None, 对称: false, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[0.0, 1.0, 79.0], 尺寸: Some(&[80.0, 2.0, 6.0]), 旋转: None, 材质: "hull", 剖面: None, 段数: None, 对称: false, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[27.0, 10.0, 79.0], 尺寸: Some(&[26.0, 16.0, 6.0]), 旋转: None, 材质: "hull", 剖面: None, 段数: None, 对称: true, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[0.0, 19.0, 82.0], 尺寸: Some(&[32.0, 2.0, 2.0]), 旋转: None, 材质: "glowC", 剖面: None, 段数: None, 对称: false, 门: true, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[0.0, 1.0, 82.0], 尺寸: Some(&[32.0, 2.0, 2.0]), 旋转: None, 材质: "glowC", 剖面: None, 段数: None, 对称: false, 门: true, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[15.0, 10.0, 82.0], 尺寸: Some(&[2.0, 18.0, 2.0]), 旋转: None, 材质: "glowC", 剖面: None, 段数: None, 对称: true, 门: true, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[0.0, 26.0, 84.0], 尺寸: Some(&[24.0, 6.0, 2.0]), 旋转: None, 材质: "screen", 剖面: None, 段数: None, 对称: false, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "lathe", 位置: &[0.0, 4.0, -72.0], 尺寸: None, 旋转: None, 材质: "hull", 剖面: Some("tower"), 段数: Some(20.0), 对称: false, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "cyl", 位置: &[0.0, 88.0, -72.0], 尺寸: Some(&[2.0, 44.0]), 旋转: None, 材质: "dark", 剖面: None, 段数: None, 对称: false, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[0.0, 112.0, -72.0], 尺寸: Some(&[3.0, 3.0, 3.0]), 旋转: None, 材质: "glowA", 剖面: None, 段数: None, 对称: false, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[46.0, 20.0, -72.0], 尺寸: Some(&[2.0, 12.0, 2.0]), 旋转: None, 材质: "glowC", 剖面: None, 段数: None, 对称: true, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[52.0, 12.0, 20.0], 尺寸: Some(&[16.0, 12.0, 72.0]), 旋转: None, 材质: "hull", 剖面: None, 段数: None, 对称: true, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[58.0, 26.0, 0.0], 尺寸: Some(&[4.0, 24.0, 28.0]), 旋转: None, 材质: "dark", 剖面: None, 段数: None, 对称: true, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[52.0, 12.0, -18.0], 尺寸: Some(&[8.0, 6.0, 4.0]), 旋转: None, 材质: "glowA", 剖面: None, 段数: None, 对称: true, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[52.0, 19.0, 40.0], 尺寸: Some(&[12.0, 2.0, 30.0]), 旋转: None, 材质: "accent", 剖面: None, 段数: None, 对称: true, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[0.0, -12.0, 20.0], 尺寸: Some(&[24.0, 16.0, 60.0]), 旋转: None, 材质: "dark", 剖面: None, 段数: None, 对称: false, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[0.0, 29.0, 8.0], 尺寸: Some(&[56.0, 1.0, 2.0]), 旋转: None, 材质: "glowW", 剖面: None, 段数: None, 对称: false, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[0.0, 29.0, 28.0], 尺寸: Some(&[56.0, 1.0, 2.0]), 旋转: None, 材质: "glowW", 剖面: None, 段数: None, 对称: false, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[0.0, 29.0, 48.0], 尺寸: Some(&[56.0, 1.0, 2.0]), 旋转: None, 材质: "glowW", 剖面: None, 段数: None, 对称: false, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[0.0, 29.0, 68.0], 尺寸: Some(&[56.0, 1.0, 2.0]), 旋转: None, 材质: "glowW", 剖面: None, 段数: None, 对称: false, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[33.0, 18.0, 50.0], 尺寸: Some(&[2.0, 8.0, 20.0]), 旋转: None, 材质: "screen", 剖面: None, 段数: None, 对称: true, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[0.0, 16.0, -13.0], 尺寸: Some(&[40.0, 12.0, 1.0]), 旋转: None, 材质: "screen", 剖面: None, 段数: None, 对称: false, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "lathe", 位置: &[0.0, -20.0, -72.0], 尺寸: None, 旋转: None, 材质: "hull", 剖面: Some("ring"), 段数: Some(40.0), 对称: false, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[74.0, -20.0, -72.0], 尺寸: Some(&[3.0, 3.0, 3.0]), 旋转: None, 材质: "glowA", 剖面: None, 段数: None, 对称: true, 门: false, 航行灯: true },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[0.0, -20.0, 2.0], 尺寸: Some(&[3.0, 3.0, 3.0]), 旋转: None, 材质: "glowA", 剖面: None, 段数: None, 对称: false, 门: false, 航行灯: true },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[0.0, -20.0, -146.0], 尺寸: Some(&[3.0, 3.0, 3.0]), 旋转: None, 材质: "glowA", 剖面: None, 段数: None, 对称: false, 门: false, 航行灯: true },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[37.0, -20.0, -109.0], 尺寸: Some(&[2.0, 2.0, 2.0]), 旋转: None, 材质: "glowC", 剖面: None, 段数: None, 对称: true, 门: false, 航行灯: true },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[37.0, -20.0, -35.0], 尺寸: Some(&[2.0, 2.0, 2.0]), 旋转: None, 材质: "glowC", 剖面: None, 段数: None, 对称: true, 门: false, 航行灯: true },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[52.0, -8.0, -72.0], 尺寸: Some(&[40.0, 2.0, 2.0]), 旋转: Some(&[0.0, 0.0, 0.5]), 材质: "dark", 剖面: None, 段数: None, 对称: true, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[70.0, 12.0, -44.0], 尺寸: Some(&[32.0, 1.0, 20.0]), 旋转: None, 材质: "solar", 剖面: None, 段数: None, 对称: true, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[70.0, 12.0, -44.0], 尺寸: Some(&[34.0, 2.0, 2.0]), 旋转: None, 材质: "dark", 剖面: None, 段数: None, 对称: true, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[70.0, 13.0, -44.0], 尺寸: Some(&[30.0, 1.0, 1.0]), 旋转: None, 材质: "glowC", 剖面: None, 段数: None, 对称: true, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[56.0, 12.0, -30.0], 尺寸: Some(&[4.0, 2.0, 28.0]), 旋转: None, 材质: "dark", 剖面: None, 段数: None, 对称: true, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "lathe", 位置: &[26.0, -14.0, 60.0], 尺寸: None, 旋转: None, 材质: "accent", 剖面: Some("tank"), 段数: Some(12.0), 对称: true, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[26.0, -14.0, 60.0], 尺寸: Some(&[14.0, 2.0, 2.0]), 旋转: None, 材质: "dark", 剖面: None, 段数: None, 对称: true, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[26.0, -7.0, 60.0], 尺寸: Some(&[2.0, 6.0, 2.0]), 旋转: None, 材质: "dark", 剖面: None, 段数: None, 对称: true, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[58.0, 40.0, 0.0], 尺寸: Some(&[1.0, 28.0, 1.0]), 旋转: None, 材质: "dark", 剖面: None, 段数: None, 对称: true, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[58.0, 55.0, 0.0], 尺寸: Some(&[2.0, 2.0, 2.0]), 旋转: None, 材质: "glowA", 剖面: None, 段数: None, 对称: true, 门: false, 航行灯: true },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[60.0, 12.0, 56.0], 尺寸: Some(&[2.0, 2.0, 2.0]), 旋转: None, 材质: "glowA", 剖面: None, 段数: None, 对称: true, 门: false, 航行灯: true },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[0.0, 40.0, -33.0], 尺寸: Some(&[2.0, 52.0, 2.0]), 旋转: None, 材质: "glowC", 剖面: None, 段数: None, 对称: false, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[0.0, 1.0, -4.0], 尺寸: Some(&[64.0, 4.0, 20.0]), 旋转: None, 材质: "deck", 剖面: None, 段数: None, 对称: false, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[0.0, 0.0, 9.0], 尺寸: Some(&[20.0, 2.0, 2.0]), 旋转: None, 材质: "deck", 剖面: None, 段数: None, 对称: false, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[0.0, 1.0, 7.0], 尺寸: Some(&[20.0, 2.0, 2.0]), 旋转: None, 材质: "deck", 剖面: None, 段数: None, 对称: false, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[0.0, 2.0, 5.0], 尺寸: Some(&[20.0, 2.0, 2.0]), 旋转: None, 材质: "deck", 剖面: None, 段数: None, 对称: false, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[11.0, 1.0, 8.0], 尺寸: Some(&[2.0, 4.0, 6.0]), 旋转: None, 材质: "accent", 剖面: None, 段数: None, 对称: true, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[20.0, 4.0, 5.0], 尺寸: Some(&[24.0, 1.0, 1.0]), 旋转: None, 材质: "accent", 剖面: None, 段数: None, 对称: true, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[10.0, 3.0, 5.0], 尺寸: Some(&[1.0, 3.0, 1.0]), 旋转: None, 材质: "dark", 剖面: None, 段数: None, 对称: true, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[31.0, 3.0, 5.0], 尺寸: Some(&[1.0, 3.0, 1.0]), 旋转: None, 材质: "dark", 剖面: None, 段数: None, 对称: true, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[0.0, 4.0, -3.0], 尺寸: Some(&[6.0, 2.0, 3.0]), 旋转: None, 材质: "dark", 剖面: None, 段数: None, 对称: false, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[0.0, 5.0, -2.0], 尺寸: Some(&[10.0, 2.0, 2.0]), 旋转: None, 材质: "deck", 剖面: None, 段数: None, 对称: false, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[0.0, 6.0, -2.0], 尺寸: Some(&[8.0, 1.0, 1.0]), 旋转: None, 材质: "glowC", 剖面: None, 段数: None, 对称: false, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[0.0, 9.0, -5.0], 尺寸: Some(&[12.0, 6.0, 1.0]), 旋转: None, 材质: "dark", 剖面: None, 段数: None, 对称: false, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[7.0, 8.0, -4.0], 尺寸: Some(&[3.0, 4.0, 1.0]), 旋转: None, 材质: "screen", 剖面: None, 段数: None, 对称: true, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[5.0, 12.0, -4.0], 尺寸: Some(&[1.0, 2.0, 1.0]), 旋转: None, 材质: "accent", 剖面: None, 段数: None, 对称: true, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[5.0, 13.0, -4.0], 尺寸: Some(&[1.0, 1.0, 1.0]), 旋转: None, 材质: "glowA", 剖面: None, 段数: None, 对称: true, 门: false, 航行灯: true },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[0.0, 4.0, -1.0], 尺寸: Some(&[6.0, 1.0, 1.0]), 旋转: None, 材质: "glowA", 剖面: None, 段数: None, 对称: false, 门: false, 航行灯: false },
    零件 { 源: "P.push 字面", 构建器: "buildStation", 形状: "box", 位置: &[22.0, 5.0, -8.0], 尺寸: Some(&[8.0, 6.0, 2.0]), 旋转: None, 材质: "screen", 剖面: None, 段数: None, 对称: true, 门: false, 航行灯: false },
    零件 { 源: "停机坪循环（DOCK_L.pads × 3）", 构建器: "buildStation", 形状: "lathe", 位置: &[-20.0, 0.0, 30.0], 尺寸: None, 旋转: None, 材质: "dark", 剖面: Some("pad"), 段数: Some(18.0), 对称: false, 门: false, 航行灯: false },
    零件 { 源: "停机坪循环（DOCK_L.pads × 3）", 构建器: "buildStation", 形状: "cyl", 位置: &[-20.0, 1.0, 30.0], 尺寸: Some(&[17.0, 1.0]), 旋转: None, 材质: "glowC", 剖面: None, 段数: Some(18.0), 对称: false, 门: false, 航行灯: false },
    零件 { 源: "停机坪循环（DOCK_L.pads × 3）", 构建器: "buildStation", 形状: "box", 位置: &[-20.0, 1.0, 39.0], 尺寸: Some(&[2.0, 2.0, 1.0]), 旋转: None, 材质: "glowA", 剖面: None, 段数: None, 对称: false, 门: false, 航行灯: false },
    零件 { 源: "停机坪循环（DOCK_L.pads × 3）", 构建器: "buildStation", 形状: "lathe", 位置: &[20.0, 0.0, 30.0], 尺寸: None, 旋转: None, 材质: "dark", 剖面: Some("pad"), 段数: Some(18.0), 对称: false, 门: false, 航行灯: false },
    零件 { 源: "停机坪循环（DOCK_L.pads × 3）", 构建器: "buildStation", 形状: "cyl", 位置: &[20.0, 1.0, 30.0], 尺寸: Some(&[17.0, 1.0]), 旋转: None, 材质: "glowC", 剖面: None, 段数: Some(18.0), 对称: false, 门: false, 航行灯: false },
    零件 { 源: "停机坪循环（DOCK_L.pads × 3）", 构建器: "buildStation", 形状: "box", 位置: &[20.0, 1.0, 39.0], 尺寸: Some(&[2.0, 2.0, 1.0]), 旋转: None, 材质: "glowA", 剖面: None, 段数: None, 对称: false, 门: false, 航行灯: false },
    零件 { 源: "停机坪循环（DOCK_L.pads × 3）", 构建器: "buildStation", 形状: "lathe", 位置: &[-20.0, 0.0, 52.0], 尺寸: None, 旋转: None, 材质: "dark", 剖面: Some("pad"), 段数: Some(18.0), 对称: false, 门: false, 航行灯: false },
    零件 { 源: "停机坪循环（DOCK_L.pads × 3）", 构建器: "buildStation", 形状: "cyl", 位置: &[-20.0, 1.0, 52.0], 尺寸: Some(&[17.0, 1.0]), 旋转: None, 材质: "glowC", 剖面: None, 段数: Some(18.0), 对称: false, 门: false, 航行灯: false },
    零件 { 源: "停机坪循环（DOCK_L.pads × 3）", 构建器: "buildStation", 形状: "box", 位置: &[-20.0, 1.0, 61.0], 尺寸: Some(&[2.0, 2.0, 1.0]), 旋转: None, 材质: "glowA", 剖面: None, 段数: None, 对称: false, 门: false, 航行灯: false },
    零件 { 源: "停机坪循环（DOCK_L.pads × 3）", 构建器: "buildStation", 形状: "lathe", 位置: &[20.0, 0.0, 52.0], 尺寸: None, 旋转: None, 材质: "dark", 剖面: Some("pad"), 段数: Some(18.0), 对称: false, 门: false, 航行灯: false },
    零件 { 源: "停机坪循环（DOCK_L.pads × 3）", 构建器: "buildStation", 形状: "cyl", 位置: &[20.0, 1.0, 52.0], 尺寸: Some(&[17.0, 1.0]), 旋转: None, 材质: "glowC", 剖面: None, 段数: Some(18.0), 对称: false, 门: false, 航行灯: false },
    零件 { 源: "停机坪循环（DOCK_L.pads × 3）", 构建器: "buildStation", 形状: "box", 位置: &[20.0, 1.0, 61.0], 尺寸: Some(&[2.0, 2.0, 1.0]), 旋转: None, 材质: "glowA", 剖面: None, 段数: None, 对称: false, 门: false, 航行灯: false },
    零件 { 源: "引导灯循环（i < 4）", 构建器: "buildStation", 形状: "box", 位置: &[10.0, 8.0, 92.0], 尺寸: Some(&[2.0, 2.0, 2.0]), 旋转: None, 材质: "glowA", 剖面: None, 段数: None, 对称: true, 门: false, 航行灯: false },
    零件 { 源: "引导灯循环（i < 4）", 构建器: "buildStation", 形状: "box", 位置: &[10.0, 8.0, 106.0], 尺寸: Some(&[2.0, 2.0, 2.0]), 旋转: None, 材质: "glowA", 剖面: None, 段数: None, 对称: true, 门: false, 航行灯: false },
    零件 { 源: "引导灯循环（i < 4）", 构建器: "buildStation", 形状: "box", 位置: &[10.0, 8.0, 120.0], 尺寸: Some(&[2.0, 2.0, 2.0]), 旋转: None, 材质: "glowA", 剖面: None, 段数: None, 对称: true, 门: false, 航行灯: false },
    零件 { 源: "引导灯循环（i < 4）", 构建器: "buildStation", 形状: "box", 位置: &[10.0, 8.0, 134.0], 尺寸: Some(&[2.0, 2.0, 2.0]), 旋转: None, 材质: "glowA", 剖面: None, 段数: None, 对称: true, 门: false, 航行灯: false },
    零件 { 源: "其它构建器字面", 构建器: "buildVisitorShip", 形状: "box", 位置: &[0.0, 0.0, 0.0], 尺寸: Some(&[1.0, 1.0, 4.0]), 旋转: None, 材质: "hull", 剖面: None, 段数: None, 对称: false, 门: false, 航行灯: false },
    零件 { 源: "其它构建器字面", 构建器: "buildVisitorShip", 形状: "box", 位置: &[0.0, 0.0, -2.0], 尺寸: Some(&[1.0, 1.0, 1.0]), 旋转: None, 材质: "dark", 剖面: None, 段数: None, 对称: false, 门: false, 航行灯: false },
    零件 { 源: "其它构建器字面", 构建器: "buildVisitorShip", 形状: "box", 位置: &[0.0, 1.0, 0.0], 尺寸: Some(&[1.0, 1.0, 1.0]), 旋转: None, 材质: "glas", 剖面: None, 段数: None, 对称: false, 门: false, 航行灯: false },
    零件 { 源: "其它构建器字面", 构建器: "buildVisitorShip", 形状: "box", 位置: &[2.0, 0.0, 1.0], 尺寸: Some(&[3.0, 1.0, 2.0]), 旋转: Some(&[0.0, 0.35, 0.0]), 材质: "acc", 剖面: None, 段数: None, 对称: true, 门: false, 航行灯: false },
    零件 { 源: "其它构建器字面", 构建器: "buildVisitorShip", 形状: "box", 位置: &[1.0, 0.0, 2.0], 尺寸: Some(&[1.0, 1.0, 1.0]), 旋转: None, 材质: "glow", 剖面: None, 段数: None, 对称: true, 门: false, 航行灯: false },
    零件 { 源: "其它构建器字面", 构建器: "buildVisitorShip", 形状: "box", 位置: &[0.0, 0.0, -3.0], 尺寸: Some(&[2.0, 2.0, 2.0]), 旋转: None, 材质: "hull", 剖面: None, 段数: None, 对称: false, 门: false, 航行灯: false },
    零件 { 源: "其它构建器字面", 构建器: "buildVisitorShip", 形状: "box", 位置: &[0.0, 0.0, 0.0], 尺寸: Some(&[2.0, 2.0, 2.0]), 旋转: None, 材质: "acc", 剖面: None, 段数: None, 对称: false, 门: false, 航行灯: false },
    零件 { 源: "其它构建器字面", 构建器: "buildVisitorShip", 形状: "box", 位置: &[0.0, 0.0, 2.0], 尺寸: Some(&[2.0, 2.0, 2.0]), 旋转: None, 材质: "hull", 剖面: None, 段数: None, 对称: false, 门: false, 航行灯: false },
    零件 { 源: "其它构建器字面", 构建器: "buildVisitorShip", 形状: "box", 位置: &[0.0, 0.0, 4.0], 尺寸: Some(&[2.0, 2.0, 2.0]), 旋转: None, 材质: "acc", 剖面: None, 段数: None, 对称: false, 门: false, 航行灯: false },
    零件 { 源: "其它构建器字面", 构建器: "buildVisitorShip", 形状: "cyl", 位置: &[2.0, 0.0, 1.0], 尺寸: Some(&[1.0, 6.0]), 旋转: Some(&[1.5707963267948966, 0.0, 0.0]), 材质: "dark", 剖面: None, 段数: None, 对称: true, 门: false, 航行灯: false },
    零件 { 源: "其它构建器字面", 构建器: "buildVisitorShip", 形状: "box", 位置: &[0.0, 0.0, 6.0], 尺寸: Some(&[1.0, 1.0, 1.0]), 旋转: None, 材质: "glow", 剖面: None, 段数: None, 对称: false, 门: false, 航行灯: false },
    零件 { 源: "其它构建器字面", 构建器: "buildVisitorShip", 形状: "box", 位置: &[0.0, 0.0, 0.0], 尺寸: Some(&[2.0, 1.0, 4.0]), 旋转: None, 材质: "hull", 剖面: None, 段数: None, 对称: false, 门: false, 航行灯: false },
    零件 { 源: "其它构建器字面", 构建器: "buildVisitorShip", 形状: "box", 位置: &[0.0, 1.0, 1.0], 尺寸: Some(&[1.0, 2.0, 2.0]), 旋转: None, 材质: "acc", 剖面: None, 段数: None, 对称: false, 门: false, 航行灯: false },
    零件 { 源: "其它构建器字面", 构建器: "buildVisitorShip", 形状: "box", 位置: &[0.0, 1.0, -1.0], 尺寸: Some(&[1.0, 1.0, 1.0]), 旋转: None, 材质: "glas", 剖面: None, 段数: None, 对称: false, 门: false, 航行灯: false },
    零件 { 源: "其它构建器字面", 构建器: "buildVisitorShip", 形状: "box", 位置: &[2.0, 0.0, 0.0], 尺寸: Some(&[1.0, 1.0, 2.0]), 旋转: None, 材质: "acc", 剖面: None, 段数: None, 对称: true, 门: false, 航行灯: false },
    零件 { 源: "其它构建器字面", 构建器: "buildVisitorShip", 形状: "box", 位置: &[1.0, 0.0, 2.0], 尺寸: Some(&[1.0, 1.0, 1.0]), 旋转: None, 材质: "glow", 剖面: None, 段数: None, 对称: true, 门: false, 航行灯: false },
];

pub static 车削剖面表: &[车削剖面] = &[
    车削剖面 { 名: "tower", 源键: "LATHE_PROFILES.tower", 点: &[[0.0, -64.0], [26.0, -58.0], [38.0, -32.0], [44.0, -2.0], [44.0, 26.0], [32.0, 50.0], [16.0, 64.0], [0.0, 70.0]] },
    车削剖面 { 名: "pad", 源键: "LATHE_PROFILES.pad", 点: &[[0.0, 0.0], [7.0, 0.0], [8.0, 1.0], [8.0, 2.0], [6.0, 2.0], [0.0, 2.0]] },
    车削剖面 { 名: "dish", 源键: "LATHE_PROFILES.dish", 点: &[[0.0, 0.0], [3.0, 1.0], [9.0, 4.0], [10.0, 6.0], [0.0, 5.0]] },
    车削剖面 { 名: "ring", 源键: "LATHE_PROFILES.ring", 点: &[[66.0, 0.0], [70.0, -4.0], [74.0, 0.0], [70.0, 4.0], [66.0, 0.0]] },
    车削剖面 { 名: "tank", 源键: "LATHE_PROFILES.tank", 点: &[[0.0, -8.0], [5.0, -7.0], [6.0, -3.0], [6.0, 3.0], [5.0, 7.0], [0.0, 8.0]] },
];
