use log::{info, error};
use tokio::time;

#[cfg(feature = "server")]
use semon::server::{服务器核心, 服务器配置};

#[cfg(any(feature = "server", feature = "client"))]
use semon::common::config::加载配置;

#[cfg(feature = "client")]
use semon::client::ui::启动新ui;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 初始化日志系统
    env_logger::init();
    
    info!("Semon 应用程序启动");
    info!("版本: {}", env!("CARGO_PKG_VERSION"));
    
    // 根据编译特性决定运行模式
    #[cfg(all(feature = "server", not(feature = "client")))]
    {
        info!("以服务器模式运行");
        run_server().await?;
    }
    
    #[cfg(all(feature = "client", not(feature = "server")))]
    {
        info!("以客户端模式运行");
        run_client().await?;
    }
    
    #[cfg(all(feature = "server", feature = "client"))]
    {
        info!("以混合模式运行 (服务器 + 客户端)");
        run_hybrid().await?;
    }
    
    #[cfg(not(any(feature = "server", feature = "client")))]
    {
        info!("未指定运行模式，显示帮助信息");
        show_help();
    }
    
    Ok(())
}

#[cfg(feature = "server")]
// ★ `P-7` 补件（`t292`）· 本行 `dead_code` 豁免的三件：
//   ① 归属人 = `N7`（`T-31` 清理单，**待派**；★ 在册 = `docs/audit/10-安全与技术债收口总纲.md` 的**待建单队列**行，
//      `inScope` 含 `core.rs` ⇒ 排在 `core.rs` 串行链之后）
//   ② 到期里程碑 = `N7` 落地时；判据 = 混合特性集（`server` ＋ `client`）下本函数亦被调用，
//      或它与孪生入口 `run_client` 一并收敛为单一启动入口
//   ③ 为何不能立即删：本仓 `default = ["server","client",…]` ⇒ 唯一调用点（`main` 的
//      `server ∧ ¬client` 臂）在该配置下不编译 ⇒ 本函数确无调用者；删属性会给**默认构建**
//      新增一条 `never used`，而**同况**的孪生入口 `run_client`（无豁免）已带同一条 ⇒
//      二者必须**同批收敛**，单删一处只会把隐式债变成噪声
#[allow(dead_code)]
async fn run_server() -> Result<(), Box<dyn std::error::Error>> {
    let 应用配置 = 加载配置();
    let 配置 = 服务器配置 {
        监听地址: 应用配置.网络.完整地址(),
        最大连接数: 应用配置.服务器.最大连接数,
        心跳间隔: time::Duration::from_secs(应用配置.服务器.心跳间隔秒数),
        连接超时: time::Duration::from_secs(应用配置.服务器.连接超时秒数),
        // ★ C-3 配置链第二段：`应用配置.tls → 服务器配置.tls → 接受传输`
        //（修复前 accept 站点自己写死默认值 ⇒ 配置文件里的 `[TLS] 启用` 拨不动）
        tls: 应用配置.tls.clone(),
    };
    
    let 数据库 = semon::server::db::数据库::打开("data/用户.db")?;
    let 服务器 = 服务器核心::新建(配置, 数据库);
    服务器.启动().await?;
    
    Ok(())
}

#[cfg(feature = "client")]
async fn run_client() -> Result<(), Box<dyn std::error::Error>> {
    info!("启动客户端 (Bevy + bevy_egui)...");

    let 应用配置 = 加载配置();
    let 配置 = 应用配置.客户端;

    启动新ui(&配置);

    Ok(())
}

#[cfg(all(feature = "server", feature = "client"))]
async fn run_hybrid() -> Result<(), Box<dyn std::error::Error>> {
    info!("混合模式：先启动服务器，再启动客户端");
    
    // 服务器配置
    let 应用配置 = 加载配置();
    let 配置 = 应用配置.服务器;
    let 服务器配置 = 服务器配置 {
        监听地址: 应用配置.网络.完整地址(),
        最大连接数: 配置.最大连接数,
        心跳间隔: time::Duration::from_secs(配置.心跳间隔秒数),
        连接超时: time::Duration::from_secs(配置.连接超时秒数),
        // ★ C-3 配置链第二段（同 `run_server`）
        tls: 应用配置.tls.clone(),
    };

    // ★ C-5：**单机 ＝ 同进程客户端 ↔ 服务端**。一对 `tokio::io::duplex()` 内存双工流：
    // 客户端侧注册进全局槽位，由客户端**唯一连接入口** `network::连接传输` 取走
    // ⇒ 本机客户端**根本不拨端口**（无端口占用、无防火墙弹窗、无需 TLS）。
    // 服务端侧交给 `服务器核心::启动内嵌`：与联机**共用同一条** `处理连接` 路径与
    // 同一套心跳运行时（游戏逻辑里没有 `if 单机` 分支 —— 这就是"单机其实只是进入了
    // 一个玩家的服务器"的物理落点）。
    let (客户端侧, 服务端侧) = tokio::io::duplex(256 * 1024);
    semon::common::network::注册内嵌端点(客户端侧)?;

    // 启动服务器任务
    let 服务器句柄 = tokio::spawn(async move {
        let 数据库 = match semon::server::db::数据库::打开("data/用户.db") {
            Ok(db) => db,
            Err(e) => {
                error!("数据库初始化失败: {}", e);
                return;
            }
        };
        let 服务器 = std::sync::Arc::new(服务器核心::新建(服务器配置, 数据库));

        // 内嵌：服务本机客户端（不经过任何监听端口）
        let 内嵌服务器 = 服务器.clone();
        let 内嵌任务 = tokio::spawn(async move {
            if let Err(e) = 内嵌服务器
                .启动内嵌(semon::common::network::传输流::内嵌(服务端侧))
                .await
            {
                error!("内嵌连接处理失败: {}", e);
            }
        });

        // 同时保留 TCP 监听（局域网加入）；绑定级策略（J-5）仍只允许回环明文
        if let Err(e) = 服务器.启动().await {
            error!("服务器运行失败: {}", e);
        }

        内嵌任务.abort();
    });
    
    // 等待服务器启动
    info!("等待服务器启动...");
    time::sleep(time::Duration::from_secs(2)).await;
    
    // 启动客户端（Bevy App::run() 会阻塞直到窗口关闭）
    info!("启动客户端 (Bevy)...");
    #[cfg(feature = "client")]
    {
        let 客户端配置 = 应用配置.客户端;
        启动新ui(&客户端配置);
    }
    
    // 客户端已关闭，终止服务器
    info!("客户端已退出，正在关闭服务器...");
    服务器句柄.abort();
    let _ = 服务器句柄.await;
    info!("服务器已关闭");
    
    Ok(())
}

#[cfg(not(any(feature = "server", feature = "client")))]
fn show_help() {
    println!("Semon 应用程序");
    println!("==============");
    println!("用法: ");
    println!("  cargo run --features server   - 以服务器模式运行");
    println!("  cargo run --features client   - 以客户端模式运行");
    println!("  cargo run --features server,client - 以混合模式运行");
    println!("\n示例:");
    println!("  # 运行服务器");
    println!("  cargo run --features server --no-default-features");
    println!("\n  # 运行客户端");
    println!("  cargo run --features client --no-default-features");
    println!("\n  # 运行混合模式");
    println!("  cargo run --features \"server client\" --no-default-features");
}