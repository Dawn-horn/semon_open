use bevy::asset::Assets;
use bevy::prelude::*;
use bevy::text::Font;
use bevy::ui::FocusPolicy;
use bevy_egui::{EguiContexts, EguiPlugin, EguiPrimaryContextPass, PrimaryEguiContext};
use tokio::sync::mpsc;

use crate::client::network_task::{GUI指令, 网络事件, 运行网络任务};
use crate::client::gui::登录状态;
use crate::client::audio::{SfxEvent, BgmEvent, 音频播放系统};
use crate::common::config::{客户端节配置, 解密密码};
use crate::common::协议版本;
use crate::client::ui::theme::{SPACING_MD, SPACING_SM};
use crate::client::ui::widgets::toast::{通知类型, Toast计时};

pub mod theme;
pub mod components;
pub mod resources;
pub mod pages;
pub mod widgets;

use resources::*;

/// Bevy State：驱动页面切换
#[derive(States, Debug, Clone, PartialEq, Eq, Hash, Default)]
pub enum UiPage {
    #[default]
    登录页,
    主页,
    个人中心,
    设置页,
    // T7-1 Phase 3a：列表 / 详情 / 队伍管理（生灵详情携带的实例 id 存于 `当前生灵数据` Resource）
    生灵列表,
    生灵详情,
    携行队伍管理,
    // T8-1 Phase 3b：PVE 挑战页（难度/规模/参战生灵选择 → 发起挑战 → 战斗状态展示）
    PVE挑战,
}

/// ═══════════════════════════════════════════
/// 新 UI 入口：`客户端启动()` 在 `#[cfg(feature = "new-ui")]` 时调用此函数
/// ═══════════════════════════════════════════
pub fn 启动新UI(配置: &客户端节配置) {
    // ── 加载全局配置获取服务器地址 ──
    let 全局配置 = crate::common::config::加载配置();
    let 服务器地址 = 全局配置.网络.完整地址();

    // ── 创建 mpsc channel（与旧 `客户端应用::新建()` 逻辑一致）──
    let (gui发送端, gui接收端) = mpsc::unbounded_channel::<GUI指令>();
    let (事件发送端, 事件接收端) = mpsc::unbounded_channel::<网络事件>();

    let 地址克隆 = 服务器地址.clone();
    tokio::spawn(运行网络任务(地址克隆, gui接收端, 事件发送端));

    let 已保存账号列表 = 配置.已保存账号.clone();
    let (预填邮箱, 预填密码, 预填记住) = if let Some(最近账号) = 已保存账号列表.first() {
        let 邮箱 = 最近账号.邮箱.clone();
        // T6-0: PVE 链路需要真实登录，提前解密已保存账号密码（原 Phase 5 项，此处为最小前置实现）
        let (密码, 记住) = match &最近账号.加密密码 {
            Some(密文) => (解密密码(密文).unwrap_or_default(), true),
            None => (String::new(), false),
        };
        (邮箱, 密码, 记住)
    } else {
        (配置.默认用户名.clone(), String::new(), false)
    };

    let mut app = App::new();
    // ── Bevy 核心插件（Vulkan 后端 + Fifo）──
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "Semon 客户端".into(),
            resolution: bevy::window::WindowResolution::new(800, 600),
            present_mode: bevy::window::PresentMode::Fifo,
            ..default()
        }),
        ..default()
    }).set(bevy::render::RenderPlugin {
        render_creation: bevy::render::settings::WgpuSettings {
            backends: Some(bevy::render::settings::Backends::VULKAN),
            ..default()
        }.into(),
        ..default()
    }));
    // ── 扁平化：无 UiMaterial（霓虹 shader 已弃用，见 docs/design/ak-flat-ui-spec.md §3）──

    // ── egui 文本输入 overlay（计划 §5.3 混排：Bevy 0.18 无 EditableText，文本输入保留 egui）──
    app.add_plugins(EguiPlugin::default());

    // ── 构建期同步加载字体（必须在 init_state 之前，因 OnEnter(主页) 立即触发）──
    {
        let 字体数据: &[u8] =
            include_bytes!("../../../fonts/HarmonyOS_SansSC_Semibold.ttf");
        let 字体 = Font::try_from_bytes(字体数据.to_vec())
            .expect("无法解析嵌入字体 HarmonyOS_SansSC_Semibold.ttf");
        let handle = app.world_mut().resource_mut::<Assets<Font>>().add(字体);
        app.insert_resource(字体句柄 { 默认: handle });
    }

    // ── 页面状态机 ──
    app.init_state::<UiPage>()
        // ── Resource 插入 ──
        .insert_resource(网络通道 {
            gui指令发送端: gui发送端,
            网络事件接收端: 事件接收端,
        })
        .insert_resource(会话数据 {
            会话令牌: None,
            登录状态: 登录状态::未登录,
            熔断冷却剩余: None,
            用户信息: None,
            携行队伍: Vec::new(),
        })
        .insert_resource(服务器配置 {
            地址: 服务器地址,
        })
        .insert_resource(设置数据 {
            自动连接: 配置.自动连接,
        })
        .insert_resource(登录输入数据 {
            邮箱: 预填邮箱,
            密码: 预填密码,
            记住登录: 预填记住,
        })
        .insert_resource(登录页面数据 {
            登录状态: 登录状态::未登录,
            错误消息: None,
        })
        .insert_resource(动画状态 {
            总帧数: 0,
            当前帧索引: 0,
            帧累计时间: 0.0,
        })
        .insert_resource(PVE状态::default())
        // T8-1 Phase 3b：PVE 挑战页选择态（难度/规模/参战生灵）
        .insert_resource(PVE数据::default())
        // T7-1 Phase 3a：生灵列表 / 生灵详情 / 携行队伍管理 数据资源
        .insert_resource(生灵列表数据::default())
        .insert_resource(当前生灵数据::default())
        .insert_resource(生灵详情数据::default())
        .insert_resource(调整技巧数据::default())
        .insert_resource(队伍数据::default())
        .insert_resource(加载生灵模板缓存("data/生灵.db"))
        .insert_resource(克制矩阵资源(
            crate::common::creature::克制矩阵::从文件解析("config/属相.txt")
                .unwrap_or_else(|e| {
                    log::warn!("客户端加载属相克制矩阵失败: {}，使用默认矩阵", e);
                    crate::common::creature::克制矩阵::新建()
                }),
        ))
        // ── 页面 System 注册 ──
        .add_systems(Startup, (初始化相机, 初始化Toast根, 启动自动登录))
        .add_systems(Update, 加载egui字体系统)
        .add_systems(OnEnter(UiPage::登录页), pages::on_enter_登录页)
        .add_systems(OnExit(UiPage::登录页), pages::on_exit_登录页)
        .add_systems(Update, pages::登录页_状态同步系统)
        // T6-4 混排登录页：错误消息 → bevy_ui 红字 Text；登录按钮 → bevy_ui 交互（点击触发登录）；
        // 按钮禁用态同步（登录中 → 「登录中…」+ 禁用配色）须在 按钮悬停系统 之后，确保禁用配色最终生效
        .add_systems(Update, pages::登录页_错误消息同步系统.run_if(in_state(UiPage::登录页)))
        .add_systems(
            Update,
            pages::登录页_按钮禁用同步系统
                .after(pages::登录页_交互系统)
                .after(widgets::button::按钮悬停系统)
                .run_if(in_state(UiPage::登录页)),
        )
        .add_systems(Update, pages::登录页_交互系统.run_if(in_state(UiPage::登录页)))
        // T6-6：登录卡片随窗口收缩（与 egui 锚点同源），resize/小窗口保持对齐
        .add_systems(Update, pages::登录页_卡片尺寸同步系统.run_if(in_state(UiPage::登录页)))
        // egui 输入 overlay 必须注册在 EguiPrimaryContextPass（bevy_egui 0.39 在 PostUpdate 的
        // ctx.run() 内执行该调度）；在 Update 直接画会触发 "No fonts available until first
        // call to Context::run()" panic
        .add_systems(EguiPrimaryContextPass, pages::登录页_egui_输入框.run_if(in_state(UiPage::登录页)))
        .add_systems(OnEnter(UiPage::主页), pages::on_enter_主页)
        .add_systems(OnExit(UiPage::主页), pages::on_exit_主页)
        .add_systems(Update, pages::主页_交互系统)
        // ── 扁平 Widget 系统（hover/press 配色、HP 条 fill 同步）──
        .add_systems(Update, widgets::button::按钮悬停系统)
        .add_systems(Update, widgets::hp_bar::Hp条更新系统)
        // ── PVE Toast（主页交互/网络桥接发送 PVE消息 → PVE消息系统 渲染；Toast 计时自动消失）──
        .add_systems(Update, PVE消息系统.after(pages::主页_交互系统))
        .add_systems(Update, Toast计时系统)
        // ── 主页 PVE 状态栏文本同步 ──
        .add_systems(Update, pages::主页_PVE状态同步系统)
        // ── 主页用户信息文本同步（登录后用户信息异步推送，on_enter 时可能未到达）──
        .add_systems(Update, pages::主页_用户信息同步系统)
        .add_systems(OnEnter(UiPage::个人中心), pages::on_enter_个人中心)
        .add_systems(OnExit(UiPage::个人中心), pages::on_exit_个人中心)
        .add_systems(Update, pages::个人中心_交互系统)
        .add_systems(OnEnter(UiPage::设置页), pages::on_enter_设置页)
        .add_systems(OnExit(UiPage::设置页), pages::on_exit_设置页)
        .add_systems(Update, pages::设置页_交互系统)
        // T7-1 Phase 3a：生灵列表 / 生灵详情 / 携行队伍管理
        .add_systems(OnEnter(UiPage::生灵列表), pages::on_enter_生灵列表)
        .add_systems(OnExit(UiPage::生灵列表), pages::on_exit_生灵列表)
        .add_systems(Update, pages::生灵列表_数据同步系统.run_if(in_state(UiPage::生灵列表)))
        .add_systems(Update, pages::生灵行悬停系统.run_if(in_state(UiPage::生灵列表)))
        .add_systems(Update, pages::生灵列表_交互系统.run_if(in_state(UiPage::生灵列表)))
        .add_systems(OnEnter(UiPage::生灵详情), pages::on_enter_生灵详情)
        .add_systems(OnExit(UiPage::生灵详情), pages::on_exit_生灵详情)
        .add_systems(Update, pages::生灵详情_数据同步系统.run_if(in_state(UiPage::生灵详情)))
        .add_systems(Update, pages::生灵详情_技巧弹窗系统.run_if(in_state(UiPage::生灵详情)))
        .add_systems(Update, pages::生灵详情_弹窗同步系统.run_if(in_state(UiPage::生灵详情)))
        .add_systems(Update, pages::生灵详情_交互系统.run_if(in_state(UiPage::生灵详情)))
        .add_systems(OnEnter(UiPage::携行队伍管理), pages::on_enter_携行队伍管理)
        .add_systems(OnExit(UiPage::携行队伍管理), pages::on_exit_携行队伍管理)
        .add_systems(Update, pages::队伍_数据同步系统.run_if(in_state(UiPage::携行队伍管理)))
        .add_systems(Update, pages::队伍_交互系统.run_if(in_state(UiPage::携行队伍管理)))
        // T8-1 Phase 3b：PVE 挑战页
        .add_systems(OnEnter(UiPage::PVE挑战), pages::on_enter_PVE挑战)
        .add_systems(OnExit(UiPage::PVE挑战), pages::on_exit_PVE挑战)
        .add_systems(Update, pages::PVE挑战_数据同步系统.run_if(in_state(UiPage::PVE挑战)))
        .add_systems(Update, pages::PVE挑战_状态同步系统.run_if(in_state(UiPage::PVE挑战)))
        .add_systems(Update, pages::PVE挑战_交互系统.run_if(in_state(UiPage::PVE挑战)))
        // 首发勾选框视觉回写（行点击/规模切换后同帧生效：注册在 交互系统 之后）
        .add_systems(
            Update,
            pages::PVE挑战_勾选框同步系统
                .after(pages::PVE挑战_交互系统)
                .run_if(in_state(UiPage::PVE挑战)),
        )
        // ── 网络桥接（PreUpdate，先于所有 UI System）──
        .add_systems(PreUpdate, 网络桥接系统)
        // ── 音频（fundsp 程序化合成）──
        .add_message::<SfxEvent>()
        .add_message::<BgmEvent>()
        // ── PVE Toast 消息 ──
        .add_message::<PVE消息>()
        .add_systems(Update, 音频播放系统.after(pages::主页_交互系统))
        .run();
}

/// ═══════════════════════════════════════════
/// 网络桥接 System（PreUpdate）
///
/// 消费 mpsc channel 中的 网络事件 → 写入 Resource / 触发 Toast。
/// Phase 1 处理核心事件；T6-0 起增加 PVE 挑战响应链路。
/// ═══════════════════════════════════════════
/// ═══════════════════════════════════════════
/// Startup System：初始化 Camera2d
///
/// Bevy 内置 bevy_ui 渲染管线需要至少一个 Camera 将 UI 绘制到屏幕上。
/// 若不添加此 Camera，所有 UI 元素虽存在但永不渲染，并持续输出
/// WARN: "No camera found to render UI to"，最终导致窗口退出。
/// ═══════════════════════════════════════════
fn 初始化相机(mut commands: Commands) {
    // PrimaryEguiContext：让 bevy_egui 的主 egui 上下文随相机一并创建（0.39 官方推荐写法），
    // 避免依赖 auto_create 在 PreUpdate 才把上下文挂到相机、导致 Startup 阶段取不到。
    commands.spawn((Camera2d, PrimaryEguiContext));
}

/// Update System：将嵌入的 HarmonyOS Sans SC 字体注入 egui Context（与旧 egui 客户端一致），
/// 保证登录 overlay 的中文标签/错误消息可正常渲染（egui 默认字体无 CJK 字形）。
/// 不放在 Startup：egui 主上下文可能在首帧 PreUpdate 才创建；此处每帧尝试、成功一次即止。
/// egui 渲染 pass 在 PostUpdate，首帧 Update 设置字体后当帧即可生效。
fn 加载egui字体系统(mut contexts: EguiContexts, mut 已加载: Local<bool>) {
    if *已加载 {
        return;
    }
    let Ok(ctx) = contexts.ctx_mut() else {
        return; // 主 egui 上下文尚未创建，下一帧再试
    };
    crate::client::加载自定义字体(ctx);
    *已加载 = true;
}

/// Startup System：初始化 Toast 根浮层（绝对定位 + 全局 Z 提升 + 不拦截点击）
fn 初始化Toast根(mut commands: Commands) {
    commands.spawn((
        components::Toast根,
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::FlexStart,
            align_items: AlignItems::Center,
            padding: UiRect::top(Val::Px(SPACING_MD)),
            row_gap: Val::Px(SPACING_SM),
            ..default()
        },
        GlobalZIndex(1000),
        FocusPolicy::Pass,
    ));
}

/// Startup System：自动登录（T6-0 最小前置 — PVE 链路需要真实登录会话）
///
/// 尊重 `设置数据.自动连接` 开关；预填账号存在且有可用密码（已保存账号解密/默认用户名）时
/// 置 `登录页面数据.登录状态=登录中` 并发送登录指令，让登录页展示「连接中」过渡态。
/// 无账号/无密码/未开启自动连接时不登录，仅向登录页写原因提示。
fn 启动自动登录(
    网络通道: Res<网络通道>,
    登录输入数据: Res<登录输入数据>,
    设置数据: Res<设置数据>,
    mut 登录页面数据: ResMut<登录页面数据>,
) {
    if !设置数据.自动连接 {
        log::info!("自动连接未开启，跳过自动登录");
        登录页面数据.错误消息 = Some("自动连接未开启，请在设置页开启（开关编辑 Phase 5）".into());
        return;
    }
    if 登录输入数据.邮箱.is_empty() {
        log::info!("无可用登录账号，跳过自动登录");
        登录页面数据.错误消息 = Some("无可用登录账号".into());
        return;
    }
    if 登录输入数据.密码.is_empty() {
        log::warn!("预填账号 {} 无可用密码，跳过自动登录", 登录输入数据.邮箱);
        登录页面数据.错误消息 = Some("已保存账号无可用密码".into());
        return;
    }
    // 进入「登录中」过渡态：登录页据此展示「正在连接服务器并登录…」
    登录页面数据.登录状态 = 登录状态::登录中;
    登录页面数据.错误消息 = None;
    let _ = 网络通道.gui指令发送端.send(GUI指令::登录 {
        邮箱: 登录输入数据.邮箱.clone(),
        密码: 登录输入数据.密码.clone(),
        客户端版本: 协议版本::当前版本,
    });
    log::info!("已发送自动登录请求: {}", 登录输入数据.邮箱);
}

/// UI 层消息：触发 PVE 状态 Toast（主页交互 / 网络桥接 发送，`PVE消息系统` 渲染）
#[derive(Message)]
pub struct PVE消息 {
    pub 类型: 通知类型,
    pub 标题: String,
    pub 详情: String,
}

/// PVE 消息系统 — 消费 `PVE消息`，在 Toast 根下生成扁平 Toast（生命周期由 Toast计时 管理）
pub fn PVE消息系统(
    mut commands: Commands,
    字体句柄: Res<字体句柄>,
    mut 消息: MessageReader<PVE消息>,
    q_toast根: Query<Entity, With<components::Toast根>>,
) {
    let Some(根) = q_toast根.iter().next() else {
        log::warn!("Toast 根尚未初始化，跳过 Toast 渲染");
        return;
    };
    for ev in 消息.read() {
        commands.entity(根).with_children(|parent| {
            widgets::toast::spawn_toast(parent, ev.类型, &ev.标题, &ev.详情, &字体句柄.默认);
        });
    }
}

/// Toast 计时系统 — 到期自动 despawn
fn Toast计时系统(
    mut commands: Commands,
    time: Res<Time>,
    mut q_toast: Query<(Entity, &mut Toast计时)>,
) {
    for (entity, mut 计时) in &mut q_toast {
        计时.计时器.tick(time.delta());
        if 计时.计时器.is_finished() {
            commands.entity(entity).despawn();
        }
    }
}

fn 网络桥接系统(
    mut 会话数据: ResMut<会话数据>,
    mut 登录页面数据: ResMut<登录页面数据>,
    mut PVE状态: ResMut<PVE状态>,
    mut 生灵列表数据: ResMut<生灵列表数据>,
    mut 生灵详情数据: ResMut<生灵详情数据>,
    mut 调整技巧数据: ResMut<调整技巧数据>,
    mut 队伍数据: ResMut<队伍数据>,
    mut 网络通道: ResMut<网络通道>,
    mut pve消息: MessageWriter<PVE消息>,
    mut next_page: ResMut<NextState<UiPage>>,
) {
    while let Ok(事件) = 网络通道.网络事件接收端.try_recv() {
        match 事件 {
            网络事件::登录成功 { 会话令牌, 携行队伍, .. } => {
                会话数据.会话令牌 = Some(会话令牌);
                会话数据.登录状态 = 登录状态::已登录;
                // T6-0: 记录携行队伍（生灵实例 ID），PVE 挑战时作为参战生灵来源
                会话数据.携行队伍 = 携行队伍;
                登录页面数据.登录状态 = 登录状态::已登录;
                登录页面数据.错误消息 = None;
                // 登录成功 → 切主页（State 切换在 StateTransition 生效，登录页在当帧 despawn）
                next_page.set(UiPage::主页);
            }
            网络事件::用户信息已更新(信息) => {
                // 用户信息（昵称/注册时间/id）由服务器按需推送，写入会话数据供主页/个人中心展示
                会话数据.用户信息 = Some(信息);
            }
            网络事件::登录失败 { 原因 } => {
                登录页面数据.登录状态 = 登录状态::登录失败;
                登录页面数据.错误消息 = Some(原因.clone());
                会话数据.携行队伍.clear();
                pve消息.write(PVE消息 {
                    类型: 通知类型::失败,
                    标题: "登录失败".into(),
                    详情: 原因,
                });
            }
            网络事件::连接失败 { 原因 } => {
                登录页面数据.登录状态 = 登录状态::登录失败;
                登录页面数据.错误消息 = Some(原因.clone());
                会话数据.携行队伍.clear();
                pve消息.write(PVE消息 {
                    类型: 通知类型::失败,
                    标题: "连接失败".into(),
                    详情: 原因,
                });
            }
            网络事件::连接超时 => {
                登录页面数据.登录状态 = 登录状态::登录失败;
                登录页面数据.错误消息 = Some("连接超时".into());
                会话数据.携行队伍.clear();
                pve消息.write(PVE消息 {
                    类型: 通知类型::失败,
                    标题: "连接失败".into(),
                    详情: "连接服务器超时".into(),
                });
            }
            网络事件::熔断已触发 { 剩余秒数 } => {
                会话数据.熔断冷却剩余 = Some(剩余秒数);
            }
            网络事件::已断开 => {
                会话数据.会话令牌 = None;
                会话数据.登录状态 = 登录状态::未登录;
                会话数据.用户信息 = None;
                会话数据.携行队伍.clear();
                PVE状态.状态文本 = String::new();
                PVE状态.战斗id = None;
                PVE状态.请求中 = false;
                登录页面数据.登录状态 = 登录状态::未登录;
                登录页面数据.错误消息 = Some("连接已断开".into());
                // 断开 → 回登录页（与旧 egui 客户端一致）
                next_page.set(UiPage::登录页);
            }
            // ── T6-0: PVE 挑战链路 ──
            网络事件::发起PVE挑战结果(resp) => {
                if resp.成功 {
                    let 战斗id = resp.战斗id.unwrap_or(0);
                    PVE状态.请求中 = false;
                    PVE状态.战斗id = resp.战斗id;
                    // T8-1：战斗响应到达 → PVE挑战页状态区展示「战斗已开始（战斗 ID）」
                    PVE状态.状态文本 = format!("战斗已开始（战斗 ID: {战斗id}）· 战斗中页 Phase 4 实现");
                    pve消息.write(PVE消息 {
                        类型: 通知类型::成功,
                        标题: "PVE 挑战成功".into(),
                        详情: format!("战斗已开始 · 战斗 ID: {战斗id} · 战斗中页 Phase 4 实现"),
                    });
                } else {
                    PVE状态.请求中 = false;
                    PVE状态.状态文本 = format!("PVE 挑战失败：{}", resp.消息);
                    pve消息.write(PVE消息 {
                        类型: 通知类型::失败,
                        标题: "PVE 挑战失败".into(),
                        详情: resp.消息,
                    });
                }
            }
            网络事件::战斗状态更新(结算) => {
                // PVE 服务端在发起成功后立即推送初始战斗状态（回合 0，经统一 战斗状态推送 通道）
                if PVE状态.战斗id.is_some() {
                    PVE状态.状态文本 = format!("PVE 战斗进行中（第 {} 回合）· 战斗页 Phase 4 实现", 结算.回合数);
                    pve消息.write(PVE消息 {
                        类型: 通知类型::信息,
                        标题: "PVE 战斗开始".into(),
                        详情: format!("战斗 ID: {} · 第 {} 回合 · 战斗页 Phase 4 实现", 结算.战斗id, 结算.回合数),
                    });
                }
            }
            网络事件::PVE战斗结束(推送) => {
                let 玩家赢了 = 推送.玩家胜利.unwrap_or(false);
                let 经验 = 推送.获得经验值.unwrap_or(0);
                let 能源 = 推送.获得能源.unwrap_or(0.0);
                PVE状态.战斗id = None;
                PVE状态.请求中 = false;
                PVE状态.状态文本 = format!(
                    "PVE 战斗结束：{} · 获得经验 {经验} · 获得能源 {能源:.1}",
                    if 玩家赢了 { "胜利" } else { "战败" },
                );
                pve消息.write(PVE消息 {
                    类型: if 玩家赢了 { 通知类型::成功 } else { 通知类型::警示 },
                    标题: "PVE 战斗结束".into(),
                    详情: format!("{} · 获得经验 {经验} · 获得能源 {能源:.1}", if 玩家赢了 { "胜利" } else { "战败" }),
                });
            }
            // ── T7-1 Phase 3a：生灵列表 / 生灵详情 / 携行队伍 ──
            网络事件::生灵列表已更新(列表) => {
                生灵列表数据.生灵列表 = 列表;
                生灵列表数据.已加载 = true;
                生灵列表数据.版本 = 生灵列表数据.版本.wrapping_add(1);
            }
            网络事件::生灵详情已更新(实例, 已解锁技巧) => {
                生灵详情数据.实例 = Some(实例);
                生灵详情数据.已解锁技巧 = 已解锁技巧;
                生灵详情数据.版本 = 生灵详情数据.版本.wrapping_add(1);
            }
            网络事件::调整常用技巧结果 { 成功, 消息, 常用技巧 } => {
                调整技巧数据.等待中 = false;
                if 成功 {
                    // 回写详情数据中的常用技巧，弹窗关闭
                    if let Some(实例) = &mut 生灵详情数据.实例 {
                        实例.常用技巧 = 常用技巧;
                    }
                    调整技巧数据.显示弹窗 = false;
                    调整技巧数据.选中技巧.clear();
                    pve消息.write(PVE消息 {
                        类型: 通知类型::成功,
                        标题: "调整常用技巧".into(),
                        详情: format!("已保存：{}", 消息),
                    });
                } else {
                    pve消息.write(PVE消息 {
                        类型: 通知类型::失败,
                        标题: "调整常用技巧失败".into(),
                        详情: 消息,
                    });
                }
            }
            网络事件::携行队伍已更新 => {
                // 服务器已确认队伍更新：回写 会话数据.携行队伍（服务端权威）
                队伍数据.保存中 = false;
                if let Some(新队伍) = 队伍数据.待确认队伍.take() {
                    会话数据.携行队伍 = 新队伍;
                    队伍数据.版本 = 队伍数据.版本.wrapping_add(1);
                    队伍数据.消息 = Some("服务器已确认，队伍已更新".to_string());
                    pve消息.write(PVE消息 {
                        类型: 通知类型::成功,
                        标题: "携行队伍".into(),
                        详情: "服务器已确认，携行队伍已更新".into(),
                    });
                } else {
                    队伍数据.消息 = Some("服务器已确认，队伍已更新".to_string());
                }
            }
            其他事件 => {
                log::debug!("未处理的网络事件: {:?}", 其他事件);
            }
        }
    }
}
