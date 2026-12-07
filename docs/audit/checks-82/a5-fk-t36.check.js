#!/usr/bin/env node
'use strict';
/*
 * ============================================================================================
 * a5-fk-t36.check.js —— `A-5`（`foreign_keys` 不设防）＋ `T-36`（`db.rs` 门禁判定面缺口）的
 *                      源码级／数据级结构门禁
 * ============================================================================================
 * 归属：波次 4 `t3`（`安全与凭据`）。判定面与可失败对照**预注册** = `docs/audit/82-安全面收口判定面契约.md` §四／§五。
 *
 * ── 口径（写死；`P-15` 一名一义） ───────────────────────────────────────────────────────────
 * 1) 「生产段」= 该文件内**第一个** `#[cfg(test)]` 之前的**字节区间**；标记出现次数**必须恰 1**（≠1 ⇒ exit 2）。
 * 2) 一切计数 = **出现次数**（同一串多次出现各计一次；**不是** `rg -c` 的命中行数，`P-19`）。
 * 3) 违例读数口径 = SQLite `PRAGMA foreign_key_check` 的**返回行数**；工具 = `node:sqlite`（Node 内置），
 *    **只读**打开 `data/*.db`；★ 第二方法（交叉核对）= `NOT EXISTS` 计数。工具不可用 ⇒ **exit 2**（响亮失败）。
 * 4) ★ **禁止**用固定长度窗口划判定面（`AGENTS.md §3`）；锚取不到 ⇒ **exit 2**。
 * 5) ★ 本文件是**判据**，被审对象是 `src/**` —— 本文件自身的字面**不入**判定面。
 *
 * ── 被判定项集合（★ 预注册规模 = 10） ───────────────────────────────────────────────────────
 *   A-5 侧（5 项）
 *     A1  单一登记源（**窄口径**）：`src/server/db.rs` 生产段里**可执行形态**
 *         `连接.execute_batch("PRAGMA foreign_keys = ON;")` 出现次数 **恰 1**
 *     A2  全仓唯一性：`src/server/**` 生产段内 `PRAGMA foreign_keys` 的**命中文件数 恰 1**
 *     A3  池化路径全覆盖：`db.rs` 生产段 `.with_init(|连接| 应用连接设置(连接))` 出现次数 **恰 2**
 *     A4  直连写路径覆盖：`creature_db.rs` 生产段 `应用连接设置(&连接)?;` 出现次数 **恰 1**
 *     A5  DDL 声明在册：`db.rs`／`creature_db.rs` 生产段 `REFERENCES` 各 **恰 1**
 *   T-36 侧（5 项）
 *     T1  `S1` 构件在册：`t289_原始串前缀` / `t289_原始串末` 定义各 **恰 1**（测试段）
 *     T2  `S1` 分支在册：块注释分支针 ＋ 原始串分支针 各 **恰 1**（测试段）
 *     T3  四臂在册：`fn t3_S1材料覆盖_方向与四臂()` **恰 1**，且「臂甲/臂乙/臂丙/臂丁」四标记齐
 *     T4  预注册下界**字面不动**：`>= 30` / `>= 13` / `>= 14` 三条断言各 **恰 1**（★ 不得调大凑绿）
 *     T5  `S1` 新材料的**被审文件读数**：`db.rs` 生产段 `/*` = `r"` = `r#"` = `br"` = `cr"` = **0**
 *         （★ 口径外对照：`//` 读数**一并报**，`P-19` 不得只引其一）
 *
 * ── 口径外（★ 不计入判定面规模，也不得被读成 `pass`） ──────────────────────────────────────
 *   (i)  **编译/运行级**：`cargo test` 上四臂**真的跑过** ⇒ 归 `captain` 编译环〔★ **订正 `2026-09-15`（`t5`）**：**本行不构成「成员不能编译」的前提**（旧读法 = **当时值 · 已证伪、不得默认**）；**成员能跑 `cargo check`／`test` 时应当当场实测并自报**（命令 ＋ 退出码 ＋ 关键 stdout）；「归编译环」是**收口口径**（全仓环只在**写者表空**时开跑，`M-23`），**不是**对成员**能力**的断言；★ **现役锚 = 根 `AGENTS.md`（`2026-09-15` 订正版本）**；★ 亦**不得反读**为"成员必然能"；`P-20`：原文不抹除〕。
 *   (ii) 只读连接豁免：`creature_db.rs` 的模板缓存、`star_region_db.rs` 的星域缓存以
 *        `SQLITE_OPEN_READ_ONLY` 打开（**不可能**产生外键违例）⇒ 不接线；★ **点名在册**，不是遗漏。
 *   (iii) 本件里 JS 复刻的判别力对照只证明 **JS 侧掩码**有判别力，**不**证明 Rust 侧实现正确
 *        （等级原词 = **可复现·自写复刻**，`P-18`）。
 *   (iv) `PRAGMA foreign_keys` 是**每连接**开关；本件只能证明**生产写连接**经同一登记源，
 *        **不能**证明"任意第三方连接都被设防"。
 *
 * ── 退出码语义（写死） ──────────────────────────────────────────────────────────────────────
 *   0 = 绿：10/10 通过 **且** 全部可失败对照臂如期
 *   2 = 响亮失败：口径取不到（文件缺失 / `#[cfg(test)]` ≠ 1 / 锚缺失 / `node:sqlite` 不可用）
 *   3 = 项 FAIL（点名具体项）
 *   4 = 臂不如期（可失败对照失败 ⇒ 判别力未被证明）
 * ============================================================================================
 */

const fs = require('fs');
const path = require('path');

const 根 = path.resolve(__dirname, '..', '..', '..');
const 文件 = {
  db: 'src/server/db.rs',
  creature: 'src/server/creature_db.rs',
  star: 'src/server/star_region_db.rs'
};
const 标记 = '#[cfg(test)]';

function 出现次数(源, 子串) {
  let 数 = 0;
  let 从 = 0;
  for (;;) {
    const 位 = 源.indexOf(子串, 从);
    if (位 < 0) return 数;
    数 += 1;
    从 = 位 + 子串.length;
  }
}
function 读(p) {
  const 绝对 = path.join(根, p);
  if (!fs.existsSync(绝对)) return { ok: false, 因: '载体不存在：' + p };
  return { ok: true, 源: fs.readFileSync(绝对, 'utf8') };
}
function 生产段(源, 名) {
  const 数 = 出现次数(源, 标记);
  if (数 !== 1) return { ok: false, 因: 名 + '：`' + 标记 + '` 出现 ' + 数 + ' 次（口径要求恰 1）⇒ 生产段不可判' };
  return { ok: true, 段: 源.slice(0, 源.indexOf(标记)) };
}
/** 测试段 = 第一个 `#[cfg(test)]` 之后（本仓门禁本体住在测试段内） */
function 测试段(源) {
  const k = 源.indexOf(标记);
  return k < 0 ? '' : 源.slice(k);
}

const 针 = {
  A1: '连接.execute_batch("PRAGMA foreign_keys = ON;")',
  A2窄: 'PRAGMA foreign_keys = ON;',
  A3: '.with_init(|连接| 应用连接设置(连接))',
  A4: 'crate::server::db::应用连接设置(&连接)?;',
  A5: 'REFERENCES 用户(id)',
  T1a: 'fn t289_原始串前缀(',
  T1b: 'fn t289_原始串末(',
  T2a: "原[i + 1] == '*'",
  T2b: 'if let Some(前缀长) = t289_原始串前缀(&原, i)',
  T3: 'fn t3_S1材料覆盖_方向与四臂()',
  T3臂: ['臂甲', '臂乙', '臂丙', '臂丁'],
  T4: ['报告块外.段数 >= 30', '报告.含取用点函数数 >= 13', '报告.取用点总数 >= 14'],
  T5: ['/*', 'r"', 'r#"', 'br"', 'cr"'],
  T5对照: '//'
};

function 判源级(源集) {
  const 明细 = [];
  const fail = [];
  const 不可判 = [];
  const db段 = 生产段(源集.db, 文件.db);
  const cr段 = 生产段(源集.creature, 文件.creature);
  for (const r of [db段, cr段]) if (!r.ok) 不可判.push(r.因);
  if (不可判.length) return { 明细, fail, 不可判 };

  const db测 = 测试段(源集.db);

  function 记(id, 描述, 读数, 成立) {
    const 行 = { id, 描述, 读数, 结论: 成立 ? 'PASS' : 'FAIL' };
    明细.push(行);
    if (!成立) fail.push(行);
  }

  const a1 = 出现次数(db段.段, 针.A1);
  记('A1', '单一登记源（窄口径 · 可执行形态）', '出现次数 = ' + a1, a1 === 1);

  // 全仓 src/server 生产段的 PRAGMA foreign_keys 命中文件数（走文件树）
  const 服务器文件 = 走(根 + '/src/server');
  let 命中文件 = 0;
  let 宽计 = 0;
  for (const f of 服务器文件) {
    const s = fs.readFileSync(f, 'utf8');
    const k = s.indexOf(标记);
    const 段 = k < 0 ? s : s.slice(0, k);
    const n = 出现次数(段, 'PRAGMA foreign_keys');
    if (n > 0) {
      命中文件 += 1;
      宽计 += n;
    }
  }
  记('A2', '全仓唯一性（`src/server/**` 生产段，判定面 = ' + 服务器文件.length + ' 个 .rs）', '命中文件数 = ' + 命中文件 + '（宽口径出现次数 = ' + 宽计 + '）', 命中文件 === 1);

  const a3 = 出现次数(db段.段, 针.A3);
  记('A3', '池化路径全覆盖（`db.rs` 两个池）', '出现次数 = ' + a3, a3 === 2);

  const a4 = 出现次数(cr段.段, 针.A4);
  记('A4', '直连写路径覆盖（`creature_db.rs`）', '出现次数 = ' + a4, a4 === 1);

  const a5db = 出现次数(db段.段, 针.A5);
  const a5cr = 出现次数(cr段.段, 针.A5);
  记('A5', 'DDL 声明在册（`db.rs` / `creature_db.rs` 生产段）', 'db = ' + a5db + ' ／ creature = ' + a5cr, a5db === 1 && a5cr === 1);

  const t1a = 出现次数(db测, 针.T1a);
  const t1b = 出现次数(db测, 针.T1b);
  记('T1', '`S1` 构件在册（`t289_原始串前缀` / `t289_原始串末`）', '各出现次数 = ' + t1a + ' ／ ' + t1b, t1a === 1 && t1b === 1);

  const t2a = 出现次数(db测, 针.T2a);
  const t2b = 出现次数(db测, 针.T2b);
  记('T2', '`S1` 分支在册（块注释分支 ＋ 原始串分支）', '各出现次数 = ' + t2a + ' ／ ' + t2b, t2a === 1 && t2b === 1);

  const t3 = 出现次数(db测, 针.T3);
  const 臂缺 = 针.T3臂.filter((x) => 出现次数(db测, x) === 0);
  记('T3', '四臂在册（`t3_S1材料覆盖_方向与四臂` ＋ 臂甲/乙/丙/丁）', '函数 = ' + t3 + ' ／ 缺臂 = ' + (臂缺.length ? 臂缺.join('、') : '无'), t3 === 1 && 臂缺.length === 0);

  const t4 = 针.T4.map((x) => [x, 出现次数(db测, x)]);
  const t4齐 = t4.every(([, n]) => n === 1);
  记('T4', '预注册下界字面不动（不得调大凑绿）', t4.map(([x, n]) => x + ' ⇒ ' + n).join(' ｜ '), t4齐);

  const t5 = 针.T5.map((x) => [x, 出现次数(db段.段, x)]);
  const t5齐 = t5.every(([, n]) => n === 0);
  记(
    'T5',
    '`S1` 新材料的被审文件读数（`db.rs` 生产段；★ 口径 = 出现次数）',
    t5.map(([x, n]) => JSON.stringify(x) + ' = ' + n).join(' ｜ ') + ' ｜ 对照 ' + JSON.stringify(针.T5对照) + ' = ' + 出现次数(db段.段, 针.T5对照),
    t5齐
  );

  return { 明细, fail, 不可判 };
}

function 走(d) {
  const out = [];
  const 递 = (dir) => {
    for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
      const p = dir + '/' + e.name;
      if (e.isDirectory()) 递(p);
      else if (e.name.endsWith('.rs')) out.push(p);
    }
  };
  递(d);
  return out;
}

// ── A-5 数据侧：违例读数（真实库） ＋ 正对照（临时内存库） ────────────────────────────────
function 数据侧() {
  let sqlite;
  try {
    sqlite = require('node:sqlite');
  } catch (e) {
    return { ok: false, 因: 'node:sqlite 不可用 ⇒ 违例读数不可判（响亮失败）' };
  }
  const { DatabaseSync } = sqlite;
  const 库 = ['data/用户.db', 'data/生灵.db', 'data/生灵参考.db', 'data/星域.db'];
  const 报告 = [];
  let 总违例 = 0;
  for (const f of 库) {
    const 绝对 = path.join(根, f);
    if (!fs.existsSync(绝对)) {
      报告.push(f + '：不存在（跳过）');
      continue;
    }
    const db = new DatabaseSync(绝对, { readOnly: true });
    let n = 'N/A';
    try {
      n = db.prepare('PRAGMA foreign_key_check').all().length;
      总违例 += n;
    } catch (e) {
      n = 'ERR:' + e.message;
    }
    报告.push(f + '（' + fs.statSync(绝对).size + ' B）：`PRAGMA foreign_key_check` 返回行数 = ' + n);
    db.close();
  }
  // 正对照（可失败）：FK 关着插入孤儿 ⇒ 同一读数必须 > 0
  const c = new DatabaseSync(':memory:', { enableForeignKeyConstraints: false });
  c.exec('CREATE TABLE 父 (id INTEGER PRIMARY KEY); CREATE TABLE 子 (id INTEGER PRIMARY KEY, 父id INTEGER REFERENCES 父(id));');
  c.exec('INSERT INTO 子 (id, 父id) VALUES (1, 999);');
  const 对照 = c.prepare('PRAGMA foreign_key_check').all().length;
  c.close();
  return { ok: true, 报告, 总违例, 对照 };
}

// ── main ──────────────────────────────────────────────────────────────────────────────────
console.log('== `A-5` ＋ `T-36` 结构门禁 ==');
console.log('口径：被判定项 = 10（预注册，`docs/audit/82-安全面收口判定面契约.md §四／§五`）；计数口径 = 出现次数；生产段 = 首个 `#[cfg(test)]` 之前');
console.log('');

const 源集 = {};
for (const [名, p] of Object.entries(文件)) {
  const r = 读(p);
  if (!r.ok) {
    console.error('[响亮失败] ' + r.因);
    process.exit(2);
  }
  源集[名] = r.源;
}

const 判果 = 判源级(源集);
if (判果.不可判.length) {
  for (const 因 of 判果.不可判) console.error('[响亮失败·不可判] ' + 因);
  process.exit(2);
}
for (const 行 of 判果.明细) {
  console.log('  [' + 行.结论 + '] ' + 行.id + ' —— ' + 行.描述);
  console.log('         读数：' + 行.读数);
}
const PASS = 判果.明细.filter((x) => x.结论 === 'PASS').length;
const FAIL = 判果.fail.length;
console.log('  【判定分解】PASS = ' + PASS + ' ｜ FAIL = ' + FAIL + ' ｜ 不可判 = 0 ｜ 未覆盖（口径外，不计入）= 4 ｜ 合计（判定面规模）= 10');

if (FAIL > 0) {
  console.error('[响亮失败] 现役有 ' + FAIL + ' 项 FAIL ⇒ 点名：' + 判果.fail.map((x) => x.id).join('、'));
  process.exit(3);
}

console.log('');
console.log('== A-5 数据侧（违例读数 ＋ 正对照）==');
const 数据 = 数据侧();
if (!数据.ok) {
  console.error('[响亮失败] ' + 数据.因);
  process.exit(2);
}
for (const r of 数据.报告) console.log('   ' + r);
console.log('   合计违例（口径 = `PRAGMA foreign_key_check` 返回行数，工具 = node:sqlite 只读） = ' + 数据.总违例);
console.log('   ★ 正对照（可失败）：FK 关着插入孤儿 ⇒ 同一读数 = ' + 数据.对照 + '（必须 > 0，否则读数方法恒真 ⇒ 不算验证）');
if (!(数据.对照 > 0)) {
  console.error('[响亮失败] 正对照未红 ⇒ 违例读数方法无判别力（`AGENTS.md §3` 恒真条）');
  process.exit(4);
}
if (数据.总违例 !== 0) {
  console.error('[响亮失败] 既有数据存在外键违例 ' + 数据.总违例 + ' 行 ⇒ 开启 FK 前必须先迁移（如实上报，不得静默）');
  process.exit(3);
}

console.log('');
console.log('== 可失败对照（JS 复刻；等级 = 可复现·自写复刻，`P-18`）==');
// JS 侧 S1 掩码（复刻）：块注释（含嵌套）／原始串族／字符串／字符字面量／行注释 → 一律置空
function 掩码(源) {
  const 出 = [];
  let i = 0;
  const 是标识 = (c) => /[A-Za-z0-9_\u4e00-\u9fff]/.test(c);
  while (i < 源.length) {
    const c = 源[i];
    // 原始串族
    if ((c === 'r' || c === 'b' || c === 'c') && (i === 0 || !是标识(源[i - 1]))) {
      let j = i;
      if (源.startsWith('br', j) || 源.startsWith('cr', j)) j += 2;
      else if (源[j] === 'r') j += 1;
      else j = -1;
      if (j > 0) {
        let k = j;
        let 井 = 0;
        while (源[k] === '#') { 井 += 1; k += 1; }
        if (源[k] === '"') {
          k += 1;
          let 终 = -1;
          while (k < 源.length) {
            if (源[k] === '"') {
              let m = k + 1;
              let 数 = 0;
              while (源[m] === '#' && 数 < 井) { 数 += 1; m += 1; }
              if (数 === 井) { 终 = m; break; }
            }
            k += 1;
          }
          if (终 > 0) { 出.push(' '.repeat(终 - i)); i = 终; continue; }
        }
      }
    }
    // 块注释（含嵌套）
    if (c === '/' && 源[i + 1] === '*') {
      let 深 = 0;
      let j = i;
      while (j < 源.length - 1) {
        if (源[j] === '/' && 源[j + 1] === '*') { 深 += 1; j += 2; continue; }
        if (源[j] === '*' && 源[j + 1] === '/') { 深 -= 1; j += 2; if (深 === 0) break; continue; }
        j += 1;
      }
      const 终 = 深 === 0 ? j : 源.length;
      出.push(' '.repeat(终 - i));
      i = 终;
      continue;
    }
    if (c === '/' && 源[i + 1] === '/') {
      let j = i;
      while (j < 源.length && 源[j] !== '\n') j += 1;
      出.push(' '.repeat(j - i));
      i = j;
      continue;
    }
    if (c === '"') {
      let j = i + 1;
      while (j < 源.length) {
        if (源[j] === '\\') { j += 2; continue; }
        if (源[j] === '"') { j += 1; break; }
        j += 1;
      }
      出.push(' '.repeat(j - i));
      i = j;
      continue;
    }
    if (c === "'") {
      // 字符/字节字面量与生命周期：只跳过 `'x'` / `'\n'` / `'\''` 形态
      const m = 源.slice(i).match(/^'(\\.[^']*|[^'\\])'/);
      if (m) { 出.push(' '.repeat(m[0].length)); i += m[0].length; continue; }
    }
    出.push(c);
    i += 1;
  }
  return 出.join('');
}
const 针甲 = '获取' + '连接(';
const 针乙 = '.' + '连接(';
const 真源 = 源集.db;
const 基线 = 出现次数(掩码(真源), 针甲);
const 开 = '/' + '*';
const 闭 = '*' + '/';
const 臂 = [];
{
  const 甲 = 真源 + '\n' + 开 + ' 外级 ' + 针甲 + ' ' + 开 + ' 内级 ' + 闭 + ' ' + 针乙 + ' 尾级 ' + 闭 + '\n';
  臂.push(['甲（块注释·含嵌套）', 甲, 基线]);
  const 原开 = 'r' + '#' + '"';
  const 原闭 = '"' + '#';
  const 乙 = 真源 + '\nlet _甲 = ' + 原开 + '含 " 引号 ' + 针甲 + 原闭 + ';\n';
  臂.push(['乙（原始串·内容内嵌引号）', 乙, 基线]);
  const 丙 = 真源 + '\nlet 丙甲 = 库' + 针甲 + 'zzz);\n';
  臂.push(['丙（真代码区注入 ⇒ 必须变）', 丙, 基线 + 1]);
}
let 臂不如期 = 0;
for (const [名, 变异, 期望值] of 臂) {
  if (变异 === 真源) {
    console.error('[响亮失败] ' + 名 + '：变异未生效 ⇒ 对照恒真');
    process.exit(4);
  }
  const 实 = 出现次数(掩码(变异), 针甲);
  const 如期 = 实 === 期望值;
  if (!如期) 臂不如期 += 1;
  console.log('  [' + (如期 ? '如期' : '不如期') + '] ' + 名 + ' ⇒ 掩码后 `' + 针甲 + '` 读数 = ' + 实 + '；期望 = ' + 期望值);
}
console.log('  【对照分解】如期 = ' + (臂.length - 臂不如期) + ' ／ ' + 臂.length + '（对照规模 = ' + 臂.length + ' ≠ 0）');
if (臂不如期 > 0) {
  console.error('[响亮失败] ' + 臂不如期 + ' 臂不如期 ⇒ JS 侧掩码判别力未被证明');
  process.exit(4);
}

console.log('');
console.log('OK：源级 10/10 PASS ＋ 违例读数 0（正对照 > 0）＋ JS 侧对照 3/3 如期。');
console.log('★ 口径外（不计入）：编译/运行级四臂真跑归 `captain` 编译环；只读连接豁免；JS 复刻≠Rust 实现正确；每连接语义边界。');
process.exit(0);
