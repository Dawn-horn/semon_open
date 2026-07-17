use serde::de::DeserializeOwned;

fn 规范化键路径(键路径: &str) -> String {
    键路径
        .split('.')
        .map(|片段| {
            let 片段 = 片段.trim();
            if 片段.starts_with('"')
                || 片段.starts_with('\'')
                || 片段
                    .chars()
                    .all(|字符| 字符.is_ascii_alphanumeric() || 字符 == '_' || 字符 == '-')
            {
                片段.to_string()
            } else {
                format!("\"{}\"", 片段.replace('\\', "\\\\").replace('"', "\\\""))
            }
        })
        .collect::<Vec<_>>()
        .join(".")
}

/// 兼容历史数据库中使用中文裸键的 TOML。新版 toml crate 只接受 ASCII 裸键。
pub fn 规范化中文toml键(输入: &str) -> String {
    输入
        .lines()
        .map(|行| {
            let 前导长度 = 行.len() - 行.trim_start().len();
            let (前导, 内容) = 行.split_at(前导长度);
            let 内容 = 内容.trim_end();
            if 内容.is_empty() || 内容.starts_with('#') {
                return 行.to_string();
            }

            let (左括号, 右括号) = if 内容.starts_with("[[") && 内容.ends_with("]]") {
                ("[[", "]]")
            } else if 内容.starts_with('[') && 内容.ends_with(']') {
                ("[", "]")
            } else {
                ("", "")
            };
            if !左括号.is_empty() {
                let 内部 = &内容[左括号.len()..内容.len() - 右括号.len()];
                return format!("{}{}{}{}", 前导, 左括号, 规范化键路径(内部), 右括号);
            }

            if let Some(等号位置) = 内容.find('=') {
                let 键 = 内容[..等号位置].trim_end();
                let 值 = &内容[等号位置..];
                return format!("{}{} {}", 前导, 规范化键路径(键), 值);
            }
            行.to_string()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn 兼容解析<T: DeserializeOwned>(输入: &str) -> Result<T, toml::de::Error> {
    toml::from_str(&规范化中文toml键(输入))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 中文裸键和数组表头可以解析() {
        let 输入 = "名称 = \"雨林\"\n[[效果列表]]\n类型 = \"伤害\"";
        let 值: toml::Value = 兼容解析(输入).unwrap();
        assert_eq!(值.get("名称").and_then(toml::Value::as_str), Some("雨林"));
        assert!(值.get("效果列表").and_then(toml::Value::as_array).is_some());
    }

    #[test]
    fn ascii键和值内容保持不变() {
        let 输入 = "ids = [1, 2]\nname = \"名称 = 不应改写\"";
        let 值: toml::Value = 兼容解析(输入).unwrap();
        assert_eq!(
            值.get("name").and_then(toml::Value::as_str),
            Some("名称 = 不应改写")
        );
    }
}
