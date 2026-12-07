/* =====================================================================
 * tools/galaxy-db-gen/sqlite.js —— `sqlite3.exe` 的**唯一调用层**（★ `t243`；零依赖）
 *
 * ★ 两条本单现场实测的硬约束（等级 = 可复现）——**都不是"我以为"，是跑出来的**：
 *   ① **不能把中文 SQL 当命令行参数**：参数被本机码页转码 ⇒ 实测 `Error: in prepare, no such table: <乱码>`（退出码非 0）。
 *      ⇒ **SQL 一律落 `.sql` 文件**再用 `.read`（文件字节是 UTF-8，CLI 按 UTF-8 解析）。
 *   ② ★★ **不能把中文库名当命令行参数**：CLI 会把 `data/星域.db` 转成
 *      **字面 `U+FFFD U+FFFD U+FFFD U+FFFD + '.db'`** 的**另一个文件**（实测：`data/` 里出现该乱码名文件 290816 B，
 *      而 `Test-Path 'data/星域.db'` = `False`）⇒ node 的 fs 与 CLI 会**各看一个文件**。
 *      ⇒ **建库**：先建到 **ASCII 临时名**，再用 **node 的 fs** 改名到中文目标（node 的 Unicode 路径 API 正确）；
 *        **查询**：对真实文件建一个 **ASCII 硬链接别名**（同 inode，不复制），CLI 只认 ASCII 名。
 *   ③ 顺带同源纪律：node 子进程**不要用默认 `stdio:'pipe'`**（本沙箱拿不到退出码）⇒ stdout 交给 `.once <文件>` 再读。
 * ===================================================================== */
'use strict';

const fs = require('fs');
const path = require('path');
const { spawnSync } = require('child_process');

const 临时目录 = path.join(__dirname, '.sqlite-tmp');
let 序号 = 0;
const 正斜杠 = (p) => p.split(path.sep).join('/');
const 是ASCII = (s) => /^[\x20-\x7E]+$/.test(s);

/** 定位 `sqlite3.exe`：环境变量 → 已知路径 → PATH。 */
function 找sqlite3() {
  for (const c of [process.env.SQLITE3, 'C:\\msys64\\mingw64\\bin\\sqlite3.exe', 'sqlite3']) {
    if (!c) { continue; }
    if (spawnSync(c, ['--version'], { stdio: ['ignore', 'ignore', 'ignore'] }).status === 0) { return c; }
  }
  throw new Error('找不到可用的 sqlite3（试过 SQLITE3 环境变量 / C:\\msys64\\mingw64\\bin / PATH）');
}

/** 给真实库路径弄一个 **ASCII 别名**（硬链接优先；失败则复制）。返回 { 路径, 清理 }。 */
function 别名(真实路径) {
  if (是ASCII(真实路径)) { return { 路径: 真实路径, 清理: () => {} }; }
  const p = path.join(path.dirname(真实路径), '.alias-' + process.pid + '-' + (++序号) + '.db');
  try { fs.linkSync(真实路径, p); } catch (e) { fs.copyFileSync(真实路径, p); }
  return { 路径: p, 清理: () => { try { fs.rmSync(p, { force: true }); } catch (e) { /* 忽略 */ } } };
}

/** 跑一段 SQL（落文件）并返回 `.once` 抓到的 stdout。 */
function 跑(EXE, db路径, sql, 模式, 要输出) {
  fs.mkdirSync(临时目录, { recursive: true });
  const 号 = ++序号;
  const q = path.join(临时目录, 'q' + 号 + '.sql');
  const o = path.join(临时目录, 'o' + 号 + '.txt');
  const 头 = '.mode ' + (模式 || 'list') + '\n';
  const 文本 = 要输出 === false ? 头 + sql + '\n' : 头 + '.once ' + 正斜杠(o) + '\n' + sql + '\n';
  fs.writeFileSync(q, 文本, 'utf8');
  const r = spawnSync(EXE, [db路径, '.bail on', '.read ' + 正斜杠(q)], { stdio: ['ignore', 'ignore', 'inherit'] });
  const 出 = fs.existsSync(o) ? fs.readFileSync(o, 'utf8') : '';
  fs.rmSync(q, { force: true }); fs.rmSync(o, { force: true });
  return { 状态: (typeof r.status === 'number') ? r.status : null, 出 };
}

/** 只读查询（返回文本）。 */
function 查询(EXE, 真实路径, sql, 模式) {
  const a = 别名(真实路径);
  try { return 跑(EXE, a.路径, sql, 模式, true); } finally { a.清理(); }
}

/** 只读查询（返回 JSON 行数组）。 */
function 查询行(EXE, 真实路径, sql) {
  const r = 查询(EXE, 真实路径, sql, 'json');
  if (r.状态 !== 0) { throw new Error('查询失败（退出码 ' + r.状态 + '）：' + sql.slice(0, 90)); }
  return JSON.parse(r.出 || '[]');
}

/** 建库：**ASCII 临时名建 → node 改名到中文目标**（见文件头 ②）。 */
function 建库(EXE, 真实目标, sql) {
  const dir = path.dirname(真实目标);
  fs.mkdirSync(dir, { recursive: true });
  const 临 = path.join(dir, '.build-' + process.pid + '.db');
  for (const w of ['', '-wal', '-shm', '-journal']) { if (fs.existsSync(临 + w)) { fs.rmSync(临 + w); } }
  const 码 = 跑(EXE, 临, sql, 'list', false).状态;
  if (码 !== 0) { return 码; }
  if (fs.existsSync(真实目标)) { fs.rmSync(真实目标); }          // node 的 Unicode 路径 API ⇒ 删得掉真名
  fs.renameSync(临, 真实目标);
  return 0;
}

/** 改一个**副本**（对照用）：副本先用 node 复制到 ASCII 名，再交给 CLI 改。 */
function 改副本(EXE, 真实路径, sql) {
  const dir = path.dirname(真实路径);
  const 临 = path.join(dir, '.copy-' + process.pid + '-' + (++序号) + '.db');
  fs.copyFileSync(真实路径, 临);
  const 码 = 跑(EXE, 临, sql, 'list', false).状态;
  return { 路径: 临, 状态: 码 };
}

function 清临时() { fs.rmSync(临时目录, { recursive: true, force: true }); }

/* ★ `t256` **根治**：本模块的会话临时目录 `.sqlite-tmp/` 原先只在显式调用 `清临时()` 时才消失，
 *   而**主流程不调用** ⇒ 每跑一次 `gen.js`/`verify.js` 都**留下一个空目录**（实测：`t256` 开工清点发现它）。
 *   ⇒ 改为**进程退出时自动清**（同步 `rmSync`，`exit` 钩子允许）—— 任何调用方都不必记得清。 */
process.on('exit', () => { try { 清临时(); } catch (e) { /* 忽略 */ } });

module.exports = { 找sqlite3, 查询, 查询行, 建库, 改副本, 清临时, 别名, 是ASCII };
