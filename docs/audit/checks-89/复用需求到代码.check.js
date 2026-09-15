#!/usr/bin/env node
/**
 * `t6` 常设检查件 —— `starforge` 复用前置 · **需求→代码验证**的可复现门禁。
 *
 * 判定面（口径 = 可判定单元数）：
 *   - `89-…md §4` 的 12 个候选节（`4.1`~`4.12`；每节必须带 **1 个判定原词** ＋ **≥1 条 `CLAIM`**）
 *   - `88-…md` 的**判定面独立复算**（候选节 12 ＋ `§6` 对撞行 8 = 20；`§3` 共同条款 22）
 *
 * ★ 本工具有**三类**断言（全部可失败）：
 *   ① **登记复算**：`89-…md` 里每条 `CLAIM` 的读数，由本工具**独立重算**（口径 = 命中行数）
 *      ⇒ 不一致 ⇒ `exit 4` 并**点名**；
 *   ② **锚活性**：`89-…md` 里每条 `ANCHOR`（`starforge` 只读面 / 仓内载体）由本工具**现役重算**
 *      ⇒ `SHA256` 或字节不符 ⇒ `exit 4` 并**点名**（★ 它是**当时值**：`starforge` 变更即红，这是设计）。
 *   ③ **规模复算**：`88-…md` 的判定面规模由本工具**独立解析**（不读 `checks-88` 的任何常量）
 *      ⇒ 规模 `0` ⇒ `exit 2`；`<` 预注册 ⇒ `exit 3` 并点名消失项。
 *
 * ★ 无自指面：本工具**只读被检文件（`89`／`88`）＋ `starforge`／本仓只读载体**，不把自身源码当判定面。
 * ★ 本工具**不判**「能否复用」（那属 captain／主上裁定），也不跑 `cargo`（编译级读数只在报告正文，见 `89-…md §5`）。
 *
 * 用法：
 *   node docs/audit/checks-89/复用需求到代码.check.js             # 主判据
 *   node docs/audit/checks-89/复用需求到代码.check.js --control   # 5 臂可失败对照（全部在内存副本上做、不写盘）
 *   node docs/audit/checks-89/复用需求到代码.check.js --measure   # 只印本工具对 `CLAIM_SPECS`／锚的实测值（便于粘贴）
 *
 * 退出码（★ 读 `exit` 不能代替读逐项分解）：
 *   0 = 断言全成立
 *   2 = 响亮失败（判定面规模 0／被检文件缺）
 *   3 = 结构失败（候选节不足／缺判定原词／缺 `CLAIM`／`88-…md` 规模 < 预注册）
 *   4 = 登记不符（`CLAIM` 读数 ≠ 实测 ／ `ANCHOR` ≠ 现役 ／ 锚数不足）
 *   5 = 对照臂未达预期
 * ★ 优先级口径：2 > 3 > 4（同时出现时取更严的那个）。
 */
'use strict';

const fs = require('fs');
const path = require('path');
const crypto = require('crypto');

// ---------- 路径解析（★ 绝对路径优先，二者其一存在即可） ----------
const CWD = process.cwd();
const SF_CANDIDATES = [
  path.resolve(CWD, '..', 'wrsk', 'starforge'),
  'C:\\Users\\Administrator\\Game\\test\\wrsk\\starforge',
];
const SF_ROOT = SF_CANDIDATES.find(p => fs.existsSync(p)) || SF_CANDIDATES[0];

const DOC89_REL = 'docs/audit/89-starforge复用-需求到代码验证.md';
const DOC88_REL = 'docs/audit/88-starforge复用-需求与判定面.md';
const DOC89_ABS = path.resolve(CWD, DOC89_REL);
const DOC88_ABS = path.resolve(CWD, DOC88_REL);

// ---------- 预注册（本工具副本；★ 与 `88-…md §7`／`89-…md §3` 的登记一致） ----------
const REG = {
  JUDGE_SURFACE_SIZE: 20,   // 88-…md §7 JUDGE_SURFACE_SIZE
  JUDGE_CANDIDATES: 12,     // 88-…md §7 JUDGE_CANDIDATES
  JUDGE_COLLISION_ROWS: 8,  // 88-…md §7 JUDGE_COLLISION_ROWS
  JUDGE_COMMON_CLAUSES: 22, // 88-…md §7 JUDGE_COMMON_CLAUSES
  RT_CANDIDATES: 12,        // 89-…md §4 候选节数（本单判定面）
  RT_CONTROL_ARMS: 5,       // 本工具对照臂数
  RT_MIN_ANCHORS: 19,       // 89-…md ANCHOR 行数下限（12 候选载体 ＋ 3 Cargo.toml ＋ 1 仓内载体 ＋ …）
};

// 每候选必填的**判定原词**三选一（逐字）
const VERDICT_WORDS = ['满足需求项', '不满足', '不可判'];
const CAND_ROSTER = [
  { id: '4.1', name: 'C-01 ray_aabb_intersect' },
  { id: '4.2', name: 'C-02 ChunkCoord' },
  { id: '4.3', name: 'C-03 mc_mesh_to_bevy_mesh' },
  { id: '4.4', name: 'C-04 find_surface_height' },
  { id: '4.5', name: 'C-05 build_pending_chunks' },
  { id: '4.6', name: 'C-06 stream_chunks' },
  { id: '4.7', name: 'C-07 setup_scene(光照参数)' },
  { id: '4.8', name: 'C-08 PlayerConfig' },
  { id: '4.9', name: 'C-09 KCC 装配' },
  { id: '4.10', name: 'C-10 Grounded' },
  { id: '4.11', name: 'C-11 预算常量' },
  { id: '4.12', name: 'C-12 crates/core 范式' },
];

// ---------- 模式注册表（`patId` → 正则；口径 = **命中行数**） ----------
const PAT = {
  RE_TRIG: 'sin\\(|cos\\(|tan\\(|exp\\(|log\\(|powf?\\(',
  RE_FMA: 'mul_add|fma\\(',
  RE_EQ_BRANCH: 'if tmin < 0\\.0 \\{ tmax \\} else \\{ tmin \\}',
  RE_FIELD_LINK: 'density|find_surface_height',
  RE_NODE_HALF: 'NODE_HALF_EXTENT',
  RE_FLOOR: '\\.floor\\(\\)',
  RE_COMPONENT_REFLECT: 'Component, Reflect',
  RE_VOXEL_SIZE: 'VOXEL_SIZE',
  RE_ATTR_COLOR: 'ATTRIBUTE_COLOR',
  RE_ATTR_UV0: 'ATTRIBUTE_UV_0',
  RE_CFG_FEATURE: 'cfg\\(feature',
  RE_SURFACE_STEP: 'SURFACE_STEP: f32 = 0\\.5',
  RE_CLAMP: 'min\\(256\\.0\\)|max\\(-20\\.0\\)',
  RE_GE_ZERO: 'density >= 0\\.0',
  RE_EMPTY_GUARD: 'indices\\.is_empty\\(\\)',
  RE_TRIMESH: 'Collider::trimesh',
  RE_MATERIALS_ADD: 'materials\\.add',
  RE_ADD_CHILD: 'add_child',
  RE_Y_LAYER: 'for dy in -1\\.\\.=1',
  RE_DIST_SQ: 'distance_squared',
  RE_DESPAWN_REC: 'despawn_recursive',
  RE_DX_LOOP: 'for dx in -r\\.\\.=r',
  RE_LIGHT_VALUES: 'illuminance: 12000\\.0|intensity: 3000\\.0|range: 60\\.0',
  RE_PLANET: '行星|planet',
  RE_F32_FIELDS: '^    pub [a-z_]+: f32,$',
  RE_F32_DEFAULTS: '^ {12}[a-z_]+: -?[0-9]+\\.[0-9]+,$',
  RE_CONSUMER: 'surface_sample_step|step_height|collision_radius',
  RE_KCC: 'KinematicCharacterController|CharacterLength|RigidBody::KinematicVelocityBased',
  RE_RAPIER: 'bevy_rapier3d',
  RE_NAN: 'f32::NAN',
  RE_FIND_SURFACE: 'find_surface_height',
  RE_CHANGED: 'Changed<Transform>',
  RE_MAX_CHUNKS: 'MAX_CHUNKS_PER_FRAME',
  RE_MAX_SPAWN: 'MAX_SPAWN_PER_FRAME',
  RE_ATOMIC: 'atomic|par_iter|rayon',
  RE_USE_BEVY: 'use bevy',
  RE_SERDE: 'serde',
  RE_DENY_DOCS: 'deny\\(missing_docs\\)',
  RE_WARN_DOCS: 'warn\\(missing_docs\\)',
  RE_MUS_UI_TEX: 'osc\\(|waveform|instrument|svg|texture|tile|icon|乐器|贴图|图标',
  RE_LAZYLOCK: 'LazyLock',
};
// 块共现类（口径 = 含**全部**针串的 `commands.spawn(( … ))` 块数）
const BLOCK = {
  BLOCK_CAM_KCC: ['Camera3d::default\\(\\)', 'KinematicCharacterController'],
};

// ---------- 断言规格（`89-…md` 的 `CLAIM` 行必须与本表逐条对上） ----------
const CLAIM_SPECS = [
  // C-01 ray_aabb_intersect（gathering.rs）
  { cand: 'C-01', id: 'NO_TRIG', pat: 'RE_TRIG', target: 'crates/player/src/gathering.rs' },
  { cand: 'C-01', id: 'NO_FMA', pat: 'RE_FMA', target: 'crates/player/src/gathering.rs' },
  { cand: 'C-01', id: 'EQ_BRANCH', pat: 'RE_EQ_BRANCH', target: 'crates/player/src/gathering.rs' },
  { cand: 'C-01', id: 'NO_FIELD_LINK', pat: 'RE_FIELD_LINK', target: 'crates/player/src/gathering.rs' },
  { cand: 'C-01', id: 'STATIC_AABB', pat: 'RE_NODE_HALF', target: 'crates/player/src/gathering.rs' },
  // C-02 ChunkCoord（chunk.rs）
  { cand: 'C-02', id: 'FLOOR', pat: 'RE_FLOOR', target: 'crates/world/src/chunk.rs' },
  { cand: 'C-02', id: 'BEVY_COMPONENT_DERIVE', pat: 'RE_COMPONENT_REFLECT', target: 'crates/world/src/chunk.rs' },
  { cand: 'C-02', id: 'VOXEL_SIZE_REF', pat: 'RE_VOXEL_SIZE', target: 'crates/world/src/chunk.rs' },
  // C-03 mesh.rs
  { cand: 'C-03', id: 'ATTR_COLOR', pat: 'RE_ATTR_COLOR', target: 'crates/world/src/mesh.rs' },
  { cand: 'C-03', id: 'ATTR_UV0', pat: 'RE_ATTR_UV0', target: 'crates/world/src/mesh.rs' },
  { cand: 'C-03', id: 'NO_CLIENT_GATE', pat: 'RE_CFG_FEATURE', target: 'crates/world/src/mesh.rs' },
  // C-04 noise.rs
  { cand: 'C-04', id: 'SURFACE_STEP_HALF', pat: 'RE_SURFACE_STEP', target: 'crates/world/src/noise.rs' },
  { cand: 'C-04', id: 'CLAMP_RANGE', pat: 'RE_CLAMP', target: 'crates/world/src/noise.rs' },
  { cand: 'C-04', id: 'ZERO_GE', pat: 'RE_GE_ZERO', target: 'crates/world/src/noise.rs' },
  { cand: 'C-04', id: 'FMA', pat: 'RE_FMA', target: 'crates/world/src/noise.rs' },
  // C-05 chunk_gen.rs
  { cand: 'C-05', id: 'EMPTY_GUARD', pat: 'RE_EMPTY_GUARD', target: 'crates/world/src/chunk_gen.rs' },
  { cand: 'C-05', id: 'TRIMESH_PER_CHUNK', pat: 'RE_TRIMESH', target: 'crates/world/src/chunk_gen.rs' },
  { cand: 'C-05', id: 'MATERIAL_PER_CHUNK', pat: 'RE_MATERIALS_ADD', target: 'crates/world/src/chunk_gen.rs' },
  { cand: 'C-05', id: 'ADD_CHILD', pat: 'RE_ADD_CHILD', target: 'crates/world/src/chunk_gen.rs' },
  // C-06 streaming.rs
  { cand: 'C-06', id: 'Y_LAYER_3', pat: 'RE_Y_LAYER', target: 'crates/world/src/streaming.rs' },
  { cand: 'C-06', id: 'MANHATTAN_LOAD', pat: 'RE_DX_LOOP', target: 'crates/world/src/streaming.rs' },
  { cand: 'C-06', id: 'EUCLID_UNLOAD', pat: 'RE_DIST_SQ', target: 'crates/world/src/streaming.rs' },
  { cand: 'C-06', id: 'DESPAWN_RECURSIVE', pat: 'RE_DESPAWN_REC', target: 'crates/world/src/streaming.rs' },
  // C-07 src/main.rs
  { cand: 'C-07', id: 'LIGHT_VALUES', pat: 'RE_LIGHT_VALUES', target: 'src/main.rs' },
  { cand: 'C-07', id: 'NO_PLANET_SCALE_CLAIM', pat: 'RE_PLANET', target: 'src/main.rs' },
  { cand: 'C-07', id: 'CAM_KCC_SAME_SPAWN', pat: 'BLOCK_CAM_KCC', target: 'src/main.rs' },
  // C-08 PlayerConfig
  { cand: 'C-08', id: 'FIELD_COUNT', pat: 'RE_F32_FIELDS', target: 'crates/player/src/config.rs' },
  { cand: 'C-08', id: 'DEFAULT_COUNT', pat: 'RE_F32_DEFAULTS', target: 'crates/player/src/config.rs' },
  { cand: 'C-08', id: 'NO_CONSUMER', pat: 'RE_CONSUMER', target: 'crates', exclude: 'crates/player/src/config.rs' },
  // C-09 KCC
  { cand: 'C-09', id: 'KCC_ASSEMBLY', pat: 'RE_KCC', target: 'src/main.rs' },
  { cand: 'C-09', id: 'NO_RAPIER_IN_CORE', pat: 'RE_RAPIER', target: 'crates/core' },
  { cand: 'C-09', id: 'STARFORGE_RAPIER_DEP', pat: 'RE_RAPIER', target: 'crates/player/Cargo.toml' },
  { cand: 'C-09', id: 'SEMON_NO_RAPIER', pat: 'RE_RAPIER', target: 'semon:Cargo.toml' },
  // C-10 Grounded
  { cand: 'C-10', id: 'NAN_SENTINEL', pat: 'RE_NAN', target: 'crates/player/src/collision.rs' },
  { cand: 'C-10', id: 'DUP_QUERY_COLLISION', pat: 'RE_FIND_SURFACE', target: 'crates/player/src/collision.rs' },
  { cand: 'C-10', id: 'DUP_QUERY_CONTROLLER', pat: 'RE_FIND_SURFACE', target: 'crates/player/src/controller.rs' },
  { cand: 'C-10', id: 'CHANGED_FILTER', pat: 'RE_CHANGED', target: 'crates/player/src/collision.rs' },
  // C-11 预算常量
  { cand: 'C-11', id: 'MAX_CHUNKS_CHUNK_GEN', pat: 'RE_MAX_CHUNKS', target: 'crates/world/src/chunk_gen.rs' },
  { cand: 'C-11', id: 'MAX_CHUNKS_VEGETATION', pat: 'RE_MAX_CHUNKS', target: 'crates/world/src/vegetation.rs' },
  { cand: 'C-11', id: 'MAX_SPAWN_STREAMING', pat: 'RE_MAX_SPAWN', target: 'crates/world/src/streaming.rs' },
  { cand: 'C-11', id: 'NO_ATOMIC', pat: 'RE_ATOMIC', target: 'crates/world' },
  // C-12 crates/core
  { cand: 'C-12', id: 'CORE_NO_BEVY', pat: 'RE_USE_BEVY', target: 'crates/core' },
  { cand: 'C-12', id: 'CORE_DEPS_SERDE', pat: 'RE_SERDE', target: 'crates/core/Cargo.toml' },
  { cand: 'C-12', id: 'DENY_DOCS', pat: 'RE_DENY_DOCS', target: 'crates/core/src/lib.rs' },
  { cand: 'C-12', id: 'WARN_DOCS', pat: 'RE_WARN_DOCS', target: 'crates/world/src/lib.rs' },
  { cand: 'C-12', id: 'WARN_DOCS_PLAYER', pat: 'RE_WARN_DOCS', target: 'crates/player/src/lib.rs' },
  { cand: 'C-12', id: 'NO_MUS_UI_TEX', pat: 'RE_MUS_UI_TEX', target: 'crates/core' },
  { cand: 'C-12', id: 'LAZYLOCK', pat: 'RE_LAZYLOCK', target: 'crates/core' },
];

// ---------- 工具函数 ----------
function sha256File(abs) {
  return crypto.createHash('sha256').update(fs.readFileSync(abs)).digest('hex').toUpperCase();
}
function relToAbsStarforge(rel) {
  if (rel.startsWith('semon:')) return path.resolve(CWD, rel.slice('semon:'.length));
  if (rel.startsWith('repo:')) return path.resolve(CWD, rel.slice('repo:'.length));
  return path.resolve(SF_ROOT, rel);
}
function walkFiles(abs, out = []) {
  const st = fs.statSync(abs);
  if (st.isFile()) { out.push(abs); return out; }
  for (const e of fs.readdirSync(abs, { withFileTypes: true })) {
    if (e.name === 'target' || e.name === '.git') continue;
    const p = path.join(abs, e.name);
    if (e.isDirectory()) walkFiles(p, out);
    else if (e.isFile()) out.push(p);
  }
  return out;
}
function isLikelyText(abs) {
  return /\.(rs|toml|md|json|js|txt|lock)$/.test(abs) || path.basename(abs) === 'Cargo.lock';
}
/** 口径 = **命中行数**（目标为目录时 = 其下文本文件命中行数之和） */
function countHits(rel, patId, opts = {}) {
  const abs = relToAbsStarforge(rel);
  const reSrc = PAT[patId];
  const re = new RegExp(reSrc);
  const exclAbs = opts.exclude ? relToAbsStarforge(opts.exclude) : null;
  let files;
  if (opts.override && opts.override[rel] !== undefined) files = null;
  if (files === null) files = [];
  let total = 0, hitFiles = 0;
  const scan = (fileAbs, text) => {
    if (exclAbs && fileAbs === exclAbs) return;
    let n = 0;
    for (const line of text.replace(/\r\n/g, '\n').split('\n')) if (re.test(line)) n++;
    if (n > 0) { total += n; hitFiles++; }
  };
  if (opts.override && opts.override[rel] !== undefined) {
    scan(abs, opts.override[rel]);
    return { total, hitFiles };
  }
  const st = fs.statSync(abs);
  if (st.isFile()) {
    scan(abs, fs.readFileSync(abs, 'utf8'));
  } else {
    for (const f of walkFiles(abs)) {
      if (!isLikelyText(f)) continue;
      scan(f, fs.readFileSync(f, 'utf8'));
    }
  }
  return { total, hitFiles };
}
/** 块共现：口径 = 含全部针串的 `commands.spawn(( … ))` 块数 */
function countBlocks(rel, blockId, opts = {}) {
  const needles = BLOCK[blockId].map(s => new RegExp(s));
  const abs = relToAbsStarforge(rel);
  const text = (opts.override && opts.override[rel] !== undefined)
    ? opts.override[rel] : fs.readFileSync(abs, 'utf8');
  const chunks = text.split('commands.spawn((');
  let n = 0;
  for (let i = 1; i < chunks.length; i++) {
    const body = chunks[i].split('));')[0];
    if (needles.every(r => r.test(body))) n++;
  }
  return { total: n, hitFiles: n > 0 ? 1 : 0 };
}
function measureClaim(spec, opts = {}) {
  return BLOCK[spec.pat]
    ? countBlocks(spec.target, spec.pat, opts)
    : countHits(spec.target, spec.pat, { exclude: spec.exclude, override: opts.override });
}

const CLAIM_RE = /^CLAIM (\S+) (\S+) (\S+) (\S+)(?: - (\S+))? = (\d+)\s*$/gm;
const ANCHOR_RE = /^ANCHOR (\S+) = ([0-9A-Fa-f]{64}) (\d+)\s*$/gm;
const SEC89_HEAD_RE = /^### (4\.\d+) /gm;
const JUDGE_LINE_RE = /候选级判定[\s*]*[=＝]\s*(\S+)/;
// `88-…md` 独立解析
const S88_CAND_RE = /^### (4\.\d+) /gm;
const S88_COLLISION_RE = /^\| \*\*`D-[1-8]`\*\* /gm;
const S88_SEC3_RE = /^## 3 [^\n]*\n([\s\S]*?)(?=^## 4 )/m;
const S88_SEC3_ROW_RE = /^\| \*\*/gm;

const PRIO = { size: 4, structure: 3, registry: 2, ok: 0 };
function stricter(a, b) { return PRIO[a] >= PRIO[b] ? a : b; }
function stageExit(stage) {
  if (stage === 'size') return 2;
  if (stage === 'structure') return 3;
  if (stage === 'registry') return 4;
  return 0;
}

// ---------- 主审计 ----------
function audit(d89, d88, opts = {}) {
  const errors = [];
  let stage = 'ok';
  const sizes = {};

  // ---- ① `88-…md` 独立复算（不读 `checks-88` 常量） ----
  const c88 = [];
  { const r = new RegExp(S88_CAND_RE.source, 'gm'); let m; while ((m = r.exec(d88))) c88.push(m[1]); }
  const colRows = (d88.match(new RegExp(S88_COLLISION_RE.source, 'gm')) || []).length;
  const sec3 = d88.match(S88_SEC3_RE);
  const common = sec3 ? (sec3[1].match(new RegExp(S88_SEC3_ROW_RE.source, 'gm')) || []).length : 0;
  const surface = c88.length + colRows;
  sizes.surface88 = { candidates: c88.length, collisionRows: colRows, surface, common };

  if (surface === 0) {
    errors.push('[规模] `88-…md` 判定面规模 = 0（口径 = 可判定单元数）⇒ 响亮失败');
    return { stage: 'size', errors, sizes };
  }
  if (c88.length < REG.JUDGE_CANDIDATES) {
    errors.push('[规模] `88-…md` 候选节 ' + c88.length + ' < 预注册 ' + REG.JUDGE_CANDIDATES +
      '；消失候选 = ' + CAND_ROSTER.filter(r => !c88.includes(r.id)).map(r => r.id + '(' + r.name + ')').join(', '));
    stage = stricter(stage, 'structure');
  }
  if (colRows < REG.JUDGE_COLLISION_ROWS) {
    errors.push('[规模] `88-…md` §6 对撞行 ' + colRows + ' < 预注册 ' + REG.JUDGE_COLLISION_ROWS);
    stage = stricter(stage, 'structure');
  }
  if (surface < REG.JUDGE_SURFACE_SIZE) {
    errors.push('[规模] `88-…md` 判定面 ' + surface + ' < 预注册 ' + REG.JUDGE_SURFACE_SIZE);
    stage = stricter(stage, 'structure');
  }
  if (common !== REG.JUDGE_COMMON_CLAUSES) {
    errors.push('[规模] `88-…md` §3 共同条款行数 ' + common + ' ≠ 预注册 ' + REG.JUDGE_COMMON_CLAUSES);
    stage = stricter(stage, 'structure');
  }

  // ---- ② `89-…md` 结构 ----
  const heads = [];
  { const r = new RegExp(SEC89_HEAD_RE.source, 'gm'); let m; while ((m = r.exec(d89))) heads.push({ id: m[1], index: m.index }); }
  const secs = heads.map((h, i) => ({ id: h.id, start: h.index, end: i + 1 < heads.length ? heads[i + 1].index : d89.length }));
  sizes.candidates = secs.length;
  const secIds = new Set(secs.map(s => s.id));
  const missing = CAND_ROSTER.filter(r => !secIds.has(r.id)).map(r => r.id + '(' + r.name + ')');
  const extra = secs.filter(s => !CAND_ROSTER.some(r => r.id === s.id)).map(s => s.id);
  sizes.missingCandidates = missing.length;

  const noVerdict = [], badVerdict = [];
  for (const s of secs) {
    const body = d89.slice(s.start, s.end);
    const m = body.match(JUDGE_LINE_RE);
    if (!m) noVerdict.push(s.id);
    else if (!VERDICT_WORDS.includes(m[1])) badVerdict.push(s.id + '(' + m[1] + ')');
  }
  if (missing.length) {
    errors.push('[结构] `89-…md` 候选节 ' + secs.length + ' < 预注册 ' + REG.RT_CANDIDATES +
      '；消失候选 = ' + missing.join(', '));
    stage = stricter(stage, 'structure');
  }
  if (extra.length) { errors.push('[结构] `89-…md` 出现候选册之外的节：' + extra.join(', ')); stage = stricter(stage, 'structure'); }
  if (noVerdict.length) { errors.push('[结构] 缺判定原词的候选节 ' + noVerdict.length + ' 个：' + noVerdict.join(', ')); stage = stricter(stage, 'structure'); }
  if (badVerdict.length) { errors.push('[结构] 判定原词不在三选一域内：' + badVerdict.join(', ')); stage = stricter(stage, 'structure'); }

  for (const [tag, re] of [
    ['§2（`P-17` 两读）', /^## 2 [^\n]*P-17/m],
    ['§3（判定面独立复算）', /^## 3 [^\n]*独立复算/m],
    ['§4（逐候选判定）', /^## 4 /m],
    ['§5（`cargo` 级如实二分）', /^## 5 /m],
    ['§6（不可判出口）', /^## 6 [^\n]*不可判出口/m],
    ['§7（信息项）', /^## 7 [^\n]*信息项/m],
    ['§8（`X-1`~`X-4` 处置）', /^## 8 /m],
    ['§9（常设检查件）', /^## 9 /m],
    ['§10（判定与停止声明）', /^## 10 /m],
  ]) {
    if (!re.test(d89)) { errors.push('[结构] `89-…md` 缺 ' + tag + ' 节'); stage = stricter(stage, 'structure'); }
  }
  for (const x of ['X-1', 'X-2', 'X-3', 'X-4']) {
    if (!d89.includes(x)) { errors.push('[结构] `89-…md` 缺 `' + x + '` 的处置'); stage = stricter(stage, 'structure'); }
  }
  const notPass = (d89.match(/不算 `pass`/g) || []).length;
  sizes.notPass = notPass;
  if (notPass < 12) {
    errors.push('[结构] `89-…md` 「不算 `pass`」出现次数 ' + notPass + ' < 12（口径 = 出现次数）⇒ 不可判出口栏疑似缺失');
    stage = stricter(stage, 'structure');
  }
  if (!/停止声明/.test(d89)) { errors.push('[结构] `89-…md` 缺停止声明'); stage = stricter(stage, 'structure'); }
  const hasTa = /T_a/.test(d89) && /T_b/.test(d89) && /间隔/.test(d89);
  if (!hasTa) { errors.push('[结构] `89-…md §2` 缺 `P-17` 两读台账（`T_a`／`T_b`／间隔）'); stage = stricter(stage, 'structure'); }

  // ---- ③ `89-…md` 的 `CLAIM` × 实测 ----
  const claimLines = [];
  { const r = new RegExp(CLAIM_RE.source, 'gm'); let m; while ((m = r.exec(d89))) claimLines.push({ cand: m[1], id: m[2], pat: m[3], target: m[4], exclude: m[5], value: Number(m[6]) }); }
  sizes.claims = claimLines.length;
  const seen = new Set();
  for (const sp of CLAIM_SPECS) {
    const key = sp.cand + '/' + sp.id;
    const line = claimLines.find(l => l.cand === sp.cand && l.id === sp.id);
    if (!line) {
      errors.push('[登记] 缺 `CLAIM ' + sp.cand + ' ' + sp.id + '`（候选 `' + sp.cand + '` 的证据行）');
      stage = stricter(stage, 'registry');
      continue;
    }
    seen.add(key);
    if (line.pat !== sp.pat || line.target !== sp.target || (line.exclude || undefined) !== (sp.exclude || undefined)) {
      errors.push('[登记] `CLAIM ' + key + '` 的（模式／目标／排除）与工具规格不符：文档 ' +
        line.pat + ' ' + line.target + (line.exclude ? ' - ' + line.exclude : '') +
        ' ≠ 规格 ' + sp.pat + ' ' + sp.target + (sp.exclude ? ' - ' + sp.exclude : ''));
      stage = stricter(stage, 'registry');
      continue;
    }
    const meas = measureClaim(sp, opts);
    if (meas.total !== line.value) {
      errors.push('[登记] `CLAIM ' + key + '` 读数 ' + line.value + ' ≠ 实测 ' + meas.total +
        '（口径 = 命中行数；目标 ' + sp.target + '）');
      stage = stricter(stage, 'registry');
    }
  }
  const orphan = claimLines.filter(l => !CLAIM_SPECS.some(s => s.cand === l.cand && s.id === l.id));
  if (orphan.length) {
    errors.push('[登记] `89-…md` 出现工具规格之外的 `CLAIM`：' + orphan.map(l => l.cand + '/' + l.id).join(', '));
    stage = stricter(stage, 'registry');
  }
  // 每候选 ≥ 1 条 CLAIM
  const candWithoutClaim = CAND_ROSTER.filter(r => !claimLines.some(l => l.cand === 'C-' + r.id.slice(2).padStart(2, '0')));
  sizes.candWithoutClaim = candWithoutClaim.length;
  if (candWithoutClaim.length) {
    errors.push('[结构] 无 `CLAIM` 证据行的候选 ' + candWithoutClaim.length + ' 个：' + candWithoutClaim.map(r => r.id).join(', '));
    stage = stricter(stage, 'structure');
  }

  // ---- ④ `ANCHOR` × 现役 ----
  const anchorLines = [];
  { const r = new RegExp(ANCHOR_RE.source, 'gm'); let m; while ((m = r.exec(d89))) anchorLines.push({ rel: m[1], hash: m[2].toUpperCase(), bytes: Number(m[3]) }); }
  sizes.anchors = anchorLines.length;
  if (anchorLines.length < REG.RT_MIN_ANCHORS) {
    errors.push('[登记] `ANCHOR` 行数 ' + anchorLines.length + ' < 下限 ' + REG.RT_MIN_ANCHORS);
    stage = stricter(stage, 'registry');
  }
  for (const a of anchorLines) {
    const abs = relToAbsStarforge(a.rel);
    if (!fs.existsSync(abs)) {
      errors.push('[登记] `ANCHOR ' + a.rel + '` 现役不存在（响亮）');
      stage = stricter(stage, 'registry');
      continue;
    }
    const live = sha256File(abs);
    const bytes = fs.statSync(abs).size;
    if (live !== a.hash) {
      errors.push('[登记] `ANCHOR ' + a.rel + '` 现役 `SHA256` ' + live + ' ≠ 登记 ' + a.hash);
      stage = stricter(stage, 'registry');
    }
    if (bytes !== a.bytes) {
      errors.push('[登记] `ANCHOR ' + a.rel + '` 现役字节 ' + bytes + ' ≠ 登记 ' + a.bytes);
      stage = stricter(stage, 'registry');
    }
  }

  sizes.claimSpecs = CLAIM_SPECS.length;
  sizes.anchorSpecs = anchorLines.length;
  return { stage, errors, sizes };
}

// ---------- 报告 ----------
function report(tag, r) {
  const s = r.sizes;
  console.log('--- ' + tag + ' ---');
  console.log('`88-…md` 判定面复算（口径 = 可判定单元数） = ' + (s.surface88 ? s.surface88.surface : 'n/a') +
    '（候选节 ' + (s.surface88 ? s.surface88.candidates : 'n/a') +
    ' ＋ §6 对撞行 ' + (s.surface88 ? s.surface88.collisionRows : 'n/a') +
    '）／预注册 ' + REG.JUDGE_SURFACE_SIZE +
    '；§3 共同条款 ' + (s.surface88 ? s.surface88.common : 'n/a') + '／预注册 ' + REG.JUDGE_COMMON_CLAUSES);
  console.log('`89-…md` 候选节 = ' + (s.candidates === undefined ? 'n/a' : s.candidates) +
    '／预注册 ' + REG.RT_CANDIDATES +
    '｜`CLAIM`（登记 vs 工具规格） = ' + (s.claims === undefined ? 'n/a' : s.claims) + '／' + CLAIM_SPECS.length +
    '｜`ANCHOR` = ' + (s.anchors === undefined ? 'n/a' : s.anchors) + '／下限 ' + REG.RT_MIN_ANCHORS);
  console.log('「不算 `pass`」出现次数 = ' + (s.notPass === undefined ? 'n/a' : s.notPass) + '（口径 = 出现次数）');
  console.log('判定 = ' + (r.stage === 'ok' ? 'PASS' : 'FAIL(' + r.stage + ')'));
  for (const e of r.errors) console.log('  ' + e);
}

// ---------- 入口 ----------
const MEASURE = process.argv.includes('--measure');
if (!MEASURE && (!fs.existsSync(DOC89_ABS) || !fs.existsSync(DOC88_ABS))) {
  console.log('响亮失败：被检文件不存在 ' + (!fs.existsSync(DOC89_ABS) ? DOC89_REL : DOC88_REL));
  process.exit(2);
}
const D89 = fs.existsSync(DOC89_ABS) ? fs.readFileSync(DOC89_ABS, 'utf8').replace(/\r\n/g, '\n') : '';
const D88 = fs.existsSync(DOC88_ABS) ? fs.readFileSync(DOC88_ABS, 'utf8').replace(/\r\n/g, '\n') : '';

console.log('starforge 只读根（本工具解析） = ' + SF_ROOT);
console.log('（★ 存在性判据 = `fs.existsSync` 绝对路径 ＋ 源面规模 ＋ `Cargo.toml` 锚；本工具**不使用** glob 做存在性判据）');

if (process.argv.includes('--measure')) {
  console.log('--- `CLAIM_SPECS` 实测（口径 = 命中行数） ---');
  for (const sp of CLAIM_SPECS) {
    const m = measureClaim(sp);
    console.log('CLAIM ' + sp.cand + ' ' + sp.id + ' ' + sp.pat + ' ' + sp.target +
      (sp.exclude ? ' - ' + sp.exclude : '') + ' = ' + m.total + '   # 命中文件数 ' + m.hitFiles);
  }
  const files = walkFiles(SF_ROOT).filter(f => f.includes(path.sep + 'target' + path.sep) === false);
  console.log('--- 锚候选（现役，口径 = 文件字节） ---');
  let n = 0, bytes = 0;
  for (const f of files) {
    const rel = path.relative(SF_ROOT, f).split(path.sep).join('/');
    bytes += fs.statSync(f).size; n++;
    if (/\.(rs|toml)$/.test(rel) || rel === 'Cargo.toml') {
      console.log('ANCHOR ' + rel + ' = ' + sha256File(f) + ' ' + fs.statSync(f).size);
    }
  }
  console.log('源面文件数 = ' + n + '／源面字节 = ' + bytes + '（口径 = 文件个数／字节求和；已排除 target/）');
  process.exit(0);
}

if (process.argv.includes('--control')) {
  const arms = [
    {
      name: 'C1 删掉 `89-…md` 的一整个候选节（§4.2 `C-02`）',
      expect: 'red',
      mutate: () => d => d.replace(/^### 4\.2 [^\n]*\n[\s\S]*?(?=^### 4\.3 )/m, ''),
      kind: 'doc89',
    },
    {
      name: 'C2 删掉 `88-…md` 的一整个候选节（§4.2）',
      expect: 'red',
      mutate: () => d => d.replace(/^### 4\.2 [^\n]*\n[\s\S]*?(?=^### 4\.3 )/m, ''),
      kind: 'doc88',
    },
    {
      name: 'C3 **变异候选实现**（内存副本：`gathering.rs` 的 `if tmin < 0.0 { tmax } else { tmin }` → `tmin`）⇒ `C-01/EQ_BRANCH` 判据必须变',
      expect: 'red',
      mutate: () => d => d,
      kind: 'src89',
      srcOverride: (text) => text.replace('Some(if tmin < 0.0 { tmax } else { tmin })', 'Some(tmin)'),
      checkMutated: (before, after) => before !== after,
    },
    {
      name: 'C4 改 `89-…md` 第一条 `ANCHOR` 的 `SHA256` 末位（非 `0`→`0`；为 `0`→`1`）',
      expect: 'red',
      mutate: () => d => d.replace(
        /^ANCHOR (\S+) = ([0-9A-Fa-f]{63})([0-9A-Fa-f]) (\d+)$/m,
        (m0, p, head, last, n) => 'ANCHOR ' + p + ' = ' + head + (last.toUpperCase() === '0' ? '1' : '0') + ' ' + n,
      ),
      kind: 'doc89',
    },
    { name: 'C5 未变异（控制组）', expect: 'green', mutate: () => d => d, kind: 'doc89' },
  ];
  let bad = 0;
  for (const a of arms) {
    let d89 = D89, d88 = D88, opts = {}, note = '';
    if (a.kind === 'doc89') d89 = a.mutate()(D89);
    else if (a.kind === 'doc88') d88 = a.mutate()(D88);
    else if (a.kind === 'src89') {
      const rel = 'crates/player/src/gathering.rs';
      const before = fs.readFileSync(path.resolve(SF_ROOT, rel), 'utf8');
      const after = a.srcOverride(before);
      const ok = a.checkMutated(before, after);
      note = '（内存变异成功 = ' + ok + '；**未写盘**）';
      if (!ok) { console.log('★ 变异未命中（内存副本）：' + rel); bad++; continue; }
      opts = { override: { [rel]: after } };
    }
    const r = audit(d89, d88, opts);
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
  console.log('臂数 = ' + arms.length + '／预注册 ' + REG.RT_CONTROL_ARMS + '｜不符预期 = ' + bad + '（口径 = 臂数）');
  console.log('★ 控制臂 exit 0 的语义 = 「未变异副本在核对下为 PASS」，**不是**「门禁对内容不敏感」。');
  process.exit(bad === 0 ? 0 : 5);
}

const r = audit(D89, D88);
report('主判据', r);
process.exit(stageExit(r.stage));
