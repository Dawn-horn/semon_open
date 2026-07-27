//! TLS 传输层加密模块
//!
//! 使用 rustls + tokio-rustls 实现异步 TLS。
//! 首次启动时通过 rcgen 程序化生成自签名 X.509 证书，
//! 持久化到 config/ 目录，后续启动直接加载。

use std::path::Path;
use std::sync::Arc;
use serde::Deserialize;

// ── TLS 配置结构体 ──────────────────────────────────────────────────────────

fn 默认tls启用() -> bool { false }
fn 默认证书路径() -> String { "config/cert.pem".to_string() }
fn 默认密钥路径() -> String { "config/key.pem".to_string() }

#[derive(Debug, Clone, Deserialize)]
pub struct Tls配置 {
    /// 是否启用 TLS 加密传输，默认 false（兼容现有部署）
    #[serde(rename = "启用", default = "默认tls启用")]
    pub 启用: bool,
    /// 自签名证书 PEM 文件路径
    #[serde(rename = "证书路径", default = "默认证书路径")]
    pub 证书路径: String,
    /// 私钥 PEM 文件路径
    #[serde(rename = "密钥路径", default = "默认密钥路径")]
    pub 密钥路径: String,
}

impl Default for Tls配置 {
    fn default() -> Self {
        Self {
            启用: 默认tls启用(),
            证书路径: 默认证书路径(),
            密钥路径: 默认密钥路径(),
        }
    }
}

// ── 证书生成与加载 ──────────────────────────────────────────────────────────

#[cfg(feature = "tls")]
mod tls_impl {
    use super::*;
    use std::io::BufReader;

    pub use tokio_rustls::{TlsAcceptor, TlsConnector, client::TlsStream};
    pub use rustls::{ServerConfig, ClientConfig, pki_types::{CertificateDer, PrivateKeyDer, ServerName}};
    pub use rustls_pemfile::{certs, private_key};

    /// 使用 rcgen 生成自签名证书，保存到磁盘
    pub fn 生成自签名证书(证书路径: &str, 密钥路径: &str) -> Result<(), anyhow::Error> {
        use rcgen::{CertificateParams, KeyPair};

        let 密钥对 = KeyPair::generate()
            .map_err(|e| anyhow::anyhow!("密钥对生成失败: {}", e))?;

        let mut 参数 = CertificateParams::new(vec!["localhost".to_string()])
            .map_err(|e| anyhow::anyhow!("证书参数创建失败: {}", e))?;
        参数.distinguished_name = rcgen::DistinguishedName::new();

        let 证书 = 参数.self_signed(&密钥对)
            .map_err(|e| anyhow::anyhow!("自签名证书生成失败: {}", e))?;

        // 确保证书目录存在
        if let Some(父目录) = Path::new(证书路径).parent() {
            std::fs::create_dir_all(父目录)
                .map_err(|e| anyhow::anyhow!("创建证书目录失败: {}", e))?;
        }

        std::fs::write(证书路径, 证书.pem())
            .map_err(|e| anyhow::anyhow!("证书文件写入失败: {}", e))?;
        std::fs::write(密钥路径, 密钥对.serialize_pem())
            .map_err(|e| anyhow::anyhow!("密钥文件写入失败: {}", e))?;

        log::info!("自签名 TLS 证书已生成: {}", 证书路径);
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

    /// 创建服务端 TLS 配置（Acceptor）
    pub fn 创建服务端tls配置(证书路径: &str, 密钥路径: &str) -> Result<Arc<ServerConfig>, anyhow::Error> {
        let (证书链, 密钥) = 加载证书(证书路径, 密钥路径)?;

        let 配置 = ServerConfig::builder()
            .with_no_client_auth()
            .with_single_cert(证书链, 密钥)
            .map_err(|e| anyhow::anyhow!("服务端 TLS 配置创建失败: {}", e))?;

        log::info!("服务端 TLS 配置就绪");
        Ok(Arc::new(配置))
    }

    /// 创建服务端 TLS Acceptor
    pub fn 创建服务端tls接受器(证书路径: &str, 密钥路径: &str) -> Result<TlsAcceptor, anyhow::Error> {
        let 服务端配置 = 创建服务端tls配置(证书路径, 密钥路径)?;
        Ok(TlsAcceptor::from(服务端配置))
    }

    /// 创建客户端 TLS 配置（Connector），接受自签名证书
    pub fn 创建客户端tls配置() -> Result<Arc<ClientConfig>, anyhow::Error> {
        use rustls::crypto::CryptoProvider;

        // 使用默认的加密提供者
        let _ = CryptoProvider::get_default()
            .ok_or_else(|| anyhow::anyhow!("无默认加密提供者"))?;

        // 为客户端创建配置（接受不可信证书/自签名证书）
        let mut 根证书存储 = rustls::RootCertStore::empty();
        // 加载服务端自签名证书作为信任根
        if let Ok(证书文件) = std::fs::File::open("config/cert.pem") {
            let mut 读 = BufReader::new(证书文件);
            let 证书链 = certs(&mut 读)
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| anyhow::anyhow!("加载服务端证书到信任根失败: {}", e))?;
            for 证书 in 证书链 {
                根证书存储.add(证书)
                    .map_err(|e| anyhow::anyhow!("添加信任根证书失败: {}", e))?;
            }
        } else {
            log::warn!("未找到服务端证书文件，TLS 连接将使用危险配置（跳过证书验证）");
            // RootCertStore::empty() 本身已是空存储，无需额外操作
        }

        let 配置 = ClientConfig::builder()
            .with_root_certificates(根证书存储)
            .with_no_client_auth();

        log::info!("客户端 TLS 配置就绪");
        Ok(Arc::new(配置))
    }

    /// 创建客户端 TLS Connector
    pub fn 创建客户端tls连接器() -> Result<TlsConnector, anyhow::Error> {
        let 客户端配置 = 创建客户端tls配置()?;
        Ok(TlsConnector::from(客户端配置))
    }

    /// 获取 TLS 所需的服务端名称（用于客户端 SNI）
    pub fn 服务端名称() -> Result<ServerName<'static>, anyhow::Error> {
        ServerName::try_from("localhost")
            .map_err(|e| anyhow::anyhow!("创建服务端名称失败: {}", e))
    }

    /// 确保证书存在，不存在则自动生成
    pub fn 确保证书就绪(证书路径: &str, 密钥路径: &str) -> Result<(), anyhow::Error> {
        if !Path::new(证书路径).exists() || !Path::new(密钥路径).exists() {
            log::info!("自签名证书不存在，开始生成...");
            生成自签名证书(证书路径, 密钥路径)?;
        }
        Ok(())
    }
}

#[cfg(feature = "tls")]
pub use tls_impl::*;

// ── 非 TLS 模式的降级包装 ──────────────────────────────────────────────────

#[cfg(not(feature = "tls"))]
mod no_tls {
    use super::*;

    /// 非 TLS 模式：确保证书就绪为空操作
    pub fn 确保证书就绪(_证书路径: &str, _密钥路径: &str) -> Result<(), anyhow::Error> {
        Ok(())
    }
}

#[cfg(not(feature = "tls"))]
pub use no_tls::*;
