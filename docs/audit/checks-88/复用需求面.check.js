#!/usr/bin/env node
/**
 * `t5` 常设检查件 —— `starforge` 复用前置 · 需求面与判定面的**完备性**门禁。
 *
 * 判定面（口径 = 本文件的「可判定单元数」）：
 *   - `§4` 的 12 个候选节（每节必须含 10 个必填标记 `Q1`~`Q10`）
 *   - `§6` 的 8 行差异对撞（`| **`D-1`**` ~ `| **`D-8`**`）
 *   ⇒ 预注册规模 = 20（见 `§7` 机器可读块 `JUDGE_SURFACE_SIZE`）
 *
 * ★ 无自指面：本工具**只读被检文件**，不读自身源码 ⇒ 不会把「本工具源码里的字面」当锚。
 * ★ 本工具**不校验**规格条款内容是否被正确实现（那属逐候选判据面），也不校验 starforge 侧文件。
 * ★ 候选节 = **计数对象为 `### 4.N` 标题行的那个 §4 块**（解析口径：被检文件中所有 `### 4.` 标题，
 *   即实测所得全部候选）；预注册 12 ⇒ 少一个即点名声消失项。
 *
 * 用法：
 *   node docs/audit/checks-88/复用需求面.check.js            # 主判据
 *   node docs/audit/checks-88/复用需求面.check.js --control  # 4 臂可失败对照（内存副本，不写盘）
 *
 * 退出码：
 *   0 = 断言全成立
 *   2 = 响亮失败（判定面规模 0／被检文件缺）
 *   3 = 结构失败（候选节不足／缺必填标记／§6 行数不足／§3 条款数不符／块缺键）
 *   4 = 预注册块与实测不符（★ 仅在**无**结构级失败时报 4）
 *   5 = 对照臂未达预期
 * ★ 优先级口径（与载体 §10 一致）：2 > 3 > 4 ⇒ 同时出现时取更严的那个。
 */
'use strict';

const fs = require('fs');
const path = require('path');

const DOC_REL = 'docs/audit/88-starforge复用-需求与判定面.md';
const DOC_ABS = path.resolve(process.cwd(), DOC_REL);

// ---- 预注册（`§7` 机器可读块的副本；两处必须一致）----
const REG = {
  JUDGE_CANDIDATES: 12,
  JUDGE_COLLISION_ROWS: 8,
  JUDGE_SURFACE_SIZE: 20,
  JUDGE_COMMON_CLAUSES: 22,
  JUDGE_REQUIRED_MARKERS: 10,
  JUDGE_CONTROL_ARMS: 4,
  ROSTER_ROWS: 12,
  COLLISION_ROWS: 8,
  EXIT_ROWS: 10,
};

// §2 命名册的固定名称：与实测候选节**双向核对**（缺一即点名）
const ROSTER = [
  { id: '4.1', name: 'C-01 ray_aabb_intersect' },
  { id: '4.2', name: 'C-02 ChunkCoord' },
  { id: '4.3', name: 'C-03 mc_mesh_to_bevy_mesh' },
  { id: '4.4', name: 'C-04 find_surface_height' },
  { id: '4.5', name: 'C-05 build_pending_chunks' },
  { id: '4.6', name: 'C-06 stream_chunks' },
  { id: '4.7', name: 'C-07 setup_scene' },
  { id: '4.8', name: 'C-08 PlayerConfig' },
  { id: '4.9', name: 'C-09 KinematicCharacterController' },
  { id: '4.10', name: 'C-10 Grounded' },
  { id: '4.11', name: 'C-11 MAX_CHUNKS_PER_FRAME' },
  { id: '4.12', name: 'C-12 crates/core' },
];

const SEC_HEAD_RE = /^### (4\.\d+) /gm;                 // 候选节标题（含 `4.10`／`4.11`／`4.12`）
const COLLISION_ROW_RE = /^\| \*\*`D-[1-8]`\*\* /gm;    // §6 对撞行
const COMMON_ROW_RE = /^\| \*\*/gm;                     // §3 数据行（首列以 `**` 开头的表行；★ 不得要求「紧跟 ` | `」——
                                                        //   条款名内可含竖线，形如 `… #[cfg(feature = "client")] 侧**`）
const MARKER_RE = i => new RegExp('^- \\*\\*Q' + i + '( |\\*)', 'm'); // 每套 10 个（形如 `- **Q1 身份**：…`）
const SEC7_RE = /^## 7 [^\n]*\n([\s\S]*?)(?=^## 8 )/m; // §7 机器可读块所在节（★ 键名只许在该节内解析）
const SEC3_RE = /^## 3 [^\n]*\n([\s\S]*?)(?=^## 4 )/m; // §3 共同条款块（判定面 = 该块的表行）

const BLOCK_RES = [
  // ★ 不用 `^` 锚：散文/说明里引用键名（含反引号包裹）不构成歧义 —— 本文件刻意不把
  //   「键名 = 数字」这一形态写在块外的行首（`§7` 说明行用 `**…** ＝ **N**` 形态）。
  { key: 'JUDGE_CANDIDATES', re: /JUDGE_CANDIDATES = (\d+)/m },
  { key: 'JUDGE_COLLISION_ROWS', re: /JUDGE_COLLISION_ROWS = (\d+)/m },
  { key: 'JUDGE_SURFACE_SIZE', re: /JUDGE_SURFACE_SIZE = (\d+)/m },
  { key: 'JUDGE_COMMON_CLAUSES', re: /JUDGE_COMMON_CLAUSES = (\d+)/m },
  { key: 'JUDGE_REQUIRED_MARKERS', re: /JUDGE_REQUIRED_MARKERS = (\d+)/m },
  { key: 'JUDGE_CONTROL_ARMS', re: /JUDGE_CONTROL_ARMS = (\d+)/m },
  { key: 'ROSTER_ROWS', re: /ROSTER_ROWS = (\d+)/m },
  { key: 'COLLISION_ROWS', re: /COLLISION_ROWS = (\d+)/m },
  { key: 'EXIT_ROWS', re: /EXIT_ROWS = (\d+)/m },
];


const ROSTER_RE = /^## 2 候选命名册/m;
const ONLY_BORROW_RE = /^\| \*\*仅借鉴思路/m;
const UNDECIDABLE_RE = /^\| \*\*不可判（/m;
const EXIT_SECTION_RE = /^## 9 不可判出口/m;
const STOP_RE = /停止声明/;
const TRUTH_RE = /恒真/;

function allMatches(s, re) {
  const out = [];
  const r = new RegExp(re.source, re.flags.includes('g') ? re.flags : re.flags + 'g');
  let m;
  while ((m = r.exec(s)) !== null) {
    if (m[0].length === 0) { r.lastIndex++; continue; }
    out.push({ key: m[1], index: m.index, len: m[0].length });
  }
  return out;
}

function sectionSlices(text) {
  const heads = allMatches(text, SEC_HEAD_RE);
  return heads.map((h, i) => ({
    id: h.key,
    start: h.index,
    end: i + 1 < heads.length ? heads[i + 1].index : text.length,
  }));
}
function hasAllMarkers(slice, n) {
  for (let i = 1; i <= n; i++) if (!MARKER_RE(i).test(slice)) return false;
  return true;
}
function firstMissingMarker(slice, n) {
  for (let i = 1; i <= n; i++) if (!MARKER_RE(i).test(slice)) return 'Q' + i;
  return null;
}

/**
 * 分层检查。stage: 'size' | 'structure' | 'registry' | 'ok'
 * ★ 优先级口径：2（size）> 3（structure）> 4（registry）⇒ 同时出现时取更严的那个
 *   （否则「登记漂移」会把「结构缺失」掩盖成 exit 4）。
 */
const PRIO = { size: 4, structure: 3, registry: 2, ok: 0 };
function stricter(a, b) { return PRIO[a] >= PRIO[b] ? a : b; }

function audit(text) {
  const errors = [];
  let stage = 'ok';
  const sizes = {};

  const secs = sectionSlices(text);
  sizes.sections = secs.map(s => s.id);
  sizes.candidates = secs.length;
  sizes.collisionRows = allMatches(text, COLLISION_ROW_RE).length;
  sizes.surface = sizes.candidates + sizes.collisionRows;
  sizes.commonClauses = (() => {
    const m = text.match(SEC3_RE);
    return m ? allMatches(m[1], COMMON_ROW_RE).length : 0;
  })();
  sizes.requiredMarkers = REG.JUDGE_REQUIRED_MARKERS;

  const secIds = new Set(secs.map(s => s.id));
  const missing = ROSTER.filter(r => !secIds.has(r.id)).map(r => r.id + '(' + r.name + ')');
  const extra = secs.filter(s => !ROSTER.some(r => r.id === s.id)).map(s => s.id);
  sizes.missingCandidates = missing.length;
  sizes.extraCandidates = extra.length;

  if (sizes.surface === 0) {
    errors.push('[规模] 判定面规模 = 0（口径 = 可判定单元数）⇒ 响亮失败');
    return { stage: 'size', errors, sizes };
  }

  // 每候选的必填 10 标记（自包含块）
  const markerBad = [];
  for (const s of secs) if (!hasAllMarkers(text.slice(s.start, s.end), REG.JUDGE_REQUIRED_MARKERS)) {
    markerBad.push(s.id + '(首缺 ' + firstMissingMarker(text.slice(s.start, s.end), REG.JUDGE_REQUIRED_MARKERS) + ')');
  }
  sizes.markerBad = markerBad.length;

  if (missing.length) {
    errors.push('[规模] 判定面规模 < 预注册：实测 ' + sizes.surface + ' < ' + REG.JUDGE_SURFACE_SIZE +
      '；消失候选（' + missing.length + ' 项）= ' + missing.join(', '));
  }
  if (extra.length) errors.push('[规模] 出现命名册之外的候选节：' + extra.join(', '));
  if (sizes.collisionRows < REG.JUDGE_COLLISION_ROWS) {
    errors.push('[规模] §6 对撞行数 ' + sizes.collisionRows + ' < 预注册 ' + REG.JUDGE_COLLISION_ROWS + '（点名消失行）');
  }
  if (markerBad.length) {
    errors.push('[结构] 缺必填标记的候选节 ' + markerBad.length + ' 个：' + markerBad.join(', '));
  }
  if (missing.length || extra.length || markerBad.length || sizes.collisionRows < REG.JUDGE_COLLISION_ROWS) {
    stage = stricter(stage, 'structure');
  }

  if (!ROSTER_RE.test(text)) { errors.push('[结构] 缺 §2 候选命名册标题'); stage = stricter(stage, 'structure'); }
  if (!ONLY_BORROW_RE.test(text)) { errors.push('[结构] 缺 §2.3「仅借鉴」行'); stage = stricter(stage, 'structure'); }
  if (!UNDECIDABLE_RE.test(text)) { errors.push('[结构] 缺 §2.3「不可判」行'); stage = stricter(stage, 'structure'); }
  if (!EXIT_SECTION_RE.test(text)) { errors.push('[结构] 缺 §9 不可判出口节'); stage = stricter(stage, 'structure'); }
  if (!STOP_RE.test(text)) { errors.push('[结构] 缺停止声明'); stage = stricter(stage, 'structure'); }
  if (!TRUTH_RE.test(text)) { errors.push('[结构] 缺反恒真自查'); stage = stricter(stage, 'structure'); }
  if (sizes.commonClauses !== REG.JUDGE_COMMON_CLAUSES) {
    errors.push('[结构] §3 共同条款行数 ' + sizes.commonClauses + ' ≠ 预注册 ' + REG.JUDGE_COMMON_CLAUSES);
    stage = stricter(stage, 'structure');
  }

  // §7 机器可读块 × 工具副本 × 实测（★ 键名只在 §7 节内解析：本文件 §1.3 会**引用**
  //   `S0-数据面冻结契约 §8.1` 的另一套同名键（其值为 33）⇒ 若全文件搜键名会误命中它）
  const sec7 = text.match(SEC7_RE);
  const blockText = sec7 ? sec7[1] : '';
  if (!sec7) errors.push('[结构] 缺 §7 机器可读块所在节');
  const reg = {};
  for (const b of BLOCK_RES) {
    const m = blockText.match(b.re);
    reg[b.key] = m ? Number(m[1]) : null;
  }
  sizes.registry = reg;
  for (const b of BLOCK_RES) {
    if (reg[b.key] === null) { errors.push('[登记] §7 机器可读块缺 ' + b.key); stage = 'structure'; continue; }
    if (reg[b.key] !== REG[b.key]) {
      errors.push('[登记] ' + b.key + ' 块值 ' + reg[b.key] + ' ≠ 工具副本 ' + REG[b.key]);
      stage = stricter(stage, 'registry');
    }
  }
  if (reg.JUDGE_SURFACE_SIZE !== null && reg.JUDGE_SURFACE_SIZE !== sizes.surface) {
    errors.push('[登记] 块值 JUDGE_SURFACE_SIZE=' + reg.JUDGE_SURFACE_SIZE + ' ≠ 实测判定面规模 ' + sizes.surface);
    stage = stricter(stage, 'registry');
  }
  if (reg.JUDGE_CANDIDATES !== null && reg.JUDGE_CANDIDATES !== sizes.candidates) {
    errors.push('[登记] 块值 JUDGE_CANDIDATES=' + reg.JUDGE_CANDIDATES + ' ≠ 实测候选节数 ' + sizes.candidates);
    stage = stricter(stage, 'registry');
  }
  if (reg.JUDGE_COLLISION_ROWS !== null && reg.JUDGE_COLLISION_ROWS !== sizes.collisionRows) {
    errors.push('[登记] 块值 JUDGE_COLLISION_ROWS=' + reg.JUDGE_COLLISION_ROWS + ' ≠ 实测 §6 行数 ' + sizes.collisionRows);
    stage = stricter(stage, 'registry');
  }
  if (reg.JUDGE_SURFACE_SIZE !== null && reg.JUDGE_CANDIDATES !== null && reg.JUDGE_COLLISION_ROWS !== null) {
    const sum = reg.JUDGE_CANDIDATES + reg.JUDGE_COLLISION_ROWS;
    if (sum !== reg.JUDGE_SURFACE_SIZE) {
      errors.push('[登记] 块自洽失败：JUDGE_CANDIDATES + JUDGE_COLLISION_ROWS = ' + sum +
        ' ≠ JUDGE_SURFACE_SIZE=' + reg.JUDGE_SURFACE_SIZE);
      stage = stricter(stage, 'registry');
    }
  }

  return { stage, errors, sizes };
}

function stageExit(stage) {
  if (stage === 'size') return 2;
  if (stage === 'structure') return 3;
  if (stage === 'registry') return 4;
  return 0;
}

function report(tag, r) {
  const s = r.sizes;
  console.log('--- ' + tag + ' ---');
  console.log('判定面规模（口径 = 可判定单元数） = ' + s.surface +
    '（候选节 ' + s.candidates + ' ＋ §6 对撞行 ' + s.collisionRows + '）／预注册 ' + REG.JUDGE_SURFACE_SIZE);
  console.log('候选节 = ' + s.candidates + '／预注册 ' + REG.JUDGE_CANDIDATES +
    '｜§6 对撞行 = ' + s.collisionRows + '／预注册 ' + REG.JUDGE_COLLISION_ROWS);
  console.log('§3 共同条款行数 = ' + s.commonClauses + '／预注册 ' + REG.JUDGE_COMMON_CLAUSES +
    '｜每候选必填标记 = ' + s.requiredMarkers + '｜缺标记的候选节 = ' + (s.markerBad === undefined ? 'n/a' : s.markerBad));
  console.log('判定 = ' + (r.stage === 'ok' ? 'PASS' : 'FAIL(' + r.stage + ')'));
  for (const e of r.errors) console.log('  ' + e);
}

// ---------- 主判据 ----------
if (!fs.existsSync(DOC_ABS)) {
  console.log('--- 主判据 ---');
  console.log('响亮失败：被检文件不存在 ' + DOC_REL);
  process.exit(2);
}
const text = fs.readFileSync(DOC_ABS, 'utf8').replace(/\r\n/g, '\n');

if (process.argv.includes('--control')) {
  const arms = [
    {
      name: 'C1 删掉一整节候选（§4.2）',
      expect: 'red',
      mutate: t => t.replace(/^### 4\.2 [^\n]*\n[\s\S]*?(?=^### 4\.3 )/m, ''),
    },
    {
      name: 'C2 抽掉一个必填标记（§4.9 的 `Q8`）',
      expect: 'red',
      mutate: t => {
        const secs = sectionSlices(t);
        const s = secs.find(x => x.id === '4.9');
        if (!s) return t;
        const body = t.slice(s.start, s.end);
        const mutated = body.replace(/^- \*\*Q8 .*$/m, '- **Q已抽掉 8**');
        const changed = mutated !== body;
        return { text: t.slice(0, s.start) + mutated + t.slice(s.end), note: changed ? '已抽掉 Q8' : '★ 抽掉失败（未命中）' };
      },
    },
    {
      name: 'C3 把候选数改 0（§7 机器可读块）',
      expect: 'red',
      mutate: t => t.replace(/^JUDGE_CANDIDATES = \d+$/m, 'JUDGE_CANDIDATES = 0'),
    },
    { name: 'C4 未变异（控制组）', expect: 'green', mutate: t => t },
  ];
  let bad = 0;
  for (const a of arms) {
    const mut = a.mutate(text);
    const mt = (mut && typeof mut === 'object') ? mut.text : mut;
    const note = (mut && typeof mut === 'object' && mut.note) ? '（' + mut.note + '）' : '';
    const r = audit(mt);
    const code = stageExit(r.stage);
    const isRed = code !== 0;
    const ok = (a.expect === 'red') === isRed;
    console.log('--- 对照臂 ' + a.name + ' ---' + note);
    console.log('exit=' + code + '｜stage=' + r.stage + '｜期望=' + a.expect +
      '（' + (a.expect === 'red' ? '必红' : '必绿') + '）');
    for (const e of r.errors) console.log('  点名：' + e);
    console.log('本臂判定 = ' + (ok ? '符合预期' : '★ 不符预期'));
    if (!ok) bad++;
  }
  console.log('--- 对照汇总 ---');
  console.log('臂数 = ' + arms.length + '／预注册 ' + REG.JUDGE_CONTROL_ARMS + '｜不符预期 = ' + bad + '（口径 = 臂数）');
  console.log('★ 控制臂 exit 0 的语义 = 「未变异副本在核对下为 PASS ⇒ 判据不由『文件变了』驱动」，不是「门禁对内容不敏感」。');
  process.exit(bad === 0 ? 0 : 5);
}

const r = audit(text);
report('主判据', r);
process.exit(stageExit(r.stage));
