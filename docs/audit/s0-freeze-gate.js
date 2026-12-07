// `S0` 数据面**冻结契约**的常设门禁（**自包含**：只用 `node` 内建 `fs` / `path` / `crypto`）
//
// 归属：`t1`（member「世界数据面」）。★ 本文件**不复写**契约正文（`P-15`：单一登记源 = `docs/design/S0-数据面冻结契约.md`），
//        只承载**可执行判据**与其口径（`P-22` 体例：清单可漏项，命令不会）。
//
// 单一登记源 = `docs/design/S0-数据面冻结契约.md`；本工具是它 §9 的**机器实现**。
// 契约侧任何「预注册值」的**正式登记源**是契约的机器可读块（§8.1）；本文件里的 `EXPECT` 是**判据侧的独立副本**，
// ⇒ ★ 两者**不一致即响亮失败**（`[预注册不一致]`）：这份冗余是**故意**的 —— 它拦的是「有人只改一处凑绿」（`P-16`）。
//
// 用法:
//   node docs/audit/s0-freeze-gate.js            # 主判据（干净态 ⇒ exit 0）
//   node docs/audit/s0-freeze-gate.js --control  # 可失败对照（4 臂，全部在内存副本上做，**不写盘**）
//
// 口径（逐条写明，`P-19`；一切计数都给**计数对象**）:
//   `E-1` 判定面 = 契约的**字段表行**；字段行识别 = 行首 `|` ∧ 第一格形如 `**<组>-<两位数字>**` ∧ 组前缀 ∈ 8 组
//          （★ 不用「行数窗口」划面 —— `docs/AGENTS.md §3`「判定面不得由固定长度窗口定义」）
//   `E-2` **6 列**口径 = 按 `|` 切后**恰 8 段**（首尾各一个空段）⇒ 6 个单元格；★ 少于 6 列 ⇒ 计 `[结构失败]` **不静默放行**
//   `E-3` 锚引用口径 = 第一格**含 `|**A-<数字>**|` 形态** ∧ 该 id ∈ 契约 §2 锚表；**每个引用锚都必须解析到锚表的 `SHA256`**
//   `E-4` 哈希口径 = **64 位十六进制**（契约内哈希一律**开工当场重钉**、工具输出粘贴）；★ 本工具**不校验**哈希与现役文件是否仍相等
//          （那由「`(path, SHA256)` 现役对照」信息段报，见下）
//   `E-5` 可判性口径 = 组内末格（去 `**`）∈ {`现在可判`, `需另立判据`, `不可判`} **逐字相等**
//   `E-6` **信息项（不作判据）** = ① 每锚「契约登记值 vs 现役文件逐字节读数（MATCH / STALE / MISSING）」；
//          ② 契约内哈希的 `len=64` 计数。★ 信息项**不进** `exit`（`§6`：信息项 ≠ 判据；carrier 会合法演进）
//
// 判定与退出码（★ 规模为 `0` ⇒ **响亮失败并点名消失项**，`P-23` / `§11.17`）:
//   exit 0 = 全绿（判定面规模 == 预注册 ∧ 6 列齐 ∧ 锚可解析 ∧ 可判性 ∈ 域 ∧ 8 组齐 ∧ 机器可读块自洽）
//   exit 2 = **判定面为空**（字段行 = 0 或锚表行 = 0）⇒ 响亮失败
//   exit 3 = 判定面规模 ≠ 预注册（**点名消失／多出的组与 id**）
//   exit 4 = 结构失败（6 列不齐 / 锚不可解析 / 可判性越域 / 未知组前缀 / 机器可读块缺失或不自洽 / 契约缺列）
//   exit 5 = `--control` 的任一对照片臂未达预期（对照不成立 ⇒ 判据无判别力）
const fs = require('fs');
const path = require('path');
const crypto = require('crypto');

const ROOT = path.resolve(__dirname, '..', '..');
const CONTRACT_REL = 'docs/design/S0-数据面冻结契约.md';
const CONTRACT = path.join(ROOT, CONTRACT_REL);

// ── 预注册（判据侧副本；契约侧正式登记源见契约 §8.1 的机器可读块） ───────────────────────────
const EXPECT = Object.freeze({
  judgeSurfaceSize: 33,
  groups: Object.freeze({
    UNIT: Object.freeze(['UNIT-01', 'UNIT-02']),
    COL: Object.freeze(['COL-01', 'COL-02', 'COL-03', 'COL-04']),
    SIZ: Object.freeze(['SIZ-01', 'SIZ-02', 'SIZ-03']),
    ANC: Object.freeze(['ANC-01', 'ANC-02', 'ANC-03']),
    LOD: Object.freeze(['LOD-01', 'LOD-02', 'LOD-03', 'LOD-04']),
    UI: Object.freeze(['UI-01', 'UI-02', 'UI-03', 'UI-04', 'UI-05']),
    TEX: Object.freeze(['TEX-01', 'TEX-02', 'TEX-03', 'TEX-04', 'TEX-05']),
    MUS: Object.freeze(['MUS-01', 'MUS-02', 'MUS-03', 'MUS-04', 'MUS-05', 'MUS-06', 'MUS-07']),
  }),
  decompose: Object.freeze({ now: 18, needsCriterion: 6, undecidable: 9 }),
  anchorCount: 17,
});
const GROUPS = Object.keys(EXPECT.groups);
const STATES = Object.freeze({ now: '现在可判', needsCriterion: '需另立判据', undecidable: '不可判' });

const FIELD_ID = /^\*{2}(UNIT|COL|SIZ|ANC|LOD|UI|TEX|MUS)-(\d{2})\*{2}/;
const ANCHOR_ID_IN_CELL = /\*\*(A-\d+)\*\*/g;
const HASH64 = /^[0-9A-Fa-f]{64}$/;
const SHA_IN_TEXT = /\b[0-9A-Fa-f]{64}\b/g;

// ── 解析 ─────────────────────────────────────────────────────────────────────────────────
// ★ 单元格切分口径（`P-19`：口径必写）：行内 `|` **不全是分隔符** —— 单元格内容里可以合法出现 `|`
//   （例如反引号代码段 `` `{sine, square, triangle, sawtooth, noise}` `` 与 `` `|闭集| = 5` ``）。
//   故切分 = 先按 `|` 切开，再在**反引号奇偶**上把「未闭合」片段与后继片段**重新粘回**一格
//   （内容里的 `|` 在代码段内 ⇒ 该片段的反引号数必为奇数）。★ 粘回后仍不齐 ⇒ 计 `[结构失败]`，**不静默放行**。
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

function parse(text) {
  const lines = text.split('\n');
  const rows = [];          // 字段行
  const anchors = new Map(); // 锚表行
  const structFails = [];   // 结构失败（不静默）
  let fieldTableSeen = false;
  lines.forEach(function (l, i) {
    const ln = i + 1;
    if (l[0] !== '|') return;
    const cells = splitRow(l);
    if (cells.length < 3) return;
    const first = cells[0];
    const m = FIELD_ID.exec(first);
    if (m) {
      fieldTableSeen = true;
      const id = m[1] + '-' + m[2];
      const body = cells;
      if (body.length !== 6) {
        structFails.push('列数≠6 id=' + id + ' 行' + ln + '（粘回后实测 ' + body.length + ' 列）');
        return;
      }
      const refs = [];
      let a;
      ANCHOR_ID_IN_CELL.lastIndex = 0;
      // ★ 锚引用口径（`P-19`）：在**整行**上扫 `**A-n**`（不限于某一格）—— 锚写在「来源」格里，
      //   而该格经粘回后本就是整行的一部分；★ 只认「加粗 + `A-<数字>`」这一形态，避免把散文里的 `A-n` 误当引用。
      while ((a = ANCHOR_ID_IN_CELL.exec(l)) !== null) refs.push(a[1]);
      const state = body[body.length - 1].replace(/\*/g, '').trim();
      rows.push({ id: id, g: m[1], ln: ln, cells: body, anchors: refs, state: state, first: first });
      return;
    }
    // 锚表行：`| **A-n** | 路径 | hash | 字节 |`（口径 = 粘回后**恰 4 列**）
    if (cells.length === 4) {
      const am = /^\*{2}(A-\d+)\*{2}$/.exec(cells[0]);
      if (am) {
        anchors.set(am[1], {
          id: am[1], ln: ln,
          file: cells[1].replace(/`/g, ''),
          hash: cells[2].replace(/`/g, ''),
          bytes: cells[3].replace(/`/g, '').replace(/[\s,]/g, ''),
        });
      }
    }
  });

  // 机器可读块（```fenced``` 内形如 KEY = VALUE）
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
    if (any) blocks.push(kv);
  }
  return { rows: rows, anchors: anchors, structFails: structFails, blocks: blocks, fieldTableSeen: fieldTableSeen };
}

function machineBlock(blocks) {
  for (const kv of blocks) if (kv.ANCHOR_COUNT !== undefined || kv.JUDGE_SURFACE_SIZE !== undefined) return kv;
  return null;
}

// ── 判定 ─────────────────────────────────────────────────────────────────────────────────
function judge(text, tag, opts) {
  opts = opts || {};
  const p = parse(text);
  const fails = p.structFails.slice();
  const notes = [];
  const perGroup = {};
  GROUPS.forEach(function (g) { perGroup[g] = 0; });
  const seen = Object.create(null);
  p.rows.forEach(function (r) {
    if (perGroup[r.g] === undefined) fails.push('未知组前缀 ' + r.g + ' id=' + r.id + ' 行' + r.ln);
    else perGroup[r.g] += 1;
    if (seen[r.id]) fails.push('重复 id ' + r.id + '（行' + seen[r.id] + ' 与 行' + r.ln + '）');
    seen[r.id] = r.ln;
    // 锚可解析（E-3）
    if (r.anchors.length === 0) fails.push('无锚 id=' + r.id + ' 行' + r.ln);
    r.anchors.forEach(function (a) {
      if (!p.anchors.has(a)) fails.push('锚不可解析 id=' + r.id + ' 行' + r.ln + ' ⇒ ' + a + ' 不在锚表');
    });
    // 可判性（E-5）
    const okState = r.state === STATES.now || r.state === STATES.needsCriterion || r.state === STATES.undecidable;
    if (!okState) fails.push('可判性越域 id=' + r.id + ' 行' + r.ln + ' ⇒ 「' + r.state + '」');
  });

  const size = p.rows.length;
  const missing = [];
  const extra = [];
  GROUPS.forEach(function (g) {
    const want = EXPECT.groups[g];
    const got = p.rows.filter(function (r) { return r.g === g; }).map(function (r) { return r.id; });
    want.forEach(function (id) { if (got.indexOf(id) === -1) missing.push(id); });
    got.forEach(function (id) { if (want.indexOf(id) === -1) extra.push(id); });
  });
  const decomp = { now: 0, needsCriterion: 0, undecidable: 0 };
  p.rows.forEach(function (r) {
    if (r.state === STATES.now) decomp.now += 1;
    else if (r.state === STATES.needsCriterion) decomp.needsCriterion += 1;
    else if (r.state === STATES.undecidable) decomp.undecidable += 1;
  });

  // 机器可读块自洽（契约声明 vs 判据侧副本）
  const kv = machineBlock(p.blocks);
  const declared = {};
  if (!kv) fails.push('契约缺机器可读块（§8.1 的 KEY = VALUE 块）');
  else {
    const num = function (k) { return kv[k] === undefined ? null : Number(kv[k]); };
    declared.size = num('JUDGE_SURFACE_SIZE');
    declared.decomp = num('JUDGE_DECOMPOSITION_TERMS');
    declared.anchors = num('ANCHOR_COUNT');
    declared.checksum = kv.JUDGE_DECOMPOSITION_CHECKSUM === undefined ? null : Number(kv.JUDGE_DECOMPOSITION_CHECKSUM);
    if (declared.size !== EXPECT.judgeSurfaceSize) fails.push('[预注册不一致] 契约 JUDGE_SURFACE_SIZE=' + kv.JUDGE_SURFACE_SIZE + ' ≠ 判据侧 ' + EXPECT.judgeSurfaceSize);
    if (declared.anchors !== EXPECT.anchorCount) fails.push('[预注册不一致] 契约 ANCHOR_COUNT=' + kv.ANCHOR_COUNT + ' ≠ 判据侧 ' + EXPECT.anchorCount);
    if (declared.checksum !== size) fails.push('[预注册不一致] 契约 JUDGE_DECOMPOSITION_CHECKSUM=' + kv.JUDGE_DECOMPOSITION_CHECKSUM + ' ≠ 实测字段行 ' + size);
    if (declared.decomp !== decomp.now + decomp.needsCriterion + decomp.undecidable) {
      fails.push('[预注册不一致] 契约 JUDGE_DECOMPOSITION_TERMS=' + kv.JUDGE_DECOMPOSITION_TERMS + ' ≠ 实测三段和 ' + (decomp.now + decomp.needsCriterion + decomp.undecidable));
    }
  }
  // 锚表规模（★ 预注册规模是**主判据的判定面**，`P-23`：不足即响亮失败并点名消失项）
  const anchorsSize = p.anchors.size;
  if (anchorsSize === 0) fails.push('锚表为空 ⇒ 响亮失败');
  else if (anchorsSize !== EXPECT.anchorCount) fails.push('锚表规模 ' + anchorsSize + ' ≠ 预注册 ' + EXPECT.anchorCount + '（点名消失项：' + anchorsMissingExtra(p) + '）');
  // ★ 未被任何字段行引用的锚 ⇒ **信息项**（不作判据：锚表是**登记面**、字段行是**引用面**，不要求满射）
  const used = Object.create(null);
  p.rows.forEach(function (r) { r.anchors.forEach(function (a) { used[a] = 1; }); });
  const unused = [];
  p.anchors.forEach(function (v, k) { if (!used[k]) unused.push(k); });
  if (unused.length && !tag) console.log('[信息项·未引用锚] ' + unused.join(', ') + '（口径 ＝ 锚表行数 − 被字段行引用的锚数；★ 不作为判据）');

  // 判定面规模
  const sizeZero = size === 0;
  if (sizeZero) fails.push('判定面为空（字段行 = 0）⇒ 响亮失败');
  if (!sizeZero && size !== EXPECT.judgeSurfaceSize) {
    fails.push('判定面规模 ' + size + ' ≠ 预注册 ' + EXPECT.judgeSurfaceSize);
  }
  if (missing.length) fails.push('消失项（预注册有、现役无）：' + missing.join(', '));
  if (extra.length) fails.push('多出项（现役有、预注册无）：' + extra.join(', '));

  // ── 打印 ──
  if (!tag) {
    console.log('S0 冻结契约门禁 · ' + CONTRACT_REL + '（读法口径见文件头）');
    console.log('[判定面] 字段行 = ' + size + '（预注册 ' + EXPECT.judgeSurfaceSize + '）｜ 锚表行 = ' + anchorsSize + '（预注册 ' + EXPECT.anchorCount + '）｜ 组数 = ' +
      GROUPS.filter(function (g) { return perGroup[g] > 0; }).length + '/' + GROUPS.length + '（口径 = 有字段行的组数）');
    console.log('[逐组计数] ' + GROUPS.map(function (g) { return g + '=' + perGroup[g]; }).join(' ') + '（口径 = 各组字段行数）');
    console.log('[可判性分解] 现在可判=' + decomp.now + ' ＋ 需另立判据=' + decomp.needsCriterion + ' ＋ 不可判=' + decomp.undecidable + ' = ' +
      (decomp.now + decomp.needsCriterion + decomp.undecidable) + '（预注册 ' + EXPECT.decompose.now + '+' + EXPECT.decompose.needsCriterion + '+' + EXPECT.decompose.undecidable + '）');
    console.log('[可判性域] ' + STATES.now + ' / ' + STATES.needsCriterion + ' / ' + STATES.undecidable + '（口径 = 逐行末格逐字相等；越域 ⇒ 结构失败）');
  }
  // 信息项：锚表登记哈希的 len=64 自检
  let hashOkCount = 0, hashBadCount = 0;
  p.anchors.forEach(function (a) { HASH64.test(a.hash) ? hashOkCount++ : hashBadCount++; });
  if (!tag) {
    console.log('[信息项·len=64] 锚表哈希：合格 ' + hashOkCount + ' ／ 不合格 ' + hashBadCount + '（口径 = 锚表行数；★ 不作为判据）');
  }
  // 信息项：锚 vs 现役
  let live = { MATCH: 0, STALE: 0, MISSING: 0 };
  if (!opts.skipLive) {
    p.anchors.forEach(function (a) {
      const abs = path.join(ROOT, a.file);
      let txt;
      try { txt = fs.readFileSync(abs); } catch (e) { live.MISSING++; console.log('  [锚·现役] ' + a.id + ' ' + a.file + ' ⇒ MISSING'); return; }
      const h = crypto.createHash('sha256').update(txt).digest('hex').toUpperCase();
      const eq = h === a.hash.toUpperCase();
      live[eq ? 'MATCH' : 'STALE']++;
      if (!eq && !tag) console.log('  [锚·现役·STALE] ' + a.id + ' ' + a.file + ' 契约登记 ' + a.hash.toUpperCase() + ' ≠ 现役 ' + h + '（★ 信息项：carrier 可合法演进 ⇒ 不进 exit）');
    });
    if (!tag) console.log('[信息项·锚与现役] MATCH ' + live.MATCH + ' ／ STALE ' + live.STALE + ' ／ MISSING ' + live.MISSING + '（口径 = 锚表行数；★ 不作为判据）');
  }

  let exit = 0;
  if (sizeZero) exit = 2;
  else if (fails.some(function (s) { return s.indexOf('判定面规模') === 0 || s.indexOf('消失项') === 0 || s.indexOf('多出项') === 0 || s.indexOf('锚表规模') === 0; })) exit = 3;
  else if (fails.length) exit = 4;
  if (!tag) {
    console.log('[结构失败·逐条点名·不静默] ' + (fails.length ? fails.join(' ｜ ') : '(none)'));
    console.log('[判定] ' + (exit === 0 ? 'PASS（判定面规模 ' + size + ' == 预注册 ' + EXPECT.judgeSurfaceSize + '；6 列齐；锚可解析；可判性在域；8 组齐）' : 'FAIL exit=' + exit));
    console.log('[exit] ' + exit);
  }
  return { exit: exit, size: size, anchorsSize: anchorsSize, fails: fails, perGroup: perGroup, decomp: decomp, live: live, rows: p.rows, parsed: p };
}

function anchorsMissingExtra(p) {
  const want = [];
  for (let i = 1; i <= EXPECT.anchorCount; i++) { const id = 'A-' + i; if (!p.anchors.has(id)) want.push(id); }
  const extra = [];
  p.anchors.forEach(function (v, k) { if (parseInt(k.slice(2), 10) > EXPECT.anchorCount) extra.push(k); });
  return '缺 ' + (want.length ? want.join(',') : '0') + ' ／ 多 ' + (extra.length ? extra.join(',') : '0');
}

// ── `--control`：可失败对照（全部在内存副本上做，**不写盘**） ────────────────────────────────
function control(text) {
  const base = judge(text, 'control-base', { skipLive: true });
  const arms = [];
  const push = function (name, mutate, wantExit, wantRed) {
    const mutated = mutate(text);
    const r = judge(mutated, name, { skipLive: true });
    const ok = (r.exit === wantExit) && (wantRed ? r.size !== undefined : true) && (r.fails.length > 0 === wantRed);
    arms.push({ name: name, exit: r.exit, wantExit: wantExit, size: r.size, anchors: r.anchorsSize, red: r.fails.length > 0, ok: ok });
    console.log('[' + name + '] 变异体判定面规模 = ' + r.size + '（≠0 ⇒ 对照非空洞）｜ 锚表规模 = ' + r.anchorsSize + ' ｜ exit = ' + r.exit + '（期望 ' + wantExit + '）｜ 变红 = ' + (r.fails.length > 0) + ' ⇒ ' + (ok ? '对照成立' : '★ 对照失败'));
    if (r.fails.length) console.log('  reasons: ' + r.fails.slice(0, 6).join(' ｜ '));
  };
  if (!base) throw new Error('base judge 返回空');

  // 臂 1：删掉**一整个类**（`UI` 5 行 + 其组标题行） ⇒ **必红**
  push('C1 删掉一整类 UI（5 行）', function (t) {
    return t.split('\n').filter(function (l) { return !/^\| \*\*UI-0[1-5]\*\*/.test(l) && !/^### .*`UI`/.test(l); }).join('\n');
  }, 3, true);

  // 臂 2：抽掉锚表的 `A-8`（被 UI/TEX 引用） ⇒ 引用锚不可解析 ⇒ **必红**
  push('C2 抽掉锚 A-8（被 4 行引用）', function (t) {
    return t.split('\n').filter(function (l) { return !/^\| \*\*A-8\*\* \|/.test(l); }).join('\n');
  }, 3, true);

  // 臂 3：**判定面规模 = 0**（合法但空表的 33 行替换为 0 行：只留表头） ⇒ `exit 2` 响亮失败
  push('C3 判定面规模 = 0（字段行全删）', function (t) {
    return t.split('\n').filter(function (l) { return !FIELD_ID.test(l.split('|')[1] ? l.split('|')[1].trim() : ''); }).join('\n');
  }, 2, true);

  // 臂 4：控制组 = 未变异 ⇒ 必须 **GREEN 且 exit 0**（判别力对照：判据不由「文件变了」驱动）
  const c4 = judge(text, 'C4 control(未变异)', { skipLive: true });
  arms.push({ name: 'C4 control(未变异)', exit: c4.exit, wantExit: 0, size: c4.size, anchors: c4.anchorsSize, red: c4.fails.length > 0, ok: c4.exit === 0 && c4.fails.length === 0 });
  console.log('[C4 control(未变异)] 变异体判定面规模 = ' + c4.size + ' ｜ exit = ' + c4.exit + '（期望 0）｜ 变红 = ' + (c4.fails.length > 0) + ' ⇒ ' + (arms[3].ok ? '对照成立' : '★ 对照失败'));

  const red = arms.filter(function (a) { return a.ok && a.wantExit !== 0; }).length;
  const green = arms.filter(function (a) { return a.ok && a.wantExit === 0; }).length;
  const allOk = arms.every(function (a) { return a.ok; });
  const sizesNonZero = arms.slice(0, 2).concat([arms[3]]).every(function (a) { return a.size !== 0; });
  console.log('[对照汇总] 红臂成立 = ' + red + '/3（含 C2 的锚表收缩臂 → 经预注册锚表规模拒绝）｜ 绿臂成立 = ' + green + '/1 ｜ 对照臂规模 ≠ 0 = ' + sizesNonZero + '（`§11.17`：`0 vs 0` 是空洞对照）');
  console.log('[control exit] ' + (allOk ? 0 : 5));
  return allOk ? 0 : 5;
}

// ── 主 ───────────────────────────────────────────────────────────────────────────────────
let text;
try { text = fs.readFileSync(CONTRACT, 'utf8'); }
catch (e) {
  console.error('契约不可读：' + CONTRACT_REL + ' ⇒ ' + e.message);
  process.exit(2);
}
if (process.argv[2] === '--control') process.exit(control(text));
process.exit(judge(text, null, {}).exit);
