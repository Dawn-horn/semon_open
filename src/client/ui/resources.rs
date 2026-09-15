use crate::client::登录状态;
use crate::client::network_task::{GUI指令, 网络事件};
use crate::common::creature::字符串转属相;
use crate::common::types::{
    精准度, 技巧, 技巧类型, 属相, 作用, 生灵实例, 用户信息, 战斗规模, 战斗生灵快照, 战斗实况快照,
    回合结算结果, 成长阶段, PVE战斗结束推送,
};
use bevy::prelude::*;
use std::collections::HashMap;
use tokio::sync::mpsc;

/// mpsc 通道句柄（从 `客户端应用::新建()` 逻辑移植）
#[derive(Resource)]
pub struct 网络通道 {
    pub gui指令发送端: mpsc::UnboundedSender<GUI指令>,
    pub 网络事件接收端: mpsc::UnboundedReceiver<网络事件>,
}

/// 全局会话状态
#[derive(Resource)]
pub struct 会话数据 {
    pub 会话令牌: Option<String>,
    pub 登录状态: 登录状态,
    pub 熔断冷却剩余: Option<u64>,
    /// 用户信息（由 `网络事件::用户信息已更新` 填充；登录成功事件本身不含用户信息）
    pub 用户信息: Option<用户信息>,
    /// 携行队伍（生灵实例 ID，来自 `网络事件::登录成功`；PVE 挑战时作为参战生灵来源）
    pub 携行队伍: Vec<u64>,
    /// 服务端确认的进行中对局战斗 id（T9-7 重连按钮）
    ///
    /// 登录成功后发 `查询进行中对局请求`，服务端响应回填；有对局时主页显示
    /// 「重连」按钮，点击重进 战斗中页（快照已由服务端 `重推对局快照给用户` 推送、
    /// 客户端 `网络桥接` 经本字段匹配写入 战斗中数据）。新挑战发起/战斗结束/断开时清空。
    pub 有进行中对局: Option<u64>,
}

/// PVE 挑战状态 — 主页 PVE 状态栏 + 桥接响应回写（MVP：文本/Toast 呈现，Phase 4 战斗页扩展）
#[derive(Resource, Default)]
pub struct PVE状态 {
    /// 主页 PVE 状态栏文本（如"挑战已发起/已连接/失败原因"）
    pub 状态文本: String,
    /// 已创建的战斗 id（发起成功后由桥接回填；Phase 4 战斗页使用）
    pub 战斗id: Option<u64>,
    /// 是否已发起且等待服务端响应（防重复点击）
    pub 请求中: bool,
}

/// PVE 挑战页选择态 — 难度 / 规模 / 参战生灵（v4.3 §2.1：`Resource<PVE数据>`，页面存在期间保留）
///
/// 与 `PVE状态` 分工：本 Resource 承载「用户选择」，`PVE状态` 承载「挑战发起/战斗状态」（网络桥接回写）。
#[derive(Resource)]
pub struct PVE数据 {
    /// 当前选择难度（协议："简单"/"普通"/"困难"）
    pub 难度: String,
    /// 当前选择战斗规模（协议：一对一/四对四/六对六）
    pub 规模: 战斗规模,
    /// 发起挑战所在大陆 id（MVP：固定 1；探索定位 Phase 3+ 接入）
    pub 大陆id: u32,
    /// 参战生灵实例 id（按规模期望数量校验；数量规则以服务端 battle_core 校验为准）
    ///
    /// 三级交互（2026-08-14 用户验收规格）：本列表 = 「选中（高亮）」一级态，
    /// 发起挑战请求的 `参战生灵` 直接取本列表（服务端协议不变）。
    pub 选中参战: Vec<u64>,
    /// 首发参战生灵实例 id（=「打勾 + 高亮」二级态；**唯一 1 只**，代表第一个出战的生灵）
    ///
    /// - 仅非 1v1 规模下与 选中参战 分离（勾选框点击设/顶替首发）；
    /// - 1v1 下「高亮必打勾」，本值恒等于唯一选中项（绑定，替换/取消一并）；
    /// - 首发唯一：设新首发时旧首发自动顶替（Option 语义），不按规模限数量，**不参与数量校验**
    ///   （数量校验基准 = 选中参战/高亮，见 `pve_challenge.rs::发起pve挑战`）；
    /// - 不变量：`Some(id) ⇒ id ∈ 选中参战`（首发⊆高亮）；`|首发| ≤ 1`。
    /// - 服务端协议无首发字段（v4.3 协议不变），本字段为客户端交互态，
    ///   供 Phase 4 战斗中页 / 协议扩展消费。
    pub 首发参战: Option<u64>,
}

impl Default for PVE数据 {
    fn default() -> Self {
        Self {
            难度: "简单".to_string(),
            规模: 战斗规模::一对一,
            大陆id: 1,
            选中参战: Vec::new(),
            首发参战: None,
        }
    }
}

/// 战斗结束展示信息（由 `PVE战斗结束推送` 映射；战斗中页结束态展示）
#[derive(Debug, Clone, Default)]
pub struct 战斗结束信息 {
    pub 玩家胜利: bool,
    pub 获得经验值: u64,
    pub 获得能源: f32,
    /// 掉落物品 id 列表（协议 `掉落物品: Option<Vec<u32>>`；空 = 无掉落）
    pub 掉落物品: Vec<u32>,
}

/// 单条伤害记录（动画系统消费：伤害数字归属/文案）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct 伤害记录 {
    /// true = 我方（甲方=玩家）受到/造成的记录；决定挂在哪张生灵卡下
    pub 我方: bool,
    /// 伤害量（协议 u32）
    pub 伤害: u32,
    /// 是否超常发挥（红字 + 大字号）
    pub 超常发挥: bool,
}

/// 最近一次回合结算的伤害摘要（动画系统消费：伤害数字产出）
///
/// 由 `战斗中数据.应用回合结算` 填充；`伤害数字产出系统` 以 (战斗id, 回合数)
/// 指纹去重，避免页面重建后重复产出。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct 回合伤害摘要 {
    pub 战斗id: u64,
    pub 回合数: u32,
    /// 先后手伤害记录（伤害 > 0 才产出数字）
    pub 伤害记录: Vec<伤害记录>,
}

impl 回合伤害摘要 {
    /// 从回合结算提取伤害摘要：先后手各一条（`先手结算` 非 Option，`后手结算` 可为 None）
    pub fn 从结算(结算: &回合结算结果) -> Self {
        let 我方实例id = 结算.双方快照.0.实例id;
        let mut 伤害记录 = Vec::new();
        let 先手 = &结算.先手结算;
        if 先手.伤害 > 0 {
            伤害记录.push(伤害记录 {
                我方: 结算.先手方实例id == 我方实例id,
                伤害: 先手.伤害,
                超常发挥: 先手.超常发挥,
            });
        }
        if let Some(后手) = &结算.后手结算 {
            if 后手.伤害 > 0 {
                伤害记录.push(伤害记录 {
                    我方: 后手.使用方实例id == 我方实例id,
                    伤害: 后手.伤害,
                    超常发挥: 后手.超常发挥,
                });
            }
        }
        Self {
            战斗id: 结算.战斗id,
            回合数: 结算.回合数,
            伤害记录,
        }
    }
}

/// 战斗中页数据 — 由网络桥接系统从 PVE 战斗消息流回填（T9-1 战斗中页骨架 + 战斗桥接）
///
/// 数据来源与服务端协议（battle_core.rs / npc_battle_core.rs）对应：
/// - `发起PVE挑战结果`：初始化 `战斗id`；
/// - `战斗状态更新(回合结算结果)`：回合结算（含回合0初始快照，`双方快照 = (玩家, NPC)`）；
/// - `战斗实况同步(战斗实况快照)`：逐时点实时 HP/怒气（PVE 仅推给玩家）；
/// - `PVE战斗结束`：结束信息（胜利/经验/能源）。
///
/// 协议注意：服务端 `处理发起pve挑战` 先推 `战斗状态推送(回合0)`、后由 core.rs 发
/// `发起PVE挑战响应`，故回合0快照可能先于发起响应到达；本 Resource 以 `结算.战斗id`
/// 自洽匹配（不依赖 `PVE状态.战斗id` 已设置），保证初始快照不丢失。
#[derive(Resource, Default)]
pub struct 战斗中数据 {
    /// 当前战斗 id（由 发起PVE挑战结果 / 回合结算结果 回填；新挑战经 `重置` 清空）
    pub 战斗id: Option<u64>,
    /// 当前回合数（回合0 = 初始快照）
    pub 回合数: u32,
    /// 我方（甲方=玩家）在场生灵快照（服务端权威，回合结算 `双方快照.0`）
    pub 我方在场: Option<战斗生灵快照>,
    /// 敌方（乙方=NPC）在场生灵快照（`双方快照.1`）
    pub 敌方在场: Option<战斗生灵快照>,
    /// NPC 行动理由（PVE 简单/普通难度由服务端填充，困难难度为 None）
    pub npc行动理由: Option<String>,
    /// 最新一帧战斗实况（`战斗实况同步` 推送；供状态栏播报与 Phase 4 动画）
    pub 最新实况: Option<战斗实况快照>,
    /// 战斗结束信息（`PVE战斗结束` 回填；结束后保留供展示）
    pub 结束信息: Option<战斗结束信息>,
    /// 出招等待中 — 点击出招按钮后置 true（防重复点击），收到回合结算/出招失败后复位
    pub 出招等待中: bool,
    /// 出招时数据版本 — 点击出招按钮瞬间记录（版本 = 最近一次回合结算后的值）。
    /// 收到 `提交出招结果(成功)` 时据此判断回合结算是否已到达：版本已推进 = 结算已应用
    /// （出招等待已被复位）→ 不得重新置 true，否则 PVE 下卡「等待 NPC 行动」死锁
    /// （服务端在返回出招响应**之前**已推送结算，见 ui/mod.rs `提交出招结果` 分支注释）。
    pub 出招时版本: Option<u64>,
    /// 放弃中战斗 id — 点击「放弃战斗」按钮后置位（防重复点击 + ack 关联）；
    /// 收到 `放弃战斗响应` / `PVE战斗结束` / `重置` 后清除。
    ///
    /// 作用：① 放弃请求在途时重复点击不重发；② ack 处理时以此与当前战斗关联
    /// （防止旧战斗的迟到 ack 误伤新战斗）。
    pub 放弃中战斗id: Option<u64>,
    /// 数据版本 — 回合结算/战斗结束 +1，战斗中页同步系统据此重建场地
    pub 版本: u64,
    /// 最近一次回合结算的伤害摘要（动画系统消费：伤害数字产出；`应用回合结算` 填充）
    pub 最近回合摘要: Option<回合伤害摘要>,
}

impl 战斗中数据 {
    /// 清空全部战斗数据（新挑战发起 / 断线时调用）
    pub fn 重置(&mut self) {
        *self = Self::default();
    }

    /// 应用一次回合结算（回合0 初始快照与后续回合共用）
    ///
    /// `双方快照 = (甲方=玩家, 乙方=NPC)`（battle_core.rs `处理发起pve挑战` 构建房间时
    /// 甲方=玩家、乙方=NPC）。完整快照为服务端权威；`最新实况` 跨回合保留供播报。
    pub fn 应用回合结算(&mut self, 结算: &回合结算结果) {
        self.战斗id = Some(结算.战斗id);
        self.回合数 = 结算.回合数;
        self.我方在场 = Some(结算.双方快照.0.clone());
        self.敌方在场 = Some(结算.双方快照.1.clone());
        self.npc行动理由 = 结算.npc行动理由.clone();
        // T9-6：新回合 = 战斗进行中 → 复位出招等待；并清掉上一场战斗的迟到结束信息
        // （防御：放弃/结束后返回主页再开新战，旧 `PVE战斗结束` 不得污染新战斗的结束态展示）
        self.出招等待中 = false;
        self.结束信息 = None;
        // 阶段 1 动画：保留本回合伤害摘要（伤害数字产出系统消费）
        self.最近回合摘要 = Some(回合伤害摘要::从结算(结算));
        self.版本 = self.版本.wrapping_add(1);
    }

    /// 应用一帧战斗实况（逐时点实时 HP/怒气；不 bump 版本，HP 由数值同步系统每帧回写）
    ///
    /// 服务端在每回合结算前按每个时点推送 `战斗实况同步`（PVE 仅推给玩家甲方）。
    /// 击杀回合服务端不推送最终 `战斗状态推送`（直接走 `结算战斗结束`），
    /// 故击杀帧的 HP=0 由实况承载——此处同步到在场快照，结束态卡片可显示最终血量。
    pub fn 应用实况(&mut self, 快照: &战斗实况快照) {
        self.最新实况 = Some(快照.clone());
        if let Some(我方) = &mut self.我方在场 {
            我方.当前生命值 = 快照.甲方hp;
            我方.最大生命值 = 快照.甲方最大hp;
            我方.当前怒气值 = 快照.甲方怒;
        }
        if let Some(敌方) = &mut self.敌方在场 {
            敌方.当前生命值 = 快照.乙方hp;
            敌方.最大生命值 = 快照.乙方最大hp;
            敌方.当前怒气值 = 快照.乙方怒;
        }
    }

    /// 应用 PVE 战斗结束推送（胜利/经验/能源/掉落；battle_core.rs `结算战斗结束` PVE 分支）
    pub fn 应用战斗结束(&mut self, 推送: &PVE战斗结束推送) {
        self.出招等待中 = false;
        self.放弃中战斗id = None;
        self.结束信息 = Some(战斗结束信息 {
            玩家胜利: 推送.玩家胜利.unwrap_or(false),
            获得经验值: 推送.获得经验值.unwrap_or(0),
            获得能源: 推送.获得能源.unwrap_or(0.0),
            掉落物品: 推送.掉落物品.clone().unwrap_or_default(),
        });
        self.版本 = self.版本.wrapping_add(1);
    }
}

/// 服务器连接配置
#[derive(Resource)]
pub struct 服务器配置 {
    pub 地址: String,
}

/// 登录表单输入（Phase 1 预留字段，Phase 2+ egui overlay 读写）
#[derive(Resource)]
pub struct 登录输入数据 {
    pub 邮箱: String,
    pub 密码: String,
    pub 记住登录: bool,
    /// 密码掩码开关（眼睛按钮语义，与注册页共享 helper）：true = 明文显示中（睁眼图标）
    pub 显示密码: bool,
}

/// 登录页 UI 状态（错误消息等）
#[derive(Resource)]
pub struct 登录页面数据 {
    pub 登录状态: 登录状态,
    pub 错误消息: Option<String>,
}

/// 设置页数据（Phase 2 只读展示；Phase 5 egui overlay 负责编辑保存）
#[derive(Resource)]
pub struct 设置数据 {
    pub 自动连接: bool,
}

/// Phase 1 占位动画状态（Phase 4 战斗页激活）
#[derive(Resource)]
pub struct 动画状态 {
    pub 总帧数: u32,
    pub 当前帧索引: u32,
    pub 帧累计时间: f32,
}

/// 全局字体句柄 — 强制所有 Bevy UI Text 使用 HarmonyOS_SansSC_Semibold.ttf
#[derive(Resource)]
pub struct 字体句柄 {
    pub 默认: Handle<Font>,
}

// ═══════════════════════════════════════════
// T7-1 Phase 3a：生灵列表 / 生灵详情 / 携行队伍管理
// ═══════════════════════════════════════════

/// 生灵列表页数据 — 由 `网络事件::生灵列表已更新` 回填（桥接系统）
#[derive(Resource, Default)]
pub struct 生灵列表数据 {
    /// 服务端返回的全部生灵实例（服务端权威）
    pub 生灵列表: Vec<生灵实例>,
    /// 是否已收到过响应（false = 请求在途/尚未响应）
    pub 已加载: bool,
    /// 数据版本 — 每次响应 +1，页面同步系统据此重建列表行
    pub 版本: u64,
}

/// 当前选中的生灵实例 id（Bevy State 不携带参数；详情页进入后据此请求详情）
#[derive(Resource, Default)]
pub struct 当前生灵数据 {
    pub 实例id: Option<u64>,
}

/// 生灵详情页数据 — 由 `网络事件::生灵详情已更新` 回填（桥接系统）
#[derive(Resource, Default)]
pub struct 生灵详情数据 {
    pub 实例: Option<生灵实例>,
    /// 已解锁技巧详情（含名称/类型/属相/怒气消耗等，弹窗与详情页直接使用）
    pub 已解锁技巧: Vec<技巧>,
    /// 数据版本 — 每次响应 +1，详情同步系统据此重建内容
    pub 版本: u64,
}

/// 详情页「调整常用技巧」弹窗状态（跨页面切换保留；进入详情页时复位）
#[derive(Resource, Default)]
pub struct 调整技巧数据 {
    /// 是否显示弹窗（「调整常用技巧」按钮置 true；确认/取消/关闭置 false）
    pub 显示弹窗: bool,
    /// 当前勾选的技巧 id（上限 4，与协议「常用技巧最多4个」一致）
    pub 选中技巧: Vec<u32>,
    /// 调整请求在途（防重复提交，「确认调整」置 true，桥接响应复位）
    pub 等待中: bool,
}

/// 候选生灵筛选状态（v1.1：纯客户端过滤；任何条件变化 bump 筛选版本 → 重建候选行）
#[derive(Resource, Default)]
pub struct 候选筛选数据 {
    /// 搜索关键词（egui TextEdit 直接读写）
    pub 关键词: String,
    /// 上次关键词（egui 系统比对变化用；变化 → 筛选版本+1）
    pub 上次关键词: String,
    /// 属相筛选（None = 全部）
    pub 属相: Option<属相>,
    /// 成长阶段筛选（None = 全部）
    pub 阶段: Option<成长阶段>,
    /// 成长度区间筛选（None = 全部；闭区间，预设档位见 team.rs）
    pub 成长度区间: Option<(u32, u32)>,
    /// 筛选版本 — 任何条件变化 +1 → `队伍_数据同步系统` 重建候选行
    pub 筛选版本: u64,
}

/// 携行队伍页竖屏抽屉状态（v1.4；跨页面切换保留，on_exit 复位 false）
#[derive(Resource, Default)]
pub struct 队伍抽屉数据 {
    /// 竖屏抽屉是否展开（把手点击置 true；遮罩/把手再次点击置 false；
    /// 横屏模式下强制 false；on_exit 复位）
    pub 打开: bool,
}

/// 携行队伍管理页状态
#[derive(Resource, Default)]
pub struct 队伍数据 {
    /// 服务器确认消息（成功/失败文案，由桥接系统写入）
    pub 消息: Option<String>,
    /// 队伍更新请求在途（防重复提交）
    pub 保存中: bool,
    /// 等待服务器确认的候选队伍（确认成功后回写 `会话数据.携行队伍`）
    pub 待确认队伍: Option<Vec<u64>>,
    /// 数据版本 — 服务器确认成功后 +1，队伍同步系统据此重建队伍行
    pub 版本: u64,
}

/// 生灵模板缓存（客户端从 data/生灵.db 只读加载，与旧 egui 客户端同源）
///
/// `生灵实例` 不含 名称/属相/群类_生存——列表与详情页需按 模板编号 查表展示，
/// HP 计算亦需模板的 群类_生存。
#[derive(Resource, Default)]
pub struct 生灵模板缓存 {
    pub 名称: HashMap<u32, String>,
    pub 属相: HashMap<u32, 属相>,
    pub 群类_生存: HashMap<u32, u32>,
}

impl 生灵模板缓存 {
    /// 物种名称，查不到返回 "#编号"
    pub fn 名称(&self, 模板编号: u32) -> String {
        self.名称
            .get(&模板编号)
            .cloned()
            .unwrap_or_else(|| format!("#{}", 模板编号))
    }

    pub fn 属相(&self, 模板编号: u32) -> Option<属相> {
        self.属相.get(&模板编号).cloned()
    }

    pub fn 群类生存(&self, 模板编号: u32) -> u32 {
        self.群类_生存.get(&模板编号).copied().unwrap_or(50)
    }
}

/// 从 data/生灵.db 加载模板缓存（编号 → 名称/属相/群类_生存）
pub fn 加载生灵模板缓存(路径: &str) -> 生灵模板缓存 {
    let mut 缓存 = 生灵模板缓存::default();
    match rusqlite::Connection::open_with_flags(路径, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY) {
        Ok(连接) => {
            if let Ok(mut 语句) = 连接.prepare("SELECT 编号, 名称, 属相, 群类_生存 FROM 生灵模板") {
                if let Ok(行迭代器) = 语句.query_map([], |行| {
                    let 编号: u32 = 行.get(0)?;
                    let 名称: String = 行.get(1)?;
                    let 属相字符串: String = 行.get(2)?;
                    let 群类生存: u32 = 行.get(3)?;
                    Ok((编号, 名称, 属相字符串, 群类生存))
                }) {
                    for 行结果 in 行迭代器.flatten() {
                        if let Some(属相) = 字符串转属相(&行结果.2) {
                            缓存.属相.insert(行结果.0, 属相);
                        }
                        缓存.名称.insert(行结果.0, 行结果.1);
                        缓存.群类_生存.insert(行结果.0, 行结果.3);
                    }
                }
            }
        }
        Err(e) => log::warn!("客户端加载生灵模板缓存失败: {}", e),
    }
    log::info!("已加载 {} 个生灵模板（名称/属相/群类生存）", 缓存.名称.len());
    缓存
}

/// 计算最大生命值 — 与 server/battle_core.rs `计算生存能力值` 同公式
/// floor((群类_生存×2 + 天赋值/2 + 练习度/5) × (成长度/90)) + 10 + 成长度
pub fn 计算最大生命值(群类生存: u32, 天赋值: u32, 练习度: u32, 成长度: u32) -> u32 {
    let 基础 = (群类生存 * 2) as f32 + 天赋值 as f32 / 2.0 + 练习度 as f32 / 5.0;
    let 成长修正 = (基础 * (成长度 as f32 / 90.0)).floor() as u32;
    成长修正 + 10 + 成长度
}

/// 计算生灵实例的最大生命值（天赋值[5]/练习度[5] 为「生存」项，模板提供 群类_生存）
pub fn 实例最大生命值(实例: &生灵实例, 缓存: &生灵模板缓存) -> u32 {
    计算最大生命值(
        缓存.群类生存(实例.模板编号),
        实例.天赋值[5],
        实例.练习度[5],
        实例.成长度,
    )
}

/// 属相克制矩阵（客户端从 config/属相.txt 只读加载；详情页展示「攻击克制/攻击乏力」）
#[derive(Resource)]
pub struct 克制矩阵资源(pub crate::common::creature::克制矩阵);

// ═══════════════════════════════════════════
// T9-6：战斗中页 技巧缓存（读 data/生灵.db 技巧表）
// ═══════════════════════════════════════════

/// 技巧缓存（客户端从 data/生灵.db 只读加载，与旧 egui 客户端同源）
///
/// `战斗生灵快照.常用技巧` 只含技巧 id，出招面板需按 id 查名称/怒气消耗展示与禁用判断。
/// 数据源与 server 生灵缓存同库同表（`SELECT ... FROM 技巧`），字段口径见 `加载技巧缓存`。
#[derive(Resource, Default)]
pub struct 技巧缓存 {
    pub 技巧: HashMap<u32, 技巧>,
}

impl 技巧缓存 {
    pub fn 获取(&self, id: u32) -> Option<&技巧> {
        self.技巧.get(&id)
    }

    /// 技巧名称，查不到返回 "技巧 #{id}"
    pub fn 名称(&self, id: u32) -> String {
        self.技巧
            .get(&id)
            .map(|t| t.名称.clone())
            .unwrap_or_else(|| format!("技巧 #{id}"))
    }

    /// 怒气消耗，查不到返回 0（视为可免费使用；出招面板查不到时按禁用处理见调用方）
    pub fn 怒气消耗(&self, id: u32) -> u32 {
        self.技巧.get(&id).map(|t| t.怒气消耗).unwrap_or(0)
    }
}

/// 从 data/生灵.db 加载技巧缓存（客户端侧轻量缓存；逻辑与旧 gui.rs `加载技巧缓存` 同源，
/// 按新架构 Resource 承载。SQL 列序：id, 名称, 类型, 攻击性, 精准度, 怒气消耗, 属相, 作用）
pub fn 加载技巧缓存(路径: &str) -> 技巧缓存 {
    let mut 缓存 = 技巧缓存::default();
    match rusqlite::Connection::open_with_flags(路径, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY) {
        Ok(连接) => {
            if let Ok(mut 语句) = 连接.prepare("SELECT id, 名称, 类型, 攻击性, 精准度, 怒气消耗, 属相, 作用 FROM 技巧") {
                if let Ok(行迭代器) = 语句.query_map([], |行| {
                    let id: u32 = 行.get(0)?;
                    let 名称: String = 行.get(1)?;
                    let 类型字符串: String = 行.get(2)?;
                    let 攻击性: u32 = 行.get(3)?;
                    let 精准度字符串: String = 行.get(4)?;
                    let 怒气消耗: u32 = 行.get(5)?;
                    let 属相字符串: Option<String> = 行.get(6)?;
                    let 作用字符串: String = 行.get(7)?;
                    Ok((id, 名称, 类型字符串, 攻击性, 精准度字符串, 怒气消耗, 属相字符串, 作用字符串))
                }) {
                    for 行结果 in 行迭代器.flatten() {
                        let 类型 = match 行结果.2.as_str() {
                            "攻法物理" => 技巧类型::攻法物理,
                            "攻法能量" => 技巧类型::攻法能量,
                            "必杀" => 技巧类型::必杀,
                            _ => 技巧类型::妙窍,
                        };
                        let 精准度 = if 行结果.4 == "*" {
                            精准度::必中
                        } else {
                            精准度::数值(行结果.4.parse().unwrap_or(85))
                        };
                        let 属相 = 行结果.6.as_ref().and_then(|s| 字符串转属相(s));
                        let 作用: 作用 = if 行结果.7.is_empty() {
                            作用 { 效果列表: vec![] }
                        } else {
                            toml::from_str(&行结果.7).unwrap_or(作用 { 效果列表: vec![] })
                        };
                        缓存.技巧.insert(行结果.0, 技巧 {
                            id: 行结果.0,
                            名称: 行结果.1,
                            类型,
                            属相,
                            攻击性: 行结果.3,
                            精准度,
                            怒气消耗: 行结果.5,
                            作用,
                        });
                    }
                }
            }
        }
        Err(e) => log::warn!("客户端加载技巧缓存失败: {}", e),
    }
    log::info!("已加载 {} 个技巧定义", 缓存.技巧.len());
    缓存
}

// ═══════════════════════════════════════════
// Phase 5 overlay：注册页 / 昵称弹窗 / 玩家搜索页 / 初始生灵弹窗 / PVP 挑战邀请
// ═══════════════════════════════════════════

/// 注册页表单与提交状态（Phase 5；字段口径对齐旧 gui.rs 注册页字段）
#[derive(Resource, Default)]
pub struct 注册页面数据 {
    pub 邮箱: String,
    pub 密码: String,
    pub 确认密码: String,
    /// 注册请求在途（防重复提交；按钮禁用 + 「注册中…」）
    pub 注册中: bool,
    /// 内联错误消息（客户端校验失败 / 服务端注册失败原因；DANGER 红字展示）
    pub 错误消息: Option<String>,
    /// 密码掩码开关（眼睛按钮语义，HTML 主流密码组件）：true = 明文显示中（睁眼图标）
    pub 显示密码: bool,
    /// 确认密码掩码开关（眼睛按钮语义）：true = 明文显示中（睁眼图标）
    pub 确认显示密码: bool,
}

/// 昵称弹窗状态（全局 overlay；登录成功且用户信息昵称为空时强制触发）
#[derive(Resource, Default)]
pub struct 昵称弹窗数据 {
    /// 是否显示弹窗（触发检测系统置 true；昵称设置成功 / 断线 / 退出登录置 false）
    pub 显示弹窗: bool,
    /// 昵称输入（egui TextEdit 直接读写；触发时预填「玩家{id}」）
    pub 昵称: String,
    /// 内联错误消息（客户端校验 / 服务端昵称设置失败原因）
    pub 错误消息: Option<String>,
    /// 设置请求在途（防重复提交；确认按钮禁用 + 「设置中…」）
    pub 设置中: bool,
}

/// 玩家搜索页数据 — 提交式搜索（点击搜索才发请求；结果由 bridge 回填）
#[derive(Resource, Default)]
pub struct 搜索数据 {
    /// 搜索关键词（egui TextEdit 直接读写）
    pub 关键词: String,
    /// 搜索结果（服务端权威；`搜索玩家响应.结果列表` 回填）
    pub 结果: Vec<crate::common::types::玩家搜索结果>,
    /// 页面消息（发起挑战结果等；Toast 为主、此处作内联补充）
    pub 消息: Option<String>,
    /// 搜索请求在途（防重复提交；搜索按钮禁用 + 「搜索中…」）
    pub 搜索中: bool,
    /// 数据版本 — 每次响应 +1，搜索结果同步系统据此重建列表行
    pub 版本: u64,
}

/// 初始生灵选择弹窗状态（新账号 onboarding：登录后无参战生灵强制触发）
#[derive(Resource, Default)]
pub struct 初始生灵弹窗数据 {
    /// 是否显示弹窗（触发检测系统置 true；选择成功 / 断线置 false）
    pub 显示弹窗: bool,
    /// 选择请求在途（防重复点击；选项禁用 + 「正在获取生灵…」）
    pub 选择中: bool,
    /// 内联错误消息（服务端选择失败原因）
    pub 错误消息: Option<String>,
}

/// PVP 挑战邀请弹窗状态（接收方；发起方收 挑战已取消 由 bridge 直接 Toast）
#[derive(Resource)]
pub struct 挑战邀请数据 {
    /// 待处理的挑战邀请（bridge `挑战邀请` 事件填充；接受/拒绝/30s 超时清空）
    pub 邀请: Option<crate::common::types::挑战邀请信息>,
    /// 收到邀请的时刻（`std::time::Instant`）— 倒计时 30s 自动失效
    pub 收到时刻: std::time::Instant,
}

impl Default for 挑战邀请数据 {
    fn default() -> Self {
        Self {
            邀请: None,
            收到时刻: std::time::Instant::now(),
        }
    }
}
