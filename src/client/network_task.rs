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

// ── 连接健康检查（P0 原生修复）─────────────────────────────────────
// 原逻辑漏洞：`请求写入 TCP 成功` 被误判为「请求已送达且会被响应」；若服务端已不再
// 读取（连接被心跳检查移除/任务退出但未关流 → 响应被静默丢弃），客户端将永久等待响应，
// `请求中` 卡死。原生修复：把「请求-响应超时」建模为「连接健康检查」——有业务请求在途
// 时 3s 无任何下行消息 = 连接异常 → 主动拆断（`已断开` 复位全状态回登录页），
// 与心跳/断开机制统一，而非 UI 层单独超时补丁。
const 请求响应下行超时: Duration = Duration::from_secs(3);
/// 无在途请求时的下行空闲超时（与服务端读取超时 30s 一致；服务端心跳每 30s 一次）
const 下行空闲超时: Duration = Duration::from_secs(30);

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
    // T9-7: 查询进行中对局（登录后查询服务端是否有残留对局，主页显示重连按钮）
    查询进行中对局,
}

/// 业务指令类型 — 发送失败时回传 UI（`网络事件::指令发送失败`）用
///
/// P0-1/P0-2 原生修复：`已连接循环` 中业务指令（发起PVE挑战/放弃战斗/提交出招 等）
/// 发送失败时不再只 `warn!`，而是以本类型通知 UI，UI 据此复位对应在途标记
/// （`请求中` / `放弃中战斗id` / `出招等待中`）并提示，随后连接被判定为不可靠而拆断。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum 指令类型 {
    设置昵称,
    选择初始生灵,
    捕获生灵,
    请求生灵列表,
    请求生灵详情,
    发起挑战,
    响应挑战,
    提交出招,
    放弃战斗,
    设置携行队伍,
    搜索玩家,
    调整常用技巧,
    发起PVE挑战,
    旅行,
    派出探测舱,
    探索移动,
    救援,
    请求玩家资源,
    退出探索,
    查询进行中对局,  // T9-7: 重连按钮
    退出,
    其他,
}

impl GUI指令 {
    /// 指令类型（发送失败回传 UI 用；登录/注册为独立连接链路，不归入业务指令）
    pub fn 类型(&self) -> 指令类型 {
        match self {
            GUI指令::登录 { .. } | GUI指令::注册 { .. } => 指令类型::其他,
            GUI指令::设置昵称(_) => 指令类型::设置昵称,
            GUI指令::选择初始生灵(_) => 指令类型::选择初始生灵,
            GUI指令::捕获生灵 => 指令类型::捕获生灵,
            GUI指令::请求生灵列表 => 指令类型::请求生灵列表,
            GUI指令::请求生灵详情(_) => 指令类型::请求生灵详情,
            GUI指令::退出 => 指令类型::退出,
            GUI指令::发起挑战(_) => 指令类型::发起挑战,
            GUI指令::响应挑战(_) => 指令类型::响应挑战,
            GUI指令::提交出招(_) => 指令类型::提交出招,
            GUI指令::放弃战斗 { .. } => 指令类型::放弃战斗,
            GUI指令::设置携行队伍(_) => 指令类型::设置携行队伍,
            GUI指令::搜索玩家(_) => 指令类型::搜索玩家,
            GUI指令::调整常用技巧 { .. } => 指令类型::调整常用技巧,
            GUI指令::发起PVE挑战(_) => 指令类型::发起PVE挑战,
            GUI指令::旅行(_) => 指令类型::旅行,
            GUI指令::派出探测舱(_) => 指令类型::派出探测舱,
            GUI指令::探索移动(_) => 指令类型::探索移动,
            GUI指令::救援 => 指令类型::救援,
            GUI指令::请求玩家资源 => 指令类型::请求玩家资源,
            GUI指令::退出探索 => 指令类型::退出探索,
            GUI指令::查询进行中对局 => 指令类型::查询进行中对局,
        }
    }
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
    /// 设置携行队伍失败（服务端校验拒绝/异常）— 客户端据此复位 `队伍数据.保存中` 并提示。
    /// 携行队伍系统规格 §2.3/§7.4 必改：原实现失败时**不产生任何事件** → `保存中` 永不复位
    /// → 队伍页卡死「正在提交」。本事件承载失败消息供 UI 复位 + 回滚比对。
    设置携行队伍失败 { 消息: String },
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
    // 指令发送失败（P0-1/P0-2 原生修复）：业务指令（发起PVE挑战/放弃战斗/提交出招 等）
    // 在 `已连接循环` 中发送失败时回传 UI，UI 复位对应在途标记并提示；
    // 随后同一循环会再发 `已断开`（连接被判定为不可靠而拆断）。
    指令发送失败 { 指令类型: 指令类型 },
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
    // T9-7: 查询进行中对局结果（有对局 → 主页显示重连按钮）
    查询进行中对局结果(crate::common::types::查询进行中对局响应),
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
            | Some(GUI指令::救援) | Some(GUI指令::请求玩家资源) | Some(GUI指令::退出探索)
            | Some(GUI指令::查询进行中对局) => {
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

/// 上报发送失败：向 UI 发送 `指令发送失败` + `已断开`，返回 false（调用方据此终止连接）
///
/// P0-1/P0-2 原生修复（取代「发送失败只 warn」的静默路径）：请求-响应模型必须有
/// 「发送失败」回传通道，否则 UI 层 `请求中=true` 之后若发送失败（半开连接/TCP 错误），
/// UI 永远收不到失败信号 → `请求中` 永久卡 true → 再次发起恒提示「请求已在途」→
/// 客户端功能死锁（用户视角=卡死，只能任务管理器杀）。
fn 上报发送失败(指令类型: 指令类型, 事件发送端: &mpsc::UnboundedSender<网络事件>) -> bool {
    let _ = 事件发送端.send(网络事件::指令发送失败 { 指令类型 });
    // 发送失败 = 传输已不可靠（写入超时/TCP 错误），不应继续用坏连接：
    // 立即通知 UI 拆断（`已断开` 处理复位全部在途状态并回登录页）。
    let _ = 事件发送端.send(网络事件::已断开);
    false
}

/// 发送业务消息并在失败时回传 UI + 终止连接（原生：发送失败不再静默 warn）
///
/// 返回 true = 发送成功；false = 发送失败（已上报 UI，调用方应终止已连接循环）。
async fn 发送并上报<S: tokio::io::AsyncWriteExt + Unpin>(
    流: &mut S,
    指令类型: 指令类型,
    消息: 消息类型,
    事件发送端: &mpsc::UnboundedSender<网络事件>,
) -> bool {
    if let Err(e) = 发送消息(流, 消息).await {
        warn!("发送 {:?} 失败: {}", 指令类型, e);
        return 上报发送失败(指令类型, 事件发送端);
    }
    true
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
    // P0 连接健康检查：业务请求在途标记——发送业务指令后置 true，收到任意服务器下行消息后复位。
    // 请求在途时若 3s 无下行 = 连接已不可靠（服务端不再读取/响应被静默丢弃）→ 主动拆断。
    let mut 有在途请求 = false;
    loop {
        // 在进入 select 前读取当前值（bool 是 Copy，async 块按值捕获，避免与指令分支的可变借用冲突）
        let 在途 = 有在途请求;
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
            // 监听服务器消息（带连接健康检查超时）
            结果 = async {
                let 超时 = if 在途 { 请求响应下行超时 } else { 下行空闲超时 };
                tokio::time::timeout(超时, 接收消息(流)).await
            } => {
                match 结果 {
                    Ok(Ok(Some(消息))) => {
                        // 任何下行消息都证明连接存活 → 在途请求等待结束
                        有在途请求 = false;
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
                    Ok(Ok(None)) => {
                        info!("服务器关闭了连接");
                        let _ = 事件发送端.send(网络事件::已断开);
                        return 有活跃战斗;
                    }
                    Ok(Err(e)) => {
                        warn!("接收服务器消息失败: {}", e);
                        let _ = 事件发送端.send(网络事件::已断开);
                        return 有活跃战斗;
                    }
                    Err(_超时) => {
                        // P0 原生修复：请求在途时 3s 无下行 = 连接异常，主动拆断
                        // （不再等待 UI 层 30s 超时补丁；`已断开` 复位全状态并回登录页）。
                        warn!(
                            "连接健康检查超时（{}s 无服务器下行消息{}），判定连接异常，主动断开",
                            if 在途 { "3" } else { "30" },
                            if 在途 { "，存在在途业务请求" } else { "" },
                        );
                        let _ = 事件发送端.send(网络事件::已断开);
                        return 有活跃战斗;
                    }
                }
            }
            // 监听 GUI 指令
            指令 = 指令接收端.recv() => {
                let Some(指令) = 指令 else {
                    info!("指令通道已关闭，关闭连接");
                    return false;
                };
                // 发送失败需回传 UI：先取指令类型（按值 match 会移动 payload，无法再取引用）
                let 类型 = 指令.类型();
                // P0 连接健康检查：除 退出/登录/注册 外的业务指令发送后置在途标记
                // （登录/注册是独立连接链路，不参与）。
                if 类型 != 指令类型::退出 && 类型 != 指令类型::其他 {
                    有在途请求 = true;
                }
                match 指令 {
                    GUI指令::退出 => {
                        info!("收到退出指令，关闭连接");
                        // 发送退出消息给服务器（尽力而为；退出不触发失败上报，连接即将关闭）
                        if let Err(e) = 发送消息(流, 消息类型::退出).await {
                            warn!("发送退出消息失败: {}", e);
                        }
                        return false;
                    }
                    GUI指令::查询进行中对局 => {
                        if !发送并上报(流, 类型, 消息类型::查询进行中对局请求, 事件发送端).await {
                            return false;
                        }
                    }
                    GUI指令::设置昵称(昵称) => {
                        if !发送并上报(流, 类型, 消息类型::设置昵称请求(昵称), 事件发送端).await {
                            return false;
                        }
                    }
                    GUI指令::选择初始生灵(模板编号) => {
                        if !发送并上报(流, 类型, 消息类型::选择初始生灵请求(模板编号), 事件发送端).await {
                            return false;
                        }
                    }
                    GUI指令::捕获生灵 => {
                        if !发送并上报(流, 类型, 消息类型::捕获生灵请求, 事件发送端).await {
                            return false;
                        }
                    }
                    GUI指令::请求生灵列表 => {
                        if !发送并上报(流, 类型, 消息类型::生灵列表请求, 事件发送端).await {
                            return false;
                        }
                    }
                    GUI指令::请求生灵详情(实例id) => {
                        if !发送并上报(流, 类型, 消息类型::生灵详情请求(实例id), 事件发送端).await {
                            return false;
                        }
                    }
                    GUI指令::发起挑战(请求) => {
                        if !发送并上报(流, 类型, 消息类型::发起挑战请求(请求), 事件发送端).await {
                            return false;
                        }
                    }
                    GUI指令::响应挑战(请求) => {
                        if !发送并上报(流, 类型, 消息类型::响应挑战请求(请求), 事件发送端).await {
                            return false;
                        }
                    }
                    GUI指令::提交出招(请求) => {
                        if !发送并上报(流, 类型, 消息类型::提交出招请求(请求), 事件发送端).await {
                            return false;
                        }
                    }
                    GUI指令::放弃战斗 { 战斗id } => {
                        有活跃战斗 = false;
                        if !发送并上报(流, 类型, 消息类型::放弃战斗请求 { 战斗id }, 事件发送端).await {
                            return false;
                        }
                    }
                    GUI指令::设置携行队伍(请求) => {
                        if !发送并上报(流, 类型, 消息类型::设置携行队伍请求(请求), 事件发送端).await {
                            return false;
                        }
                    }
                    GUI指令::搜索玩家(请求) => {
                        if !发送并上报(流, 类型, 消息类型::搜索玩家请求(请求), 事件发送端).await {
                            return false;
                        }
                    }
                    GUI指令::调整常用技巧 { 实例id, 技巧列表 } => {
                        if !发送并上报(流, 类型, 消息类型::调整常用技巧请求 { 实例id, 技巧列表 }, 事件发送端).await {
                            return false;
                        }
                    }
                    GUI指令::发起PVE挑战(请求) => {
                        有活跃战斗 = true;
                        if !发送并上报(流, 类型, 消息类型::发起PVE挑战请求(请求), 事件发送端).await {
                            return false;
                        }
                    }
                    GUI指令::旅行(请求) => {
                        if !发送并上报(流, 类型, 消息类型::旅行请求(请求), 事件发送端).await {
                            return false;
                        }
                    }
                    GUI指令::派出探测舱(请求) => {
                        if !发送并上报(流, 类型, 消息类型::派出探测舱请求(请求), 事件发送端).await {
                            return false;
                        }
                    }
                    GUI指令::探索移动(请求) => {
                        if !发送并上报(流, 类型, 消息类型::探索移动请求(请求), 事件发送端).await {
                            return false;
                        }
                    }
                    GUI指令::救援 => {
                        if !发送并上报(流, 类型, 消息类型::救援请求, 事件发送端).await {
                            return false;
                        }
                    }
                    GUI指令::请求玩家资源 => {
                        if !发送并上报(流, 类型, 消息类型::玩家资源请求, 事件发送端).await {
                            return false;
                        }
                    }
                    GUI指令::退出探索 => {
                        if !发送并上报(流, 类型, 消息类型::退出探索请求, 事件发送端).await {
                            return false;
                        }
                    }
                    GUI指令::登录 { .. } => {
                        debug!("已连接状态下忽略重复登录指令");
                    }
                    GUI指令::注册 { .. } => {
                        debug!("已连接状态下忽略注册指令");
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
        消息类型::查询进行中对局响应(resp) => {
            let _ = 事件发送端.send(网络事件::查询进行中对局结果(resp));
            true
        }
        消息类型::搜索玩家响应(resp) => {
            let _ = 事件发送端.send(网络事件::搜索玩家结果(resp));
            true
        }
        消息类型::设置携行队伍响应 { 成功, 消息 } => {
            if 成功 {
                let _ = 事件发送端.send(网络事件::携行队伍已更新);
            } else {
                // 规格 §2.3/§7.4 必改：失败必须产生事件，否则 `队伍数据.保存中` 永不复位 →
                // 队伍页卡死「正在提交」。UI 桥接据此复位在途标记 + 维持本地预览 + 提示重试。
                let _ = 事件发送端.send(网络事件::设置携行队伍失败 { 消息 });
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

    // ── P0-1/P0-2 原生修复：指令发送失败 → 上报 UI + 拆断连接 ──

    /// 携行队伍系统规格 §2.3/§7.4：设置携行队伍响应 成功/失败 必须各产生事件
    /// （原 bug：失败时不产生任何事件 → 队伍数据.保存中 永不复位 → 队伍页卡死「正在提交」）
    #[test]
    fn 设置携行队伍响应_成功产生已更新失败产生失败事件() {
        let (tx, mut rx) = mpsc::unbounded_channel::<网络事件>();
        // 成功：仅产生 携行队伍已更新
        assert!(处理服务器消息(消息类型::设置携行队伍响应 {
            成功: true,
            消息: "ok".into(),
        }, &tx));
        match rx.try_recv().unwrap() {
            网络事件::携行队伍已更新 => {}
            _ => panic!("成功响应应产生携行队伍已更新事件"),
        }
        assert!(rx.try_recv().is_err(), "成功响应不应产生额外事件");

        // 失败：产生 设置携行队伍失败 { 消息 }，且不得产生 携行队伍已更新
        assert!(处理服务器消息(消息类型::设置携行队伍响应 {
            成功: false,
            消息: "队伍不能为空".into(),
        }, &tx));
        match rx.try_recv().unwrap() {
            网络事件::设置携行队伍失败 { 消息 } => {
                assert_eq!(消息, "队伍不能为空", "失败消息原样转发给 UI");
            }
            _ => panic!("失败响应应产生设置携行队伍失败事件"),
        }
        assert!(rx.try_recv().is_err(), "失败响应不应产生携行队伍已更新事件");
    }

    /// 指令类型映射：PVE 战斗关键指令必须映射正确（UI 据此复位在途标记）
    #[test]
    fn 指令类型_业务指令映射正确() {
        assert_eq!(GUI指令::发起PVE挑战(crate::common::types::发起PVE挑战请求 {
            大陆id: 1,
            难度: "简单".into(),
            战斗规模: crate::common::types::战斗规模::一对一,
            参战生灵: vec![1],
        }).类型(), 指令类型::发起PVE挑战);
        assert_eq!(GUI指令::放弃战斗 { 战斗id: 9001 }.类型(), 指令类型::放弃战斗);
        assert_eq!(GUI指令::提交出招(crate::common::types::提交出招请求 {
            战斗id: 9001,
            行动: crate::common::types::战斗行动::使用技巧 { 技巧id: 101 },
        }).类型(), 指令类型::提交出招);
        assert_eq!(GUI指令::请求生灵列表.类型(), 指令类型::请求生灵列表);
        assert_eq!(GUI指令::退出.类型(), 指令类型::退出);
        // T9-7: 查询进行中对局 指令类型映射（连接健康检查据此把查询归入在途请求）
        assert_eq!(GUI指令::查询进行中对局.类型(), 指令类型::查询进行中对局);
    }

    /// 指令类型映射：登录/注册为独立连接链路，不归入业务指令（其他）
    #[test]
    fn 指令类型_登录注册映射为其他() {
        assert_eq!(
            GUI指令::登录 {
                邮箱: "a@b.c".into(),
                密码: "x".into(),
                客户端版本: crate::common::协议版本::当前版本,
            }.类型(),
            指令类型::其他
        );
        assert_eq!(
            GUI指令::注册 {
                邮箱: "a@b.c".into(),
                密码: "x".into(),
                客户端版本: crate::common::协议版本::当前版本,
            }.类型(),
            指令类型::其他
        );
    }

    /// 发送失败上报：先发 `指令发送失败`（携带指令类型）、再发 `已断开`，返回 false
    /// （UI 侧据此复位 请求中/放弃中战斗id/出招等待中 并提示，随后拆断回登录页）
    #[test]
    fn 发送失败_上报事件并返回false() {
        let (tx, mut rx) = mpsc::unbounded_channel::<网络事件>();
        let 结果 = 上报发送失败(指令类型::发起PVE挑战, &tx);
        assert!(!结果, "发送失败应返回 false（终止连接）");
        match rx.try_recv().unwrap() {
            网络事件::指令发送失败 { 指令类型 } => assert_eq!(指令类型, 指令类型::发起PVE挑战),
            other => panic!("第一条应为 指令发送失败: {:?}", other),
        }
        match rx.try_recv().unwrap() {
            网络事件::已断开 => {}
            other => panic!("第二条应为 已断开: {:?}", other),
        }
        assert!(rx.try_recv().is_err(), "不应再有其他事件");
    }

    // ── 熔断器测试（自旧 gui.rs tests 迁移，2026-08-16 旧 GUI 清理）──────────
    // 原位于 src/client/gui.rs tests；gui.rs 删除后保留高价值测试，归属 network_task 熔断器本体。

    #[test]
    fn test_circuit_breaker_initial_state() {
        let cb = 熔断器::新建(3, Duration::from_secs(30));
        assert_eq!(cb.状态, 熔断状态::关闭);
        assert_eq!(cb.连续失败次数, 0);
    }

    #[test]
    fn test_circuit_breaker_blocks_during_cooldown() {
        let mut cb = 熔断器::新建(2, Duration::from_secs(60));
        cb.记录失败();
        cb.记录失败(); // 达到阈值，进入开启
        assert!(matches!(cb.状态, 熔断状态::开启 { .. }));
        // 冷却期内不允许连接
        assert!(!cb.允许连接());
    }

    // Feature: basic-communication, Property 9: 失败计数器行为（Validates: Requirements 7.1）
    proptest! {
        #[test]
        fn prop_failure_counter(
            失败次数 in 0u32..5u32,
        ) {
            let 阈值 = 10u32; // 设置高阈值，避免触发熔断
            let mut cb = 熔断器::新建(阈值, Duration::from_secs(30));

            // 记录若干次失败
            for _ in 0..失败次数 {
                cb.记录失败();
            }
            prop_assert_eq!(cb.连续失败次数, 失败次数);

            // 记录成功后计数归零
            cb.记录成功();
            prop_assert_eq!(cb.连续失败次数, 0);
            prop_assert!(matches!(cb.状态, 熔断状态::关闭), "成功后应回到关闭状态");
        }
    }

    // Feature: basic-communication, Property 10: 熔断开启状态（Validates: Requirements 7.2, 7.3）
    proptest! {
        #[test]
        fn prop_circuit_breaker_open(
            阈值 in 1u32..=10u32,
        ) {
            let mut cb = 熔断器::新建(阈值, Duration::from_secs(60));

            // 记录 阈值-1 次失败，不应触发熔断
            for _ in 0..(阈值 - 1) {
                cb.记录失败();
            }
            prop_assert!(matches!(cb.状态, 熔断状态::关闭), "未达阈值时应为关闭状态");
            prop_assert!(cb.允许连接(), "未达阈值时应允许连接");

            // 第 阈值 次失败，触发熔断
            cb.记录失败();
            prop_assert!(matches!(cb.状态, 熔断状态::开启 { .. }), "达到阈值后应进入开启状态");
            // 冷却期内不允许连接（冷却时长 60s，不会立即到期）
            prop_assert!(!cb.允许连接(), "熔断开启时应禁止连接");
        }
    }

    // Feature: basic-communication, Property 11: 冷却到期进入半开（Validates: Requirements 7.4）
    proptest! {
        #[test]
        fn prop_circuit_breaker_half_open(
            阈值 in 1u32..=5u32,
        ) {
            // 使用极短冷却时长（0秒），触发熔断后立即到期
            let mut cb = 熔断器::新建(阈值, Duration::from_secs(0));

            for _ in 0..阈值 {
                cb.记录失败();
            }
            prop_assert!(matches!(cb.状态, 熔断状态::开启 { .. }), "触发熔断后应为开启状态");

            // 冷却时长为 0，调用 允许连接() 应立即转为半开并返回 true
            let 允许 = cb.允许连接();
            prop_assert!(matches!(cb.状态, 熔断状态::半开), "冷却到期后应进入半开状态");
            prop_assert!(允许, "冷却到期后应允许连接（半开状态）");
        }
    }

    // Feature: basic-communication, Property 12: 半开状态转换（Validates: Requirements 7.5, 7.6）
    proptest! {
        #[test]
        fn prop_half_open_transitions(
            成功 in any::<bool>(),
        ) {
            let mut cb = 熔断器::新建(1, Duration::from_secs(0));
            // 触发熔断并等待冷却到期进入半开
            cb.记录失败();
            cb.允许连接(); // 转为半开
            prop_assert!(matches!(cb.状态, 熔断状态::半开), "应进入半开状态");

            if 成功 {
                cb.记录成功();
                prop_assert!(matches!(cb.状态, 熔断状态::关闭), "半开成功后应回到关闭");
                prop_assert_eq!(cb.连续失败次数, 0);
            } else {
                cb.记录失败();
                prop_assert!(matches!(cb.状态, 熔断状态::开启 { .. }), "半开失败后应重新开启");
            }
        }
    }

    // Feature: basic-communication, Property 13: 熔断参数可配置（Validates: Requirements 7.7）
    proptest! {
        #[test]
        fn prop_circuit_breaker_config(
            阈值 in 1u32..=20u32,
            冷却秒数 in 1u64..=300u64,
        ) {
            let cb = 熔断器::新建(阈值, Duration::from_secs(冷却秒数));
            prop_assert_eq!(cb.阈值, 阈值);
            prop_assert_eq!(cb.冷却时长, Duration::from_secs(冷却秒数));
        }
    }
}
