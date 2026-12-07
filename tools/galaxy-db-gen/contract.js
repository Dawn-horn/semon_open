/* =====================================================================
 * tools/galaxy-db-gen/contract.js —— `data/星域.db` 的**列契约**（★ `t243`／T-28 `N6b`）
 *
 * 为什么有它：`data/星域.db` 的 DDL **在全库不存在**（无建库脚本）⇒ 唯一的对齐基准就是
 * `src/server/star_region_db.rs` 的**读取面**。本模块把那份读取面**机器可读地**抽出来：
 *   · 列的**名字与顺序** ← 该文件里 `连接.prepare("SELECT … FROM <表>")` 的列表（逐字）；
 *   · 列的**类型与可空性** ← 同一函数里 `let <名>: <T> = 行.get(<i>)` 的 `T`（`i` 决定它对应第几列）。
 * ⇒ **契约由代码派生，不由本文档手抄**（`P-19`：口径必须可复算）。
 *
 * 口径（写死）：
 *   · Rust → SQLite 亲和性映射：`u32/u64/i32/i64/usize/isize → INTEGER`；`f32/f64 → REAL`；`String → TEXT`；
 *     `Option<T>` ⇒ **可空**，内层类型按前两条映射（`Option<String> → TEXT`／`Option<u32> → INTEGER`）。
 *   · **主键 = 该表 SELECT 的第 1 列**（`星域.星域id` / … / `地形能源消耗.地形类型`）。
 *   · 解析结果**必须恰为 9 张表**，否则**响亮失败**（`P-23`：判定面规模必须被断言）。
 * ===================================================================== */
'use strict';

const fs = require('fs');
const path = require('path');

/** 本工具认定的 9 张表（顺序 = `star_region_db.rs` 的加载顺序）。 */
const 期望表 = ['星域', '星球', '大陆', '格子', '事件', '事件链', '事件链节点', '剧情节点', '地形能源消耗'];

/** Rust 类型 → SQLite 亲和性 + 可空性。 */
function 类型映射(类型) {
  const t = 类型.trim();
  const 可空 = /^Option\s*</.test(t);
  const 内层 = 可空 ? t.replace(/^Option\s*</, '').replace(/>$/, '').trim() : t;
  let 亲和;
  if (/^(u8|u16|u32|u64|usize|i8|i16|i32|i64|isize)$/.test(内层)) { 亲和 = 'INTEGER'; }
  else if (/^(f32|f64)$/.test(内层)) { 亲和 = 'REAL'; }
  else if (内层 === 'String') { 亲和 = 'TEXT'; }
  else { throw new Error('未知 Rust 类型，无法映射：' + 类型); }
  return { 亲和, 可空, 内层 };
}

/**
 * 从 `star_region_db.rs` 抽契约。
 * 独立实现一：**按整文件扫 `"SELECT … FROM <表>"` 字面 + 按函数块扫 `let … : T = 行.get(i)`**。
 */
function 解析契约(rs路径) {
  const 源 = fs.readFileSync(rs路径, 'utf8');

  // ① 表 → SELECT 列清单（逐字取自代码字面）
  const 表列 = new Map();
  const 列集 = /"SELECT\s+([^"]+?)\s+FROM\s+([^\s"]+)\s*"/g;
  let m;
  while ((m = 列集.exec(源)) !== null) {
    const 表 = m[2];
    if (期望表.indexOf(表) < 0) { continue; }              // 只看 9 张表（其它 SELECT，如 sqlite_master，忽略）
    const 列 = m[1].split(',').map((s) => s.trim()).filter(Boolean);
    if (表列.has(表)) { throw new Error('同一张表出现多个 SELECT，契约有歧义：' + 表); }
    表列.set(表, 列);
  }

  // ② 函数块 → `let …: T = 行.get(i)` 表（用于取每列的类型/可空性）
  const 函数块 = /fn\s+加载([^\s(]+)表\s*\(/g;
  const 块 = [];
  while ((m = 函数块.exec(源)) !== null) { 块.push({ 表: m[1], 起: m.index }); }
  const 取类型 = (表) => {
    const i = 块.findIndex((b) => b.表 === 表);
    if (i < 0) { throw new Error('找不到加载函数：加载' + 表 + '表'); }
    const 体 = 源.slice(块[i].起, i + 1 < 块.length ? 块[i + 1].起 : 源.length);
    const 出 = new Map();
    const 读 = /let\s+[^:：]+:\s*([A-Za-z0-9_]+(?:\s*<[^>]*>)?)\s*=\s*行\.get\((\d+)\)/g;
    while ((m = 读.exec(体)) !== null) { 出.set(Number(m[2]), m[1].trim()); }
    if (出.size === 0) { throw new Error('函数块里找不到任何 `行.get(i)` 类型注解：加载' + 表 + '表'); }
    return 出;
  };

  const 契约 = 期望表.map((表) => {
    const 列 = 表列.get(表);
    if (!列) { throw new Error('代码里找不到该表的 SELECT：' + 表); }
    const 类型 = 取类型(表);
    const 列项 = 列.map((名, 序) => {
      const t = 类型.get(序);
      if (!t) { throw new Error('第 ' + 序 + ' 列没有类型注解 ⇒ 契约不可信：' + 表 + '.' + 名); }
      const { 亲和, 可空 } = 类型映射(t);
      return { 序, 名, rust类型: t, sql类型: 亲和, 可空 };
    });
    // 完整性：类型注解的**下标集合**必须恰为 0..n-1（少一个即契约可疑 ⇒ 响亮失败）
    const 下标 = [...类型.keys()].sort((a, b) => a - b);
    if (下标.length !== 列项.length || 下标.some((v, k) => v !== k)) {
      throw new Error('类型注解下标与列数不吻合（' + 表 + '）：注解 ' + JSON.stringify(下标) + '，列数 ' + 列项.length);
    }
    return { 表, 主键: 列项[0].名, 列: 列项 };
  });

  if (契约.length !== 期望表.length) { throw new Error('契约表数 ' + 契约.length + ' ≠ 期望 ' + 期望表.length); }
  if (表列.size !== 期望表.length) { throw new Error('代码里只找到 ' + 表列.size + ' 张表的 SELECT ≠ ' + 期望表.length); }
  return 契约;
}

/** 由契约生成 `CREATE TABLE`（列名/顺序**逐字**取自契约；主键 = 第 1 列）。 */
function 建DDL(表契约) {
  const 列 = 表契约.列.map((c, i) => {
    const 段 = ['  ' + 引(c.名), c.sql类型];
    if (i === 0) { 段.push('PRIMARY KEY'); } else if (!c.可空) { 段.push('NOT NULL'); }
    return 段.join(' ');
  });
  return 'CREATE TABLE ' + 引(表契约.表) + ' (\n' + 列.join(',\n') + '\n);';
}

/** 标识符引用（中文表名/列名一律加双引号）。 */
function 引(名) { return '"' + String(名).replace(/"/g, '""') + '"'; }

/** SQL 字面量。 */
function 字面(v) {
  if (v === null || v === undefined) { return 'NULL'; }
  if (typeof v === 'number') { return Number.isFinite(v) ? String(v) : 'NULL'; }
  return "'" + String(v).replace(/'/g, "''") + "'";
}

module.exports = { 期望表, 解析契约, 建DDL, 引, 字面, 类型映射 };

if (require.main === module) {
  const rs = path.join(__dirname, '..', '..', 'src', 'server', 'star_region_db.rs');
  const 契约 = 解析契约(rs);
  console.log('=== `contract.js`：从 `' + path.relative(path.join(__dirname, '..', '..'), rs) + '` 派生的列契约 ===');
  console.log('表数（判定面规模，P-23）= ' + 契约.length);
  for (const t of 契约) {
    console.log('  ' + t.表 + '（主键 ' + t.主键 + '，列数 ' + t.列.length + '）');
    for (const c of t.列) { console.log('      [' + c.序 + '] ' + c.名 + '  ← ' + c.rust类型 + ' ⇒ ' + c.sql类型 + (c.可空 ? ' NULL' : ' NOT NULL')); }
  }
}
