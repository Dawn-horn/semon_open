//! 功能优先的 PvP 界面；状态只来自服务端快照，不猜测甲乙身份或技能结果。
use bevy::prelude::*;
use bevy_egui::{egui, EguiContexts};
use std::time::Instant;
use std::collections::HashSet;
use crate::common::{pvp::*, types::*};
use crate::client::network_task::GUI指令;
use super::{resources::*, UiPage};

#[derive(Resource, Default)]
pub struct Pvp界面 {
    pub 快照: Option<Pvp快照>,
    pub 目标: Option<u64>,
    pub 选中: Option<u64>,
    pub 发出邀请: Option<u64>,
    pub 邀请处理中: bool,
    pub 提示: String,
    pub 断线: bool,
    pub 待提交: Option<Pvp行动请求>,
    收到时刻: Option<Instant>,
    已关闭: HashSet<u64>,
}

impl Pvp界面 {
    pub fn 应用快照(&mut self, snapshot: Pvp快照) -> bool {
        if self.已关闭.contains(&snapshot.战斗id) { return false; }
        if self.快照.as_ref().is_some_and(|old| old.战斗id == snapshot.战斗id && old.版本 >= snapshot.版本) { return false; }
        if snapshot.己方位置 > 1 { return false; }
        if let Some(old) = &self.快照 {
            if old.战斗id != snapshot.战斗id {
                // 新房间只在上一场结束后接管；旧房间消息不能覆盖新一场。
                if old.结果.is_none() { return false; }
                self.已关闭.insert(old.战斗id);
            }
        }
        if snapshot.已提交[snapshot.己方位置] || self.待提交.as_ref().is_some_and(|r| r.回合 != snapshot.回合 || r.战斗id != snapshot.战斗id) || snapshot.结果.is_some() { self.待提交 = None; }
        self.发出邀请 = None; self.目标 = None; self.邀请处理中 = false; self.断线 = false;
        self.收到时刻 = Some(Instant::now()); self.快照 = Some(snapshot);
        true
    }

    pub fn 应用响应(&mut self, response: Pvp行动响应) {
        if self.待提交.as_ref().is_some_and(|r| r.请求id == response.请求id && r.回合 == response.回合 && r.战斗id == response.战斗id) {
            self.提示 = response.消息;
            if !response.成功 { self.待提交 = None; }
        }
    }

    fn 发送行动(&mut self, action: Pvp行动, channel: &网络通道) {
        let Some(snapshot) = &self.快照 else { return; };
        let request = Pvp行动请求 { 战斗id: snapshot.战斗id, 回合: snapshot.回合, 请求id: rand::random::<u64>(), 行动: action };
        if channel.gui指令发送端.send(GUI指令::Pvp行动(request.clone())).is_ok() { self.待提交 = Some(request); self.提示 = "正在提交行动…".into(); }
        else { self.提示 = "网络任务不可用，请重新登录".into(); }
    }
}

fn 技巧说明(skill: &技巧) -> String {
    let accuracy = match skill.精准度 { 精准度::必中 => "必中".into(), 精准度::数值(n) => format!("命中 {n}%") };
    let effects: Vec<_> = skill.作用.效果列表.iter().map(|e| format!("{} {}", e.效果类型, e.参数)).collect();
    format!("{:?} · {:?} · 攻击性 {} · {} · {} 怒气\n{}", skill.类型, skill.属相, skill.攻击性, accuracy, 技巧消耗(skill), effects.join("；"))
}

pub fn 界面系统(
    mut contexts: EguiContexts,
    mut data: ResMut<Pvp界面>,
    session: Res<会话数据>,
    creatures: Res<生灵列表数据>,
    details: Res<生灵详情数据>,
    mut invite: ResMut<挑战邀请数据>,
    channel: Res<网络通道>,
    page: Res<State<UiPage>>,
    mut next: ResMut<NextState<UiPage>>,
) {
    let Ok(ctx) = contexts.ctx_mut() else { return; };
    if *page.get() == UiPage::Pvp战斗页 {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("PvP · 单生灵切磋");
            ui.label("局内变化不影响成长、伤势或孵化。每回合先回怒，再秘密选招。");
            let Some(snapshot) = data.快照.clone() else { ui.label("正在恢复对局…"); return; };
            let me = snapshot.己方位置;
            let them = 1 - me;
            let seconds = (snapshot.选招剩余毫秒 as f64 / 1000.0 - if snapshot.阶段 == Pvp阶段::选招 { data.收到时刻.map_or(0.0, |t| t.elapsed().as_secs_f64()) } else { 0.0 }).max(0.0).ceil();
            ui.label(format!("第 {} / {} 回合 · {:?} · 选招剩余 {:.0} 秒", snapshot.回合, 回合上限, snapshot.阶段, seconds));
            ui.columns(2, |columns| {
                for (column, side) in [(0, me), (1, them)] {
                    let s = &snapshot.生灵[side];
                    let panel = &mut columns[column];
                    panel.heading(format!("{} · {}", if side == me { "我方" } else { "对手" }, snapshot.昵称[side]));
                    panel.label(format!("{} · 成长度 {}", s.昵称.clone().unwrap_or_else(|| format!("生灵 #{}", s.模板编号)), s.成长度));
                    panel.add(egui::ProgressBar::new(s.当前生命值 as f32 / s.最大生命值.max(1) as f32).text(format!("HP {} / {}", s.当前生命值, s.最大生命值)));
                    panel.label(format!("怒气 {} / 100 · {}", s.当前怒气值, if snapshot.已提交[side] { "已锁定行动" } else { "正在选招" }));
                    if snapshot.已断线[side] { panel.label(format!("断线宽限剩余 {} 秒", snapshot.断线剩余秒数[side])); }
                    for (state, value) in &s.损伤值表 { if *value > 0 { panel.label(format!("{state:?} {value} · 重症剩余 {} 回合", s.重症状态表.get(state).unwrap_or(&0))); } }
                    for effect in &s.持续效果列表 { panel.label(format!("{}：剩余 {} 回合", effect.效果类型, effect.剩余回合数)); }
                    for (ability, rank) in &s.能力等级表 { if *rank != 0 { panel.label(format!("{ability} {rank:+}")); } }
                }
            });
            ui.separator();
            if let Some(result) = &snapshot.结果 {
                ui.heading(match result.胜者 { Some(winner) if winner == snapshot.用户[me] => "胜利", Some(_) => "战败", None => "平局" });
                ui.label(&result.原因);
                ui.horizontal(|ui| {
                    if ui.button("再次挑战").clicked() {
                        data.已关闭.insert(snapshot.战斗id); data.快照 = None; data.目标 = Some(snapshot.用户[them]);
                        data.提示.clear(); next.set(UiPage::玩家搜索页);
                        let _ = channel.gui指令发送端.send(GUI指令::请求生灵列表);
                    }
                    if ui.button("返回主页").clicked() { data.已关闭.insert(snapshot.战斗id); data.快照 = None; next.set(UiPage::主页); }
                });
            } else {
                let ready = !data.断线 && data.待提交.is_none() && !snapshot.已提交[me] && snapshot.阶段 == Pvp阶段::选招;
                ui.horizontal_wrapped(|ui| {
                    for choice in &snapshot.技能 {
                        let label = format!("{} · {} 怒", choice.技巧.名称, 技巧消耗(&choice.技巧));
                        let response = ui.add_enabled(ready && choice.不可用原因.is_none(), egui::Button::new(label))
                            .on_hover_text(format!("{}\n{}", 技巧说明(&choice.技巧), choice.不可用原因.as_deref().unwrap_or("可以释放")));
                        if response.clicked() { data.发送行动(Pvp行动::技巧(choice.技巧.id), &channel); }
                    }
                    if ui.add_enabled(ready, egui::Button::new("调息 · +20 怒气")).on_hover_text("占用本回合，不造成伤害；控制可能阻止调息").clicked() { data.发送行动(Pvp行动::调息, &channel); }
                });
                for choice in &snapshot.技能 { if let Some(reason) = &choice.不可用原因 { ui.small(format!("{}：{reason}", choice.技巧.名称)); } }
                if data.断线 { if ui.button("重新查询对局").clicked() { let _ = channel.gui指令发送端.send(GUI指令::查询进行中对局); } }
                if ui.button("认输并结束本局").clicked() { let _ = channel.gui指令发送端.send(GUI指令::放弃战斗 { 战斗id: snapshot.战斗id }); }
            }
            ui.label(&data.提示);
            egui::ScrollArea::vertical().id_salt("pvp_battle_log").max_height(180.0).stick_to_bottom(true).show(ui, |ui| { for entry in &snapshot.日志 { ui.label(entry); } });
        });
    }

    if invite.邀请.is_some() && invite.收到时刻.elapsed().as_secs() >= 邀请秒数 { invite.邀请 = None; data.邀请处理中 = false; }
    if data.目标.is_some() || invite.邀请.is_some() {
        egui::Window::new("选择本场参战生灵").collapsible(false).resizable(true).default_width(420.0).show(ctx, |ui| {
            if let Some(incoming) = &invite.邀请 { ui.label(format!("{} 发来邀请 · 剩余 {} 秒", incoming.发起方昵称, 邀请秒数.saturating_sub(invite.收到时刻.elapsed().as_secs()))); }
            ui.label("从携行队伍选择一只。配招可在生灵详情中调整。");
            if ui.button("刷新生灵列表").clicked() { let _ = channel.gui指令发送端.send(GUI指令::请求生灵列表); }
            for creature in &creatures.生灵列表 {
                if !session.携行队伍.contains(&creature.实例id) { continue; }
                let label = creature.昵称.clone().unwrap_or_else(|| format!("生灵 #{}", creature.模板编号));
                if ui.add_enabled(!matches!(creature.成长阶段, 成长阶段::蛋), egui::Button::new(format!("{label} · {:?} · 成长度 {}", creature.成长阶段, creature.成长度)).selected(data.选中 == Some(creature.实例id))).clicked() {
                    data.选中 = Some(creature.实例id);
                    let _ = channel.gui指令发送端.send(GUI指令::请求生灵详情(creature.实例id));
                }
            }
            let selection = data.选中.filter(|id| session.携行队伍.contains(id));
            let selected_detail = details.实例.as_ref().filter(|s| Some(s.实例id) == selection);
            let skills: Vec<_> = details.已解锁技巧.iter().filter(|skill| selected_detail.is_some_and(|s| {
                (s.常用技巧.is_empty() || s.常用技巧.contains(&skill.id))
                    && (skill.类型 != 技巧类型::必杀 || matches!(s.成长阶段, 成长阶段::熟 | 成长阶段::巅))
            })).take(4).collect();
            let valid = selected_detail.is_some() && !skills.is_empty();
            for skill in &skills { ui.label(format!("{} · {} 怒", skill.名称, 技巧消耗(skill))).on_hover_text(技巧说明(skill)); }
            if selection.is_none() { ui.label("请选择一只生灵"); }
            else if selected_detail.is_none() { ui.label("正在读取技能…"); }
            else if skills.is_empty() { ui.label("没有有效技能，请先配置常用技巧"); }
            let incoming = invite.邀请.clone();
            if ui.add_enabled(valid && !data.邀请处理中 && data.发出邀请.is_none(), egui::Button::new(if incoming.is_some() { "接受并开战" } else { "发送挑战邀请" })).clicked() {
                let command = if let Some(i) = incoming { GUI指令::响应挑战(响应挑战请求 { 挑战id: i.挑战id, 接受: true, 参战生灵: Some(vec![selection.unwrap()]) }) }
                else { GUI指令::发起挑战(发起挑战请求 { 目标用户id: data.目标, 目标昵称: None, 战斗规模: 战斗规模::一对一, 参战生灵: vec![selection.unwrap()] }) };
                if channel.gui指令发送端.send(command).is_ok() { data.邀请处理中 = true; data.目标 = None; }
            }
            if ui.button("取消 / 拒绝").clicked() {
                if let Some(i) = invite.邀请.take() { let _ = channel.gui指令发送端.send(GUI指令::响应挑战(响应挑战请求 { 挑战id: i.挑战id, 接受: false, 参战生灵: None })); }
                data.目标 = None;
            }
            ui.label(&data.提示);
        });
    }
    if let Some(id) = data.发出邀请 {
        egui::Window::new("等待挑战响应").collapsible(false).show(ctx, |ui| {
            ui.label("邀请有效期 30 秒");
            if ui.button("取消邀请").clicked() { let _ = channel.gui指令发送端.send(GUI指令::取消挑战(id)); }
            ui.label(&data.提示);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn 快照(id: u64, version: u64, side: usize) -> Pvp快照 {
        let creature = 战斗生灵快照 {
            实例id: 1, 模板编号: 1, 昵称: None, 属相: 属相::普, 成长度: 10,
            最大生命值: 100, 当前生命值: 100, 当前怒气值: 35,
            群类_物理: 50, 群类_能量: 50, 群类_物甲: 50, 群类_能抗: 50, 群类_敏捷: 50,
            常用技巧: vec![], 损伤值表: Default::default(), 重症状态表: Default::default(),
            临时属性修正: 临时属性修正 { 物甲减少: 0, 能抗减少: 0, 敏捷减少: 0 },
            能力值表: [50; 5], 能力等级表: Default::default(), 持续效果列表: vec![],
            连击计数表: Default::default(), 已使用必杀技: false,
        };
        Pvp快照 { 战斗id: id, 战斗类型: 战斗类型::PVP, 版本: version, 回合: 1,
            己方位置: side, 用户: [11, 22], 昵称: ["甲".into(), "乙".into()], 生灵: [creature.clone(), creature],
            阶段: Pvp阶段::选招, 已提交: [false; 2], 已断线: [false; 2], 断线剩余秒数: [120; 2],
            选招剩余毫秒: 60_000, 截止时间: None, 技能: vec![], 日志: vec![], 结果: None }
    }

    #[test]
    fn pvp_ui_重复乱序与旧对局快照不能覆盖新局() {
        let mut data = Pvp界面::default();
        assert!(data.应用快照(快照(7, 2, 1)));
        assert_eq!(data.快照.as_ref().unwrap().己方位置, 1);
        let received = data.收到时刻;
        assert!(!data.应用快照(快照(7, 2, 1)), "重复消息不能重置倒计时或导航");
        assert_eq!(data.收到时刻, received);
        assert!(!data.应用快照(快照(7, 1, 1)));
        let mut end = 快照(7, 3, 1);
        end.阶段 = Pvp阶段::已结束; end.结果 = Some(Pvp结果 { 胜者: Some(22), 原因: "正常结束".into() });
        assert!(data.应用快照(end.clone()));
        assert!(data.应用快照(快照(8, 1, 0)));
        end.版本 = 100;
        assert!(!data.应用快照(end), "已结束的旧房间不能抢回画面");
        assert_eq!(data.快照.as_ref().unwrap().战斗id, 8);
    }

    #[test]
    fn pvp_ui_恢复快照保留未确认请求并按己方提交解除等待() {
        let mut data = Pvp界面::default();
        data.应用快照(快照(7, 1, 1));
        data.待提交 = Some(Pvp行动请求 { 战斗id: 7, 回合: 1, 请求id: 99, 行动: Pvp行动::调息 });
        data.断线 = true;
        assert!(data.应用快照(快照(7, 2, 1)));
        assert_eq!(data.待提交.as_ref().unwrap().请求id, 99, "可幂等重发原请求");
        let mut ack = 快照(7, 3, 1);
        ack.已提交[0] = true;
        data.应用快照(ack.clone());
        assert!(data.待提交.is_some(), "对手提交不能当成己方确认");
        ack.版本 += 1; ack.已提交[1] = true;
        data.应用快照(ack);
        assert!(data.待提交.is_none());
    }
}
