//! TLS 传输层加密模块
//!
//! 使用 rustls + tokio-rustls 实现异步 TLS。
//! 首次启动时通过 rcgen 程序化生成 **CA（信任锚）→ 叶证书**（★ `t186` 起；此前是"单张自签
//! 叶证书兼作信任锚"），持久化到 config/ 目录，后续启动直接加载。
//!
//! ★ **`t186`（`VULN-014`/`VULN-015`）的角色分离**：`ca.pem`（可分发，客户端**只**信它）
//! 与 `ca-key.pem`（**仅服务端**）不再是"同一张叶证书与其私钥" ⇒ 锚的私钥落盘不再等于
//! "交付冒充服务端的能力"。客户端启动时还会**校验锚真的是 CA**（[`锚是ca`]）。

use std::path::Path;
use std::sync::Arc;
use serde::Deserialize;

// ── TLS 配置结构体 ──────────────────────────────────────────────────────────

fn 默认tls启用() -> bool { false }
fn 默认证书路径() -> String { "config/cert.pem".to_string() }
fn 默认密钥路径() -> String { "config/key.pem".to_string() }
fn 默认ca证书路径() -> String { "config/ca.pem".to_string() }
fn 默认ca密钥路径() -> String { "config/ca-key.pem".to_string() }

/// TLS 配置 —— **四条证书材料路径的唯一登记源**（`P-15`）。
///
/// ★ `t186`（`VULN-014`）：新增 `ca证书路径`（**信任锚**，可分发）与 `ca密钥路径`
/// （**CA 私钥，仅服务端持有、绝不随客户端分发**）。二者都是**配置项**（有默认值），
/// ⇒ 客户端**不再**在代码里硬编码 `config/cert.pem`（那正是"锚 = 客户端工作目录里的
/// 那个文件"的成因）。
#[derive(Debug, Clone, Deserialize)]
pub struct Tls配置 {
    /// 是否启用 TLS 加密传输，默认 false（兼容现有部署）
    #[serde(rename = "启用", default = "默认tls启用")]
    pub 启用: bool,
    /// **叶证书** PEM 路径（服务端持有；由 CA 签发）
    #[serde(rename = "证书路径", default = "默认证书路径")]
    pub 证书路径: String,
    /// **叶私钥** PEM 路径（仅服务端；写入时权限收紧）
    #[serde(rename = "密钥路径", default = "默认密钥路径")]
    pub 密钥路径: String,
    /// **CA 证书**（＝信任锚）PEM 路径 —— **可分发**，客户端只信它
    #[serde(rename = "ca证书路径", default = "默认ca证书路径")]
    pub ca证书路径: String,
    /// **CA 私钥** PEM 路径 —— **仅服务端**，不随客户端分发（写入时权限收紧）
    #[serde(rename = "ca密钥路径", default = "默认ca密钥路径")]
    pub ca密钥路径: String,
    /// ★ `t248`（`T-25`）**预置锚指纹 pin** —— `SHA-256(锚 DER)` 的**小写 hex（64 字符）**。
    ///
    /// `None`（缺省，配置里不写这个键）⇒ **不钉** ⇒ 行为与 `t248` 之前（只校验"锚是 CA"）
    /// **逐字一致**（TOFU 兼容）。写了非空值 ⇒ **握手期强制**：本机 `ca证书路径` 指向的锚
    /// 指纹与它不一致即**拒绝握手**。口径见 [`证书指纹`]。
    #[serde(rename = "引脚锚指纹", default)]
    pub 引脚锚指纹: Option<String>,
    /// ★ `t248`（`T-25`）**预置叶子指纹 pin** —— 同口径的 hex；按 `证书分发方案.md` §5.2 的字段语义，
    /// 它**只作变更告警、不做硬拒绝**（否则服务端每次轮换叶子都要用户重新配对，背离自建 CA 的收益）。
    #[serde(rename = "引脚叶子指纹", default)]
    pub 引脚叶子指纹: Option<String>,
}

impl Default for Tls配置 {
    fn default() -> Self {
        Self {
            启用: 默认tls启用(),
            证书路径: 默认证书路径(),
            密钥路径: 默认密钥路径(),
            ca证书路径: 默认ca证书路径(),
            ca密钥路径: 默认ca密钥路径(),
            引脚锚指纹: None,
            引脚叶子指纹: None,
        }
    }
}

// ════════════════════════════════════════════════════════════════════════════
// ★ `t186`（`VULN-014`/`VULN-015`）：**信任锚形态判定**（纯函数：无 IO、无 feature 门控）
// ════════════════════════════════════════════════════════════════════════════
//
// **要解决的问题（一句话）**：客户端把"某个本机文件"当信任锚 —— 而**锚必须是 CA**
//（`basicConstraints: CA:TRUE` ＋ `keyUsage: keyCertSign`）。否则仓库唯一真跑握手的证据
//（`AC8`：`CA:TRUE+keyCertSign` → 叶）与**生产锚形态**不是同一个东西 ⇒ 判定照旧绿、生产形态
// 未被覆盖（`VULN-015` 的 `P-23` 同族问题）。
//
// **为什么不引依赖**：`x509-parser` 被 rcgen 的 feature 门控、`webpki` 不在本 crate 依赖内，
// 而 `Cargo.toml` **不在本单 inScope**（不得新增依赖）⇒ 本节只解析**需要的两个扩展**：
// 极简 DER TLV 游标（短式/长式长度）＋ PEM 拆壳（`base64` 是 crate **既有**直接依赖）。
//
// **覆盖范围如实登记（不夸大）**：本判定**不做**签名链验证、**不做**有效期/名字/SAN 校验
// （那些由 rustls/webpki 在**握手期**做）；它只回答"这个锚**形式上是 CA** 吗" —— 这正是
// `VULN-015` 的判定面，也是"锚可替换"（`VULN-014`）能在**启动期**被挡下的那一层。

/// 稳定错误码：信任锚文件不存在或不可读（fail-closed ⇒ 拒绝构造客户端 TLS 配置）
pub const 码_锚文件缺失: &str = "E_TLS_ANCHOR_MISSING";
/// 稳定错误码：信任锚内容不可解析（PEM 拆壳失败 / DER 结构不是 X.509 证书）
pub const 码_锚不可解析: &str = "E_TLS_ANCHOR_UNREADABLE";
/// 稳定错误码：信任锚**不是 CA**（缺 `CA:TRUE`，或带 `keyUsage` 但未置 `keyCertSign`）
pub const 码_锚不是ca: &str = "E_TLS_ANCHOR_NOT_CA";
/// ★ `t196`（`T193-F1`）：信任锚的 DER **结构歧义** —— 重复 `[3]` 扩展段，或**同一 OID** 的扩展重复。
///
/// **为什么与 [`码_锚不是ca`] 分开登记**：它说的不是"这张证书不是 CA"，而是"**这张证书的判定面不唯一**"
/// （修复前是"最后一条赢" ⇒ 判定结果取决于编码顺序，而 webpki 会按 RFC 5280 拒绝这种证书 ⇒
/// 我们的判定面与握手期判定面**不一致** ⇒ 必须 fail-closed）。
pub const 码_锚DER歧义: &str = "E_TLS_ANCHOR_AMBIGUOUS_DER";
/// ★ `t196`（`VULN-014` 分支① 根治）：私钥权限收紧失败（**fail-closed**：失败即拒绝继续）。
pub const 码_私钥权限收紧失败: &str = "E_TLS_KEY_PERMISSION";

/// `basicConstraints` 的 OID 内容（2.5.29.19）
const OID_基本约束: &[u8] = &[0x55, 0x1D, 0x13];
/// `keyUsage` 的 OID 内容（2.5.29.15）
const OID_密钥用法: &[u8] = &[0x55, 0x1D, 0x0F];

/// 极简 DER 游标：只认 X.509 里用到的 TLV（长度支持短式与 1~4 字节长式）。
///
/// **为什么自己写**：见本节上文（不得新增依赖）。**边界**：任何越界/不合法长度都返回 `None`
/// ⇒ 调用方按"不可解析"**拒绝**（fail-closed），**不**猜测。
struct Der游标<'a> {
    数据: &'a [u8],
    位置: usize,
}

impl<'a> Der游标<'a> {
    fn 新(数据: &'a [u8]) -> Self {
        Self { 数据, 位置: 0 }
    }

    /// 读一个 TLV：返回 `(标签, 内容)`；结构不合法一律 `None`
    fn 读tlv(&mut self) -> Option<(u8, &'a [u8])> {
        let 标签 = *self.数据.get(self.位置)?;
        self.位置 += 1;
        let 首长度 = *self.数据.get(self.位置)?;
        self.位置 += 1;
        let 长度 = if 首长度 & 0x80 == 0 {
            usize::from(首长度)
        } else {
            let 字节数 = usize::from(首长度 & 0x7F);
            if 字节数 == 0 || 字节数 > 4 {
                return None;
            }
            let mut 累加 = 0usize;
            for _ in 0..字节数 {
                let 字节 = *self.数据.get(self.位置)?;
                self.位置 += 1;
                累加 = (累加 << 8) | usize::from(字节);
            }
            累加
        };
        let 结束 = self.位置.checked_add(长度)?;
        let 内容 = self.数据.get(self.位置..结束)?;
        self.位置 = 结束;
        Some((标签, 内容))
    }
}

/// `basicConstraints` 的 `extnValue`（其内是 DER `SEQUENCE { cA BOOLEAN DEFAULT FALSE, … }`）
fn 基本约束是ca(extn值: &[u8]) -> bool {
    let mut 游标 = Der游标::新(extn值);
    let Some((标签, 序列体)) = 游标.读tlv() else {
        return false;
    };
    if 标签 != 0x30 {
        return false;
    }
    let mut 序列 = Der游标::新(序列体);
    while let Some((标签, 内容)) = 序列.读tlv() {
        match 标签 {
            // BOOLEAN：`cA`（DEFAULT FALSE ⇒ **缺省即非 CA**）
            0x01 => return 内容.first().copied().unwrap_or(0) != 0,
            // INTEGER：`pathLenConstraint` —— 它**只能**跟在 `cA` 之后出现 ⇒ 走到这里说明无 `cA`
            0x02 => return false,
            _ => continue,
        }
    }
    false
}

/// `keyUsage` 的 `extnValue`（其内是 `BIT STRING`）是否置了 `keyCertSign`。
///
/// 位序：X.509 的 `keyUsage` 位 0 = MSB，`keyCertSign` = 位 5 ⇒ 首字节掩码 `0x04`；
/// `BIT STRING` 内容的第 1 字节是"未使用位数"。
fn 密钥用法含keycertsign(extn值: &[u8]) -> bool {
    let mut 游标 = Der游标::新(extn值);
    let Some((标签, 位串)) = 游标.读tlv() else {
        return false;
    };
    if 标签 != 0x03 {
        return false;
    }
    match 位串.split_first() {
        Some((_未使用位数, 位数据)) => 位数据.first().map(|字节| 字节 & 0x04 != 0).unwrap_or(false),
        None => false,
    }
}

/// ★ `t186`（`VULN-014`/`VULN-015`）：**信任锚必须是 CA** 的判定（纯函数，输入 = 证书 DER）。
///
/// **判据（两条，缺一即拒）**：
/// ① `basicConstraints` 存在且 `cA = TRUE`（缺该扩展 ⇒ X.509 默认 `FALSE` ⇒ 不是 CA）；
/// ② **若**证书带 `keyUsage`，则必须置 `keyCertSign`（该扩展可选：**不带**按 RFC 视为不受限，
/// 故"不带"不算违规 —— 这一点如实写明，避免把合法锚误拒）。
///
/// 返回 `Err(稳定码)`：不是 CA ⇒ [`码_锚不是ca`]；结构不可解析 ⇒ [`码_锚不可解析`]；
/// **结构歧义**（重复 `[3]` / 同 OID 重复，`t196` 新增）⇒ [`码_锚DER歧义`]（一律 fail-closed）。
pub fn 锚是ca(der: &[u8]) -> Result<(), &'static str> {
    // Certificate ::= SEQUENCE { tbsCertificate, … }
    let mut 顶层 = Der游标::新(der);
    let (标签, 证书体) = 顶层.读tlv().ok_or(码_锚不可解析)?;
    if 标签 != 0x30 {
        return Err(码_锚不可解析);
    }
    let mut 证书游标 = Der游标::新(证书体);
    let (标签, tbs) = 证书游标.读tlv().ok_or(码_锚不可解析)?;
    if 标签 != 0x30 {
        return Err(码_锚不可解析);
    }

    // 在 TBSCertificate 里找 [3] EXPLICIT Extensions（其余字段不解析 ⇒ 逐个走过即可）
    // ★ `t196`（`T193-F1`）：`[3]` **出现 > 1 即 fail-closed**。修复前是"最后一条赢"
    //（`扩展清单 = Some(内容)` 覆盖）⇒ 畸形 DER 下"用的是哪一份扩展"取决于**编码顺序**，
    // 而 webpki/RFC 5280 下这种证书**不合规** ⇒ 我们的判定面与握手期判定面不一致。
    let mut tbs游标 = Der游标::新(tbs);
    let mut 扩展清单: Option<&[u8]> = None;
    let mut 扩展段数: usize = 0;
    while let Some((标签, 内容)) = tbs游标.读tlv() {
        if 标签 == 0xA3 {
            扩展段数 += 1;
            if 扩展段数 > 1 {
                return Err(码_锚DER歧义);
            }
            扩展清单 = Some(内容);
        }
    }
    // 没有任何扩展 ⇒ basicConstraints 缺席 ⇒ `cA` 默认 FALSE ⇒ **不是 CA**
    let Some(扩展清单) = 扩展清单 else {
        return Err(码_锚不是ca);
    };

    let mut 清单游标 = Der游标::新(扩展清单);
    let (标签, 清单) = 清单游标.读tlv().ok_or(码_锚不可解析)?;
    if 标签 != 0x30 {
        return Err(码_锚不可解析);
    }
    let mut 条目游标 = Der游标::新(清单);
    let mut 是ca = false;
    let mut 密钥用法: Option<&[u8]> = None;
    // ★ `t196`（`T193-F1`）：**同一 OID 的扩展 > 1 即 fail-closed** —— RFC 5280 §4.2 原文
    //「A certificate MUST NOT include more than one instance of a particular extension.」
    // ⇒ 重复条目不是"无害冗余"，而是**不合规编码**；修复前"最后一条赢"会让 basicConstraints /
    // keyUsage 的取值取决于顺序（验证者自写 DER 镜像的 15 用例里，畸形三形态现役均返 `Ok`）。
    let mut 已见OID: Vec<&[u8]> = Vec::with_capacity(8);
    while let Some((标签, 条目)) = 条目游标.读tlv() {
        if 标签 != 0x30 {
            continue;
        }
        let mut 条目内容 = Der游标::新(条目);
        let Some((标签, oid)) = 条目内容.读tlv() else {
            continue;
        };
        if 标签 != 0x06 {
            continue;
        }
        // 先把 OID 记账（即使本条目的 extnValue 结构不完整 ⇒ 重复 OID 仍然要被发现）
        if 已见OID.contains(&oid) {
            return Err(码_锚DER歧义);
        }
        已见OID.push(oid);
        let Some((标签, 值一)) = 条目内容.读tlv() else {
            continue;
        };
        // Extension ::= SEQUENCE { extnID, critical BOOLEAN DEFAULT FALSE, extnValue OCTET STRING }
        let (标签, 值) = if 标签 == 0x01 {
            match 条目内容.读tlv() {
                Some(下一个) => 下一个,
                None => continue,
            }
        } else {
            (标签, 值一)
        };
        if 标签 != 0x04 {
            continue;
        }
        if oid == OID_基本约束 {
            是ca = 基本约束是ca(值);
        } else if oid == OID_密钥用法 {
            密钥用法 = Some(值);
        }
    }

    if !是ca {
        return Err(码_锚不是ca);
    }
    if let Some(位串) = 密钥用法 {
        if !密钥用法含keycertsign(位串) {
            return Err(码_锚不是ca);
        }
    }
    Ok(())
}

/// 从 PEM 文本取出**全部** `CERTIFICATE` 段的 DER（纯函数）。
///
/// **不做猜测**：无 PEM 头/尾 ⇒ 该段跳过（返回空表 ⇒ 调用方按 [`码_锚不可解析`] 拒绝），
/// **不**把 base64 之外的内容当证书（那会让"锚文件被换成任意文本"变成另一种静默接受）。
pub fn pem解码全部(pem文本: &str) -> Vec<Vec<u8>> {
    use base64::engine::general_purpose::STANDARD;
    use base64::Engine as _;

    const 头: &str = "-----BEGIN CERTIFICATE-----";
    const 尾: &str = "-----END CERTIFICATE-----";

    let mut 结果: Vec<Vec<u8>> = Vec::new();
    let mut 剩余 = pem文本;
    while let Some(起) = 剩余.find(头) {
        let 之后 = &剩余[起 + 头.len()..];
        let Some(止) = 之后.find(尾) else {
            break;
        };
        let 主体: String = 之后[..止].chars().filter(|字符| !字符.is_whitespace()).collect();
        if let Ok(der) = STANDARD.decode(主体.as_bytes()) {
            结果.push(der);
        }
        剩余 = &之后[止 + 尾.len()..];
    }
    结果
}

// ── 证书生成与加载 ──────────────────────────────────────────────────────────

#[cfg(feature = "tls")]
mod tls_impl {
    use super::*;
    use std::io::BufReader;

    pub use tokio_rustls::{TlsAcceptor, TlsConnector, client::TlsStream};
    pub use rustls::{ServerConfig, ClientConfig, pki_types::{CertificateDer, PrivateKeyDer, ServerName}};
    pub use rustls_pemfile::{certs, private_key};

    /// 公钥材料（证书）的**唯一写入点** —— 证书**本来就是可分发**的，故不做权限收紧
    ///（收紧只针对私钥；这条注释是为了让"为什么这里不需要收紧"可被审计一眼看到）。
    fn 写公钥文件(路径: &str, 内容: &str) -> Result<(), anyhow::Error> {
        std::fs::write(路径, 内容)
            .map_err(|e| anyhow::anyhow!("证书文件写入失败（{}）: {}", 路径, e))?;
        Ok(())
    }

    /// ★ `t186`（`VULN-014`）：**私钥落盘的唯一写入点** —— 权限收紧只在这里做**一次**（`P-15`）。
    /// 任何新增的私钥写入都必须走本函数（`生成证书链` 的两处私钥都已走它）。
    ///
    /// ★ `t196`（`VULN-014` 分支① 根治）：收紧**失败即上抛**（`?`）—— 不再"记日志后继续"。
    ///
    /// ★★ `t272`（**暴露窗口根治**）：改动前是 `std::fs::write(路径, 内容)`（**先把密钥字节写盘**）
    /// 之后才 `收紧私钥权限` ⇒ 两者之间存在一个**窗口**：窗口内私钥文件带的是**父目录继承来的 6 条 ACE**
    ///（`t264` 实测：`S-1-4-…`／`CodexSandboxUsers:Modify`／`S-1-5-21-…`／`SYSTEM`／`Administrator`／
    /// `Administrators`，全部 `inherited=True`）⇒ 本机其它主体在该窗口内**可读私钥**。
    /// ⇒ 现在改为 **① 只建空文件（0 字节）→ ② 立即收紧权限 → ③ 才写密钥字节 → ④ 写后复核**：
    /// 窗口内盘上**没有任何密钥字节** ⇒ 暴露面**从根上**消除（不是"把收紧提前一点"的补丁 ——
    /// 判据是**"密钥字节存在于盘上时，DACL 必须已经是最小集"**，由 [`写入私钥核心`] 的
    /// **阶段观察者**在运行期钉住，见用例 `t35_私钥暴露窗口_写字节之前必须已收紧`）。
    ///
    /// ★ 语义保持（`P-15`：私钥写入仍**唯一**）：`收紧私钥权限` 的 `?` 上抛仍在（挪到 [`写入私钥核心`]
    /// 里、**在写入任何密钥字节之前**），失败仍沿 `写私钥文件 → 生成证书链 → 确保证书就绪 →
    /// 创建服务端tls配置` **连锁上抛** ⇒ 权限没收紧到位就不建 TLS 服务端配置；区别是此刻盘上
    /// **只剩一个 0 字节文件**，不带任何密钥材料。
    fn 写私钥文件(路径: &str, 内容: &str) -> Result<(), anyhow::Error> {
        写入私钥核心(路径, 内容.as_bytes(), |_, _| {})
    }

    /// ★★ `t272`：**私钥落盘核心**（`写私钥文件` 的实作）= **建空文件 → 收紧 → 写字节 → 复核**。
    ///
    /// **阶段观察者** `观察者(阶段, 路径)`：生产路径传**空闭包**（零行为变化）；门禁用例传探针 ⇒
    /// 在**运行期**逐阶段**独立**读「文件字节数」＋「`回读私钥acl` 结果」，从而把**时序**做成
    /// **可失败**判据（判据 = "**收紧那一刻盘上必须是 0 字节**" 且 "**字节存在时 DACL 必须已最小**"；
    /// 若有人把写入挪回收紧之前 ⇒ 该阶段 `字节数 > 0` ⇒ **用例必红**）。
    ///
    /// **本机约束（不得省略）**：`OpenOptions::create` 建出来的文件**必然**先带父目录继承来的那套 ACE，
    /// 这是 Windows 的默认继承语义（`t264` 控制组实测 = 6 条）⇒ 本函数**不能**让文件"生来就是最小集"，
    /// 只能保证**最小集早于任何密钥字节**（`AGENTS §8`：这是**源头解**，不是症状处的注释/断言）。
    /// 若要"生来即最小集"需 `CreateFileW` ＋ `SECURITY_ATTRIBUTES`（`Win32::Storage::FileSystem`
    /// feature 面），本单**不**动 `Cargo.toml`（`inScope` 恰为 `tls.rs`）⇒ 留作可选加固项，如实登记。
    ///
    /// ★★ `t277`（**可见性根因级修正**）：本函数**必须**被**门禁用例**调用（`T35_私钥暴露窗口_…` 的
    /// 阶段观察者在**运行期**取证），而该用例住在 `#[cfg(all(test, feature = "tls"))] mod tests`
    ///（本文件 **行 1565**）里 —— 它与 `tls_impl`（行 327）是**兄弟模块** ⇒ 二者**最小公共祖先**
    /// = `crate::common::tls` = **`tls_impl` 的 `super`** ⇒ **最小够用的可见性 = `pub(super)`**
    ///（比 `pub(crate)`／`pub` **都更窄**；★ 更窄的 `pub(in crate::…::tests)` 这类写法**不可行**：
    /// `pub(in path)` 要求该 path 是**本项的祖先**，而 `tests` 不是 `tls_impl` 的祖先）。
    /// ★ `t272` 的原始缺陷：此处只写 `fn`（= **私有** ⇒ 仅 `tls_impl` 及其**后代**可见）⇒ 兄弟模块里的
    /// 用例**不可达** ⇒ 环 9 实测 `E0425`：`function crate::tls::tls_impl::写入私钥核心 exists but is inaccessible`。
    pub(super) fn 写入私钥核心(
        路径: &str,
        内容: &[u8],
        mut 观察者: impl FnMut(&'static str, &str),
    ) -> Result<(), anyhow::Error> {
        use std::io::Write;

        // ① 只**建空文件**（`truncate` ⇒ 此刻盘上 0 字节密钥材料；DACL 仍是父目录继承来的那一套）
        let mut 文件 = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(路径)
            .map_err(|e| anyhow::anyhow!("私钥文件创建失败（{}）: {}", 路径, e))?;
        观察者("①建空文件后（尚未写密钥字节）", 路径);

        // ② ★ 在**写入任何密钥字节之前**收紧权限（失败 ⇒ 上抛 ⇒ 不建 TLS 服务端配置；此刻盘上 0 字节）
        收紧私钥权限(路径)?;
        观察者("②收紧权限后（尚未写密钥字节）", 路径);

        // ③ 现在才把密钥字节写进去（DACL 已是最小集 ⇒ 不存在"带默认权限的私钥"时间窗）
        文件
            .write_all(内容)
            .map_err(|e| anyhow::anyhow!("私钥文件写入失败（{}）: {}", 路径, e))?;
        文件
            .flush()
            .map_err(|e| anyhow::anyhow!("私钥文件刷盘失败（{}）: {}", 路径, e))?;
        drop(文件);
        观察者("③写入密钥字节后", 路径);

        // ④ 写后复核：写入**不会**改变 DACL ⇒ 此刻仍必须是最小集；不满足 ⇒ 响亮失败（不降级）
        #[cfg(target_os = "windows")]
        {
            回读私钥acl(路径)?;
        }
        Ok(())
    }

    /// ★ `t196`（`VULN-014` 分支① 根治 · **Unix 实现**）：私钥权限收紧 —— 用**系统 API**，
    /// 并**回读校验实际效果**；任何一步失败 ⇒ `Err(码_私钥权限收紧失败…)`。
    ///
    /// **改动前（当时形态，`t192` 判定「未完成」的依据）**：走 `chmod 600` **子进程**，
    /// 三种结果（成功/失败/无法执行）**都只写日志**、函数返回 `()` ⇒ 收紧失败时私钥**仍为默认权限**
    /// 且 `ca-key.pem` **照旧被加载使用**。按 `AGENTS.md §6`「日志里已写 **不算** pass」⇒
    /// `VULN-014` 保持未关闭。
    ///
    /// **改动后（根治）**：`std::fs::set_permissions` ＋ `PermissionsExt`（**不再调 `chmod`**）
    /// ⇒ 再 `metadata()` **回读**并要求 `mode & 0o077 == 0` ⇒ **效果可断言**（测试见
    /// `VULN014_收紧私钥权限真实效果与失败路径`）；失败时错误沿
    /// `写私钥文件 → 生成证书链 → 确保证书就绪 → 创建服务端tls配置` **连锁上抛** ⇒
    /// **权限没收紧到位就不建 TLS 服务端配置**（不"带着默认权限的锚私钥继续跑"）。
    #[cfg(unix)]
    pub fn 收紧私钥权限(路径: &str) -> Result<(), anyhow::Error> {
        use std::os::unix::fs::PermissionsExt;

        std::fs::set_permissions(路径, std::fs::Permissions::from_mode(0o600)).map_err(|e| {
            anyhow::anyhow!(
                "{}：私钥权限收紧失败（set_permissions 0o600）: {}（{}）",
                码_私钥权限收紧失败,
                e,
                路径
            )
        })?;
        let 元数据 = std::fs::metadata(路径).map_err(|e| {
            anyhow::anyhow!(
                "{}：收紧后回读元数据失败（无法确认效果）: {}（{}）",
                码_私钥权限收紧失败,
                e,
                路径
            )
        })?;
        let 模式 = 元数据.permissions().mode() & 0o777;
        if 模式 & 0o077 != 0 {
            return Err(anyhow::anyhow!(
                "{}：收紧后**回读校验不通过**（mode = {:o}，仍对组/其他开放）: {}",
                码_私钥权限收紧失败,
                模式,
                路径
            ));
        }
        log::info!("私钥文件权限已收紧并回读校验通过（mode = {:o}）: {}", 模式, 路径);
        Ok(())
    }

    /// ★ `t196`（`VULN-014` 分支① 根治 · **Windows 实现**）：**直接把 DACL 设成"仅属主一条允许 ACE"**，
    /// 随后**回读 DACL** 复核（`t248` 起"只判退出码 0"已废除：命令／API 的退出码只证明"调用跑完了"，
    /// **不证明 ACL 真的收紧** —— `AGENTS.md §1` 第 19 条：不得把"读到的声明"当"运行的行为"）。
    ///
    /// ★ `t264`（**根因级修复**）：**不再走 `icacls`**。`icacls <文件> /inheritance:r /grant:r <用户>:F` 是
    /// **"去继承 ＋ 覆盖属主那一条"的 _加性_ 语义** ⇒ 对**既存的外来显式 ACE** 无能为力：
    /// `t264` 实测现场（环 5／6 的失败产物 `%TEMP%\semon-tls-t35dacl-*\probe-key.pem`，只读复读两份逐字相同）
    /// `SDDL = O:BAG:S-1-5-21-…-513D:PAI(A;;FR;;;WD)(A;;FA;;;LA)` ⇒ `Everyone:FR` **幸存**（显式、非继承）
    /// ⇒ ACE 数 2 ⇒ [`回读私钥acl`] 拒绝 ⇒ **生产路径 fail-closed**。★ 判读：**判据没错，是"收紧"不彻底**
    ///（"恰为 1" 在本机**可满足**：去继承后只剩属主那一条；放宽它等于把"私钥对 Everyone 可读"合法化）。
    /// 现在改用 [`SetNamedSecurityInfoW`] ＋ 最小 ACL（[`InitializeAcl`] ＋ 恰一条 [`AddAccessAllowedAceEx`]）
    /// **整体替换 DACL**：① 是**幂等的设定操作**（与既存 ACE 无关 ⇒ 外来显式 ACE 一并消失）；
    /// ② 受益者取**当前进程令牌 SID**（与回读判据⑤**同一来源** ⇒ 天然一致；不再用 `%USERNAME%` 文本，
    /// 服务账户／域账户／本地化用户名下同样可靠）；③ 同时带 [`PROTECTED_DACL_SECURITY_INFORMATION`]
    /// ⇒ 继承保持**断开**；④ 任一 API 失败 ⇒ **响亮 `Err`**（fail-closed，绝不回落"退出码 0 即通过"）。
    ///
    /// ★ 附带收益（`t264` 如实登记）：生产路径**不再 spawn 外部程序** ⇒ ① 不受 `PATH` 上 `icacls` 的
    /// 可被劫持面影响；② 不依赖系统语言／命令输出解析；③ 少一次进程创建。
    ///
    /// **口径**：`windows-sys 0.60.2`；`FILE_ALL_ACCESS` 按 Windows SDK 文档值以本地 `const` 给出
    ///（其 crate 常量位于 `Win32::Storage::FileSystem`，本单不为它多开 feature 面 —— 与
    /// [`回读私钥acl`] 里 `ACCESS_ALLOWED_ACE_TYPE` 的处置同一体例）。
    #[cfg(target_os = "windows")]
    pub fn 收紧私钥权限(路径: &str) -> Result<(), anyhow::Error> {
        use windows_sys::Win32::Foundation::ERROR_SUCCESS;
        use windows_sys::Win32::Security::Authorization::{SE_FILE_OBJECT, SetNamedSecurityInfoW};
        use windows_sys::Win32::Security::{
            ACL, ACL_REVISION, ACCESS_ALLOWED_ACE, AddAccessAllowedAceEx, DACL_SECURITY_INFORMATION,
            GetLengthSid, InitializeAcl, PROTECTED_DACL_SECURITY_INFORMATION,
        };

        /// `FILE_ALL_ACCESS`（Windows SDK `winnt.h` 值 = `0x001F01FF` = 2032127）。
        const 文件全权: u32 = 2032127;

        // ── ① 受益者 = 当前进程用户令牌 SID（与回读判据⑤**同一来源**）──
        let 令牌 = 令牌用户SID::取().map_err(|e| {
            anyhow::anyhow!(
                "{}：无法取得当前用户令牌 SID ⇒ 无法设定最小 DACL（**不降级**）: {}（{}）",
                码_私钥权限收紧失败,
                e,
                路径
            )
        })?;
        let sid长度 = unsafe { GetLengthSid(令牌.sid()) };
        if sid长度 == 0 {
            return Err(anyhow::anyhow!(
                "{}：GetLengthSid 返回 0（令牌 SID 非法）: {}",
                码_私钥权限收紧失败,
                路径
            ));
        }

        // ── ② 构造最小 DACL：ACL 头 ＋ **恰一条**"允许型 / 无继承标志 / 当前用户"ACE ──
        // 字节数 = sizeof(ACL) + sizeof(ACCESS_ALLOWED_ACE) - sizeof(DWORD) + GetLengthSid(sid)
        //（`ACCESS_ALLOWED_ACE::SidStart` 已占 1 个 DWORD ⇒ 减去一个 DWORD；用 `size_of` 计算，
        //  不写死结构体布局 ⇒ 不随 crate 内部布局变化而静默失效）
        let 需要字节 = std::mem::size_of::<ACL>() + std::mem::size_of::<ACCESS_ALLOWED_ACE>()
            - std::mem::size_of::<u32>()
            + sid长度 as usize;
        // ★ ACL 必须 **4 字节对齐** ⇒ 用 `Vec<u32>` 承载（`Vec<u8>` 不保证对齐 ⇒ 未定义行为面）
        let mut 缓冲 = vec![0u32; 需要字节.div_ceil(std::mem::size_of::<u32>())];
        let 缓冲字节 = (缓冲.len() * std::mem::size_of::<u32>()) as u32;
        let pacl = 缓冲.as_mut_ptr() as *mut ACL;
        if unsafe { InitializeAcl(pacl, 缓冲字节, ACL_REVISION) } == 0 {
            return Err(anyhow::anyhow!(
                "{}：InitializeAcl 失败（DACL 缓冲区构造失败）: {}",
                码_私钥权限收紧失败,
                路径
            ));
        }
        if unsafe { AddAccessAllowedAceEx(pacl, ACL_REVISION, 0, 文件全权, 令牌.sid()) } == 0 {
            return Err(anyhow::anyhow!(
                "{}：AddAccessAllowedAceEx 失败（唯一受益者 ACE 未加上）: {}",
                码_私钥权限收紧失败,
                路径
            ));
        }

        // ── ③ **整体替换** DACL ＋ 保持"继承断开"（`PROTECTED_DACL_SECURITY_INFORMATION`）──
        let 宽路径: Vec<u16> = 路径.encode_utf16().chain(std::iter::once(0)).collect();
        let 状态 = unsafe {
            SetNamedSecurityInfoW(
                宽路径.as_ptr(),
                SE_FILE_OBJECT,
                DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                pacl as *const ACL,
                std::ptr::null(),
            )
        };
        if 状态 != ERROR_SUCCESS {
            return Err(anyhow::anyhow!(
                "{}：SetNamedSecurityInfoW 未能设定 DACL（＝ {}）⇒ 私钥权限未收紧: {}",
                码_私钥权限收紧失败,
                状态,
                路径
            ));
        }

        // ── ④ 回读实际 ACL（这一步才让"收紧"成为**可断言的效果**）──
        回读私钥acl(路径)?;
        log::info!(
            "私钥文件权限已设为**仅属主一条 ACE**（SetNamedSecurityInfoW 整体替换 DACL ＋ 回读校验通过）: {}",
            路径
        );
        Ok(())
    }

    /// ★ `t248`（`T-35`）：**回读私钥文件的 DACL**（Windows 专属）—— 判据是"实际 ACL 形态"。
    ///
    /// **五条判据（任一不满足即 `Err`；全部可失败）**：
    /// ① `GetNamedSecurityInfoW` 必须返回 `ERROR_SUCCESS`；
    /// ② 安全描述符里**必须存在 DACL**（无 DACL ＝ **所有人完全访问**）；
    /// ③ DACL 的 **ACE 数恰为 1**（多条 ＝ 存在当前用户之外的受益者）；
    /// ④ 该 ACE **必须是允许型** 且 **不是继承来的**（继承项 ⇒ `/inheritance:r` 未生效）；
    /// ⑤ 该 ACE 的 SID 与**当前进程用户令牌**的 SID `EqualSid` 相等。
    ///
    /// **口径**：`windows-sys 0.60.2`（本单起为**直依赖**，见 `Cargo.toml`）；ACE 类型常量按 Windows
    /// SDK 文档值以本地 `const` 给出（其 crate 常量位于 `Win32::System::SystemServices`，本单不为它
    /// 多开一个 feature 面；门禁用例用"注入非 0 类型 ⇒ 必须红"覆盖该常量）。
    #[cfg(target_os = "windows")]
    pub fn 回读私钥acl(路径: &str) -> Result<(), anyhow::Error> {
        use windows_sys::Win32::Foundation::{ERROR_SUCCESS, LocalFree};
        use windows_sys::Win32::Security::Authorization::{GetNamedSecurityInfoW, SE_FILE_OBJECT};
        use windows_sys::Win32::Security::{
            ACL, ACL_SIZE_INFORMATION, ACCESS_ALLOWED_ACE, AclSizeInformation,
            DACL_SECURITY_INFORMATION, EqualSid, GetAclInformation, GetAce, GetSecurityDescriptorDacl,
            INHERITED_ACE,
        };

        /// `ACCESS_ALLOWED_ACE_TYPE`（Windows SDK 值 = 0）。
        const 允许型ACE: u8 = 0;

        // ── ① 取当前用户令牌 SID（比较基准；取不到 ⇒ **响亮失败**，不降级） ──
        let 令牌 = 令牌用户SID::取().map_err(|e| {
            anyhow::anyhow!(
                "{}：无法取得当前用户令牌 SID ⇒ 无法完成 DACL 回读（**不降级**为「退出码 0 即通过」）: {}（{}）",
                码_私钥权限收紧失败,
                e,
                路径
            )
        })?;

        // ── ② 取安全描述符（DACL 部分）──
        let 宽路径: Vec<u16> = 路径.encode_utf16().chain(std::iter::once(0)).collect();
        let mut 安全描述符: windows_sys::Win32::Security::PSECURITY_DESCRIPTOR =
            std::ptr::null_mut();
        let 状态 = unsafe {
            GetNamedSecurityInfoW(
                宽路径.as_ptr(),
                SE_FILE_OBJECT,
                DACL_SECURITY_INFORMATION,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &mut 安全描述符,
            )
        };
        if 状态 != ERROR_SUCCESS {
            return Err(anyhow::anyhow!(
                "{}：读取 DACL 失败（GetNamedSecurityInfoW = {}）: {}",
                码_私钥权限收紧失败,
                状态,
                路径
            ));
        }

        // 安全描述符由系统分配 ⇒ **任何路径都必须 LocalFree**（下面用闭包统一收尾）
        let 结果 = (|| -> Result<(), anyhow::Error> {
            let mut 有DACL: windows_sys::core::BOOL = 0;
            let mut pdacl: *mut ACL = std::ptr::null_mut();
            let mut 默认取: windows_sys::core::BOOL = 0;
            if unsafe { GetSecurityDescriptorDacl(安全描述符, &mut 有DACL, &mut pdacl, &mut 默认取) } == 0
            {
                return Err(anyhow::anyhow!(
                    "{}：GetSecurityDescriptorDacl 失败: {}",
                    码_私钥权限收紧失败,
                    路径
                ));
            }
            if 有DACL == 0 || pdacl.is_null() {
                return Err(anyhow::anyhow!(
                    "{}：文件**没有 DACL**（＝所有人完全访问）⇒ 私钥权限未收紧: {}",
                    码_私钥权限收紧失败,
                    路径
                ));
            }

            let mut 尺寸 = ACL_SIZE_INFORMATION {
                AceCount: 0,
                AclBytesInUse: 0,
                AclBytesFree: 0,
            };
            if unsafe {
                GetAclInformation(
                    pdacl,
                    &mut 尺寸 as *mut ACL_SIZE_INFORMATION as *mut core::ffi::c_void,
                    std::mem::size_of::<ACL_SIZE_INFORMATION>() as u32,
                    AclSizeInformation,
                )
            } == 0
            {
                return Err(anyhow::anyhow!(
                    "{}：GetAclInformation 失败: {}",
                    码_私钥权限收紧失败,
                    路径
                ));
            }
            if 尺寸.AceCount != 1 {
                return Err(anyhow::anyhow!(
                    "{}：DACL 的 ACE 数为 {}（要求**恰为 1** —— 多于 1 即有当前用户之外的受益者）: {}",
                    码_私钥权限收紧失败,
                    尺寸.AceCount,
                    路径
                ));
            }

            let mut ace指针: *mut core::ffi::c_void = std::ptr::null_mut();
            if unsafe { GetAce(pdacl, 0, &mut ace指针) } == 0 || ace指针.is_null() {
                return Err(anyhow::anyhow!(
                    "{}：GetAce(0) 失败: {}",
                    码_私钥权限收紧失败,
                    路径
                ));
            }
            let ace = unsafe { &*(ace指针 as *const ACCESS_ALLOWED_ACE) };
            if ace.Header.AceType != 允许型ACE {
                return Err(anyhow::anyhow!(
                    "{}：第 1 条 ACE 类型 = {}（要求允许型 {}）: {}",
                    码_私钥权限收紧失败,
                    ace.Header.AceType,
                    允许型ACE,
                    路径
                ));
            }
            if ace.Header.AceFlags & (INHERITED_ACE as u8) != 0 {
                return Err(anyhow::anyhow!(
                    "{}：第 1 条 ACE 是**继承来的**（`/inheritance:r` 未生效）: {}",
                    码_私钥权限收紧失败,
                    路径
                ));
            }
            // SID 缓冲区起点 = `ACCESS_ALLOWED_ACE::SidStart` 的地址（可变长结构体惯例）
            let aceSID = &ace.SidStart as *const u32 as windows_sys::Win32::Security::PSID;
            if unsafe { EqualSid(aceSID, 令牌.sid()) } == 0 {
                return Err(anyhow::anyhow!(
                    "{}：DACL 的唯一受益者**不是**当前用户（`EqualSid` = 0）⇒ 私钥可能对他人可读: {}",
                    码_私钥权限收紧失败,
                    路径
                ));
            }
            log::info!(
                "私钥 DACL 回读通过（ACE 数 1 / 允许型 / 非继承 / 受益者 = 当前用户）: {}",
                路径
            );
            Ok(())
        })();
        unsafe { LocalFree(安全描述符) };
        结果
    }

    /// ★ `t248`（`T-35`）：当前进程用户令牌的 SID 持有者 —— 令牌句柄与信息缓冲**同生共死**
    ///（SID 是指向缓冲内部的指针 ⇒ 缓冲不得先 drop：这是 unsafe 面最容易写成 use-after-free 的地方）。
    #[cfg(target_os = "windows")]
    struct 令牌用户SID {
        令牌: windows_sys::Win32::Foundation::HANDLE,
        缓冲: Vec<u8>,
    }

    #[cfg(target_os = "windows")]
    impl 令牌用户SID {
        fn 取() -> Result<Self, String> {
            use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
            use windows_sys::Win32::Security::{GetTokenInformation, TOKEN_QUERY, TokenUser};
            use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

            let mut 令牌: HANDLE = std::ptr::null_mut();
            if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut 令牌) } == 0 {
                return Err("OpenProcessToken(TOKEN_QUERY) 失败".to_string());
            }
            let mut 需要: u32 = 0;
            // 第一次调用只为取长度（预期返回 0、并置 需要）
            unsafe {
                GetTokenInformation(令牌, TokenUser, std::ptr::null_mut(), 0, &mut 需要);
            }
            if 需要 == 0 {
                unsafe { CloseHandle(令牌) };
                return Err("GetTokenInformation 未能给出所需长度".to_string());
            }
            let mut 缓冲 = vec![0u8; 需要 as usize];
            let 取到 = unsafe {
                GetTokenInformation(
                    令牌,
                    TokenUser,
                    缓冲.as_mut_ptr() as *mut core::ffi::c_void,
                    需要,
                    &mut 需要,
                )
            };
            if 取到 == 0 {
                unsafe { CloseHandle(令牌) };
                return Err("GetTokenInformation(TokenUser) 失败".to_string());
            }
            Ok(Self { 令牌, 缓冲 })
        }

        /// 令牌用户 SID 指针（**仅在 `self` 存活期间有效**）。
        fn sid(&self) -> windows_sys::Win32::Security::PSID {
            use windows_sys::Win32::Security::TOKEN_USER;
            unsafe { (*(self.缓冲.as_ptr() as *const TOKEN_USER)).User.Sid }
        }
    }

    #[cfg(target_os = "windows")]
    impl Drop for 令牌用户SID {
        fn drop(&mut self) {
            use windows_sys::Win32::Foundation::CloseHandle;
            unsafe {
                CloseHandle(self.令牌);
            }
        }
    }

    /// ★ `t196`（`VULN-014` 分支① 根治 · **其它平台**）：无已知手段 ⇒ **fail-closed**
    ///（改动前是"如实降级后继续"⇒ 等于带着默认权限继续跑）。
    #[cfg(not(any(unix, target_os = "windows")))]
    pub fn 收紧私钥权限(路径: &str) -> Result<(), anyhow::Error> {
        Err(anyhow::anyhow!(
            "{}：本平台无已知的权限收紧手段（fail-closed，不再降级继续）: {}",
            码_私钥权限收紧失败,
            路径
        ))
    }

    /// Windows 私钥权限收紧命令（**纯函数 ⇒ 可单测**）：`icacls <文件> /inheritance:r /grant:r <当前用户>:F`
    ///（`/inheritance:r` 去掉**所有继承来的** ACE ⇒ 只留下面那条"当前用户"）。
    ///
    /// ★ `t196`：本函数**只剩 Windows** 一个分支 —— Unix 改用 `std::fs::set_permissions`
    ///（系统 API，见 [`收紧私钥权限`] 的 Unix 实现）后，`chmod` 子进程路径**已删除**。
    ///
    /// ★★ `t264`：**生产路径已不再调用本函数** —— [`收紧私钥权限`] 改用 `SetNamedSecurityInfoW`
    /// **整体替换** DACL。理由 = 本命令是 **_加性_ 语义**：`/grant:r <用户>:F` 只覆盖**属主那一条**，
    /// **不会**移除外来的显式 ACE（`t264` 现场实测：`Everyone:FR` 幸存 ⇒ ACE 数 2 ⇒ 回读拒绝）。
    /// ★ **保留而不删**的理由（`P-23`：判定面非降）：① 它的单测 `vuln014_私钥权限命令按平台给收紧参数`
    /// 仍在册 ⇒ 删除它会造成**判定面收缩**（须显式登记，本单不做）；② 它留档"曾经的命令形态"，
    /// 便于后人比对根因。★ **不得**再把它接回生产路径（否则"收紧"重新变成加性操作）。
    #[cfg(target_os = "windows")]
    pub fn 私钥权限命令(路径: &str) -> (&'static str, Vec<String>) {
        let 用户 = std::env::var("USERNAME").unwrap_or_else(|_| ".".to_string());
        (
            "icacls",
            vec![
                路径.to_string(),
                "/inheritance:r".to_string(),
                "/grant:r".to_string(),
                format!("{}:F", 用户),
            ],
        )
    }

    /// ★ `t186`（`VULN-014`/`VULN-015` 根治）：**生成 CA → 叶证书链**并落盘四份材料。
    ///
    /// | 文件 | 谁持有 | 权限 |
    /// |---|---|---|
    /// | `ca.pem` | **可分发**（客户端**只**信它 = 信任锚） | 普通 |
    /// | `ca-key.pem` | **仅服务端**（绝不随客户端分发） | 收紧 |
    /// | `cert.pem`（叶） | 服务端持有；可分发 | 普通 |
    /// | `key.pem`（叶私钥） | **仅服务端** | 收紧 |
    ///
    /// **根因（追到设计决策层）**：修复前"信任锚 ＝ 服务端证书本身" ⇒ **锚的私钥落盘**
    /// 在**结构上**等于把"冒充被信任服务端"的能力交给任何能读该文件的本机者
    ///（`VULN-014` 影响 (b)：**不必**伪造 CA、**不必**破解 TLS）。根治不是"把文件藏起来"，
    /// 而是**把两种角色分开**：**锚（CA）** 与 **可被冒用的凭证（叶私钥）** 不再是同一个东西 ——
    /// 拿到叶私钥只能冒充**这一张**叶证书，而对端仍以 CA 校验 ⇒ 想造新叶必须有 **CA 私钥**。
    ///
    /// **形态与 `AC8` 同一**（`VULN-015` 的收口）：CA = `is_ca = Ca(Unconstrained)` ＋
    /// `keyCertSign`；叶 = `SAN=localhost` ＋ `serverAuth`；签发用**无 feature 门控**的
    /// `Issuer::from_params`（与 `AC8` 同一理由：`from_ca_cert_der` 被 `x509-parser` 门控）。
    pub fn 生成证书链(tls配置: &Tls配置) -> Result<(), anyhow::Error> {
        use rcgen::{
            BasicConstraints, CertificateParams, DnType, Issuer, IsCa, KeyPair, KeyUsagePurpose,
        };

        // ① CA（自签；**只此一处**产生 CA 私钥）
        let ca密钥 = KeyPair::generate().map_err(|e| anyhow::anyhow!("CA 密钥对生成失败: {}", e))?;
        let mut ca参数 = CertificateParams::new(Vec::<String>::new())
            .map_err(|e| anyhow::anyhow!("CA 证书参数创建失败: {}", e))?;
        ca参数.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        ca参数.distinguished_name = rcgen::DistinguishedName::new();
        ca参数.distinguished_name.push(DnType::CommonName, "semon-ca");
        ca参数.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::DigitalSignature];
        let ca证书 = ca参数
            .self_signed(&ca密钥)
            .map_err(|e| anyhow::anyhow!("CA 自签证书生成失败: {}", e))?;

        // ② 叶证书（由 CA 签发）
        let 叶密钥 = KeyPair::generate().map_err(|e| anyhow::anyhow!("叶密钥对生成失败: {}", e))?;
        // ★ `t187`（`VULN-016` 第 2 半）：SAN 必须包含**本机可拨地址** —— 名字校验一旦改为
        // "由实际拨号地址派生"（[`由地址派生服务端名称`]），只写 `localhost` 会让连
        // `127.0.0.1:9060`（默认拨号目标！）的握手**必然失败**。rcgen 会把能解析成 IP 的条目
        // 记为 **IP SAN**、其余记为 DNS SAN ⇒ 这里显式列出回环的两种写法。
        let mut 叶参数 = CertificateParams::new(vec![
            "localhost".to_string(),
            "127.0.0.1".to_string(),
            "::1".to_string(),
        ])
        .map_err(|e| anyhow::anyhow!("叶证书参数创建失败: {}", e))?;
        叶参数.is_ca = IsCa::ExplicitNoCa;
        叶参数.distinguished_name = rcgen::DistinguishedName::new();
        叶参数.distinguished_name.push(DnType::CommonName, "localhost");
        叶参数.key_usages = vec![KeyUsagePurpose::DigitalSignature];
        叶参数.extended_key_usages = vec![rcgen::ExtendedKeyUsagePurpose::ServerAuth];
        let 签发者 = Issuer::from_params(&ca参数, &ca密钥);
        let 叶证书 = 叶参数
            .signed_by(&叶密钥, &签发者)
            .map_err(|e| anyhow::anyhow!("CA 签发叶证书失败: {}", e))?;

        // ③ 目录（四条路径各自的父目录都要在；只对**去重后**的父目录 create_dir_all）
        let 四路径 = [
            &tls配置.证书路径,
            &tls配置.密钥路径,
            &tls配置.ca证书路径,
            &tls配置.ca密钥路径,
        ];
        let mut 已建目录: Vec<String> = Vec::new();
        for 路径 in 四路径 {
            if let Some(父目录) = Path::new(路径.as_str()).parent() {
                let 键 = 父目录.to_string_lossy().to_string();
                if !已建目录.iter().any(|已| 已 == &键) {
                    std::fs::create_dir_all(父目录)
                        .map_err(|e| anyhow::anyhow!("创建证书目录失败（{}）: {}", 键, e))?;
                    已建目录.push(键);
                }
            }
        }

        // ④ 落盘：**私钥走唯一写入点**（⇒ 权限收紧不会被漏掉），证书走公钥写入点
        写公钥文件(&tls配置.ca证书路径, &ca证书.pem())?;
        写私钥文件(&tls配置.ca密钥路径, &ca密钥.serialize_pem())?;
        写公钥文件(&tls配置.证书路径, &叶证书.pem())?;
        写私钥文件(&tls配置.密钥路径, &叶密钥.serialize_pem())?;

        log::info!(
            "已生成 CA→叶证书链：锚={}（可分发）/ CA 私钥={}（**仅服务端**）/ 叶={} / 叶私钥={}",
            tls配置.ca证书路径,
            tls配置.ca密钥路径,
            tls配置.证书路径,
            tls配置.密钥路径
        );
        Ok(())
    }

    /// 从 PEM 文件加载证书和私钥
    pub fn 加载证书(证书路径: &str, 密钥路径: &str) -> Result<(Vec<CertificateDer<'static>>, PrivateKeyDer<'static>), anyhow::Error> {
        let 证书文件 = std::fs::File::open(证书路径)
            .map_err(|e| anyhow::anyhow!("打开证书文件失败: {}", e))?;
        let 密钥文件 = std::fs::File::open(密钥路径)
            .map_err(|e| anyhow::anyhow!("打开密钥文件失败: {}", e))?;

        let 证书链: Vec<CertificateDer<'static>> = certs(&mut BufReader::new(证书文件))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| anyhow::anyhow!("解析证书文件失败: {}", e))?;

        let 密钥_opt = private_key(&mut BufReader::new(密钥文件))
            .map_err(|e| anyhow::anyhow!("解析密钥文件失败: {}", e))?;

        let 密钥 = 密钥_opt
            .ok_or_else(|| anyhow::anyhow!("密钥文件中未找到私钥"))?;

        Ok((证书链, 密钥))
    }

    /// 创建服务端 TLS 配置（Acceptor）。
    ///
    /// ★ `t186`：签名由 `(证书路径, 密钥路径)` 改为 **`&Tls配置`** —— 服务端需要的是
    /// **同一份登记源**里的四条路径（锚 ＋ 叶），而不是两个散参数（`P-15`；
    /// 散参数正是"某一处忘了传 CA"的入口）。
    ///
    /// ★ `t186`（`NC-02④` 同批收口）：**「TLS 启用」与「证书就绪」是同一个前置条件** ——
    /// 材料缺失即在此补齐或**明确报错**（见 [`确保证书就绪`]），不存在"TLS 已启用但材料不存在"
    /// 的中间态。
    pub fn 创建服务端tls配置(tls配置: &Tls配置) -> Result<Arc<ServerConfig>, anyhow::Error> {
        确保证书就绪(tls配置)?;
        let (证书链, 密钥) = 加载证书(&tls配置.证书路径, &tls配置.密钥路径)?;

        let 配置 = ServerConfig::builder()
            .with_no_client_auth()
            .with_single_cert(证书链, 密钥)
            .map_err(|e| anyhow::anyhow!("服务端 TLS 配置创建失败: {}", e))?;

        log::info!("服务端 TLS 配置就绪（叶证书 = {}）", tls配置.证书路径);
        Ok(Arc::new(配置))
    }

    /// 创建服务端 TLS Acceptor
    pub fn 创建服务端tls接受器(tls配置: &Tls配置) -> Result<TlsAcceptor, anyhow::Error> {
        let 服务端配置 = 创建服务端tls配置(tls配置)?;
        Ok(TlsAcceptor::from(服务端配置))
    }

    /// ★ `t186`（`VULN-014`）：加载信任锚（`ca.pem`）并**逐个校验其为 CA**（fail-closed）。
    ///
    /// 这是 `VULN-015` 的**收口点**：生产锚形态从此由**本函数**保证，而不是靠"仓库里有个
    /// `AC8` 测试"。四种失败都**拒绝**（返回 `Err`，首段是稳定码）：
    /// ① 文件读不到 ⇒ [`码_锚文件缺失`]；② 没有可解析的 `CERTIFICATE` ⇒ [`码_锚不可解析`]；
    /// ③ 某一张不是 CA ⇒ [`码_锚不是ca`]；④ `RootCertStore::add` 失败 ⇒ 透传错误。
    ///
    /// **顺带更正一条既有误导日志**（`NC-02③`：原实现对"缺证书"打的是
    /// "**跳过证书验证**"—— 而空根存储的真实后果是**必然握手失败**，不是跳过校验）。
    fn 加载信任锚(
        tls配置: &Tls配置,
    ) -> Result<(Vec<CertificateDer<'static>>, Vec<String>), anyhow::Error> {
        use sha2::{Digest, Sha256};

        let 文本 = std::fs::read_to_string(&tls配置.ca证书路径).map_err(|e| {
            anyhow::anyhow!(
                "{}：读取信任锚文件失败（{}）: {}",
                码_锚文件缺失,
                tls配置.ca证书路径,
                e
            )
        })?;
        let 全部 = pem解码全部(&文本);
        if 全部.is_empty() {
            return Err(anyhow::anyhow!(
                "{}：信任锚文件里没有可解析的 CERTIFICATE（{}）",
                码_锚不可解析,
                tls配置.ca证书路径
            ));
        }

        let mut 锚 = Vec::with_capacity(全部.len());
        // ★ `t248`（`T-25`）：锚的**全量指纹集**（给 [`指纹校验器`] 当"本机锚"身份键）
        let mut 锚指纹: Vec<String> = Vec::with_capacity(全部.len());
        for der in 全部 {
            锚是ca(&der).map_err(|码| {
                anyhow::anyhow!(
                    "{}：信任锚不是 CA（须 basicConstraints CA:TRUE，且带 keyUsage 时须置 keyCertSign）: {}；生产锚形态必须与 AC8 的 CA→叶形态同一（VULN-015）",
                    码,
                    tls配置.ca证书路径
                )
            })?;
            let 摘要 = Sha256::digest(&der);
            let 指纹: String = 摘要.iter().take(8).map(|字节| format!("{:02x}", 字节)).collect();
            let 全量指纹 = 证书指纹(&der);
            log::info!(
                "信任锚已校验为 CA：{}（人眼比对用短指纹 = {}；pin 用全量指纹 = {}）",
                tls配置.ca证书路径,
                指纹,
                全量指纹
            );
            锚.push(CertificateDer::from(der));
            锚指纹.push(全量指纹);
        }
        Ok((锚, 锚指纹))
    }

    /// ★ `t248`（`T-25`）：证书 DER 的**全量 SHA-256 指纹**（小写 hex，64 字符）—— **pin 的唯一口径**。
    ///
    /// **为什么与日志里的"短指纹"并存**：日志那支是 `t186` 起的**人眼比对**用前 8 字节（64 bit，
    /// 不构成安全强度）；**pin 一律用本函数的 32 字节**。
    /// ★ **口径登记**：`docs/design/证书分发方案.md` §5.2 写的字段是 `指纹_SHA256_B64`（base64）；
    /// 本单取 **hex** —— 理由：`config/配置文件.toml` 是**给人手写/比对**的，hex 免掉 base64 的
    /// `+ / =` 歧义；两者逐字节可互转（已在 `output` 的「待主上裁」登记该选择）。
    pub fn 证书指纹(der: &[u8]) -> String {
        use sha2::{Digest, Sha256};
        Sha256::digest(der)
            .iter()
            .map(|字节| format!("{:02x}", 字节))
            .collect()
    }

    /// ★ `t248`（`T-25`）：pin 判定失败时的**稳定码**（与 `码_锚*` 一族同形，`P-15`）。
    pub const 码_指纹不匹配: &str = "E_TLS_PIN_MISMATCH";

    /// ★ `t248`（`T-25`）：**预置指纹 pin 的握手期校验器** —— 把"指纹算了只进日志"变成**真强制**。
    ///
    /// **两层结构（缺一不可）**：
    /// ① **内层** = [`rustls::client::WebPkiServerVerifier`]：链到信任锚 / 有效期 / `ServerName` 名字校验；
    ///    **绝不用自定义校验器绕过 webpki**（那是把"更严"换成"更松"，`VULN-014`/`016` 的教训）；
    /// ② **本层** = pin：把「本机锚指纹集」与「对端叶子指纹」送进**唯一判断点** [`轮换判定`]
    ///    （`P-15`：判定语义**不得**在第二处重写）。
    ///
    /// **TOFU 逐字兼容**：两个引脚字段**都为空** ⇒ **不做 pin 判定**，直接返回内层结论。
    /// **叶子 pin 只告警、不硬拒**（`§5.2` 字段语义）；**锚 pin 不一致 ⇒ 拒绝握手**（fail-closed）。
    #[derive(Debug)]
    struct 指纹校验器 {
        内层: Arc<rustls::client::WebPkiServerVerifier>,
        本机锚指纹集: Vec<String>,
        引脚锚指纹: Option<String>,
        引脚叶子指纹: Option<String>,
    }

    impl rustls::client::danger::ServerCertVerifier for 指纹校验器 {
        fn verify_server_cert(
            &self,
            end_entity: &CertificateDer<'_>,
            intermediates: &[CertificateDer<'_>],
            server_name: &ServerName<'_>,
            ocsp_response: &[u8],
            now: rustls::pki_types::UnixTime,
        ) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
            // ① 标准校验先行：链 / 名字 / 有效期 —— 失败即失败，pin **不得**把失败救回来
            let 通过 = self.内层.verify_server_cert(
                end_entity,
                intermediates,
                server_name,
                ocsp_response,
                now,
            )?;

            // ② 未配 pin ⇒ 与 `t248` 之前逐字一致（TOFU）
            if self.引脚锚指纹.is_none() && self.引脚叶子指纹.is_none() {
                return Ok(通过);
            }

            let 叶子指纹 = 证书指纹(end_entity.as_ref());
            // 未配的那一项按"与现值相同"处理 ⇒ 判定只经 `轮换判定` 这一处语义
            let 锚参考 = self
                .引脚锚指纹
                .as_deref()
                .unwrap_or_else(|| self.本机锚指纹集.first().map(String::as_str).unwrap_or(""));
            // 本机锚的"现值"：**配置的 pin 命中本机锚之一** ⇒ 取那一张（⇒ 锚未变）；
            // 命中不了 ⇒ 取本机第一张（⇒ 与 pin 不等 ⇒ `轮换判定` 返回"拒绝需重新配对"）。
            let 锚现值 = self
                .本机锚指纹集
                .iter()
                .find(|指纹| 指纹.as_str() == 锚参考)
                .or_else(|| self.本机锚指纹集.first())
                .map(String::as_str)
                .unwrap_or(锚参考);
            let 叶参考 = self.引脚叶子指纹.as_deref().unwrap_or(叶子指纹.as_str());

            match 轮换判定(锚参考, 叶参考, 锚现值, &叶子指纹, &[]) {
                轮换结论::接受并审计 { 审计记录 } => {
                    log::info!("{}（pin 判定通过）: {}", 码_指纹不匹配, 审计记录);
                    Ok(通过)
                }
                轮换结论::拒绝需重新配对 => Err(rustls::Error::General(format!(
                    "{}：本机 `ca证书路径` 的锚与配置里的 `引脚锚指纹` 不一致 ⇒ 拒绝握手（须人工重新配对）",
                    码_指纹不匹配
                ))),
                轮换结论::拒绝已撤销 => Err(rustls::Error::General(format!(
                    "{}：对端指纹命中本地 `已撤销` 清单",
                    码_指纹不匹配
                ))),
            }
        }

        fn verify_tls12_signature(
            &self,
            message: &[u8],
            cert: &CertificateDer<'_>,
            dss: &rustls::DigitallySignedStruct,
        ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
            self.内层.verify_tls12_signature(message, cert, dss)
        }

        fn verify_tls13_signature(
            &self,
            message: &[u8],
            cert: &CertificateDer<'_>,
            dss: &rustls::DigitallySignedStruct,
        ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
            self.内层.verify_tls13_signature(message, cert, dss)
        }

        fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
            self.内层.supported_verify_schemes()
        }
    }

    /// 创建客户端 TLS 配置（Connector）—— 信任锚 = **CA 证书**（从配置读取，且**必须是 CA**）。
    pub fn 创建客户端tls配置(tls配置: &Tls配置) -> Result<Arc<ClientConfig>, anyhow::Error> {
        // ── provider 由 `ClientConfig::builder()` 自行解析/安装；此处**不得**做前置检查 ──
        //
        // 历史缺陷（T-34）：这里原本是
        //     let _ = CryptoProvider::get_default().ok_or_else(|| anyhow!("无默认加密提供者"))?;
        // 但 `CryptoProvider::get_default()` 在"尚未安装"时**必然返回 `None`**
        //（rustls 0.23.37 `src/crypto/mod.rs:231-236` 文档原文：「This will be `None` if no
        // default has been set yet.」），而本仓库没有任何显式 `install_default`
        // ⇒ 该前置检查使本函数**恒返 `Err("无默认加密提供者")`**。
        //
        // 正确做法就是"不写"：`ClientConfig::builder()` 内部会调用
        // `CryptoProvider::get_default_or_install_from_crate_features()`
        //（rustls `src/client/client_conn.rs:305-319`，其注释原文为「that the provider has
        // been installed (explicitly or implicitly)」）⇒ 按 crate feature 自动安装。
        // 本 crate 用 rustls 默认 features（`default = ["aws_lc_rs", …]`，恰好一个
        // provider）⇒ 自动安装不会歧义、不会 panic。
        //
        // 也**不要**改成"在这里手动 `install_default()`"：那等于把同一件事在第二处再做一遍
        //（本项目要避免的"多处记得写"），且进程内只能成功一次、会引入调用顺序依赖。

        // ★ `t186`（`VULN-014`/`VULN-015`）：信任根 = **CA 证书**（路径来自配置），
        // 并且**必须是 CA** —— 校验不过就**拒绝构造**（fail-closed）。
        //
        // 修复前的形态（当时值，非要求）有两处缺陷，本条同时收口：
        // ① 路径**硬编码** `"config/cert.pem"` ⇒ 锚 = "客户端工作目录里的那个文件"
        //   （叠加"锚可替换"⇒ 任何能写该文件的本机者可让客户端信任自己的服务端）；
        // ② 缺文件时**只 `warn!`** 并留下**空**根存储，且文案写的是"**跳过证书验证**"——
        //   而空根存储的真实后果是**必然握手失败**，不是跳过校验（`NC-02③` 的信息项）。
        // 现在：读锚 ⇒ 逐个校验 `is_ca`/`keyCertSign` ⇒ 任一失败都返回**稳定码**（拒绝启动 TLS）。
        let (锚, 本机锚指纹集) = 加载信任锚(tls配置)?;

        let mut 根证书存储 = rustls::RootCertStore::empty();
        for 证书 in 锚 {
            根证书存储.add(证书)
                .map_err(|e| anyhow::anyhow!("添加信任根证书失败: {}", e))?;
        }

        // ★ `t248`（`T-25`）：**装上握手期 pin 校验器** —— 标准校验交给内层
        // `WebPkiServerVerifier`（不绕过 webpki），pin 判定交给唯一判断点 [`轮换判定`]。
        // ★ 未配 pin（两字段皆 `None`）时，校验器**不做任何 pin 判定** ⇒ 与 `t248` 之前逐字一致。
        let 内层 = rustls::client::WebPkiServerVerifier::builder(Arc::new(根证书存储))
            .build()
            .map_err(|e| {
                anyhow::anyhow!("{}：构造标准证书校验器失败: {}", 码_指纹不匹配, e)
            })?;
        let 校验器 = 指纹校验器 {
            内层,
            本机锚指纹集,
            引脚锚指纹: tls配置.引脚锚指纹.clone(),
            引脚叶子指纹: tls配置.引脚叶子指纹.clone(),
        };

        let 配置 = ClientConfig::builder()
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(校验器))
            .with_no_client_auth();

        log::info!(
            "客户端 TLS 配置就绪（信任锚 = {}；pin = {}）",
            tls配置.ca证书路径,
            if tls配置.引脚锚指纹.is_none() && tls配置.引脚叶子指纹.is_none() {
                "未配（TOFU 逐字兼容）"
            } else {
                "已配 ⇒ 握手期强制"
            }
        );
        Ok(Arc::new(配置))
    }

    /// 创建客户端 TLS Connector（信任锚来自配置，见 [`创建客户端tls配置`]）
    pub fn 创建客户端tls连接器(tls配置: &Tls配置) -> Result<TlsConnector, anyhow::Error> {
        let 客户端配置 = 创建客户端tls配置(tls配置)?;
        Ok(TlsConnector::from(客户端配置))
    }

    // ⚠️ **`VULN-016` 的历史成因（`t196` 记）**：此处原有一个 `pub` 的「恒 `localhost` 名字」函数
    //（**名字本身不在本注释里复述** —— 门禁测试按源码文本判「它不得复活」）⇒ 名字校验与
    // 「我连的是谁」解绑；生产调用点在 `t188` 已改为 [`由地址派生服务端名称`]，但该函数仍 `pub`
    // 保留 ⇒ `VULN-016` **可静默复发**（`t193` 的 `T193-F3`）。`t196` 依「删除／降级可见性／
    // `#[deprecated]`」三选一中的 **删除**处置：恒 `localhost` 的名字**没有任何合法用途**，
    // 而 `#[deprecated]` 只发警告、**拦不住**调用（警告可被 `allow` 掉）⇒
    // **删除** ＋「生产不得复活」源码级门禁（测试 `vuln016_结构门禁_fail_closed与名字函数`）。

    /// ★ `t187`（`VULN-016` 根治）：**由实际拨号地址派生** `ServerName`（名字校验与对端绑定）。
    ///
    /// **根因**：名字绑定层被实质旁路时，能拦下 MITM 的只剩"锚的持有者"（`VULN-014`）——
    /// 两处叠加即"拿到锚私钥的人可在任意地址提供被信任的服务端，且名字校验必然通过"。
    /// ⇒ 判定面必须包含"我连的这个地址"（`P-23` 同族：被测项不得从判定面消失）。
    ///
    /// **输入形态**（与 `网络配置.完整地址()` 一致）：`host` ／ `host:port` ／ `[v6]:port`。
    /// - **IP 目标** ⇒ `ServerName::IpAddress`（**证书侧必须有对应 IP SAN**，见 [`生成证书链`]）；
    /// - **域名目标** ⇒ `ServerName::DnsName`；
    /// - **拒绝**（**不回退 `localhost`**，那正是本缺陷的成因）：空串、未指定地址（`0.0.0.0` / `::`）、
    ///   无法解析的名字。
    pub fn 由地址派生服务端名称(地址: &str) -> Result<ServerName<'static>, anyhow::Error> {
        use std::net::IpAddr;

        let 原文 = 地址.trim();
        if 原文.is_empty() {
            return Err(anyhow::anyhow!(
                "拨号地址为空 ⇒ 无法做名字校验（拒绝回退 `localhost`，见 VULN-016）"
            ));
        }
        // `[v6]:port` → 取方括号内；`host:port` → 仅当冒号**恰出现一次**时按端口切
        let 主机 = if let Some(剩) = 原文.strip_prefix('[') {
            match 剩.split_once(']') {
                Some((内, _)) => 内,
                None => 剩,
            }
        } else if 原文.matches(':').count() == 1 {
            原文.split(':').next().unwrap_or(原文)
        } else {
            原文
        };
        if 主机.is_empty() {
            return Err(anyhow::anyhow!("拨号地址的主机部分为空（原文 = {}）", 原文));
        }
        if let Ok(ip) = 主机.parse::<IpAddr>() {
            if ip.is_unspecified() {
                return Err(anyhow::anyhow!(
                    "拨号地址是**未指定地址**（{}）⇒ 不构成可校验的对端身份（拒绝回退 `localhost`）",
                    ip
                ));
            }
            return Ok(ServerName::IpAddress(ip.into()));  /* captain 就地修：std::net::IpAddr → rustls::pki_types::IpAddr */
        }
        ServerName::try_from(主机.to_string()).map_err(|e| {
            anyhow::anyhow!("从拨号地址派生服务端名称失败（主机 = {}）: {}", 主机, e)
        })
    }

    /// ★ `t186`（`VULN-014`）：证书材料**就绪性**（CA ＋ 叶，共四个文件）。
    ///
    /// **三种状态，各有明确处置（不静默）**：
    /// - 四个文件**全齐** ⇒ 直接返回（不动任何既有材料）；
    /// - 四个文件**全缺** ⇒ 生成 CA→叶（这是模块文档所述"首次启动生成"的**原意**）；
    /// - **部分缺失**（不一致态，通常源于运维误删/替换）⇒ **报错**，绝不半量重生成 ——
    ///   半量重生成会静默让既有锚失效（服务端换了钥、客户端还信旧锚），那正是本项目
    ///   最不愿付第二次代价的"拨不动的开关"。
    pub fn 确保证书就绪(tls配置: &Tls配置) -> Result<(), anyhow::Error> {
        let 四路径 = [
            &tls配置.证书路径,
            &tls配置.密钥路径,
            &tls配置.ca证书路径,
            &tls配置.ca密钥路径,
        ];
        let 已存在 = 四路径
            .iter()
            .filter(|路径| Path::new(路径.as_str()).exists())
            .count();
        if 已存在 == 四路径.len() {
            // ★ `t196`（`VULN-014` 分支① 的**旧材料**口子）：材料齐全时**也要**重新收紧私钥权限
            // 并回读校验 —— 否则"修复前生成的、仍是默认权限的"私钥会被**原样继续使用**
            //（`确保证书就绪` 早返回 ⇒ 收紧只在生成路径上跑过 ⇒ 老库永远补不上）。
            // 失败同样 `?` 上抛 ⇒ 连锁 fail-closed（私钥权限不达标就不建 TLS 服务端配置）。
            收紧私钥权限(&tls配置.密钥路径)?;
            收紧私钥权限(&tls配置.ca密钥路径)?;
            return Ok(());
        }
        if 已存在 == 0 {
            log::info!("证书材料不存在，开始生成 CA→叶证书链...");
            return 生成证书链(tls配置);
        }
        let 缺失: Vec<String> = 四路径
            .iter()
            .filter(|路径| !Path::new(路径.as_str()).exists())
            .map(|路径| 路径.to_string())
            .collect();
        Err(anyhow::anyhow!(
            "证书材料不一致（部分缺失）⇒ 拒绝就绪：缺失 [{}]；请人工补齐，或**整体删除后**重新生成（不得半量重生成：那会静默让既有锚失效）",
            缺失.join(", ")
        ))
    }
}

#[cfg(feature = "tls")]
pub use tls_impl::*;

// ════════════════════════════════════════════════════════════════════════════
// 证书分发（信任级）：**纯逻辑核** —— 配对码 + 轮换判定
// ════════════════════════════════════════════════════════════════════════════
//
// 依据 `docs/design/证书分发方案.md` §4.4（短码派生）、§4.5（失败处置）、
// §6.3/§6.4（轮换两条路径 + 撤销优先）。
//
// **本波只落"纯逻辑核"（无 IO、无存储、无信任库文件）**：先把**可机检的判据**（§8 的
// AC-6 / AC-7）做实，信任库落盘与配对界面属该方案的后续步骤 —— 不得把本节读成
// "证书分发已实现"（那是过度概括，P-12）。

/// 短码字母表：**恰好 32 个字符**（5 bit/字符 ⇒ 8 字符 = 40 bit；`证书分发方案.md` §4.4）。
///
/// **现行判据（`t102` 更正）＝ 禁用 4 个字符**：`1` / `I` / `L` / `O` ⇒ 36 − 4 = **32** ✔ 与 5 bit 相符。
///
/// **为什么要更正**：`证书分发方案.md` §4.4 正文把 `0` 也列为易混字符（列入的是 `0/O/1/I/L`）
/// ⇒ 36 − 5 = **31** ≠ 32，**算术不自洽**：**31 个符号承载不了 5 bit** ——
/// `& 0x1F` 会取到下标 **31** ⇒ **越界 panic**（约 1/32 的抽取会崩）。⇒ 两条退路**都不可行**：
/// **类型改成 `&[u8; 31]`** 只是把编译期错误换成**运行期 panic**；改成 base-31 则**不再是 §4.4
/// 所说的 Base32**（还要引入拒绝采样）。
/// ⇒ **必须把 `0` 从禁用集里拿掉**，禁用集 = **4 字**（`1` / `I` / `L` / `O`），余 **32** ✔。
///
/// **保留 `0` 的理由（可读性 / 歧义）**：
/// - **它的同形对手 `O` 已被禁用** ⇒ 显示出来的 `0` **在字母表内没有同形字符**，
///   “去混”的目的（防 `0↔O` 读错）**已经达成** —— 靠“**禁用字母**”而不是靠“禁用数字”达成；
/// - **`1` / `I` / `L` 三者仍全部禁用** —— 这三者构成最大的同形组（`1↔I↔L`），
///   风险最高的一组**整体不进显示**；
/// - 输入侧另有 [`规范化短码输入`] 兜底：**只折 `O`→`0`**（`I` / `L` / `1` 同在禁用集里 ⇒
///   显示侧无同形字符、映射不产生可匹配结果，故**不保留**这类分支），并忽略大小写与 `-`
///   ⇒ **显示与输入两侧都不留歧义**。
///
/// ✅ **两载体已同源（`t104` 同批更正）**：本节判据与 `docs/design/证书分发方案.md` **§4.4**
/// **同批**：那边写明「禁用 **4 字**（`1` / `I` / `L` / `O`）⇒ `36 − 4 = 32`」「`&[u8; 31]` 不可行」
/// 「保留 `0` 的理由」「输入侧只折 `O`→`0`」，并回引本文件的 `const 短码字母表` ＋ 现役 `SHA256`。
/// ⇒ 任一侧改动**必须同批同步另一侧**（这是本节与 §4.4 的双向可核对照）。
const 短码字母表: &[u8; 32] = b"023456789ABCDEFGHJKMNPQRSTUVWXYZ";
/// 短码失败尝试上限（§4.4 反例：在线 5 分钟窗口内必须限次；达上限即作废）
pub const 短码最大尝试次数: u32 = 5;

/// 派生配对短码（§4.4）：`短码 = Base32_去混字符(SHA-256(CA_DER ‖ 一次性随机数 ‖ 过期时间戳))`，
/// 取前 40 bit ⇒ 8 字符，显示为 `XXXX-XXXX`。
///
/// ⚠️ 调用方纪律（§4.4）：客户端必须用**本次握手实际收到的证书**调用本函数，
/// **不得**改用"服务端另行发来的指纹字符串"——后者可被攻击者做成两边不一致却都"对得上"。
pub fn 派生短码(ca_der: &[u8], 一次性随机数: &[u8], 过期时间戳: u64) -> String {
    use sha2::{Digest, Sha256};

    let mut 摘要 = Sha256::new();
    摘要.update(ca_der);
    摘要.update(一次性随机数);
    摘要.update(过期时间戳.to_be_bytes());
    let 字节 = 摘要.finalize();

    // 8 × 5 bit = 40 bit = 前 5 个字节
    let mut 累加: u64 = 0;
    for 单字节 in &字节[..5] {
        累加 = (累加 << 8) | u64::from(*单字节);
    }

    let mut 码 = String::with_capacity(9);
    for 位移 in (0..8).rev() {
        码.push(短码字母表[((累加 >> (位移 * 5)) & 0x1F) as usize] as char);
        if 位移 == 4 {
            码.push('-');
        }
    }
    码
}

/// 输入规范化（**人读 / 人打侧**的等价字符折叠）。
///
/// **只保留一个映射：`O` → `0`**。依据（`docs/design/证书分发方案.md` §4.4 的**现行判据**）：
/// 禁用集是 **`1` / `I` / `L` / `O`**，其中**只有 `0` 在字母表内** ⇒ 唯一可能发生、且需要兜底的
/// “误读”是用户把屏幕上的 `0` 读/打成 **`O`**（经典同形）。
///
/// **为什么不为 `I` / `L` / `1` 设映射（`t104` 处置）**：这三者**同在禁用集里** ⇒ 显示侧
/// **不存在**与它们同形的字符（屏幕上根本没有 `1` / `I` / `L`）⇒ 把它们折到任何值都
/// **不会产生可匹配的结果**（折成 `1` 更糟：`1` 也在禁用集里、不在字母表内，折完仍不可能等于
/// 任何显示出来的短码）⇒ 保留这类分支只会让读者误以为“多了一层容错”。**非字母表字符一律原样保留**
/// ⇒ 带 `I` / `L` / `1` 的输入**如实失败**（这正是 F6 要的“不空转”）。
///
/// 另外：`-` 与空白一律丢弃（短码显示为 `XXXX-XXXX`，用户可能不输入连字符）；小写 → 大写。
///
/// ⚠️ **适用域**：只用于「**人输入的短码** ↔ **本机显示的短码**」的比对。
/// 它**只能折叠同形字符**，不得被当成“把任意串修好”的容错 —— 真实差异必须仍然失败
///（判别力对照见 `短码输入规范化_折叠同形字符但不错认`）。
pub fn 规范化短码输入(输入: &str) -> String {
    let mut 出 = String::with_capacity(输入.len());
    for 字符 in 输入.chars() {
        match 字符.to_ascii_uppercase() {
            '-' | ' ' | '\t' | '\r' | '\n' => {}
            'O' => 出.push('0'), // 唯一映射；理由见上（`0` 在字母表内而 `O` 被禁）
            其它 => 出.push(其它),
        }
    }
    出
}

/// 配对码的拒绝理由（码**逐字**取自 `证书分发方案.md` §4.5 的判据列）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum 配对错误 {
    /// 输入不匹配（未达上限）
    配对码错误,
    /// 已作废（用过一次 / 达尝试上限）
    配对码已作废,
    /// 已过期
    配对码过期,
}

impl 配对错误 {
    /// 稳定错误码（唯一来源）
    pub fn 错误码(&self) -> &'static str {
        match self {
            Self::配对码错误 => "配对码错误",
            Self::配对码已作废 => "配对码已作废",
            Self::配对码过期 => "配对码过期",
        }
    }
}

impl std::fmt::Display for 配对错误 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.错误码())
    }
}

impl std::error::Error for 配对错误 {}

/// 一次性短码的登记状态：**一次性 + 限次 + 短有效期**（§4.4 三条要求）。
#[derive(Debug, Clone)]
pub struct 短码登记 {
    短码: String,
    过期时间戳: u64,
    剩余尝试: u32,
    已作废: bool,
}

impl 短码登记 {
    /// 签发：登记一个短码及其过期时间戳（Unix 秒），允许 [`短码最大尝试次数`] 次尝试
    pub fn 签发(短码: String, 过期时间戳: u64) -> Self {
        Self {
            短码,
            过期时间戳,
            剩余尝试: 短码最大尝试次数,
            已作废: false,
        }
    }

    /// 是否已作废（用掉 / 超次 / 过期）
    pub fn 已作废(&self) -> bool {
        self.已作废
    }

    /// 剩余尝试次数
    pub fn 剩余尝试(&self) -> u32 {
        self.剩余尝试
    }

    /// 校验一次输入。**顺序即语义**（§4.5）：
    /// ① 已作废 ⇒ 直接拒（不得"再来一次"）；② 过期 ⇒ 作废 + `配对码过期`；
    /// ③ 不匹配 ⇒ 记一次失败，**达上限即作废**；④ 匹配 ⇒ **用掉即作废**（一次性）。
    ///
    /// 比对前两侧都过 [`规范化短码输入`]（大小写 / 连字符归一；同形折叠**只折 `O`→`0`**）。
    pub fn 校验(&mut self, 输入: &str, 当前时间戳: u64) -> Result<(), 配对错误> {
        if self.已作废 {
            return Err(配对错误::配对码已作废);
        }
        if 当前时间戳 > self.过期时间戳 {
            self.已作废 = true;
            return Err(配对错误::配对码过期);
        }
        if 规范化短码输入(输入) != 规范化短码输入(&self.短码) {
            self.剩余尝试 = self.剩余尝试.saturating_sub(1);
            if self.剩余尝试 == 0 {
                self.已作废 = true;
                return Err(配对错误::配对码已作废);
            }
            return Err(配对错误::配对码错误);
        }
        self.已作废 = true;
        Ok(())
    }
}

/// 轮换判定结论（§6.3 三条路径；**必须区分**——"锚变了"与"命中撤销"的后续动作不同）
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum 轮换结论 {
    /// **锚未变、叶子变更** ⇒ 自动接受，但**必须**留审计（时间 / 旧指纹 / 新指纹）
    接受并审计 { 审计记录: String },
    /// **锚变了** ⇒ 拒绝连接，回到配对（必须人工比对短码）
    拒绝需重新配对,
    /// 命中本地 `已撤销` ⇒ 拒绝，且**不得**提供"继续"（§6.4：否则攻击者诱导重配即可完成替换）
    拒绝已撤销,
}

/// 轮换判定（§6.3 + §6.4）—— 纯函数、无 IO。
///
/// **判定优先级**：`已撤销` > 锚不匹配 > 叶子变更。
/// 为什么撤销必须优先：锚不匹配只是"打开配对界面"，而配对界面对普通用户等价于
/// "再点一次信任" ⇒ 若不先判撤销，攻击者只要诱导用户重配一次就完成了替换（§6.4）。
pub fn 轮换判定(
    引脚锚指纹: &str,
    引脚叶子指纹: &str,
    新锚指纹: &str,
    新叶子指纹: &str,
    已撤销: &[String],
) -> 轮换结论 {
    if 已撤销
        .iter()
        .any(|指纹| 指纹 == 新锚指纹 || 指纹 == 新叶子指纹)
    {
        return 轮换结论::拒绝已撤销;
    }

    if 新锚指纹 != 引脚锚指纹 {
        return 轮换结论::拒绝需重新配对;
    }

    if 新叶子指纹 == 引脚叶子指纹 {
        return 轮换结论::接受并审计 {
            审计记录: format!("证书未变更（叶子 {}），无需轮换", 新叶子指纹),
        };
    }

    轮换结论::接受并审计 {
        审计记录: format!(
            "服务端证书已轮换（锚未变）: 叶子 {} → {}",
            引脚叶子指纹, 新叶子指纹
        ),
    }
}

// ── 非 TLS 模式的降级包装 ──────────────────────────────────────────────────

#[cfg(not(feature = "tls"))]
mod no_tls {
    use super::*;

    /// 非 TLS 模式：确保证书就绪为空操作（**签名与 tls 分支同一**：`&Tls配置` ⇒ 调用方无需分叉）
    pub fn 确保证书就绪(_tls配置: &Tls配置) -> Result<(), anyhow::Error> {
        Ok(())
    }
}

#[cfg(not(feature = "tls"))]
pub use no_tls::*;

// ════════════════════════════════════════════════════════════════════════════
// 根因回归测试
// ════════════════════════════════════════════════════════════════════════════

#[cfg(all(test, feature = "tls"))]
mod tests {
    use super::*;

    /// ★ T-34 根因回归测试：**在没有显式 `install_default` 的前提下**，
    /// `创建客户端tls配置()` 必须返回 `Ok`。
    ///
    /// # 为什么这一条能锁住根因
    /// 修复前该函数首行就要求 `CryptoProvider::get_default()` 为 `Some`，而该 API
    /// 在未安装时**必然返回 `None`**（rustls `src/crypto/mod.rs:231-236`），再叠加
    /// "本仓库 `install_default` 零调用" ⇒ 修复前这里**必返
    /// `Err("无默认加密提供者")`**，下面第 ① 条断言必然失败。
    ///
    /// # 判别力的前提（诚实标注，不夸大）
    /// `CryptoProvider` 是**进程级全局**：任何更早的 `*Config::builder()` 调用或显式安装
    /// 都会让"未安装"这一状态消失。当前仓库满足该前提 —— `install_default` 零命中，
    /// 且除本测试外**没有任何测试构造 rustls 配置**（唯一的另一条构造路径
    /// `创建服务端tls接受器` 全库无调用点）。若将来有测试抢先触发 builder，本测试的
    /// ①/② 两条将不再有判别力（它们会同时为真），届时需改为进程隔离的验证方式。
    /// ★ `t186`：临时材料目录（每个用例独立；用例结束删除；**绝不触碰仓库内 `config/`**）
    fn 临时目录(标记: &str) -> std::path::PathBuf {
        use std::time::{SystemTime, UNIX_EPOCH};
        let 纳秒 = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .subsec_nanos();
        let 目录 = std::env::temp_dir().join(format!("semon-tls-{}-{}", 标记, 纳秒));
        std::fs::create_dir_all(&目录).expect("临时目录应可创建");
        目录
    }

    /// ★ `t186`：指向临时目录的四条材料路径（`Tls配置` 是唯一的路径登记源 ⇒ 这里也只用它）
    fn 临时tls配置(目录: &std::path::Path) -> Tls配置 {
        Tls配置 {
            启用: true,
            证书路径: 目录.join("cert.pem").to_string_lossy().to_string(),
            密钥路径: 目录.join("key.pem").to_string_lossy().to_string(),
            ca证书路径: 目录.join("ca.pem").to_string_lossy().to_string(),
            ca密钥路径: 目录.join("ca-key.pem").to_string_lossy().to_string(),
            // ★ `t248`：引脚字段的**缺省 = 不钉**（与 `Tls配置::default()` 同源；TOFU 逐字兼容）
            引脚锚指纹: None,
            引脚叶子指纹: None,
        }
    }

    #[test]
    fn 创建客户端tls配置_未显式安装provider也返回ok() {
        // 本测试**自己不做**任何 `install_default`：把"未安装"状态原样交给函数处理。
        // ★ `t186`：锚现在**必须有且必须是 CA** ⇒ 先在工作区外的临时目录生成一套材料。
        let 目录 = 临时目录("provider");
        let 配置项 = 临时tls配置(&目录);
        确保证书就绪(&配置项).expect("生成 CA→叶材料应成功");
        let 配置 = 创建客户端tls配置(&配置项);

        // ① 直接判据：修复前必失败（恒 Err）。
        assert!(
            配置.is_ok(),
            "创建客户端tls配置() 不得以前置 provider 为条件，必须是 Ok；实际错误: {:?}",
            配置.as_ref().err().map(|e| e.to_string())
        );

        // ② 机制判据：`ClientConfig::builder()` 已按 crate feature 自动安装 provider。
        //    修复前该函数在到达 builder 之前就 Err ⇒ 这里必然仍是 `None`。
        assert!(
            rustls::crypto::CryptoProvider::get_default().is_some(),
            "ClientConfig::builder() 应当按 crate feature 自动安装 provider"
        );

        // ③ 配置可用（不是空壳）：能据此建出 ClientConnection。
        //    ★ `t186`：锚（`ca.pem`）已由 `确保证书就绪` 生成并通过 `is_ca` 校验 ⇒ 这里用的是
        //    **真实可用的锚**；旧行为（缺证书也 `Ok` ＋ 空根存储）已被 fail-closed 取代
        //    （见 `vuln014_缺锚文件拒绝且给稳定码`）。
        let 配置 = 配置.expect("上面已断言 Ok");
        let 连接 = rustls::ClientConnection::new(
            配置,
            ServerName::try_from("localhost").expect("测试用域名应合法"),
        );
        assert!(连接.is_ok(), "由该配置应能建立 ClientConnection");
        let _ = std::fs::remove_dir_all(&目录);
    }

    // ── ★ `t186`：`VULN-014` / `VULN-015` 回归（信任锚 = CA）──────────────────────────────

    /// **修前会红**：修复前客户端配置**不校验锚形态**、也**不读配置**（路径硬编码）⇒
    /// 把一张**自签叶证书**（= 修复前生产的锚形态）写进锚路径后，`创建客户端tls配置` 仍返回
    /// `Ok`（该判定当时根本不存在）⇒ 本测试的两条断言都失败。这正是 `VULN-015`：
    /// 生产锚形态**未被任何判定覆盖**，而 `AC8` 的绿只覆盖 CA→叶形态。
    #[test]
    fn vuln014_锚必须是ca_叶证书作锚被拒且给稳定码() {
        let 目录 = 临时目录("anchor-leaf");
        let 路径 = 目录.join("ca.pem").to_string_lossy().to_string();

        // 造一张**修复前形态**的锚：自签、**非 CA** 的叶证书（SAN=localhost，未设 is_ca/key_usages）
        let 密钥 = rcgen::KeyPair::generate().expect("密钥应生成");
        let mut 参数 =
            rcgen::CertificateParams::new(vec!["localhost".to_string()]).expect("参数应合法");
        参数.distinguished_name = rcgen::DistinguishedName::new();
        参数.distinguished_name.push(rcgen::DnType::CommonName, "localhost");
        let 自签叶 = 参数.self_signed(&密钥).expect("自签叶证书应生成");
        std::fs::write(&路径, 自签叶.pem()).expect("写入锚文件应成功");

        let 配置项 = Tls配置 {
            ca证书路径: 路径.clone(),
            ..临时tls配置(&目录)
        };

        // ① 判定单元：这张 DER **不是 CA**（缺 basicConstraints/CA:TRUE）
        assert_eq!(
            锚是ca(自签叶.der()),
            Err(码_锚不是ca),
            "自签叶证书（无 CA:TRUE）不得被当作合法信任锚"
        );

        // ② 生产入口必须**拒绝**（fail-closed），且文案里带**稳定码**
        let 结果 = 创建客户端tls配置(&配置项);
        let 错误 = 结果
            .as_ref()
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default();
        assert!(结果.is_err(), "非 CA 锚必须拒绝构造客户端 TLS 配置；实际 Ok");
        assert!(
            错误.contains(码_锚不是ca),
            "拒绝文案必须带稳定码 {}；实际: {}",
            码_锚不是ca,
            错误
        );
        let _ = std::fs::remove_dir_all(&目录);
    }

    /// 缺锚文件 ⇒ **拒绝**（修复前是 `warn!` ＋ 空根存储 ⇒ 配置期仍 `Ok`，把失败推迟到握手期，
    /// 且文案错误地说"跳过证书验证"—— `NC-02③`）
    #[test]
    fn vuln014_缺锚文件拒绝且给稳定码() {
        let 目录 = 临时目录("anchor-missing");
        let 配置项 = 临时tls配置(&目录); // 四条路径一个都不存在
        let 结果 = 创建客户端tls配置(&配置项);
        let 错误 = 结果
            .as_ref()
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default();
        assert!(结果.is_err(), "缺信任锚必须拒绝构造客户端 TLS 配置（fail-closed）");
        assert!(
            错误.contains(码_锚文件缺失),
            "拒绝文案必须带稳定码 {}；实际: {}",
            码_锚文件缺失,
            错误
        );
        let _ = std::fs::remove_dir_all(&目录);
    }

    /// 材料**部分缺失** ⇒ 拒绝且**不重生成**（既有三份材料必须逐字节不变）
    #[test]
    fn vuln014_材料半缺失拒绝且不重生成() {
        let 目录 = 临时目录("partial");
        let 配置项 = 临时tls配置(&目录);
        确保证书就绪(&配置项).expect("首次生成应成功");
        let 锚前置 = std::fs::read(&配置项.ca证书路径).expect("读锚应成功");
        std::fs::remove_file(&配置项.密钥路径).expect("删除叶私钥应成功");

        let 结果 = 确保证书就绪(&配置项);
        assert!(结果.is_err(), "部分缺失必须报错（不得半量重新生成）");
        let 锚后置 = std::fs::read(&配置项.ca证书路径).expect("读锚应成功");
        assert_eq!(锚前置, 锚后置, "拒绝时**不得**改动既有材料（锚必须逐字节不变）");
        let _ = std::fs::remove_dir_all(&目录);
    }

    /// 私钥权限收紧读数：Windows = 去继承 ＋ 只授权当前用户（命令参数）；Unix = **真实模式**。
    ///
    /// ★ `t196`（`VULN-014` 分支①）**改动前/后对照**：Unix 侧原断言是「`chmod` 子进程 ＋ 参数 `600`」，
    /// 现役实现改为 `std::fs::set_permissions`（系统 API）⇒ 该两条断言被**替换**为
    /// **真实效果断言**（收紧后 `mode == 0o600` 且 `mode & 0o077 == 0`）—— 验的是**效果**而非命令行文本，
    /// 判别力更强；**Windows 侧三条断言原样保留**（`icacls` / `/inheritance:r` / `/grant:r`）。
    #[test]
    fn vuln014_私钥权限命令按平台给收紧参数() {
        #[cfg(target_os = "windows")]
        {
            let (程序, 参数) = 私钥权限命令("/tmp/does-not-matter/key.pem");
            assert_eq!(程序, "icacls", "Windows 用 icacls 收紧 ACL");
            assert!(
                参数.iter().any(|参| 参 == "/inheritance:r"),
                "必须去掉**继承来的** ACE（否则 Everyone/Users 仍可读）"
            );
            assert!(
                参数.iter().any(|参| 参 == "/grant:r"),
                "必须**替换**授权为仅当前用户"
            );
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let 目录 = 临时目录("perm-mode");
            let 密钥 = 目录.join("key.pem");
            std::fs::write(&密钥, "dummy").expect("写临时私钥应成功");
            // 先放宽到 0o644（否则"收紧后是 600"可能只是文件本来就这样 ⇒ 断言无判别力）
            std::fs::set_permissions(&密钥, std::fs::Permissions::from_mode(0o644))
                .expect("先放宽权限应成功");
            let 放宽后 = std::fs::metadata(&密钥).unwrap().permissions().mode() & 0o777;
            assert_eq!(放宽后, 0o644, "测试前提：先放宽到 0o644");
            收紧私钥权限(&密钥.to_string_lossy()).expect("收紧应成功（std API）");
            let 模式 = std::fs::metadata(&密钥)
                .expect("读取元数据应成功")
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(模式, 0o600, "收紧后模式必须是 0o600（**真实效果**断言）");
            assert_eq!(模式 & 0o077, 0, "组/其他不得有任何权限");
            let _ = std::fs::remove_dir_all(&目录);
        }
    }

    /// ★ `t196`（`VULN-014` 分支①）：收紧的**失败路径必须可观测**（`Err` ＋ 稳定码，不得静默）
    #[test]
    fn vuln014_收紧私钥权限失败路径返回err且带稳定码() {
        let 目录 = 临时目录("perm-fail");
        let 不存在 = 目录.join("不存在的私钥.pem");
        let 结果 = 收紧私钥权限(&不存在.to_string_lossy());
        let 错误 = 结果
            .as_ref()
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default();
        assert!(
            结果.is_err(),
            "对**不存在**的文件收紧权限必须 Err（fail-closed，不得静默继续）"
        );
        assert!(
            错误.contains(码_私钥权限收紧失败),
            "失败文案必须带稳定码 {}；实际 {}",
            码_私钥权限收紧失败,
            错误
        );
        let _ = std::fs::remove_dir_all(&目录);
    }

    // ── ★ `t196`：`T193-F1`（锚 DER 唯一性 fail-closed）──────────────────────────

    /// 极简 DER 构造器（**测试侧独立实现**：只造本测试需要的形状；长度支持短式/长式）
    fn der(标签: u8, 内容: &[u8]) -> Vec<u8> {
        let mut 出 = vec![标签];
        if 内容.len() < 0x80 {
            出.push(内容.len() as u8);
        } else if 内容.len() <= 0xFF {
            出.push(0x81);
            出.push(内容.len() as u8);
        } else {
            出.push(0x82);
            出.push((内容.len() >> 8) as u8);
            出.push((内容.len() & 0xFF) as u8);
        }
        出.extend_from_slice(内容);
        出
    }

    fn oid(字节: &[u8]) -> Vec<u8> {
        der(0x06, 字节)
    }

    /// `basicConstraints` 扩展条目：`extnValue = OCTET STRING { SEQUENCE { BOOLEAN TRUE } }`
    fn 扩展_basicconstraints_ca为真() -> Vec<u8> {
        let 内层 = der(0x30, &der(0x01, &[0xFF]));
        let 值 = der(0x04, &内层);
        let 标 = oid(OID_基本约束);
        der(0x30, &[标.clone(), 值].concat())
    }

    /// `keyUsage` 扩展条目：`BIT STRING` 置 `keyCertSign`（位 5 ⇒ 数据字节 0x04，未用位数 2）
    fn 扩展_keyusage_keycertsign() -> Vec<u8> {
        let 位串 = der(0x03, &[0x02, 0x04]);
        let 值 = der(0x04, &位串);
        let 标 = oid(OID_密钥用法);
        der(0x30, &[标.clone(), 值].concat())
    }

    /// 一个 `[3] EXPLICIT Extensions` 段（内含 `SEQUENCE OF Extension`）
    fn 扩展段(条目们: &[Vec<u8>]) -> Vec<u8> {
        let 表 = der(0x30, &条目们.concat());
        der(0xA3, &表)
    }

    /// 伪证书：`SEQUENCE { SEQUENCE { 块们… } }`（**只造被 `锚是ca` 读到的层次**；
    /// 解析器不校验其余 TBS 字段 ⇒ 无需真序列号/有效期）
    fn 伪证书(块们: &[Vec<u8>]) -> Vec<u8> {
        let tbs = der(0x30, &块们.concat());
        der(0x30, &tbs)
    }

    /// ★ `t196`（`T193-F1`）：**畸形 DER 一律 fail-closed**，合法单条**仍 `Ok`**（判别力对照）
    ///
    /// **改动前（当时形态，来源 = `t193` 的独立重写 DER 镜像，15 用例实跑）**：三种畸形
    ///（重复 `[3]`／重复 basicConstraints／重复 keyUsage）**均返 `Ok`** —— 口径是"**最后一条赢**"。
    /// **改动后**：均返 `Err(码_锚DER歧义)`；而合法单条形态（`AC8`/`VULN014_*` 用的那种）**不受影响**。
    #[test]
    fn t193f1_锚der重复结构一律fail_closed且合法单条通过() {
        // ① 正对照：恰一条 `[3]` ＋ basicConstraints 一条 ＋ keyUsage 一条 ⇒ Ok
        let 合法 = 伪证书(&[扩展段(&[
            扩展_basicconstraints_ca为真(),
            扩展_keyusage_keycertsign(),
        ])]);
        assert_eq!(
            锚是ca(&合法),
            Ok(()),
            "合法单条结构必须通过（合法输入**不得**被收紧 —— AC8 真握手依赖它）"
        );

        // ② 重复 `[3]` 扩展段 ⇒ Err（修复前"最后一条赢"⇒ Ok）
        let 重复段 = 伪证书(&[
            扩展段(&[扩展_basicconstraints_ca为真()]),
            扩展段(&[扩展_keyusage_keycertsign()]),
        ]);
        assert_eq!(
            锚是ca(&重复段),
            Err(码_锚DER歧义),
            "重复 [3] 必须 fail-closed（T193-F1）"
        );

        // ③ 同一 `[3]` 内 basicConstraints 重复 ⇒ Err
        let 重复bc = 伪证书(&[扩展段(&[
            扩展_basicconstraints_ca为真(),
            扩展_basicconstraints_ca为真(),
        ])]);
        assert_eq!(
            锚是ca(&重复bc),
            Err(码_锚DER歧义),
            "重复 basicConstraints 必须 fail-closed"
        );

        // ④ 同一 `[3]` 内 keyUsage 重复 ⇒ Err
        let 重复ku = 伪证书(&[扩展段(&[
            扩展_basicconstraints_ca为真(),
            扩展_keyusage_keycertsign(),
            扩展_keyusage_keycertsign(),
        ])]);
        assert_eq!(
            锚是ca(&重复ku),
            Err(码_锚DER歧义),
            "重复 keyUsage 必须 fail-closed"
        );

        // ⑤ 判别力对照：与 ③ 只差"少一条重复" ⇒ 立刻回到 Ok（证明"重复"是唯一变量）
        let 去掉重复 = 伪证书(&[扩展段(&[扩展_basicconstraints_ca为真()])]);
        assert_eq!(锚是ca(&去掉重复), Ok(()), "去掉重复后必须回到 Ok");
    }

    /// ★ `t196` **结构门禁**（源码级、机器可跑，无需外部工具）：
    /// ① `写私钥文件` 必须在收紧处带 `?`（fail-closed，而不是"记日志后继续"）；
    /// ② 恒 `localhost` 的旧名字函数**不得复活**（`T193-F3` 的复发面）；
    /// ③ 唯一的名字派生函数必须**在册**（防"删了旧的、也没有新的"这种假修好）。
    ///
    /// **为什么用 `include_str!` 自读源码**：本单的判据是"**源码里不许出现某个形态**"，
    /// 而成员侧不能跑 `rg` 之外的仓库级门禁；自读源码把门禁变成**测试的一部分**（主线 `cargo test`
    /// 即会执行）✓。**针串拼接**（`format!` 分段）是为了让**本测试自己的源码**不包含被禁形态。
    #[test]
    fn vuln016_结构门禁_fail_closed与名字函数() {
        let 源 = include_str!("tls.rs");
        assert!(
            源.contains(&format!("{}(路径)?;", "收紧私钥权限")),
            "`写私钥文件` 必须把收紧失败上抛（`?`），否则权限失败被吞、VULN-014 未完成项复现"
        );
        let 旧针 = format!("fn {}{}", "服务端", "名称");
        assert_eq!(
            源.matches(&旧针).count(),
            0,
            "恒返 localhost 的名字函数**不得复活**（VULN-016 的唯一成因）⇒ 生产必须用派生函数"
        );
        let 新针 = format!("fn {}{}", "由地址派生服务端", "名称");
        assert!(
            源.contains(&新针),
            "唯一的名字派生函数必须在册（否则生产无法做名字绑定）"
        );
    }

    /// ★ `t248`（`T-25`）：真回环握手（**同一份服务端材料**，客户端配置可换）⇒ `Ok(())` / `Err(说明)`。
    async fn 试握手(服务端配置: &Tls配置, 客户端配置: Arc<ClientConfig>) -> Result<(), String> {
        use rustls::pki_types::ServerName;
        use tokio::net::TcpListener;

        let 接受器 = 创建服务端tls接受器(服务端配置).map_err(|e| e.to_string())?;
        let 监听器 = TcpListener::bind("127.0.0.1:0")
            .await
            .map_err(|e| e.to_string())?;
        let 地址 = 监听器.local_addr().map_err(|e| e.to_string())?;
        let 服务端 = tokio::spawn(async move {
            let (裸流, _对端) = 监听器.accept().await.map_err(|e| e.to_string())?;
            接受器.accept(裸流).await.map_err(|e| e.to_string())?;
            Ok::<(), String>(())
        });
        let 裸流 = tokio::net::TcpStream::connect(地址)
            .await
            .map_err(|e| e.to_string())?;
        let 域名 = ServerName::try_from("localhost").map_err(|e| e.to_string())?;
        let 果 = TlsConnector::from(客户端配置)
            .connect(域名, 裸流)
            .await
            .map(|_| ())
            .map_err(|e| e.to_string());
        // 服务端可能因客户端拒绝而报错 —— **不看它**（本判据的判定面在客户端）
        let _ = 服务端.await;
        果
    }

    /// ★ `t248`（`T-25`）**可失败判据**：① 配了**错的** `引脚锚指纹` ⇒ **握手必须失败**（且带稳定码）；
    /// ② 配了**对的** pin ⇒ 成功；③ 两个引脚都不配（＝`t248` 之前的形态）⇒ 成功。
    ///
    /// **判别力对照（`AGENTS.md §3`）**：①②③ 是**同一夹具、同一对端，只差 pin 一项** ⇒ 结果翻转 ⇒
    /// 证"pin 层"承担了拒绝。★ 若把 [`指纹校验器`] 的 pin 分支删掉／退化为"只记日志" ⇒ ① 会变绿
    /// ⇒ **本用例必红**（即"去掉新钩子 ⇒ 用例必红"）。
    #[tokio::test]
    async fn t25_指纹不匹配握手必须失败_缺省tofu逐字兼容() {
        let 目录 = 临时目录("t25pin");
        let 配置项 = 临时tls配置(&目录);
        确保证书就绪(&配置项).expect("生成 CA→叶材料应成功");

        // 判据的"正确值"来自**被测对象之外的事实**：`ca.pem` 的字节
        let 锚文本 = std::fs::read_to_string(&配置项.ca证书路径).expect("读锚应成功");
        let 锚der = pem解码全部(&锚文本);
        assert_eq!(锚der.len(), 1, "锚文件应恰含一张 CA 证书");
        let 真锚指纹 = 证书指纹(&锚der[0]);
        assert_eq!(真锚指纹.len(), 64, "全量指纹应为 64 个 hex 字符");

        // ① 错 pin ⇒ 握手必须失败
        let mut 错pin = 配置项.clone();
        错pin.引脚锚指纹 = Some("00".repeat(32));
        let 错果 = 试握手(
            &配置项,
            创建客户端tls配置(&错pin).expect("构造客户端配置不应失败（判定在握手期）"),
        )
        .await;
        let 错说明 = format!("{:?}", 错果);
        assert!(
            错果.is_err(),
            "配了错的 `引脚锚指纹` ⇒ 握手**必须**失败（否则 pin 只是装饰品）"
        );
        assert!(
            错说明.contains(码_指纹不匹配),
            "失败理由必须带稳定码 {}；实际 = {}",
            码_指纹不匹配,
            错说明
        );

        // ② 对 pin ⇒ 成功（**同一夹具**，只差 pin 一项）
        let mut 对pin = 配置项.clone();
        对pin.引脚锚指纹 = Some(真锚指纹);
        assert!(
            试握手(
                &配置项,
                创建客户端tls配置(&对pin).expect("构造客户端配置应成功")
            )
            .await
            .is_ok(),
            "配了正确的 `引脚锚指纹` ⇒ 握手必须成功"
        );

        // ③ 不配 pin（TOFU）⇒ 成功 —— 这是"去掉 pin 层"的判别力对照
        assert!(
            试握手(
                &配置项,
                创建客户端tls配置(&配置项).expect("构造客户端配置应成功")
            )
            .await
            .is_ok(),
            "未配 pin ⇒ 行为必须与 `t248` 之前逐字一致（成功）"
        );

        let _ = std::fs::remove_dir_all(&目录);
    }

    /// ★ `t248`（`T-35`）**可失败判据**：权限**过宽**的 DACL 必须被拒 —— 而 `icacls` 自己报成功。
    ///
    /// **判别力对照**：① 给探针文件**额外**授 Everyone 只读（用 **SID 字面量** ⇒ 与系统语言无关）
    /// ⇒ `icacls` **退出码 0**（"只判退出码"的实现会**放行**）；② 同一路径的 [`回读私钥acl`]
    /// **必须 `Err`**（ACE 数 > 1）；③ 走生产 `收紧私钥权限`（`/inheritance:r /grant:r <用户>:F`）
    /// ⇒ 回读**通过**。⇒ 若把回读删掉（退回"只判退出码"）⇒ ② 会变绿 ⇒ **本用例必红**。
    ///
    /// ★ `t264`（**新实现的可失败判别力对照**）：④ **再**注入一次外来显式 ACE ⇒ 同一路径回读**必须再红**，
    /// 生产 `收紧私钥权限` **必须再把它整体替换掉**（回读再绿）。★ 这一步**正是旧实现必红之处**：
    /// `icacls … /inheritance:r /grant:r <用户>:F` 只覆盖属主那一条 ⇒ 外来 `Everyone:FR` 存活
    ///（`t264` 实测现场 `SDDL = …D:PAI(A;;FR;;;WD)(A;;FA;;;LA)`）⇒ 二次收紧的回读必 `Err`。
    #[cfg(target_os = "windows")]
    #[test]
    fn t35_dacl过宽必须被拒_收紧后回读通过() {
        use std::process::Command;

        let 目录 = 临时目录("t35dacl");
        let 路径 = 目录.join("probe-key.pem");
        std::fs::write(&路径, b"probe").expect("写探针文件应成功");
        let 路径 = 路径.to_string_lossy().to_string();

        // ① 制造"过宽"
        let 加宽 = Command::new("icacls")
            .args([路径.as_str(), "/grant", "*S-1-1-0:R"])
            .output()
            .expect("icacls 应可执行");
        assert!(
            加宽.status.success(),
            "前置：icacls 授 Everyone 只读应成功（否则本用例前提不成立）；stderr = {}",
            String::from_utf8_lossy(&加宽.stderr)
        );

        // ② 回读必须拒绝（此刻 icacls 退出码是 0 ⇒ "只判退出码"会放行）
        let 果 = 回读私钥acl(&路径);
        let 说明 = format!("{:?}", 果);
        assert!(
            果.is_err(),
            "DACL 含当前用户之外的受益者 ⇒ 回读**必须**拒绝（否则回读无判别力）"
        );
        assert!(
            说明.contains(码_私钥权限收紧失败),
            "拒绝理由必须带稳定码 {}；实际 = {}",
            码_私钥权限收紧失败,
            说明
        );

        // ③ 生产路径：收紧 ⇒ 回读通过
        收紧私钥权限(&路径).expect("收紧私钥权限应成功（含 DACL 回读）");

        // ④ ★ `t264`（**新实现的可失败判别力对照**）：**再**注入一次外来显式 ACE ⇒ 回读**必须再红**
        //    （判据仍有判别力）；生产 `收紧私钥权限` **必须再**把它**整体替换**掉 ⇒ 回读再绿（幂等）。
        //    ★ 这一步**正是旧实现必红的地方**：`icacls … /inheritance:r /grant:r <用户>:F` 只覆盖
        //    属主那一条，外来 `Everyone:FR` 会**存活** ⇒ 二次收紧的 [`回读私钥acl`] 必 `Err`
        //    （`t264` 实测现场 `SDDL = O:BAG:S-1-5-21-…-513D:PAI(A;;FR;;;WD)(A;;FA;;;LA)` ⇒ ACE 数 2）。
        let 再加宽 = Command::new("icacls")
            .args([路径.as_str(), "/grant", "*S-1-1-0:R"])
            .output()
            .expect("icacls 应可执行");
        assert!(
            再加宽.status.success(),
            "前置：再次授 Everyone 只读应成功；stderr = {}",
            String::from_utf8_lossy(&再加宽.stderr)
        );
        assert!(
            回读私钥acl(&路径).is_err(),
            "再次出现外来显式 ACE ⇒ 回读**必须**再拒（否则判据无判别力）"
        );
        收紧私钥权限(&路径).expect("二次收紧应成功（新实现整体替换 DACL ⇒ 与既存 ACE 无关）");

        let _ = std::fs::remove_dir_all(&目录);
    }

    /// ★★ `t272`：**暴露窗口的时序判据（可失败）** —— 密钥字节**存在于盘上时**，DACL **必须已经是最小集**。
    ///
    /// **判定面（`P-23`）**：`写入私钥核心` 的**三个阶段** ⇒ 判定面规模 = **3** 条阶段读数；
    /// 规模不等于 3 ⇒ **响亮失败**（不许"看见几条算几条"）。
    ///
    /// **为什么可失败（判别力对照）**：① 若把写入挪回收紧之前（= `t272` 之前的**旧时序**）
    /// ⇒ 阶段② 会读到 `字节数 > 0` ⇒ **本用例必红**；② 下面 §⑤ 用**旧时序现场复现**
    ///（`std::fs::write` ⇒ 此刻 DACL 是父目录继承来的那一套）⇒ `回读私钥acl` **必 `Err`**，
    /// 若它反而 `Ok`，说明"窗口"的前提不成立 ⇒ 该断言**也会红**（宁可红，不要静默放行）。
    ///
    /// ★ **环境前提（如实标级）**：§⑤ 的"必 `Err`"依赖本机**默认继承面给出 >1 条 ACE**
    ///（`t264` 控制组实测 = **6 条**；既有用例 `t35_dacl过宽必须被拒_收紧后回读通过` 的 ② 也依赖同一前提）
    /// ⇒ 这是**本机实测**级前提，不是恒真假设。
    #[cfg(target_os = "windows")]
    #[test]
    fn t35_私钥暴露窗口_写字节之前必须已收紧() {
        let 目录 = 临时目录("t35win");
        let 路径 = 目录.join("window-key.pem");
        let 路径串 = 路径.to_string_lossy().to_string();
        let 密钥 = "-----BEGIN PRIVATE KEY-----\nsecret-key-bytes\n-----END PRIVATE KEY-----\n";

        // 阶段观察者：对每个阶段**独立**读「文件字节数」＋**独立**回读 DACL
        //（不采信被测代码自报的任何数 ⇒ 观察者与被观察者解耦）
        let mut 阶段读数: Vec<(String, u64, bool)> = Vec::new();
        // ★ `t277`：① **全路径调用** `super::tls_impl::…` —— `tls_impl` 是 `crate::common::tls` 的**私有**子模块，
        //   而按 Rust 隐私规则，祖先模块的私有项对**后代**（含本 `mod tests`）可见 ⇒ 全路径可用，且
        //   **不依赖** `pub use tls_impl::*`（行 1312）的再导出细节；② 闭包形参**显式标注类型**
        //（与形参 `impl FnMut(&'static str, &str)` 逐字一致）。★ 环 9 的 `E0282` 是 `E0425` 的**级联**
        //（被调函数不存在 ⇒ 没有签名可供推断）；显式标注后**即便将来换签名／加一层 wrapper 也不再依赖推断**。
        super::tls_impl::写入私钥核心(&路径串, 密钥.as_bytes(), |阶段: &'static str, p: &str| {
            let 字节数 = std::fs::metadata(p).map(|m| m.len()).unwrap_or(u64::MAX);
            let 回读结果 = 回读私钥acl(p).is_ok();
            阶段读数.push((阶段.to_string(), 字节数, 回读结果));
        })
        .expect("写入私钥核心应成功（含收紧与写后复核）");

        // ① 判定面规模（`P-23`：三个阶段必须都被观测到）
        assert_eq!(
            阶段读数.len(),
            3,
            "判定面必须恰为 3 个阶段读数（缺一即响亮失败）；实际 = {:?}",
            阶段读数
        );

        // ② 建空文件之后：**还没有**任何密钥字节（与"何时收紧"无关 ⇒ 对新旧方案都成立）
        assert_eq!(阶段读数[0].1, 0, "建空文件后不得已有密钥字节");

        // ③ ★★ 核心时序断言：**收紧那一刻，盘上必须 0 字节密钥材料**，且回读必须已通过
        assert!(
            阶段读数[1].0.contains("收紧权限后"),
            "阶段 2 必须紧跟收紧之后；实际 = {}",
            阶段读数[1].0
        );
        assert_eq!(
            阶段读数[1].1,
            0,
            "★ 时序违规：收紧权限时文件里已有 {} 字节密钥材料 —— 必须在写入**任何**密钥字节之前收紧（实际阶段读数 = {:?}）",
            阶段读数[1].1,
            阶段读数
        );
        assert!(
            阶段读数[1].2,
            "★ 时序违规：收紧权限后 DACL 回读仍失败 ⇒ 私钥在该阶段仍处于宽权限（阶段读数 = {:?}）",
            阶段读数
        );

        // ④ 写入之后：字节数 = 密钥长度，且 DACL **仍**是最小集（写入不改变 DACL）
        assert_eq!(
            阶段读数[2].1,
            密钥.len() as u64,
            "写入后字节数必须等于密钥长度"
        );
        assert!(
            阶段读数[2].2,
            "写入密钥字节之后 DACL 仍必须是最小集（阶段读数 = {:?}）",
            阶段读数
        );

        // ⑤ ★ 判别力对照：**旧时序现场复现** —— 先写字节、再收紧 ⇒ 写字节那一刻 DACL 必然是宽的
        let 旧路径 = 目录.join("old-order-key.pem").to_string_lossy().to_string();
        std::fs::write(&旧路径, 密钥).expect("旧时序探针写盘应成功");
        assert!(
            回读私钥acl(&旧路径).is_err(),
            "★ 判别力对照失败：旧时序（先写字节、后收紧）在写字节那一刻**必须**是宽权限，否则本判据抓不到窗口"
        );

        // ⑥ 反向对照：对同一个旧时序文件执行收紧 ⇒ 回读**必须**变绿
        //（⇒ "绿"只能由收紧带来、不是恒真；也说明旧实现的**终态**没问题，问题**只在窗口**）
        收紧私钥权限(&旧路径).expect("旧时序文件收紧后必须通过（否则本判据退化为恒真）");

        let _ = std::fs::remove_dir_all(&目录);
    }

    /// **与生产同形态**的端到端：`确保证书就绪` 落盘四份材料 ⇒ 服务端接受器（叶）＋
    /// 客户端配置（锚 = `ca.pem`）⇒ **回环真 socket 真握手** ⇒ 帧往返。
    ///
    /// **为什么这条是 `VULN-014`/`VULN-015` 的关键证据**：它把"锚 = **文件形式的** CA"这条
    /// **生产链路**一次性跑通 —— `AC8` 只在内存里构造 CA→叶，覆盖不到"文件化 ＋ 配置驱动路径"
    /// 这一段；CA 属性若设错（缺 `keyCertSign`）或锚误用叶证书，本测试会在**握手期**红。
    #[tokio::test]
    async fn vuln014_文件化ca链真握手且帧往返() {
        use crate::common::network::{发送消息, 接收消息, 传输流};
        use crate::common::消息类型;
        use rustls::pki_types::ServerName;
        use tokio::net::TcpListener;

        let 目录 = 临时目录("chain");
        let 配置项 = 临时tls配置(&目录);
        确保证书就绪(&配置项).expect("生成 CA→叶材料应成功");

        // 锚形态：落盘的 `ca.pem` **必须**是 CA（对 DER 直接判定）
        let 锚文本 = std::fs::read_to_string(&配置项.ca证书路径).expect("读锚应成功");
        let 锚der = pem解码全部(&锚文本);
        assert_eq!(锚der.len(), 1, "锚文件应恰含一张 CA 证书");
        assert_eq!(锚是ca(&锚der[0]), Ok(()), "落盘锚必须通过 CA 形态判定");

        let 接受器 = 创建服务端tls接受器(&配置项).expect("服务端接受器应成功");
        let 客户端配置 = 创建客户端tls配置(&配置项).expect("客户端配置应成功");

        let 监听器 = TcpListener::bind("127.0.0.1:0").await.expect("应能绑定回环");
        let 地址 = 监听器.local_addr().expect("local_addr 应可取");
        let 服务端任务 = tokio::spawn(async move {
            let (裸流, _对端) = 监听器.accept().await.expect("accept 应成功");
            let tls流 = 接受器
                .accept(裸流)
                .await
                .expect("服务端握手应成功（叶证书由 CA 签发）");
            传输流::Tls(Box::new(tokio_rustls::TlsStream::from(tls流)))
        });

        let 裸流 = tokio::net::TcpStream::connect(地址).await.expect("回环连接应成功");
        let 连接器 = TlsConnector::from(客户端配置);
        let 域名 = ServerName::try_from("localhost").expect("域名应合法");
        let tls流 = 连接器
            .connect(域名, 裸流)
            .await
            .expect("客户端握手应成功（锚 = ca.pem，CA 链校验通过）");
        let mut 客户端 = 传输流::Tls(Box::new(tokio_rustls::TlsStream::from(tls流)));
        let mut 服务端 = 服务端任务.await.expect("服务端任务不应 panic");

        发送消息(&mut 客户端, 消息类型::心跳(7))
            .await
            .expect("客户端发送应成功");
        let 收到 = tokio::time::timeout(std::time::Duration::from_secs(10), 接收消息(&mut 服务端))
            .await
            .expect("接收不应超时")
            .expect("接收不应失败")
            .expect("应收到一条消息");
        assert!(matches!(收到, 消息类型::心跳(7)));
        let _ = std::fs::remove_dir_all(&目录);
    }

    // ── ★ `t187`：`VULN-016`（名字校验绑定实际拨号地址）──────────────────────────────

    /// 名字派生：IP ⇒ `IpAddress`；域名 ⇒ `DnsName`；空/未指定地址 ⇒ **拒绝**
    ///（**不得**回退 `localhost` —— 回退即 `VULN-016` 复发）
    #[test]
    fn vuln016_由地址派生服务端名称绑定拨号地址() {
        use rustls::pki_types::ServerName;

        match 由地址派生服务端名称("127.0.0.1:9060").expect("IP 目标应可派生") {
            ServerName::IpAddress(ip) => assert_eq!(
                ip,
                "127.0.0.1".parse::<std::net::IpAddr>().expect("应可解析").into(),
                "IP 目标必须派生成 IpAddress"
            ),
            other => panic!("IP 目标必须派生成 IpAddress，实际 {:?}", other),
        }
        match 由地址派生服务端名称("[::1]:9060").expect("IPv6 目标应可派生") {
            ServerName::IpAddress(ip) => assert_eq!(std::net::IpAddr::from(ip).to_string(), "::1"),
            other => panic!("IPv6 目标必须派生成 IpAddress，实际 {:?}", other),
        }
        match 由地址派生服务端名称("example.test:9060").expect("域名应可派生") {
            ServerName::DnsName(名) => assert_eq!(名.as_ref(), "example.test"),
            other => panic!("域名目标必须派生成 DnsName，实际 {:?}", other),
        }
        // 不带端口的写法同样合法（`网络配置.完整地址()` 之外的手工输入）
        assert!(由地址派生服务端名称("localhost").is_ok());

        // **拒绝**（不回退 localhost）：空串、空白、未指定地址
        for 坏 in ["", "   ", "0.0.0.0:9060", "[::]:9060"] {
            assert!(
                由地址派生服务端名称(坏).is_err(),
                "`{}` 必须被拒绝（禁止回退 `localhost`）",
                坏
            );
        }
    }

    /// ★ 形态证据：叶证书 SAN 含 `IP:127.0.0.1` ⇒ **按拨号地址派生的**名字能通过真握手。
    ///
    /// **可失败**：把 `127.0.0.1` 从 SAN 列表里删掉（只留 `localhost`）⇒ webpki 在握手期
    /// 报"名字不匹配" ⇒ 本测试红。这正是"名字校验必须与对端绑定"的可运行判据。
    #[tokio::test]
    async fn vuln016_证书san含ip_按地址派生名字可握手() {
        use crate::common::network::{发送消息, 接收消息, 传输流};
        use crate::common::消息类型;
        use tokio::net::TcpListener;

        let 目录 = 临时目录("ip-san");
        let 配置项 = 临时tls配置(&目录);
        确保证书就绪(&配置项).expect("生成 CA→叶材料应成功");

        let 接受器 = 创建服务端tls接受器(&配置项).expect("服务端接受器应成功");
        let 客户端配置 = 创建客户端tls配置(&配置项).expect("客户端配置应成功");

        let 监听器 = TcpListener::bind("127.0.0.1:0").await.expect("应能绑定回环");
        let 端口 = 监听器.local_addr().expect("local_addr 应可取").port();
        let 服务端任务 = tokio::spawn(async move {
            let (裸流, _对端) = 监听器.accept().await.expect("accept 应成功");
            let tls流 = 接受器.accept(裸流).await.expect("服务端握手应成功");
            传输流::Tls(Box::new(tokio_rustls::TlsStream::from(tls流)))
        });

        // **按实际拨号地址**派生名字（不是硬编码 `localhost`）
        let 域名 =
            由地址派生服务端名称(&format!("127.0.0.1:{}", 端口)).expect("应能从拨号地址派生名字");
        let 裸流 = tokio::net::TcpStream::connect(("127.0.0.1", 端口))
            .await
            .expect("回环连接应成功");
        let 连接器 = TlsConnector::from(客户端配置);
        let tls流 = 连接器
            .connect(域名, 裸流)
            .await
            .expect("按拨号地址派生的名字必须校验通过（叶证书 SAN 含 IP:127.0.0.1）");

        let mut 客户端 = 传输流::Tls(Box::new(tokio_rustls::TlsStream::from(tls流)));
        let mut 服务端 = 服务端任务.await.expect("服务端任务不应 panic");
        发送消息(&mut 客户端, 消息类型::心跳(11))
            .await
            .expect("客户端发送应成功");
        let 收到 = tokio::time::timeout(std::time::Duration::from_secs(10), 接收消息(&mut 服务端))
            .await
            .expect("接收不应超时")
            .expect("接收不应失败")
            .expect("应收到一条消息");
        assert!(matches!(收到, 消息类型::心跳(11)));
        let _ = std::fs::remove_dir_all(&目录);
    }

    // ════════════════════════════════════════════════════════════════════════
    // 证书分发方案 §8：AC-6（配对码）/ AC-7（轮换）/ AC-8（CA 链真握手 + 帧往返）
    // ════════════════════════════════════════════════════════════════════════

    /// ★ **AC-6**：同一短码 ① 成功一次后即作废；② 连续 5 次错误即作废；③ 过期后拒绝。
    #[test]
    fn ac6_配对码一次性限次与过期() {
        let 短码 = 派生短码(b"ca-der", b"nonce-1", 1_700_000_600);

        // 形态判据：`XXXX-XXXX`，字符必须落在字母表内；且**显示侧不得出现同形组的禁用字符**
        assert_eq!(短码.len(), 9, "应为 XXXX-XXXX 共 9 字符，实际 {}", 短码);
        assert_eq!(短码.as_bytes()[4], b'-', "第 5 个字符应为连字符，实际 {}", 短码);
        assert!(
            短码
                .chars()
                .filter(|c| *c != '-')
                .all(|c| 短码字母表.contains(&(c as u8))),
            "短码每个字符都必须在字母表内，实际 {}",
            短码
        );
        assert!(
            !短码.chars().any(|c| matches!(c, 'O' | 'I' | 'L' | '1')),
            "显示侧不得出现 O / I / L / 1（同形组整体禁用；`0` 允许 —— 它的同形对手 `O` 已禁用），实际 {}",
            短码
        );
        // 派生是确定的（同输入 ⇒ 同短码），且换一次性随机数即变
        assert_eq!(短码, 派生短码(b"ca-der", b"nonce-1", 1_700_000_600));
        assert_ne!(短码, 派生短码(b"ca-der", b"nonce-2", 1_700_000_600));
        assert_ne!(短码, 派生短码(b"ca-der", b"nonce-1", 1_700_000_601));

        // ① 成功一次 ⇒ 立即作废（一次性）
        let mut 登记 = 短码登记::签发(短码.clone(), 1_700_000_600);
        assert_eq!(登记.校验(&短码, 1_700_000_000), Ok(()), "正确短码应通过");
        assert!(登记.已作废(), "用过一次必须作废（一次性）");
        assert_eq!(
            登记.校验(&短码, 1_700_000_000),
            Err(配对错误::配对码已作废),
            "作废后即使输入正确也必须拒绝"
        );

        // ② 连续 5 次错误 ⇒ 作废（未达上限前只报"错误"）
        let mut 登记 = 短码登记::签发(短码.clone(), 1_700_000_600);
        for 第几次 in 1..短码最大尝试次数 {
            assert_eq!(
                登记.校验("ZZZZ-ZZZZ", 1_700_000_000),
                Err(配对错误::配对码错误),
                "第 {} 次错误应报'配对码错误'",
                第几次
            );
            assert!(!登记.已作废(), "第 {} 次错误时尚未达上限，不得提前作废", 第几次);
        }
        assert_eq!(
            登记.校验("ZZZZ-ZZZZ", 1_700_000_000),
            Err(配对错误::配对码已作废),
            "第 {} 次错误即达上限 ⇒ 作废",
            短码最大尝试次数
        );
        assert!(登记.已作废());
        assert_eq!(
            登记.校验(&短码, 1_700_000_000),
            Err(配对错误::配对码已作废),
            "超次作废后，正确短码也不得通过"
        );

        // ③ 过期 ⇒ 拒绝（并作废）
        let mut 登记 = 短码登记::签发(短码.clone(), 1_700_000_600);
        assert_eq!(
            登记.校验(&短码, 1_700_000_601),
            Err(配对错误::配对码过期),
            "过期后必须报过期"
        );
        assert!(登记.已作废());
    }

    /// 输入规范化：**只折同形（`O`→`0`）、大小写与分隔符；不得把任意串"修好"**（判别力对照）。
    ///
    /// **`t104` 更新**：合成码改为**字母表合法**的 `0A2B-0C3D`（**不含** `1` / `I` / `L` / `O`，
    /// 与 AC-6 的“显示侧禁用 4 字”一致）；并**新增反向判据** —— 带 `I` / `L` 的输入
    /// **必须如实失败**（这两者已在 `t104` 从规范化里**移除**映射：它们同在禁用集里、
    /// 显示侧无同形字符，任何折叠都不产生可匹配结果）。
    #[test]
    fn 短码输入规范化_折叠同形字符但不错认() {
        // 合成码：`0` 用于检验唯一映射（`O`→`0`）；其余字符全部落在字母表内
        let 码 = "0A2B-0C3D";
        assert_eq!(规范化短码输入(码), "0A2B0C3D", "连字符应被丢弃");
        assert_eq!(规范化短码输入("0a2b0c3d"), "0A2B0C3D", "小写应归一");
        assert_eq!(规范化短码输入(" oa2b 0c3d "), "0A2B0C3D", "空白丢弃 + O→0");
        assert_eq!(规范化短码输入("0A2B-0C3D"), "0A2B0C3D");
        assert_eq!(规范化短码输入(""), "");

        // **禁用集成员不得被"折回"**：`I` / `L` 原样保留 ⇒ 与合法码**不相等** ⇒ 校验必失败
        assert_eq!(
            规范化短码输入("0ALB-0C3D"),
            "0ALB0C3D",
            "`L` 不得被折成任何数字（禁用集成员，显示侧不存在同形字符）"
        );
        assert_eq!(规范化短码输入("0AIB-0C3D"), "0AIB0C3D", "`I` 同理");

        // 与登记/校验联动：三种**真正等价**的写法应通过
        for 写法 in ["0A2B-0C3D", "0a2b0c3d", " oa2b 0c3d "] {
            let mut 登记 = 短码登记::签发(码.to_string(), 1_700_000_600);
            assert_eq!(
                登记.校验(写法, 1_700_000_000),
                Ok(()),
                "写法应被规范化后等价: {}",
                写法
            );
        }

        // 判别力（P-18）：规范化只能折叠同形，**不得把任意串修好**
        for 坏写法 in ["0A2B-0C3E", "0A2B-0C", "0ALB-0C3D", "0AIB-0C3D"] {
            let mut 登记 = 短码登记::签发(码.to_string(), 1_700_000_600);
            assert_eq!(
                登记.校验(坏写法, 1_700_000_000),
                Err(配对错误::配对码错误),
                "必须如实失败（含被移除映射的 `L`/`I` 写法）: {}",
                坏写法
            );
        }
    }

    /// ★ **AC-7**：轮换三条路径 —— ① 锚不变 + 叶子变更 ⇒ 允许 **+ 审计记录**；
    /// ② 锚变更 ⇒ 拒绝 + 进入配对；③ 命中本地 `已撤销` ⇒ 拒绝且**不得**有"继续"。
    #[test]
    fn ac7_轮换三条路径() {
        let 锚甲 = "锚-指纹-A";
        let 叶子一 = "叶子-指纹-1";

        // ① 锚未变 + 叶子变更 ⇒ 接受 + 审计（审计必须同时含旧/新指纹，否则无从追溯）
        match 轮换判定(锚甲, 叶子一, 锚甲, "叶子-指纹-2", &[]) {
            轮换结论::接受并审计 { 审计记录 } => {
                assert!(审计记录.contains(叶子一), "审计必须含旧指纹: {}", 审计记录);
                assert!(
                    审计记录.contains("叶子-指纹-2"),
                    "审计必须含新指纹: {}",
                    审计记录
                );
            }
            其它 => panic!("锚未变 + 叶子变更 ⇒ 应接受并审计，实际 {:?}", 其它),
        }

        // ② 锚变更 ⇒ 拒绝并回到配对
        assert_eq!(
            轮换判定(锚甲, 叶子一, "锚-指纹-B", "叶子-指纹-9", &[]),
            轮换结论::拒绝需重新配对
        );

        // ③ 命中已撤销 ⇒ 拒绝，且**优先于**"锚不匹配 ⇒ 打开配对界面"
        //    （§6.4：否则攻击者只要诱导用户重配一次，就完成了身份替换）
        let 撤销锚 = vec!["锚-指纹-B".to_string()];
        assert_eq!(
            轮换判定(锚甲, 叶子一, "锚-指纹-B", "叶子-指纹-9", &撤销锚),
            轮换结论::拒绝已撤销,
            "撤销必须优先于锚不匹配"
        );
        let 撤销叶 = vec!["叶子-指纹-9".to_string()];
        assert_eq!(
            轮换判定(锚甲, 叶子一, 锚甲, "叶子-指纹-9", &撤销叶),
            轮换结论::拒绝已撤销,
            "叶子命中撤销同样必须拒（§6.4：旧叶子仍可被拿去开假服务器）"
        );
    }

    /// ★ **AC-8**：**CA 链真握手 + 帧往返**（真跑；不得只断言类型/常量）。
    ///
    /// 做法（`证书分发方案.md` §8 AC-8）：rcgen 造 **CA（自签，CA:TRUE + `keyCertSign`）**，
    /// 再由它**签发叶子**（SAN=localhost + `serverAuth` EKU）；构造 `ServerConfig`（链 = 叶子）
    /// 与 `ClientConfig`（信任根 = CA），在**回环真 socket** 上完成一次**真实 TLS 握手**，
    /// 再把两端包成 [`crate::common::network::传输流`] 跑**真实帧往返**（双向）。
    ///
    /// **为什么必须真跑**：§1.3(c) 的风险正是"CA 属性设错 ⇒ **静默失败**"——
    /// 缺 `keyCertSign`、缺 `serverAuth`、链顺序错，都只在**握手期**才暴露；
    /// 只断言类型/常量完全挡不住这类错误。
    #[tokio::test]
    async fn ac8_ca链真握手并完成帧往返() {
        use crate::common::network::{发送消息, 接收消息, 传输流};
        use crate::common::消息类型;
        use rustls::pki_types::ServerName;
        use std::sync::Arc;
        use tokio::net::TcpListener;

        // ① CA（自签）
        let ca密钥 = rcgen::KeyPair::generate().expect("CA 密钥对应生成成功");
        let mut ca参数 = rcgen::CertificateParams::new(Vec::<String>::new()).expect("CA 参数应合法");
        ca参数.is_ca = rcgen::IsCa::Ca(rcgen::BasicConstraints::Unconstrained);
        ca参数.distinguished_name = rcgen::DistinguishedName::new();
        ca参数
            .distinguished_name
            .push(rcgen::DnType::CommonName, "semon 测试 CA");
        ca参数.key_usages = vec![
            rcgen::KeyUsagePurpose::KeyCertSign,
            rcgen::KeyUsagePurpose::DigitalSignature,
        ];
        let ca证书 = ca参数.self_signed(&ca密钥).expect("CA 自签应成功");

        // ② 叶子（由 CA 签发）
        let 叶密钥 = rcgen::KeyPair::generate().expect("叶子密钥对应生成成功");
        let mut 叶参数 =
            rcgen::CertificateParams::new(vec!["localhost".to_string()]).expect("叶子参数应合法");
        叶参数.distinguished_name = rcgen::DistinguishedName::new();
        叶参数
            .distinguished_name
            .push(rcgen::DnType::CommonName, "localhost");
        叶参数.key_usages = vec![rcgen::KeyUsagePurpose::DigitalSignature];
        叶参数.extended_key_usages = vec![rcgen::ExtendedKeyUsagePurpose::ServerAuth];
        // ⚠️ **不得**用 `Issuer::from_ca_cert_der`：它被 `#[cfg(feature = "x509-parser")]` 门控
        //（rcgen-0.14.8 `src/lib.rs:244`），在默认 feature 下**根本不存在** ⇒ `E0599`。
        // 我们**本来就持有 CA 的 `CertificateParams`** ⇒ 直接用**无 feature 门控**的
        // `Issuer::from_params`（同文件 `:218`）：DN / key-id 方法 / key usages 都取自**同一份参数**，
        // 语义等价且**不必把证书再反解一遍**（也不会丢掉我们显式设的 `KeyCertSign`）。
        let 签发者 = rcgen::Issuer::from_params(&ca参数, &ca密钥);
        let 叶证书 = 叶参数
            .signed_by(&叶密钥, &签发者)
            .expect("CA 签发叶子应成功");

        // ③ 服务端配置（CA 链 = [叶子]）与客户端配置（信任根 = CA）
        let 服务端配置 = rustls::ServerConfig::builder()
            .with_no_client_auth()
            .with_single_cert(
                vec![叶证书.der().clone()],
                rustls::pki_types::PrivateKeyDer::Pkcs8(叶密钥.serialize_der().into()),
            )
            .expect("服务端 TLS 配置应成功（CA 属性设错会在这里或握手中暴露）");

        let mut 根证书存储 = rustls::RootCertStore::empty();
        根证书存储
            .add(ca证书.der().clone())
            .expect("CA 应能加入信任根");
        let 客户端配置 = rustls::ClientConfig::builder()
            .with_root_certificates(根证书存储)
            .with_no_client_auth();

        // ④ 回环真 socket（必须是 `TcpStream`：`传输流::Tls` 承载的正是"TCP 之上的统一枚举"）
        let 监听器 = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("应能绑定回环地址");
        let 地址 = 监听器.local_addr().expect("local_addr 应可取");
        let 接受器 = TlsAcceptor::from(Arc::new(服务端配置));
        let 服务端任务 = tokio::spawn(async move {
            let (裸流, _对端) = 监听器.accept().await.expect("accept 应成功");
            let tls流 = 接受器.accept(裸流).await.expect("服务端 TLS 握手应成功");
            传输流::Tls(Box::new(tokio_rustls::TlsStream::from(tls流)))
        });

        let 裸流 = tokio::net::TcpStream::connect(地址)
            .await
            .expect("回环连接应成功");
        let 连接器 = TlsConnector::from(Arc::new(客户端配置));
        let 域名 = ServerName::try_from("localhost").expect("域名应合法");
        let tls流 = 连接器
            .connect(域名, 裸流)
            .await
            .expect("客户端 TLS 握手应成功（CA 链校验通过）");
        let mut 客户端 = 传输流::Tls(Box::new(tokio_rustls::TlsStream::from(tls流)));
        let mut 服务端 = 服务端任务.await.expect("服务端任务不应 panic");

        assert_eq!(
            客户端.类别(),
            crate::common::network::传输类别::Tls,
            "包一层之后类别必须仍是 TLS"
        );
        assert!(客户端.是否加密(), "TLS 链路必须自报加密");
        assert_eq!(服务端.判定策略(), Ok(()), "TLS 链路必须被策略允许");

        // ⑤ 真实帧往返（双向）
        发送消息(&mut 客户端, 消息类型::心跳(101))
            .await
            .expect("客户端发送应成功");
        let 收到 = tokio::time::timeout(std::time::Duration::from_secs(10), 接收消息(&mut 服务端))
            .await
            .expect("接收不应超时")
            .expect("接收不应失败")
            .expect("应收到一条消息");
        assert!(matches!(收到, 消息类型::心跳(101)));

        发送消息(&mut 服务端, 消息类型::心跳(102))
            .await
            .expect("服务端发送应成功");
        let 收到 = tokio::time::timeout(std::time::Duration::from_secs(10), 接收消息(&mut 客户端))
            .await
            .expect("接收不应超时")
            .expect("接收不应失败")
            .expect("应收到一条消息");
        assert!(matches!(收到, 消息类型::心跳(102)));
    }
}
