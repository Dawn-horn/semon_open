//! `M5` 的**计算逻辑**库模块（判据面 `docs/design/渲染自研-判据面与里程碑.md` 的 `§11.1`~`§11.4`）。
//!
//! ★ **波次 13 续做新队 `t15`（② Bevy 移植 · 步骤 B1）**：本模块由探针 `examples/w9t2_m5_probe.rs`
//! **迁入** —— 迁入内容 = **计算逻辑**（属性规范化字节串 ∕ 摘要 ∕ 资产库回读 ∕ 一轮 ∕ 判定 `I`/`II`/`III`
//! ∕ 臂注入），**逐字搬运**（`P-15`：函数名 ∕ 判定词 ∕ 打印行**一字未改**；出处 = 
//! `.w13-m5port-preimage/w9t2_m5_probe-开工副本.rs`，其 `SHA256` = `C81C6508DD6004EB30D62A0295F6D4275D30EEF4587F3264C26F262E48B31B39`）。
//! ★ **边界（机器可检）**：本模块**不含** `App::run()` ∕ `winit` 窗口 ∕ `std::process::exit()` ∕
//! `WindowPlugin` ∕ `ExitCondition` ∕ `RawHandleWrapper` —— 那些**留在**探针（判据面 `§11.5` 位置控制）。
//! ★ 探针改为**调库**：`semon::render::m5::{跑一轮, 判定, 一轮, 预注册规模, 摘要项名, 期望E1..E7}`。

use std::time::Instant;

// ★ 实测（`P-18` 不粉饰）：`VertexAttributeValues` 与 `Indices` **不在** `bevy::prelude` 里
//   （`src/render/m1.rs` 同样显式导入）⇒ 必须自 `bevy::mesh` 显式引。
use bevy::mesh::{Indices, Mesh, VertexAttributeValues};
use bevy::prelude::*;
use sha2::{Digest, Sha256};

use crate::render::m1;
use crate::world::extract::dual提取;
use crate::world_bevy::{世界变换, 转换};

/// 判定面规模**预注册**（判据面 `§11.2`：= 属性摘要 `3` ＋ 提取报告整数 `4`）
pub const 预注册规模: usize = 7;
/// 摘要项名（与判据面 `§2.1` 的 `M1` 行 ∕ `§3.2` 判据 `B` 逐字一致，`P-15` 不另立第二套）
pub const 摘要项名: [&str; 预注册规模] = [
    "位置摘要",
    "法向摘要",
    "索引摘要",
    "三角数",
    "顶点数",
    "开放边",
    "非流形棱",
];

/// ★ 波次 13 `t2`：判据 `III` 的**两个名清单**（判据面 `§11.1` 现役字面）。
/// 口径（`P-19`）：**项名**（不是项值）；★ 空集合**逐字**返 `（无）`（**不得**返空串 ⇒ 空串会被读成"漏印"）。
/// ★ **自足性**：输入是 `(预注册名, 实际名)` 两个切片 ⇒ 即使预注册名数组 ∕ 实际名集合被改，本函数仍**照实**求差
/// （`P-24`：判据必须能**真红**，不得依赖"上游一定是对的"）。
fn 名清单(预注册名: &[&str], 实际名: &[String]) -> (Vec<String>, Vec<String>) {
    let 失项: Vec<String> = 预注册名
        .iter()
        .filter(|n| !实际名.iter().any(|m| m == *n))
        .map(|n| (*n).to_string())
        .collect();
    let 多出: Vec<String> = 实际名
        .iter()
        .filter(|m| !预注册名.iter().any(|n| n == &m.as_str()))
        .cloned()
        .collect();
    (失项, 多出)
}
/// 格式标记的**常量**基线（判据面 `§3.4`；★ 常量 ∕ **非运行态字段**）
pub const 格式标记: &str = "W6-M1-ATTR/v1";
/// 判据面 `§3.4` 登记的端到端已知值向量 `E1`~`E7`（来源 = `t2`，等级 = **可复现**）
/// ★ 本文件**自写**字节串构造后与之比对 ⇒ 对 `§3.4` 的那一步是**独立重写级**对账。
pub const 期望E1位置摘要: &str = "3e4f51d0b6b84158059adce25017965b1f9b8fe36a1a2fa2bad6a6589386ad7e";
pub const 期望E2法向摘要: &str = "9b66eb0ff00228d33e81057bae50753d007176859fcc94d4af4250368cf41e3f";
pub const 期望E3索引摘要: &str = "0f9b9ba0824278fff6fd9526c6565a7a74d3327ba059626b193f2c9415731f9b";
pub const 期望E4三角数: &str = "1308";
pub const 期望E5顶点数: &str = "656";
pub const 期望E6开放边: &str = "0";
pub const 期望E7非流形棱: &str = "0";

// ═════════════════════ 属性规范化字节串（判据面 `§3.4` 的**自写**实现） ═════════════════════

fn 十六进制(字节: &[u8]) -> String {
    let mut 串 = String::with_capacity(字节.len() * 2);
    for b in 字节 {
        串.push_str(&format!("{b:02x}"));
    }
    串
}

fn 摘要(字节串: &[u8]) -> String {
    十六进制(&Sha256::digest(字节串))
}

/// 定长头部：`format!("{}\n{}\n{}\n", 格式标记, 属性名, 元素数)`（★ 含**尾部** `\n`）
fn 头部(标记: &str, 名: &str, 元素数: usize) -> Vec<u8> {
    format!("{标记}\n{名}\n{元素数}\n").into_bytes()
}

/// `f32×3` 属性：逐元素、分量顺序 `[0],[1],[2]`，各写 `f32::to_bits()` 的**小端** `4` 字节
fn 三f32字节串(标记: &str, 名: &str, 值: &[[f32; 3]]) -> Vec<u8> {
    let mut 出 = 头部(标记, 名, 值.len());
    出.reserve(值.len() * 12);
    for v in 值 {
        for k in 0..3 {
            出.extend_from_slice(&v[k].to_bits().to_le_bytes());
        }
    }
    出
}

/// `u32` 索引：逐元素小端 `4` 字节；★ **不按三元组分组** —— 顺序 = 核的面顺序**展平**
fn 索引字节串(标记: &str, 值: &[u32]) -> Vec<u8> {
    let mut 出 = 头部(标记, "INDICES", 值.len());
    出.reserve(值.len() * 4);
    for v in 值 {
        出.extend_from_slice(&v.to_le_bytes());
    }
    出
}

// ═════════════════════ 回读（一律走 `try_*` 系列，判据面 `§1.6` 调用侧 ②） ═════════════════════

fn 读位置(mesh: &Mesh) -> Result<Vec<[f32; 3]>, String> {
    match mesh.try_attribute(Mesh::ATTRIBUTE_POSITION) {
        Ok(VertexAttributeValues::Float32x3(v)) => Ok(v.clone()),
        Ok(_) => Err("`ATTRIBUTE_POSITION` 取到了但不是 `Float32x3`".to_string()),
        Err(e) => Err(format!("`Mesh` 取不到 `ATTRIBUTE_POSITION`（{e:?}）")),
    }
}

fn 读法向(mesh: &Mesh) -> Result<Vec<[f32; 3]>, String> {
    match mesh.try_attribute(Mesh::ATTRIBUTE_NORMAL) {
        Ok(VertexAttributeValues::Float32x3(v)) => Ok(v.clone()),
        Ok(_) => Err("`ATTRIBUTE_NORMAL` 取到了但不是 `Float32x3`".to_string()),
        Err(e) => Err(format!("`Mesh` 取不到 `ATTRIBUTE_NORMAL`（{e:?}）")),
    }
}

fn 读索引(mesh: &Mesh) -> Result<Vec<u32>, String> {
    match mesh.try_indices() {
        Ok(Indices::U32(v)) => Ok(v.clone()),
        Ok(Indices::U16(v)) => Ok(v.iter().map(|x| *x as u32).collect()),
        Err(e) => Err(format!("`Mesh` 取不到索引（{e:?}）")),
    }
}

// ═════════════════════ 一轮 ═════════════════════

pub struct 一轮 {
    pub 项: Vec<(String, String)>,
    pub 起ns: u128,
    pub 止ns: u128,
}

/// **跑一轮**（判据面 `§11.1`）：两轮**各自独立**跑 `dual提取` ∕ `转换` ∕ 入 `Assets<Mesh>`。
#[allow(clippy::too_many_arguments)]
pub fn 跑一轮(
    轮次: u8,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    commands: &mut Commands,
    基: Instant,
    用时刻标记: bool,
    注入帧差: bool,
    冻结: bool,
    轮1时刻: Option<(u128, u128)>,
) -> Result<一轮, String> {
    let mut 起ns = 基.elapsed().as_nanos();
    // ① 场（与判据面 `§2.1` 的 `M1` 行「输入形态」列**同 `(P, W)`**；入口 = `render::m1`）
    let 场数据 = m1::场();
    // ② 提取（交付基线 = dual）
    let (核网格, 报告) = dual提取(&场数据, &m1::参数());
    // ③ 适配：核网格 → 引擎 `Mesh`
    let mesh = 转换(&核网格, &世界变换::default())
        .map_err(|e| format!("`转换` 返回 `Err({e})`（判据面 `§11.4`：**不算 `pass`**）"))?;
    // ④ 入资产库（**引擎侧对象**），并挂成可见 3D 实体
    let 句柄 = meshes.add(mesh);
    let 回读 = meshes
        .get(&句柄)
        .ok_or_else(|| "资产库回读失败（`Assets<Mesh>::get` 返回 `None`）".to_string())?;
    let mut 位置 = 读位置(回读)?;
    let 法向 = 读法向(回读)?;
    let 索引 = 读索引(回读)?;
    commands.spawn((
        Mesh3d(句柄),
        MeshMaterial3d(materials.add(StandardMaterial::default())),
        Transform::default(),
    ));

    // ── 臂 `A2`：注入一帧差异（★ 只改**本轮回读副本**的第一个顶点，**不动**资产库里的网格） ──
    if 注入帧差 && 轮次 == 2 {
        if let Some(v) = 位置.first_mut() {
            v[0] += 1e-3;
        }
        println!(
            "  [A2 注入一帧差异] 第 `2` 轮**回读之后**首个顶点 `x += 1e-3` 格 ⇒ 实读首顶点 = {:?}（★ 资产库里的网格未动）",
            位置.first()
        );
    }

    let mut 止ns = 基.elapsed().as_nanos();
    // ── 臂 `A3`：冻结时钟（两轮取**同一**读数） ──
    if 冻结 && 轮次 == 2 {
        if let Some((a, b)) = 轮1时刻 {
            println!("  [A3 冻结时钟] 第 `2` 轮时刻**强置**为轮1的时刻（起 {a} ns ∕ 止 {b} ns）⇒ 判据 `II` 必红");
            起ns = a;
            止ns = b;
        }
    }

    // ── 臂 `A1`：运行态字段注入（格式标记后附**该轮时刻**） ──
    let 标记 = if 用时刻标记 {
        format!("{格式标记}|t={起ns}")
    } else {
        格式标记.to_string()
    };
    if 用时刻标记 {
        println!("  [A1 注入运行态字段] 本题格式标记（本应恒为常量）= 「{标记}」");
    }

    let 项 = vec![
        (
            摘要项名[0].to_string(),
            摘要(&三f32字节串(&标记, "POSITION", &位置)),
        ),
        (
            摘要项名[1].to_string(),
            摘要(&三f32字节串(&标记, "NORMAL", &法向)),
        ),
        (摘要项名[2].to_string(), 摘要(&索引字节串(&标记, &索引))),
        (摘要项名[3].to_string(), 报告.三角数.to_string()),
        (摘要项名[4].to_string(), 报告.顶点数.to_string()),
        (摘要项名[5].to_string(), 报告.开放边.to_string()),
        (摘要项名[6].to_string(), 报告.非流形棱.to_string()),
    ];

    // ★ 波次 12 `t5`（在册⑥）`M5` 补臂：**规模缺项**（`scale-drop` ∕ `scale-drop-all`）。
    //   ★ 上面 `7` 项构造 ∕ `M5` 判定式（`判定()`）**一字未动**；★ 丢弃**只**在本臂发生（既有四臂 `缺点数 = 0` ⇒ `项` 原样）。
    //   ★ 丢弃**发生在本行之后**（下方各打印与 `判定` 一律按**真实规模**读数）⇒ 无第二套口径。
    let 项 = match 臂缺点数() {
        0 => 项,
        缺点 => {
            let 保留 = 项.len().saturating_sub(缺点);
            let 取后缀 = 臂丢弃取后缀();       // ★ 波次 13 `t2`：默认（既有形态）取**前缀** ⇒ 丢**末**项
            println!(
                "  [臂·scale-drop] 追加臂（在册⑥）：项构造后**丢弃{} {缺点} 项** ⇒ 本轮规模 {} → {保留}（★ 判据 `III` 应**响亮失败**）",
                if 取后缀 { "首" } else { "末" },
                项.len()
            );
            if 取后缀 {
                项.into_iter().skip(缺点).collect()      // 丢**首**项（本单判别力对照专用）
            } else {
                项.into_iter().take(保留).collect()      // 丢**末**项（既有 `scale-drop` 形态，逐字等价）
            }
        }
    };

    println!(
        "  [轮{}] 起 = {} ns｜止 = {} ns｜规模 = {}/{}｜采样面：位置 {} ∕ 法向 {} ∕ 索引 {}（口径 = 元素数；观察面）",
        轮次,
        起ns,
        止ns,
        项.len(),
        预注册规模,
        位置.len(),
        法向.len(),
        索引.len()
    );
    println!("  [核报告] 三角数 = {}｜顶点数 = {}｜开放边 = {}｜非流形棱 = {}（口径 = 提取报告同名字段）", 报告.三角数, 报告.顶点数, 报告.开放边, 报告.非流形棱);

    Ok(一轮 { 项, 起ns, 止ns })
}

/// ★ 波次 12 `t5`（在册⑥）`M5` **补臂**：新增臂 `scale-drop`（丢末 `1` 项）∕ `scale-drop-all`（丢全部 `7` 项）
/// 的**缺项数**（口径 = 从构造好的 `7` 项里**丢弃**的项数；`0` = 既有四臂 ⇒ 行为**一字未动**）。
/// ★ 本函数是**纯新增**：不改 `M5` 判定式（`判定()`），也不改既有臂的注入逻辑。
/// ★ **波次 13 `t2`**：追加 `scale-drop-first`（丢**首** `1` 项）—— 只为本单的**判别力对照**构造（见
/// `.w13-t2-preimage/README.md`）：把**被丢弃的项换一项**（末项 → 首项）⇒ 失项名清单**必须随之改变**
/// （`位置摘要` ≠ `非流形棱`），用以证明新判据**非恒真**（`P-24`）。★ 三臂**同为** `1`／`7`／`1` 的"缺项"形态，
/// 不引入第二套判定式（判定式只有 `判定()` 一处）。
fn 臂缺点数() -> usize {
    match std::env::var("W9T2_M5_ARM").unwrap_or_default().as_str() {
        "scale-drop" => 1,
        "scale-drop-first" => 1,
        "scale-drop-all" => 预注册规模,
        _ => 0,
    }
}

/// ★ 波次 13 `t2`：**丢弃哪若干项**（口径 = 保序取前缀）。★ 与 `臂缺点数()` **同源**（只此一处决定丢弃面），
/// 默认（既有臂 ＋ `scale-drop`）＝ 取**前缀 `7 − 缺点数`** ⇒ `scale-drop` 丢的是**末项**（`非流形棱`），
/// 与波次 12 `t5` 的既有形态**逐字等价**；只有 `scale-drop-first` 改为**取后缀** ⇒ 丢的是**首项**（`位置摘要`）。
fn 臂丢弃取后缀() -> bool {
    std::env::var("W9T2_M5_ARM").unwrap_or_default().as_str() == "scale-drop-first"
}

// ═════════════════════ 判定（判据面 `§11.1` 的判据 `I`／`II`／`III`） ═════════════════════

/// 返回 `(判定词, 退出码)`；★ 判定词**只给实测原词**。
pub fn 判定(轮1: &一轮, 轮2: &一轮, 臂: &str) -> (String, i32) {
    let 规模 = 轮1.项.len();
    println!(
        "  [M5-III 判定面规模] 实测 = {规模}（预注册 {预注册规模}）｜口径 = **被逐位比较的摘要项数**（属性摘要 `3` ＋ 提取报告整数 `4`）"
    );
    if 规模 != 预注册规模 {
        // ★ 波次 13 `t2`（承波次 12 `t5` 的 `F-2` finding）：**判定式本体改写** —— 规模 ≠ 预注册时
        //   **必须真点名**（判据面 `§11.1` 判据 `III` 的现役字面：失项名清单 ＋ 多出项名清单 ＋ 两条名清单）。
        //   ★ 旧形态（**当时值**，只印标签「点名消失 ∕ 多出项」、**无名清单**）**已不满足**现役字面。
        //   ★ 口径（`P-19`）：三条清单的**计数对象 = 项名**（不是项值）；★ 空集合逐字印 `（无）`（不得空行）。
        //   ★ 集合构造：`实际名` 取**实测** `项` 的**名字**（**不是**下标）⇒ 换丢弃项时清单随之改变（非恒真）。
        let 实际名: Vec<String> = 轮1.项.iter().map(|(n, _)| n.clone()).collect();
        let (失项名, 多出项名) = 名清单(&摘要项名, &实际名);
        let 列举 = |v: &[String]| -> String {
            if v.is_empty() { "（无）".to_string() } else { v.join("、") }
        };
        println!(
            "  [M5-III 失项名清单] {}/{} 名：{}（口径 = **项名**；= 预注册 {} 名 ∖ 实际名集合）",
            失项名.len(),
            预注册规模,
            列举(&失项名),
            预注册规模
        );
        println!(
            "  [M5-III 多出项名清单] {} 名：{}（口径 = **项名**；= 实际名集合 ∖ 预注册 {} 名）",
            多出项名.len(),
            列举(&多出项名),
            预注册规模
        );
        println!(
            "  [M5-III 名清单·逐名对账] 预注册（{}）= [{}]｜实际（{}）= [{}]",
            预注册规模,
            摘要项名.join("、"),
            实际名.len(),
            列举(&实际名)
        );
        let 词 = if 多出项名.is_empty() {
            format!(
                "不可判(判定面规模 {规模} ≠ 预注册 {预注册规模}：失项名清单 = {})",
                列举(&失项名)
            )
        } else {
            format!(
                "不可判(判定面规模 {规模} ≠ 预注册 {预注册规模}：失项名清单 = {}；多出项名清单 = {})",
                列举(&失项名),
                列举(&多出项名)
            )
        };
        println!("  [M5-III] ★ 响亮失败：{词}");
        return (词, 2);
    }

    let mut 不同: Vec<String> = Vec::new();
    for k in 0..规模 {
        let 名 = &轮1.项[k].0;
        let v1 = &轮1.项[k].1;
        let v2 = 轮2
            .项
            .iter()
            .find(|(n, _)| n == 名)
            .map(|(_, v)| v.clone())
            .unwrap_or_else(|| "<缺项>".to_string());
        let 同 = *v1 == v2;
        println!("    {名}: 轮1 = {v1}｜轮2 = {v2}｜{}", if 同 { "相同" } else { "★不同" });
        if !同 {
            不同.push(名.clone());
        }
    }

    // 判据 `II`：两轮时刻**必须不同**（起点与终点都不同）
    let 时刻不同 = 轮1.起ns != 轮2.起ns && 轮1.止ns != 轮2.止ns;
    println!(
        "  [M5-II 判别力前提] 轮1 起 = {} ns ∕ 止 = {} ns｜轮2 起 = {} ns ∕ 止 = {} ns ⇒ 时刻不同 = {}",
        轮1.起ns, 轮1.止ns, 轮2.起ns, 轮2.止ns, 时刻不同
    );
    if !时刻不同 {
        println!("  [M5-II] ★ 两轮落在**同一时刻读数** ⇒ 判据恒真、无判别力 ⇒ **响亮失败**（`§1.5` 的 `G-2` 前提）");
    }

    // 判据 `I` 的条数读数（口径 = 相同项数 ∕ 判定面规模；★ 命中 > 0 必须报）
    println!(
        "  [M5-I 成对逐位相同] 相同 = {}/{}｜不同 = {}｜清单 = {}",
        规模 - 不同.len(),
        规模,
        不同.len(),
        if 不同.is_empty() {
            "（无）".to_string()
        } else {
            不同.join("、")
        }
    );

    let 绿成立 = 不同.is_empty() && 时刻不同;
    let 绿词 = if 绿成立 {
        format!("两轮逐位相同({规模}/{规模})")
    } else if !不同.is_empty() {
        format!("红在：{}", 不同.join("、"))
    } else {
        "红在：两轮时刻（判据 `II`）".to_string()
    };

    // ── 臂判定（判据面 `§11.3` 的预注册期望；★ 逐字报「红在哪一项」） ──
    match 臂 {
        "control" => {
            if 绿成立 {
                println!("  [臂·control 控制臂] 必绿 ⇒ **成立**：{绿词}");
                (绿词, 0)
            } else {
                println!("  [臂·control 控制臂] ★ **对照失败**（控制臂未绿）：{绿词}");
                (绿词, 1)
            }
        }
        "runtime-field" => {
            let 预期 = ["位置摘要", "法向摘要", "索引摘要"];
            let 成立 = 时刻不同
                && 不同.len() == 预期.len()
                && 预期.iter().all(|n| 不同.iter().any(|d| d == n));
            println!(
                "  [臂·runtime-field(`A1`)] 预期红在 `位置摘要` ∧ `法向摘要` ∧ `索引摘要`（`3` 项）⇒ 实测 {}｜对照{}",
                不同.len(),
                if 成立 { "**成立**" } else { "★ **失败**" }
            );
            (format!("红在：{}", if 不同.is_empty() { "（无）".to_string() } else { 不同.join("、") }), if 成立 { 0 } else { 2 })
        }
        "frame-delta" => {
            let 成立 = 时刻不同 && 不同.len() == 1 && 不同[0] == "位置摘要";
            println!(
                "  [臂·frame-delta(`A2`)] 预期红在 `位置摘要`（`1` 项）且其余 `6` 项不变 ⇒ 实测 {}｜对照{}",
                不同.len(),
                if 成立 { "**成立**" } else { "★ **失败**" }
            );
            (format!("红在：{}", if 不同.is_empty() { "（无）".to_string() } else { 不同.join("、") }), if 成立 { 0 } else { 2 })
        }
        "frozen-clock" => {
            let 成立 = 不同.is_empty() && !时刻不同;
            println!(
                "  [臂·frozen-clock(`A3`)] 预期：`7` 项摘要仍相同 ∧ 「两轮时刻必须不同」红 ⇒ 实测 不同 = {}｜时刻不同 = {时刻不同}｜对照{}",
                不同.len(),
                if 成立 { "**成立**" } else { "★ **失败**" }
            );
            ("红在：两轮时刻（判据 `II`）".to_string(), if 成立 { 0 } else { 2 })
        }
        _ => ("不可判(未知臂)".to_string(), 2),
    }
}
