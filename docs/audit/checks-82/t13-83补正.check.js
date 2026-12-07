'use strict';
// t13-83补正.check.js —— `docs/audit/83-安全面收口独立验证.md` 的 `§12 时效补正` 断言式检查件
// 用法:
//   node docs/audit/checks-82/t13-83补正.check.js              # 现役态 ⇒ 期望 exit 0
//   node docs/audit/checks-82/t13-83补正.check.js --control    # 改前态（前像）⇒ 断言层必红并点名「§12 缺失」；进程 exit 0 = 该红如期发生
// 口径（逐字写死，任何人可据以重写）:
//   · 目标（现役）= docs/audit/83-安全面收口独立验证.md
//   · 前像   = .dsh/preimage/.t13-preimage/semon-wave4-安全与债清账/83-安全面收口独立验证.md-开工副本.md
//   · 「前缀」= 目标文件里**第一处** `## §12 时效补正` 行首之前的全部字节（须逐字节 == 前像）
//   · 「§6 原词」= 现役 §6 分栏的 `不算 \`pass\`` 计数（改前 = 5）与 `verdict = pass` 在文
//   · 「禁引」= 环 2 墙钟字面 `5.27s`（captain 已自报该格为未测之数）出现次数必须为 0
const fs = require('fs');
const crypto = require('crypto');
const CTRL = process.argv.includes('--control');
const PRE = '.dsh/preimage/.t13-preimage/semon-wave4-安全与债清账/83-安全面收口独立验证.md-开工副本.md';
const CUR = 'docs/audit/83-安全面收口独立验证.md';
const TARGET = CTRL ? PRE : CUR;
const 真值SHA = '35BAFA8875CD5D0AEEBC1F515EE244E0162EBCBFD70AEA9B53184C9D36CB0F7A';
const 契约字面 = '35BAFA8875CD5D0AEBC1F515EE244E0162EBCBFD70AEA9B53184C9D36CB0F7A'; // ★ 契约原文（len=63）
const 前缀期望字节 = 28049;
const H = '## §12 时效补正';

function sha(b) { return crypto.createHash('sha256').update(b).digest('hex').toUpperCase(); }
function 缺(p) { if (!fs.existsSync(p)) { console.log('[响亮失败] 文件不存在: ' + p); process.exit(2); } }
缺(TARGET); 缺(PRE);
const buf = fs.readFileSync(TARGET);
const 前像buf = fs.readFileSync(PRE);
const s = buf.toString('utf8');

// ── 前缀切分（第一处 `## §12 时效补正` 行首之前）────────────────────────────
const 位 = s.indexOf(H);
const 前缀 = 位 >= 0 ? Buffer.from(s.slice(0, 位), 'utf8') : null;

const 项 = [];
const 加 = (名, 过, 说明) => 项.push({ 名, 过, 说明 });

// ① §12 节在位
加('§12 节在位', 位 >= 0, 位 >= 0 ? `标题行首偏移 = ${Buffer.from(s.slice(0, 位), 'utf8').length} B` : '★ §12 缺失（`## §12 时效补正` 未找到）');
// ② / ③ 前缀字节 ＋ 前缀 SHA256（只加不改）
加('前缀字节 = 28049', 前缀 !== null && 前缀.length === 前缀期望字节, `实得 ${前缀 === null ? '(无 §12)' : 前缀.length}`);
加('前缀 SHA256 == 真值', 前缀 !== null && sha(前缀) === 真值SHA, `实得 ${前缀 === null ? '(无 §12)' : sha(前缀)}`);
// ④ 行级 diff：仅前像 = 0（多重集口径）
{ const 拆 = (x) => x.toString('utf8').split(/\r?\n/); const 计 = (a) => { const m = new Map(); for (const l of a) m.set(l, (m.get(l) || 0) + 1); return m; };
  const pm = 计(拆(前像buf)), cm = 计(拆(buf)); let 仅前像 = 0;
  for (const [l, n] of pm) 仅前像 += Math.max(0, n - (cm.get(l) || 0));
  加('仅前像行数 = 0', 仅前像 === 0, `实得 ${仅前像}`); }
// ⑤ (a) 对象锚解析
{ const 需 = ['AD1123ED15E51AE6F5078103C503D4E534835D3FB11224E0B3F7A3D0F1A240F0', '73069', '当时值', '3A3810DC3C01C82860C85664B972753AD44F0E83AB37FA379DB0C4C6CBA1CC00', '78763', '三读'];
  const 缺项 = 需.filter((t) => !s.includes(t));
  加('(a) 对象锚解析', 位 >= 0 && 缺项.length === 0, 缺项.length ? '缺: ' + JSON.stringify(缺项) : '逐字在位（含 T0/T1/T2 三读句）'); }
// ⑥ (b) 环 4 引用（等级原词 + 逐字 test result + 5 次单测 + 升格禁语）
{ const 需 = ['`captain` 环', 'EXIT=0', 'running 530 tests', 'test result: ok. 530 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 5.48s', 'f2_'];
  const 缺项 = 需.filter((t) => !s.includes(t));
  const 升格禁语 = /不把\s*`?§6`?\s*的[^\n]{0,20}不可判出口[^\n]{0,20}升格为\s*`?pass`?/.test(s);
  加('(b) 环 4 引用', 位 >= 0 && 缺项.length === 0 && 升格禁语, (缺项.length ? '缺: ' + JSON.stringify(缺项) + '；' : '') + (升格禁语 ? '升格禁语在位' : '★ 缺「不把 §6 不可判出口升格为 pass」')); }
// ⑦ (c) §10 坐标跨两锚同值 ＋ 标为信息项
{ const 需 = ['11271', '12386', '2 @ 12293', '11199', '12292'];
  const 缺项 = 需.filter((t) => !s.includes(t));
  const 信息项 = /信息项/.test(s);
  加('(c) §10 坐标＋信息项', 位 >= 0 && 缺项.length === 0 && 信息项, (缺项.length ? '缺: ' + JSON.stringify(缺项) + '；' : '') + (信息项 ? '「信息项」在位' : '★ 缺「信息项」')); }
// ⑧ §6 / verdict 原词未被改
{ const n = (s.match(/不算 `pass`/g) || []).length; const v = s.includes('verdict = pass');
  加('§6 / verdict 原词在文', n >= 5 && v, `不算 \`pass\` 计数 = ${n}（下界 5）｜verdict = pass 在位 = ${v}`); }
// ⑨ 禁引：环 2 墙钟字面
{ const n = (s.match(/5\.27s/g) || []).length; 加('禁引 5.27s = 0', n === 0, `实得 ${n}`); }

// ── 契约字面 len 自检（★ 信息项：不作判据）────────────────────────────────
const 字面len信息 = `契约 acceptance 原文的 SHA 字面 len = ${契约字面.length}（真值 len = ${真值SHA.length}）⇒ ${契约字面.length === 64 ? '正常' : '★ 契约缺陷：该字面非 len=64（缺 1 位），不可作判据；本件一律以工具真值为准'}`;

// ── 报账 ────────────────────────────────────────────────────────────────
console.log(`[t13] 模式 = ${CTRL ? '--control（改前态：前像）' : '现役态'}｜目标 = ${TARGET}`);
console.log(`[t13] ${字面len信息}`);
项.forEach((x, i) => console.log(`  [${x.过 ? 'PASS' : (CTRL ? '如期红' : 'FAIL')}] ${i + 1}. ${x.名} —— ${x.说明}`));
const 红 = 项.filter((x) => !x.过).length;
console.log(`[t13] 【判定分解】PASS = ${项.length - 红} ｜ FAIL = ${红} ｜ 不可判 = 0 ｜ 判定面规模（预注册）= ${项.length}`);

if (CTRL) {
    const 名句 = 项[0].说明.includes('§12 缺失');
    const 方向 = 红 >= 3 && 名句;
    console.log(`[t13] --control 方向自检：红项 = ${红}/9（含 §12 缺失 = ${名句}）｜★ 改前态下第 2／3／4 项**恒真**（前缀 = 整文件、diff = 自比）⇒ 不构成判别力，如实登记`);
    if (!方向) { console.log('★ 响亮失败：控制臂未如期变红（本件可能恒真、无判别力）'); process.exit(4); }
    console.log('--control ✅ 判据可失败且方向正确（改前必红、改后必绿）');
    process.exit(0);
}
if (红 > 0) { console.log('★ 响亮失败：现役态存在 FAIL 项（逐项见上）'); process.exit(4); }
console.log('✅ 全绿：9/9 项在位（§12 只加不改 ＋ 三项逐字 ＋ 原词未动 ＋ 禁引成立）');
process.exit(0);
