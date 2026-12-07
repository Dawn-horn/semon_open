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

/// ★ `t210`（`VULN-017`）：读某表当前列名（`PRAGMA table_info`）—— **迁移判据的唯一读侧实现**。
/// 表不存在 ⇒ 返回**空**列名表（`PRAGMA table_info` 对缺表**不报错**）。
/// 体例与 `生灵实例数据库::迁移生灵表`（`PRAGMA table_info(生灵)` ＋ `query_map` ＋ `行.get::<_, String>(1)`）
/// **同一套**（`P-15`：不另立第二套迁移写法）。
fn 表列名(连接: &rusqlite::Connection, 表: &str) -> 结果<Vec<String>> {
    let mut 语句 = 连接
        .prepare(&format!("PRAGMA table_info({})", 表))
        .map_err(|e| 错误类型::数据库错误(e.to_string()))?;
    let 列名列表: Vec<String> = 语句
        .query_map([], |行| 行.get::<_, String>(1))
        .map_err(|e| 错误类型::数据库错误(e.to_string()))?
        .filter_map(|r| r.ok())
        .collect();
    Ok(列名列表)
}

/// ★ `t210`（`VULN-017` 的修复原语）：**先查列再 ALTER**。
/// - 列已存在 ⇒ **幂等跳过**（不 `ALTER`、不报错）⇒ 对同一个既有磁盘库重复打开稳定；
/// - 列缺失而 `ALTER` 失败 ⇒ **返回 `Err`**（原写法是 `let _ = 连接.execute_batch(…)` ⇒ **失败与成功不可区分**）。
///   ★ 取证：`sqlite3` 下 `ALTER TABLE` 的失败类别 = ① `duplicate column name`（列已存在，原写法靠"忽略"掩盖）
///   ② `no such table`（表不存在）③ `attempt to write a readonly database` / `database is locked`（权限/锁）
///   ⇒ 原写法把**这三类全部吞掉**，于是「迁移没做」只能等运行期在缺列上炸（且错误经 `e.to_string()` 直通客户端，`VULN-007`）。
/// - 为何选 `Err` 而**不是**只 `warn!`：`初始化表` 在**启动路径**上，失败后**没有任何降级路径**（缺列 ⇒ 之后每次读写该列都报错，
///   且是在**半迁移态**下服务玩家数据）；`AGENTS.md §6` 亦明说「日志里写了」不算 pass ⇒ 让它 **fail-fast** 上抛，
///   由调用方（`打开` / `内存数据库`）决定处置。这也与既有迁移（`迁移生灵表`、`确保玩家资源约束`）**同一语义**（`P-15`）。
///   成功**确实补了列**时另记一条 `log::info!`（体例照 `确保玩家资源约束` 的 `log::info!`），使"何时改过 schema"可观测。
/// - 注入面：`表` / `列定义` **只由本文件内的编译期字面量**传入（无外部输入）⇒ 无 SQL 注入面。
fn 确保列存在(连接: &rusqlite::Connection, 表: &str, 列: &str, 列定义: &str) -> 结果<()> {
    let 列名列表 = 表列名(连接, 表)?;
    if 列名列表.iter().any(|c| c == 列) {
        return Ok(());
    }
    连接
        .execute(&format!("ALTER TABLE {} ADD COLUMN {}", 表, 列定义), [])
        .map_err(|e| 错误类型::数据库错误(e.to_string()))?;
    log::info!("{} 补列 {}（VULN-017 迁移）", 表, 列);
    Ok(())
}

impl 数据库 {
    fn 初始化表(&self) -> 结果<()> {
        let 连接 = self.获取连接()?;
        连接.execute_batch(建表语句)
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;

        // ★ `t210`（`VULN-017` 修复 1/2）：**删除**原 `let _ = 连接.execute_batch("ALTER TABLE 生灵
        // ADD COLUMN 孵化进度 …")` —— 该列已由**紧接其下**的 `迁移生灵表` 用**同一套** `PRAGMA table_info`
        // 守卫式迁移负责（先查列、缺才 ALTER、失败 `map_err` 上抛）。
        //   ① 两处并存 = 「同一列、两处迁移」⇒ 正是 `VULN-017` 的同族成因（记录与代码不同步）；
        //   ② 删除后该列仍有**唯一实现**（`P-15`），且失败**可观测**（`Err` 经 `初始化表` → `打开`）。
        // 迁移：为已有数据库添加 损伤值、经验值、孵化进度、天赋值、练习度、喜好、常用技巧 列
        生灵实例数据库::迁移生灵表(&连接)?;

        // ★ `t210`（`VULN-017` 修复 2/2）：**先查列再 ALTER**（原写法 `let _ = 连接.execute_batch(…)`
        // ⇒ 失败被静默吞掉、与成功不可区分）；现在失败 ⇒ `Err`（fail-fast），不再降级为"带病运行"。
        确保列存在(
            &连接,
            "用户",
            "携行队伍",
            "携行队伍 TEXT NOT NULL DEFAULT 'ids = []'",
        )?;

        // 新增：探索数据库四张表
        连接.execute_batch(crate::server::exploration_db::探索数据库::建表语句())
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;

        // ★ t190（VULN-003 修复 3 / VULN-005 修复 2）：把「能源总量」的 NOT NULL ＋ CHECK
        // **补到已存在的旧库上**（`CREATE TABLE IF NOT EXISTS` 对已存在表不生效 ⇒ 必须显式迁移），
        // 并把历史污染行（`NULL`）**计数告警**后按 0.0 搬入新表（读侧另有 `查询能源总量` 的
        // "NULL ⇒ 0.0 ＋ warn!" 兜底）。幂等：已带约束的库直接返回。
        crate::server::exploration_db::探索数据库::确保玩家资源约束(&连接)?;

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

        // ★ `t3`（`A-5`）：**写连接**一律经单一登记源 ⇒ 池里每条连接建出来就带 `foreign_keys = ON`
        //（`r2d2_sqlite 0.33` 的 `with_init`：`Fn(&mut Connection) -> rusqlite::Result<()>`）。
        let 管理器 = SqliteConnectionManager::file(路径).with_init(|连接| 应用连接设置(连接));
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
        let 管理器 = SqliteConnectionManager::memory().with_init(|连接| 应用连接设置(连接));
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

/// ★ `t3`（`A-5` 根治）：**`PRAGMA foreign_keys` 的单一登记源**（`okf/技术债/台账.md §3.6 A-5`）。
///
/// **为什么必须唯一**：`PRAGMA foreign_keys` 是**每连接**开关 —— SQLite 的默认值是 **OFF**，
/// 而建表语句里**已声明** `REFERENCES`（本文件 `生灵.用户id → 用户(id)`；`creature_db.rs` 同形）
/// ⇒ **约束写了但不设防**。开关散落成 N 处 ⇒ 同一份 schema 在**部分连接**上被强制、在另一些上不强制
/// —— 那比"完全不开启"**更坏**（不可预测 ＋ 无单一改动点）。⇒ 全仓**生产写连接**一律经本函数。
///
/// **口径（预注册，`P-23`）**：**可执行形态**的 `PRAGMA foreign_keys`（即 `execute_batch` 的实参字面）
/// 在本文件**生产段**出现次数 **恰 1**；★ 文档注释里的提及**不计入**该口径（宽/窄两口径都在检查件里报）。
/// **豁免（有理由）**：以 `SQLITE_OPEN_READ_ONLY` 打开的连接（`creature_db.rs` 的模板缓存、
/// `star_region_db.rs` 的星域缓存）**不可能**产生外键违例 ⇒ 不接线；★ 该豁免**点名在册**，不是遗漏。
/// **判据** = `docs/audit/checks-82/a5-fk-t36.check.js`（把本函数体改空/删掉 ⇒ **必须红**）。
pub(crate) fn 应用连接设置(连接: &rusqlite::Connection) -> rusqlite::Result<()> {
    连接.execute_batch("PRAGMA foreign_keys = ON;")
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

    // ★ `P-7` 补件（`t292`）· 本行 `dead_code` 豁免的三件：
    //   ① 归属人 = `N7`（`T-31` 清理单，**待派**；★ 在册 = `docs/audit/10-安全与技术债收口总纲.md` 的待建单队列行，`inScope` 含本文件）
    //   ② 到期里程碑 = `N7` 落地时；判据 = 本夹具转为真正的测试用例（带 `test` 属性 ⇒ 引用 ≥1）
    //      或被删除（且全量用例数的变化被显式登记）
    //   ③ 为何不能立即删／接上：它在 `cfg(test)` 模块内但**不是**测试用例 —— 探针名**两段拼接**
    //      （★ 写整串的话**本注释自身就会命中**，读数会从 1 被污染成 2）：`rg -c '_bug_'` 接
    //      `condition_compile_check` 拼出的整串 ⇒ **1 命中行** = 函数**定义自身**（引用 0）
    //      ⇒ 删了会失去「`用户信息`／`用户记录` 字面量字段齐全」这一**编译期哨兵**；而改成测试用例
    //      就会**增加全量用例数**（本波 `failed = 0` 口径之外的变化，须随 `N7` 显式登记）
    //      ⇒ 两点都不是本补件能单独裁的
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

    // ── ★ `t210`（`VULN-017`）：既有磁盘库 → 迁移 → 断言列齐全 ＋ 判别力对照 ──────────────

    /// **旧 schema**（迁移前形态，`当时形态·非要求`）：`用户` 无 `携行队伍`；
    /// `生灵` 无 `孵化进度`，也无 `迁移生灵表` 负责的 损伤值/经验值/天赋值/练习度/喜好。
    const 旧schema_t210: &str = "
        CREATE TABLE IF NOT EXISTS 用户 (
            id          INTEGER PRIMARY KEY AUTOINCREMENT,
            邮箱        TEXT    NOT NULL UNIQUE,
            昵称        TEXT    NOT NULL DEFAULT '',
            密码哈希    TEXT    NOT NULL,
            创建时间    INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS 生灵 (
            id          INTEGER PRIMARY KEY AUTOINCREMENT,
            用户id      INTEGER NOT NULL REFERENCES 用户(id),
            模板编号    INTEGER NOT NULL,
            昵称        TEXT,
            成长阶段    TEXT NOT NULL DEFAULT '蛋',
            成长度      INTEGER NOT NULL DEFAULT 0,
            常用技巧    TEXT NOT NULL DEFAULT 'ids = []'
        )
    ";

    /// 迁移完成后必须齐全的列（`用户` 全列 ＝ 建表 5 列 ＋ 迁移 1 列）
    const 期望列_用户_t210: [&str; 6] = ["id", "邮箱", "昵称", "密码哈希", "创建时间", "携行队伍"];
    /// 迁移完成后必须齐全的列（`生灵` 全列 ＝ 建表 7 列 ＋ `迁移生灵表` 6 列）
    const 期望列_生灵_t210: [&str; 13] = [
        "id", "用户id", "模板编号", "昵称", "成长阶段", "成长度", "常用技巧",
        "损伤值", "经验值", "孵化进度", "天赋值", "练习度", "喜好",
    ];

    /// 独立临时库路径（并行测试**不得**共用同一文件；体例照 `exploration_db` 的 `VULN005` 用例）
    fn 临时库路径_t210(标记: &str) -> String {
        std::env::temp_dir()
            .join(format!(
                "semon-t210-{}-{}-{}.db",
                标记,
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .subsec_nanos()
            ))
            .to_string_lossy()
            .to_string()
    }

    /// ★ `VULN-017` 审计原文要求的那个测试：**既有磁盘库（旧 schema）打开 → 迁移 → 断言列齐全**。
    /// 并覆盖：**老数据不丢**、**新增列取到默认值**、**同一既有磁盘库重复打开 ⇒ 不重复 ALTER / 不报错 / 列集合稳定**。
    #[test]
    fn test_旧schema磁盘库_打开迁移后列齐全且数据不丢且重复打开稳定() {
        let 路径 = 临时库路径_t210("旧schema");

        // ① 造「既有磁盘库」：旧 schema ＋ 两行老数据
        {
            let 连接 = rusqlite::Connection::open(&路径).expect("应能建临时库");
            连接.execute_batch(旧schema_t210).expect("应能建旧 schema");
            连接
                .execute(
                    "INSERT INTO 用户 (邮箱, 昵称, 密码哈希, 创建时间) VALUES ('t210@example.com', '老用户', 'h', 1)",
                    [],
                )
                .expect("应能写老用户行");
            连接
                .execute(
                    "INSERT INTO 生灵 (用户id, 模板编号, 成长阶段, 成长度, 常用技巧) VALUES (1, 7, '蛋', 0, 'ids = []')",
                    [],
                )
                .expect("应能写老生灵行");
        }

        // ② 判别力对照（对照臂 = **不迁移**）：同一个「列齐全」判据此时必须为**假**
        {
            let 连接 = rusqlite::Connection::open(&路径).expect("应能再开");
            assert!(
                !表列名(&连接, "用户").unwrap().iter().any(|c| c == "携行队伍"),
                "未迁移的旧库不应有 用户.携行队伍 —— 否则本测试的列断言恒真（`AGENTS.md §3`）"
            );
            assert!(
                !表列名(&连接, "生灵").unwrap().iter().any(|c| c == "孵化进度"),
                "未迁移的旧库不应有 生灵.孵化进度 —— 否则本测试的列断言恒真（`AGENTS.md §3`）"
            );
        }

        // ③ 打开（= `初始化表` = 迁移）⇒ 断言列齐全
        let 列_用户_首次 = {
            let db = 数据库::打开(&路径).expect("打开旧库应成功");
            let 连接 = db.获取连接().expect("应能取连接");
            let 列_用户 = 表列名(&连接, "用户").unwrap();
            let 列_生灵 = 表列名(&连接, "生灵").unwrap();
            println!("[t210] 迁移后 用户 列 = {:?}", 列_用户);
            println!("[t210] 迁移后 生灵 列 = {:?}", 列_生灵);
            for 列 in 期望列_用户_t210 {
                assert!(列_用户.iter().any(|c| c == 列), "用户 缺列：{}", 列);
            }
            for 列 in 期望列_生灵_t210 {
                assert!(列_生灵.iter().any(|c| c == 列), "生灵 缺列：{}", 列);
            }

            // ④ 老数据不丢 ＋ 新增列取到默认值
            let (邮箱, 携行队伍): (String, String) = 连接
                .query_row(
                    "SELECT 邮箱, 携行队伍 FROM 用户 WHERE 邮箱 = 't210@example.com'",
                    [],
                    |行| Ok((行.get(0)?, 行.get(1)?)),
                )
                .expect("老用户行应仍在");
            assert_eq!(邮箱, "t210@example.com");
            assert_eq!(携行队伍, "ids = []", "新增列的默认值应生效");
            let (模板编号, 孵化进度): (i64, i64) = 连接
                .query_row(
                    "SELECT 模板编号, 孵化进度 FROM 生灵 WHERE 用户id = 1",
                    [],
                    |行| Ok((行.get(0)?, 行.get(1)?)),
                )
                .expect("老生灵行应仍在");
            assert_eq!(模板编号, 7);
            assert_eq!(孵化进度, 0, "新增列的默认值应生效");
            列_用户
        };

        // ⑤ 幂等：**同一个既有磁盘库**重复打开 ⇒ 不报错（若守卫失效，第二次 `ALTER` 会「列已存在」并经 `Err` 冒出）、列集合稳定
        let db2 = 数据库::打开(&路径).expect("重复打开应成功（守卫必须跳过重复 ALTER）");
        {
            let 连接2 = db2.获取连接().expect("应能取连接");
            let 列_用户_再次 = 表列名(&连接2, "用户").unwrap();
            assert_eq!(列_用户_首次, 列_用户_再次, "重复打开后列集合必须稳定");
        }
        drop(db2);
        for 后缀 in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{}", 路径, 后缀));
        }
    }

    /// ★ `t210`（`VULN-017` 的核心判别力）：**「让 `ALTER` 失败」的注入形态** ⇒ 新原语必须 `Err`；
    /// 对照臂 = 原缺陷写法（`.ok()` 丢弃 `Err`，与原 `let _ =` **语义逐字等价**）⇒ 同一注入下返回 `Ok`。
    /// ⇒ 若有人把实现退回「静默吞掉」，本测试的第一条断言**变红**。
    #[test]
    fn test_判别力对照_alter失败必须上报err而非静默吞掉() {
        let 连接 = rusqlite::Connection::open_in_memory().expect("应能建内存库");

        // 注入形态：对**不存在的表**走同一迁移原语 ⇒ `PRAGMA table_info` 返回空 ⇒ 必走 ALTER ⇒ 必失败
        let 注入结果 = 确保列存在(&连接, "t210不存在的表", "x", "x TEXT NOT NULL DEFAULT ''");
        assert!(
            注入结果.is_err(),
            "ALTER 失败必须上报为 Err —— 若退回 `let _ =` 式静默吞掉，这里会变 Ok ⇒ 本断言变红"
        );

        // 判别力对照（对照臂 = 原缺陷写法）：同一注入 ⇒ 返回 Ok，失败与成功不可区分
        fn 旧写法_静默吞掉(连接: &rusqlite::Connection) -> 结果<()> {
            // `std::mem::drop` = **显式丢弃** `Err`（与原 `let _ = 连接.execute_batch(…)` **语义等价**：
            // 两者都不看 `Err`、都让调用方无法区分失败与成功）
            std::mem::drop(
                连接
                    .execute_batch("ALTER TABLE t210不存在的表 ADD COLUMN x TEXT NOT NULL DEFAULT '';"),
            );
            Ok(())
        }
        assert!(
            旧写法_静默吞掉(&连接).is_ok(),
            "旧写法必须表现为 Ok（缺陷可复现：这就是「静默吞错」）"
        );

        // 反恒真：那次 ALTER 确实失败（表不存在 ⇒ 列名表为空）⇒ 对照臂的 Ok 是「吞掉」而非「无事可做」
        assert!(
            表列名(&连接, "t210不存在的表").unwrap().is_empty(),
            "表不存在 ⇒ 列名表必为空（证明注入形态真的让 ALTER 失败）"
        );
    }

    /// ★ `t210`：**守卫不是装饰** —— 列已存在时无守卫的 `ALTER` 会失败
    /// （这正是「重复打开同一个既有磁盘库」必须幂等、以及原写法要靠"忽略错误"才不炸的原因）。
    #[test]
    fn test_判别力对照_无守卫的重复alter必然失败() {
        let 连接 = rusqlite::Connection::open_in_memory().expect("应能建内存库");
        连接.execute_batch("CREATE TABLE t210 (id INTEGER);").unwrap();

        // 走原语两次：第二次必须被守卫**跳过**（幂等、无错）
        确保列存在(&连接, "t210", "x", "x TEXT NOT NULL DEFAULT ''").expect("首次补列应成功");
        assert!(表列名(&连接, "t210").unwrap().iter().any(|c| c == "x"));
        确保列存在(&连接, "t210", "x", "x TEXT NOT NULL DEFAULT ''").expect("重复补列必须幂等成功");

        // 对照臂：**无守卫**的第二次 ALTER（= 原缺陷写法去掉吞错）⇒ 必失败
        let 无守卫第二次 = 连接.execute(
            "ALTER TABLE t210 ADD COLUMN x TEXT NOT NULL DEFAULT ''",
            [],
        );
        assert!(
            无守卫第二次.is_err(),
            "列已存在时无守卫 ALTER 必失败 ⇒ 证明「先查列」有效；也说明第二次打开若丢掉守卫就会报错"
        );
    }

    // ── ★ t289：源码级「禁止持连接再取」检查（线索段 ＋ 判决段；两段都不依赖运行环境）────────────
    //
    // 根因（来源 = `t281` 现场，**已由环证成**）：`db.rs::内存数据库` 的池 `max_size(1)`
    // ＋ `r2d2` 默认 `connection_timeout = 30 s` ⇒ **持连接再取**必然等满 30 s
    // （全量耗时 30.26 s ⇒ 5.19 s 的根因）。本检查把该根因做成**源码级可判**，
    // 使它换个写法回来时**当场变红**：
    //   ① 线索段：同一 `fn` 段内取用点 ≥ 2 ⇒ **逐处点名**（只作线索，不当判决）；
    //   ② 判决段：第二个取用点之前**必须**「`drop(<首个绑定>)`」或「首个取用点所在块已闭合」。
    //
    // 口径（预注册，`P-16`；判定面规模见下）：
    //   · 判定面 = **本文件**（`include_str!`）的**顶层 `fn` 段**（嵌套 `fn` 归其外层段）；
    //   · 取用点 = 代码位上的**取用针**的**调用**（针 = `获取` ＋ `连接(`、`.` ＋ `连接(` 两形态，
    //     分段拼接而成）；`fn <名>(` 这一类**定义**不算；
    //   · 代码位 = 跳过 `"…"` 字符串字面量、`'x'` / `'\n'` / `'\''` 字符（字节）字面量与
    //     `//` 行注释后的字符流 ⇒ 本检查**自身的针串与断言文案不会把自己数进去**
    //     （`AGENTS.md §3`「判定面不得包含判据自身源码里的字面」）；
    //   · 形态：`A`（`let <名> = …` 绑定 ⇒ 需判决）／`B`（取用点自身即整条语句或尾表达式 ⇒
    //     不当场持有）／`C`（嵌在更大表达式里 ⇒ **不可判**，登记在册、不判）。
    //   · **未覆盖（出口，不得当 pass）**：**块注释**（斜杠＋星号形态）与**原始字符串**
    //     （`r` 前缀引号形态）不在跳过之列（本文件 `当时值` 各 0 处）；「先声明后赋值」与
    //     「取用点存进容器/结构体」归形态 `C`（登记不判，`AGENTS.md §6`：降级不是 pass）。
    //   · ★ **已知边界（`t289` 独立复算当场发现，登记不静默；假红方向 = 响亮，不放行）**：
    //     首个绑定**被前移消费**（move 进函数调用／结构体）而**未**显式 `drop`、**未**出块
    //     ⇒ 本规则会判**违规**（**假红**）。出口 = 人工复核：把该处改为显式 `drop`，
    //     或把取用点收进独立块（两条正对照写法之一）。★ 本规则**不**存在"静默放行"方向。
    //
    // 预注册期望值（**开工读数**，`当时值` = 对开工副本 `D4204347…` 的独立读数，不是本检查的输出）：
    //   顶层 `fn` 段 **30**（下界断言）｜含取用点函数 **13**（下界）｜取用点 **14**（下界）
    //   ｜多取用点函数 **1**（点名为 `test_旧schema磁盘库_打开迁移后列齐全且数据不丢且重复打开稳定`）
    //   ｜违规 **0**（必须为空）｜不可判 **0**（必须为空）。
    //   ★ 规模断言取**下界**：`P-23` 只禁**收缩**（收缩即响亮失败）；增长属信息项，判决段另行把关。
    const T289_本文件源码: &str = include_str!("db.rs");

    /// 一处取用点的判定输入
    #[derive(Debug, Clone, PartialEq)]
    struct T289取用点 {
        码下标: usize,
        形态: char,
        绑定: Option<String>,
        行: usize,
    }

    #[derive(Debug, Clone, PartialEq)]
    struct T289违规 {
        函数: String,
        首个取用行: usize,
        第二个取用行: usize,
        绑定: String,
    }

    #[derive(Debug, Clone, PartialEq)]
    struct T289报告 {
        段数: usize,
        含取用点函数数: usize,
        取用点总数: usize,
        线索: Vec<(String, Vec<usize>)>,
        违规: Vec<T289违规>,
        不可判: Vec<(String, usize)>,
    }

    /// ★ 分段拼接：被测文件里**不出现整串**（`AGENTS.md §3` 自指纪律）
    fn t289_针(种类: usize) -> Vec<char> {
        let 串: &str = if 种类 == 0 {
            concat!("获取", "连接(")
        } else {
            concat!(".", "连接(")
        };
        串.chars().collect()
    }

    fn t289_以针起(码: &[char], 起: usize, 针: &[char]) -> bool {
        if 针.is_empty() || 起 + 针.len() > 码.len() {
            return false;
        }
        let mut k = 0usize;
        while k < 针.len() {
            if 码[起 + k] != 针[k] {
                return false;
            }
            k += 1;
        }
        true
    }

    /// ★ `t3`（`T-36` 收口 · `S1`）：**原始串前缀**长度（`r` / `br` / `cr`）——
    /// 仅当前一字符**不是**标识符字符时成立（否则 `r#标识符` 这种**原始标识符**会被误当原始串）。
    /// 口径与 `src/common/config.rs` 的 `t265` **统一**（前缀字节并入排除区，`P-15`）。
    fn t289_原始串前缀(原: &[char], i: usize) -> Option<usize> {
        if i > 0 {
            let 前 = 原[i - 1];
            if 前.is_alphanumeric() || 前 == '_' || 前 == '\'' {
                return None;
            }
        }
        let 候选: [&[char]; 3] = [&['b', 'r'], &['c', 'r'], &['r']];
        for 前缀 in 候选 {
            let n = 前缀.len();
            if i + n <= 原.len() && &原[i..i + n] == 前缀 {
                return Some(n);
            }
        }
        None
    }

    /// ★ `t3`（`T-36` 收口 · `S1`）：**原始串终点**（语义：终结 = `"` ＋ 与前缀中 `#` 等量的 `#`）。
    /// `起` = 前缀之后的位置。未闭合 ⇒ `None`（调用方按"**不作排除**"处理并登记为不可判出口，
    /// **不得**静默当成已排除）。
    fn t289_原始串末(原: &[char], 起: usize) -> Option<usize> {
        let mut j = 起;
        let mut 井 = 0usize;
        while j < 原.len() && 原[j] == '#' {
            井 += 1;
            j += 1;
        }
        if j >= 原.len() || 原[j] != '"' {
            return None;
        }
        j += 1;
        while j < 原.len() {
            if 原[j] == '"' {
                let mut k = j + 1;
                let mut 数 = 0usize;
                while k < 原.len() && 原[k] == '#' && 数 < 井 {
                    数 += 1;
                    k += 1;
                }
                if 数 == 井 {
                    return Some(k);
                }
            }
            j += 1;
        }
        None
    }

    /// 代码位：跳过 `"…"`（保留其中的换行，行号才准）与 `//` 行注释；
    /// ★ `t3`（`T-36` 收口）**补覆盖 `S1` 的两类材料** —— **块注释**（`/` ＋ `*` 形态，**含嵌套**）
    /// 与**原始串族**（`r` / `br` / `cr` **前缀** ＋ 引号形态 ＋ 可带任意个 `#` 作定界），
    /// **前缀 ＋ 内容 ＋ 终结定界符**一并排除）。
    /// ⇒ 返回 (代码字符流, 每个代码字符在**原串**里的字符下标)。
    /// ★ **`P-23` 规模登记（收缩项）**：`S0`（本段原覆盖的 `"…"` / 字符（字节）字面量 / `//` 行注释，
    /// 规模 3）→ `S1`（＋ 块注释（含嵌套） ＋ 原始串族，规模 5）；理由 = `P-24` 附款要求
    /// 「未覆盖材料必须显式登记并另立小项」（出口 = `okf/技术债/T-36-…md §三`）；
    /// 批准者 = `captain`（`t3` 派单要求②③）；★ 项层预注册下界（段 30 / 函数 13 / 取用点 14 /
    /// 多取用点函数 1 / 违规 0 / 不可判 0）**字面不动**。
    fn t289_代码位(源码: &str) -> (Vec<char>, Vec<usize>) {
        let 原: Vec<char> = 源码.chars().collect();
        let mut 码: Vec<char> = Vec::new();
        let mut 图: Vec<usize> = Vec::new();
        let mut i = 0usize;
        while i < 原.len() {
            let c = 原[i];
            // ★ `t3`（`S1` ⑤）：原始串族 —— 必须**先于**下面的 `"…"` 分支（前缀先出现）
            if let Some(前缀长) = t289_原始串前缀(&原, i) {
                if let Some(终) = t289_原始串末(&原, i + 前缀长) {
                    let mut t = i;
                    while t < 终 {
                        if 原[t] == '\n' {
                            码.push('\n');
                            图.push(t);
                        }
                        t += 1;
                    }
                    i = 终;
                    continue;
                }
            }
            // ★ `t3`（`S1` ④）：块注释（`/` ＋ `*` 形态；Rust 语义：**可嵌套**）
            if c == '/' && i + 1 < 原.len() && 原[i + 1] == '*' {
                let 起 = i;
                let mut 深 = 0usize;
                let mut j = i;
                while j + 1 < 原.len() {
                    if 原[j] == '/' && 原[j + 1] == '*' {
                        深 += 1;
                        j += 2;
                        continue;
                    }
                    if 原[j] == '*' && 原[j + 1] == '/' {
                        深 -= 1;
                        j += 2;
                        if 深 == 0 {
                            break;
                        }
                        continue;
                    }
                    j += 1;
                }
                let 终 = if 深 == 0 { j } else { 原.len() };
                let mut t = 起;
                while t < 终 {
                    if 原[t] == '\n' {
                        码.push('\n');
                        图.push(t);
                    }
                    t += 1;
                }
                i = 终;
                continue;
            }
            if c == '"' {
                i += 1;
                while i < 原.len() {
                    if 原[i] == '\\' {
                        if i + 1 < 原.len() && 原[i + 1] == '\n' {
                            码.push('\n');
                            图.push(i + 1);
                        }
                        i += 2;
                        continue;
                    }
                    if 原[i] == '"' {
                        i += 1;
                        break;
                    }
                    if 原[i] == '\n' {
                        码.push('\n');
                        图.push(i);
                    }
                    i += 1;
                }
                continue;
            }
            if c == '/' && i + 1 < 原.len() && 原[i + 1] == '/' {
                while i < 原.len() && 原[i] != '\n' {
                    i += 1;
                }
                continue;
            }
            // 字符/字节字面量（`'x'` / `'\n'` / `'\''`）：连同其中的花括号一起跳过；
            // 生命周期（`'static` / `'_`）按普通代码字符处理
            if c == '\'' {
                let 次 = if i + 1 < 原.len() { Some(原[i + 1]) } else { None };
                if 次 == Some('\\') {
                    let mut j = i + 2;
                    while j < 原.len() && 原[j] != '\'' {
                        j += 1;
                    }
                    if j < 原.len() {
                        let mut t = i;
                        while t <= j {
                            if 原[t] == '\n' {
                                码.push('\n');
                                图.push(t);
                            }
                            t += 1;
                        }
                        i = j + 1;
                        continue;
                    }
                } else if 次.is_some() && i + 2 < 原.len() && 原[i + 2] == '\'' {
                    let mut t = i;
                    while t <= i + 2 {
                        if 原[t] == '\n' {
                            码.push('\n');
                            图.push(t);
                        }
                        t += 1;
                    }
                    i += 3;
                    continue;
                }
            }
            码.push(c);
            图.push(i);
            i += 1;
        }
        (码, 图)
    }

    fn t289_行号(原: &[char], 下标: usize) -> usize {
        let 上 = 下标.min(原.len());
        let mut 行 = 1usize;
        let mut k = 0usize;
        while k < 上 {
            if 原[k] == '\n' {
                行 += 1;
            }
            k += 1;
        }
        行
    }

    fn t289_深度(码: &[char]) -> Vec<i64> {
        let mut 深: Vec<i64> = vec![0; 码.len() + 1];
        let mut k = 0usize;
        while k < 码.len() {
            let mut d = 深[k];
            if 码[k] == '{' {
                d += 1;
            } else if 码[k] == '}' {
                d -= 1;
            }
            深[k + 1] = d;
            k += 1;
        }
        深
    }

    /// 顶层 `fn` 段：`fn ` 关键词起，用**配对定界符**取整段体（跳过整段 ⇒ 嵌套 `fn` 归其外层段）
    fn t289_函数段(码: &[char]) -> Vec<(String, usize, usize)> {
        let mut 段: Vec<(String, usize, usize)> = Vec::new();
        let mut k = 0usize;
        while k < 码.len() {
            let 是关键词 = 码[k] == 'f'
                && k + 2 < 码.len()
                && 码[k + 1] == 'n'
                && (码[k + 2] == ' ' || 码[k + 2] == '\t');
            if !是关键词 {
                k += 1;
                continue;
            }
            let mut j = k + 2;
            while j < 码.len() && 码[j].is_whitespace() {
                j += 1;
            }
            let 名起 = j;
            while j < 码.len() && (码[j].is_alphanumeric() || 码[j] == '_') {
                j += 1;
            }
            if 名起 == j {
                k += 1;
                continue;
            }
            let 名: String = 码[名起..j].iter().copied().collect();
            let mut p = j;
            while p < 码.len() && 码[p] != '{' {
                p += 1;
            }
            if p >= 码.len() {
                break;
            }
            let mut d = 0i64;
            let mut q = p;
            let mut 终 = p;
            let mut 配对 = false;
            while q < 码.len() {
                if 码[q] == '{' {
                    d += 1;
                } else if 码[q] == '}' {
                    d -= 1;
                    if d == 0 {
                        终 = q;
                        配对 = true;
                        break;
                    }
                }
                q += 1;
            }
            if !配对 {
                break;
            }
            段.push((名, p, 终));
            k = 终 + 1;
        }
        段
    }

    /// 全部取用点（代码下标；排除 `fn <名>(` 的定义）
    fn t289_取用点(码: &[char]) -> Vec<usize> {
        let mut 点: Vec<usize> = Vec::new();
        let mut 种类 = 0usize;
        while 种类 < 2 {
            let 针 = t289_针(种类);
            let mut i = 0usize;
            while i < 码.len() {
                if t289_以针起(码, i, &针) {
                    let mut b = i;
                    let mut 定义 = false;
                    while b > 0 {
                        b -= 1;
                        if 码[b].is_whitespace() {
                            continue;
                        }
                        定义 = 码[b] == 'n' && b > 0 && 码[b - 1] == 'f';
                        break;
                    }
                    if !定义 {
                        点.push(i);
                    }
                }
                i += 1;
            }
            种类 += 1;
        }
        点.sort_unstable();
        点.dedup();
        点
    }

    /// 语句前缀：自最近的 `;` / `{` / `}` 之后到取用点之前
    fn t289_语句前缀(码: &[char], m: usize) -> String {
        let mut s = m;
        while s > 0 && 码[s - 1] != ';' && 码[s - 1] != '{' && 码[s - 1] != '}' {
            s -= 1;
        }
        码[s..m].iter().copied().collect::<String>().trim().to_string()
    }

    /// 形态判定：`A` 绑定 / `B` 语句级 / `C` 不可判
    fn t289_形态(前缀: &str) -> (char, Option<String>) {
        if let Some(余) = 前缀.strip_prefix("let ") {
            let 余 = 余.trim_start();
            let 余 = 余.strip_prefix("mut ").unwrap_or(余);
            let 名: String = 余
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            if 名.is_empty() {
                return ('C', None);
            }
            return ('A', Some(名));
        }
        if 前缀.is_empty() {
            return ('B', None);
        }
        if 前缀.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.') {
            return ('B', None);
        }
        ('C', None)
    }

    /// 扫描 ＋ 判决（判定面 = 一个源码文本；本函数不读盘、不看运行环境）
    fn t289_扫描(源码: &str) -> T289报告 {
        let 原: Vec<char> = 源码.chars().collect();
        let (码, 图) = t289_代码位(源码);
        let 深 = t289_深度(&码);
        let 段 = t289_函数段(&码);
        let 全点 = t289_取用点(&码);
        let mut 报告 = T289报告 {
            段数: 段.len(),
            含取用点函数数: 0,
            取用点总数: 全点.len(),
            线索: Vec::new(),
            违规: Vec::new(),
            不可判: Vec::new(),
        };
        for (名, 体起, 体终) in 段.iter() {
            let mut 段内: Vec<T289取用点> = Vec::new();
            for m in 全点.iter() {
                if *m > *体起 && *m < *体终 {
                    let 前缀 = t289_语句前缀(&码, *m);
                    let (形态, 绑定) = t289_形态(&前缀);
                    段内.push(T289取用点 {
                        码下标: *m,
                        形态,
                        绑定,
                        行: t289_行号(&原, 图[*m]),
                    });
                }
            }
            if 段内.is_empty() {
                continue;
            }
            报告.含取用点函数数 += 1;
            if 段内.len() >= 2 {
                报告.线索.push((名.clone(), 段内.iter().map(|x| x.行).collect()));
            }
            let mut i = 0usize;
            while i < 段内.len() {
                if 段内[i].形态 == 'C' {
                    报告.不可判.push((名.clone(), 段内[i].行));
                }
                if i + 1 < 段内.len() {
                    let a = &段内[i];
                    let b = &段内[i + 1];
                    let mut 判违规 = a.形态 == 'A';
                    match &a.绑定 {
                        Some(绑) => {
                            if 绑.as_str() == "_" {
                                判违规 = false;
                            } else if 判违规 {
                                let 针: Vec<char> = format!("drop({})", 绑).chars().collect();
                                let mut t = a.码下标;
                                while t + 针.len() <= b.码下标 {
                                    if t289_以针起(&码, t, &针) {
                                        判违规 = false;
                                        break;
                                    }
                                    t += 1;
                                }
                            }
                        }
                        None => 判违规 = false,
                    }
                    if 判违规 {
                        let mut t = a.码下标 + 1;
                        while t <= b.码下标 {
                            if 深[t] < 深[a.码下标] {
                                判违规 = false;
                                break;
                            }
                            t += 1;
                        }
                    }
                    if 判违规 {
                        报告.违规.push(T289违规 {
                            函数: 名.clone(),
                            首个取用行: a.行,
                            第二个取用行: b.行,
                            绑定: a.绑定.clone().unwrap_or_default(),
                        });
                    }
                }
                i += 1;
            }
        }
        报告
    }

    /// 在**副本**（字符串）里把片段插进指定 `fn` 段的体首；找不到锚点 ⇒ 返回空串（调用方**响亮失败**）
    fn t289_注入(源码: &str, 函数名: &str, 片段: &str) -> String {
        let 原: Vec<char> = 源码.chars().collect();
        let (码, 图) = t289_代码位(源码);
        for (名, 体起, _) in t289_函数段(&码).iter() {
            if 名.as_str() == 函数名 {
                let 切 = 图[*体起] + 1;
                let mut 新 = String::new();
                新.extend(原[..切].iter().copied());
                新.push_str(片段);
                新.extend(原[切..].iter().copied());
                return 新;
            }
        }
        String::new()
    }

    /// ★ `t297`（收紧 `独立审核` 在 `t294` 发现的 `R-1`）：把**本检查块自身**从源码里切掉。
    /// 划法 = **成对标记**（块首注释行 ↔ 块终注释行），**不用长度窗口**（`AGENTS §3`）；
    /// ★ 取不到任一标记 ⇒ 返回 `None` ⇒ 调用方**响亮失败**（不得静默放行 —— 否则松弛立刻回来）。
    /// 针串**分段拼接**，本文件里不出现整串（`§3` 自指纪律）。
    fn t289_本块外源码(源码: &str) -> Option<String> {
        let 起针: &str = concat!("// ── ★ ", "t289", "：");
        let 终针: &str = concat!("// ── ", "t289", " 块终");
        let p = 源码.find(起针)?;
        let q = 源码.find(终针)?;
        if q <= p {
            return None;
        }
        let 起 = match 源码[..p].rfind('\n') {
            Some(k) => k + 1,
            None => 0,
        };
        let 终 = match 源码[q..].find('\n') {
            Some(k) => q + k + 1,
            None => 源码.len(),
        };
        let mut 新 = String::with_capacity(源码.len());
        新.push_str(&源码[..起]);
        新.push_str(&源码[终..]);
        Some(新)
    }

    /// ★ `t297` 判别力对照用：在**副本**里删掉一个顶层 `fn` 段（自签名行行首到体尾 `}`）。
    /// 找不到 ⇒ 空串（调用方**响亮失败**）。★ 本删法假定签名在**一行内**（本对照所用生产段如此）。
    fn t289_删段(源码: &str, 函数名: &str) -> String {
        let 原: Vec<char> = 源码.chars().collect();
        let (码, 图) = t289_代码位(源码);
        for (名, 体起, 体终) in t289_函数段(&码).iter() {
            if 名.as_str() == 函数名 {
                let mut 起 = 图[*体起];
                while 起 > 0 && 原[起 - 1] != '\n' {
                    起 -= 1;
                }
                let 终 = 图[*体终] + 1;
                let mut 新 = String::new();
                新.extend(原[..起].iter().copied());
                新.extend(原[终..].iter().copied());
                return 新;
            }
        }
        String::new()
    }

    /// ★ 门禁：判定面规模（**下界**）＋ 线索段逐处点名 ＋ 判决段（可判形态必须为空）
    #[test]
    fn test_t289_持连接再取_判定面规模与判决() {
        let 报告 = t289_扫描(T289_本文件源码);
        // ★ `t297`（`R-1` 收紧）：判定面必须**排除本检查块自身** —— 预注册值 30 取自**不含本块**的
        //   开工态，而含本块的全文段数 = 30 ＋ 本块自带段数（`独立审核` `t294` 实测 16）⇒ 拿全文比 30
        //   等于白送 16 段松弛（生产段消失 ≤16 个仍绿）。★ 预注册值 `30` **字面不动**（不得调大凑绿）。
        let 块外 = match t289_本块外源码(T289_本文件源码) {
            Some(s) => s,
            None => panic!("本检查块的分界标记缺失 ⇒ 判定面划不出来 ⇒ 响亮失败"),
        };
        let 报告块外 = t289_扫描(&块外);
        assert!(
            报告块外.段数 >= 30,
            "判定面收缩（本块外）：段数 {} < 预注册 30",
            报告块外.段数
        );
        assert!(
            报告.含取用点函数数 >= 13,
            "判定面收缩：含取用点函数 {} < 预注册 13",
            报告.含取用点函数数
        );
        assert!(
            报告.取用点总数 >= 14,
            "判定面收缩：取用点 {} < 预注册 14",
            报告.取用点总数
        );
        assert!(!报告.线索.is_empty(), "判定面收缩：多取用点函数 0 个 < 预注册 1 个");
        assert!(
            报告
                .线索
                .iter()
                .any(|(名, 行)| 名.as_str() == "test_旧schema磁盘库_打开迁移后列齐全且数据不丢且重复打开稳定" && 行.len() >= 2),
            "线索段缺项：预注册的多取用点函数不在册 ⇒ 逐处点名失败：{:?}",
            报告.线索
        );
        assert!(
            报告.违规.is_empty(),
            "判决段：持连接再取（`t281` 根因）必须被拒：{:?}",
            报告.违规
        );
        assert!(报告.不可判.is_empty(), "不可判形态在册（见出口登记）：{:?}", 报告.不可判);
    }

    /// ★ 可失败对照：注入「持连接再取」⇒ **必须红**（并证明注入真的生效，防恒真）
    #[test]
    fn test_t289_判别力对照_注入持连接再取必须红() {
        let 取用 = concat!("self.", "获取", "连接()?");
        let 片段 = format!("        let 注入连接 = {};\n        let _ = &注入连接;\n", 取用);
        let 前 = t289_扫描(T289_本文件源码);
        let 注入源 = t289_注入(T289_本文件源码, "插入用户", &片段);
        assert!(!注入源.is_empty(), "注入锚点缺失 ⇒ 响亮失败（不得静默通过）");
        let 后 = t289_扫描(&注入源);
        assert_eq!(后.取用点总数, 前.取用点总数 + 1, "注入未生效 ⇒ 本对照恒真");
        let 违规 = match 后.违规.first() {
            Some(v) => v,
            None => panic!("注入「持连接再取」必须红（`t281` 根因），实际无违规：{:?}", 后.违规),
        };
        assert!(违规.函数.as_str() == "插入用户", "违规必须点名函数：{}", 违规.函数);
        assert!(
            违规.首个取用行 > 0 && 违规.第二个取用行 > 违规.首个取用行,
            "违规必须逐处点名（首个/第二个取用行）：{} ⇒ {}",
            违规.首个取用行,
            违规.第二个取用行
        );
        assert!(!违规.绑定.is_empty(), "违规必须点名被持有的绑定");
    }

    /// ★ 正对照：两条合法写法（`drop(首个绑定)` / 首块已闭合）**各自**不得判红
    #[test]
    fn test_t289_正对照_drop与块闭合各自不红() {
        let 取用 = concat!("self.", "获取", "连接()?");
        let 前 = t289_扫描(T289_本文件源码);
        let 甲 = format!("        let 注入甲 = {};\n        drop(注入甲);\n", 取用);
        let 乙 = format!("        {{\n            let 注入乙 = {};\n        }}\n", 取用);
        let 两臂: [(&str, String); 2] = [("drop(首个绑定)", 甲), ("首个取用点所在块已闭合", 乙)];
        for (标记, 片段) in 两臂.iter() {
            let 注入源 = t289_注入(T289_本文件源码, "插入用户", 片段);
            let 后 = t289_扫描(&注入源);
            assert_eq!(后.取用点总数, 前.取用点总数 + 1, "{}：注入未生效 ⇒ 本对照恒真", 标记);
            assert!(后.违规.is_empty(), "{}：合法写法不得判红：{:?}", 标记, 后.违规);
        }
    }

    /// ★ 反自指：字符串字面量里的取用针**不得**计入判定面（`AGENTS.md §3`）
    #[test]
    fn test_t289_反自指_字符串字面量里的取用针不计入判定面() {
        let 取用 = concat!("self.", "获取", "连接()?");
        let 片段 = format!("        let 注入串 = \"{}\";\n", 取用);
        let 前 = t289_扫描(T289_本文件源码);
        let 注入源 = t289_注入(T289_本文件源码, "插入用户", &片段);
        let 后 = t289_扫描(&注入源);
        assert_eq!(后.取用点总数, 前.取用点总数, "字符串字面量里的取用针不得计入判定面");
        assert!(后.违规.is_empty(), "字符串比对不得判红：{:?}", 后.违规);
    }

    /// ★ 不可判形态的出口：登记在册、**不当 pass**、也不算违规（`AGENTS.md §6`：降级不是 pass）
    #[test]
    fn test_t289_不可判形态必须登记而非硬凑通过() {
        let 取用 = concat!("self.", "获取", "连接()?");
        let 片段 = format!("        assert!({}.is_ok());\n", 取用);
        let 注入源 = t289_注入(T289_本文件源码, "插入用户", &片段);
        let 后 = t289_扫描(&注入源);
        assert!(
            后.不可判.iter().any(|(名, _)| 名.as_str() == "插入用户"),
            "包裹式取用（不可判形态）必须登记在册：{:?}",
            后.不可判
        );
        assert!(后.违规.is_empty(), "不可判形态不得被当作违规：{:?}", 后.违规);
    }

    /// ★ `t297`（`R-1`）判别力对照：**删 1 个生产段** ⇒ 修后判法（本块外）**必红**，
    /// 而修前判法（全文段数 ≥ 30）在同一对照上**仍绿** ⇒ 坐实那 16 段松弛确实存在（不是叙事）。
    ///
    /// ★★ `t9`（**根因级**收口；编译环第二轮红点 = 本对照 `panic`「实测 30」）：本对照原先**把预注册下界
    /// `30` 当上界等式用** —— `删 1 ⇒ 必须 < 30` **只在**「本块外段数 == 30」时成立 ⇒ ★ 只要**合法增长**
    /// 一个生产 `fn`（本波 `t3` 为 `A-5` 的单一登记源新增 `应用连接设置` 正是如此），就会**吃掉判别力**
    /// （`31 − 1 = 30` **不** `< 30` ⇒ 门禁不红）并令本对照**永久 panic**。⇒ 现改为**相对化**：
    /// ① 下界（`>= 30`，**字面不动**）；② **灵敏度（相对）**：删 1 个生产段 ⇒ 本块外段数**恰好 − 1**；
    /// ③ **门禁可红**：删「本块外段数 − 30 + 1」个生产段 ⇒ 跨过下界 ⇒ `assert!(≥ 30)` 在该副本上**必红**。
    /// ★★ **`P-23` 规模登记（本单显式登记，不得静默）**：**扩张项** = 本块外段数 `30 → 31`（成因 = `t3`
    /// 新增 1 个**生产**顶层 `fn`：`应用连接设置`，属 `(a)` 支"单一登记源"的必要实现）；**收缩项 = 无**
    /// （下界 `30` 与项层六下界 `30/13/14/1/0/0` **字面全部不动**）；**批准者 = `captain`**
    /// （`t3` 派单要求②③ 授权 `(a)` 支 ＋ `t9` 派单 `acceptance ④` 逐字要求本条登记）。
    /// ★ 对照语义由"绝对"改为"相对"**不是**下界变更，但**改变了本对照的判据面** ⇒ 故在此**预登记**。
    #[test]
    fn test_t289_r1_判别力对照_删一个生产段必须红() {
        let 目标 = "确保列存在"; // 生产段（不在本检查块内、不带取用点）
        let 删后 = t289_删段(T289_本文件源码, 目标);
        assert!(!删后.is_empty(), "对照锚点缺失 ⇒ 响亮失败（不得静默通过）");
        assert!(删后.len() < T289_本文件源码.len(), "对照未生效（副本与原件同长）⇒ 恒真");
        // ① 修前判法（全文段数 ≥ 30）在同一对照上仍绿 ⇒ `R-1` 松弛的现场
        let 修前 = t289_扫描(&删后);
        assert!(
            修前.段数 >= 30,
            "修前判法应仍绿（这正是 `R-1` 的松弛）：全文段数 {}",
            修前.段数
        );
        // ② ★ `t9`：修后判法 = 「**本块外**段数」。先取**现役**规模（下界仍严格照 `30`，字面不动）
        let 现役块外源 = match t289_本块外源码(T289_本文件源码) {
            Some(s) => s,
            None => panic!("分界标记缺失 ⇒ 响亮失败"),
        };
        let 现役块外 = t289_扫描(&现役块外源).段数;
        assert!(
            现役块外 >= 30,
            "判定面收缩（本块外）：段数 {} < 预注册下界 ⇒ 响亮失败（`P-23`）",
            现役块外
        );
        // ②a **灵敏度（相对）**：删 1 个生产段 ⇒ 必须**恰好 − 1**（不再依赖"恰好等于 30"）
        let 块外删一源 = match t289_本块外源码(&删后) {
            Some(s) => s,
            None => panic!("分界标记缺失（删段副本）⇒ 响亮失败"),
        };
        let 块外删一 = t289_扫描(&块外删一源).段数;
        assert_eq!(
            块外删一 + 1,
            现役块外,
            "删 1 个生产段后「本块外段数」必须恰好减 1（现役 {} ⇒ 实得 {}）——\
             不等 ⇒ 删段锚点错位或段扫描失效 ⇒ 本对照无判别力",
            现役块外,
            块外删一
        );
        // ②b **门禁可红（本对照的字面要求）**：分两步 ——
        //   (1) **归一到预注册基线**：把 `P-23` 已登记的**合法增长**先剪掉（删 `现役 − 30` 个生产段）⇒ 回到 `30`；
        //   (2) ★ **再删 _恰好 1 个_ 生产段** ⇒ `29 < 30` ⇒ `assert!(本块外段数 >= 30)` 在该副本上**必红**。
        let mut 源 = 现役块外源.clone();
        let 归一删数 = 现役块外 - 30;
        for _ in 0..归一删数 {
            let 名表: Vec<String> = t289_函数段(&t289_代码位(&源).0)
                .iter()
                .map(|(名, _, _)| 名.clone())
                .collect();
            let 名 = match 名表.first() {
                Some(n) => n.clone(),
                None => panic!("段名表为空 ⇒ 响亮失败（不得静默通过）"),
            };
            let 删前数 = t289_扫描(&源).段数;
            let 下一 = t289_删段(&源, 名.as_str());
            assert!(
                !下一.is_empty(),
                "删段锚点缺失：{} ⇒ 响亮失败（不得静默通过）",
                名
            );
            let 删后数 = t289_扫描(&下一).段数;
            assert_eq!(
                删后数 + 1,
                删前数,
                "归一删段未使「本块外段数」恰好 − 1（删 {} ⇒ {} 变 {}）",
                名,
                删前数,
                删后数
            );
            源 = 下一;
        }
        let 归一段数 = t289_扫描(&源).段数;
        assert_eq!(
            归一段数, 30,
            "归一到预注册基线失败：应回到 `30`，实得 {}（`P-23` 登记的合法增长 = {}）",
            归一段数, 归一删数
        );
        println!(
            "【t9 · R-1 对照】现役本块外段数 = {}（预注册下界 = 30；`P-23` 已登记的合法增长 = +{}）⇒ 归一后 = {}",
            现役块外, 归一删数, 归一段数
        );
        let 名表末: Vec<String> = t289_函数段(&t289_代码位(&源).0)
            .iter()
            .map(|(名, _, _)| 名.clone())
            .collect();
        let 末名 = match 名表末.first() {
            Some(n) => n.clone(),
            None => panic!("段名表为空（归一后）⇒ 响亮失败（不得静默通过）"),
        };
        let 红源 = t289_删段(&源, 末名.as_str());
        assert!(!红源.is_empty(), "删段锚点缺失（{}）⇒ 响亮失败", 末名);
        let 红后 = t289_扫描(&红源).段数;
        println!(
            "【t9 · R-1 对照】★ **删 _恰好 1 个_ 生产段**（`{}`）⇒ 本块外段数 {} → {} ⇒ 门禁（`>= 30`）判据 ⇒ {}",
            末名,
            归一段数,
            红后,
            if 红后 < 30 { "必红 ✓" } else { "未红 ✗" }
        );
        assert_eq!(
            红后 + 1,
            归一段数,
            "删 1 个生产段必须恰好 − 1（删前 {} ⇒ 实得 {}）",
            归一段数,
            红后
        );
        assert!(
            红后 < 30,
            "★ 删 1 个生产段后「本块外段数」必须 < 30（门禁变红）：删前 {} ⇒ 实得 {}",
            归一段数,
            红后
        );
    }

    /// ★ `t301`：`t289_本块外源码` 的「**取不到块标记 ⇒ `None` ⇒ 调用方 `panic!`**」出口的**可失败用例**
    /// （`P-24` 第三件：不可判／边界出口必须被对照覆盖）。★ **只增测试**：不改判据逻辑、不改既有用例、
    /// 不动两个标记行。★ **可失败性自证（判别力来源）**：若把 `t289_本块外源码` 改成**宽容** —— 缺任一标记
    /// 仍返回 `Some`、或忽略"终针在起针之前"的倒序 —— 则下面 **4 臂**（①②③④）的 `is_none()` 断言**必红**；
    /// 而**正对照臂**（原件必须 `Some`）挡住"助手恒返回 `None`"这类假绿 ⇒ 本用例**不是恒真**。
    #[test]
    fn test_t289_块标记缺失必须响亮失败() {
        let 起针: &str = concat!("// ── ★ ", "t289", "：");
        let 终针: &str = concat!("// ── ", "t289", " 块终");
        // 正对照臂：原件必须能取到两个标记并划出判定面（防"恒返回 None"的假绿）
        assert!(
            t289_本块外源码(T289_本文件源码).is_some(),
            "正对照失败：原件仍应能取到两个块标记并划出块外判定面"
        );
        // 删掉"包含某针的那一整行"（行首 → 行尾换行）；找不到该针 ⇒ 空串（调用方响亮失败）
        let 删标记行 = |源码: &str, 针: &str| -> String {
            let 原: Vec<char> = 源码.chars().collect();
            let 针v: Vec<char> = 针.chars().collect();
            let mut 位: Option<usize> = None;
            let mut i = 0usize;
            while i + 针v.len() <= 原.len() {
                if &原[i..(i + 针v.len())] == &针v[..] {
                    位 = Some(i);
                    break;
                }
                i += 1;
            }
            let p = match 位 {
                Some(p) => p,
                None => return String::new(),
            };
            let mut 起 = p;
            while 起 > 0 && 原[起 - 1] != '\n' {
                起 -= 1;
            }
            let mut 终 = p;
            while 终 < 原.len() && 原[终] != '\n' {
                终 += 1;
            }
            if 终 < 原.len() {
                终 += 1;
            }
            let mut 新 = String::new();
            新.extend(原[..起].iter().copied());
            新.extend(原[终..].iter().copied());
            新
        };
        // 取"包含某针的那一行"的原文（构造倒序臂用）
        let 标记行 = |源码: &str, 针: &str| -> String {
            let p = match 源码.find(针) {
                Some(p) => p,
                None => return String::new(),
            };
            let 起 = match 源码[..p].rfind('\n') {
                Some(k) => k + 1,
                None => 0,
            };
            let 终 = match 源码[p..].find('\n') {
                Some(k) => p + k + 1,
                None => 源码.len(),
            };
            源码[起..终].to_string()
        };
        let 缺终 = 删标记行(T289_本文件源码, 终针);
        let 缺起 = 删标记行(T289_本文件源码, 起针);
        let 倒序 = format!("{}{}", 标记行(T289_本文件源码, 终针), 缺终);
        let 两缺 = 删标记行(缺起.as_str(), 终针);
        let 各臂: [(&str, &str); 4] = [
            ("① 删块终标记行", 缺终.as_str()),
            ("② 删块首标记行", 缺起.as_str()),
            ("③ 两标记倒序（终针前置）", 倒序.as_str()),
            ("④ 两标记同时删", 两缺.as_str()),
        ];
        for (标记, 副本) in 各臂.iter() {
            assert!(
                !副本.is_empty() && *副本 != T289_本文件源码,
                "{}：副本未构造成功（空串或与原文本相同）⇒ 本对照恒真，不得放行",
                标记
            );
            assert!(
                t289_本块外源码(副本).is_none(),
                "{}：取不到标记必须走 `None`（⇒ 调用方 `panic!` 响亮失败），不得静默放行（返回 `Some`）",
                标记
            );
        }
    }

    /// ★ `t3`（`T-36` 收口）：`S1`（**块注释（含嵌套）** ＋ **原始串族**）材料覆盖的**四臂真跑**。
    ///
    /// **方向（`P-24` 附款）**：**同形文本**落在 `S1` 的新材料内 ⇒ **不入**判定面（**不再假红**）；
    /// **真违规**仍在判定面内 ⇒ **仍红**。★ 四臂**全部真跑**（本测试由主线编译环执行）。
    /// ★ **针一律分段拼接**（`format!`）⇒ 被测文件里**不出现整串**（`AGENTS.md §3` 自指纪律）。
    /// ★ **`P-23`**：本测试**只加**对照，**不动**任何既有预注册下界（段 30 / 函数 13 / 取用点 14）。
    #[test]
    fn t3_S1材料覆盖_方向与四臂() {
        let 源: &str = T289_本文件源码;
        let 基线 = t289_扫描(源);
        assert_eq!(基线.违规.len(), 0, "各臂的前提：现役源不得有违规");
        assert!(基线.取用点总数 >= 1, "各臂的前提：现役源必须有取用点（否则对照空洞）");

        let 针甲 = format!("{}{}", "获取", "连接(");
        let 针乙 = format!("{}{}", ".", "连接(");
        let 开 = format!("{}{}", "/", "*");
        let 闭 = format!("{}{}", "*", "/");

        // ① 臂甲：同形文本注入**块注释（含嵌套）** —— 内层闭合之后仍在外层注释之内 ⇒ 不得入判定面
        let 甲注入 = format!("{} 外级 {} {} 内级 {} {} 尾级 {}", 开, 针甲, 开, 闭, 针乙, 闭);
        let 甲源 = format!("{}\n{}\n", 源, 甲注入);
        assert_ne!(甲源, 源, "臂甲：变异必须真实生效（否则对照恒真）");
        assert_eq!(
            甲源.matches(针甲.as_str()).count(),
            源.matches(针甲.as_str()).count() + 1,
            "臂甲自检：针确实多了一处"
        );
        let 甲报 = t289_扫描(&甲源);
        assert_eq!(
            甲报.取用点总数, 基线.取用点总数,
            "★ 臂甲失败：块注释（含嵌套）内的同形文本必须**不入**判定面（方向 = 消除假红）"
        );
        assert_eq!(甲报.违规.len(), 0, "★ 臂甲失败：块注释内的同形文本不得被判违规");

        // ② 臂乙：同形文本注入**原始串内容**，且内容里**内嵌 `"`**（旧实现会在该引号处提前收口 ⇒ 假红）
        let 原开 = format!("{}{}{}", 'r', "#", "\"");
        let 原闭 = format!("{}{}", "\"", "#");
        let 乙注入 = format!("let _甲 = {}含 {} 引号 {}{};", 原开, "\"", 针甲, 原闭);
        let 乙源 = format!("{}\n{}\n", 源, 乙注入);
        assert_ne!(乙源, 源, "臂乙：变异必须真实生效");
        assert!(
            乙注入.contains("\" 引号 "),
            "臂乙自检：内嵌引号必须落在针**之前**（否则测不到「提前收口」这一形态）"
        );
        let 乙报 = t289_扫描(&乙源);
        assert_eq!(
            乙报.取用点总数, 基线.取用点总数,
            "★ 臂乙失败：原始串内容（内含 `\"`）里的同形文本必须不入判定面"
        );
        assert_eq!(乙报.违规.len(), 0, "★ 臂乙失败：原始串内容不得被判违规");

        // ③ 臂丙：**真违规**（同一 `fn` 段内两个取用点，其间无 `drop` 且首块未闭合）⇒ **必须仍红**
        let 丙注入 = format!(
            "fn t3_真违规变异() {{\n    let 甲 = 甲{}x);\n    let 乙 = 乙{}y);\n}}\n",
            针甲, 针甲
        );
        let 丙源 = format!("{}\n{}\n", 源, 丙注入);
        let 丙报 = t289_扫描(&丙源);
        assert!(
            丙报.违规.iter().any(|v| v.函数 == "t3_真违规变异"),
            "★ 臂丙失败：真违规必须**仍红**并点名函数；实得 {:?}",
            丙报.违规.iter().map(|v| v.函数.clone()).collect::<Vec<String>>()
        );

        // ④ 臂丁：**已覆盖材料**（`//` 行注释 ＋ `"…"` 字符串）的行为**不得回退**
        let 丁源 = format!("{}\n{} {} {}\nlet _乙 = \"{}\";\n", 源, "//", 针甲, 针乙, 针甲);
        assert_ne!(丁源, 源, "臂丁：变异必须真实生效");
        let 丁报 = t289_扫描(&丁源);
        assert_eq!(
            丁报.取用点总数, 基线.取用点总数,
            "★ 臂丁失败：`//` 与 `\"…\"` 里的同形文本必须仍不入判定面（不得回退）"
        );
        assert_eq!(丁报.违规.len(), 0, "★ 臂丁失败：已覆盖材料不得因本次补覆盖而回退");

        println!(
            "【t3 · S1 材料覆盖】基线段数 = {}、取用点 = {}；臂甲 取用点 = {}／违规 = {}；\
             臂乙 取用点 = {}／违规 = {}；臂丙 违规 = {}（须点名 t3_真违规变异）；臂丁 取用点 = {}／违规 = {}",
            基线.段数, 基线.取用点总数,
            甲报.取用点总数, 甲报.违规.len(),
            乙报.取用点总数, 乙报.违规.len(),
            丙报.违规.len(),
            丁报.取用点总数, 丁报.违规.len()
        );
    }

    // ── t289 块终（本行以上为本检查块；`t289_本块外源码` 依本行切分；★ 本行不得删除）──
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
