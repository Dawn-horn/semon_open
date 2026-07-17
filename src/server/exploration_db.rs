//! 探索数据库操作（探索进度、玩家资源、事件链记忆、已触发剧情）

use rusqlite::{Connection, params};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::common::types::{事件链记忆条目, 探索进度, 结果, 错误类型};

#[derive(Debug, Clone)]
pub struct 持久化探索会话 {
    pub 用户id: u64,
    pub 大陆id: u32,
    pub x坐标: i32,
    pub y坐标: i32,
    pub 初始能源: f32,
    pub 剩余能源: f32,
    pub 已探索位图: Vec<u8>,
    pub 开始时间: i64,
    pub 触发剧情节点数: u32,
    pub 已触发事件: Vec<u32>,
}

// ── 探索数据库 ────────────────────────────────────────────────────

/// 探索相关数据库操作（操作 data/用户.db）
pub struct 探索数据库;

impl 探索数据库 {
    /// 四张表的建表 DDL
    pub fn 建表语句() -> &'static str {
        "CREATE TABLE IF NOT EXISTS 探索进度 (
            用户id          INTEGER NOT NULL,
            大陆id          INTEGER NOT NULL,
            已探索位图      BLOB NOT NULL,
            最后探索时间    INTEGER NOT NULL,
            PRIMARY KEY (用户id, 大陆id)
        );
        CREATE TABLE IF NOT EXISTS 玩家资源 (
            用户id      INTEGER PRIMARY KEY,
            能源总量    REAL NOT NULL DEFAULT 0.0  -- T-14: 改为 REAL (f32)
        );
        CREATE TABLE IF NOT EXISTS 事件链记忆 (
            用户id      INTEGER NOT NULL,
            事件链id    INTEGER NOT NULL,
            节点id      INTEGER NOT NULL,
            选择结果    TEXT NOT NULL,
            触发时间    INTEGER NOT NULL,
            PRIMARY KEY (用户id, 事件链id, 节点id)
        );
        CREATE TABLE IF NOT EXISTS 已触发剧情 (
            用户id      INTEGER NOT NULL,
            节点id      INTEGER NOT NULL,
            触发时间    INTEGER NOT NULL,
            PRIMARY KEY (用户id, 节点id)
        );
        CREATE TABLE IF NOT EXISTS 探索会话状态 (
            用户id INTEGER PRIMARY KEY, 大陆id INTEGER NOT NULL,
            x坐标 INTEGER NOT NULL, y坐标 INTEGER NOT NULL,
            初始能源 REAL NOT NULL, 剩余能源 REAL NOT NULL,
            已探索位图 BLOB NOT NULL, 开始时间 INTEGER NOT NULL,
            触发剧情节点数 INTEGER NOT NULL DEFAULT 0,
            已触发事件 TEXT NOT NULL DEFAULT '[]'
        );"
    }

    pub fn 保存探索会话(连接: &Connection, 会话: &持久化探索会话) -> 结果<()> {
        let 已触发事件 = serde_json::to_string(&会话.已触发事件)
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        连接.execute(
            "INSERT INTO 探索会话状态
             (用户id, 大陆id, x坐标, y坐标, 初始能源, 剩余能源, 已探索位图, 开始时间, 触发剧情节点数, 已触发事件)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)
             ON CONFLICT(用户id) DO UPDATE SET 大陆id=excluded.大陆id,
             x坐标=excluded.x坐标,y坐标=excluded.y坐标,初始能源=excluded.初始能源,
             剩余能源=excluded.剩余能源,已探索位图=excluded.已探索位图,
             开始时间=excluded.开始时间,触发剧情节点数=excluded.触发剧情节点数,
             已触发事件=excluded.已触发事件",
            params![会话.用户id as i64, 会话.大陆id, 会话.x坐标, 会话.y坐标,
                会话.初始能源 as f64, 会话.剩余能源 as f64, &会话.已探索位图,
                会话.开始时间, 会话.触发剧情节点数, 已触发事件],
        ).map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        Ok(())
    }

    pub fn 查询探索会话(连接: &Connection, 用户id: u64) -> 结果<Option<持久化探索会话>> {
        let mut 语句 = 连接.prepare(
            "SELECT 大陆id,x坐标,y坐标,初始能源,剩余能源,已探索位图,开始时间,触发剧情节点数,已触发事件 FROM 探索会话状态 WHERE 用户id=?1"
        ).map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        let 结果 = 语句.query_row(params![用户id as i64], |行| {
            let 事件字符串: String = 行.get(8)?;
            Ok(持久化探索会话 { 用户id, 大陆id: 行.get(0)?, x坐标: 行.get(1)?, y坐标: 行.get(2)?,
                初始能源: 行.get::<_, f64>(3)? as f32, 剩余能源: 行.get::<_, f64>(4)? as f32,
                已探索位图: 行.get(5)?, 开始时间: 行.get(6)?, 触发剧情节点数: 行.get(7)?,
                已触发事件: serde_json::from_str(&事件字符串).unwrap_or_default() })
        });
        match 结果 { Ok(v) => Ok(Some(v)), Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(错误类型::数据库错误(e.to_string())) }
    }

    pub fn 结算探索会话(连接: &mut Connection, 会话: &持久化探索会话, 额外扣除能源: f32) -> 结果<()> {
        let 事务 = 连接.transaction().map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        let 时间戳 = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() as i64;
        事务.execute("UPDATE 探索进度 SET 已探索位图=?1,最后探索时间=?2 WHERE 用户id=?3 AND 大陆id=?4",
            params![&会话.已探索位图, 时间戳, 会话.用户id as i64, 会话.大陆id])
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        let 净返还 = 会话.剩余能源 - 额外扣除能源;
        事务.execute("INSERT INTO 玩家资源 (用户id,能源总量) VALUES (?1,?2) ON CONFLICT(用户id) DO UPDATE SET 能源总量=能源总量+?2",
            params![会话.用户id as i64, 净返还 as f64]).map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        事务.execute("DELETE FROM 探索会话状态 WHERE 用户id=?1", params![会话.用户id as i64])
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        事务.commit().map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        Ok(())
    }

    // ── 探索进度 ──────────────────────────────────────────────────

    /// 查询指定用户在指定大陆的探索进度
    pub fn 查询探索进度(
        连接: &Connection,
        用户id: u64,
        大陆id: u32,
    ) -> 结果<Option<探索进度>> {
        let mut 语句 = 连接.prepare(
            "SELECT 用户id, 大陆id, 已探索位图, 最后探索时间 FROM 探索进度 WHERE 用户id = ?1 AND 大陆id = ?2"
        ).map_err(|e| 错误类型::数据库错误(e.to_string()))?;

        let mut 行迭代器 = 语句
            .query_map(params![用户id as i64, 大陆id], |行| {
                let 用户id: i64 = 行.get(0)?;
                let 大陆id: u32 = 行.get(1)?;
                let 已探索位图: Vec<u8> = 行.get(2)?;
                let 最后探索时间: i64 = 行.get(3)?;
                Ok(探索进度 {
                    用户id: 用户id as u64,
                    大陆id,
                    已探索位图,
                    最后探索时间,
                })
            })
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;

        match 行迭代器.next() {
            Some(Ok(进度)) => Ok(Some(进度)),
            Some(Err(e)) => Err(错误类型::数据库错误(e.to_string())),
            None => Ok(None),
        }
    }

    /// 查询指定用户所有大陆的探索进度
    pub fn 查询所有探索进度(
        连接: &Connection, 用户id: u64
    ) -> 结果<Vec<探索进度>> {
        let mut 语句 = 连接
            .prepare(
                "SELECT 用户id, 大陆id, 已探索位图, 最后探索时间 FROM 探索进度 WHERE 用户id = ?1",
            )
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;

        let 行迭代器 = 语句
            .query_map(params![用户id as i64], |行| {
                let 用户id: i64 = 行.get(0)?;
                let 大陆id: u32 = 行.get(1)?;
                let 已探索位图: Vec<u8> = 行.get(2)?;
                let 最后探索时间: i64 = 行.get(3)?;
                Ok(探索进度 {
                    用户id: 用户id as u64,
                    大陆id,
                    已探索位图,
                    最后探索时间,
                })
            })
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;

        let mut 列表 = Vec::new();
        for 行结果 in 行迭代器 {
            列表.push(行结果.map_err(|e| 错误类型::数据库错误(e.to_string()))?);
        }
        Ok(列表)
    }

    /// 创建探索进度记录，位图初始化为全零
    pub fn 创建探索进度(
        连接: &Connection,
        用户id: u64,
        大陆id: u32,
        位图大小: usize,
    ) -> 结果<()> {
        let 位图 = vec![0u8; 位图大小];
        let 时间戳 = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;

        连接.execute(
            "INSERT INTO 探索进度 (用户id, 大陆id, 已探索位图, 最后探索时间) VALUES (?1, ?2, ?3, ?4)",
            params![用户id as i64, 大陆id, 位图, 时间戳],
        ).map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        Ok(())
    }

    /// 批量更新探索位图
    pub fn 批量更新探索位图(
        连接: &Connection,
        用户id: u64,
        大陆id: u32,
        新位图: &[u8],
    ) -> 结果<()> {
        let 时间戳 = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;

        连接.execute(
            "UPDATE 探索进度 SET 已探索位图 = ?1, 最后探索时间 = ?2 WHERE 用户id = ?3 AND 大陆id = ?4",
            params![新位图, 时间戳, 用户id as i64, 大陆id],
        ).map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        Ok(())
    }

    // ── 玩家资源 ──────────────────────────────────────────────────

    /// 查询指定用户的能源总量，无记录时返回 0.0
    pub fn 查询能源总量(连接: &Connection, 用户id: u64) -> 结果<f32> {
        let mut 语句 = 连接
            .prepare("SELECT 能源总量 FROM 玩家资源 WHERE 用户id = ?1")
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;

        let mut 行迭代器 = 语句
            .query_map(params![用户id as i64], |行| {
                行.get::<_, f64>(0).map(|v| v as f32)
            })
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;

        match 行迭代器.next() {
            Some(Ok(总量)) => Ok(总量),
            Some(Err(e)) => Err(错误类型::数据库错误(e.to_string())),
            None => Ok(0.0),
        }
    }

    /// 增加能源（无记录时自动创建）
    pub fn 增加能源(连接: &Connection, 用户id: u64, 数量: f32) -> 结果<()> {
        连接.execute(
            "INSERT INTO 玩家资源 (用户id, 能源总量) VALUES (?1, ?2) ON CONFLICT(用户id) DO UPDATE SET 能源总量 = 能源总量 + ?2",
            params![用户id as i64, 数量 as f64],
        ).map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        Ok(())
    }

    /// 扣减能源，超额时返回错误（常规消耗使用）
    pub fn 扣减能源(连接: &Connection, 用户id: u64, 数量: f32) -> 结果<()> {
        let 当前余额 = Self::查询能源总量(连接, 用户id)?;
        if 数量 > 当前余额 {
            return Err(错误类型::数据库错误("能源不足".to_string()));
        }
        连接
            .execute(
                "UPDATE 玩家资源 SET 能源总量 = 能源总量 - ?1 WHERE 用户id = ?2",
                params![数量 as f64, 用户id as i64],
            )
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        Ok(())
    }

    /// 强制扣减能源，不检查余额（用于救援机制：强制扣除 1.1 倍返程能源）
    /// T-15: 新增方法，支持能源可为负值
    pub fn 强制扣减能源(连接: &Connection, 用户id: u64, 数量: f32) -> 结果<()> {
        连接
            .execute(
                "INSERT INTO 玩家资源 (用户id, 能源总量) VALUES (?1, ?2)
             ON CONFLICT(用户id) DO UPDATE SET 能源总量 = 能源总量 - ?3",
                params![用户id as i64, -(数量 as f64), 数量 as f64],
            )
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        Ok(())
    }

    // ── 事件链记忆 ────────────────────────────────────────────────

    /// 记录事件链选择（INSERT OR REPLACE）
    pub fn 记录事件链选择(
        连接: &Connection,
        用户id: u64,
        事件链id: u32,
        节点id: u32,
        选择结果: &str,
    ) -> 结果<()> {
        let 时间戳 = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;

        连接.execute(
            "INSERT OR REPLACE INTO 事件链记忆 (用户id, 事件链id, 节点id, 选择结果, 触发时间) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![用户id as i64, 事件链id, 节点id, 选择结果, 时间戳],
        ).map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        Ok(())
    }

    /// 查询指定用户在指定事件链中的所有记忆
    pub fn 查询事件链记忆(
        连接: &Connection,
        用户id: u64,
        事件链id: u32,
    ) -> 结果<Vec<事件链记忆条目>> {
        let mut 语句 = 连接.prepare(
            "SELECT 用户id, 事件链id, 节点id, 选择结果, 触发时间 FROM 事件链记忆 WHERE 用户id = ?1 AND 事件链id = ?2"
        ).map_err(|e| 错误类型::数据库错误(e.to_string()))?;

        let 行迭代器 = 语句
            .query_map(params![用户id as i64, 事件链id], |行| {
                let 用户id: i64 = 行.get(0)?;
                let 事件链id: u32 = 行.get(1)?;
                let 节点id: u32 = 行.get(2)?;
                let 选择结果: String = 行.get(3)?;
                let 触发时间: i64 = 行.get(4)?;
                Ok(事件链记忆条目 {
                    用户id: 用户id as u64,
                    事件链id,
                    节点id,
                    选择结果,
                    触发时间,
                })
            })
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;

        let mut 列表 = Vec::new();
        for 行结果 in 行迭代器 {
            列表.push(行结果.map_err(|e| 错误类型::数据库错误(e.to_string()))?);
        }
        Ok(列表)
    }

    /// 查询指定用户所有事件链记忆
    pub fn 查询所有事件链记忆(
        连接: &Connection,
        用户id: u64,
    ) -> 结果<Vec<事件链记忆条目>> {
        let mut 语句 = 连接.prepare(
            "SELECT 用户id, 事件链id, 节点id, 选择结果, 触发时间 FROM 事件链记忆 WHERE 用户id = ?1"
        ).map_err(|e| 错误类型::数据库错误(e.to_string()))?;

        let 行迭代器 = 语句
            .query_map(params![用户id as i64], |行| {
                let 用户id: i64 = 行.get(0)?;
                let 事件链id: u32 = 行.get(1)?;
                let 节点id: u32 = 行.get(2)?;
                let 选择结果: String = 行.get(3)?;
                let 触发时间: i64 = 行.get(4)?;
                Ok(事件链记忆条目 {
                    用户id: 用户id as u64,
                    事件链id,
                    节点id,
                    选择结果,
                    触发时间,
                })
            })
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;

        let mut 列表 = Vec::new();
        for 行结果 in 行迭代器 {
            列表.push(行结果.map_err(|e| 错误类型::数据库错误(e.to_string()))?);
        }
        Ok(列表)
    }

    // ── 已触发剧情 ────────────────────────────────────────────────

    /// 记录已触发剧情（INSERT OR REPLACE）
    pub fn 记录已触发剧情(连接: &Connection, 用户id: u64, 节点id: u32) -> 结果<()> {
        let 时间戳 = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;

        连接
            .execute(
                "INSERT OR REPLACE INTO 已触发剧情 (用户id, 节点id, 触发时间) VALUES (?1, ?2, ?3)",
                params![用户id as i64, 节点id, 时间戳],
            )
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        Ok(())
    }

    /// 查询指定用户已触发剧情的节点id列表
    pub fn 查询已触发剧情(连接: &Connection, 用户id: u64) -> 结果<Vec<u32>> {
        let mut 语句 = 连接
            .prepare("SELECT 节点id FROM 已触发剧情 WHERE 用户id = ?1")
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;

        let 行迭代器 = 语句
            .query_map(params![用户id as i64], |行| 行.get::<_, u32>(0))
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;

        let mut 列表 = Vec::new();
        for 行结果 in 行迭代器 {
            列表.push(行结果.map_err(|e| 错误类型::数据库错误(e.to_string()))?);
        }
        Ok(列表)
    }
}

// ── 测试 ──────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use rusqlite::Connection;
    use std::collections::HashSet;

    /// 创建内存测试数据库（含探索数据库四张表）
    fn 测试数据库() -> Connection {
        let 连接 = Connection::open_in_memory().unwrap();
        连接.execute_batch(探索数据库::建表语句()).unwrap();
        连接
    }

    // ── 单元测试 ──────────────────────────────────────────────────

    #[test]
    fn test_探索进度_创建和查询() {
        let 连接 = 测试数据库();
        探索数据库::创建探索进度(&连接, 1, 10, 64).unwrap();
        let 进度 = 探索数据库::查询探索进度(&连接, 1, 10).unwrap().unwrap();
        assert_eq!(进度.用户id, 1);
        assert_eq!(进度.大陆id, 10);
        assert_eq!(进度.已探索位图.len(), 64);
        assert!(进度.已探索位图.iter().all(|&b| b == 0));
    }

    #[test]
    fn test_能源_扣减恰好等于余额() {
        let 连接 = 测试数据库();
        探索数据库::增加能源(&连接, 1, 100.0).unwrap();
        探索数据库::扣减能源(&连接, 1, 100.0).unwrap();
        let 余额 = 探索数据库::查询能源总量(&连接, 1).unwrap();
        assert!((余额 - 0.0).abs() < 0.001, "余额应为 0，实际为 {}", 余额);
    }

    #[test]
    fn test_能源_余额为零时扣减() {
        let 连接 = 测试数据库();
        let 结果 = 探索数据库::扣减能源(&连接, 1, 1.0);
        assert!(结果.is_err());
    }

    #[test]
    fn test_强制扣减_无资源记录时创建负余额() {
        let 连接 = 测试数据库();
        探索数据库::强制扣减能源(&连接, 1, 22.0).unwrap();
        let 余额 = 探索数据库::查询能源总量(&连接, 1).unwrap();
        assert!(
            (余额 + 22.0).abs() < 0.001,
            "余额应为 -22.0，实际为 {}",
            余额
        );
    }

    // Feature: star-region-story-data, Property 8: 探索位图 round-trip
    // **Validates: Requirements 8.2, 8.3, 8.4, 8.5, 8.6, 8.7**
    proptest! {
        #[test]
        fn prop_探索位图_round_trip(
            用户id in 1u64..=1000u64,
            大陆id in 1u32..=100u32,
            位图大小 in 32usize..=512usize,
        ) {
            let 连接 = 测试数据库();
            // 创建探索进度（全零位图）
            探索数据库::创建探索进度(&连接, 用户id, 大陆id, 位图大小).unwrap();

            // 生成随机位图
            let mut 新位图 = vec![0u8; 位图大小];
            for i in 0..位图大小 {
                新位图[i] = (i as u8).wrapping_mul(37);
            }

            // 更新位图
            探索数据库::批量更新探索位图(&连接, 用户id, 大陆id, &新位图).unwrap();

            // 读回验证
            let 进度 = 探索数据库::查询探索进度(&连接, 用户id, 大陆id).unwrap().unwrap();
            prop_assert_eq!(&进度.已探索位图, &新位图, "位图 round-trip 失败");
            prop_assert_eq!(进度.用户id, 用户id);
            prop_assert_eq!(进度.大陆id, 大陆id);
        }
    }

    // Feature: star-region-story-data, Property 9: 能源增减守恒
    // **Validates: Requirements 9.2, 9.3, 9.5**
    // T-14: 能源类型改为 f32
    proptest! {
        #[test]
        fn prop_能源增减守恒(
            增加列表 in prop::collection::vec(1f32..=1000f32, 1..=5),
            扣减比例列表 in prop::collection::vec(1f32..=100f32, 1..=3),
        ) {
            let 连接 = 测试数据库();
            let 用户id = 1u64;

            // 执行所有增加操作
            let mut 总增加: f32 = 0.0;
            for &数量 in &增加列表 {
                探索数据库::增加能源(&连接, 用户id, 数量).unwrap();
                总增加 += 数量;
            }

            // 计算可安全扣减的总量
            let 当前余额 = 探索数据库::查询能源总量(&连接, 用户id).unwrap();
            let mut 总扣减: f32 = 0.0;
            for &比例 in &扣减比例列表 {
                // 按比例计算扣减量，确保不超额
                let 可扣减 = 当前余额 - 总扣减;
                let 扣减量 = ((可扣减 * 比例) / 100.0).min(可扣减);
                if 扣减量 > 0.0 {
                    探索数据库::扣减能源(&连接, 用户id, 扣减量).unwrap();
                    总扣减 += 扣减量;
                }
            }

            let 最终余额 = 探索数据库::查询能源总量(&连接, 用户id).unwrap();
            let 误差 = (最终余额 - (总增加 - 总扣减)).abs();
            prop_assert!(误差 < 0.001, "能源守恒失败，误差: {}", 误差);
        }
    }

    // Feature: star-region-story-data, Property 10: 能源超额扣减拒绝
    // **Validates: Requirements 9.4**
    // T-14: 能源类型改为 f32
    proptest! {
        #[test]
        fn prop_能源超额扣减拒绝(
            初始能源 in 0f32..=1000f32,
            超额量 in 1f32..=1000f32,
        ) {
            let 连接 = 测试数据库();
            let 用户id = 1u64;

            if 初始能源 > 0.0 {
                探索数据库::增加能源(&连接, 用户id, 初始能源).unwrap();
            }

            let 扣减量 = 初始能源 + 超额量;
            let 结果 = 探索数据库::扣减能源(&连接, 用户id, 扣减量);
            prop_assert!(结果.is_err(), "超额扣减应返回错误");

            // 余额不变
            let 余额 = 探索数据库::查询能源总量(&连接, 用户id).unwrap();
            let 误差 = (余额 - 初始能源).abs();
            prop_assert!(误差 < 0.001, "超额扣减后余额应不变，误差: {}", 误差);
        }
    }

    // Feature: star-region-story-data, Property 11: 事件链记忆 round-trip
    // **Validates: Requirements 10.2, 10.3, 10.4**
    proptest! {
        #[test]
        fn prop_事件链记忆_round_trip(
            用户id in 1u64..=1000u64,
            事件链id in 1u32..=100u32,
            节点id in 1u32..=100u32,
            选择结果 in "[A-Z]{1,10}",
        ) {
            let 连接 = 测试数据库();

            探索数据库::记录事件链选择(&连接, 用户id, 事件链id, 节点id, &选择结果).unwrap();

            // 按事件链查询
            let 记忆列表 = 探索数据库::查询事件链记忆(&连接, 用户id, 事件链id).unwrap();
            prop_assert_eq!(记忆列表.len(), 1);
            prop_assert_eq!(记忆列表[0].用户id, 用户id);
            prop_assert_eq!(记忆列表[0].事件链id, 事件链id);
            prop_assert_eq!(记忆列表[0].节点id, 节点id);
            prop_assert_eq!(&记忆列表[0].选择结果, &选择结果);

            // 查询所有记忆
            let 全部记忆 = 探索数据库::查询所有事件链记忆(&连接, 用户id).unwrap();
            prop_assert_eq!(全部记忆.len(), 1);
            prop_assert_eq!(&全部记忆[0].选择结果, &选择结果);
        }
    }

    // Feature: star-region-story-data, Property 12: 已触发剧情 round-trip
    // **Validates: Requirements 11.2, 11.3**
    proptest! {
        #[test]
        fn prop_已触发剧情_round_trip(
            用户id in 1u64..=1000u64,
            节点ids in prop::collection::hash_set(1u32..=1000u32, 1..=10),
        ) {
            let 连接 = 测试数据库();

            for &节点id in &节点ids {
                探索数据库::记录已触发剧情(&连接, 用户id, 节点id).unwrap();
            }

            let 查询结果 = 探索数据库::查询已触发剧情(&连接, 用户id).unwrap();
            let 查询集合: HashSet<u32> = 查询结果.into_iter().collect();
            prop_assert_eq!(&查询集合, &节点ids, "已触发剧情节点集合应一致");
        }
    }

    // Feature: star-region-story-data, Property 13: 建表幂等性
    // **Validates: Requirements 14.2**
    // T-14: 能源类型改为 f32
    proptest! {
        #[test]
        fn prop_建表幂等性(次数 in 2u32..=10u32) {
            let 连接 = Connection::open_in_memory().unwrap();
            for _ in 0..次数 {
                连接.execute_batch(探索数据库::建表语句()).unwrap();
            }
            // 验证表存在且可操作
            探索数据库::增加能源(&连接, 1, 100.0).unwrap();
            let 余额 = 探索数据库::查询能源总量(&连接, 1).unwrap();
            let 误差 = (余额 - 100.0).abs();
            prop_assert!(误差 < 0.001, "余额应为 100.0，误差: {}", 误差);
        }
    }
}
