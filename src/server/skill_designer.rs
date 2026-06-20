//! 技巧自动设计器
//!
//! 基于 SPI 评分引擎，自动遍历参数空间生成候选技巧，
//! 按目标评级筛选并输出 SQL INSERT 语句。
//!
//! # 使用示例
//! ```
//! use crate::server::skill_designer::{自动设计, 设计约束, 创建默认效果池};
//! use crate::server::skill_rating::{Spi配置, 技巧评级};
//!
//! let 约束 = 设计约束 {
//!     目标评级范围: (技巧评级::B, 技巧评级::A),
//!     效果池: 创建默认效果池(),
//!     最大效果数: 2,
//!     输出数量: 20,
//!     配置: Spi配置::default(),
//!     ..Default::default()
//! };
//! let 结果 = 自动设计(&约束);
//! for r in &结果 {
//!     println!("[{}] SPI={:.1}\n{}", r.评级中文名(), r.spi.spi, r.sql);
//! }
//! ```

use crate::common::types::{技巧, 技巧类型, 精准度, 属相, 作用, 效果引用};
use crate::server::skill_rating::{评估技巧_快速, 评估技巧_带注册表, 创建默认注册表, Spi配置, Spi结果, 技巧评级};

// ════════════════════════════════════════════════════════════════
// 设计约束与结果
// ════════════════════════════════════════════════════════════════

/// 自动设计约束
#[derive(Clone)]
pub struct 设计约束 {
    /// 目标 SPI 评级范围（闭区间）
    pub 目标评级范围: (技巧评级, 技巧评级),
    /// 类型限制（None=不限）
    pub 类型限制: Option<Vec<技巧类型>>,
    /// 属相限制（None=不限，包含 None 表示允许无属相）
    pub 属相限制: Option<Vec<Option<属相>>>,
    /// 效果池（候选效果模板）
    pub 效果池: Vec<效果引用>,
    /// 单技巧最多效果数
    pub 最大效果数: usize,
    /// 返回 Top-N
    pub 输出数量: usize,
    /// SPI 评分配置
    pub 配置: Spi配置,
    /// 起始技巧 ID
    pub 起始id: u32,
}

impl Default for 设计约束 {
    fn default() -> Self {
        Self {
            目标评级范围: (技巧评级::C, 技巧评级::S),
            类型限制: None,
            属相限制: None,
            效果池: 创建默认效果池(),
            最大效果数: 2,
            输出数量: 50,
            配置: Spi配置::default(),
            起始id: 1000,
        }
    }
}

/// 设计结果
#[derive(Clone)]
pub struct 设计结果 {
    pub 技巧: 技巧,
    pub spi: Spi结果,
    pub sql: String,
}

impl 设计结果 {
    pub fn 评级中文名(&self) -> &'static str {
        self.spi.评级.中文名()
    }
}

// ════════════════════════════════════════════════════════════════
// TOML 辅助构建
// ════════════════════════════════════════════════════════════════

fn s(v: &str) -> toml::Value { toml::Value::String(v.to_string()) }
fn i(v: i64) -> toml::Value { toml::Value::Integer(v) }
fn f(v: f64) -> toml::Value { toml::Value::Float(v) }
fn arr(v: &[toml::Value]) -> toml::Value { toml::Value::Array(v.to_vec()) }

fn t(entries: &[(&str, toml::Value)]) -> toml::Value {
    let mut table = toml::value::Table::new();
    for (k, v) in entries {
        table.insert(k.to_string(), v.clone());
    }
    toml::Value::Table(table)
}

/// 创建默认效果池（30 种常用效果模板，含合理参数）
pub fn 创建默认效果池() -> Vec<效果引用> {
    vec![
        // ── 伤害修正 ──
        效果引用 { 效果类型: "突袭".to_string(), 参数: t(&[]) },
        效果引用 { 效果类型: "随蓄".to_string(), 参数: t(&[]) },
        效果引用 { 效果类型: "连击".to_string(), 参数: t(&[("次数", i(2))]) },
        效果引用 { 效果类型: "叠浪".to_string(), 参数: t(&[("增量", i(15)), ("上限", i(4))]) },
        // ── 伤害后 ──
        效果引用 { 效果类型: "吸取".to_string(), 参数: t(&[("比例", f(0.5))]) },
        效果引用 { 效果类型: "舍身".to_string(), 参数: t(&[("比例", f(0.33))]) },
        效果引用 { 效果类型: "固伤".to_string(), 参数: t(&[("数值", i(40))]) },
        效果引用 { 效果类型: "扣挠".to_string(), 参数: t(&[("比例", f(0.25))]) },
        效果引用 { 效果类型: "秒杀".to_string(), 参数: t(&[("概率", f(0.1))]) },
        // ── 状态施加 ──
        效果引用 { 效果类型: "强化".to_string(), 参数: t(&[
            ("目标", s("自身")), ("概率", f(1.0)),
            ("能力列表", arr(&[s("物理")])), ("等级列表", arr(&[i(2)])),
        ])},
        效果引用 { 效果类型: "强化".to_string(), 参数: t(&[
            ("目标", s("自身")), ("概率", f(1.0)),
            ("能力列表", arr(&[s("能量")])), ("等级列表", arr(&[i(2)])),
        ])},
        效果引用 { 效果类型: "虚弱".to_string(), 参数: t(&[
            ("目标", s("对方")), ("概率", f(1.0)),
            ("能力列表", arr(&[s("物甲")])), ("等级列表", arr(&[i(2)])),
        ])},
        效果引用 { 效果类型: "虚弱".to_string(), 参数: t(&[
            ("目标", s("对方")), ("概率", f(1.0)),
            ("能力列表", arr(&[s("能抗")])), ("等级列表", arr(&[i(2)])),
        ])},
        效果引用 { 效果类型: "治疗".to_string(), 参数: t(&[("比例", f(0.5))]) },
        效果引用 { 效果类型: "损伤".to_string(), 参数: t(&[
            ("目标", s("对方")), ("损伤类型", s("渗蚀")), ("数值", i(40)),
        ])},
        效果引用 { 效果类型: "静心".to_string(), 参数: t(&[("目标", s("对方")), ("数值", i(30))]) },
        // ── 持续效果 ──
        效果引用 { 效果类型: "缓疗".to_string(), 参数: t(&[("回合数", i(3))]) },
        效果引用 { 效果类型: "障壁".to_string(), 参数: t(&[("回合数", i(3))]) },
        效果引用 { 效果类型: "闪躲".to_string(), 参数: t(&[("回合数", i(2))]) },
        效果引用 { 效果类型: "免弱".to_string(), 参数: t(&[("回合数", i(3))]) },
        效果引用 { 效果类型: "荆棘".to_string(), 参数: t(&[("回合数", i(3)), ("比例", f(0.5))]) },
        效果引用 { 效果类型: "刺击".to_string(), 参数: t(&[("回合数", i(3)), ("数值", i(25))]) },
        效果引用 { 效果类型: "充能".to_string(), 参数: t(&[("回合数", i(1))]) },
        效果引用 { 效果类型: "瞄准".to_string(), 参数: t(&[("回合数", i(2))]) },
        效果引用 { 效果类型: "招架".to_string(), 参数: t(&[("次数", i(1))]) },
    ]
}

// ════════════════════════════════════════════════════════════════
// SQL / TOML 生成
// ════════════════════════════════════════════════════════════════

/// 将 toml::Value 格式化为 TOML 字符串值（不含键名）
fn toml_value_str(v: &toml::Value) -> String {
    match v {
        toml::Value::String(s) => format!("\"{}\"", s),
        toml::Value::Integer(n) => n.to_string(),
        toml::Value::Float(n) => format!("{}", n),
        toml::Value::Boolean(b) => b.to_string(),
        toml::Value::Array(arr) => {
            let items: Vec<String> = arr.iter().map(toml_value_str).collect();
            format!("[{}]", items.join(", "))
        }
        _ => String::new(),
    }
}

/// 生成作用列的 TOML 字符串
pub fn 生成作用toml(效果列表: &[效果引用]) -> String {
    if 效果列表.is_empty() {
        return String::new();
    }
    let mut sb = String::new();
    for 效果 in 效果列表 {
        sb.push_str("[[效果列表]]\n");
        sb.push_str(&format!("效果类型 = \"{}\"\n", 效果.效果类型));
        sb.push_str("[效果列表.参数]\n");
        if let Some(table) = 效果.参数.as_table() {
            for (k, v) in table {
                sb.push_str(&format!("{} = {}\n", k, toml_value_str(v)));
            }
        }
        sb.push('\n');
    }
    sb.trim_end().to_string()
}

/// 属相 → SQL 字符串
fn 属相sql(属相: &Option<属相>) -> String {
    match 属相 {
        None => "NULL".to_string(),
        Some(a) => {
            let s = format!("{:?}", a);
            format!("'{}'", s)
        }
    }
}

/// 精准度 → SQL 字符串
fn 精准度sql(p: &精准度) -> String {
    match p {
        精准度::必中 => "'*'".to_string(),
        精准度::数值(v) => format!("'{}'", v),
    }
}

/// 技巧类型 → SQL 字符串
fn 类型sql(t: &技巧类型) -> &'static str {
    match t {
        技巧类型::攻法物理 => "攻法物理",
        技巧类型::攻法能量 => "攻法能量",
        技巧类型::妙窍 => "妙窍",
    }
}

/// 生成完整的 SQL INSERT 语句
pub fn 生成sql(技巧: &技巧) -> String {
    let 作用toml = 生成作用toml(&技巧.作用.效果列表);
    let 作用str = if 作用toml.is_empty() {
        "''".to_string()
    } else {
        format!("'{}'", 作用toml.replace('\'', "''"))
    };
    format!(
        "INSERT OR REPLACE INTO \"技巧\" VALUES ({}, '{}', '{}', {}, {}, {}, {}, {});",
        技巧.id,
        技巧.名称,
        类型sql(&技巧.类型),
        技巧.攻击性,
        精准度sql(&技巧.精准度),
        技巧.怒气消耗,
        属相sql(&技巧.属相),
        作用str,
    )
}

// ════════════════════════════════════════════════════════════════
// 自动设计核心
// ════════════════════════════════════════════════════════════════

/// 所有属相列表
const 全部属相: [属相; 13] = [
    属相::水, 属相::木, 属相::火, 属相::土, 属相::金,
    属相::气, 属相::雷, 属相::冰, 属相::蛊, 属相::岩,
    属相::毒, 属相::斗, 属相::普,
];

/// 攻击性档位
const 攻击性档位: &[u32] = &[30, 40, 55, 70, 80, 90, 100, 120];

/// 精准度档位
const 精准度档位: &[精准度] = &[
    精准度::数值(75),
    精准度::数值(85),
    精准度::数值(90),
    精准度::数值(95),
    精准度::数值(100),
    精准度::必中,
];

/// 怒气消耗档位
const 怒气档位: &[u32] = &[10, 15, 20, 25, 30, 35];

/// 评级 → SPI 上界
fn 评级上限(r: 技巧评级) -> f32 {
    match r {
        技巧评级::D => 25.0,
        技巧评级::C => 40.0,
        技巧评级::B => 60.0,
        技巧评级::A => 90.0,
        技巧评级::S => 130.0,
        技巧评级::SS => f32::MAX,
    }
}

/// 评级 → SPI 下界
fn 评级下限(r: 技巧评级) -> f32 {
    match r {
        技巧评级::D => 0.0,
        技巧评级::C => 25.0,
        技巧评级::B => 40.0,
        技巧评级::A => 60.0,
        技巧评级::S => 90.0,
        技巧评级::SS => 130.0,
    }
}

/// 从效果池中枚举所有 0~N 个效果的组合
fn 枚举效果组合(效果池: &[效果引用], 最大数: usize) -> Vec<Vec<usize>> {
    let mut 结果 = vec![vec![]]; // 空组合
    let n = 效果池.len();
    if n == 0 { return 结果; }
    let 上限 = 最大数.min(n);

    for k in 1..=上限 {
        let mut indices: Vec<usize> = (0..k).collect();
        loop {
            结果.push(indices.clone());
            // 找到最右可递增的位置
            let mut pos = k as i32 - 1;
            while pos >= 0 {
                let p = pos as usize;
                // 位置 p 的最大值是 n - k + p
                if indices[p] < n - k + p {
                    indices[p] += 1;
                    // 重置右边的索引
                    for j in (p + 1)..k {
                        indices[j] = indices[j - 1] + 1;
                    }
                    break;
                }
                pos -= 1;
            }
            if pos < 0 { break; }
        }
    }
    结果
}

/// 自动设计技巧
///
/// 遍历参数空间，通过分层剪枝控制计算量，返回符合目标评级范围的 Top-N 技巧。
pub fn 自动设计(约束: &设计约束) -> Vec<设计结果> {
    let mut 候选: Vec<(技巧, Spi结果)> = Vec::new();
    let 注册表 = 创建默认注册表();

    let 类型列表: Vec<技巧类型> = 约束.类型限制.clone().unwrap_or_else(|| vec![
        技巧类型::攻法物理, 技巧类型::攻法能量, 技巧类型::妙窍,
    ]);

    let 属相列表: Vec<Option<属相>> = 约束.属相限制.clone().unwrap_or_else(|| {
        let mut v: Vec<Option<属相>> = 全部属相.iter().map(|a| Some(a.clone())).collect();
        v.push(None); // 允许无属相（妙窍）
        v
    });

    let 效果组合列表 = 枚举效果组合(&约束.效果池, 约束.最大效果数);

    let spi下限 = 评级下限(约束.目标评级范围.0);
    let spi上限 = 评级上限(约束.目标评级范围.1);

    let mut 下一个id = 约束.起始id;

    for 类型 in &类型列表 {
        // 妙窍攻击性固定为 0
        let 攻击性列表: Vec<u32> = if *类型 == 技巧类型::妙窍 {
            vec![0]
        } else {
            攻击性档位.to_vec()
        };

        for 属相_ in &属相列表 {
            for &攻击性 in &攻击性列表 {
                for 精准度_ in 精准度档位 {
                    for &怒气 in 怒气档位 {
                        // 构建无效果基础技巧
                        let 基础技巧 = 技巧 {
                            id: 0,
                            名称: "候选".to_string(),
                            类型: 类型.clone(),
                            属相: 属相_.clone(),
                            攻击性,
                            精准度: 精准度_.clone(),
                            怒气消耗: 怒气,
                            作用: 作用 { 效果列表: vec![] },
                        };

                        let 基础spi = 评估技巧_快速(&基础技巧, &约束.配置, &注册表);

                        // ── 分层剪枝 ──
                        if 基础spi.spi > spi上限 * 1.5 && 基础spi.spi > 0.0 {
                            continue;
                        }
                        if 基础spi.spi < spi下限 * 0.3 && 基础spi.spi >= 0.0 {
                            continue;
                        }

                        // ── 枚举效果组合 ──
                        for 组合 in &效果组合列表 {
                            let 效果列表: Vec<效果引用> = 组合.iter()
                                .map(|&i| 约束.效果池[i].clone())
                                .collect();

                            let 技巧 = 技巧 {
                                id: 下一个id,
                                名称: 生成技巧名(类型, 属相_, 攻击性, &效果列表),
                                类型: 类型.clone(),
                                属相: 属相_.clone(),
                                攻击性,
                                精准度: 精准度_.clone(),
                                怒气消耗: 怒气,
                                作用: 作用 { 效果列表 },
                            };

                            下一个id += 1;

                            let spi = 评估技巧_快速(&技巧, &约束.配置, &注册表);

                            // 跳过有设计缺陷的技巧
                            if spi.设计缺陷 { continue; }

                            // 检查是否在目标评级范围内
                            let spi_val = spi.spi;
                            if spi_val < spi下限 || spi_val > spi上限 {
                                continue;
                            }

                            候选.push((技巧, spi));
                        }
                    }
                }
            }
        }
    }

    // 按 SPI 降序排序
    候选.sort_by(|a, b| b.1.spi.partial_cmp(&a.1.spi).unwrap_or(std::cmp::Ordering::Equal));

    // 取 Top-N
    候选.truncate(约束.输出数量);

    // 对最终结果计算完整评分（含 STAB 适配性）
    候选.into_iter().map(|(技巧, _)| {
        let spi = 评估技巧_带注册表(&技巧, &约束.配置, &注册表);
        let sql = 生成sql(&技巧);
        设计结果 { 技巧, spi, sql }
    }).collect()
}

/// 根据技巧参数生成名称
fn 生成技巧名(类型: &技巧类型, 属相: &Option<属相>, 攻击性: u32, 效果列表: &[效果引用]) -> String {
    let 类型名 = match 类型 {
        技巧类型::攻法物理 => "物理",
        技巧类型::攻法能量 => "能量",
        技巧类型::妙窍 => "妙窍",
    };
    let 属相名 = match 属相 {
        None => "无".to_string(),
        Some(a) => format!("{:?}", a),
    };
    let 效果名 = if 效果列表.is_empty() {
        String::new()
    } else {
        format!("-{}", 效果列表.iter().map(|e| e.效果类型.clone()).collect::<Vec<_>>().join("+"))
    };
    format!("{}_{}{}_{}{}", 属相名, 类型名, 效果名, 攻击性, if 效果列表.is_empty() { "" } else { "" })
}

// ════════════════════════════════════════════════════════════════
// 单元测试
// ════════════════════════════════════════════════════════════════

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 默认效果池非空() {
        let 池 = 创建默认效果池();
        assert!(!池.is_empty(), "效果池不应为空");
        assert!(池.len() >= 20, "效果池应至少有 20 个模板, 实际 {}", 池.len());
    }

    #[test]
    fn sql生成无效果() {
        let 技巧 = 技巧 {
            id: 1, 名称: "测试".to_string(),
            类型: 技巧类型::攻法物理, 属相: Some(属相::火),
            攻击性: 40, 精准度: 精准度::数值(100), 怒气消耗: 10,
            作用: 作用 { 效果列表: vec![] },
        };
        let sql = 生成sql(&技巧);
        assert!(sql.contains("INSERT OR REPLACE INTO"));
        assert!(sql.contains("'测试'"));
        assert!(sql.contains("'火'"));
        assert!(sql.contains("''")); // 空作用
    }

    #[test]
    fn sql生成带效果() {
        let 技巧 = 技巧 {
            id: 2, 名称: "吸取技".to_string(),
            类型: 技巧类型::攻法能量, 属相: Some(属相::木),
            攻击性: 75, 精准度: 精准度::数值(100), 怒气消耗: 25,
            作用: 作用 { 效果列表: vec![
                效果引用 { 效果类型: "吸取".to_string(), 参数: t(&[("比例", f(0.5))]) },
            ]},
        };
        let sql = 生成sql(&技巧);
        assert!(sql.contains("效果类型 = \"吸取\""));
        assert!(sql.contains("比例 = 0.5"));
    }

    #[test]
    fn sql生成无属相妙窍() {
        let 技巧 = 技巧 {
            id: 3, 名称: "治疗".to_string(),
            类型: 技巧类型::妙窍, 属相: None,
            攻击性: 0, 精准度: 精准度::必中, 怒气消耗: 20,
            作用: 作用 { 效果列表: vec![
                效果引用 { 效果类型: "治疗".to_string(), 参数: t(&[("比例", f(0.5))]) },
            ]},
        };
        let sql = 生成sql(&技巧);
        assert!(sql.contains("NULL"));
        assert!(sql.contains("'*'"));
        assert!(sql.contains("妙窍"));
    }

    #[test]
    fn 效果组合枚举正确() {
        let 池 = 创建默认效果池();
        let 组合 = 枚举效果组合(&池, 1);
        // 空组合 + 每个单独效果
        assert_eq!(组合.len(), 1 + 池.len());
        assert!(组合[0].is_empty()); // 第一个是空组合
    }

    #[test]
    fn 效果组合枚举2个() {
        let 池 = 创建默认效果池();
        let 组合 = 枚举效果组合(&池, 2);
        // C(n,0) + C(n,1) + C(n,2)
        let n = 池.len();
        let 预期 = 1 + n + n * (n - 1) / 2;
        assert_eq!(组合.len(), 预期);
    }

    #[test]
    fn 自动设计返回结果() {
        let 约束 = 设计约束 {
            目标评级范围: (技巧评级::B, 技巧评级::A),
            输出数量: 10,
            最大效果数: 1,
            起始id: 5000,
            ..Default::default()
        };
        let 结果 = 自动设计(&约束);
        assert!(!结果.is_empty(), "应返回至少一些 B~A 级技巧");
        // 验证排序（SPI 降序）
        for i in 1..结果.len() {
            assert!(结果[i - 1].spi.spi >= 结果[i].spi.spi, "结果应按 SPI 降序排列");
        }
    }

    #[test]
    fn 自动设计无设计缺陷() {
        let 约束 = 设计约束 {
            目标评级范围: (技巧评级::C, 技巧评级::SS),
            输出数量: 30,
            最大效果数: 2,
            起始id: 6000,
            ..Default::default()
        };
        let 结果 = 自动设计(&约束);
        for r in &结果 {
            assert!(!r.spi.设计缺陷, "设计结果不应有互斥缺陷: {}", r.技巧.名称);
        }
    }

    #[test]
    fn 自动设计结果在目标范围内() {
        let 约束 = 设计约束 {
            目标评级范围: (技巧评级::A, 技巧评级::S),
            输出数量: 20,
            最大效果数: 1,
            起始id: 7000,
            ..Default::default()
        };
        let 结果 = 自动设计(&约束);
        for r in &结果 {
            assert!(r.spi.spi >= 评级下限(技巧评级::A), "SPI {} 低于 A 级下限", r.spi.spi);
            assert!(r.spi.spi <= 评级上限(技巧评级::S), "SPI {} 超过 S 级上限", r.spi.spi);
        }
    }
}
