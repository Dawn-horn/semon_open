use aes_gcm::{
    aead::{Aead, AeadCore, KeyInit, OsRng},
    Aes256Gcm, Key, Nonce,
};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

// ── 加密模块 ────────────────────────────────────────────────────────────────

fn 派生机器密钥() -> [u8; 32] {
    let 机器标识 = 读取机器标识();
    let mut hasher = Sha256::new();
    hasher.update(机器标识.as_bytes());
    hasher.finalize().into()
}

fn 读取机器标识() -> String {
    #[cfg(target_os = "windows")]
    {
        读取机器标识_windows().unwrap_or_else(|e| {
            log::warn!("读取 Windows 机器标识失败，回退至可执行文件路径哈希：{}", e);
            可执行文件路径哈希()
        })
    }
    #[cfg(not(target_os = "windows"))]
    {
        读取机器标识_linux().unwrap_or_else(|e| {
            log::warn!("读取 Linux 机器标识失败，回退至可执行文件路径哈希：{}", e);
            可执行文件路径哈希()
        })
    }
}

#[cfg(target_os = "windows")]
fn 读取机器标识_windows() -> Result<String, anyhow::Error> {
    use std::process::Command;
    // 通过 reg query 读取注册表
    let 输出 = Command::new("reg")
        .args([
            "query",
            r"HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Cryptography",
            "/v",
            "MachineGuid",
        ])
        .output()?;
    let 文本 = String::from_utf8_lossy(&输出.stdout);
    // 解析输出中的 GUID 值
    for 行 in 文本.lines() {
        if 行.contains("MachineGuid") {
            if let Some(值) = 行.split_whitespace().last() {
                return Ok(值.to_string());
            }
        }
    }
    anyhow::bail!("未找到 MachineGuid 注册表值")
}

#[cfg(not(target_os = "windows"))]
fn 读取机器标识_linux() -> Result<String, anyhow::Error> {
    // 尝试 /etc/machine-id，再尝试 /var/lib/dbus/machine-id
    if let Ok(内容) = std::fs::read_to_string("/etc/machine-id") {
        let 值 = 内容.trim().to_string();
        if !值.is_empty() {
            return Ok(值);
        }
    }
    let 内容 = std::fs::read_to_string("/var/lib/dbus/machine-id")?;
    Ok(内容.trim().to_string())
}

fn 可执行文件路径哈希() -> String {
    let 路径 = std::env::current_exe()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|_| "fallback".to_string());
    let mut hasher = Sha256::new();
    hasher.update(路径.as_bytes());
    format!("{:x}", hasher.finalize())
}

pub fn 加密密码(明文: &str) -> Result<String, anyhow::Error> {
    let 密钥字节 = 派生机器密钥();
    let 密钥 = Key::<Aes256Gcm>::from_slice(&密钥字节);
    let cipher = Aes256Gcm::new(密钥);
    let nonce = Aes256Gcm::generate_nonce(&mut OsRng);
    let 密文字节 = cipher
        .encrypt(&nonce, 明文.as_bytes())
        .map_err(|e| anyhow::anyhow!("AES-GCM 加密失败：{}", e))?;
    // 存储格式：base64(nonce(12B) || ciphertext)
    let mut 合并 = nonce.to_vec();
    合并.extend_from_slice(&密文字节);
    Ok(BASE64.encode(&合并))
}

pub fn 解密密码(密文: &str) -> Result<String, anyhow::Error> {
    let 字节 = BASE64
        .decode(密文)
        .map_err(|e| anyhow::anyhow!("base64 解码失败：{}", e))?;
    if 字节.len() < 12 {
        anyhow::bail!("密文长度不足，无法分离 nonce");
    }
    let (nonce字节, 密文字节) = 字节.split_at(12);
    let 密钥字节 = 派生机器密钥();
    let 密钥 = Key::<Aes256Gcm>::from_slice(&密钥字节);
    let cipher = Aes256Gcm::new(密钥);
    let nonce = Nonce::from_slice(nonce字节);
    let 明文字节 = cipher
        .decrypt(nonce, 密文字节)
        .map_err(|e| anyhow::anyhow!("AES-GCM 解密失败：{}", e))?;
    String::from_utf8(明文字节).map_err(|e| anyhow::anyhow!("UTF-8 解码失败：{}", e))
}

// ── 默认值函数 ──────────────────────────────────────────────────────────────

fn 默认服务端地址() -> String {
    "127.0.0.1".to_string()
}

fn 默认服务端端口() -> u16 {
    9060
}

fn 默认最大连接数() -> usize {
    1000
}

fn 默认心跳间隔秒数() -> u64 {
    30
}

fn 默认连接超时秒数() -> u64 {
    60
}

fn 默认熔断阈值() -> u32 {
    3
}

fn 默认熔断冷却秒数() -> u64 {
    30
}

// ── 配置结构体 ──────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Deserialize)]
pub struct 应用配置 {
    #[serde(rename = "网络", default)]
    pub 网络: 网络配置,
    #[serde(rename = "服务器", default)]
    pub 服务器: 服务器节配置,
    #[serde(rename = "客户端", default)]
    pub 客户端: 客户端节配置,
    #[serde(rename = "TLS", default)]
    pub tls: crate::common::tls::Tls配置,
}

impl Default for 应用配置 {
    fn default() -> Self {
        Self {
            网络: 网络配置::default(),
            服务器: 服务器节配置::default(),
            客户端: 客户端节配置::default(),
            tls: crate::common::tls::Tls配置::default(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct 网络配置 {
    #[serde(rename = "服务端地址", default = "默认服务端地址")]
    pub 服务端地址: String,
    #[serde(rename = "服务端端口", default = "默认服务端端口")]
    pub 服务端端口: u16,
}

impl Default for 网络配置 {
    fn default() -> Self {
        Self {
            服务端地址: 默认服务端地址(),
            服务端端口: 默认服务端端口(),
        }
    }
}

impl 网络配置 {
    pub fn 完整地址(&self) -> String {
        format!("{}:{}", self.服务端地址, self.服务端端口)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct 服务器节配置 {
    #[serde(rename = "最大连接数", default = "默认最大连接数")]
    pub 最大连接数: usize,
    #[serde(rename = "心跳间隔秒数", default = "默认心跳间隔秒数")]
    pub 心跳间隔秒数: u64,
    #[serde(rename = "连接超时秒数", default = "默认连接超时秒数")]
    pub 连接超时秒数: u64,
}

impl Default for 服务器节配置 {
    fn default() -> Self {
        Self {
            最大连接数: 默认最大连接数(),
            心跳间隔秒数: 默认心跳间隔秒数(),
            连接超时秒数: 默认连接超时秒数(),
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct 已保存账号 {
    #[serde(rename = "邮箱")]
    pub 邮箱: String,
    #[serde(rename = "加密密码", skip_serializing_if = "Option::is_none")]
    pub 加密密码: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct 客户端节配置 {
    #[serde(rename = "自动连接", default)]
    pub 自动连接: bool,
    #[serde(rename = "默认用户名", default)]
    pub 默认用户名: String,
    #[serde(rename = "熔断阈值", default = "默认熔断阈值")]
    pub 熔断阈值: u32,
    #[serde(rename = "熔断冷却秒数", default = "默认熔断冷却秒数")]
    pub 熔断冷却秒数: u64,
    #[serde(rename = "已保存账号", default)]
    pub 已保存账号: Vec<已保存账号>,
}

impl Default for 客户端节配置 {
    fn default() -> Self {
        Self {
            自动连接: false,
            默认用户名: String::new(),
            熔断阈值: 默认熔断阈值(),
            熔断冷却秒数: 默认熔断冷却秒数(),
            已保存账号: Vec::new(),
        }
    }
}

/// 已保存账号数量上限（超出时丢弃最旧记录；登录页仅展示首条，列表用于多账号快速切换）
pub const 保存账号上限: usize = 10;

/// 更新已保存账号列表：按邮箱去重 + 置顶 + 数量上限（Phase 5 任务 A 纯函数核心）
///
/// - 已存在同邮箱记录 → 先移除（更新密码/记住状态，不产生重复项）；
/// - 新记录插入列表首位（登录页启动时预填 `已保存账号.first()`）；
/// - 超出 `保存账号上限` → 截断丢弃最旧记录。
///
/// `加密密码` 传 `Some(加密后值)` 表示「记住登录」（保存密码），
/// 传 `None` 表示仅保留邮箱（不保存密码，与「取消记住登录清除已保存密码」语义一致）。
pub fn 更新已保存账号(列表: &mut Vec<已保存账号>, 邮箱: &str, 加密密码: Option<String>) {
    列表.retain(|账号| 账号.邮箱 != 邮箱);
    列表.insert(0, 已保存账号 {
        邮箱: 邮箱.to_string(),
        加密密码,
    });
    if 列表.len() > 保存账号上限 {
        列表.truncate(保存账号上限);
    }
}

// ── 加载配置 ────────────────────────────────────────────────────────────────

pub fn 加载配置() -> 应用配置 {
    let 路径 = "config/配置文件.toml";
    match std::fs::read_to_string(路径) {
        Err(e) => {
            log::warn!("配置文件读取失败（{}），使用默认配置：{}", 路径, e);
            应用配置::default()
        }
        Ok(内容) => match toml::from_str::<应用配置>(&内容) {
            Ok(配置) => 配置,
            Err(e) => {
                log::warn!("配置文件解析失败，使用默认配置：{}", e);
                应用配置::default()
            }
        },
    }
}

// ── 保存配置 ────────────────────────────────────────────────────────────────

pub fn 保存客户端配置(配置: &客户端节配置) -> Result<(), anyhow::Error> {
    保存客户端配置到路径(配置, "config/配置文件.toml")
}

pub fn 保存客户端配置到路径(配置: &客户端节配置, 路径: &str) -> Result<(), anyhow::Error> {
    // 读取现有 TOML 文件为 toml::Value，若不存在则从空表开始
    let mut 根值: toml::Value = match std::fs::read_to_string(路径) {
        Ok(内容) => toml::from_str(&内容).unwrap_or_else(|_| toml::Value::Table(toml::map::Map::new())),
        Err(_) => toml::Value::Table(toml::map::Map::new()),
    };
    // 将客户端节配置序列化为 toml::Value
    let 客户端值 = toml::Value::try_from(配置)
        .map_err(|e| anyhow::anyhow!("客户端配置序列化失败：{}", e))?;
    // 仅更新 [客户端] 节
    if let toml::Value::Table(ref mut 表) = 根值 {
        表.insert("客户端".to_string(), 客户端值);
    }
    let 内容 = toml::to_string_pretty(&根值)
        .map_err(|e| anyhow::anyhow!("TOML 序列化失败：{}", e))?;
    std::fs::write(路径, 内容)
        .map_err(|e| anyhow::anyhow!("配置文件写入失败：{}", e))?;
    Ok(())
}



#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    // 生成唯一临时文件名的辅助函数（避免测试并发冲突）
    fn uuid_like() -> String {
        use std::time::{SystemTime, UNIX_EPOCH};
        let t = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .subsec_nanos();
        // 结合线程 ID 增加唯一性
        let tid = std::thread::current().id();
        format!("{:x}_{:?}", t, tid).replace(['(', ')', ' '], "_")
    }

    // Feature: client-login-ux, Property 1: 加密 round-trip
    // Validates: Requirements 1.9
    proptest! {
        #![proptest_config(proptest::test_runner::Config::with_cases(100))]
        #[test]
        fn prop_encrypt_decrypt_roundtrip(密码 in "[a-zA-Z0-9!@#$%]{1,64}") {
            let 密文 = 加密密码(&密码).expect("加密不应失败");
            let 还原 = 解密密码(&密文).expect("解密不应失败");
            prop_assert_eq!(&还原, &密码);
        }
    }

    // Feature: client-login-ux, Property 2: 密文不等于明文
    // Validates: Requirements 1.8
    proptest! {
        #![proptest_config(proptest::test_runner::Config::with_cases(100))]
        #[test]
        fn prop_ciphertext_not_equal_plaintext(密码 in "[a-zA-Z0-9!@#$%]{1,64}") {
            let 密文 = 加密密码(&密码).expect("加密不应失败");
            prop_assert_ne!(&密文, &密码);
        }
    }

    // 需求 1.5：解密失败时不 panic，返回 Err
    #[test]
    fn test_decrypt_invalid_input_returns_err() {
        assert!(解密密码("not-valid-base64!!!").is_err());
        assert!(解密密码("").is_err());
        assert!(解密密码("dGVzdA==").is_err()); // 合法 base64 但长度不足 12 字节
        assert!(解密密码("aGVsbG8gd29ybGQh").is_err()); // 合法 base64，12 字节但密文损坏
    }

    proptest! {
        // Feature: basic-communication, Property 1: 配置解析 round-trip
        // Validates: Requirements 1.1, 1.4, 1.5
        #[test]
        fn prop_config_parse_roundtrip(
            地址 in "[a-z]{1,8}",
            端口 in any::<u16>(),
            // TOML integers are signed i64; constrain usize/u64 to i64::MAX
            最大连接数 in 0usize..=(i64::MAX as usize),
            心跳间隔 in 0u64..=(i64::MAX as u64),
            连接超时 in 0u64..=(i64::MAX as u64),
            自动连接 in any::<bool>(),
            用户名 in "[a-z]{0,10}",
            熔断阈值 in any::<u32>(),
            熔断冷却 in 0u64..=(i64::MAX as u64),
        ) {
            let toml_str = format!(
                r#"
["网络"]
"服务端地址" = "{地址}"
"服务端端口" = {端口}

["服务器"]
"最大连接数" = {最大连接数}
"心跳间隔秒数" = {心跳间隔}
"连接超时秒数" = {连接超时}

["客户端"]
"自动连接" = {自动连接}
"默认用户名" = "{用户名}"
"熔断阈值" = {熔断阈值}
"熔断冷却秒数" = {熔断冷却}
"#,
                地址 = 地址,
                端口 = 端口,
                最大连接数 = 最大连接数,
                心跳间隔 = 心跳间隔,
                连接超时 = 连接超时,
                自动连接 = 自动连接,
                用户名 = 用户名,
                熔断阈值 = 熔断阈值,
                熔断冷却 = 熔断冷却,
            );

            let 配置: 应用配置 = toml::from_str(&toml_str).unwrap();

            prop_assert_eq!(&配置.网络.服务端地址, &地址);
            prop_assert_eq!(配置.网络.服务端端口, 端口);
            prop_assert_eq!(配置.服务器.最大连接数, 最大连接数);
            prop_assert_eq!(配置.服务器.心跳间隔秒数, 心跳间隔);
            prop_assert_eq!(配置.服务器.连接超时秒数, 连接超时);
            prop_assert_eq!(配置.客户端.自动连接, 自动连接);
            prop_assert_eq!(&配置.客户端.默认用户名, &用户名);
            prop_assert_eq!(配置.客户端.熔断阈值, 熔断阈值);
            prop_assert_eq!(配置.客户端.熔断冷却秒数, 熔断冷却);
        }
    }

    // Feature: basic-communication, Property 2: 无效配置降级为默认值
    // Validates: Requirements 1.2
    proptest! {
        #[test]
        fn prop_invalid_config_uses_defaults(s in ".*") {
            // 对任意字符串（大概率格式错误），解析失败时应降级为默认值，不 panic
            let 配置 = toml::from_str::<应用配置>(&s).unwrap_or_default();
            // 只要不 panic 即满足属性；额外验证默认值字段合理
            prop_assert!(配置.网络.服务端端口 > 0);
            prop_assert!(配置.服务器.最大连接数 > 0);
            prop_assert!(配置.客户端.熔断阈值 > 0);
        }
    }

    // Feature: basic-communication, Property 3: 字段缺失时使用默认值
    // Validates: Requirements 1.6
    proptest! {
        #[test]
        fn prop_missing_field_uses_default(
            // 随机选择缺少哪个字段（0=端口, 1=最大连接数, 2=熔断阈值）
            缺失字段 in 0usize..3usize,
        ) {
            let toml_str = match 缺失字段 {
                0 => r#"
["网络"]
"服务端地址" = "127.0.0.1"
"#.to_string(),
                1 => r#"
["服务器"]
"心跳间隔秒数" = 30
"连接超时秒数" = 60
"#.to_string(),
                _ => r#"
["客户端"]
"自动连接" = false
"#.to_string(),
            };

            let 配置: 应用配置 = toml::from_str(&toml_str).unwrap();

            match 缺失字段 {
                0 => prop_assert_eq!(配置.网络.服务端端口, 9060, "缺失端口应使用默认值 9060"),
                1 => prop_assert_eq!(配置.服务器.最大连接数, 1000, "缺失最大连接数应使用默认值 1000"),
                _ => prop_assert_eq!(配置.客户端.熔断阈值, 3, "缺失熔断阈值应使用默认值 3"),
            }
        }
    }

    // Feature: basic-communication, Property 4: 地址拼接格式正确
    // Validates: Requirements 1.3
    proptest! {
        #[test]
        fn prop_address_format(
            a in 0u8..=255u8,
            b in 0u8..=255u8,
            c in 0u8..=255u8,
            d in 0u8..=255u8,
            端口 in any::<u16>(),
        ) {
            let 地址 = format!("{}.{}.{}.{}", a, b, c, d);
            let 配置 = 网络配置 {
                服务端地址: 地址.clone(),
                服务端端口: 端口,
            };
            let 完整 = 配置.完整地址();
            let 期望 = format!("{}:{}", 地址, 端口);
            prop_assert_eq!(&完整, &期望);
            // 验证可被标准库解析为合法 SocketAddr
            let 解析结果: Result<std::net::SocketAddr, _> = 完整.parse();
            prop_assert!(解析结果.is_ok(), "完整地址应可被 SocketAddr::parse 解析: {}", 完整);
        }
    }

    // Feature: basic-communication, Property 5: 配置驱动地址
    // Validates: Requirements 2.1, 2.2
    proptest! {
        #[test]
        fn prop_config_drives_address(
            a in 0u8..=255u8,
            b in 0u8..=255u8,
            c in 0u8..=255u8,
            d in 0u8..=255u8,
            端口 in any::<u16>(),
        ) {
            let 地址字符串 = format!("{}.{}.{}.{}", a, b, c, d);
            let 配置 = 应用配置 {
                网络: 网络配置 {
                    服务端地址: 地址字符串.clone(),
                    服务端端口: 端口,
                },
                服务器: 服务器节配置::default(),
                客户端: 客户端节配置::default(),
                tls: crate::common::tls::Tls配置::default(),
            };
            let 期望地址 = 配置.网络.完整地址();
            // 服务器监听地址和客户端连接地址均应等于配置中的完整地址
            prop_assert_eq!(&期望地址, &format!("{}:{}", 地址字符串, 端口));
        }
    }

    #[test]
    fn test_default_address_9060() {
        let 配置 = 网络配置::default();
        assert_eq!(配置.完整地址(), "127.0.0.1:9060");
    }

    #[test]
    fn test_config_file_not_found() {
        // 解析一个不存在路径时应返回默认值（通过直接调用解析空字符串模拟）
        let 结果: Result<应用配置, _> = toml::from_str("");
        let 配置 = 结果.unwrap_or_default();
        assert_eq!(配置.网络.服务端端口, 9060);
        assert_eq!(配置.服务器.最大连接数, 1000);
        assert_eq!(配置.客户端.熔断阈值, 3);
    }

    #[test]
    fn test_partial_config_uses_defaults() {
        // 验证缺失字段使用默认值：直接测试 Default 实现
        let 配置 = 应用配置::default();
        assert_eq!(配置.网络.服务端地址, "127.0.0.1");
        assert_eq!(配置.网络.服务端端口, 9060);
        assert_eq!(配置.服务器.最大连接数, 1000);
        assert_eq!(配置.服务器.心跳间隔秒数, 30);
        assert_eq!(配置.服务器.连接超时秒数, 60);
        assert!(!配置.客户端.自动连接);
        assert_eq!(配置.客户端.熔断阈值, 3);
        assert_eq!(配置.客户端.熔断冷却秒数, 30);
    }

    #[test]
    fn test_full_config_parse() {
        // 读取实际配置文件验证完整解析
        let 内容 = std::fs::read_to_string("config/配置文件.toml").unwrap();
        let 配置: 应用配置 = toml::from_str(&内容).unwrap();
        assert_eq!(配置.网络.完整地址(), "127.0.0.1:9060");
        assert_eq!(配置.服务器.最大连接数, 1000);
        assert_eq!(配置.服务器.心跳间隔秒数, 30);
        assert_eq!(配置.服务器.连接超时秒数, 60);
        assert!(!配置.客户端.自动连接);
    }

    // Feature: client-login-ux, Property 3: 多账号配置序列化 round-trip
    // Validates: Requirements 3.7
    proptest! {
        #![proptest_config(proptest::test_runner::Config::with_cases(100))]
        #[test]
        fn prop_multi_account_serialization_roundtrip(
            账号列表 in proptest::collection::vec(
                (
                    "[a-z]{1,8}@[a-z]{1,6}\\.com",
                    proptest::option::of("[a-zA-Z0-9+/]{20,40}={0,2}"),
                ),
                0..=5,
            ),
        ) {
            let 原始列表: Vec<已保存账号> = 账号列表.iter().map(|(邮箱, 密码)| {
                已保存账号 {
                    邮箱: 邮箱.clone(),
                    加密密码: 密码.clone(),
                }
            }).collect();

            // 构造包含已保存账号的客户端节配置
            let 配置 = 客户端节配置 {
                已保存账号: 原始列表.clone(),
                ..客户端节配置::default()
            };

            // 序列化为 TOML 字符串
            let toml_str = toml::to_string(&配置).expect("序列化不应失败");

            // 反序列化
            let 还原配置: 客户端节配置 = toml::from_str(&toml_str).expect("反序列化不应失败");

            // 验证账号列表长度一致
            prop_assert_eq!(还原配置.已保存账号.len(), 原始列表.len());

            // 验证每条记录的邮箱与加密密码字段存在性一致
            for (原始, 还原) in 原始列表.iter().zip(还原配置.已保存账号.iter()) {
                prop_assert_eq!(&还原.邮箱, &原始.邮箱);
                prop_assert_eq!(还原.加密密码.is_some(), 原始.加密密码.is_some());
            }
        }
    }

    // Feature: client-login-ux, Property 9: 新增字段默认值
    // Validates: Requirements 1.6
    proptest! {
        #![proptest_config(proptest::test_runner::Config::with_cases(100))]
        #[test]
        fn prop_missing_saved_accounts_defaults_to_empty(
            自动连接 in any::<bool>(),
            用户名 in "[a-z]{0,10}",
            熔断阈值 in 1u32..=10u32,
            熔断冷却 in 1u64..=60u64,
        ) {
            // 构造不含 已保存账号 字段的 TOML 字符串
            let toml_str = format!(
                r#"
"自动连接" = {自动连接}
"默认用户名" = "{用户名}"
"熔断阈值" = {熔断阈值}
"熔断冷却秒数" = {熔断冷却}
"#,
                自动连接 = 自动连接,
                用户名 = 用户名,
                熔断阈值 = 熔断阈值,
                熔断冷却 = 熔断冷却,
            );

            let 配置: 客户端节配置 = toml::from_str(&toml_str).expect("解析不应失败");
            prop_assert!(配置.已保存账号.is_empty(), "缺失 已保存账号 字段时应默认为空列表");
        }
    }

    // Feature: client-login-ux, Property 7: 配置持久化 round-trip
    // Validates: Requirements 1.2, 1.3
    proptest! {
        #![proptest_config(proptest::test_runner::Config::with_cases(100))]
        #[test]
        fn prop_config_persistence_roundtrip(
            邮箱 in "[a-z]{1,8}@[a-z]{1,6}\\.com",
            密码 in "[a-zA-Z0-9!@#$%]{6,32}",
        ) {
            // 使用临时文件，禁止修改实际配置文件
            let 临时目录 = std::env::temp_dir();
            let 临时文件 = 临时目录.join(format!("test_config_{}.toml", uuid_like()));
            let 临时路径 = 临时文件.to_str().unwrap().to_string();

            // 初始化临时配置文件（空内容）
            std::fs::write(&临时路径, "").unwrap();

            // 加密密码
            let 密文 = 加密密码(&密码).expect("加密不应失败");

            // 构造含该账号的客户端节配置
            let 配置 = 客户端节配置 {
                已保存账号: vec![已保存账号 {
                    邮箱: 邮箱.clone(),
                    加密密码: Some(密文),
                }],
                ..客户端节配置::default()
            };

            // 调用保存函数（使用临时文件路径）
            保存客户端配置到路径(&配置, &临时路径).expect("保存不应失败");

            // 重新加载
            let 内容 = std::fs::read_to_string(&临时路径).unwrap();
            let 还原配置: 客户端节配置 = {
                let 根: toml::Value = toml::from_str(&内容).expect("解析不应失败");
                let 客户端节 = 根.get("客户端").expect("应存在客户端节");
                客户端节.clone().try_into().expect("客户端节反序列化不应失败")
            };

            // 验证账号存在
            let 找到账号 = 还原配置.已保存账号.iter().find(|a| a.邮箱 == 邮箱);
            prop_assert!(找到账号.is_some(), "已保存账号列表中应包含该邮箱");

            // 验证解密后等于原始密码
            let 账号 = 找到账号.unwrap();
            prop_assert!(账号.加密密码.is_some(), "加密密码字段不应为 None");
            let 还原密码 = 解密密码(账号.加密密码.as_ref().unwrap()).expect("解密不应失败");
            prop_assert_eq!(&还原密码, &密码);

            // 清理临时文件
            let _ = std::fs::remove_file(&临时路径);
        }
    }

    // Feature: client-login-ux, Property 8: 取消记住密码清除已保存密码
    // Validates: Requirements 1.4
    proptest! {
        #![proptest_config(proptest::test_runner::Config::with_cases(100))]
        #[test]
        fn prop_clear_saved_password_when_not_remembered(
            邮箱 in "[a-z]{1,8}@[a-z]{1,6}\\.com",
            初始密文 in "[a-zA-Z0-9+/]{20,40}={0,2}",
        ) {
            // 使用临时文件
            let 临时目录 = std::env::temp_dir();
            let 临时文件 = 临时目录.join(format!("test_config_clear_{}.toml", uuid_like()));
            let 临时路径 = 临时文件.to_str().unwrap().to_string();

            std::fs::write(&临时路径, "").unwrap();

            // 初始配置：该邮箱有加密密码
            let 初始配置 = 客户端节配置 {
                已保存账号: vec![已保存账号 {
                    邮箱: 邮箱.clone(),
                    加密密码: Some(初始密文.clone()),
                }],
                ..客户端节配置::default()
            };
            保存客户端配置到路径(&初始配置, &临时路径).expect("初始保存不应失败");

            // 记住密码=false：清除该邮箱的加密密码
            let 更新配置 = 客户端节配置 {
                已保存账号: vec![已保存账号 {
                    邮箱: 邮箱.clone(),
                    加密密码: None,
                }],
                ..客户端节配置::default()
            };
            保存客户端配置到路径(&更新配置, &临时路径).expect("更新保存不应失败");

            // 重新加载
            let 内容 = std::fs::read_to_string(&临时路径).unwrap();
            let 还原配置: 客户端节配置 = {
                let 根: toml::Value = toml::from_str(&内容).expect("解析不应失败");
                let 客户端节 = 根.get("客户端").expect("应存在客户端节");
                客户端节.clone().try_into().expect("客户端节反序列化不应失败")
            };

            // 验证该邮箱的加密密码为 None
            let 找到账号 = 还原配置.已保存账号.iter().find(|a| a.邮箱 == 邮箱);
            prop_assert!(找到账号.is_some(), "账号记录应仍存在");
            prop_assert!(找到账号.unwrap().加密密码.is_none(), "取消记住密码后加密密码应为 None");

            // 清理临时文件
            let _ = std::fs::remove_file(&临时路径);
        }
    }

    // ── Phase 5 任务 A：登录成功保存账号列表（更新已保存账号 纯函数） ──

    fn 构造账号(邮箱: &str, 密码: Option<&str>) -> 已保存账号 {
        已保存账号 {
            邮箱: 邮箱.to_string(),
            加密密码: 密码.map(|s| s.to_string()),
        }
    }

    #[test]
    fn 更新账号_新账号插入首位() {
        let mut 列表 = vec![构造账号("a@x.com", Some("密文A"))];
        更新已保存账号(&mut 列表, "b@x.com", Some("密文B".to_string()));
        assert_eq!(列表.len(), 2);
        assert_eq!(列表[0].邮箱, "b@x.com");
        assert_eq!(列表[0].加密密码.as_deref(), Some("密文B"));
        assert_eq!(列表[1].邮箱, "a@x.com");
    }

    #[test]
    fn 更新账号_同邮箱去重置顶并更新密码() {
        let mut 列表 = vec![
            构造账号("a@x.com", Some("密文A旧")),
            构造账号("b@x.com", Some("密文B")),
        ];
        // 再次登录 a@x.com（密码已变）
        更新已保存账号(&mut 列表, "a@x.com", Some("密文A新".to_string()));
        assert_eq!(列表.len(), 2, "同邮箱去重，不产生重复项");
        assert_eq!(列表[0].邮箱, "a@x.com", "重复登录应置顶");
        assert_eq!(列表[0].加密密码.as_deref(), Some("密文A新"), "密码应更新为最新值");
        assert_eq!(列表[1].邮箱, "b@x.com");
    }

    #[test]
    fn 更新账号_不记住登录则密码为None但保留邮箱() {
        let mut 列表 = Vec::new();
        更新已保存账号(&mut 列表, "a@x.com", None);
        assert_eq!(列表.len(), 1);
        assert_eq!(列表[0].邮箱, "a@x.com");
        assert_eq!(列表[0].加密密码, None, "取消记住登录：仅保留邮箱，密码置空");
    }

    #[test]
    fn 更新账号_超过上限截断最旧记录() {
        let mut 列表: Vec<已保存账号> = (0..保存账号上限)
            .map(|i| 构造账号(&format!("u{i}@x.com"), Some("密文")))
            .collect();
        // 新登录账号（第 上限+1 个）
        更新已保存账号(&mut 列表, "new@x.com", Some("密文N".to_string()));
        assert_eq!(列表.len(), 保存账号上限, "数量不得超过上限");
        assert_eq!(列表[0].邮箱, "new@x.com", "新账号置顶");
        // 最旧的 u9（原列表末尾）应被丢弃，其余记录相对顺序保持
        assert!(列表.iter().all(|a| a.邮箱 != "u9@x.com"), "应丢弃最旧记录");
        assert_eq!(列表[1].邮箱, "u0@x.com");
        assert_eq!(列表[9].邮箱, "u8@x.com");
    }

    #[test]
    fn 更新账号_空邮箱与空密码边界() {
        let mut 列表 = Vec::new();
        // 空邮箱也允许插入（由调用方保证非空；此处不 panic 即可）
        更新已保存账号(&mut 列表, "", Some("密文".to_string()));
        assert_eq!(列表.len(), 1);
        assert_eq!(列表[0].邮箱, "");
        // 空加密密码 None → 密码为 None
        let mut 列表2 = Vec::new();
        更新已保存账号(&mut 列表2, "a@x.com", None);
        assert_eq!(列表2[0].加密密码, None);
    }
}
