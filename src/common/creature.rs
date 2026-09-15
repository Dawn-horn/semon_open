use crate::common::types::{属相, 结果, 错误类型};

/// 13 种属相的顺序索引（与 config/属相.txt 列顺序一致）
pub const 属相顺序: [属相; 13] = [
    属相::水, 属相::木, 属相::火, 属相::土, 属相::金, 属相::气,
    属相::雷, 属相::冰, 属相::蛊, 属相::岩, 属相::毒, 属相::斗, 属相::普,
];

/// 将属相枚举转换为矩阵索引
pub fn 属相转索引(a: &属相) -> usize {
    属相顺序.iter().position(|x| x == a).expect("属相不在顺序表中")
}

/// 将属相名字符串转换为属相枚举
pub fn 字符串转属相(s: &str) -> Option<属相> {
    match s {
        "水" => Some(属相::水),
        "木" => Some(属相::木),
        "火" => Some(属相::火),
        "土" => Some(属相::土),
        "金" => Some(属相::金),
        "气" => Some(属相::气),
        "雷" => Some(属相::雷),
        "冰" => Some(属相::冰),
        "蛊" => Some(属相::蛊),
        "岩" => Some(属相::岩),
        "毒" => Some(属相::毒),
        "斗" => Some(属相::斗),
        "普" => Some(属相::普),
        _ => None,
    }
}

/// 将属相枚举转换为名字字符串
pub fn 属相转字符串(a: &属相) -> &'static str {
    match a {
        属相::水 => "水",
        属相::木 => "木",
        属相::火 => "火",
        属相::土 => "土",
        属相::金 => "金",
        属相::气 => "气",
        属相::雷 => "雷",
        属相::冰 => "冰",
        属相::蛊 => "蛊",
        属相::岩 => "岩",
        属相::毒 => "毒",
        属相::斗 => "斗",
        属相::普 => "普",
    }
}

/// 合法的克制倍率值域
const 合法倍率: [f32; 4] = [0.0, 0.5, 1.0, 2.0];

pub struct 克制矩阵 {
    数据: [[f32; 13]; 13],  // [攻击方索引][防御方索引]
}

impl 克制矩阵 {
    /// 创建默认克制矩阵（全 1.0，无克制关系）
    pub fn 新建() -> Self {
        克制矩阵 {
            数据: [[1.0; 13]; 13],
        }
    }

    /// 从文件路径解析克制矩阵
    pub fn 从文件解析(路径: &str) -> 结果<Self> {
        let 内容 = std::fs::read_to_string(路径)
            .map_err(|e| 错误类型::服务器错误(format!("读取属相文件失败: {}", e)))?;
        Self::从字符串解析(&内容)
    }

    /// 从字符串内容解析克制矩阵（便于测试）
    pub fn 从字符串解析(内容: &str) -> 结果<Self> {
        let 行列表: Vec<&str> = 内容.lines().filter(|l| !l.trim().is_empty()).collect();
        if 行列表.len() < 14 {
            return Err(错误类型::服务器错误(format!(
                "属相文件行数不足，期望至少 14 行（含标题），实际 {} 行",
                行列表.len()
            )));
        }

        // 解析列标题行
        let 列标题行 = 行列表[0];
        let 列字段: Vec<&str> = 列标题行.split('\t').collect();
        // 第一个字段为空，后续为属相名
        if 列字段.len() < 14 {
            return Err(错误类型::服务器错误(format!(
                "属相文件列数不足，期望至少 14 列（含空首列），实际 {} 列",
                列字段.len()
            )));
        }

        // 建立列位置到矩阵列索引的映射
        let mut 列名到索引: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
        for (col_pos, &col_name) in 列字段.iter().enumerate().skip(1) {
            if let Some(a) = 字符串转属相(col_name.trim()) {
                let 矩阵列 = 属相转索引(&a);
                列名到索引.insert(col_pos, 矩阵列);
            }
        }
        if 列名到索引.len() < 13 {
            return Err(错误类型::服务器错误(format!(
                "属相文件列标题不足 13 个合法属相，实际 {}",
                列名到索引.len()
            )));
        }

        let mut 数据 = [[0.0f32; 13]; 13];

        // 解析数据行
        let mut 已解析行数 = 0;
        for 行 in &行列表[1..] {
            let 字段: Vec<&str> = 行.split('\t').collect();
            if 字段.is_empty() {
                continue;
            }
            let 行属相名 = 字段[0].trim();
            let 攻击属相 = match 字符串转属相(行属相名) {
                Some(a) => a,
                None => continue,
            };
            let 攻击索引 = 属相转索引(&攻击属相);

            for (&col_pos, &矩阵列) in &列名到索引 {
                if col_pos >= 字段.len() {
                    return Err(错误类型::服务器错误(format!(
                        "行 '{}' 列数不足",
                        行属相名
                    )));
                }
                let 值字符串 = 字段[col_pos].trim();
                let 值: f32 = 值字符串.parse().map_err(|_| {
                    错误类型::服务器错误(format!("非法倍率值: '{}'", 值字符串))
                })?;
                if !合法倍率.contains(&值) {
                    return Err(错误类型::服务器错误(format!(
                        "倍率值 {} 不在合法值域 {{0, 0.5, 1, 2}} 中",
                        值
                    )));
                }
                数据[攻击索引][矩阵列] = 值;
            }
            已解析行数 += 1;
        }

        if 已解析行数 < 13 {
            return Err(错误类型::服务器错误(format!(
                "属相文件数据行不足 13 行，实际 {}",
                已解析行数
            )));
        }

        Ok(克制矩阵 { 数据 })
    }

    /// 查询克制倍率
    pub fn 查询克制倍率(&self, 攻击: &属相, 防御: &属相) -> f32 {
        let 攻击索引 = 属相转索引(攻击);
        let 防御索引 = 属相转索引(防御);
        self.数据[攻击索引][防御索引]
    }

    /// 序列化回与 config/属相.txt 相同格式的字符串
    pub fn 序列化为字符串(&self) -> String {
        let mut 结果字符串 = String::new();
        // 第一行：空首列 + 列标题
        结果字符串.push('\t');
        for (i, a) in 属相顺序.iter().enumerate() {
            结果字符串.push_str(属相转字符串(a));
            if i < 12 {
                结果字符串.push('\t');
            }
        }
        结果字符串.push('\n');
        // 数据行
        for (攻击索引, 攻击属相) in 属相顺序.iter().enumerate() {
            结果字符串.push_str(属相转字符串(攻击属相));
            for 防御索引 in 0..13 {
                结果字符串.push('\t');
                let 值 = self.数据[攻击索引][防御索引];
                // 格式化：整数显示为整数，0.5 显示为 0.5
                if 值 == 值.floor() {
                    结果字符串.push_str(&format!("{}", 值 as u32));
                } else {
                    结果字符串.push_str(&format!("{}", 值));
                }
            }
            结果字符串.push('\n');
        }
        结果字符串
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    static 属相名列表: [&str; 13] = ["水", "木", "火", "土", "金", "气", "雷", "冰", "蛊", "岩", "毒", "斗", "普"];
    static 合法值列表: [&str; 4] = ["0", "0.5", "1", "2"];

    /// 生成合法的 13×13 矩阵内容字符串
    fn 合法矩阵内容生成器() -> impl Strategy<Value = String> {
        proptest::collection::vec(
            proptest::sample::select(合法值列表.as_slice()),
            169,
        )
        .prop_map(|值列表| {
            let mut 内容 = String::new();
            // 标题行
            内容.push('\t');
            内容.push_str(&属相名列表.join("\t"));
            内容.push('\n');
            // 数据行
            for (i, &行名) in 属相名列表.iter().enumerate() {
                内容.push_str(行名);
                for j in 0..13 {
                    内容.push('\t');
                    内容.push_str(值列表[i * 13 + j]);
                }
                内容.push('\n');
            }
            内容
        })
    }

    // Feature: creature-system, Property 1: 克制矩阵 round-trip
    // 验证需求：1.7
    proptest! {
        #[test]
        fn prop_克制矩阵_round_trip(内容 in 合法矩阵内容生成器()) {
            let 矩阵1 = 克制矩阵::从字符串解析(&内容).unwrap();
            let 序列化 = 矩阵1.序列化为字符串();
            let 矩阵2 = 克制矩阵::从字符串解析(&序列化).unwrap();
            for i in 0..13 {
                for j in 0..13 {
                    prop_assert_eq!(矩阵1.数据[i][j], 矩阵2.数据[i][j]);
                }
            }
        }
    }

    // Feature: creature-system, Property 2: 克制矩阵值域不变量
    // 验证需求：1.2
    proptest! {
        #[test]
        fn prop_克制矩阵_值域(内容 in 合法矩阵内容生成器()) {
            let 矩阵 = 克制矩阵::从字符串解析(&内容).unwrap();
            for i in 0..13 {
                for j in 0..13 {
                    let v = 矩阵.数据[i][j];
                    prop_assert!(
                        v == 0.0 || v == 0.5 || v == 1.0 || v == 2.0,
                        "值 {} 不在合法值域中", v
                    );
                }
            }
        }
    }

    // Feature: creature-system, Property 3: 非法格式返回错误
    // 验证需求：1.3
    proptest! {
        #[test]
        fn prop_非法格式返回错误(
            行数 in 0usize..13usize,
        ) {
            // 生成行数不足 13 的字符串
            let mut 内容 = String::new();
            内容.push('\t');
            内容.push_str(&属相名列表.join("\t"));
            内容.push('\n');
            for i in 0..行数 {
                内容.push_str(属相名列表[i]);
                for _ in 0..12 {
                    内容.push_str("\t1");
                }
                内容.push('\n');
            }
            let 结果 = 克制矩阵::从字符串解析(&内容);
            prop_assert!(结果.is_err(), "行数不足时应返回错误");
        }
    }

    // 单元测试：169 种属相组合全覆盖（13×13）
    // 需求：1.6
    #[test]
    fn test_169种组合全覆盖() {
        // 使用实际的 config/属相.txt 文件
        let 矩阵 = 克制矩阵::从文件解析("config/属相.txt").expect("应能解析属相文件");
        for 攻击 in &属相顺序 {
            for 防御 in &属相顺序 {
                let 倍率 = 矩阵.查询克制倍率(攻击, 防御);
                assert!(
                    倍率 == 0.0 || 倍率 == 0.5 || 倍率 == 1.0 || 倍率 == 2.0,
                    "属相 {:?} vs {:?} 的倍率 {} 不合法",
                    攻击, 防御, 倍率
                );
            }
        }
    }
}
