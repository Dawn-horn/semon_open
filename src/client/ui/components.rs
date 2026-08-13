use bevy::prelude::*;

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
/// 由 `初始化Toast根`（Startup）spawn，`PVE消息系统` 将 Toast 挂其下
#[derive(Component)]
pub struct Toast根;

/// 主页 PVE 状态栏文本标记 — `主页_PVE状态同步系统` 每帧从 `PVE状态` 资源回写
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

/// 登录页登录卡片标记 — `登录页_卡片尺寸同步系统` 随窗口尺寸更新卡片 Node 宽高
/// （T6-6：窗口小于卡片时收缩，与 egui 锚点同源计算，resize/小窗口不错位）
#[derive(Component)]
pub struct 登录卡片;

/// 主页用户信息文本标记 — `主页_用户信息同步系统` 每帧从 `会话数据.用户信息` 回写
/// （用户信息在登录成功后由服务器异步推送，on_enter 时可能尚未到达）
#[derive(Component)]
pub struct 主页用户信息文本;
