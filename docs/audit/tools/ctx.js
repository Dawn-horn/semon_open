// `docs/audit/tools/ctx.js` · 定义行上下文（**只读**）—— ★ 源 = `.t10-preimage/ctx.js`（波次 2 `t10`）**复制**而来（**不搬走原件**）
//
// 用途: 打印指定行的**整行** ＋ **最近的前置标题** ＋ **表头行**（用于定「权威定义」所在表，**不拿行号当锚**）
// 用法: node docs/audit/tools/ctx.js <文件> <行号> [<行号> …]
//
// ★ 与原件的一处**口径收紧**（`docs/AGENTS.md §3`：判定面取不到目标 ⇒ **必须响亮失败**，不得静默放行）：
//     行号必须 ∈ `[1, 总行数]`；**任一越界** ⇒ 打印 `[响亮失败]` ＋ **`exit 2`**（原件会照印空/错行）。
// exit: 用法错/行号越界 ⇒ 2；否则 0
const fs = require('fs');
const file = process.argv[2];
const targets = process.argv.slice(3).map(Number);
if (!file || !targets.length || targets.some(function (n) { return !Number.isInteger(n); })) {
  console.error('usage: ctx.js <file> <line…>（行号为 1-based 整数）');
  process.exit(2);
}
const lines = fs.readFileSync(file, 'utf8').split('\n');
const bad = targets.filter(function (n) { return n < 1 || n > lines.length; });
if (bad.length) {
  console.error('[响亮失败] 行号越界：' + bad.join(',') + '（本文件总行数 = ' + lines.length + '）⇒ 判定面取不到目标，不得静默放行');
  process.exit(2);
}
function headingBefore(i) {
  for (let k = i - 1; k >= 0; k--) if (/^#{1,6}\s/.test(lines[k])) return { ln: k + 1, text: lines[k] };
  return { ln: 0, text: '(none)' };
}
function tableHeader(i) {
  for (let k = i - 1; k >= 0 && k > i - 40; k--) {
    if (lines[k][0] !== '|') return { ln: k + 1, text: lines[k] };
    if (/^\|\s*(ID|AC|检查项|条目)\b/.test(lines[k])) return { ln: k + 1, text: lines[k] };
  }
  return { ln: 0, text: '(none)' };
}
targets.forEach(function (n) {
  const h = headingBefore(n - 1), th = tableHeader(n - 1);
  console.log('=== LINE ' + n);
  console.log('  heading@' + h.ln + ': ' + h.text);
  console.log('  tableHeader@' + th.ln + ': ' + th.text);
  console.log('  row: ' + lines[n - 1]);
});
process.exit(0);
