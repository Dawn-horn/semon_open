// `P-25` · `AC` 定义侧单一登记源判据（**正式工具位**；只读）
//
// 归属：判据与实现原为 `t10`（支撑产物位 `.t10-preimage/`）；**`t15` 迁到本正式工具位**（★ 现役路径只此一处；历史路径见 `docs/audit/72-P25落地补完与F1归属更正.md`）。
// 规则正文（`P-25`）的**单一登记源** = `docs/design/决策记录（已定稿）.md` 的 `§3.10` ⇒ ★ 本文件**不复写规则正文**，只承载**可执行检查法**与其口径（`P-15`）。
//
// 用法:
//   node docs/audit/p25-ac-single-authority.js run <文件>      # 判定：每个 AC 的权威定义行 ≤ 1
//   node docs/audit/p25-ac-single-authority.js control <文件>  # 可失败对照：在**定义表内**注入重复权威行 ⇒ 判据必须变红
//
// 口径（逐条写明，`P-19`）：
//   M    ID 标记形态 = 表格行第一格中的 `**AC-N**` ／ `` **`AC-N`** `` ／ `` `AC-N` ``（三种；★ 第三种是 `t7` 增补 F 的写法）
//         ★ 只认前两种 ⇒ `AC-63`–`AC-66` 会**在判定面里悄悄消失**（`P-23` 反例，勿回退）
//   ①    候选定义行（**宽口径**）= 表格行（行首 `|`）且**第一格**含任一 M 形态的 `AC-N`
//   ①′   候选定义行（**窄口径 = 本判据所用**）= ① **且**其所在表的**表头行含「判据」列**
//         ★ 理由：`| AC | 可判性 | 出口 |` 这类表**不是**定义表（它登记可判性/出口），把它当定义会把判据点歪；
//           宽口径多出来的行**逐条点名**（见 `[窄口径排除行]`），**不静默过滤**（`P-23`）
//   ②    别名行     = 候选定义行 且 第一格含别名标记 `别名 ·`
//   ③    权威定义行 = 候选定义行 且 **非**别名行
//   G-1 每个 `AC` 的**权威定义行数 ≤ 1**（违反项＝多权威，点名）
//   G-2 每个被提及（token 出现 ≥ 1 次）的 `AC` 至少 1 行（权威或别名）；`0` 行者点名为**出口**
//   G-3 判定面规模必须常报（**被提及 AC 数** ／ **候选定义行数** ／ ★ **多权威数**）；★ 规模为 `0` ⇒ 响亮失败
//   ★ 窄/宽**两口径同时报**（`P-19`：不得只引其一）
//   ★ 反自指：判定面 = **目标文件**的表格行；本工具**自身源码不参与**判定（不读自身）
//   exit: 规模为 0 ⇒ 2；G-1 违反 ⇒ 3；control 对照失败 ⇒ 4；否则 0
const fs = require('fs');
const crypto = require('crypto');
const file = process.argv[3];
const mode = process.argv[2] || 'run';
if (!file) { console.error('usage: p25-ac-single-authority.js run|control <file>'); process.exit(2); }
const ID_IN_CELL = /(\*\*`AC-(\d+)`\*\*)|(\*\*AC-(\d+)\*\*)|(`AC-(\d+)`)/g;
const ALIAS = /别名 ·/;

function scan(text) {
  const lines = text.split('\n');
  const rows = []; let curHeader = null;
  lines.forEach(function (l, i) {
    if (l[0] === '|') {
      if (curHeader === null) curHeader = l;             // 本表块的表头行
      const first = l.split('|')[1] || '';
      let m; ID_IN_CELL.lastIndex = 0; const seen = {};
      while ((m = ID_IN_CELL.exec(first)) !== null) {
        const id = m[2] || m[4] || m[6];
        if (seen[id]) continue; seen[id] = 1;
        rows.push({ id: id, ln: i + 1, alias: ALIAS.test(first), defTable: curHeader.indexOf('判据') !== -1, header: curHeader });
      }
    } else { curHeader = null; }
  });
  const tok = {}; (text.match(/AC-\d+/g) || []).forEach(function (t) { tok[t.slice(3)] = 1; });
  return { rows: rows, mentioned: Object.keys(tok).map(Number).sort((a, b) => a - b) };
}
function judge(text, narrow) {
  const s = scan(text);
  const auth = {}, alias = {};
  s.rows.filter(function (r) { return narrow ? r.defTable : true; }).forEach(function (r) {
    const bag = r.alias ? alias : auth;
    bag[r.id] = (bag[r.id] || []).concat([r.ln]);
  });
  const multi = Object.keys(auth).filter(function (k) { return auth[k].length > 1; }).map(Number).sort((a, b) => a - b);
  const noRow = s.mentioned.filter(function (n) { return !auth[n] && !alias[n]; });
  return { s: s, auth: auth, alias: alias, multi: multi, noRow: noRow };
}
function report(tag, text) {
  const n = judge(text, true), w = judge(text, false);
  const rowsOf = (j) => Object.keys(j.auth).reduce(function (a, k) { return a + j.auth[k].length; }, 0) + Object.keys(j.alias).reduce(function (a, k) { return a + j.alias[k].length; }, 0);
  console.log('[' + tag + '] bytes=' + Buffer.byteLength(text, 'utf8') + ' sha=' + crypto.createHash('sha256').update(Buffer.from(text, 'utf8')).digest('hex').toUpperCase());
  console.log('[规模·本判据=窄口径] 被提及 AC 数=' + n.s.mentioned.length + ' ｜ 候选定义行=' + rowsOf(n) + '（权威 ' + Object.keys(n.auth).reduce(function (a, k) { return a + n.auth[k].length; }, 0) + ' ＋ 别名 ' + Object.keys(n.alias).reduce(function (a, k) { return a + n.alias[k].length; }, 0) + '）｜ ★ 多权威项数=' + n.multi.length +
    (n.multi.length ? ' :: ' + n.multi.map(function (x) { return 'AC-' + x + '(' + n.auth[x].join('/') + ')'; }).join(', ') : ''));
  console.log('[规模·宽口径（信息项）] 候选定义行=' + rowsOf(w) + ' ｜ 多“行”项数=' + w.multi.length + (w.multi.length ? ' :: ' + w.multi.map(function (x) { return 'AC-' + x + '(' + w.auth[x].join('/') + ')'; }).join(', ') : ''));
  const excl = w.s.rows.filter(function (r) { return !r.defTable; });
  console.log('[窄口径排除行（第一格有 AC-ID 但所在表**无「判据」列**；逐条点名·不静默）] ' + (excl.length ? excl.map(function (r) {
    return 'AC-' + r.id + '@行' + r.ln + '{表头首格=' + r.header.split('|')[1].trim() + '，无判据列}';
  }).join(' ') : '(none)'));
  console.log('[G-2 出口] 被提及但**零定义行**的 AC: ' + (n.noRow.length ? n.noRow.map(function (x) { return 'AC-' + x; }).join(',') : '(none)'));
  const scaleZero = n.s.mentioned.length === 0 || rowsOf(n) === 0;
  console.log('[判定] ' + (scaleZero ? '规模=0 ⇒ 响亮失败' : (n.multi.length === 0 ? 'PASS（每个 AC 权威定义行 ≤ 1）' : 'FAIL（多权威 ' + n.multi.length + ' 项）')));
  return scaleZero ? 2 : (n.multi.length ? 3 : 0);
}
if (mode === 'run') { process.exit(report('run', fs.readFileSync(file, 'utf8'))); }
if (mode === 'control') {
  const S = fs.readFileSync(file, 'utf8');
  // ★ 注入点必须在**定义表内部**（否则不进入判定面，对照会假绿）：紧跟在 AC-40 的权威行之后插入
  const j0 = judge(S, true);
  const ln = j0.auth['40'][0];
  const L = S.split('\n');
  L.splice(ln, 0, '| **AC-40** | 合成对照行（不得进入正式载体） | x | y |');
  const inj = L.join('\n');
  const rc = report('control(在定义表内注入 AC-40 重复权威行)', inj);
  const ok = rc === 3 && judge(inj, true).multi.indexOf(40) !== -1;
  console.log('[可失败对照] 注入位置=定义表内（紧跟 AC-40 权威行），注入后 exit=' + rc + '，AC-40 是否被判多权威=' + (judge(inj, true).multi.indexOf(40) !== -1) + ' ⇒ ' + (ok ? '对照成立（判据有判别力）' : '★ 对照失败'));
  process.exit(ok ? 0 : 4);
}
console.error('unknown mode'); process.exit(2);
