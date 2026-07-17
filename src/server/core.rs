//! 服务器核心实现

use tokio::net::TcpStream;
use tokio::sync::{broadcast, Semaphore};
use std::sync::Arc;
use tokio::sync::Mutex;
use log::{info, error, warn, debug};
use std::collections::HashMap;
use tokio::time::{self, Duration};
use std::time::{SystemTime, UNIX_EPOCH};
use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use uuid::Uuid;
use dashmap::DashMap;

use crate::common::{
    消息类型,
    登录响应,
    发起PVE挑战响应,
    注册响应,
    用户信息,
    错误类型,
    结果,
};
use crate::common::network;
use crate::server::creature_core::生灵处理器 as 生灵处理器类型;
use crate::server::creature_db::生灵数据缓存;
use crate::server::star_region_db::星域缓存;
use crate::server::battle_core::{战斗处理器, 活跃连接推送句柄};
use crate::server::battle_db::战斗数据库;
use crate::server::exploration_core::探索处理器;  // 新增：导入探索处理器
use crate::common::creature::克制矩阵;

// 服务器配置
#[derive(Clone, Debug)]
pub struct 服务器配置 {
    pub 监听地址: String,
    pub 最大连接数: usize,
    pub 心跳间隔: Duration,
    pub 连接超时: Duration,
}

impl Default for 服务器配置 {
    fn default() -> Self {
        Self {
            监听地址: "127.0.0.1:9060".to_string(),
            最大连接数: 1000,
            心跳间隔: Duration::from_secs(30),
            连接超时: Duration::from_secs(60),
        }
    }
}

// 活跃连接
#[derive(Clone)]
struct 活跃连接 {
    流: Arc<Mutex<TcpStream>>,
    用户信息: 用户信息,
    邮箱: String,
    最后心跳: u64,
    #[allow(dead_code)]
    连接时间: u64,
}

pub struct 服务器核心 {
    配置: 服务器配置,
    活跃连接: Arc<Mutex<HashMap<String, 活跃连接>>>,
    #[allow(dead_code)]
    关闭信号: Arc<Mutex<bool>>,
    连接信号量: Arc<Semaphore>,
    会话表: Arc<Mutex<HashMap<String, String>>>,  // 令牌 → 用户名
    数据库: Arc<crate::server::db::数据库>,
    #[allow(dead_code)]
    星域缓存: Arc<tokio::sync::RwLock<星域缓存>>,
    生灵处理器: Arc<生灵处理器类型>,
    战斗处理器: Arc<战斗处理器>,
    探索处理器: Arc<探索处理器>,  // 新增：探索处理器
}

impl 服务器核心 {
    pub fn 新建(配置: 服务器配置, 数据库: crate::server::db::数据库) -> Self {
        let 数据库_arc = Arc::new(数据库);

        // 检查并初始化生灵数据库（需要读写权限，在只读缓存加载之前完成）
        if let Err(e) = crate::server::creature_db::确保生灵数据库存在("data/生灵.db") {
            log::warn!("初始化生灵数据库失败: {}", e);
        }

        // 加载生灵静态数据缓存
        let 缓存 = match 生灵数据缓存::加载("data/生灵.db") {
            Ok(c) => c,
            Err(e) => {
                log::warn!("加载生灵数据缓存失败，使用空缓存: {}", e);
                生灵数据缓存 {
                    模板表: std::collections::HashMap::new(),
                    技巧表: std::collections::HashMap::new(),
                    作用模板缓存: std::collections::HashMap::new(),
                }
            }
        };
        let 缓存_arc = Arc::new(tokio::sync::RwLock::new(缓存));

        // 加载星域静态数据缓存
        let 星域缓存实例 = match 星域缓存::加载("data/星域.db") {
            Ok(c) => c,
            Err(e) => {
                log::warn!("加载星域数据缓存失败，使用空缓存: {}", e);
                星域缓存 {
                    星域表: std::collections::HashMap::new(),
                    星球表: std::collections::HashMap::new(),
                    大陆表: std::collections::HashMap::new(),
                    格子表: std::collections::HashMap::new(),
                    格子索引: std::collections::HashMap::new(),
                    事件表: std::collections::HashMap::new(),
                    事件链表: std::collections::HashMap::new(),
                    事件链节点表: std::collections::HashMap::new(),
                    剧情节点表: std::collections::HashMap::new(),
                    地形能源消耗表: std::collections::HashMap::new(),
                }
            }
        };
        let 星域缓存_arc = Arc::new(tokio::sync::RwLock::new(星域缓存实例));

        let mut 生灵处理器_实例 = 生灵处理器类型::新建(缓存_arc.clone(), 数据库_arc.clone());

        // 加载克制矩阵
        let 克制矩阵_arc = Arc::new(
            克制矩阵::从文件解析("config/属相.txt").unwrap_or_else(|e| {
                log::warn!("加载克制矩阵失败: {}，使用默认矩阵", e);
                克制矩阵::从字符串解析(&默认克制矩阵字符串()).expect("默认矩阵解析失败")
            })
        );

        let 活跃连接_arc: Arc<Mutex<HashMap<String, 活跃连接>>> = Arc::new(Mutex::new(HashMap::new()));

        // 构建战斗处理器用的连接池（共享同一个 Arc）
        let 战斗连接池: Arc<DashMap<String, 活跃连接推送句柄>> = Arc::new(DashMap::new());

        let 战斗处理器_arc = Arc::new(战斗处理器::新建(
            缓存_arc,
            克制矩阵_arc,
            数据库_arc.clone(),
            战斗连接池.clone(),
        ));

        // 设置战斗状态查询回调，让生灵处理器能检查用户是否在战斗中
        {
            let 战斗处理器_克隆 = 战斗处理器_arc.clone();
            生灵处理器_实例.设置战斗状态查询(Arc::new(move |用户id| {
                战斗处理器_克隆.用户是否在战斗中(用户id)
            }));
        }
        let 生灵处理器_arc = Arc::new(生灵处理器_实例);

        // 新增：初始化探索处理器
        let 探索处理器_arc = Arc::new(探索处理器::新建(
            星域缓存_arc.clone(),
            数据库_arc.clone(),
        ));

        Self {
            配置: 配置.clone(),
            活跃连接: 活跃连接_arc,
            关闭信号: Arc::new(Mutex::new(false)),
            连接信号量: Arc::new(Semaphore::new(配置.最大连接数)),
            会话表: Arc::new(Mutex::new(HashMap::new())),
            数据库: 数据库_arc,
            星域缓存: 星域缓存_arc,
            生灵处理器: 生灵处理器_arc,
            战斗处理器: 战斗处理器_arc,
            探索处理器: 探索处理器_arc,  // 新增：探索处理器
        }
    }

    pub async fn 启动(&self) -> 结果<()> {
        if self.星域缓存.read().await.大陆表.is_empty() {
            return Err(crate::common::types::错误类型::服务器错误(
                "星域数据库未加载，拒绝启动服务器".to_string(),
            ));
        }
        info!("服务器启动中... 监听地址: {}", self.配置.监听地址);

        let 监听器 = network::绑定服务器(&self.配置.监听地址).await?;
        info!("服务器已启动成功");

        let (关闭信号发送器, _) = broadcast::channel::<bool>(16);
        let 关闭信号发送器_克隆 = 关闭信号发送器.clone();

        // 启动心跳检查任务
        let 活跃连接_心跳克隆 = self.活跃连接.clone();
        let 心跳间隔 = self.配置.心跳间隔;
        let 连接超时 = self.配置.连接超时;
        let 心跳任务 = tokio::spawn(async move {
            Self::心跳检查循环(活跃连接_心跳克隆, 心跳间隔, 连接超时).await;
        });

        // 主循环 - 接受新连接
        loop {
            let _许可 = match self.连接信号量.clone().acquire_owned().await {
                Ok(许可) => 许可,
                Err(_) => {
                    error!("无法获取连接许可");
                    break;
                }
            };

            tokio::select! {
                result = 监听器.accept() => {
                    match result {
                        Ok((流, 地址)) => {
                            info!("新连接来自: {}", 地址);

                            let 活跃连接_克隆 = self.活跃连接.clone();
                            let 关闭信号接收器 = 关闭信号发送器.subscribe();
                            let 配置 = self.配置.clone();
                            let 数据库_克隆 = self.数据库.clone();
                            let 会话表_克隆 = self.会话表.clone();
                            let 生灵处理器_克隆 = self.生灵处理器.clone();
                            let 战斗处理器_克隆 = self.战斗处理器.clone();
                            let 探索处理器_克隆 = self.探索处理器.clone();  // 新增：探索处理器克隆

                            tokio::spawn(async move {
                                if let Err(e) = Self::处理连接(流, 活跃连接_克隆, 关闭信号接收器, 配置, 数据库_克隆, 会话表_克隆, 生灵处理器_克隆, 战斗处理器_克隆, 探索处理器_克隆).await {
                                    error!("处理连接失败: {}", e);
                                }
                            });
                        }
                        Err(e) => {
                            error!("接受连接失败: {}", e);
                            drop(_许可);
                        }
                    }
                }
                _ = tokio::signal::ctrl_c() => {
                    info!("收到关闭信号，正在关闭服务器...");
                    let _ = 关闭信号发送器_克隆.send(true);
                    break;
                }
            }
        }

        心跳任务.abort();
        self.等待所有连接关闭().await;
        info!("服务器已关闭");

        Ok(())
    }

    async fn 处理连接(
        mut 流: TcpStream,
        活跃连接池: Arc<Mutex<HashMap<String, 活跃连接>>>,
        关闭信号: broadcast::Receiver<bool>,
        _配置: 服务器配置,
        数据库: Arc<crate::server::db::数据库>,
        会话表: Arc<Mutex<HashMap<String, String>>>,
        生灵处理器: Arc<生灵处理器类型>,
        战斗处理器: Arc<战斗处理器>,
        探索处理器: Arc<探索处理器>,  // 新增：探索处理器
    ) -> 结果<()> {
        let 地址 = 流.peer_addr().map_err(|e| 错误类型::网络错误(e.to_string()))?.to_string();

        match Self::验证登录(&mut 流, 数据库.clone(), 会话表.clone()).await? {
            Some((用户信息, 邮箱)) => {
                let 当前时间 = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_secs();

                info!("用户 id={} 登录成功，时间戳={}", 用户信息.id, 当前时间);

                let 连接键 = 用户信息.id.to_string();

                let 流_arc = Arc::new(Mutex::new(流));
                let 连接 = 活跃连接 {
                    流: 流_arc.clone(),
                    用户信息: 用户信息.clone(),
                    邮箱: 邮箱.clone(),
                    最后心跳: 当前时间,
                    连接时间: 当前时间,
                };

                {
                    let mut 池 = 活跃连接池.lock().await;
                    池.insert(连接键.clone(), 连接);
                }

                // 注册到战斗处理器连接池
                {
                    战斗处理器.获取连接池().insert(连接键.clone(), 活跃连接推送句柄 {
                        流: 流_arc,
                        用户信息: 用户信息.clone(),
                    });
                }

                // 登录成功后，检查是否有待重连的战斗
                战斗处理器.处理玩家重连(用户信息.id).await;

                let 结果 = Self::处理客户端消息(&连接键, 活跃连接池.clone(), 关闭信号, 数据库.clone(), 生灵处理器, 战斗处理器.clone(), 探索处理器.clone()).await;

                {
                    let mut 池 = 活跃连接池.lock().await;
                    池.remove(&连接键);
                    info!("用户 id={} 已断开", 用户信息.id);
                }

                // 从战斗处理器连接池移除
                {
                    战斗处理器.获取连接池().remove(&连接键);
                }

                // 检查是否在战斗中，若在战斗中则标记断线而不立即清理
                let 用户id: u64 = 连接键.parse().unwrap_or(0);
                let 在战斗中 = 战斗处理器.用户是否在战斗中(用户id);
                if 在战斗中 {
                    warn!("用户 id={} 断线，处于战斗中，保留战斗房间", 用户id);
                    战斗处理器.标记玩家断线(用户id).await;
                }

                {
                    let mut 表 = 会话表.lock().await;
                    表.retain(|_, v| v != &邮箱);
                }

                结果            }
            None => {
                info!("客户端 {} 登录/注册完成（无持久连接）", 地址);
                Ok(())
            }
        }
    }

    async fn 验证登录(
        流: &mut TcpStream,
        数据库: Arc<crate::server::db::数据库>,
        会话表: Arc<Mutex<HashMap<String, String>>>,
    ) -> 结果<Option<(用户信息, String)>> {
        let 当前时间 = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();

        match network::接收消息(流).await? {
            Some(消息类型::登录请求(登录信息)) => {
                info!("收到登录请求 - 邮箱: {}, 客户端版本: {}", 登录信息.邮箱, 登录信息.客户端版本);

                let 查询结果 = {
                    let db = &数据库;
                    db.查询用户(&登录信息.邮箱)
                };

                let 记录 = match 查询结果 {
                    Err(e) => {
                        error!("数据库查询失败: {}", e);
                        let 响应 = 登录响应 { 成功: false, 消息: "服务器内部错误".to_string(), 会话令牌: None, 服务器时间: 当前时间, 携行队伍: vec![] };
                        network::发送消息(流, 消息类型::登录响应(响应)).await?;
                        return Ok(None);
                    }
                    Ok(None) => {
                        let 响应 = 登录响应 { 成功: false, 消息: "邮箱或密码错误".to_string(), 会话令牌: None, 服务器时间: 当前时间, 携行队伍: vec![] };
                        network::发送消息(流, 消息类型::登录响应(响应)).await?;
                        return Ok(None);
                    }
                    Ok(Some(记录)) => 记录,
                };

                let 密码正确 = match 验证密码(&登录信息.密码, &记录.密码哈希) {
                    Ok(结果) => 结果,
                    Err(e) => {
                        error!("密码验证失败: {}", e);
                        let 响应 = 登录响应 { 成功: false, 消息: "服务器内部错误".to_string(), 会话令牌: None, 服务器时间: 当前时间, 携行队伍: vec![] };
                        network::发送消息(流, 消息类型::登录响应(响应)).await?;
                        return Ok(None);
                    }
                };

                if !密码正确 {
                    warn!("登录失败，邮箱={}，原因={}", 脱敏邮箱(&登录信息.邮箱), "邮箱或密码错误");
                    let 响应 = 登录响应 { 成功: false, 消息: "邮箱或密码错误".to_string(), 会话令牌: None, 服务器时间: 当前时间, 携行队伍: vec![] };
                    network::发送消息(流, 消息类型::登录响应(响应)).await?;
                    return Ok(None);
                }

                let 新令牌 = Uuid::new_v4().to_string();
                {
                    let mut 表 = 会话表.lock().await;
                    let 邮箱 = &记录.邮箱;
                    表.retain(|_, v| v != 邮箱);
                    表.insert(新令牌.clone(), 记录.邮箱.clone());
                }

                // 登录成功后加载携行队伍
                let 携行队伍列表 = {
                    let db = &数据库;
                    match db.连接().and_then(|conn| 战斗数据库::查询携行队伍(&conn, 记录.id as u64)) {
                        Ok(Some(列表)) => 列表,
                        _ => vec![],
                    }
                };

                let 响应 = 登录响应 { 成功: true, 消息: "登录成功".to_string(), 会话令牌: Some(新令牌), 服务器时间: 当前时间, 携行队伍: 携行队伍列表 };
                network::发送消息(流, 消息类型::登录响应(响应)).await?;

                let 邮箱 = 记录.邮箱.clone();
                let 用户信息 = 用户信息::from(记录);
                Ok(Some((用户信息, 邮箱)))
            }

            Some(消息类型::注册请求(注册信息)) => {
                info!("收到注册请求 - 邮箱: {}", 注册信息.邮箱);

                if !注册信息.邮箱.contains('@') || !注册信息.邮箱.contains('.') {
                    let 响应 = 注册响应 { 成功: false, 消息: "邮箱格式不正确".to_string(), 用户信息: None };
                    network::发送消息(流, 消息类型::注册响应(响应)).await?;
                    return Ok(None);
                }

                let 密码长度 = 注册信息.密码.chars().count();
                if 密码长度 < 6 || 密码长度 > 64 {
                    let 响应 = 注册响应 { 成功: false, 消息: "密码长度必须在 6 到 64 个字符之间".to_string(), 用户信息: None };
                    network::发送消息(流, 消息类型::注册响应(响应)).await?;
                    return Ok(None);
                }

                if 注册信息.密码.chars().any(|c| c == ' ' || c.is_control()) {
                    let 响应 = 注册响应 { 成功: false, 消息: "密码不能包含空格或控制字符".to_string(), 用户信息: None };
                    network::发送消息(流, 消息类型::注册响应(响应)).await?;
                    return Ok(None);
                }

                let 密码哈希 = match 哈希密码(&注册信息.密码) {
                    Ok(h) => h,
                    Err(e) => {
                        error!("密码哈希失败: {}", e);
                        let 响应 = 注册响应 { 成功: false, 消息: "服务器内部错误".to_string(), 用户信息: None };
                        network::发送消息(流, 消息类型::注册响应(响应)).await?;
                        return Ok(None);
                    }
                };

                let 插入结果 = {
                    let db = &数据库;
                    db.插入用户(&注册信息.邮箱, &密码哈希)
                };

                match 插入结果 {
                    Ok(记录) => {
                        let 用户信息 = 用户信息::from(记录);
                        info!("用户 id={} 注册成功", 用户信息.id);
                        let 响应 = 注册响应 { 成功: true, 消息: "注册成功".to_string(), 用户信息: Some(用户信息) };
                        network::发送消息(流, 消息类型::注册响应(响应)).await?;
                        Ok(None)
                    }
                    Err(错误类型::用户名已存在) => {
                        let 响应 = 注册响应 { 成功: false, 消息: "邮箱已被注册".to_string(), 用户信息: None };
                        network::发送消息(流, 消息类型::注册响应(响应)).await?;
                        Ok(None)
                    }
                    Err(e) => {
                        error!("插入用户失败: {}", e);
                        let 响应 = 注册响应 { 成功: false, 消息: "服务器内部错误".to_string(), 用户信息: None };
                        network::发送消息(流, 消息类型::注册响应(响应)).await?;
                        Ok(None)
                    }
                }
            }

            _ => {
                error!("期望登录或注册消息但收到其他类型");
                Ok(None)
            }
        }
    }

    async fn 处理客户端消息(
        连接键: &str,
        活跃连接池: Arc<Mutex<HashMap<String, 活跃连接>>>,
        mut 关闭信号: broadcast::Receiver<bool>,
        数据库: Arc<crate::server::db::数据库>,
        生灵处理器: Arc<生灵处理器类型>,
        战斗处理器: Arc<战斗处理器>,
        探索处理器: Arc<探索处理器>,  // 新增：探索处理器
    ) -> 结果<()> {
        let 用户名 = 连接键.to_string();

        loop {
            tokio::select! {
                结果 = async {
                    let 连接 = {
                        let 池 = 活跃连接池.lock().await;
                        池.get(&用户名).cloned()
                    };
                    if let Some(连接) = 连接 {
                        let mut 流 = 连接.流.lock().await;
                        network::接收消息(&mut *流).await
                    } else {
                        Err(错误类型::连接关闭)
                    }
                } => {
                    match 结果 {
                        Ok(Some(消息类型::心跳(时间戳))) => {
                            let mut 池 = 活跃连接池.lock().await;
                            if let Some(连接) = 池.get_mut(&用户名) {
                                连接.最后心跳 = 时间戳;
                                debug!("收到心跳 from {}, 时间戳: {}", 用户名, 时间戳);
                            }
                        }
                        Ok(Some(消息类型::用户信息请求)) => {
                            let 用户信息 = {
                                let 池 = 活跃连接池.lock().await;
                                池.get(&用户名).map(|c| c.用户信息.clone())
                            };
                            if let Some(用户信息) = 用户信息 {
                                let mut 池 = 活跃连接池.lock().await;
                                if let Some(连接) = 池.get_mut(&用户名) {
                                    let mut 流 = 连接.流.lock().await;
                                    let _ = network::发送消息(&mut *流, 消息类型::用户信息响应(用户信息)).await;
                                }
                            }
                        }
                        Ok(Some(消息类型::设置昵称请求(新昵称))) => {
                            if let Some(错误消息) = 服务端校验昵称(&新昵称) {
                                let 池 = 活跃连接池.lock().await;
                                if let Some(连接) = 池.get(&用户名) {
                                    let mut 流 = 连接.流.lock().await;
                                    let _ = network::发送消息(&mut *流, 消息类型::设置昵称响应 {
                                        成功: false,
                                        消息: 错误消息.to_string(),
                                        昵称: String::new(),
                                    }).await;
                                }
                            } else {
                                let 邮箱 = {
                                    let 池 = 活跃连接池.lock().await;
                                    池.get(&用户名).map(|c| c.邮箱.clone())
                                };
                                if let Some(邮箱) = 邮箱 {
                                    let 更新结果 = {
                                        let db = &数据库;
                                        db.更新昵称(&邮箱, &新昵称)
                                    };
                                    let mut 池 = 活跃连接池.lock().await;
                                    if let Some(连接) = 池.get_mut(&用户名) {
                                        match 更新结果 {
                                            Ok(_) => {
                                                连接.用户信息.昵称 = 新昵称.clone();
                                                let mut 流 = 连接.流.lock().await;
                                                let _ = network::发送消息(&mut *流, 消息类型::设置昵称响应 {
                                                    成功: true,
                                                    消息: "昵称设置成功".to_string(),
                                                    昵称: 新昵称,
                                                }).await;
                                            }
                                            Err(e) => {
                                                error!("更新昵称失败: {}", e);
                                                let mut 流 = 连接.流.lock().await;
                                                let _ = network::发送消息(&mut *流, 消息类型::设置昵称响应 {
                                                    成功: false,
                                                    消息: "服务器内部错误".to_string(),
                                                    昵称: String::new(),
                                                }).await;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        Ok(Some(消息类型::捕获生灵请求)) => {
                            let 用户id: u64 = 用户名.parse().unwrap_or(0);
                            let resp = 生灵处理器.处理捕获请求(用户id).await;
                            let 池 = 活跃连接池.lock().await;
                            if let Some(连接) = 池.get(&用户名) {
                                let mut 流 = 连接.流.lock().await;
                                let _ = network::发送消息(&mut *流, 消息类型::捕获生灵响应(resp)).await;
                            }
                        }
                        Ok(Some(消息类型::战后捕获请求 { 战斗id, 接受 })) => {
                            let 用户id: u64 = 用户名.parse().unwrap_or(0);
                            let resp = 生灵处理器.处理战后捕获请求(用户id, 战斗id, 接受).await;
                            let 池 = 活跃连接池.lock().await;
                            if let Some(连接) = 池.get(&用户名) {
                                let mut 流 = 连接.流.lock().await;
                                let _ = network::发送消息(&mut *流, 消息类型::战后捕获响应(resp)).await;
                            }
                        }
                        Ok(Some(消息类型::选择初始生灵请求(模板编号))) => {
                            let 用户id: u64 = 用户名.parse().unwrap_or(0);
                            let resp = 生灵处理器.处理选择初始生灵(用户id, 模板编号).await;
                            let 池 = 活跃连接池.lock().await;
                            if let Some(连接) = 池.get(&用户名) {
                                let mut 流 = 连接.流.lock().await;
                                let _ = network::发送消息(&mut *流, 消息类型::选择初始生灵响应(resp)).await;
                            }
                        }
                        Ok(Some(消息类型::生灵列表请求)) => {
                            let 用户id: u64 = 用户名.parse().unwrap_or(0);
                            let resp = 生灵处理器.处理列表请求(用户id).await;
                            let 池 = 活跃连接池.lock().await;
                            if let Some(连接) = 池.get(&用户名) {
                                let mut 流 = 连接.流.lock().await;
                                let _ = network::发送消息(&mut *流, 消息类型::生灵列表响应(resp)).await;
                            }
                        }
                        Ok(Some(消息类型::生灵详情请求(实例id))) => {
                            let 用户id: u64 = 用户名.parse().unwrap_or(0);
                            let resp = 生灵处理器.处理详情请求(实例id, 用户id).await;
                            let 池 = 活跃连接池.lock().await;
                            if let Some(连接) = 池.get(&用户名) {
                                let mut 流 = 连接.流.lock().await;
                                let _ = network::发送消息(&mut *流, 消息类型::生灵详情响应(resp)).await;
                            }
                        }
                        Ok(Some(消息类型::退出)) => {
                            info!("用户 {} 请求退出", 用户名);
                            break;
                        }
                        Ok(Some(消息类型::发起挑战请求(请求))) => {
                            let 用户id: u64 = 用户名.parse().unwrap_or(0);
                            let resp = 战斗处理器.处理发起挑战(用户id, 请求).await;
                            let 池 = 活跃连接池.lock().await;
                            if let Some(连接) = 池.get(&用户名) {
                                let mut 流 = 连接.流.lock().await;
                                let _ = network::发送消息(&mut *流, 消息类型::发起挑战响应(resp)).await;
                            }
                        }
                        Ok(Some(消息类型::响应挑战请求(请求))) => {
                            let 用户id: u64 = 用户名.parse().unwrap_or(0);
                            let resp = 战斗处理器.处理响应挑战(用户id, 请求).await;
                            let 池 = 活跃连接池.lock().await;
                            if let Some(连接) = 池.get(&用户名) {
                                let mut 流 = 连接.流.lock().await;
                                let _ = network::发送消息(&mut *流, 消息类型::响应挑战响应(resp)).await;
                            }
                        }
                        Ok(Some(消息类型::提交出招请求(请求))) => {
                            let 用户id: u64 = 用户名.parse().unwrap_or(0);
                            let resp = 战斗处理器.处理提交出招(用户id, 请求).await;
                            let 池 = 活跃连接池.lock().await;
                            if let Some(连接) = 池.get(&用户名) {
                                let mut 流 = 连接.流.lock().await;
                                let _ = network::发送消息(&mut *流, 消息类型::提交出招响应(resp)).await;
                            }
                        }
                        Ok(Some(消息类型::放弃战斗请求 { 战斗id })) => {
                            let 用户id: u64 = 用户名.parse().unwrap_or(0);
                            let 成功 = 战斗处理器.处理放弃战斗(用户id, 战斗id).await;
                            let 池 = 活跃连接池.lock().await;
                            if let Some(连接) = 池.get(&用户名) {
                                let mut 流 = 连接.流.lock().await;
                                let _ = network::发送消息(&mut *流, 消息类型::放弃战斗响应 { 成功 }).await;
                            }
                        }
                        Ok(Some(消息类型::设置携行队伍请求(请求))) => {
                            let 用户id: u64 = 用户名.parse().unwrap_or(0);
                            let (成功, 消息内容) = match 战斗处理器.处理设置携行队伍(用户id, 请求).await {
                                Ok(_) => (true, "携行队伍已更新".to_string()),
                                Err(e) => (false, e.to_string()),
                            };
                            let 池 = 活跃连接池.lock().await;
                            if let Some(连接) = 池.get(&用户名) {
                                let mut 流 = 连接.流.lock().await;
                                let _ = network::发送消息(&mut *流, 消息类型::设置携行队伍响应 { 成功, 消息: 消息内容 }).await;
                            }
                        }
                        Ok(Some(消息类型::搜索玩家请求(请求))) => {
                            let resp = 战斗处理器.处理搜索玩家(请求).await;
                            let 池 = 活跃连接池.lock().await;
                            if let Some(连接) = 池.get(&用户名) {
                                let mut 流 = 连接.流.lock().await;
                                let _ = network::发送消息(&mut *流, 消息类型::搜索玩家响应(resp)).await;
                            }
                        }
                        Ok(Some(消息类型::调整常用技巧请求 { 实例id, 技巧列表 })) => {
                            let 用户id: u64 = 用户名.parse().unwrap_or(0);
                            let resp = 生灵处理器.处理调整常用技巧请求(用户id, 实例id, 技巧列表).await;
                            let 池 = 活跃连接池.lock().await;
                            if let Some(连接) = 池.get(&用户名) {
                                let mut 流 = 连接.流.lock().await;
                                let _ = network::发送消息(&mut *流, 消息类型::调整常用技巧响应(resp)).await;
                            }
                        }
                        // 新增：探索消息处理
                        Ok(Some(消息类型::旅行请求(请求))) => {
                            let 用户id: u64 = 用户名.parse().unwrap_or(0);
                            match 探索处理器.处理旅行请求(用户id, &请求).await {
                                Ok(resp) => {
                                    let 池 = 活跃连接池.lock().await;
                                    if let Some(连接) = 池.get(&用户名) {
                                        let mut 流 = 连接.流.lock().await;
                                        let _ = network::发送消息(&mut *流, 消息类型::旅行响应(resp)).await;
                                    }
                                }
                                Err(e) => {
                                    error!("处理旅行请求失败: {}", e);
                                }
                            }
                        }
                        Ok(Some(消息类型::派出探测舱请求(请求))) => {
                            let 用户id: u64 = 用户名.parse().unwrap_or(0);
                            match 探索处理器.处理派出探测舱请求(用户id, &请求).await {
                                Ok(resp) => {
                                    let 池 = 活跃连接池.lock().await;
                                    if let Some(连接) = 池.get(&用户名) {
                                        let mut 流 = 连接.流.lock().await;
                                        let _ = network::发送消息(&mut *流, 消息类型::派出探测舱响应(resp)).await;
                                    }
                                }
                                Err(e) => {
                                    error!("处理派出探测舱请求失败: {}", e);
                                }
                            }
                        }
                        Ok(Some(消息类型::探索移动请求(请求))) => {
                            let 用户id: u64 = 用户名.parse().unwrap_or(0);
                            match 探索处理器.处理探索移动请求(用户id, &请求).await {
                                Ok(resp) => {
                                    let 移动成功 = resp.成功;
                                    let 触发事件 = resp.触发事件.clone();
                                    let 流句柄 = {
                                        let 池 = 活跃连接池.lock().await;
                                        池.get(&用户名).map(|连接| 连接.流.clone())
                                    };
                                    if let Some(流句柄) = 流句柄 {
                                        let mut 流 = 流句柄.lock().await;
                                        let _ = network::发送消息(&mut *流, 消息类型::探索移动响应(resp)).await;

                                        if 移动成功 {
                                            if let Some(事件推送) = 触发事件 {
                                                let _ = network::发送消息(
                                                    &mut *流,
                                                    消息类型::探索事件触发推送(事件推送.clone())
                                                ).await;

                                                if matches!(事件推送.事件类型, crate::common::types::事件类型::遭遇战) {
                                                    let 参战生灵 = match 数据库.连接().and_then(|conn| 战斗数据库::查询携行队伍(&conn, 用户id)) {
                                                        Ok(Some(列表)) => 列表,
                                                        _ => vec![],
                                                    };

                                                    if let Some(&首发生灵id) = 参战生灵.first() {
                                                        let 难度 = 事件推送
                                                            .事件数据
                                                            .get("难度")
                                                            .and_then(|v| v.as_str())
                                                            .unwrap_or("普通")
                                                            .to_string();

                                                        let 模板编号 = 事件推送.事件数据.get("模板编号")
                                                            .and_then(|v| v.as_integer()).map(|v| v as u32);
                                                        let 成长阶段 = 事件推送.事件数据.get("成长阶段")
                                                            .and_then(|v| v.as_str()).unwrap_or("青");
                                                        let 战斗结果 = match 模板编号 {
                                                            Some(编号) => 战斗处理器.处理发起指定PVE挑战(
                                                                用户id, vec![首发生灵id], 事件推送.位置.大陆id,
                                                                &难度, 编号, 成长阶段).await,
                                                            None => 战斗处理器.处理发起PVE挑战(
                                                                用户id, vec![首发生灵id], 事件推送.位置.大陆id,
                                                                &难度, crate::common::types::战斗规模::一对一).await,
                                                        };
                                                        match 战斗结果
                                                        {
                                                            Ok(战斗id) => {
                                                                let _ = network::发送消息(
                                                                    &mut *流,
                                                                    消息类型::发起PVE挑战响应(发起PVE挑战响应 {
                                                                        成功: true,
                                                                        消息: "遭遇战开始".to_string(),
                                                                        战斗id: Some(战斗id),
                                                                    }),
                                                                )
                                                                .await;
                                                            }
                                                            Err(e) => {
                                                                let _ = network::发送消息(
                                                                    &mut *流,
                                                                    消息类型::发起PVE挑战响应(发起PVE挑战响应 {
                                                                        成功: false,
                                                                        消息: format!("遭遇战触发失败：{}", e),
                                                                        战斗id: None,
                                                                    }),
                                                                )
                                                                .await;
                                                            }
                                                        }
                                                    } else {
                                                        let _ = network::发送消息(
                                                            &mut *流,
                                                            消息类型::发起PVE挑战响应(发起PVE挑战响应 {
                                                                成功: false,
                                                                消息: "携行队伍为空，无法进入遭遇战".to_string(),
                                                                战斗id: None,
                                                            }),
                                                        )
                                                        .await;
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                                Err(e) => {
                                    error!("处理探索移动请求失败: {}", e);
                                }
                            }
                        }
                        Ok(Some(消息类型::探索状态请求)) => {
                            let 用户id: u64 = 用户名.parse().unwrap_or(0);
                            let resp = 探索处理器.处理探索状态请求(用户id).await
                                .unwrap_or_else(|e| crate::common::types::探索状态响应 {
                                    成功: false, 消息: e.to_string(), 探索中: false,
                                    大陆id: None, 大陆名称: None, 宽度: 0, 高度: 0,
                                    当前位置: None, 初始能源: 0.0, 剩余能源: 0.0,
                                    格子列表: vec![], 待捕获战斗id: None, 待捕获模板编号: None,
                                });
                            let 池 = 活跃连接池.lock().await;
                            if let Some(连接) = 池.get(&用户名) {
                                let mut 流 = 连接.流.lock().await;
                                let _ = network::发送消息(&mut *流, 消息类型::探索状态响应(resp)).await;
                            }
                        }
                        Ok(Some(消息类型::剧情对话请求(请求))) => {
                            let 用户id: u64 = 用户名.parse().unwrap_or(0);
                            match 探索处理器.处理剧情对话请求(用户id, &请求).await {
                                Ok(resp) => {
                                    let 池 = 活跃连接池.lock().await;
                                    if let Some(连接) = 池.get(&用户名) {
                                        let mut 流 = 连接.流.lock().await;
                                        let _ = network::发送消息(&mut *流, 消息类型::剧情对话响应(resp)).await;
                                    }
                                }
                                Err(e) => {
                                    error!("处理剧情对话请求失败: {}", e);
                                }
                            }
                        }
                        Ok(Some(消息类型::救援请求)) => {
                            let 用户id: u64 = 用户名.parse().unwrap_or(0);
                            match 探索处理器.处理救援请求(用户id).await {
                                Ok(resp) => {
                                    let 池 = 活跃连接池.lock().await;
                                    if let Some(连接) = 池.get(&用户名) {
                                        let mut 流 = 连接.流.lock().await;
                                        let _ = network::发送消息(&mut *流, 消息类型::救援响应(resp)).await;
                                    }
                                }
                                Err(e) => {
                                    error!("处理救援请求失败: {}", e);
                                }
                            }
                        }
                        Ok(Some(消息类型::玩家资源请求)) => {
                            let 用户id: u64 = 用户名.parse().unwrap_or(0);
                            match 探索处理器.处理玩家资源请求(用户id).await {
                                Ok(resp) => {
                                    let 池 = 活跃连接池.lock().await;
                                    if let Some(连接) = 池.get(&用户名) {
                                        let mut 流 = 连接.流.lock().await;
                                        let _ = network::发送消息(&mut *流, 消息类型::玩家资源响应(resp)).await;
                                    }
                                }
                                Err(e) => {
                                    error!("处理玩家资源请求失败: {}", e);
                                }
                            }
                        }
                        Ok(Some(消息类型::退出探索请求)) => {
                            let 用户id: u64 = 用户名.parse().unwrap_or(0);
                            match 探索处理器.处理退出探索请求(用户id).await {
                                Ok(resp) => {
                                    let 池 = 活跃连接池.lock().await;
                                    if let Some(连接) = 池.get(&用户名) {
                                        let mut 流 = 连接.流.lock().await;
                                        let _ = network::发送消息(&mut *流, 消息类型::退出探索响应(resp)).await;
                                    }
                                }
                                Err(e) => {
                                    error!("处理退出探索请求失败: {}", e);
                                }
                            }
                        }
                        // T-17: PVE 战斗处理
                        Ok(Some(消息类型::发起PVE挑战请求(请求))) => {
                            let 用户id: u64 = 用户名.parse().unwrap_or(0);
                            info!("用户 {} 发起 PVE 挑战，大陆={}，难度={}，规模={:?}",
                                用户id, 请求.大陆id, 请求.难度, 请求.战斗规模);

                            match 战斗处理器.处理发起PVE挑战(
                                用户id,
                                请求.参战生灵.clone(),
                                请求.大陆id,
                                &请求.难度,
                                请求.战斗规模.clone(),
                            ).await {
                                Ok(战斗id) => {
                                    let resp = 发起PVE挑战响应 {
                                        成功: true,
                                        消息: "PVE 战斗开始".to_string(),
                                        战斗id: Some(战斗id),
                                    };
                                    let 池 = 活跃连接池.lock().await;
                                    if let Some(连接) = 池.get(&用户名) {
                                        let mut 流 = 连接.流.lock().await;
                                        let _ = network::发送消息(&mut *流, 消息类型::发起PVE挑战响应(resp)).await;
                                    }
                                }
                                Err(e) => {
                                    let resp = 发起PVE挑战响应 {
                                        成功: false,
                                        消息: e,
                                        战斗id: None,
                                    };
                                    let 池 = 活跃连接池.lock().await;
                                    if let Some(连接) = 池.get(&用户名) {
                                        let mut 流 = 连接.流.lock().await;
                                        let _ = network::发送消息(&mut *流, 消息类型::发起PVE挑战响应(resp)).await;
                                    }
                                }
                            }
                        }
                        Ok(Some(消息)) => {
                            debug!("收到消息 from {}: {:?}", 用户名, 消息);
                        }
                        Ok(None) => {
                            info!("用户 {} 断开连接", 用户名);
                            break;
                        }
                        Err(e) => {
                            let 消息 = e.to_string();
                            if 消息.contains("超时") {
                                debug!("用户 {} 读取超时，断开连接", 用户名);
                            } else {
                                warn!("处理用户 {} 消息时错误: {}", 用户名, e);
                            }
                            break;
                        }
                    }
                }
                _ = 关闭信号.recv() => {
                    info!("服务器关闭，用户 {} 将被断开", 用户名);
                    break;
                }
            }
        }

        Ok(())
    }

    async fn 心跳检查循环(
        活跃连接池: Arc<Mutex<HashMap<String, 活跃连接>>>,
        心跳间隔: Duration,
        连接超时: Duration,
    ) {
        let mut 间隔 = time::interval(心跳间隔);

        loop {
            间隔.tick().await;

            let 当前时间 = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_secs();

            let 超时连接: Vec<String> = {
                let 池 = 活跃连接池.lock().await;
                池.iter()
                    .filter(|(_, 连接)| 当前时间 - 连接.最后心跳 > 连接超时.as_secs())
                    .map(|(用户名, _)| 用户名.clone())
                    .collect()
            };

            for 用户名 in 超时连接 {
                warn!("用户 {} 心跳超时，断开连接", 用户名);
                let mut 池 = 活跃连接池.lock().await;
                池.remove(&用户名);
            }

            let 连接列表: Vec<(String, Arc<Mutex<TcpStream>>)> = {
                let 池 = 活跃连接池.lock().await;
                池.iter()
                    .map(|(用户名, 连接)| (用户名.clone(), 连接.流.clone()))
                    .collect()
            };

            for (用户名, 流) in 连接列表 {
                let mut 流锁定 = 流.lock().await;
                if let Err(e) = network::发送心跳(&mut *流锁定).await {
                    debug!("发送心跳给 {} 失败: {}", 用户名, e);
                }
            }
        }
    }

    async fn 等待所有连接关闭(&self) {
        let mut 尝试次数 = 0;
        while 尝试次数 < 30 {
            let 连接数 = self.活跃连接.lock().await.len();
            if 连接数 == 0 {
                info!("所有客户端已断开");
                return;
            }
            info!("等待 {} 个客户端断开...", 连接数);
            time::sleep(Duration::from_secs(1)).await;
            尝试次数 += 1;
        }
        warn!("等待客户端断开超时");
    }

    pub async fn 创建会话(&self, 用户名: &str) -> String {
        let 新令牌 = Uuid::new_v4().to_string();
        let mut 表 = self.会话表.lock().await;
        表.retain(|_, v| v != 用户名);
        表.insert(新令牌.clone(), 用户名.to_string());
        新令牌
    }

    pub async fn 销毁会话_by_用户名(&self, 用户名: &str) {
        let mut 表 = self.会话表.lock().await;
        表.retain(|_, v| v != 用户名);
    }

    pub async fn 查询会话(&self, 令牌: &str) -> Option<String> {
        let 表 = self.会话表.lock().await;
        表.get(令牌).cloned()
    }
}

fn 默认克制矩阵字符串() -> String {
    // 生成全1.0的默认矩阵
    let 属相名 = ["水","木","火","土","金","气","雷","冰","蛊","岩","毒","斗"];
    let mut s = String::new();
    s.push('\t');
    s.push_str(&属相名.join("\t"));
    s.push('\n');
    for &行名 in &属相名 {
        s.push_str(行名);
        for _ in 0..12 { s.push_str("\t1"); }
        s.push('\n');
    }
    s
}

fn 服务端校验昵称(昵称: &str) -> Option<&'static str> {
    let 字符列表: Vec<char> = 昵称.chars().collect();
    let 长度 = 字符列表.len();
    if 长度 < 1 || 长度 > 20 {
        return Some("昵称长度必须在 1 到 20 个字符之间");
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

fn 哈希密码(明文: &str) -> 结果<String> {
    let 盐 = SaltString::generate(argon2::password_hash::rand_core::OsRng);
    let argon2 = Argon2::default();
    argon2
        .hash_password(明文.as_bytes(), &盐)
        .map(|h| h.to_string())
        .map_err(|e| 错误类型::哈希错误(e.to_string()))
}

fn 脱敏邮箱(邮箱: &str) -> String {
    if let Some(at_pos) = 邮箱.find('@') {
        let 前缀首字符 = 邮箱.chars().next().unwrap_or('?');
        let 域名 = &邮箱[at_pos..];
        format!("{}***{}", 前缀首字符, 域名)
    } else {
        "***".to_string()
    }
}

fn 验证密码(明文: &str, 哈希: &str) -> 结果<bool> {
    let 解析哈希 = PasswordHash::new(哈希)
        .map_err(|e| 错误类型::哈希错误(e.to_string()))?;
    Ok(Argon2::default()
        .verify_password(明文.as_bytes(), &解析哈希)
        .is_ok())
}

#[allow(dead_code)]
fn 校验用户名(s: &str) -> bool {
    let 字符列表: Vec<char> = s.chars().collect();
    let 长度 = 字符列表.len();

    if 长度 < 3 || 长度 > 20 {
        return false;
    }

    let 是合法首末字符 = |c: char| -> bool {
        c.is_ascii_alphanumeric() || ('\u{4E00}'..='\u{9FFF}').contains(&c)
    };

    let 是合法中间字符 = |c: char| -> bool {
        是合法首末字符(c) || c == '_' || c == '-' || c == ' '
    };

    if !是合法首末字符(字符列表[0]) { return false; }
    if !是合法首末字符(字符列表[长度 - 1]) { return false; }
    for &c in &字符列表[1..长度 - 1] {
        if !是合法中间字符(c) { return false; }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 测试哈希密码格式() {
        let 哈希 = 哈希密码("password123").unwrap();
        assert!(哈希.starts_with("$argon2id$"), "PHC 字符串应以 $argon2id$ 开头");
    }

    #[test]
    fn 测试验证密码正确() {
        let 明文 = "my_secret_pw";
        let 哈希 = 哈希密码(明文).unwrap();
        assert!(验证密码(明文, &哈希).unwrap());
    }

    #[test]
    fn 测试验证密码错误() {
        let 哈希 = 哈希密码("correct_pw").unwrap();
        assert!(!验证密码("wrong_pw", &哈希).unwrap());
    }

    #[test]
    fn 测试校验用户名合法() {
        assert!(校验用户名("abc"));
        assert!(校验用户名("用户名"));
        assert!(校验用户名("user_123"));
        assert!(校验用户名("a_b-c d"));
        assert!(校验用户名("中文用户名"));
    }

    #[test]
    fn 测试校验用户名非法() {
        assert!(!校验用户名("ab"));
        assert!(!校验用户名("_abc"));
        assert!(!校验用户名("abc_"));
        assert!(!校验用户名("-abc"));
        assert!(!校验用户名("abc-"));
        assert!(!校验用户名(" abc"));
        assert!(!校验用户名("abc "));
        assert!(!校验用户名("abc!def"));
        assert!(!校验用户名("a'b"));
    }
}
