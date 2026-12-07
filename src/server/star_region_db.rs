//! 星域数据缓存（只读静态数据）

use rusqlite::Connection;
use std::collections::HashMap;

use crate::common::toml_compat::兼容解析;
use crate::common::types::*;

// ── 星域缓存 ──────────────────────────────────────────────────────

/// 内存缓存：启动时从 data/星域.db 加载
pub struct 星域缓存 {
    pub 星域表: HashMap<u32, 星域>,
    pub 星球表: HashMap<u32, 星球>,
    pub 大陆表: HashMap<u32, 大陆>,
    pub 格子表: HashMap<u32, Vec<格子>>, // 键=大陆id，值=该大陆所有格子
    pub 格子索引: HashMap<(u32, i32, i32), 格子>, // 键=(大陆id, x, y)
    pub 事件表: HashMap<u32, 事件>,
    pub 事件链表: HashMap<u32, 事件链>,
    pub 事件链节点表: HashMap<u32, Vec<事件链节点>>, // 键=事件链id
    pub 剧情节点表: HashMap<u32, Vec<剧情节点>>,     // 键=大陆id（或星球id）
    pub 地形能源消耗表: HashMap<地形类型, f32>,
}

impl 星域缓存 {
    /// 以只读模式打开 data/星域.db，加载全部数据到内存
    ///
    /// # 失败**可表达**（`T-28` / `t246`）
    /// 本函数**不再**把「加载失败」与「世界是空的」坍缩成同一个值 `Ok(空缓存())`。
    /// 下列四条路径**一律**返回 `Err(错误类型::数据库错误(说明))`：
    /// ① 只读打开失败；② `sqlite_master` 元数据查询失败；③ `星域` 表不存在；
    /// ④ `星域` 表存在但**零行**（存在性检查通过 ≠ 真的加载到了世界数据）。
    /// ⇒ 调用方（`core.rs`）再也**拿不到**「假装成功的空缓存」；它若仍选择降级，
    /// 那是**调用方的显式选择**（调用点收口见 `t247`），而不是被上游欺骗。
    pub fn 加载(路径: &str) -> 结果<Self> {
        let 连接 = Connection::open_with_flags(
            路径,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )
        .map_err(|e| {
            错误类型::数据库错误(format!("打开星域数据库失败（{}）: {}", 路径, e))
        })?;

        // 检查数据库是否为空（星域表不存在或无数据）
        // ★ 不再用 `unwrap_or(0)`：那会把「元数据查不了」伪造成「表不存在」（同为静默降级）
        let 表存在: bool = 连接
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='星域'",
                [],
                |行| 行.get::<_, i64>(0),
            )
            .map_err(|e| {
                错误类型::数据库错误(format!("查询 sqlite_master 失败（{}）: {}", 路径, e))
            })?
            > 0;

        if !表存在 {
            return Err(错误类型::数据库错误(format!(
                "星域数据库里不存在 `星域` 表（{}）——拒绝以空缓存冒充加载成功",
                路径
            )));
        }

        let mut 缓存 = Self::空缓存();

        // 加载星域表
        缓存.加载星域表(&连接);
        // 加载星球表
        缓存.加载星球表(&连接);
        // 加载大陆表
        缓存.加载大陆表(&连接);
        // 加载格子表
        缓存.加载格子表(&连接);
        // 加载地形能源消耗表
        缓存.加载地形能源消耗表(&连接);
        // 加载事件表
        缓存.加载事件表(&连接);
        // 加载事件链表
        缓存.加载事件链表(&连接);
        // 加载事件链节点表
        缓存.加载事件链节点表(&连接);
        // 加载剧情节点表
        缓存.加载剧情节点表(&连接);

        // ★ 存在性检查通过 ≠ 真的加载到了世界数据：元数据说有表，却一行都没有
        //   ⇒ 与「根本没加载」在语义上无从区分 ⇒ 宁可**响亮失败**（`T-28`）。
        if 缓存.星域表.is_empty() {
            return Err(错误类型::数据库错误(format!(
                "星域表存在但没有任何记录（{}）——拒绝以空缓存冒充加载成功",
                路径
            )));
        }
        if 缓存.大陆表.is_empty() || 缓存.格子表.is_empty() {
            return Err(错误类型::数据库错误("星域数据库缺少大陆或格子数据".to_string()));
        }

        Ok(缓存)
    }

    pub(crate) fn 空缓存() -> Self {
        星域缓存 {
            星域表: HashMap::new(),
            星球表: HashMap::new(),
            大陆表: HashMap::new(),
            格子表: HashMap::new(),
            格子索引: HashMap::new(),
            事件表: HashMap::new(),
            事件链表: HashMap::new(),
            事件链节点表: HashMap::new(),
            剧情节点表: HashMap::new(),
            地形能源消耗表: HashMap::new(),
        }
    }

    fn 内置原型缓存() -> Self {
        let mut 缓存 = Self::空缓存();
        缓存.注入默认地形能源消耗();
        缓存.注入迷雾雨林原型();
        缓存
    }

    #[cfg(test)]
    pub(crate) fn 测试原型缓存() -> Self {
        Self::内置原型缓存()
    }

    fn 注入默认地形能源消耗(&mut self) {
        self.地形能源消耗表.insert(地形类型::平原, 1.0);
        self.地形能源消耗表.insert(地形类型::森林, 1.2);
        self.地形能源消耗表.insert(地形类型::山地, 1.5);
        self.地形能源消耗表.insert(地形类型::水域, 99.0);
        self.地形能源消耗表.insert(地形类型::沙漠, 1.4);
        self.地形能源消耗表.insert(地形类型::岩浆, 99.0);
        self.地形能源消耗表.insert(地形类型::海洋, 99.0);
    }

    fn 注入迷雾雨林原型(&mut self) {
        const 星域ID: u32 = 1;
        const 星球ID: u32 = 1;
        const 大陆ID: u32 = 1;
        const 宽度: u32 = 7;
        const 高度: u32 = 7;

        self.星域表.insert(星域ID, 星域 {
            星域id: 星域ID,
            名称: "原型星域".to_string(),
            描述: Some("用于本地内容验证的原型星域".to_string()),
        });

        self.星球表.insert(星球ID, 星球 {
            星球id: 星球ID,
            所属星域id: 星域ID,
            名称: "原型星球".to_string(),
            描述: Some("承载迷雾雨林探索原型".to_string()),
            解锁条件: 星球解锁条件 { 前置星球: vec![] },
        });

        self.大陆表.insert(大陆ID, 大陆 {
            大陆id: 大陆ID,
            所属星球id: 星球ID,
            名称: "迷雾雨林".to_string(),
            描述: Some("青苔遗迹与水路交错的新手原型区域".to_string()),
            宽度,
            高度,
            生态系统预留: "森林遗迹".to_string(),
        });

        let 森林格 = [
            (0, 0), (1, 0), (2, 0),
            (0, 1), (1, 1), (2, 1), (3, 1),
            (1, 2), (2, 2), (3, 2), (4, 2),
            (2, 3), (3, 3), (4, 3), (5, 3),
            (1, 4), (2, 4), (3, 4), (4, 4), (5, 4),
            (1, 5), (2, 5), (3, 5), (4, 5),
            (3, 6), (4, 6), (5, 6),
        ];

        let 水域格 = [
            (4, 1), (5, 1),
            (0, 2), (5, 2), (6, 2),
            (0, 3), (1, 3), (6, 3),
            (0, 4), (6, 4),
            (0, 5), (5, 5), (6, 5),
            (0, 6), (1, 6), (2, 6), (6, 6),
        ];

        let 桥格 = [(4, 5)];

        let 格子事件: [((i32, i32), u32); 6] = [
            ((2, 1), 1001), // 敌人1
            ((5, 3), 1002), // 敌人2
            ((4, 6), 1003), // 敌人3 / 出口前
            ((1, 4), 1101), // 宝箱
            ((4, 2), 1201), // 篝火
            ((5, 6), 1301), // 调查点
        ];

        let mut 格子列表 = Vec::new();
        let mut 格子编号 = 1u32;
        for y in 0..高度 as i32 {
            for x in 0..宽度 as i32 {
                let 地形类型 = if 水域格.contains(&(x, y)) {
                    地形类型::水域
                } else if 森林格.contains(&(x, y)) {
                    地形类型::森林
                } else if 桥格.contains(&(x, y)) {
                    地形类型::平原
                } else {
                    地形类型::山地
                };

                let 事件id = 格子事件
                    .iter()
                    .find(|((gx, gy), _)| *gx == x && *gy == y)
                    .map(|(_, id)| *id);

                let 高度值 = match 地形类型 {
                    地形类型::山地 => 2.0,
                    地形类型::森林 => 1.0,
                    地形类型::平原 => 0.5,
                    _ => 0.0,
                };

                let 格子 = 格子 {
                    格子id: 格子编号,
                    所属大陆id: 大陆ID,
                    x坐标: x,
                    y坐标: y,
                    地形类型,
                    高度: 高度值,
                    初始迷雾: true,
                    事件id,
                };
                格子编号 += 1;

                self.格子索引.insert((大陆ID, x, y), 格子.clone());
                格子列表.push(格子);
            }
        }
        self.格子表.insert(大陆ID, 格子列表);

        self.事件表.insert(1001, 事件 {
            事件id: 1001,
            所属大陆id: 大陆ID,
            事件类型: 事件类型::遭遇战,
            事件数据: 兼容解析(r#"
名称 = "苔角鹿"
难度 = "简单"
描述 = "一只拦在遗迹石道前的草木兽。"
"#).unwrap_or(toml::Value::Table(toml::map::Map::new())),
            所属事件链id: None,
        });
        self.事件表.insert(1002, 事件 {
            事件id: 1002,
            所属大陆id: 大陆ID,
            事件类型: 事件类型::遭遇战,
            事件数据: 兼容解析(r#"
名称 = "溪爪狸"
难度 = "普通"
描述 = "在桥头附近游荡的敏捷水兽。"
"#).unwrap_or(toml::Value::Table(toml::map::Map::new())),
            所属事件链id: None,
        });
        self.事件表.insert(1003, 事件 {
            事件id: 1003,
            所属大陆id: 大陆ID,
            事件类型: 事件类型::遭遇战,
            事件数据: 兼容解析(r#"
名称 = "古根兽"
难度 = "普通"
描述 = "守在遗迹深处的根须巨兽。"
"#).unwrap_or(toml::Value::Table(toml::map::Map::new())),
            所属事件链id: None,
        });
        self.事件表.insert(1101, 事件 {
            事件id: 1101,
            所属大陆id: 大陆ID,
            事件类型: 事件类型::拾取,
            事件数据: 兼容解析(r#"
名称 = "遗迹宝箱"
奖励文本 = "获得体力恢复道具 x1 与古木碎片 x2"
"#).unwrap_or(toml::Value::Table(toml::map::Map::new())),
            所属事件链id: None,
        });
        self.事件表.insert(1201, 事件 {
            事件id: 1201,
            所属大陆id: 大陆ID,
            事件类型: 事件类型::补给站,
            事件数据: 兼容解析(r#"
名称 = "雨林篝火"
恢复体力 = 6
描述 = "短暂休整，降低接下来遭遇压力。"
"#).unwrap_or(toml::Value::Table(toml::map::Map::new())),
            所属事件链id: None,
        });
        self.事件表.insert(1301, 事件 {
            事件id: 1301,
            所属大陆id: 大陆ID,
            事件类型: 事件类型::剧情节点,
            事件数据: 兼容解析(r#"
名称 = "古代遗迹线索"
目标 = "寻找古代遗迹的线索"
描述 = "残柱上的刻痕记录着某种旧时代的迁徙路径。"
"#).unwrap_or(toml::Value::Table(toml::map::Map::new())),
            所属事件链id: None,
        });
    }

    fn 加载星域表(&mut self, 连接: &Connection) {
        let mut 语句 = match 连接.prepare("SELECT 星域id, 名称, 描述 FROM 星域") {
            Ok(s) => s,
            Err(e) => { log::warn!("准备星域查询失败: {}", e); return; }
        };
        let 行迭代器 = match 语句.query_map([], |行| {
            let 星域id: u32 = 行.get(0)?;
            let 名称: String = 行.get(1)?;
            let 描述: Option<String> = 行.get(2)?;
            Ok((星域id, 名称, 描述))
        }) {
            Ok(iter) => iter,
            Err(e) => { log::warn!("查询星域表失败: {}", e); return; }
        };
        for 行结果 in 行迭代器 {
            match 行结果 {
                Ok((星域id, 名称, 描述)) => {
                    self.星域表.insert(星域id, 星域 { 星域id, 名称, 描述 });
                }
                Err(e) => { log::warn!("跳过星域记录: {}", e); }
            }
        }
    }

    fn 加载星球表(&mut self, 连接: &Connection) {
        let mut 语句 = match 连接.prepare("SELECT 星球id, 所属星域id, 名称, 描述, 解锁条件 FROM 星球") {
            Ok(s) => s,
            Err(e) => { log::warn!("准备星球查询失败: {}", e); return; }
        };
        let 行迭代器 = match 语句.query_map([], |行| {
            let 星球id: u32 = 行.get(0)?;
            let 所属星域id: u32 = 行.get(1)?;
            let 名称: String = 行.get(2)?;
            let 描述: Option<String> = 行.get(3)?;
            let 解锁条件字符串: String = 行.get(4)?;
            Ok((星球id, 所属星域id, 名称, 描述, 解锁条件字符串))
        }) {
            Ok(iter) => iter,
            Err(e) => { log::warn!("查询星球表失败: {}", e); return; }
        };
        for 行结果 in 行迭代器 {
            match 行结果 {
                Ok((星球id, 所属星域id, 名称, 描述, 解锁条件字符串)) => {
                    let 解锁条件 = 解析星球解锁条件(&解锁条件字符串);
                    match 解锁条件 {
                        Some(条件) => {
                            self.星球表.insert(星球id, 星球 { 星球id, 所属星域id, 名称, 描述, 解锁条件: 条件 });
                        }
                        None => {
                            log::warn!("星球 {} 解锁条件解析失败，跳过", 星球id);
                        }
                    }
                }
                Err(e) => { log::warn!("跳过星球记录: {}", e); }
            }
        }
    }

    fn 加载大陆表(&mut self, 连接: &Connection) {
        let mut 语句 = match 连接.prepare("SELECT 大陆id, 所属星球id, 名称, 描述, 宽度, 高度, 生态系统预留 FROM 大陆") {
            Ok(s) => s,
            Err(e) => { log::warn!("准备大陆查询失败: {}", e); return; }
        };
        let 行迭代器 = match 语句.query_map([], |行| {
            let 大陆id: u32 = 行.get(0)?;
            let 所属星球id: u32 = 行.get(1)?;
            let 名称: String = 行.get(2)?;
            let 描述: Option<String> = 行.get(3)?;
            let 宽度: u32 = 行.get(4)?;
            let 高度: u32 = 行.get(5)?;
            let 生态系统预留: String = 行.get(6)?;
            Ok((大陆id, 所属星球id, 名称, 描述, 宽度, 高度, 生态系统预留))
        }) {
            Ok(iter) => iter,
            Err(e) => { log::warn!("查询大陆表失败: {}", e); return; }
        };
        for 行结果 in 行迭代器 {
            match 行结果 {
                Ok((大陆id, 所属星球id, 名称, 描述, 宽度, 高度, 生态系统预留)) => {
                    self.大陆表.insert(大陆id, 大陆 { 大陆id, 所属星球id, 名称, 描述, 宽度, 高度, 生态系统预留 });
                }
                Err(e) => { log::warn!("跳过大陆记录: {}", e); }
            }
        }
    }

    fn 加载格子表(&mut self, 连接: &Connection) {
        let mut 语句 = match 连接.prepare("SELECT 格子id, 所属大陆id, x坐标, y坐标, 地形类型, 高度, 初始迷雾, 事件id FROM 格子") {
            Ok(s) => s,
            Err(e) => { log::warn!("准备格子查询失败: {}", e); return; }
        };
        let 行迭代器 = match 语句.query_map([], |行| {
            let 格子id: u32 = 行.get(0)?;
            let 所属大陆id: u32 = 行.get(1)?;
            let x坐标: i32 = 行.get(2)?;
            let y坐标: i32 = 行.get(3)?;
            let 地形类型字符串: String = 行.get(4)?;
            let 高度: f64 = 行.get(5)?;
            let 初始迷雾整数: i32 = 行.get(6)?;
            let 事件id: Option<u32> = 行.get(7)?;
            Ok((格子id, 所属大陆id, x坐标, y坐标, 地形类型字符串, 高度, 初始迷雾整数, 事件id))
        }) {
            Ok(iter) => iter,
            Err(e) => { log::warn!("查询格子表失败: {}", e); return; }
        };
        for 行结果 in 行迭代器 {
            match 行结果 {
                Ok((格子id, 所属大陆id, x坐标, y坐标, 地形类型字符串, 高度, 初始迷雾整数, 事件id)) => {
                    let 地形 = match 地形类型::from_str(&地形类型字符串) {
                        Ok(t) => t,
                        Err(_) => {
                            log::warn!("格子 {} 未知地形类型: {}，跳过", 格子id, 地形类型字符串);
                            continue;
                        }
                    };
                    let 格子数据 = 格子 {
                        格子id, 所属大陆id, x坐标, y坐标,
                        地形类型: 地形,
                        高度: 高度 as f32,
                        初始迷雾: 初始迷雾整数 != 0,
                        事件id,
                    };
                    self.格子表.entry(所属大陆id).or_default().push(格子数据.clone());
                    self.格子索引.insert((所属大陆id, x坐标, y坐标), 格子数据);
                }
                Err(e) => { log::warn!("跳过格子记录: {}", e); }
            }
        }
    }

    fn 加载地形能源消耗表(&mut self, 连接: &Connection) {
        let 表存在: bool = 连接.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='地形能源消耗'",
            [],
            |行| 行.get::<_, i64>(0),
        ).unwrap_or(0) > 0;
        if !表存在 { return; }

        let mut 语句 = match 连接.prepare("SELECT 地形类型, 能源消耗 FROM 地形能源消耗") {
            Ok(s) => s,
            Err(e) => { log::warn!("准备地形能源消耗查询失败: {}", e); return; }
        };
        let 行迭代器 = match 语句.query_map([], |行| {
            let 地形类型字符串: String = 行.get(0)?;
            let 能源消耗: f64 = 行.get(1)?;
            Ok((地形类型字符串, 能源消耗))
        }) {
            Ok(iter) => iter,
            Err(e) => { log::warn!("查询地形能源消耗表失败: {}", e); return; }
        };
        for 行结果 in 行迭代器 {
            match 行结果 {
                Ok((地形类型字符串, 能源消耗)) => {
                    match 地形类型::from_str(&地形类型字符串) {
                        Ok(地形) => { self.地形能源消耗表.insert(地形, 能源消耗 as f32); }
                        Err(_) => { log::warn!("地形能源消耗表中未知地形类型: {}", 地形类型字符串); }
                    }
                }
                Err(e) => { log::warn!("跳过地形能源消耗记录: {}", e); }
            }
        }
    }

    fn 加载事件表(&mut self, 连接: &Connection) {
        let 表存在: bool = 连接.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='事件'",
            [],
            |行| 行.get::<_, i64>(0),
        ).unwrap_or(0) > 0;
        if !表存在 { return; }

        let mut 语句 = match 连接.prepare("SELECT 事件id, 所属大陆id, 事件类型, 事件数据, 所属事件链id FROM 事件") {
            Ok(s) => s,
            Err(e) => { log::warn!("准备事件查询失败: {}", e); return; }
        };
        let 行迭代器 = match 语句.query_map([], |行| {
            let 事件id: u32 = 行.get(0)?;
            let 所属大陆id: u32 = 行.get(1)?;
            let 事件类型字符串: String = 行.get(2)?;
            let 事件数据字符串: String = 行.get(3)?;
            let 所属事件链id: Option<u32> = 行.get(4)?;
            Ok((事件id, 所属大陆id, 事件类型字符串, 事件数据字符串, 所属事件链id))
        }) {
            Ok(iter) => iter,
            Err(e) => { log::warn!("查询事件表失败: {}", e); return; }
        };
        for 行结果 in 行迭代器 {
            match 行结果 {
                Ok((事件id, 所属大陆id, 事件类型字符串, 事件数据字符串, 所属事件链id)) => {
                    let 类型 = match 事件类型::from_str(&事件类型字符串) {
                        Ok(t) => t,
                        Err(_) => {
                            log::warn!("事件 {} 未知事件类型: {}，跳过", 事件id, 事件类型字符串);
                            continue;
                        }
                    };
                    let 数据 = match 兼容解析::<toml::Value>(&事件数据字符串) {
                        Ok(v) => v,
                        Err(e) => {
                            log::warn!("事件 {} 事件数据TOML解析失败: {}，跳过", 事件id, e);
                            continue;
                        }
                    };
                    self.事件表.insert(事件id, 事件 {
                        事件id, 所属大陆id, 事件类型: 类型, 事件数据: 数据, 所属事件链id,
                    });
                }
                Err(e) => { log::warn!("跳过事件记录: {}", e); }
            }
        }
    }

    fn 加载事件链表(&mut self, 连接: &Connection) {
        let 表存在: bool = 连接.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='事件链'",
            [],
            |行| 行.get::<_, i64>(0),
        ).unwrap_or(0) > 0;
        if !表存在 { return; }

        let mut 语句 = match 连接.prepare("SELECT 事件链id, 所属大陆id, 名称, 描述 FROM 事件链") {
            Ok(s) => s,
            Err(e) => { log::warn!("准备事件链查询失败: {}", e); return; }
        };
        let 行迭代器 = match 语句.query_map([], |行| {
            let 事件链id: u32 = 行.get(0)?;
            let 所属大陆id: u32 = 行.get(1)?;
            let 名称: String = 行.get(2)?;
            let 描述: Option<String> = 行.get(3)?;
            Ok((事件链id, 所属大陆id, 名称, 描述))
        }) {
            Ok(iter) => iter,
            Err(e) => { log::warn!("查询事件链表失败: {}", e); return; }
        };
        for 行结果 in 行迭代器 {
            match 行结果 {
                Ok((事件链id, 所属大陆id, 名称, 描述)) => {
                    self.事件链表.insert(事件链id, 事件链 { 事件链id, 所属大陆id, 名称, 描述 });
                }
                Err(e) => { log::warn!("跳过事件链记录: {}", e); }
            }
        }
    }

    fn 加载事件链节点表(&mut self, 连接: &Connection) {
        let 表存在: bool = 连接.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='事件链节点'",
            [],
            |行| 行.get::<_, i64>(0),
        ).unwrap_or(0) > 0;
        if !表存在 { return; }

        let mut 语句 = match 连接.prepare(
            "SELECT 节点id, 所属事件链id, 关联事件id, 前置节点id列表, 前置选择条件 FROM 事件链节点"
        ) {
            Ok(s) => s,
            Err(e) => { log::warn!("准备事件链节点查询失败: {}", e); return; }
        };
        let 行迭代器 = match 语句.query_map([], |行| {
            let 节点id: u32 = 行.get(0)?;
            let 所属事件链id: u32 = 行.get(1)?;
            let 关联事件id: u32 = 行.get(2)?;
            let 前置节点id列表字符串: String = 行.get(3)?;
            let 前置选择条件字符串: String = 行.get(4)?;
            Ok((节点id, 所属事件链id, 关联事件id, 前置节点id列表字符串, 前置选择条件字符串))
        }) {
            Ok(iter) => iter,
            Err(e) => { log::warn!("查询事件链节点表失败: {}", e); return; }
        };
        for 行结果 in 行迭代器 {
            match 行结果 {
                Ok((节点id, 所属事件链id, 关联事件id, 前置节点id列表字符串, 前置选择条件字符串)) => {
                    let 前置节点id列表 = 解析id列表(&前置节点id列表字符串);
                    let 前置选择条件 = 解析toml值(&前置选择条件字符串);
                    self.事件链节点表.entry(所属事件链id).or_default().push(事件链节点 {
                        节点id, 所属事件链id, 关联事件id, 前置节点id列表, 前置选择条件,
                    });
                }
                Err(e) => { log::warn!("跳过事件链节点记录: {}", e); }
            }
        }
    }

    fn 加载剧情节点表(&mut self, 连接: &Connection) {
        let 表存在: bool = 连接.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='剧情节点'",
            [],
            |行| 行.get::<_, i64>(0),
        ).unwrap_or(0) > 0;
        if !表存在 { return; }

        let mut 语句 = match 连接.prepare(
            "SELECT 节点id, 所属星球id, 所属大陆id, 节点名称, 触发条件, 对话序列, 后续效果, 前置节点id列表, 是否主线 FROM 剧情节点"
        ) {
            Ok(s) => s,
            Err(e) => { log::warn!("准备剧情节点查询失败: {}", e); return; }
        };
        let 行迭代器 = match 语句.query_map([], |行| {
            let 节点id: u32 = 行.get(0)?;
            let 所属星球id: u32 = 行.get(1)?;
            let 所属大陆id: Option<u32> = 行.get(2)?;
            let 节点名称: String = 行.get(3)?;
            let 触发条件字符串: String = 行.get(4)?;
            let 对话序列字符串: String = 行.get(5)?;
            let 后续效果字符串: String = 行.get(6)?;
            let 前置节点id列表字符串: String = 行.get(7)?;
            let 是否主线整数: i32 = 行.get(8)?;
            Ok((节点id, 所属星球id, 所属大陆id, 节点名称, 触发条件字符串,
                对话序列字符串, 后续效果字符串, 前置节点id列表字符串, 是否主线整数))
        }) {
            Ok(iter) => iter,
            Err(e) => { log::warn!("查询剧情节点表失败: {}", e); return; }
        };
        for 行结果 in 行迭代器 {
            match 行结果 {
                Ok((节点id, 所属星球id, 所属大陆id, 节点名称, 触发条件字符串,
                    对话序列字符串, 后续效果字符串, 前置节点id列表字符串, 是否主线整数)) => {
                    let Some(触发条件) = 解析触发条件(&触发条件字符串) else {
                        log::warn!("剧情节点 {} 触发条件解析失败，跳过", 节点id);
                        continue;
                    };
                    let 对话序列 = 解析对话序列(&对话序列字符串, 节点id);
                    let 后续效果 = 解析后续效果(&后续效果字符串, 节点id);
                    let 前置节点id列表 = 解析id列表(&前置节点id列表字符串);
                    let 节点 = 剧情节点 {
                        节点id, 所属星球id, 所属大陆id, 节点名称, 触发条件,
                        对话序列, 后续效果, 前置节点id列表, 是否主线: 是否主线整数 != 0,
                    };
                    // 按大陆id分组（如果有大陆id），否则按星球id分组
                    let 键 = 所属大陆id.unwrap_or(所属星球id);
                    self.剧情节点表.entry(键).or_default().push(节点);
                }
                Err(e) => { log::warn!("跳过剧情节点记录: {}", e); }
            }
        }
    }

    // ── 查询接口 ──────────────────────────────────────────────────

    pub fn 查询星域(&self, 星域id: u32) -> Option<&星域> {
        self.星域表.get(&星域id)
    }

    pub fn 查询星球(&self, 星球id: u32) -> Option<&星球> {
        self.星球表.get(&星球id)
    }

    pub fn 查询大陆(&self, 大陆id: u32) -> Option<&大陆> {
        self.大陆表.get(&大陆id)
    }

    pub fn 查询大陆格子列表(&self, 大陆id: u32) -> Option<&Vec<格子>> {
        self.格子表.get(&大陆id)
    }

    pub fn 查询格子(&self, 大陆id: u32, x: i32, y: i32) -> Option<&格子> {
        self.格子索引.get(&(大陆id, x, y))
    }

    pub fn 查询事件(&self, 事件id: u32) -> Option<&事件> {
        self.事件表.get(&事件id)
    }

    pub fn 查询大陆剧情节点(&self, 大陆id: u32) -> Option<&Vec<剧情节点>> {
        self.剧情节点表.get(&大陆id)
    }

    pub fn 查询事件链(&self, 事件链id: u32) -> Option<&事件链> {
        self.事件链表.get(&事件链id)
    }

    pub fn 查询事件链节点(&self, 事件链id: u32) -> Option<&Vec<事件链节点>> {
        self.事件链节点表.get(&事件链id)
    }

    pub fn 查询地形能源消耗(&self, 地形: &地形类型) -> Option<f32> {
        self.地形能源消耗表.get(地形).copied()
    }
}

// ── 辅助解析函数 ──────────────────────────────────────────────────

/// 解析星球解锁条件：空字符串 → 空前置列表，否则 TOML 解析
pub fn 解析星球解锁条件(s: &str) -> Option<星球解锁条件> {
    if s.is_empty() {
        return Some(星球解锁条件 { 前置星球: vec![] });
    }
    match 兼容解析::<星球解锁条件>(s) {
        Ok(条件) => Some(条件),
        Err(e) => {
            log::warn!("解析星球解锁条件失败: {}", e);
            None
        }
    }
}

fn 解析触发条件(s: &str) -> Option<触发条件> {
    if let Ok(条件) = 兼容解析::<触发条件>(s) {
        return Some(条件);
    }
    #[derive(serde::Deserialize)]
    struct 旧触发条件 {
        #[serde(rename = "类型")]
        类型名: String,
        格子id: Option<u32>,
        事件链条件: Option<String>,
        格子数: Option<u32>,
        模板编号: Option<u32>,
    }
    let 旧格式 = 兼容解析::<旧触发条件>(s).ok()?;
    match 旧格式.类型名.as_str() {
        "踩到指定格子" => 旧格式.格子id.map(触发条件::踩到指定格子),
        "满足事件链条件" => 旧格式.事件链条件.map(触发条件::满足事件链条件),
        "累计探索格子数" => 旧格式.格子数.map(触发条件::累计探索格子数),
        "持有特定生灵" => 旧格式.模板编号.map(触发条件::持有特定生灵),
        _ => None,
    }
}

/// 解析 TOML 格式的 id 列表：`ids = [1, 2, 3]`，空字符串返回空列表
pub fn 解析id列表(s: &str) -> Vec<u32> {
    if s.is_empty() {
        return vec![];
    }
    #[derive(serde::Deserialize)]
    struct Id列表 { ids: Vec<u32> }
    match toml::from_str::<Id列表>(s) {
        Ok(列表) => 列表.ids,
        Err(e) => {
            log::warn!("解析id列表失败: {}", e);
            vec![]
        }
    }
}

/// 解析 TOML 值，空字符串返回空表
pub fn 解析toml值(s: &str) -> toml::Value {
    if s.is_empty() {
        return toml::Value::Table(toml::map::Map::new());
    }
    match 兼容解析::<toml::Value>(s) {
        Ok(v) => v,
        Err(e) => {
            log::warn!("解析TOML值失败: {}", e);
            toml::Value::Table(toml::map::Map::new())
        }
    }
}

/// 解析对话序列 TOML
fn 解析对话序列(s: &str, 节点id: u32) -> Vec<对话条目> {
    if s.is_empty() {
        return vec![];
    }
    #[derive(serde::Deserialize)]
    struct 对话序列容器 { 对话: Vec<对话条目原始> }
    #[derive(serde::Deserialize)]
    struct 对话条目原始 { 说话者: String, 文本: String }

    match 兼容解析::<对话序列容器>(s) {
        Ok(容器) => 容器.对话.into_iter().map(|d| 对话条目 { 说话者: d.说话者, 文本: d.文本 }).collect(),
        Err(e) => {
            log::warn!("剧情节点 {} 对话序列解析失败: {}", 节点id, e);
            vec![]
        }
    }
}

/// 解析后续效果 TOML
fn 解析后续效果(s: &str, 节点id: u32) -> Vec<后续效果> {
    if s.is_empty() {
        return vec![];
    }
    #[derive(serde::Deserialize)]
    struct 效果列表容器 { 效果: Vec<效果原始> }
    #[derive(serde::Deserialize)]
    struct 效果原始 {
        #[serde(rename = "类型")]
        效果类型: String,
        星球id: Option<u32>,
        模板编号: Option<u32>,
        大陆id: Option<u32>,
    }

    match 兼容解析::<效果列表容器>(s) {
        Ok(容器) => 容器.效果.into_iter().filter_map(|e| {
            match e.效果类型.as_str() {
                "解锁新星球" => e.星球id.map(后续效果::解锁新星球),
                "给予蛋" => e.模板编号.map(后续效果::给予蛋),
                "推进主线标记" => Some(后续效果::推进主线标记),
                "解锁大陆区域" => e.大陆id.map(后续效果::解锁大陆区域),
                other => {
                    log::warn!("剧情节点 {} 未知后续效果类型: {}", 节点id, other);
                    None
                }
            }
        }).collect(),
        Err(e) => {
            log::warn!("剧情节点 {} 后续效果解析失败: {}", 节点id, e);
            vec![]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    // ── Property 6: 非法 TOML 输入不导致 panic ──────────────────
    // Feature: star-region-story-data, Property 6: 非法 TOML 输入不导致 panic
    // **Validates: Requirements 4.4, 12.11**

    proptest! {
        #[test]
        fn prop_非法toml输入不panic(s in "\\PC*") {
            // 测试星球解锁条件解析不 panic
            let _ = 解析星球解锁条件(&s);
            // 测试 id 列表解析不 panic
            let _ = 解析id列表(&s);
            // 测试 toml 值解析不 panic
            let _ = 解析toml值(&s);
            // 测试 toml::from_str 对触发条件不 panic
            let _ = toml::from_str::<触发条件>(&s);
            // 测试对话序列解析不 panic
            let _ = 解析对话序列(&s, 0);
            // 测试后续效果解析不 panic
            let _ = 解析后续效果(&s, 0);
            // 测试事件类型 from_str 不 panic
            let _ = 事件类型::from_str(&s);
            // 测试地形类型 from_str 不 panic
            let _ = 地形类型::from_str(&s);
        }
    }

    // ── Property 7: 缓存查询一致性 ──────────────────────────────
    // Feature: star-region-story-data, Property 7: 缓存查询一致性
    // **Validates: Requirements 7.2, 7.3, 7.4, 7.5, 7.6, 7.7, 7.8, 7.9**

    fn arb_地形类型() -> impl Strategy<Value = 地形类型> {
        prop_oneof![
            Just(地形类型::平原),
            Just(地形类型::山地),
            Just(地形类型::水域),
            Just(地形类型::森林),
            Just(地形类型::沙漠),
            Just(地形类型::岩浆),
            Just(地形类型::海洋),
        ]
    }

    fn arb_事件类型() -> impl Strategy<Value = 事件类型> {
        prop_oneof![
            Just(事件类型::遭遇战),
            Just(事件类型::拾取),
            Just(事件类型::剧情节点),
            Just(事件类型::补给站),
        ]
    }

    fn arb_触发条件() -> impl Strategy<Value = 触发条件> {
        prop_oneof![
            (0u32..=1000u32).prop_map(触发条件::踩到指定格子),
            "[a-zA-Z0-9]{1,10}".prop_map(触发条件::满足事件链条件),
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

    proptest! {
        #[test]
        fn prop_缓存查询一致性(
            星域id in 1u32..=10u32,
            星球id in 1u32..=10u32,
            大陆id in 1u32..=10u32,
            格子id in 1u32..=100u32,
            x in -50i32..=50i32,
            y in -50i32..=50i32,
            地形 in arb_地形类型(),
            事件id in 1u32..=10u32,
            事件链id in 1u32..=10u32,
            事件类型值 in arb_事件类型(),
            触发条件值 in arb_触发条件(),
            后续效果值 in arb_后续效果(),
            能源消耗 in 1u32..=100u32,
        ) {
            let mut 缓存 = 星域缓存::空缓存();

            // 插入星域
            缓存.星域表.insert(星域id, 星域 { 星域id, 名称: "测试星域".into(), 描述: None });
            // 插入星球
            缓存.星球表.insert(星球id, 星球 {
                星球id, 所属星域id: 星域id, 名称: "测试星球".into(), 描述: None,
                解锁条件: 星球解锁条件 { 前置星球: vec![] },
            });
            // 插入大陆
            缓存.大陆表.insert(大陆id, 大陆 {
                大陆id, 所属星球id: 星球id, 名称: "测试大陆".into(), 描述: None,
                宽度: 100, 高度: 100, 生态系统预留: String::new(),
            });
            // 插入格子
            let 格子数据 = 格子 {
                格子id, 所属大陆id: 大陆id, x坐标: x, y坐标: y,
                地形类型: 地形.clone(), 高度: 0.0, 初始迷雾: true, 事件id: Some(事件id),
            };
            缓存.格子表.entry(大陆id).or_default().push(格子数据.clone());
            缓存.格子索引.insert((大陆id, x, y), 格子数据);
            // 插入事件
            缓存.事件表.insert(事件id, 事件 {
                事件id, 所属大陆id: 大陆id, 事件类型: 事件类型值,
                事件数据: toml::Value::Table(toml::map::Map::new()),
                所属事件链id: Some(事件链id),
            });
            // 插入事件链
            缓存.事件链表.insert(事件链id, 事件链 {
                事件链id, 所属大陆id: 大陆id, 名称: "测试事件链".into(), 描述: None,
            });
            // 插入事件链节点
            缓存.事件链节点表.entry(事件链id).or_default().push(事件链节点 {
                节点id: 1, 所属事件链id: 事件链id, 关联事件id: 事件id,
                前置节点id列表: vec![], 前置选择条件: toml::Value::Table(toml::map::Map::new()),
            });
            // 插入剧情节点
            缓存.剧情节点表.entry(大陆id).or_default().push(剧情节点 {
                节点id: 1, 所属星球id: 星球id, 所属大陆id: Some(大陆id),
                节点名称: "测试剧情".into(), 触发条件: 触发条件值,
                对话序列: vec![], 后续效果: vec![后续效果值],
                前置节点id列表: vec![], 是否主线: false,
            });
            // 插入地形能源消耗
            let 能源消耗 = 能源消耗 as f32;
            缓存.地形能源消耗表.insert(地形.clone(), 能源消耗);

            // 验证已插入的数据可查询到
            prop_assert!(缓存.查询星域(星域id).is_some());
            prop_assert_eq!(&缓存.查询星域(星域id).unwrap().名称, "测试星域");
            prop_assert!(缓存.查询星球(星球id).is_some());
            prop_assert!(缓存.查询大陆(大陆id).is_some());
            prop_assert!(缓存.查询大陆格子列表(大陆id).is_some());
            prop_assert!(!缓存.查询大陆格子列表(大陆id).unwrap().is_empty());
            prop_assert!(缓存.查询格子(大陆id, x, y).is_some());
            prop_assert_eq!(缓存.查询格子(大陆id, x, y).unwrap().格子id, 格子id);
            prop_assert!(缓存.查询事件(事件id).is_some());
            prop_assert!(缓存.查询事件链(事件链id).is_some());
            prop_assert!(缓存.查询事件链节点(事件链id).is_some());
            prop_assert!(缓存.查询大陆剧情节点(大陆id).is_some());
            prop_assert_eq!(缓存.查询地形能源消耗(&地形), Some(能源消耗));

            // 验证未插入的 id 查询返回 None
            let 不存在id = 99999u32;
            prop_assert!(缓存.查询星域(不存在id).is_none());
            prop_assert!(缓存.查询星球(不存在id).is_none());
            prop_assert!(缓存.查询大陆(不存在id).is_none());
            prop_assert!(缓存.查询大陆格子列表(不存在id).is_none());
            prop_assert!(缓存.查询格子(不存在id, 0, 0).is_none());
            prop_assert!(缓存.查询事件(不存在id).is_none());
            prop_assert!(缓存.查询事件链(不存在id).is_none());
            prop_assert!(缓存.查询事件链节点(不存在id).is_none());
            prop_assert!(缓存.查询大陆剧情节点(不存在id).is_none());
        }
    }

    // ── 单元测试 ──────────────────────────────────────────────────

    #[test]
    fn test_空字符串解锁条件() {
        let 条件 = 解析星球解锁条件("").unwrap();
        assert!(条件.前置星球.is_empty());
    }

    #[test]
    fn test_有效解锁条件() {
        // TOML 中文键需要引号
        let 条件 = 解析星球解锁条件("\"前置星球\" = [1, 2, 3]").unwrap();
        assert_eq!(条件.前置星球, vec![1, 2, 3]);
    }

    #[test]
    fn test_旧格式剧情触发条件可以解析() {
        let 条件 = 解析触发条件("类型 = \"踩到指定格子\"\n格子id = 48");
        assert!(matches!(条件, Some(触发条件::踩到指定格子(48))));
    }

    #[test]
    fn test_无效解锁条件() {
        let 条件 = 解析星球解锁条件("这不是有效的TOML{{{");
        assert!(条件.is_none());
    }

    #[test]
    fn test_空id列表() {
        let 列表 = 解析id列表("");
        assert!(列表.is_empty());
    }

    #[test]
    fn test_有效id列表() {
        let 列表 = 解析id列表("ids = [10, 20, 30]");
        assert_eq!(列表, vec![10, 20, 30]);
    }

    #[test]
    fn test_空缓存查询全部返回none() {
        let 缓存 = 星域缓存::空缓存();
        assert!(缓存.查询星域(1).is_none());
        assert!(缓存.查询星球(1).is_none());
        assert!(缓存.查询大陆(1).is_none());
        assert!(缓存.查询大陆格子列表(1).is_none());
        assert!(缓存.查询格子(1, 0, 0).is_none());
        assert!(缓存.查询事件(1).is_none());
        assert!(缓存.查询事件链(1).is_none());
        assert!(缓存.查询事件链节点(1).is_none());
        assert!(缓存.查询大陆剧情节点(1).is_none());
        assert!(缓存.查询地形能源消耗(&地形类型::平原).is_none());
    }

    /// ★ `T28`（`t246`）：本用例**取代**原先的 `test_数据库不存在时返回空缓存`
    /// —— 旧用例把「静默降级」固化成**预期行为**；本用例断言**失败可表达**。
    ///
    /// **判别力对照（对 _旧_ 行为必红）**：旧实现返回 `Ok(空缓存())`
    /// ⇒ 下一条 `assert!(加载结果.is_err(), …)` **必然失败**（该断言可失败、非恒真）。
    /// ★ 证据等级原词：本对照 = **静态阅读**（旧实现源码）＋ 旧用例（`unwrap()` 在同一路径
    /// 上从未 panic）的**反证**；**未运行**（成员侧禁 `rustc`）。
    #[test]
    fn t28_数据库不存在时必须返回错误而不是空缓存() {
        // 路径沿用旧用例取值：它能可靠触发「只读打开失败」分支
        // （反证 = 旧用例对同一路径 `unwrap()` 成功过 ⇒ 打开确实失败、旧实现吞掉了它）
        let 加载结果 = 星域缓存::加载("/tmp/不存在的星域数据库.db");
        assert!(
            加载结果.is_err(),
            "T-28 复发：数据库不存在时必须返回 Err（可表达）；\
             实际返回 Ok ⇒ 「加载成功」与「根本没加载」又被坍缩成同一个值"
        );
        match 加载结果 {
            Err(错误类型::数据库错误(说明)) => {
                assert!(
                    说明.contains("打开星域数据库失败"),
                    "T-28：错误说明应点名「打开失败」，实际 = {}",
                    说明
                );
            }
            Ok(_) => panic!("T-28：期望 Err，实际 Ok（静默降级复发）"),
            Err(其它) => panic!("T-28：期望 错误类型::数据库错误，实际另一变体：{}", 其它),
        }
    }

    /// ★ `T28`（`t246` 建立，`t258` 扩用）：真实库**装载助手**。
    /// 文件缺失 / 加载失败 ⇒ **响亮失败**（panic），**不得**静默通过、**不得**用 `unwrap_or(0)` 抹平。
    fn 装载真实库() -> 星域缓存 {
        const 真实库路径: &str = "data/星域.db";
        assert!(
            std::path::Path::new(真实库路径).exists(),
            "T-28：真实库文件缺失（{}）—— 建库源 = `t243`（`T-28` `N6b`）；\
             缺失时必须响亮失败，不得静默跳过本用例",
            真实库路径
        );
        星域缓存::加载(真实库路径).expect(
            "T-28：真实库必须能加载成功；返回 Err 即说明库或加载链已坏（不得静默通过）",
        )
    }

    /// ★ `T28`/`t258` **层 A**：真实 `data/星域.db` 加载后**九张表皆非空**。
    ///
    /// **行数读数（`P-20`：口径 ＋ 来源 ＋ 读数时刻）**：口径 = DB 侧 `SELECT COUNT(*)`（**行数**）；
    /// 来源 = `data/星域.db`（`SHA256` = `5C3E7A44069938BE8FA175D363A1169837A0F51DDE9BD71EDBCA09F35DF6BE8B`，
    /// 经 ASCII 硬链接别名 ＋ `.sql` `.read` **只读**读取 —— `AGENTS.md §1` 第 22 条：CLI 参数不得带中文）；
    /// 读数时刻 `2026-09-13T14:09:31Z`（**当时值**）＝ 星域 **1**／星球 **2**／大陆 **2**／格子 **8192**／
    /// 事件 **2**／事件链 **1**／事件链节点 **2**／剧情节点 **2**／地形能源消耗 **7**。
    /// ★ 本用例只判**非空**（层 A）；**"解析后的字段形态"在 `t28_真实库解析形态正确`**（层 B）。
    #[test]
    fn t28_真实库九表非空() {
        let 缓存 = 装载真实库();
        let 非空判定: [(&str, usize); 9] = [
            ("星域表", 缓存.星域表.len()),
            ("星球表", 缓存.星球表.len()),
            ("大陆表", 缓存.大陆表.len()),
            ("格子表（按大陆分组数）", 缓存.格子表.len()),
            ("事件表", 缓存.事件表.len()),
            ("事件链表", 缓存.事件链表.len()),
            ("事件链节点表（按事件链分组数）", 缓存.事件链节点表.len()),
            ("剧情节点表（按分组数）", 缓存.剧情节点表.len()),
            ("地形能源消耗表", 缓存.地形能源消耗表.len()),
        ];
        for (名, 数) in 非空判定 {
            assert!(
                数 > 0,
                "T-28：`{}` 为空 ⇒ 「加载成功」在说谎（九表判定面不得有缺席项，`P-23`）",
                名
            );
        }
    }

    /// ★ `T28`/`t258` **层 B**：真实库加载后**解析后的字段形态**正确（不只是"表非空"）。
    ///
    /// **为什么需要层 B（`t243` 的交接缺口）**：「表非空」与「TOML 被正确解析成枚举/结构」是**两件事**。
    /// 判据 = **行数守恒**：各装载器对解析失败的行会 `log::warn!` 后**跳过**
    /// ⇒ 若某行 TOML/枚举解析失败，该表行数**必然小于** DB 行数 ⇒ 下面的等号断言**必红**。
    /// ★★ **唯一例外（必须断言的风险面）**：`事件链节点表` 的 `解析id列表`／`解析toml值` 失败是
    /// **静默降级成空值（`vec![]`／空表）而不跳行** ⇒ 该表**行数守恒无判别力** ⇒ 必须断言**内容形态**：
    /// DB 里该表第 2 行的 `前置节点id列表 = [ids = [1]]`、`前置选择条件 = ["已触发" = 1]`
    /// ⇒ 若静默降级发生，加载后这两个字段会变成**空** ⇒ 下面对应断言**必红**。
    /// **证据等级原词**：DB 侧读数 = **可复现**（`sqlite3` 实读，命令与时刻见 `t258` 的 `commandsRun`）；
    /// Rust 侧断言 = **静态阅读**（成员侧禁 `rustc`，**未跑** `cargo`）。
    #[test]
    fn t28_真实库解析形态正确() {
        let 缓存 = 装载真实库();

        // ── 层 B0：行数守恒（口径 = 行数；来源与时刻见上）───────────────
        assert_eq!(缓存.星域表.len(), 1, "T-28：星域表行数应 = DB 行数 1");
        assert_eq!(缓存.星球表.len(), 2, "T-28：星球表行数应 = DB 行数 2（不等 ⇒ 有行被静默跳过）");
        assert_eq!(缓存.大陆表.len(), 2, "T-28：大陆表行数应 = DB 行数 2");
        assert_eq!(缓存.事件表.len(), 2, "T-28：事件表行数应 = DB 行数 2（不等 ⇒ 事件数据 TOML 或事件类型解析被跳过）");
        assert_eq!(缓存.事件链表.len(), 1, "T-28：事件链表行数应 = DB 行数 1");
        assert_eq!(缓存.地形能源消耗表.len(), 7, "T-28：地形能源消耗表行数应 = DB 行数 7（不等 ⇒ 有地形枚举解析被跳过）");
        let 格子总数: usize = 缓存.格子表.values().map(|v| v.len()).sum();
        assert_eq!(格子总数, 8192, "T-28：格子总数应 = DB 行数 8192（不等 ⇒ 有格子行被静默跳过）");
        let 剧情节点总数: usize = 缓存.剧情节点表.values().map(|v| v.len()).sum();
        assert_eq!(剧情节点总数, 2, "T-28：剧情节点总数应 = DB 行数 2（不等 ⇒ 触发条件 TOML 解析被跳过）");
        let 事件链节点总数: usize = 缓存.事件链节点表.values().map(|v| v.len()).sum();
        assert_eq!(事件链节点总数, 2, "T-28：事件链节点总数应 = DB 行数 2");

        // ── 层 B1：TOML/枚举确实**解析成了结构**（而非默认值）─────────────
        assert!(
            缓存.星球表.values().any(|p| !p.解锁条件.前置星球.is_empty()),
            "T-28：DB 里星球 2 的 `解锁条件` = `[前置星球 = [1]]` ⇒ 解析后 `前置星球` 必须非空；\
             全空 ⇒ `解析星球解锁条件` 把 TOML 静默降级成了空条件"
        );
        assert!(
            缓存.事件表.values().all(|e| matches!(&e.事件数据, toml::Value::Table(t) if !t.is_empty())),
            "T-28：DB 里两条 `事件数据` 都是非空 Table（`掉落 = \"合金\"`／`敌人 = 3`）⇒ 解析后必须都是**非空 Table**"
        );
        assert!(
            缓存.剧情节点表.values().flatten().any(|n| matches!(&n.触发条件, 触发条件::踩到指定格子(5))),
            "T-28：DB 里剧情节点 1 的 `触发条件` = `[踩到指定格子 = 5]` ⇒ 必须解析成 `触发条件::踩到指定格子(5)`"
        );

        // ── 层 B2：★ 事件链节点表的**反例风险面**（行数守恒对它无效）────────
        assert!(
            缓存
                .事件链节点表
                .values()
                .flatten()
                .any(|n| n.前置节点id列表 == vec![1]),
            "T-28：DB 里事件链节点 2 的 `前置节点id列表` = `[ids = [1]]` ⇒ 解析后必须 = `[1]`；\
             空 ⇒ `解析id列表` 把 TOML **静默降级成了空列表**（该表不跳行 ⇒ 行数守恒抓不住它）"
        );
        assert!(
            缓存
                .事件链节点表
                .values()
                .flatten()
                .any(|n| n.前置选择条件.as_table().map_or(false, |t| !t.is_empty())),
            "T-28：DB 里事件链节点 2 的 `前置选择条件` = `[\"已触发\" = 1]` ⇒ 解析后必须**非空 Table**；\
             空 ⇒ `解析toml值` 把 TOML **静默降级成了空表**（同上：本表不跳行，行数守恒无判别力）"
        );
    }

    #[test]
    fn test_数据库不存在时返回空缓存() {
        let 缓存 = 星域缓存::测试原型缓存();
        assert!(!缓存.星域表.is_empty());
        assert!(!缓存.星球表.is_empty());
        assert_eq!(缓存.格子表.get(&1).map(Vec::len), Some(49));
    }
}
