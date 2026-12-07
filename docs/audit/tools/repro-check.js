// `docs/audit/tools/repro-check.js` · 复现核查（**只读**）—— ★ 源 = `.t6-preimage/verify.js`（波次 2 `t6`）**复制**而来（**不搬走原件**）
//
// 用途: 核查 `t6` 的两处 `AC` 引用更正**仍在位** ＋ `AC` 无丢失面**未下降** ＋ `t6` 前像**未被改写**。
// 用法: node docs/audit/tools/repro-check.js            # 主判据
//       node docs/audit/tools/repro-check.js --control  # 可失败对照（**内存副本**上注入，零写盘）
//
// ★★ **与原件判据的差异（逐字说明，`P-15`：不得让第二个口径混称同一个名）**：
//   原件判据 = 「**前像 ＋ 两处替换 ≡ 现役**（**逐字节**）」—— 该判据**只在 `t6` 收工当时的版本上成立**。
//   规格其后**合法演进**（`t7` 增补 `F` 引入 `AC-63`~`AC-66`；`t10` 别名/指针化 等）⇒ 原件判据**必然 `DIFF`**
//   （本单当场实测：`node .t6-preimage/verify.js` ⇒ `exit 3`，逐字 `FAIL forward(pre) === live : DIFF`）。
//   ⇒ ★ 现役判据改为**三面**（`t6` 的**实质结论**仍可判，且不假装规格停在第 2 波）：
//      (a) **引用面**：两处更正**恰 `1` 处**且**旧形态 `= 0`**
//      (b) **无丢失面**：`AC` 不同 id 数／出现次数 **不得低于 `t6` 前像基线**
//      (c) **前像未改写**：前像文件 `SHA256` ＋ 字节 **逐位等于** 本脚本预注册值
//   ★ 口径（`P-19`）：`出现次数` = 同一串多行各计一次；`distinct id` = 不同值；`row` = 命中行数。
//   ★ `P-23` / `§11.17`：任一**实心判定面规模 `= 0`** ⇒ **响亮失败**（`0 vs 0` 是空洞对照）。
// exit: 0 = 全通过；2 = 判定面为空／前像缺失或被改写（响亮失败）；3 = 有失败项（逐项点名）；4 = `--control` 未达预期
const fs = require('fs');
const path = require('path');
const crypto = require('crypto');

const ROOT = path.resolve(__dirname, '..', '..', '..');      // docs/audit/tools → 仓根
const LIVE_REL = 'docs/design/密度场与种子链规格.md';
const PRE_REL = '.t6-preimage/密度场与种子链规格.md-开工副本.md';
const LIVE = path.join(ROOT, LIVE_REL);
const PRE = path.join(ROOT, PRE_REL);

// ── 预注册（判据侧副本；`P-16`：阈值在看到数据之前写定）──────────────────────────────
const EXPECT = Object.freeze({
  preSha: '8353C9F322E8293B8D9157BAA8C474F5314108BD91958D79F2B2D07CB7187B6E',   // `t6` 前像（当时值 → 本单当场重钉 = 同值）
  preBytes: 245007,
  live: Object.freeze({ '（AC-21）': 0, '（AC-22）': 0, '（AC-24）': 1, '（AC-25）': 1 }),
  pre: Object.freeze({ '（AC-21）': 1, '（AC-22）': 1 }),
  floor: Object.freeze({ distinctIds: 62, tokens: 257 }),                       // 前像基线：不得下降
});
const occ = (s, n) => s.split(n).length - 1;
const bytes = (s) => Buffer.byteLength(s, 'utf8');
const sha = (s) => crypto.createHash('sha256').update(Buffer.from(s, 'utf8')).digest('hex').toUpperCase();
const distinctIds = (s) => new Set((s.match(/AC-\d+/g) || []).map((x) => x.slice(3))).size;
const tokens = (s) => (s.match(/AC-\d+/g) || []).length;

let fails = 0;
const say = (ok, m) => { if (!ok) fails++; console.log((ok ? 'OK   ' : 'FAIL ') + m); };

function run(liveText, preText, tag) {
  fails = 0;
  console.log('[' + tag + '] live bytes=' + bytes(liveText) + ' sha=' + sha(liveText));
  // ① 引用面
  Object.keys(EXPECT.live).forEach((k) => {
    const got = occ(liveText, k), want = EXPECT.live[k];
    say(got === want, '引用面 live `' + k + '` 出现次数=' + got + '（期望 ' + want + '）');
  });
  // ② 无丢失面（与前像基线比，不得下降）
  const dIds = distinctIds(liveText), tk = tokens(liveText);
  say(dIds >= EXPECT.floor.distinctIds, '无丢失面 distinct AC id=' + dIds + '（基线 ' + EXPECT.floor.distinctIds + '；不得下降）');
  say(tk >= EXPECT.floor.tokens, '无丢失面 AC 出现次数=' + tk + '（基线 ' + EXPECT.floor.tokens + '；不得下降）');
  // ③ 前像未改写
  if (preText === null) { say(false, '前像缺失: ' + PRE_REL + '（响亮失败）'); }
  else {
    say(sha(preText) === EXPECT.preSha, '前像 SHA256 逐位相同（期望 ' + EXPECT.preSha + '）');
    say(bytes(preText) === EXPECT.preBytes, '前像字节=' + bytes(preText) + '（期望 ' + EXPECT.preBytes + '）');
    Object.keys(EXPECT.pre).forEach((k) => {
      say(occ(preText, k) === EXPECT.pre[k], '前像 `' + k + '` 出现次数=' + occ(preText, k) + '（期望 ' + EXPECT.pre[k] + '）');
    });
  }
  // ④ 实心判定面规模 ≠ 0（`§11.17`）
  const solid = dIds + tk + Object.keys(EXPECT.live).reduce((a, k) => a + occ(liveText, k), 0);
  console.log('     实心判定面规模（distinct id ＋ token 出现次数 ＋ 4 个锚串出现次数）=' + solid);
  if (solid === 0) { console.log('[响亮失败] 实心判定面规模 = 0 ⇒ `0 vs 0` 是空洞对照'); return 2; }
  console.log(fails === 0 ? '[判定] ALL-CHECKS-PASS' : '[判定] FAILURES=' + fails);
  return fails === 0 ? 0 : 3;
}

let liveText, preText = null;
try { liveText = fs.readFileSync(LIVE, 'utf8'); }
catch (e) { console.error('[响亮失败] 现役规格不可读: ' + LIVE_REL + ' ⇒ ' + e.message); process.exit(2); }
try { preText = fs.readFileSync(PRE, 'utf8'); } catch (e) { preText = null; }

if (process.argv[2] === '--control') {
  // 对照臂（**内存副本**，零写盘）：删掉一处更正 ⇒ `（AC-24）` 由 1 → 0 ⇒ 必红
  const mutated = liveText.replace('（AC-24）', '（AC-24x）');
  const rc = run(mutated, preText, 'C1 删掉一处更正（（AC-24）⇒（AC-24x））');
  const ok = rc === 3;
  console.log('[可失败对照] 注入后 exit=' + rc + '（期望 3）⇒ ' + (ok ? '对照成立（判据有判别力）' : '★ 对照失败'));
  const rc0 = run(liveText, preText, 'C2 control（未变异）');
  const ok0 = rc0 === 0;
  console.log('[控制组] 未变异 exit=' + rc0 + '（期望 0）⇒ ' + (ok0 ? '对照成立' : '★ 对照失败'));
  process.exit(ok && ok0 ? 0 : 4);
}
process.exit(run(liveText, preText, 'repro-check'));
