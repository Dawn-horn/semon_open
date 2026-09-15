//! 效果处理器模块 —— 事件驱动效果管线
//!
//! 每层 handler 文件包含同类效果的结构体 + `效果处理器` trait 实现。
//! mod.rs 负责：声明子模块 + 提供注册所有 handler 的入口函数。

pub mod handlers_attack;   // 10种：必中/速击/突袭/后发/挣扎/士气/叠浪/连击/惩罚/随心
pub mod handlers_damage;   //  7种：吸取/舍身/克制/仁慈/固伤/扣挠/秒杀
pub mod handlers_status;   //  8种：解弱/消强/强化/虚弱/折寿/静心/治疗/损伤
pub mod handlers_buff;     // 15种：荆棘/缓疗/充能/锁定/障壁/招架/免弱/抗损/闪躲/转置/镜像/瞄准/复制/刺击/观察
pub mod handlers_special;  //  1种：牺牲

use crate::common::types::效果注册表;

/// 创建并注册所有 41 个效果处理器的注册表
pub fn 创建效果注册表() -> 效果注册表 {
    let mut 注册表 = 效果注册表::new();

    // ── 攻击修正（10种）──────────────────────────────────────────
    注册表.注册("必中", Box::new(handlers_attack::必中处理器));
    注册表.注册("速击", Box::new(handlers_attack::速击处理器));
    注册表.注册("突袭", Box::new(handlers_attack::突袭处理器));
    注册表.注册("后发", Box::new(handlers_attack::后发处理器));
    注册表.注册("挣扎", Box::new(handlers_attack::挣扎处理器));
    注册表.注册("士气", Box::new(handlers_attack::士气处理器));
    注册表.注册("叠浪", Box::new(handlers_attack::叠浪处理器));
    注册表.注册("连击", Box::new(handlers_attack::连击处理器));
    注册表.注册("惩罚", Box::new(handlers_attack::惩罚处理器));
    注册表.注册("随心", Box::new(handlers_attack::随心处理器));

    // ── 伤害后（7种）─────────────────────────────────────────────
    注册表.注册("吸取", Box::new(handlers_damage::吸取处理器));
    注册表.注册("舍身", Box::new(handlers_damage::舍身处理器));
    注册表.注册("克制", Box::new(handlers_damage::克制处理器));
    注册表.注册("仁慈", Box::new(handlers_damage::仁慈处理器));
    注册表.注册("固伤", Box::new(handlers_damage::固伤处理器));
    注册表.注册("扣挠", Box::new(handlers_damage::扣挠处理器));
    注册表.注册("秒杀", Box::new(handlers_damage::秒杀处理器));

    // ── 状态施加（8种）──────────────────────────────────────────
    注册表.注册("解弱", Box::new(handlers_status::解弱处理器));
    注册表.注册("消强", Box::new(handlers_status::消强处理器));
    注册表.注册("强化", Box::new(handlers_status::强化处理器));
    注册表.注册("虚弱", Box::new(handlers_status::虚弱处理器));
    注册表.注册("折寿", Box::new(handlers_status::折寿处理器));
    注册表.注册("静心", Box::new(handlers_status::静心处理器));
    注册表.注册("治疗", Box::new(handlers_status::治疗处理器));
    注册表.注册("损伤", Box::new(handlers_status::损伤处理器));

    // ── 持续效果（15种）──────────────────────────────────────────
    注册表.注册("荆棘", Box::new(handlers_buff::荆棘处理器));
    注册表.注册("缓疗", Box::new(handlers_buff::缓疗处理器));
    注册表.注册("充能", Box::new(handlers_buff::充能处理器));
    注册表.注册("锁定", Box::new(handlers_buff::锁定处理器));
    注册表.注册("障壁", Box::new(handlers_buff::障壁处理器));
    注册表.注册("招架", Box::new(handlers_buff::招架处理器));
    注册表.注册("免弱", Box::new(handlers_buff::免弱处理器));
    注册表.注册("抗损", Box::new(handlers_buff::抗损处理器));
    注册表.注册("闪躲", Box::new(handlers_buff::闪躲处理器));
    注册表.注册("转置", Box::new(handlers_buff::转置处理器));
    注册表.注册("镜像", Box::new(handlers_buff::镜像处理器));
    注册表.注册("瞄准", Box::new(handlers_buff::瞄准处理器));
    注册表.注册("复制", Box::new(handlers_buff::复制处理器));
    注册表.注册("刺击", Box::new(handlers_buff::刺击处理器));
    注册表.注册("观察", Box::new(handlers_buff::观察处理器));

    // ── 特殊（2种）───────────────────────────────────────────────
    注册表.注册("牺牲", Box::new(handlers_special::牺牲处理器));
    注册表.注册("下场时_系统", Box::new(handlers_special::下场时处理器));

    注册表
}
