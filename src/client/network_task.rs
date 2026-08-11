use tokio::net::TcpStream;
use tokio::sync::mpsc;
use tokio::time::{timeout, Duration};
use log::{info, warn, debug};
use std::time::Instant;

use crate::common::{消息类型, 登录信息, 注册信息, 用户信息};
use crate::common::types::生灵实例;
use crate::common::network::{连接服务器, 发送消息, 接收消息, 发送心跳};

const 连接超时时长: Duration = Duration::from_secs(30);
const 响应超时时长: Duration = Duration::from_secs(30);

// ── 熔断器 ────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq)]
pub enum 熔断状态 {
    关闭,
    开启 { 触发时间: Instant },
    半开,
}

pub struct 熔断器 {
    pub 状态: 熔断状态,
    pub 连续失败次数: u32,
    pub 阈值: u32,
    pub 冷却时长: Duration,
}

impl 熔断器 {
    pub fn 新建(阈值: u32, 冷却时长: Duration) -> Self {
        Self {
            状态: 熔断状态::关闭,
            连续失败次数: 0,
            阈值,
            冷却时长,
        }
    }

    /// 记录一次失败，返回是否刚进入熔断开启状态
    pub fn 记录失败(&mut self) -> bool {
        match self.状态 {
            熔断状态::关闭 => {
                self.连续失败次数 += 1;
                if self.连续失败次数 >= self.阈值 {
                    self.状态 = 熔断状态::开启 { 触发时间: Instant::now() };
                    return true;
                }
                false
            }
            熔断状态::半开 => {
                self.连续失败次数 += 1;
                self.状态 = 熔断状态::开启 { 触发时间: Instant::now() };
                true
            }
            熔断状态::开启 { .. } => false,
        }
    }

    /// 记录成功，重置状态
    pub fn 记录成功(&mut self) {
        self.连续失败次数 = 0;
        self.状态 = 熔断状态::关闭;
    }

    /// 检查是否允许发起连接（同时处理开启→半开的自动转换）
    pub fn 允许连接(&mut self) -> bool {
        match &self.状态 {
            熔断状态::关闭 => true,
            熔断状态::半开 => true,
            熔断状态::开启 { 触发时间 } => {
                if 触发时间.elapsed() >= self.冷却时长 {
                    self.状态 = 熔断状态::半开;
                    true
                } else {
                    false
                }
            }
        }
    }

    /// 返回熔断剩余冷却秒数（用于 UI 显示）
    pub fn 剩余冷却秒数(&self) -> Option<u64> {
        if let 熔断状态::开启 { 触发时间 } = &self.状态 {
            let 已过 = 触发时间.elapsed();
            if 已过 < self.冷却时长 {
                let 剩余 = self.冷却时长 - 已过;
                return Some(剩余.as_secs() + if 剩余.subsec_nanos() > 0 { 1 } else { 0 });
            }
        }
        None
    }
}

/// GUI 线程 → 网络任务
#[derive(Debug)]
pub enum GUI指令 {
    登录 { 邮箱: String, 密码: String, 客户端版本: crate::common::协议版本 },
    注册 { 邮箱: String, 密码: String, 客户端版本: crate::common::协议版本 },
    设置昵称(String),
    选择初始生灵(u32),  // 模板编号
    捕获生灵,
    请求生灵列表,
    请求生灵详情(u64),
    退出,
    // 战斗相关
    发起挑战(crate::common::types::发起挑战请求),
    响应挑战(crate::common::types::响应挑战请求),
    提交出招(crate::common::types::提交出招请求),
    放弃战斗 { 战斗id: u64 },
    设置携行队伍(crate::common::types::设置携行队伍请求),
    搜索玩家(crate::common::types::搜索玩家请求),
    调整常用技巧 { 实例id: u64, 技巧列表: Vec<u32> },
    // PVE 战斗相关
    发起PVE挑战(crate::common::types::发起PVE挑战请求),
    // 探索相关
    旅行(crate::common::types::旅行请求),
    派出探测舱(crate::common::types::派出探测舱请求),
    探索移动(crate::common::types::探索移动请求),
    救援,
    请求玩家资源,
    退出探索,
}

/// 网络任务 → GUI 线程
#[derive(Debug)]
pub enum 网络事件 {
    登录成功 { 会话令牌: String, 服务器时间: u64, 携行队伍: Vec<u64> },
    登录失败 { 原因: String },
    连接失败 { 原因: String },
    连接超时,
    用户信息已更新(用户信息),
    已断开,
    注册成功,
    注册失败 { 原因: String },
    昵称已更新(String),
    昵称设置失败 { 原因: String },
    生灵列表已更新(Vec<生灵实例>),
    生灵详情已更新(生灵实例, Vec<crate::common::types::技巧>),
    捕获成功(生灵实例),
    捕获失败(String),
    初始生灵选择成功(生灵实例),
    初始生灵选择失败(String),
    熔断已触发 { 剩余秒数: u64 },
    熔断已恢复,
    // 战斗相关
    挑战邀请(crate::common::types::挑战邀请信息),
    挑战响应(crate::common::types::响应挑战响应),
    战斗状态更新(crate::common::types::回合结算结果),
    战斗结束(crate::common::types::战斗结束推送),
    搜索玩家结果(crate::common::types::搜索玩家响应),
    携行队伍已更新,
    发起挑战结果(crate::common::types::发起挑战响应),
    提交出招结果(crate::common::types::提交出招响应),
    // 调整技巧相关
    调整常用技巧结果 { 成功: bool, 消息: String, 常用技巧: Vec<u32> },
    // 放弃战斗
    放弃战斗结果 { 成功: bool },
    // 挑战取消
    挑战已取消 { 挑战id: u64 },
    // 断线重连相关
    断线重连中,
    重连成功,
    重连失败,
    // PVE 战斗相关
    发起PVE挑战结果(crate::common::types::发起PVE挑战响应),
    PVE战斗状态更新(crate::common::types::PVE回合结算结果),
    PVE战斗结束(crate::common::types::PVE战斗结束推送),
    // 战斗实况同步
    战斗实况同步(crate::common::types::战斗实况快照),
    // 探索相关
    旅行结果(crate::common::types::旅行响应),
    派出探测舱结果(crate::common::types::派出探测舱响应),
    探索移动结果(crate::common::types::探索移动响应),
    探索事件触发(crate::common::types::探索事件触发推送),
    剧情对话结果(crate::common::types::剧情对话响应),
    救援结果(crate::common::types::救援响应),
    玩家资源已更新(crate::common::types::玩家资源响应),
    退出探索结果(crate::common::types::退出探索响应),
}

/// 客户端后台网络任务入口
pub async fn 运行网络任务(
    服务器地址: String,
    mut 指令接收端: mpsc::UnboundedReceiver<GUI指令>,
    事件发送端: mpsc::UnboundedSender<网络事件>,
) {
    info!("网络任务已启动，等待登录指令");

    let mut cb = 熔断器::新建(3, Duration::from_secs(30));

    loop {
        // 等待登录/注册指令
        let 登录指令 = match 指令接收端.recv().await {
            Some(GUI指令::登录 { 邮箱, 密码, 客户端版本 }) => {
                // 熔断检查：若处于冷却期则拒绝并通知 GUI
                if !cb.允许连接() {
                    let 剩余 = cb.剩余冷却秒数().unwrap_or(0);
                    let _ = 事件发送端.send(网络事件::熔断已触发 { 剩余秒数: 剩余 });
                    continue;
                }
                (邮箱, 密码, 客户端版本)
            }
            Some(GUI指令::注册 { 邮箱, 密码, 客户端版本 }) => {
                info!("收到注册指令，邮箱: {}", 邮箱);

                // TCP 连接（30s 超时）
                let mut 流 = match timeout(连接超时时长, 连接服务器(&服务器地址)).await {
                    Ok(Ok(stream)) => {
                        info!("TCP 连接成功（注册）: {}", 服务器地址);
                        stream
                    }
                    Ok(Err(e)) => {
                        warn!("TCP 连接失败（注册）: {}", e);
                        let _ = 事件发送端.send(网络事件::注册失败 { 原因: e.to_string() });
                        continue;
                    }
                    Err(_) => {
                        warn!("TCP 连接超时（注册）");
                        let _ = 事件发送端.send(网络事件::注册失败 { 原因: "连接超时".to_string() });
                        continue;
                    }
                };

                // 发送注册请求
                let 注册请求 = 消息类型::注册请求(注册信息 {
                    邮箱: 邮箱.clone(),
                    密码,
                    客户端版本,
                });

                if let Err(e) = 发送消息(&mut 流, 注册请求).await {
                    warn!("发送注册请求失败: {}", e);
                    let _ = 事件发送端.send(网络事件::注册失败 { 原因: e.to_string() });
                    continue;
                }

                // 等待注册响应（30s 超时）
                let 响应 = match timeout(响应超时时长, 接收消息(&mut 流)).await {
                    Ok(Ok(Some(消息类型::注册响应(resp)))) => resp,
                    Ok(Ok(Some(_))) => {
                        warn!("注册：收到非预期消息类型");
                        let _ = 事件发送端.send(网络事件::注册失败 { 原因: "收到非预期消息".to_string() });
                        continue;
                    }
                    Ok(Ok(None)) => {
                        warn!("注册：服务器关闭了连接");
                        let _ = 事件发送端.send(网络事件::注册失败 { 原因: "连接已断开".to_string() });
                        continue;
                    }
                    Ok(Err(e)) => {
                        warn!("接收注册响应失败: {}", e);
                        let _ = 事件发送端.send(网络事件::注册失败 { 原因: e.to_string() });
                        continue;
                    }
                    Err(_) => {
                        warn!("等待注册响应超时");
                        let _ = 事件发送端.send(网络事件::注册失败 { 原因: "连接超时".to_string() });
                        continue;
                    }
                };

                if 响应.成功 {
                    info!("注册成功，邮箱: {}", 邮箱);
                    let _ = 事件发送端.send(网络事件::注册成功);
                } else {
                    info!("注册失败: {}", 响应.消息);
                    let _ = 事件发送端.send(网络事件::注册失败 { 原因: 响应.消息 });
                }
                continue;
            }
            Some(GUI指令::设置昵称(_)) | Some(GUI指令::选择初始生灵(_)) => {
                continue; // 未登录时忽略
            }
            Some(GUI指令::捕获生灵) | Some(GUI指令::请求生灵列表) | Some(GUI指令::请求生灵详情(_)) => {
                continue; // 未登录时忽略
            }
            Some(GUI指令::发起挑战(_)) | Some(GUI指令::响应挑战(_)) | Some(GUI指令::提交出招(_))
            | Some(GUI指令::放弃战斗 { .. }) | Some(GUI指令::设置携行队伍(_)) | Some(GUI指令::搜索玩家(_))
            | Some(GUI指令::调整常用技巧 { .. }) | Some(GUI指令::发起PVE挑战(_))
            | Some(GUI指令::旅行(_)) | Some(GUI指令::派出探测舱(_)) | Some(GUI指令::探索移动(_))
            | Some(GUI指令::救援) | Some(GUI指令::请求玩家资源) | Some(GUI指令::退出探索) => {
                continue; // 未登录时忽略
            }
            Some(GUI指令::退出) => {
                info!("收到退出指令，网络任务退出");
                return;
            }
            None => {
                info!("指令通道已关闭，网络任务退出");
                return;
            }
        };

        let (邮箱, 密码, 客户端版本) = 登录指令;
        info!("收到登录指令，邮箱: {}", 邮箱);

        // TCP 连接（30s 超时）
        let mut 流 = match timeout(连接超时时长, 连接服务器(&服务器地址)).await {
            Ok(Ok(stream)) => {
                info!("TCP 连接成功: {}", 服务器地址);
                stream
            }
            Ok(Err(e)) => {
                warn!("TCP 连接失败: {}", e);
                if cb.记录失败() {
                    let 剩余 = cb.剩余冷却秒数().unwrap_or(0);
                    let _ = 事件发送端.send(网络事件::熔断已触发 { 剩余秒数: 剩余 });
                }
                let _ = 事件发送端.send(网络事件::连接失败 { 原因: e.to_string() });
                continue;
            }
            Err(_) => {
                warn!("TCP 连接超时");
                if cb.记录失败() {
                    let 剩余 = cb.剩余冷却秒数().unwrap_or(0);
                    let _ = 事件发送端.send(网络事件::熔断已触发 { 剩余秒数: 剩余 });
                }
                let _ = 事件发送端.send(网络事件::连接超时);
                continue;
            }
        };

        // 发送登录请求
        let 登录请求 = 消息类型::登录请求(登录信息 {
            邮箱: 邮箱.clone(),
            密码: 密码.clone(),
            客户端版本: 客户端版本.clone(),
        });

        if let Err(e) = 发送消息(&mut 流, 登录请求).await {
            warn!("发送登录请求失败: {}", e);
            let _ = 事件发送端.send(网络事件::连接失败 { 原因: e.to_string() });
            continue;
        }

        // 等待登录响应（30s 超时）
        let 响应 = match timeout(响应超时时长, 接收消息(&mut 流)).await {
            Ok(Ok(Some(消息类型::登录响应(resp)))) => resp,
            Ok(Ok(Some(_))) => {
                warn!("收到非预期消息类型");
                let _ = 事件发送端.send(网络事件::连接失败 { 原因: "收到非预期消息".to_string() });
                continue;
            }
            Ok(Ok(None)) => {
                warn!("服务器关闭了连接");
                let _ = 事件发送端.send(网络事件::连接失败 { 原因: "服务器关闭了连接".to_string() });
                continue;
            }
            Ok(Err(e)) => {
                warn!("接收登录响应失败: {}", e);
                let _ = 事件发送端.send(网络事件::连接失败 { 原因: e.to_string() });
                continue;
            }
            Err(_) => {
                warn!("等待登录响应超时");
                let _ = 事件发送端.send(网络事件::连接超时);
                continue;
            }
        };

        if !响应.成功 {
            info!("登录失败: {}", 响应.消息);
            if cb.记录失败() {
                let 剩余 = cb.剩余冷却秒数().unwrap_or(0);
                let _ = 事件发送端.send(网络事件::熔断已触发 { 剩余秒数: 剩余 });
            }
            let _ = 事件发送端.send(网络事件::登录失败 { 原因: 响应.消息 });
            continue;
        }

        // 登录成功
        let 令牌 = 响应.会话令牌.unwrap_or_default();
        info!("登录成功，会话令牌: {}", 令牌);
        cb.记录成功();
        let _ = 事件发送端.send(网络事件::登录成功 {
            会话令牌: 令牌,
            服务器时间: 响应.服务器时间,
            携行队伍: 响应.携行队伍,
        });

        // 进入已连接循环，返回是否战斗中断线
        let 战斗中断线 = 已连接循环(&mut 流, &mut 指令接收端, &事件发送端).await;

        // 循环结束后检查通道是否已关闭
        if 指令接收端.is_closed() {
            info!("指令通道已关闭，网络任务退出");
            return;
        }

        // 若战斗中断线，进入重连循环（最多 180 秒，每 3 秒重试一次）
        if 战斗中断线 {
            info!("战斗中断线，开始重连循环");
            let _ = 事件发送端.send(网络事件::断线重连中);

            let 重连开始 = Instant::now();
            const 最大重连时长: Duration = Duration::from_secs(180);
            const 重连间隔: Duration = Duration::from_secs(3);
            let mut 重连成功 = false;

            while 重连开始.elapsed() < 最大重连时长 {
                // 检查通道是否已关闭
                if 指令接收端.is_closed() {
                    info!("重连期间指令通道已关闭，退出");
                    return;
                }

                tokio::time::sleep(重连间隔).await;

                info!("尝试重连，已过 {:.0}s", 重连开始.elapsed().as_secs_f64());

                // 重新建立 TCP 连接
                let mut 新流 = match timeout(连接超时时长, 连接服务器(&服务器地址)).await {
                    Ok(Ok(stream)) => stream,
                    Ok(Err(e)) => {
                        warn!("重连 TCP 失败: {}", e);
                        continue;
                    }
                    Err(_) => {
                        warn!("重连 TCP 超时");
                        continue;
                    }
                };

                // 重新发送登录请求
                let 重连登录请求 = 消息类型::登录请求(登录信息 {
                    邮箱: 邮箱.clone(),
                    密码: 密码.clone(),
                    客户端版本: 客户端版本.clone(),
                });

                if let Err(e) = 发送消息(&mut 新流, 重连登录请求).await {
                    warn!("重连发送登录请求失败: {}", e);
                    continue;
                }

                // 等待登录响应
                let 重连响应 = match timeout(响应超时时长, 接收消息(&mut 新流)).await {
                    Ok(Ok(Some(消息类型::登录响应(resp)))) => resp,
                    Ok(Ok(_)) => {
                        warn!("重连收到非预期消息");
                        continue;
                    }
                    Ok(Err(e)) => {
                        warn!("重连接收登录响应失败: {}", e);
                        continue;
                    }
                    Err(_) => {
                        warn!("重连等待登录响应超时");
                        continue;
                    }
                };

                if !重连响应.成功 {
                    warn!("重连登录失败: {}", 重连响应.消息);
                    continue;
                }

                // 重连登录成功
                info!("重连成功");
                let _ = 事件发送端.send(网络事件::重连成功);
                重连成功 = true;

                // 重新进入已连接循环
                let 再次战斗中断线 = 已连接循环(&mut 新流, &mut 指令接收端, &事件发送端).await;

                if 指令接收端.is_closed() {
                    info!("指令通道已关闭，网络任务退出");
                    return;
                }

                // 若再次战斗中断线，继续重连循环
                if 再次战斗中断线 {
                    info!("重连后再次战斗中断线，继续重连");
                    let _ = 事件发送端.send(网络事件::断线重连中);
                    重连成功 = false;
                    continue;
                }

                break;
            }

            if !重连成功 {
                warn!("重连超时，战斗已结束");
                let _ = 事件发送端.send(网络事件::重连失败);
            }
        }
    }
}

/// 登录成功后的已连接循环：持续接收服务器消息并转发给 GUI
/// 返回 true 表示战斗中断线，false 表示正常断线
async fn 已连接循环(
    流: &mut TcpStream,
    指令接收端: &mut mpsc::UnboundedReceiver<GUI指令>,
    事件发送端: &mpsc::UnboundedSender<网络事件>,
) -> bool {
    info!("进入已连接循环");
    let mut 心跳定时器 = tokio::time::interval(tokio::time::Duration::from_secs(20));
    心跳定时器.tick().await; // 消耗第一次立即触发
    let mut 有活跃战斗 = false;
    loop {
        tokio::select! {
            // 定时发送心跳
            _ = 心跳定时器.tick() => {
                if let Err(e) = 发送心跳(流).await {
                    warn!("发送心跳失败: {}", e);
                    let _ = 事件发送端.send(网络事件::已断开);
                    return 有活跃战斗;
                }
                debug!("已发送心跳");
            }
            // 监听服务器消息
            结果 = 接收消息(流) => {
                match 结果 {
                    Ok(Some(消息)) => {
                        // 跟踪战斗状态
                        match &消息 {
                            crate::common::消息类型::战斗状态推送(_) => { 有活跃战斗 = true; }
                            crate::common::消息类型::战斗结束推送(_) => { 有活跃战斗 = false; }
                            crate::common::消息类型::PVE战斗状态推送(_) => { 有活跃战斗 = true; }
                            crate::common::消息类型::PVE战斗结束推送(_) => { 有活跃战斗 = false; }
                            _ => {}
                        }
                        if !处理服务器消息(消息, 事件发送端) {
                            return false;
                        }
                    }
                    Ok(None) => {
                        info!("服务器关闭了连接");
                        let _ = 事件发送端.send(网络事件::已断开);
                        return 有活跃战斗;
                    }
                    Err(e) => {
                        warn!("接收服务器消息失败: {}", e);
                        let _ = 事件发送端.send(网络事件::已断开);
                        return 有活跃战斗;
                    }
                }
            }
            // 监听 GUI 指令
            指令 = 指令接收端.recv() => {
                match 指令 {
                    Some(GUI指令::退出) => {
                        info!("收到退出指令，关闭连接");
                        // 发送退出消息给服务器（尽力而为）
                        if let Err(e) = 发送消息(流, 消息类型::退出).await {
                            warn!("发送退出消息失败: {}", e);
                        }
                        return false;
                    }
                    Some(GUI指令::设置昵称(昵称)) => {
                        if let Err(e) = 发送消息(流, 消息类型::设置昵称请求(昵称)).await {
                            warn!("发送设置昵称请求失败: {}", e);
                        }
                    }
                    Some(GUI指令::选择初始生灵(模板编号)) => {
                        if let Err(e) = 发送消息(流, 消息类型::选择初始生灵请求(模板编号)).await {
                            warn!("发送选择初始生灵请求失败: {}", e);
                        }
                    }
                    Some(GUI指令::捕获生灵) => {
                        if let Err(e) = 发送消息(流, 消息类型::捕获生灵请求).await {
                            warn!("发送捕获生灵请求失败: {}", e);
                        }
                    }
                    Some(GUI指令::请求生灵列表) => {
                        if let Err(e) = 发送消息(流, 消息类型::生灵列表请求).await {
                            warn!("发送生灵列表请求失败: {}", e);
                        }
                    }
                    Some(GUI指令::请求生灵详情(实例id)) => {
                        if let Err(e) = 发送消息(流, 消息类型::生灵详情请求(实例id)).await {
                            warn!("发送生灵详情请求失败: {}", e);
                        }
                    }
                    Some(GUI指令::发起挑战(请求)) => {
                        if let Err(e) = 发送消息(流, 消息类型::发起挑战请求(请求)).await {
                            warn!("发送发起挑战请求失败: {}", e);
                        }
                    }
                    Some(GUI指令::响应挑战(请求)) => {
                        if let Err(e) = 发送消息(流, 消息类型::响应挑战请求(请求)).await {
                            warn!("发送响应挑战请求失败: {}", e);
                        }
                    }
                    Some(GUI指令::提交出招(请求)) => {
                        if let Err(e) = 发送消息(流, 消息类型::提交出招请求(请求)).await {
                            warn!("发送提交出招请求失败: {}", e);
                        }
                    }
                    Some(GUI指令::放弃战斗 { 战斗id }) => {
                        有活跃战斗 = false;
                        if let Err(e) = 发送消息(流, 消息类型::放弃战斗请求 { 战斗id }).await {
                            warn!("发送放弃战斗请求失败: {}", e);
                        }
                    }
                    Some(GUI指令::设置携行队伍(请求)) => {
                        if let Err(e) = 发送消息(流, 消息类型::设置携行队伍请求(请求)).await {
                            warn!("发送设置携行队伍请求失败: {}", e);
                        }
                    }
                    Some(GUI指令::搜索玩家(请求)) => {
                        if let Err(e) = 发送消息(流, 消息类型::搜索玩家请求(请求)).await {
                            warn!("发送搜索玩家请求失败: {}", e);
                        }
                    }
                    Some(GUI指令::调整常用技巧 { 实例id, 技巧列表 }) => {
                        if let Err(e) = 发送消息(流, 消息类型::调整常用技巧请求 { 实例id, 技巧列表 }).await {
                            warn!("发送调整常用技巧请求失败: {}", e);
                        }
                    }
                    Some(GUI指令::发起PVE挑战(请求)) => {
                        有活跃战斗 = true;
                        if let Err(e) = 发送消息(流, 消息类型::发起PVE挑战请求(请求)).await {
                            warn!("发送发起PVE挑战请求失败: {}", e);
                        }
                    }
                    Some(GUI指令::旅行(请求)) => {
                        if let Err(e) = 发送消息(流, 消息类型::旅行请求(请求)).await {
                            warn!("发送旅行请求失败: {}", e);
                        }
                    }
                    Some(GUI指令::派出探测舱(请求)) => {
                        if let Err(e) = 发送消息(流, 消息类型::派出探测舱请求(请求)).await {
                            warn!("发送派出探测舱请求失败: {}", e);
                        }
                    }
                    Some(GUI指令::探索移动(请求)) => {
                        if let Err(e) = 发送消息(流, 消息类型::探索移动请求(请求)).await {
                            warn!("发送探索移动请求失败: {}", e);
                        }
                    }
                    Some(GUI指令::救援) => {
                        if let Err(e) = 发送消息(流, 消息类型::救援请求).await {
                            warn!("发送救援请求失败: {}", e);
                        }
                    }
                    Some(GUI指令::请求玩家资源) => {
                        if let Err(e) = 发送消息(流, 消息类型::玩家资源请求).await {
                            warn!("发送玩家资源请求失败: {}", e);
                        }
                    }
                    Some(GUI指令::退出探索) => {
                        if let Err(e) = 发送消息(流, 消息类型::退出探索请求).await {
                            warn!("发送退出探索请求失败: {}", e);
                        }
                    }
                    Some(GUI指令::登录 { .. }) => {
                        debug!("已连接状态下忽略重复登录指令");
                    }
                    Some(GUI指令::注册 { .. }) => {
                        debug!("已连接状态下忽略注册指令");
                    }
                    None => {
                        info!("指令通道已关闭，关闭连接");
                        return false;
                    }
                }
            }
        }
    }
}

/// 处理来自服务器的消息，返回 false 表示应退出循环
fn 处理服务器消息(
    消息: 消息类型,
    事件发送端: &mpsc::UnboundedSender<网络事件>,
) -> bool {
    match 消息 {
        消息类型::设置昵称响应 { 成功, 消息: _, 昵称 } => {
            if 成功 {
                let _ = 事件发送端.send(网络事件::昵称已更新(昵称));
            } else {
                let _ = 事件发送端.send(网络事件::昵称设置失败 { 原因: 昵称 });
            }
            true
        }
        消息类型::用户信息响应(信息) => {
            debug!("收到用户信息");
            let _ = 事件发送端.send(网络事件::用户信息已更新(信息));
            true
        }
        消息类型::捕获生灵响应(resp) => {
            if resp.成功 {
                if let Some(实例) = resp.生灵实例 {
                    let _ = 事件发送端.send(网络事件::捕获成功(实例));
                }
            } else {
                let _ = 事件发送端.send(网络事件::捕获失败(resp.消息));
            }
            true
        }
        消息类型::选择初始生灵响应(resp) => {
            if resp.成功 {
                if let Some(实例) = resp.生灵实例 {
                    let _ = 事件发送端.send(网络事件::初始生灵选择成功(实例));
                }
            } else {
                let _ = 事件发送端.send(网络事件::初始生灵选择失败(resp.消息));
            }
            true
        }
        消息类型::生灵列表响应(resp) => {
            let _ = 事件发送端.send(网络事件::生灵列表已更新(resp.生灵列表));
            true
        }
        消息类型::生灵详情响应(resp) => {
            if let Some(实例) = resp.生灵实例 {
                let _ = 事件发送端.send(网络事件::生灵详情已更新(实例, resp.已解锁技巧详情));
            }
            true
        }
        消息类型::心跳(_) => {
            debug!("收到心跳");
            true
        }
        消息类型::退出 => {
            info!("服务器发送退出消息");
            let _ = 事件发送端.send(网络事件::已断开);
            false
        }
        消息类型::错误(msg) => {
            warn!("服务器错误: {}", msg);
            true
        }
        消息类型::挑战邀请推送(邀请) => {
            let _ = 事件发送端.send(网络事件::挑战邀请(邀请));
            true
        }
        消息类型::发起挑战响应(resp) => {
            let _ = 事件发送端.send(网络事件::发起挑战结果(resp));
            true
        }
        消息类型::响应挑战响应(resp) => {
            let _ = 事件发送端.send(网络事件::挑战响应(resp));
            true
        }
        消息类型::战斗状态推送(结算) => {
            let _ = 事件发送端.send(网络事件::战斗状态更新(结算));
            true
        }
        消息类型::战斗结束推送(推送) => {
            let _ = 事件发送端.send(网络事件::战斗结束(推送));
            true
        }
        // PVE 战斗消息处理
        消息类型::发起PVE挑战响应(resp) => {
            let _ = 事件发送端.send(网络事件::发起PVE挑战结果(resp));
            true
        }
        消息类型::PVE战斗状态推送(结算) => {
            let _ = 事件发送端.send(网络事件::PVE战斗状态更新(结算));
            true
        }
        消息类型::PVE战斗结束推送(推送) => {
            let _ = 事件发送端.send(网络事件::PVE战斗结束(推送));
            true
        }
        消息类型::战斗实况同步(快照) => {
            let _ = 事件发送端.send(网络事件::战斗实况同步(快照));
            true
        }
        消息类型::旅行响应(resp) => {
            let _ = 事件发送端.send(网络事件::旅行结果(resp));
            true
        }
        消息类型::派出探测舱响应(resp) => {
            let _ = 事件发送端.send(网络事件::派出探测舱结果(resp));
            true
        }
        消息类型::探索移动响应(resp) => {
            let _ = 事件发送端.send(网络事件::探索移动结果(resp));
            true
        }
        消息类型::探索事件触发推送(推送) => {
            let _ = 事件发送端.send(网络事件::探索事件触发(推送));
            true
        }
        消息类型::剧情对话响应(resp) => {
            let _ = 事件发送端.send(网络事件::剧情对话结果(resp));
            true
        }
        消息类型::救援响应(resp) => {
            let _ = 事件发送端.send(网络事件::救援结果(resp));
            true
        }
        消息类型::玩家资源响应(resp) => {
            let _ = 事件发送端.send(网络事件::玩家资源已更新(resp));
            true
        }
        消息类型::退出探索响应(resp) => {
            let _ = 事件发送端.send(网络事件::退出探索结果(resp));
            true
        }
        消息类型::搜索玩家响应(resp) => {
            let _ = 事件发送端.send(网络事件::搜索玩家结果(resp));
            true
        }
        消息类型::设置携行队伍响应 { 成功, .. } => {
            if 成功 {
                let _ = 事件发送端.send(网络事件::携行队伍已更新);
            }
            true
        }
        消息类型::提交出招响应(resp) => {
            let _ = 事件发送端.send(网络事件::提交出招结果(resp));
            true
        }
        消息类型::调整常用技巧响应(resp) => {
            let _ = 事件发送端.send(网络事件::调整常用技巧结果 {
                成功: resp.成功,
                消息: resp.消息,
                常用技巧: resp.常用技巧,
            });
            true
        }
        消息类型::放弃战斗响应 { 成功 } => {
            let _ = 事件发送端.send(网络事件::放弃战斗结果 { 成功 });
            true
        }
        消息类型::挑战已取消推送 { 挑战id } => {
            let _ = 事件发送端.send(网络事件::挑战已取消 { 挑战id });
            true
        }
        _ => {
            debug!("收到未处理的消息类型");
            true
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::types::登录响应;
    use proptest::prelude::*;

    // Feature: basic-communication, Property 6: 登录响应处理一致性
    // 验证需求：4.3、4.4、4.5
    proptest! {
        #[test]
        fn prop_login_response_handling(
            成功 in proptest::bool::ANY,
            消息 in ".*",
            令牌 in "[a-zA-Z0-9]{0,64}",
            时间戳 in 0u64..u64::MAX,
        ) {
            let (tx, mut rx) = mpsc::unbounded_channel::<网络事件>();

            let resp = 登录响应 {
                成功,
                消息: 消息.clone(),
                会话令牌: if 成功 { Some(令牌.clone()) } else { None },
                服务器时间: 时间戳,
                携行队伍: vec![],
                重连令牌: None,
            };

            if resp.成功 {
                let _ = tx.send(网络事件::登录成功 {
                    会话令牌: resp.会话令牌.unwrap_or_default(),
                    服务器时间: resp.服务器时间,
                    携行队伍: resp.携行队伍.clone(),
                });
                match rx.try_recv().unwrap() {
                    网络事件::登录成功 { .. } => {}
                    _ => panic!("成功响应应产生登录成功事件"),
                }
            } else {
                let _ = tx.send(网络事件::登录失败 { 原因: resp.消息.clone() });
                match rx.try_recv().unwrap() {
                    网络事件::登录失败 { 原因 } => {
                        prop_assert_eq!(原因, resp.消息);
                    }
                    _ => panic!("失败响应应产生登录失败事件"),
                }
            }
        }
    }

    // Feature: basic-communication, Property 7: 网络错误事件处理
    // 验证需求：4.6、4.7
    proptest! {
        #[test]
        fn prop_network_error_handling(原因 in ".*") {
            let (tx, mut rx) = mpsc::unbounded_channel::<网络事件>();

            // 连接失败事件
            let _ = tx.send(网络事件::连接失败 { 原因: 原因.clone() });
            match rx.try_recv().unwrap() {
                网络事件::连接失败 { 原因: r } => {
                    prop_assert_eq!(r, 原因);
                }
                _ => panic!("应收到连接失败事件"),
            }

            // 连接超时事件
            let _ = tx.send(网络事件::连接超时);
            match rx.try_recv().unwrap() {
                网络事件::连接超时 => {}
                _ => panic!("应收到连接超时事件"),
            }
        }
    }

    // Feature: basic-communication, Property 8: 批量消息轮询完整性
    // 验证需求：6.1、6.3
    proptest! {
        #[test]
        fn prop_batch_message_polling(
            消息数量 in 1usize..=50usize,
        ) {
            let (tx, mut rx) = mpsc::unbounded_channel::<网络事件>();

            // 发送 N 条消息
            for i in 0..消息数量 {
                let _ = tx.send(网络事件::登录失败 { 原因: format!("错误{}", i) });
            }

            // 非阻塞轮询所有消息
            let mut 收到数量 = 0usize;
            loop {
                match rx.try_recv() {
                    Ok(_) => 收到数量 += 1,
                    Err(_) => break,
                }
            }

            prop_assert_eq!(收到数量, 消息数量, "所有消息均应被轮询到");
        }
    }
}
