use bevy::asset::Assets;
use bevy::prelude::*;
use bevy::text::Font;
use tokio::sync::mpsc;

use crate::client::network_task::{GUI指令, 网络事件, 运行网络任务};
use crate::client::gui::登录状态;
use crate::client::audio::{SfxEvent, BgmEvent, 音频播放系统};
use crate::common::config::客户端节配置;

pub mod theme;
pub mod components;
pub mod resources;
pub mod pages;
pub mod widgets;

use resources::*;

/// Bevy State：驱动页面切换
#[derive(States, Debug, Clone, PartialEq, Eq, Hash, Default)]
pub enum UiPage {
    登录页,
    #[default]
    主页,
    个人中心,
    设置页,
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
        let (密码, _) = if let Some(_密文) = &最近账号.加密密码 {
            // Phase 5+ egui overlay 处理解密，此处先留空
            (String::new(), false)
        } else {
            (String::new(), false)
        };
        (邮箱, 密码, true)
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
        })
        .insert_resource(服务器配置 {
            地址: 服务器地址,
        })
        .insert_resource(设置数据 {
            自动连接: true,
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
        // ── 页面 System 注册 ──
        .add_systems(Startup, 初始化相机)
        .add_systems(OnEnter(UiPage::登录页), pages::on_enter_登录页)
        .add_systems(OnExit(UiPage::登录页), pages::on_exit_登录页)
        .add_systems(OnEnter(UiPage::主页), pages::on_enter_主页)
        .add_systems(OnExit(UiPage::主页), pages::on_exit_主页)
        .add_systems(Update, pages::主页_交互系统)
        // ── 扁平 Widget 系统（hover/press 配色、HP 条 fill 同步）──
        .add_systems(Update, widgets::button::按钮悬停系统)
        .add_systems(Update, widgets::hp_bar::Hp条更新系统)
        .add_systems(OnEnter(UiPage::个人中心), pages::on_enter_个人中心)
        .add_systems(OnExit(UiPage::个人中心), pages::on_exit_个人中心)
        .add_systems(Update, pages::个人中心_交互系统)
        .add_systems(OnEnter(UiPage::设置页), pages::on_enter_设置页)
        .add_systems(OnExit(UiPage::设置页), pages::on_exit_设置页)
        .add_systems(Update, pages::设置页_交互系统)
        // ── 网络桥接（PreUpdate，先于所有 UI System）──
        .add_systems(PreUpdate, 网络桥接系统)
        // ── 音频（fundsp 程序化合成）──
        .add_message::<SfxEvent>()
        .add_message::<BgmEvent>()
        .add_systems(Update, 音频播放系统.after(pages::主页_交互系统))
        .run();
}

/// ═══════════════════════════════════════════
/// 网络桥接 System（PreUpdate）
///
/// 消费 mpsc channel 中的 网络事件 → 写入 Resource。
/// Phase 1 处理 5 种核心事件，其余打印日志后丢弃。
/// ═══════════════════════════════════════════
/// ═══════════════════════════════════════════
/// Startup System：初始化 Camera2d
///
/// Bevy 内置 bevy_ui 渲染管线需要至少一个 Camera 将 UI 绘制到屏幕上。
/// 若不添加此 Camera，所有 UI 元素虽存在但永不渲染，并持续输出
/// WARN: "No camera found to render UI to"，最终导致窗口退出。
/// ═══════════════════════════════════════════
fn 初始化相机(mut commands: Commands) {
    commands.spawn(Camera2d);
}

fn 网络桥接系统(
    mut 会话数据: ResMut<会话数据>,
    mut 登录页面数据: ResMut<登录页面数据>,
    mut 网络通道: ResMut<网络通道>,
) {
    while let Ok(事件) = 网络通道.网络事件接收端.try_recv() {
        match 事件 {
            网络事件::登录成功 { 会话令牌, .. } => {
                会话数据.会话令牌 = Some(会话令牌);
                会话数据.登录状态 = 登录状态::已登录;
            }
            网络事件::用户信息已更新(信息) => {
                // 用户信息（昵称/注册时间/id）由服务器按需推送，写入会话数据供主页/个人中心展示
                会话数据.用户信息 = Some(信息);
            }
            网络事件::登录失败 { 原因 } => {
                登录页面数据.登录状态 = 登录状态::登录失败;
                登录页面数据.错误消息 = Some(原因);
            }
            网络事件::连接失败 { 原因 } => {
                登录页面数据.登录状态 = 登录状态::登录失败;
                登录页面数据.错误消息 = Some(原因);
            }
            网络事件::连接超时 => {
                登录页面数据.登录状态 = 登录状态::登录失败;
                登录页面数据.错误消息 = Some("连接超时".into());
            }
            网络事件::熔断已触发 { 剩余秒数 } => {
                会话数据.熔断冷却剩余 = Some(剩余秒数);
            }
            网络事件::已断开 => {
                会话数据.会话令牌 = None;
                会话数据.登录状态 = 登录状态::未登录;
                会话数据.用户信息 = None;
            }
            其他事件 => {
                log::debug!("Phase 1 未处理的网络事件: {:?}", 其他事件);
            }
        }
    }
}
