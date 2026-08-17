use bevy::asset::Assets;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::text::Font;
use bevy::ui::FocusPolicy;
use bevy_egui::{EguiContexts, EguiPlugin, EguiPrimaryContextPass, PrimaryEguiContext};
use bevy_tweening::{AnimationSystem, TweeningPlugin};
use tokio::sync::mpsc;

use crate::client::network_task::{GUI指令, 指令类型, 网络事件, 运行网络任务};
use crate::client::登录状态;
use crate::client::audio::{SfxEvent, BgmEvent, 音频播放系统};
use crate::common::config::{客户端节配置, 解密密码};
use crate::common::协议版本;
use crate::client::ui::theme::{SPACING_MD, SPACING_SM};
use crate::client::ui::widgets::toast::{通知类型, Toast计时};

pub mod theme;
pub mod components;
pub mod resources;
pub mod animation;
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
    // T9-1 Phase 4：战斗中页（发起 PVE 挑战成功后切入；展示双方在场生灵 + HP + 出招面板占位）
    战斗中页,
    // Phase 5 overlay：注册页 / 玩家搜索页（追加在枚举末尾，无破坏）
    注册页,
    玩家搜索页,
}

/// ═══════════════════════════════════════════
/// 新 UI 唯一入口：`main.rs` 在 client 特性下直调此函数（旧 `客户端启动` 已随 gui.rs 删除）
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

    // ── 阶段 1 动画：bevy_tweening 0.15（HP 条补间 / 后续统一缓动体系）──
    app.add_plugins(TweeningPlugin);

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
            有进行中对局: None,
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
            显示密码: false,
        })
        .insert_resource(登录页面数据 {
            登录状态: 登录状态::未登录,
            错误消息: None,
        })
        // ── Phase 5 overlay 数据 ──
        .insert_resource(注册页面数据::default())
        .insert_resource(昵称弹窗数据::default())
        .insert_resource(搜索数据::default())
        .insert_resource(初始生灵弹窗数据::default())
        .insert_resource(挑战邀请数据::default())
        .insert_resource(动画状态 {
            总帧数: 0,
            当前帧索引: 0,
            帧累计时间: 0.0,
        })
        .insert_resource(PVE状态::default())
        // T8-1 Phase 3b：PVE 挑战页选择态（难度/规模/参战生灵）
        .insert_resource(PVE数据::default())
        // T9-1 Phase 4：战斗中页数据（战斗桥接回填：实况快照/回合结算/战斗结束）
        .insert_resource(战斗中数据::default())
        // T9-6 Phase 4：技巧缓存（出招面板展示技巧名/怒气消耗；读 data/生灵.db 技巧表）
        .insert_resource(加载技巧缓存("data/生灵.db"))
        // T7-1 Phase 3a：生灵列表 / 生灵详情 / 携行队伍管理 数据资源
        .insert_resource(生灵列表数据::default())
        .insert_resource(当前生灵数据::default())
        .insert_resource(生灵详情数据::default())
        .insert_resource(调整技巧数据::default())
        .insert_resource(队伍数据::default())
        // v1.1：候选生灵筛选状态（关键词/属相/阶段/成长度区间 + 筛选版本）
        .insert_resource(候选筛选数据::default())
        // v1.4：携行队伍页竖屏抽屉状态（打开：bool；on_exit 复位）
        .insert_resource(队伍抽屉数据::default())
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
        // ── 密码框内嵌眼睛按钮（bevy_ui Node，登录/注册页共享）：
        // 交互系统在 Update 检测 Pressed 切换掩码布尔；图标同步系统按布尔回写睁眼/闭眼 Visibility。
        // 无条件注册（无按钮实体时早退）；点击链路见 overlay_common::spawn_眼睛按钮 注释。──
        .add_systems(Update, pages::眼睛按钮交互系统)
        // 图标同步排在交互之后：点击同帧即回写睁眼/闭眼 Visibility（否则晚一帧）
        .add_systems(Update, pages::眼睛图标同步系统.after(pages::眼睛按钮交互系统))
        .add_systems(OnEnter(UiPage::主页), pages::on_enter_主页)
        .add_systems(OnExit(UiPage::主页), pages::on_exit_主页)
        .add_systems(Update, pages::主页_交互系统)
        // ── 扁平 Widget 系统（hover/press 配色、HP 条 fill 同步）──
        .add_systems(Update, widgets::button::按钮悬停系统)
        // HP 条补间：在 bevy_tweening 动画步进之后重定向（读取当帧最新显示宽度作补间起点，
        // 避免与 animator_system 竞争写 Node 的调度歧义）
        .add_systems(Update, widgets::hp_bar::Hp条更新系统.after(AnimationSystem::AnimationUpdate))
        // ── PVE Toast（主页交互/网络桥接发送 PVE消息 → PVE消息系统 渲染；Toast 计时自动消失）──
        .add_systems(Update, PVE消息系统.after(pages::主页_交互系统))
        .add_systems(Update, Toast计时系统)
        // ── 主页 PVE 状态栏文本同步 ──
        .add_systems(Update, pages::主页_PVE状态同步系统)
        // ── 主页用户信息文本同步（登录后用户信息异步推送，on_enter 时可能未到达）──
        .add_systems(Update, pages::主页_用户信息同步系统)
        // ── T9-7：主页重连按钮同步（查询进行中对局 响应异步到达后动态显隐）──
        .add_systems(Update, pages::主页_重连按钮同步系统)
        .add_systems(OnEnter(UiPage::个人中心), pages::on_enter_个人中心)
        .add_systems(OnExit(UiPage::个人中心), pages::on_exit_个人中心)
        .add_systems(Update, pages::个人中心_交互系统)
        .add_systems(OnEnter(UiPage::设置页), pages::on_enter_设置页)
        .add_systems(OnExit(UiPage::设置页), pages::on_exit_设置页)
        .add_systems(Update, pages::设置页_交互系统)
        // ── Phase 5 overlay：注册页（登录页同款居中卡片 + egui 3 TextEdit，密码框内嵌眼睛按钮）──
        .add_systems(OnEnter(UiPage::注册页), pages::on_enter_注册页)
        .add_systems(OnExit(UiPage::注册页), pages::on_exit_注册页)
        .add_systems(Update, pages::注册页_状态同步系统.run_if(in_state(UiPage::注册页)))
        .add_systems(Update, pages::注册页_错误消息同步系统.run_if(in_state(UiPage::注册页)))
        .add_systems(
            Update,
            pages::注册页_按钮禁用同步系统
                .after(pages::注册页_交互系统)
                .after(widgets::button::按钮悬停系统)
                .run_if(in_state(UiPage::注册页)),
        )
        .add_systems(Update, pages::注册页_交互系统.run_if(in_state(UiPage::注册页)))
        .add_systems(Update, pages::注册页_卡片尺寸同步系统.run_if(in_state(UiPage::注册页)))
        .add_systems(EguiPrimaryContextPass, pages::注册页_egui_输入框.run_if(in_state(UiPage::注册页)))
        // ── Phase 5 overlay：玩家搜索页（提交式搜索 + 结果行 + 行内发起挑战）──
        .add_systems(OnEnter(UiPage::玩家搜索页), pages::on_enter_玩家搜索)
        .add_systems(OnExit(UiPage::玩家搜索页), pages::on_exit_玩家搜索)
        .add_systems(Update, pages::搜索页_提示同步系统.run_if(in_state(UiPage::玩家搜索页)))
        .add_systems(Update, pages::搜索页_消息同步系统.run_if(in_state(UiPage::玩家搜索页)))
        .add_systems(Update, pages::搜索页_数据同步系统.run_if(in_state(UiPage::玩家搜索页)))
        .add_systems(
            Update,
            pages::搜索页_按钮禁用同步系统
                .after(pages::搜索页_交互系统)
                .after(widgets::button::按钮悬停系统)
                .run_if(in_state(UiPage::玩家搜索页)),
        )
        .add_systems(Update, pages::搜索页_交互系统.run_if(in_state(UiPage::玩家搜索页)))
        .add_systems(Update, pages::搜索页_挑战按钮系统.run_if(in_state(UiPage::玩家搜索页)))
        .add_systems(Update, pages::搜索页_卡片尺寸同步系统.run_if(in_state(UiPage::玩家搜索页)))
        .add_systems(EguiPrimaryContextPass, pages::搜索页_egui_输入框.run_if(in_state(UiPage::玩家搜索页)))
        // ── Phase 5 overlay：昵称弹窗（全局，无条件运行；登录成功且昵称为空强制触发）──
        // 触发为事件直连（`网络事件::用户信息已更新` 分支），无轮询检测系统
        .add_systems(Update, pages::昵称弹窗_管理系统)
        .add_systems(
            Update,
            pages::昵称弹窗_按钮禁用同步系统
                .after(pages::昵称弹窗_交互系统)
                .after(widgets::button::按钮悬停系统),
        )
        .add_systems(Update, pages::昵称弹窗_交互系统)
        .add_systems(EguiPrimaryContextPass, pages::昵称弹窗_egui_输入框)
        // ── Phase 5 overlay：初始生灵选择弹窗（新账号 onboarding，全局）──
        // 触发为事件直连（`生灵列表已更新` / `昵称已更新` 分支），无轮询检测系统
        .add_systems(Update, pages::初始生灵_管理系统)
        .add_systems(Update, pages::初始生灵_交互系统)
        // ── Phase 5 overlay：PVP 挑战邀请弹窗（接收方，全局 + 30s 倒计时）──
        .add_systems(Update, pages::挑战邀请_管理系统)
        .add_systems(Update, pages::挑战邀请_交互系统.after(pages::挑战邀请_管理系统))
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
        // v1.2 响应式布局（每帧按窗口宽切换主体区 Row/Column 与两栏宽幅；与 队伍_数据同步系统 无依赖序）
        .add_systems(Update, pages::队伍页_响应式布局系统.run_if(in_state(UiPage::携行队伍管理)))
        // v1.4 竖屏抽屉：交互（改 队伍抽屉数据）before 响应式（读状态写 Node.left）→
        // 管理同步（遮罩/把手/面板视觉/返回按钮可见性，不写槽位区 Node）after 响应式
        .add_systems(
            Update,
            pages::队伍抽屉_交互系统
                .before(pages::队伍页_响应式布局系统)
                .run_if(in_state(UiPage::携行队伍管理)),
        )
        .add_systems(
            Update,
            pages::队伍抽屉_管理同步系统
                .after(pages::队伍页_响应式布局系统)
                .run_if(in_state(UiPage::携行队伍管理)),
        )
        .add_systems(Update, pages::候选行悬停系统.run_if(in_state(UiPage::携行队伍管理)))
        .add_systems(Update, pages::队伍_交互系统.run_if(in_state(UiPage::携行队伍管理)))
        // v1.1 候选筛选：交互改 Resource → 数据同步重建候选行（三元组判断）→ 选中态回写按钮底色（同帧生效）
        .add_systems(Update, pages::候选筛选_交互系统.run_if(in_state(UiPage::携行队伍管理)))
        .add_systems(
            Update,
            pages::候选筛选_选中态同步系统
                .after(pages::候选筛选_交互系统)
                .run_if(in_state(UiPage::携行队伍管理)),
        )
        // v1.1 egui 搜索框（文本输入类控件用 egui）：锚点 = bevy_ui 搜索锚点 Node 的
        // GlobalTransform + ComputedNode（每帧查询，PostUpdate 布局完成后对齐，resize 不错位）
        .add_systems(EguiPrimaryContextPass, pages::队伍页_egui_搜索框.run_if(in_state(UiPage::携行队伍管理)))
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
        // P0-1（第二轮验收）：请求中 超时兜底——请求响应丢失时 30s 自动复位（无条件运行，零开销早退）
        .add_systems(Update, pages::PVE请求超时检测系统)
        // T9-1 Phase 4：战斗中页（发起 PVE 挑战成功后切入）
        .add_systems(OnEnter(UiPage::战斗中页), pages::on_enter_战斗中)
        .add_systems(OnExit(UiPage::战斗中页), pages::on_exit_战斗中)
        // 数据同步（场地重建）须先于数值/文本同步，保证重建后同帧即显示正确数据
        .add_systems(Update, pages::战斗中_数据同步系统.run_if(in_state(UiPage::战斗中页)))
        .add_systems(Update, pages::战斗中_出招面板同步系统.after(pages::战斗中_数据同步系统).run_if(in_state(UiPage::战斗中页)))
        .add_systems(Update, pages::战斗中_数值同步系统.after(pages::战斗中_数据同步系统).run_if(in_state(UiPage::战斗中页)))
        .add_systems(Update, pages::战斗中_回合文本同步系统.after(pages::战斗中_数据同步系统).run_if(in_state(UiPage::战斗中页)))
        .add_systems(Update, pages::战斗中_状态文本同步系统.after(pages::战斗中_数据同步系统).run_if(in_state(UiPage::战斗中页)))
        .add_systems(Update, pages::战斗中_交互系统.run_if(in_state(UiPage::战斗中页)))
        // ── 阶段 1 动画（HP 平滑由 widgets::hp_bar::Hp条更新系统 承载，已全局注册）──
        // 伤害数字：结算后（数据同步重建卡片后）产出；生命周期驱动上浮/渐隐/despawn
        .add_systems(Update, animation::伤害数字产出系统.after(pages::战斗中_数据同步系统).run_if(in_state(UiPage::战斗中页)))
        .add_systems(Update, animation::伤害数字生命周期系统.run_if(in_state(UiPage::战斗中页)))
        // 实况播放：状态文本逐条滚动（在 状态文本同步系统 之后覆盖；播放中前者跳过）
        .add_systems(Update, animation::实况播放系统.after(pages::战斗中_状态文本同步系统).run_if(in_state(UiPage::战斗中页)))
        // 转场遮罩：战斗页进入/退出全屏 alpha（根级实体，无条件运行以便跨页收尾）
        .add_systems(Update, animation::转场遮罩系统)
        // ── 网络桥接（PreUpdate，先于所有 UI System）──
        .add_systems(PreUpdate, 网络桥接系统)
        // ── 窗口关闭 → AppExit（T9-5 + P0-2：显式兜底，保证点 X 可关闭，AppExit 可达）──
        // 顺序约束：先于 bevy 内置 close_when_requested（despawn 窗口）写 AppExit，
        // 即使内置 exit_on_all_closed 路径失效，winit_runner 也能在 when 帧读到 AppExit 退出。
        .add_systems(Update, 窗口关闭处理.before(bevy::window::close_when_requested))
        // ── AppExit 时终止网络任务（P0-2：防止 tokio runtime 残留导致进程无法退出）──
        .add_systems(Update, 退出时终止网络任务)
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

// ═══════════════════════════════════════════
// UI 层消息：触发 PVE 状态 Toast（主页交互 / 网络桥接 发送，`PVE消息系统` 渲染）
// ═══════════════════════════════════════════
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

/// 窗口关闭处理 — 收到 `WindowCloseRequested`（或窗口已关闭 `WindowClosed`）即触发 `AppExit`
///
/// T9-5（P0）+ 第二轮 P0-2 显式兜底：即使默认关闭路径（close_when_requested → 窗口 despawn →
/// exit_on_all_closed → AppExit）因战斗页残留/egui 状态异常失效，点 X 也能让
/// AppExit 可达、主循环退出（bevy_winit `winit_runner` 读 AppExit 消息后 event_loop.exit()）。
/// 与默认关闭路径并存无害（AppExit 幂等，`despawn_windows` 收到退出后统一关窗）。
///
/// 类型核实（bevy_window-0.18.1/src/event.rs:90 `#[derive(Message)]`）：
/// `WindowCloseRequested` 是 `Message`（非 Event），`MessageReader` 用法正确；
/// bevy_window-0.18.1/src/lib.rs:111 `WindowPlugin::build` 已 `add_message::<WindowCloseRequested>()`。
/// 额外监听 `WindowClosed`（event.rs:108 `#[derive(Message)]`）覆盖「窗口已被关闭但 AppExit
/// 未触发」的残留路径；`WindowClosed` 同样由 bevy_winit 在 winit 关闭链中发送
/// （state.rs 窗口 despawn 路径），MessageReader 类型与 bevy 内置消费系统一致。
/// 注册顺序 `before(bevy::window::close_when_requested)` 保证本系统先写 AppExit。
fn 窗口关闭处理(
    关闭请求: MessageReader<bevy::window::WindowCloseRequested>,
    已关闭: MessageReader<bevy::window::WindowClosed>,
    mut exit: MessageWriter<AppExit>,
) {
    if !关闭请求.is_empty() || !已关闭.is_empty() {
        log::info!("收到窗口关闭请求/已关闭，触发 AppExit");
        exit.write(AppExit::Success);
    }
}

/// AppExit 时终止网络任务 — 向网络任务发送 `GUI指令::退出`，令 `运行网络任务` 返回
///
/// 第二轮验收 P0-2：`#[tokio::main]` 的 Runtime 在 main future 结束时需等待全部
/// `tokio::spawn` 任务完成；`运行网络任务` 是一个永不返回的循环，若其持有的
/// `mpsc::UnboundedSender<GUI指令>`（网络通道.gui指令发送端）未被及时 drop，
/// Runtime drop 会阻塞 → 主进程残留。收到 `AppExit`（窗口关闭链已触发）时显式
/// 发送退出指令：`已连接循环` 的 `Some(GUI指令::退出)` 分支返回，网络任务结束，
/// runtime 可正常 drain 并退出进程。
fn 退出时终止网络任务(
    mut exit: MessageReader<AppExit>,
    网络通道: Res<网络通道>,
) {
    if !exit.is_empty() {
        log::info!("AppExit 触发，终止网络任务");
        let _ = 网络通道.gui指令发送端.send(GUI指令::退出);
    }
}

/// 结束推送（PVE战斗结束）是否属于当前 PVE 上下文 — 防御性匹配（T9-5 + 第二轮 D 项回归）
///
/// 旧战斗（放弃/断线后迟到）的结束推送不得清空新战斗的 `PVE状态.战斗id/请求中`；
/// `on_exit_战斗中` 重置后两个 id 均为 None → 与任何迟到推送的 战斗id 都不相等
/// → 返回 false（忽略）。抽出为纯函数便于单元测试锁定该不变量。
fn 结束推送属于当前PVE(状态战斗id: Option<u64>, 战斗数据战斗id: Option<u64>, 推送战斗id: u64) -> bool {
    状态战斗id == Some(推送战斗id) || 战斗数据战斗id == Some(推送战斗id)
}

/// 回合结算（战斗状态推送）是否属于当前 PVE 上下文 — 防御性匹配
///
/// 覆盖四种可写入场景：
/// ① `PVE状态.战斗id` 与结算一致（正常进行中）；
/// ② 挑战刚发起、发起响应未到（回合0快照先到）；
/// ③ `战斗中数据.战斗id` 已跟踪（续回合）；
/// ④ **T9-7 重连恢复**：登录后 `会话数据.有进行中对局` 与结算一致
///   （断线重连时服务端重推的对局快照经此匹配写入 战斗中数据，供重连按钮切页展示）。
fn 回合结算属于当前PVE(
    PVE战斗id: Option<u64>,
    PVE请求中: bool,
    战斗中战斗id: Option<u64>,
    重连对局id: Option<u64>,
    结算战斗id: u64,
) -> bool {
    PVE战斗id == Some(结算战斗id)
        || (PVE战斗id.is_none() && PVE请求中)
        || 战斗中战斗id == Some(结算战斗id)
        || 重连对局id == Some(结算战斗id)
}

/// 提交出招成功响应是否应置 `出招等待中`。
///
/// 仅在出招后回合结算尚未到达（数据版本未推进）时置位。PVE 下服务端 `处理提交出招`
/// 在返回响应**之前**已推送权威回合结算（battle_core.rs:3015 `战斗状态推送`；全灭走
/// `结算战斗结束` 推 `PVE战斗结束`；同一条 TCP 流有序）——结算已应用（版本推进）
/// 则 `应用回合结算`/`应用战斗结束` 已把 出招等待中 复位为 false，此处不得重置，
/// 否则出招按钮被永禁 → 卡「等待 NPC 行动」死锁（无新结算到来）。
/// PVP 下响应先于结算到达（等待对方出招）的语义由「版本未推进 → 置 true」保留。
fn 提交出招成功是否置等待(出招时版本: Option<u64>, 当前版本: u64) -> bool {
    出招时版本 == Some(当前版本)
}

/// 胜败文案（PVE 挑战结束 Toast / 状态文本共用）
fn 胜败文案(胜利: bool) -> &'static str {
    if 胜利 { "胜利" } else { "战败" }
}

/// 网络桥接 System 参数分组 — Phase 5 overlay 资源较多，Bevy 系统参数上限 16，
/// 归组为一个参数避免超限（字段名与资源同名，桥接内解构后既有分支代码不变）。
#[derive(SystemParam)]
struct Phase5桥接资源<'w> {
    注册页面数据: ResMut<'w, 注册页面数据>,
    昵称弹窗数据: ResMut<'w, 昵称弹窗数据>,
    搜索数据: ResMut<'w, 搜索数据>,
    初始生灵弹窗数据: ResMut<'w, 初始生灵弹窗数据>,
    挑战邀请数据: ResMut<'w, 挑战邀请数据>,
}

fn 网络桥接系统(
    mut 会话数据: ResMut<会话数据>,
    mut 登录页面数据: ResMut<登录页面数据>,
    mut 登录输入数据: ResMut<登录输入数据>,
    mut PVE状态: ResMut<PVE状态>,
    mut 战斗中数据: ResMut<战斗中数据>,
    mut 生灵列表数据: ResMut<生灵列表数据>,
    mut 生灵详情数据: ResMut<生灵详情数据>,
    mut 调整技巧数据: ResMut<调整技巧数据>,
    mut 队伍数据: ResMut<队伍数据>,
    mut phase5: Phase5桥接资源,
    mut 网络通道: ResMut<网络通道>,
    mut pve消息: MessageWriter<PVE消息>,
    mut next_page: ResMut<NextState<UiPage>>,
) {
    // 解构 Phase 5 资源（既有分支代码保持原名访问）
    let Phase5桥接资源 {
        注册页面数据,
        昵称弹窗数据,
        搜索数据,
        初始生灵弹窗数据,
        挑战邀请数据,
    } = &mut phase5;
    // T9-5（P0）：单帧排空设上限，防止突发事件洪峰（如卡死战斗房间的实况推送）拖死主循环
    // ——保证 网络桥接系统 每帧必然返回，窗口事件（含 CloseRequested）可被正常处理。
    // 上限计数放在 match 之前统一累加：match 内 `continue` 分支（忽略非当前 PVE 结束推送等）
    // 不得绕过上限，否则事件洪峰仍可能单帧无界排空（P0-2 联动：拖后窗口关闭处理）。
    let mut 已处理 = 0usize;
    while let Ok(事件) = 网络通道.网络事件接收端.try_recv() {
        已处理 += 1;
        if 已处理 > 2048 {
            log::warn!("网络事件单帧处理超过上限（2048），本帧提前结束排空");
            break;
        }
        match 事件 {
            网络事件::登录成功 { 会话令牌, 携行队伍, .. } => {
                会话数据.会话令牌 = Some(会话令牌);
                会话数据.登录状态 = 登录状态::已登录;
                // T6-0: 记录携行队伍（生灵实例 ID），PVE 挑战时作为参战生灵来源
                会话数据.携行队伍 = 携行队伍;
                登录页面数据.登录状态 = 登录状态::已登录;
                登录页面数据.错误消息 = None;
                // T9-7：登录成功后查询服务端是否有进行中对局（断线重连恢复路径）。
                // 服务端登录时已通过 `处理玩家重连` 推送对局快照；本查询用于主页
                // 「重连」按钮显隐，服务端查询响应后还会再推一次快照（保证客户端拿到）。
                let _ = 网络通道.gui指令发送端.send(GUI指令::查询进行中对局);
                // Phase 5：登录后请求生灵列表（初始生灵弹窗触发检测依赖 生灵列表数据.已加载；
                // 新账号无参战生灵 → 强制选择初始生灵 onboarding）
                let _ = 网络通道.gui指令发送端.send(GUI指令::请求生灵列表);
                // 登录成功 → 切主页（State 切换在 StateTransition 生效，登录页在当帧 despawn）
                next_page.set(UiPage::主页);
            }
            网络事件::用户信息已更新(信息) => {
                // 用户信息（昵称/注册时间/id）由服务器按需推送，写入会话数据供主页/个人中心展示
                会话数据.用户信息 = Some(信息.clone());
                // Phase 5 原生触发昵称弹窗（替代轮询检测，nickname.rs 头部注释）：
                // 真实协议顺序——服务端 core.rs:467 先发 登录响应、:474 后推 用户信息响应；
                // 客户端 network_task.rs:456 先发 登录成功 事件、:463 才进入 已连接循环 收
                // 用户信息已更新。mpsc FIFO ⇒ 此处 登录状态 必已 已登录，事件直连不会漏触发。
                // 昵称为空（新账号）→ 立即弹窗 + 预填「玩家{id}」（决策 E）；老账号永不弹窗。
                if 会话数据.登录状态 == 登录状态::已登录
                    && 信息.昵称.is_empty()
                    && !昵称弹窗数据.显示弹窗
                {
                    昵称弹窗数据.显示弹窗 = true;
                    if 昵称弹窗数据.昵称.is_empty() {
                        昵称弹窗数据.昵称 = format!("玩家{}", 信息.id);
                    }
                    log::info!("首次登录，触发昵称设置弹窗（预填 玩家{}）", 信息.id);
                }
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
                会话数据.有进行中对局 = None; // T9-7：断开后无重连按钮
                PVE状态.状态文本 = String::new();
                PVE状态.战斗id = None;
                PVE状态.请求中 = false;
                战斗中数据.重置();
                登录页面数据.登录状态 = 登录状态::未登录;
                登录页面数据.错误消息 = Some("连接已断开".into());
                // Phase 5：断线复位全部 overlay 状态（昵称/初始生灵弹窗关、搜索/注册在途复位）
                昵称弹窗数据.显示弹窗 = false;
                昵称弹窗数据.设置中 = false;
                昵称弹窗数据.昵称 = String::new();
                昵称弹窗数据.错误消息 = None;
                初始生灵弹窗数据.显示弹窗 = false;
                初始生灵弹窗数据.选择中 = false;
                初始生灵弹窗数据.错误消息 = None;
                挑战邀请数据.邀请 = None;
                注册页面数据.注册中 = false;
                搜索数据.搜索中 = false;
                // 断开 → 回登录页（与旧 egui 客户端一致）
                next_page.set(UiPage::登录页);
            }
            // ── T6-0: PVE 挑战链路 ──
            网络事件::发起PVE挑战结果(resp) => {
                if resp.成功 {
                    let 战斗id = resp.战斗id.unwrap_or(0);
                    PVE状态.请求中 = false;
                    PVE状态.战斗id = resp.战斗id;
                    会话数据.有进行中对局 = resp.战斗id; // T9-7：新挑战即进行中对局
                    // T9-1：战斗中页数据初始化。回合0快照（战斗状态推送）可能先于
                    // 本响应到达（battle_core.rs `处理发起PVE挑战` 先推回合0、core.rs 后发响应），
                    // 若 战斗中数据.战斗id 已等于该战斗id（快照已写入）则保留快照，否则清旧数据。
                    if 战斗中数据.战斗id != resp.战斗id {
                        战斗中数据.重置();
                        战斗中数据.战斗id = resp.战斗id;
                    }
                    PVE状态.状态文本 = format!("挑战已开始（战斗 ID: {战斗id}）");
                    pve消息.write(PVE消息 {
                        类型: 通知类型::成功,
                        标题: "PVE 挑战成功".into(),
                        详情: format!("挑战已开始 · 战斗 ID: {战斗id}"),
                    });
                    // T9-1：发起成功 → 切页到 战斗中页（PVE 挑战页 OnExit despawn，战斗中页 OnEnter spawn）
                    next_page.set(UiPage::战斗中页);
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
                // T9-1：回合结算（PVE 与 PVP 共用 战斗状态推送 通道）。新 UI 仅 PVE 链路，
                // 防御性匹配：仅当结算属于当前 PVE 上下文时写入 战斗中数据——
                // ① 战斗id 与 PVE状态.战斗id 一致；② 挑战刚发起尚未返回响应（回合0快照先到）；
                // ③ 与 战斗中数据 已跟踪的战斗id 一致（续回合）；
                // ④ T9-7 重连对局：`会话数据.有进行中对局` 与结算一致（服务端重推的快照）。
                let 属于当前PVE = 回合结算属于当前PVE(
                    PVE状态.战斗id,
                    PVE状态.请求中,
                    战斗中数据.战斗id,
                    会话数据.有进行中对局,
                    结算.战斗id,
                );
                if 属于当前PVE {
                    战斗中数据.应用回合结算(&结算);
                }
                // 原有 PVE 状态文本（回合0 快照先于发起响应到达时 战斗id 尚未设置，保持原跳过行为）
                if PVE状态.战斗id.is_some() {
                    PVE状态.状态文本 = format!("PVE 挑战进行中（第 {} 回合）", 结算.回合数);
                    pve消息.write(PVE消息 {
                        类型: 通知类型::信息,
                        标题: "PVE 挑战回合".into(),
                        详情: format!("战斗 ID: {} · 第 {} 回合", 结算.战斗id, 结算.回合数),
                    });
                }
            }
            网络事件::战斗实况同步(快照) => {
                // T9-1：逐时点战斗实况（PVE 服务端每回合按时点推送，仅推给玩家甲方）。
                // 用于状态栏播报与实时 HP/怒气；防御性匹配同 战斗状态更新。
                // T9-7：重连恢复的对局实况经 `会话数据.有进行中对局` 匹配。
                if PVE状态.战斗id == Some(快照.战斗id)
                    || 战斗中数据.战斗id == Some(快照.战斗id)
                    || 会话数据.有进行中对局 == Some(快照.战斗id)
                {
                    战斗中数据.应用实况(&快照);
                }
            }
            网络事件::PVE战斗结束(推送) => {
                // T9-5（P0）防御性匹配：仅处理属于当前 PVE 上下文的结束。
                // 旧战斗（放弃/断线后迟到）的结束不得清空新战斗的 PVE状态.战斗id/请求中，
                // 否则回合0快照的「请求中」匹配条件失效 → 新战斗初始快照被丢弃 → 卡死。
                // D 项回归（第二轮验收）：`on_exit_战斗中` 重置后 `PVE状态.战斗id` 与
                // `战斗中数据.战斗id` 均为 None → 与任何迟到推送的 战斗id 都不相等 → 忽略，
                // 新挑战上下文不受污染（结束视图期间 战斗中数据.战斗id 保留、`结束推送
                // 属于当前PVE` 仍可匹配迟到重复推送并幂等覆盖，见 mod.rs 单测）。
                let 属于当前PVE = 结束推送属于当前PVE(PVE状态.战斗id, 战斗中数据.战斗id, 推送.战斗id);
                if !属于当前PVE {
                    log::debug!("忽略非当前 PVE 战斗结束推送: 战斗id={}", 推送.战斗id);
                    continue;
                }
                let 玩家赢了 = 推送.玩家胜利.unwrap_or(false);
                let 经验 = 推送.获得经验值.unwrap_or(0);
                let 能源 = 推送.获得能源.unwrap_or(0.0);
                PVE状态.战斗id = None;
                PVE状态.请求中 = false;
                会话数据.有进行中对局 = None; // T9-7：对局已结束，主页不再显示重连按钮
                PVE状态.状态文本 = format!(
                    "PVE 挑战结束：{} · 获得经验 {经验} · 获得能源 {能源:.1}",
                    胜败文案(玩家赢了),
                );
                // T9-1：战斗中页结束态（结束信息 + 版本 bump 触发场地重建，展示最终血量）
                战斗中数据.应用战斗结束(&推送);
                pve消息.write(PVE消息 {
                    类型: if 玩家赢了 { 通知类型::成功 } else { 通知类型::警示 },
                    标题: "PVE 挑战结束".into(),
                    详情: format!("{} · 获得经验 {经验} · 获得能源 {能源:.1}", 胜败文案(玩家赢了)),
                });
            }
            网络事件::查询进行中对局结果(resp) => {
                // T9-7：服务端 `用户战斗状态` 是否有该用户的对局残留。
                // 有对局 → 记录战斗 id，主页「重连」按钮显示（切 战斗中页 恢复对局）；
                // 无对局 → 清空（不显示）。
                if resp.有对局 {
                    log::info!("服务端存在进行中对局（战斗 id={:?}），主页显示重连按钮", resp.战斗id);
                    会话数据.有进行中对局 = resp.战斗id;
                } else {
                    会话数据.有进行中对局 = None;
                }
            }
            网络事件::指令发送失败 { 指令类型 } => {
                // P0-1/P0-2 原生修复（请求-响应模型补「发送失败」回传通道）：
                // 网络任务在 已连接循环 发送业务指令失败时回传本事件——发送失败 = 指令未达服务端，
                // 对应在途标记必须立即复位（否则 `请求中` 永久卡 true → 恒弹「请求已在途」→ 功能死锁）。
                // 注意：网络任务在发送失败后随即再发 `已断开`（连接被判定不可靠而拆断，客户端回登录页），
                // 本分支只负责「立即复位 + 针对性提示」，连接拆断与导航由 `已断开` 分支统一处理。
                match 指令类型 {
                    指令类型::发起PVE挑战 => {
                        PVE状态.请求中 = false;
                        PVE状态.状态文本 = "PVE 挑战请求发送失败（连接异常）".to_string();
                        pve消息.write(PVE消息 {
                            类型: 通知类型::失败,
                            标题: "PVE 挑战".into(),
                            详情: "请求发送失败，连接可能已断开，将返回登录页".into(),
                        });
                    }
                    指令类型::放弃战斗 => {
                        战斗中数据.放弃中战斗id = None;
                    }
                    指令类型::提交出招 => {
                        战斗中数据.出招等待中 = false;
                    }
                    // ── Phase 5 overlay 在途标记复位 ──
                    指令类型::设置昵称 => {
                        昵称弹窗数据.设置中 = false;
                        昵称弹窗数据.错误消息 = Some("发送失败（连接异常）".to_string());
                    }
                    指令类型::选择初始生灵 => {
                        初始生灵弹窗数据.选择中 = false;
                        初始生灵弹窗数据.错误消息 = Some("发送失败（连接异常）".to_string());
                    }
                    指令类型::搜索玩家 => {
                        搜索数据.搜索中 = false;
                        搜索数据.消息 = Some("搜索请求发送失败（连接异常）".to_string());
                    }
                    指令类型::发起挑战 => {
                        pve消息.write(PVE消息 {
                            类型: 通知类型::失败,
                            标题: "发起挑战失败".into(),
                            详情: "请求发送失败，连接可能已断开".into(),
                        });
                    }
                    指令类型::设置携行队伍 => {
                        // 队伍保存指令发送失败（连接异常，指令未达服务端）：立即复位 保存中，
                        // 提示重试（随后 `已断开` 分支统一拆断回登录页）。本地预览按 lead 拍板 3
                        // 不回滚——断线重登后服务端权威队伍会覆盖，此处仅解除「正在提交」卡死。
                        队伍数据.保存中 = false;
                        队伍数据.消息 = Some("提交失败：连接异常，请重试".to_string());
                    }
                    _ => {
                        log::warn!("指令发送失败（连接异常），指令类型: {:?}", 指令类型);
                    }
                }
            }
            网络事件::提交出招结果(resp) => {
                // T9-6 + P0 修复：出招响应。
                // 成功 → 仅当回合结算尚未到达时保持按钮禁用（状态文本「等待 NPC 行动…」）；
                // 失败 → 解除出招等待并提示原因（怒气不足/技巧未解锁等，服务端权威校验）。
                //
                // P0 根因（结算被「覆盖」而非丢失）：PVE 下服务端 `处理提交出招` 在返回本
                // 响应**之前**已推送权威回合结算（battle_core.rs:3015 `战斗状态推送`；全灭
                // 走 `结算战斗结束` 推 `PVE战斗结束`；同一条 TCP 流有序）。客户端先应用
                // 结算（`应用回合结算`/`应用战斗结束` 置 出招等待中=false），随后本响应若
                // 无条件再置 true → 出招按钮被永禁，卡「等待 NPC 行动」（无新结算到来）。
                // 故成功分支仅在出招后版本未推进（结算未到达）时才置位——PVP 下等待对方
                // 出招（响应先于结算到达）的语义保持不变。
                if resp.成功 {
                    if 提交出招成功是否置等待(战斗中数据.出招时版本, 战斗中数据.版本) {
                        战斗中数据.出招等待中 = true;
                    }
                } else {
                    战斗中数据.出招等待中 = false;
                    pve消息.write(PVE消息 {
                        类型: 通知类型::失败,
                        标题: "出招失败".into(),
                        详情: resp.消息,
                    });
                }
            }
            网络事件::放弃战斗结果 { 成功 } => {
                // 放弃战斗 ack。服务端在 `处理放弃战斗` 内已完成结算：battle_core.rs
                // `结算战斗结束` PVE 分支**先**推送 `PVE战斗结束`、core.rs 随后才发本 ack
                // （同一条 TCP 流、同一任务顺序 await）——TCP 有序可靠 + 客户端事件 FIFO
                // ⇒ ack 到达时权威结束推送必已送达并写入 `结束信息`（PVE状态/会话数据
                // 已由 `PVE战斗结束` 分支复位）。故此处**不做本地兜底**：结束态完全由权威
                // 推送驱动；推送/ack 双丢或连接不可靠由 `连接健康检查`（3s 无下行拆断）→
                // `已断开` 兜底（复位全状态回登录页）。
                // 关联条件 `放弃中战斗id == 战斗中数据.战斗id`：旧战斗的迟到 ack 不误伤新战斗。
                if 成功 {
                    战斗中数据.放弃中战斗id = None;
                } else if 战斗中数据.战斗id.is_some()
                    && 战斗中数据.放弃中战斗id == 战斗中数据.战斗id
                {
                    // 失败：解除放弃中（允许重试）；仅当仍处于该战斗且未结束时提示——
                    // on_exit 二次放弃（服务端已结算返回 false）在主页不应弹噪音 Toast。
                    战斗中数据.放弃中战斗id = None;
                    if 战斗中数据.结束信息.is_none() {
                        pve消息.write(PVE消息 {
                            类型: 通知类型::失败,
                            标题: "放弃战斗失败".into(),
                            详情: "无法放弃当前战斗（可能已结束）".into(),
                        });
                    }
                }
            }
            // ── T7-1 Phase 3a：生灵列表 / 生灵详情 / 携行队伍 ──
            网络事件::生灵列表已更新(列表) => {
                生灵列表数据.生灵列表 = 列表;
                生灵列表数据.已加载 = true;
                生灵列表数据.版本 = 生灵列表数据.版本.wrapping_add(1);
                // Phase 5 原生触发初始生灵弹窗（替代轮询检测，initial_creature.rs 头部注释）：
                // 依赖链确定——bridge 在 `登录成功` 分支发 `请求生灵列表`（本分支上一句注释），
                // 本事件必在已登录之后到达；mpsc FIFO ⇒ 无乱序窗口。
                // 触发条件与原轮询一致：已登录 && 列表空 && 昵称弹窗未显示（优先）&& 本弹窗未显示。
                // 昵称弹窗显示中（新账号先设昵称）错过时，由 `昵称已更新` 分支补触发。
                if 会话数据.登录状态 == 登录状态::已登录
                    && 生灵列表数据.生灵列表.is_empty()
                    && !昵称弹窗数据.显示弹窗
                    && !初始生灵弹窗数据.显示弹窗
                {
                    初始生灵弹窗数据.显示弹窗 = true;
                    log::info!("无参战生灵，触发初始生灵选择弹窗");
                }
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
            网络事件::设置携行队伍失败 { 消息 } => {
                // 规格 §2.3/§7.4 必改：失败路径复位 `保存中`（否则队伍页卡死「正在提交」）。
                // lead 拍板 3（失败回滚）：服务端拒绝/断线时**维持本地预览**（本地数据仍一致，
                // 不回滚），仅复位在途标记 + 提示失败原因；`待确认队伍`（已发送值）取用后清除。
                let _ = 队伍数据.待确认队伍.take();
                队伍数据.保存中 = false;
                // 版本 +1 触发重建：槽位区/候选区/提示文本按当前 会话数据.携行队伍（= 本地预览）刷新
                队伍数据.版本 = 队伍数据.版本.wrapping_add(1);
                队伍数据.消息 = Some(format!("提交失败：{消息}"));
                pve消息.write(PVE消息 {
                    类型: 通知类型::失败,
                    标题: "携行队伍".into(),
                    详情: format!("保存失败，请重试：{消息}"),
                });
            }
            // ── Phase 5 overlay 网络事件 ──
            网络事件::注册成功 => {
                注册页面数据.注册中 = false;
                注册页面数据.错误消息 = None;
                // 预填登录表单（邮箱+密码都填，用户点「登录」即用；决策 A：不自动登录）
                登录输入数据.邮箱 = 注册页面数据.邮箱.clone();
                登录输入数据.密码 = 注册页面数据.密码.clone();
                注册页面数据.邮箱.clear();
                注册页面数据.密码.clear();
                注册页面数据.确认密码.clear();
                登录页面数据.错误消息 = None; // 避免残留旧错误文案
                pve消息.write(PVE消息 {
                    类型: 通知类型::成功,
                    标题: "注册成功".into(),
                    详情: "请登录新账号".into(),
                });
                next_page.set(UiPage::登录页);
            }
            网络事件::注册失败 { 原因 } => {
                注册页面数据.注册中 = false;
                注册页面数据.错误消息 = Some(原因);
            }
            网络事件::昵称已更新(昵称) => {
                if let Some(用户信息) = &mut 会话数据.用户信息 {
                    用户信息.昵称 = 昵称.clone();
                }
                昵称弹窗数据.显示弹窗 = false;
                昵称弹窗数据.设置中 = false;
                昵称弹窗数据.昵称 = String::new();
                昵称弹窗数据.错误消息 = None;
                // Phase 5 时序补全：昵称弹窗强制设置（无「稍后」）期间 `生灵列表已更新`
                // 可能已到达（列表为空）但被「昵称弹窗优先」守卫跳过；此处昵称弹窗刚关闭，
                // 再触发一次初始生灵检测（已登录 && 生灵列表已加载 && 空 && 本弹窗未显示），
                // 保证新账号设置昵称后初始生灵弹窗必然出现。若列表尚未返回（已加载=false）
                // 则跳过，稍后 `生灵列表已更新` 分支（此时昵称弹窗已关闭）会正常触发。
                if 会话数据.登录状态 == 登录状态::已登录
                    && 生灵列表数据.已加载
                    && 生灵列表数据.生灵列表.is_empty()
                    && !初始生灵弹窗数据.显示弹窗
                {
                    初始生灵弹窗数据.显示弹窗 = true;
                    log::info!("昵称已设置，无参战生灵，触发初始生灵选择弹窗");
                }
                pve消息.write(PVE消息 {
                    类型: 通知类型::成功,
                    标题: "昵称已设置".into(),
                    详情: 昵称,
                });
            }
            网络事件::昵称设置失败 { 原因 } => {
                昵称弹窗数据.设置中 = false;
                昵称弹窗数据.错误消息 = Some(原因);
            }
            网络事件::搜索玩家结果(resp) => {
                搜索数据.结果 = resp.结果列表;
                搜索数据.搜索中 = false;
                搜索数据.版本 = 搜索数据.版本.wrapping_add(1);
            }
            网络事件::发起挑战结果(resp) => {
                if resp.成功 {
                    let 挑战id = resp.挑战id.unwrap_or(0);
                    搜索数据.消息 = Some(format!("挑战已发出，等待对方响应（挑战ID: {挑战id}）"));
                    pve消息.write(PVE消息 {
                        类型: 通知类型::成功,
                        标题: "挑战已发出".into(),
                        详情: format!("等待对方响应 · 挑战ID: {挑战id}"),
                    });
                } else {
                    搜索数据.消息 = Some(format!("发起挑战失败：{}", resp.消息));
                    pve消息.write(PVE消息 {
                        类型: 通知类型::失败,
                        标题: "发起挑战失败".into(),
                        详情: resp.消息,
                    });
                }
            }
            网络事件::挑战邀请(邀请) => {
                // 接收方收到邀请 → 记录 + 倒计时起点（挑战邀请_管理系统 spawn 弹窗）
                挑战邀请数据.邀请 = Some(邀请);
                挑战邀请数据.收到时刻 = std::time::Instant::now();
            }
            网络事件::挑战响应(resp) => {
                // 发起方收到对方响应（接受 → 服务端开始战斗并推 战斗状态更新；
                // 拒绝 → Toast 提示；PVP 战斗中展示复用现有 战斗中页，另行扩展）
                if resp.成功 {
                    if resp.接受 {
                        pve消息.write(PVE消息 {
                            类型: 通知类型::成功,
                            标题: "对方已接受挑战".into(),
                            详情: "战斗即将开始".into(),
                        });
                    } else {
                        pve消息.write(PVE消息 {
                            类型: 通知类型::警示,
                            标题: "对方拒绝了挑战".into(),
                            详情: resp.消息,
                        });
                    }
                } else {
                    pve消息.write(PVE消息 {
                        类型: 通知类型::失败,
                        标题: "响应挑战失败".into(),
                        详情: resp.消息,
                    });
                }
            }
            网络事件::挑战已取消 { 挑战id } => {
                // 发起方收到：邀请超时（服务端 30s 自动取消）
                pve消息.write(PVE消息 {
                    类型: 通知类型::警示,
                    标题: "挑战已超时取消".into(),
                    详情: format!("挑战ID: {挑战id} · 对方未在 30 秒内响应"),
                });
            }
            网络事件::初始生灵选择成功(实例) => {
                初始生灵弹窗数据.显示弹窗 = false;
                初始生灵弹窗数据.选择中 = false;
                初始生灵弹窗数据.错误消息 = None;
                // 回填 生灵列表数据（新账号 onboarding 完成后 生灵列表 页可立即展示）
                生灵列表数据.生灵列表.push(实例);
                生灵列表数据.已加载 = true;
                生灵列表数据.版本 = 生灵列表数据.版本.wrapping_add(1);
                pve消息.write(PVE消息 {
                    类型: 通知类型::成功,
                    标题: "初始生灵已加入".into(),
                    详情: "已选择你的第一只生灵伙伴".into(),
                });
            }
            网络事件::初始生灵选择失败(原因) => {
                初始生灵弹窗数据.选择中 = false;
                初始生灵弹窗数据.错误消息 = Some(原因);
            }
            其他事件 => {
                log::debug!("未处理的网络事件: {:?}", 其他事件);
            }
        }
    }
}

// ═══════════════════════════════════════════
// 单元测试：第二轮验收 D 项回归（属于当前PVE 防御性匹配不变量）
// ═══════════════════════════════════════════

#[cfg(test)]
mod tests {
    use super::*;

    /// on_exit_战斗中 重置后，PVE状态.战斗id 与 战斗中数据.战斗id 均为 None：
    /// 任何迟到的结束推送（战斗id 为 Some(x)）都必须被忽略，不得污染新挑战。
    #[test]
    fn 结束推送_重置后两者为None则忽略迟到推送() {
        // 模拟 on_exit_战斗中 重置后的状态
        let 状态战斗id: Option<u64> = None;
        let 战斗数据战斗id: Option<u64> = None;
        // 旧战斗 9001 的迟到推送
        assert!(!结束推送属于当前PVE(状态战斗id, 战斗数据战斗id, 9001));
        // 任意战斗 id 均不匹配
        assert!(!结束推送属于当前PVE(状态战斗id, 战斗数据战斗id, 1));
        assert!(!结束推送属于当前PVE(状态战斗id, 战斗数据战斗id, u64::MAX));
    }

    /// 结束视图展示期间 `战斗中数据.战斗id` 保留：`PVE战斗结束` 处理时清掉 `PVE状态.战斗id`，
    /// 但 战斗中数据.战斗id 不清——迟到的重复结束推送（服务端重复推送/重连竞态）仍可经
    /// 战斗中数据 匹配并幂等覆盖，不被当作「非当前 PVE」忽略。
    #[test]
    fn 结束推送_结束视图期间战斗中id仍可匹配迟到推送() {
        let 状态战斗id: Option<u64> = None; // PVE战斗结束 处理时已清
        let 战斗数据战斗id: Option<u64> = Some(9001); // 应用战斗结束 保留
        assert!(结束推送属于当前PVE(状态战斗id, 战斗数据战斗id, 9001));
        assert!(!结束推送属于当前PVE(状态战斗id, 战斗数据战斗id, 9002), "不同战斗 id 不误匹配");
    }

    /// 正常进行中：PVE状态.战斗id 匹配当前结束推送 → 处理。
    #[test]
    fn 结束推送_当前战斗id匹配() {
        assert!(结束推送属于当前PVE(Some(9001), Some(9001), 9001));
        assert!(!结束推送属于当前PVE(Some(9001), Some(9001), 9002));
    }

    // ── T9-7: 回合结算属于当前PVE（重连恢复对局经 `有进行中对局` 匹配写入 战斗中数据） ──

    #[test]
    fn 回合结算_正常进行中匹配() {
        // ① PVE状态.战斗id 一致
        assert!(回合结算属于当前PVE(Some(9001), false, Some(9001), None, 9001));
        // ③ 战斗中数据已跟踪
        assert!(回合结算属于当前PVE(None, false, Some(9001), None, 9001));
    }

    #[test]
    fn 回合结算_请求中匹配回合0快照() {
        // ② 挑战刚发起、发起响应未到（回合0快照先到）：请求中且未知战斗id → 任意结算快照均接受
        // （客户端尚未拿到 `PVE状态.战斗id`，无法按 id 匹配，只能按「请求在途」接受回合0快照）
        assert!(回合结算属于当前PVE(None, true, None, None, 9001));
        // 请求中但已持有已知战斗id 且不匹配 → 拒绝（旧战斗迟到推送不污染）
        assert!(!回合结算属于当前PVE(Some(1001), true, None, None, 9002));
    }

    #[test]
    fn 回合结算_重连对局匹配() {
        // ④ T9-7：断线重连后 `会话数据.有进行中对局` 与结算一致 → 快照写入 战斗中数据
        assert!(回合结算属于当前PVE(None, false, None, Some(9001), 9001));
        // 不同战斗 id 不误匹配
        assert!(!回合结算属于当前PVE(None, false, None, Some(9001), 9002));
        // 重连对局匹配优先于其他条件
        assert!(回合结算属于当前PVE(Some(1001), false, Some(1001), Some(9001), 9001));
    }

    #[test]
    fn 回合结算_完全无关不匹配() {
        // 无任何上下文匹配 → 丢弃（旧战斗/迟到推送不污染）
        assert!(!回合结算属于当前PVE(None, false, None, None, 9001));
        assert!(!回合结算属于当前PVE(Some(1001), false, None, None, 9001));
    }

    // ── P0 回归：提交出招成功响应不得覆盖已到达的回合结算复位（出招等待 死锁） ──

    /// PVE 时序：点击出招(版本=V) → 服务端先推回合结算(版本=V+1) → 后发成功响应。
    /// 版本已推进（结算已应用、出招等待已被复位）→ 不置等待，按钮保持可用。
    #[test]
    fn 提交出招_结算已到达则不置等待() {
        // 回合1结算已应用：版本 1 → 2
        assert!(!提交出招成功是否置等待(Some(1), 2));
        // 多回合推进后响应才到（迟到响应）
        assert!(!提交出招成功是否置等待(Some(1), 3));
    }

    /// PVP 时序（响应先于结算到达，等待对方出招）：版本未推进 → 置等待。
    #[test]
    fn 提交出招_结算未到达则置等待() {
        assert!(提交出招成功是否置等待(Some(2), 2));
    }

    /// 防御：出招时版本缺失（异常路径）→ 不置等待（宁可按钮可用，不可死锁）。
    #[test]
    fn 提交出招_版本缺失不置等待() {
        assert!(!提交出招成功是否置等待(None, 2));
    }
}
