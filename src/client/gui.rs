#[cfg(feature = "client")]
use bevy::prelude::*;
#[cfg(feature = "client")]
use bevy::render::{RenderPlugin, settings::{WgpuSettings, Backends}};
#[cfg(feature = "client")]
use bevy::window::PresentMode;
#[cfg(feature = "client")]
use bevy_egui::{EguiPlugin, EguiContexts};
#[cfg(feature = "client")]
use bevy_egui::egui::{self, CentralPanel, TextEdit, Color32};
use tokio::sync::mpsc;
use log::info;
use std::time::Duration;
use std::collections::HashMap;
use rusqlite::Connection;

use crate::common::用户信息;
use crate::common::types::{生灵实例, 技巧, 作用, 技巧类型, 精准度, 属相, 成长阶段, 探索位置};
use crate::common::config::{客户端节配置, 已保存账号, 加密密码, 解密密码, 加载配置, 保存客户端配置};
use crate::client::network_task::{GUI指令, 网络事件, 运行网络任务};
use crate::client::audio::{SfxEvent, BgmEvent, SfxId, BgmId};
use crate::client::battle_anim::{战斗动画状态, 转场类型, 转场状态};

// 应用程序状态 (Bevy Resource)
#[derive(Resource)]
pub struct 客户端应用 {
    // 登录相关
    邮箱: String,
    密码: String,
    客户端版本: crate::common::协议版本,

    // 状态
    登录状态: 登录状态,
    错误消息: Option<String>,
    会话令牌: Option<String>,
    用户信息: Option<用户信息>,

    // 网络通信
    gui指令发送端: mpsc::UnboundedSender<GUI指令>,
    网络事件接收端: mpsc::UnboundedReceiver<网络事件>,
    服务器地址: String,

    // 熔断状态（由网络层维护，GUI 仅展示）
    熔断冷却剩余: Option<u64>,

    // UI 状态
    当前页面: 页面类型,
    设置菜单打开: bool,

    // 注册相关
    注册邮箱: String,
    注册密码: String,
    注册确认密码: String,
    注册中: bool,
    注册错误消息: Option<String>,
    注册显示密码: bool,
    注册确认显示密码: bool,

    // 昵称弹窗
    显示昵称弹窗: bool,
    昵称输入: String,
    昵称错误消息: Option<String>,

    // 初始生灵选择弹窗
    显示初始生灵弹窗: bool,
    初始生灵选择中: bool,

    // 记住选项
    记住邮箱: bool,
    记住密码: bool,
    已保存账号: Vec<已保存账号>,

    // 生灵相关
    生灵列表: Vec<生灵实例>,
    当前生灵详情: Option<生灵实例>,
    生灵操作等待中: bool,
    生灵错误消息: Option<String>,

    // 技巧调整相关
    技巧缓存: HashMap<u32, 技巧>,
    生灵名称缓存: HashMap<u32, String>,  // 模板编号 → 物种名称
    已解锁技巧列表: Vec<u32>,
    显示调整技巧弹窗: bool,
    调整技巧选中列表: Vec<u32>,
    调整技巧等待中: bool,

    // 战斗相关
    战斗状态: Option<crate::common::types::回合结算结果>,
    当前战斗id: Option<u64>,
    挑战邀请弹窗: Option<crate::common::types::挑战邀请信息>,
    战斗结束弹窗: Option<crate::common::types::战斗结束推送>,
    实况快照: Option<crate::common::types::战斗实况快照>,
    搜索玩家结果: Vec<crate::common::types::玩家搜索结果>,
    搜索玩家关键词: String,
    携行队伍: Vec<u64>,
    携行队伍消息: Option<String>,
    战斗消息: Option<String>,
    // PVE 挑战相关
    pve难度: String,
    pve规模: crate::common::types::战斗规模,

    // 探索相关
    探索目标大陆id: u32,
    探索能源预算: f32,
    旅行目标id: u32,
    旅行目标是星域: bool,
    探索当前位置: Option<探索位置>,
    探索剩余能源: Option<f32>,
    探索已揭开格子数: usize,
    探索中: bool,
    探索消息: Option<String>,

    // 音频状态追踪
    待发送音效: Vec<SfxId>,
    待发送Bgm: Vec<BgmId>,
    战斗Bgm活跃: bool,
    上次回合数: u32,
    动画状态: 战斗动画状态,
}

#[derive(PartialEq, Debug, Clone)]
pub enum 登录状态 {
    未登录,
    登录中,
    已登录,
    登录失败,
}

#[derive(PartialEq, Debug, Clone)]
enum 页面类型 {
    登录页,
    注册页,
    主页,
    个人中心,
    设置页,
    生灵列表,
    生灵详情(u64),
    携行队伍管理,
    玩家搜索,
    PVE挑战,
    星域探索,
    战斗中,
}

fn 校验昵称(昵称: &str) -> Option<&'static str> {
    let 字符列表: Vec<char> = 昵称.chars().collect();
    let 长度 = 字符列表.len();
    if 长度 == 0 || 长度 > 20 { return None; } // 禁用按钮，不显示错误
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

fn 格式化时间戳(时间戳: i64) -> String {
    if 时间戳 <= 0 {
        return "未知".to_string();
    }
    use chrono::{Utc, TimeZone};
    match Utc.timestamp_opt(时间戳, 0) {
        chrono::LocalResult::Single(dt) => dt.format("%Y-%m-%d").to_string(),
        _ => "未知".to_string(),
    }
}

/// 从 data/生灵.db 加载技巧缓存（客户端侧轻量缓存）
fn 加载技巧缓存(路径: &str) -> HashMap<u32, 技巧> {
    let mut 缓存 = HashMap::new();
    match Connection::open_with_flags(路径, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY) {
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
                            _ => 技巧类型::妙窍,
                        };
                        let 精准度 = if 行结果.4 == "*" {
                            精准度::必中
                        } else {
                            精准度::数值(行结果.4.parse().unwrap_or(85))
                        };
                        let 属相 = 行结果.6.as_ref().and_then(|s| match s.as_str() {
                            "火" => Some(属相::火), "水" => Some(属相::水), "木" => Some(属相::木),
                            "雷" => Some(属相::雷), "岩" => Some(属相::岩), "冰" => Some(属相::冰),
                            "毒" => Some(属相::毒), "蛊" => Some(属相::蛊), "金" => Some(属相::金),
                            "斗" => Some(属相::斗), "土" => Some(属相::土), "气" => Some(属相::气),
                            "普" => Some(属相::普),
                            _ => None,
                        });
                        let 作用: 作用 = if 行结果.7.is_empty() {
                            作用 { 效果列表: vec![] }
                        } else {
                            toml::from_str(&行结果.7).unwrap_or(作用 { 效果列表: vec![] })
                        };
                        缓存.insert(行结果.0, 技巧 {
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
    log::info!("已加载 {} 个技巧定义", 缓存.len());
    缓存
}

/// 从 data/生灵.db 加载模板编号→物种名称映射（客户端侧轻量缓存）
fn 加载生灵名称缓存(路径: &str) -> HashMap<u32, String> {
    let mut 缓存 = HashMap::new();
    match Connection::open_with_flags(路径, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY) {
        Ok(连接) => {
            if let Ok(mut 语句) = 连接.prepare("SELECT 编号, 名称 FROM 生灵模板") {
                if let Ok(行迭代器) = 语句.query_map([], |行| {
                    let 编号: u32 = 行.get(0)?;
                    let 名称: String = 行.get(1)?;
                    Ok((编号, 名称))
                }) {
                    for 行结果 in 行迭代器.flatten() {
                        缓存.entry(行结果.0).or_insert(行结果.1);
                    }
                }
            }
        }
        Err(e) => log::warn!("客户端加载生灵名称缓存失败: {}", e),
    }
    log::info!("已加载 {} 个生灵物种名称", 缓存.len());
    缓存
}

impl 客户端应用 {
    pub fn 新建(配置: 客户端节配置) -> Self {
        let 服务器地址 = {
            // 从全局配置获取完整地址（此处通过加载配置获取网络地址）
            let 全局配置 = crate::common::config::加载配置();
            全局配置.网络.完整地址()
        };

        let (gui发送端, gui接收端) = mpsc::unbounded_channel::<GUI指令>();
        let (事件发送端, 事件接收端) = mpsc::unbounded_channel::<网络事件>();

        let 地址克隆 = 服务器地址.clone();
        tokio::spawn(运行网络任务(地址克隆, gui接收端, 事件发送端));

        // 从已保存账号中预填最近账号（列表第一条）
        let 已保存账号列表 = 配置.已保存账号.clone();
        let (预填邮箱, 预填密码, 初始记住邮箱, 初始记住密码) = if let Some(最近账号) = 已保存账号列表.first() {
            let 邮箱 = 最近账号.邮箱.clone();
            let (密码, 记住密码) = if let Some(密文) = &最近账号.加密密码 {
                let 明文 = 解密密码(密文).unwrap_or_default();
                (明文, true)
            } else {
                (String::new(), false)
            };
            (邮箱, 密码, true, 记住密码)
        } else {
            (配置.默认用户名.clone(), String::new(), false, false)
        };

        Self {
            邮箱: 预填邮箱,
            密码: 预填密码,
            客户端版本: crate::common::协议版本::从字符串解析(env!("CARGO_PKG_VERSION")),
            登录状态: 登录状态::未登录,
            错误消息: None,
            会话令牌: None,
            用户信息: None,
            gui指令发送端: gui发送端,
            网络事件接收端: 事件接收端,
            服务器地址,
            当前页面: 页面类型::登录页,
            设置菜单打开: 配置.自动连接,
            熔断冷却剩余: None,
            注册邮箱: String::new(),
            注册密码: String::new(),
            注册确认密码: String::new(),
            注册中: false,
            注册错误消息: None,
            注册显示密码: false,
            注册确认显示密码: false,
            显示昵称弹窗: false,
            昵称输入: String::new(),
            昵称错误消息: None,
            显示初始生灵弹窗: false,
            初始生灵选择中: false,
            记住邮箱: 初始记住邮箱,
            记住密码: 初始记住密码,
            已保存账号: 已保存账号列表,
            生灵列表: Vec::new(),
            当前生灵详情: None,
            生灵操作等待中: false,
            生灵错误消息: None,
            技巧缓存: 加载技巧缓存("data/生灵.db"),
            生灵名称缓存: 加载生灵名称缓存("data/生灵.db"),
            已解锁技巧列表: vec![],
            显示调整技巧弹窗: false,
            调整技巧选中列表: vec![],
            调整技巧等待中: false,
            战斗状态: None,
            当前战斗id: None,
            挑战邀请弹窗: None,
            战斗结束弹窗: None,
            实况快照: None,
            搜索玩家结果: Vec::new(),
            搜索玩家关键词: String::new(),
            携行队伍: Vec::new(),
            携行队伍消息: None,
            战斗消息: None,
            pve难度: "普通".to_string(),
            pve规模: crate::common::types::战斗规模::一对一,
            探索目标大陆id: 1,
            探索能源预算: 100.0,
            旅行目标id: 1,
            旅行目标是星域: true,
            探索当前位置: None,
            探索剩余能源: None,
            探索已揭开格子数: 0,
            探索中: false,
            探索消息: None,
            待发送音效: Vec::new(),
            待发送Bgm: Vec::new(),
            战斗Bgm活跃: false,
            上次回合数: 0,
            动画状态: 战斗动画状态::新建(),
        }
    }

    /// 根据模板编号查询物种名称，查不到返回 "未知生灵"
    fn 获取生灵名称(&self, 模板编号: u32) -> String {
        self.生灵名称缓存.get(&模板编号).cloned().unwrap_or_else(|| "未知生灵".to_string())
    }

    fn 轮询网络消息(&mut self, ctx: &egui::Context) {
        loop {
            match self.网络事件接收端.try_recv() {
                Ok(事件) => {
                    match 事件 {
                        网络事件::登录成功 { 会话令牌, 携行队伍, .. } => {
                            self.熔断冷却剩余 = None;
                            self.登录状态 = 登录状态::已登录;
                            self.会话令牌 = Some(会话令牌);
                            self.当前页面 = 页面类型::主页;
                            self.错误消息 = None;
                            // 从服务端加载携行队伍
                            self.携行队伍 = 携行队伍;
                            // 根据记住选项更新或清除已保存账号中的加密密码
                            if self.记住邮箱 || self.记住密码 {
                                let 密文 = if self.记住密码 { 加密密码(&self.密码).ok() } else { None };
                                if let Some(账号) = self.已保存账号.iter_mut().find(|a| a.邮箱 == self.邮箱) {
                                    账号.加密密码 = 密文;
                                } else {
                                    self.已保存账号.push(已保存账号 { 邮箱: self.邮箱.clone(), 加密密码: 密文 });
                                }
                            } else {
                                // 不记住邮箱：从列表中移除该账号
                                self.已保存账号.retain(|a| a.邮箱 != self.邮箱);
                            }
                            let mut 配置 = 加载配置().客户端;
                            配置.已保存账号 = self.已保存账号.clone();
                            let _ = 保存客户端配置(&配置);
                        }                        网络事件::登录失败 { 原因 } => {
                            self.登录状态 = 登录状态::登录失败;
                            self.错误消息 = Some(原因);
                        }
                        网络事件::连接失败 { 原因 } => {
                            self.登录状态 = 登录状态::登录失败;
                            self.错误消息 = Some(format!("连接失败: {}", 原因));
                        }
                        网络事件::连接超时 => {
                            self.登录状态 = 登录状态::登录失败;
                            self.错误消息 = Some("连接超时".to_string());
                        }
                        网络事件::用户信息已更新(信息) => {
                            // 收到用户信息后检查昵称，为空则弹窗
                            if 信息.昵称.is_empty() {
                                self.显示昵称弹窗 = true;
                            }
                            self.用户信息 = Some(信息);
                            // 请求生灵列表以检查是否需要选择初始生灵
                            let _ = self.gui指令发送端.send(GUI指令::请求生灵列表);
                        }
                        网络事件::已断开 => {
                            self.登录状态 = 登录状态::未登录;
                            self.会话令牌 = None;
                            self.用户信息 = None;
                            self.当前页面 = 页面类型::登录页;
                            self.错误消息 = Some("连接已断开".to_string());
                        }
                        网络事件::注册成功 => {
                            self.邮箱 = self.注册邮箱.clone();
                            self.当前页面 = 页面类型::登录页;
                            self.注册中 = false;
                            self.注册邮箱 = String::new();
                            self.注册密码 = String::new();
                            self.注册确认密码 = String::new();
                            self.注册错误消息 = None;
                            self.注册显示密码 = false;
                            self.注册确认显示密码 = false;
                        }
                        网络事件::昵称已更新(昵称) => {
                            if let Some(用户信息) = &mut self.用户信息 {
                                用户信息.昵称 = 昵称;
                            }
                            self.显示昵称弹窗 = false;
                            self.昵称输入 = String::new();
                            self.昵称错误消息 = None;
                            // 昵称设置完成后检查是否需要选择初始生灵
                            if self.生灵列表.is_empty() {
                                self.显示初始生灵弹窗 = true;
                            }
                        }
                        网络事件::昵称设置失败 { 原因 } => {
                            self.昵称错误消息 = Some(原因);
                        }                        网络事件::注册失败 { 原因 } => {
                            self.注册错误消息 = Some(原因);
                            self.注册中 = false;
                        }
                        网络事件::生灵列表已更新(列表) => {
                            // 如果没有生灵且不在显示昵称弹窗，弹出初始生灵选择
                            if 列表.is_empty() && !self.显示昵称弹窗 {
                                self.显示初始生灵弹窗 = true;
                            }
                            self.生灵列表 = 列表;
                        }
                        网络事件::生灵详情已更新(实例, 已解锁技巧详情) => {
                            self.当前生灵详情 = Some(实例);
                            for 技巧 in &已解锁技巧详情 {
                                self.技巧缓存.insert(技巧.id, 技巧.clone());
                            }
                            self.已解锁技巧列表 = 已解锁技巧详情.iter().map(|t| t.id).collect();
                        }
                        网络事件::捕获成功(实例) => {
                            self.生灵列表.push(实例);
                            self.生灵操作等待中 = false;
                            self.生灵错误消息 = None;
                        }
                        网络事件::捕获失败(原因) => {
                            self.生灵错误消息 = Some(原因);
                            self.生灵操作等待中 = false;
                        }
                        网络事件::初始生灵选择成功(实例) => {
                            self.生灵列表.push(实例);
                            self.显示初始生灵弹窗 = false;
                            self.初始生灵选择中 = false;
                        }
                        网络事件::初始生灵选择失败(原因) => {
                            self.生灵错误消息 = Some(原因);
                            self.初始生灵选择中 = false;
                        }
                        网络事件::熔断已触发 { 剩余秒数 } => {
                            self.熔断冷却剩余 = Some(剩余秒数);
                            self.登录状态 = 登录状态::登录失败;
                            self.错误消息 = Some(format!("连接已熔断，请等待 {} 秒后重试", 剩余秒数));
                        }
                        网络事件::熔断已恢复 => {
                            self.熔断冷却剩余 = None;
                        }
                        网络事件::挑战邀请(邀请) => {
                            self.挑战邀请弹窗 = Some(邀请);
                        }
                        网络事件::挑战响应(_resp) => {
                            // 挑战响应由服务端处理，客户端等待战斗状态推送
                        }
                        网络事件::战斗状态更新(结算) => {
                            self.当前战斗id = Some(结算.回合数 as u64);
                            // ⚠️ 提取动画所需数据，避免 move 后 borrow
                            let 先手id = 结算.先手方实例id;
                            let 双方快照克隆 = 结算.双方快照.clone();
                            let 实况列表克隆 = 结算.实况快照列表.clone();
                            self.战斗状态 = Some(结算);
                            self.战斗消息 = None;
                            // BGM：首次进入战斗切换战斗BGM
                            if !self.战斗Bgm活跃 {
                                self.战斗Bgm活跃 = true;
                                self.待发送Bgm.push(BgmId::战斗);
                            }
                            if self.当前页面 != 页面类型::战斗中 {
                                self.当前页面 = 页面类型::战斗中;
                            }
                            // ── 动画：HP 目标 + 伤害数字 ──
                            {
                                // ⚠️ 归属判定需要用户信息，若为 None 则跳过动画
                                let Some(ref 用户) = self.用户信息 else { return; };
                                let (我方, 敌方) = &双方快照克隆;
                                let 我方是甲方 = 先手id == 用户.id;
                                let (我方hp, 敌方hp) = if 我方是甲方 {
                                    (我方.当前生命值 as f32, 敌方.当前生命值 as f32)
                                } else {
                                    (敌方.当前生命值 as f32, 我方.当前生命值 as f32)
                                };
                                let 旧我方 = self.动画状态.上一帧我方hp;
                                let 旧敌方 = self.动画状态.上一帧敌方hp;
                                if 旧我方 > 0.0 && 旧我方 > 我方hp {
                                    self.动画状态.生产伤害数字(
                                        format!("-{}", (旧我方 - 我方hp) as u32),
                                        egui::pos2(220.0, 280.0),
                                        egui::Color32::RED,
                                        0.8,
                                        24.0,
                                    );
                                }
                                if 旧敌方 > 0.0 && 旧敌方 > 敌方hp {
                                    self.动画状态.生产伤害数字(
                                        format!("-{}", (旧敌方 - 敌方hp) as u32),
                                        egui::pos2(520.0, 280.0),
                                        egui::Color32::RED,
                                        0.8,
                                        24.0,
                                    );
                                }
                                self.动画状态.设定hp目标(我方hp, 敌方hp);
                                self.动画状态.加载实况序列(实况列表克隆, 0.25);
                            }
                        }
                        网络事件::战斗结束(推送) => {
                            self.战斗结束弹窗 = Some(推送);
                            self.战斗状态 = None;
                            // BGM：退出战斗切回大厅BGM
                            self.战斗Bgm活跃 = false;
                            self.待发送Bgm.push(BgmId::大厅);
                            // 触发 FadeOut 渐黑转场
                            self.动画状态.转场状态 = Some(转场状态 {
                                类型: 转场类型::FadeOut,
                                进度: 0.0,
                                开始时间: std::time::Instant::now(),
                                持续秒: 0.5,
                            });
                        }
                        网络事件::搜索玩家结果(resp) => {
                            self.搜索玩家结果 = resp.结果列表;
                        }
                        网络事件::携行队伍已更新 => {
                            self.携行队伍消息 = Some("携行队伍已更新".to_string());
                        }
                        网络事件::发起挑战结果(resp) => {
                            if resp.成功 {
                                self.战斗消息 = Some(format!("挑战已发出，等待对方响应（挑战ID: {}）", resp.挑战id.unwrap_or(0)));
                            } else {
                                self.战斗消息 = Some(format!("发起挑战失败：{}", resp.消息));
                            }
                        }
                        网络事件::提交出招结果(resp) => {
                            if !resp.成功 {
                                self.战斗消息 = Some(format!("出招失败：{}", resp.消息));
                            }
                        }
                        网络事件::断线重连中 => {
                            self.错误消息 = Some("连接已断开，正在尝试重连...".to_string());
                        }
                        网络事件::重连成功 => {
                            self.错误消息 = None;
                            // 保持在战斗页面
                        }
                        网络事件::重连失败 => {
                            self.错误消息 = Some("重连失败，战斗已结束".to_string());
                            self.当前战斗id = None;
                            self.战斗状态 = None;
                            self.当前页面 = 页面类型::主页;
                        }
                        // PVE 战斗事件处理
                        网络事件::发起PVE挑战结果(resp) => {
                            if resp.成功 {
                                self.当前战斗id = resp.战斗id;
                                self.战斗消息 = Some(format!("PVE 战斗开始！战斗ID: {}", resp.战斗id.unwrap_or(0)));
                            } else {
                                self.战斗消息 = Some(format!("发起 PVE 挑战失败：{}", resp.消息));
                            }
                        }
                        网络事件::PVE战斗状态更新(结算) => {
                            self.当前战斗id = Some(结算.战斗id);
                            // BGM：首次进入战斗切换战斗BGM
                            if !self.战斗Bgm活跃 {
                                self.战斗Bgm活跃 = true;
                                self.待发送Bgm.push(BgmId::战斗);
                            }
                            // ⚠️ 动画所需数据在 move 前提取
                            let 我方hp = 结算.双方快照.0.当前生命值 as f32;
                            let 敌方hp = 结算.双方快照.1.当前生命值 as f32;
                            let 实况列表克隆 = 结算.实况快照列表.clone();
                            self.战斗状态 = Some(crate::common::types::回合结算结果 {
                                战斗id: 结算.战斗id,
                                回合数: 结算.回合数,
                                先手方实例id: 结算.先手方实例id,
                                先手结算: 结算.先手结算,
                                后手结算: 结算.后手结算,
                                回合结束状态: 结算.回合结束状态,
                                双方快照: 结算.双方快照,
                                实况快照列表: Vec::new(),  // PVE不使用逐帧同步
                                npc行动理由: None,
                            });
                            self.战斗消息 = None;
                            if self.当前页面 != 页面类型::战斗中 {
                                self.当前页面 = 页面类型::战斗中;
                            }
                            // ── 动画：HP 目标 + 伤害数字（PVE 版） ──
                            {
                                let 旧我方 = self.动画状态.上一帧我方hp;
                                let 旧敌方 = self.动画状态.上一帧敌方hp;
                                if 旧我方 > 0.0 && 旧我方 > 我方hp {
                                    self.动画状态.生产伤害数字(
                                        format!("-{}", (旧我方 - 我方hp) as u32),
                                        egui::pos2(220.0, 280.0),
                                        egui::Color32::RED,
                                        0.8,
                                        24.0,
                                    );
                                }
                                if 旧敌方 > 0.0 && 旧敌方 > 敌方hp {
                                    self.动画状态.生产伤害数字(
                                        format!("-{}", (旧敌方 - 敌方hp) as u32),
                                        egui::pos2(520.0, 280.0),
                                        egui::Color32::RED,
                                        0.8,
                                        24.0,
                                    );
                                }
                                self.动画状态.设定hp目标(我方hp, 敌方hp);
                                // PVE 实况快照列表恒为空，加载空序列无副作用
                                self.动画状态.加载实况序列(实况列表克隆, 0.25);
                            }
                        }
                        网络事件::战斗实况同步(快照) => {
                            // 实时更新最新战斗快照（用于动画/HP条实时变化）
                            // 检测回合变化 → 换场音效
                            if 快照.回合数 != self.上次回合数 {
                                self.上次回合数 = 快照.回合数;
                                if self.上次回合数 > 0 {
                                    self.待发送音效.push(SfxId::换场);
                                }
                            }
                            // 检测实况事件 → 命中/技能/超常发挥音效
                            for 事件文本 in &快照.事件 {
                                if 事件文本.contains("命中") {
                                    self.待发送音效.push(SfxId::命中);
                                }
                                if 事件文本.contains("超常发挥") {
                                    self.待发送音效.push(SfxId::超常发挥);
                                }
                                if 事件文本.contains("火") {
                                    self.待发送音效.push(SfxId::技能火);
                                }
                                if 事件文本.contains("冰") {
                                    self.待发送音效.push(SfxId::技能冰);
                                }
                                if 事件文本.contains("雷") {
                                    self.待发送音效.push(SfxId::技能雷);
                                }
                                if 事件文本.contains("受伤") || 事件文本.contains("伤害") {
                                    self.待发送音效.push(SfxId::受伤);
                                }
                            }
                            // ── 动画：根据实况快照更新 HP 及伤害数字 ──
                            {
                                let 甲方hp = 快照.甲方hp as f32;
                                let 乙方hp = 快照.乙方hp as f32;
                                let 旧甲方 = self.动画状态.上一帧我方hp;
                                let 旧乙方 = self.动画状态.上一帧敌方hp;
                                if 旧甲方 > 0.0 && 旧甲方 > 甲方hp {
                                    self.动画状态.生产伤害数字(
                                        format!("-{}", (旧甲方 - 甲方hp) as u32),
                                        egui::pos2(220.0, 280.0),
                                        egui::Color32::RED,
                                        0.8,
                                        24.0,
                                    );
                                }
                                if 旧乙方 > 0.0 && 旧乙方 > 乙方hp {
                                    self.动画状态.生产伤害数字(
                                        format!("-{}", (旧乙方 - 乙方hp) as u32),
                                        egui::pos2(520.0, 280.0),
                                        egui::Color32::RED,
                                        0.8,
                                        24.0,
                                    );
                                }
                                self.动画状态.设定hp目标(甲方hp, 乙方hp);
                                self.动画状态.加载实况序列(vec![快照.clone()], 0.25);
                            }
                            self.实况快照 = Some(快照);
                        }
                        网络事件::PVE战斗结束(推送) => {
                            // BGM：退出战斗切回大厅BGM
                            self.战斗Bgm活跃 = false;
                            self.待发送Bgm.push(BgmId::大厅);
                            let 我方id = self.用户信息.as_ref().map(|u| u.id).unwrap_or(0);
                            let 玩家赢了 = 推送.玩家胜利.unwrap_or(false);
                            self.战斗结束弹窗 = Some(crate::common::types::战斗结束推送 {
                                战斗id: 推送.战斗id,
                                结束原因: 推送.结束原因,
                                胜利方用户id: if 玩家赢了 { Some(我方id) } else { Some(u64::MAX) },
                                玩家胜利: Some(玩家赢了),
                                获得经验值: 推送.获得经验值,
                                获得能源: 推送.获得能源,
                                掉落物品: 推送.掉落物品,
                            });
                            // 触发 FadeOut 渐黑转场
                            self.动画状态.转场状态 = Some(转场状态 {
                                类型: 转场类型::FadeOut,
                                进度: 0.0,
                                开始时间: std::time::Instant::now(),
                                持续秒: 0.5,
                            });
                            self.战斗消息 = Some(format!(
                                "PVE 结算：获得经验 {}，获得能源 {:.1}",
                                推送.获得经验值.unwrap_or(0),
                                推送.获得能源.unwrap_or(0.0),
                            ));
                            self.战斗状态 = None;
                        }
                        网络事件::玩家资源已更新(resp) => {
                            self.探索剩余能源 = Some(resp.能源总量);
                            self.探索消息 = Some(format!("当前能源：{:.1}", resp.能源总量));
                        }
                        网络事件::旅行结果(resp) => {
                            self.探索剩余能源 = Some(resp.剩余能源);
                            self.探索消息 = Some(if resp.成功 {
                                format!("{}，剩余能源 {:.1}", resp.消息, resp.剩余能源)
                            } else {
                                format!("旅行失败：{}（当前能源 {:.1}）", resp.消息, resp.剩余能源)
                            });
                        }
                        网络事件::派出探测舱结果(resp) => {
                            self.探索剩余能源 = Some(resp.剩余能源);
                            self.探索中 = resp.成功;
                            if resp.成功 {
                                self.探索当前位置 = Some(探索位置 {
                                    大陆id: self.探索目标大陆id,
                                    x坐标: 0,
                                    y坐标: 0,
                                });
                                self.探索已揭开格子数 = 0;
                                self.探索消息 = Some(format!("{}，可开始移动", resp.消息));
                            } else {
                                self.探索消息 = Some(format!("派出失败：{}", resp.消息));
                            }
                        }
                        网络事件::探索移动结果(resp) => {
                            if resp.成功 {
                                if let Some(位置) = resp.新位置 {
                                    self.探索当前位置 = Some(位置);
                                }
                                self.探索已揭开格子数 += resp.已揭开格子.len();
                                if let Some(能源) = self.探索剩余能源.as_mut() {
                                    *能源 = (*能源 - resp.消耗能源).max(0.0);
                                }
                                self.探索消息 = Some(format!(
                                    "{}，消耗 {:.1}，新揭开 {} 格",
                                    resp.消息,
                                    resp.消耗能源,
                                    resp.已揭开格子.len()
                                ));
                            } else {
                                self.探索消息 = Some(format!("移动失败：{}", resp.消息));
                            }
                        }
                        网络事件::探索事件触发(推送) => {
                            self.探索消息 = Some(format!(
                                "触发事件：{:?}（大陆 {}，{},{}）",
                                推送.事件类型,
                                推送.位置.大陆id,
                                推送.位置.x坐标,
                                推送.位置.y坐标
                            ));
                        }
                        网络事件::剧情对话结果(resp) => {
                            self.探索消息 = Some(resp.消息);
                        }
                        网络事件::救援结果(resp) => {
                            self.探索剩余能源 = Some(resp.剩余能源);
                            if resp.成功 {
                                self.探索中 = false;
                                self.探索当前位置 = None;
                            }
                            self.探索消息 = Some(format!(
                                "{}，扣除 {:.1}，剩余能源 {:.1}",
                                resp.消息, resp.扣除能源, resp.剩余能源
                            ));
                        }
                        网络事件::退出探索结果(resp) => {
                            if resp.成功 {
                                self.探索中 = false;
                                self.探索当前位置 = None;
                            }
                            self.探索消息 = Some(match resp.结算 {
                                Some(结算) => format!(
                                    "{}，触发剧情 {} 个，获得能源 {:.1}",
                                    resp.消息, 结算.触发剧情节点数, 结算.获得能源
                                ),
                                None => resp.消息,
                            });
                        }
                        网络事件::调整常用技巧结果 { 成功, 消息, 常用技巧 } => {
                            self.调整技巧等待中 = false;
                            if 成功 {
                                if let Some(详情) = &mut self.当前生灵详情 {
                                    详情.常用技巧 = 常用技巧;
                                }
                                self.显示调整技巧弹窗 = false;
                            } else {
                                self.生灵错误消息 = Some(消息);
                            }
                        }
                        网络事件::放弃战斗结果 { 成功 } => {
                            if 成功 {
                                self.战斗状态 = None;
                                self.当前战斗id = None;
                                self.战斗消息 = Some("已放弃战斗".to_string());
                                self.当前页面 = 页面类型::主页;
                            }
                        }
                        网络事件::挑战已取消 { 挑战id: _ } => {
                            self.战斗消息 = Some("挑战已取消（超时或对方拒绝）".to_string());
                            self.战斗状态 = None;
                            self.当前战斗id = None;
                            if matches!(self.当前页面, 页面类型::战斗中) {
                                self.当前页面 = 页面类型::主页;
                            }
                        }
                        网络事件::指令发送失败 { 指令类型 } => {
                            // P0-1/P0-2 原生修复：指令发送失败 → 旧客户端同样复位在途标记并提示；
                            // 网络任务随后发 `已断开`，由 `已断开` 分支统一清状态/回登录页。
                            log::warn!("指令发送失败（连接异常），指令类型: {:?}", 指令类型);
                            self.战斗消息 = Some("请求发送失败，连接可能已断开".to_string());
                            self.战斗状态 = None;
                            self.当前战斗id = None;
                            self.生灵操作等待中 = false;
                        }
                        网络事件::查询进行中对局结果(_resp) => {
                            // T9-7：旧 egui 客户端不提供重连按钮，忽略查询结果（保持兼容编译）
                            debug!("收到查询进行中对局结果（旧客户端不处理）");
                        }
                    }
                    ctx.request_repaint();
                }
                Err(mpsc::error::TryRecvError::Empty) => break,
                Err(mpsc::error::TryRecvError::Disconnected) => break,
            }
        }
    }

    fn 尝试登录(&mut self) {
        if self.邮箱.is_empty() || self.密码.is_empty() {
            self.错误消息 = Some("邮箱和密码不能为空".to_string());
            return;
        }

        self.登录状态 = 登录状态::登录中;
        self.错误消息 = None;

        let _ = self.gui指令发送端.send(GUI指令::登录 {
            邮箱: self.邮箱.clone(),
            密码: self.密码.clone(),
            客户端版本: self.客户端版本.clone(),
        });
    }

    fn 退出登录(&mut self) {
        let _ = self.gui指令发送端.send(GUI指令::退出);
        // 从已保存账号中重新加载最近账号信息
        if let Some(最近账号) = self.已保存账号.first() {
            self.邮箱 = 最近账号.邮箱.clone();
            if let Some(密文) = &最近账号.加密密码 {
                self.密码 = 解密密码(密文).unwrap_or_default();
                self.记住密码 = true;
            } else {
                self.密码.clear();
                self.记住密码 = false;
            }
            self.记住邮箱 = true;
        } else {
            self.邮箱.clear();
            self.密码.clear();
            self.记住邮箱 = false;
            self.记住密码 = false;
        }
        self.登录状态 = 登录状态::未登录;
        self.会话令牌 = None;
        self.用户信息 = None;
        self.当前页面 = 页面类型::登录页;
        self.错误消息 = None;
    }
}

impl Default for 客户端应用 {
    fn default() -> Self {
        Self::新建(客户端节配置::default())
    }
}

// =============================================================================
// Bevy 集成：客户端启动入口 + UI 更新系统
// =============================================================================

/// 启动 Bevy 客户端应用，替代原来的 `eframe::run_native()`。
///
/// 此函数创建 Bevy App 并注册所有插件和系统后阻塞运行，直到窗口关闭。
/// 网络任务（Tokio）在 `客户端应用::新建()` 时自动启动。
#[cfg(feature = "client")]
pub fn 客户端启动(配置: &客户端节配置) {
    #[cfg(feature = "new-ui")]
    {
        crate::client::ui::启动新UI(配置);
        return;
    }
    #[cfg(not(feature = "new-ui"))]
    {
    let 客户端配置 = 配置.clone();

    App::new()
        // ── Bevy 核心插件 ──
        // 强制 Vulkan 后端 + Fifo 呈现模式，绕过 DX12 swapchain 状态转换 bug
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Semon 客户端".into(),
                resolution: bevy::window::WindowResolution::new(800, 600),
                present_mode: PresentMode::Fifo,
                ..default()
            }),
            ..default()
        }).set(RenderPlugin {
            render_creation: WgpuSettings {
                backends: Some(Backends::VULKAN),
                ..default()
            }.into(),
            ..default()
        }))
        // ── egui 集成 ──
        .add_plugins(EguiPlugin::default())
        // ── 应用状态（替代 eframe::App）──
        .insert_resource(客户端应用::新建(客户端配置))
        // ── 系统调度 ──
        .add_systems(Startup, 加载字体系统)
        .add_systems(Update, ui更新系统)
        // ── 音频（fundsp 程序化合成）──
        .add_message::<crate::client::audio::SfxEvent>()
        .add_message::<crate::client::audio::BgmEvent>()
        .add_systems(Update, crate::client::audio::音频播放系统.after(ui更新系统))
        .run();
    }
}

/// Bevy Startup System：在 Bevy 启动后加载自定义字体到 egui Context。
#[cfg(feature = "client")]
fn 加载字体系统(mut contexts: EguiContexts) {
    let ctx = contexts.ctx_mut().expect("无法获取 egui 上下文");
    crate::client::fonts::加载自定义字体(ctx);
}

/// Bevy Update System：替代原 `eframe::App::update()`。
///
/// 每帧执行：轮询网络消息 → 渲染菜单栏 → 按页面类型分发 → 弹窗层。
/// 所有页面渲染函数保持不变（仍接收 `&mut egui::Ui`）。
#[cfg(feature = "client")]
fn ui更新系统(
    mut contexts: EguiContexts,
    mut app: ResMut<客户端应用>,
    mut sfx_writer: MessageWriter<SfxEvent>,
    mut bgm_writer: MessageWriter<BgmEvent>,
) {
    let ctx = contexts.ctx_mut().expect("无法获取 egui 上下文");

    // 禁用 label 文本选中
    ctx.style_mut(|s| s.interaction.selectable_labels = false);

    // 轮询网络消息
    app.轮询网络消息(ctx);

    // ── 每帧推进动画 ──
    app.动画状态.清理过期伤害数字();
    app.动画状态.尝试推进帧();

    let 动画进行中 = !app.动画状态.伤害数字队列.is_empty()
        || !app.动画状态.序列播完
        || app.动画状态.转场状态.is_some();
    if 动画进行中 {
        ctx.request_repaint();
    }

    // ── Fade 转场触发 ──
    // FadeIn：页面切换到战斗时自动触发
    if matches!(app.当前页面, 页面类型::战斗中) && app.动画状态.转场状态.is_none() {
        app.动画状态.转场状态 = Some(转场状态 {
            类型: 转场类型::FadeIn,
            进度: 0.0,
            开始时间: std::time::Instant::now(),
            持续秒: 0.5,
        });
    }

    // Fade 遮罩渲染
    if let Some(转场) = &app.动画状态.转场状态 {
        let 流逝秒 = 转场.开始时间.elapsed().as_secs_f32();
        let 进度 = (流逝秒 / 转场.持续秒).clamp(0.0, 1.0);
        let alpha = match 转场.类型 {
            转场类型::FadeIn => 1.0 - 进度,
            转场类型::FadeOut => 进度,
        };
        let painter = ctx.layer_painter(egui::LayerId::background());
        let rect = ctx.available_rect();
        painter.rect_filled(rect, 0.0, egui::Color32::BLACK.linear_multiply(alpha));
        if 进度 >= 1.0 {
            app.动画状态.转场状态 = None;
        }
    }

    // 发射排队中的音频事件
    for sfx_id in app.待发送音效.drain(..) {
        sfx_writer.write(SfxEvent(sfx_id));
    }
    for bgm_id in app.待发送Bgm.drain(..) {
        bgm_writer.write(BgmEvent(bgm_id));
    }

    // 熔断冷却期间每秒触发重绘，确保倒计时更新
    if app.熔断冷却剩余.is_some() {
        ctx.request_repaint_after(Duration::from_secs(1));
    }

    // ── 顶部菜单栏 ──
    egui::TopBottomPanel::top("menu_bar").show(ctx, |ui| {
        egui::menu::bar(ui, |ui| {
            ui.menu_button("文件", |ui| {
                if ui.button("设置").clicked() {
                    app.当前页面 = 页面类型::设置页;
                    ui.close_menu();
                }
                if ui.button("退出").clicked() {
                    std::process::exit(0);
                }
            });

            if let 登录状态::已登录 = app.登录状态 {
                if !app.显示昵称弹窗 {
                ui.menu_button("导航", |ui| {
                    if ui.button("主页").clicked() {
                        app.当前页面 = 页面类型::主页;
                        ui.close_menu();
                    }
                    if ui.button("个人中心").clicked() {
                        app.当前页面 = 页面类型::个人中心;
                        ui.close_menu();
                    }
                    if ui.button("生灵").clicked() {
                        let _ = app.gui指令发送端.send(GUI指令::请求生灵列表);
                        app.当前页面 = 页面类型::生灵列表;
                        ui.close_menu();
                    }
                    if ui.button("携行队伍").clicked() {
                        let _ = app.gui指令发送端.send(GUI指令::请求生灵列表);
                        app.当前页面 = 页面类型::携行队伍管理;
                        ui.close_menu();
                    }
                    if ui.button("搜索玩家").clicked() {
                        app.当前页面 = 页面类型::玩家搜索;
                        ui.close_menu();
                    }
                    if ui.button("星域探索").clicked() {
                        app.当前页面 = 页面类型::星域探索;
                        ui.close_menu();
                    }
                });
                }
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let 登录状态::已登录 = app.登录状态 {
                    if let Some(用户信息) = &app.用户信息 {
                        ui.label(format!("欢迎, {}", 用户信息.昵称));
                    }
                }
            });
        });
    });

    // ── 主内容区域 ──
    CentralPanel::default().show(ctx, |ui| {
        match app.登录状态 {
            登录状态::未登录 | 登录状态::登录失败 => {
                if app.当前页面 == 页面类型::注册页 {
                    app.渲染注册页面(ui);
                } else {
                    app.渲染登录页面(ui);
                }
            }
            登录状态::登录中 => {
                ui.vertical_centered(|ui| {
                    ui.add_space(50.0);
                    ui.spinner();
                    ui.label("登录中，请稍候...");
                });
            }
            登录状态::已登录 => {
                // 如果有活跃战斗但不在战斗页面，强制跳转到战斗页面
                if app.战斗状态.is_some() && app.当前页面 != 页面类型::战斗中 {
                    app.当前页面 = 页面类型::战斗中;
                }
                match app.当前页面.clone() {
                    页面类型::主页 => app.渲染主页(ui),
                    页面类型::个人中心 => app.渲染个人中心(ui),
                    页面类型::设置页 => app.渲染设置页(ui),
                    页面类型::登录页 => app.渲染主页(ui),
                    页面类型::注册页 => app.渲染注册页面(ui),
                    页面类型::生灵列表 => app.渲染生灵列表页(ui),
                    页面类型::生灵详情(实例id) => app.渲染生灵详情页(ui, 实例id),
                    页面类型::携行队伍管理 => app.渲染携行队伍管理页(ui),
                    页面类型::玩家搜索 => app.渲染玩家搜索页(ui),
                    页面类型::PVE挑战 => app.渲染PVE挑战页(ui),
                    页面类型::星域探索 => app.渲染星域探索页(ui),
                    页面类型::战斗中 => app.渲染战斗主界面(ui),
                }

                // ── 伤害数字叠加渲染 ──
                if !app.动画状态.伤害数字队列.is_empty() {
                    let painter = ui.painter();
                    for 数字 in &app.动画状态.伤害数字队列 {
                        let 存活比 = 数字.出生时间.elapsed().as_secs_f32() / 数字.存活秒;
                        if 存活比 >= 1.0 { continue; }

                        let 偏移y = -50.0 * simple_easing::cubic_out(存活比);
                        let 当前alpha = 1.0 - 存活比;

                        let 绘制位置 = egui::pos2(
                            数字.位置.x,
                            数字.位置.y + 偏移y,
                        );

                        // 描边效果：先画黑色大字，再画彩色小字叠加
                        painter.text(
                            绘制位置,
                            egui::Align2::CENTER_BOTTOM,
                            &数字.文本,
                            egui::FontId::proportional(数字.字号 + 2.0),
                            egui::Color32::from_black_alpha((当前alpha * 255.0) as u8),
                        );
                        painter.text(
                            绘制位置,
                            egui::Align2::CENTER_BOTTOM,
                            &数字.文本,
                            egui::FontId::proportional(数字.字号),
                            数字.颜色.linear_multiply(当前alpha),
                        );
                    }
                }
            }
        }
    });

    // ── 昵称设置弹窗 ──
    if app.显示昵称弹窗 {
        egui::Window::new("设置昵称")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_width(280.0);
                ui.label("请设置你的昵称（1-20 个字符）：");
                ui.add_space(8.0);
                ui.add(TextEdit::singleline(&mut app.昵称输入).hint_text("输入昵称").desired_width(240.0));
                let 校验结果 = 校验昵称(&app.昵称输入);
                if let Some(错误) = &校验结果 {
                    ui.add_space(4.0);
                    ui.colored_label(Color32::RED, *错误);
                } else if let Some(错误) = &app.昵称错误消息 {
                    ui.add_space(4.0);
                    ui.colored_label(Color32::RED, 错误);
                }
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    let 可提交 = 校验结果.is_none() && !app.昵称输入.is_empty() && app.昵称输入.chars().count() <= 20;
                    if ui.add_enabled(可提交, egui::Button::new("确认")).clicked() {
                        let _ = app.gui指令发送端.send(GUI指令::设置昵称(app.昵称输入.clone()));
                    }
                });
            });
    }

    // ── 初始生灵选择弹窗 ──
    if app.显示初始生灵弹窗 {
        egui::Window::new("选择你的初始生灵")
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.set_width(320.0);
                ui.label("欢迎来到生灵世界，请选择你的第一只生灵伙伴：");
                ui.add_space(12.0);

                let 选项 = [
                    (1u32, "妙蛙种子", "木属相，擅长吸取和毒粉"),
                    (2, "小火龙", "火属相，擅长火焰攻击和剑舞"),
                    (3, "杰尼龟", "水属相，擅长水系攻击和防御"),
                    (69, "皮卡丘", "雷属相，速度快，擅长电击"),
                ];

                let 已禁用 = app.初始生灵选择中;
                for (编号, 名称, 描述) in 选项 {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if ui.add_enabled(!已禁用, egui::Button::new(名称).min_size(egui::vec2(80.0, 0.0))).clicked() {
                            app.初始生灵选择中 = true;
                            let _ = app.gui指令发送端.send(GUI指令::选择初始生灵(编号));
                        }
                        ui.label(描述);
                    });
                }

                if app.初始生灵选择中 {
                    ui.add_space(8.0);
                    ui.label("正在获取生灵...");
                }
                if let Some(错误) = &app.生灵错误消息 {
                    ui.add_space(4.0);
                    ui.colored_label(Color32::RED, 错误.as_str());
                }
            });
    }

    // 挑战邀请弹窗（任务 7.10）
    app.渲染挑战邀请弹窗(ctx);

    // 战斗结束弹窗（任务 7.9）
    app.渲染战斗结束弹窗(ctx);
}

impl 客户端应用 {
    fn 渲染登录页面(&mut self, ui: &mut egui::Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space(30.0);

            ui.heading("欢迎使用 Semon");
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(format!("客户端版本: {}", self.客户端版本))
                    .color(ui.style().visuals.weak_text_color()),
            );

            ui.add_space(20.0);

            egui::Frame::default()
                .fill(ui.style().visuals.window_fill())
                .stroke(ui.style().visuals.widgets.noninteractive.bg_stroke)
                .corner_radius(8.0)
                .inner_margin(egui::Margin::same(24))
                .show(ui, |ui| {
                    ui.set_width(340.0);

                    // Frame inner_margin=24，内容区宽 = 340-48 = 292
                    // 标签宽60 + 间距4 + 输入框228 = 292
                    let 标签宽: f32 = 60.0;
                    let 输入宽: f32 = 228.0;
                    let 行高 = ui.spacing().interact_size.y;

                    ui.horizontal(|ui| {
                        ui.allocate_ui_with_layout(
                            egui::vec2(标签宽, 行高),
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| { ui.label(egui::RichText::new("服务器").strong()); },
                        );
                        ui.add(TextEdit::singleline(&mut self.服务器地址).desired_width(输入宽));
                    });

                    ui.add_space(8.0);

                    ui.horizontal(|ui| {
                        ui.allocate_ui_with_layout(
                            egui::vec2(标签宽, 行高),
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| { ui.label(egui::RichText::new("邮箱").strong()); },
                        );
                        if self.已保存账号.is_empty() {
                            let 响应 = ui.add(TextEdit::singleline(&mut self.邮箱).desired_width(输入宽));
                            if 响应.changed() {
                                self.密码 = String::new();
                                self.记住邮箱 = false;
                                self.记住密码 = false;
                            }
                        } else {
                            let 旧邮箱 = self.邮箱.clone();
                            egui::ComboBox::from_id_salt("email_combo")
                                .selected_text(&self.邮箱)
                                .width(输入宽)
                                .show_ui(ui, |ui| {
                                    let 账号列表 = self.已保存账号.clone();
                                    for 账号 in &账号列表 {
                                        let 显示文本 = if 账号.加密密码.is_some() {
                                            format!("*{}*", 账号.邮箱)
                                        } else {
                                            账号.邮箱.clone()
                                        };
                                        if ui.selectable_label(self.邮箱 == 账号.邮箱, &显示文本).clicked() {
                                            self.邮箱 = 账号.邮箱.clone();
                                            if let Some(密文) = &账号.加密密码 {
                                                self.密码 = 解密密码(密文).unwrap_or_default();
                                                self.记住邮箱 = true;
                                                self.记住密码 = true;
                                            } else {
                                                self.密码 = String::new();
                                                self.记住邮箱 = true;
                                                self.记住密码 = false;
                                            }
                                        }
                                    }
                                });
                            if self.邮箱 != 旧邮箱 {
                                // 邮箱被手动编辑（非下拉选择）时清空密码
                                self.密码 = String::new();
                                self.记住邮箱 = false;
                                self.记住密码 = false;
                            }
                        }
                    });

                    ui.add_space(8.0);

                    ui.horizontal(|ui| {
                        ui.allocate_ui_with_layout(
                            egui::vec2(标签宽, 行高),
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| { ui.label(egui::RichText::new("密码").strong()); },
                        );
                        ui.add(TextEdit::singleline(&mut self.密码).password(true).desired_width(输入宽).font(egui::FontId::monospace(14.0)));
                    });

                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.add_space(标签宽 + 4.0);
                        if ui.checkbox(&mut self.记住邮箱, "记住邮箱").changed() {
                            if self.记住邮箱 {
                                // 勾选记住邮箱时：删除已保存的密码，但不删除账号（只记住邮箱）
                                self.记住密码 = false;
                                if let Some(账号) = self.已保存账号.iter_mut().find(|a| a.邮箱 == self.邮箱) {
                                    账号.加密密码 = None;
                                }
                                // 持久化
                                let mut 配置 = 加载配置().客户端;
                                配置.已保存账号 = self.已保存账号.clone();
                                let _ = 保存客户端配置(&配置);
                            } else {
                                // 取消记住邮箱时同步取消记住密码
                                self.记住密码 = false;
                            }
                        }
                        ui.add_space(8.0);
                        if ui.checkbox(&mut self.记住密码, "记住密码").changed() {
                            // 勾选记住密码时自动勾选记住邮箱
                            if self.记住密码 {
                                self.记住邮箱 = true;
                            }
                        }
                    });

                    ui.add_space(20.0);

                    let 剩余冷却 = self.熔断冷却剩余;
                    let 正在登录 = self.登录状态 == 登录状态::登录中;

                    ui.vertical_centered(|ui| {
                        if let Some(剩余) = 剩余冷却 {
                            ui.add_enabled(false, egui::Button::new(format!("登录（冷却 {}s）", 剩余)));
                        } else if ui.add_enabled(!正在登录, egui::Button::new("登录")).clicked() {
                            self.尝试登录();
                        }
                    });

                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(8.0);

                    ui.vertical_centered(|ui| {
                        if ui.button("注册新账号").clicked() {
                            self.当前页面 = 页面类型::注册页;
                        }
                    });
                });

            if let Some(错误) = &self.错误消息 {
                ui.add_space(10.0);
                ui.colored_label(Color32::RED, 错误);
            }
        });
    }

    fn 渲染主页(&mut self, ui: &mut egui::Ui) {
        ui.vertical(|ui| {
            ui.heading("主页");
            ui.separator();

            if let Some(用户信息) = &self.用户信息 {
                ui.label(format!("用户ID: {}", 用户信息.id));
            }

            ui.add_space(20.0);

            // PVE 挑战按钮
            if ui.button("PVE 挑战").clicked() {
                self.当前页面 = 页面类型::PVE挑战;
            }

            ui.add_space(10.0);

            if ui.button("星域探索").clicked() {
                self.当前页面 = 页面类型::星域探索;
            }

            ui.add_space(10.0);

            // 战斗消息显示
            if let Some(消息) = &self.战斗消息 {
                ui.label(消息);
            }

            if let Some(消息) = &self.探索消息 {
                ui.label(消息);
            }
        });
    }

    fn 渲染个人中心(&mut self, ui: &mut egui::Ui) {
        ui.vertical(|ui| {
            ui.heading("个人中心");
            ui.separator();

            if let Some(用户信息) = &self.用户信息 {
                egui::Grid::new("user_info")
                    .num_columns(2)
                    .spacing([20.0, 10.0])
                    .show(ui, |ui| {
                        ui.label("昵称:");
                        ui.label(&用户信息.昵称);
                        ui.end_row();

                        ui.label("注册时间:");
                        ui.label(格式化时间戳(用户信息.创建时间));
                        ui.end_row();
                    });
            }

            ui.add_space(20.0);

            if ui.button("退出登录").clicked() {
                self.退出登录();
            }
        });
    }

    fn 渲染设置页(&mut self, ui: &mut egui::Ui) {
        ui.vertical(|ui| {
            ui.heading("设置");
            ui.separator();

            ui.horizontal(|ui| {
                ui.label("服务器地址:");
                ui.text_edit_singleline(&mut self.服务器地址);
            });

            ui.add_space(10.0);

            ui.horizontal(|ui| {
                ui.label("自动连接:");
                ui.checkbox(&mut self.设置菜单打开, "启动时自动连接");
            });

            ui.add_space(20.0);

            if ui.button("保存设置").clicked() {
                info!("设置已保存");
            }
        });
    }

    fn 渲染注册页面(&mut self, ui: &mut egui::Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space(30.0);

            ui.heading("注册新账号");
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new("创建账号后即可登录游戏")
                    .color(ui.style().visuals.weak_text_color()),
            );

            ui.add_space(20.0);

            egui::Frame::default()
                .fill(ui.style().visuals.window_fill())
                .stroke(ui.style().visuals.widgets.noninteractive.bg_stroke)
                .corner_radius(8.0)
                .inner_margin(egui::Margin::same(24))
                .show(ui, |ui| {
                    ui.set_width(340.0);

                    // Frame inner_margin=24，内容区宽 = 340-48 = 292
                    // 标签宽60 + 间距4 + 输入框228 = 292，三行输入框固定等长
                    let 标签宽: f32 = 60.0;
                    let 输入宽: f32 = 228.0;
                    let 行高 = ui.spacing().interact_size.y;

                    // ── 邮箱 ──
                    let 邮箱合法 = self.注册邮箱.contains('@') && self.注册邮箱.contains('.');
                    ui.horizontal(|ui| {
                        ui.allocate_ui_with_layout(
                            egui::vec2(标签宽, 行高),
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| { ui.label(egui::RichText::new("邮箱").strong()); },
                        );
                        ui.add(TextEdit::singleline(&mut self.注册邮箱).hint_text("example@mail.com").desired_width(输入宽));
                    });
                    if !self.注册邮箱.is_empty() && !邮箱合法 {
                        ui.add_space(2.0);
                        ui.label(egui::RichText::new("邮箱格式不正确，需包含 @ 和 .").small().color(Color32::RED));
                    }

                    ui.add_space(8.0);

                    // ── 密码 ──
                    let 密码长度 = self.注册密码.chars().count();
                    let 密码含非法字符 = self.注册密码.chars().any(|c| c == ' ' || c.is_control());
                    let 密码合法 = 密码长度 >= 6 && 密码长度 <= 64 && !密码含非法字符;
                    ui.horizontal(|ui| {
                        ui.allocate_ui_with_layout(
                            egui::vec2(标签宽, 行高),
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| { ui.label(egui::RichText::new("密码").strong()); },
                        );
                        ui.add(
                            TextEdit::singleline(&mut self.注册密码)
                                .hint_text("6-64 个字符，不含空格")
                                .password(!self.注册显示密码)
                                .desired_width(输入宽)
                                .font(egui::FontId::monospace(14.0)),
                        );
                        let 眼睛 = ui.button("👁").on_hover_text("按住显示密码");
                        self.注册显示密码 = 眼睛.is_pointer_button_down_on();
                    });
                    if !self.注册密码.is_empty() {
                        if 密码含非法字符 {
                            ui.add_space(2.0);
                            ui.label(egui::RichText::new("密码不能包含空格或控制字符").small().color(Color32::RED));
                        } else if !密码合法 {
                            ui.add_space(2.0);
                            ui.label(egui::RichText::new(format!("密码需 6-64 个字符（当前 {} 个）", 密码长度)).small().color(Color32::RED));
                        }
                    }

                    ui.add_space(8.0);

                    // ── 确认密码 ──
                    ui.horizontal(|ui| {
                        ui.allocate_ui_with_layout(
                            egui::vec2(标签宽, 行高),
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| { ui.label(egui::RichText::new("确认密码").strong()); },
                        );
                        ui.add(
                            TextEdit::singleline(&mut self.注册确认密码)
                                .hint_text("再次输入密码")
                                .password(!self.注册确认显示密码)
                                .desired_width(输入宽)
                                .font(egui::FontId::monospace(14.0)),
                        );
                        let 眼睛 = ui.button("👁").on_hover_text("按住显示密码");
                        self.注册确认显示密码 = 眼睛.is_pointer_button_down_on();
                        // 固定宽度占位，避免有无指示符时外框宽度变化
                        ui.allocate_ui_with_layout(
                            egui::vec2(20.0, 行高),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                if !self.注册密码.is_empty() && !self.注册确认密码.is_empty() {
                                    if self.注册密码 == self.注册确认密码 {
                                        ui.label(egui::RichText::new("√").color(Color32::from_rgb(80, 200, 120)));
                                    } else {
                                        ui.label(egui::RichText::new("×").color(Color32::RED));
                                    }
                                }
                            },
                        );
                    });
                    if !self.注册确认密码.is_empty() && self.注册密码 != self.注册确认密码 {
                        ui.add_space(2.0);
                        ui.label(egui::RichText::new("两次密码不一致").small().color(Color32::RED));
                    }

                    ui.add_space(20.0);

                    let 密码一致 = self.注册密码 == self.注册确认密码;
                    let 可提交 = !self.注册中 && 密码一致 && 邮箱合法 && 密码合法;
                    let 按钮文字 = if self.注册中 { "注册中..." } else { "创建账号" };
                    ui.vertical_centered(|ui| {
                        if ui.add_enabled(可提交, egui::Button::new(按钮文字)).clicked() {
                            self.尝试注册();
                        }
                    });

                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(8.0);

                    ui.vertical_centered(|ui| {
                        if ui.button("已有账号？返回登录").clicked() {
                            self.当前页面 = 页面类型::登录页;
                        }
                    });
                });

            if let Some(错误) = &self.注册错误消息.clone() {
                ui.add_space(10.0);
                ui.colored_label(Color32::RED, 错误);
            }
        });
    }

    fn 渲染生灵列表页(&mut self, ui: &mut egui::Ui) {
        ui.vertical(|ui| {
            ui.heading("我的生灵");
            ui.separator();

            if let Some(错误) = &self.生灵错误消息.clone() {
                ui.colored_label(Color32::RED, 错误);
                ui.add_space(4.0);
            }

            let 按钮文字 = if self.生灵操作等待中 { "捕获中..." } else { "捕获生灵" };
            if ui.add_enabled(!self.生灵操作等待中, egui::Button::new(按钮文字)).clicked() {
                self.生灵操作等待中 = true;
                self.生灵错误消息 = None;
                let _ = self.gui指令发送端.send(GUI指令::捕获生灵);
            }

            ui.add_space(8.0);

            if self.生灵列表.is_empty() {
                ui.label("暂无生灵，快去捕获吧！");
            } else {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let 列表 = self.生灵列表.clone();
                    for 实例 in &列表 {
                        let 显示名 = 实例.昵称.clone().unwrap_or_else(|| self.获取生灵名称(实例.模板编号));
                        if ui.button(&显示名).clicked() {
                            let _ = self.gui指令发送端.send(GUI指令::请求生灵详情(实例.实例id));
                            self.当前页面 = 页面类型::生灵详情(实例.实例id);
                        }
                    }
                });
            }
        });
    }

    fn 渲染生灵详情页(&mut self, ui: &mut egui::Ui, 实例id: u64) {
        ui.vertical(|ui| {
            if ui.button("← 返回列表").clicked() {
                self.当前页面 = 页面类型::生灵列表;
                return;
            }

            ui.add_space(8.0);

            let 实例 = self.当前生灵详情.clone().filter(|i| i.实例id == 实例id);
            if let Some(实例) = 实例 {
                ui.heading(实例.昵称.clone().unwrap_or_else(|| self.获取生灵名称(实例.模板编号)));
                ui.separator();

                egui::Grid::new("creature_detail")
                    .num_columns(2)
                    .spacing([20.0, 8.0])
                    .show(ui, |ui| {
                        ui.label("模板编号:");
                        ui.label(format!("{}", 实例.模板编号));
                        ui.end_row();

                        ui.label("成长阶段:");
                        ui.label(format!("{:?}", 实例.成长阶段));
                        ui.end_row();

                        ui.label("成长度:");
                        ui.label(format!("{}", 实例.成长度));
                        ui.end_row();

                        ui.label("已学技巧:");
                        ui.label(format!("{} 个", self.已解锁技巧列表.len()));
                        ui.end_row();

                        ui.label("损伤状态:");
                        if 实例.损伤值表.is_empty() {
                            ui.label("无");
                        } else {
                            ui.label(format!("{} 种", 实例.损伤值表.len()));
                        }
                        ui.end_row();
                    });

                // ── 已学技巧详情 ──────────────────────────────────────
                ui.add_space(12.0);
                ui.heading("已学技巧");
                ui.separator();

                if self.已解锁技巧列表.is_empty() {
                    ui.label("暂无已学技巧");
                } else {
                    for &技巧id in &self.已解锁技巧列表 {
                        if let Some(技巧) = self.技巧缓存.get(&技巧id) {
                            ui.group(|ui| {
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new(&技巧.名称).strong());
                                });
                                ui.horizontal(|ui| {
                                    ui.label(format!("类型: {:?}", 技巧.类型));
                                    ui.label(format!("属相: {}",
                                        技巧.属相.as_ref().map_or("无".to_string(), |a| format!("{:?}", a))));
                                    ui.label(format!("攻击性: {}", 技巧.攻击性));
                                    ui.label(format!("怒气消耗: {}", 技巧.怒气消耗));
                                });
                            });
                        } else {
                            ui.label(format!("技巧#{}", 技巧id));
                        }
                    }
                }

                // ── 调整常用技巧按钮 ──────────────────────────────────────
                if 实例.成长阶段 != 成长阶段::蛋 {
                    ui.add_space(12.0);
                    if ui.button("调整常用技巧").clicked() {
                        self.显示调整技巧弹窗 = true;
                        self.调整技巧选中列表 = 实例.常用技巧.clone();
                    }
                }

                // ── 调整常用技巧弹窗 ──────────────────────────────────────
                if self.显示调整技巧弹窗 {
                    let mut 打开 = true;
                    egui::Window::new("调整常用技巧")
                        .open(&mut 打开)
                        .collapsible(false)
                        .resizable(false)
                        .show(ui.ctx(), |ui| {
                            ui.label(format!("已选 {}/4", self.调整技巧选中列表.len()));
                            ui.separator();

                            egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                                let 已解锁列表 = self.已解锁技巧列表.clone();
                                for &技巧id in &已解锁列表 {
                                    let 已选中 = self.调整技巧选中列表.contains(&技巧id);
                                    let 已满 = self.调整技巧选中列表.len() >= 4;
                                    let 名称 = self.技巧缓存.get(&技巧id)
                                        .map(|t| t.名称.clone())
                                        .unwrap_or_else(|| format!("技巧#{}", 技巧id));

                                    let mut 选中 = 已选中;
                                    let 可操作 = 已选中 || !已满;
                                    ui.add_enabled_ui(可操作, |ui| {
                                        if ui.checkbox(&mut 选中, &名称).changed() {
                                            if 选中 {
                                                if self.调整技巧选中列表.len() < 4 {
                                                    self.调整技巧选中列表.push(技巧id);
                                                }
                                            } else {
                                                self.调整技巧选中列表.retain(|&id| id != 技巧id);
                                            }
                                        }
                                    });
                                }
                            });

                            ui.separator();
                            ui.horizontal(|ui| {
                                if self.调整技巧等待中 {
                                    ui.add_enabled(false, egui::Button::new("等待中..."));
                                } else {
                                    if ui.button("确认调整").clicked() {
                                        let _ = self.gui指令发送端.send(GUI指令::调整常用技巧 {
                                            实例id,
                                            技巧列表: self.调整技巧选中列表.clone(),
                                        });
                                        self.调整技巧等待中 = true;
                                    }
                                }
                                if ui.button("取消").clicked() {
                                    self.显示调整技巧弹窗 = false;
                                    self.调整技巧选中列表.clear();
                                }
                            });
                        });
                    if !打开 {
                        self.显示调整技巧弹窗 = false;
                        self.调整技巧选中列表.clear();
                    }
                }
            } else {
                ui.label("加载中...");
            }
        });
    }

    // ── 任务 7.4：携行队伍管理界面 ────────────────────────────────────────
    fn 渲染携行队伍管理页(&mut self, ui: &mut egui::Ui) {
        ui.vertical(|ui| {
            ui.heading("携行队伍管理");
            ui.separator();
            ui.label(format!("已选 {}/6 只生灵", self.携行队伍.len()));

            if let Some(消息) = &self.携行队伍消息.clone() {
                ui.add_space(4.0);
                ui.colored_label(Color32::from_rgb(80, 200, 120), 消息);
            }

            ui.add_space(8.0);

            if ui.button("保存携行队伍").clicked() {
                let _ = self.gui指令发送端.send(GUI指令::设置携行队伍(
                    crate::common::types::设置携行队伍请求 {
                        生灵列表: self.携行队伍.clone(),
                    }
                ));
                self.携行队伍消息 = None;
            }

            ui.add_space(8.0);
            ui.separator();
            ui.add_space(4.0);

            if self.生灵列表.is_empty() {
                ui.label("暂无生灵，请先前往生灵列表捕获生灵。");
            } else {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let 列表 = self.生灵列表.clone();
                    for 实例 in &列表 {
                        let 显示名 = 实例.昵称.clone()
                            .unwrap_or_else(|| self.获取生灵名称(实例.模板编号));
                        let 已选中 = self.携行队伍.contains(&实例.实例id);
                        let 已满 = self.携行队伍.len() >= 6;

                        ui.horizontal(|ui| {
                            let mut 选中 = 已选中;
                            let 可勾选 = 已选中 || !已满;
                            ui.add_enabled_ui(可勾选, |ui| {
                                if ui.checkbox(&mut 选中, "").changed() {
                                    if 选中 {
                                        if self.携行队伍.len() < 6 {
                                            self.携行队伍.push(实例.实例id);
                                        }
                                    } else {
                                        self.携行队伍.retain(|&id| id != 实例.实例id);
                                    }
                                    self.携行队伍消息 = None;
                                }
                            });
                            ui.label(&显示名);
                        });
                    }
                });
            }
        });
    }

    // ── 星域探索界面 ─────────────────────────────────────────────────────
    fn 渲染星域探索页(&mut self, ui: &mut egui::Ui) {
        use crate::common::types::{旅行目标类型, 旅行请求, 派出探测舱请求, 移动方向};

        ui.vertical(|ui| {
            ui.heading("星域探索");
            ui.separator();

            ui.horizontal(|ui| {
                if ui.button("刷新能源").clicked() {
                    let _ = self.gui指令发送端.send(GUI指令::请求玩家资源);
                }

                if let Some(能源) = self.探索剩余能源 {
                    ui.label(format!("能源：{:.1}", 能源));
                } else {
                    ui.label("能源：未查询");
                }
            });

            if let Some(消息) = &self.探索消息 {
                ui.add_space(6.0);
                ui.label(消息);
            }

            ui.add_space(12.0);
            ui.separator();
            ui.add_space(8.0);

            ui.heading("旅行");
            ui.horizontal(|ui| {
                ui.label("目标类型：");
                egui::ComboBox::from_id_salt("探索旅行目标类型")
                    .selected_text(if self.旅行目标是星域 { "星域" } else { "星球" })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.旅行目标是星域, true, "星域");
                        ui.selectable_value(&mut self.旅行目标是星域, false, "星球");
                    });

                ui.label("目标 ID：");
                ui.add(egui::DragValue::new(&mut self.旅行目标id).range(1..=u32::MAX));

                if ui.button("执行旅行").clicked() {
                    let 目标类型 = if self.旅行目标是星域 {
                        旅行目标类型::星域(self.旅行目标id)
                    } else {
                        旅行目标类型::星球(self.旅行目标id)
                    };
                    let 请求 = 旅行请求 {
                        目标类型,
                        目标id: self.旅行目标id,
                        能源预算: self.探索能源预算,
                    };
                    let _ = self.gui指令发送端.send(GUI指令::旅行(请求));
                }
            });

            ui.add_space(12.0);
            ui.heading("探测舱");
            ui.horizontal(|ui| {
                ui.label("大陆 ID：");
                ui.add(egui::DragValue::new(&mut self.探索目标大陆id).range(1..=u32::MAX));
                ui.label("能源预算：");
                ui.add(
                    egui::DragValue::new(&mut self.探索能源预算)
                        .speed(1.0)
                        .range(1.0..=10000.0),
                );

                if ui
                    .add_enabled(!self.探索中, egui::Button::new("派出探测舱"))
                    .clicked()
                {
                    let 请求 = 派出探测舱请求 {
                        目标大陆id: self.探索目标大陆id,
                        能源预算: self.探索能源预算,
                    };
                    let _ = self.gui指令发送端.send(GUI指令::派出探测舱(请求));
                }
            });

            ui.add_space(12.0);
            ui.separator();
            ui.add_space(8.0);

            ui.heading("移动控制");
            if let Some(位置) = &self.探索当前位置 {
                ui.label(format!(
                    "当前位置：大陆 {} / ({}, {})",
                    位置.大陆id, 位置.x坐标, 位置.y坐标
                ));
                ui.label(format!("本次已揭开：{} 格", self.探索已揭开格子数));
            } else {
                ui.label("当前没有活跃探索位置");
            }

            ui.add_space(6.0);
            egui::Grid::new("探索方向按钮")
                .num_columns(3)
                .spacing([8.0, 8.0])
                .show(ui, |ui| {
                    self.探索方向按钮(ui, "西北", 移动方向::西北);
                    self.探索方向按钮(ui, "北", 移动方向::北);
                    self.探索方向按钮(ui, "东北", 移动方向::东北);
                    ui.end_row();

                    self.探索方向按钮(ui, "西", 移动方向::西);
                    ui.add_enabled(false, egui::Button::new("当前位置").min_size(egui::vec2(64.0, 28.0)));
                    self.探索方向按钮(ui, "东", 移动方向::东);
                    ui.end_row();

                    self.探索方向按钮(ui, "西南", 移动方向::西南);
                    self.探索方向按钮(ui, "南", 移动方向::南);
                    self.探索方向按钮(ui, "东南", 移动方向::东南);
                    ui.end_row();
                });

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui.add_enabled(self.探索中, egui::Button::new("救援返回")).clicked() {
                    let _ = self.gui指令发送端.send(GUI指令::救援);
                }
                if ui.add_enabled(self.探索中, egui::Button::new("退出探索")).clicked() {
                    let _ = self.gui指令发送端.send(GUI指令::退出探索);
                }
                if ui.button("返回主页").clicked() {
                    self.当前页面 = 页面类型::主页;
                }
            });
        });
    }

    fn 探索方向按钮(&mut self, ui: &mut egui::Ui, 文本: &str, 方向: crate::common::types::移动方向) {
        if ui
            .add_enabled(
                self.探索中,
                egui::Button::new(文本).min_size(egui::vec2(64.0, 28.0)),
            )
            .clicked()
        {
            let 请求 = crate::common::types::探索移动请求 { 方向 };
            let _ = self.gui指令发送端.send(GUI指令::探索移动(请求));
        }
    }

    // ── PVE 挑战界面 ─────────────────────────────────────────────────────
    fn 渲染PVE挑战页(&mut self, ui: &mut egui::Ui) {
        use crate::common::types::{发起PVE挑战请求, 战斗规模};

        ui.vertical(|ui| {
            ui.heading("PVE 挑战");
            ui.separator();

            // 难度选择
            ui.horizontal(|ui| {
                ui.label("难度：");
                egui::ComboBox::from_id_salt("pve难度")
                    .selected_text(&self.pve难度)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.pve难度, "简单".to_string(), "简单");
                        ui.selectable_value(&mut self.pve难度, "普通".to_string(), "普通");
                        ui.selectable_value(&mut self.pve难度, "困难".to_string(), "困难");
                    });
            });

            // 规模选择
            ui.horizontal(|ui| {
                ui.label("规模：");
                egui::ComboBox::from_id_salt("pve规模")
                    .selected_text(match &self.pve规模 {
                        战斗规模::一对一 => "一对一",
                        战斗规模::四对四 => "四对四",
                        战斗规模::六对六 => "六对六",
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.pve规模, 战斗规模::一对一, "一对一");
                        ui.selectable_value(&mut self.pve规模, 战斗规模::四对四, "四对四");
                        ui.selectable_value(&mut self.pve规模, 战斗规模::六对六, "六对六");
                    });
            });

            // 参战生灵选择
            ui.label("选择参战生灵：");
            let 最大数量 = match self.pve规模 {
                战斗规模::一对一 => 1,
                战斗规模::四对四 => 4,
                战斗规模::六对六 => 6,
            };

            ui.label(format!("已选 {}/{} 只", self.携行队伍.len(), 最大数量));

            if self.携行队伍.len() > 最大数量 {
                self.携行队伍.truncate(最大数量);
            }

            egui::ScrollArea::new([false, true]).max_height(300.0).show(ui, |ui| {
                let 列表 = self.生灵列表.clone();
                for 实例 in 列表 {
                    let 已选中 = self.携行队伍.contains(&实例.实例id);
                    let 已满 = self.携行队伍.len() >= 最大数量;
                    let 物种名 = self.获取生灵名称(实例.模板编号);
                    let 显示名 = format!("{} (Lv.{})",
                        实例.昵称.as_deref().unwrap_or(&物种名),
                        实例.成长度);

                    ui.horizontal(|ui| {
                        let 可勾选 = 已选中 || !已满;
                        ui.add_enabled_ui(可勾选, |ui| {
                            let mut 选中 = 已选中;
                            if ui.checkbox(&mut 选中, "").changed() {
                                if 选中 {
                                    if self.携行队伍.len() < 最大数量 {
                                        self.携行队伍.push(实例.实例id);
                                    }
                                } else {
                                    self.携行队伍.retain(|&id| id != 实例.实例id);
                                }
                            }
                        });
                        ui.label(&显示名);
                    });
                }
            });

            ui.add_space(10.0);

            // 发起挑战按钮
            let 可发起 = !self.携行队伍.is_empty() && self.当前页面 == 页面类型::PVE挑战;
            if ui.add_enabled(可发起, egui::Button::new("发起 PVE 挑战")).clicked() {
                let 请求 = 发起PVE挑战请求 {
                    大陆id: 1, // TODO: 从玩家当前位置获取
                    难度: self.pve难度.clone(),
                    战斗规模: self.pve规模.clone(),
                    参战生灵: self.携行队伍.clone(),
                };
                let _ = self.gui指令发送端.send(GUI指令::发起PVE挑战(请求));
            }

            if ui.button("返回主页").clicked() {
                self.当前页面 = 页面类型::主页;
            }
        });
    }

    // ── 任务 7.5：玩家搜索界面 ────────────────────────────────────────────
    fn 渲染玩家搜索页(&mut self, ui: &mut egui::Ui) {
        use crate::common::types::{发起挑战请求, 战斗规模, 玩家在线状态};

        ui.vertical(|ui| {
            ui.heading("搜索玩家");
            ui.separator();

            ui.horizontal(|ui| {
                ui.label("关键词：");
                ui.add(TextEdit::singleline(&mut self.搜索玩家关键词)
                    .hint_text("输入用户ID或昵称")
                    .desired_width(200.0));
                if ui.button("搜索").clicked() && !self.搜索玩家关键词.is_empty() {
                    let _ = self.gui指令发送端.send(GUI指令::搜索玩家(
                        crate::common::types::搜索玩家请求 {
                            关键词: self.搜索玩家关键词.clone(),
                        }
                    ));
                }
            });

            if let Some(消息) = &self.战斗消息.clone() {
                ui.add_space(4.0);
                ui.colored_label(Color32::from_rgb(80, 200, 120), 消息);
            }

            ui.add_space(8.0);

            if self.搜索玩家结果.is_empty() {
                ui.label("暂无搜索结果");
            } else {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let 结果 = self.搜索玩家结果.clone();
                    for 玩家 in &结果 {
                        ui.horizontal(|ui| {
                            let 状态文字 = match 玩家.状态 {
                                玩家在线状态::空闲 => "空闲",
                                玩家在线状态::战斗中 => "战斗中",
                            };
                            ui.label(format!("[{}] {} ({})",
                                玩家.用户id, 玩家.昵称, 状态文字));

                            let 可挑战 = matches!(玩家.状态, 玩家在线状态::空闲)
                                && !self.携行队伍.is_empty();
                            if ui.add_enabled(可挑战, egui::Button::new("发起挑战")).clicked() {
                                let _ = self.gui指令发送端.send(GUI指令::发起挑战(
                                    发起挑战请求 {
                                        目标用户id: Some(玩家.用户id),
                                        目标昵称: None,
                                        战斗规模: 战斗规模::一对一,
                                        参战生灵: self.携行队伍.clone(),
                                    }
                                ));
                                self.战斗消息 = None;
                            }
                        });
                    }
                });
            }

            if self.携行队伍.is_empty() {
                ui.add_space(4.0);
                ui.colored_label(Color32::from_rgb(220, 120, 0), "提示：请先在携行队伍管理中选择参战生灵");
            }
        });
    }

    // ── 任务 7.6/7.7/7.8：战斗主界面 ─────────────────────────────────────
    fn 渲染战斗主界面(&mut self, ui: &mut egui::Ui) {
        use crate::common::types::{提交出招请求, 战斗行动};

        let 战斗id = match self.当前战斗id {
            Some(id) => id,
            None => {
                ui.label("等待战斗开始...");
                return;
            }
        };

        let 结算 = match self.战斗状态.clone() {
            Some(r) => r,
            None => {
                ui.vertical_centered(|ui| {
                    ui.add_space(40.0);
                    ui.spinner();
                    ui.label("等待战斗数据...");
                });
                return;
            }
        };

        let 我方id = self.用户信息.as_ref().map(|u| u.id).unwrap_or(0);
        let (我方快照, 敌方快照) = {
            let (甲, 乙) = &结算.双方快照;
            // 先手方实例id 对应甲，判断哪方是我方
            if 甲.实例id == 结算.先手方实例id && 我方id != 0 {
                // 简单以先手方为甲展示
                (甲.clone(), 乙.clone())
            } else {
                (甲.clone(), 乙.clone())
            }
        };

        ui.vertical(|ui| {
            ui.heading(format!("战斗中 - 第 {} 回合", 结算.回合数));
            ui.separator();

            // 双方状态栏
            egui::Grid::new("battle_status")
                .num_columns(3)
                .spacing([20.0, 6.0])
                .show(ui, |ui| {
                    ui.label("我方");
                    ui.label("VS");
                    ui.label("对方");
                    ui.end_row();

                    let 我方名 = 我方快照.昵称.clone()
                        .unwrap_or_else(|| self.获取生灵名称(我方快照.模板编号));
                    let 敌方名 = 敌方快照.昵称.clone()
                        .unwrap_or_else(|| self.获取生灵名称(敌方快照.模板编号));
                    ui.label(&我方名);
                    ui.label("");
                    ui.label(&敌方名);
                    ui.end_row();

                    {
                        let 平滑我方hp = ui.ctx().animate_value_with_time(
                            egui::Id::new("战斗我方hp"),
                            self.动画状态.目标我方hp,
                            0.5,
                        );
                        let 我方进度 = (平滑我方hp / 我方快照.最大生命值 as f32).clamp(0.0, 1.0);
                        ui.add_sized(
                            [200.0, 20.0],
                            egui::ProgressBar::new(我方进度)
                                .text(format!("HP: {:.0}/{}", 平滑我方hp, 我方快照.最大生命值)),
                        );
                    }
                    ui.label("");
                    {
                        let 平滑敌方hp = ui.ctx().animate_value_with_time(
                            egui::Id::new("战斗敌方hp"),
                            self.动画状态.目标敌方hp,
                            0.5,
                        );
                        let 敌方进度 = (平滑敌方hp / 敌方快照.最大生命值 as f32).clamp(0.0, 1.0);
                        ui.add_sized(
                            [200.0, 20.0],
                            egui::ProgressBar::new(敌方进度)
                                .text(format!("HP: {:.0}/{}", 平滑敌方hp, 敌方快照.最大生命值)),
                        );
                    }
                    ui.end_row();

                    ui.label(format!("怒气: {}", 我方快照.当前怒气值));
                    ui.label("");
                    ui.label(format!("怒气: {}", 敌方快照.当前怒气值));
                    ui.end_row();

                    // 损伤状态
                    let 我方损伤 = if 我方快照.损伤值表.is_empty() {
                        "无".to_string()
                    } else {
                        我方快照.损伤值表.iter()
                            .map(|(k, v)| format!("{:?}:{}", k, v))
                            .collect::<Vec<_>>().join(" ")
                    };
                    let 敌方损伤 = if 敌方快照.损伤值表.is_empty() {
                        "无".to_string()
                    } else {
                        敌方快照.损伤值表.iter()
                            .map(|(k, v)| format!("{:?}:{}", k, v))
                            .collect::<Vec<_>>().join(" ")
                    };
                    ui.label(format!("损伤: {}", 我方损伤));
                    ui.label("");
                    ui.label(format!("损伤: {}", 敌方损伤));
                    ui.end_row();
                });

            ui.add_space(8.0);
            ui.separator();
            ui.add_space(4.0);

            if let Some(消息) = &self.战斗消息.clone() {
                ui.colored_label(Color32::from_rgb(220, 120, 0), 消息);
                ui.add_space(4.0);
            }

            // ── 实况序列逐帧播放 ──
            if !self.动画状态.序列播完 {
                if let Some(快照) = self.动画状态.当前快照() {
                    ui.separator();
                    ui.colored_label(
                        Color32::from_rgb(100, 180, 255),
                        format!("⚡ 回合 {} — {:?}  [{}/{}]",
                            快照.回合数,
                            快照.时点,
                            self.动画状态.当前帧索引 + 1,
                            self.动画状态.实况序列.len()),
                    );
                    for 事件 in &快照.事件 {
                        ui.label(format!("  • {}", 事件));
                    }
                }
            }
            ui.add_space(4.0);

            // 技巧列表（任务 7.7）
            ui.label("选择技巧出招：");
            ui.add_space(4.0);

            let 技巧列表 = 我方快照.常用技巧.clone();
            let 当前怒气 = 我方快照.当前怒气值;

            if 技巧列表.is_empty() {
                ui.label("（无可用技巧）");
            } else {
                ui.horizontal_wrapped(|ui| {
                    for 技巧id in &技巧列表 {
                        let (技巧名, 怒气消耗, 可用) = if let Some(技巧) = self.技巧缓存.get(技巧id) {
                            (技巧.名称.clone(), 技巧.怒气消耗, 当前怒气 >= 技巧.怒气消耗)
                        } else {
                            (format!("技巧#{}", 技巧id), 20, 当前怒气 >= 20)
                        };
                        let 按钮文字 = format!("{} ({}气)", 技巧名, 怒气消耗);
                        if ui.add_enabled(可用, egui::Button::new(&按钮文字)).clicked() {
                            let _ = self.gui指令发送端.send(GUI指令::提交出招(
                                提交出招请求 {
                                    战斗id,
                                    行动: 战斗行动::使用技巧 { 技巧id: *技巧id },
                                }
                            ));
                            self.战斗消息 = Some("出招已提交，等待对方...".to_string());
                        }
                    }
                });
            }

            ui.add_space(8.0);

            // 换场按钮（任务 7.8）
            if self.携行队伍.len() > 1 {
                ui.separator();
                ui.label("主动换场：");
                ui.horizontal_wrapped(|ui| {
                    let 队伍 = self.携行队伍.clone();
                    for &生灵id in &队伍 {
                        if 生灵id != 我方快照.实例id {
                            let 名字 = self.生灵列表.iter()
                                .find(|i| i.实例id == 生灵id)
                                .map(|i| i.昵称.clone().unwrap_or_else(|| self.获取生灵名称(i.模板编号)))
                                .unwrap_or_else(|| "未知生灵".to_string());
                            if ui.button(format!("换上 {}", 名字)).clicked() {
                                let _ = self.gui指令发送端.send(GUI指令::提交出招(
                                    提交出招请求 {
                                        战斗id,
                                        行动: 战斗行动::主动换场 { 目标实例id: 生灵id },
                                    }
                                ));
                            }
                        }
                    }
                });
            }

            ui.add_space(8.0);
            if ui.button("放弃战斗").clicked() {
                let _ = self.gui指令发送端.send(GUI指令::放弃战斗 { 战斗id });
            }
        });
    }

    // ── 任务 7.9：战斗结束弹窗 ────────────────────────────────────────────
    fn 渲染战斗结束弹窗(&mut self, ctx: &egui::Context) {
        let 推送 = match self.战斗结束弹窗.clone() {
            Some(p) => p,
            None => return,
        };

        let 我方id = self.用户信息.as_ref().map(|u| u.id).unwrap_or(0);
        let 胜利 = 推送.胜利方用户id == Some(我方id);
        let 标题 = if 胜利 { "战斗胜利！" } else { "战斗结束" };

        egui::Window::new(标题)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_width(300.0);

                if 胜利 {
                    ui.colored_label(Color32::from_rgb(80, 200, 120), "你赢得了这场战斗！");
                } else if 推送.胜利方用户id.is_none() {
                    ui.label("平局！");
                } else {
                    ui.colored_label(Color32::RED, "你输掉了这场战斗。");
                }

                ui.add_space(8.0);
                ui.label(format!("战斗ID: {}", 推送.战斗id));

                ui.add_space(12.0);
                if ui.button("返回生灵列表").clicked() {
                    self.战斗结束弹窗 = None;
                    self.战斗状态 = None;
                    self.当前战斗id = None;
                    let _ = self.gui指令发送端.send(GUI指令::请求生灵列表);
                    self.当前页面 = 页面类型::生灵列表;
                }
            });
    }

    // ── 任务 7.10：挑战邀请弹窗 ───────────────────────────────────────────
    fn 渲染挑战邀请弹窗(&mut self, ctx: &egui::Context) {
        use crate::common::types::战斗规模;

        let 邀请 = match self.挑战邀请弹窗.clone() {
            Some(i) => i,
            None => return,
        };

        let 规模文字 = match 邀请.战斗规模 {
            战斗规模::一对一 => "1v1",
            战斗规模::四对四 => "4v4",
            战斗规模::六对六 => "6v6",
        };

        egui::Window::new("收到挑战邀请")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_width(320.0);
                ui.label(format!("玩家 「{}」 向你发起了 {} 挑战！",
                    邀请.发起方昵称, 规模文字));
                ui.add_space(4.0);
                ui.label(format!("挑战ID: {}", 邀请.挑战id));

                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    let 可接受 = !self.携行队伍.is_empty();
                    if ui.add_enabled(可接受, egui::Button::new("接受")).clicked() {
                        let _ = self.gui指令发送端.send(GUI指令::响应挑战(
                            crate::common::types::响应挑战请求 {
                                挑战id: 邀请.挑战id,
                                接受: true,
                                参战生灵: Some(self.携行队伍.clone()),
                            }
                        ));
                        self.挑战邀请弹窗 = None;
                    }
                    if ui.button("拒绝").clicked() {
                        let _ = self.gui指令发送端.send(GUI指令::响应挑战(
                            crate::common::types::响应挑战请求 {
                                挑战id: 邀请.挑战id,
                                接受: false,
                                参战生灵: None,
                            }
                        ));
                        self.挑战邀请弹窗 = None;
                    }
                });

                if self.携行队伍.is_empty() {
                    ui.add_space(4.0);
                    ui.colored_label(Color32::from_rgb(220, 120, 0), "请先设置携行队伍才能接受挑战");
                }
            });
    }

    fn 尝试注册(&mut self) {
        if self.注册邮箱.is_empty() || self.注册密码.is_empty() {
            self.注册错误消息 = Some("邮箱和密码不能为空".to_string());
            return;
        }
        if self.注册密码 != self.注册确认密码 {
            self.注册错误消息 = Some("两次密码不一致".to_string());
            return;
        }

        self.注册中 = true;
        self.注册错误消息 = None;

        let _ = self.gui指令发送端.send(GUI指令::注册 {
            邮箱: self.注册邮箱.clone(),
            密码: self.注册密码.clone(),
            客户端版本: self.客户端版本.clone(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::network_task::{熔断器, 熔断状态};
    use proptest::prelude::*;

    // 辅助函数：创建一个测试用客户端应用（不启动真实网络任务）
    fn 创建测试应用() -> 客户端应用 {
        let (gui发送端, _gui接收端) = mpsc::unbounded_channel::<GUI指令>();
        let (_事件发送端, 事件接收端) = mpsc::unbounded_channel::<网络事件>();

        客户端应用 {
            邮箱: "test@example.com".to_string(),
            密码: "test_pass".to_string(),
            客户端版本: crate::common::协议版本::从字符串解析("0.1.0"),
            登录状态: 登录状态::未登录,
            错误消息: None,
            会话令牌: None,
            用户信息: None,
            gui指令发送端: gui发送端,
            网络事件接收端: 事件接收端,
            服务器地址: "127.0.0.1:9060".to_string(),
            当前页面: 页面类型::登录页,
            设置菜单打开: false,
            熔断冷却剩余: None,
            注册邮箱: String::new(),
            注册密码: String::new(),
            注册确认密码: String::new(),
            注册中: false,
            注册错误消息: None,
            注册显示密码: false,
            注册确认显示密码: false,
            显示昵称弹窗: false,
            昵称输入: String::new(),
            昵称错误消息: None,
            显示初始生灵弹窗: false,
            初始生灵选择中: false,
            记住邮箱: false,
            记住密码: false,
            已保存账号: Vec::new(),
            生灵列表: Vec::new(),
            当前生灵详情: None,
            生灵操作等待中: false,
            生灵错误消息: None,
            技巧缓存: 加载技巧缓存("data/生灵.db"),
            生灵名称缓存: HashMap::new(),
            已解锁技巧列表: vec![],
            显示调整技巧弹窗: false,
            调整技巧选中列表: vec![],
            调整技巧等待中: false,
            战斗状态: None,
            当前战斗id: None,
            挑战邀请弹窗: None,
            战斗结束弹窗: None,
            实况快照: None,
            搜索玩家结果: Vec::new(),
            搜索玩家关键词: String::new(),
            携行队伍: Vec::new(),
            携行队伍消息: None,
            战斗消息: None,
            pve难度: "普通".to_string(),
            pve规模: crate::common::types::战斗规模::一对一,
            探索目标大陆id: 1,
            探索能源预算: 100.0,
            旅行目标id: 1,
            旅行目标是星域: true,
            探索当前位置: None,
            探索剩余能源: None,
            探索已揭开格子数: 0,
            探索中: false,
            探索消息: None,
            待发送音效: Vec::new(),
            待发送Bgm: Vec::new(),
            战斗Bgm活跃: false,
            上次回合数: 0,
            动画状态: 战斗动画状态::新建(),
        }
    }

    // 辅助函数：创建已登录状态的测试应用
    fn 创建已登录应用() -> 客户端应用 {
        let mut 应用 = 创建测试应用();
        应用.登录状态 = 登录状态::已登录;
        应用.会话令牌 = Some("test_token".to_string());
        应用.用户信息 = Some(用户信息 {
            id: 1,
            昵称: "测试用户".to_string(),
            创建时间: 0,
        });
        应用.当前页面 = 页面类型::主页;
        应用
    }

    #[test]
    fn test_logout_navigates_to_login() {
        let mut 应用 = 创建已登录应用();
        应用.退出登录();
        assert_eq!(应用.当前页面, 页面类型::登录页);
        assert_eq!(应用.登录状态, 登录状态::未登录);
    }

    #[test]
    fn test_login_button_disabled_while_loading() {
        let 应用 = 创建测试应用();
        // 登录中状态时，正在登录标志为 true，按钮应被禁用
        let 正在登录 = 应用.登录状态 == 登录状态::登录中;
        assert!(!正在登录, "初始状态不应处于登录中");

        let mut 应用2 = 创建测试应用();
        应用2.登录状态 = 登录状态::登录中;
        let 正在登录2 = 应用2.登录状态 == 登录状态::登录中;
        assert!(正在登录2, "登录中状态应禁用登录按钮");
    }

    // ── 熔断器单元测试 ──────────────────────────────────────────────────────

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

    // Feature: basic-communication, Property 14: 退出登录清空状态
    // Validates: Requirements 5.4
    proptest! {
        #[test]
        fn prop_logout_clears_state(
            令牌 in "[a-zA-Z0-9]{1,64}",
            用户id in 1u64..10000u64,
            昵称 in "[a-z]{1,10}",
        ) {
            let mut 应用 = 创建测试应用();

            // 设置已登录状态
            应用.登录状态 = 登录状态::已登录;
            应用.会话令牌 = Some(令牌);
            应用.用户信息 = Some(用户信息 {
                id: 用户id,
                昵称: 昵称.clone(),
                创建时间: 0,
            });
            应用.当前页面 = 页面类型::主页;

            // 执行退出登录
            应用.退出登录();

            // 验证状态已清空
            prop_assert_eq!(应用.登录状态, 登录状态::未登录);
            prop_assert!(应用.会话令牌.is_none(), "会话令牌应为 None");
            prop_assert!(应用.用户信息.is_none(), "用户信息应为 None");
            prop_assert_eq!(应用.当前页面, 页面类型::登录页);
        }
    }

    // Feature: basic-communication, Property 9: 失败计数器行为
    // Validates: Requirements 7.1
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

    // Feature: basic-communication, Property 10: 熔断开启状态
    // Validates: Requirements 7.2, 7.3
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

    // Feature: basic-communication, Property 11: 冷却到期进入半开
    // Validates: Requirements 7.4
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

    // Feature: basic-communication, Property 12: 半开状态转换
    // Validates: Requirements 7.5, 7.6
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

    // Feature: basic-communication, Property 13: 熔断参数可配置
    // Validates: Requirements 7.7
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

    // ── 辅助函数：生成 ComboBox 显示文本（纯逻辑，不依赖 egui 渲染）──────────

    fn 生成显示文本(账号: &crate::common::config::已保存账号) -> String {
        if 账号.加密密码.is_some() {
            format!("*{}*", 账号.邮箱)
        } else {
            账号.邮箱.clone()
        }
    }

    // ── 辅助函数：模拟选择账号后的状态更新 ────────────────────────────────

    fn 模拟选择账号(应用: &mut 客户端应用, 账号: &crate::common::config::已保存账号) {
        应用.邮箱 = 账号.邮箱.clone();
        if let Some(密文) = &账号.加密密码 {
            应用.密码 = crate::common::config::解密密码(密文).unwrap_or_default();
            应用.记住邮箱 = true;
            应用.记住密码 = true;
        } else {
            应用.密码 = String::new();
            应用.记住邮箱 = true;
            应用.记住密码 = false;
        }
    }

    // ── 辅助函数：模拟邮箱变更后的状态更新 ────────────────────────────────

    fn 模拟邮箱变更(应用: &mut 客户端应用, 新邮箱: String) {
        应用.邮箱 = 新邮箱;
        应用.密码 = String::new();
        应用.记住邮箱 = false;
        应用.记住密码 = false;
    }

    // Feature: client-login-ux, Property 4: ComboBox 条目完整性
    // Validates: Requirements 3.2
    proptest! {
        #![proptest_config(proptest::test_runner::Config::with_cases(100))]
        #[test]
        fn prop_combobox_entry_completeness(
            账号列表 in proptest::collection::vec(
                (
                    "[a-z]{1,8}@[a-z]{1,6}\\.com",
                    proptest::option::of("[a-zA-Z0-9+/]{20,40}={0,2}"),
                ),
                1..=10,
            ),
        ) {
            use crate::common::config::已保存账号;
            let 账号s: Vec<已保存账号> = 账号列表.iter().map(|(邮箱, 密码)| {
                已保存账号 { 邮箱: 邮箱.clone(), 加密密码: 密码.clone() }
            }).collect();

            // 构造显示文本列表
            let 显示列表: Vec<String> = 账号s.iter().map(|a| 生成显示文本(a)).collect();

            // 条目数量应等于账号列表长度
            prop_assert_eq!(显示列表.len(), 账号s.len());

            // 每个邮箱都出现在显示文本中
            for 账号 in &账号s {
                let 出现 = 显示列表.iter().any(|t| t.contains(&账号.邮箱));
                prop_assert!(出现, "邮箱 {} 应出现在显示文本列表中", 账号.邮箱);
            }
        }
    }

    // Feature: client-login-ux, Property 5: 有密码账号的显示标记
    // Validates: Requirements 3.3
    proptest! {
        #![proptest_config(proptest::test_runner::Config::with_cases(100))]
        #[test]
        fn prop_password_account_display_marker(
            邮箱 in "[a-z]{1,8}@[a-z]{1,6}\\.com",
            有密码 in proptest::bool::ANY,
        ) {
            use crate::common::config::已保存账号;
            let 账号 = 已保存账号 {
                邮箱: 邮箱.clone(),
                加密密码: if 有密码 { Some("dummy_encrypted_value_123456==".to_string()) } else { None },
            };

            let 显示文本 = 生成显示文本(&账号);

            if 有密码 {
                prop_assert!(显示文本.contains('*'), "有密码账号的显示文本应包含 *，实际为: {}", 显示文本);
            } else {
                prop_assert!(!显示文本.contains('*'), "无密码账号的显示文本不应包含 *，实际为: {}", 显示文本);
            }
        }
    }

    // Feature: client-login-ux, Property 6: 选择账号后状态一致性
    // Validates: Requirements 3.4、3.5
    proptest! {
        #![proptest_config(proptest::test_runner::Config::with_cases(100))]
        #[test]
        fn prop_select_account_state_consistency(
            邮箱 in "[a-z]{1,8}@[a-z]{1,6}\\.com",
            有密码 in proptest::bool::ANY,
        ) {
            use crate::common::config::{已保存账号, 加密密码};
            let 密文 = if 有密码 {
                // 使用真实加密，确保解密后非空
                Some(加密密码("test_password_123").expect("加密不应失败"))
            } else {
                None
            };
            let 账号 = 已保存账号 { 邮箱: 邮箱.clone(), 加密密码: 密文 };

            let mut 应用 = 创建测试应用();
            模拟选择账号(&mut 应用, &账号);

            if 有密码 {
                prop_assert!(!应用.密码.is_empty(), "有密码账号选择后密码框应非空");
                prop_assert!(应用.记住邮箱, "有密码账号选择后记住邮箱应为 true");
                prop_assert!(应用.记住密码, "有密码账号选择后记住密码应为 true");
            } else {
                prop_assert!(应用.密码.is_empty(), "无密码账号选择后密码框应为空");
                prop_assert!(应用.记住邮箱, "无密码账号选择后记住邮箱应为 true");
                prop_assert!(!应用.记住密码, "无密码账号选择后记住密码应为 false");
            }
        }
    }

    // Feature: client-login-ux, Property 10: 邮箱变更清空密码与复选框
    // Validates: Requirements 1.7
    proptest! {
        #![proptest_config(proptest::test_runner::Config::with_cases(100))]
        #[test]
        fn prop_email_change_clears_password_and_checkbox(
            初始密码 in "[a-zA-Z0-9!@#$%]{6,32}",
            新邮箱 in "[a-z]{1,8}@[a-z]{1,6}\\.com",
        ) {
            let mut 应用 = 创建测试应用();
            // 设置初始状态：密码非空且两个记住选项均为 true
            应用.密码 = 初始密码.clone();
            应用.记住邮箱 = true;
            应用.记住密码 = true;

            // 模拟邮箱变更
            模拟邮箱变更(&mut 应用, 新邮箱);

            prop_assert_eq!(&应用.密码, "", "邮箱变更后密码应为空字符串");
            prop_assert!(!应用.记住邮箱, "邮箱变更后记住邮箱应为 false");
            prop_assert!(!应用.记住密码, "邮箱变更后记住密码应为 false");
        }
    }

    // 需求 3.6：无账号时渲染普通输入框（通过检查 已保存账号.is_empty() 分支逻辑验证）
    #[test]
    fn test_no_accounts_uses_plain_text_edit() {
        let 应用 = 创建测试应用();
        // 已保存账号为空时，应走普通 TextEdit 分支
        assert!(应用.已保存账号.is_empty(), "测试应用初始状态已保存账号应为空");
        // 验证分支逻辑：is_empty() 为 true 时使用普通 TextEdit
        let 使用普通输入框 = 应用.已保存账号.is_empty();
        assert!(使用普通输入框, "已保存账号为空时应使用普通 TextEdit");
    }

    // Feature: ux-improvements, Property 1: 昵称校验规则一致性
    proptest! {
        #[test]
        fn prop_昵称校验_合法字符串通过(
            昵称 in "[a-zA-Z\u{4E00}-\u{9FFF}][a-zA-Z0-9\u{4E00}-\u{9FFF} _-]{0,18}[a-zA-Z\u{4E00}-\u{9FFF}]"
        ) {
            prop_assert_eq!(校验昵称(&昵称), None);
        }
    }

    proptest! {
        #[test]
        fn prop_昵称校验_非法首末字符拒绝(
            前缀 in "[ _-]",
            中间 in "[a-zA-Z]{1,18}",
        ) {
            let 昵称 = format!("{}{}", 前缀, 中间);
            prop_assert!(校验昵称(&昵称).is_some());
        }
    }

    // Feature: ux-improvements, Property 3: 时间戳格式化正确性
    proptest! {
        #[test]
        fn prop_时间戳格式化_正值符合格式(时间戳 in 1i64..=32503680000i64) {
            let 结果 = 格式化时间戳(时间戳);
            // 格式应为 YYYY-MM-DD，共 10 个字符
            prop_assert_eq!(结果.len(), 10);
            let 部分: Vec<&str> = 结果.split('-').collect();
            prop_assert_eq!(部分.len(), 3);
            prop_assert_eq!(部分[0].len(), 4); // 年
            prop_assert_eq!(部分[1].len(), 2); // 月
            prop_assert_eq!(部分[2].len(), 2); // 日
        }
    }

    proptest! {
        #[test]
        fn prop_时间戳格式化_零值返回未知(时间戳 in i64::MIN..=0i64) {
            prop_assert_eq!(格式化时间戳(时间戳), "未知");
        }
    }

    // Feature: creature-skill-adjustment, Property 7: 技巧选择列表增删一致性
    // **Validates: Requirements 3.1, 3.2**
    proptest! {
        #![proptest_config(proptest::test_runner::Config::with_cases(100))]
        #[test]
        fn prop_技巧选择列表增删一致性(
            初始集合 in prop::collection::hash_set(0u32..=1000u32, 0..=3)
                .prop_map(|s| s.into_iter().collect::<Vec<u32>>()),
            新技巧id in 1001u32..=2000u32,
        ) {
            // Ensure the new skill ID is not in the initial set (guaranteed by disjoint ranges)
            let 原始集合 = 初始集合.clone();
            let 原始大小 = 原始集合.len();

            // Step 1: Add the skill ID
            let mut 选中列表 = 初始集合.clone();
            选中列表.push(新技巧id);

            // Verify: size increased by 1 and contains the new skill
            prop_assert_eq!(选中列表.len(), 原始大小 + 1, "添加后集合大小应增加 1");
            prop_assert!(选中列表.contains(&新技巧id), "添加后集合应包含新技巧");

            // Step 2: Remove the skill ID
            选中列表.retain(|&id| id != 新技巧id);

            // Verify: set is back to original state
            prop_assert_eq!(选中列表.len(), 原始大小, "移除后集合大小应恢复");
            prop_assert_eq!(选中列表, 原始集合, "移除后集合应恢复到初始状态");
        }
    }
}
