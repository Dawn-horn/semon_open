// 检查生灵模板完整性
use semon::server::creature_db::生灵数据缓存;
use std::collections::HashSet;

fn main() {
    // 加载生灵数据缓存
    let 缓存 = 生灵数据缓存::加载("data/生灵.db").expect("加载生灵数据库失败");

    println!("=== 生灵模板完整性检查 ===\n");

    let 总模板数 = 缓存.模板表.len();
    println!("总模板数: {}", 总模板数);

    let mut 完整模板 = Vec::new();
    let mut 不完整模板 = Vec::new();
    let mut 技巧id集合 = HashSet::new();

    // 收集所有技巧ID
    for (id, _) in &缓存.技巧表 {
        技巧id集合.insert(*id);
    }

    println!("技巧总数: {}\n", 技巧id集合.len());

    // 检查每个模板
    for ((编号, 阶段, 形态), 模板) in &缓存.模板表 {
        let mut 问题列表: Vec<String> = Vec::new();

        // 检查名称
        if 模板.名称.is_empty() {
            问题列表.push("名称为空".to_string());
        }

        // 检查群类值范围（假设合理范围是 0-255）
        let 群类值 = [
            模板.群类_物理,
            模板.群类_能量,
            模板.群类_物甲,
            模板.群类_能抗,
            模板.群类_敏捷,
            模板.群类_生存,
        ];
        for (i, &值) in 群类值.iter().enumerate() {
            if 值 > 255 {
                问题列表.push(format!("群类值{}超出范围: {}", i, 值));
            }
        }

        // 检查技巧列表中的技巧是否存在
        let mut 无效技巧 = Vec::new();
        for 条目 in &模板.技巧列表 {
            if !技巧id集合.contains(&条目.技巧id) {
                无效技巧.push(条目.技巧id);
            }
        }
        if !无效技巧.is_empty() {
            问题列表.push(format!("引用不存在的技巧: {:?}", 无效技巧));
        }

        // 检查常用技巧是否存在
        let mut 无效常用技巧 = Vec::new();
        for &技巧id in &模板.常用技巧 {
            if !技巧id集合.contains(&技巧id) {
                无效常用技巧.push(技巧id);
            }
        }
        if !无效常用技巧.is_empty() {
            问题列表.push(format!("引用不存在的常用技巧: {:?}", 无效常用技巧));
        }

        // 检查常用技巧数量（最多4个）
        if 模板.常用技巧.len() > 4 {
            问题列表.push(format!("常用技巧数量超过4个: {}", 模板.常用技巧.len()));
        }

        if 问题列表.is_empty() {
            完整模板.push((编号, 阶段, 形态, 模板.名称.clone()));
        } else {
            不完整模板.push((编号, 阶段, 形态, 模板.名称.clone(), 问题列表));
        }
    }

    println!("=== 完整模板 ({} 个) ===", 完整模板.len());
    for (编号, 阶段, 形态, 名称) in &完整模板 {
        println!("  [{}] {} - {:?} - {}", 编号, 名称, 阶段, 形态);
    }

    println!("\n=== 不完整模板 ({} 个) ===", 不完整模板.len());
    for (编号, 阶段, 形态, 名称, 问题列表) in &不完整模板 {
        println!("  [{}] {} - {:?} - {}", 编号, 名称, 阶段, 形态);
        for 问题 in 问题列表 {
            println!("    - {}", 问题);
        }
    }

    println!("\n=== 统计 ===");
    println!("总模板数: {}", 总模板数);
    println!("完整模板数: {}", 完整模板.len());
    println!("不完整模板数: {}", 不完整模板.len());
    println!(
        "完整率: {:.2}%",
        完整模板.len() as f32 / 总模板数 as f32 * 100.0
    );

    // 按编号统计完整度
    println!("\n=== 按编号统计 ===");
    let mut 编号集合 = HashSet::new();
    for ((编号, _, _), _) in &缓存.模板表 {
        编号集合.insert(*编号);
    }

    for 编号 in 编号集合.iter() {
        let 模板列表: Vec<_> = 缓存
            .模板表
            .iter()
            .filter(|((n, _, _), _)| n == 编号)
            .collect();

        let 完整数 = 模板列表
            .iter()
            .filter(|(_, 模板)| {
                !模板.名称.is_empty()
                    && 模板.技巧列表.iter().all(|e| 技巧id集合.contains(&e.技巧id))
            })
            .count();

        if 完整数 < 模板列表.len() {
            println!("  编号 {}: {}/{} 完整", 编号, 完整数, 模板列表.len());
        }
    }
}
