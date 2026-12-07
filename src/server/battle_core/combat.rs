//! PvE/PvP 共用的技能结算。每个效果只执行一次，处理器修改必须进入实际状态。
use super::*;
use crate::common::pvp;

fn 空结果(id: u64, skill: u32) -> 技巧结算结果 {
    技巧结算结果 { 使用方实例id: id, 技巧id: skill, 命中: false, 伤害: 0,
        克制倍率: 1.0, stab加成: false, 免疫: false, 损伤值变化: vec![],
        新触发轻症: vec![], 新触发重症: vec![], 效果触发信息: vec![], 超常发挥: false,
        力竭触发: None, 延迟效果: vec![], 中断伤害: 0, 中断先出手: false }
}

impl 战斗处理器 {
    pub(super) fn 结算技巧核心(&self, a: &mut 战斗生灵快照, b: &mut 战斗生灵快照, skill: Option<&技巧>, first: bool, pvp_mode: bool, rng: &mut impl Rng) -> 技巧结算结果 {
        let mut result = 空结果(a.实例id, skill.map_or(0, |s| s.id));
        if a.当前生命值 == 0 { result.效果触发信息.push("力竭，无法行动".into()); return result; }
        // PvE 调用方已在行动前检查控制；PvP 在此统一检查（避免概率判定两次）。
        if pvp_mode {
            let blocked = [损伤状态类型::眠靡, 损伤状态类型::霜凝, 损伤状态类型::烬焰, 损伤状态类型::痹滞].iter().any(|state| {
                let v = a.损伤值表.get(state).copied().unwrap_or(0);
                a.重症状态表.get(state).is_some_and(|turns| *turns > 0) || v >= 重症阈值
                    || (matches!(state, 损伤状态类型::眠靡 | 损伤状态类型::痹滞) && v >= 轻症阈值 && rng.gen_bool(0.25))
            });
            if blocked { result.效果触发信息.push("受到控制，本回合无法行动，不扣怒气".into()); return result; }
        }
        let Some(source) = skill else {
            a.连击计数表.clear();
            let before = a.当前怒气值;
            a.当前怒气值 = a.当前怒气值.saturating_add(pvp::调息回怒).min(pvp::怒气上限);
            result.命中 = true; result.效果触发信息.push(format!("调息：怒气 +{}", a.当前怒气值 - before));
            return result;
        };
        let cost = pvp::技巧消耗(source);
        if a.当前怒气值 < cost { result.效果触发信息.push("怒气不足，释放失败，不扣怒气".into()); return result; }
        if source.类型 == 技巧类型::必杀 && a.已使用必杀技 { result.效果触发信息.push("本场必杀已使用".into()); return result; }
        a.当前怒气值 -= cost;
        if source.类型 == 技巧类型::必杀 { a.已使用必杀技 = true; }
        a.连击计数表.retain(|id, _| *id == source.id);
        result.效果触发信息.push(format!("使用 {}，消耗 {} 怒气", source.名称, cost));
        let guaranteed = matches!(source.精准度, 精准度::必中) || source.作用.效果列表.iter().any(|e| e.效果类型 == "必中");
        let evasion = Self::查询持续效果(b, "闪躲").is_some() && !first;
        let accuracy = match source.精准度 {
            精准度::必中 => 100.0,
            精准度::数值(n) => {
                let rank = a.能力等级表.get("精准度").copied().unwrap_or(0).clamp(-6, 6) as f64;
                let factor = if rank >= 0.0 { (3.0 + rank) / 3.0 } else { 3.0 / (3.0 - rank) };
                (n as f64 * factor).clamp(0.0, 100.0)
            }
        };
        if !guaranteed && (evasion || rng.gen_range(0.0..100.0) >= accuracy) {
            a.连击计数表.clear(); result.效果触发信息.push("未命中（怒气不退还）".into()); return result;
        }
        result.命中 = true;
        let registry = 创建效果注册表();
        let mut effective = source.clone();
        let mut power = source.攻击性;
        // 攻击处理器的“当前伤害”在此时点表示攻击性，随后只计算一次伤害公式。
        for effect in &source.作用.效果列表 {
            if matches!(effect.效果类型.as_str(), "突袭" | "后发" | "挣扎" | "士气" | "叠浪" | "惩罚" | "随心") {
                power = Self::运行效果(&registry, effect, a, b, source, power, first, rng, &mut result.效果触发信息);
            }
        }
        effective.攻击性 = power;
        let (mut damage, multiplier, stab, mut immune, critical) = self.计算伤害_随机(a, b, &effective, rng);
        if source.类型 != 技巧类型::妙窍 && source.属相.as_ref().is_some_and(|t| self.克制矩阵.查询克制倍率(t, &b.属相) == 0.0) { immune = true; }
        result.克制倍率 = multiplier; result.stab加成 = stab; result.超常发挥 = critical; result.免疫 = immune;
        if immune { result.效果触发信息.push("对手免疫，该技巧未产生效果".into()); return result; }
        // 先合成本次技巧的伤害，再统一经过障壁和招架；固伤不能绕过防护。
        let before = b.当前生命值;
        let mut damage_target = b.clone();
        damage_target.当前生命值 = damage_target.当前生命值.saturating_sub(damage);
        for effect in &source.作用.效果列表 {
            if matches!(effect.效果类型.as_str(), "固伤" | "扣挠" | "秒杀") {
                if effect.效果类型 == "固伤" { damage_target.当前生命值 = u32::MAX; }
                let prior = damage_target.当前生命值;
                Self::运行效果(&registry, effect, a, &mut damage_target, source, damage, first, rng, &mut result.效果触发信息);
                damage = damage.saturating_add(prior.saturating_sub(damage_target.当前生命值));
                damage_target.当前生命值 = before.saturating_sub(damage);
            }
        }
        if matches!(source.类型, 技巧类型::攻法物理 | 技巧类型::攻法能量) {
            let refund = if pvp_mode { pvp::攻法回怒 } else { 15 };
            a.当前怒气值 = a.当前怒气值.saturating_add(refund).min(100);
            result.效果触发信息.push(format!("攻法命中回怒 +{refund}"));
        }
        for buff in &a.持续效果列表 {
            if buff.剩余回合数 == 0 { continue; }
            if buff.效果类型 == "锁定" || (buff.效果类型 == "充能" && buff.参数.get("属相").and_then(|v| v.as_str()).and_then(crate::common::creature::字符串转属相).as_ref() == source.属相.as_ref()) { damage = damage.saturating_mul(2); }
        }
        for buff in &b.持续效果列表 {
            if buff.剩余回合数 == 0 { continue; }
            if buff.效果类型 == "障壁" {
                let kind = buff.参数.get("伤害类型").and_then(|v| v.as_str()).unwrap_or("两者");
                if kind == "两者" || (kind == "物理" && source.类型 == 技巧类型::攻法物理) || (kind == "能量" && matches!(source.类型, 技巧类型::攻法能量 | 技巧类型::必杀)) { damage /= 2; }
            }
        }
        if let Some(parry) = b.持续效果列表.iter_mut().find(|e| e.效果类型 == "招架" && e.剩余回合数 > 0) {
            let count = parry.参数.get("次数").and_then(|v| v.as_integer()).unwrap_or(1);
            if damage > 0 && count > 0 { damage = 0; parry.参数["次数"] = toml::Value::Integer(count - 1); result.效果触发信息.push("招架抵挡伤害".into()); }
        }
        b.当前生命值 = b.当前生命值.saturating_sub(damage);
        // 仁慈在最终扣血之后生效，吸取和反伤只使用实际损失。
        for effect in &source.作用.效果列表 {
            if effect.效果类型 == "仁慈" {
                Self::运行效果(&registry, effect, a, b, source, damage, first, rng, &mut result.效果触发信息);
            }
        }
        let actual = before.saturating_sub(b.当前生命值);
        result.伤害 = actual;
        if actual > 0 {
            result.效果触发信息.push(format!("造成 {actual} 伤害{}", if critical { "（超常发挥）" } else { "" }));
            result.损伤值变化 = Self::结算损伤值_随机(b, &effective, actual, stab, &registry, rng);
        }
        // 击倒后仍完成吸取、自伤、反伤，才能正确处理同归于尽。
        for effect in &source.作用.效果列表 {
            if matches!(effect.效果类型.as_str(), "吸取" | "舍身" | "克制") {
                Self::运行效果(&registry, effect, a, b, source, actual, first, rng, &mut result.效果触发信息);
            }
        }
        if actual > 0 {
            if let Some(thorns) = Self::查询持续效果(b, "荆棘") {
                let ratio = thorns.参数.get("比例").and_then(|v| v.as_float()).unwrap_or(0.5);
                let reflected = (actual as f64 * ratio) as u32;
                a.当前生命值 = a.当前生命值.saturating_sub(reflected);
                result.效果触发信息.push(format!("荆棘反伤 {reflected}"));
            }
        }
        for effect in &source.作用.效果列表 {
            if matches!(effect.效果类型.as_str(), "必中" | "速击" | "连击" | "突袭" | "后发" | "挣扎" | "士气" | "叠浪" | "惩罚" | "随心" | "固伤" | "扣挠" | "秒杀" | "仁慈" | "吸取" | "舍身" | "克制") { continue; }
            let target_self = effect.参数.get("目标").and_then(|v| v.as_str()) == Some("自身");
            if (a.当前生命值 == 0 && target_self) || (b.当前生命值 == 0 && !target_self && source.类型 != 技巧类型::妙窍) { continue; }
            if effect.效果类型 == "损伤" {
                let kind = match effect.参数.get("损伤类型").and_then(|v| v.as_str()) {
                    Some("渗蚀") => Some(损伤状态类型::渗蚀), Some("眠靡") => Some(损伤状态类型::眠靡), Some("霜凝") => Some(损伤状态类型::霜凝), Some("烬焰") => Some(损伤状态类型::烬焰), Some("痹滞") => Some(损伤状态类型::痹滞), _ => None };
                if let Some(kind) = kind {
                    let amount = effect.参数.get("数值").and_then(|v| v.as_integer()).unwrap_or(0).max(0) as u32;
                    let target = if target_self { &mut *a } else { &mut *b };
                    let prior = target.损伤值表.get(&kind).copied().unwrap_or(0);
                    Self::积累损伤值_随机(target, &kind, amount, &registry, rng);
                    result.损伤值变化.push((kind.clone(), target.损伤值表.get(&kind).copied().unwrap_or(0).saturating_sub(prior)));
                    result.效果触发信息.push(format!("{kind:?}损伤 +{amount}"));
                }
            } else { Self::运行效果(&registry, effect, a, b, source, actual, first, rng, &mut result.效果触发信息); }
        }
        if b.当前生命值 > 0 {
            let refund = if pvp_mode { pvp::受击回怒(actual, b.最大生命值) } else { (actual as f64 / b.最大生命值.max(1) as f64).ceil() as u32 };
            let refund = refund + if source.类型 == 技巧类型::妙窍 { 10 } else { 0 };
            b.当前怒气值 = b.当前怒气值.saturating_add(refund).min(100);
            if refund > 0 { result.效果触发信息.push(format!("对手回怒 +{refund}")); }
        }
        result.力竭触发 = if b.当前生命值 == 0 { Some(参与方::乙方) }
            else if a.当前生命值 == 0 { Some(参与方::甲方) } else { None };
        result
    }

    fn 运行效果(registry: &效果注册表类型, effect: &效果引用, a: &mut 战斗生灵快照, b: &mut 战斗生灵快照, skill: &技巧, value: u32, first: bool, rng: &mut impl Rng, logs: &mut Vec<String>) -> u32 {
        let Some((_, _, handler)) = registry.按名称查找(&effect.效果类型) else { logs.push(format!("未知效果：{}", effect.效果类型)); return value; };
        let mut params = effect.参数.clone();
        // 所有概率采样经调用方 RNG，处理器收到确定性参数。
        if let Some(p) = params.get("概率").and_then(|v| v.as_float()) { params["概率"] = toml::Value::Float(if rng.gen_bool(p.clamp(0.0, 1.0)) { 1.0 } else { 0.0 }); }
        if effect.效果类型 == "随心" {
            let min = params.get("最小值").and_then(|v| v.as_integer()).unwrap_or(0).max(0);
            let max = params.get("最大值").and_then(|v| v.as_integer()).unwrap_or(100).max(min);
            let value = rng.gen_range(min..=max); params["最小值"] = toml::Value::Integer(value); params["最大值"] = toml::Value::Integer(value);
        }
        let mut context = 战斗上下文 { 攻击方: a, 防御方: b, 当前技巧: Some(skill), 当前时点: handler.关注时点(), 当前伤害: value,
            克制倍率: 1.0, stab加成: false, 是否先出手: first, 事件日志: vec![], 当前主动方: 参与方::甲方 };
        if handler.触发条件(&context, &params) { let (events, _) = handler.执行(&mut context, &params); logs.extend(events); }
        context.当前伤害
    }
}
