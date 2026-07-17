//! 数据库层：SQLite 用户存储（r2d2 连接池）

use std::path::Path;
use rusqlite::params;
use r2d2::Pool;
use r2d2_sqlite::SqliteConnectionManager;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::common::types::{错误类型, 结果, 用户信息, 生灵实例, 成长阶段};
use crate::server::creature_db::生灵实例数据库;

/// 数据库中的完整用户记录（含密码哈希，仅服务端内部使用）
#[derive(Debug, Clone)]
pub struct 用户记录 {
    pub id: i64,
    pub 邮箱: String,
    pub 昵称: String,
    pub 密码哈希: String,
    pub 创建时间: i64,
}

impl From<用户记录> for 用户信息 {
    fn from(记录: 用户记录) -> Self {
        用户信息 {
            id: 记录.id as u64,
            昵称: 记录.昵称,
            创建时间: 记录.创建时间,
        }
    }
}

/// 数据库层，使用 r2d2 连接池管理多个 SQLite 连接
pub struct 数据库 {
    连接池: Pool<SqliteConnectionManager>,
}

const 建表语句: &str = "
    CREATE TABLE IF NOT EXISTS 用户 (
        id          INTEGER PRIMARY KEY AUTOINCREMENT,
        邮箱        TEXT    NOT NULL UNIQUE,
        昵称        TEXT    NOT NULL DEFAULT '',
        密码哈希    TEXT    NOT NULL,
        创建时间    INTEGER NOT NULL,
        携行队伍    TEXT    NOT NULL DEFAULT 'ids = []'
    );
    CREATE TABLE IF NOT EXISTS 生灵 (
        id          INTEGER PRIMARY KEY AUTOINCREMENT,
        用户id      INTEGER NOT NULL REFERENCES 用户(id),
        模板编号    INTEGER NOT NULL,
        昵称        TEXT,
        成长阶段    TEXT NOT NULL DEFAULT '蛋',
        成长度      INTEGER NOT NULL DEFAULT 0,
        常用技巧    TEXT NOT NULL DEFAULT 'ids = []'
    );
    CREATE TABLE IF NOT EXISTS 待捕获生灵 (
        用户id INTEGER NOT NULL, 战斗id INTEGER NOT NULL,
        模板编号 INTEGER NOT NULL, 创建时间 INTEGER NOT NULL,
        PRIMARY KEY (用户id, 战斗id)
    )
";

impl 数据库 {
    fn 初始化表(&self) -> 结果<()> {
        let 连接 = self.获取连接()?;
        连接.execute_batch(建表语句)
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;

        // 迁移：为已有数据库添加 孵化进度 列（忽略列已存在的错误）
        let _ = 连接.execute_batch(
            "ALTER TABLE 生灵 ADD COLUMN 孵化进度 INTEGER NOT NULL DEFAULT 0;"
        );

        // 迁移：为已有数据库添加 天赋值、练习度、喜好、常用技巧 列
        生灵实例数据库::迁移生灵表(&连接)?;

        // 迁移：为已有数据库添加 携行队伍 列
        let _ = 连接.execute_batch(
            "ALTER TABLE 用户 ADD COLUMN 携行队伍 TEXT NOT NULL DEFAULT 'ids = []';"
        );

        // 新增：探索数据库四张表
        连接.execute_batch(crate::server::exploration_db::探索数据库::建表语句())
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;

        Ok(())
    }

    pub fn 获取连接(&self) -> 结果<r2d2::PooledConnection<SqliteConnectionManager>> {
        self.连接池.get().map_err(|e| 错误类型::数据库错误(e.to_string()))
    }

    /// 打开或创建数据库文件，自动建表
    pub fn 打开(路径: &str) -> 结果<Self> {
        // 自动创建 data/ 目录
        if let Some(父目录) = Path::new(路径).parent() {
            if !父目录.as_os_str().is_empty() {
                std::fs::create_dir_all(父目录)
                    .map_err(|e| 错误类型::数据库错误(e.to_string()))?;
            }
        }

        let 管理器 = SqliteConnectionManager::file(路径);
        let 池 = Pool::builder()
            .max_size(8)
            .build(管理器)
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;

        let db = Self { 连接池: 池 };
        db.初始化表()?;
        Ok(db)
    }

    /// 创建内存数据库（仅用于测试）
    pub fn 内存数据库() -> 结果<Self> {
        let 管理器 = SqliteConnectionManager::memory();
        let 池 = Pool::builder()
            .max_size(1)
            .build(管理器)
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;

        let db = Self { 连接池: 池 };
        db.初始化表()?;
        Ok(db)
    }

    /// 插入新用户，返回含自增 id 的完整用户记录；邮箱重复时返回错误
    pub fn 插入用户(&self, 邮箱: &str, 密码哈希: &str) -> 结果<用户记录> {
        let 创建时间 = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;

        let 连接 = self.获取连接()?;
        let 执行结果 = 连接.execute(
            "INSERT INTO 用户 (邮箱, 昵称, 密码哈希, 创建时间) VALUES (?1, '', ?2, ?3)",
            params![邮箱, 密码哈希, 创建时间],
        );

        match 执行结果 {
            Ok(_) => {
                let id = 连接.last_insert_rowid();
                Ok(用户记录 {
                    id,
                    邮箱: 邮箱.to_string(),
                    昵称: String::new(),
                    密码哈希: 密码哈希.to_string(),
                    创建时间,
                })
            }
            Err(rusqlite::Error::SqliteFailure(err, _))
                if err.extended_code == 2067 || err.code == rusqlite::ErrorCode::ConstraintViolation =>
            {
                Err(错误类型::用户名已存在)
            }
            Err(e) => Err(错误类型::数据库错误(e.to_string())),
        }
    }

    /// 按邮箱查询用户记录，不存在时返回 None
    pub fn 查询用户(&self, 邮箱: &str) -> 结果<Option<用户记录>> {
        let 连接 = self.获取连接()?;
        let mut 语句 = 连接
            .prepare("SELECT id, 邮箱, 昵称, 密码哈希, 创建时间 FROM 用户 WHERE 邮箱 = ?1")
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;

        let mut 行迭代器 = 语句
            .query_map(params![邮箱], |行| {
                Ok(用户记录 {
                    id: 行.get(0)?,
                    邮箱: 行.get(1)?,
                    昵称: 行.get(2)?,
                    密码哈希: 行.get(3)?,
                    创建时间: 行.get(4)?,
                })
            })
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;

        match 行迭代器.next() {
            Some(Ok(记录)) => Ok(Some(记录)),
            Some(Err(e)) => Err(错误类型::数据库错误(e.to_string())),
            None => Ok(None),
        }
    }

    /// 删除指定用户（按邮箱），用户不存在时不报错（幂等）
    pub fn 删除用户(&self, 邮箱: &str) -> 结果<()> {
        let 连接 = self.获取连接()?;
        连接
            .execute("DELETE FROM 用户 WHERE 邮箱 = ?1", params![邮箱])
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        Ok(())
    }

    /// 更新用户昵称
    pub fn 更新昵称(&self, 邮箱: &str, 昵称: &str) -> 结果<()> {
        let 连接 = self.获取连接()?;
        连接
            .execute("UPDATE 用户 SET 昵称 = ?1 WHERE 邮箱 = ?2", params![昵称, 邮箱])
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        Ok(())
    }

    pub fn 插入生灵(&self, 用户id: u64, 模板编号: u32) -> 结果<生灵实例> {
        let 连接 = self.获取连接()?;
        生灵实例数据库::插入生灵(&连接, 用户id, 模板编号)
    }

    pub fn 记录待捕获生灵(&self, 用户id: u64, 战斗id: u64, 模板编号: u32) -> 结果<()> {
        let mut 连接 = self.获取连接()?;
        let 时间戳 = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() as i64;
        let 事务 = 连接.transaction().map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        事务.execute("DELETE FROM 待捕获生灵 WHERE 用户id=?1", params![用户id as i64])
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        事务.execute("INSERT INTO 待捕获生灵 (用户id,战斗id,模板编号,创建时间) VALUES (?1,?2,?3,?4)",
            params![用户id as i64, 战斗id as i64, 模板编号, 时间戳])
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        事务.commit().map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        Ok(())
    }

    pub fn 查询待捕获生灵(&self, 用户id: u64) -> 结果<Option<(u64, u32)>> {
        let 连接 = self.获取连接()?;
        match 连接.query_row("SELECT 战斗id,模板编号 FROM 待捕获生灵 WHERE 用户id=?1 ORDER BY 创建时间 DESC LIMIT 1",
            params![用户id as i64], |行| Ok((行.get::<_, i64>(0)? as u64, 行.get::<_, u32>(1)?))) {
            Ok(v) => Ok(Some(v)), Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(错误类型::数据库错误(e.to_string()))
        }
    }

    pub fn 处理战后捕获(&self, 用户id: u64, 战斗id: u64, 接受: bool) -> 结果<Option<生灵实例>> {
        let mut 连接 = self.获取连接()?;
        let 事务 = 连接.transaction().map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        let 模板编号 = 事务.query_row("SELECT 模板编号 FROM 待捕获生灵 WHERE 用户id=?1 AND 战斗id=?2",
            params![用户id as i64, 战斗id as i64], |行| 行.get::<_, u32>(0))
            .map_err(|e| match e { rusqlite::Error::QueryReturnedNoRows => 错误类型::数据库错误("捕获资格不存在或已使用".to_string()),
                _ => 错误类型::数据库错误(e.to_string()) })?;
        let 实例 = if 接受 { Some(生灵实例数据库::插入生灵(&事务, 用户id, 模板编号)?) } else { None };
        事务.execute("DELETE FROM 待捕获生灵 WHERE 用户id=?1 AND 战斗id=?2", params![用户id as i64, 战斗id as i64])
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        事务.commit().map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        Ok(实例)
    }

    pub fn 查询用户生灵列表(&self, 用户id: u64) -> 结果<Vec<生灵实例>> {
        let 连接 = self.获取连接()?;
        生灵实例数据库::查询用户生灵列表(&连接, 用户id)
    }

    pub fn 查询生灵详情(&self, 实例id: u64, 用户id: u64) -> 结果<Option<生灵实例>> {
        let 连接 = self.获取连接()?;
        生灵实例数据库::查询生灵详情(&连接, 实例id, 用户id)
    }

    pub fn 更新生灵成长(&self, 实例id: u64, 成长阶段: &成长阶段, 成长度: u32) -> 结果<()> {
        let 连接 = self.获取连接()?;
        生灵实例数据库::更新生灵成长(&连接, 实例id, 成长阶段, 成长度)
    }

    pub fn 更新生灵昵称(&self, 实例id: u64, 昵称: &str) -> 结果<()> {
        let 连接 = self.获取连接()?;
        连接.execute("UPDATE 生灵 SET 昵称 = ?1 WHERE id = ?2",
            rusqlite::params![昵称, 实例id as i64],
        ).map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        Ok(())
    }

    pub fn 更新生灵常用技巧(&self, 实例id: u64, 常用技巧: &[u32]) -> 结果<()> {
        let 连接 = self.获取连接()?;
        let toml_str = format!("ids = {:?}", 常用技巧);
        连接.execute("UPDATE 生灵 SET 常用技巧 = ?1 WHERE id = ?2",
            rusqlite::params![toml_str, 实例id as i64],
        ).map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        Ok(())
    }

    /// 获取底层连接（供战斗数据库等模块使用）
    pub fn 连接(&self) -> 结果<r2d2::PooledConnection<SqliteConnectionManager>> {
        self.获取连接()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    // Feature: ux-improvements, Property 2: 创建时间字段传递完整性
    // **Validates: Requirements 2.1**
    proptest! {
        #[test]
        fn prop_用户记录转换保留创建时间(
            id in 1i64..=i64::MAX,
            创建时间 in 0i64..=i64::MAX,
            昵称 in ".*",
        ) {
            let 记录 = 用户记录 { id, 邮箱: "a@b.com".to_string(), 昵称, 密码哈希: "h".to_string(), 创建时间 };
            let 信息 = 用户信息::from(记录.clone());
            prop_assert_eq!(信息.创建时间, 记录.创建时间);
        }
    }

    #[allow(dead_code)]
    fn _bug_condition_compile_check() {
        let _ = 用户信息 {
            id: 1,
            昵称: "test".to_string(),
            创建时间: 0,
        };

        let _ = 用户记录 {
            id: 1,
            邮箱: "a@b.com".to_string(),
            昵称: "test".to_string(),
            密码哈希: "hash".to_string(),
            创建时间: 0,
        };

        let 记录 = 用户记录 {
            id: 1,
            邮箱: "a@b.com".to_string(),
            昵称: "test".to_string(),
            密码哈希: "hash".to_string(),
            创建时间: 0,
        };
        let 信息: 用户信息 = 记录.into();
        let _ = 信息.id;
        let _ = 信息.昵称;
    }

    #[test]
    fn test_建表语句_不含等级经验列() {
        assert!(!建表语句.contains("等级"), "建表语句不应包含等级列，但当前仍存在");
        assert!(!建表语句.contains("经验"), "建表语句不应包含经验列，但当前仍存在");
    }

    #[test]
    fn test_插入用户_返回核心字段() {
        let db = 数据库::内存数据库().unwrap();
        let 记录 = db.插入用户("test@example.com", "hashed_pw").unwrap();
        assert!(记录.id > 0, "id 应大于 0");
        assert_eq!(记录.邮箱, "test@example.com");
        assert_eq!(记录.昵称, "");
        assert_eq!(记录.密码哈希, "hashed_pw");
        assert!(记录.创建时间 > 0, "创建时间应大于 0");
    }

    #[test]
    fn test_查询用户_返回核心字段() {
        let db = 数据库::内存数据库().unwrap();
        db.插入用户("query@example.com", "hashed_pw").unwrap();
        let 记录 = db.查询用户("query@example.com").unwrap().unwrap();
        assert!(记录.id > 0);
        assert_eq!(记录.邮箱, "query@example.com");
        assert_eq!(记录.密码哈希, "hashed_pw");
        assert!(记录.创建时间 > 0);
    }

    #[test]
    fn test_用户记录转换用户信息_核心字段正确() {
        let db = 数据库::内存数据库().unwrap();
        db.插入用户("conv@example.com", "hashed_pw").unwrap();
        db.更新昵称("conv@example.com", "测试昵称").unwrap();
        let 记录 = db.查询用户("conv@example.com").unwrap().unwrap();
        let 信息 = 用户信息::from(记录.clone());
        assert_eq!(信息.id, 记录.id as u64, "id 应正确映射");
        assert_eq!(信息.昵称, "测试昵称", "昵称应正确映射");
    }

    #[test]
    fn test_db_pool_init_ok() {
        let db = 数据库::内存数据库().expect("内存数据库初始化应成功");
        let rec = db.插入用户("pool_test@example.com", "hashed_pw")
            .expect("插入用户应成功");
        assert!(rec.id > 0);
        let q = db.查询用户("pool_test@example.com").expect("查询应成功");
        assert!(q.is_some());
        assert_eq!(q.unwrap().邮箱, "pool_test@example.com");
    }

    #[test]
    fn test_db_pool_concurrent_ok() {
        use std::sync::Arc;
        use std::thread;
        let db = Arc::new(数据库::内存数据库().expect("内存数据库初始化应成功"));
        db.插入用户("concurrent@example.com", "hashed_pw").expect("插入应成功");
        let mut handles = Vec::new();
        for i in 0..4 {
            let db2 = Arc::clone(&db);
            handles.push(thread::spawn(move || {
                let r = db2.查询用户("concurrent@example.com");
                assert!(r.is_ok(), "thread {} should succeed", i);
            }));
        }
        for h in handles { h.join().expect("线程应正常结束"); }
    }

    #[test]
    fn test_待捕获资格只保留最新一场战斗() {
        let db = 数据库::内存数据库().expect("内存数据库初始化应成功");
        db.记录待捕获生灵(7, 1001, 79).unwrap();
        db.记录待捕获生灵(7, 1002, 86).unwrap();

        assert_eq!(db.查询待捕获生灵(7).unwrap(), Some((1002, 86)));
        assert!(db.处理战后捕获(7, 1001, true).is_err(), "旧战斗资格应已失效");
    }

    #[test]
    fn test_战后捕获资格只能领取一次() {
        let db = 数据库::内存数据库().expect("内存数据库初始化应成功");
        let 用户id = db.插入用户("capture@example.com", "hashed_pw").unwrap().id as u64;
        db.记录待捕获生灵(用户id, 2001, 47).unwrap();

        let 实例 = db.处理战后捕获(用户id, 2001, true).unwrap().expect("接受后应生成生灵");
        assert_eq!(实例.模板编号, 47);
        assert_eq!(db.查询用户生灵列表(用户id).unwrap().len(), 1);
        assert!(db.处理战后捕获(用户id, 2001, true).is_err(), "重复领取必须失败");
        assert_eq!(db.查询用户生灵列表(用户id).unwrap().len(), 1);
    }
}
