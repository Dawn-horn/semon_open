use tokio::net::{TcpListener, TcpStream};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use std::time::Duration;
use tokio::time::timeout;
use log::{info, warn, debug};

use crate::common::{消息类型, 错误类型, 结果};

const 读取超时: Duration = Duration::from_secs(30);
const 写入超时: Duration = Duration::from_secs(10);
const 最大消息大小: usize = 10 * 1024 * 1024; 

pub async fn 绑定服务器(地址: &str) -> 结果<TcpListener> {
    info!("正在绑定服务器地址: {}", 地址);
    TcpListener::bind(地址)
        .await
        .map_err(|e| 错误类型::网络错误(format!("绑定失败: {}", e)))
}

pub async fn 连接服务器(地址: &str) -> 结果<TcpStream> {
    info!("正在连接服务器: {}", 地址);
    let 流 = TcpStream::connect(地址)
        .await
        .map_err(|e| 错误类型::网络错误(format!("连接失败: {}", e)))?;
    // 设置 TCP_NODELAY 禁用 Nagle 算法，避免小消息（心跳等）产生 ~200ms 延迟
    流.set_nodelay(true)
        .map_err(|e| 错误类型::网络错误(format!("设置 TCP_NODELAY 失败: {}", e)))?;
    Ok(流)
}

// ── TLS 感知的连接函数 ────────────────────────────────────────────────────

/// TLS 客户端连接（条件编译：feature "tls" 启用时做 TLS 握手）
#[cfg(feature = "tls")]
pub async fn 连接服务器_tls(地址: &str, tls配置: &crate::common::tls::Tls配置) -> 结果<tokio_rustls::client::TlsStream<TcpStream>> {
    let 流 = 连接服务器(地址).await?;
    if tls配置.启用 {
        let 连接器 = crate::common::tls::创建客户端tls连接器()
            .map_err(|e| 错误类型::网络错误(format!("创建 TLS 连接器失败: {}", e)))?;
        let 域名 = crate::common::tls::服务端名称()
            .map_err(|e| 错误类型::网络错误(format!("解析服务端域名失败: {}", e)))?;
        info!("正在进行 TLS 握手...");
        let tls流 = 连接器.connect(域名, 流).await
            .map_err(|e| 错误类型::网络错误(format!("TLS 握手失败: {}", e)))?;
        info!("TLS 连接建立成功");
        Ok(tls流)
    } else {
        // TLS 未启用时，用 unsafe 转换返回类型（运行时等同于普通 TcpStream）
        // 安全：tokio_rustls::client::TlsStream 内部包装了 TcpStream，此处仅用于编译通过
        // 实际不会进入此分支，因为调用方应在启用 TLS 时才会调用此函数
        Err(错误类型::网络错误("TLS 未启用".to_string()))
    }
}

/// TLS 服务端连接升级（在 accept 之后调用）
#[cfg(feature = "tls")]
pub async fn 接受tls连接(流: TcpStream, tls配置: &crate::common::tls::Tls配置) -> 结果<tokio_rustls::server::TlsStream<TcpStream>> {
    if tls配置.启用 {
        let 接受器 = crate::common::tls::创建服务端tls接受器(&tls配置.证书路径, &tls配置.密钥路径)
            .map_err(|e| 错误类型::网络错误(format!("创建 TLS 接受器失败: {}", e)))?;
        接受器.accept(流).await
            .map_err(|e| 错误类型::网络错误(format!("TLS 握手失败: {}", e)))
    } else {
        Err(错误类型::网络错误("TLS 未启用".to_string()))
    }
}

// ── 泛型消息收发（同时兼容 TcpStream 和 TlsStream） ──────────────────────

/// 发送消息到任意可写流（TcpStream 或 TlsStream）
pub async fn 发送消息<S: AsyncWriteExt + Unpin>(流: &mut S, 消息: 消息类型) -> 结果<()> {
    let 数据 = bincode::serialize(&消息)
        .map_err(|e| 错误类型::序列化错误(e.to_string()))?;
    
    if 数据.len() > 最大消息大小 {
        return Err(错误类型::序列化错误(format!(
            "消息过大: {} > {}", 数据.len(), 最大消息大小
        )));
    }
    
    let 长度 = (数据.len() as u32).to_be_bytes();
    
    
    timeout(写入超时, 流.write_all(&长度)).await
        .map_err(|_| 错误类型::网络错误("写入超时".to_string()))?
        .map_err(|e| 错误类型::网络错误(format!("写入失败: {}", e)))?;
    
    
    timeout(写入超时, 流.write_all(&数据)).await
        .map_err(|_| 错误类型::网络错误("写入超时".to_string()))?
        .map_err(|e| 错误类型::网络错误(format!("写入失败: {}", e)))?;
    
    debug!("成功发送 {} 字节", 数据.len());
    Ok(())
}

/// 从任意可读流接收消息（TcpStream 或 TlsStream）
pub async fn 接收消息<S: AsyncReadExt + Unpin>(流: &mut S) -> 结果<Option<消息类型>> {
    let mut 长度缓冲区 = [0u8; 4];
    
    
    match timeout(读取超时, 流.read_exact(&mut 长度缓冲区)).await {
        Ok(Ok(_)) => {
            let 长度 = u32::from_be_bytes(长度缓冲区) as usize;
            
            if 长度 > 最大消息大小 {
                return Err(错误类型::网络错误(format!(
                    "消息过大: {} > {}", 长度, 最大消息大小
                )));
            }
            
            let mut 数据缓冲区 = vec![0u8; 长度];
            
            
            match timeout(读取超时, 流.read_exact(&mut 数据缓冲区)).await {
                Ok(Ok(_)) => {
                    
                    match bincode::deserialize::<消息类型>(&数据缓冲区) {
                        Ok(消息) => {
                            debug!("成功接收 {} 字节的消息", 长度);
                            Ok(Some(消息))
                        }
                        Err(e) => {
                            warn!("反序列化消息失败: {}, {} 字节数据已丢弃", e, 长度);
                            Err(错误类型::序列化错误(e.to_string()))
                        }
                    }
                }
                Ok(Err(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                    debug!("连接关闭");
                    Ok(None)
                }
                Ok(Err(e)) => Err(错误类型::网络错误(e.to_string())),
                Err(_) => Err(错误类型::网络错误("读取消息内容超时".to_string())),
            }
        }
        Ok(Err(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
            debug!("连接关闭");
            Ok(None)
        }
        Ok(Err(e)) => Err(错误类型::网络错误(e.to_string())),
        Err(_) => Err(错误类型::网络错误("读取消息长度超时".to_string())),
    }
}


/// 发送心跳到任意可写流
pub async fn 发送心跳<S: AsyncWriteExt + Unpin>(流: &mut S) -> 结果<()> {
    let 时间戳 = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| 错误类型::网络错误(format!("获取时间戳失败: {}", e)))?
        .as_secs();
    
    发送消息(流, 消息类型::心跳(时间戳)).await
}
