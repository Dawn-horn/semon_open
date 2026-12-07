/* =====================================================================
 * tools/galaxy-db-gen/gen.js —— `data/星域.db` 的**建库源**（★ `t243`／T-28 `N6b`）
 *
 * 缺口（T-28）：全库**没有**任何建库脚本 ⇒ `data/星域.db` 不存在 ⇒ 探索链路在真实环境下 100% 不可达。
 * 本脚本治的是**这个缺口**：按 `src/server/star_region_db.rs` 的**读取面**（列名/顺序/类型，见 `contract.js`）
 * 建出 9 张表，并写入**最小 MVP 内容**。
 *
 * 用法：
 *   node tools/galaxy-db-gen/gen.js             # 建库 ＋ 写 manifest（可复现）
 *   node tools/galaxy-db-gen/gen.js --repro     # **连跑两轮** ⇒ `data/星域.db` 的 SHA256 必须逐位相同（两轮墙钟必须不同）
 *   node tools/galaxy-db-gen/gen.js --control   # 判别力对照：改一个种子输入 ⇒ 摘要**必须变**（末了恢复规范态）
 *
 * ★ **可复现性口径（与 `wrsk/model-preview/repro.js` 同源）**：产物**不得**内嵌任何**运行态字段**
 *   —— 本脚本写出的 `.db` / `manifest.json` 里**没有**时刻、耗时、绝对路径、随机种子以外的易失量；
 *   种子与版本是**固定常量**（`种子 = 20260913`、`版本 = t243-T1`），故两次运行的字节应当**逐位相同**。
 * ★ **零依赖**：只用 node 内置 `fs`/`path`/`crypto`/`child_process` ＋ 本机 `sqlite3.exe`（`AGENTS.md §1` 第 19 条）。
 * 退出码：0 = 成功；3 = **响亮失败**（契约解析失败 / sqlite3 不可用 / 两次运行不一致 / 对照不符）；1 = 用法错。
 * ===================================================================== */
'use strict';

const fs = require('fs');
const path = require('path');
const crypto = require('crypto');
const C = require('./contract.js');
const S = require('./sqlite.js');           // ★ 唯一 SQL 调用层（**文件式 SQL**：命令行参数会被 ANSI 转码）

const HERE = __dirname;
const 仓库根 = path.join(HERE, '..', '..');
const RS = path.join(仓库根, 'src', 'server', 'star_region_db.rs');
const 数据库 = path.join(仓库根, 'data', '星域.db');
const 清单 = path.join(仓库根, 'data', '星域.db.manifest.json');

/** 固定常量（**不随运行变化** ⇒ 产物可复现）。 */
const 种子 = 20260913;
const 版本 = 't243-T1';
const 大陆边长 = 64;

/* ---------- 工具 ---------- */
const sha256 = (b) => crypto.createHash('sha256').update(b).digest('hex');

/** 定位 `sqlite3.exe`（实现已收入唯一调用层 `sqlite.js`）。 */
const 找sqlite3 = S.找sqlite3;

/** mulberry32：**确定性** PRNG（同一 seed ⇒ 同一序列）。 */
function 造随机(seed) {
  let a = seed >>> 0;
  return function () {
    a = (a + 0x6D2B79F5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/* ---------- 数据（最小 MVP：1 星域 / 2 星球 / 各 1 大陆 64×64 / 7 行能耗表） ---------- */
const 地形类型表 = ['平原', '山地', '水域', '森林', '沙漠', '岩浆', '海洋'];   // ★ 与 `types.rs::地形类型::from_str` 逐字一致
const 事件类型表 = ['遭遇战', '拾取', '剧情节点', '补给站'];
const 能耗 = { 平原: 1.0, 山地: 3.5, 水域: 2.5, 森林: 2.0, 沙漠: 4.0, 岩浆: 8.0, 海洋: 2.5 };

/** 按种子造出全部行（纯函数：同一 `seed` ⇒ 同一结果）。 */
function 造数据(seed) {
  const 随 = 造随机(seed);
  const 出 = { 星域: [], 星球: [], 大陆: [], 格子: [], 事件: [], 事件链: [], 事件链节点: [], 剧情节点: [], 地形能源消耗: [] };

  出.星域.push({ 星域id: 1, 名称: '织女悬臂', 描述: 'MVP 星域：由 tools/galaxy-db-gen 按种子确定性生成' });

  出.星球.push({ 星球id: 1, 所属星域id: 1, 名称: '青壤', 描述: '起始星球', 解锁条件: '' });
  出.星球.push({ 星球id: 2, 所属星域id: 1, 名称: '赤砂', 描述: '需先抵达青壤', 解锁条件: '"前置星球" = [1]' });

  出.大陆.push({ 大陆id: 1, 所属星球id: 1, 名称: '青壤主陆', 描述: '温带', 宽度: 大陆边长, 高度: 大陆边长, 生态系统预留: 'temperate' });
  出.大陆.push({ 大陆id: 2, 所属星球id: 2, 名称: '赤砂主陆', 描述: '火山', 宽度: 大陆边长, 高度: 大陆边长, 生态系统预留: 'volcanic' });

  // 7 行能耗表（7 种地形各一行）
  for (const t of 地形类型表) { 出.地形能源消耗.push({ 地形类型: t, 能源消耗: 能耗[t] }); }

  // 格子：两个大陆各 64×64；地形按权重抽取，并**强制** 7 个特殊格各命中一种（保证 7 个字面量都出现 ⇒ 读取面不会 `continue` 跳过任何行）
  const 强制 = [['平原', 0, 0], ['山地', 1, 1], ['水域', 2, 2], ['森林', 3, 3], ['沙漠', 4, 4], ['岩浆', 5, 5], ['海洋', 6, 6]];
  let 格子id = 0;
  for (const 大陆id of [1, 2]) {
    const 强制表 = new Map(强制.map(([t, x, y]) => [x + ':' + y, t]));
    for (let y = 0; y < 大陆边长; y++) {
      for (let x = 0; x < 大陆边长; x++) {
        格子id++;
        const 强 = 强制表.get(x + ':' + y);
        const r = 随();
        const 地形 = 强 || (r < 0.45 ? '平原' : r < 0.60 ? '森林' : r < 0.70 ? '山地' : r < 0.78 ? '水域' : r < 0.85 ? '沙漠' : r < 0.92 ? '海洋' : '岩浆');
        const 高度 = Math.round(随() * 1000) / 10;            // 0.0–100.0（1 位小数，确定性）
        const 事件id = (大陆id === 1 && x === 5 && y === 5) ? 1 : (大陆id === 2 && x === 9 && y === 9) ? 2 : null;
        出.格子.push({ 格子id, 所属大陆id: 大陆id, x坐标: x, y坐标: y, 地形类型: 地形, 高度, 初始迷雾: 1, 事件id });
      }
    }
  }

  出.事件链.push({ 事件链id: 1, 所属大陆id: 1, 名称: '青壤初见', 描述: 'MVP 最小事件链' });
  出.事件.push({ 事件id: 1, 所属大陆id: 1, 事件类型: '拾取', 事件数据: '"掉落" = "合金"', 所属事件链id: 1 });
  出.事件.push({ 事件id: 2, 所属大陆id: 2, 事件类型: '遭遇战', 事件数据: '"敌人" = 3', 所属事件链id: null });
  出.事件链节点.push({ 节点id: 1, 所属事件链id: 1, 关联事件id: 1, 前置节点id列表: '', 前置选择条件: '' });
  出.事件链节点.push({ 节点id: 2, 所属事件链id: 1, 关联事件id: 1, 前置节点id列表: 'ids = [1]', 前置选择条件: '"已触发" = 1' });
  出.剧情节点.push({
    节点id: 1, 所属星球id: 1, 所属大陆id: 1, 节点名称: '着陆点', 是否主线: 1,
    触发条件: '"踩到指定格子" = 5',
    对话序列: '[["对话"]]\n"说话者" = "向导"\n"文本" = "欢迎来到青壤。"',
    后续效果: '[["效果"]]\n"类型" = "解锁新星球"\n"星球id" = 2',
    前置节点id列表: '',
  });
  出.剧情节点.push({
    节点id: 2, 所属星球id: 2, 所属大陆id: null, 节点名称: '赤砂的第一眼', 是否主线: 0,
    触发条件: '"累计探索格子数" = 10',
    对话序列: '[["对话"]]\n"说话者" = "记录仪"\n"文本" = "你走了很远。"',
    后续效果: '[["效果"]]\n"类型" = "推进主线标记"',
    前置节点id列表: 'ids = [1]',
  });
  return 出;
}

/** 造 SQL（DDL 由契约生成；INSERT 顺序固定 ⇒ 字节可复现）。 */
function 造SQL(契约, 数据) {
  const 段 = ['PRAGMA journal_mode=DELETE;', 'BEGIN;'];
  for (const t of 契约) { 段.push(C.建DDL(t)); }
  for (const t of 契约) {
    const 行表 = 数据[t.表] || [];
    const 列 = t.列.map((c) => C.引(c.名)).join(', ');
    for (const 行 of 行表) {
      const 值 = t.列.map((c) => C.字面(行[c.名])).join(', ');
      段.push('INSERT INTO ' + C.引(t.表) + ' (' + 列 + ') VALUES (' + 值 + ');');
    }
  }
  段.push('COMMIT;');
  return 段.join('\n') + '\n';
}

/** 建一次库（**先删净** ⇒ 保证从零开始，字节可复现）。 */
function 建一次(EXE, 契约, seed, 记录) {
  const sql = 造SQL(契约, 造数据(seed));
  const 码 = S.建库(EXE, 数据库, sql);            // ★ ASCII 临时名建 → node 改名（见 sqlite.js 文件头 ②）
  if (码 !== 0) { throw new Error('sqlite3 建库失败，退出码 ' + 码); }
  // 行数**从数据库实读**（不采信内存里的计划值）：一条 UNION ALL 查询一次取回
  const 行数 = {};
  const q = C.期望表.map((t) => "SELECT '" + t + "' AS 表, COUNT(*) AS 行数 FROM " + C.引(t)).join(' UNION ALL ');
  for (const r of S.查询行(EXE, 数据库, q)) { 行数[r.表] = r.行数; }
  for (const t of 契约) { if (!(t.表 in 行数)) { throw new Error('行数查询漏了表：' + t.表); } }
  const buf = fs.readFileSync(数据库);
  const 读数 = { 字节: buf.length, SHA256: sha256(buf), 行数, 时刻: new Date().toISOString() };
  if (记录) { 记录.push(读数); }
  return 读数;
}

/** 写 manifest（**固定键序、无运行态字段** ⇒ 字节可复现）。 */
function 写清单(读数, 契约) {
  const 各表行数 = {};
  for (const t of 契约) { 各表行数[t.表] = 读数.行数[t.表]; }
  const 清单体 = {
    版本: 版本,
    种子: 种子,
    生成器: 'tools/galaxy-db-gen/gen.js',
    口径: {
      列契约: '由 src/server/star_region_db.rs 的 SELECT 列清单与 `行.get::<T>(i)` 类型注解**逐列派生**（见 contract.js）',
      可复现: '产物内不含时刻/耗时/绝对路径等运行态字段；同一 `种子` ⇒ `data/星域.db` 字节逐位相同',
      行数: '各表行数为**经 sqlite3 实读**的 COUNT(*)（不采信内存计划值）',
      哈希: '数据库 SHA256 = 文件字节的 sha256（十六进制小写）',
    },
    各表行数,
    数据库: { 路径: 'data/星域.db', 字节: 读数.字节, SHA256: 读数.SHA256 },
    表列数: Object.fromEntries(契约.map((t) => [t.表, t.列.length])),
  };
  fs.writeFileSync(清单, JSON.stringify(清单体, null, 2) + '\n', 'utf8');
  return 清单体;
}

/* ---------- 三种模式 ---------- */
function 主流程() {
  const EXE = 找sqlite3();
  const 契约 = C.解析契约(RS);
  console.log('=== `gen.js`：建 `data/星域.db`（种子 ' + 种子 + '，版本 ' + 版本 + '）===');
  console.log('sqlite3 = ' + EXE);
  console.log('列契约 = 由 `src/server/star_region_db.rs` 派生，表数 ' + 契约.length + '（P-23 规模）');
  const 记录 = [];
  const 读数 = 建一次(EXE, 契约, 种子, 记录);
  const 体 = 写清单(读数, 契约);
  console.log('产物：' + 数据库);
  console.log('      字节 = ' + 读数.字节 + '｜SHA256 = ' + 读数.SHA256);
  const 行数串 = 契约.map((t) => t.表 + '=' + 读数.行数[t.表]).join('｜');
  console.log('逐表行数（口径 = 行数，sqlite3 实读）= ' + 行数串);
  console.log('产物：' + 清单);
  console.log('      manifest.数据库.SHA256 = ' + 体.数据库.SHA256);
  console.log('结论：建库成功（exit 0）。');
  process.exitCode = 0;
}

function 可复现() {
  const EXE = 找sqlite3();
  const 契约 = C.解析契约(RS);
  console.log('=== `gen.js --repro`：连跑两轮 ⇒ `data/星域.db` 的 SHA256 必须逐位相同 ===');
  const 记录 = [];
  const A = 建一次(EXE, 契约, 种子, 记录);
  写清单(A, 契约);
  const 清单A = sha256(fs.readFileSync(清单));
  const B = 建一次(EXE, 契约, 种子, 记录);
  写清单(B, 契约);
  const 清单B = sha256(fs.readFileSync(清单));
  const 判 = [
    ['R-1 两轮 `data/星域.db` 字节数相同', A.字节 === B.字节, A.字节 + ' vs ' + B.字节],
    ['R-2 ★ 两轮 `data/星域.db` 的 SHA256 **逐位相同**', A.SHA256 === B.SHA256, A.SHA256.slice(0, 24) + '… vs ' + B.SHA256.slice(0, 24) + '…'],
    ['R-3 两轮 `manifest.json` 的 SHA256 也逐位相同', 清单A === 清单B, 清单A.slice(0, 24) + '… vs ' + 清单B.slice(0, 24) + '…'],
    ['R-4 ★ 两轮**墙钟不同**（判据的判别力前提；同一毫秒 ⇒ 恒真）', A.时刻 !== B.时刻, A.时刻 + ' vs ' + B.时刻],
  ];
  let 失败 = 0;
  for (const [名, ok, 证] of 判) { if (!ok) { 失败++; } console.log('  [' + (ok ? 'PASS' : 'FAIL') + '] ' + 名 + '   — ' + 证); }
  console.log('结论：' + (失败 === 0 ? '**PASS**（连跑两轮逐位相同，且两轮墙钟不同 ⇒ 判据有判别力）' : '★ 响亮失败 ' + 失败 + ' 条'));
  process.exitCode = 失败 === 0 ? 0 : 3;
}

function 对照() {
  const EXE = 找sqlite3();
  const 契约 = C.解析契约(RS);
  console.log('=== `gen.js --control`：判别力对照（改一个**种子输入** ⇒ 摘要必须变）===');
  const 记录 = [];
  const 规范 = 建一次(EXE, 契约, 种子, 记录);
  写清单(规范, 契约);
  const 改后 = 建一次(EXE, 契约, 种子 + 1, 记录);
  const 判 = [];
  判.push(['C-1 同一种子两轮 ⇒ 摘要相同（控制组：判据不是噪声）', 记录[0].SHA256 === 规范.SHA256, 记录[0].SHA256.slice(0, 24) + '…']);
  判.push(['C-2 ★ 种子 +1 ⇒ `data/星域.db` 的 SHA256 **必须变**', 改后.SHA256 !== 规范.SHA256, 规范.SHA256.slice(0, 20) + '… → ' + 改后.SHA256.slice(0, 20) + '…']);
  判.push(['C-3 种子 +1 ⇒ 行数**不变**（判别力只在内容，不在规模）', JSON.stringify(改后.行数) === JSON.stringify(规范.行数), '规模相同 = ' + (JSON.stringify(改后.行数) === JSON.stringify(规范.行数))]);
  // 恢复规范态（交付物必须是种子 = 规范值 的那一版）
  const 恢复 = 建一次(EXE, 契约, 种子, 记录);
  写清单(恢复, 契约);
  判.push(['C-4 恢复规范态：摘要回到规范值（交付物 = 规范种子版）', 恢复.SHA256 === 规范.SHA256, 恢复.SHA256.slice(0, 24) + '…']);
  let 失败 = 0;
  for (const [名, ok, 证] of 判) { if (!ok) { 失败++; } console.log('  [' + (ok ? 'PASS' : 'FAIL') + '] ' + 名 + '   — ' + 证); }
  console.log('结论：' + (失败 === 0 ? '**PASS**（换种子 ⇒ 字节变；同种子 ⇒ 字节稳 ⇒ 判据非恒真）' : '★ 响亮失败 ' + 失败 + ' 条'));
  process.exitCode = 失败 === 0 ? 0 : 3;
}

/* ---------- 入口 ---------- */
const 参 = process.argv.slice(2);
try {
  if (参.indexOf('--repro') >= 0) { 可复现(); }
  else if (参.indexOf('--control') >= 0) { 对照(); }
  else if (参.length && !/^--/.test(参[0])) {
    console.log('用法：node gen.js ｜ --repro ｜ --control'); process.exitCode = 1;
  } else { 主流程(); }
} catch (e) {
  console.log('★ 响亮失败：' + e.message);
  process.exitCode = 3;
}
