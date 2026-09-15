// `docs/audit/tools/defs.js` · 定义侧普查（**只读**）—— ★ 源 = `.t10-preimage/defs.js`（波次 2 `t10`）**复制**而来（**不搬走原件**）
//
// 用途: 报 `AC` 定义面的三口径 + 多定义项（供 `P-25` 的「单一权威定义」复核）
// 用法: node docs/audit/tools/defs.js <文件> [list|rows|summary]
//
// 口径（逐条写明，`P-19`）：
//   D0（严格定义行）= 表格行，且**第一格**（首个 `|` 与次个 `|` 之间）去空白后**恰为** `**AC-N**`
//   D1（候选定义行）= 表格行，且第一格**含** `**AC-N**`（可能带括注／别名／指针标记）
//   R（引用）        = 该 ID 的 token 出现中，既不落在它的 D0 行、也不落在它的 D1 行上的那些
//   ★ 计数对象：`rows` = 命中**行数**；`出现次数` = 同一串多行各计一次；`distinct` = **不同值**
//   ★ 本脚本**不构成 `pass`/`fail`**（只报读数，恒 `exit 0`）—— 判据请用 `docs/audit/p25-ac-single-authority.js`
const fs = require('fs');
const crypto = require('crypto');
const file = process.argv[2];
const mode = process.argv[3] || 'summary';
if (!file) { console.error('usage: defs.js <file> [list|rows|summary]'); process.exit(2); }
const S = fs.readFileSync(file, 'utf8');
const B = (s) => Buffer.byteLength(s, 'utf8');
const lines = S.split('\n');
const D0 = /^\|\s*\*\*AC-(\d+)\*\*\s*\|/;
const ANY = /\*\*AC-(\d+)\*\*/g;

const d0 = {}, d1 = {};
lines.forEach(function (l, i) {
  if (l[0] !== '|') return;
  const cells = l.split('|');
  const first = cells[1] || '';
  let m; ANY.lastIndex = 0;
  const ids = [];
  while ((m = ANY.exec(first)) !== null) ids.push(m[1]);
  ids.forEach(function (id) {
    (d1[id] = d1[id] || []).push(i + 1);
    if (D0.test(l)) (d0[id] = d0[id] || []).push(i + 1);
  });
});
const ids = Object.keys(d1).map(Number).sort((a, b) => a - b);
const multi = ids.filter(function (n) { return d1[n] && d1[n].length > 1; });
const tokIds = {};
(lines.join('\n').match(/AC-\d+/g) || []).forEach(function (t) { const n = t.slice(3); tokIds[n] = (tokIds[n] || 0) + 1; });
const allIds = Object.keys(tokIds).map(Number).sort((a, b) => a - b);

console.log('FILE ' + file + ' bytes=' + B(S) + ' sha=' + crypto.createHash('sha256').update(Buffer.from(S, 'utf8')).digest('hex').toUpperCase());
console.log('D0 严格定义行 rows=' + ids.reduce(function (a, n) { return a + (d0[n] ? d0[n].length : 0); }, 0) + '  distinct_ids=' + Object.keys(d0).length);
console.log('D1 候选定义行 rows=' + ids.reduce(function (a, n) { return a + d1[n].length; }, 0) + '  distinct_ids=' + ids.length);
console.log('AC 出现面: 出现次数=' + (lines.join('\n').match(/AC-\d+/g) || []).length + '  distinct=' + allIds.length + '  范围=AC-' + allIds[0] + '..AC-' + allIds[allIds.length - 1]);
console.log('★ 判定面规模（本脚本主报量）= 多定义项数 = ' + multi.length + (multi.length ? ' :: ' + multi.map(function (n) { return 'AC-' + n; }).join(',') : ''));
console.log('零候选定义行但被提及的 distinct_id 数: ' + allIds.filter(function (n) { return !d1[n]; }).length + ' :: ' + (allIds.filter(function (n) { return !d1[n]; }).map(function (n) { return 'AC-' + n; }).join(',') || '(none)'));
if (mode === 'list' || mode === 'summary') {
  console.log('');
  multi.forEach(function (n) {
    console.log('--- AC-' + n + '：候选定义行 ' + d1[n].length + ' 处 [D0 严格: ' + (d0[n] ? d0[n].length : 0) + ']');
    d1[n].forEach(function (ln) {
      const l = lines[ln - 1];
      const cells = l.split('|');
      console.log('   line ' + ln + ' strict=' + (D0.test(l) ? 'Y' : 'N') + ' ｜ 第一格=' + JSON.stringify((cells[1] || '').trim().slice(0, 60)));
      console.log('        判据格=' + JSON.stringify((cells[2] || '').trim().slice(0, 90)) + ' ｜ 阈值格=' + JSON.stringify((cells[4] || '').trim().slice(0, 70)));
      console.log('        整行长度=' + B(l) + ' B');
    });
  });
}
if (mode === 'rows') {
  const want = process.argv.slice(4).map(String);
  if (!want.length) { console.error('usage: defs.js <file> rows <id…>'); process.exit(2); }
  want.forEach(function (w) {
    (d1[w] || []).forEach(function (ln) { console.log('L' + ln + ' :: ' + lines[ln - 1]); });
  });
}
process.exit(0);
