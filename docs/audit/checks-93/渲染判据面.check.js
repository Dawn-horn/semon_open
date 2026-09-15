// `② 渲染自研 · 判据面与里程碑` 的**常设门禁**（**自包含**：只用 `node` 内建 `fs` / `path`；零新依赖）
//
// 归属：`t1`（member「渲染判据」）。★ 本文件**不复写**判据面正文（`P-15`：单一登记源 =
//       `docs/design/渲染自研-判据面与里程碑.md`），只承载**可执行判据**与其**口径**。
//
// 单一登记源 = `docs/design/渲染自研-判据面与里程碑.md`；本工具是它 `§5.2` 的**机器实现**。
// 契约侧「预注册值」的**正式登记源** = 判据面的机器可读块（`§5.1`）；本文件的 `EXPECT` 是
// **判据侧的独立副本** ⇒ ★ 两者**不一致即响亮失败**（`[预注册不一致]`）：这份冗余是**故意**的
// —— 它拦的是「有人只改一处凑绿」（`P-16`）。
//
// 用法:
//   node docs/audit/checks-93/渲染判据面.check.js            # 主判据（干净态 ⇒ exit 0）
//   node docs/audit/checks-93/渲染判据面.check.js --control  # 可失败对照（4 臂，全部在内存副本上做，**不写盘**）
//
// 口径（逐条写明，`P-19`；一切计数都给**计数对象**）:
//   `E-1` **行识别口径**：首格**去内联标记（反引号 ∕ `**`）后**逐字等于 id 形态。
//         * 判定面行（`§2.1`）：`M<数字>` ∧ 粘回后**恰 5 格**；
//         * 规模表行（`§2.0`）：`M<数字>` ∧ 粘回后**恰 4 格**；
//         * 目视行（`§4`）：`V-<数字>` ∧ **恰 4 格**；
//         * 不可判出口行（`§6`）：`U-<数字>` ∧ **恰 3 格**；
//         * 信息项行（`§7`）：`I-<数字>` ∧ **恰 2 格**。
//         ★ **不用「行数窗口」划面**（`docs/AGENTS.md §3`「判定面不得由固定长度窗口定义」）。
//   `E-2` **单元格切分口径**：行内 `|` **不全是分隔符** —— 单元格里可以合法出现 `|`
//         （例如解析球场的 `半径 − |p − 球心|`）。故切分 = 先按 `|` 切开，再在**反引号奇偶**上
//         把「未闭合」片段与后继片段**重新粘回**一格。★ 粘回后仍不齐 ⇒ 计 `[结构失败]`，**不静默放行**。
//   `E-3` **判定面规模口径** = `§2.1` 每行第 3 格的**首个十进制数**；★ 与之**逐行对照** `§2.0`
//         的同 id 行第 2 格 ⇒ 两表必须**逐 id 同值**（拦「只改一处凑绿」）。
//   `E-4` **`M1` 判定式关键串口径** = `§3.2` 的 `M1(参数元组 P, 窗口 W)` 代码块内**必须命中**的
//         锚串数（预注册 7：`判据 A` ∕ `判据 B` ∕ `判据 C` ∕ `判据 D` ∕ `判据 E` ∕ `两轮` ∕ `墙钟`）。
//   `E-5` **现役探针口径** = 对**现役仓**的只读探针条数（预注册 12）；★ 探针**只取 `t3` 的
//         `inScope` 之外的路径**（`src/world_bevy.rs` ∕ `src/world/**` ∕ `src/client/**` ∕
//         `src/world_assets/**` ∕ `src/lib.rs` ∕ `Cargo.toml` 的**既有行**）⇒ `t3` 落地**不会**把本门禁打红。
//   `E-6` **信息项（不作判据）** = ① `§1.3` 的 3D 标识符命中**文件数**（`t3` 落地后必变 ⇒ `P-21` 当时值）；
//         ② `sentence` 计数、`§7` 信息项行的存在性。★ 信息项**不进** `exit`
//         （`docs/AGENTS.md §6`：报告项 ≠ 门禁；`§11.11`：门禁的「信息项」不是判据）。
//
// 判定与退出码（★ 规模为 `0` ⇒ **响亮失败并点名消失项**，`P-23` / `§11.17`）:
//   exit 0 = 全绿（判定面规模 == 预注册 ∧ 两表逐 id 同值 ∧ 5 列齐 ∧ `M1` 判定式锚串齐
//            ∧ 目视行含可计算出口 ∧ 出口行含「不算 pass」∧ 机器可读块自洽 ∧ 12 条现役探针全绿）
//   exit 2 = **判定面为空**（判定面行 = 0）⇒ 响亮失败
//   exit 3 = 判定面规模 ≠ 预注册（**点名消失／多出的里程碑**）或 两表同 id 不同值
//   exit 4 = 结构失败（列数不齐 / 判定式锚串缺 / 目视行缺出口 / 出口行缺「不算 pass」
//            / 未知 id 前缀 / 重复 id / 机器可读块缺失或不自洽 / 判据面不可读）
//   exit 5 = `--control` 的任一对照片臂未达预期（对照不成立 ⇒ 判据无判别力）
const fs = require('fs');
const path = require('path');
const crypto = require('crypto');   // ★ `t4` 追加：`§3.4` 的 `KAT` 自检需要 `SHA256`

const ROOT = path.resolve(__dirname, '..', '..', '..');
const DOC_REL = 'docs/design/渲染自研-判据面与里程碑.md';
const DOC = path.join(ROOT, DOC_REL);

// ── 预注册（判据侧副本；判据面侧正式登记源见其 `§5.1` 的机器可读块） ──────────────────────────
const EXPECT = Object.freeze({
  milestones: Object.freeze(['M1', 'M2', 'M3', 'M4', 'M5']),
  surface: Object.freeze({ M1: 15, M2: 6, M3: 6, M4: 2, M5: 7 }),
  surfaceTotal: 36,
  m1FormulaAnchors: Object.freeze(['判据 A', '判据 B', '判据 C', '判据 D', '判据 E', '两轮', '墙钟']),
  visualItems: 2,
  undecidable: 5,
  infoItems: 4,
  liveProbes: 12,
  m1Arms: 5,
  // ── ★ `t4` 追加的预注册（finding `F-1` / `F-2` / `F-3` / `U-1`） ──
  m1PositiveArms: 2,          // F-1：真正正对照臂数（不含被降级的恒真臂）
  m1VacuousArms: 1,           // F-1：判别力 = 0、被降为信息项的臂数
  m1TestFaceCntForm: '出现点',  // F-2：`适配器测试面` 的**统一口径**（替代「命中行数」措辞）
  dExpandSoft: 1,             // F-3：`判据 D` 的「扩张软」（1 = 生效；0 = 仍硬等式）
  katItems: 3,                // U-1：`§3.4` 微向量 KAT 条数
  kat: Object.freeze({        // U-1：KAT 的**判据侧独立副本**（与 `§3.4` 表内登记值必须逐位一致）
    K1: '5c962ce0af31d9fcbbf877a2f4aff4a6cef9a07bf1984ac452fe5f8ddd0cf26c',
    K2: '6b09af58ad102bc113bd62fcc13128fd352c3ca7adc270ebb8c1c008a244fac5',
    K3: '2360ac14ef342f6d5add931638b8b374c9c97f36f2b516d7fec9d489a4a441d9',
  }),
});

// ── 现役探针（只读；★ 全部落在 `t3` 的 `inScope` **之外**） ────────────────────────────────
// 每条：{ 名, 路径, 谓词(文本) -> bool }；第三条起允许多文件合取（用 `路径，路径` 表示「都必须存在」）
const LIVE = Object.freeze([
  ['Cargo.toml 有 bevy `version = "0.18"` 依赖', 'Cargo.toml',
    (t) => /bevy\s*=\s*\{[^}]*version\s*=\s*"0\.18"/.test(t)],
  ['Cargo.toml 的 `client` feature 含 `"dep:bevy"`', 'Cargo.toml',
    (t) => /client\s*=\s*\[[^\]]*"dep:bevy"/.test(t)],
  ['`src/lib.rs` 有 `pub mod world_bevy;`', 'src/lib.rs',
    (t) => /pub mod world_bevy;/.test(t)],
  ['`src/client/ui/mod.rs` 有 `pub fn 启动新ui(`', 'src/client/ui/mod.rs',
    (t) => /pub fn 启动新ui\(/.test(t)],
  ['`src/client/ui/mod.rs` 有 `App::new()`', 'src/client/ui/mod.rs',
    (t) => /App::new\(\)/.test(t)],
  ['`src/client/ui/mod.rs` 有 `Camera2d`（现役**唯一**相机）', 'src/client/ui/mod.rs',
    (t) => /Camera2d/.test(t)],
  ['`src/world_bevy.rs` 有 `pub fn 转换(`', 'src/world_bevy.rs',
    (t) => /pub fn 转换\(/.test(t)],
  ['`src/world_bevy.rs` 有 `pub fn 顶点法向(`', 'src/world_bevy.rs',
    (t) => /pub fn 顶点法向\(/.test(t)],
  ['`src/world_bevy.rs` 有 `pub struct 世界变换`', 'src/world_bevy.rs',
    (t) => /pub struct 世界变换/.test(t)],
  ['`src/world/mod.rs` 有 `pub fn 规范化摘要(`', 'src/world/mod.rs',
    (t) => /pub fn 规范化摘要\(/.test(t)],
  ['`src/world/extract.rs` 有 `pub fn dual提取(` ∧ `pub struct 提取报告`', 'src/world/extract.rs',
    (t) => /pub fn dual提取\(/.test(t) && /pub struct 提取报告/.test(t)],
  ['`src/world_assets/mod.rs` 与 `src/world_assets/unit.rs` 均存在（`S0` 第一组 `UNIT`）',
    'src/world_assets/mod.rs\tsrc/world_assets/unit.rs', null],
]);

// ── 解析 ─────────────────────────────────────────────────────────────────────────────────
// ★ 单元格切分口径（`P-19`：口径必写）：先按 `|` 切，再在**反引号奇偶**上把未闭合片段粘回一格。
function splitRow(l) {
  const seg = l.split('|');
  const cells = [];
  for (let k = 1; k < seg.length - 1; k++) {
    let c = seg[k];
    let ticks = (c.match(/`/g) || []).length;
    while (ticks % 2 === 1 && k < seg.length - 2) { k++; c += '|' + seg[k]; ticks = (c.match(/`/g) || []).length; }
    cells.push(c.trim());
  }
  return cells;
}

// 首格归一：去内联标记（反引号 / `**` / `*`）后 trim
function normalizeHead(cell) {
  return (cell || '').replace(/[`*]/g, '').trim();
}

function firstNumber(cell) {
  const m = /(\d+)/.exec((cell || '').replace(/[`*]/g, ''));
  return m ? Number(m[1]) : null;
}

function parse(text) {
  const lines = text.split('\n');
  const face = [];       // 判定面行（§2.1；恰 5 格）
  const table = [];      // 规模表行（§2.0；恰 4 格）
  const visual = [];     // 目视行（§4；恰 4 格）
  const undec = [];      // 不可判出口行（§6；恰 3 格）
  const info = [];       // 信息项行（§7；恰 2 格）
  const structFails = [];

  lines.forEach(function (l, i) {
    if (l[0] !== '|') return;
    const ln = i + 1;
    const cells = splitRow(l);
    if (cells.length < 2) return;
    const head = normalizeHead(cells[0]);
    let m;
    if ((m = /^M(\d+)$/.exec(head))) {
      const id = 'M' + m[1];
      if (cells.length === 5) {
        face.push({ id: id, ln: ln, cells: cells, surface: firstNumber(cells[2]) });
      } else if (cells.length === 4) {
        table.push({ id: id, ln: ln, cells: cells, surface: firstNumber(cells[1]) });
      } else {
        structFails.push('里程碑行列数∉{5,4} id=' + id + ' 行' + ln + '（粘回后实测 ' + cells.length + ' 列）');
      }
      return;
    }
    if ((m = /^V-(\d+)$/.exec(head))) {
      if (cells.length !== 4) { structFails.push('目视行列数≠4 id=V-' + m[1] + ' 行' + ln + '（实测 ' + cells.length + '）'); return; }
      visual.push({ id: 'V-' + m[1], ln: ln, cells: cells, raw: l });
      return;
    }
    if ((m = /^U-(\d+)$/.exec(head))) {
      if (cells.length !== 3) { structFails.push('不可判出口行列数≠3 id=U-' + m[1] + ' 行' + ln + '（实测 ' + cells.length + '）'); return; }
      undec.push({ id: 'U-' + m[1], ln: ln, cells: cells, raw: l });
      return;
    }
    if ((m = /^I-(\d+)$/.exec(head))) {
      if (cells.length !== 2) { structFails.push('信息项行列数≠2 id=I-' + m[1] + ' 行' + ln + '（实测 ' + cells.length + '）'); return; }
      info.push({ id: 'I-' + m[1], ln: ln, cells: cells, raw: l });
      return;
    }
  });

  // 机器可读块（```fenced``` 内形如 `KEY = VALUE`）
  const blocks = [];
  const re = /```[a-zA-Z]*\n([\s\S]*?)```/g;
  let b;
  while ((b = re.exec(text)) !== null) {
    const kv = {};
    let any = false;
    b[1].split('\n').forEach(function (l) {
      const m2 = /^([A-Z][A-Z0-9_]*)\s*=\s*(.+?)\s*$/.exec(l);
      if (m2) { kv[m2[1]] = m2[2]; any = true; }
    });
    blocks.push({ kv: kv, body: b[1], any: any });
  }
  return { face: face, table: table, visual: visual, undec: undec, info: info, structFails: structFails, blocks: blocks };
}

function machineBlock(blocks) {
  for (const b of blocks) if (b.kv.JUDGE_MILESTONES !== undefined) return b.kv;
  return null;
}

function m1FormulaBlock(blocks) {
  for (const b of blocks) if (b.body.indexOf('M1(参数元组 P, 窗口 W)') !== -1) return b;
  return null;
}

// ── 现役探针 ───────────────────────────────────────────────────────────────────────────────
function runLive() {
  const results = [];
  for (const [名, 路径, 谓词] of LIVE) {
    if (谓词 === null) {
      const parts = 路径.split('\t');
      const missing = parts.filter(function (p) { return !fs.existsSync(path.join(ROOT, p)); });
      results.push({ 名: 名, ok: missing.length === 0, 证据: missing.length ? ('缺 ' + missing.join('、')) : '两者均在' });
      continue;
    }
    const abs = path.join(ROOT, 路径);
    let txt;
    try { txt = fs.readFileSync(abs, 'utf8'); }
    catch (e) { results.push({ 名: 名, ok: false, 证据: '不可读 ' + 路径 }); continue; }
    results.push({ 名: 名, ok: 谓词(txt), 证据: 路径 });
  }
  return results;
}

// ★ 现役探针**自身**的判别力对照（`§11.8`：筛选串必须能断言「命中 > 0」；`P-24`：正对照 ≥ 2 臂
//   ＋ 可失败对照）。★ 三臂全部在**内存文本**上做 ⇒ **仓内零写入**。
//   * 正对照臂 1：真实 `src/world_bevy.rs` 文本对谓词「`pub fn 转换(`」⇒ 必须**命中**；
//   * 正对照臂 2：真实 `Cargo.toml` 文本对 bevy 版本谓词 ⇒ 必须**命中**；
//   * 可失败对照：把 `转换` 换成同形异字 `轉換` ⇒ 谓词必须**不命中**（否则该谓词是恒真断言）。
function liveProbeSelfTest() {
  const arms = [];
  const read = function (rel) { try { return fs.readFileSync(path.join(ROOT, rel), 'utf8'); } catch (e) { return null; } };
  const tWorldBevy = read('src/world_bevy.rs');
  const tCargo = read('Cargo.toml');
  const p转换 = /pub fn 转换\(/;
  const pBevy = /bevy\s*=\s*\{[^}]*version\s*=\s*"0\.18"/;

  arms.push({ 名: 'pos-1 真实 src/world_bevy.rs 命中「pub fn 转换(」', ok: tWorldBevy !== null && p转换.test(tWorldBevy), 读数: tWorldBevy === null ? '读不到' : '命中' });
  arms.push({ 名: 'pos-2 真实 Cargo.toml 命中 bevy 版本谓词', ok: tCargo !== null && pBevy.test(tCargo), 读数: tCargo === null ? '读不到' : '命中' });
  const mutated = (tWorldBevy || '').replace('pub fn 转换(', 'pub fn 轉換(');
  arms.push({ 名: 'neg 同形异字「轉換」⇒ 谓词必须不命中', ok: mutated !== '' && !p转换.test(mutated), 读数: '不命中' });
  return arms;
}

// ★ `t4` 追加（finding `F-1` / `F-2` / `F-3` / `U-1`）的三件仪器。★ 全部在**内存文本**上做
//   ⇒ **仓内零写入**。★ **已知边界（自报）**：下面的结构断言是**全文件子串计数**，**未按小节定域**
//   ⇒ 它**不能**排除「字面出现在别的小节」；定域口径的出口见判据面 `§5.3`。`KAT` 自检与
//   `判据 D` 自检则是**定域**的（分别扫 `§3.4` 的 `K<n>` 行与 `M1` 行）。
function 出现点(t, s) { return t.split(s).length - 1; }

function t4StructuralChecks(text) {
  const bad = [];
  const 需 = [
    ['F-1 恒真臂已降级（逐字「判别力 = 0」）', '判别力 = 0', 1],
    ['F-1 恒真臂已降级（逐字「不作正对照」）', '不作正对照', 1],
    ['F-3 有效口径「收缩硬、扩张软」（块内 ＋ 块后各 1 处 ⇒ 出现点 ≥ 2）', '收缩硬、扩张软', 2],
    ['F-3 理由已引 `t289` 先例', 't289', 1],
    ['F-2 口径统一到「出现点」', '出现点', 1],
    ['F-2 等价前置条件已逐字写明', '等价前置条件', 1],
    ['U-1 定义已上移正文（逐字「属性规范化字节串」）', '属性规范化字节串', 1],
    ['U-1 已知值向量已在册（逐字「已知值向量」）', '已知值向量', 1],
  ];
  需.forEach(function (p) {
    const n = 出现点(text, p[1]);
    if (n < p[2]) bad.push(p[0] + '（实测出现点 ' + n + ' < 需 ' + p[2] + '，字面「' + p[1] + '」）');
  });
  return bad;
}

// ★ `§3.4` 的 `KAT` 自检：门禁**按 `§3.4` 的构造规则自写实现**重算，并与**两处**比对 ——
//   ① 判据侧独立副本（`EXPECT.kat`）；② `§3.4` 表内登记的**值**。任一处漂移 ⇒ 变红。
function katRecompute() {
  const 头 = function (名, 数) { return Buffer.from('W6-M1-ATTR/v1\n' + 名 + '\n' + 数 + '\n', 'utf8'); };
  const 三f32 = function (名, 值) {
    const 片 = [头(名, 值.length)];
    for (const v of 值) for (let k = 0; k < 3; k++) { const b = Buffer.alloc(4); b.writeFloatLE(v[k], 0); 片.push(b); }
    return Buffer.concat(片);
  };
  const 索引 = function (值) {
    const 片 = [头('INDICES', 值.length)];
    for (const v of 值) { const b = Buffer.alloc(4); b.writeUInt32LE(v, 0); 片.push(b); }
    return Buffer.concat(片);
  };
  const h = function (b) { return crypto.createHash('sha256').update(b).digest('hex'); };
  return { K1: h(三f32('POSITION', [[1.0, 0.0, 0.0]])), K2: h(三f32('NORMAL', [[0.0, 0.0, 1.0]])), K3: h(索引([0, 1, 2])) };
}

function katSelfCheck(text) {
  const arms = [];
  const 算 = katRecompute();
  ['K1', 'K2', 'K3'].forEach(function (k) {
    const 副本一致 = 算[k] === EXPECT.kat[k];
    let 登记 = null;
    text.split('\n').forEach(function (l) {
      if (l[0] !== '|') return;
      const cells = splitRow(l);
      if (normalizeHead(cells[0]) !== k) return;
      const m = /[0-9a-f]{64}/.exec(cells[cells.length - 1]);
      if (m) 登记 = m[0];
    });
    arms.push({
      名: 'KAT ' + k + '（重算 vs 判据侧副本 vs §3.4 登记值）',
      ok: 副本一致 && 登记 === 算[k],
      读数: '重算 ' + 算[k].slice(0, 16) + '…｜副本' + (副本一致 ? '同' : '★异') + '｜§3.4 登记' +
        (登记 === null ? '★缺' : (登记 === 算[k] ? '同' : '★异 ' + 登记.slice(0, 16) + '…')),
    });
  });
  return arms;
}

// ★ `判据 D` 订正的**判别力自检**（2 臂）：证明「**扩张软**」真的生效、且「**收缩硬**」仍在。
//   变异 = 把 `§2.0` 与 `§2.1` **两处** `M1` 行的规模**同时**改值（保持两表同值，模拟一次
//   **可见变更**等级的口径调整）。
function dExpandSelfCheck(text) {
  const 改 = function (v) {
    return text.split('\n').map(function (l) {
      if (l[0] !== '|') return l;
      if (normalizeHead(splitRow(l)[0]) !== 'M1') return l;
      return l.replace(/`15`/, '`' + v + '`');
    }).join('\n');
  };
  const 扩 = judge(改(16), 't4-self-D16', { skipLive: true });
  const 缩 = judge(改(14), 't4-self-D14', { skipLive: true });
  return [
    { 名: 'D-扩张软：`M1` 规模 15→16（两表同改）⇒ **必须不进红**', ok: 扩.exit === 0 && 扩.fails.length === 0, 读数: 'exit=' + 扩.exit + '｜fails=' + 扩.fails.length },
    { 名: 'D-收缩硬：`M1` 规模 15→14（两表同改）⇒ **必须变红**', ok: 缩.exit !== 0 && 缩.fails.length > 0, 读数: 'exit=' + 缩.exit + '｜fails=' + 缩.fails.length },
  ];
}

// ── 判定 ─────────────────────────────────────────────────────────────────────────────────
function judge(text, tag, opts) {
  opts = opts || {};
  const p = parse(text);
  const fails = p.structFails.slice();
  const notes = [];

  // 逐 id 收集 + 重复检测
  const seenFace = Object.create(null), seenTable = Object.create(null);
  p.face.forEach(function (r) {
    if (seenFace[r.id]) fails.push('重复判定面行 ' + r.id + '（行' + seenFace[r.id] + ' 与 行' + r.ln + '）');
    seenFace[r.id] = r.ln;
    if (r.surface === null) fails.push('判定面规模取不到数 id=' + r.id + ' 行' + r.ln);
  });
  p.table.forEach(function (r) {
    if (seenTable[r.id]) fails.push('重复规模表行 ' + r.id + '（行' + seenTable[r.id] + ' 与 行' + r.ln + '）');
    seenTable[r.id] = r.ln;
    if (r.surface === null) fails.push('规模表读数取不到数 id=' + r.id + ' 行' + r.ln);
  });

  // 判定面规模 + 消失／多出项（P-23）
  const size = p.face.length;
  const sizeZero = size === 0;
  if (sizeZero) fails.push('判定面为空（判定面行 = 0）⇒ 响亮失败');
  const missing = EXPECT.milestones.filter(function (id) { return !seenFace[id]; });
  const extra = p.face.map(function (r) { return r.id; }).filter(function (id) { return EXPECT.milestones.indexOf(id) === -1; });
  if (missing.length) fails.push('消失项（预注册有、现役无）：' + missing.join(', '));
  if (extra.length) fails.push('多出项（现役有、预注册无）：' + extra.join(', '));
  if (p.face.length !== EXPECT.milestones.length && !sizeZero) {
    fails.push('判定面规模 ' + p.face.length + ' ≠ 预注册 ' + EXPECT.milestones.length);
  }

  // 规格表行数 + 逐 id 同值（E-3）
  const tableSize = p.table.length;
  if (!sizeZero && tableSize !== EXPECT.milestones.length) {
    fails.push('规模表行数 ' + tableSize + ' ≠ 预注册 ' + EXPECT.milestones.length);
  }
  EXPECT.milestones.forEach(function (id) {
    const f = p.face.filter(function (r) { return r.id === id; })[0];
    const t = p.table.filter(function (r) { return r.id === id; })[0];
    if (!f || !t) return;                       // 缺席已在上面点名
    if (f.surface !== t.surface) {
      fails.push('两表同 id 不同值 ' + id + '：判定面 ' + f.surface + ' ≠ 规模表 ' + t.surface + '（P-16：拦只改一处凑绿）');
    }
    if (f.surface !== EXPECT.surface[id]) {
      fails.push('判定面规模 ' + id + ' = ' + f.surface + ' ≠ 判据侧预注册 ' + EXPECT.surface[id]);
    }
  });
  const sum = p.face.reduce(function (a, r) { return a + (r.surface || 0); }, 0);

  // `M1` 判定式锚串（E-4）
  const m1b = m1FormulaBlock(p.blocks);
  let anchorHit = 0;
  const anchorMiss = [];
  if (!m1b) {
    fails.push('缺 `M1` 判定式块（§3.2：须含 `M1(参数元组 P, 窗口 W)`）');
  } else {
    EXPECT.m1FormulaAnchors.forEach(function (a) {
      if (m1b.body.indexOf(a) !== -1) anchorHit++; else anchorMiss.push(a);
    });
    if (anchorMiss.length) fails.push('`M1` 判定式锚串缺失 ' + anchorMiss.length + ' 个：' + anchorMiss.join('、'));
  }

  // `M1` 可失败对照臂数（口径 = `§2.1` `M1` 行第 5 格内带圈序号的出现次数）
  let m1Arms = 0;
  const m1row = p.face.filter(function (r) { return r.id === 'M1'; })[0];
  if (m1row) {
    m1Arms = (m1row.cells[4].match(/[①②③④⑤⑥⑦⑧⑨⑩]/g) || []).length;
    if (m1Arms !== EXPECT.m1Arms) {
      fails.push('`M1` 可失败对照臂数 ' + m1Arms + ' ≠ 预注册 ' + EXPECT.m1Arms + '（`P-24`：可失败对照臂数也必须预注册）');
    }
  }

  // 目视行：必须含「依赖模型能力」与「可计算出口」
  const visBad = [];
  p.visual.forEach(function (r) {
    const hasModel = r.raw.indexOf('依赖模型能力') !== -1;
    const hasExit = r.raw.indexOf('可计算出口') !== -1;
    if (!hasModel || !hasExit) visBad.push(r.id + '（模型能力=' + hasModel + '／可计算出口=' + hasExit + '）');
  });
  if (visBad.length) fails.push('目视条目缺可计算出口或未披露模型能力：' + visBad.join('、'));
  if (p.visual.length !== EXPECT.visualItems) {
    fails.push('目视条目数 ' + p.visual.length + ' ≠ 预注册 ' + EXPECT.visualItems);
  }

  // 不可判出口行：必须逐条含「不算」与「`pass`」
  const undBad = [];
  p.undec.forEach(function (r) {
    if (r.raw.indexOf('不算') === -1 || r.raw.indexOf('pass') === -1) undBad.push(r.id);
  });
  if (undBad.length) fails.push('不可判出口未逐字写「不算 `pass`」：' + undBad.join('、'));
  if (p.undec.length !== EXPECT.undecidable) {
    fails.push('不可判出口条数 ' + p.undec.length + ' ≠ 预注册 ' + EXPECT.undecidable);
  }
  if (p.info.length !== EXPECT.infoItems) {
    fails.push('信息项条数 ' + p.info.length + ' ≠ 预注册 ' + EXPECT.infoItems);
  }

  // 机器可读块自洽（判据面声明 vs 判据侧副本）
  const kv = machineBlock(p.blocks);
  if (!kv) fails.push('判据面缺机器可读块（§5.1 的 `KEY = VALUE` 块）');
  else {
    const num = function (k) { return kv[k] === undefined ? null : Number(kv[k]); };
    if (num('JUDGE_MILESTONES') !== EXPECT.milestones.length) fails.push('[预注册不一致] 判据面 JUDGE_MILESTONES=' + kv.JUDGE_MILESTONES + ' ≠ 判据侧 ' + EXPECT.milestones.length);
    Object.keys(EXPECT.surface).forEach(function (id) {
      const k = 'JUDGE_SURFACE_' + id;
      if (num(k) !== EXPECT.surface[id]) fails.push('[预注册不一致] 判据面 ' + k + '=' + kv[k] + ' ≠ 判据侧 ' + EXPECT.surface[id]);
    });
    if (num('JUDGE_SURFACE_TOTAL') !== EXPECT.surfaceTotal) fails.push('[预注册不一致] 判据面 JUDGE_SURFACE_TOTAL=' + kv.JUDGE_SURFACE_TOTAL + ' ≠ 判据侧 ' + EXPECT.surfaceTotal);
    if (num('JUDGE_SURFACE_TOTAL') !== sum) fails.push('[预注册不一致] 判据面 JUDGE_SURFACE_TOTAL=' + kv.JUDGE_SURFACE_TOTAL + ' ≠ 实测里程碑行数字之和 ' + sum);
    if (num('JUDGE_VISUAL_ITEMS') !== EXPECT.visualItems) fails.push('[预注册不一致] 判据面 JUDGE_VISUAL_ITEMS=' + kv.JUDGE_VISUAL_ITEMS + ' ≠ 判据侧 ' + EXPECT.visualItems);
    if (num('JUDGE_UNDECIDABLE') !== EXPECT.undecidable) fails.push('[预注册不一致] 判据面 JUDGE_UNDECIDABLE=' + kv.JUDGE_UNDECIDABLE + ' ≠ 判据侧 ' + EXPECT.undecidable);
    if (num('JUDGE_INFO_ITEMS') !== EXPECT.infoItems) fails.push('[预注册不一致] 判据面 JUDGE_INFO_ITEMS=' + kv.JUDGE_INFO_ITEMS + ' ≠ 判据侧 ' + EXPECT.infoItems);
    if (num('JUDGE_LIVE_PROBES') !== EXPECT.liveProbes) fails.push('[预注册不一致] 判据面 JUDGE_LIVE_PROBES=' + kv.JUDGE_LIVE_PROBES + ' ≠ 判据侧 ' + EXPECT.liveProbes);
    if (num('JUDGE_M1_ARMS') !== EXPECT.m1Arms) fails.push('[预注册不一致] 判据面 JUDGE_M1_ARMS=' + kv.JUDGE_M1_ARMS + ' ≠ 判据侧 ' + EXPECT.m1Arms);
    // ★ `t4` 追加：`F-1` / `F-2` / `F-3` / `U-1` 的四个新键（同样两处一致才算过）
    if (num('JUDGE_M1_POSITIVE_ARMS') !== EXPECT.m1PositiveArms) fails.push('[预注册不一致] 判据面 JUDGE_M1_POSITIVE_ARMS=' + kv.JUDGE_M1_POSITIVE_ARMS + ' ≠ 判据侧 ' + EXPECT.m1PositiveArms);
    if (num('JUDGE_M1_VACUOUS_ARMS') !== EXPECT.m1VacuousArms) fails.push('[预注册不一致] 判据面 JUDGE_M1_VACUOUS_ARMS=' + kv.JUDGE_M1_VACUOUS_ARMS + ' ≠ 判据侧 ' + EXPECT.m1VacuousArms);
    if (kv.JUDGE_M1_TEST_FACE_CNT_FORM !== EXPECT.m1TestFaceCntForm) fails.push('[预注册不一致] 判据面 JUDGE_M1_TEST_FACE_CNT_FORM=' + kv.JUDGE_M1_TEST_FACE_CNT_FORM + ' ≠ 判据侧 ' + EXPECT.m1TestFaceCntForm);
    if (num('JUDGE_D_EXPAND_SOFT') !== EXPECT.dExpandSoft) fails.push('[预注册不一致] 判据面 JUDGE_D_EXPAND_SOFT=' + kv.JUDGE_D_EXPAND_SOFT + ' ≠ 判据侧 ' + EXPECT.dExpandSoft);
    if (num('JUDGE_M1_KAT_ITEMS') !== EXPECT.katItems) fails.push('[预注册不一致] 判据面 JUDGE_M1_KAT_ITEMS=' + kv.JUDGE_M1_KAT_ITEMS + ' ≠ 判据侧 ' + EXPECT.katItems);
  }

  // ★ `t4` 订正（finding `F-3`）：`判据 D` 改「**收缩硬、扩张软**」—— 本条为**纯插入实现**：
  //   上面既有的**硬等式**检查**逐字保留**（= `t1` 当时形态，`P-20`）；本条把**扩张项**从
  //   `fails` 中**摘出**并降为**信息项**（`docs/AGENTS.md §6`：报告项 ≠ 门禁）。
  //   理由（`t289` 先例 `R-1`）：预注册规模与**上游可生长量**耦合（`适配器测试面` ⨯
  //   `src/world_bevy.rs` 的 `#[test]` 数）⇒ 上游**合法**增长**不得**让本判据**假红**
  //   （`P-23` 只禁**收缩**；扩张须登记为**可见变更**：口径 ＋ 理由 ＋ 批准者）。
  //   ★ **收缩不软化**：`f.surface < EXPECT.surface[id]` 的失败**保持**（响亮失败 ＋ 点名消失项）。
  //   ★ **`JUDGE_SURFACE_TOTAL` 的「判据面声明 vs 判据侧副本」那条也不软化** —— 它是
  //     「只改一处凑绿」的守门条，必须保持硬；软化的只是「**≠ 实测之和**」那一条。
  const 扩张登记 = [];
  if (!sizeZero) {
    EXPECT.milestones.forEach(function (id) {
      const f = p.face.filter(function (r) { return r.id === id; })[0];
      if (!f || typeof f.surface !== 'number' || f.surface <= EXPECT.surface[id]) return;
      const pat = '判定面规模 ' + id + ' = ';
      for (let k = fails.length - 1; k >= 0; k--) { if (fails[k].indexOf(pat) === 0) fails.splice(k, 1); }
      扩张登记.push(id + '：' + EXPECT.surface[id] + ' → ' + f.surface + '（+' + (f.surface - EXPECT.surface[id]) + '）');
    });
    if (sum > EXPECT.surfaceTotal) {
      for (let k = fails.length - 1; k >= 0; k--) {
        if (fails[k].indexOf('[预注册不一致] 判据面 JUDGE_SURFACE_TOTAL') === 0 && fails[k].indexOf('实测里程碑行数字之和 ') !== -1) fails.splice(k, 1);
      }
      扩张登记.push('合计：' + EXPECT.surfaceTotal + ' → ' + sum + '（+' + (sum - EXPECT.surfaceTotal) + '）');
    }
  }

  // 现役探针（E-5）＋ 探针自身的判别力对照（`§11.8` ∕ `P-24`）
  let liveBad = 0;
  let live = [];
  let selfArms = [];
  let selfBad = 0;
  let t4Arms = [];
  let t4Bad = 0;
  if (!opts.skipLive) {
    live = runLive();
    live.forEach(function (r, i) { if (!r.ok) { liveBad++; fails.push('现役探针失败 #' + (i + 1) + '：' + r.名 + '（' + r.证据 + '）'); } });
    if (live.length !== EXPECT.liveProbes) fails.push('现役探针条数 ' + live.length + ' ≠ 预注册 ' + EXPECT.liveProbes);
    selfArms = liveProbeSelfTest();
    selfArms.forEach(function (a) { if (!a.ok) { selfBad++; fails.push('现役探针自检失败：' + a.名 + '（读数 ' + a.读数 + '）'); } });
    // ★ `t4` 追加的三组检查：① 结构断言；② `§3.4` `KAT` 自检；③ `判据 D` 订正判别力自检
    t4StructuralChecks(text).forEach(function (s) { t4Bad++; fails.push('`t4` 订正结构断言失败：' + s); });
    t4Arms = katSelfCheck(text).concat(dExpandSelfCheck(text));
    t4Arms.forEach(function (a) { if (!a.ok) { t4Bad++; fails.push('`t4` 订正自检失败：' + a.名 + '（读数 ' + a.读数 + '）'); } });
  }

  // ── 打印 ──
  if (!tag) {
    console.log('② 渲染自研判据面门禁 · ' + DOC_REL + '（读法口径见文件头 `E-1`~`E-6`）');
    console.log('[判定面] 判定面行 = ' + size + '（预注册 ' + EXPECT.milestones.length + '）｜ 规模表行 = ' + tableSize + '｜ 判定面规模合计 = ' + sum + '（预注册 ' + EXPECT.surfaceTotal + '）');
    console.log('[逐里程碑] ' + EXPECT.milestones.map(function (id) {
      const f = p.face.filter(function (r) { return r.id === id; })[0];
      const t = p.table.filter(function (r) { return r.id === id; })[0];
      return id + '=' + (f ? f.surface : '∅') + '/' + (t ? t.surface : '∅');
    }).join(' ') + '（口径 = 判定面行第 3 格首数 ∕ 规模表行第 2 格首数；两表必须同值 `E-3`）');
    console.log('[M1 判定式锚串] 命中 ' + anchorHit + '/' + EXPECT.m1FormulaAnchors.length + '（口径 = `E-4`）｜ `M1` 可失败对照臂 = ' + m1Arms + '（预注册 ' + EXPECT.m1Arms + '）');
    console.log('[出口分栏] 目视条目 = ' + p.visual.length + '（预注册 ' + EXPECT.visualItems + '）｜ 不可判出口 = ' + p.undec.length + '（预注册 ' + EXPECT.undecidable + '）｜ 信息项 = ' + p.info.length + '（预注册 ' + EXPECT.infoItems + '；★ 不得当判据）');
    console.log('[现役探针] 通过 ' + (live.length - liveBad) + '/' + live.length + '（口径 = `E-5`；★ 只取 `t3` 的 `inScope` 之外的路径 ⇒ `t3` 落地不会把本门禁打红）');
    console.log('[现役探针·自检] 通过 ' + (selfArms.length - selfBad) + '/' + selfArms.length + '（2 正对照臂 ＋ 1 可失败对照臂，**全部在内存文本上做**；`§11.8` ∕ `P-24`）');
    selfArms.forEach(function (a) { console.log('    ' + (a.ok ? '[PASS]' : '[FAIL]') + ' ' + a.名 + '（读数 ' + a.读数 + '）'); });
    const t4结构 = t4StructuralChecks(text);
    console.log('[`t4` 订正] 结构断言 = ' + (t4结构.length === 0 ? 'PASS' : '★ FAIL ' + t4结构.length + ' 条') + '｜自检臂 = ' + (t4Arms.length - t4Bad) + '/' + t4Arms.length + '（口径 = `§5.2`：结构断言 `1` 组 ＋ `KAT` `3` 条 ＋ `判据 D` `2` 臂）');
    t4Arms.forEach(function (a) { console.log('    ' + (a.ok ? '[PASS]' : '[FAIL]') + ' ' + a.名 + '（读数 ' + a.读数 + '）'); });
    console.log('[信息项·判定面规模扩张] ' + (扩张登记.length ? 扩张登记.join('；') + ' ⇒ ★ **不进红**（`P-23`：只禁**收缩**；扩张须登记为**可见变更**）' : '（无：实测规模 == 预注册）'));
  }

  // 信息项（不进 exit）：§1.3 的 3D 标识符命中文件数 —— ★ 当时值（P-21）
  if (!tag) {
    const threeD = ['Camera3d', 'Mesh3d', 'MeshMaterial3d', 'StandardMaterial', 'DirectionalLight', 'AmbientLight', 'GlobalAmbientLight', 'RenderLayers'];
    const hits = threeD.map(function (name) {
      let n = 0;
      const walk = function (d) {
        for (const e of fs.readdirSync(d, { withFileTypes: true })) {
          const q = path.join(d, e.name);
          if (e.isDirectory()) walk(q);
          else if (/\.rs$/.test(e.name)) { if (fs.readFileSync(q, 'utf8').indexOf(name) !== -1) n++; }
        }
      };
      try { walk(path.join(ROOT, 'src')); } catch (e) { return name + '=?'; }
      return name + '=' + n;
    });
    console.log('[信息项·3D 标识符命中文件数] ' + hits.join(' ') + '（口径 = 命中**文件数**；树 = `src/**`；★ 当时值 ⇒ `t3` 落地后必变；★ 不作为判据，见 `§7` `I-1`）');
  }

  let exit = 0;
  if (sizeZero) exit = 2;
  else if (fails.some(function (s) {
    return s.indexOf('判定面规模') === 0 || s.indexOf('规模表行数') === 0 || s.indexOf('消失项') === 0 ||
      s.indexOf('多出项') === 0 || s.indexOf('两表同 id 不同值') === 0;
  })) exit = 3;
  else if (fails.length) exit = 4;
  if (!tag) {
    console.log('[结构失败·逐条点名·不静默] ' + (fails.length ? fails.join(' ｜ ') : '(none)'));
    console.log('[判定] ' + (exit === 0
      ? 'PASS（判定面规模 ' + size + ' == 预注册；两表逐 id 同值；合计 ' + sum + ' == ' + EXPECT.surfaceTotal + '；`M1` 锚串 ' + anchorHit + '/' + EXPECT.m1FormulaAnchors.length + '；`M1` 臂 ' + m1Arms + '/' + EXPECT.m1Arms + '；出口分栏齐；现役探针 ' + (live.length - liveBad) + '/' + live.length + ' ＋ 自检 ' + (selfArms.length - selfBad) + '/' + selfArms.length + '）'
      : 'FAIL exit=' + exit));
    console.log('[exit] ' + exit);
  }
  return { exit: exit, size: size, tableSize: tableSize, sum: sum, anchorHit: anchorHit, m1Arms: m1Arms, fails: fails, live: live, liveBad: liveBad, selfArms: selfArms, selfBad: selfBad };
}

// ── `--control`：可失败对照（全部在内存副本上做，**不写盘**） ────────────────────────────────
function control(text) {
  const arms = [];
  const push = function (name, mutate, wantExit) {
    const mutated = mutate(text);
    const r = judge(mutated, name, { skipLive: true });
    const ok = (r.exit === wantExit) && (wantExit !== 0 ? r.fails.length > 0 : r.fails.length === 0);
    arms.push({ name: name, exit: r.exit, wantExit: wantExit, size: r.size, sum: r.sum, ok: ok });
    console.log('[' + name + '] 变异体判定面规模 = ' + r.size + '｜合计 = ' + r.sum + '｜ exit = ' + r.exit + '（期望 ' + wantExit + '）⇒ ' + (ok ? '对照成立' : '★ 对照失败'));
    if (r.fails.length) console.log('  reasons: ' + r.fails.slice(0, 6).join(' ｜ '));
  };

  // 臂 1：删掉**一整个里程碑**（`M5` 的判定面行 ＋ 规模表行）⇒ 规模 36 → 29、缺 `M5` ⇒ **必红**（exit 3）
  push('C1 删掉一整条里程碑 M5', function (t) {
    return t.split('\n').filter(function (l) {
      if (l[0] !== '|') return true;
      return normalizeHead(splitRow(l)[0]) !== 'M5';
    }).join('\n');
  }, 3);

  // 臂 2：抽掉 `M1` 判定式块里的**一个锚串**（`两轮`）⇒ 结构失败 ⇒ **必红**（exit 4）
  push('C2 抽掉 M1 判定式的锚串「两轮」', function (t) {
    const m = /```[a-zA-Z]*\n([\s\S]*?)```/g;
    let b;
    while ((b = m.exec(t)) !== null) {
      if (b[1].indexOf('M1(参数元组 P, 窗口 W)') === -1) continue;
      const cut = b[1].replace(/两轮/, '⋯⋯');
      return t.slice(0, b.index) + '```\n' + cut + '```' + t.slice(b.index + b[0].length);
    }
    return t;
  }, 4);

  // 臂 3：**判定面规模 = 0**（判定面行全删：只留规模表行）⇒ `exit 2` 响亮失败（`§11.17`）
  push('C3 判定面规模 = 0（判定面行全删）', function (t) {
    return t.split('\n').filter(function (l) {
      if (l[0] !== '|') return true;
      const cells = splitRow(l);
      return !(/^M\d+$/.test(normalizeHead(cells[0])) && cells.length === 5);
    }).join('\n');
  }, 2);

  // 臂 4：控制组 = 未变异 ⇒ 必须 **GREEN 且 exit 0**（判别力对照：判据不由「文件变了」驱动）
  const c4 = judge(text, 'C4 control(未变异)', { skipLive: true });
  const c4ok = c4.exit === 0 && c4.fails.length === 0;
  arms.push({ name: 'C4 control(未变异)', exit: c4.exit, wantExit: 0, size: c4.size, sum: c4.sum, ok: c4ok });
  console.log('[C4 control(未变异)] 变异体判定面规模 = ' + c4.size + '｜合计 = ' + c4.sum + '｜ exit = ' + c4.exit + '（期望 0）⇒ ' + (c4ok ? '对照成立' : '★ 对照失败'));

  const red = arms.filter(function (a) { return a.ok && a.wantExit !== 0; }).length;
  const green = arms.filter(function (a) { return a.ok && a.wantExit === 0; }).length;
  const allOk = arms.every(function (a) { return a.ok; });
  const sizesNonZero = arms.filter(function (a) { return a.wantExit !== 2; }).every(function (a) { return a.size !== 0; });
  console.log('[对照汇总] 红臂成立 = ' + red + '/3 ｜ 绿臂成立 = ' + green + '/1 ｜ 对照臂规模 ≠ 0 = ' + sizesNonZero + '（`§11.17`：`0 vs 0` 是空洞对照）');
  console.log('[control exit] ' + (allOk ? 0 : 5));
  return allOk ? 0 : 5;
}

// ── 主 ───────────────────────────────────────────────────────────────────────────────────
let text;
try { text = fs.readFileSync(DOC, 'utf8'); }
catch (e) {
  console.error('判据面不可读：' + DOC_REL + ' ⇒ ' + e.message);
  process.exit(4);
}
if (process.argv[2] === '--control') process.exit(control(text));
process.exit(judge(text, null, {}).exit);
