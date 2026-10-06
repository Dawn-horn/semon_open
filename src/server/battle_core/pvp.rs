//! 单生灵 PvP 生命周期。大厅锁保护邀请消费、建房与结束；网络 IO 在解锁后执行。
use super::*;
use crate::common::pvp::*;
use crate::common::消息类型;
use rand::{SeedableRng, rngs::StdRng};

#[derive(Default)]
pub(super) struct Pvp大厅 {
    邀请: HashMap<u64, 挑战上下文>,
    房间: HashMap<u64, Pvp房间>,
    最近结果: HashMap<u64, (Instant, Pvp快照)>,
    最近提交: HashMap<(u64, u64, u64), (Instant, u32, Pvp行动, Pvp行动响应)>,
}

struct Pvp房间 {
    id: u64,
    用户: [u64; 2],
    昵称: [String; 2],
    生灵: [战斗生灵快照; 2],
    技能: [Vec<技巧>; 2],
    回合: u32,
    版本: u64,
    行动: [Option<Pvp行动>; 2],
    请求: HashMap<(usize, u64), (u32, Pvp行动, Pvp行动响应)>,
    超时次数: [u32; 2],
    断线: [bool; 2],
    断线累计: [Duration; 2],
    剩余: Duration,
    上次计时: Instant,
    日志: Vec<String>,
    结果: Option<Pvp结果>,
    随机: StdRng,
}

impl Pvp房间 {
    fn 新建(id: u64, 用户: [u64; 2], 昵称: [String; 2], 生灵: [战斗生灵快照; 2], 技能: [Vec<技巧>; 2], now: Instant, seed: u64) -> Self {
        let mut room = Self { id, 用户, 昵称, 生灵, 技能, 回合: 0, 版本: 0,
            行动: [None, None], 请求: HashMap::new(), 超时次数: [0; 2],
            断线: [false; 2], 断线累计: [Duration::ZERO; 2], 剩余: Duration::ZERO,
            上次计时: now, 日志: vec!["切磋开始：不影响局外成长与伤势".into()], 结果: None,
            随机: StdRng::seed_from_u64(seed) };
        room.开始回合();
        room
    }

    fn 开始回合(&mut self) {
        self.回合 += 1;
        self.版本 += 1;
        self.行动 = [None, None];
        self.剩余 = Duration::from_secs(选招秒数);
        for s in &mut self.生灵 { s.当前怒气值 = s.当前怒气值.saturating_add(回合回怒).min(怒气上限); }
        self.记录(format!("第 {} 回合：双方回怒 +{}", self.回合, 回合回怒));
    }

    fn 记录(&mut self, message: String) {
        self.日志.push(message);
        if self.日志.len() > 200 { self.日志.remove(0); }
    }

    fn 结束(&mut self, winner: Option<u64>, reason: &str) {
        if self.结果.is_none() {
            self.版本 += 1;
            self.结果 = Some(Pvp结果 { 胜者: winner, 原因: reason.into() });
            self.记录(format!("对局结束：{reason}"));
        }
    }

    fn 计时(&mut self, now: Instant) {
        let now = now.max(self.上次计时);
        let elapsed = now.saturating_duration_since(self.上次计时);
        self.上次计时 = now;
        if self.结果.is_some() { return; }
        if self.断线.iter().any(|x| *x) {
            // 按最先耗尽的时点结束，不能因清扫间隔把先后耗尽误判为同时耗尽。
            let first_expiry = (0..2).filter(|&i| self.断线[i])
                .map(|i| Duration::from_secs(断线宽限秒数).saturating_sub(self.断线累计[i]))
                .min().unwrap();
            let charged = elapsed.min(first_expiry);
            for i in 0..2 { if self.断线[i] { self.断线累计[i] += charged; } }
            let expired = self.断线累计.map(|d| d >= Duration::from_secs(断线宽限秒数));
            match expired {
                [true, true] => self.结束(None, "双方断线超时"),
                [true, false] => self.结束(Some(self.用户[1]), "对手断线超时"),
                [false, true] => self.结束(Some(self.用户[0]), "对手断线超时"),
                _ => {}
            }
        } else {
            self.剩余 = self.剩余.saturating_sub(elapsed);
            if self.剩余.is_zero() {
                for i in 0..2 {
                    if self.行动[i].is_none() {
                        self.超时次数[i] += 1;
                        self.行动[i] = Some(Pvp行动::调息);
                        self.记录(format!("{} 选招超时，自动调息（连续 {} 次）", self.昵称[i], self.超时次数[i]));
                    }
                }
                match self.超时次数.map(|n| n >= 3) {
                    [true, true] => self.结束(None, "双方连续三次未行动"),
                    [true, false] => self.结束(Some(self.用户[1]), "对手连续三次未行动"),
                    [false, true] => self.结束(Some(self.用户[0]), "对手连续三次未行动"),
                    _ => {}
                }
            }
        }
    }

    fn 不可用(&self, side: usize, skill: &技巧) -> Option<String> {
        if self.结果.is_some() { Some("对局已结束".into()) }
        else if self.断线.iter().any(|x| *x) { Some("等待重连".into()) }
        else if self.行动[side].is_some() { Some("本回合已提交".into()) }
        else if skill.类型 == 技巧类型::必杀 && self.生灵[side].已使用必杀技 { Some("本场必杀已使用".into()) }
        else if self.生灵[side].当前怒气值 < 技巧消耗(skill) { Some("怒气不足".into()) }
        else { None }
    }

    fn 快照(&self, side: usize) -> Pvp快照 {
        Pvp快照 { 战斗id: self.id, 战斗类型: 战斗类型::PVP, 版本: self.版本, 回合: self.回合,
            己方位置: side, 用户: self.用户, 昵称: self.昵称.clone(), 生灵: self.生灵.clone(),
            阶段: if self.结果.is_some() { Pvp阶段::已结束 } else if self.断线.iter().any(|x| *x) { Pvp阶段::等待重连 } else { Pvp阶段::选招 },
            已提交: self.行动.each_ref().map(|a| a.is_some()), 已断线: self.断线,
            断线剩余秒数: self.断线累计.map(|d| Duration::from_secs(断线宽限秒数).saturating_sub(d).as_secs()),
            选招剩余毫秒: self.剩余.as_millis() as u64,
            截止时间: if self.断线.iter().any(|x| *x) || self.结果.is_some() { None } else { Some(chrono::Utc::now().timestamp_millis() + self.剩余.as_millis() as i64) },
            技能: self.技能[side].iter().map(|s| Pvp技能选项 { 技巧: s.clone(), 不可用原因: self.不可用(side, s) }).collect(),
            日志: self.日志.clone(), 结果: self.结果.clone() }
    }

    fn 提交(&mut self, side: usize, req: &Pvp行动请求) -> Pvp行动响应 {
        if let Some((turn, action, response)) = self.请求.get(&(side, req.请求id)) {
            if *turn == req.回合 && *action == req.行动 { return response.clone(); }
            return Pvp行动响应 { 战斗id: req.战斗id, 回合: req.回合, 请求id: req.请求id, 成功: false, 消息: "请求 ID 已用于其他行动".into() };
        }
        let reason = if self.结果.is_some() { Some("对局已结束".into()) }
            else if req.回合 != self.回合 { Some("回合已变更，请按最新状态选招".into()) }
            else if self.断线.iter().any(|x| *x) { Some("等待玩家重连".into()) }
            else if self.行动[side].is_some() { Some("本回合已锁定行动".into()) }
            else { match &req.行动 {
                Pvp行动::调息 => None,
                Pvp行动::技巧(id) => match self.技能[side].iter().find(|s| s.id == *id) {
                    Some(s) => self.不可用(side, s), None => Some("技巧未装配或不存在".into()) }
            }};
        let response = Pvp行动响应 { 战斗id: req.战斗id, 回合: req.回合, 请求id: req.请求id,
            成功: reason.is_none(), 消息: reason.unwrap_or_else(|| "行动已锁定".into()) };
        if response.成功 {
            self.行动[side] = Some(req.行动.clone());
            self.超时次数[side] = 0;
            self.版本 += 1;
            self.请求.insert((side, req.请求id), (req.回合, req.行动.clone(), response.clone()));
        }
        response
    }
}

impl 战斗处理器 {
    async fn pvp参战(&self, user: u64, ids: &[u64]) -> Result<(战斗生灵快照, Vec<技巧>), String> {
        校验参战列表(&战斗规模::一对一, ids)?;
        let stage = {
            let conn = self.数据库.连接().map_err(|_| "读取生灵失败")?;
            let team = 战斗数据库::查询携行队伍(&conn, user).map_err(|_| "读取队伍失败")?.unwrap_or_default();
            if !team.contains(&ids[0]) { return Err("请选择携行队伍中的生灵".into()); }
            let instance = crate::server::creature_db::生灵实例数据库::查询生灵详情(&conn, ids[0], user)
                .map_err(|_| "读取生灵失败")?.ok_or("请选择自己的生灵")?;
            if matches!(instance.成长阶段, 成长阶段::蛋) { return Err("蛋不能参战".into()); }
            instance.成长阶段
        };
        let mut creatures = self.构建参战快照列表(user, ids).await;
        let mut creature = creatures.pop().ok_or("生灵模板缺失")?;
        let cache = self.生灵缓存.read().await;
        let mut skills = Vec::new();
        for id in &creature.常用技巧 {
            if skills.iter().any(|s: &技巧| s.id == *id) { continue; }
            if let Some(skill) = cache.查询技巧(*id) {
                if skill.类型 != 技巧类型::必杀 || matches!(stage, 成长阶段::熟 | 成长阶段::巅) { skills.push(skill.clone()); }
            }
            if skills.len() == 4 { break; }
        }
        if skills.is_empty() { return Err("该生灵没有有效技能，请先配置常用技巧".into()); }
        creature.常用技巧 = skills.iter().map(|s| s.id).collect();
        creature.当前生命值 = creature.最大生命值;
        creature.当前怒气值 = 初始怒气;
        creature.损伤值表.clear(); creature.重症状态表.clear();
        creature.临时属性修正 = 临时属性修正 { 物甲减少: 0, 能抗减少: 0, 敏捷减少: 0 };
        Ok((creature, skills))
    }

    pub(super) async fn pvp发起(&self, user: u64, req: 发起挑战请求) -> 发起挑战响应 {
        let fail = |s: &str| 发起挑战响应 { 成功: false, 消息: s.into(), 挑战id: None };
        let _entry = self.入场锁.lock().await;
        if !matches!(req.战斗规模, 战斗规模::一对一) { return fail("首版 PvP 仅开放单生灵 1v1"); }
        let target = req.目标用户id.or_else(|| self.活跃连接池.iter().find(|c| Some(&c.用户信息.昵称) == req.目标昵称.as_ref()).map(|c| c.用户信息.id));
        let Some(target) = target else { return fail("目标用户不在线"); };
        if target == user { return fail("不能挑战自己"); }
        for id in [user, target] {
            if !self.活跃连接池.contains_key(&id.to_string()) { return fail("玩家不在线"); }
            if self.用户是否在战斗中(id) { return fail("玩家已在战斗中"); }
        }
        if let Err(e) = self.pvp参战(user, &req.参战生灵).await { return fail(&e); }
        let mut lobby = self.pvp大厅.lock().await;
        if lobby.邀请.values().any(|i| i.发起方用户id == user) { return fail("已有待处理邀请，请先取消或等待响应"); }
        let id = loop { let n = rand::random::<u64>() >> 1; if n > 0 && !lobby.邀请.contains_key(&n) { break n; } };
        lobby.邀请.insert(id, 挑战上下文 { 挑战id: id, 发起方用户id: user, 被挑战方用户id: target,
            战斗规模: 战斗规模::一对一, 发起方参战生灵: req.参战生灵.clone(), 创建时间: Instant::now() });
        drop(lobby); drop(_entry);
        let name = self.活跃连接池.get(&user.to_string()).map(|c| c.用户信息.昵称.clone()).unwrap_or_default();
        self.推送消息给用户(target, 消息类型::挑战邀请推送(挑战邀请信息 { 挑战id: id, 发起方用户id: user, 发起方昵称: name,
            战斗规模: 战斗规模::一对一, 发起方参战生灵: req.参战生灵 })).await;
        发起挑战响应 { 成功: true, 消息: "邀请已发送，有效期 30 秒".into(), 挑战id: Some(id) }
    }

    pub(super) async fn pvp响应(&self, user: u64, req: 响应挑战请求) -> 响应挑战响应 {
        let fail = |s: &str| 响应挑战响应 { 成功: false, 接受: false, 消息: s.into() };
        let _entry = self.入场锁.lock().await;
        let mut lobby = self.pvp大厅.lock().await;
        let Some(invite) = lobby.邀请.get(&req.挑战id) else { return fail("邀请不存在或已过期"); };
        if invite.被挑战方用户id != user { return fail("无权响应此挑战"); }
        if invite.创建时间.elapsed() >= Duration::from_secs(邀请秒数) { return fail("邀请已过期"); }
        let host = invite.发起方用户id;
        if !req.接受 {
            lobby.邀请.remove(&req.挑战id); drop(lobby); drop(_entry);
            self.推送消息给用户(host, 消息类型::响应挑战响应(响应挑战响应 { 成功: true, 接受: false, 消息: "对手拒绝了挑战".into() })).await;
            return 响应挑战响应 { 成功: true, 接受: false, 消息: "已拒绝挑战".into() };
        }
        for id in [host, user] {
            if self.用户是否在战斗中(id) { return fail("玩家已进入其他对局"); }
            if !self.活跃连接池.contains_key(&id.to_string()) { return fail("玩家已离线"); }
        }
        let (a, sa) = match self.pvp参战(host, &invite.发起方参战生灵).await { Ok(v) => v, Err(e) => return fail(&e) };
        let (b, sb) = match self.pvp参战(user, req.参战生灵.as_deref().unwrap_or(&[])).await { Ok(v) => v, Err(e) => return fail(&e) };
        // DB 等待期间连接可能断开；提交建房前再检查。
        if [host, user].iter().any(|id| !self.活跃连接池.contains_key(&id.to_string())) { return fail("玩家已离线"); }
        let id = loop { let n = rand::random::<u64>() >> 1; if n > 0 && !lobby.房间.contains_key(&n) && !self.活跃战斗.contains_key(&n) { break n; } };
        let names = [host, user].map(|id| self.活跃连接池.get(&id.to_string()).map(|c| c.用户信息.昵称.clone()).unwrap_or_default());
        let room = Pvp房间::新建(id, [host, user], names, [a, b], [sa, sb], Instant::now(), rand::random());
        let mut messages = vec![(host, 消息类型::Pvp状态推送(room.快照(0))), (user, 消息类型::Pvp状态推送(room.快照(1)))];
        lobby.邀请.remove(&req.挑战id);
        let cancelled: Vec<_> = lobby.邀请.iter().filter(|(_, i)| [host, user].contains(&i.发起方用户id) || [host, user].contains(&i.被挑战方用户id)).map(|(id, _)| *id).collect();
        for pending in cancelled { if let Some(i) = lobby.邀请.remove(&pending) { for u in [i.发起方用户id, i.被挑战方用户id] { messages.push((u, 消息类型::挑战已取消推送 { 挑战id: pending })); } } }
        lobby.房间.insert(id, room);
        self.用户战斗状态.insert(host, id); self.用户战斗状态.insert(user, id);
        lobby.最近结果.remove(&host); lobby.最近结果.remove(&user);
        drop(lobby); drop(_entry);
        self.pvp发送(messages).await;
        响应挑战响应 { 成功: true, 接受: true, 消息: "切磋开始".into() }
    }

    async fn pvp发送(&self, messages: Vec<(u64, 消息类型)>) {
        for (user, message) in messages { self.推送消息给用户(user, message).await; }
    }

    fn pvp收集(&self, lobby: &mut Pvp大厅, id: u64) -> Vec<(u64, 消息类型)> {
        let Some(room) = lobby.房间.get(&id) else { return vec![]; };
        let snapshots = [room.快照(0), room.快照(1)];
        let messages = (0..2).map(|i| (room.用户[i], 消息类型::Pvp状态推送(snapshots[i].clone()))).collect();
        if room.结果.is_some() {
            let finished_at = Instant::now();
            for (&(side, request_id), (turn, action, response)) in &room.请求 {
                lobby.最近提交.insert((room.用户[side], id, request_id), (finished_at, *turn, action.clone(), response.clone()));
            }
            for i in 0..2 {
                let user = room.用户[i];
                self.用户战斗状态.remove_if(&user, |_, value| *value == id);
                lobby.最近结果.insert(user, (finished_at, snapshots[i].clone()));
            }
            lobby.房间.remove(&id);
        }
        messages
    }

    fn pvp结算(&self, room: &mut Pvp房间) {
        if room.结果.is_some() || room.行动.iter().any(|a| a.is_none()) || room.断线.iter().any(|b| *b) { return; }
        let speed = room.生灵.each_ref().map(Self::有效敏捷值);
        let first = if speed[0] > speed[1] { 0 } else if speed[0] < speed[1] { 1 } else { room.随机.gen_range(0..2) };
        for i in [first, 1 - first] {
            if room.生灵.iter().any(|s| s.当前生命值 == 0) { break; }
            let action = room.行动[i].as_ref().unwrap().clone();
            let skill = match action { Pvp行动::技巧(id) => room.技能[i].iter().find(|s| s.id == id).cloned(), Pvp行动::调息 => None };
            let (left, right) = room.生灵.split_at_mut(1);
            let (attacker, defender) = if i == 0 { (&mut left[0], &mut right[0]) } else { (&mut right[0], &mut left[0]) };
            let result = self.结算技巧核心(attacker, defender, skill.as_ref(), i == first, true, &mut room.随机);
            for event in result.效果触发信息 { room.记录(format!("{}：{}", room.昵称[i], event)); }
            // 一次行动的吸取、自伤、反伤已经执行完；此处出现力竭立即结束。
            if Self::pvp判定力竭(room) { return; }
        }
        // 已力竭不会在回合末复活；双方末尾状态均执行完再判断平局。
        for i in 0..2 {
            if room.生灵[i].当前生命值 > 0 {
                let events = Self::结算回合结束状态(&mut room.生灵[i]);
                for e in events { room.记录(format!("{}：{:?} {:+}", room.昵称[i], e.事件类型, e.数值)); }
            }
        }
        room.版本 += 1;
        if Self::pvp判定力竭(room) { return; }
        if room.回合 >= 回合上限 { room.结束(None, "达到 100 回合上限"); }
        else { room.开始回合(); }
    }

    fn pvp判定力竭(room: &mut Pvp房间) -> bool {
        match room.生灵.each_ref().map(|s| s.当前生命值 == 0) {
            [true, true] => room.结束(None, "双方力竭，平局"),
            [true, false] => room.结束(Some(room.用户[1]), "生灵力竭"),
            [false, true] => room.结束(Some(room.用户[0]), "生灵力竭"),
            _ => return false,
        }
        true
    }

    pub async fn pvp提交(&self, user: u64, req: Pvp行动请求) -> Pvp行动响应 {
        let mut lobby = self.pvp大厅.lock().await;
        let mut response = Pvp行动响应 { 战斗id: req.战斗id, 回合: req.回合, 请求id: req.请求id, 成功: false, 消息: "对局不存在或你不是参与者".into() };
        if let Some((time, turn, action, prior)) = lobby.最近提交.get(&(user, req.战斗id, req.请求id)) {
            if time.elapsed() < Duration::from_secs(结果保留秒数) {
                if *turn == req.回合 && *action == req.行动 { return prior.clone(); }
                response.消息 = "请求 ID 已用于其他行动".into();
                return response;
            }
        }
        if let Some(room) = lobby.房间.get_mut(&req.战斗id) {
            if let Some(side) = room.用户.iter().position(|u| *u == user) {
                room.计时(Instant::now());
                self.pvp结算(room);
                response = room.提交(side, &req);
                self.pvp结算(room);
            }
        }
        let messages = self.pvp收集(&mut lobby, req.战斗id);
        drop(lobby); self.pvp发送(messages).await;
        response
    }

    pub async fn pvp取消(&self, user: u64, id: u64) {
        let mut lobby = self.pvp大厅.lock().await;
        let mut messages = vec![];
        if lobby.邀请.get(&id).is_some_and(|i| i.发起方用户id == user) {
            let i = lobby.邀请.remove(&id).unwrap();
            for u in [i.发起方用户id, i.被挑战方用户id] { messages.push((u, 消息类型::挑战已取消推送 { 挑战id: id })); }
        }
        drop(lobby); self.pvp发送(messages).await;
    }

    pub(super) async fn pvp计时(&self) {
        let mut lobby = self.pvp大厅.lock().await;
        let now = Instant::now();
        let mut messages = vec![];
        let expired: Vec<_> = lobby.邀请.iter().filter(|(_, i)| now.duration_since(i.创建时间) >= Duration::from_secs(邀请秒数)).map(|(id, _)| *id).collect();
        for id in expired { if let Some(i) = lobby.邀请.remove(&id) { for u in [i.发起方用户id, i.被挑战方用户id] { messages.push((u, 消息类型::挑战已取消推送 { 挑战id: id })); } } }
        let ids: Vec<_> = lobby.房间.keys().copied().collect();
        for id in ids {
            let room = lobby.房间.get_mut(&id).unwrap();
            room.计时(now); self.pvp结算(room); room.版本 += 1;
            messages.extend(self.pvp收集(&mut lobby, id));
        }
        lobby.最近结果.retain(|_, (time, _)| now.duration_since(*time) < Duration::from_secs(结果保留秒数));
        lobby.最近提交.retain(|_, (time, _, _, _)| now.duration_since(*time) < Duration::from_secs(结果保留秒数));
        drop(lobby); self.pvp发送(messages).await;
    }

    pub(super) async fn pvp连接变化(&self, user: u64, offline: bool) {
        let mut lobby = self.pvp大厅.lock().await;
        // 旧连接收尾可能晚于新连接注册，不能把已经重连的人再次标为离线。
        if offline && self.活跃连接池.contains_key(&user.to_string()) { return; }
        let id = self.用户战斗状态.get(&user).map(|v| *v);
        let mut messages = vec![];
        if let Some(id) = id {
            if let Some(room) = lobby.房间.get_mut(&id) {
                room.计时(Instant::now());
                if let Some(side) = room.用户.iter().position(|u| *u == user) { room.断线[side] = offline; room.版本 += 1; }
                self.pvp结算(room);
                messages.extend(self.pvp收集(&mut lobby, id));
            }
        }
        drop(lobby); self.pvp发送(messages).await;
    }

    pub(super) async fn pvp重推(&self, user: u64) -> bool {
        let lobby = self.pvp大厅.lock().await;
        let snapshot = self.用户战斗状态.get(&user).and_then(|id| lobby.房间.get(&id)).and_then(|r| r.用户.iter().position(|u| *u == user).map(|side| r.快照(side)))
            .or_else(|| lobby.最近结果.get(&user).filter(|(t, _)| t.elapsed() < Duration::from_secs(结果保留秒数)).map(|(_, s)| s.clone()));
        drop(lobby);
        if let Some(s) = snapshot { self.推送消息给用户(user, 消息类型::Pvp状态推送(s)).await; true } else { false }
    }

    pub(super) async fn pvp放弃(&self, user: u64, id: u64) -> Option<bool> {
        let mut lobby = self.pvp大厅.lock().await;
        let Some(room) = lobby.房间.get_mut(&id) else {
            return lobby.最近结果.get(&user).filter(|(time, snapshot)| {
                time.elapsed() < Duration::from_secs(结果保留秒数) && snapshot.战斗id == id
            }).map(|_| true);
        };
        let Some(side) = room.用户.iter().position(|u| *u == user) else { return Some(false); };
        room.计时(Instant::now());
        room.结束(Some(room.用户[1 - side]), "主动认输");
        let messages = self.pvp收集(&mut lobby, id);
        drop(lobby); self.pvp发送(messages).await; Some(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::types::{作用, 属相, 效果引用, 生灵模板, 技巧解锁条目, 成长速度};

    fn creature(id: u64) -> 战斗生灵快照 {
        战斗生灵快照 { 实例id: id, 模板编号: 1, 昵称: None, 属相: 属相::普,
            成长度: 1, 最大生命值: 100, 当前生命值: 100, 当前怒气值: 初始怒气,
            群类_物理: 50, 群类_能量: 50, 群类_物甲: 50, 群类_能抗: 50, 群类_敏捷: 50,
            常用技巧: vec![1], 损伤值表: HashMap::new(), 重症状态表: HashMap::new(),
            临时属性修正: 临时属性修正 { 物甲减少: 0, 能抗减少: 0, 敏捷减少: 0 },
            能力值表: [50; 5], 能力等级表: HashMap::new(), 持续效果列表: vec![],
            连击计数表: HashMap::new(), 已使用必杀技: false }
    }

    fn skill(id: u32, kind: 技巧类型, cost: u32, accuracy: 精准度) -> 技巧 {
        技巧 { id, 名称: format!("测试技巧{id}"), 类型: kind, 属相: Some(属相::普),
            攻击性: 20, 精准度: accuracy, 怒气消耗: cost, 作用: 作用 { 效果列表: vec![] } }
    }

    fn effect(kind: &str, params: &str) -> 效果引用 {
        let quoted = params.lines().map(|line| {
            let (key, value) = line.split_once('=').unwrap();
            format!("\"{}\" = {}", key.trim(), value.trim())
        }).collect::<Vec<_>>().join("\n");
        效果引用 { 效果类型: kind.into(), 参数: toml::Value::Table(toml::from_str(&quoted).unwrap()) }
    }

    fn room(now: Instant) -> Pvp房间 {
        Pvp房间::新建(7, [11, 22], ["甲".into(), "乙".into()],
            [creature(1), creature(2)], std::array::from_fn(|_| vec![skill(1, 技巧类型::攻法物理, 10, 精准度::必中)]), now, 9)
    }

    fn request(turn: u32, id: u64, action: Pvp行动) -> Pvp行动请求 {
        Pvp行动请求 { 战斗id: 7, 回合: turn, 请求id: id, 行动: action }
    }

    fn handler() -> 战斗处理器 {
        let cache = Arc::new(RwLock::new(生灵数据缓存 { 模板表: HashMap::new(), 技巧表: HashMap::new(), 作用模板缓存: HashMap::new() }));
        let database = Arc::new(数据库::内存数据库().unwrap());
        战斗处理器::新建(cache, Arc::new(克制矩阵::新建()), database, Arc::new(DashMap::new()))
    }

    #[test]
    fn pvp_首回合与提交锁定() {
        let mut r = room(Instant::now());
        assert_eq!(r.生灵[0].当前怒气值, 35);
        assert_eq!(r.回合, 1);
        let req = request(1, 100, Pvp行动::技巧(1));
        let first = r.提交(0, &req);
        assert!(first.成功);
        assert!(r.提交(0, &req).成功);
        assert!(!r.提交(0, &request(1, 100, Pvp行动::调息)).成功);
        assert!(!r.提交(0, &request(1, 101, Pvp行动::调息)).成功);
        assert!(!r.提交(1, &request(0, 102, Pvp行动::调息)).成功);
        assert_eq!(r.快照(1).已提交, [true, false]);
        assert_eq!(r.快照(1).技能.len(), 1);
    }

    #[test]
    fn pvp_双视角协议往返() {
        let mut r = room(Instant::now());
        r.技能[0][0].作用.效果列表.push(effect("强化", "目标 = '自身'\n等级列表 = [1, 0, 0, 0, 0, 0]"));
        for side in 0..2 {
            let snapshot = r.快照(side);
            let message = 消息类型::Pvp状态推送(snapshot);
            let bytes = bincode::serde::encode_to_vec(&message, bincode::config::legacy()).unwrap();
            let (decoded, _): (消息类型, _) = bincode::serde::decode_from_slice(&bytes, bincode::config::legacy()).unwrap();
            let 消息类型::Pvp状态推送(s) = decoded else { panic!("消息类型错误"); };
            assert_eq!(s.己方位置, side);
            assert_eq!(s.用户[side], if side == 0 { 11 } else { 22 });
            assert_eq!(s.技能.len(), 1);
            assert_eq!(s.技能[0].技巧.作用.效果列表.len(), if side == 0 { 1 } else { 0 });
        }
    }

    #[tokio::test]
    async fn pvp_自动调息与连续超时终局() {
        let now = Instant::now();
        let mut r = room(now);
        let h = handler();
        for round in 1..=2 {
            assert!(r.提交(1, &request(round, round as u64, Pvp行动::调息)).成功);
            r.计时(now + Duration::from_secs(round as u64 * 61));
            assert_eq!(r.行动[0], Some(Pvp行动::调息));
            h.pvp结算(&mut r);
            assert_eq!(r.回合, round + 1);
        }
        assert!(r.提交(1, &request(3, 3, Pvp行动::调息)).成功);
        r.计时(now + Duration::from_secs(183));
        assert_eq!(r.结果.as_ref().unwrap().胜者, Some(22));
    }

    #[test]
    fn pvp_断线暂停并累计宽限() {
        let now = Instant::now();
        let mut r = room(now);
        r.断线[0] = true;
        r.计时(now + Duration::from_secs(50));
        assert_eq!(r.剩余, Duration::from_secs(60));
        r.断线[0] = false;
        r.计时(now + Duration::from_secs(60));
        assert_eq!(r.剩余, Duration::from_secs(50));
        r.断线[0] = true;
        r.计时(now + Duration::from_secs(130));
        assert_eq!(r.结果.as_ref().unwrap().胜者, Some(22));
    }

    #[test]
    fn pvp_断线清扫按最先耗尽时点判负() {
        let now = Instant::now();
        let mut r = room(now);
        r.断线 = [true, true];
        r.断线累计 = [Duration::from_secs(119), Duration::from_millis(119500)];
        r.计时(now + Duration::from_secs(2));
        assert_eq!(r.结果.as_ref().unwrap().胜者, Some(11));
        assert_eq!(r.断线累计[0], Duration::from_millis(119500));

        let mut simultaneous = room(now);
        simultaneous.断线 = [true, true];
        simultaneous.计时(now + Duration::from_secs(120));
        assert_eq!(simultaneous.结果.unwrap().胜者, None);
    }

    #[tokio::test]
    async fn pvp_击倒立即终局与行动双杀() {
        let h = handler();
        let mut r = room(Instant::now());
        r.生灵[0].能力值表[4] = 1000;
        r.生灵[0].当前生命值 = 1;
        r.生灵[0].损伤值表.insert(损伤状态类型::渗蚀, 重症阈值);
        r.技能[0][0].攻击性 = 1000;
        r.行动 = [Some(Pvp行动::技巧(1)), Some(Pvp行动::技巧(1))];
        h.pvp结算(&mut r);
        assert_eq!(r.结果.as_ref().unwrap().胜者, Some(11));
        assert_eq!(r.生灵[0].当前生命值, 1, "终局后不再执行持续伤害或后手行动");

        let mut double = room(Instant::now());
        double.生灵[0].能力值表[4] = 1000;
        double.技能[0][0].攻击性 = 1000;
        double.生灵[1].持续效果列表.push(持续效果 {
            效果类型: "荆棘".into(), 剩余回合数: 1,
            参数: effect("荆棘", "比例 = 1.0").参数,
        });
        double.行动 = [Some(Pvp行动::技巧(1)), Some(Pvp行动::调息)];
        h.pvp结算(&mut double);
        assert_eq!(double.结果.unwrap().胜者, None, "致命攻击后仍完成反伤");
        assert_eq!(double.生灵.each_ref().map(|s| s.当前生命值), [0, 0]);
    }

    #[tokio::test]
    async fn pvp_真实结算_固伤也经过障壁和招架() {
        let h = handler();
        let mut rng = StdRng::seed_from_u64(2);
        let mut fixed = skill(8, 技巧类型::攻法能量, 10, 精准度::必中);
        fixed.攻击性 = 0;
        fixed.作用.效果列表 = vec![effect("固伤", "数值 = 40")];
        let (mut a, mut b) = (creature(1), creature(2));
        b.持续效果列表.push(持续效果 { 效果类型: "障壁".into(), 剩余回合数: 2,
            参数: effect("障壁", "伤害类型 = '两者'").参数 });
        let out = h.结算技巧核心(&mut a, &mut b, Some(&fixed), true, true, &mut rng);
        assert_eq!(out.伤害, 20);
        assert_eq!(b.当前生命值, 80);
        let anger = b.当前怒气值;
        b.持续效果列表.push(持续效果 { 效果类型: "招架".into(), 剩余回合数: 2,
            参数: effect("招架", "次数 = 1").参数 });
        let out = h.结算技巧核心(&mut a, &mut b, Some(&fixed), true, true, &mut rng);
        assert_eq!(out.伤害, 0);
        assert_eq!(b.当前怒气值, anger, "零伤害不触发受击回怒");
        assert_eq!(b.当前生命值, 80);
        let out = h.结算技巧核心(&mut a, &mut b, Some(&fixed), true, true, &mut rng);
        assert_eq!(out.伤害, 20, "招架次数耗尽后不能继续抵挡");
    }

    #[tokio::test]
    async fn pvp_真实结算_重症控制不提前解除且力竭不复活() {
        let h = handler();
        let mut rng = StdRng::seed_from_u64(42);
        let (mut a, mut b) = (creature(1), creature(2));
        a.损伤值表.insert(损伤状态类型::眠靡, 75);
        a.重症状态表.insert(损伤状态类型::眠靡, 1);
        let anger = a.当前怒气值;
        let out = h.结算技巧核心(&mut a, &mut b, None, true, true, &mut rng);
        assert!(!out.命中);
        assert_eq!(a.当前怒气值, anger);
        assert!(out.效果触发信息.iter().any(|s| s.contains("受到控制")));
        a.损伤值表.clear(); a.重症状态表.clear();
        let mut lethal = skill(9, 技巧类型::攻法物理, 0, 精准度::必中);
        lethal.属相 = Some(属相::毒); lethal.攻击性 = 2000;
        b.损伤值表.insert(损伤状态类型::渗蚀, 110);
        let out = h.结算技巧核心(&mut a, &mut b, Some(&lethal), true, true, &mut rng);
        assert_eq!(b.当前生命值, 0, "击倒后积累损伤不能恢复到 1 HP");
        assert_eq!(out.力竭触发, Some(参与方::乙方));
    }

    #[tokio::test]
    async fn pvp_真实结算_怒气与必杀边界() {
        let h = handler();
        let mut rng = StdRng::seed_from_u64(42);
        let (mut a, mut b) = (creature(1), creature(2));
        a.当前怒气值 = 35;
        let miss = skill(1, 技巧类型::攻法物理, 10, 精准度::数值(0));
        let out = h.结算技巧核心(&mut a, &mut b, Some(&miss), true, true, &mut rng);
        assert!(!out.命中);
        assert_eq!(a.当前怒气值, 25);
        assert_eq!(b.当前生命值, 100);
        h.结算技巧核心(&mut a, &mut b, None, true, true, &mut rng);
        assert_eq!(a.当前怒气值, 45);
        let attack = skill(2, 技巧类型::攻法物理, 10, 精准度::必中);
        let out = h.结算技巧核心(&mut a, &mut b, Some(&attack), true, true, &mut rng);
        assert!(out.伤害 > 0);
        assert_eq!(a.当前怒气值, 40);
        assert_eq!(b.当前怒气值, 20 + 受击回怒(out.伤害, 100));
        a.当前怒气值 = 100;
        let ultimate = skill(3, 技巧类型::必杀, 0, 精准度::数值(0));
        h.结算技巧核心(&mut a, &mut b, Some(&ultimate), true, true, &mut rng);
        assert_eq!(a.当前怒气值, 0);
        assert!(a.已使用必杀技);
        a.当前怒气值 = 100;
        h.结算技巧核心(&mut a, &mut b, Some(&ultimate), true, true, &mut rng);
        assert_eq!(a.当前怒气值, 100);
    }

    #[tokio::test]
    async fn pvp_真实效果_治疗强化障壁缓疗() {
        let h = handler();
        let mut rng = StdRng::seed_from_u64(7);
        let (mut a, mut b) = (creature(1), creature(2));
        a.当前生命值 = 40;
        let mut support = skill(4, 技巧类型::妙窍, 0, 精准度::必中);
        support.攻击性 = 0;
        support.作用.效果列表 = vec![effect("治疗", "比例 = 0.25"),
            effect("强化", "目标 = '自身'\n等级列表 = [1, 0, 0, 0, 0, 0]"),
            effect("障壁", "目标 = '自身'\n回合数 = 2\n伤害类型 = '两者'"),
            effect("缓疗", "回合数 = 2\n比例 = 0.1")];
        h.结算技巧核心(&mut a, &mut b, Some(&support), true, true, &mut rng);
        assert_eq!(a.当前生命值, 65);
        assert_eq!(a.能力等级表.get("物理"), Some(&1));
        assert!(a.持续效果列表.iter().any(|e| e.效果类型 == "障壁"));
        assert!(a.持续效果列表.iter().any(|e| e.效果类型 == "缓疗"));
        战斗处理器::结算回合结束状态(&mut a);
        assert_eq!(a.当前生命值, 75);
        assert!(a.持续效果列表.iter().all(|e| e.剩余回合数 == 1));
    }

    #[tokio::test]
    async fn pvp_先手削怒让后手释放失败() {
        let mut r = room(Instant::now());
        r.生灵[0].能力值表[4] = 100;
        r.生灵[1].能力值表[4] = 10;
        let mut drain = skill(4, 技巧类型::妙窍, 0, 精准度::必中);
        drain.攻击性 = 0;
        drain.作用.效果列表 = vec![effect("静心", "数值 = 20")];
        r.技能[0] = vec![drain];
        r.技能[1] = vec![skill(5, 技巧类型::攻法物理, 30, 精准度::必中)];
        assert!(r.提交(0, &request(1, 1, Pvp行动::技巧(4))).成功);
        assert!(r.提交(1, &request(1, 2, Pvp行动::技巧(5))).成功);
        handler().pvp结算(&mut r);
        assert_eq!(r.生灵[1].当前怒气值, 40); // 本回合剩 25，随后新回合 +15
        assert!(r.日志.iter().any(|line| line.contains("怒气不足，释放失败")));
        assert_eq!(r.生灵[0].当前生命值, 100);
    }

    #[tokio::test]
    async fn pvp_回合末双方持续伤害判平局() {
        let mut r = room(Instant::now());
        for s in &mut r.生灵 {
            s.当前生命值 = 20;
            s.损伤值表.insert(损伤状态类型::渗蚀, 重症阈值);
        }
        assert!(r.提交(0, &request(1, 1, Pvp行动::调息)).成功);
        assert!(r.提交(1, &request(1, 2, Pvp行动::调息)).成功);
        handler().pvp结算(&mut r);
        assert_eq!(r.生灵[0].当前生命值, 0);
        assert_eq!(r.生灵[1].当前生命值, 0);
        assert_eq!(r.结果.unwrap().胜者, None);
    }

    #[tokio::test]
    async fn pvp_隔离双用户邀请对局认输再挑战_局外不变() {
        let database = Arc::new(数据库::内存数据库().unwrap());
        let first = database.插入用户("pvp-a@example.test", "hash").unwrap().id as u64;
        let second = database.插入用户("pvp-b@example.test", "hash").unwrap().id as u64;
        let a = database.插入生灵(first, 1).unwrap();
        let b = database.插入生灵(second, 1).unwrap();
        {
            let conn = database.连接().unwrap();
            conn.execute("UPDATE 生灵 SET 成长阶段 = '幼', 成长度 = 1 WHERE id IN (?1, ?2)", rusqlite::params![a.实例id as i64, b.实例id as i64]).unwrap();
            战斗数据库::更新携行队伍(&conn, first, &[a.实例id]).unwrap();
            战斗数据库::更新携行队伍(&conn, second, &[b.实例id]).unwrap();
        }
        let baseline = [
            database.查询生灵详情(a.实例id, first).unwrap().unwrap(),
            database.查询生灵详情(b.实例id, second).unwrap().unwrap(),
        ].map(|s| serde_json::to_value(s).unwrap());
        let template = 生灵模板 { 编号: 1, 形态: "基础".into(), 名称: "测试生灵".into(), 属相: 属相::普,
            成长阶段: 成长阶段::幼, 成长度: 1, 成长速度: 成长速度::迅速,
            群类_物理: 50, 群类_能量: 50, 群类_物甲: 50, 群类_能抗: 50, 群类_敏捷: 50, 群类_生存: 50,
            技巧列表: vec![技巧解锁条目 { 技巧id: 1, 解锁成长度: 1 }], 常用技巧: vec![] };
        let cache = 生灵数据缓存 {
            模板表: HashMap::from([((1, 成长阶段::幼, "基础".into()), template)]),
            技巧表: HashMap::from([(1, skill(1, 技巧类型::攻法物理, 10, 精准度::必中))]),
            作用模板缓存: HashMap::new(),
        };
        let connections = Arc::new(DashMap::new());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let mut peers = Vec::new();
        for (user, name) in [(first, "甲"), (second, "乙")] {
            let peer = tokio::net::TcpStream::connect(address).await.unwrap();
            let (stream, _) = listener.accept().await.unwrap();
            peers.push(peer);
            connections.insert(user.to_string(), 活跃连接推送句柄 {
                流: Arc::new(Mutex::new(tokio::io::split(crate::common::network::传输流::明文(stream)).1)),
                用户信息: 用户信息 { id: user, 昵称: name.into(), 创建时间: 0 },
            });
        }
        let h = 战斗处理器::新建(Arc::new(RwLock::new(cache)), Arc::new(克制矩阵::新建()), database.clone(), connections);
        let issue = || 发起挑战请求 { 目标用户id: Some(second), 目标昵称: None,
            战斗规模: 战斗规模::一对一, 参战生灵: vec![a.实例id] };
        for game in 0..3 {
            if game == 2 { h.生灵缓存.write().await.技巧表.get_mut(&1).unwrap().攻击性 = 1000; }
            let invite = h.pvp发起(first, issue()).await;
            assert!(invite.成功, "{}", invite.消息);
            let invite_id = invite.挑战id.unwrap();
            let stolen = h.pvp响应(first, 响应挑战请求 { 挑战id: invite_id, 接受: true, 参战生灵: Some(vec![a.实例id]) }).await;
            assert!(!stolen.成功);
            let accepted = h.pvp响应(second, 响应挑战请求 { 挑战id: invite_id, 接受: true, 参战生灵: Some(vec![b.实例id]) }).await;
            assert!(accepted.成功, "{}", accepted.消息);
            let battle_id = *h.用户战斗状态.get(&first).unwrap();
            assert_eq!(*h.用户战斗状态.get(&second).unwrap(), battle_id);
            if game != 1 {
                let attack = Pvp行动请求 { 战斗id: battle_id, 回合: 1, 请求id: 1,
                    行动: Pvp行动::技巧(1) };
                assert!(h.pvp提交(first, attack.clone()).await.成功);
                assert!(h.pvp提交(second, Pvp行动请求 { 战斗id: battle_id, 回合: 1, 请求id: 2,
                    行动: Pvp行动::调息 }).await.成功);
                assert!(h.pvp提交(first, attack).await.成功); // 已结算乃至结束后仍幂等
                assert!(h.pvp重推(first).await);
            }
            if game == 2 {
                let lobby = h.pvp大厅.lock().await;
                assert_eq!(lobby.最近结果.get(&first).unwrap().1.结果.as_ref().unwrap().胜者, Some(first));
            } else { assert_eq!(h.pvp放弃(second, battle_id).await, Some(true)); }
            assert_eq!(h.pvp放弃(second, battle_id).await, Some(true));
            assert!(!h.用户是否在战斗中(first));
            assert!(!h.用户是否在战斗中(second));
        }
        let after = [
            database.查询生灵详情(a.实例id, first).unwrap().unwrap(),
            database.查询生灵详情(b.实例id, second).unwrap().unwrap(),
        ].map(|s| serde_json::to_value(s).unwrap());
        assert_eq!(baseline, after);
        drop(peers);
    }

    #[tokio::test]
    async fn pvp_现役技能池全部走真实结算() {
        let cache = 生灵数据缓存::加载("data/生灵.db").unwrap();
        assert_eq!(cache.技巧表.len(), 31);
        for s in cache.技巧表.values().filter(|s| s.id >= 100) {
            assert!(!s.作用.效果列表.is_empty(), "{} 的数据库效果未加载", s.名称);
        }
        let h = handler();
        let mut skills: Vec<_> = cache.技巧表.values().collect();
        skills.sort_by_key(|s| s.id);
        for original in skills {
            let mut skill = original.clone();
            skill.精准度 = 精准度::必中; // 固定命中，逐个验证效果执行而非随机概率
            let (mut a, mut b) = (creature(1), creature(2));
            a.最大生命值 = 1000; a.当前生命值 = 500; a.当前怒气值 = 100;
            b.最大生命值 = 1000; b.当前生命值 = 1000;
            let mut rng = StdRng::seed_from_u64(skill.id as u64);
            let result = h.结算技巧核心(&mut a, &mut b, Some(&skill), true, true, &mut rng);
            assert!(result.命中, "{} 未执行", skill.名称);
            assert!(!result.效果触发信息.iter().any(|line| line.contains("未知效果")), "{} 有未知效果", skill.名称);
            match skill.id {
                100 | 104 => assert!(a.当前生命值 > 500, "{} 应回复：效果={:?}，日志={:?}", skill.名称, skill.作用.效果列表, result.效果触发信息),
                101 => assert!(a.当前生命值 < 500, "舍身应自伤"),
                102 => assert_eq!(a.能力等级表.get("物理"), Some(&2)),
                103 => assert_eq!(b.能力等级表.get("敏捷"), Some(&-2)),
                105 => assert!(b.损伤值表.get(&损伤状态类型::渗蚀).copied().unwrap_or(0) >= 40,
                    "毒粉效果={:?}，日志={:?}，状态={:?}", skill.作用.效果列表, result.效果触发信息, b.损伤值表),
                106 => assert_eq!(result.伤害, 40),
                108 => assert!(a.持续效果列表.iter().any(|e| e.效果类型 == "缓疗")),
                109 => assert!(a.持续效果列表.iter().any(|e| e.效果类型 == "障壁")),
                112 => assert!(result.伤害 >= 500, "扣挠结果={result:?}，目标HP={}，参数={:?}", b.当前生命值, skill.作用.效果列表),
                _ => {}
            }
        }
    }
}
