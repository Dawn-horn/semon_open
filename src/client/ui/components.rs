use bevy::prelude::*;

use crate::common::types::{属相, 战斗规模, 成长阶段};

// ═══════════════════════════════════════════
// 页面根标记（OnEnter spawn，OnExit 按此 despawn）
// ═══════════════════════════════════════════
#[derive(Component)]
pub struct 主页根;

#[derive(Component)]
pub struct 登录页根;

#[derive(Component)]
pub struct 设置页根;

#[derive(Component)]
pub struct 个人中心根;

// ═══════════════════════════════════════════
// 按钮类型
// ═══════════════════════════════════════════

/// 交互按钮标记（可交互扁平按钮由 widgets/button.rs 工厂插入；页面交互 System 按此识别）
/// 扁平化后按钮样式/禁用态由 `widgets::button::按钮数据` 承载，本标记仅用于「点击后触发页面行为」。
#[derive(Component)]
pub struct 交互按钮;

/// Toast 根标记 — 全屏绝对定位浮层（GlobalZIndex 提升到页面之上，FocusPolicy::Pass 不拦截点击）
/// 由 `初始化toast根`（Startup）spawn，`pve消息系统` 将 Toast 挂其下
#[derive(Component)]
pub struct Toast根;

/// 主页 PVE 状态栏文本标记 — `主页_pve状态同步系统` 每帧从 `PVE状态` 资源回写
#[derive(Component)]
pub struct PVE状态文本;

/// 登录页登录状态文本标记 — `登录页_状态同步系统` 每帧从 `登录页面数据` 回写
/// （展示「连接中 / 登录成功过渡 / 登录失败 / 未登录」状态叙述；具体原因由 `登录错误文本` 红字承载）
#[derive(Component)]
pub struct 登录状态文本;

/// 登录页错误消息文本标记 — `登录页_错误消息同步系统` 每帧从 `登录页面数据.错误消息` 回写（DANGER 红）
/// （T6-4：错误消息由 egui 迁至 bevy_ui Text 展示）
#[derive(Component)]
pub struct 登录错误文本;

/// 登录页邮箱输入锚点 — bevy_ui 预留视觉框（SURFACE_HIGH 底 + BORDER_HIGH 边 + 圆角 2px），
/// egui 邮箱输入框按该锚点 fixed_pos 对齐绘制（坐标口径见 pages/login.rs 常量注释）
#[derive(Component)]
pub struct 邮箱输入锚点;

/// 登录页密码输入锚点 — 同上（密码输入框掩码由 egui password(true) 承载）
#[derive(Component)]
pub struct 密码输入锚点;

/// 登录页记住登录锚点 — bevy_ui 预留行（透明占位），egui checkbox 按锚点对齐绘制
/// （checkbox 属输入类控件，egui 合理，见 v4.3 §5.3）
#[derive(Component)]
pub struct 记住登录锚点;

/// 登录页登录按钮标记 — `登录页_交互系统` 检测点击触发登录；
/// `登录页_按钮禁用同步系统` 按 `登录页面数据.登录状态` 切换禁用态与「登录中…」文字
#[derive(Component)]
pub struct 登录按钮;

/// 登录页「注册新账号」入口按钮标记（Phase 5）— 点击跳转注册页；
/// `登录页_卡片尺寸同步系统` 随卡片收缩同步收窄
#[derive(Component)]
pub struct 登录页注册入口按钮;

/// 登录页登录卡片标记 — `登录页_卡片尺寸同步系统` 随窗口尺寸更新卡片 Node 宽高
/// （T6-6：窗口小于卡片时收缩，与 egui 锚点同源计算，resize/小窗口不错位）
#[derive(Component)]
pub struct 登录卡片;

/// 主页用户信息文本标记 — `主页_用户信息同步系统` 每帧从 `会话数据.用户信息` 回写
/// （用户信息在登录成功后由服务器异步推送，on_enter 时可能尚未到达）
#[derive(Component)]
pub struct 主页用户信息文本;

// ═══════════════════════════════════════════
// T9-7：主页重连按钮（服务端有进行中对局时显示）
// ═══════════════════════════════════════════

/// 主页重连按钮容器 — on_enter_主页 spawn；`主页_重连按钮同步系统` 按
/// `会话数据.有进行中对局` 动态在容器下生成/移除「重连」按钮
/// （查询响应异步到达，on_enter 时可能尚无结果，故用同步系统驱动显隐）
#[derive(Component)]
pub struct 主页重连容器;

/// 重连按钮（包装节点）标记 — 供 `主页_重连按钮同步系统` 识别已生成的按钮并移除
#[derive(Component)]
pub struct 主页重连按钮;

// ═══════════════════════════════════════════
// T7-1 Phase 3a：生灵列表 / 生灵详情 / 携行队伍管理
// ═══════════════════════════════════════════

// ── 页面根标记（OnEnter spawn，OnExit 按此 despawn）──
#[derive(Component)]
pub struct 生灵列表根;

#[derive(Component)]
pub struct 生灵详情根;

#[derive(Component)]
pub struct 携行队伍根;

// ── 生灵列表页 ──

/// 列表滚动容器标记 — `生灵列表_数据同步系统` 在其下重建列表行
/// （容器固定高度 + `Overflow::scroll_y()`，验证标准 3.1 滚动）
#[derive(Component)]
pub struct 生灵列表滚动容器;

/// 列表已渲染数据版本（挂在滚动容器上）— 同步系统据此判断是否重建列表行
#[derive(Component)]
pub struct 生灵列表渲染版本(pub u64);

/// 列表提示文本标记（正在加载/暂无生灵/条目数）— 同步系统回写
#[derive(Component)]
pub struct 生灵列表提示文本;

/// 列表行标记（含实例 id）— `生灵列表_交互系统` 按此识别点击进详情
#[derive(Component)]
pub struct 生灵行 {
    pub 实例id: u64,
}

// ── 生灵详情页 ──

/// 详情内容容器标记 — `生灵详情_数据同步系统` 在其下重建详情内容（属性/技巧/克制/损伤）
#[derive(Component)]
pub struct 生灵详情内容;

/// 详情已渲染数据版本（挂在详情内容容器上）— 同步系统据此判断是否重建
#[derive(Component)]
pub struct 生灵详情渲染版本(pub u64);

/// 调整技巧弹窗标记（spawn 在页面根下）— `生灵详情_技巧弹窗系统` 按 `调整技巧数据.显示弹窗` 管理
#[derive(Component)]
pub struct 调整技巧弹窗;

/// 弹窗内技巧选择行标记（含技巧 id）— 交互 System 按此切换勾选
#[derive(Component)]
pub struct 调整技巧行 {
    pub 技巧id: u32,
}

/// 弹窗「已选 x/4」计数文本标记
#[derive(Component)]
pub struct 调整技巧计数文本;

/// 弹窗提示文本标记（等待中/确认结果）
#[derive(Component)]
pub struct 调整技巧提示文本;

// ── 携行队伍管理页 ──

/// 队伍列表容器标记 — `队伍_数据同步系统` 在其下重建队伍行
/// （携行队伍系统改造后由 `队伍槽位容器` 取代，本组件保留定义以兼容旧引用）
#[derive(Component)]
pub struct 队伍列表容器;

/// 队伍已渲染数据版本（队伍版本, 生灵列表版本, 筛选版本）— 同步系统据此判断是否重建。
/// v1.1 三元组化：槽位区重建只看前两元（队伍/列表变化）；候选区重建看全部三元
/// （筛选变化只重建候选区，避免槽位操作按钮闪动）。统一挂在 `队伍槽位容器` 上简化查询。
#[derive(Component)]
pub struct 队伍渲染版本(pub u64, pub u64, pub u64);

/// 队伍行标记（含实例 id）— 交互 System 按此识别「移除」按钮所在行
#[derive(Component)]
pub struct 队伍行 {
    pub 实例id: u64,
}

/// 队伍行「移除」按钮标记（含实例 id）— `队伍_交互系统` 按此识别点击
#[derive(Component)]
pub struct 队伍移除按钮 {
    pub 实例id: u64,
}

/// 队伍提示文本标记（加载中/服务器确认消息）
#[derive(Component)]
pub struct 队伍提示文本;

/// 队伍槽位容器标记 — `队伍_数据同步系统` 在其下重建 6 个固定槽位（替代原 队伍列表容器 用途）
/// （固定 6 槽不滚动；`队伍渲染版本(u64,u64,u64)` = (队伍版本, 生灵列表版本, 筛选版本)
/// 挂其上：槽位区重建只看前两元，候选区重建看三元，筛选变化不重建槽位区）
#[derive(Component)]
pub struct 队伍槽位容器;

/// 固定队伍槽位标记（含槽位索引与成员实例 id；None = 空槽位占位）
/// — 槽位 1 = 首发（挂「首发」徽标，见 `首发徽标`）
#[derive(Component)]
pub struct 队伍槽位 {
    pub 索引: u8,
    pub 实例id: Option<u64>,
}

/// 槽 1「首发」小徽章标记（ACCENT 底小徽章「首发」；仅槽位 1 成员态 spawn）
#[derive(Component)]
pub struct 首发徽标;

/// 槽位内「上移」按钮标记（含所属成员实例 id）— `队伍_交互系统` 按此识别点击；
/// 槽 1 不 spawn（上移至首位无意义）
#[derive(Component)]
pub struct 队伍上移按钮 {
    pub 实例id: u64,
}

/// 槽位内「下移」按钮标记（含所属成员实例 id）— 末位不 spawn
#[derive(Component)]
pub struct 队伍下移按钮 {
    pub 实例id: u64,
}

/// 槽位内「设为首发」按钮标记（含所属成员实例 id）— 槽 1 不 spawn（已是首发）
#[derive(Component)]
pub struct 队伍设为首发按钮 {
    pub 实例id: u64,
}

/// 候选生灵滚动容器标记 — `队伍_数据同步系统` 在其下重建候选行（Overflow::scroll_y）
#[derive(Component)]
pub struct 候选生灵容器;

/// 候选区提示文本标记（正在加载 / 全部已在队伍 / 共 N 只，点击加入）— 同步系统回写
#[derive(Component)]
pub struct 候选生灵提示文本;

/// 候选生灵行标记（含实例 id）— 点击加入队伍（Button + 交互按钮；已在队伍的自动隐藏）
#[derive(Component)]
pub struct 候选生灵行 {
    pub 实例id: u64,
}

// ── v1.2 响应式布局标记（多分辨率断点）──

/// 队伍主体区标记 — 挂在主体区 Node（现匿名 Node）；`队伍页_响应式布局系统` 每帧按窗口宽
/// 切换其 flex_direction（内容区宽 ≥ 856 → Row 左右分栏；< 856 → Column 上下堆叠）
#[derive(Component)]
pub struct 队伍主体区;

/// 队伍槽位区标记 — 挂在左栏 Node；响应式系统更新其 width/min_width
/// （Row：Percent(40)/Px(360)；Column：Percent(100)/Px(0)）
#[derive(Component)]
pub struct 队伍槽位区;

/// 候选生灵区标记 — 挂在右栏 Node；响应式系统更新其 width/min_width
/// （Row：Percent(60)/Px(480)；Column：Percent(100)/Px(0)）
#[derive(Component)]
pub struct 候选生灵区;

// ── v1.4 竖屏抽屉（候选区为主界面 + 槽位区左侧抽屉）──

/// 队伍抽屉遮罩标记 — 全屏半透明（BG_BASE alpha0.6）绝对定位 Node，
/// GlobalZIndex(200) + FocusPolicy::Block（默认），挂 Button + 交互按钮；
/// `队伍抽屉_交互系统` 按 Pressed 关闭抽屉（点击遮罩即关）。
#[derive(Component)]
pub struct 队伍抽屉遮罩;

/// 队伍抽屉把手标记 — 贴窗口左缘垂直居中的 `>`/`<` 箭头按钮
/// （Button + 交互按钮；打开态文本切 `<`、关闭态 `>`）；
/// 竖屏 spawn、横屏 despawn；GlobalZIndex(202)（遮罩 200 之上，始终可点）。
#[derive(Component)]
pub struct 队伍抽屉把手;

/// 候选区返回按钮标记 — 竖屏候选区右上角 absolute 小按钮（次按钮样式），
/// 文本沿用常量 `按钮_返回主页`（`队伍_交互系统` 扁平按钮分支自动匹配跳转）；
/// 横屏 Visibility::Hidden。抽屉内原「返回主页」按钮保留（不冲突）。
#[derive(Component)]
pub struct 候选区返回按钮;

// ── v1.1 候选筛选（左右布局 + 搜索/参数筛选）──

/// 候选筛选搜索锚点 — 筛选区顶部搜索框视觉框（SURFACE_HIGH 底 + BORDER_HIGH 边 + 圆角 2px），
/// egui `队伍页_egui_搜索框` 按本锚点 GlobalTransform + ComputedNode 每帧对齐绘制 TextEdit
/// （Transform 查询同源，resize 不错位，满足分辨率铁律）
#[derive(Component)]
pub struct 候选筛选搜索锚点;

/// 筛选属相按钮（单选 toggle；`属相: None` = 全部）— `候选筛选_交互系统` 点击切换 Resource，
/// `候选筛选_选中态同步系统` 每帧回写选中态底色（ACCENT 底 + TEXT_DARK 字 ↔ SURFACE + TEXT_PRIMARY）
#[derive(Component)]
pub struct 筛选属相按钮 {
    pub 属相: Option<属相>,
}

/// 筛选阶段按钮（单选 toggle；`阶段: None` = 全部）
#[derive(Component)]
pub struct 筛选阶段按钮 {
    pub 阶段: Option<成长阶段>,
}

/// 筛选成长度按钮（单选 toggle；`区间: None` = 全部；闭区间）
#[derive(Component)]
pub struct 筛选成长度按钮 {
    pub 区间: Option<(u32, u32)>,
}

/// 清空筛选按钮 — 一键重置关键词 + 三组筛选 + 筛选版本+1
#[derive(Component)]
pub struct 清空筛选按钮;

// ═══════════════════════════════════════════
// T8-1 Phase 3b：PVE 挑战页
// ═══════════════════════════════════════════

/// PVE 挑战页根标记 — OnExit despawn 查询
#[derive(Component)]
pub struct PVE挑战根;

/// 难度选项按钮（含难度名）— `pve挑战_交互系统` 点击设置 `PVE数据.难度`
/// 选中态高亮由按下时刷新（不挂 按钮数据，避免与 hover 配色冲突）
#[derive(Component)]
pub struct PVE难度按钮 {
    pub 难度: String,
}

/// 战斗规模选项按钮（含规模）— 点击设置 `PVE数据.规模`
#[derive(Component)]
pub struct PVE规模按钮 {
    pub 规模: 战斗规模,
}

/// 参战生灵选择行（含实例 id）— 行主体点击按 选中参战/首发参战（唯一 1 只）迁移
/// （未选中→选中(高亮)；取消选中时若该行是首发则首发一并取消；
/// 1v1 下选中即首发、单选替换。状态迁移纯逻辑见 `pve_challenge.rs::行点击迁移`）
#[derive(Component)]
pub struct PVE参战行 {
    pub 实例id: u64,
}

/// 参战行首发勾选框（含所属行实例 id）— 独立交互区域（决策①）
///
/// 挂 `Button` + `交互按钮`，点击 = 二级「首发（✓+高亮）」toggle（唯一 1 只，
/// `pve_challenge.rs::勾选框点击迁移`；设新首发顶替旧首发）；
/// 勾选态视觉由 `pve挑战_勾选框同步系统` 从 `PVE数据.首发参战` 即时回写
/// （✓ 文本子节点用 `PVE首发勾选文本` 标记 + `Visibility` 控制显隐，
/// 修复 0fad540 中“只高亮、勾选视觉不随点击更新”的问题）。
#[derive(Component)]
pub struct PVE首发勾选框 {
    pub 实例id: u64,
}

/// 首发勾选 ✓ 文本（始终 spawn，`pve挑战_勾选框同步系统` 按首发态切换 Visibility）
#[derive(Component)]
pub struct PVE首发勾选文本;

/// 参战生灵列表容器标记 — `pve挑战_数据同步系统` 在其下重建选择行
#[derive(Component)]
pub struct PVE参战容器;

/// 参战列表已渲染数据版本（生灵列表版本, 队伍数据版本）— 同步系统据此判断是否重建
#[derive(Component)]
pub struct PVE参战渲染版本(pub u64, pub u64);

/// 挑战状态文本标记 — `pve挑战_状态同步系统` 每帧从 `PVE状态.状态文本` 回写
/// （挑战已发起/匹配中/失败原因/战斗已开始 等，由网络桥接系统更新 PVE状态）
#[derive(Component)]
pub struct PVE挑战状态文本;

/// 参战选择引导提示文本标记（已选 x 只 / 首发 y 只 / 规模需 z 只 / 加载中 / 首发上限）
#[derive(Component)]
pub struct PVE挑战提示文本;

// ═══════════════════════════════════════════
// T9-1 Phase 4：战斗中页
// ═══════════════════════════════════════════

/// 战斗中页根标记 — OnExit despawn 查询
#[derive(Component)]
pub struct 战斗中根;

/// 战斗场地区容器标记 — `战斗中_数据同步系统` 在版本变化时 despawn_children 并重建
/// （双方在场生灵卡 + 出招面板占位；回合文本/状态文本位于容器外，逐帧回写不随重建）
#[derive(Component)]
pub struct 战斗中场地;

/// 场地已渲染数据版本（挂在场地上）— 同步系统据此判断是否重建
#[derive(Component)]
pub struct 战斗中渲染版本(pub u64);

/// 回合文本标记 — `战斗中_回合文本同步系统` 每帧从 `战斗中数据.回合数` 回写
#[derive(Component)]
pub struct 战斗中回合文本;

/// 状态文本标记（NPC 行动 / 实况播报 / 结束信息）— `战斗中_状态文本同步系统` 每帧回写
#[derive(Component)]
pub struct 战斗中状态文本;

/// 双方在场生灵卡标记（含 实例id 与 我方/敌方）— `战斗中_数值同步系统` 按此定位 HP/怒气
#[derive(Component)]
pub struct 战斗中生灵卡 {
    pub 实例id: u64,
    pub 我方: bool,
}

/// 卡内怒气文本标记（我方/敌方区分由所属卡的 战斗中生灵卡 承载）— 数值同步系统回写
#[derive(Component)]
pub struct 战斗中怒气文本;

/// 卡内 HP 数值文本标记（"HP 当前/最大"）— `战斗中_数值同步系统` 每帧回写。
/// P0（HP 平滑）：场地不再每个回合重建后，HP 数值文本须由数值同步系统逐帧刷新，
/// 否则卡面数值停在上一回合（HP 条补间平滑下降、数值瞬时报权威值）。
#[derive(Component)]
pub struct 战斗中HP数值文本;

/// 出招面板容器标记 — `战斗中_出招面板同步系统` 按签名（等待/结束/怒气）重建按钮
/// （挂在场地下；场地版本重建时随树一并重建）
#[derive(Component)]
pub struct 战斗中出招面板;

/// 出招面板已渲染签名 — 出招等待中 / 战斗已结束 / 我方当前怒气 的复合值，
/// 变化即重建按钮（实况同步实时修改怒气时不重建整场，仅刷新面板）
#[derive(Component)]
pub struct 战斗中出招面板签名(pub u64);

/// 出招按钮标记（含技巧 id / 名称 / 怒气消耗）— `战斗中_交互系统` 按此识别点击发送 提交出招
#[derive(Component)]
pub struct 战斗中出招按钮 {
    pub 技巧id: u32,
    pub 名称: String,
    pub 怒气消耗: u32,
}

/// 操作区容器标记（放弃战斗 / 返回主页）— `战斗中_数据同步系统` 随版本重建：
/// 战斗中（战斗id 已建立且未结束）= [放弃战斗]；结束视图 = [返回主页]；
/// 占位态（无战斗id、无结束信息）= 无操作按钮（战斗中不允许直接返回主页）
#[derive(Component)]
pub struct 战斗中操作区;

// ═══════════════════════════════════════════
// Phase 5 overlay：注册页 / 昵称弹窗 / 玩家搜索页 / 初始生灵弹窗 / PVP 挑战邀请
// ═══════════════════════════════════════════

// ── 注册页 ──
#[derive(Component)]
pub struct 注册页根;

#[derive(Component)]
pub struct 注册卡片;

#[derive(Component)]
pub struct 注册邮箱锚点;

#[derive(Component)]
pub struct 注册密码锚点;

#[derive(Component)]
pub struct 注册确认密码锚点;

/// 注册页注册按钮标记 — `注册页_交互系统` 检测点击触发注册；
/// `注册页_按钮禁用同步系统` 按 `注册页面数据.注册中` 切换禁用态与「注册中…」文字
#[derive(Component)]
pub struct 注册按钮;

/// 注册页返回登录按钮标记 — 点击回登录页
#[derive(Component)]
pub struct 返回登录按钮;

/// 注册状态文本标记 — 同步系统每帧从 `注册页面数据` 回写
#[derive(Component)]
pub struct 注册状态文本;

/// 注册错误消息文本标记 — 同步系统每帧从 `注册页面数据.错误消息` 回写（DANGER 红）
#[derive(Component)]
pub struct 注册错误文本;

// ── 密码框内嵌眼睛按钮（bevy_ui Node，登录/注册密码框锚点右缘）──
/// 眼睛按钮类型 — 区分三个密码框实例（登录页密码 / 注册页密码 / 注册页确认密码），
/// 交互系统与图标同步系统据此路由到对应 Resource 的掩码布尔。
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub enum 眼睛类型 {
    登录密码,
    注册密码,
    注册确认密码,
}

/// 密码框内嵌眼睛按钮（bevy_ui Node）— `眼睛按钮交互系统` 按此识别点击切换掩码；
/// 绝对定位在输入框锚点（`PositionType::Relative`）右缘，`FocusPolicy::Block` 拦截点击。
#[derive(Component)]
pub struct 眼睛按钮(pub 眼睛类型);

/// 眼睛按钮睁眼图标（显示密码中 = 眼球圆环 + 瞳孔）— `眼睛图标同步系统` 按掩码布尔切换 Visibility
#[derive(Component)]
pub struct 眼睛睁眼图标;

/// 眼睛按钮闭眼图标（掩码中 = 水平线）— `眼睛图标同步系统` 按掩码布尔切换 Visibility
#[derive(Component)]
pub struct 眼睛闭眼图标;

// ── 昵称弹窗（全局 overlay）──
/// 昵称弹窗根标记（spawn 在根级，非页面树下；`昵称弹窗_管理系统` 按 显示弹窗 管理）
#[derive(Component)]
pub struct 昵称弹窗根;

/// 昵称输入锚点 — bevy_ui 预留视觉框（SURFACE_HIGH + BORDER_HIGH），egui 昵称 TextEdit 对齐
#[derive(Component)]
pub struct 昵称输入锚点;

/// 昵称确认按钮标记 — `昵称弹窗_交互系统` 检测点击触发设置昵称
#[derive(Component)]
pub struct 昵称确认按钮;

/// 昵称错误文本标记 — 同步系统每帧从 `昵称弹窗数据.错误消息` 回写（DANGER 红）
#[derive(Component)]
pub struct 昵称错误文本;

/// 昵称提示文本标记（首次登录引导文案）
#[derive(Component)]
pub struct 昵称提示文本;

// ── 玩家搜索页 ──
#[derive(Component)]
pub struct 玩家搜索根;

#[derive(Component)]
pub struct 搜索卡片;

#[derive(Component)]
pub struct 搜索输入锚点;

/// 搜索按钮标记 — `搜索页_交互系统` 检测点击触发搜索
#[derive(Component)]
pub struct 搜索按钮;

/// 搜索提示文本标记 — 初始/搜索中/空结果/无队伍提示 由 `搜索页_提示同步系统` 每帧回写
#[derive(Component)]
pub struct 搜索提示文本;

/// 搜索结果容器标记 — `搜索页_数据同步系统` 按版本在其下重建结果行（scroll_y）
#[derive(Component)]
pub struct 搜索结果容器;

/// 搜索结果已渲染数据版本（挂在结果容器上）— 同步系统据此判断是否重建行
#[derive(Component)]
pub struct 搜索渲染版本(pub u64);

/// 搜索结果行标记（含 用户id）— `搜索页_交互系统` 按此识别行内按钮
#[derive(Component)]
pub struct 搜索行 {
    pub 用户id: u64,
}

/// 行内「发起挑战」按钮标记（含 用户id）— `搜索页_交互系统` 按此识别点击发起挑战
#[derive(Component)]
pub struct 挑战按钮 {
    pub 用户id: u64,
}

/// 搜索消息文本标记（发起挑战结果内联展示）
#[derive(Component)]
pub struct 搜索消息文本;

/// 搜索页返回主页按钮标记
#[derive(Component)]
pub struct 搜索返回按钮;

// ── 初始生灵选择弹窗（新账号 onboarding）──
/// 初始生灵弹窗根标记（全局 overlay）
#[derive(Component)]
pub struct 初始生灵弹窗根;

/// 初始生灵选项按钮标记（含模板编号）— 点击发送 `GUI指令::选择初始生灵(编号)`
#[derive(Component)]
pub struct 初始生灵选项按钮 {
    pub 模板编号: u32,
}

/// 初始生灵弹窗提示文本标记（选择中/错误消息）
#[derive(Component)]
pub struct 初始生灵提示文本;

// ── PVP 挑战邀请弹窗（接收方）──
/// 挑战邀请弹窗根标记（全局 overlay）
#[derive(Component)]
pub struct 挑战邀请弹窗根;

/// 挑战邀请主体文本标记（「玩家 X 向你发起了 1v1 挑战」）
#[derive(Component)]
pub struct 挑战邀请文本;

/// 挑战倒计时文本标记（「剩余 X 秒」；30s 自动失效）
#[derive(Component)]
pub struct 挑战倒计时文本;

/// 接受挑战按钮标记
#[derive(Component)]
pub struct 接受挑战按钮;

/// 拒绝挑战按钮标记
#[derive(Component)]
pub struct 拒绝挑战按钮;
