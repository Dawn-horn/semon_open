//! 通用输入校验（客户端 / 服务端可复用）
//!
//! 从旧 `src/client/gui.rs::校验昵称` 提取（2026-08-16 旧 GUI 清理）：
//! Phase 5 昵称弹窗（新 UI）复用同一规则；服务端 `server/core.rs::服务端校验昵称`
//! 规则同源（长度错误消息措辞略有差异，属服务端权威语义，未合并）。

/// 校验昵称（客户端弹窗规则）
///
/// 返回 `Some(错误消息)` 表示不合法；`None` 表示合法。
/// - 长度 1..=20（按 Unicode 字符计数）——长度非法返回 `None`（UI 禁用提交按钮、不显示错误）；
/// - 首末字符须为字母/数字/汉字（CJK 统一表意）——非法返回具体错误消息；
/// - 中间字符允许字母/数字/汉字/空格/下划线/连字符。
pub fn 校验昵称(昵称: &str) -> Option<&'static str> {
    let 字符列表: Vec<char> = 昵称.chars().collect();
    let 长度 = 字符列表.len();
    if 长度 == 0 || 长度 > 20 {
        return None; // 禁用按钮，不显示错误
    }
    let 合法字符 = |c: char| -> bool {
        c.is_ascii_alphanumeric()
            || ('\u{4E00}'..='\u{9FFF}').contains(&c)
            || c == ' ' || c == '_' || c == '-'
    };
    let 合法首末 = |c: char| -> bool {
        c.is_ascii_alphanumeric() || ('\u{4E00}'..='\u{9FFF}').contains(&c)
    };
    if !合法首末(字符列表[0]) || !合法首末(字符列表[长度 - 1]) {
        return Some("昵称首末字符不能为空格、下划线或连字符");
    }
    if 字符列表.iter().any(|&c| !合法字符(c)) {
        return Some("昵称包含非法字符");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    // 从旧 gui.rs tests 迁移（ux-improvements Property 1）：合法昵称通过
    proptest! {
        #[test]
        fn prop_昵称校验_合法字符串通过(
            昵称 in "[a-zA-Z\u{4E00}-\u{9FFF}][a-zA-Z0-9\u{4E00}-\u{9FFF} _-]{0,18}[a-zA-Z\u{4E00}-\u{9FFF}]"
        ) {
            prop_assert_eq!(校验昵称(&昵称), None);
        }
    }

    // 从旧 gui.rs tests 迁移（ux-improvements Property 1）：首末字符非法拒绝
    proptest! {
        #[test]
        fn prop_昵称校验_非法首末字符拒绝(
            前缀 in "[ _-]",
            中间 in "[a-zA-Z]{1,18}",
        ) {
            let 昵称 = format!("{}{}", 前缀, 中间);
            prop_assert!(校验昵称(&昵称).is_some());
        }
    }

    // 补充边界：空串 / 超长 / 非法字符（纯逻辑单测，锁死提取后行为不漂移）
    #[test]
    fn 校验昵称_长度边界() {
        assert_eq!(校验昵称(""), None, "空串按长度非法处理（禁用按钮）");
        let 超长: String = "a".repeat(21);
        assert_eq!(校验昵称(&超长), None, "超长按长度非法处理（禁用按钮）");
        let 恰好20: String = "a".repeat(20);
        assert_eq!(校验昵称(&恰好20), None, "恰好 20 字符应合法");
    }

    #[test]
    fn 校验昵称_非法字符与首末() {
        assert_eq!(校验昵称("ab@cd"), Some("昵称包含非法字符"));
        assert_eq!(校验昵称(" 中间有空格 "), Some("昵称首末字符不能为空格、下划线或连字符"));
        assert_eq!(校验昵称("_abc"), Some("昵称首末字符不能为空格、下划线或连字符"));
        assert_eq!(校验昵称("abc-"), Some("昵称首末字符不能为空格、下划线或连字符"));
    }
}
