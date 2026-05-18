use log::{info, error};
use tokio::time;

#[cfg(feature = "server")]
use semon::server::{服务器核心, 服务器配置};

#[cfg(any(feature = "server", feature = "client"))]
use semon::common::config::加载配置;

#[cfg(feature = "client")]
use semon::client::客户端应用;

#[cfg(feature = "client")]
use semon::client::加载自定义字体;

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
#[allow(dead_code)]
async fn run_server() -> Result<(), Box<dyn std::error::Error>> {
    let 应用配置 = 加载配置();
    let 配置 = 服务器配置 {
        监听地址: 应用配置.网络.完整地址(),
        最大连接数: 应用配置.服务器.最大连接数,
        心跳间隔: time::Duration::from_secs(应用配置.服务器.心跳间隔秒数),
        连接超时: time::Duration::from_secs(应用配置.服务器.连接超时秒数),
    };
    
    let 数据库 = semon::server::db::数据库::打开("data/用户.db")?;
    let 服务器 = 服务器核心::新建(配置, 数据库);
    服务器.启动().await?;
    
    Ok(())
}

#[cfg(feature = "client")]
async fn run_client() -> Result<(), Box<dyn std::error::Error>> {
    info!("启动客户端图形界面...");

    let 应用配置 = 加载配置();
    let 客户端配置 = 应用配置.客户端;

    // 使用原生选项运行 eframe 应用
    let 选项 = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([800.0, 600.0])
            .with_min_inner_size([400.0, 300.0]),
        ..Default::default()
    };

    // 在创建应用时加载字体
    eframe::run_native(
        "Semon 客户端",
        选项,
        Box::new(|cc| {
            // 加载自定义字体
            加载自定义字体(&cc.egui_ctx);
            Ok(Box::new(客户端应用::新建(客户端配置)))
        }),
    )?;

    Ok(())
}

#[cfg(all(feature = "server", feature = "client"))]
async fn run_hybrid() -> Result<(), Box<dyn std::error::Error>> {
    info!("混合模式：先启动服务器，再启动客户端");
    
    // 服务器配置
    let 应用配置 = 加载配置();
    let 服务器配置 = 服务器配置 {
        监听地址: 应用配置.网络.完整地址(),
        最大连接数: 应用配置.服务器.最大连接数,
        心跳间隔: time::Duration::from_secs(应用配置.服务器.心跳间隔秒数),
        连接超时: time::Duration::from_secs(应用配置.服务器.连接超时秒数),
    };
    
    // 启动服务器任务
    let 服务器句柄 = tokio::spawn(async move {
        let 数据库 = match semon::server::db::数据库::打开("data/用户.db") {
            Ok(db) => db,
            Err(e) => {
                error!("数据库初始化失败: {}", e);
                return;
            }
        };
        let 服务器 = 服务器核心::新建(服务器配置, 数据库);
        if let Err(e) = 服务器.启动().await {
            error!("服务器运行失败: {}", e);
        }
    });
    
    // 等待服务器启动
    info!("等待服务器启动...");
    time::sleep(time::Duration::from_secs(2)).await;
    
    // 启动客户端
    info!("启动客户端...");
    if let Err(e) = run_client().await {
        error!("客户端运行失败: {}", e);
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