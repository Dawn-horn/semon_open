#!/usr/bin/env node
/**
 * run-all-gates.js — ⑦ 门禁统一入口（t8 · 波次 13 续做新队；★ 纯新增，不改任何既有门禁）。
 *
 * 行为（派单 §一 逐字）：
 *   ① 扫描 = `docs/audit/checks-*` 目录下全部 `*.check.js`（口径 = 文件件数，`P-19`）；
 *   ② 逐个运行 = `node <门禁路径>`（★ 不传任何额外参数 ⇒ 各门禁默认行为）；
 *   ③ 汇总 = 每门禁一行「门禁名 ∕ exit ∕ PASS|FAIL ∕ 耗时ms」；
 *      ★ 输出首部报「发现的门禁数 = N ∕ 运行成功 = M ∕ 失败 = K」（A2）；
 *   ④ 总判定 = 全绿 `ALL PASS` ∕ 有红 `SOME FAILED: <点名>`；
 *   ⑤ 退出码 = 全绿 `0` ∕ 有红 `1`（★ 不模仿任何单一门禁的退出码语义）。
 *
 * 实现注记：各门禁的 stdout∕stderr 经 **文件描述符重定向**（普通文件，非命名管道）落仓内
 *   `.w13-gates-preimage/<门禁名>.stdout.txt`（承 `E-18` 读数留仓内；★ 本机沙箱下 `stdio:'pipe'`
 *   有 EPERM 边界，普通文件 fd 不受影响）。运行后逐件打印落盘路径。
 *
 * 用法：node docs/audit/run-all-gates.js
 */
'use strict';
const fs = require('fs');
const path = require('path');
const { spawnSync } = require('child_process');

const ROOT = path.resolve(__dirname, '..', '..');
const AUDIT = path.join(ROOT, 'docs', 'audit');
const OUTDIR = path.join(ROOT, '.dsh', 'work', 'gates-stdout'); // ★ `t27`：输出目录迁至 `.dsh/work`（主理人指示：根目录不留测试文件夹；旧位 `.w13-gates-preimage` 已归档 `.dsh/archive`）
const T0 = Date.now();

// ① 扫描（口径 = `checks-*` 目录下的 *.check.js 文件件数）
const dirs = fs.readdirSync(AUDIT, { withFileTypes: true })
  .filter(d => d.isDirectory() && d.name.startsWith('checks-'))
  .map(d => d.name).sort();
let gates = [];
for (const d of dirs) {
  const full = path.join(AUDIT, d);
  for (const f of fs.readdirSync(full, { withFileTypes: true })) {
    if (f.isFile() && f.name.endsWith('.check.js')) gates.push({ dir: d, name: f.name, rel: 'docs/audit/' + d + '/' + f.name });
  }
}
gates.sort((a, b) => a.rel < b.rel ? -1 : a.rel > b.rel ? 1 : 0);

if (gates.length === 0) {
  console.log('[GATES] 发现的门禁数 = 0（口径 = docs/audit/checks-*/ 下 *.check.js 文件件数）⇒ 判定面为空，响亮失败');
  process.exitCode = 1;
} else {
  fs.mkdirSync(OUTDIR, { recursive: true });
  const results = [];
  for (const g of gates) {
    const outFile = path.join(OUTDIR, g.dir + '__' + g.name + '.stdout.txt');
    const fd = fs.openSync(outFile, 'w');
    const t0 = Date.now();
    let r;
    try { r = spawnSync(process.execPath, [path.join(AUDIT, g.dir, g.name)], { cwd: ROOT, stdio: ['ignore', fd, fd] }); }
    finally { fs.closeSync(fd); }
    const ms = Date.now() - t0;
    const exit = (r && typeof r.status === 'number') ? r.status : -1;
    const err = r && r.error ? '（spawn 错误：' + r.error.code + '）' : '';
    results.push({ ...g, exit, ms, outFile, err });
    console.log('[RUN] ' + g.rel + ' ⇒ exit=' + exit + err + ' ∥ ' + ms + ' ms ∥ 输出 → ' + path.relative(ROOT, outFile));
  }
  const pass = results.filter(r => r.exit === 0);
  const fail = results.filter(r => r.exit !== 0);

  // ③④ 汇总 ＋ 总判定（首部 = A2 覆盖面报告）
  console.log('────────────────────────────────────────────');
  console.log('[GATES] 发现的门禁数 = ' + gates.length + ' ∕ 运行成功 = ' + pass.length + ' ∕ 失败 = ' + fail.length +
    '（口径 = docs/audit/checks-*/ 目录下的 *.check.js 文件数；成功 = exit 0 ∕ 失败 = exit 非 0）');
  for (const r of results) {
    console.log('  ' + r.rel + ' ∕ exit=' + r.exit + ' ∕ ' + (r.exit === 0 ? 'PASS' : 'FAIL') + ' ∕ ' + r.ms + ' ms');
  }
  if (fail.length === 0) {
    console.log('[GATES] ALL PASS（' + gates.length + '/' + gates.length + ' 全绿）∥ 总耗时 ' + (Date.now() - T0) + ' ms');
    process.exitCode = 0;
  } else {
    console.log('[GATES] SOME FAILED: ' + fail.map(r => r.rel + '（exit=' + r.exit + '）').join(' ∶ '));
    process.exitCode = 1;
  }
}
