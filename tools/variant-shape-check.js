#!/usr/bin/env node
/**
 * tools/variant-shape-check.js
 * ─────────────────────────────────────────────────────────────────────────────
 * `消息类型` **变体形态**门禁 —— **成员沙箱可跑**（`node`，不依赖 `cargo` / `rustc`）。
 *
 * 为什么存在（根因级，不是补丁）：
 *   `t278` 与 `t291` 是**同一根因的两次现役实例** —— 在 `src/server/core.rs` 的 `match` 臂里
 *   把 **struct variant**（`消息类型::设置昵称响应` / `消息类型::吊销凭证响应`）当
 *   **元组变体**写 ⇒ `error[E0164]` ⇒ **整仓 `cargo check` 红**，其后全部测试环 `exit 101`。
 *   两次都只能由**主线编译环**抓出（`AGENTS.md §1.4`：需要 `rustc` 的子命令归主线）。
 *   根因不是"手滑"，而是 `消息类型` 的变体形态**异质**（tuple / struct / unit 混存）
 *   而**成员侧没有任何当场可跑的闸**。本脚本就是那道闸（编译器仍拦得住 ⇒ 这是**前置**闸）。
 *
 * 用法（单命令）:
 *   node tools/variant-shape-check.js              # 扫真 `src/**`（默认）
 *   node tools/variant-shape-check.js --root <目录>  # 扫指定根（<目录>/common/types.rs 为枚举源）
 *   node tools/variant-shape-check.js --selftest     # 跑 P-24 四类对照（全部在 %TEMP% 副本上）
 *
 * 退出码语义:
 *   0 = PASS（判定面规模达标 且 0 违规）
 *   1 = FAIL（有形态错用；**逐处点名**：文件 ＋ 行号 ＋ 该变体声明的真实形态）
 *   2 = 不可判（枚举源缺失／枚举体解析不到／花括号不配平／变体行无法判定／**判定面规模收缩**）
 *   ★ **非 0 即停手上报**：任何非 0 都不得当作"通过"往下走。
 *
 * 判定面（`P-23`）:
 *   · 变体来源（唯一）: `src/common/types.rs` 的 `pub enum 消息类型 { … }` **枚举体**内
 *     —— 取法**照抄**仓内既有判据 `判定消息类型体序`（`pub enum 消息类型 {` 起 ＋ 花括号配平），
 *        **不发明第二种取法**（`P-15` 一名一义）。
 *   · 消费侧扫描面（唯一）: `src/**` 下**全部 `.rs`**（递归）。
 *   · 规模**当场打印**并与**预注册值**对照；小于预注册值 ⇒ **退出码 2 并点名**。
 *   · **排除项逐字声明**: `target/**`、`docs/**`、`okf/**`、**`tools/**`（本脚本自身）**
 *     —— ★ **反自指**：判定面**恒为** `--root` 下的 `.rs`，本脚本源码里的任何针串都**不在**判定面内。
 *
 * 未覆盖（`P-24` 附款，逐字登记，**不得**当成已覆盖）:
 *   · **同名 _裸用_**（未带 `消息类型::` 前缀的 `名(` / `名 {`）—— **不在判据内**（**只作信息项**）：
 *     词法上**无法**与同名函数/结构体区分（现场：`fn 吊销凭证(…)` 与 struct variant `吊销凭证 { … }` 同名）
 *     ⇒ 若某模块 `use …::消息类型::*;` 后**裸写**错形态，**本门禁会漏**（`cargo check` 仍会以 `E0164` 拦住）。
 *     每次运行都会**打印裸用计数 ＋ 前 12 处**，供人工复核 —— ★ 它**不影响退出码**。
 *   · **字符串 / 字符 / 原始字符串字面量**内的 `//`、**块注释定界符** 与 `消息类型::X(` / `消息类型::X {`
 *     形态 —— 本脚本的注释剥离是**纯词法**的，**不解析字面量** ⇒ 字面量里的 `//` 会被当注释
 *     （可能漏掉同一行后面的真违规），字面量里的 `消息类型::X(` 会被当**真站点**（可能假红）。
 *   · **块注释可嵌套**已按 Rust 语义处理（深度计数）；**行注释**到行尾。
 *   · 变体声明**跨多行**（一行一变的形态约定被打破）⇒ **响亮失败（退出码 2）**，不静默放行。
 */

'use strict';

const fs = require('fs');
const path = require('path');
const os = require('os');

// ── 常量（预注册：在看到本轮读数**之前**定，`P-16`）──────────────────────────
const 枚举头 = 'pub enum 消息类型 {';
// ★ 用**行首锚定**找枚举头（而不是裸 `indexOf`）：`types.rs` 的**测试段**里存在
//   把该头当作**字符串字面量**写下的先例（`t276` 判据内的 `const 头: &str = "…"`），
//    裸 `indexOf` 在"真头被改名"时会命中那个字面量 ⇒ 报出误导性的不可判原因。
const 枚举头正则 = /^[ \t]*pub enum 消息类型[ \t]*\{/m;
const 预注册_最少变体数 = 60; // 已知现役 64（登记清单 63 ＋ 末尾 1，`t290` 收工态）；留 ≈6% 余量
const 预注册_最少文件数 = 70; // 已知现役 `src/**` 的 `.rs` = 78（`AGENTS.md §1.16` 口径）；留 ≈10% 余量
const 仓库根 = path.join(__dirname, '..');
const 默认根源 = path.join(仓库根, 'src');

// 针：`消息类型::<变体名>` 紧跟 `(` 或 `{`（中间允许空白）
const 形态针 = /消息类型::([^\s(;{},.:!]+)\s*([({])/g;

// 针：同名**裸用**（未带 `消息类型::` 前缀）—— ★ **只作信息项，不进判据、不进退出码**
function 裸用针(名) {
  const 逃 = 名.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  return new RegExp('(^|[^:\\w])' + 逃 + '\\s*[({]');
}

// ── 词法：注释剥离（位置保持；未覆盖字面量，见文件头）─────────────────────────
function 去注释(源) {
  const 出 = 源.split('');
  let i = 0;
  const n = 源.length;
  let 块深 = 0;
  let 行注 = false;
  while (i < n) {
    const c = 源[i];
    const d = i + 1 < n ? 源[i + 1] : '';
    if (行注) {
      if (c === '\n') 行注 = false;
      else 出[i] = ' ';
      i += 1;
      continue;
    }
    if (块深 > 0) {
      if (c === '/' && d === '*') {
        出[i] = ' ';
        出[i + 1] = ' ';
        块深 += 1;
        i += 2;
        continue;
      }
      if (c === '*' && d === '/') {
        出[i] = ' ';
        出[i + 1] = ' ';
        块深 -= 1;
        i += 2;
        continue;
      }
      if (c !== '\n') 出[i] = ' ';
      i += 1;
      continue;
    }
    if (c === '/' && d === '/') {
      行注 = true;
      出[i] = ' ';
      i += 1;
      continue;
    }
    if (c === '/' && d === '*') {
      块深 = 1;
      出[i] = ' ';
      出[i + 1] = ' ';
      i += 2;
      continue;
    }
    i += 1;
  }
  return 出.join('');
}

// ── 枚举体区间（配对定界符，**不用长度窗口**；取法照抄仓内 `消息类型体区间`）───
function 取枚举体区间(净源) {
  const 配 = 枚举头正则.exec(净源);
  if (配 === null) return null;
  const 体起 = 配.index + 配[0].length;
  let 深 = 1; // 头部那个 `{` 已计入
  for (let i = 体起; i < 净源.length; i += 1) {
    const c = 净源[i];
    if (c === '{') 深 += 1;
    else if (c === '}') {
      深 -= 1;
      if (深 === 0) return { 起: 体起, 止: i };
    }
  }
  return null;
}

// ── 变体解析：名 ＋ 声明形态（struct / tuple / unit）────────────────────────
function 解析变体(体文本) {
  const 变体 = [];
  const 行表 = 体文本.split('\n');
  for (let k = 0; k < 行表.length; k += 1) {
    let 行 = 行表[k].trim();
    if (行 === '' || 行.startsWith('//') || 行.startsWith('#[')) continue;
    const 注 = 行.indexOf('//');
    if (注 >= 0) 行 = 行.slice(0, 注).trimEnd();
    if (行 === '') continue;
    if (!行.endsWith(',')) {
      return { 错误: `枚举体内第 ${k + 1} 行不是「单行变体声明」（无行尾逗号）⇒ 判定面不可判：${行}` };
    }
    const 体 = 行.slice(0, -1).trim();
    const 圆 = 体.indexOf('(');
    const 花 = 体.indexOf('{');
    const 尖 = 体.indexOf('<');
    let 形态 = '';
    let 名 = '';
    if (圆 >= 0 && (花 < 0 || 圆 < 花) && (尖 < 0 || 圆 < 尖)) {
      形态 = 'tuple';
      名 = 体.slice(0, 圆).trim();
    } else if (花 >= 0 && (圆 < 0 || 花 < 圆) && (尖 < 0 || 花 < 尖)) {
      形态 = 'struct';
      名 = 体.slice(0, 花).trim();
    } else if (圆 < 0 && 花 < 0 && 尖 < 0) {
      形态 = 'unit';
      名 = 体.trim();
    } else {
      return { 错误: `枚举体内第 ${k + 1} 行无法判定形态：${体}` };
    }
    if (名 === '' || /[\s(){}<>]/.test(名)) {
      return { 错误: `枚举体内第 ${k + 1} 行变体名不合法：${体}` };
    }
    变体.push({ 名, 形态, 原文: 行 });
  }
  return { 变体 };
}

function 列举rs文件(根) {
  const 出 = [];
  const 走 = (d) => {
    for (const e of fs.readdirSync(d, { withFileTypes: true })) {
      const p = path.join(d, e.name);
      if (e.isDirectory()) 走(p);
      else if (e.name.endsWith('.rs')) 出.push(p);
    }
  };
  if (!fs.existsSync(根)) return { 错误: `扫描根不存在：${根}` };
  const st = fs.statSync(根);
  if (!st.isDirectory()) return { 错误: `扫描根不是目录：${根}` };
  走(根);
  出.sort();
  return { 文件: 出 };
}

// ── 判据本体（纯函数式：读盘 ＋ 返回报告；**不落盘、不 spawn 子进程**）───────
function 检查(根) {
  const 报告 = {
    根,
    变体: [],
    形态计数: { struct: 0, tuple: 0, unit: 0 },
    文件: [],
    扫描行数: 0,
    违规: [],
    裸用: [],
    不可判: [],
  };
  const 枚举文件 = path.join(根, 'common', 'types.rs');
  if (!fs.existsSync(枚举文件)) {
    报告.不可判.push(`枚举源不存在或不可读：${枚举文件}（判定面取不到 ⇒ 响亮失败）`);
    return 报告;
  }
  let 源;
  try {
    源 = fs.readFileSync(枚举文件, 'utf8');
  } catch (e) {
    报告.不可判.push(`读不到枚举源 ${枚举文件}：${e.message}`);
    return 报告;
  }
  const 净源 = 去注释(源);
  const 区间 = 取枚举体区间(净源);
  if (区间 === null) {
    报告.不可判.push('找不到 `pub enum 消息类型 {` 或花括号不配平 ⇒ 判定面不可判（响亮失败）');
    return 报告;
  }
  const 解析 = 解析变体(源.slice(区间.起, 区间.止));
  if (解析.错误) {
    报告.不可判.push(解析.错误);
    return 报告;
  }
  报告.变体 = 解析.变体;
  for (const v of 报告.变体) 报告.形态计数[v.形态] += 1;

  const 列举 = 列举rs文件(根);
  if (列举.错误) {
    报告.不可判.push(列举.错误);
    return 报告;
  }
  报告.文件 = 列举.文件;
  const 形态表 = new Map(报告.变体.map((v) => [v.名, v.形态]));

  for (const 文件 of 报告.文件) {
    let 文本;
    try {
      文本 = fs.readFileSync(文件, 'utf8');
    } catch (e) {
      报告.不可判.push(`读不到 ${文件}：${e.message}`);
      continue;
    }
    const 行表 = 去注释(文本).split('\n');
    报告.扫描行数 += 行表.length;
    const 相对 = path.relative(根, 文件).split(path.sep).join('/');
    for (let i = 0; i < 行表.length; i += 1) {
      const 行 = 行表[i];
      if (行.indexOf('消息类型::') >= 0) {
        形态针.lastIndex = 0;
        let m = 形态针.exec(行);
        while (m !== null) {
          const 名 = m[1];
          const 用到 = m[2] === '(' ? 'tuple' : 'struct';
          const 声明 = 形态表.has(名) ? 形态表.get(名) : null;
          if (声明 === null || 声明 !== 用到) {
            报告.违规.push({
              文件: 相对,
              行: i + 1,
              变体名: 名,
              用到形态: 用到,
              声明形态: 声明 === null ? '未在 `消息类型` 枚举中声明' : 声明,
              原文: 行.trim().slice(0, 200),
            });
          }
          m = 形态针.exec(行);
        }
      }
      // ── 同名**裸用**：**信息项**（不判红、不进退出码；词法上无法与同名函数/结构体区分）──
      for (const v of 报告.变体) {
        if (行.indexOf(v.名) < 0) continue;
        if (裸用针(v.名).test(行)) {
          报告.裸用.push({ 文件: 相对, 行: i + 1, 变体名: v.名, 声明形态: v.形态, 原文: 行.trim().slice(0, 160) });
        }
      }
    }
  }
  return 报告;
}

function 规模问题(报告) {
  const 问题 = [];
  if (报告.不可判.length > 0) 问题.push(...报告.不可判);
  if (报告.变体.length < 预注册_最少变体数) {
    问题.push(
      `判定面收缩：解析到变体 ${报告.变体.length} 个 < 预注册 ${预注册_最少变体数} 个（点名：枚举体解析可能被截断）`
    );
  }
  if (报告.文件.length < 预注册_最少文件数) {
    问题.push(
      `判定面收缩：扫描到 .rs 文件 ${报告.文件.length} 个 < 预注册 ${预注册_最少文件数} 个（点名：扫描根疑似错误或被排除项误伤）`
    );
  }
  return 问题;
}

function 打印报告(报告, 标题) {
  console.log(`=== ${标题} ===`);
  console.log(`[根] ${报告.根}`);
  console.log(
    `[判定面] 枚举变体 ${报告.变体.length} 个（预注册 ≥${预注册_最少变体数}）｜扫描 .rs 文件 ${报告.文件.length} 个（预注册 ≥${预注册_最少文件数}）｜扫描行 ${报告.扫描行数}`
  );
  console.log(
    `[判定分解] 变体 ${报告.变体.length} = struct ${报告.形态计数.struct} + tuple ${报告.形态计数.tuple} + unit ${报告.形态计数.unit} ｜ 违规 ${报告.违规.length} 处 ｜ 不可判 ${报告.不可判.length} 条 ｜ 裸用(信息项) ${报告.裸用.length} 处`
  );
  console.log(
    '[未覆盖] 字符串/字符/原始字符串字面量内的 `//`、`/* */` 与 `消息类型::X(` / `消息类型::X {` 形态不计入（`P-24` 附款显式登记）'
  );
  console.log(
    `[未覆盖·信息项] 同名裸用（未带 消息类型:: 前缀的 名( / 名 { ）共 ${报告.裸用.length} 处 ⇒ 不判红、不进退出码（词法上无法与同名函数/结构体区分；现场：fn 吊销凭证(…) 与 struct variant 吊销凭证 { … } 同名）`
  );
  for (const b of 报告.裸用.slice(0, 12)) {
    console.log(`  [信息] ${b.文件}:${b.行} 变体=${b.变体名} 声明=${b.声明形态}｜${b.原文}`);
  }
  if (报告.裸用.length > 12) {
    console.log(`  [信息] …另有 ${报告.裸用.length - 12} 处（仅列前 12）`);
  }
  console.log(
    '[反自指] 判定面恒为 ' +
      报告.根 +
      ' 下的 .rs；本脚本自身（tools/**）不在判定面内（target/**／docs/**／okf/** 亦排除）'
  );
  for (const 条 of 报告.不可判) console.log(`  [不可判] ${条}`);
  for (const v of 报告.违规) {
    console.log(
      `  [违规] ${v.文件}:${v.行} 变体=${v.变体名} 用到形态=${v.用到形态} 声明形态=${v.声明形态}`
    );
    console.log(`         原文: ${v.原文}`);
  }
  return 报告;
}

function 退出码(报告) {
  const 不可判 = [];
  for (const 条 of 报告.不可判) 不可判.push(条);
  if (报告.变体.length < 预注册_最少变体数 || 报告.文件.length < 预注册_最少文件数) return 2;
  if (不可判.length > 0) return 2;
  if (报告.违规.length > 0) return 1;
  return 0;
}

// ── P-24 四类对照（**全部在 %TEMP% 副本上进行；真 `src/**` 一字节不动**）─────
function 副本(源, 目标) {
  fs.cpSync(源, 目标, { recursive: true });
}

function 注入(文件, 锚, 注入文本) {
  const t = fs.readFileSync(文件, 'utf8');
  const i = t.indexOf(锚);
  if (i < 0) throw new Error(`注入锚不存在：${锚.slice(0, 40)}`);
  const 前缀 = t.slice(0, i);
  const 新 = 前缀 + 注入文本 + '\n' + t.slice(i);
  fs.writeFileSync(文件, 新, 'utf8');
  const 起始行 = 前缀.split('\n').length; // 注入块第 1 行（1-based）
  const 行表 = 注入文本.split('\n');
  return {
    起始行,
    // ★ 期望行必须**按注入文本里那一刻的真实行**算（`注入块首行` 往往是注释行，
    //   而注释在扫描前会被剥离 ⇒ 直接拿 `起始行` 断言会**差一行**，那是判据的错、不是门禁的错）
    期望行(子串) {
      const k = 行表.findIndex((l) => l.indexOf(子串) >= 0);
      if (k < 0) throw new Error(`注入文本里找不到子串：${子串}`);
      return 起始行 + k;
    },
  };
}

// 第一个 `消息类型::` 出现处的行号（用于断言"点名到那一处"）
function 首站点行号(报告, 变体名) {
  const 命 = 报告.违规.filter((v) => v.变体名 === 变体名);
  return 命.length > 0 ? 命[0].行 : -1;
}

function 自检() {
  const 基 = fs.mkdtempSync(path.join(os.tmpdir(), 'variant-shape-base-'));
  const 工 = fs.mkdtempSync(path.join(os.tmpdir(), 'variant-shape-arm-'));
  副本(默认根源, path.join(基, 'src'));
  const 臂 = [];
  const 记录 = (名, 期望码, 实得码, 断言, 细节) => {
    臂.push({ 名, 期望码, 实得码, 通过: 实得码 === 期望码 && 断言, 细节 });
  };

  // 臂 0：基线（真 src 的逐字副本，未注入）
  {
    const 根 = path.join(基, 'src');
    const r = 打印报告(检查(根), '臂0 基线（真 src 副本，未注入）⇒ 期望 0 违规');
    记录('臂0 基线', 0, 退出码(r), r.违规.length === 0, `违规 ${r.违规.length}｜变体 ${r.变体.length}｜文件 ${r.文件.length}`);
  }

  // 臂 1／2：正对照 ≥2 臂（合法的 tuple 用法、合法的 struct 用法各一）
  {
    const 根 = path.join(工, '正对照');
    副本(基, 根);
    const f = path.join(根, 'src', 'server', 'core.rs');
    注入(
      f,
      'const 会话令牌有效期秒',
      '// [正对照] 合法 tuple 用法 ＋ 合法 struct 用法（期望**不红**）\nfn _正对照合法用法() {\n    let _a = 消息类型::错误("x".to_string());\n    let _b = 消息类型::设置昵称响应 { 成功: true, 消息: String::new(), 昵称: String::new() };\n}'
    );
    const r = 打印报告(检查(path.join(根, 'src')), '臂1+2 正对照（合法 tuple ＋ 合法 struct）⇒ 期望 0 违规');
    记录('臂1+2 正对照', 0, 退出码(r), r.违规.length === 0, `违规 ${r.违规.length}`);
  }

  // 臂 3：可失败对照 —— 合成一处形态错用（把 struct 变体 `设置携行队伍响应` 当元组用）
  {
    const 根 = path.join(工, '可失败合成');
    副本(基, 根);
    const f = path.join(根, 'src', 'server', 'core.rs');
    const 注 = 注入(f, 'const 会话令牌有效期秒', '// [可失败对照] 合成形态错用\nfn _合成错用() { let _ = 消息类型::设置携行队伍响应(true); }');
    const 行 = 注.期望行('消息类型::设置携行队伍响应(true)');
    const r = 打印报告(检查(path.join(根, 'src')), '臂3 可失败对照（合成错用）⇒ 期望红且点名');
    const v = r.违规.filter((x) => x.变体名 === '设置携行队伍响应');
    记录(
      '臂3 可失败（合成）',
      1,
      退出码(r),
      v.length === 1 && v[0].声明形态 === 'struct' && v[0].用到形态 === 'tuple' && v[0].行 === 行,
      `命中 ${v.length} 处｜行=${v.length ? v[0].行 : -1}（注入于 ${行}）｜声明形态=${v.length ? v[0].声明形态 : '-'}`
    );
  }

  // 臂 4：回放 t278（`设置昵称响应` 曾被当元组变体；★ 原始逐字行**未留存** ⇒ **重建**等价形态）
  {
    const 根 = path.join(工, '回放t278');
    副本(基, 根);
    const f = path.join(根, 'src', 'server', 'core.rs');
    const 注 = 注入(
      f,
      'const 会话令牌有效期秒',
      '// [回放 t278 · **重建**形态（原逐字行未留存，见 05 §7.74① 只记 E0164 ＋ core.rs:3888）]\nfn _回放t278() -> bool {\n    let 帧 = 消息类型::设置昵称响应(true);\n    match 帧 { 消息类型::设置昵称响应(resp) => resp, _ => false }\n}'
    );
    const 行 = 注.期望行('消息类型::设置昵称响应(true)');
    const r = 打印报告(检查(path.join(根, 'src')), '臂4 回放 t278（`设置昵称响应` 当元组变体）⇒ 期望红且点名');
    const v = r.违规.filter((x) => x.变体名 === '设置昵称响应');
    记录(
      '臂4 回放 t278',
      1,
      退出码(r),
      v.length === 2 && v.every((x) => x.声明形态 === 'struct' && x.用到形态 === 'tuple') && v[0].行 === 行,
      `命中 ${v.length} 处（同一函数内两处形态错用）｜首处行=${v.length ? v[0].行 : -1}｜声明形态=${v.length ? v[0].声明形态 : '-'}`
    );
  }

  // 臂 5：回放 t291（逐字保存的两行）
  {
    const 根 = path.join(工, '回放t291');
    副本(基, 根);
    const f = path.join(根, 'src', 'server', 'core.rs');
    const 逐字 = '            消息类型::吊销凭证响应(resp) => resp,';
    const 注 = 注入(
      f,
      'const 会话令牌有效期秒',
      `// [回放 t291 · **逐字**保存的当时两行]\nfn _回放t291(次: 消息类型) -> 消息类型 {\n        let 首帧 = match 次 {\n${逐字}\n            其它 => 其它,\n        };\n        let 次帧 = match 首帧 {\n${逐字}\n            其它 => 其它,\n        };\n        次帧\n}`
    );
    const 行 = 注.期望行(逐字);
    const r = 打印报告(检查(path.join(根, 'src')), '臂5 回放 t291（`吊销凭证响应` 逐字两行）⇒ 期望红且点名两处');
    const v = r.违规.filter((x) => x.变体名 === '吊销凭证响应');
    记录(
      '臂5 回放 t291',
      1,
      退出码(r),
      v.length === 2 && v.every((x) => x.声明形态 === 'struct' && x.用到形态 === 'tuple') && v[0].行 === 行,
      `命中 ${v.length} 处｜首处行=${v.length ? v[0].行 : -1}｜声明形态=${v.length ? v[0].声明形态 : '-'}`
    );
  }

  // 臂 6：不可判 A —— 枚举源缺失
  {
    const 根 = path.join(工, '不可判-缺枚举源');
    副本(基, 根);
    fs.rmSync(path.join(根, 'src', 'common', 'types.rs'));
    const r = 打印报告(检查(path.join(根, 'src')), '臂6 不可判 A（枚举源缺失）⇒ 期望退出码 2');
    记录('臂6 不可判（缺枚举源）', 2, 退出码(r), r.不可判.length > 0, r.不可判.join(' ｜ '));
  }

  // 臂 7：不可判 B —— 删掉枚举头
  {
    const 根 = path.join(工, '不可判-无枚举头');
    副本(基, 根);
    const f = path.join(根, 'src', 'common', 'types.rs');
    fs.writeFileSync(f, fs.readFileSync(f, 'utf8').replace(枚举头, 'pub enum 消息类型X {'), 'utf8');
    const r = 打印报告(检查(path.join(根, 'src')), '臂7 不可判 B（无枚举头）⇒ 期望退出码 2');
    记录('臂7 不可判（无枚举头）', 2, 退出码(r), r.不可判.length > 0, r.不可判.join(' ｜ '));
  }

  // 臂 8：不可判 C —— 花括号不配平
  {
    const 根 = path.join(工, '不可判-括号不配平');
    副本(基, 根);
    const f = path.join(根, 'src', 'common', 'types.rs');
    fs.writeFileSync(f, fs.readFileSync(f, 'utf8').replace(枚举头, 枚举头 + '\n    {'), 'utf8');
    const r = 打印报告(检查(path.join(根, 'src')), '臂8 不可判 C（花括号不配平）⇒ 期望退出码 2');
    记录('臂8 不可判（括号不配平）', 2, 退出码(r), r.不可判.length > 0, r.不可判.join(' ｜ '));
  }

  // 臂 9：规模收缩（P-23 门真的会红）—— 3 变体最小树
  {
    const 根 = path.join(工, '规模收缩');
    fs.mkdirSync(path.join(根, 'src', 'common'), { recursive: true });
    fs.writeFileSync(
      path.join(根, 'src', 'common', 'types.rs'),
      'pub enum 消息类型 {\n    a(u32),\n    b { x: u32 },\n    c,\n}\n',
      'utf8'
    );
    const r = 打印报告(检查(path.join(根, 'src')), '臂9 规模收缩（3 变体 / 1 文件）⇒ 期望退出码 2 并点名');
    记录(
      '臂9 规模收缩',
      2,
      退出码(r),
      规模问题(r).length >= 2 && 规模问题(r).some((s) => s.indexOf('判定面收缩') >= 0),
      规模问题(r).join(' ｜ ')
    );
  }

  // 臂 10：反自指 —— `--root tools` ⇒ 不具备枚举源 ⇒ 响亮失败（证明 tools/** 永不在判定面内）
  {
    const 根 = path.join(仓库根, 'tools');
    const r = 打印报告(检查(根), '臂10 反自指（根=tools/，本脚本自身所在）⇒ 期望退出码 2');
    记录('臂10 反自指（根=tools）', 2, 退出码(r), r.不可判.length > 0, r.不可判.join(' ｜ '));
  }

  console.log('');
  console.log('=== 自检汇总（P-24：可失败对照 ＋ 正对照 ≥2 臂 ＋ 不可判出口 ＋ 反自指）===');
  let 全过 = true;
  for (const a of 臂) {
    if (!a.通过) 全过 = false;
    console.log(`${a.通过 ? 'PASS' : 'FAIL'}  ${a.名}  期望退出码=${a.期望码} 实得=${a.实得码}  ${a.细节}`);
  }
  const 通过数 = 臂.filter((a) => a.通过).length;
  console.log(`判定分解: PASS ${通过数} + FAIL ${臂.length - 通过数} = 臂数 ${臂.length}`);
  if (全过) {
    fs.rmSync(基, { recursive: true, force: true });
    fs.rmSync(工, { recursive: true, force: true });
    console.log(`[清理] 已删除临时副本：${基} ｜ ${工}`);
  } else {
    console.log(`[保留] 自检未全过 ⇒ 副本**保留**供复核：${基} ｜ ${工}`);
  }
  return 全过 ? 0 : 1;
}

// ── 入口 ──────────────────────────────────────────────────────────────────
function main() {
  const 参数 = process.argv.slice(2);
  if (参数.indexOf('--selftest') >= 0) {
    return 自检();
  }
  let 根 = 默认根源;
  const ri = 参数.indexOf('--root');
  if (ri >= 0) {
    if (!参数[ri + 1]) {
      console.log('[不可判] `--root` 缺少目录参数');
      return 2;
    }
    根 = path.resolve(参数[ri + 1]);
  }
  const 报告 = 打印报告(检查(根), '消息类型 变体形态门禁');
  const 码 = 退出码(报告);
  console.log(
    码 === 0
      ? '[结果] PASS —— 0 违规（形态用对；判定面规模达标）'
      : 码 === 1
        ? `[结果] FAIL —— ${报告.违规.length} 处形态错用 ⇒ ★ 停手上报（不要提交、不要指望编译环替你抓）`
        : '[结果] 不可判/判定面收缩 ⇒ ★ 响亮失败（不得当作通过）'
  );
  console.log(
    `[退出码] ${码}｜本门禁为**源码级**前置闸，不替代 cargo check（E0164 的终判仍在编译环）`
  );
  console.log(`[读数时刻] ${new Date().toISOString()}`);
  return 码;
}

process.exitCode = main();
