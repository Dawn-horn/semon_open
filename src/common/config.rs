use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Key, Nonce,
};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

// ── 旧密文（存量）的**只读**兼容路径 ────────────────────────────────────────
//
// ★ `t226`（`VULN-006` 残留 ＋ `T-24` 收口）：**本模块不再具备"把口令变成密文"的能力** ——
//   可逆写入原语（`加密密码`）已**整体删除**；现存能力**只有**下面两条：
//   ① [`读取旧密文口令`] —— **全仓唯一**的旧密文读取入口（只用于旧数据迁移 / 兼容读取）；
//   ② [`解密旧密文_按密钥`] —— **全仓唯一**的 AES 解密点（`P-15`）。
//   ⇒ 「写」的路已经消失；剩下的是"读得动旧配置"（否则老用户升级后配置读不动、账号消失）。

/// 机器派生密钥 —— ★ `t226` 起**只用于旧密文的兼容读取**（原加密路径已删除）。
/// 注意：它的存在**不构成写入能力** —— 本文件里使用它的只有 [`解密旧密文`] 一处。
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

/// ★ `t226`（`VULN-006` 残留 ＋ `T-24` 收口）：**旧密文的唯一读取入口**（`P-15`）。
///
/// **为什么是"只读"的**：本 crate 在 `t226` **删除**了可逆写入原语 ⇒ **没有任何路径**能把口令
/// **写**成密文（新增写入点不可能经由本函数产生 —— 它只**返回明文**）。
///
/// **唯一合法用途 = 旧数据迁移 / 兼容读取**（`t188` / `t189` 口径）：旧配置里 [`已保存账号`] 的
/// 存量字段仍照常解析（`skip_serializing_if` 表达的是"不再新增写入"，**不是**"读不动"），
/// 这里把它解进 [`受保护口令`]（**不额外留一份明文 `String` 副本**，与 `t186` 的载体约定一致）。
///
/// **失败一律 `None`**（不 `panic`、不外泄 `Err`）：缺失 / 损坏 / 异构密钥的旧密文只降级为
/// "需要手输"，**不得**让调用方因此丢掉整个账号记录。
pub fn 读取旧密文口令(账号: &已保存账号) -> Option<受保护口令> {
    let 密文 = 账号.加密密码.as_deref()?;
    if 密文.is_empty() {
        return None;
    }
    解密旧密文(密文).ok().map(接管口令)
}

/// 旧密文的**唯一解密实现**（私有 ⇒ 全仓解密点 = **1**，`P-15`）。
/// 密钥 = 机器派生（[`派生机器密钥`]）—— 这是**只读兼容路径**，不构成写入能力。
fn 解密旧密文(密文: &str) -> Result<String, anyhow::Error> {
    解密旧密文_按密钥(密文, &派生机器密钥())
}

/// AES-256-GCM 解密核心：**密钥由调用方注入** ⇒ 可以**不重新引入任何加密能力**就做
/// **已知答案测试**（固定密钥 ＋ 固定向量，见 `vuln006_旧密文解密_已知答案`）。
///
/// **存量存储格式（不得更改）**：`base64(nonce(12B) ‖ ciphertext ‖ tag(16B))` ——
/// 与 `aes-gcm` 的 `Aead::decrypt` 约定一致（**tag 在末 16 字节**，由 crate 自行分离）。
fn 解密旧密文_按密钥(
    密文: &str, 密钥字节: &[u8; 32]
) -> Result<String, anyhow::Error> {
    let 字节 = BASE64
        .decode(密文)
        .map_err(|e| anyhow::anyhow!("base64 解码失败：{}", e))?;
    if 字节.len() < 12 {
        anyhow::bail!("密文长度不足，无法分离 nonce");
    }
    let (nonce字节, 密文字节) = 字节.split_at(12);
    let 密钥 = Key::<Aes256Gcm>::from_slice(密钥字节);
    let cipher = Aes256Gcm::new(密钥);
    let nonce = Nonce::from_slice(nonce字节);
    let 明文字节 = cipher
        .decrypt(nonce, 密文字节)
        .map_err(|e| anyhow::anyhow!("AES-GCM 解密失败：{}", e))?;
    String::from_utf8(明文字节).map_err(|e| anyhow::anyhow!("UTF-8 解码失败：{}", e))
}

// ── ★ `t186`（VULN-013）：口令生命周期 与 自动登录前置 ────────────────────────

/// ★ `t186`（`VULN-013` ③）：**口令清零的唯一原语**（`P-15`）。
///
/// **为什么不是 `zeroize` crate**：`Cargo.toml` **不在本单 inScope**（不得新增依赖）
/// ⇒ 手写等价物：`write_volatile` 逐字节写 0 ＋ `compiler_fence`（阻止优化器把这段"死存储"删掉）。
/// 审计原文已把这条列为允许路径（"引入 `zeroize`/`secrecy` **或手写 `Drop` 清零"）。
///
/// **能力边界（如实标注，不夸大）**：本函数保证"这段内存被写成 0"，**不保证**：
/// ① 该内存此前没有被**别的副本**复制过（`String` 重新分配、TLS 写缓冲、内核 socket 缓冲）；
/// ② 历史上被交换到磁盘/休眠文件的副本。
/// ⇒ 它关掉的是"口令在本进程内的**驻留窗口**"，**不是**"擦除一切痕迹"。
pub fn 清零(缓冲: &mut [u8]) {
    use std::sync::atomic::{compiler_fence, Ordering};
    for 字节 in 缓冲.iter_mut() {
        // SAFETY：`字节` 是本调用方**独占**持有的合法可写引用；`write_volatile` 只写这一格
        //（不读旧值、不产生别名引用），且不在多线程共享状态上做非原子访问。
        unsafe { std::ptr::write_volatile(字节 as *mut u8, 0) };
    }
    compiler_fence(Ordering::SeqCst);
}

/// ★ `t186`（`VULN-013` ③）：**受保护口令** —— 口令在本 crate 内的唯一载体。
///
/// 三条不变量（结构上成立，不靠"记得写"）：
/// ① **不实现 `Debug`/`Display`/`Clone`** ⇒ 不可能被 `{:?}` / `{}` 写进日志（与 `VULN-012` 同族）；
/// ② `Drop` 走 [`清零`] ⇒ 任何退出路径（正常/`?` 提前返回/panic 展开）都清零；
/// ③ [`受保护口令::暴露`] 是**唯一**取值点，名字自带警示 ⇒ 审计时一眼可见谁取了明文。
#[derive(Default)]
pub struct 受保护口令 {
    字节: Vec<u8>,
}

impl 受保护口令 {
    pub fn 新(明文: &str) -> Self {
        Self {
            字节: 明文.as_bytes().to_vec(),
        }
    }

    /// 取明文 —— **唯一**取值点。调用方**不得**把它存进长生命周期结构（用完即弃）。
    pub fn 暴露(&self) -> &str {
        std::str::from_utf8(&self.字节).unwrap_or("")
    }

    pub fn 为空(&self) -> bool {
        self.字节.is_empty()
    }

    /// 主动清零（立刻关掉驻留窗口；`Drop` 只是**兜底**，不是唯一防线）
    pub fn 清零(&mut self) {
        清零(&mut self.字节);
        self.字节.clear();
    }
}

impl Drop for 受保护口令 {
    fn drop(&mut self) {
        清零(&mut self.字节);
    }
}

/// ★ `t186`（`VULN-013` ③）：**接管**一个 `String` 口令 —— 复制进 [`受保护口令`]，
/// 并把**原缓冲立刻清零**。
///
/// **为什么必须有它**：`String` 的 `Drop` **不清零**（只释放内存）⇒ 若只做"复制进受保护口令"，
/// 明文会以**第二份副本**留在已释放的堆内存里。本函数是"把口令从 `String` 迁进受保护载体"的
/// **唯一入口**（`P-15`）。
pub fn 接管口令(mut 明文: String) -> 受保护口令 {
    let 载体 = 受保护口令::新(&明文);
    // SAFETY：`明文` 按值传入 ⇒ 本函数**独占**它，不存在别名引用；
    // `as_bytes_mut` 只把缓冲区当可变字节切片用（长度/容量/UTF-8 有效性均不变），
    // 清零后立刻 `drop` ⇒ 不会读到"半清零"的字符串。
    unsafe { 清零(明文.as_bytes_mut()) };
    drop(明文);
    载体
}

// ── 自动登录前置（`VULN-013` ①/②）────────────────────────────────────────

/// 本构建是否存在**系统密钥库 / 受保护存储**后端（★ `t187`：由 `false` 改为**按平台**取值）。
///
/// **现役取值：Windows ／ macOS ⇒ `true`；其它平台（含 Linux）⇒ `false`** —— 与 `Cargo.toml` 里
/// **实际启用**的 `keyring` 后端（`windows-native` / `apple-native`）**一一对应**。
///
/// **为什么 Linux 仍是 `false`（如实标注，不是遗漏）**：`keyring` 的 Linux 后端
/// （`sync-secret-service`）把传递依赖 `dbus-secret-service` 钉在 **`4.0.0-rc.2`（预发布）**
/// 并拉入 `secret-service`/`zbus` 重型 DBus 栈 ⇒ **不达标、不纳入依赖树**（t187 取证结论）。
/// **未启用 = 视为不可用**：绝不"调用它再指望它成功"—— `keyring` 3.x 在**无后端**时可能落到
/// 进程内 mock（口令存**内存**却报告成功），那正是"自建弱加密"的同族风险 ⇒ 本条与
/// [`保存口令到密钥库`] 的分支判定**必须**同源（`P-15`）。
pub const 受保护存储可用: bool = cfg!(any(target_os = "windows", target_os = "macos"));

/// 密钥库里使用的**服务名**（唯一常量：不允许第二处写这个字面量，`P-15`）
pub const 密钥库服务名: &str = "semon";

/// 稳定错误码：自动登录未开启（默认态）
pub const 码_自动登录未开启: &str = "E_AUTOLOGIN_DISABLED";
/// 稳定错误码：自动登录缺**用户手势**解锁
pub const 码_需用户手势解锁: &str = "E_AUTOLOGIN_GESTURE_REQUIRED";
/// 稳定错误码：本构建/本平台**没有**可信凭据存储后端（不得自建弱加密替代）
pub const 码_无可信凭据存储: &str = "E_CREDSTORE_UNAVAILABLE";
/// 稳定错误码：密钥库里**没有**该账号的条目（⇒ 自动登录无从取凭据，fail-closed）
pub const 码_密钥库无条目: &str = "E_CREDSTORE_NO_ENTRY";

// ── ★ `t187`：系统密钥库读写（唯一入口；失败一律给稳定码，绝不回退明文/弱加密）──────

/// ★ `t196`（`T193-F2`）：**系统密钥库后端可用性的唯一 cfg 出口**（`P-15` 的正面用法）。
///
/// **为什么要有它**：`t193` 指出 `受保护存储可用`（常量里的 `cfg!(…)`）与三个密钥库函数里各自的
/// `#[cfg(any(target_os…))]` 是**两条可独立漂移的登记源**。`#[cfg]` 是**编译期属性**、无法参数化
/// （也不允许为此新增依赖 / 加 Cargo feature —— `Cargo.toml` 不在 inScope），
/// ⇒ 唯一可行的收敛是：**把 cfg 收进这一对分支**，三个密钥库函数改成**只调用本函数**
///（自身不再写 cfg）⇒ **生产侧 cfg 出口数 = 1**。
///
/// 返回 `Result<(), String>` 而不是 `bool`：调用方 `?` 之后**同一段代码**在"有后端 / 无后端"
/// 两条路径上都编译，且无后端时**恒 `Err(码_无可信凭据存储)`** ⇒ **fail-closed**（绝不降级到
/// 明文或自建加密）。可用性与常量的一致性由测试 `vuln013_受保护存储可用与后端gate同源` **机器钉死**。
#[cfg(any(target_os = "windows", target_os = "macos"))]
fn 密钥库后端可用() -> Result<(), String> {
    Ok(())
}

/// 无后端平台（含 Linux）：恒 `Err` ⇒ 调用方 fail-closed（同 [`受保护存储可用`] 的取值来源）
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn 密钥库后端可用() -> Result<(), String> {
    Err(format!(
        "{}：本平台未启用系统密钥库后端（不得回退明文/自建加密）",
        码_无可信凭据存储
    ))
}

/// ★ `t187`（`VULN-013` ② 的真解法）：把口令写进**操作系统密钥库**
/// （Windows Credential Manager ／ macOS Keychain）。
///
/// **fail-closed**：任何一种失败都以 `Err(带稳定码的文案)` 返回，调用方**不得**改存明文
/// 或"自建加密"（那是审计明确禁止的降级）。平台未启用后端 ⇒ [`码_无可信凭据存储`]
///（由 [`密钥库后端可用`] 统一判定 —— `t196` 起本函数**不再自带 cfg**）。
pub fn 保存口令到密钥库(账户: &str, 口令: &str) -> Result<(), String> {
    密钥库后端可用()?;
    let 条目 = keyring::Entry::new(密钥库服务名, 账户)
        .map_err(|e| format!("{}：创建密钥库条目失败: {}", 码_无可信凭据存储, e))?;
    条目
        .set_password(口令)
        .map_err(|e| format!("{}：写入密钥库失败: {}", 码_无可信凭据存储, e))
}

/// 从系统密钥库读口令 —— 返回 [`受保护口令`]（**不额外留一份明文副本**）。
///
/// 无条目与"密钥库不可用"是**两种**情形，各给稳定码（调用方据此决定"提示用户手动登录"
/// 还是"报环境问题"）。
pub fn 读取口令从密钥库(账户: &str) -> Result<受保护口令, String> {
    密钥库后端可用()?;
    let 条目 = keyring::Entry::new(密钥库服务名, 账户)
        .map_err(|e| format!("{}：创建密钥库条目失败: {}", 码_无可信凭据存储, e))?;
    match 条目.get_password() {
        // ★ 用 `接管口令`（**不是** `受保护口令::新`）：前者会把密钥库返回的那个
        // `String` 缓冲**立刻清零**，后者只复制 ⇒ 明文会以第二份副本留在堆上。
        Ok(明文) => Ok(接管口令(明文)),
        Err(keyring::Error::NoEntry) => Err(format!(
            "{}：密钥库里没有该账号的条目（请手动登录一次以写入）",
            码_密钥库无条目
        )),
        Err(e) => Err(format!("{}：读取密钥库失败: {}", 码_无可信凭据存储, e)),
    }
}

/// 从系统密钥库删除口令（注销"记住登录"/轮换凭据用；同样给稳定码）
pub fn 删除口令从密钥库(账户: &str) -> Result<(), String> {
    密钥库后端可用()?;
    let 条目 = keyring::Entry::new(密钥库服务名, 账户)
        .map_err(|e| format!("{}：创建密钥库条目失败: {}", 码_无可信凭据存储, e))?;
    match 条目.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(format!("{}：删除密钥库条目失败: {}", 码_无可信凭据存储, e)),
    }
}

/// ★ `t187`（`VULN-013` ③ 的收口）：把**已在别处驻留**的 `String` 就地清零。
///
/// **为什么需要它**：`String::drop` **不清零**（只释放）⇒ UI 资源里"用户刚敲进去的口令"
/// 在写入密钥库之后仍会以明文残留在堆上，直到该内存被复用。本函数是这种"就地收尾"的
/// **唯一**入口（`P-15`）。
pub fn 清零字符串(文本: &mut String) {
    // SAFETY：`文本` 由调用方以 `&mut` **独占**借用 ⇒ 不存在别名引用；
    // `as_bytes_mut` 只把缓冲区当可变字节切片（长度/容量/UTF-8 有效性均不变），
    // 清零后立刻 `clear()` ⇒ 不会对外暴露"半清零"的字符串。
    unsafe { 清零(文本.as_bytes_mut()) };
    文本.clear();
}

/// 判定内核 —— **把"后端可用性"作为参数**传入 ⇒ 「可用/不可用」两个分支都能被**单测**
/// （`P-23`：判定面不因编译平台而消失）。
fn 自动登录判定_按后端(
    配置: &客户端节配置,
    已手势解锁: bool,
    后端可用: bool,
) -> Result<(), &'static str> {
    if !配置.自动连接 {
        return Err(码_自动登录未开启);
    }
    if !已手势解锁 {
        return Err(码_需用户手势解锁);
    }
    if !后端可用 {
        return Err(码_无可信凭据存储);
    }
    Ok(())
}

/// ★ `t186`（`VULN-013` ①/②，`t187` 起**已接线**）：**自动登录前置判定**
/// （_**唯一**_ 判定点 = 内核 ＋ 本平台实际可用性）。
///
/// 允许自动登录必须**同时**满足（缺一即拒，各给**稳定码**）：
/// 1. 配置显式开启（`自动连接`）—— 默认 `false`（见 `Default for 客户端节配置` 与
///    `vuln013_自动登录默认关闭`）；
/// 2. **已经过一次用户手势解锁**（`已手势解锁`）—— 审计原文是「需要**用户手势或本地密钥解锁**」：
///    `t187` 起，调用方（`ui::启动自动登录`）以"**凭据确实取自系统密钥库**"作为"本地密钥解锁"
///    的判据传入 `true`；口令**不再**来自本地弱加密副本；
/// 3. 存在系统密钥库/受保护存储后端（[`受保护存储可用`]，`t187` 起按平台取真值）。
///
/// **为什么第 3 条是硬条件**：`VULN-013` 的链条是"**无手势** ＋ **回环明文被策略放行**"⇒
/// 凭据在**没有任何身份约束**的链路上交出。若用"机器可推导的密钥加密后落盘"当凭据存储，
/// 只是把口令的**载体**换了个地方，威胁（同机任意进程）**一点没变** ⇒ 审计的原话是
/// "**不得自建弱加密**"。
///
/// **接线（`t187`）**：调用点 = `src/client/ui/mod.rs::启动自动登录`；无手势建连走
/// `network::连接传输_无手势凭据`（经由 `GUI指令::自动登录`，见 `network_task.rs`）。
pub fn 自动登录是否允许(配置: &客户端节配置, 已手势解锁: bool) -> Result<(), &'static str> {
    自动登录判定_按后端(配置, 已手势解锁, 受保护存储可用)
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

    // ★ `t226`（`VULN-006` 残留 ＋ `T-24` 收口）：可逆写入原语已**删除** ⇒ 原来那两条"加密 round-trip"
    //   性质测试（`prop_encrypt_decrypt_roundtrip` / `prop_ciphertext_not_equal_plaintext`）的**被测对象
    //   已不存在**（要它们继续跑就得把加密器塞回来 ⇒ 与本单验收点直接冲突）⇒ 换成**已知答案测试（KAT）**：
    //   向量固定、与机器无关，既能证明"旧密文仍解得开"，又不给仓里留任何加密路径。

    /// **已知答案测试（KAT）**：固定密钥 ＋ 固定向量 ⇒ **不经任何加密器**也能验证"旧密文读得动"。
    ///
    /// 向量（由 AES-256-GCM 标准语义离线生成，`base64(nonce ‖ ct ‖ tag)`、`54` B，与机器密钥无关）：
    /// `密钥 = 0x00..0x1f`、`nonce = 0x00..0x0b`、明文 = `t226-kat-legacy-ciphertext`。
    ///
    /// **可失败**：把密钥任一字节改掉 ⇒ GCM tag 校验不过 ⇒ 必须 `Err`（不是"永远通过"）。
    #[test]
    fn vuln006_旧密文解密_已知答案() {
        let 密钥: [u8; 32] = [
            0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
            24, 25, 26, 27, 28, 29, 30, 31,
        ];
        let 向量 = "AAECAwQFBgcICQoLMzDkLeiOo2+gLfLs0IoBQOC/91yVCSsZQBPy3K6DZ+RxLoUPMy9LsWPt";
        assert_eq!(
            解密旧密文_按密钥(向量, &密钥).expect("KAT 向量必须解得开"),
            "t226-kat-legacy-ciphertext"
        );
        let mut 错密钥 = 密钥;
        错密钥[0] ^= 1;
        assert!(
            解密旧密文_按密钥(向量, &错密钥).is_err(),
            "换一个字节的密钥必须因 GCM tag 校验而 `Err`（否则本测试无判别力）"
        );
    }

    // 需求 1.5：解密失败时不 panic，返回 `Err`（口径 = 旧密文读取的**唯一**解密实现）
    #[test]
    fn test_decrypt_invalid_input_returns_err() {
        let 密钥 = [0u8; 32];
        assert!(解密旧密文_按密钥("not-valid-base64!!!", &密钥).is_err());
        assert!(解密旧密文_按密钥("", &密钥).is_err());
        assert!(解密旧密文_按密钥("dGVzdA==", &密钥).is_err()); // 合法 base64 但长度不足 12 字节
        assert!(解密旧密文_按密钥("aGVsbG8gd29ybGQh", &密钥).is_err()); // 12 字节但密文损坏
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
            // P-2（结构体加字段不得断测试）：**不得列举字段全集**，未被本用例断言的字段
            // 一律交给 `..Default::default()`。历史：`tls` 字段新增时此处因使用完整字面量
            // 触发 E0063，导致整个测试目标编不过（T-26）；当时是在此处**补一个字段**收场
            //（补丁）—— 再加第二个字段仍会断。解耦才是根治。
            let 配置 = 应用配置 {
                网络: 网络配置 {
                    服务端地址: 地址字符串.clone(),
                    服务端端口: 端口,
                },
                ..应用配置::default()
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
        // 完整配置解析不依赖被 git 忽略的本机配置。
        let 内容 = r#"
["网络"]
"服务端地址" = "127.0.0.1"
"服务端端口" = 9060
["服务器"]
"最大连接数" = 1000
"心跳间隔秒数" = 30
"连接超时秒数" = 60
["客户端"]
"自动连接" = false
"熔断阈值" = 3
"熔断冷却秒数" = 30
"#;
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
    //
    // ★ `t226`：原测试用**已删除的加密原语**（`加密密码` ＋ 明文）现场造密文 ⇒ 改为用
    //   **不透明存量密文 fixture**（固定 base64，与机器密钥无关）验证：`持久化逐字保留` ＋
    //   `读取入口 fail-closed`。**不得**为了这条测试把加密器塞回来（那是本单验收点的反面）。
    proptest! {
        #![proptest_config(proptest::test_runner::Config::with_cases(100))]
        #[test]
        fn prop_config_persistence_roundtrip(
            邮箱 in "[a-z]{1,8}@[a-z]{1,6}\\.com"
        ) {
            // 使用临时文件，禁止修改实际配置文件
            let 临时目录 = std::env::temp_dir();
            let 临时文件 = 临时目录.join(format!("test_config_{}.toml", uuid_like()));
            let 临时路径 = 临时文件.to_str().unwrap().to_string();

            // 初始化临时配置文件（空内容）
            std::fs::write(&临时路径, "").unwrap();

            // 存量密文 fixture（不透明串；`t226` 起**没有任何**生产写入点会产出这种串）
            let 存量密文 = "bm90LWEtcmVhbC1jaXBoZXJ0ZXh0";

            // 构造含该账号的客户端节配置
            let 配置 = 客户端节配置 {
                已保存账号: vec![已保存账号 {
                    邮箱: 邮箱.clone(),
                    加密密码: Some(存量密文.to_string()),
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

            // 验证存量字段**逐字保留**（本单只退役"写入能力"，不改存量字段语义）
            let 账号 = 找到账号.unwrap();
            prop_assert_eq!(
                账号.加密密码.as_deref(),
                Some(存量密文),
                "存量密文字段必须逐字保留"
            );
            // 读取入口对"异构密钥的旧密文"必须 fail-closed（`None`），**不得 panic**
            prop_assert!(
                读取旧密文口令(账号).is_none(),
                "非本机密钥的旧密文必须只降级为 None"
            );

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
    fn 更新账号_不记住登录则密码为none但保留邮箱() {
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

    // ── ★ `t186`：`VULN-013`（自动登录前置 ＋ 口令清零）──────────────────────────

    /// ① **默认关闭**：`自动连接` 默认必须是 `false`，且默认配置下自动登录判定**拒绝**
    #[test]
    fn vuln013_自动登录默认关闭() {
        let 默认 = 客户端节配置::default();
        assert!(!默认.自动连接, "`自动连接` 默认必须为 false（VULN-013 修复项 1）");
        // 即便"已解锁手势"，默认态也必须以"未开启"为**第一个**拒绝理由（顺序判据）
        assert_eq!(
            自动登录是否允许(&默认, true),
            Err(码_自动登录未开启),
            "默认配置下自动登录必须被拒，且理由是『未开启』"
        );
        assert_eq!(自动登录是否允许(&默认, false), Err(码_自动登录未开启));
    }

    /// ② 开启之后**仍需手势**；有手势之后**仍需可信凭据存储**（本构建没有 ⇒ 结构性不可用）
    #[test]
    fn vuln013_自动登录需手势与受保护存储() {
        let 开启 = 客户端节配置 {
            自动连接: true,
            ..客户端节配置::default()
        };
        assert_eq!(
            自动登录是否允许(&开启, false),
            Err(码_需用户手势解锁),
            "已开启但**没有用户手势** ⇒ 必须拒绝"
        );
        // 手势之后的判据必须**由 `受保护存储可用` 决定**（后端落地时本条自动跟随，
        // 但仍锁住"没有后端时不得放行"）
        let 手势后 = 自动登录是否允许(&开启, true);
        if 受保护存储可用 {
            assert_eq!(手势后, Ok(()), "有后端 ＋ 已开启 ＋ 有手势 ⇒ 允许");
        } else {
            assert_eq!(
                手势后,
                Err(码_无可信凭据存储),
                "**没有**系统密钥环/受保护存储 ⇒ 必须拒绝（不得用自建弱加密顶替）"
            );
        }
    }

    /// ③ 口令清零原语 ＋ 受保护口令的三条不变量（可测的那两条）
    #[test]
    fn vuln013_口令清零原语与受保护口令() {
        let mut 缓冲 = *b"secret-pw";
        清零(&mut 缓冲);
        assert!(
            缓冲.iter().all(|字节| *字节 == 0),
            "清零必须把每个字节写成 0"
        );
        assert_eq!(缓冲.len(), 9, "清零不得改变长度（只改内容）");

        let mut 口令 = 受保护口令::新("S3cret-P@ss");
        assert_eq!(口令.暴露(), "S3cret-P@ss", "未清零前应能取到明文");
        assert!(!口令.为空());
        口令.清零();
        assert!(口令.为空(), "清零后必须取不到明文");
        assert_eq!(口令.暴露(), "");

        // `接管口令`：迁移后明文仍可用。其**内部**对原 `String` 缓冲的清零发生在 move 之后，
        // 外部**无法安全断言**（读已释放内存是 UB）⇒ 此处**不做**无根据的断言（`P-18`）：
        // 清零点由上面的 `清零` 单测覆盖，`接管口令` 只是它的**唯一**调用入口（代码可审计）。
        let 载体 = 接管口令(String::from("another-P@ss"));
        assert_eq!(载体.暴露(), "another-P@ss", "接管后明文仍可用");
        assert!(接管口令(String::new()).为空(), "空口令应如实为空");
    }

    // ── ★ `t187`：系统密钥库接入（`VULN-013` ②）────────────────────────────────

    /// 「后端可用 / 不可用」**两分支**都必须有可失败判据（`P-23`：判定面不因平台而消失）
    #[test]
    fn vuln013_自动登录判定两分支() {
        let 开启 = 客户端节配置 {
            自动连接: true,
            ..客户端节配置::default()
        };
        // 可用分支：后端可用 ＋ 已解锁（= 凭据确取自系统密钥库）⇒ 允许
        assert_eq!(自动登录判定_按后端(&开启, true, true), Ok(()));
        // 不可用分支：后端不可用 ⇒ **必须**拒绝，且给**存储码**（绝不降级到弱存储/明文）
        assert_eq!(
            自动登录判定_按后端(&开启, true, false),
            Err(码_无可信凭据存储)
        );
        // 顺序固定：未解锁优先于后端判定（调用方据此给准确提示）
        assert_eq!(
            自动登录判定_按后端(&开启, false, true),
            Err(码_需用户手势解锁)
        );
        assert_eq!(
            自动登录判定_按后端(&开启, false, false),
            Err(码_需用户手势解锁)
        );
        // 关闭分支最优先
        let 关闭 = 客户端节配置::default();
        assert_eq!(
            自动登录判定_按后端(&关闭, true, true),
            Err(码_自动登录未开启)
        );
        // 公开判定点 = 内核 ＋ **本平台实际值**（同一登记源，`P-15`）
        assert_eq!(
            自动登录是否允许(&开启, true),
            自动登录判定_按后端(&开启, true, 受保护存储可用),
            "公开判定点必须与内核同源（不得各写一份）"
        );
    }

    /// `清零字符串`：就地清零 ＋ 清空（不留明文、长度归零）
    #[test]
    fn vuln013_清零字符串() {
        let mut 文本 = String::from("S3cret-P@ss");
        清零字符串(&mut 文本);
        assert!(文本.is_empty(), "清零后长度必须归零");
        assert_eq!(文本, "");
    }

    /// ★ `t187`：**真·系统密钥库**往返（写入 → 读回 → 删除）。
    ///
    /// **只在启用了后端的平台运行**（Windows / macOS）；Linux 一侧的判据是
    /// 「后端不可用 ⇒ 判定点拒绝 ＋ 读写函数给**存储码**」（见上一条测试的不可用分支）。
    /// **可失败**：后端不可用 / 条目未真正落库 / 读回不一致 / 删除后仍可读 ⇒ 本测试红。
    /// **清理**：用例结束删除条目（不在用户凭据库里留痕）。
    #[test]
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    fn vuln013_密钥库往返_写入读出删除() {
        use std::time::{SystemTime, UNIX_EPOCH};
        let 纳秒 = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .subsec_nanos();
        let 账户 = format!("t187-test-{}@example.invalid", 纳秒);
        let 口令 = "S3cret-P@ss-187";

        // 先删一次：清理可能的历史残留（无条目也算成功 —— 由实现保证，不吞其它错误）
        let _ = 删除口令从密钥库(&账户);

        保存口令到密钥库(&账户, 口令).expect("写入系统密钥库应成功（本平台后端已启用）");
        let 读回 = 读取口令从密钥库(&账户).expect("读回密钥库应成功");
        assert_eq!(读回.暴露(), 口令, "读回的口令必须与写入一致");

        删除口令从密钥库(&账户).expect("删除密钥库条目应成功");
        let 删后 = 读取口令从密钥库(&账户);
        let 错误 = 删后.as_ref().err().cloned().unwrap_or_default();
        assert!(删后.is_err(), "删除后不得再读到该条目");
        assert!(
            错误.contains(码_密钥库无条目),
            "删除后的读回必须给『无条目』稳定码；实际: {}",
            错误
        );
    }

    // ── ★ `t196`：`T193-F2`（两条登记源收成一处 predicate ＋ 机器钉死）──────────────

    /// ★ `t196`（`T193-F2`）：**`受保护存储可用` 与后端 gate 同源**（两条可漂移的登记源被钉死）。
    ///
    /// **判别力（如实标注，`P-18`）**：
    /// ① 把 [`密钥库后端可用`] 的两支写反（阳性支加 `not` / 阴性支去掉 `not`）⇒
    ///    **在任何平台上**第 ② 条断言立即变红（`is_ok()` 与常量相反）—— **平台无关的判别力**；
    /// ② 把常量里的 `cfg!` 表达式改成只写 `windows`（丢掉 `macos`）⇒ 第 ① 条断言在
    ///    **macOS 上**变红；在 Windows 上**不会**变红（本机不是 macOS）—— 这部分判别力**受编译平台限制**，
    ///    如实写明（`P-18`：不得把"通过"说成比实际更强）。
    /// ③ 结构面：`t196` 把三个密钥库函数里各自的 `#[cfg(any(target_os…))]` **全部删除**、
    ///    改为调用同一个 [`密钥库后端可用`] ⇒ 生产侧 cfg 出口数 = **1**（读数见交付报告）。
    #[test]
    fn vuln013_受保护存储可用与后端gate同源() {
        assert_eq!(
            受保护存储可用,
            cfg!(any(target_os = "windows", target_os = "macos")),
            "常量必须与 cfg 表达式逐字同源（T193-F2 的机器钉死）"
        );
        assert_eq!(
            密钥库后端可用().is_ok(),
            受保护存储可用,
            "后端 gate 的**实际**可用性必须与常量一致（此处漂移 ⇒ 如实变红）"
        );
    }

    // ── ★ `t214`（`T211-F1`）：判定面**不得**用长度窗口 ⇒ 改用**配对花括号**取整段函数体 ──────────
    // ── ★ `t217`（`T215-F1`）：判定面再升一级 ⇒ **整个文件**（构造式排除字符串/注释区）；
    //     判据 = 被禁形态只落在**登记源两支**（`密钥库后端可用()` 的 cfg 两支：属性 ＋ 函数体）里
    //     ⇒ 位置**不再需要枚举**（`t215` 实测的 ④ 签名前属性位 / ⑤ 其它函数体内 按构造被覆盖）──────

    /// 取 `源` 中由 `针` 定位的函数的**整段函数体**（含首尾花括号）—— **相对定位**：
    /// 只依赖 `find(针)` ＋ 花括号配对，**不依赖行号 / 字符数 / 窗口长度**（`P-20`）。
    ///
    /// ★ `t214` 为什么不选「窗口 ≥ 最大体长」：那是**隐含耦合**（"窗口长度 ≥ 未来体长"是一条约定的不变量，
    /// 函数一长就又静默失效 —— 与 `T211-F1` 同一个失效家族）。本函数把判定面**定义在属性本身所在的构造上**
    /// （函数体）⇒ 「声称面 ＝ 判定面」**由构造保证**，没有需要维护的魔数。
    fn 取函数体<'a>(源: &'a str, 针: &str) -> &'a str {
        let 签名 = 源
            .find(针)
            .unwrap_or_else(|| panic!("找不到函数（门禁失效）：{针}"));
        let 体左 = 源[签名..]
            .find('{')
            .map(|偏移| 签名 + 偏移)
            .unwrap_or_else(|| panic!("函数签名后没有 `{{`（门禁失效）：{针}"));
        let 末 = 配对花括号末(源, 体左);
        let 体 = &源[体左..末];
        assert!(
            体.starts_with('{') && 体.ends_with('}'),
            "取到的函数体必须以 `{{` 起、以 `}}` 止（否则配对失效 ⇒ 门禁**不得**放行）：{针}"
        );
        体
    }

    /// 从 `体左`（一个 `{` 的字节下标）起做花括号配对，返回**配对 `}` 之后**的字节下标。
    /// 只在**代码区**计括号（字符串/注释里的括号不参与；由 `代码区` 统一处理）。
    /// 已知限制（如实登记，`P-18`）：未特殊处理 `'{'`／`'}'` 之类的**字符字面量**；
    /// 若那种写法真的出现，`取函数体` 末尾的不变量断言会**响亮失败**（不会静默放行）。
    fn 配对花括号末(源: &str, 体左: usize) -> usize {
        let 字节 = 源.as_bytes();
        let 代码 = 代码区(源);
        let mut 深 = 0usize;
        let mut i = 体左;
        while i < 字节.len() {
            if 代码[i] {
                match 字节[i] {
                    b'{' => 深 += 1,
                    b'}' => {
                        深 = 深.saturating_sub(1);
                        if 深 == 0 {
                            return i + 1;
                        }
                    }
                    _ => {}
                }
            }
            i += 1;
        }
        panic!("花括号不配对（门禁失效，不得静默放行）");
    }

    /// **区类型**（`t250`）：`代码区()` 的**实作面**必须与**自述面**相等 —— 自述面 = 「**不在**：
    /// 字符串／字节串／C 串、**原始串**、**字符字面量**、`//` 行注释、`/* */` 块注释里」。
    /// `对照丙` 的前提据此**钉在区类型**上（`T239-F1`），而不是只断言"非代码区"（后者 ⊋ 注释）。
    ///
    /// ★ **`t265` 口径登记（`P-15`：一处登记，本条即唯一登记源）**：上述字面量区**含其 _前缀字节_** ——
    /// `b"…"`／`c"…"`／`b'…'` 的 **`b`／`c`**、以及原始串族的 **`r`／`br`／`cr`**，**一并计入**该字面量区。
    /// **为什么必须统一**：`br#"…"#` 的既有做法**早已**把 `br` 计入原始串（见 `原始串前缀()`），
    /// 而旧口径把 `b"…"`／`b'…'` 的前缀算作**代码** ⇒ **同一份实现里两种口径自相矛盾**（`P-15`／`P-23`）。
    /// ⇒ 现役口径 = **前缀与引号体同属一个字面量区**；`对照戊` 的 ① 与 `区类型表()` 均按此口径。
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    enum 区类型 {
        代码,
        行注释,
        块注释,
        字符串,
        原始串,
        字符字面量,
    }

    /// 字面量**前缀起**（`t265`）：若引号位紧跟在 `b`／`c` 前缀之后、且该前缀处于**标识符边界**
    /// （前一字节不是标识符字符），则返回前缀字节的下标 ⇒ **前缀并入字面量区**；否则原样返回引号位。
    /// ★ 边界判定与 `原始串前缀()` **同一口径**（`P-15`：边界逻辑只有一处判法）。
    fn 字面量前缀起(字节: &[u8], 引号位: usize) -> usize {
        if 引号位 == 0 {
            return 引号位;
        }
        let 前 = 字节[引号位 - 1];
        if 前 != b'b' && 前 != b'c' {
            return 引号位;
        }
        if 引号位 >= 2 {
            let 更前 = 字节[引号位 - 2];
            if 更前.is_ascii_alphanumeric() || 更前 == b'_' || 更前 == b'\'' {
                return 引号位;
            }
        }
        引号位 - 1
    }

    /// UTF-8 首字节 ⇒ 该字符字节长（`t250`；只用于**跨过一个字符**的字符字面量判定）。
    fn 字符字节长(首字节: u8) -> usize {
        if 首字节 < 0x80 {
            1
        } else if 首字节 >= 0xF0 {
            4
        } else if 首字节 >= 0xE0 {
            3
        } else if 首字节 >= 0xC0 {
            2
        } else {
            1
        }
    }

    /// 原始串**前缀**长度（`r` / `br` / `cr`；`t250`）。仅在前一字节**不是标识符字符**时成立
    /// （否则 `r#标识符` 这种**原始标识符**会被误当原始串）。
    fn 原始串前缀(字节: &[u8], i: usize) -> Option<usize> {
        if i > 0 {
            let 前 = 字节[i - 1];
            if 前.is_ascii_alphanumeric() || 前 == b'_' || 前 == b'\'' {
                return None;
            }
        }
        let 剩余 = &字节[i..];
        for 前缀 in [&b"br"[..], &b"cr"[..], &b"r"[..]] {
            if 剩余.starts_with(前缀) {
                return Some(前缀.len());
            }
        }
        None
    }

    /// 字符字面量的**终点**（`t250`）：`'x'` / `'\n'` / `'\''` / `'\u{1F600}'` / `b'x'` 都认；
    /// ★ **生命周期**（`'a` / `'static` / `'_`）**不**认 —— 否则 `&'a str` 会被当成未闭合的字面量。
    fn 字符字面量末(字节: &[u8], 起: usize) -> Option<usize> {
        let 首 = 起 + 1;
        if 首 >= 字节.len() {
            return None;
        }
        if 字节[首] == b'\\' {
            let mut k = 首 + 1;
            if k >= 字节.len() {
                return None;
            }
            if 字节[k] == b'u' && 字节.get(k + 1) == Some(&b'{') {
                k += 2;
                while k < 字节.len() && 字节[k] != b'}' {
                    k += 1;
                }
                if k >= 字节.len() {
                    return None;
                }
                k += 1;
            } else {
                k += 1;
            }
            if 字节.get(k) == Some(&b'\'') {
                return Some(k + 1);
            }
            return None;
        }
        let k = 首 + 字符字节长(字节[首]);
        if 字节.get(k) == Some(&b'\'') {
            Some(k + 1)
        } else {
            None
        }
    }

    /// **唯一扫描器**（`P-15`）：扫一遍给定文本，标记每一字节的**区类型**。
    /// 出现点扫描、花括号配对、`对照丙` 的前提**共用它**。
    ///
    /// ★ 为什么判定面要**构造式排除**这些区：注释 / 字面量里的同形文本**不是可编译属性**
    /// （本文件里就有一处文档注释提到被禁形态）⇒ 若不排除会**假红**。排除**按构造**做，
    /// **不用**字符数 / 行数划界（`AGENTS.md §3`「判定面不得由固定长度窗口定义」）。
    ///
    /// ★ `t250`（`T239-F2` 的根修复）：原实现只认 `"…"` 与两种注释 ⇒ **实作假面 ≠ 自述面（双向）**：
    /// ① 字符字面量 `b'"'` 里的 `"` 被当成字符串开头 ⇒ 两处 `b'"'` 之间的**真代码**被误排除；
    /// ② 不认**原始串**（`r#"…"#` 内容里的 `"` 会把"字符串"提前收口）与**字符字面量**内容 ⇒
    /// **真排除内容被判为代码**。本实现把六类区都认出来，并让 `代码区()` **由本表导出**（`P-15`：一处实现）。
    /// 未闭合的字符串 / 原始串 / 块注释 ⇒ `panic!`（**响亮失败**，不得把文件静默当成代码）。
    fn 区类型表(源: &str) -> Vec<区类型> {
        let 字节 = 源.as_bytes();
        let mut 表 = vec![区类型::代码; 字节.len()];
        let mut i = 0usize;
        while i < 字节.len() {
            // ① `//` 行注释（到行尾，不含换行）
            if 字节[i] == b'/' && i + 1 < 字节.len() && 字节[i + 1] == b'/' {
                let 起 = i;
                while i < 字节.len() && 字节[i] != b'\n' {
                    i += 1;
                }
                for k in 起..i {
                    表[k] = 区类型::行注释;
                }
                continue;
            }
            // ② `/* */` 块注释（Rust 语义：**可嵌套**）
            if 字节[i] == b'/' && i + 1 < 字节.len() && 字节[i + 1] == b'*' {
                let 起 = i;
                let mut 深 = 0usize;
                let mut j = i;
                while j + 1 < 字节.len() {
                    if 字节[j] == b'/' && 字节[j + 1] == b'*' {
                        深 += 1;
                        j += 2;
                        continue;
                    }
                    if 字节[j] == b'*' && 字节[j + 1] == b'/' {
                        深 -= 1;
                        j += 2;
                        if 深 == 0 {
                            break;
                        }
                        continue;
                    }
                    j += 1;
                }
                assert!(深 == 0, "存在未闭合的块注释（门禁失效，不得静默放行）");
                for k in 起..j.min(表.len()) {
                    表[k] = 区类型::块注释;
                }
                i = j;
                continue;
            }
            // ③ 原始串：`r"…"` / `r#"…"#` / `br"…"` / `br#"…"#` / `cr"…"`
            if let Some(前缀长) = 原始串前缀(字节, i) {
                let mut j = i + 前缀长;
                let mut 井 = 0usize;
                while j < 字节.len() && 字节[j] == b'#' {
                    井 += 1;
                    j += 1;
                }
                if j < 字节.len() && 字节[j] == b'"' {
                    j += 1;
                    let mut 闭合 = false;
                    while j < 字节.len() {
                        if 字节[j] == b'"' {
                            let mut k = j + 1;
                            let mut 见到 = 0usize;
                            while k < 字节.len() && 字节[k] == b'#' && 见到 < 井 {
                                见到 += 1;
                                k += 1;
                            }
                            if 见到 == 井 {
                                j = k;
                                闭合 = true;
                                break;
                            }
                        }
                        j += 1;
                    }
                    assert!(闭合, "存在未闭合的原始字符串（门禁失效，不得静默放行）");
                    for k in i..j.min(表.len()) {
                        表[k] = 区类型::原始串;
                    }
                    i = j;
                    continue;
                }
                // 不是原始串（例如 `r#标识符`）⇒ 落回逐字节
            }
            // ④ 字符串 / 字节串 / C 串（`"…"` / `b"…"` / `c"…"`；转义用 `\`）
            // ★ `t265`：**前缀字节一并入区**（`b`／`c`）—— 与原始串族（`r`／`br`／`cr`）**同一口径**；
            //   旧口径「前缀 = 代码、引号体 = 字符串」与 `br#"…"#` 的既有做法**自相矛盾**（见 `区类型` 的登记）。
            if 字节[i] == b'"' {
                let 起 = 字面量前缀起(字节, i);
                i += 1;
                let mut 闭合 = false;
                while i < 字节.len() {
                    if 字节[i] == b'\\' {
                        i += 2;
                        continue;
                    }
                    if 字节[i] == b'"' {
                        i += 1;
                        闭合 = true;
                        break;
                    }
                    i += 1;
                }
                assert!(闭合, "存在未闭合的字符串字面量（门禁失效，不得静默放行）");
                for k in 起..i.min(表.len()) {
                    表[k] = 区类型::字符串;
                }
                continue;
            }
            // ⑤ 字符字面量（`'x'` / `'\n'` / `'\''` / `b'x'`；生命周期不认）
            // ★ `t265`：`b'…'` 的**前缀字节 `b`** 一并入区（同上）。
            if 字节[i] == b'\'' {
                if let Some(止) = 字符字面量末(字节, i) {
                    let 起 = 字面量前缀起(字节, i);
                    for k in 起..止.min(表.len()) {
                        表[k] = 区类型::字符字面量;
                    }
                    i = 止;
                    continue;
                }
            }
            i += 1;
        }
        表
    }

    /// 代码区掩码（`P-15`：**由 `区类型表()` 导出**，不再有第二份扫描逻辑）。
    fn 代码区(源: &str) -> Vec<bool> {
        区类型表(源)
            .iter()
            .map(|区| *区 == 区类型::代码)
            .collect()
    }

    /// 第一处**行注释**的起点（`t250`／`T239-F1`）：`对照丙` 的前提必须钉在**区类型**上 ——
    /// 只断言"非代码区"不够（字符串 / 原始串里的 `//` 同样非代码区，但它**不是注释**）。
    /// 取不到 ⇒ `None`（调用方须**响亮失败**）。
    fn 注释起点(源: &str) -> Option<usize> {
        区类型表(源)
            .iter()
            .position(|区| *区 == 区类型::行注释)
    }

    /// `代码区` 里的**出现次数**（口径 = **出现次数**，不是 `rg -c` 的命中行数；`P-19`）。
    /// 与 `判定` 共用同一个扫描器（`P-15`）⇒ 字符串/注释里的同形文本**不入判定面**。
    fn 代码区出现数(源: &str, 针: &str) -> usize {
        let 代码 = 代码区(源);
        let mut 数 = 0usize;
        let mut 从 = 0usize;
        while let Some(偏移) = 源[从..].find(针) {
            let 位 = 从 + 偏移;
            从 = 位 + 针.len();
            if 代码[位] {
                数 += 1;
            }
        }
        数
    }

    /// 被禁形态的针串（**唯一定义处**；分段拼接 ⇒ 本文件源码不含该字面 ⇒ 门禁自洽，`t196` 原手法保留）。
    fn 被禁针() -> String {
        format!("{}cfg(", "#[")
    }

    /// 模块级注入锚（**唯一定义处**；**分段拼接** ⇒ 本文件源码**不出现**该字面
    /// ⇒ 锚**不会数到它自己**；与 `被禁针()` / `密钥库函数针()` **同一手法**，`t196` 原手法保留）。
    ///
    /// ★ `t220` 的根因：`include_str!` 读的是**整个文件**（**含测试模块自己的源码**）⇒ 若把锚
    /// **字面**写在测试里，`源.matches(锚).count()` 会把它自己数进去（实测 **3** ＝ 1 处真定义
    /// ＋ 2 处测试源码）⇒ 那条用例红。**修的是锚的自指，不是放宽断言**（断言仍是 `== 1`）。
    fn 模块级锚() -> String {
        format!("{} {}{}", "pub const", "密钥库", "服务名")
    }

    /// 三个密钥库函数的**名字 ＋ 定位针**（**唯一定义处**；注入用例与补充断言共用）
    /// ⇒ 判定面不会在两处各自扩张 / 收缩（`P-23`）。
    fn 密钥库函数针() -> [(&'static str, String); 3] {
        [
            (
                "保存口令到密钥库",
                format!("pub fn {}(账户: &str", "保存口令到密钥库"),
            ),
            (
                "读取口令从密钥库",
                format!("pub fn {}(账户: &str", "读取口令从密钥库"),
            ),
            (
                "删除口令从密钥库",
                format!("pub fn {}(账户: &str", "删除口令从密钥库"),
            ),
        ]
    }

    /// **唯一登记源的两支**（**唯一定义处**）：(平台属性文本, 该支的函数签名针)。
    /// 一支 = 「属性 ＋ 函数体」⇒ 合法 predicate 落点 = 这两支的**并**（`t187` 的 `密钥库后端可用()` 两分支）。
    fn 登记源支() -> [(String, &'static str); 2] {
        [
            (
                format!(
                    "{}any(target_os = \"windows\", target_os = \"macos\"))]",
                    被禁针()
                ),
                "fn 密钥库后端可用() -> Result<(), String>",
            ),
            (
                format!(
                    "{}not(any(target_os = \"windows\", target_os = \"macos\")))]",
                    被禁针()
                ),
                "fn 密钥库后端可用() -> Result<(), String>",
            ),
        ]
    }

    /// **具名允许清单**（**唯一定义处**）：(用途, 形态文本, 预注册的**体外**出现次数)。
    ///
    /// ★ 允许清单**不是**"白名单工具"：每一项的体外出现次数**都被断言**（见门禁）⇒ 再插一个同形属性
    /// ⇒ 计数超限 ⇒ **变红**。清单四项 = 一个测试门 ＋ 一个**另一个**平台判定族（机器标识）的两支
    /// ＋ 一个"只在有后端平台跑"的测试门；与 `T193-F2` 的「**密钥库后端** predicate 单一登记源」目标无关。
    fn 允许清单() -> [(&'static str, String, usize); 4] {
        [
            ("测试门 mod tests", format!("{}test)]", 被禁针()), 1),
            (
                "机器标识族·Windows 支",
                format!("{}target_os = \"windows\")]", 被禁针()),
                2,
            ),
            (
                "机器标识族·非 Windows 支",
                format!("{}not(target_os = \"windows\"))]", 被禁针()),
                2,
            ),
            (
                "密钥库往返测试的平台门（只在有后端的平台跑）",
                登记源支()[0].0.clone(),
                1,
            ),
        ]
    }

    /// 判定结果（计数口径 = **出现次数**，不是 `rg -c` 的命中行数）；三类**互斥**且**完备**。
    struct 判定结果 {
        判定面字节: usize,
        排除区字节: usize,
        总: usize,
        体内: usize,
        允许: usize,
        允许计数: Vec<usize>,
        未允许: usize,
        位置: Vec<usize>,
    }

    /// 取一支的区间（**属性起 → 函数体止**）—— **相对定位**（属性文本 ＋ 函数签名针 ＋ 花括号配对），
    /// 不用行号 / 字符数当界（`P-20`）。取不到 ⇒ `panic!`（**响亮失败**，不得静默放行）。
    fn 支区间(源: &str, 属性: &str, 签名针: &str) -> (usize, usize) {
        let 属性起 = 源
            .find(属性)
            .unwrap_or_else(|| panic!("找不到登记源属性（门禁失效）：{属性}"));
        let 签起 = 源[属性起..]
            .find(签名针)
            .map(|偏移| 属性起 + 偏移)
            .unwrap_or_else(|| panic!("登记源属性之后找不到函数签名（门禁失效）：{签名针}"));
        let 体左 = 源[签起..]
            .find('{')
            .map(|偏移| 签起 + 偏移)
            .unwrap_or_else(|| panic!("登记源签名后没有 `{{`（门禁失效）"));
        (属性起, 配对花括号末(源, 体左))
    }

    /// **唯一判定实现**（`P-15`）：判定面 = **整个文件**（构造式排除字符串/注释区，**不用**任何长度窗口）。
    ///
    /// 判据 = `{被禁形态出现点}` **⊆** `{登记源两支}` ∪ `{具名允许清单（逐项计数受约束）}`。
    fn 判定(源: &str) -> 判定结果 {
        let 针 = 被禁针();
        let 代码 = 代码区(源);
        let 支: Vec<(usize, usize)> = 登记源支()
            .iter()
            .map(|(属性, 签名)| 支区间(源, 属性.as_str(), *签名))
            .collect();
        let 允许表 = 允许清单();
        let mut 允许计数 = vec![0usize; 允许表.len()];
        let mut 果 = 判定结果 {
            判定面字节: 源.len(),
            排除区字节: 代码.iter().filter(|是| !**是).count(),
            总: 0,
            体内: 0,
            允许: 0,
            允许计数: Vec::new(),
            未允许: 0,
            位置: Vec::new(),
        };
        let mut 从 = 0usize;
        while let Some(偏移) = 源[从..].find(针.as_str()) {
            let 位 = 从 + 偏移;
            从 = 位 + 针.len();
            if !代码[位] {
                continue; // 注释 / 字符串里的同形文本：不是可编译属性 ⇒ 不入判定面
            }
            果.总 += 1;
            if 支.iter().any(|(起, 止)| 位 >= *起 && 位 < *止) {
                果.体内 += 1;
                continue;
            }
            let 形态 = 源[位..]
                .find(']')
                .map(|偏移| &源[位..=位 + 偏移])
                .unwrap_or("");
            let mut 命中 = None;
            for (序, (_, 文本, _)) in 允许表.iter().enumerate() {
                if 形态 == 文本.as_str() {
                    命中 = Some(序);
                    break;
                }
            }
            match 命中 {
                Some(序) => 允许计数[序] += 1,
                None => {
                    果.未允许 += 1;
                    果.位置.push(位);
                }
            }
        }
        果.允许 = 允许计数.iter().sum();
        果.允许计数 = 允许计数;
        果
    }

    /// 注入形态（**唯一定义处**，注入用例共用）：一个**不在允许清单里**的平台 predicate
    /// （分段拼接 ⇒ 本文件源码不含该字面）。
    fn 注入形态() -> String {
        format!("{}any(target_os = \"windows\"))]", 被禁针())
    }

    /// 在字节位 `位` 处插入 `片段`（调用方负责给**字符边界**的位置）。
    fn 拼接(源: &str, 位: usize, 片段: &str) -> String {
        let mut 出 = String::with_capacity(源.len() + 片段.len());
        出.push_str(&源[..位]);
        出.push_str(片段);
        出.push_str(&源[位..]);
        出
    }

    /// 字符边界安全的**中点**（注入用；**不是**判定面定义）。
    fn 安全中点(文本: &str) -> usize {
        let 目标 = 文本.len() / 2;
        let mut i = 目标;
        while i < 文本.len() && !文本.is_char_boundary(i) {
            i += 1;
        }
        i
    }

    /// 找一个**真的能计进判定面**的注入位（从 `从` 起）：该位在代码区，且插入后出现点数恰好 +1。
    ///
    /// ★ 这是 `② 体中` 的必要加固：**字符中点可能落在字符串/注释里**（本函数体里就踩到了），
    /// 那种"注入"不是可编译属性、不进判定面 ⇒ 那一类**测不到任何东西**（会以"规模没变"暴露）。
    /// 本函数**自验**（插入后确实 +1）⇒ 保证每一类都真的落在判定面上。
    fn 可注入位(源: &str, 从: usize) -> usize {
        let 基线 = 判定(源).总;
        let 注入 = 注入形态();
        let 代码 = 代码区(源);
        let mut i = 从;
        while i < 源.len() {
            if 源.is_char_boundary(i) && 代码[i] {
                let 试 = 拼接(源, i, &注入);
                if 判定(&试).总 == 基线 + 1 {
                    return i;
                }
            }
            i += 1;
        }
        panic!("找不到可注入的代码位（门禁失效，不得静默放行）");
    }

    /// ★ `t196`（`T193-F2`）／`t214`／**`t217`** **源码级结构门禁**：三个密钥库函数**不得**再自带 predicate。
    ///
    /// **判定面演进**：`t196` 位置式（函数体内）→ `t214` 整段函数体（配对花括号）→ **`t217` 整个文件**
    /// （构造式排除字符串/注释区）。本测试保留为**显式**的局部断言 ＋ `密钥库后端可用()?` 的接线检查；
    /// 其「体内不得出现」这一条现在由 `判定()` **蕴含**（未允许 == 0 ⇒ 三个函数体内不可能有）。
    #[test]
    fn vuln013_密钥库函数不得自带cfg() {
        let 源 = include_str!("config.rs");
        let 果 = 判定(源);
        assert_eq!(
            果.未允许, 0,
            "全文件判据必须先全绿（否则下面的「局部」断言没有意义）：未允许出现点 {:?}",
            果.位置
        );
        let mut 已判 = 0usize;
        for (函数名, 针) in 密钥库函数针() {
            let 体 = 取函数体(源, &针);
            assert!(
                !体.contains(被禁针().as_str()),
                "`{}` 里出现被禁形态 ⇒ 说明它**自带**了后端判定（两条登记源又出现了，T193-F2）",
                函数名
            );
            assert!(
                体.contains(&format!("{}()?;", "密钥库后端可用")),
                "`{}` 必须调用统一的 `密钥库后端可用()?` 作为第一道 gate",
                函数名
            );
            已判 += 1;
        }
        assert_eq!(
            已判, 3,
            "判定面规模必须等于预登记的 3 个密钥库函数（`P-23`：不得静默收缩）"
        );
    }

    /// ★ `t214` 的**可失败判别力对照（体尾方向）** —— `t217` 起由**全文件判据**覆盖：
    /// 三个密钥库函数体（含**体尾**）里注入 predicate ⇒ **必须变红**。
    #[test]
    fn vuln013_体尾注入cfg_必须红() {
        let 源 = include_str!("config.rs");
        let 注入 = 注入形态();
        let 基线 = 判定(源);
        let mut 已验 = 0usize;
        for (函数名, 针) in 密钥库函数针() {
            let 体 = 取函数体(源, &针);
            let 体起 = 源.find(体).expect("函数体必须可定位（门禁失效）");
            let 注入点 = 体.rfind('}').expect("函数体必须以 `}` 收尾（门禁失效）");
            assert!(
                !体.contains(被禁针().as_str()),
                "前置条件：现役 `{}` 体里本来就没有被禁形态（今天无实际缺陷）",
                函数名
            );
            let 变异源 = 拼接(源, 体起 + 注入点, &注入);
            assert_ne!(变异源, 源, "变异源必须与原文不同（否则注入没生效 ⇒ 恒真）");
            assert!(
                变异源.contains(注入.as_str()),
                "注入必须真的落进**判定面**（整个文件）"
            );
            let 果 = 判定(&变异源);
            assert!(
                果.未允许 >= 1,
                "★ `{}` 的**体尾**注入 predicate ⇒ 门禁必须变红（旧 400 窗口取不到这一带 ⇒ `t211` 实测不红）",
                函数名
            );
            assert_eq!(
                果.总,
                基线.总 + 1,
                "`{}`：判定面规模必须恰好 +1 个出现点（基线 {} → 实际 {}）",
                函数名,
                基线.总,
                果.总
            );
            已验 += 1;
        }
        assert_eq!(
            已验, 3,
            "判定面规模必须等于预登记的 3 个密钥库函数（`P-23`）"
        );
    }

    /// ★ **`t217` 的主判据**：**平台 predicate 的登记源在全文件内只有一个**（＝ `密钥库后端可用()` 的
    /// **cfg 两支**：属性 ＋ 函数体）。判定面 = **整个文件**（构造式排除字符串/注释区）。
    ///
    /// 三个断言（缺一不可，各自可失败）：
    /// ① `体内 ≥ 1` —— 登记源里必须有 predicate，否则门禁**空转**（"哪都没有"也能全绿）；
    /// ② `未允许 == 0` —— 判据的硬核（**T215-F1** 的 ④⑤ 就在这一类里）；
    /// ③ 允许清单**逐项**体外出现次数 `== 预注册值` —— 这同时是**窗口探测器**：若判定面被误缩回
    ///    登记源（或任何真子集），这些计数会变 0 ⇒ 本条即红；也让允许清单**不能**被用来藏 predicate。
    #[test]
    fn vuln013_平台谓词单一登记源_全文件门禁() {
        let 源 = include_str!("config.rs");
        let 果 = 判定(源);
        println!(
            "[P-23 判定面规模] 判定面＝整文件 {} B（构造式排除字符串/注释区 {} B）；出现点 总={} 体内={} 允许={} 未允许={}；允许清单逐项体外计数={:?}",
            果.判定面字节, 果.排除区字节, 果.总, 果.体内, 果.允许, 果.未允许, 果.允许计数
        );
        assert!(
            果.判定面字节 == 源.len(),
            "判定面必须**就是整个文件**（{} B vs 源 {} B）—— 不得取任何子区间",
            果.判定面字节,
            源.len()
        );
        assert!(
            果.排除区字节 > 0,
            "构造式排除区（字符串/注释）的规模必须被测量且非空（`P-23` 减法区规模）"
        );
        assert!(
            果.体内 >= 1,
            "唯一登记源的两支里必须有 predicate —— 否则门禁**空转**（判定面 {} B / 总出现点 {}）",
            果.判定面字节,
            果.总
        );
        assert_eq!(
            果.未允许, 0,
            "全文件里出现了 {} 个**未允许**的 predicate 出现点（位置 {:?}）—— predicate 只许落在登记源两支里",
            果.未允许, 果.位置
        );
        for (序, (用途, 形态, 预期)) in 允许清单().iter().enumerate() {
            assert_eq!(
                果.允许计数[序], *预期,
                "允许清单第 {} 项（{}：{}）的**体外**出现次数必须恰为预注册值 {}（实际 {}）——超/欠即红",
                序, 用途, 形态, *预期, 果.允许计数[序]
            );
        }
    }

    /// ★ **`t217` 的逐位置判别力**：**6 类注入位置逐类必红**（`t215` 实测 ④⑤ 在旧**位置式**门禁下**不红**）
    /// ＋ 2 条**对照**（① **合法位点不得误红**；② **允许清单不是白名单**：体外再插一个允许形态 ⇒ 计数超限 ⇒ 红）。
    #[test]
    fn vuln013_六类注入位置_逐类必红() {
        let 源 = include_str!("config.rs");
        let 注入 = 注入形态();
        let 基线 = 判定(源);
        assert_eq!(基线.未允许, 0, "前置条件：现役文件上判据必须全绿");
        assert!(
            基线.体内 >= 1,
            "前置条件：登记源里必须有 predicate（否则本用例在空判定面上跑）"
        );

        let 目标针 = 密钥库函数针()[1].1.clone(); // `读取口令从密钥库`（`t211` 那条最长体）
        let 目标体 = 取函数体(源, &目标针);
        let 目标起 = 源.find(目标体).expect("目标函数体必须可定位");
        let 目标尾 = 目标体.rfind('}').expect("目标函数体必须以 `}` 收尾");
        let 别针 = 密钥库函数针()[0].1.clone(); // `保存口令到密钥库`（"同文件其它函数"）
        let 别体 = 取函数体(源, &别针);
        let 别起 = 源.find(别体).expect("另一函数体必须可定位");
        let 模块锚 = 模块级锚();
        // ★ `t220`：锚必须**唯一**，且**不得**把测试自己的源码数进去（自指 ⇒ 实测曾为 3 ⇒ 红）。
        assert_eq!(
            源.matches(模块锚.as_str()).count(),
            1,
            "模块级注入锚必须唯一（修自指后应只剩真定义那 1 处；分段拼接见 `模块级锚()`）"
        );
        let 支甲 = 支区间(源, 登记源支()[0].0.as_str(), 登记源支()[0].1);

        let 类: Vec<(&'static str, String)> = vec![
            (
                "① 体首（目标函数体内，紧跟 `{`）",
                拼接(源, 目标起 + 1, &注入),
            ),
            (
                "② 体中（目标函数体内，字符中点起第一个**可注入**代码位）",
                拼接(源, 可注入位(源, 目标起 + 安全中点(目标体)), &注入),
            ),
            (
                "③ 体尾（目标函数体内，末 `}` 之前）",
                拼接(源, 目标起 + 目标尾, &注入),
            ),
            (
                "④ 签名之前的属性位（紧邻目标函数签名之前）",
                源.replacen(目标针.as_str(), &format!("{注入}{}", 目标针), 1),
            ),
            ("④′ 登记源第一条属性之前", 拼接(源, 支甲.0, &注入)),
            (
                "⑤ 同文件其它函数体内（`保存口令到密钥库` 体内）",
                拼接(源, 别起 + 1, &注入),
            ),
            (
                // 该具名常量 = `模块级锚()`（**分段拼接**，避免把锚字面写进测试源码 ⇒ 自指）
                "⑥ 登记源之外的模块级属性位（模块级具名常量之前）",
                源.replacen(模块锚.as_str(), &format!("{注入}{}", 模块锚), 1),
            ),
        ];
        let mut 红数 = 0usize;
        for (名, 变异源) in &类 {
            assert_ne!(变异源, 源, "{名}：变异源必须与原文不同（否则恒真）");
            assert!(
                变异源.contains(注入.as_str()),
                "{名}：注入必须真的落进判定面（整个文件）"
            );
            let 果 = 判定(变异源);
            assert_eq!(
                果.总,
                基线.总 + 1,
                "{名}：判定面规模必须恰好 +1 个出现点（基线 {} → 实际 {}）",
                基线.总,
                果.总
            );
            assert!(
                果.未允许 >= 1,
                "★ {名} 注入后门禁**必须变红**：未允许出现点 = {}（总 {} / 体内 {} / 允许 {}）",
                果.未允许,
                果.总,
                果.体内,
                果.允许
            );
            红数 += 1;
        }
        assert_eq!(
            红数, 7,
            "判定面规模必须等于预注册的 7 个**必红**注入类（6 类 ＋ ④′；`P-23`：不得静默收缩）"
        );

        // 对照 ①：**合法位点**（登记源支甲体内）注入 ⇒ **不得**误红（判据必须能区分「见 cfg 就红」）
        let 支甲体 = 取函数体(源, 登记源支()[0].1);
        let 支甲起 = 源.find(支甲体).expect("登记源体必须可定位");
        let 合法变异 = 拼接(源, 支甲起 + 1, &注入);
        let 果合法 = 判定(&合法变异);
        assert_eq!(
            果合法.未允许, 0,
            "合法位点（登记源体内）注入**不得**被判为违例（否则判据退化成「见 cfg 就红」，无判别力）"
        );
        assert_eq!(
            果合法.体内,
            基线.体内 + 1,
            "合法位点注入后，体内出现点必须 +1（证明它被归入登记源，而不是被忽略）"
        );

        // 对照 ②：**允许清单不是白名单** —— 体外再插一个**已在允许清单里**的形态 ⇒ 体外计数超预注册 ⇒ 红
        let 允许形态 = 允许清单()[1].1.clone();
        let 超计数变异 = 源.replacen(模块锚.as_str(), &format!("{}{}", 允许形态, 模块锚), 1);
        assert_ne!(超计数变异, 源, "对照②：变异源必须与原文不同");
        let 果超 = 判定(&超计数变异);
        assert_eq!(
            果超.未允许, 0,
            "对照②里不应出现「未允许」项（本对照只考察允许清单的**计数约束**）"
        );
        assert!(
            果超.允许计数[1] > 允许清单()[1].2,
            "★ 允许清单第 1 项的体外出现次数必须**超过**预注册值 {}（实际 {}）⇒ 门禁据此变红",
            允许清单()[1].2,
            果超.允许计数[1]
        );
    }

    /// ★ `t217`（§三.7）：**取不到登记源 ⇒ 响亮失败**（不得静默放行）。
    #[test]
    #[should_panic]
    fn vuln013_找不到登记源_响亮失败() {
        let _ = 判定("fn 别的() {}\n");
    }

    /// ★ `t217`（§三.7）：**定界符不配对 ⇒ 响亮失败**（不得静默放行）。
    #[test]
    #[should_panic]
    fn vuln013_定界符不配对_响亮失败() {
        let 缺右界 = format!(
            "{}any(target_os = \"windows\", target_os = \"macos\"))]\nfn 密钥库后端可用() -> Result<(), String> {{ 少了右花括号\n",
            被禁针()
        );
        let _ = 判定(&缺右界);
    }

    // ── ★ `t226`（`VULN-006` 残留 ＋ `T-24` 收口）：可逆原语**退役** ＋ 解密点**唯一** ──────────
    // 判定面 = **整个文件的代码区**（`代码区` 构造式排除字符串/注释，与 `VULN013` 族**共用同一扫描器**；
    // 不用长度窗口 —— `AGENTS.md §3`）；针串一律**分段拼接** ⇒ 判据不数到自己（同 §3 的 `t220` 条）。

    /// ★ `t226` 的**主判据**：可逆写入原语必须绝迹、解密点必须唯一、存量字段与唯一读取入口必须在。
    ///
    /// **预注册判定面（`P-23`，规模必须被断言）＝ 4 项 ＋ 1 自指前置（覆盖 4 支针）＋ 6 条判别力对照**：
    /// （★ `t250`：判据项由 4 项不变、自指前置 1 条不变、**判别力对照由 3 条增至 5 条**（甲/乙/丙/丁/戊），
    ///  且 ⑧ 的前提**钉在区类型上** ⇒ 判定面**只增不减**，`P-23`）
    /// （★ `t4`（`§3.6 A-16`）：判据项 4 项**不变**、自指前置 1 条**不变**、**判别力对照由 5 条增至 6 条**
    ///  （**新增 己**：**字符串**注入 ⇒ 代码区计数不变）⇒ 判定面规模 `4 + 1 + 5 = 10` → **`4 + 1 + 6 = 11`**
    ///  ⇒ **扩张**（预注册 = `docs/audit/82-安全面收口判定面契约.md` 第六节／第七节）；★ **明文禁止事后收缩**）
    /// ① 可逆**写入**原语（加密函数的 `fn` 声明）出现次数 **== 0**（删掉密文却留着原语 ⇒ 本项红）；
    /// ② AES **解密点**（`Aes256Gcm::new` 构造调用，含左括号）出现次数 **== 1**（迁移/兼容读取只许一处实现，`P-15`）；
    /// ③ 存量**字段**（`加密密码` 的 `pub …: Option<String>` 声明）出现次数 **== 1**（旧配置读得动的前提）；
    /// ④ 唯一**读取入口**（`读取旧密文口令` 的 `pub fn` 签名）出现次数 **== 1**；
    /// ⑤ 自指前置：四支针在**整份源码**（含注释/字符串）上的读数必须**等于**代码区读数 ⇒ 针串确系分段拼接、
    ///    被测文件里不出现整串；若有人把整串写进注释/文档 ⇒ 立即点名（**不得**调大期望值凑绿，`AGENTS.md §3`）。
    /// ⑥ 判别力对照甲：源尾追加一份同形文本 ⇒ 计数必须 +1（否则判据恒真 ⇒ 不算验证，`AGENTS.md §3`）。
    /// ⑦ 判别力对照乙：**人为再加一处入口**（④ 的针出现 1 → 2）⇒ `入口数` 必须变 2（即 ④ 那条门禁**必红**）。
    /// ⑧ 判别力对照丙：把**整串**注入一处**注释** ⇒ **代码区**计数**不得变**（＝把「注释被 `代码区()` 排除」
    ///    这条**隐式前提**变成**被断言的判定面**）＋ **整份源码**计数必须 **+1**（⇒ ⑤ 在那份源上**必红**）。
    ///
    /// ★ `t230`（`t226` 交付里这条门禁的**红**修复）：④ 的针串原拼装**在两个字面之间多了一个空格**
    /// ⇒ 拼出的针 ≠ 真实构造（真构造 = `pub fn` ＋ 入口名 ＋ `(账号: &已保存账号)`）⇒ 计数恒为 **0**、断言报
    /// 「实际 0 处」。**修的是锚的拼装，期望值 `== 1` 一字未动**（唯一性断言正确定位了该缺陷）；⑤ 与 ⑦ 是
    /// `t230` 按派单补的**自指前置**与**入口专属**判别力对照。★ 针串**分段拼接** ⇒ 本文件不出现整串（`AGENTS.md §3`）。
    /// ★ `t235` 按 `AGENTS.md §3` 的**第二形态（升级口径）**补两件事：⑧ 判别力对照丙（断言「注释被排除」
    /// 这条隐式前提）＋ ⑤ 的前置**同时报两读数**（逐针打印 `代码区读数` 与 `整份源码读数`，并断言二者相等）。
    /// ★ `t250`（`T239-F1`＋`T239-F2`）补两件事：⑨ 判别力对照丁（**字面量盲区外注入 ⇒ 代码区计数必须变**）＋
    /// ⑩ 判别力对照戊（**区类型逐类成立** ⇒ 「实作面 == 自述面」的直接判据）；并把 ⑧ 的前提从「非代码区」
    /// 升级为「**区类型 == 行注释**」（旧前提「非代码区」⊋「注释」⇒ 反例源上会静默降级，见 `T239-F1`）。
    /// ★ `t4`（`§3.6 A-16`）补 **⑪ 判别力对照己** —— **把「字符串字面量排除」这条隐式前提变成被断言的判定面**：
    /// 与 ⑧ 对照丙（**注释**排除）**同一手法** ⇒ 把 ④ 的**入口针整串**注入一处 `"…"` **字符串字面量内容内**：
    /// ① **代码区**读数**必须不变**；② **整份源码**读数必须 **+1**（⇒ ⑤ 自指前置在该变异源上**必红**）；
    /// ★ 前置**钉在区类型上**（注入位 `区类型表()[位] == 字符串`，且**注入的整串**必须整段落在字符串区）
    /// ⇒ 取不到 ⇒ **响亮失败**（不得静默放行）；★ 另加**正对照臂**（同针注入**代码区** ⇒ 读数必须 **+1**）。
    /// ★ **与 ⑩ 对照戊的分工（`P-15`：一名一义）**：戊是**分类**判据（代表位 `区类型` 成立），它**不能替代**
    /// 己的**计数不变**判据（两者管的东西不同）；己是**计数**判据（与丙同一手法 = **注入臂**）。
    /// ★ **「破坏字符串排除 ⇒ 必红」的离线复刻实跑**在 `docs/audit/checks-82/a16-config.check.js`（**仓外／离线件**，
    /// 用**本单自写**的两份扫描器复刻：**排除字符串** vs **故意不排除字符串** ⇒ 后者读数必须 **>** 前者）；
    /// ★ **等级 = 可复现（成员自写复刻）**，**不是**独立重写、**更不是**独立复核（`P-18`）。
    /// ★ **反向对照（“去掉新识别 ⇒ 用例必红”）的等级**：`t250` 用**我自写**的旧扫描器复刻在**同一批用例**
    /// 上离线实跑 ⇒ **离线探针**，红 **5/8** 条（含两处 `b'"'` 之间的真代码被吞、原始串内容被判为代码、
    /// 嵌套块注释后半被判为代码）。**等级 = 可复现（我自写两处复刻），不是独立重写**（`P-18`）；
    /// Rust 侧**不**保留第二份扫描实现（`P-15`：一处实现），最终权威 = 本用例（主线跑）。
    #[test]
    fn vuln006_可逆原语退役与解密点唯一() {
        let 源 = include_str!("config.rs");
        let 写入针 = format!("fn {}{}", "加密", "密码");
        let 解密针 = format!("{}{}::new(", "Aes256", "Gcm");
        let 字段针 = format!("pub {}: Option<String>", "加密密码");
        let 入口针 = format!("pub fn {}{}: &已保存账号)", "读取旧密文", "口令(账号");

        let 写入数 = 代码区出现数(源, &写入针);
        let 解素数 = 代码区出现数(源, &解密针);
        let 字段数 = 代码区出现数(源, &字段针);
        let 入口数 = 代码区出现数(源, &入口针);

        // 判定面规模自描述（`P-23`：判据必须常报规模；排除区规模 ＋ **区类型明细**一并报出，供审计比对）
        let 代码 = 代码区(源);
        let 区表 = 区类型表(源);
        let 类计 = |类: 区类型| 区表.iter().filter(|区| **区 == 类).count();
        println!(
            "【VULN006 判定面】文件字节 = {}；排除区（字符串／字节串／原始串／字符字面量／行注释／块注释）字节 = {}；\
             代码区字节 = {}；区类型明细（字节）：字符串 = {}、原始串 = {}、字符字面量 = {}、行注释 = {}、块注释 = {}；\
             预注册项 = 4 项 ＋ 1 自指前置 ＋ 6 判别力对照；\
             读数（口径 = 出现次数）：写入原语 = {}、解密点 = {}、\
             存量字段 = {}、读取入口 = {}",
            源.len(),
            代码.iter().filter(|是| !**是).count(),
            代码.iter().filter(|是| **是).count(),
            类计(区类型::字符串),
            类计(区类型::原始串),
            类计(区类型::字符字面量),
            类计(区类型::行注释),
            类计(区类型::块注释),
            写入数,
            解素数,
            字段数,
            入口数
        );

        // ★ `t230`：**自指前置**（`AGENTS.md §3` 的 `t220` 条）—— 四支针在**整份源码**（含注释/字符串）
        // 上的读数必须**等于**代码区读数：针串**分段拼接** ⇒ 被测文件里**不出现整串**。
        // ★ 若有人把整串写进注释/文档（`t230` 自己就差点这么干）⇒ **原始读数 > 代码区读数** ⇒ 这里立刻点名；
        //   这是**最外圈**的自指防线（比 ④ 的代码区判更严），且**不得**靠调大期望值凑绿。
        for (名, 针, 代码区读数) in [
            ("① 写入原语", 写入针.as_str(), 写入数),
            ("② 解密点", 解密针.as_str(), 解素数),
            ("③ 存量字段", 字段针.as_str(), 字段数),
            ("④ 读取入口", 入口针.as_str(), 入口数),
        ] {
            let 源码读数 = 源.matches(针).count();
            // ★ `t235`（`AGENTS.md §3` 第二形态的升级口径）：**同时报两读数**（`P-23`：规模与两读数都常报）
            println!(
                "【VULN006 判定面·逐针】{名}：代码区读数 = {代码区读数}；整份源码读数 = {源码读数}"
            );
            assert_eq!(
                源码读数, 代码区读数,
                "自指前置：{名} 的针在**整份源码**上的出现次数必须等于代码区读数\
                 （多出来 ⇒ 有人把整串写进了注释/字符串 ⇒ 自指；`AGENTS.md §3`）"
            );
        }

        assert_eq!(
            写入数, 0,
            "★ 可逆写入原语必须**绝迹**（`t226`：要么迁移后删除、要么降为不可逆 ⇒ 本单取『删除』）——\
             实际 {写入数} 处（若为 1 ⇒ 原语被塞回来了，本单验收点直接失败）"
        );
        assert_eq!(
            解素数, 1,
            "★ 解密点必须**唯一**（`P-15`）：`Aes256Gcm::new` 构造调用实际 {解素数} 处\
             （迁移/兼容读取只允许一处实现）"
        );
        assert_eq!(
            字段数, 1,
            "存量字段（`加密密码` 的 `pub …: Option<String>` 声明）必须**在**\
             （缺了 ⇒ 旧配置解析不再兼容、账号会丢）；实际 {字段数} 处"
        );
        assert_eq!(
            入口数, 1,
            "唯一读取入口（`读取旧密文口令` 的 `pub fn` 签名）必须**唯一**（`P-15`）；实际 {入口数} 处"
        );

        // 判别力对照甲（**可失败**）：把同一个针追加到源尾 ⇒ 计数必须恰好 +1（否则本判据恒真、不算验证）
        let 变体 = format!("{}{}", 源, 写入针);
        assert_eq!(
            代码区出现数(&变体, &写入针),
            写入数 + 1,
            "判别力对照甲失败：计数不随输入变化 ⇒ 本判据恒真（`AGENTS.md §3`「恒真断言不构成验证」）"
        );

        // ★ `t230`：判别力对照乙（**入口专属**，派单要求「人为再加一处入口 ⇒ 必红」）——
        // 把**唯一**那处入口签名替换成两份 ⇒ ④ 的读数必须变 2 ⇒ 「`入口数 == 1`」那条门禁**必红**。
        // ★ 判别力证明：若 ④ 的针**拼错形态**（`t230` 修的正是这一种），本对照会立刻报 1（而非 2）⇒ 暴露无判别力。
        let 双入口 = 源.replacen(入口针.as_str(), &format!("{}{}", 入口针, 入口针), 1);
        assert_ne!(双入口, 源, "判别力对照乙：变异源必须与原文不同（否则恒真）");
        assert_eq!(
            代码区出现数(&双入口, &入口针),
            2,
            "判别力对照乙失败：人为再加一处入口后读数必须变 2\
             （否则 ④「`入口数 == 1`」无判别力 ⇒ `AGENTS.md §3`）"
        );

        // ★ `t235`（`安全审计` 的只读发现 ⇒ 把**隐式前提**变成**被断言的判定面**）：
        // 判别力对照丙 —— 把入口针的**整串**注入一处**注释**里：
        // ① **代码区**计数**不得变**（＝断言「注释被 `代码区()` 排除」这条**隐式前提**本身）；
        // ② **整份源码**计数必须 **+1**（＝同一变异源会触发 ⑤ 自指前置 ⇒ 那条前置确有判别力）。
        // ★ **可失败性（离线预演，非实测）**：若 `代码区()` 的"注释排除"被移除（或改成"含注释"）⇒
        //   同一变异源的**代码区**计数会变成 **2 ≠ 1** ⇒ 本对照**响亮变红**。
        // ★ `t250`（`T239-F1` 的根修复）：前置**从「非代码区」升级为「区类型 == 行注释」** ——
        //   「非代码区」⊋「注释」（字符串 / 原始串里的 `//` 同样非代码区）⇒ 旧前置是那条**假前提**。
        let 注释位 = 注释起点(源)
            .unwrap_or_else(|| panic!("源码里必须有行注释（门禁失效，不得静默放行）"));
        assert_eq!(
            区类型表(源)[注释位],
            区类型::行注释,
            "判别力对照丙的前置失败：注入位必须落在**行注释**区（**区类型**判定）——\
             不得只以「非代码区」充数：字符串 / 原始串里的 `//` 同样非代码区，但它**不是注释**（`t250`／`P-23`）"
        );
        // ★ `t250`（`T239-F1` 的**反例源**，可失败）：构造一份**第一处 `//` 落在字符串里**的源 ⇒
        //   新前置必须**报红**（旧前置会静默通过、把断言偷偷变成「字符串被排除」）。
        let 反例源 = format!("{}\n// {}\n", "let 甲 = \"// 不是注释\";", "真注释在这里");
        let 反例首位 = 反例源
            .find("//")
            .unwrap_or_else(|| panic!("反例源里必有 `//`（门禁失效，不得静默放行）"));
        assert_eq!(
            区类型表(&反例源)[反例首位],
            区类型::字符串,
            "`T239-F1` 反例源的自检失败：第一处 `//` 必须落在**字符串**里（否则本反例不成立）"
        );
        let 反例注释位 = 注释起点(&反例源)
            .unwrap_or_else(|| panic!("反例源里必须有真注释（门禁失效，不得静默放行）"));
        assert_ne!(
            反例注释位, 反例首位,
            "★ `T239-F1` 反例失败：`注释起点()` 必须**跳过**字符串里的 `//`\
             （若相等 ⇒ 前置仍会把它当注释 ⇒ 断言被静默降级成「字符串排除」）"
        );
        assert_eq!(
            区类型表(&反例源)[反例注释位],
            区类型::行注释,
            "★ `T239-F1` 反例失败：`注释起点()` 取到的必须是**行注释**区"
        );
        let 注释注入 = 拼接(源, 注释位 + 2, &入口针);
        assert_ne!(
            注释注入, 源,
            "判别力对照丙：变异源必须与原文不同（否则恒真）"
        );
        assert_eq!(
            代码区出现数(&注释注入, &入口针),
            入口数,
            "★ 判别力对照丙失败：整串注入**注释**后**代码区**计数必须**不变**\
             （注释须被 `代码区()` 排除；此断言失败 ⇒ 那条隐式前提已不成立）"
        );
        assert_eq!(
            注释注入.matches(入口针.as_str()).count(),
            入口数 + 1,
            "★ 判别力对照丙失败：同一变异源的**整份源码**计数必须 +1\
             （⇒ ⑤ 自指前置在那份源上**必红**）"
        );

        // ★ `t4`（`§3.6 A-16`）：判别力对照己 —— 把入口针的**整串**注入一处**字符串字面量内容内**：
        // ① **代码区**计数**不得变**（＝断言「字符串被 `代码区()` 排除」这条**隐式前提**本身；与 ⑧ 对照丙**同一手法**）；
        // ② **整份源码**计数必须 **+1**（＝同一变异源会触发 ⑤ 自指前置 ⇒ 那条前置确有判别力）。
        // ★ 前置**钉在区类型**上（同 ⑧ 的 `t250` 口径）：注入位必须是 **字符串** 区，且**注入的整串**整段在字符串区内
        //   —— 不得只以「非代码区」充数：注释 / 原始串 / 字符字面量里的同形文本同样非代码区，但它**不是字符串**。
        // ★ **可失败性**：若 `代码区()` 的**字符串排除**失效 ⇒ 同一变异源的**代码区**读数会变成 `入口数 + 1` ≠ `入口数`
        //   ⇒ 本对照**响亮变红**；★ 「破坏该排除 ⇒ 必红」的**离线复刻实跑**在
        //   `docs/audit/checks-82/a16-config.check.js`（**等级 = 可复现**，成员自写复刻，`P-18`）。
        let 区表源 = 区类型表(源);
        let 字符串开位 = 区表源
            .iter()
            .enumerate()
            .position(|(位, 区)| *区 == 区类型::字符串 && 源.as_bytes()[位] == b'"')
            .unwrap_or_else(|| panic!("源码里必须有字符串字面量（门禁失效，不得静默放行）"));
        assert_eq!(
            区表源[字符串开位 + 1],
            区类型::字符串,
            "判别力对照己的前置失败：注入位必须落在**字符串**区（**区类型**判定）——\
             不得只以「非代码区」充数：注释 / 原始串 / 字符字面量里的同形文本同样非代码区，但它**不是字符串**"
        );
        let 字符串注入 = 拼接(源, 字符串开位 + 1, &入口针);
        assert_ne!(
            字符串注入, 源,
            "判别力对照己：变异源必须与原文不同（否则恒真）"
        );
        let 注入区表 = 区类型表(&字符串注入);
        assert!(
            注入区表[字符串开位 + 1..字符串开位 + 1 + 入口针.len()]
                .iter()
                .all(|区| *区 == 区类型::字符串),
            "判别力对照己的前置失败：注入的针**整串**必须整段落在**字符串**区内\
             （否则本对照断言的不是「字符串排除」⇒ 判据静默降级）"
        );
        // ★ **两读数前置**（`t235`／`t230` 体例）：**同时报**「代码区读数」与「整份源码读数」（口径 = 出现次数）
        let 己代码读 = 代码区出现数(&字符串注入, &入口针);
        let 己整份读 = 字符串注入.matches(入口针.as_str()).count();
        println!(
            "【VULN006 对照己】字符串内注入：代码区读数 = {己代码读}；整份源码读数 = {己整份读}；\
             原文读数 = {入口数}（口径 = 出现次数）"
        );
        assert_eq!(
            己代码读, 入口数,
            "★ 判别力对照己失败：整串注入**字符串**后**代码区**计数必须**不变**\
             （字符串须被 `代码区()` 排除；此断言失败 ⇒ 那条隐式前提已不成立）"
        );
        assert_eq!(
            己整份读,
            入口数 + 1,
            "★ 判别力对照己失败：同一变异源的**整份源码**计数必须 +1\
             （⇒ ⑤ 自指前置在那份源上**必红**）"
        );
        // ★ **正对照臂**（`P-24`：可失败对照 ＋ 正对照 ≥ 2 臂 ＋ 不可判出口）：同一批构造里，把入口针注入
        //   **代码区**（取**第一处代码区内的换行**之后 ⇒ 不落在任何字面量 / 注释边界上）⇒ **代码区**读数必须 **+1**
        //   ⇒ 证明「己」的**不变**不是恒真（差异可控、可归因到字符串排除这一条）。取不到 ⇒ **响亮失败**。
        let 代码换行位 = 区表源
            .iter()
            .enumerate()
            .position(|(位, 区)| *区 == 区类型::代码 && 源.as_bytes()[位] == b'\n')
            .unwrap_or_else(|| panic!("源码里必须有代码区内的换行（门禁失效，不得静默放行）"));
        let 代码注入 = 拼接(源, 代码换行位 + 1, &入口针);
        let 代码注入区表 = 区类型表(&代码注入);
        assert!(
            代码注入区表[代码换行位 + 1..代码换行位 + 1 + 入口针.len()]
                .iter()
                .all(|区| *区 == 区类型::代码),
            "判别力对照己·正对照臂的前置失败：注入的针必须整段落**代码区**（否则本臂不成立）"
        );
        assert_eq!(
            代码区出现数(&代码注入, &入口针),
            入口数 + 1,
            "★ 判别力对照己·正对照臂失败：注入**代码区**后读数必须 +1（否则本对照无判别力）"
        );
    }

    /// ★ `t250`（`T239-F2` 根修复的**判别力对照丁**）：**字面量盲区外注入 ⇒ 代码区计数必须变**。
    ///
    /// 三组断言（各自可失败；**旧扫描器在同一批断言上必红**，见本条上方「反向对照的等级」说明）：
    /// ① 两处 `b'"'` 之间的**真代码**必须在代码区（旧实现把字符字面量里的 `"` 当字符串开头 ⇒ 该段被吞）；
    /// ② 原始串**内容**（内含 `"`）必须整段非代码、**原始串之后**的真代码必须在代码区
    ///    （旧实现会在内容的 `"` 处提前收口 ⇒ 后半段被判为代码）；
    /// ③ 在**盲区外**再插一处同形文本 ⇒ 代码区读数必须 **+1**（否则该区不在判定面内 ⇒ 判据无判别力）。
    #[test]
    fn vuln006_判别力对照丁_字面量盲区必红() {
        let 针 = "let 乙";
        // ① 字符字面量盲区（`b'"'` … `b'"'`）
        let 盲区 = r##"let 甲 = b'"'; let 乙 = 7; let 丙 = b'"';"##;
        assert_eq!(
            盲区.matches(针).count(),
            1,
            "对照丁自检：盲区源里 `let 乙` 应恰有 1 处"
        );
        assert_eq!(
            代码区出现数(盲区, 针),
            1,
            "★ `T239-F2` 失败：两处 `b'\"'` 之间的**真代码**必须落在代码区\
             （旧实现把字符字面量里的 `\"` 当字符串开头 ⇒ 这一段被吞进'字符串'）"
        );
        // ② 原始串（内容里含 `"` ⇒ 旧实现把"字符串"提前收口、后半段被判为代码）
        let 原串源 = r##"let 甲 = r#"内 " 部"#; let 乙 = 9;"##;
        assert_eq!(
            代码区出现数(原串源, "内"),
            0,
            "★ `T239-F2` 失败：原始串**内容**必须在**非代码区**"
        );
        assert_eq!(
            代码区出现数(原串源, 针),
            1,
            "★ `T239-F2` 失败：原始串**之后**的真代码必须在**代码区**"
        );
        // ③ 盲区外注入 ⇒ 计数必须变（可失败；若该区被静默排除，本断言即红）
        let 注入后 = format!("{} {}", 盲区, "let 乙 = 8;");
        assert_ne!(注入后, 盲区, "对照丁：变异源必须与原文不同（否则恒真）");
        // 判定面读数常报（`P-23`：代码区 / 整份源码**两读数**都报，便于审计比对）
        println!(
            "【VULN006 对照丁】盲区源（两处 b'\"' 之间）`{针}`：代码区读数 = {}；整份源码读数 = {}；\
             原始串（含 `\"`）内容读数 = {}；原始串之后 `{针}` 代码区读数 = {}；盲区外注入后代码区读数 = {}",
            代码区出现数(盲区, 针),
            盲区.matches(针).count(),
            代码区出现数(原串源, "内"),
            代码区出现数(原串源, 针),
            代码区出现数(&注入后, 针)
        );
        assert_eq!(
            代码区出现数(&注入后, 针),
            2,
            "★ 判别力对照丁失败：盲区外注入后**代码区**读数必须 +1\
             （否则该区不在判定面内 ⇒ 判据无判别力，`AGENTS.md §3`）"
        );
    }

    /// ★ `t250`（`T239-F2`：**实作面 == 自述面**）的**判别力对照戊**：**区类型**逐类成立。
    ///
    /// 每条断言取该区的一个**代表位**（用**子串定位**，不用行号 / 字符数当界，`P-20`），断言其**区类型**；
    /// 六类区各至少 1 条 ＋ 四条**反例保护**：① 字面量**前缀字节一并入区**（`b'/'`／`b"…"`／`br#"…"#` 的
    /// 前缀 —— `t265` 口径统一，见 `区类型` 的 doc 登记）；
    /// ② 生命周期 `'a` **不是**字符字面量；③ **嵌套**块注释的后半仍是块注释；
    /// ④ 原始串里的 `//` 属于**原始串**区（`注释起点()` 必须跳过它 —— `T239-F1` 的同一形态）。
    /// ★ 旧扫描器在**字符字面量 / 原始串 / 嵌套注释**三类上**必红**（离线反向对照：同一批用例 5/8 红）。
    #[test]
    fn vuln006_判别力对照戊_区类型六类逐类成立() {
        let 源 = r##"let 甲 = 'x'; let 乙 = '\n'; let 丙 = b'/'; let 丁 = r#"内 " 部"#; let 戊 = br#"字节"#;
let 己 = b"字节串"; let 庚 = "转义\"引号"; // 行注释里的 // 与 r#" 都不算注释
/* 块 /* 嵌套 */ 注释 */
fn 辛<'a>(壬: &'a str) -> &'a str { 壬 }"##;
        let 表 = 区类型表(源);
        let 取 = |子: &str| -> 区类型 {
            let 位 = 源
                .find(子)
                .unwrap_or_else(|| panic!("对照戊：用例源里找不到该子串（门禁失效，不得静默放行）"));
            表[位]
        };
        assert_eq!(取("'x'"), 区类型::字符字面量, "对照戊：普通字符字面量");
        assert_eq!(取("'\\n'"), 区类型::字符字面量, "对照戊：转义字符字面量");
        assert_eq!(
            取("b'/';"),
            区类型::字符字面量,
            "对照戊①（`t265` 口径统一）：`b'/'` 的**前缀字节 `b` 一并计入字符字面量区**\
             （与 `br#\"…\"#` 的既有做法一致；旧口径「前缀 = 代码」自相矛盾，已消除）"
        );
        assert_eq!(取("'/'"), 区类型::字符字面量, "对照戊：字节字符字面量的内容");
        assert_eq!(
            取("b\"字节串\""),
            区类型::字符串,
            "对照戊①（`t265`）：`b\"…\"` 的**前缀 `b`** 一并计入**字符串**区"
        );
        assert_eq!(
            取("br#\"字节\"#"),
            区类型::原始串,
            "对照戊①（`t265`）：`br#\"…\"#` 的**前缀 `br`** 一并计入**原始串**区（与 ④⑤ 同口径）"
        );
        assert_eq!(取("内"), 区类型::原始串, "对照戊：原始串（内容含 `\"`）");
        assert_eq!(取("字节\"#"), 区类型::原始串, "对照戊：字节原始串 `br#\"…\"#`");
        assert_eq!(取("字节串"), 区类型::字符串, "对照戊：字节串 `b\"…\"`");
        assert_eq!(取("引号"), 区类型::字符串, "对照戊：含转义的字符串");
        assert_eq!(取("行注释里的"), 区类型::行注释, "对照戊：行注释");
        assert_eq!(取("嵌套"), 区类型::块注释, "对照戊：块注释前半");
        assert_eq!(
            取("注释 */"),
            区类型::块注释,
            "对照戊反例③：**嵌套**块注释的**后半**仍是块注释（旧实现在内层 `*/` 处就收口 ⇒ 后半被判为代码）"
        );
        assert_eq!(
            取("'a>"),
            区类型::代码,
            "对照戊反例②：生命周期 `'a` **不是**字符字面量（否则 `&'a str` 会被当成未闭合字面量）"
        );
        assert_eq!(取("let 甲"), 区类型::代码, "对照戊：普通代码");
        let 首位 = 注释起点(源).expect("对照戊：源里必须有行注释");
        assert_eq!(表[首位], 区类型::行注释, "对照戊：`注释起点()` 必须取到**行注释**区");
        // 反例保护④（`T239-F1` 的同一形态）：原始串里的 `//` 不是行注释
        let 源2 = r##"let 甲 = r#"见 // 不是注释"#; // 真注释"##;
        let 表2 = 区类型表(源2);
        let 首2 = 源2.find("//").expect("对照戊：源2 里必有 `//`");
        assert_eq!(
            表2[首2],
            区类型::原始串,
            "对照戊反例④：原始串里的 `//` 属于**原始串**区（不是行注释）"
        );
        let 注2 = 注释起点(源2).expect("对照戊：源2 里必须有真注释");
        assert_ne!(
            注2, 首2,
            "对照戊反例④（`T239-F1` 同形）：`注释起点()` 必须**跳过**原始串里的 `//`"
        );
        assert_eq!(表2[注2], 区类型::行注释, "对照戊反例④：取到的必须是行注释区");
    }
}
