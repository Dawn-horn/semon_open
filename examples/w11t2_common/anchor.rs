//! 判据面锚**自印**（**共享模块**；单一实现点，`P-15`）
//!
//! 归属：`t2`（波次 11 ·「在册出口 ④⑤ 落地」单）。★ **本文件不是探针**（无 `main`）：
//! 它是 `examples/w9t2_m5_probe.rs`（判据面 `§11` 的 `M5` 探针）与
//! `examples/w11t2_v1v2_probe.rs`（判据面 `§12` 的 `V-1` ∕ `V-2` 探针）**共用的判据面锚读取器**；
//! ★ 置于 `examples/w11t2_common/` 子目录 ⇒ Cargo **只**把 `examples/*.rs` 当探针目标，
//! 本文件**不被**当独立探针构建（也无 `main`）。
//!
//! ## 它解决什么（**在册队列 ⑤ = `F-3`**）
//! `F-3` 的出口逐字 = 「让探针**运行时自印判据面现役锚**（运行时算 `SHA256`）以取得**可复算**的
//! 先后关系」⇒ 本模块把「判据面锚」从**人抄的转述**变成**探针 `stdout` 上的一行**：
//! 路径 ＋ `SHA256` ＋ 字节 ＋ **读数时刻** ＋ 行数（段数）＋ 机器可读块**键命中数** ＋ 节**命中行数**。
//! ⇒ 第三方**可复算**：① 复跑同一命令 ⇒ 同一锚（文件未变时）；② 用
//! `Get-FileHash <路径> -Algorithm SHA256` ＋ `(Get-Item <路径>).Length` 与 stdout 逐位比对；
//! ③ 锚里含**预注册块**（判据面 `§12.1`）⇒ 「**判据文本先于读数**」在该锚上**可复算**。
//!
//! ## 口径（`P-19`：一切计数都给计数对象）
//! * `摘要` = `SHA256(文件字节)`（口径 = **整份文件字节**）。
//! * `行数` = 以 `\n` 切分的**段数**（口径 = **段数**；与「命中行数」**不是**同一个量）。
//! * `键命中数` = 调用方给出的键清单里、在文本中以 `KEY = VALUE` 形态出现的键的**条数**
//!   （口径 = **条数**；按**键**去重，同一键多行只计一次）。
//! * `节命中行数` = 以 `##` 开头且**含**给定节标记的行数（口径 = **命中行数**）。
//! * `读数时刻` = **本机时钟** `SystemTime` 的 UTC 秒（`P-20` 的口径）—— ★ 它**只进 `stdout`**、
//!   **不进**任何摘要（判据面 `§11.1` 的「运行态字段禁令」：产物不得内嵌运行态字段）。
//!
//! ## 判别力（★ 不得静默放行）
//! 取不到判据面（路径不存在 ∕ 不可读）⇒ **返回 `Err`**，调用方**必须响亮失败**（`P-24④`）。
//! ★ 探针侧的可失败对照臂 `anchor-missing`（判据面 `§12.3` 的 `A5`）实测这条路径。

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use sha2::{Digest, Sha256};

/// 判据面（`§4` ∕ `§11` ∕ `§12` 的载体）相对**仓根**的路径 —— ★ 本常量是**单一登记处**。
pub const 判据面相对路径: &str = "docs/design/渲染自研-判据面与里程碑.md";

/// 仓根（`CARGO_MANIFEST_DIR` ⇒ **与工作目录无关**，可复算）。
pub fn 仓根() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// 十六进制小写（口径 = 逐字节 `{b:02x}`）。
pub fn 十六进制(字节: &[u8]) -> String {
    let mut 串 = String::with_capacity(字节.len() * 2);
    for b in 字节 {
        串.push_str(&format!("{b:02x}"));
    }
    串
}

/// 判据面锚的**读数**（★ 每一个量都带口径，见模块文档）。
#[derive(Clone, Debug)]
pub struct 锚读数 {
    /// 显示用路径（仓根相对）
    pub 路径: String,
    /// `SHA256(整份文件字节)`
    pub 摘要: String,
    /// 字节数（口径 = 整份文件字节数）
    pub 字节: usize,
    /// 行数（口径 = 以 `\n` 切分的**段数**）
    pub 行数: usize,
    /// 读数时刻（UTC 秒；★ 只进 stdout）
    pub 读数时刻: String,
    /// 机器可读块**键命中数**（口径 = 条数）
    pub 键命中数: usize,
    /// 键清单条数（口径 = 条数；与上一项同现 ⇒ 可判「命中 > 0」）
    pub 键总数: usize,
    /// 节**命中行数**（口径 = 命中行数）
    pub 节命中行数: usize,
    /// 节标记（原样回显）
    pub 节标记: String,
}

/// 读取**仓内**某相对路径的全部字节（只读）；取不到 ⇒ `Err`（★ 调用方必须响亮失败）。
pub fn 读文件(相对路径: &str) -> Result<Vec<u8>, String> {
    let 绝对 = 仓根().join(相对路径.replace('/', std::path::MAIN_SEPARATOR_STR));
    std::fs::read(&绝对).map_err(|e| format!("读不到 `{相对路径}`（{e}）⇒ 不可判"))
}

/// 对**任意字节**算锚（供 `anchor-mutate` 臂在内存副本上复用同一条口径）。
pub fn 锚(
    显示路径: &str,
    字节: &[u8],
    键清单: &[&str],
    节标记: &str,
) -> 锚读数 {
    let 文本 = String::from_utf8_lossy(字节);
    let mut 命中 = 0usize;
    for 键 in 键清单 {
        let 有 = 文本.lines().any(|行| {
            let 行 = 行.trim();
            行
                .strip_prefix(键)
                .map(|余| 余.trim_start().starts_with('='))
                .unwrap_or(false)
        });
        if 有 {
            命中 += 1;
        }
    }
    let 节命中行数 = 文本
        .lines()
        .filter(|行| 行.starts_with("##") && 行.contains(节标记))
        .count();
    锚读数 {
        路径: 显示路径.to_string(),
        摘要: 十六进制(&Sha256::digest(字节)),
        字节: 字节.len(),
        行数: 文本.split('\n').count(),
        读数时刻: utc秒(),
        键命中数: 命中,
        键总数: 键清单.len(),
        节命中行数,
        节标记: 节标记.to_string(),
    }
}

/// 读**仓内**相对路径并算锚（★ 单一入口：`读文件` ＋ `锚`）。
pub fn 锚_文件(
    相对路径: &str,
    键清单: &[&str],
    节标记: &str,
) -> Result<锚读数, String> {
    let 字节 = 读文件(相对路径)?;
    Ok(锚(相对路径, &字节, 键清单, 节标记))
}

/// 秒级 UTC 时刻串（口径 = `SystemTime` 的 UNIX 秒；★ 只进 stdout）。
pub fn utc秒() -> String {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => format!("unix={}s", d.as_secs()),
        Err(e) => format!("unix=<负偏移 {e}>"),
    }
}

/// 打印一个锚读数（★ 统一体例；`M5` 探针与 `V-1` ∕ `V-2` 探针**共用**）。
pub fn 打印(标记: &str, 读: &锚读数) {
    println!(
        "  [判据面锚·{标记}] 路径 = {}｜SHA256 = {}｜字节 = {}｜行数（口径 = 段数）= {}｜读数时刻(UTC) = {}",
        读.路径, 读.摘要, 读.字节, 读.行数, 读.读数时刻
    );
    println!(
        "  [判据面锚·{标记}] 机器可读块键命中数 = {}/{}（口径 = **条数**，按键去重）｜节命中行数（`{}`，口径 = **命中行数**）= {}",
        读.键命中数, 读.键总数, 读.节标记, 读.节命中行数
    );
    println!(
        "  [判据面锚·{标记}] ★ 可复算法：`Get-FileHash {} -Algorithm SHA256` ＋ `(Get-Item {}).Length` 与上行**逐位**比对（本锚**不含**任何运行态字段的摘要）",
        读.路径, 读.路径
    );
}

/// 便捷入口：读**仓内**相对路径并打印（取不到 ⇒ 打印**响亮失败**行并返回 `Err`）。
pub fn 打印文件锚(标记: &str, 相对路径: &str, 键清单: &[&str], 节标记: &str) -> Result<锚读数, String> {
    match 锚_文件(相对路径, 键清单, 节标记) {
        Ok(读) => {
            打印(标记, &读);
            Ok(读)
        }
        Err(e) => {
            println!("  [判据面锚·{标记}] ★ **响亮失败**（`P-24④`：取不到目标不得静默放行）：{e}");
            Err(e)
        }
    }
}

/// 对**内存副本**做一次「翻一位」变异（供 `anchor-mutate` 臂；★ **不写盘**）。
pub fn 翻一位(字节: &[u8]) -> Result<Vec<u8>, String> {
    if 字节.is_empty() {
        return Err("空文件无法变异（判定面规模 = 0）".to_string());
    }
    let mut 变异 = 字节.to_vec();
    let 位 = 变异.len() / 2;
    变异[位] ^= 0x01;
    Ok(变异)
}

/// 判据面 `§12.1` 机器可读块的键清单（**探针与对照臂共用**；★ 单一登记处）。
pub const 判据面键: [&str; 25] = [
    "V1_TABLE_ITEMS",
    "V1_DAYTIME_SAMPLES",
    "V1_RADII",
    "V1_DAY_LEN",
    "V1_ATMO_RADIUS",
    "V1_SKY_SMOOTHSTEP_LO",
    "V1_SKY_SMOOTHSTEP_HI",
    "V1_CURVE_COEFF",
    "V1_CURVE_PIVOT",
    "V1_CURVE_RADIUS",
    "V1_SKY_HORIZON_EXP",
    "V1_SKY_MIE_EXP",
    "V1_SKY_MIE_GAIN",
    "V1_SKY_TWILIGHT_GAIN",
    "V2_WINDOW",
    "V2_HREF_DELTA",
    "V2_CLIFF_X",
    "V2_VALLEY",
    "V2_PLATEAU",
    "V2_TRANSITION_W",
    "V2_BAND_SET",
    "V2_BAND_COLOR_1",
    "V2_BAND_COLOR_2",
    "V2_BAND_COLOR_4",
    "V2_BAND_COLOR_5",
];

/// 判据面 `§12` 的节标记（口径 = 含该串的 `##` 行**命中行数**）。
pub const 判据面节标记: &str = "## §12";

/// 探针自身源文件的仓根相对路径（口径 = `file!()`；供 `F-3` 的「报**改后探针**的现役锚」）。
pub fn 源文件锚(file_macro: &str) -> Result<锚读数, String> {
    let 规范 = Path::new(file_macro)
        .to_string_lossy()
        .replace('\\', "/");
    锚_文件(&规范, &[], "")
}
