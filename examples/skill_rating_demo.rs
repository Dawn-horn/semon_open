//! 技巧评分与自动设计示例
//!
//! 运行：cargo run --example skill_rating_demo

use semon::common::types::{技巧, 技巧类型, 精准度, 属相, 作用, 效果引用};
use semon::server::skill_rating::{评估技巧, Spi配置, 技巧评级};
use semon::server::skill_designer::{自动设计, 设计约束};

fn main() {
    println!("═══════════════════════════════════════════════════════");
    println!("  SPI 技巧强度评分系统 - 示例");
    println!("═══════════════════════════════════════════════════════\n");

    let 配置 = Spi配置::default();

    // ── 1. 评估现有技巧 ──
    println!("【1】评估现有技巧\n");

    let 技巧列表 = vec![
        ("撞击", 技巧类型::攻法物理, Some(属相::普), 40, 精准度::数值(100), 10, vec![]),
        ("十万伏特", 技巧类型::攻法能量, Some(属相::雷), 90, 精准度::数值(100), 30, vec![]),
        ("近身战", 技巧类型::攻法物理, Some(属相::斗), 120, 精准度::数值(100), 35, vec![]),
        ("神速", 技巧类型::攻法物理, Some(属相::普), 80, 精准度::必中, 30, vec![
            效果引用 { 效果类型: "必中".to_string(), 参数: toml::Value::Table(Default::default()) },
            效果引用 { 效果类型: "突袭".to_string(), 参数: toml::Value::Table(Default::default()) },
        ]),
        ("剑舞", 技巧类型::妙窍, None, 0, 精准度::必中, 20, vec![
            效果引用 { 效果类型: "强化".to_string(), 参数: toml::Value::Table(
                [("目标".to_string(), toml::Value::String("自身".to_string())),
                 ("概率".to_string(), toml::Value::Float(1.0)),
                 ("能力列表".to_string(), toml::Value::Array(vec![toml::Value::String("物理".to_string())])),
                 ("等级列表".to_string(), toml::Value::Array(vec![toml::Value::Integer(2)]))]
                .into_iter().collect()
            )},
        ]),
    ];

    println!("{:<12} {:<6} {:>6} {:>6} {:>6} {:>6} {:>8} {:<4}", "名称", "类型", "攻击性", "EDO", "SPI", "UI", "STAB增益", "评级");
    println!("{}", "─".repeat(70));

    for (名称, 类型, 属相, 攻击性, 精准度, 怒气, 效果) in &技巧列表 {
        let 技巧 = 技巧 {
            id: 0, 名称: 名称.to_string(),
            类型: 类型.clone(), 属相: 属相.clone(),
            攻击性: *攻击性, 精准度: 精准度.clone(), 怒气消耗: *怒气,
            作用: 作用 { 效果列表: 效果.clone() },
        };
        let r = 评估技巧(&技巧, &配置);
        let stab = match r.stab适配性 {
            Some(v) => format!("{:+.1}", v),
            None => "—".to_string(),
        };
        let 类型简 = match 类型 {
            技巧类型::攻法物理 => "物理",
            技巧类型::攻法能量 => "能量",
            技巧类型::妙窍 => "妙窍",
        };
        println!("{:<12} {:<6} {:>6} {:>6.1} {:>6.1} {:>6.1} {:>8} {:<4}",
            名称, 类型简, 攻击性, r.edo, r.spi, r.ui, stab, r.评级.中文名());
    }

    // ── 2. 自动设计技巧 ──
    println!("\n\n【2】自动设计 B~A 级技巧（Top 10）\n");

    let 约束 = 设计约束 {
        目标评级范围: (技巧评级::B, 技巧评级::A),
        最大效果数: 1,
        输出数量: 10,
        起始id: 10000,
        ..Default::default()
    };

    let 结果 = 自动设计(&约束);

    println!("{:<8} {:<12} {:<6} {:>6} {:>6} {:>6} {:<4} {:<30}", "ID", "名称", "类型", "攻性", "SPI", "UI", "评级", "SQL");
    println!("{}", "─".repeat(90));

    for r in &结果 {
        let 类型简 = match r.技巧.类型 {
            技巧类型::攻法物理 => "物理",
            技巧类型::攻法能量 => "能量",
            技巧类型::妙窍 => "妙窍",
        };
        let sql短 = if r.sql.len() > 30 { format!("{}...", &r.sql[..27]) } else { r.sql.clone() };
        println!("{:<8} {:<12} {:<6} {:>6} {:>6.1} {:>6.1} {:<4} {:<30}",
            r.技巧.id, r.技巧.名称, 类型简, r.技巧.攻击性,
            r.spi.spi, r.spi.ui, r.评级中文名(), sql短);
    }

    // ── 3. 输出完整 SQL ──
    println!("\n\n【3】Top 3 技巧的完整 SQL\n");
    for r in 结果.iter().take(3) {
        println!("-- [{}] SPI={:.1} EDO={:.1} UI={:.1}", r.评级中文名(), r.spi.spi, r.spi.edo, r.spi.ui);
        if !r.spi.uv_明细.is_empty() {
            print!("-- UV明细: ");
            for (名, 值) in &r.spi.uv_明细 {
                print!("{}={:.1} ", 名, 值);
            }
            println!();
        }
        if let Some(stab) = r.spi.stab适配性 {
            println!("-- STAB适配性: {:+.1}", stab);
        }
        println!("{}", r.sql);
        println!();
    }
}
