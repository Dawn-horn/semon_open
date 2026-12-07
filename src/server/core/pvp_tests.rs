//! 两个协议客户端经过生产认证、消息分发与房间结算；所有可写数据均使用独立内存库。
use super::*;
use crate::common::pvp::*;
use crate::common::types::{发起挑战请求, 响应挑战请求, 战斗规模, 成长阶段, 生灵模板, 技巧解锁条目, 成长速度, 属相, 技巧类型, 登录信息, 重连请求, 协议版本};

struct 对局环境 {
    服务端: Arc<服务器核心>,
    用户: [u64; 2],
    生灵: [u64; 2],
    攻法: u32,
    客户端ip: std::net::Ipv4Addr,
}

impl 对局环境 {
    fn 新建() -> Self {
        let 数据库 = Arc::new(crate::server::db::数据库::内存数据库().unwrap());
        let 哈希 = 哈希密码("pvp-test-password").unwrap();
        let 用户 = ["pvp-one@example.test", "pvp-two@example.test"].map(|邮箱| 数据库.插入用户(邮箱, &哈希).unwrap().id as u64);
        // 静态技能池只读。模板和养成数据都在本夹具内生成，不读取星域数据。
        let mut 缓存 = 生灵数据缓存::加载("data/生灵.db").unwrap();
        let 攻法 = 缓存.技巧表.values()
            .filter(|s| s.类型 == 技巧类型::攻法物理 && s.攻击性 > 0 && s.怒气消耗 <= 35 && s.作用.效果列表.is_empty())
            .min_by_key(|s| (s.怒气消耗, s.id)).expect("现役技能池应有低耗攻法").id;
        缓存.模板表 = HashMap::from([((1, 成长阶段::幼, "基础".into()), 生灵模板 {
            编号: 1, 形态: "基础".into(), 名称: "切磋测试生灵".into(), 属相: 属相::普,
            成长阶段: 成长阶段::幼, 成长度: 10, 成长速度: 成长速度::迅速,
            群类_物理: 50, 群类_能量: 50, 群类_物甲: 50, 群类_能抗: 50, 群类_敏捷: 50, 群类_生存: 500,
            技巧列表: vec![技巧解锁条目 { 技巧id: 攻法, 解锁成长度: 1 }], 常用技巧: vec![攻法],
        })]);
        let 生灵 = 用户.map(|u| 数据库.插入生灵(u, 1).unwrap().实例id);
        {
            let conn = 数据库.连接().unwrap();
            for i in 0..2 {
                conn.execute("UPDATE 生灵 SET 成长阶段 = '幼', 成长度 = 10 WHERE id = ?1", [生灵[i] as i64]).unwrap();
                战斗数据库::更新携行队伍(&conn, 用户[i], &[生灵[i]]).unwrap();
            }
        }
        let 缓存 = Arc::new(tokio::sync::RwLock::new(缓存));
        let 战斗 = Arc::new(战斗处理器::新建(缓存.clone(), Arc::new(克制矩阵::新建()), 数据库.clone(), Arc::new(DashMap::new())));
        let mut 生灵处理 = 生灵处理器类型::新建(缓存, 数据库.clone());
        let 战斗查询 = 战斗.clone();
        生灵处理.设置战斗状态查询(Arc::new(move |u| 战斗查询.用户是否在战斗中(u)));
        let 配置 = 服务器配置::default();
        let 服务端 = Arc::new(服务器核心 {
            连接信号量: Arc::new(Semaphore::new(配置.最大连接数)), 配置,
            活跃连接: Arc::new(Mutex::new(HashMap::new())), 会话表: Arc::new(Mutex::new(HashMap::new())),
            生灵处理器: Arc::new(生灵处理), 战斗处理器: 战斗,
            探索处理器: Arc::new(探索处理器::新建(Arc::new(tokio::sync::RwLock::new(星域缓存::空缓存())), 数据库.clone())),
            数据库,
        });
        // 每个夹具有自己的回环来源 IP，避免并行测试耗用同一个生产限流桶。
        static 下个地址: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(11);
        let 客户端ip = std::net::Ipv4Addr::new(127, 0, 0, 下个地址.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
        Self { 服务端, 用户, 生灵, 攻法, 客户端ip }
    }

    fn 数据快照(&self) -> Vec<(String, Vec<Vec<String>>)> {
        let conn = self.服务端.数据库.连接().unwrap();
        let mut stmt = conn.prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name").unwrap();
        let names = stmt.query_map([], |r| r.get::<_, String>(0)).unwrap().collect::<Result<Vec<_>, _>>().unwrap();
        names.into_iter().map(|name| {
            let sql = format!("SELECT * FROM \"{}\" ORDER BY rowid", name.replace('"', "\"\""));
            let mut stmt = conn.prepare(&sql).unwrap();
            let count = stmt.column_count();
            let rows = stmt.query_map([], |r| {
                Ok((0..count).map(|i| format!("{:?}", r.get_ref(i).unwrap())).collect::<Vec<_>>())
            }).unwrap().collect::<Result<Vec<_>, _>>().unwrap();
            (name, rows)
        }).collect()
    }

    async fn 开战(&self, a: &mut 协议客户端, b: &mut 协议客户端) -> u64 {
        a.发送(消息类型::发起挑战请求(发起挑战请求 {
            目标用户id: Some(self.用户[1]), 目标昵称: None, 战斗规模: 战斗规模::一对一, 参战生灵: vec![self.生灵[0]],
        })).await;
        let 消息类型::发起挑战响应(issued) = a.接收匹配(|m| matches!(m, 消息类型::发起挑战响应(_))).await else { unreachable!() };
        assert!(issued.成功, "{}", issued.消息);
        let invitation = issued.挑战id.unwrap();
        b.接收匹配(|m| matches!(m, 消息类型::挑战邀请推送(i) if i.挑战id == invitation)).await;
        // 发起人冒充响应者不能消费邀请。
        a.发送(消息类型::响应挑战请求(响应挑战请求 { 挑战id: invitation, 接受: true, 参战生灵: Some(vec![self.生灵[0]]) })).await;
        let 消息类型::响应挑战响应(stolen) = a.接收匹配(|m| matches!(m, 消息类型::响应挑战响应(_))).await else { unreachable!() };
        assert!(!stolen.成功);
        b.发送(消息类型::响应挑战请求(响应挑战请求 { 挑战id: invitation, 接受: true, 参战生灵: Some(vec![self.生灵[1]]) })).await;
        let 消息类型::响应挑战响应(accepted) = b.接收匹配(|m| matches!(m, 消息类型::响应挑战响应(_))).await else { unreachable!() };
        assert!(accepted.成功, "{}", accepted.消息);
        a.接收匹配(|m| matches!(m, 消息类型::Pvp状态推送(s) if s.回合 == 1 && s.结果.is_none())).await;
        let id = a.最新.as_ref().unwrap().战斗id;
        let snapshots = [a.最新.as_ref().unwrap(), b.最新.as_ref().unwrap()];
        assert_eq!(snapshots[0].战斗id, snapshots[1].战斗id);
        assert_eq!(snapshots[0].己方位置, 0); assert_eq!(snapshots[1].己方位置, 1);
        assert_eq!(snapshots[0].生灵.each_ref().map(|s| s.当前怒气值), [35; 2]);
        id
    }
}

struct 协议客户端 {
    流: 传输流,
    任务: tokio::task::JoinHandle<结果<()>>,
    令牌: String,
    最新: Option<Pvp快照>,
}

impl 协议客户端 {
    async fn 连接(server: &Arc<服务器核心>, source: std::net::Ipv4Addr) -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let socket = tokio::net::TcpSocket::new_v4().unwrap();
        socket.bind((source, 0).into()).unwrap();
        let client = socket.connect(listener.local_addr().unwrap()).await.unwrap();
        let (socket, _) = listener.accept().await.unwrap();
        let server = server.clone();
        let 任务 = tokio::spawn(async move { server.接受流(传输流::明文(socket)).await });
        Self { 流: 传输流::明文(client), 任务, 令牌: String::new(), 最新: None }
    }

    async fn 登录(server: &Arc<服务器核心>, side: usize, source: std::net::Ipv4Addr) -> Self {
        let mut client = Self::连接(server, source).await;
        let 邮箱 = if side == 0 { "pvp-one@example.test" } else { "pvp-two@example.test" };
        network::发送消息(&mut client.流, 消息类型::登录请求(登录信息 {
            邮箱: 邮箱.into(), 密码: "pvp-test-password".into(), 客户端版本: 协议版本::当前版本,
        })).await.unwrap();
        let 消息类型::登录响应(response) = client.接收匹配(|m| matches!(m, 消息类型::登录响应(_))).await else { unreachable!() };
        assert!(response.成功, "{}", response.消息);
        client.令牌 = response.会话令牌.unwrap();
        assert_eq!(response.重连令牌.as_ref(), Some(&client.令牌));
        client.接收匹配(|m| matches!(m, 消息类型::用户信息响应(_))).await;
        client
    }

    async fn 发送(&mut self, message: 消息类型) {
        network::发送消息(&mut self.流, 消息类型::凭证请求 { 会话令牌: self.令牌.clone(), 内层: Box::new(message) }).await.unwrap();
    }

    async fn 接收匹配(&mut self, predicate: impl Fn(&消息类型) -> bool) -> 消息类型 {
        tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                let message = network::接收消息(&mut self.流).await.unwrap().expect("服务端不能提前关闭连接");
                if let 消息类型::Pvp状态推送(s) = &message { self.最新 = Some(s.clone()); }
                if predicate(&message) { return message; }
            }
        }).await.expect("协议响应或状态快照必须按时到达")
    }

    async fn 提交(&mut self, request: Pvp行动请求) -> Pvp行动响应 {
        self.发送(消息类型::Pvp行动请求(request.clone())).await;
        let 消息类型::Pvp行动响应(response) = self.接收匹配(|m| matches!(m, 消息类型::Pvp行动响应(r) if r.请求id == request.请求id)).await else { unreachable!() };
        response
    }

    async fn 断开(self) {
        drop(self.流);
        tokio::time::timeout(Duration::from_secs(10), self.任务).await.unwrap().unwrap().unwrap();
    }
}

#[tokio::test]
async fn pvp_双客户端真实协议_断线恢复认输连续挑战与局外不变() {
    let fixture = 对局环境::新建();
    let baseline = fixture.数据快照();
    let mut a = 协议客户端::登录(&fixture.服务端, 0, fixture.客户端ip).await;
    let mut b = 协议客户端::登录(&fixture.服务端, 1, fixture.客户端ip).await;
    for game in 0..4 {
        let id = fixture.开战(&mut a, &mut b).await;
        let request = Pvp行动请求 { 战斗id: id, 回合: 1, 请求id: 100 + game, 行动: Pvp行动::技巧(fixture.攻法) };
        assert!(a.提交(request.clone()).await.成功);
        if game == 0 {
            let token = a.令牌.clone();
            a.断开().await;
            b.接收匹配(|m| matches!(m, 消息类型::Pvp状态推送(s) if s.战斗id == id && s.阶段 == Pvp阶段::等待重连)).await;
            let pause = b.最新.as_ref().unwrap().选招剩余毫秒;
            a = 协议客户端::连接(&fixture.服务端, fixture.客户端ip).await;
            a.令牌 = token.clone();
            network::发送消息(&mut a.流, 消息类型::重连请求(重连请求 { 用户id: fixture.用户[0], 重连令牌: token })).await.unwrap();
            let 消息类型::重连响应(response) = a.接收匹配(|m| matches!(m, 消息类型::重连响应(_))).await else { unreachable!() };
            assert!(response.成功, "连接已彻底清理后仍能重连：{}", response.消息);
            a.接收匹配(|m| matches!(m, 消息类型::Pvp状态推送(s) if s.战斗id == id && s.阶段 == Pvp阶段::选招)).await;
            let restored = a.最新.as_ref().unwrap();
            assert!(restored.已提交[0]);
            assert!(restored.选招剩余毫秒 <= pause && pause - restored.选招剩余毫秒 < 1000);
            assert!(a.提交(request.clone()).await.成功, "重连后重复提交幂等");
        }
        assert!(b.提交(Pvp行动请求 { 战斗id: id, 回合: 1, 请求id: 200 + game, 行动: Pvp行动::调息 }).await.成功);
        a.接收匹配(|m| matches!(m, 消息类型::Pvp状态推送(s) if s.战斗id == id && (s.回合 > 1 || s.结果.is_some()))).await;
        assert_eq!(a.最新.as_ref().unwrap().回合, b.最新.as_ref().unwrap().回合);
        assert_eq!(serde_json::to_value(&a.最新.as_ref().unwrap().生灵).unwrap(), serde_json::to_value(&b.最新.as_ref().unwrap().生灵).unwrap());
        assert!(a.提交(request).await.成功);
        assert!(!a.提交(Pvp行动请求 { 战斗id: id, 回合: 1, 请求id: 999, 行动: Pvp行动::调息 }).await.成功, "旧回合新请求不能执行");
        if game < 3 {
            b.发送(消息类型::放弃战斗请求 { 战斗id: id }).await;
            b.接收匹配(|m| matches!(m, 消息类型::放弃战斗响应 { 成功: true })).await;
            if a.最新.as_ref().unwrap().结果.is_none() {
                a.接收匹配(|m| matches!(m, 消息类型::Pvp状态推送(s) if s.战斗id == id && s.结果.is_some())).await;
            }
        } else {
            // 最后一场使用现役攻法打到自然胜负，另一方调息，校验回合推进和最终双端一致。
            while a.最新.as_ref().unwrap().结果.is_none() {
                let snapshot = a.最新.as_ref().unwrap();
                let turn = snapshot.回合;
                let action = if snapshot.技能.iter().any(|s| s.技巧.id == fixture.攻法 && s.不可用原因.is_none()) {
                    Pvp行动::技巧(fixture.攻法)
                } else { Pvp行动::调息 };
                assert!(a.提交(Pvp行动请求 { 战斗id: id, 回合: turn, 请求id: 1000 + u64::from(turn), 行动: action }).await.成功);
                assert!(b.提交(Pvp行动请求 { 战斗id: id, 回合: turn, 请求id: 2000 + u64::from(turn), 行动: Pvp行动::调息 }).await.成功);
                a.接收匹配(|m| matches!(m, 消息类型::Pvp状态推送(s) if s.战斗id == id && (s.回合 > turn || s.结果.is_some()))).await;
            }
            assert_eq!(a.最新.as_ref().unwrap().结果.as_ref().unwrap().原因, "生灵力竭");
        }
        assert_eq!(a.最新.as_ref().unwrap().结果.as_ref().unwrap().胜者, Some(fixture.用户[0]));
        assert_eq!(serde_json::to_value(&a.最新.as_ref().unwrap().生灵).unwrap(), serde_json::to_value(&b.最新.as_ref().unwrap().生灵).unwrap());
        assert!(!fixture.服务端.战斗处理器.用户是否在战斗中(fixture.用户[0]));
        assert!(!fixture.服务端.战斗处理器.用户是否在战斗中(fixture.用户[1]));
    }
    assert_eq!(fixture.数据快照(), baseline, "全部数据库表逐行比较：PvP 不改变养成、资源、伤势和孵化数据");
    a.断开().await; b.断开().await;
}

#[tokio::test]
async fn pvp_并发接受同一邀请只建一间房() {
    let fixture = 对局环境::新建();
    let a = 协议客户端::登录(&fixture.服务端, 0, fixture.客户端ip).await;
    let b = 协议客户端::登录(&fixture.服务端, 1, fixture.客户端ip).await;
    let h = &fixture.服务端.战斗处理器;
    let issued = h.处理发起挑战(fixture.用户[0], 发起挑战请求 {
        目标用户id: Some(fixture.用户[1]), 目标昵称: None, 战斗规模: 战斗规模::一对一, 参战生灵: vec![fixture.生灵[0]],
    }).await;
    let req = 响应挑战请求 { 挑战id: issued.挑战id.unwrap(), 接受: true, 参战生灵: Some(vec![fixture.生灵[1]]) };
    let (first, second) = tokio::join!(h.处理响应挑战(fixture.用户[1], req.clone()), h.处理响应挑战(fixture.用户[1], req));
    assert_ne!(first.成功, second.成功, "同一邀请只允许一次成功消费");
    let query_a = h.查询进行中对局(fixture.用户[0]);
    let query_b = h.查询进行中对局(fixture.用户[1]);
    assert_eq!(query_a.战斗id, query_b.战斗id);
    assert!(query_a.有对局 && query_b.有对局);
    assert!(h.处理放弃战斗(fixture.用户[0], query_a.战斗id.unwrap()).await);
    a.断开().await; b.断开().await;
}

#[tokio::test]
async fn pvp_真实重连认证拒绝越权过期和已吊销凭据() {
    let fixture = 对局环境::新建();
    let a = 协议客户端::登录(&fixture.服务端, 0, fixture.客户端ip).await;
    let token = a.令牌.clone();
    a.断开().await;
    for case in 0..3 {
        if case > 0 {
            let mut table = fixture.服务端.会话表.lock().await;
            let entry = table.get_mut(&token).unwrap();
            if case == 1 { entry.签发时刻秒 = 当前时间戳() - 会话令牌有效期秒; }
            else { entry.已吊销 = true; }
        }
        let mut client = 协议客户端::连接(&fixture.服务端, fixture.客户端ip).await;
        network::发送消息(&mut client.流, 消息类型::重连请求(重连请求 {
            用户id: fixture.用户[if case == 0 { 1 } else { 0 }], 重连令牌: token.clone(),
        })).await.unwrap();
        let 消息类型::重连响应(response) = client.接收匹配(|m| matches!(m, 消息类型::重连响应(_))).await else { unreachable!() };
        assert!(!response.成功);
        client.断开().await;
        if case == 1 {
            // 校验会惰性删除过期凭据；重新装一条有效条目用于吊销对照。
            fixture.服务端.会话表.lock().await.insert(token.clone(), 会话条目 {
                用户id: fixture.用户[0], 邮箱: "pvp-one@example.test".into(), 签发时刻秒: 当前时间戳(), 已吊销: false,
            });
        }
    }
}
