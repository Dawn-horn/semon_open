//! 战斗数据库操作（携行队伍、战斗结果持久化）

use std::collections::HashMap;
use rusqlite::{Connection, params};

use crate::common::types::{错误类型, 结果, 成长阶段, 损伤状态类型};
use crate::server::creature_db::损伤值表转toml;

// ── 辅助函数 ──────────────────────────────────────────────────────

pub fn 成长阶段转字符串(阶段: &成长阶段) -> &'static str {
    match 阶段 {
        成长阶段::蛋 => "蛋",
        成长阶段::幼 => "幼",
        成长阶段::青 => "青",
        成长阶段::熟 => "熟",
        成长阶段::巅 => "巅",
    }
}

// ── 战斗数据库 ────────────────────────────────────────────────────

/// 战斗相关数据库操作（操作 data/用户.db）
pub struct 战斗数据库;

impl 战斗数据库 {
    /// 查询用户的携行队伍（从用户表读取），用户不存在时返回 None
    pub fn 查询携行队伍(连接: &Connection, 用户id: u64) -> 结果<Option<Vec<u64>>> {
        let mut 语句 = 连接.prepare(
            "SELECT 携行队伍 FROM 用户 WHERE id = ?1"
        ).map_err(|e| 错误类型::数据库错误(e.to_string()))?;

        let mut 行迭代器 = 语句.query_map(params![用户id as i64], |行| {
            let 生灵列表字符串: String = 行.get(0)?;
            Ok(生灵列表字符串)
        }).map_err(|e| 错误类型::数据库错误(e.to_string()))?;

        match 行迭代器.next() {
            Some(Ok(生灵列表字符串)) => {
                #[derive(serde::Deserialize)]
                struct 生灵id列表 {
                    ids: Vec<u64>,
                }
                let 列表 = toml::from_str::<生灵id列表>(&生灵列表字符串)
                    .map(|v| v.ids)
                    .unwrap_or_default();
                Ok(Some(列表))
            }
            Some(Err(e)) => Err(错误类型::数据库错误(e.to_string())),
            None => Ok(None),
        }
    }

    /// 更新用户的携行队伍（最多 6 只），写入用户表
    pub fn 更新携行队伍(连接: &Connection, 用户id: u64, 生灵列表: &[u64]) -> 结果<()> {
        if 生灵列表.len() > 6 {
            return Err(错误类型::服务器错误("携行队伍最多 6 只".to_string()));
        }

        // 序列化为 TOML 格式：ids = [123, 456, ...]
        let ids_str = 生灵列表.iter()
            .map(|id| id.to_string())
            .collect::<Vec<_>>()
            .join(", ");
        let 生灵列表toml = format!("ids = [{}]", ids_str);

        连接.execute(
            "UPDATE 用户 SET 携行队伍 = ?1 WHERE id = ?2",
            params![生灵列表toml, 用户id as i64],
        ).map_err(|e| 错误类型::数据库错误(e.to_string()))?;

        Ok(())
    }

    /// 推进蛋的孵化进度（胜利方每次战斗胜利调用）。
    /// 孵化进度达到 10 时，蛋孵化为幼，返回 true；否则返回 false。
    pub fn 推进蛋孵化进度(连接: &Connection, 实例id: u64) -> 结果<bool> {
        // 读取当前孵化进度和成长阶段
        let mut 语句 = 连接.prepare(
            "SELECT 孵化进度, 成长阶段 FROM 生灵 WHERE id = ?1"
        ).map_err(|e| 错误类型::数据库错误(e.to_string()))?;

        let mut 行迭代器 = 语句.query_map(params![实例id as i64], |行| {
            let 进度: u32 = 行.get(0)?;
            let 阶段: String = 行.get(1)?;
            Ok((进度, 阶段))
        }).map_err(|e| 错误类型::数据库错误(e.to_string()))?;

        let (当前进度, 阶段字符串) = match 行迭代器.next() {
            Some(Ok(v)) => v,
            _ => return Ok(false),
        };

        // 只处理蛋阶段
        if 阶段字符串 != "蛋" {
            return Ok(false);
        }

        let 新进度 = 当前进度 + 1;
        if 新进度 >= 10 {
            // 孵化：成长阶段变为幼，孵化进度归零
            连接.execute(
                "UPDATE 生灵 SET 孵化进度 = 0, 成长阶段 = '幼' WHERE id = ?1",
                params![实例id as i64],
            ).map_err(|e| 错误类型::数据库错误(e.to_string()))?;
            Ok(true)
        } else {
            连接.execute(
                "UPDATE 生灵 SET 孵化进度 = ?1 WHERE id = ?2",
                params![新进度, 实例id as i64],
            ).map_err(|e| 错误类型::数据库错误(e.to_string()))?;
            Ok(false)
        }
    }

    /// 在同一事务中原子更新生灵的成长阶段、成长度、损伤值
    pub fn 更新生灵战斗结果(
        连接: &Connection,
        实例id: u64,
        新成长阶段: &成长阶段,
        新成长度: u32,
        新损伤值表: &HashMap<损伤状态类型, u32>,
    ) -> 结果<()> {
        let 成长阶段字符串 = 成长阶段转字符串(新成长阶段);
        let 损伤值toml = 损伤值表转toml(新损伤值表);

        let tx = 连接.unchecked_transaction()
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;

        tx.execute(
            "UPDATE 生灵 SET 成长阶段 = ?1, 成长度 = ?2, 损伤值 = ?3 WHERE id = ?4",
            params![成长阶段字符串, 新成长度, 损伤值toml, 实例id as i64],
        ).map_err(|e| 错误类型::数据库错误(e.to_string()))?;

        tx.commit().map_err(|e| 错误类型::数据库错误(e.to_string()))?;

        Ok(())
    }
}

// ── 测试 ──────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;
    use proptest::prelude::*;
    use crate::server::creature_db::生灵实例数据库;

    /// 创建内存测试数据库（含用户表（含携行队伍列）、生灵表）
    fn 测试数据库() -> Connection {
        let 连接 = Connection::open_in_memory().unwrap();
        连接.execute_batch("
            CREATE TABLE IF NOT EXISTS 用户 (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                邮箱 TEXT NOT NULL UNIQUE,
                昵称 TEXT NOT NULL DEFAULT '',
                密码哈希 TEXT NOT NULL,
                创建时间 INTEGER NOT NULL,
                携行队伍 TEXT NOT NULL DEFAULT 'ids = []'
            );
        ").unwrap();
        连接.execute_batch(生灵实例数据库::建表语句()).unwrap();
        连接
    }

    /// 插入测试用户，返回用户 id
    fn 插入测试用户(连接: &Connection, 邮箱: &str) -> u64 {
        连接.execute(
            "INSERT INTO 用户 (邮箱, 昵称, 密码哈希, 创建时间) VALUES (?1, '', 'hash', 0)",
            params![邮箱],
        ).unwrap();
        连接.last_insert_rowid() as u64
    }

    fn arb_成长阶段() -> impl Strategy<Value = 成长阶段> {
        prop_oneof![
            Just(成长阶段::蛋),
            Just(成长阶段::幼),
            Just(成长阶段::青),
            Just(成长阶段::熟),
            Just(成长阶段::巅),
        ]
    }

    fn arb_损伤状态类型() -> impl Strategy<Value = 损伤状态类型> {
        prop_oneof![
            Just(损伤状态类型::渗蚀),
            Just(损伤状态类型::眠靡),
            Just(损伤状态类型::霜凝),
            Just(损伤状态类型::烬焰),
            Just(损伤状态类型::痹滞),
        ]
    }

    fn arb_损伤值表() -> impl Strategy<Value = HashMap<损伤状态类型, u32>> {
        prop::collection::hash_map(arb_损伤状态类型(), 0u32..=120u32, 0..=5)
    }

    // Feature: battle-system, Property: 更新生灵战斗结果 round-trip
    // **Validates: Requirements 3.5, 3.6**
    proptest! {
        #[test]
        fn prop_更新生灵战斗结果_round_trip(
            成长阶段 in arb_成长阶段(),
            成长度 in 0u32..=90u32,
            损伤值表 in arb_损伤值表(),
            模板编号 in 1u32..=100u32,
        ) {
            let 连接 = 测试数据库();
            let 用户id = 插入测试用户(&连接, &format!("user_{}@test.com", 模板编号));
            let 实例 = 生灵实例数据库::插入生灵(&连接, 用户id, 模板编号).unwrap();

            // 调用更新
            战斗数据库::更新生灵战斗结果(
                &连接,
                实例.实例id,
                &成长阶段,
                成长度,
                &损伤值表,
            ).unwrap();

            // 查询并验证
            let 查询结果 = 生灵实例数据库::查询生灵详情(&连接, 实例.实例id, 用户id).unwrap();
            prop_assert!(查询结果.is_some(), "查询结果不应为 None");
            let 生灵 = 查询结果.unwrap();

            prop_assert_eq!(&生灵.成长阶段, &成长阶段, "成长阶段应一致");
            prop_assert_eq!(生灵.成长度, 成长度, "成长度应一致");
            prop_assert_eq!(生灵.损伤值表, 损伤值表, "损伤值表应一致");
        }
    }

    // 单元测试：携行队伍超过 6 只时返回错误
    #[test]
    fn test_更新携行队伍_超出上限() {
        let 连接 = 测试数据库();
        let 用户id = 插入测试用户(&连接, "test@test.com");
        let 列表 = vec![1u64, 2, 3, 4, 5, 6, 7];
        let 结果 = 战斗数据库::更新携行队伍(&连接, 用户id, &列表);
        assert!(结果.is_err(), "超出 6 只应返回错误");
    }

    // 单元测试：携行队伍查询 round-trip
    #[test]
    fn test_携行队伍_round_trip() {
        let 连接 = 测试数据库();
        let 用户id = 插入测试用户(&连接, "team@test.com");

        // 新用户默认携行队伍为空列表
        let 结果 = 战斗数据库::查询携行队伍(&连接, 用户id).unwrap();
        assert_eq!(结果, Some(vec![]));

        // 写入后读取一致
        let 列表 = vec![10u64, 20, 30];
        战斗数据库::更新携行队伍(&连接, 用户id, &列表).unwrap();
        let 读取 = 战斗数据库::查询携行队伍(&连接, 用户id).unwrap().unwrap();
        assert_eq!(读取, 列表);
    }
}
