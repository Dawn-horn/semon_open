use tokio::net::{TcpListener, TcpStream};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use std::time::Duration;
use tokio::time::timeout;
use log::{info, debug};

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
    TcpStream::connect(地址)
        .await
        .map_err(|e| 错误类型::网络错误(format!("连接失败: {}", e)))
}

pub async fn 发送消息(流: &mut TcpStream, 消息: 消息类型) -> 结果<()> {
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

pub async fn 接收消息(流: &mut TcpStream) -> 结果<Option<消息类型>> {
    let mut 长度缓冲区 = [0u8; 4];
    
    
    match timeout(读取超时, 流.read_exact(&mut 长度缓冲区)).await {
        Ok(Ok(_)) => {  // 移除不必要的括号
            let 长度 = u32::from_be_bytes(长度缓冲区) as usize;
            
            if 长度 > 最大消息大小 {
                return Err(错误类型::网络错误(format!(
                    "消息过大: {} > {}", 长度, 最大消息大小
                )));
            }
            
            let mut 数据缓冲区 = vec![0u8; 长度];
            
            
            match timeout(读取超时, 流.read_exact(&mut 数据缓冲区)).await {
                Ok(Ok(_)) => {  // 移除不必要的括号
                    
                    match bincode::deserialize::<消息类型>(&数据缓冲区) {
                        Ok(消息) => {
                            debug!("成功接收 {} 字节的消息", 长度);
                            Ok(Some(消息))
                        }
                        Err(e) => Err(错误类型::序列化错误(e.to_string()))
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


pub async fn 发送心跳(流: &mut TcpStream) -> 结果<()> {
    let 时间戳 = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    
    发送消息(流, 消息类型::心跳(时间戳)).await
}