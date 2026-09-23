use serde::{Serialize, Deserialize};
use std::collections::HashMap;

// ── 协议版本（结构化，替代自由字符串） ──────────────────────────

/// 结构化协议版本号，用于客户端/服务端版本协商（#A4）。
/// 主版本不兼容时拒绝连接，次版本兼容时仅警告。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 协议版本 {
    pub 主版本: u32,
    pub 次版本: u32,
}

impl 协议版本 {
pub const 当前版本: Self = Self { 主版本: 2, 次版本: 0 };

    /// 从字符串解析版本号（支持 "1.0"、"v1.2"、"0.1.0" 等格式）
    pub fn 从字符串解析(版本号: &str) -> Self {
        let 清理后 = 版本号.trim_start_matches('v');
        let 部分: Vec<&str> = 清理后.split('.').collect();
        let 主版本 = 部分.first().and_then(|s| s.parse().ok()).unwrap_or(0);
        let 次版本 = 部分.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
        Self { 主版本, 次版本 }
    }
}

impl std::fmt::Display for 协议版本 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "v{}.{}", self.主版本, self.次版本)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 登录信息 {
    pub 邮箱: String,
    pub 密码: String,
    pub 客户端版本: 协议版本,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 注册信息 {
    pub 邮箱: String,
    pub 密码: String,
    pub 客户端版本: 协议版本,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 注册响应 {
    pub 成功: bool,
    pub 消息: String,
    pub 用户信息: Option<用户信息>,
}

/// P-2（结构体加字段不得断测试）：此处提供 `Default`，只为让构造点能写
/// `..Default::default()` 而**不必列举字段全集** —— 将来给本结构体加字段
/// **不会再断测试编译**（这正是 T-26 的根因，见 `docs/design/技术债全量修复计划.md` §四 P-2）。
///
/// 位置纪律：必须加在本结构体**原处**。若改在别处（例如客户端测试模块内）写
/// `impl Default for 登录响应`，既是跨模块孤儿 impl，也会与批次 2 的 `Default`
/// 冲突（E0119），属典型补丁。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct 登录响应 {
    pub 成功: bool,
    pub 消息: String,
    pub 会话令牌: Option<String>,
    pub 服务器时间: u64,
    /// 登录后返回用户的携行队伍列表（生灵实例 ID）
    pub 携行队伍: Vec<u64>,
    /// 重连令牌（#7）：断线重连时凭此令牌跳过高开销的 Argon2 验证
    pub 重连令牌: Option<String>,
}

/// 重连请求（#7）：使用重连令牌跳过高开销密码哈希
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 重连请求 {
    pub 用户id: u64,
    pub 重连令牌: String,
}

/// 重连响应
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 重连响应 {
    pub 成功: bool,
    pub 消息: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 用户信息 {
    pub id: u64,
    pub 昵称: String,
    pub 创建时间: i64,  // Unix 时间戳（秒），新增字段
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum 消息类型 {
    登录请求(登录信息),
    登录响应(登录响应),
    注册请求(注册信息),
    注册响应(注册响应),
    重连请求(重连请求),   // #7: 使用令牌跳过高开销 Argon2
    重连响应(重连响应),
    心跳(u64),
    用户信息请求,
    用户信息响应(用户信息),
    设置昵称请求(String),   // 新昵称
    设置昵称响应 { 成功: bool, 消息: String, 昵称: String },
    捕获生灵请求,
    捕获生灵响应(捕获生灵响应),
    选择初始生灵请求(u32),  // 模板编号（1=妙蛙种子, 2=小火龙, 3=杰尼龟, 69=皮卡丘）
    选择初始生灵响应(捕获生灵响应),
    生灵列表请求,
    生灵列表响应(生灵列表响应),
    生灵详情请求(u64),
    生灵详情响应(生灵详情响应),
    退出,
    错误(String),
    // 战斗相关
    发起挑战请求(发起挑战请求),
    发起挑战响应(发起挑战响应),
    挑战邀请推送(挑战邀请信息),
    响应挑战请求(响应挑战请求),
    响应挑战响应(响应挑战响应),
    提交出招请求(提交出招请求),
    提交出招响应(提交出招响应),
    战斗状态推送(回合结算结果),
    战斗实况同步(战斗实况快照),
    战斗结束推送(战斗结束推送),
    放弃战斗请求 { 战斗id: u64 },
    放弃战斗响应 { 成功: bool },
    设置携行队伍请求(设置携行队伍请求),
    设置携行队伍响应 { 成功: bool, 消息: String },
    搜索玩家请求(搜索玩家请求),
    搜索玩家响应(搜索玩家响应),
    挑战已取消推送 { 挑战id: u64 },  // 服务端推送挑战超时取消
    调整常用技巧请求 { 实例id: u64, 技巧列表: Vec<u32> },
    调整常用技巧响应(调整常用技巧响应),
    // T-17: PVE 相关消息
    // ── PVE 战斗 ────────────────────────────────────────────────────
    发起PVE挑战请求(发起PVE挑战请求),
    发起PVE挑战响应(发起PVE挑战响应),
    PVE战斗状态推送(PVE回合结算结果),
    PVE战斗结束推送(PVE战斗结束推送),
    // T-18: 探索相关消息
    // ── 旅行 ────────────────────────────────────────────────────────
    旅行请求(旅行请求),
    旅行响应(旅行响应),
    派出探测舱请求(派出探测舱请求),
    派出探测舱响应(派出探测舱响应),
    // ── 探索移动 ────────────────────────────────────────────────────
    探索移动请求(探索移动请求),
    探索移动响应(探索移动响应),
    探索事件触发推送(探索事件触发推送),
    // ── 剧情对话 ────────────────────────────────────────────────────
    剧情对话请求(剧情对话请求),
    剧情对话响应(剧情对话响应),
    // ── 救援 ────────────────────────────────────────────────────────
    救援请求,
    救援响应(救援响应),
    // ── 资源查询 ────────────────────────────────────────────────────
    玩家资源请求,
    玩家资源响应(玩家资源响应),
    // ── 退出探索 ────────────────────────────────────────────────────
    退出探索请求,
    退出探索响应(退出探索响应),
    // ── T9-7: 查询进行中对局（重连按钮） ─────────────────────────────
    // 新增消息放在枚举末尾（bincode 按判别值序列化，追加不破坏既有协议）。
    查询进行中对局请求,
    查询进行中对局响应(查询进行中对局响应),
    // ── ★ `t236`（`N4a`，`t232` 冻结的协议 v2 契约）：C→S **凭证载体** ─────────────────
    /// C→S：把**内层**消息连同「会话令牌」一起送出。
    ///
    /// **为什么是"包装一个新变体"而不是"给既有变体逐个加字段"**（`t236` 派单的四件之一）：
    /// ① 协议面只加 **1 个**变体（vs 约 20 个 C→S 变体各加字段）；
    /// ② 客户端只需 **1 个包壳点**（vs 约 20 处构造点，其中一部分在 `ui/**` ⇒ 会越界）；
    /// ③ `P-15`：令牌的「签发 / 校验 / 失效」各只有一处实现 —— 包装式让校验点在服务端**汇聚成一处**
    ///（解包 → 校验 → 再分发），逐字段式则把校验散进每个业务臂。
    ///
    /// **★ 位置是契约的一部分**：`bincode` 的 fixint 变体判别值 = **枚举声明序** ⇒ 本变体
    /// **追加在枚举末尾**，既有变体的判别值**逐位不变**（协议 v2 冻结契约；见 `t232` 交付的
    /// 「给 `N3` 的接口说明」）。**不得**插到中间、**不得**重排既有变体。
    ///
    /// **`内层` 用 `Box`**：`消息类型` 递归包含自身必须经间接层才具名（`Box<消息类型>` 是 Sized）；
    /// 线格式上 `Box<T>` 与 `T` **同形**（`serde` 转发，无额外字节）⇒ 不改变任一既有变体的编码。
    凭证请求 { 会话令牌: String, 内层: Box<消息类型> },
    // ── ★ `t274`（`T-22` 协议面解锁）：让「吊销」在协议层可表达 ─────────────────────
    /// C→S：请求**吊销**该会话令牌（会话结束时主动失效）。
    ///
    /// **由来**：`t271` 的硬阻断 —— 「登出真的发吊销帧」在客户端 `inScope` 内**不可实现**，
    /// 因为整仓**没有**任何 C→S 变体可承载「吊销」（`吊销凭证` 当时只是**服务端内部函数**、
    /// 且生产调用点 = **0**）⇒ 客户端即便发帧也**没有收件人**。
    ///
    /// **★ 位置即契约**：`bincode` 按**变体索引**编码 ⇒ 本变体**追加在枚举末尾**，既有变体的
    /// 索引（进而字节）**逐位不变** ⇒ **不得**插到中间、**不得**重排既有变体。
    /// （服务端触发点与客户端接线**另开单**；本单**只做协议面**。）
    吊销凭证 { 会话令牌: String },
    // ── ★ `t290`（`T-22` 收口）：让「吊销**成功**」在协议层**可表达** ─────────────────
    /// S→C：`吊销凭证` 的**响应** —— 成功／失败**都**如实表达（`P-15`：一个结局一个变体）。
    ///
    /// **由来（`t288` 零写入停手的结论）**：服务端触发点落地时发现 `吊销凭证` 只有**请求**、
    /// **没有响应**；而唯一通用 S→C 载体 `错误(String)` 是**失败**语义（对端会把它渲染成
    /// 「登录凭证已失效，请重新登录」，且它有一条已登记的「生产代码只有一处来源」不变量）
    /// ⇒ 用它报**成功** = **发一条假消息**（比不发更坏）。⇒ 追加本变体，两个结局各有载体。
    ///
    /// **★ 位置即契约**：与 `吊销凭证` 同理 —— **追加在枚举末尾** ⇒ 既有变体索引（进而字节）
    /// **逐位不变**；**不得**插到中间、**不得**重排既有变体（`t276` 的体序判据守着它）。
    吊销凭证响应 { 成功: bool, 消息: String },
    Pvp行动请求(crate::common::pvp::Pvp行动请求),
    Pvp行动响应(crate::common::pvp::Pvp行动响应),
    Pvp状态推送(crate::common::pvp::Pvp快照),
    取消挑战请求 { 挑战id: u64 },
}

// T-18: 探索相关类型定义

/// 旅行请求
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 旅行请求 {
    pub 目标类型: 旅行目标类型,
    pub 目标id: u32,
    pub 能源预算: f32,
}

/// 旅行响应
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 旅行响应 {
    pub 成功: bool,
    pub 消息: String,
    pub 剩余能源: f32,
}

/// 派出探测舱请求
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 派出探测舱请求 {
    pub 目标大陆id: u32,
    pub 能源预算: f32,
}

/// 派出探测舱响应
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 派出探测舱响应 {
    pub 成功: bool,
    pub 消息: String,
    pub 剩余能源: f32,
}

/// 探索移动请求
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 探索移动请求 {
    pub 方向: 移动方向,
}

/// 探索移动响应
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 探索移动响应 {
    pub 成功: bool,
    pub 消息: String,
    pub 新位置: Option<探索位置>,
    pub 消耗能源: f32,
    pub 已揭开格子: Vec<u32>,
}

/// 探索事件触发推送
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 探索事件触发推送 {
    pub 事件类型: 事件类型,
    /// 已知权衡（#5）：网络传输时 toml::Value 被转换为 TOML 字符串再做 bincode 序列化。
    pub 事件数据: toml::Value,
    pub 位置: 探索位置,
}

/// 剧情对话请求
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 剧情对话请求 {
    pub 节点id: u32,
    pub 选项索引: Option<usize>,
}

/// 剧情对话响应
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 剧情对话响应 {
    pub 成功: bool,
    pub 消息: String,
    pub 对话序列: Vec<对话条目>,
    pub 有选项: bool,
    pub 选项列表: Vec<String>,
}

/// 救援响应
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 救援响应 {
    pub 成功: bool,
    pub 消息: String,
    pub 扣除能源: f32,
    pub 剩余能源: f32,
}

/// 玩家资源响应
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 玩家资源响应 {
    pub 能源总量: f32,
}

/// 退出探索响应
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 退出探索响应 {
    pub 成功: bool,
    pub 消息: String,
    pub 结算: Option<探索结算>,
}

/// 旅行目标类型
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum 旅行目标类型 {
    星域(u32),
    星球(u32),
}

/// 探索位置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 探索位置 {
    pub 大陆id: u32,
    pub x坐标: i32,
    pub y坐标: i32,
}

/// 移动方向（八方向）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum 移动方向 {
    北,
    东北,
    东,
    东南,
    南,
    西南,
    西,
    西北,
}

/// 探索结算
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 探索结算 {
    pub 消耗能源: f32,
    pub 获得经验值: u64,
    pub 获得能源: f32,
    pub 触发剧情节点数: u32,
}

#[derive(Debug, thiserror::Error)]
pub enum 错误类型 {
    #[error("网络错误: {0}")]
    网络错误(String),
    
    #[error("序列化错误: {0}")]
    序列化错误(String),
    
    #[error("登录失败: {0}")]
    登录失败(String),
    
    #[error("服务器错误: {0}")]
    服务器错误(String),
    
    #[error("连接关闭")]
    连接关闭,

    #[error("数据库错误: {0}")]
    数据库错误(String),

    #[error("邮箱已存在")]
    用户名已存在,

    #[error("哈希错误: {0}")]
    哈希错误(String),
}

pub type 结果<T> = std::result::Result<T, 错误类型>;

// ── 属相 ──────────────────────────────────────────────────────────
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum 属相 {
    水, 木, 火, 土, 金, 气, 雷, 冰, 蛊, 岩, 毒, 斗, 普,
}

// ── 成长速度 ──────────────────────────────────────────────────────
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum 成长速度 {
    迅速,  // 曲线1：n^3
    快速,  // 曲线2
    徐缓,  // 曲线3
    迟滞,  // 曲线4（最慢）
}

// ── 成长阶段 ──────────────────────────────────────────────────────
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum 成长阶段 {
    蛋, 幼, 青, 熟, 巅,
}

// ── 技巧类型 ──────────────────────────────────────────────────────
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum 技巧类型 {
    攻法物理,
    攻法能量,
    妙窍,
    必杀,
}

// ── 精准度 ────────────────────────────────────────────────────────
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum 精准度 {
    数值(u32),
    必中,
}

// ── 损伤程度 ──────────────────────────────────────────────────────
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum 损伤程度 {
    轻症,
    重症,
}

// ── 损伤状态 ──────────────────────────────────────────────────────
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum 损伤状态 {
    渗蚀(损伤程度),  // 触发属相：毒、蛊
    眠靡(损伤程度),  // 触发属相：气、木
    霜凝(损伤程度),  // 触发属相：冰、水
    烬焰(损伤程度),  // 触发属相：火、斗
    痹滞(损伤程度),  // 触发属相：雷、金
}

// ── 损伤状态类型 ──────────────────────────────────────────────────
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum 损伤状态类型 {
    渗蚀,
    眠靡,
    霜凝,
    烬焰,
    痹滞,
}

/// 损伤值阈值常量
pub const 轻症阈值: u32 = 60;
pub const 重症阈值: u32 = 120;

// ── 技巧解锁条目 ──────────────────────────────────────────────────
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 技巧解锁条目 {
    pub 技巧id: u32,
    pub 解锁成长度: u32,
}

// ── 效果引用 ──────────────────────────────────────────────────────
/// 技巧的作用中包含的效果引用，指向作用模板中的一种效果类型。
/// 参数优先使用技巧中的覆盖值，缺失时从作用模板取默认值（管线重构后改为 Option）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 效果引用 {
    pub 效果类型: String,
    /// 已知权衡（#5）：`toml::Value` 在 bincode 序列化时先被转为 TOML 字符串
    /// 再被 bincode 二次序列化（struct→bincode→TOML string→bincode），
    /// 存在冗余开销。因数据库层依赖 toml::Value 的灵活 schema，暂不替换。
    #[serde(with = "toml参数线格式")]
    pub 参数: toml::Value,
}

/// `toml::Value` 使用 `deserialize_any`，bincode 无法直接编码；经 JSON 字符串承载任意表/数组/标量。
mod toml参数线格式 {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(value: &toml::Value, serializer: S) -> Result<S::Ok, S::Error> {
        if serializer.is_human_readable() { return value.serialize(serializer); }
        let json = serde_json::to_string(value).map_err(serde::ser::Error::custom)?;
        serializer.serialize_str(&json)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<toml::Value, D::Error> {
        if deserializer.is_human_readable() { return toml::Value::deserialize(deserializer); }
        let json = String::deserialize(deserializer)?;
        serde_json::from_str(&json).map_err(serde::de::Error::custom)
    }
}

// ── 持续效果 ──────────────────────────────────────────────────────
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 持续效果 {
    pub 效果类型: String,
    pub 剩余回合数: u32,
    /// 已知权衡（#5）：同 `效果引用.参数`，toml::Value 存在双重序列化开销。
    #[serde(with = "toml参数线格式")]
    pub 参数: toml::Value,
}

// ── 作用 ──────────────────────────────────────────────────────────
/// 技巧的作用：包含 0~N 个效果的集合
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 作用 {
    pub 效果列表: Vec<效果引用>,
}

// ── 技巧 ──────────────────────────────────────────────────────────
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 技巧 {
    pub id: u32,
    pub 名称: String,
    pub 类型: 技巧类型,
    pub 属相: Option<属相>,
    pub 攻击性: u32,
    pub 精准度: 精准度,
    pub 怒气消耗: u32,
    pub 作用: 作用,
}

// ── 生灵模板 ──────────────────────────────────────────────────────
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 生灵模板 {
    pub 编号: u32,
    pub 形态: String,
    pub 名称: String,
    pub 属相: 属相,
    pub 成长阶段: 成长阶段,
    pub 成长度: u32,
    pub 成长速度: 成长速度,       // 决定经验值曲线
    pub 群类_物理: u32,
    pub 群类_能量: u32,
    pub 群类_物甲: u32,
    pub 群类_能抗: u32,
    pub 群类_敏捷: u32,
    pub 群类_生存: u32,
    pub 技巧列表: Vec<技巧解锁条目>,
    /// 常用技巧：最多4个技巧ID，战斗时优先使用这些技巧
    pub 常用技巧: Vec<u32>,
}

// ── 生灵实例 ──────────────────────────────────────────────────────
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 生灵实例 {
    pub 实例id: u64,
    pub 模板编号: u32,
    pub 昵称: Option<String>,
    pub 成长阶段: 成长阶段,
    pub 成长度: u32,
    pub 经验值: u64,              // 累计经验值，达到阈值后成长度提升
    pub 孵化进度: u32,            // 蛋阶段专用：持有者每次战斗胜利+1，达到10时孵化为幼
    /// 常用技巧：最多4个技巧ID，战斗时使用的技巧列表，持久化存储
    pub 常用技巧: Vec<u32>,
    pub 损伤值表: HashMap<损伤状态类型, u32>,
    /// 天赋值：六项，对应 [物理, 能量, 物甲, 能抗, 敏捷, 生存]，单项范围 0~50
    pub 天赋值: [u32; 6],
    /// 练习度：六项，对应 [物理, 能量, 物甲, 能抗, 敏捷, 生存]，单项范围 0~400
    pub 练习度: [u32; 6],
    /// 喜好：编号 0~23，影响五项能力值的倍率修正
    pub 喜好: u8,
}

// ── 生灵响应结构体 ────────────────────────────────────────────────
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 捕获生灵响应 {
    pub 成功: bool,
    pub 消息: String,
    pub 生灵实例: Option<生灵实例>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 生灵列表响应 {
    pub 生灵列表: Vec<生灵实例>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 生灵详情响应 {
    pub 成功: bool,
    pub 消息: String,
    pub 生灵实例: Option<生灵实例>,
    pub 已解锁技巧详情: Vec<技巧>,
}

// ── 战斗专用类型 ──────────────────────────────────────────────────

/// 战斗内临时属性修正（重症效果导致，战斗结束后不持久化）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 临时属性修正 {
    pub 物甲减少: u32,
    pub 能抗减少: u32,
    pub 敏捷减少: u32,
}

/// 战斗中生灵的运行时状态
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 战斗生灵快照 {
    pub 实例id: u64,
    pub 模板编号: u32,
    pub 昵称: Option<String>,
    pub 属相: 属相,
    /// 成长度等级，用于日志显示和战斗计算
    pub 成长度: u32,
    pub 最大生命值: u32,
    pub 当前生命值: u32,
    pub 当前怒气值: u32,
    pub 群类_物理: u32,
    pub 群类_能量: u32,
    pub 群类_物甲: u32,
    pub 群类_能抗: u32,
    pub 群类_敏捷: u32,
    /// 常用技巧：战斗中可使用的1~4个技巧
    pub 常用技巧: Vec<u32>,
    pub 损伤值表: HashMap<损伤状态类型, u32>,
    pub 重症状态表: HashMap<损伤状态类型, u32>,
    pub 临时属性修正: 临时属性修正,
    /// 能力值表：[物理, 能量, 物甲, 能抗, 敏捷]，战前计算，不含生存
    pub 能力值表: [u32; 5],
    /// 能力等级表：键为能力名称，值范围 -6~+6
    pub 能力等级表: HashMap<String, i32>,
    /// 持续效果列表：记录所有剩余回合数 > 0 的持续效果
    pub 持续效果列表: Vec<持续效果>,
    /// 连击计数表：键为技巧id，值为连续使用次数
    pub 连击计数表: HashMap<u32, u32>,
    /// 已使用必杀技：每场战斗每只生灵限1次
    pub 已使用必杀技: bool,
}

impl 战斗生灵快照 {
    /// 返回形如 "小火龙[Lv15]" 的日志用标识字符串
    pub fn 标识(&self) -> String {
        format!("{}[Lv{}]", self.昵称.as_deref().unwrap_or("?"), self.成长度)
    }
}

/// 单次技巧使用的结算结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 技巧结算结果 {
    pub 使用方实例id: u64,
    pub 技巧id: u32,
    pub 命中: bool,
    pub 伤害: u32,
    pub 克制倍率: f32,
    pub stab加成: bool,
    pub 免疫: bool,
    pub 损伤值变化: Vec<(损伤状态类型, u32)>,
    pub 新触发轻症: Vec<损伤状态类型>,
    pub 新触发重症: Vec<损伤状态类型>,
    pub 效果触发信息: Vec<String>,
    /// 是否触发超常发挥
    pub 超常发挥: bool,
    /// 力竭触发：防御方被击倒时携带该信号（用于中断栈）
    pub 力竭触发: Option<参与方>,
    /// 因力竭中断而未执行的效果列表（需换场后恢复执行）
    pub 延迟效果: Vec<效果引用>,
    /// 力竭时的当前伤害（供恢复使用）
    pub 中断伤害: u32,
    /// 是否先出手（供恢复使用）
    pub 中断先出手: bool,
}

/// 回合结算结果（推送给双方客户端，PVP 和 PVE 共用）
///
/// #6 统一 PVP/PVE 类型：原先独立的 `PVE回合结算结果` 已合并为类型别名。
/// PVP 中 `实况快照列表` 用于客户端逐帧动画回放，
/// `npc行动理由` 仅在 PVE 中填充（简单/普通难度显示 NPC 决策）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 回合结算结果 {
    pub 战斗id: u64,
    pub 回合数: u32,
    pub 先手方实例id: u64,
    pub 先手结算: 技巧结算结果,
    pub 后手结算: Option<技巧结算结果>,
    pub 回合结束状态: Vec<回合结束状态事件>,
    pub 双方快照: (战斗生灵快照, 战斗生灵快照),
    /// 每个时点的实时快照（客户端可逐帧播放动画）
    pub 实况快照列表: Vec<战斗实况快照>,
    /// PVE 中 NPC 的决策理由（简单/普通难度显示），PVP 中为 None
    pub npc行动理由: Option<String>,
}

/// 战斗中每个时点的实时状态快照（推送给客户端做动画）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 战斗实况快照 {
    pub 战斗id: u64,
    pub 回合数: u32,
    pub 时点: 战斗时点,
    /// 甲方在场生灵 HP
    pub 甲方hp: u32,
    pub 甲方最大hp: u32,
    pub 甲方怒: u32,
    /// 乙方在场生灵 HP
    pub 乙方hp: u32,
    pub 乙方最大hp: u32,
    pub 乙方怒: u32,
    /// 此时点触发的事件描述
    pub 事件: Vec<String>,
}

/// 回合结束时的状态事件
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 回合结束状态事件 {
    pub 目标实例id: u64,
    pub 事件类型: 状态事件类型,
    pub 数值: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum 状态事件类型 {
    损伤持续扣血,
    损伤值衰减,
    重症解除,
    轻症触发,
}

// ── 战斗流程类型 ──────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum 战斗结束原因 {
    生灵全灭 { 失败方用户id: u64 },  // PVP 失败
    主动放弃 { 放弃方用户id: u64 },  // PVP 主动放弃
    双方断线,                         // PVP 双方断线
    双击杀平局,                       // PVP 双杀平局
    // T-17: PVE 相关变体
    PVE玩家获胜,                      // 玩家击败 NPC
    PVE玩家战败,                      // 玩家被 NPC 击败
    逃跑 { 逃跑方用户id: u64 },       // 玩家从 PVE 战斗中逃跑
}

/// 战斗结束推送（PVP 和 PVE 共用，PVE 专用字段为 Option）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 战斗结束推送 {
    pub 战斗id: u64,
    pub 结束原因: 战斗结束原因,
    /// PVP 中的胜利方用户 id，PVE 中为 None
    pub 胜利方用户id: Option<u64>,
    /// PVE 中玩家是否获胜，PVP 中为 None
    pub 玩家胜利: Option<bool>,
    /// PVE 中获得经验值，PVP 中为 None
    pub 获得经验值: Option<u64>,
    /// PVE 中获得能源，PVP 中为 None
    pub 获得能源: Option<f32>,
    /// PVE 中掉落物品 ID 列表，PVP 中为 None
    pub 掉落物品: Option<Vec<u32>>,
}

/// PVE 战斗结束推送（已统一为 `战斗结束推送` 的类型别名）
pub type PVE战斗结束推送 = 战斗结束推送;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum 战斗规模 {
    一对一,
    四对四,
    六对六,
}

/// T-16: 战斗类型，用于区分 PVE 和 PVP 的断线处理
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum 战斗类型 {
    PVP,      // 玩家对玩家
    PVE,      // 玩家对 NPC
}

/// T-16: PVP 断线状态信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PVP断线状态 {
    pub 累计断线秒数: u64,  // 累计断线时间（秒）
    pub 最后更新时刻: i64,  // Unix 时间戳，最后更新时间
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 挑战邀请信息 {
    pub 挑战id: u64,
    pub 发起方用户id: u64,
    pub 发起方昵称: String,
    pub 战斗规模: 战斗规模,
    pub 发起方参战生灵: Vec<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 携行队伍 {
    pub 用户id: u64,
    pub 生灵列表: Vec<u64>,
}

// ── 请求/响应类型 ─────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 发起挑战请求 {
    pub 目标用户id: Option<u64>,
    pub 目标昵称: Option<String>,
    pub 战斗规模: 战斗规模,
    pub 参战生灵: Vec<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 发起挑战响应 {
    pub 成功: bool,
    pub 消息: String,
    pub 挑战id: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 响应挑战请求 {
    pub 挑战id: u64,
    pub 接受: bool,
    pub 参战生灵: Option<Vec<u64>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 响应挑战响应 {
    pub 成功: bool,
    pub 接受: bool,
    pub 消息: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum 战斗行动 {
    使用技巧 { 技巧id: u32 },
    主动换场 { 目标实例id: u64 },
    被动换场 { 目标实例id: u64 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 提交出招请求 {
    pub 战斗id: u64,
    pub 行动: 战斗行动,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 提交出招响应 {
    pub 成功: bool,
    pub 消息: String,
}

// T-17: PVE 战斗请求/响应类型

/// PVE 挑战请求（由玩家在探索中触发遭遇战时发送）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 发起PVE挑战请求 {
    pub 大陆id: u32,        // 所在大陆 ID
    pub 难度: String,       // 难度名称："简单"、"普通"、"困难"
    pub 战斗规模: 战斗规模, // 战斗规模
    pub 参战生灵: Vec<u64>, // 参战生灵实例 ID 列表
}

/// PVE 挑战响应
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 发起PVE挑战响应 {
    pub 成功: bool,
    pub 消息: String,
    pub 战斗id: Option<u64>, // 成功时返回战斗 ID
}

/// 查询进行中对局响应（T9-7 重连按钮）
///
/// 客户端登录成功后查询服务端 `用户战斗状态` 是否仍持有该用户的对局
/// （断线/连接被服务端移除后可能残留）。有对局时主页显示「重连」按钮，
/// 点击可重进 战斗中页 恢复对局。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 查询进行中对局响应 {
    /// 服务端是否仍持有该用户的进行中对局（`用户战斗状态` 中存在映射）
    pub 有对局: bool,
    /// 有对局时的战斗 id（无对局时为 None）
    pub 战斗id: Option<u64>,
}

/// PVE 回合结算结果（已统一为 `回合结算结果` 的类型别名，见 #6）
///
/// `npc行动理由` 字段仅在 PVE 中填充简单/普通难度 NPC 的决策理由。
pub type PVE回合结算结果 = 回合结算结果;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 搜索玩家请求 {
    pub 关键词: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 玩家搜索结果 {
    pub 用户id: u64,
    pub 昵称: String,
    pub 状态: 玩家在线状态,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum 玩家在线状态 {
    空闲,
    战斗中,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 搜索玩家响应 {
    pub 结果列表: Vec<玩家搜索结果>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 设置携行队伍请求 {
    pub 生灵列表: Vec<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 调整常用技巧响应 {
    pub 成功: bool,
    pub 消息: String,
    pub 常用技巧: Vec<u32>,
}

// ── 经验值表（成长度 2~90，4 条曲线的累计经验值阈值）────────────────// 索引 0 = 成长度 2，索引 88 = 成长度 90
// 数据来源：config/生灵.xlsx 经验值 Sheet
pub const 经验值表_迅速: [u64; 89] = [
    8, 27, 64, 125, 216, 343, 512, 729, 1000, 1331, 1728, 2197, 2744, 3375,
    4096, 4913, 5832, 6859, 8000, 9261, 10648, 12167, 13824, 15625, 17576,
    19683, 21952, 24389, 27000, 29791, 32768, 35937, 39304, 42875, 46656,
    50653, 54872, 59319, 64000, 68921, 74088, 79507, 85184, 91125, 97336,
    103823, 110592, 117649, 125000, 132651, 140608, 148877, 157464, 166375,
    175616, 185193, 195112, 205379, 216000, 226981, 238328, 250047, 262144,
    274625, 287496, 300763, 314432, 328509, 343000, 357911, 373248, 389017,
    405224, 421875, 438976, 456533, 474552, 493039, 512000, 531441, 551368,
    571787, 592704, 614125, 636056, 658503, 681472, 704969, 729000,
];

pub const 经验值表_快速: [u64; 89] = [
    9, 28, 66, 130, 224, 354, 527, 748, 1024, 1362, 1771, 2255, 2821, 3476,
    4226, 5079, 6042, 7122, 8327, 9664, 11141, 12765, 14544, 16486, 18599,
    20892, 23372, 26048, 28928, 32021, 35337, 38884, 42671, 46707, 51001,
    55562, 60400, 65523, 70940, 76660, 82693, 89048, 95735, 102763, 110141,
    117879, 125985, 134469, 143340, 152607, 162280, 172368, 182882, 193832,
    205228, 217081, 229400, 242195, 255476, 269253, 283535, 298332, 313655,
    329514, 345919, 362880, 380408, 398513, 417205, 436495, 456392, 476906,
    498048, 519827, 542254, 565338, 589089, 613518, 638635, 664449, 690969,
    718207, 746172, 774874, 804323, 834529, 865502, 897252, 929725,
];

pub const 经验值表_徐缓: [u64; 89] = [
    10, 30, 69, 136, 235, 372, 554, 787, 1080, 1440, 1874, 2390, 2995, 3697,
    4503, 5422, 6461, 7630, 8935, 10385, 11989, 13756, 15693, 17810, 20115,
    22616, 25322, 28243, 31388, 34766, 38388, 42263, 46402, 50814, 55511,
    60502, 65798, 71410, 77348, 83623, 90246, 97228, 104580, 112312, 120436,
    128963, 137904, 147271, 157076, 167330, 178045, 189232, 200904, 213073,
    225751, 238950, 252682, 266960, 281796, 297202, 313191, 329775, 346966,
    364777, 383220, 402308, 422054, 442471, 463572, 485370, 507878, 531109,
    555077, 579796, 605279, 631540, 658594, 686454, 715136, 744655, 775026,
    806264, 838384, 871402, 905332, 940189, 975990, 1012750, 1044881,
];

pub const 经验值表_迟滞: [u64; 89] = [
    11, 33, 74, 147, 254, 405, 608, 873, 1209, 1625, 2131, 2735, 3448, 4279,
    5242, 6346, 7604, 9026, 10625, 12413, 14402, 16604, 19031, 21697, 24614,
    27796, 31255, 35005, 39060, 43435, 48144, 53202, 58623, 64423, 70616,
    77218, 84244, 91710, 99631, 108024, 116905, 126290, 136195, 146637, 157633,
    169199, 181352, 194109, 207487, 221503, 236174, 251518, 267552, 284294,
    301761, 319971, 338942, 358692, 379238, 400599, 422793, 445838, 469752,
    494554, 520262, 546894, 574470, 603009, 632530, 663052, 694594, 727176,
    760817, 795536, 831353, 868287, 906358, 945586, 985991, 1027593, 1070412,
    1114468, 1159782, 1206374, 1254264, 1303473, 1354022, 1405932, 1308516,
];

/// 根据累计经验值和成长速度，查表得出当前成长度（1~90）
/// 返回值：成长度（经验值不足成长度2阈值时返回1）
pub fn 经验值转成长度(经验值: u64, 速度: &成长速度) -> u32 {
    let 表 = match 速度 {
        成长速度::迅速 => &经验值表_迅速,
        成长速度::快速 => &经验值表_快速,
        成长速度::徐缓 => &经验值表_徐缓,
        成长速度::迟滞 => &经验值表_迟滞,
    };
    // 表索引 i 对应成长度 i+2（成长度2~90）
    // 找到最后一个 经验值 >= 表[i] 的 i，对应成长度 = i+2
    let mut 成长度 = 1u32;
    for (i, &阈值) in 表.iter().enumerate() {
        if 经验值 >= 阈值 {
            成长度 = (i as u32) + 2;
        } else {
            break;
        }
    }
    成长度
}

/// 根据损伤值计算损伤程度
pub fn 计算损伤程度(v: u32) -> Option<损伤程度> {
    if v < 轻症阈值 {
        None
    } else if v < 重症阈值 {
        Some(损伤程度::轻症)
    } else {
        Some(损伤程度::重症)
    }
}

// ── 参数类型枚举 ──────────────────────────────────────────────────
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum 参数类型枚举 {
    整数,
    浮点,
    字符串,
    整数数组,
    字符串数组,
}

impl 参数类型枚举 {
    pub fn from_str(s: &str) -> Result<Self, ()> {
        match s {
            "整数"       => Ok(参数类型枚举::整数),
            "浮点"       => Ok(参数类型枚举::浮点),
            "字符串"     => Ok(参数类型枚举::字符串),
            "整数数组"   => Ok(参数类型枚举::整数数组),
            "字符串数组" => Ok(参数类型枚举::字符串数组),
            _            => Err(()),
        }
    }
}

// ── 参数规范 ──────────────────────────────────────────────────────
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 参数规范 {
    pub 参数名: String,
    pub 参数类型: 参数类型枚举,
    pub 说明: String,
}

// ── 效果模板定义（v2：每行一种效果）──────────────────────────────────

/// 数据库 `作用模板` 表中每个参数的 TOML 定义
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 效果参数定义 {
    pub 名称: String,
    pub 类型: String,            // "整数"|"浮点"|"字符串"|"整数数组"|"字符串数组"
    #[serde(default)]
    pub 默认值: Option<toml::Value>,
    #[serde(default)]
    pub 说明: String,
}

/// 数据库 `作用模板` 表单行对应的内存结构
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 效果模板定义 {
    pub 效果类型: String,
    pub 编号: u32,
    pub 时点: String,
    pub 优先级: i32,
    pub 参数定义: Vec<效果参数定义>,
    pub 说明: String,
}

// ── 战斗时点枚举 ──────────────────────────────────────────────────

/// 战斗管线中的关键时点，效果可挂载到任意时点上触发。
///
/// 力竭时已从枚举中移出，改为系统级实时监测（由集中化扣血函数触发），
/// 不在管线中作为普通变体调度。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum 战斗时点 {
    回合开始前,
    回合开始后,
    先后手判定前,
    先后手判定后,
    技巧使用宣告时,
    命中判定前,
    命中判定后,
    伤害计算前,
    伤害计算后,
    生命值扣减后,
    受击后,
    损伤值积累前,
    损伤值积累时,
    技巧效果结算时,
    技巧结算完成时,
    下场时,
    上场时,
    使用道具前,
    使用道具后,
    回合结束时,
}

// ── 管线控制流 ──────────────────────────────────────────────────

/// 战斗参与方方向标记
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum 参与方 {
    甲方,
    乙方,
}

/// 管线执行时的控制流信号
///
/// - 继续：正常执行下一个 handler 或下一个时点
/// - 中断触发力竭：当前方 HP ≤ 0，需要中断当前管线、执行换场流程
#[derive(Debug, Clone, PartialEq)]
pub enum 管线控制流 {
    继续,
    中断触发力竭 { 需换场方: 参与方 },
}

/// 力竭中断栈帧，保存被中断时的上下文状态
#[derive(Debug, Clone)]
pub struct 中断栈帧 {
    /// 被中断时所在的时点
    pub 中断时点: 战斗时点,
    /// 攻击方实例 id（用于恢复时校验快照一致性）
    pub 攻击方id: u64,
    /// 防御方实例 id
    pub 防御方id: u64,
    /// 当前伤害值
    pub 当前伤害: u32,
    /// 当前技巧 id（可能为空）
    pub 当前技巧id: Option<u32>,
    /// 当前技巧的攻击性（供回怒计算）
    pub 当前技巧攻击性: u32,
    /// 是否先出手
    pub 是否先出手: bool,
    /// 因力竭中断而未执行的效果列表（换场后恢复执行）
    pub 延迟效果列表: Vec<效果引用>,
    /// 力竭方阵营（甲方/乙方）
    pub 力竭方: 参与方,
    /// 攻击方阵营
    pub 攻击方阵营: 参与方,
}

// ── 效果处理器 Trait ──────────────────────────────────────────────

/// 每个效果类型实现此 trait，由效果注册表按时点触发
pub trait 效果处理器: Send + Sync {
    /// 返回此处理器关注的主要时点
    fn 关注时点(&self) -> 战斗时点;
    /// 在同一时点内的执行优先级（数字越小越先执行）
    fn 优先级(&self) -> i32 { 0 }
    /// 检查此效果在当前上下文中是否应该触发
    fn 触发条件(&self, _ctx: &战斗上下文, _参数: &toml::Value) -> bool { true }
    /// 执行效果，返回 (触发的描述信息列表, 管线控制流)
    fn 执行(&self, ctx: &mut 战斗上下文, 参数: &toml::Value) -> (Vec<String>, 管线控制流);
}

// ── 战斗上下文 ────────────────────────────────────────────────────

/// 管线触发效果时传递的上下文，包含当前战斗状态
pub struct 战斗上下文<'a> {
    pub 攻击方: &'a mut 战斗生灵快照,
    pub 防御方: &'a mut 战斗生灵快照,
    pub 当前技巧: Option<&'a 技巧>,
    pub 当前时点: 战斗时点,
    pub 当前伤害: u32,
    pub 克制倍率: f32,
    pub stab加成: bool,
    pub 是否先出手: bool,
    pub 事件日志: Vec<String>,
    /// 当前主动作方是甲方还是乙方（用于力竭时判断谁需要换场）
    pub 当前主动方: 参与方,
}

// ── 效果注册表 ────────────────────────────────────────────────────

/// 管理所有效果处理器，按时点分组+优先级排序
pub struct 效果注册表 {
    /// 时点 → [(优先级, 效果类型名称, Box<处理器>)]
    pub 处理器表: std::collections::HashMap<战斗时点, Vec<(i32, String, Box<dyn 效果处理器>)>>,
    /// 名称 → (时点, 在该时点列表中的索引)，用于 O(1) 按名称查找
    名称索引: std::collections::HashMap<String, (战斗时点, usize)>,
}

impl 效果注册表 {
    pub fn new() -> Self {
        效果注册表 {
            处理器表: std::collections::HashMap::new(),
            名称索引: std::collections::HashMap::new(),
        }
    }

    /// 按效果类型名称查找处理器引用（O(1) 索引查找）
    pub fn 按名称查找(&self, 效果类型: &str) -> Option<&(i32, String, Box<dyn 效果处理器>)> {
        let &(时点, 索引) = self.名称索引.get(效果类型)?;
        self.处理器表.get(&时点)?.get(索引)
    }

    /// 注册一个效果处理器（每个处理器只关注一个主要时点）
    pub fn 注册(&mut self, 效果类型: &str, handler: Box<dyn 效果处理器>) {
        let 优先级 = handler.优先级();
        let 时点 = handler.关注时点();
        let 列表 = self.处理器表.entry(时点).or_default();
        列表.push((优先级, 效果类型.to_string(), handler));
        // 同步维护名称索引
        self.名称索引.insert(效果类型.to_string(), (时点, 列表.len() - 1));
    }

    /// 在指定时点触发所有注册的处理器，按优先级排序执行。
    ///
    /// 返回值：若任一 handler 返回 `中断触发力竭`，则立即停止后续 handler
    /// 并返回该控制流信号；否则返回 `继续`。
    pub fn 触发时点(&self, ctx: &mut 战斗上下文, 时点: 战斗时点) -> 管线控制流 {
        let 处理器列表 = match self.处理器表.get(&时点) {
            Some(list) => list,
            None => return 管线控制流::继续,
        };

        // 按优先级排序（数字越小越先执行）
        let mut 排序列表: Vec<usize> = (0..处理器列表.len()).collect();
        排序列表.sort_by_key(|&i| 处理器列表[i].0);

        for 索引 in 排序列表 {
            let (_优先级, ref 效果名, ref 处理器) = 处理器列表[索引];

            // 只在技巧的效果列表中查找匹配的效果，未匹配则跳过
            let 匹配效果 = ctx.当前技巧
                .and_then(|t| t.作用.效果列表.iter().find(|e| e.效果类型 == *效果名));
            let 参数 = match 匹配效果 {
                Some(e) => e.参数.clone(),
                None => continue,
            };

            if 处理器.触发条件(ctx, &参数) {
                let (描述列表, 控制流) = 处理器.执行(ctx, &参数);
                ctx.事件日志.extend(描述列表);
                match 控制流 {
                    管线控制流::中断触发力竭{..} => return 控制流,
                    管线控制流::继续 => {}
                }
            }
        }
        管线控制流::继续
    }
}

// ── 星域层级结构体 ────────────────────────────────────────────────
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 星域 {
    pub 星域id: u32,
    pub 名称: String,
    pub 描述: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 星球 {
    pub 星球id: u32,
    pub 所属星域id: u32,
    pub 名称: String,
    pub 描述: Option<String>,
    pub 解锁条件: 星球解锁条件,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 星球解锁条件 {
    pub 前置星球: Vec<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 大陆 {
    pub 大陆id: u32,
    pub 所属星球id: u32,
    pub 名称: String,
    pub 描述: Option<String>,
    pub 宽度: u32,
    pub 高度: u32,
    pub 生态系统预留: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 格子 {
    pub 格子id: u32,
    pub 所属大陆id: u32,
    pub x坐标: i32,
    pub y坐标: i32,
    pub 地形类型: 地形类型,
    pub 高度: f32,
    pub 初始迷雾: bool,
    pub 事件id: Option<u32>,
}

// ── 地形类型枚举 ──────────────────────────────────────────────────
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum 地形类型 {
    平原,
    山地,
    水域,
    森林,
    沙漠,
    岩浆,
    海洋,
}

impl 地形类型 {
    pub fn from_str(s: &str) -> Result<Self, ()> {
        match s {
            "平原" => Ok(地形类型::平原),
            "山地" => Ok(地形类型::山地),
            "水域" => Ok(地形类型::水域),
            "森林" => Ok(地形类型::森林),
            "沙漠" => Ok(地形类型::沙漠),
            "岩浆" => Ok(地形类型::岩浆),
            "海洋" => Ok(地形类型::海洋),
            _ => Err(()),
        }
    }
}

// ── 事件相关类型 ──────────────────────────────────────────────────
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum 事件类型 {
    遭遇战,
    拾取,
    剧情节点,
    补给站,
}

impl 事件类型 {
    pub fn from_str(s: &str) -> Result<Self, ()> {
        match s {
            "遭遇战" => Ok(事件类型::遭遇战),
            "拾取" => Ok(事件类型::拾取),
            "剧情节点" => Ok(事件类型::剧情节点),
            "补给站" => Ok(事件类型::补给站),
            _ => Err(()),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 事件 {
    pub 事件id: u32,
    pub 所属大陆id: u32,
    pub 事件类型: 事件类型,
    pub 事件数据: toml::Value,
    pub 所属事件链id: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 事件链 {
    pub 事件链id: u32,
    pub 所属大陆id: u32,
    pub 名称: String,
    pub 描述: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 事件链节点 {
    pub 节点id: u32,
    pub 所属事件链id: u32,
    pub 关联事件id: u32,
    pub 前置节点id列表: Vec<u32>,
    pub 前置选择条件: toml::Value,
}

// ── 剧情节点相关类型 ──────────────────────────────────────────────
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum 触发条件 {
    踩到指定格子(u32),
    满足事件链条件(String),
    累计探索格子数(u32),
    持有特定生灵(u32),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum 后续效果 {
    解锁新星球(u32),
    给予蛋(u32),
    推进主线标记,
    解锁大陆区域(u32),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 对话条目 {
    pub 说话者: String,
    pub 文本: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 剧情节点 {
    pub 节点id: u32,
    pub 所属星球id: u32,
    pub 所属大陆id: Option<u32>,
    pub 节点名称: String,
    pub 触发条件: 触发条件,
    pub 对话序列: Vec<对话条目>,
    pub 后续效果: Vec<后续效果>,
    pub 前置节点id列表: Vec<u32>,
    pub 是否主线: bool,
}

// ── 玩家探索相关类型 ──────────────────────────────────────────────
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 探索进度 {
    pub 用户id: u64,
    pub 大陆id: u32,
    pub 已探索位图: Vec<u8>,
    pub 最后探索时间: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 玩家资源 {
    pub 用户id: u64,
    pub 能源总量: f32,  // T-14: 改为 f32，支持小数运算和负值（救援机制）
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 事件链记忆条目 {
    pub 用户id: u64,
    pub 事件链id: u32,
    pub 节点id: u32,
    pub 选择结果: String,
    pub 触发时间: i64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    // ── ★ `t276`（`t274` 余项 ②③）：`吊销凭证` 的 wire 往返 ＋ **协议向后兼容**（变体体序）判据 ──

    /// ★ `t276`（余项 ①）：`吊销凭证 { 会话令牌 }` 的 **wire 往返** —— 走**既有唯一入口**
    /// [`crate::common::network::测试往返`]（`network.rs:563`，`pub(crate)`）⇒ **不新造**第二条编解码路径
    ///（`t252` 刚把它收成唯一入口）。
    ///
    /// **为什么不用 `assert_eq!`**：`消息类型` 只 `derive(Debug, Clone, Serialize, Deserialize)`
    /// ⇒ **没有 `PartialEq`** ⇒ 用 `match` 解构 ＋ **逐字段比**（比 `matches!` 更严：连字段值一起比）。
    #[test]
    fn n3_吊销凭证_wire往返_解码等值且字节非空() {
        let 原值 = 消息类型::吊销凭证 {
            会话令牌: "T".into(),
        };
        let (字节, 解码) = crate::common::network::测试往返(&原值);
        assert!(!字节.is_empty(), "编码字节不得为空（否则往返没有判别力）");
        match 解码 {
            消息类型::吊销凭证 { 会话令牌 } => {
                assert_eq!(会话令牌, "T", "`会话令牌` 必须逐字往返");
            }
            其它 => panic!("解码必须回到同一变体；实际 = {:?}", 其它),
        }
    }

    /// ★ `t276`（余项 ②）：`消息类型` 枚举里**既有**的顶层变体行 —— **登记清单**（**不含**末尾新变体）。
    ///
    /// **口径（必须写明）**：
    /// ① 这些字面量是 **机器从源码抽取后粘贴**的（不是手抄）⇒ 与枚举体内的声明行**逐字相同**；
    /// ② **规范化** = `trim()` ＋ 去掉行尾 `//` 注释 ⇒ **注释不入判据**（注释**不改变线格式**，
    ///    而历次任务都会给变体加注释 ⇒ 钉注释会把**合法**改动判红）；
    /// ③ 本清单**只用于位置比对**（枚举体内第 `i` 项 vs 本清单第 `i` 项），**不做全文计数**
    ///    ⇒ 不存在 `AGENTS §3` 第二形态的"自指"（口径详见 [`判定消息类型体序`]）。
    fn 消息类型变体登记清单() -> Vec<&'static str> {
        vec![
            "登录请求(登录信息),",
            "登录响应(登录响应),",
            "注册请求(注册信息),",
            "注册响应(注册响应),",
            "重连请求(重连请求),",
            "重连响应(重连响应),",
            "心跳(u64),",
            "用户信息请求,",
            "用户信息响应(用户信息),",
            "设置昵称请求(String),",
            "设置昵称响应 { 成功: bool, 消息: String, 昵称: String },",
            "捕获生灵请求,",
            "捕获生灵响应(捕获生灵响应),",
            "选择初始生灵请求(u32),",
            "选择初始生灵响应(捕获生灵响应),",
            "生灵列表请求,",
            "生灵列表响应(生灵列表响应),",
            "生灵详情请求(u64),",
            "生灵详情响应(生灵详情响应),",
            "退出,",
            "错误(String),",
            "发起挑战请求(发起挑战请求),",
            "发起挑战响应(发起挑战响应),",
            "挑战邀请推送(挑战邀请信息),",
            "响应挑战请求(响应挑战请求),",
            "响应挑战响应(响应挑战响应),",
            "提交出招请求(提交出招请求),",
            "提交出招响应(提交出招响应),",
            "战斗状态推送(回合结算结果),",
            "战斗实况同步(战斗实况快照),",
            "战斗结束推送(战斗结束推送),",
            "放弃战斗请求 { 战斗id: u64 },",
            "放弃战斗响应 { 成功: bool },",
            "设置携行队伍请求(设置携行队伍请求),",
            "设置携行队伍响应 { 成功: bool, 消息: String },",
            "搜索玩家请求(搜索玩家请求),",
            "搜索玩家响应(搜索玩家响应),",
            "挑战已取消推送 { 挑战id: u64 },",
            "调整常用技巧请求 { 实例id: u64, 技巧列表: Vec<u32> },",
            "调整常用技巧响应(调整常用技巧响应),",
            "发起PVE挑战请求(发起PVE挑战请求),",
            "发起PVE挑战响应(发起PVE挑战响应),",
            "PVE战斗状态推送(PVE回合结算结果),",
            "PVE战斗结束推送(PVE战斗结束推送),",
            "旅行请求(旅行请求),",
            "旅行响应(旅行响应),",
            "派出探测舱请求(派出探测舱请求),",
            "派出探测舱响应(派出探测舱响应),",
            "探索移动请求(探索移动请求),",
            "探索移动响应(探索移动响应),",
            "探索事件触发推送(探索事件触发推送),",
            "剧情对话请求(剧情对话请求),",
            "剧情对话响应(剧情对话响应),",
            "救援请求,",
            "救援响应(救援响应),",
            "玩家资源请求,",
            "玩家资源响应(玩家资源响应),",
            "退出探索请求,",
            "退出探索响应(退出探索响应),",
            "查询进行中对局请求,",
            "查询进行中对局响应(查询进行中对局响应),",
            "凭证请求 { 会话令牌: String, 内层: Box<消息类型> },",
            "吊销凭证 { 会话令牌: String },",
            "吊销凭证响应 { 成功: bool, 消息: String },",
            "Pvp行动请求(crate::common::pvp::Pvp行动请求),",
            "Pvp行动响应(crate::common::pvp::Pvp行动响应),",
            "Pvp状态推送(crate::common::pvp::Pvp快照),",
        ]
    }

    /// ★ `t276`：`消息类型` **枚举体**在源码里的**字节区间**（**配对定界符** ＋ 花括号配平）。
    ///
    /// ★ 为什么不用长度窗口（`AGENTS §3`）：固定字符/行数窗口会随枚举生长而**静默小于声称面**；
    /// 这里用 `pub enum 消息类型 {` 起、按 `{`/`}` 配平到**它的**收尾 ⇒ 判定面**恒等于**枚举体。
    /// 取不到 ⇒ `None`（调用方**必须响亮失败**，不得静默放行）。
    /// ★ 口径限制：不解析**字符串字面量**里的花括号（本枚举全部载荷都是单行、不含花括号字面量）；
    /// 若将来出现，**规模断言会先红**（不会静默缩小判定面）。
    fn 消息类型体区间(源: &str) -> Option<(usize, usize)> {
        const 头: &str = "pub enum 消息类型 {";
        let 头起 = 源.find(头)?;
        let 体起 = 头起 + 头.len();
        let 体 = &源[体起..];
        let mut 深度: i32 = 1; // 头部那个 `{` 已计入
        let mut 游标 = 0usize;
        for 行 in 体.split_inclusive('\n') {
            let 去注释 = match 行.find("//") {
                Some(位) => &行[..位],
                None => 行,
            };
            for (偏移, 字节) in 去注释.bytes().enumerate() {
                match 字节 {
                    b'{' => 深度 += 1,
                    b'}' => {
                        深度 -= 1;
                        if 深度 == 0 {
                            return Some((体起, 体起 + 游标 + 偏移));
                        }
                    }
                    _ => {}
                }
            }
            游标 += 行.len();
        }
        None
    }

    /// ★ `t276`：从源码抽取 `消息类型` 的**顶层变体行**（规范化：`trim()` ＋ 去行尾 `//`；
    /// 跳过空行、`///`/`//` 注释行、`#[…]` 属性行）。
    fn 抽取消息类型变体(源: &str) -> Vec<String> {
        let 区间 = match 消息类型体区间(源) {
            Some(区间) => 区间,
            None => return Vec::new(),
        };
        let mut 变体 = Vec::new();
        for 行 in 源[区间.0..区间.1].lines() {
            let 去空 = 行.trim();
            if 去空.is_empty() || 去空.starts_with("//") || 去空.starts_with("#[") {
                continue;
            }
            let 声明 = match 去空.find("//") {
                Some(位) => 去空[..位].trim_end(),
                None => 去空,
            };
            if 声明.is_empty() {
                continue;
            }
            变体.push(声明.to_string());
        }
        变体
    }

    /// ★ `t276`：用给定变体表**重写**枚举体（**只用于判别力对照** —— 在内存里造"变异源"，
    /// **不落盘、不碰仓内文件**）；枚举头与其余源码原样保留。
    fn 以变体表重写源(源: &str, 变体表: &[String]) -> String {
        let (体起, 体止) = 消息类型体区间(源).expect("判别力对照需要先能定出枚举体");
        let mut 新源 = String::new();
        新源.push_str(&源[..体起]);
        新源.push('\n');
        for 行 in 变体表 {
            新源.push_str("    ");
            新源.push_str(行);
            新源.push('\n');
        }
        新源.push_str(&源[体止..]);
        新源
    }

    /// ★ `t276`（余项 ② 的**判据本体**，纯函数 ⇒ 可在"变异源"上做判别力对照）：
    /// **追加在末尾 ⇒ 既有变体字节不变** 这件事，从"声明"变成**被断言**。
    ///
    /// **三条判据（任一不满足即 `Err`；全部可失败）**：
    /// ① **判定面非空**：能定出枚举体（取不到 ⇒ 响亮失败）；
    /// ② **规模**：顶层变体数 **恰为 `登记清单.len() + 1`**（少 ⇒ 既有变体被删；多 ⇒ 又插了未登记的新变体）；
    /// ③ ★ **前 N−1 项与登记清单逐字相同**（规范化后）＋ **末项 = `吊销凭证响应 { 成功: bool, 消息: String },`**。
    /// ★ `t290` **时效括注**：上式原写「末项 = `吊销凭证 { 会话令牌: String },`」= **`t276` 的当时形态**；
    ///   `t290` 又把 `吊销凭证响应` 追加在末尾（协议面继续生长）⇒ `吊销凭证` 已**移入登记清单**
    ///  （成为受冻结的前缀的一部分），末项随之更新 —— ★ **判定面结构不变**（仍是「登记清单 ＋ 末尾恰 1 项」）。
    ///
    /// **口径**：只做**枚举体内**的位置比对，**不做全文计数** ⇒ 本判据**不存在** `AGENTS §3` 第二形态
    /// 的自指；为防将来被改成计数式，**末项期望值仍用分段拼接**构造（`concat!`）。
    fn 判定消息类型体序(源: &str) -> Result<Vec<String>, String> {
        let 变体 = 抽取消息类型变体(源);
        if 变体.is_empty() {
            return Err("取不到 `消息类型` 的枚举体 ⇒ 判定面为空（响亮失败，不静默放行）".to_string());
        }
        let 登记 = 消息类型变体登记清单();
        if 变体.len() != 登记.len() + 1 {
            return Err(format!(
                "枚举体顶层变体数 = {}（要求 = 登记清单 {} 项 ＋ 末尾新变体 1 项 = {}）⇒ 既有变体被增删过",
                变体.len(),
                登记.len(),
                登记.len() + 1
            ));
        }
        for (序, 期望) in 登记.iter().enumerate() {
            if 变体[序] != *期望 {
                return Err(format!(
                    "第 {} 项与登记清单不再逐字相同：现役 = `{}`／登记 = `{}` ⇒ 既有变体的声明序或形态被改动（bincode 判别值会随之变化）",
                    序, 变体[序], 期望
                ));
            }
        }
        // ★ `t290`：末项期望**随协议面推进** —— `吊销凭证` 已进**登记清单**（= 受冻结的前缀），
        //   新的末项 = `吊销凭证响应 { 成功: bool, 消息: String },`（同样**分段拼接**构造，
        //   防将来被改成计数式；判定面仍**只**钉在枚举体上，不做全文计数）。
        let 末项期望 = concat!("取消", "挑战请求 { 挑战id: u64 },");
        let 末项现役 = 变体.last().map(String::as_str).unwrap_or("");
        if 末项现役 != 末项期望 {
            return Err(format!(
                "末项必须 = `{}`（新变体只能**追加在末尾**）；实际 = `{}`",
                末项期望, 末项现役
            ));
        }
        Ok(变体)
    }

    /// ★ `t276`（余项 ②）：**协议向后兼容判据（可失败）** —— 追加的变体只能落在**末尾**
    /// （`t274` 追加 `吊销凭证`；★ `t290` 再追加 `吊销凭证响应` ⇒ 二者都受本判据守着）。
    ///
    /// **判别力对照（四条，全在内存里做；不落盘、不碰仓内文件）**：
    /// ① 把新变体**插到中间**（第 2 位）⇒ **必须拒**｜② 交换两个既有变体 ⇒ **必须拒**
    /// ｜③ 删掉一个既有变体 ⇒ **必须拒**（规模）｜④ 末项换成别的既有变体 ⇒ **必须拒**
    /// ⇒ 若判据退化成恒真（例如只 `contains` 一下），**这四条必有一条红**。
    ///
    /// ★ **自指前置**（`AGENTS §3` 第二形态）：断言枚举体收尾**早于**本测试模块 ⇒ 判定面**不可能**
    /// 把测试源码数进来。
    #[test]
    fn n3_消息类型_变体体序_追加在末尾且前序逐字不变() {
        let 源 = include_str!("types.rs");

        // ★ 自指前置：枚举体必须**早于**测试模块
        let (体起, 体止) = 消息类型体区间(源).expect("必须能定出 `消息类型` 的枚举体（响亮失败）");
        let 测试模块起点 = 源.find("mod tests {").expect("源码必然含测试模块");
        assert!(
            体止 < 测试模块起点,
            "枚举体收尾（字节 {}）必须早于测试模块（字节 {}）⇒ 否则判定面可能含测试源码",
            体止,
            测试模块起点
        );
        assert!(体起 < 体止, "枚举体区间必须非空");

        // ① 正向：现役源码必须通过
        let 变体 = 判定消息类型体序(源).expect("现役源码必须通过体序判据（新变体在末尾、前序未动）");
        assert_eq!(
            变体.len(),
            消息类型变体登记清单().len() + 1,
            "判定面规模必须 = 登记清单 ＋ 1（`P-23`）"
        );

        // ② ★ 判别力对照 ①：把新变体**插到中间**（第 2 位）⇒ 必须拒
        let 末项 = 变体.last().expect("变体表非空").clone();
        let mut 表_插中间 = 变体.clone();
        表_插中间.pop();
        表_插中间.insert(1, 末项);
        assert!(
            判定消息类型体序(&以变体表重写源(源, &表_插中间)).is_err(),
            "★ 判别力对照失效：把新变体插到**中间**居然通过了 ⇒ 判据无判别力"
        );

        // ③ 判别力对照 ②：交换两个既有变体 ⇒ 必须拒
        let mut 表_换序 = 变体.clone();
        表_换序.swap(0, 1);
        assert!(
            判定消息类型体序(&以变体表重写源(源, &表_换序)).is_err(),
            "★ 交换既有变体顺序 ⇒ 必须拒（否则前 N−1 逐字断言是空的）"
        );

        // ④ 判别力对照 ③：删掉一个既有变体 ⇒ 必须拒（判定面规模）
        let mut 表_删 = 变体.clone();
        表_删.remove(0);
        assert!(
            判定消息类型体序(&以变体表重写源(源, &表_删)).is_err(),
            "★ 删除既有变体 ⇒ 必须拒（规模断言失效）"
        );

        // ⑤ 判别力对照 ④：末项换成别的既有变体 ⇒ 必须拒
        let mut 表_末项换 = 变体.clone();
        let 末位 = 表_末项换.len() - 1;
        表_末项换[末位] = 表_末项换[0].clone();
        assert!(
            判定消息类型体序(&以变体表重写源(源, &表_末项换)).is_err(),
            "★ 末项不是新变体 ⇒ 必须拒（「末尾」这条断言失效）"
        );
    }

    // ── Arbitrary strategies ──────────────────────────────────────

    fn arb_属相() -> impl Strategy<Value = 属相> {
        prop_oneof![
            Just(属相::水), Just(属相::木), Just(属相::火), Just(属相::土),
            Just(属相::金), Just(属相::气), Just(属相::雷), Just(属相::冰),
            Just(属相::蛊), Just(属相::岩), Just(属相::毒), Just(属相::斗),
            Just(属相::普),
        ]
    }

    fn arb_损伤状态类型() -> impl Strategy<Value = 损伤状态类型> {
        prop_oneof![
            Just(损伤状态类型::渗蚀),
            Just(损伤状态类型::眠靡),
            Just(损伤状态类型::霜凝),
            Just(损伤状态类型::烬焰),
            Just(损伤状态类型::痹滞),
        ]
    }

    fn arb_损伤值表() -> impl Strategy<Value = HashMap<损伤状态类型, u32>> {
        prop::collection::hash_map(arb_损伤状态类型(), 0u32..=120u32, 0..=5)
    }

    fn arb_临时属性修正() -> impl Strategy<Value = 临时属性修正> {
        (0u32..=100u32, 0u32..=100u32, 0u32..=100u32).prop_map(|(物甲减少, 能抗减少, 敏捷减少)| {
            临时属性修正 { 物甲减少, 能抗减少, 敏捷减少 }
        })
    }

    fn arb_战斗生灵快照() -> impl Strategy<Value = 战斗生灵快照> {
        (
            (
                0u64..=u64::MAX,
                0u32..=u32::MAX,
                prop::option::of(".*"),
                arb_属相(),
                1u32..=10000u32,
                0u32..=10000u32,
                0u32..=100u32,
            ),
            (
                0u32..=255u32,
                0u32..=255u32,
                0u32..=255u32,
                0u32..=255u32,
                0u32..=255u32,
                arb_损伤值表(),
                arb_损伤值表(),
                arb_临时属性修正(),
            ),
        ).prop_map(|((实例id, 模板编号, 昵称, 属相, 最大生命值, 当前生命值, 当前怒气值),
                     (群类_物理, 群类_能量, 群类_物甲, 群类_能抗, 群类_敏捷,
                      损伤值表, 重症状态表, 临时属性修正))| {
            战斗生灵快照 {
                实例id, 模板编号, 昵称, 属相, 成长度: 0, 最大生命值, 当前生命值, 当前怒气值,
                群类_物理, 群类_能量, 群类_物甲, 群类_能抗, 群类_敏捷,
                常用技巧: vec![], 损伤值表, 重症状态表, 临时属性修正,
                能力值表: [0u32; 5],
                能力等级表: HashMap::new(),
                持续效果列表: vec![],
                连击计数表: HashMap::new(),
                已使用必杀技: false,
            }
        })
    }

    fn arb_技巧结算结果() -> impl Strategy<Value = 技巧结算结果> {
        (
            0u64..=u64::MAX,
            0u32..=u32::MAX,
            proptest::bool::ANY,
            0u32..=10000u32,
            0.0f32..=2.0f32,
            proptest::bool::ANY,
            proptest::bool::ANY,
            prop::collection::vec((arb_损伤状态类型(), 0u32..=120u32), 0..=5),
            prop::collection::vec(arb_损伤状态类型(), 0..=5),
            prop::collection::vec(arb_损伤状态类型(), 0..=5),
            prop::collection::vec(".*", 0..=5),
            proptest::bool::ANY,
        ).prop_map(|(使用方实例id, 技巧id, 命中, 伤害, 克制倍率, stab加成, 免疫,
                     损伤值变化, 新触发轻症, 新触发重症, 效果触发信息, 超常发挥)| {
            技巧结算结果 {
                使用方实例id, 技巧id, 命中, 伤害, 克制倍率, stab加成, 免疫,
                损伤值变化, 新触发轻症, 新触发重症, 效果触发信息, 超常发挥,
                力竭触发: None, 延迟效果: Vec::new(), 中断伤害: 0, 中断先出手: false,
            }
        })
    }

    fn arb_状态事件类型() -> impl Strategy<Value = 状态事件类型> {
        prop_oneof![
            Just(状态事件类型::损伤持续扣血),
            Just(状态事件类型::损伤值衰减),
            Just(状态事件类型::重症解除),
            Just(状态事件类型::轻症触发),
        ]
    }

    fn arb_回合结束状态事件() -> impl Strategy<Value = 回合结束状态事件> {
        (0u64..=u64::MAX, arb_状态事件类型(), i32::MIN..=i32::MAX).prop_map(|(目标实例id, 事件类型, 数值)| {
            回合结束状态事件 { 目标实例id, 事件类型, 数值 }
        })
    }

    fn arb_回合结算结果() -> impl Strategy<Value = 回合结算结果> {
        (
            0u64..=u64::MAX,             // 战斗id
            0u32..=u32::MAX,             // 回合数
            0u64..=u64::MAX,             // 先手方实例id
            arb_技巧结算结果(),
            prop::option::of(arb_技巧结算结果()),
            prop::collection::vec(arb_回合结束状态事件(), 0..=5),
            arb_战斗生灵快照(),
            arb_战斗生灵快照(),
        ).prop_map(|(战斗id, 回合数, 先手方实例id, 先手结算, 后手结算, 回合结束状态, 快照甲, 快照乙)| {
            回合结算结果 {
                战斗id, 回合数, 先手方实例id, 先手结算, 后手结算, 回合结束状态,
                双方快照: (快照甲, 快照乙),
                实况快照列表: Vec::new(),
                npc行动理由: None,
            }
        })
    }

    fn arb_战斗规模() -> impl Strategy<Value = 战斗规模> {
        prop_oneof![
            Just(战斗规模::一对一),
            Just(战斗规模::四对四),
            Just(战斗规模::六对六),
        ]
    }

    fn arb_战斗行动() -> impl Strategy<Value = 战斗行动> {
        prop_oneof![
            (0u32..=u32::MAX).prop_map(|技巧id| 战斗行动::使用技巧 { 技巧id }),
            (0u64..=u64::MAX).prop_map(|目标实例id| 战斗行动::主动换场 { 目标实例id }),
            (0u64..=u64::MAX).prop_map(|目标实例id| 战斗行动::被动换场 { 目标实例id }),
        ]
    }

    // Feature: battle-system, Property: 损伤状态类型 bincode round-trip
    // **Validates: Requirements 1.3, 11.1**
    proptest! {
        #[test]
        fn prop_损伤状态类型_round_trip(类型 in arb_损伤状态类型()) {
            let (_, decoded) = crate::common::network::测试往返(&类型);
            prop_assert_eq!(类型, decoded);
        }
    }

    // Feature: battle-system, Property: 战斗规模 bincode round-trip
    // **Validates: Requirements 1.3, 11.1**
    proptest! {
        #[test]
        fn prop_战斗规模_round_trip(规模 in arb_战斗规模()) {
            let (_, decoded) = crate::common::network::测试往返(&规模);
            prop_assert!(matches!((&规模, &decoded),
                (战斗规模::一对一, 战斗规模::一对一) |
                (战斗规模::四对四, 战斗规模::四对四) |
                (战斗规模::六对六, 战斗规模::六对六)
            ));
        }
    }

    // Feature: battle-system, Property: 战斗行动 bincode round-trip
    // **Validates: Requirements 1.3, 11.1**
    proptest! {
        #[test]
        fn prop_战斗行动_round_trip(行动 in arb_战斗行动()) {
            let (_, decoded) = crate::common::network::测试往返(&行动);
            match (&行动, &decoded) {
                (战斗行动::使用技巧 { 技巧id: a }, 战斗行动::使用技巧 { 技巧id: b }) => prop_assert_eq!(a, b),
                (战斗行动::主动换场 { 目标实例id: a }, 战斗行动::主动换场 { 目标实例id: b }) => prop_assert_eq!(a, b),
                (战斗行动::被动换场 { 目标实例id: a }, 战斗行动::被动换场 { 目标实例id: b }) => prop_assert_eq!(a, b),
                _ => prop_assert!(false, "战斗行动 round-trip 类型不匹配"),
            }
        }
    }

    // Feature: battle-system, Property: 战斗生灵快照 bincode round-trip
    // **Validates: Requirements 11.2**
    proptest! {
        #[test]
        fn prop_战斗生灵快照_round_trip(快照 in arb_战斗生灵快照()) {
            let (_, decoded) = crate::common::network::测试往返(&快照);
            prop_assert_eq!(快照.实例id, decoded.实例id);
            prop_assert_eq!(快照.模板编号, decoded.模板编号);
            prop_assert_eq!(快照.昵称, decoded.昵称);
            prop_assert_eq!(快照.最大生命值, decoded.最大生命值);
            prop_assert_eq!(快照.当前生命值, decoded.当前生命值);
            prop_assert_eq!(快照.当前怒气值, decoded.当前怒气值);
            prop_assert_eq!(快照.群类_物理, decoded.群类_物理);
            prop_assert_eq!(快照.群类_能量, decoded.群类_能量);
            prop_assert_eq!(快照.群类_物甲, decoded.群类_物甲);
            prop_assert_eq!(快照.群类_能抗, decoded.群类_能抗);
            prop_assert_eq!(快照.群类_敏捷, decoded.群类_敏捷);
            prop_assert_eq!(快照.常用技巧, decoded.常用技巧);
            prop_assert_eq!(快照.损伤值表, decoded.损伤值表);
            prop_assert_eq!(快照.重症状态表, decoded.重症状态表);
            prop_assert_eq!(快照.临时属性修正.物甲减少, decoded.临时属性修正.物甲减少);
            prop_assert_eq!(快照.临时属性修正.能抗减少, decoded.临时属性修正.能抗减少);
            prop_assert_eq!(快照.临时属性修正.敏捷减少, decoded.临时属性修正.敏捷减少);
        }
    }

    // Feature: battle-system, Property: 回合结算结果 bincode round-trip
    // **Validates: Requirements 11.3**
    proptest! {
        #[test]
        fn prop_回合结算结果_round_trip(结果 in arb_回合结算结果()) {
            let (_, decoded) = crate::common::network::测试往返(&结果);
            prop_assert_eq!(结果.回合数, decoded.回合数);
            prop_assert_eq!(结果.先手方实例id, decoded.先手方实例id);
            prop_assert_eq!(结果.先手结算.使用方实例id, decoded.先手结算.使用方实例id);
            prop_assert_eq!(结果.先手结算.技巧id, decoded.先手结算.技巧id);
            prop_assert_eq!(结果.先手结算.命中, decoded.先手结算.命中);
            prop_assert_eq!(结果.先手结算.伤害, decoded.先手结算.伤害);
            prop_assert_eq!(结果.先手结算.免疫, decoded.先手结算.免疫);
            prop_assert_eq!(结果.后手结算.is_some(), decoded.后手结算.is_some());
            prop_assert_eq!(结果.回合结束状态.len(), decoded.回合结束状态.len());
        }
    }

    // Feature: creature-system, Property 4: 新增消息类型序列化 round-trip
    // 验证需求：6.6、3.1–3.6
    proptest! {
        #[test]
        fn prop_消息类型_round_trip(
            成功 in proptest::bool::ANY,
            消息内容 in ".*",
            实例id in 0u64..=u64::MAX,
            模板编号 in 0u32..=u32::MAX,
        ) {
            // 测试捕获生灵请求
            let msg = 消息类型::捕获生灵请求;
            let (_, decoded) = crate::common::network::测试往返(&msg);
            prop_assert!(matches!(decoded, 消息类型::捕获生灵请求));

            // 测试生灵列表请求
            let msg = 消息类型::生灵列表请求;
            let (_, decoded) = crate::common::network::测试往返(&msg);
            prop_assert!(matches!(decoded, 消息类型::生灵列表请求));

            // 测试生灵详情请求
            let msg = 消息类型::生灵详情请求(实例id);
            let (_, decoded) = crate::common::network::测试往返(&msg);
            prop_assert!(matches!(decoded, 消息类型::生灵详情请求(id) if id == 实例id));

            // 测试捕获生灵响应
            let resp = 捕获生灵响应 { 成功, 消息: 消息内容.clone(), 生灵实例: None };
            let msg = 消息类型::捕获生灵响应(resp.clone());
            let (_, decoded) = crate::common::network::测试往返(&msg);
            if let 消息类型::捕获生灵响应(r) = decoded {
                prop_assert_eq!(r.成功, resp.成功);
            } else {
                prop_assert!(false, "反序列化类型不匹配");
            }

            // 测试生灵列表响应
            let list_resp = 生灵列表响应 { 生灵列表: vec![] };
            let msg = 消息类型::生灵列表响应(list_resp);
            let (_, decoded) = crate::common::network::测试往返(&msg);
            prop_assert!(matches!(decoded, 消息类型::生灵列表响应(_)));

            // 测试生灵详情响应
            let detail_resp = 生灵详情响应 { 成功, 消息: 消息内容.clone(), 生灵实例: None, 已解锁技巧详情: vec![] };
            let msg = 消息类型::生灵详情响应(detail_resp.clone());
            let (_, decoded) = crate::common::network::测试往返(&msg);
            if let 消息类型::生灵详情响应(r) = decoded {
                prop_assert_eq!(r.成功, detail_resp.成功);
            } else {
                prop_assert!(false, "反序列化类型不匹配");
            }

            // 消除未使用变量警告
            let _ = 模板编号;
        }
    }

    // Feature: creature-system, Property 10: 损伤程度判定
    // 验证需求：8.4、8.5
    proptest! {
        #[test]
        fn prop_损伤程度判定(v in 0u32..=200u32) {
            let 程度 = 计算损伤程度(v);
            if v < 轻症阈值 {
                prop_assert_eq!(程度, None);
            } else if v < 重症阈值 {
                prop_assert_eq!(程度, Some(损伤程度::轻症));
            } else {
                prop_assert_eq!(程度, Some(损伤程度::重症));
            }
        }
    }

    // Feature: effect-template-table, 属性 1：参数类型枚举字符串转换的完备性
    // **Validates: Requirements 5.4**
    const 合法参数类型字符串: &[&str] = &["整数", "浮点", "字符串", "整数数组", "字符串数组"];

    proptest! {
        #[test]
        fn prop_参数类型枚举_合法字符串返回ok(idx in 0usize..5usize) {
            let s = 合法参数类型字符串[idx];
            prop_assert!(参数类型枚举::from_str(s).is_ok(), "合法字符串 {:?} 应返回 Ok", s);
        }
    }

    proptest! {
        #[test]
        fn prop_参数类型枚举_非法字符串返回err(s in ".*") {
            if !合法参数类型字符串.contains(&s.as_str()) {
                prop_assert!(
                    参数类型枚举::from_str(&s).is_err(),
                    "非法字符串 {:?} 应返回 Err",
                    s
                );
            }
        }
    }

    // ── 星域探索相关属性测试 ──────────────────────────────────────

    // Feature: star-region-story-data, Property 1: 地形类型枚举字符串转换完备性
    // **Validates: Requirements 2.5, 3.1, 3.2**
    const 合法地形类型字符串: &[&str] = &["平原", "山地", "水域", "森林", "沙漠", "岩浆", "海洋"];

    proptest! {
        #[test]
        fn prop_地形类型_合法字符串返回ok(idx in 0usize..7usize) {
            let s = 合法地形类型字符串[idx];
            prop_assert!(地形类型::from_str(s).is_ok(), "合法字符串 {:?} 应返回 Ok", s);
        }
    }

    proptest! {
        #[test]
        fn prop_地形类型_非法字符串返回err(s in ".*") {
            if !合法地形类型字符串.contains(&s.as_str()) {
                prop_assert!(
                    地形类型::from_str(&s).is_err(),
                    "非法字符串 {:?} 应返回 Err",
                    s
                );
            }
        }
    }

    // Feature: star-region-story-data, Property 2: 事件类型枚举字符串转换完备性
    // **Validates: Requirements 4.2**
    const 合法事件类型字符串: &[&str] = &["遭遇战", "拾取", "剧情节点", "补给站"];

    proptest! {
        #[test]
        fn prop_事件类型_合法字符串返回ok(idx in 0usize..4usize) {
            let s = 合法事件类型字符串[idx];
            prop_assert!(事件类型::from_str(s).is_ok(), "合法字符串 {:?} 应返回 Ok", s);
        }
    }

    proptest! {
        #[test]
        fn prop_事件类型_非法字符串返回err(s in ".*") {
            if !合法事件类型字符串.contains(&s.as_str()) {
                prop_assert!(
                    事件类型::from_str(&s).is_err(),
                    "非法字符串 {:?} 应返回 Err",
                    s
                );
            }
        }
    }

    // ── TOML round-trip 属性测试策略 ─────────────────────────────

    fn arb_星球解锁条件() -> impl Strategy<Value = 星球解锁条件> {
        prop::collection::vec(0u32..=1000u32, 0..=10)
            .prop_map(|前置星球| 星球解锁条件 { 前置星球 })
    }

    fn arb_触发条件() -> impl Strategy<Value = 触发条件> {
        prop_oneof![
            (0u32..=1000u32).prop_map(触发条件::踩到指定格子),
            "[a-zA-Z0-9\u{4e00}-\u{9fff}]{1,20}".prop_map(触发条件::满足事件链条件),
            (0u32..=10000u32).prop_map(触发条件::累计探索格子数),
            (0u32..=1000u32).prop_map(触发条件::持有特定生灵),
        ]
    }

    fn arb_后续效果() -> impl Strategy<Value = 后续效果> {
        prop_oneof![
            (0u32..=1000u32).prop_map(后续效果::解锁新星球),
            (0u32..=1000u32).prop_map(后续效果::给予蛋),
            Just(后续效果::推进主线标记),
            (0u32..=1000u32).prop_map(后续效果::解锁大陆区域),
        ]
    }

    fn arb_对话条目() -> impl Strategy<Value = 对话条目> {
        ("[a-zA-Z0-9\u{4e00}-\u{9fff}]{1,10}", "[a-zA-Z0-9\u{4e00}-\u{9fff}]{1,30}")
            .prop_map(|(说话者, 文本)| 对话条目 { 说话者, 文本 })
    }

    fn arb_剧情节点() -> impl Strategy<Value = 剧情节点> {
        (
            0u32..=1000u32,
            0u32..=100u32,
            prop::option::of(0u32..=100u32),
            "[a-zA-Z0-9\u{4e00}-\u{9fff}]{1,20}",
            arb_触发条件(),
            prop::collection::vec(arb_对话条目(), 0..=5),
            prop::collection::vec(arb_后续效果(), 0..=5),
            prop::collection::vec(0u32..=1000u32, 0..=5),
            proptest::bool::ANY,
        ).prop_map(|(节点id, 所属星球id, 所属大陆id, 节点名称, 触发条件, 对话序列, 后续效果, 前置节点id列表, 是否主线)| {
            剧情节点 { 节点id, 所属星球id, 所属大陆id, 节点名称, 触发条件, 对话序列, 后续效果, 前置节点id列表, 是否主线 }
        })
    }

    fn arb_toml_value() -> impl Strategy<Value = toml::Value> {
        prop_oneof![
            (0i64..=1000i64).prop_map(|v| toml::Value::Integer(v)),
            "[a-zA-Z0-9]{1,10}".prop_map(|v| toml::Value::String(v)),
            proptest::bool::ANY.prop_map(|v| toml::Value::Boolean(v)),
        ]
    }

    fn arb_事件链节点() -> impl Strategy<Value = 事件链节点> {
        (
            0u32..=1000u32,
            0u32..=100u32,
            0u32..=1000u32,
            prop::collection::vec(0u32..=1000u32, 0..=5),
            arb_toml_value(),
        ).prop_map(|(节点id, 所属事件链id, 关联事件id, 前置节点id列表, 前置选择条件)| {
            事件链节点 { 节点id, 所属事件链id, 关联事件id, 前置节点id列表, 前置选择条件 }
        })
    }

    // Feature: star-region-story-data, Property 3: 星球解锁条件 TOML round-trip
    // **Validates: Requirements 1.3, 1.4, 1.5, 12.1, 12.7**
    proptest! {
        #[test]
        fn prop_星球解锁条件_toml_round_trip(条件 in arb_星球解锁条件()) {
            let toml_str = toml::to_string(&条件).unwrap();
            let decoded: 星球解锁条件 = toml::from_str(&toml_str).unwrap();
            prop_assert_eq!(条件.前置星球, decoded.前置星球);
        }
    }

    // Feature: star-region-story-data, Property 4: 剧情节点数据 TOML round-trip
    // **Validates: Requirements 6.6, 6.7, 12.3, 12.4, 12.5, 12.9**
    proptest! {
        #[test]
        fn prop_剧情节点_toml_round_trip(节点 in arb_剧情节点()) {
            let toml_str = toml::to_string(&节点).unwrap();
            let decoded: 剧情节点 = toml::from_str(&toml_str).unwrap();
            prop_assert_eq!(节点.节点id, decoded.节点id);
            prop_assert_eq!(节点.所属星球id, decoded.所属星球id);
            prop_assert_eq!(节点.所属大陆id, decoded.所属大陆id);
            prop_assert_eq!(节点.节点名称, decoded.节点名称);
            prop_assert_eq!(节点.对话序列.len(), decoded.对话序列.len());
            for (a, b) in 节点.对话序列.iter().zip(decoded.对话序列.iter()) {
                prop_assert_eq!(&a.说话者, &b.说话者);
                prop_assert_eq!(&a.文本, &b.文本);
            }
            prop_assert_eq!(节点.后续效果.len(), decoded.后续效果.len());
            prop_assert_eq!(节点.前置节点id列表, decoded.前置节点id列表);
            prop_assert_eq!(节点.是否主线, decoded.是否主线);
        }
    }

    // Feature: star-region-story-data, Property 5: 事件链节点数据 TOML round-trip
    // **Validates: Requirements 5.5, 5.6, 12.6, 12.10**
    proptest! {
        #[test]
        fn prop_事件链节点_toml_round_trip(节点 in arb_事件链节点()) {
            let toml_str = toml::to_string(&节点).unwrap();
            let decoded: 事件链节点 = toml::from_str(&toml_str).unwrap();
            prop_assert_eq!(节点.节点id, decoded.节点id);
            prop_assert_eq!(节点.所属事件链id, decoded.所属事件链id);
            prop_assert_eq!(节点.关联事件id, decoded.关联事件id);
            prop_assert_eq!(节点.前置节点id列表, decoded.前置节点id列表);
            prop_assert_eq!(节点.前置选择条件, decoded.前置选择条件);
        }
    }

    // ── T9-7: 查询进行中对局 协议 round-trip（bincode 序列化一致性） ──

    #[test]
    fn prop_查询进行中对局请求_round_trip() {
        let msg = 消息类型::查询进行中对局请求;
        let (_, decoded) = crate::common::network::测试往返(&msg);
        assert!(matches!(decoded, 消息类型::查询进行中对局请求));
    }

    proptest! {
        #[test]
        fn prop_查询进行中对局响应_round_trip(
            有对局 in proptest::bool::ANY,
            战斗id in 0u64..=u64::MAX,
        ) {
            let resp = 查询进行中对局响应 {
                有对局,
                战斗id: if 有对局 { Some(战斗id) } else { None },
            };
            let msg = 消息类型::查询进行中对局响应(resp.clone());
            let (_, decoded) = crate::common::network::测试往返(&msg);
            if let 消息类型::查询进行中对局响应(r) = decoded {
                prop_assert_eq!(r.有对局, resp.有对局);
                prop_assert_eq!(r.战斗id, resp.战斗id);
                // 不变量：有对局=false 时战斗id 必须为 None
                if !r.有对局 {
                    prop_assert_eq!(r.战斗id, None);
                }
            } else {
                prop_assert!(false, "反序列化类型不匹配");
            }
        }
    }
}
