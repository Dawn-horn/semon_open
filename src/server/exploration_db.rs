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

/// ★ `t190`（`VULN-005`）：**「能源不足」这一语义的唯一字面量**。
///
/// DB 层产生它（条件更新 0 行受影响）、上层据它把结果转成**友好失败响应**
/// ⇒ 两侧必须**同源**（`P-15`：不允许各写一份字面量，否则改一处就会静默失配）。
pub const 能源不足消息: &str = "能源不足";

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
            -- ★ t190（VULN-003 修复 3 ＋ VULN-005 修复 2，**同批**）：
            --   `NOT NULL` 挡住『写入 NULL』这条路径；`CHECK (能源总量 IS NOT NULL)` 与之**并列**在册
            --   （审计原文要求『CHECK 之外另加 NOT NULL』）。两条都**只对新库生效** ——
            --   旧库靠 `确保玩家资源约束()` 的重建补齐（`CREATE TABLE IF NOT EXISTS` 对已存在表不生效）。
            能源总量    REAL NOT NULL DEFAULT 0.0 CHECK (能源总量 IS NOT NULL)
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
        -- ★ t209（救援幂等）：**服务端权威幂等键 = `(用户id, 会话代次)`** 的登记表。
        --   两分量**都取自服务端**（用户id 来自连接身份；会话代次由本进程在创建探索会话时分配）
        --   ⇒ 客户端上报字段（能源预算/时间戳…）**不得**参与（与 T-30 同族）。
        --   主键 ⇒ 「同一事件只允许占位一次」由**数据库约束**保证（单条 INSERT 即原子）。
        CREATE TABLE IF NOT EXISTS 救援幂等 (
            用户id      INTEGER NOT NULL,
            会话代次    INTEGER NOT NULL,
            扣除能源    REAL NOT NULL,
            处置时刻    INTEGER NOT NULL,
            PRIMARY KEY (用户id, 会话代次)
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

    /// ★ `t190`（`VULN-003` 修复 2 / `VULN-005`）：**数量运行期守卫的唯一定义**（`P-15`）。
    ///
    /// **为什么在 DB 层**：审计原文的理由 ——「DB 层是**唯一**能拦住**所有**调用方的地方」。
    /// 三条写路径（`增加能源` / `扣减能源` / `强制扣减能源`）**各自调用本函数**（守卫在**每个函数内**
    /// 生效），但判定逻辑只有这一份 ⇒ 不会出现"某条路径忘了写"或"三处写法漂移"。
    ///
    /// **为什么必须有**：`NaN` 在 IEEE-754 下与任何有序比较都为 `false` ⇒ `数量 > 当前余额`
    /// 之类的守卫**全部失效**，`NaN` 直落数据库（SQLite 视为 `NULL`）⇒ 读侧静默归零
    /// （`VULN-003` 的实际链路）。`is_finite()` 是**唯一**能识别 `NaN`/`±inf` 的判定。
    pub fn 校验数量(数量: f32) -> 结果<()> {
        if !数量.is_finite() {
            return Err(错误类型::数据库错误("数量非法".to_string()));
        }
        Ok(())
    }

    /// ★ `t190`（`VULN-003` 修复 3 / `VULN-005` 修复 2）：把「能源总量」的两条约束**落到已存在的旧库上**，
    /// 并把历史污染行**暴露出来**。
    ///
    /// **为什么必须单独做迁移**：`建表语句()` 用的是 `CREATE TABLE IF NOT EXISTS` —— 对**已存在**的表
    /// **完全不生效**（SQLite 既定语义）⇒ 只在 DDL 里加约束 = **只对新库有效**，旧库照旧能写 `NULL`。
    /// 而 SQLite **不能**用 `ALTER TABLE` 给既有列补 `CHECK` ⇒ 唯一可行的标准做法是**重建表**
    ///（新建 → `COALESCE` 拷数据 → 删旧 → 改名）；重建**只在缺约束时**做（查 `sqlite_master` 的建表 SQL
    /// 是否已含 `CHECK`）⇒ 幂等、不反复搬数据。
    ///
    /// **发现机制（不静默）**：先 `COUNT(*) WHERE 能源总量 IS NULL`，有污染行就**响亮 `warn!` 记数**，
    /// 再用 `COALESCE(…, 0.0)` 搬进新表 —— 审计 `VULN-003` 的原缺陷正是"`NULL` ⇒ 读侧**静默**归零"。
    pub fn 确保玩家资源约束(连接: &Connection) -> 结果<()> {
        let 污染行数: i64 = 连接
            .query_row(
                "SELECT COUNT(*) FROM 玩家资源 WHERE 能源总量 IS NULL",
                [],
                |行| 行.get(0),
            )
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        if 污染行数 > 0 {
            log::warn!(
                "玩家资源.能源总量 检出 {} 行 NULL（历史污染，VULN-003）；将按 0.0 迁移并补上约束",
                污染行数
            );
        }

        let 已有约束: bool = 连接
            .query_row(
                "SELECT COALESCE((SELECT instr(sql, 'CHECK') FROM sqlite_master WHERE type = 'table' AND name = '玩家资源'), 0) > 0",
                [],
                |行| 行.get(0),
            )
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        if 已有约束 {
            return Ok(());
        }

        // 重建（`BEGIN/ COMMIT` 保证中途失败不留半成品；调用方须在事务之外调用）
        连接
            .execute_batch(
                "BEGIN;
                 CREATE TABLE 玩家资源_新 (
                     用户id      INTEGER PRIMARY KEY,
                     能源总量    REAL NOT NULL DEFAULT 0.0 CHECK (能源总量 IS NOT NULL)
                 );
                 INSERT INTO 玩家资源_新 (用户id, 能源总量)
                     SELECT 用户id, COALESCE(能源总量, 0.0) FROM 玩家资源;
                 DROP TABLE 玩家资源;
                 ALTER TABLE 玩家资源_新 RENAME TO 玩家资源;
                 COMMIT;",
            )
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        log::info!("玩家资源 已重建：补上 NOT NULL ＋ CHECK 约束（VULN-003 / VULN-005）");
        Ok(())
    }

    /// 查询指定用户的能源总量，无记录时返回 0.0
    ///
    /// ★ `t190`（`VULN-003` 的读侧发现机制）：**显式**把 `NULL` 当 0 并 `warn!` ——
    /// 修复前这里是 `行.get::<_, f64>(0)`，遇到历史污染行（`NULL`）会**直接报错**，
    /// 调用方多写 `.unwrap_or(0.0)` ⇒ **静默归零**（正是审计描述的链路）。
    /// ⇒ 现在"0"这个结果**带一条警告**，不是静默的。
    pub fn 查询能源总量(连接: &Connection, 用户id: u64) -> 结果<f32> {
        let mut 语句 = 连接
            .prepare("SELECT 能源总量 FROM 玩家资源 WHERE 用户id = ?1")
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;

        let mut 行迭代器 = 语句
            .query_map(params![用户id as i64], |行| {
                行.get::<_, Option<f64>>(0).map(|v| v.map(|f| f as f32))
            })
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;

        match 行迭代器.next() {
            Some(Ok(Some(总量))) => Ok(总量),
            Some(Ok(None)) => {
                log::warn!(
                    "玩家资源.能源总量 为 NULL（用户 {}，历史污染行，VULN-003）：本读取按 0.0 处理",
                    用户id
                );
                Ok(0.0)
            }
            Some(Err(e)) => Err(错误类型::数据库错误(e.to_string())),
            None => Ok(0.0),
        }
    }

    /// 增加能源（无记录时自动创建）
    ///
    /// ★ `t190`：**单语句 upsert**（本项目"单语句原子"的既有先例）＋ 数量运行期守卫。
    pub fn 增加能源(连接: &Connection, 用户id: u64, 数量: f32) -> 结果<()> {
        Self::校验数量(数量)?;
        连接.execute(
            "INSERT INTO 玩家资源 (用户id, 能源总量) VALUES (?1, ?2) ON CONFLICT(用户id) DO UPDATE SET 能源总量 = 能源总量 + ?2",
            params![用户id as i64, 数量 as f64],
        ).map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        Ok(())
    }

    /// 扣减能源，超额时返回错误（常规消耗使用）
    ///
    /// ★ `t190`（`VULN-005` 修复 1）：**「查余额 ＋ 扣减」合并为单条条件更新**，并**检查受影响行数**：
    /// `UPDATE … SET 能源总量 = 能源总量 - ?1 WHERE 用户id = ?2 AND 能源总量 >= ?1`
    /// ⇒ `变化行数 == 0` 即「能源不足」。
    ///
    /// **为什么必须这样（根因）**：原实现是「先 `查询能源总量` → `if 数量 > 当前余额` → 再 `UPDATE`」
    /// —— **两条语句、无条件子句** ⇒ 并发下两次检查读到同一余额、两次 `UPDATE` 都成功 ⇒ **透支可为负**。
    /// 单条 `UPDATE` 的 `WHERE … AND 能源总量 >= ?1` 把"检查"与"扣减"放进**同一个原子语句**里，
    /// 由 SQLite 保证「要么扣成功、要么 0 行受影响」⇒ 竞态窗口在**语句内部**被关闭
    ///（与同文件 `增加能源` 的 upsert 同一风格）。
    pub fn 扣减能源(连接: &Connection, 用户id: u64, 数量: f32) -> 结果<()> {
        Self::校验数量(数量)?;
        let 变化行数 = 连接
            .execute(
                "UPDATE 玩家资源 SET 能源总量 = 能源总量 - ?1 WHERE 用户id = ?2 AND 能源总量 >= ?1",
                params![数量 as f64, 用户id as i64],
            )
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        if 变化行数 == 0 {
            // 两种成因（都归"能源不足"，调用方只看得到同一语义）：
            // ① 无该用户记录 ⇒ 余额视为 0 ⇒ 只要 数量 > 0 就必然不足；
            // ② 有记录但 `能源总量 < 数量`。
            return Err(错误类型::数据库错误(能源不足消息.to_string()));
        }
        Ok(())
    }

    /// 强制扣减能源，不检查余额（用于救援机制：强制扣除 1.1 倍返程能源）
    /// T-15: 新增方法，支持能源可为负值
    ///
    /// ★ `t190`：**"不检查余额"是设计语义（救援允许为负）**，但**非有限值**仍然必须拦 ——
    /// `NaN` 落库会把整行变成 `NULL`（读侧静默归零），那**不是**"允许为负"的本意。
    pub fn 强制扣减能源(连接: &Connection, 用户id: u64, 数量: f32) -> 结果<()> {
        Self::校验数量(数量)?;
        连接
            .execute(
                "INSERT INTO 玩家资源 (用户id, 能源总量) VALUES (?1, ?2)
             ON CONFLICT(用户id) DO UPDATE SET 能源总量 = 能源总量 - ?3",
                params![用户id as i64, -(数量 as f64), 数量 as f64],
            )
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        Ok(())
    }

    // ── ★ `t209`：救援幂等（「同一救援事件只扣一次」的**单一判据**）──────────────

    /// ★ `t209`（救援幂等 · **服务端权威键**）：**原子占用幂等键**。
    ///
    /// **幂等键 = `(用户id, 会话代次)`** —— 两个分量**都是服务端权威量**：
    /// `用户id` 来自连接身份；`会话代次` 由**本进程**在创建探索会话时分配（每用户单调递增）。
    /// **禁止**用客户端上报字段（`能源预算`／时间戳…）当幂等依据 —— 与 `T-30` 同族：
    /// **信任边界外的值不得当边界内的判据**。
    ///
    /// **为什么是单条语句**：`INSERT … ON CONFLICT(…) DO NOTHING` ＋ **变化行数**判据 ——
    /// `1` ⇒ 本次占用成功（**由本请求执行扣减**）；`0` ⇒ 键已被占用（**重复触发 ⇒ 不重复扣减**）。
    /// 与同文件 `增加能源` 的 upsert、`扣减能源` 的单条条件更新**同一风格**
    ///（`P-15`：不为「原子性」另立第二套机制）。
    pub fn 占用救援幂等(
        连接: &Connection,
        用户id: u64,
        会话代次: u64,
        扣除能源: f32,
    ) -> 结果<bool> {
        // 复用 `t190` 的**唯一**数量守卫（P-15：不新增第二套非有限值判定）
        Self::校验数量(扣除能源)?;
        let 处置时刻 = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        let 变化行数 = 连接
            .execute(
                "INSERT INTO 救援幂等 (用户id, 会话代次, 扣除能源, 处置时刻) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(用户id, 会话代次) DO NOTHING",
                params![用户id as i64, 会话代次 as i64, 扣除能源 as f64, 处置时刻],
            )
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        Ok(变化行数 == 1)
    }

    /// 读取某次救援的**首次扣除额**（重复触发时用于**日志/审计**：让"本次请求没有扣减"
    /// 与"首次扣减了多少"同时可见）。
    ///
    /// ⚠️ **它不用于"复用响应里的 `扣除能源`"**：`救援响应.扣除能源` 的语义 = **本次请求实际扣减量**
    /// ⇒ 重复请求恒为 `0.0`（否则客户端拿该字段做本地即时记账时，会把同一笔救援记两次 ——
    /// 重复扣减换个层面复发）。
    pub fn 查询救援幂等(连接: &Connection, 用户id: u64, 会话代次: u64) -> 结果<Option<f32>> {
        let mut 语句 = 连接
            .prepare("SELECT 扣除能源 FROM 救援幂等 WHERE 用户id = ?1 AND 会话代次 = ?2")
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        let mut 行迭代器 = 语句
            .query_map(params![用户id as i64, 会话代次 as i64], |行| {
                行.get::<_, f64>(0).map(|v| v as f32)
            })
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        match 行迭代器.next() {
            Some(Ok(值)) => Ok(Some(值)),
            Some(Err(e)) => Err(错误类型::数据库错误(e.to_string())),
            None => Ok(None),
        }
    }

    /// **撤销**占用（**仅在「占用成功但随后失败」时调用**）：不留下"卡住的幂等键"
    /// —— 否则该救援事件将**永远无法重试**（比重复扣减更糟的可用性缺陷）。
    pub fn 撤销救援幂等(连接: &Connection, 用户id: u64, 会话代次: u64) -> 结果<()> {
        连接
            .execute(
                "DELETE FROM 救援幂等 WHERE 用户id = ?1 AND 会话代次 = ?2",
                params![用户id as i64, 会话代次 as i64],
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

    // ── ★ t190：VULN-003（非有限值）／ VULN-005（非原子读改写）回归 ────────────────

    /// 造一个**修复前形态**的库：`玩家资源` **既无 `NOT NULL` 也无 `CHECK`**
    ///（即 `NaN`→`NULL` 能落进去的那一形态），并塞一行历史污染（`NULL`）。
    fn 旧形态数据库() -> Connection {
        let 连接 = Connection::open_in_memory().unwrap();
        连接
            .execute_batch("CREATE TABLE 玩家资源 (用户id INTEGER PRIMARY KEY, 能源总量 REAL);")
            .unwrap();
        连接
            .execute("INSERT INTO 玩家资源 (用户id, 能源总量) VALUES (7, NULL)", [])
            .expect("旧形态表应能写入 NULL（这正是 VULN-003 的污染路径）");
        连接
    }

    /// ★ `A1`（`VULN-003`）：**非有限值被拒 ＋ 有限值照常通过**（两侧读数；不是恒真断言）
    #[test]
    fn vuln003_数量非有限值被拒且有限值照常通过() {
        // ① 判定单元：NaN / ±inf ⇒ Err（旧写法下它们与任何有序比较都为 false ⇒ 穿透守卫）
        assert!(探索数据库::校验数量(f32::NAN).is_err(), "NaN 必须被拒");
        assert!(探索数据库::校验数量(f32::INFINITY).is_err(), "+inf 必须被拒");
        assert!(探索数据库::校验数量(f32::NEG_INFINITY).is_err(), "-inf 必须被拒");
        // ② 正对照：有限值照常通过（判别力：换成 NaN 必变红 ⇒ 非恒真）
        assert!(探索数据库::校验数量(1.0).is_ok(), "有限值必须通过");
        assert!(探索数据库::校验数量(0.0).is_ok(), "0.0 是有限值 ⇒ 本层不判范围");

        // ③ 三条写路径**各自**都拦住 NaN（守卫在每个函数内生效）
        let 连接 = 测试数据库();
        assert!(探索数据库::扣减能源(&连接, 1, f32::NAN).is_err(), "扣减能源 必须拒 NaN");
        assert!(探索数据库::增加能源(&连接, 1, f32::NAN).is_err(), "增加能源 必须拒 NaN");
        assert!(探索数据库::强制扣减能源(&连接, 1, f32::NAN).is_err(), "强制扣减能源 必须拒 NaN");

        // ④ 被拒之后**库内不得留下任何行**（NaN 完全没有落库的机会）
        let 余额 = 探索数据库::查询能源总量(&连接, 1).unwrap();
        assert!(余额.abs() < 0.001, "NaN 被拒后不得有落库痕迹，余额 = {}", 余额);

        // ⑤ 正对照（同一库、同一路径）：有限值照常扣减成功
        探索数据库::增加能源(&连接, 1, 10.0).unwrap();
        探索数据库::扣减能源(&连接, 1, 3.0).expect("有限值必须扣减成功");
        let 余额 = 探索数据库::查询能源总量(&连接, 1).unwrap();
        assert!((余额 - 7.0).abs() < 0.001, "10 - 3 = 7，实际 {}", 余额);
    }

    /// ★ `A3`（`VULN-005`）：`变化行数 == 0 ⇒ 能源不足`，且**余额恰好等于扣减量必须成功**
    #[test]
    fn vuln005_零行即能源不足且边界恰好等于余额成功() {
        let 连接 = 测试数据库();
        探索数据库::增加能源(&连接, 1, 100.0).unwrap();

        // ① 边界：**恰好等于余额** ⇒ 必须成功（旧写法 `数量 > 当前余额` 在这里也过，
        //    但新写法要证明"条件更新不会把等号判成不足"）
        探索数据库::扣减能源(&连接, 1, 100.0).expect("恰好等于余额必须成功（能源总量 >= ?1）");
        let 余额 = 探索数据库::查询能源总量(&连接, 1).unwrap();
        assert!(余额.abs() < 0.001, "扣到 0，实际 {}", 余额);

        // ② 0 行 ⇒ 能源不足：直接调 DB 层（**绕过上层的预检查**）⇒ 证明 DB 层自身就是权威
        //   （命名 `P-22`：不用 `结果` 这个名字 —— 它是本模块在册的类型别名）
        let 扣减结果 = 探索数据库::扣减能源(&连接, 1, 0.5);
        let 错误 = 扣减结果.as_ref().err().map(|e| e.to_string()).unwrap_or_default();
        assert!(扣减结果.is_err(), "余额 0 时再扣 0.5 必须失败（0 行受影响）");
        assert!(
            错误.contains(能源不足消息),
            "错误必须带『{}』语义；实际 {}",
            能源不足消息,
            错误
        );

        // ③ 无该用户记录 ⇒ 同样 0 行 ⇒ 能源不足（余额视为 0）
        assert!(探索数据库::扣减能源(&连接, 999, 0.001).is_err(), "无记录用户不得扣成负数");

        // ④ 余额**永不为负**：上一步失败后余额仍是 0（不是 -0.5）
        let 余额 = 探索数据库::查询能源总量(&连接, 1).unwrap();
        assert!(余额 >= 0.0, "余额不得为负，实际 {}", 余额);
    }

    /// ★ `A4`（`VULN-003` 修复 3 / `VULN-005` 修复 2）：建表**同时**含 `NOT NULL` 与 `CHECK`
    #[test]
    fn vuln003_建表同时含not_null与check() {
        let 语句 = 探索数据库::建表语句();
        assert!(
            语句.contains("能源总量    REAL NOT NULL"),
            "能源总量 必须 NOT NULL（挡住写入 NULL 这条路径）"
        );
        assert!(
            语句.contains("CHECK (能源总量 IS NOT NULL)"),
            "能源总量 必须同时带 CHECK（与 NOT NULL 并列在册，审计 VULN-003 修复 3）"
        );
    }

    /// ★ `A4`（**旧库覆盖**）：`CREATE TABLE IF NOT EXISTS` 对**已存在**的表不生效 ⇒
    /// 迁移必须**重建表**补齐约束，并把历史污染行**计数告警**后搬成 0.0。
    #[test]
    fn vuln003_旧库迁移补约束且暴露污染行() {
        let 连接 = 旧形态数据库();

        // 迁移前：读侧对 NULL 行**不报错**、按 0.0 处理（发现机制的另一半）
        let 迁移前 = 探索数据库::查询能源总量(&连接, 7).expect("NULL 行不得让读取报错");
        assert!(迁移前.abs() < 0.001, "NULL 行按 0.0 处理，实际 {}", 迁移前);

        // 迁移：补 NOT NULL ＋ CHECK
        探索数据库::确保玩家资源约束(&连接).expect("迁移应成功");

        // ① 污染行被搬成 0.0（不是 NULL）
        let 迁移后 = 探索数据库::查询能源总量(&连接, 7).unwrap();
        assert!(迁移后.abs() < 0.001, "污染行应被搬成 0.0，实际 {}", 迁移后);

        // ② 表 SQL 现在真的含 CHECK（旧库被**覆盖**，不是只改 DDL 字符串）
        let 含约束: bool = 连接
            .query_row(
                "SELECT COALESCE((SELECT instr(sql, 'CHECK') FROM sqlite_master WHERE type = 'table' AND name = '玩家资源'), 0) > 0",
                [],
                |行| 行.get(0),
            )
            .unwrap();
        assert!(含约束, "迁移后 sqlite_master 里的建表 SQL 必须含 CHECK");

        // ③ 约束**生效**：往新表塞 NULL 必须被数据库拒绝（旧形态下是能塞进去的）
        let 写NULL = 连接.execute("INSERT INTO 玩家资源 (用户id, 能源总量) VALUES (8, NULL)", []);
        assert!(写NULL.is_err(), "迁移后不得再写入 NULL（NOT NULL/CHECK 应拒绝）");

        // ④ 幂等：再迁一次不报错、不再重建
        探索数据库::确保玩家资源约束(&连接).expect("迁移必须幂等");
    }

    /// ★ `A5`（`VULN-005` 修复 3）：**并发扣减回归** —— 同用户 N 次并发扣减，
    /// 断言「总扣减 ≤ 初始余额」且「余额非负」。
    ///
    /// **判别力（如实标注，`P-18`）**：把 `扣减能源` 换回「先 `查询能源总量` → 再无条件 `UPDATE`」
    /// ⇒ 两个线程可以**同时**通过检查、两次 `UPDATE` 都成功 ⇒ 成功次数可能超过 `初始/单次`
    /// 或余额变负 ⇒ 本测试**红**。⚠️ 但本测试**不能**单独区分「单语句原子」与「两语句全程持同一把锁」
    /// —— 后者也能通过；它证明的是**不变量在并发下依然成立**（这正是审计要的那一条）。
    ///
    /// **为什么用文件库 + 每线程各自连接**：`rusqlite::Connection` 不是 `Sync`，
    /// 且"用同一把 Rust 锁串行化"等于把被测对象锁死 ⇒ 无法暴露竞态。文件库 + 独立连接
    /// 才是**真的并发写**（SQLite 自己的原子性在这里被检验）。
    #[test]
    fn vuln005_并发扣减不透支() {
        use std::sync::{Arc, Barrier};

        let 路径 = std::env::temp_dir().join(format!(
            "semon-t190-{}.db",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .subsec_nanos()
        ));
        let 路径文本 = 路径.to_string_lossy().to_string();

        const 初始余额: f32 = 5.0;
        const 单次: f32 = 1.0;
        const 线程数: usize = 10;

        // 建库并初始化余额
        {
            let 连接 = Connection::open(&路径文本).expect("应能建临时库");
            连接.execute_batch(探索数据库::建表语句()).unwrap();
            连接.busy_timeout(std::time::Duration::from_secs(5)).unwrap();
            探索数据库::增加能源(&连接, 1, 初始余额).unwrap();
        }

        let 闸门 = Arc::new(Barrier::new(线程数));
        let mut 句柄们 = Vec::with_capacity(线程数);
        for _ in 0..线程数 {
            let 路径 = 路径文本.clone();
            let 闸门 = Arc::clone(&闸门);
            句柄们.push(std::thread::spawn(move || {
                // 打开失败也必须过闸门（否则其余线程会在栏栅上永久阻塞 ⇒ 测试挂死）
                // 命名（`P-22`）：局部绑定**不得**叫 `结果`（那是本模块在册的类型别名）
                let 扣减结果 = match Connection::open(&路径) {
                    Ok(连接) => {
                        let _ = 连接.busy_timeout(std::time::Duration::from_secs(5));
                        闸门.wait(); // 尽量让扣减同时发生（放大竞态窗口）
                        探索数据库::扣减能源(&连接, 1, 单次)
                    }
                    Err(e) => {
                        闸门.wait();
                        Err(错误类型::数据库错误(e.to_string()))
                    }
                };
                扣减结果
            }));
        }

        let 结果们: Vec<结果<()>> = 句柄们
            .into_iter()
            .map(|句柄| 句柄.join().expect("线程不应 panic"))
            .collect();
        let 成功次数 = 结果们.iter().filter(|r| r.is_ok()).count();
        let 失败次数 = 结果们.len() - 成功次数;

        let 连接 = Connection::open(&路径文本).unwrap();
        let 余额 = 探索数据库::查询能源总量(&连接, 1).unwrap();

        // ① 余额非负（**透支的直接判据**）
        assert!(余额 >= 0.0, "并发扣减后余额不得为负，实际 {}", 余额);
        // ② 总扣减 ≤ 初始余额
        assert!(
            成功次数 as f32 * 单次 <= 初始余额 + 0.001,
            "成功扣减总额 {} 不得超过初始余额 {}",
            成功次数 as f32 * 单次,
            初始余额
        );
        // ③ 守恒：初始 - 成功次数×单次 == 最终余额（没有"丢了"或"多扣"的扣减）
        assert!(
            (初始余额 - 成功次数 as f32 * 单次 - 余额).abs() < 0.001,
            "守恒被破坏：初始 {}，成功 {} 次，余额 {}",
            初始余额,
            成功次数,
            余额
        );
        assert!(
            失败次数 > 0,
            "本轮实验应出现『能源不足』的失败（否则闸门没起作用、判别力不足）"
        );

        let _ = std::fs::remove_file(&路径);
    }

    /// ★ `t209`：救援幂等键 —— **首次占用成功、重复占用失败**（可失败对照 ＋ 判别力对照）
    ///
    /// **判别力（`P-18`）**：把 `占用救援幂等` 里的 `变化行数 == 1` 判据去掉（改成恒 `true`）⇒
    /// 第 ② 条断言立刻变红；把幂等键换成**客户端可控**分量（例如"本次能源预算/客户端时间戳"）⇒
    /// 第 ③ 条的对照表明"同一次救援能被反复占位" ⇒ 那正是**重复扣减**的入口。
    #[test]
    fn t209_救援幂等键首次占用成功重复占用失败() {
        let 连接 = 测试数据库();

        // ① 首次占用成功（⇒ 由本请求执行扣减）
        assert!(
            探索数据库::占用救援幂等(&连接, 1, 7, 22.0).unwrap(),
            "首次占用必须成功"
        );
        // ② 同键重复占用失败（⇒ **不重复扣减**）
        assert!(
            !探索数据库::占用救援幂等(&连接, 1, 7, 22.0).unwrap(),
            "同一 `(用户id, 会话代次)` 重复占用必须失败（幂等）"
        );
        // ③ 判别力对照：**换一个代次**（= 另一个救援事件）⇒ 允许占用
        assert!(
            探索数据库::占用救援幂等(&连接, 1, 8, 22.0).unwrap(),
            "不同代次 = 不同事件 ⇒ 必须允许占用（否则新救援会被误判为重复）"
        );
        // ④ 读回首扣额（重复触发时用于**日志/审计**：让"本次没扣"与"首扣多少"同时可见；
        //    重复请求的**响应**里 `扣除能源` 恒为 `0.0` —— 见 `查询救援幂等` 的注释）
        assert_eq!(
            探索数据库::查询救援幂等(&连接, 1, 7).unwrap(),
            Some(22.0),
            "必须能读回首次扣除额"
        );
        assert_eq!(
            探索数据库::查询救援幂等(&连接, 1, 99).unwrap(),
            None,
            "未占用过的键必须返回 None"
        );
        // ⑤ 撤销后可重新占用（**不留下卡死状态** ⇒ 救援永远可重试）
        探索数据库::撤销救援幂等(&连接, 1, 7).unwrap();
        assert!(
            探索数据库::占用救援幂等(&连接, 1, 7, 22.0).unwrap(),
            "撤销之后必须可以重新占用"
        );
        // ⑥ 非有限值仍被 `t190` 的**唯一**守卫拦下（幂等键不得成为绕过守卫的入口）
        assert!(
            探索数据库::占用救援幂等(&连接, 2, 1, f32::NAN).is_err(),
            "NaN 扣除额必须被拒（不落库）"
        );
    }
}
