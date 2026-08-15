use crate::client::gui::登录状态;
use crate::client::network_task::{GUI指令, 网络事件};
use crate::common::creature::字符串转属相;
use crate::common::types::{技巧, 属相, 生灵实例, 用户信息, 战斗规模};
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
    ///   （数量校验基准 = 选中参战/高亮，见 `pve_challenge.rs::发起PVE挑战`）；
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
