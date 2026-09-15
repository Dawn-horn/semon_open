#!/usr/bin/env node
'use strict';
/* ============================================================================
   t198 · WRSK 数据面导出（S0.2 ＋ S0.5 ＋ S0.6）
   ----------------------------------------------------------------------------
   实读 `wrsk/js/data.js` ＋ `wrsk/js/space.js` ⇒ 生成**自包含** Rust 数据：
     · src/world_assets/data_generated.rs      （17 项顶层声明中的常量表）
     · src/world_assets/station_generated.rs   （空间站 81 零件 ＋ 5 条车削剖面）

   纪律（派单 §五）：
     · **实读生成、不得手抄**（P-21）：一切数值/字符串都来自本脚本对 `wrsk/js/**` 的实读。
     · **零新依赖**：只用 node 内置 `fs`/`path`/`crypto`；生成的 Rust 只依赖 `std`。
     · **不自证**（M-18）：本脚本**不**声称"Rust 能编译" —— 语法由 `rustfmt` 兜底、类型由主线 `cargo` 兜底。
     · 计数一律写**口径**（条目数 / 出现次数 / 命中行数），P-19。
     · `--check`：只读，比较"重新生成的字节"与"盘上文件"，一致 ⇒ exit 0，不一致 ⇒ exit 1（P-23 风格响亮失败）。

   用法：
     node tools/wrsk-export/gen_world_assets.js            # 生成（写 2 个 .rs）＋ 打印对照报告
     node tools/wrsk-export/gen_world_assets.js --check    # 只读：脚本输出 == 落盘文件？
   ============================================================================ */

const fs = require('fs');
const path = require('path');
const crypto = require('crypto');

const 仓库根 = path.resolve(__dirname, '..', '..');
const JS目录 = path.join(仓库根, 'wrsk', 'js');
const 输出目录 = path.join(仓库根, 'src', 'world_assets');
const 文件数据 = path.join(输出目录, 'data_generated.rs');
const 文件站点 = path.join(输出目录, 'station_generated.rs');
const 模式检查 = process.argv.includes('--check');
const 读数时刻 = new Date().toISOString();

const sha256 = buf => crypto.createHash('sha256').update(buf).digest('hex').toUpperCase();
const 读文件 = p => fs.readFileSync(p, 'utf8');
const 出现次数 = (文本, re) => (文本.match(re) || []).length;

/* ---------------------------------------------------------------- 词法视图
   口径写死：模板串（反引号）**按整串屏蔽**；本仓这两个源文件的模板串里无未配对花括号。
   ------------------------------------------------------------------ */
function 词法视图(文本) {
  const n = 文本.length;
  const 深 = new Int32Array(n + 1);
  const 屏蔽 = new Uint8Array(n);
  const 类 = new Uint8Array(n);            // 1 = 字符串体，2 = 注释体
  let d = 0, i = 0;
  while (i < n) {
    const c = 文本[i], c2 = 文本[i + 1];
    if (c === '/' && c2 === '/') { let j = i; while (j < n && 文本[j] !== '\n') { 屏蔽[j] = 1; 类[j] = 2; j++; } i = j; continue; }
    if (c === '/' && c2 === '*') { let j = i; while (j < n && !(文本[j] === '*' && 文本[j + 1] === '/')) { 屏蔽[j] = 1; 类[j] = 2; j++; } 屏蔽[j] = 1; 类[j] = 2; if (j + 1 < n) { 屏蔽[j + 1] = 1; 类[j + 1] = 2; } i = j + 2; continue; }
    if (c === "'" || c === '"' || c === '`') {
      const q = c; let j = i + 1; 屏蔽[i] = 1; 类[i] = 1;
      while (j < n) {
        if (文本[j] === '\\') { 屏蔽[j] = 1; 类[j] = 1; if (j + 1 < n) { 屏蔽[j + 1] = 1; 类[j + 1] = 1; } j += 2; continue; }
        if (文本[j] === q) { 屏蔽[j] = 1; 类[j] = 1; j++; break; }
        屏蔽[j] = 1; 类[j] = 1; j++;
      }
      i = j; continue;
    }
    if (c === '{' || c === '[' || c === '(') { 深[i] = d; d++; i++; continue; }
    if (c === '}' || c === ']' || c === ')') { d--; 深[i] = d; i++; continue; }
    深[i] = d; i++;
  }
  深[n] = d;
  return { 深, 屏蔽, 类 };
}

/* 顶层（depth==0）声明名 —— 口径：出现点（每行首个顶层 const/let/var），同 prompt 的 inventory.js */
function 顶层声明(文本) {
  const { 深 } = 词法视图(文本);
  const 名 = [];
  const re = /(?:^|\n)([ \t]*)(?:const|let|var)[ \t]+([A-Za-z_$][A-Za-z0-9_$]*)[ \t]*=/g;
  let m;
  while ((m = re.exec(文本))) {
    const 起 = m.index + m[1].length;
    if (深[起] === 0) 名.push(m[2]);
  }
  return 名;
}

/* `const 名 = <值>` 的值区间（括号配对 / 语句分号终止） */
function 找声明区间(文本, 名) {
  const { 屏蔽 } = 词法视图(文本);
  const re = new RegExp('(?:^|\\n)[ \\t]*(?:const|let|var)[ \\t]+' + 名 + '[ \\t]*=[ \\t]*');
  const m = re.exec(文本);
  if (!m) return null;
  const 起 = m.index + m[0].length;
  let d = 0;
  for (let i = 起; i < 文本.length; i++) {
    if (屏蔽[i]) continue;
    const c = 文本[i];
    if (c === '{' || c === '[' || c === '(') d++;
    else if (c === '}' || c === ']' || c === ')') { d--; if (d === 0) return [起, i + 1]; }
    else if (d === 0 && c === ';') return [起, i];
  }
  return [起, 文本.length];
}
function 找声明(文本, 名) {
  const 区 = 找声明区间(文本, 名);
  return 区 ? 文本.slice(区[0], 区[1]) : null;
}
/* `{` 起点的配对右界（在整文件文本上） */
function 配对右界(文本, 起点) {
  const { 屏蔽 } = 词法视图(文本);
  let d = 0;
  for (let i = 起点; i < 文本.length; i++) {
    if (屏蔽[i]) continue;
    const c = 文本[i];
    if (c === '{' || c === '[' || c === '(') d++;
    else if (c === '}' || c === ']' || c === ')') { d--; if (d === 0) return i + 1; }
  }
  throw new Error('配对右界未找到');
}

/* ---------------------------------------------------------------- 词元 + 解析 */
function 解串(原始) {
  const q = 原始[0];
  if (q === '`') throw new Error('模板串不受支持（数据面不应出现）：' + 原始.slice(0, 40));
  let s = '';
  for (let i = 1; i < 原始.length - 1; i++) {
    const c = 原始[i];
    if (c !== '\\') { s += c; continue; }
    const n = 原始[i + 1];
    i++;
    if (n === 'n') s += '\n';
    else if (n === 't') s += '\t';
    else if (n === 'r') s += '\r';
    else if (n === 'u') { s += String.fromCharCode(parseInt(原始.slice(i + 1, i + 5), 16)); i += 4; }
    else s += n;
  }
  return s;
}

function 词元(文本) {
  const { 屏蔽, 类 } = 词法视图(文本);
  const 表 = [];
  let i = 0;
  while (i < 文本.length) {
    if (屏蔽[i]) {
      if (类[i] === 2) { i++; continue; }
      let j = i; while (j < 文本.length && 类[j] === 1) j++;
      表.push({ 类: '串', 值: 解串(文本.slice(i, j)) });
      i = j; continue;
    }
    const c = 文本[i];
    if (/\s/.test(c)) { i++; continue; }
    if (/[0-9]/.test(c) || (c === '.' && /[0-9]/.test(文本[i + 1] || ''))) {
      let j = i;
      if (文本.slice(i, i + 2).toLowerCase() === '0x') { j = i + 2; while (j < 文本.length && /[0-9a-fA-F]/.test(文本[j])) j++; }
      else { while (j < 文本.length && /[0-9.eE+-]/.test(文本[j])) { if ((文本[j] === '+' || 文本[j] === '-') && !/[eE]/.test(文本[j - 1])) break; j++; } }
      表.push({ 类: '数', 值: Number(文本.slice(i, j)), 原始: 文本.slice(i, j) });
      i = j; continue;
    }
    if (/[A-Za-z_$]/.test(c)) {
      let j = i; while (j < 文本.length && /[A-Za-z0-9_$]/.test(文本[j])) j++;
      表.push({ 类: '标识', 值: 文本.slice(i, j) });
      i = j; continue;
    }
    if (c === '.' && 文本.slice(i, i + 3) === '...') { 表.push({ 类: '符', 值: '...' }); i += 3; continue; }
    表.push({ 类: '符', 值: c });
    i++;
  }
  return 表;
}

/* 收表达式：从 p 起消费到「depth 0 的 , } ] )」为止（括号内视为整体） */
function 收表达式(t, p) {
  let d = 0;
  const 片 = [];
  let i = p;
  for (; i < t.length; i++) {
    const k = t[i];
    const s = k.类 === '符' ? k.值 : null;
    if (s === '{' || s === '[' || s === '(') d++;
    else if (s === '}' || s === ']' || s === ')') {
      if (d === 0) break;
      d--;
    } else if (s === ',' && d === 0) break;
    if (k.类 === '串') 片.push(JSON.stringify(k.值));
    else 片.push(k.原始 !== undefined ? k.原始 : k.值);
  }
  return { 原始: 片.join(' ').replace(/ ([)\]])/g, '$1').replace(/([([{]) /g, '$1').replace(/([A-Za-z0-9_$)\]]) ([,.:])/g, '$1$2'), 下一: i };
}

function 简单标量(原始) {
  const s = String(原始).replace(/\s+/g, '');        // 词元重拼会带空格（如 `- 900`）⇒ 判标量前先归一
  if (/^[+-]?\d+$/.test(s)) return { 类: '数', 值: Number(s) };
  if (/^[+-]?(\d+\.\d*|\.\d+|\d+)([eE][+-]?\d+)?$/.test(s)) return { 类: '数', 值: Number(s) };
  if (/^0x[0-9a-fA-F]+$/.test(s)) return { 类: '数', 值: Number(s) };
  if (s === 'Infinity') return { 类: '数', 值: Infinity };
  if (s === '-Infinity') return { 类: '数', 值: -Infinity };
  if (s === 'true' || s === 'false') return { 类: '布尔', 值: s === 'true' };
  if (s === 'null') return { 类: '空' };
  return null;
}

function 解值(t, p, 语境) {
  const k = t[p];
  if (!k) throw new Error('值缺失 @' + 语境);
  if (k.类 === '符' && k.值 === '{') return 解对象(t, p + 1, 语境);
  if (k.类 === '符' && k.值 === '[') return 解数组(t, p + 1, 语境);
  if (k.类 === '串') return { 类: '串', 值: k.值, 下一: p + 1 };
  const { 原始, 下一 } = 收表达式(t, p);
  const 简 = 简单标量(原始);
  if (简) return { ...简, 原始, 下一 };
  return { 类: '表达式', 原始, 下一 };
}

function 解对象(t, p, 语境) {
  const 项 = [];
  let i = p;
  while (i < t.length) {
    if (t[i].类 === '符' && t[i].值 === '}') { i++; break; }
    let 键;
    if (t[i].类 === '串') 键 = t[i].值;
    else if (t[i].类 === '标识') 键 = t[i].值;
    else if (t[i].类 === '数') 键 = String(t[i].值);
    else throw new Error('对象键不受支持：' + JSON.stringify(t[i]) + ' @' + 语境);
    i++;
    if (!(t[i] && t[i].类 === '符' && t[i].值 === ':')) throw new Error('对象键后缺 `:`（键=' + 键 + '）@' + 语境);
    i++;
    const v = 解值(t, i, 语境 + '.' + 键);
    i = v.下一;
    项.push([键, v]);
    if (t[i] && t[i].类 === '符' && t[i].值 === ',') { i++; continue; }
    if (t[i] && t[i].类 === '符' && t[i].值 === '}') { i++; break; }
    throw new Error('对象项后缺 `,` 或 `}`（键=' + 键 + '）@' + 语境);
  }
  return { 类: '对象', 项, 下一: i };
}

function 解数组(t, p, 语境) {
  const 项 = [];
  let i = p;
  while (i < t.length) {
    if (t[i].类 === '符' && t[i].值 === ']') { i++; break; }
    if (t[i].类 === '符' && t[i].值 === '...') throw new Error('展开运算符不受支持（数据面常量表不应出现）@' + 语境);
    const v = 解值(t, i, 语境 + '[' + 项.length + ']');
    i = v.下一;
    项.push(v);
    if (t[i] && t[i].类 === '符' && t[i].值 === ',') { i++; continue; }
    if (t[i] && t[i].类 === '符' && t[i].值 === ']') { i++; break; }
    throw new Error('数组项后缺 `,` 或 `]` @' + 语境);
  }
  return { 类: '数组', 项, 下一: i };
}

function 解值串(文本, 语境) {
  const t = 词元(文本);
  const v = 解值(t, 0, 语境 || '');
  if (v.下一 !== t.length) throw new Error('解析残留词元 @' + 语境 + '：' + JSON.stringify(t.slice(v.下一, v.下一 + 6)));
  return v;
}

/* 求数值表达式（仅用于循环展开里的 `pp[0]` / `pp[2] + 9` / `92 + i * 14`） */
function 求数值(原始, 环境, 语境) {
  let s = String(原始).replace(/\s+/g, '');     // 词元重拼会带空格（`pp [0]`）⇒ 先归一
  s = s.replace(/pp\[(\d+)\]/g, (m, k) => {
    const v = 环境.pp[Number(k)];
    if (typeof v !== 'number') throw new Error('pp[' + k + '] 非数值 @' + 语境);
    return String(v);
  });
  s = s.replace(/(^|[^A-Za-z0-9_$])i(?![A-Za-z0-9_$])/g, (m, a) => {
    if (typeof 环境.i !== 'number') throw new Error('变量 i 未绑定 @' + 语境);
    return a + String(环境.i);
  });
  s = s.replace(/Math\.PI/g, String(Math.PI));    // 源里用 `Math.PI`（如 `r: [0, Math.PI / 2, 0]`）⇒ 代入数值常量
  if (/Math\./.test(s)) throw new Error('不支持的白名单外 Math 用法 @' + 语境 + '：' + 原始);
  if (!/^[0-9+\-*/(). \t]*$/.test(s)) throw new Error('不支持的表达式（白名单外字符）：' + 原始 + ' @' + 语境);
  // eslint-disable-next-line no-new-func
  const v = Function('return (' + (s.trim() === '' ? 'NaN' : s) + ');')();
  if (typeof v !== 'number' || !Number.isFinite(v)) throw new Error('表达式求值非有限数：' + 原始 + ' @' + 语境);
  return v;
}

/* ---------------------------------------------------------------- Rust 值发射 */
const 转义 = s => '"' + String(s).replace(/\\/g, '\\\\').replace(/"/g, '\\"').replace(/\n/g, '\\n').replace(/\t/g, '\\t') + '"';
function 数f64(v) {
  if (v === Infinity) return 'f64::INFINITY';
  if (v === -Infinity) return 'f64::NEG_INFINITY';
  if (!Number.isFinite(v)) throw new Error('NaN 不支持');
  return Number.isInteger(v) ? v + '.0' : String(v);
}
function 数u32(v) {
  if (!Number.isInteger(v) || v < 0) throw new Error('u32 需非负整数，得到 ' + v);
  return String(v);
}
const 取值 = (节点, 键) => {
  if (!节点 || 节点.类 !== '对象') throw new Error('期望对象，得到 ' + (节点 && 节点.类));
  const hit = 节点.项.filter(([k]) => k === 键);
  if (hit.length > 1) throw new Error('对象里 `' + 键 + '` 出现 ' + hit.length + ' 次（口径冲突，P-15）');
  return hit.length ? hit[0][1] : undefined;
};
const 有键 = (节点, 键) => !!(节点 && 节点.类 === '对象' && 节点.项.some(([k]) => k === 键));

function 发射(kind, 节点, 语境) {
  switch (kind) {
    case 'str': {
      if (!节点 || 节点.类 !== '串') throw new Error('期望字符串 @' + 语境);
      return 转义(节点.值);
    }
    case 'ostr': {
      if (节点 === undefined || 节点.类 === '空') return 'None';
      if (节点.类 !== '串') throw new Error('期望字符串 @' + 语境);
      return 'Some(' + 转义(节点.值) + ')';
    }
    case 'num': {
      if (!节点 || 节点.类 !== '数') throw new Error('期望数值 @' + 语境);
      return 数f64(节点.值);
    }
    case 'onum': {
      if (节点 === undefined || 节点.类 === '空') return 'None';
      if (节点.类 !== '数') throw new Error('期望数值 @' + 语境);
      // 口径：源 `hard: Infinity`（致密基岩，语义 = 不可破坏）**保留为** `Some(f64::INFINITY)`，不降为 None
      return 'Some(' + 数f64(节点.值) + ')';
    }
    case 'int': {
      if (!节点 || 节点.类 !== '数') throw new Error('期望非负整数 @' + 语境);
      return 数u32(节点.值);
    }
    case 'bool': {
      if (节点 === undefined) return 'false';
      if (节点.类 === '布尔') return 节点.值 ? 'true' : 'false';
      // 源里这几种标志写成数值 1/0（`sym: 1` / `gate: 1` / `nav: 1`）⇒ 按数值真值转换（口径写死）
      if (节点.类 === '数') return 节点.值 !== 0 ? 'true' : 'false';
      throw new Error('期望布尔 @' + 语境);
    }
    case 'slist': {
      if (!节点 || 节点.类 !== '数组') throw new Error('期望字符串数组 @' + 语境);
      return '&[' + 节点.项.map(x => { if (x.类 !== '串') throw new Error('数组元素非字符串 @' + 语境); return 转义(x.值); }).join(', ') + ']';
    }
    case 'oslist': {
      if (节点 === undefined || 节点.类 === '空') return 'None';
      return 'Some(' + 发射('slist', 节点, 语境) + ')';
    }
    case 'flist': {
      if (!节点 || 节点.类 !== '数组') throw new Error('期望数值数组 @' + 语境);
      return '&[' + 节点.项.map(x => { if (x.类 !== '数') throw new Error('数组元素非数值 @' + 语境); return 数f64(x.值); }).join(', ') + ']';
    }
    case 'oflist': {
      if (节点 === undefined || 节点.类 === '空') return 'None';
      return 'Some(' + 发射('flist', 节点, 语境) + ')';
    }
    case 'drops': {
      if (节点 === undefined) return '&[]';
      if (节点.类 !== '数组') throw new Error('drops 期望数组 @' + 语境);
      return '&[' + 节点.项.map((x, i) => {
        const 物品 = 取值(x, 'item'), 数量 = 取值(x, 'n'), 概率 = 取值(x, 'chance');
        if (!物品 || 物品.类 !== '串') throw new Error('drops[i].item 缺失 @' + 语境);
        return '掉落 { 物品: ' + 转义(物品.值) + ', 数量: ' + 数f64(数量 && 数量.类 === '数' ? 数量.值 : 1) + ', 概率: ' + (概率 === undefined ? 'None' : 'Some(' + 数f64(概率.值) + ')') + ' }';
      }).join(', ') + ']';
    }
    case 'tiles': {
      if (节点 === undefined || 节点.类 === '空') return '方块贴图 { 全部: None, 顶: None, 侧: None, 底: None, 正面: None }';
      const g = k => { const v = 取值(节点, k); return v === undefined ? 'None' : 'Some(' + 转义(v.值) + ')'; };
      return '方块贴图 { 全部: ' + g('all') + ', 顶: ' + g('top') + ', 侧: ' + g('side') + ', 底: ' + g('bottom') + ', 正面: ' + g('front') + ' }';
    }
    case 'pairs': {
      if (节点 === undefined) return '&[]';
      if (节点.类 !== '对象') throw new Error('期望对象（键→数量）@' + 语境);
      return '&[' + 节点.项.map(([k, v]) => {
        if (v.类 !== '数') throw new Error('数量非数值 @' + 语境 + '.' + k);
        return '物品数量 { 物品: ' + 转义(k) + ', 数量: ' + 数f64(v.值) + ' }';
      }).join(', ') + ']';
    }
    case 'animal': {
      if (节点 === undefined || 节点.类 === '空') return 'None';
      const p = k => 取值(节点, k);
      return 'Some(动物 { 名: ' + 转义(p('name').值) + ', 类型: ' + 转义(p('type').值) + ', 数量: ' + 数f64(p('count').值) +
        ', 体色: ' + 数u32(p('body').值) + ', 腿色: ' + 数u32(p('legs').值) + ', 眼色: ' + 数u32(p('eye').值) + ' })';
    }
    case 'expr': {
      throw new Error('该字段要求常量，但源里是表达式 @' + 语境 + '：' + (节点 && 节点.原始));
    }
    default: throw new Error('未知 kind：' + kind);
  }
}
const 类型名 = kind => ({
  str: '&\'static str', ostr: 'Option<&\'static str>', num: 'f64', onum: 'Option<f64>', int: 'u32',
  bool: 'bool', slist: '&\'static [&\'static str]', oslist: 'Option<&\'static [&\'static str]>',
  flist: '&\'static [f64]', oflist: 'Option<&\'static [f64]>', drops: '&\'static [掉落]',
  tiles: '方块贴图', pairs: '&\'static [物品数量]', animal: 'Option<动物>',
}[kind]);

/* ---------------------------------------------------------------- 表规格
   单一来源：同一份 `字段` 同时驱动「Rust 结构体定义」与「逐条数据发射」⇒ 不可能对不上。 */
const 表规格 = [
  {
    名: 'BLOCKS', 类型: '方块', 源: 'data.js · const BLOCKS（顶层声明 1/17）',
    默认: { 实体: { kind: 'bool', 缺省: true } },
    字段: [
      ['键', 'str', '键（源对象成员名；由 `for (const k in BLOCKS)` 写入 .key）'],
      ['id', 'int', '源 id'],
      ['名', 'str', '源 name'],
      ['实体', 'bool', '源 solid（源里缺省 = true）'],
      ['硬度', 'onum', '源 hard（缺省 ⇒ None；`Infinity` ⇒ Some(f64::INFINITY)，语义 = 不可破坏）'],
      ['贴图', 'tiles', '源 tiles{all,top,side,bottom,front}'],
      ['掉落', 'drops', '源 drops[{item,n,chance}]'],
      ['透明', 'bool', '源 transparent'],
      ['华丽', 'bool', '源 fancy'],
      ['矿脉', 'bool', '源 ore'],
      ['十字', 'bool', '源 cross'],
      ['发光', 'bool', '源 glow'],
      ['机器', 'ostr', '源 machine'],
      ['矮箱', 'bool', '源 lowbox'],
      ['液体', 'bool', '源 liquid'],
    ],
    JS键: { 键: '__键', id: 'id', 名: 'name', 实体: 'solid', 硬度: 'hard', 贴图: 'tiles', 掉落: 'drops', 透明: 'transparent', 华丽: 'fancy', 矿脉: 'ore', 十字: 'cross', 发光: 'glow', 机器: 'machine', 矮箱: 'lowbox', 液体: 'liquid' },
    条目: 节点 => 节点.项.map(([k, v]) => ({ 键: k, 值: v })),
  },
  {
    名: 'ITEMS', 类型: '物品', 源: 'data.js · const ITEMS（顶层声明 2/17）',
    字段: [
      ['键', 'str', '键（源对象成员名；由 `for (const k in ITEMS)` 写入 .id）'],
      ['名', 'str', '源 name'],
      ['类', 'str', '源 cat'],
      ['图标绘制器', 'ostr', '源 iconFn'],
      ['图标方块', 'ostr', '源 iconBlock'],
      ['方块', 'ostr', '源 block'],
      ['堆叠', 'num', '源 stack（源缺省 = 250）'],
      ['说明', 'str', '源 desc'],
      ['价格', 'num', '源 price'],
    ],
    JS键: { 键: '__键', 名: 'name', 类: 'cat', 图标绘制器: 'iconFn', 图标方块: 'iconBlock', 方块: 'block', 堆叠: 'stack', 说明: 'desc', 价格: 'price' },
    默认数值: { 堆叠: 250 },
    条目: 节点 => 节点.项.map(([k, v]) => ({ 键: k, 值: v })),
  },
  {
    名: 'RECIPES', 类型: '配方', 源: 'data.js · const RECIPES（顶层声明 3/17）',
    字段: [
      ['id', 'str', '源 id'],
      ['产出', 'pairs', '源 out{物品→数量}'],
      ['投入', 'pairs', '源 in{物品→数量}'],
      ['工位', 'str', '源 where'],
      ['耗时', 'num', '源 time（秒）'],
      ['隐藏', 'bool', '源 hidden'],
      ['科技', 'ostr', '源 tech'],
    ],
    JS键: { id: 'id', 产出: 'out', 投入: 'in', 工位: 'where', 耗时: 'time', 隐藏: 'hidden', 科技: 'tech' },
    条目: 节点 => 节点.项.map((v, i) => ({ 键: null, 值: v })),
    条目键取字段: 'id',
  },
  {
    名: 'FUEL_VALUE', 类型: null, 源: 'data.js · const FUEL_VALUE（顶层声明 4/17）',
    形态: 'pairs', 说明: '熔炉燃料价值（秒）',
  },
  {
    名: 'TECH', 类型: '科技', 源: 'data.js · const TECH（顶层声明 5/17）',
    字段: [
      ['键', 'str', '键（源成员名；由 `for (const k in TECH)` 写入 .id）'],
      ['名', 'str', '源 name'],
      ['图标', 'str', '源 icon'],
      ['花费', 'pairs', '源 cost{物品→数量}'],
      ['时长', 'num', '源 time（研究秒数）'],
      ['位置', 'flist', '源 pos'],
      ['说明', 'str', '源 desc'],
      ['已解锁', 'bool', '源 unlocked'],
      ['前置', 'slist', '源 req'],
    ],
    JS键: { 键: '__键', 名: 'name', 图标: 'icon', 花费: 'cost', 时长: 'time', 位置: 'pos', 说明: 'desc', 已解锁: 'unlocked', 前置: 'req' },
    条目: 节点 => 节点.项.map(([k, v]) => ({ 键: k, 值: v })),
  },
  {
    名: 'BIOMES', 类型: '生态', 源: 'data.js · const BIOMES（顶层声明 6/17）＋ 16 条 `BIOMES.<键>.animal = {…}` 赋值语句',
    字段: [
      ['键', 'str', '键（源成员名）'],
      ['名', 'str', '源 name'],
      ['草', 'str', '源 grass'],
      ['土', 'str', '源 dirt'],
      ['深', 'str', '源 deep'],
      ['天空色', 'flist', '源 sky'],
      ['雾色', 'flist', '源 fog'],
      ['危害', 'ostr', '源 haz（null ⇒ None）'],
      ['危害名', 'str', '源 hazName'],
      ['危害率', 'onum', '源 hazRate'],
      ['树密度', 'num', '源 trees'],
      ['花密度', 'num', '源 flowers'],
      ['矿倍率', 'num', '源 oreMul'],
      ['色调', 'int', '源 tint（0xRRGGBB）'],
      ['干燥', 'bool', '源 dry'],
      ['海平面抬升', 'onum', '源 seaLift'],
      ['晶簇密度', 'onum', '源 crystals'],
      ['菌类', 'bool', '源 mushroom'],
      ['植群', 'oslist', '源 flora'],
      ['说明', 'ostr', '源 desc'],
      ['动物', 'animal', '源 `BIOMES.<键>.animal` 赋值对象'],
    ],
    JS键: { 键: '__键', 名: 'name', 草: 'grass', 土: 'dirt', 深: 'deep', 天空色: 'sky', 雾色: 'fog', 危害: 'haz', 危害名: 'hazName', 危害率: 'hazRate', 树密度: 'trees', 花密度: 'flowers', 矿倍率: 'oreMul', 色调: 'tint', 干燥: 'dry', 海平面抬升: 'seaLift', 晶簇密度: 'crystals', 菌类: 'mushroom', 植群: 'flora', 说明: 'desc', 动物: 'animal' },
    条目: 节点 => 节点.项.map(([k, v]) => ({ 键: k, 值: v })),
  },
  {
    名: 'CREATURE_TYPES', 类型: '生物体型', 源: 'data.js · const CREATURE_TYPES（顶层声明 7/17）',
    字段: [
      ['键', 'str', '键（源成员名）'],
      ['宽', 'num', '源 w'],
      ['高', 'num', '源 h'],
      ['深', 'num', '源 d'],
      ['头宽', 'num', '源 headW'],
      ['速度', 'num', '源 speed'],
      ['跳跃', 'bool', '源 jump'],
      ['飞行', 'bool', '源 fly'],
    ],
    JS键: { 键: '__键', 宽: 'w', 高: 'h', 深: 'd', 头宽: 'headW', 速度: 'speed', 跳跃: 'jump', 飞行: 'fly' },
    条目: 节点 => 节点.项.map(([k, v]) => ({ 键: k, 值: v })),
  },
  { 名: 'TRADE_GOODS', 类型: null, 源: 'data.js · const TRADE_GOODS（顶层声明 8/17）', 形态: 'slist', 说明: '空间站可交易商品' },
  {
    名: 'STATION_BLUEPRINTS', 类型: '蓝图', 源: 'data.js · const STATION_BLUEPRINTS（顶层声明 9/17）',
    字段: [
      ['科技', 'str', '源 tech'],
      ['价格', 'num', '源 price'],
      ['名', 'str', '源 name'],
    ],
    JS键: { 科技: 'tech', 价格: 'price', 名: 'name' },
    条目: 节点 => 节点.项.map(v => ({ 键: null, 值: v })),
  },
  {
    名: 'QUESTS', 类型: '任务', 源: 'data.js · const QUESTS（顶层声明 10/17）',
    字段: [
      ['id', 'str', '源 id'],
      ['标题', 'str', '源 title'],
      ['说明', 'str', '源 desc'],
      ['类型', 'str', '源 type'],
      ['标记', 'ostr', '源 flag'],
      ['对白', 'ostr', '源 dialog'],
      ['物品', 'ostr', '源 item'],
      ['数量', 'onum', '源 n'],
      ['方块', 'ostr', '源 block'],
      ['科技', 'ostr', '源 tech'],
    ],
    JS键: { id: 'id', 标题: 'title', 说明: 'desc', 类型: 'type', 标记: 'flag', 对白: 'dialog', 物品: 'item', 数量: 'n', 方块: 'block', 科技: 'tech' },
    条目: 节点 => 节点.项.map(v => ({ 键: null, 值: v })),
  },
  {
    名: 'DEFAULT_PLANETS', 类型: '星球', 源: 'data.js · const DEFAULT_PLANETS（顶层声明 11/17）',
    字段: [
      ['id', 'int', '源 id'],
      ['生态', 'str', '源 biome'],
      ['名', 'str', '源 name'],
      ['位置', 'flist', '源 pos'],
      ['半径', 'num', '源 radius'],
    ],
    JS键: { id: 'id', 生态: 'biome', 名: 'name', 位置: 'pos', 半径: 'radius' },
    条目: 节点 => 节点.项.map(v => ({ 键: null, 值: v })),
  },
  { 名: 'DEFAULT_STATION', 类型: null, 源: 'data.js · const DEFAULT_STATION（顶层声明 12/17）', 形态: 'flist', 说明: '默认空间站坐标' },
  { 名: 'SYSTEM_PLANETS', 类型: null, 源: 'data.js · let SYSTEM_PLANETS（顶层声明 13/17）', 形态: '运行态', 说明: '由 DEFAULT_PLANETS.map(…) 派生的**可变运行态**，不落成常量表（见 mod.rs 的 初始系统行星()）' },
  { 名: 'STATION_POS', 类型: null, 源: 'data.js · let STATION_POS（顶层声明 14/17）', 形态: '运行态', 说明: '由 [...DEFAULT_STATION] 派生的**可变运行态**（见 mod.rs 的 初始空间站位置()）' },
  { 名: 'HOME_GALAXY_SEED', 类型: null, 源: 'data.js · const HOME_GALAXY_SEED（顶层声明 15/17）', 形态: 'const数' },
  { 名: 'GALAXY_PREFIX', 类型: null, 源: 'data.js · const GALAXY_PREFIX（顶层声明 16/17）', 形态: 'slist', 说明: '星系名词首' },
  { 名: 'GALAXY_SUFFIX', 类型: null, 源: 'data.js · const GALAXY_SUFFIX（顶层声明 17/17）', 形态: 'slist', 说明: '星系名词尾' },
];

/* ---------------------------------------------------------------- 主流程 */
function 主() {
  const 源数据 = 读文件(path.join(JS目录, 'data.js'));
  const 源站点 = 读文件(path.join(JS目录, 'space.js'));

  const 声明 = 顶层声明(源数据);
  const 派生索引名 = ['BLOCK_BY_ID', 'RECIPE_BY_ID'];
  const 十七 = 声明.filter(n => !派生索引名.includes(n));
  const 派生在位 = 派生索引名.filter(n => 声明.includes(n));

  // ★ 派生索引不得在源里手抄第二份：`const BLOCK_BY_ID = {};` 必须是空对象字面量
  for (const n of 派生索引名) {
    const v = 解值串(找声明(源数据, n), n);
    if (v.类 !== '对象' || v.项.length !== 0) throw new Error(n + ' 在源里不是空对象字面量 ⇒ 可能存在手抄的第二份（P-15）');
  }

  // 生态动物：16 条 `BIOMES.<键>.animal = {…}` 赋值语句
  const 动物 = {};
  const 视图数据 = 词法视图(源数据);
  const re = /BIOMES\.([A-Za-z_$][A-Za-z0-9_$]*)\.animal[ \t]*=[ \t]*\{/g;
  let m;
  while ((m = re.exec(源数据))) {
    const 左 = m.index + m[0].length - 1;
    const 右 = 配对右界(源数据, 左);
    动物[m[1]] = 解值串(源数据.slice(左, 右), 'BIOMES.' + m[1] + '.animal');
  }
  void 视图数据;

  const 值表 = {};
  for (const 名 of 声明) {
    const 规格 = 表规格.find(s => s.名 === 名);
    if (规格 && 规格.形态 === '运行态') { 值表[名] = null; continue; }   // 可变运行态：不当作常量解析
    值表[名] = 解值串(找声明(源数据, 名), 名);
  }

  // ★ 运行态的源形态当场核验（不解析、但要钉死它的来源表达式，避免"以为它是常量表"）
  const 运行态形态 = {
    SYSTEM_PLANETS: /let SYSTEM_PLANETS = DEFAULT_PLANETS\.map\(/,
    STATION_POS: /let STATION_POS = \[\.\.\.DEFAULT_STATION\]/,
  };
  for (const [名, re] of Object.entries(运行态形态)) {
    if (!re.test(源数据)) throw new Error('运行态 ' + 名 + ' 的源形态与预期不符（期望 ' + re + '）');
  }

  /* ---- 表发射 ---- */
  const 结构体 = [];
  const 数据 = [];
  const 对照 = [];
  for (const 规格 of 表规格) {
    const 节点 = 值表[规格.名];
    if (规格.形态 === '运行态' || 规格.形态 === 'const数') {
      if (规格.形态 === 'const数') {
        const v = 值表[规格.名];
        if (!v || v.类 !== '数' || !Number.isInteger(v.值)) throw new Error(规格.名 + ' 不是整数字面量');
        数据.push(`/// ${规格.源}`);
        数据.push(`pub const 本星系种子: i64 = ${v.值};`);
        对照.push([规格.名, '常量', '1', `→ pub const 本星系种子 = ${v.值}`]);
      } else {
        对照.push([规格.名, 规格.形态, '—', '运行态（见 mod.rs 的派生函数）']);
      }
      continue;
    }
    if (规格.形态 === 'slist') {
      数据.push(`/// ${规格.源}`);
      数据.push(`pub static ${规格.名}: &[&'static str] = ${发射('slist', 节点, 规格.名)};`);
      对照.push([规格.名, '数组', String(节点.项.length), '—']);
      continue;
    }
    if (规格.形态 === 'flist') {
      数据.push(`/// ${规格.源}`);
      数据.push(`pub static ${规格.名}: &[f64] = ${发射('flist', 节点, 规格.名)};`);
      对照.push([规格.名, '数值数组', String(节点.项.length), '—']);
      continue;
    }
    if (规格.形态 === 'pairs') {
      数据.push(`/// ${规格.源} —— ${规格.说明 || ''}`);
      数据.push(`pub static ${规格.名}: &[物品数量] = ${发射('pairs', 节点, 规格.名)};`);
      对照.push([规格.名, '键→数量', String(节点.项.length), '—']);
      continue;
    }
    // 记录表
    const 字段行 = 规格.字段.map(([r, kind]) => `    pub ${r}: ${类型名(kind)},`).join('\n');
    结构体.push(`/// ${规格.源}`);
    结构体.push(`#[derive(Clone, Copy, Debug, PartialEq)]\npub struct ${规格.类型} {\n${字段行}\n}`);
    const 条目 = 规格.条目(节点);
    // 缺省填充（口径写死，源自 data.js 的循环补默认）：实体（solid 缺省 true）、堆叠（stack 缺省 250）
    function 发射条目(值节点, 键) {
      const 语境 = 规格.名 + (键 ? '.' + 键 : '');
      const 片 = 规格.字段.map(([r, kind]) => {
        const js键 = 规格.JS键[r];
        let v;
        if (js键 === '__键') v = { 类: '串', 值: 键 };
        else if (键 === null) v = 值节点.类 === '对象' ? 取值(值节点, js键) : undefined;
        else v = 取值(值节点, js键);
        if (v === undefined) {
          if (r === '实体') v = { 类: '布尔', 值: true };
          else if (r === '堆叠') v = { 类: '数', 值: 250 };
          else if (kind === 'bool') v = { 类: '布尔', 值: false };
        }
        return `${r}: ${发射(kind, v, 语境 + '.' + r)}`;
      });
      const 多行 = 片.join(', ').length > 130;
      return 多行 ? `    ${规格.类型} {\n        ${片.join(',\n        ')},\n    },` : `    ${规格.类型} { ${片.join(', ')} },`;
    }
    const 数据行 = 条目.map(({ 键, 值: v }) => {
      const 值节点 = 规格.名 === 'BIOMES' && 键 && 动物[键] ? 合并动物(v, 动物[键]) : v;
      return 发射条目(值节点, 键);
    });
    数据.push(`/// ${规格.源}`);
    数据.push(`pub static ${规格.名}: &[${规格.类型}] = &[`);
    数据.push(数据行.join('\n'));
    数据.push(`];`);
    对照.push([规格.名, `${规格.类型}[]`, String(条目.length), '—']);
  }

  function 合并动物(生态节点, 动物节点) {
    if (生态节点.类 !== '对象') return 生态节点;
    return { 类: '对象', 项: 生态节点.项.concat([['animal', 动物节点]]) };
  }

  /* ---- 空间站零件（静态字面 65 ＋ 停机坪循环 12 ＋ 引导灯循环 4 = 81） ---- */
  const P区起 = 源站点.indexOf('const P = [];');
  const P区止 = 源站点.indexOf('buildParts(P, M, g);');
  if (P区起 < 0 || P区止 < P区起) throw new Error('未找到 buildStation 的 P 区');
  const P区 = 源站点.slice(P区起, P区止);
  const 零件 = [];
  const 视图P = 词法视图(P区);
  const 循环区间 = [];
  // 找所有 for 头（`for (` → 其 `{` → 配对 `}`）
  {
    const reFor = /for[ \t]*\(/g;
    let mm;
    while ((mm = reFor.exec(P区))) {
      const 头左 = mm.index + mm[0].length - 1;
      let d = 0, i = 头左;
      for (; i < P区.length; i++) {
        if (视图P.屏蔽[i]) continue;
        if ('(['.includes(P区[i])) d++;
        else if (')]'.includes(P区[i])) { d--; if (d === 0) break; }
      }
      const 头 = P区.slice(mm.index, i + 1);
      let j = i + 1;
      while (j < P区.length && P区[j] !== '{') j++;
      const 体左 = j, 体右 = 配对右界(P区, 体左);
      循环区间.push({ 头, 体左, 体右 });
    }
  }
  // 所属构建器（按出现位置取最近的 `function 名(`；用于「哪一段代码产出了这个零件」）
  const 函数表 = [];
  {
    const reFn = /function[ \t]+([A-Za-z_$][A-Za-z0-9_$]*)[ \t]*\(/g;
    let mf;
    while ((mf = reFn.exec(源站点))) 函数表.push({ 起: mf.index, 名: mf[1] });
  }
  const 所在函数 = idx => { let 名 = '（模块顶层）'; for (const f of 函数表) { if (f.起 < idx) 名 = f.名; else break; } return 名; };

  const rePush = /P\.push\(/g;
  let mp;
  while ((mp = rePush.exec(P区))) {
    const 参左 = mp.index + mp[0].length;
    const 参右 = 配对右界(P区, 参左 - 1);
    const 参文 = P区.slice(参左, 参右 - 1);
    const 循环 = 循环区间.find(l => 体左在区间(mp.index, l));
    const 构建器 = 所在函数(P区起 + mp.index);
    if (!循环) {
      const 值 = 解值串('[' + 参文 + ']', 'P.push#字面');
      for (const v of 值.项) 零件.push({ 源: 'P.push 字面', 构建器, 值: v });
      continue;
    }
    const 头 = 循环.头;
    if (/for[ \t]*\(const pp of DOCK_L\.pads\)/.test(头)) {
      const 垫 = 解值串(找声明(源站点, 'DOCK_L'), 'DOCK_L');
      const pads节点 = 取值(垫, 'pads');
      if (!pads节点 || pads节点.类 !== '数组') throw new Error('DOCK_L.pads 非数组');
      const 体 = 解值串('[' + 参文 + ']', 'P.push#停机坪循环');
      for (const pp of pads节点.项) {
        const pp值 = pp.项.map(x => x.值);
        for (const v of 体.项) 零件.push({ 源: '停机坪循环（DOCK_L.pads × 3）', 构建器, 值: v, 环境: { pp: pp值 } });
      }
    } else if (/for[ \t]*\(let i = 0; i < (\d+); i\+\+\)/.test(头)) {
      const 次 = Number(/for[ \t]*\(let i = 0; i < (\d+); i\+\+\)/.exec(头)[1]);
      const 体 = 解值串('[' + 参文 + ']', 'P.push#引导灯循环');
      for (let i = 0; i < 次; i++) for (const v of 体.项) 零件.push({ 源: '引导灯循环（i < ' + 次 + '）', 构建器, 值: v, 环境: { i } });
    } else {
      throw new Error('未识别的循环头：' + 头);
    }
  }
  function 体左在区间(idx, l) { return idx > l.体左 && idx < l.体右; }

  // ★ P 区**之外**的零件（同文件其它构建器，如飞船/访客船/车库）：按 `g: '` 出现点取各自所属对象字面量
  {
    const 视图全 = 词法视图(源站点);
    const reG = /g: '/g;
    let mg;
    while ((mg = reG.exec(源站点))) {
      if (mg.index >= P区起 && mg.index < P区止) continue;       // P 区已按「展开」口径处理，避免重复计数
      let 左 = mg.index;
      while (左 > 0 && !(源站点[左] === '{' && !视图全.屏蔽[左] && 视图全.深[左] === 视图全.深[mg.index] - 1)) 左--;
      if (左 === 0) throw new Error('P 区之外的 `g:` 未找到所属对象字面量');
      const 右 = 配对右界(源站点, 左);
      const 值 = 解值串(源站点.slice(左, 右), '零件@P区外');
      if (值.类 !== '对象') throw new Error('P 区之外的 `g:` 不在对象字面量里');
      零件.push({ 源: '其它构建器字面', 构建器: 所在函数(mg.index), 值 });
    }
  }

  // 零件 → Rust
  const 零件字段 = [
    ['源', 'str'], ['构建器', 'str'], ['形状', 'str'], ['位置', 'flist'], ['尺寸', 'oflist'], ['旋转', 'oflist'],
    ['材质', 'str'], ['剖面', 'ostr'], ['段数', 'onum'], ['对称', 'bool'], ['门', 'bool'], ['航行灯', 'bool'],
  ];
  const 零件JS = { 源: null, 构建器: null, 形状: 'g', 位置: 'p', 尺寸: 's', 旋转: 'r', 材质: 'm', 剖面: 'prof', 段数: 'seg', 对称: 'sym', 门: 'gate', 航行灯: 'nav' };
  const 零件行 = 零件.map((记录, i) => {
    const 语境 = '零件[' + i + ']';
    const 片 = 零件字段.map(([r, kind]) => {
      const js键 = 零件JS[r];
      if (js键 === null) return `${r}: ${转义(记录[r])}`;
      let v = 取值(记录.值, js键);
      if (v && v.类 === '表达式') {
        const 数值 = 求数值(v.原始, 记录.环境 || {}, 语境 + '.' + r);
        v = { 类: '数', 值: 数值 };
      } else if (v && v.类 === '数组') {
        v = { 类: '数组', 项: v.项.map(x => (x.类 === '表达式' ? { 类: '数', 值: 求数值(x.原始, 记录.环境 || {}, 语境 + '.' + r) } : x)) };
      }
      return `${r}: ${发射(kind, v, 语境 + '.' + r)}`;
    });
    return `    零件 { ${片.join(', ')} },`;
  });

  // 车削剖面
  const 剖面 = 解值串(找声明(源站点, 'LATHE_PROFILES'), 'LATHE_PROFILES');
  const 剖面行 = 剖面.项.map(([k, v]) => {
    const 点 = String(v.值).trim().split(/\s+/).map(s => s.split(',').map(Number));
    if (点.some(p => p.length !== 2 || p.some(x => !Number.isFinite(x)))) throw new Error('剖面点解析失败：' + k);
    return `    车削剖面 { 名: ${转义(k)}, 源键: ${转义('LATHE_PROFILES.' + k)}, 点: &[${点.map(p => '[' + 数f64(p[0]) + ', ' + 数f64(p[1]) + ']').join(', ')}] },`;
  });

  /* ---- 组装两个 Rust 文件 ---- */
  const 头 = [
    '//! **本文件由生成器实读 `wrsk/js/**` 产出 —— 不得手改**（手改必被 `--check` 与 `rustfmt`/编译环抓出）。',
    '//!',
    '//! 生成器：`tools/wrsk-export/gen_world_assets.js`（`node … ` 重跑；`--check` 比对字节）',
    '//! 读数出处：`docs/design/S0-资产数据盘点基线.md`（t195，等级 = 可复现）＋ 决策记录 §3.12（t197 裁定）',
    '//! 自包含：只依赖 `std`（**不引用**本仓内部模块 —— `world` / `common` / `server` 一个都不引）。',
    '#![allow(dead_code)]',
    '',
  ].join('\n');

  const 数据文件 = [
    头,
    '// ---- 共享记录类型 ----',
    '/// 掉落项（`drops[{item,n,chance}]`）',
    '#[derive(Clone, Copy, Debug, PartialEq)]',
    'pub struct 掉落 { pub 物品: &\'static str, pub 数量: f64, pub 概率: Option<f64> }',
    '/// 物品→数量（`out` / `in` / `cost` / `FUEL_VALUE`）',
    '#[derive(Clone, Copy, Debug, PartialEq)]',
    'pub struct 物品数量 { pub 物品: &\'static str, pub 数量: f64 }',
    '/// 方块六面贴图（源 `tiles.{all,top,side,bottom,front}`）',
    '#[derive(Clone, Copy, Debug, PartialEq)]',
    'pub struct 方块贴图 { pub 全部: Option<&\'static str>, pub 顶: Option<&\'static str>, pub 侧: Option<&\'static str>, pub 底: Option<&\'static str>, pub 正面: Option<&\'static str> }',
    '/// 生态特色动物（源 `BIOMES.<键>.animal = {…}` 赋值）',
    '#[derive(Clone, Copy, Debug, PartialEq)]',
    'pub struct 动物 { pub 名: &\'static str, pub 类型: &\'static str, pub 数量: f64, pub 体色: u32, pub 腿色: u32, pub 眼色: u32 }',
    '',
    '// ---- 记录结构体（与数据同源发射） ----',
    结构体.join('\n\n'),
    '',
    '// ---- 数据 ----',
    数据.join('\n'),
    '',
  ].join('\n');

  const 站点文件 = [
    头,
    '/// WRSK 全文件零件（源 `space.js` 内**所有** `g: \'…\'` 零件描述符，含循环展开）',
    '///',
    '/// **三个口径（P-19，必须分开读）**：',
    '/// · **口径 A（源文本出现次数）**：`g: \'` 在 `space.js` 全文件出现 **81** 次（`P` 区 65 ＋ 其它构建器 16）。',
    '/// · **口径 B（`buildStation` 运行时零件数）**：**77** = 字面 61 ＋ 停机坪循环 12 ＋ 引导灯循环 4。',
    '/// · **口径 C（全文件运行时零件数，= 本表条目数）**：**93** = 61 ＋ 12 ＋ 4 ＋ 其它构建器 16。',
    '///',
    '/// ⚠️ 计划/t195 的「81 = 静态 65 ＋ 展开 16」是**口径混算**：`65` 已经是**文本出现次数**（它内部含 4 处循环体写法），',
    '///    再乘循环基数会重复计数 ⇒ 正确展开数是 **77**（详见本单回报的 F-1）。',
    '#[derive(Clone, Copy, Debug, PartialEq)]',
    'pub struct 零件 {',
    零件字段.map(([r, kind]) => `    pub ${r}: ${类型名(kind)},`).join('\n'),
    '}',
    '',
    '/// 车削剖面（源 `LATHE_PROFILES`，5 条；纯数值 `x,y x,y …`，**不是** SVG 语法）',
    '#[derive(Clone, Copy, Debug, PartialEq)]',
    'pub struct 车削剖面 { pub 名: &\'static str, pub 源键: &\'static str, pub 点: &\'static [[f64; 2]] }',
    '',
    'pub static WRSK零件: &[零件] = &[',
    零件行.join('\n'),
    '];',
    '',
    'pub static 车削剖面表: &[车削剖面] = &[',
    剖面行.join('\n'),
    '];',
    '',
  ].join('\n');

  /* ---- 落盘 或 校验 ---- */
  const 结果 = [];
  for (const [路径, 内容] of [[文件数据, 数据文件], [文件站点, 站点文件]]) {
    const 新字节 = Buffer.from(内容, 'utf8');
    const 旧字节 = fs.existsSync(路径) ? fs.readFileSync(路径) : null;
    const 一致 = 旧字节 !== null && 旧字节.equals(新字节);
    if (!模式检查) {
      fs.mkdirSync(输出目录, { recursive: true });
      if (!一致) fs.writeFileSync(路径, 新字节);
    }
    结果.push({ 路径, 字节: 新字节.length, 新哈希: sha256(新字节), 旧哈希: 旧字节 ? sha256(旧字节) : null, 一致 });
  }

  /* ---- 报告 ---- */
  const 行 = [];
  const 相对 = p => path.relative(仓库根, p).split(path.sep).join('/');
  行.push('============================================================');
  行.push(模式检查 ? 'WRSK 数据面导出 · --check（只读比对）' : 'WRSK 数据面导出（t198 · S0.2/S0.5/S0.6）');
  行.push('命令      ：node ' + 相对(__filename) + (模式检查 ? ' --check' : ''));
  行.push('读数时刻  ：' + 读数时刻);
  行.push('源（只读）：' + 相对(path.join(JS目录, 'data.js')) + ' SHA256=' + sha256(Buffer.from(源数据, 'utf8')) + ' / ' + Buffer.byteLength(源数据, 'utf8') + ' B');
  行.push('            ' + 相对(path.join(JS目录, 'space.js')) + ' SHA256=' + sha256(Buffer.from(源站点, 'utf8')) + ' / ' + Buffer.byteLength(源站点, 'utf8') + ' B');
  行.push('============================================================');
  行.push('');
  行.push('【顶层声明枚举】depth==0 声明 = ' + 声明.length + ' 个');
  行.push('  17 项 = ' + 十七.join(' / '));
  行.push('  2 派生索引（源里必须是空对象字面量，否则抛错）= ' + 派生在位.join(' / '));
  行.push('');
  行.push('【逐表对照】（口径：条目数／不同值；JS 侧 = 源实读，Rust 侧 = 回读落盘文件）');
  const 回读 = fs.existsSync(文件数据) ? 回读静态表(读文件(文件数据)) : {};
  const 回读站点 = fs.existsSync(文件站点) ? 回读静态表(读文件(文件站点)) : {};
  for (const [名, 形态, 数, 注] of 对照) {
    const 侧 = Object.prototype.hasOwnProperty.call(回读, 名) ? 回读[名] : (名 === 'SYSTEM_PLANETS' || 名 === 'STATION_POS' ? '运行态' : '—');
    行.push('  ' + 名.padEnd(22) + 形态.padEnd(10) + 'JS=' + String(数).padStart(4) + '  Rust=' + String(侧).padStart(4) + '  ' + 注);
  }
  行.push('  ' + 'WRSK零件'.padEnd(22) + '零件[]'.padEnd(10) + 'JS=' + String(零件.length).padStart(4) + '  Rust=' + String(回读站点['WRSK零件'] === undefined ? '—' : 回读站点['WRSK零件']).padStart(4));
  const 按源 = {};
  for (const p of 零件) 按源[p.源] = (按源[p.源] || 0) + 1;
  const 按构建器 = {};
  for (const p of 零件) 按构建器[p.构建器] = (按构建器[p.构建器] || 0) + 1;
  const 文本出现次数 = 出现次数(源站点, /g: '/g);
  const P区出现次数 = 出现次数(P区, /g: '/g);
  const 站内 = 零件.filter(p => p.构建器 === 'buildStation').length;
  行.push('    零件口径 A（源文本出现次数，`g: \'`，全文件）= ' + 文本出现次数 + '（P 区 ' + P区出现次数 + ' ＋ 其它构建器 ' + (文本出现次数 - P区出现次数) + '）');
  行.push('    零件口径 B（buildStation 运行时零件数）= ' + 站内);
  行.push('    零件口径 C（全文件运行时零件数 = 本表条目数）= ' + 零件.length + ' ⇒ 与口径 A 的差 = ' + (零件.length - 文本出现次数) + '（＝循环展开净增：' + (文本出现次数 - 4) + ' 处写法展开成 ' + (文本出现次数 - 4 + 12) + ' 件）');
  行.push('    来源分解：' + Object.entries(按源).map(([k, v]) => k + ' = ' + v).join('；'));
  行.push('    构建器分解：' + Object.entries(按构建器).map(([k, v]) => k + ' = ' + v).join('；'));
  行.push('  ' + '车削剖面表'.padEnd(22) + '剖面[]'.padEnd(10) + 'JS=' + String(剖面行.length).padStart(4) + '  Rust=' + String(回读站点['车削剖面表'] === undefined ? '—' : 回读站点['车削剖面表']).padStart(4));
  for (const [k, v] of 剖面.项) 行.push('    剖面 ' + k.padEnd(8) + ' 点数 = ' + String(v.值.trim().split(/\s+/).length).padStart(3));
  行.push('');
  行.push('【判定面规模】（P-23）表 ' + 对照.length + ' 项（其中记录表 ' + 对照.filter(x => x[1].endsWith('[]')).length + '）＋ 零件表 1 ＋ 剖面表 1 = ' + (对照.length + 2));
  行.push('');
  行.push('【落盘】' + (模式检查 ? '（--check：不写盘）' : ''));
  for (const r of 结果) {
    行.push('  ' + 相对(r.路径) + '  ' + r.字节 + ' B  SHA256=' + r.新哈希);
    行.push('    盘上旧哈希=' + (r.旧哈希 || '（不存在）') + '  判定=' + (r.一致 ? '一致（脚本输出 == 落盘文件）' : (模式检查 ? '不一致 ⇒ **未写盘**（--check 只读；跑不带 --check 即修复）' : '不一致 ⇒ 已重写')));
  }
  行.push('');
  行.push('退出码：' + (模式检查 && 结果.some(r => !r.一致) ? 1 : 0));
  行.push('============================================================');
  console.log(行.join('\n'));

  if (模式检查 && 结果.some(r => !r.一致)) process.exit(1);
}

/* ⚠️ 回读**不能**用上面那套 JS 词法视图：Rust 的**生命周期** `'static` 会被当成 JS 字符串开头。
   改用「Rust 友好」扫描器：只跳过双引号字符串（本产物里没有 char 字面量），其余按 `[ { (` 记深。 */
function 跳字符串(文本, i) {          // 文本[i] === '"' ⇒ 返回结束引号的下一位
  let j = i + 1;
  while (j < 文本.length) {
    if (文本[j] === '\\') { j += 2; continue; }
    if (文本[j] === '"') { j++; break; }
    j++;
  }
  return j;
}
function 数条目_记录(数据) {          // 数据 = 含外层 `[` 与 `]` 的字面量文本 ⇒ depth==2 的 `{` 数
  let d = 0, n = 0;
  for (let i = 0; i < 数据.length; i++) {
    const c = 数据[i];
    if (c === '"') { i = 跳字符串(数据, i) - 1; continue; }
    if (c === '[' || c === '{' || c === '(') { d++; if (c === '{' && d === 2) n++; continue; }
    if (c === ']' || c === '}' || c === ')') d--;
  }
  return n;
}
function 数条目_标量(数据) {          // depth==1 的逗号数 + 1；空数组 ⇒ 0
  let d = 0, n = 0, 有 = false;
  for (let i = 0; i < 数据.length; i++) {
    const c = 数据[i];
    if (c === '"') { 有 = true; i = 跳字符串(数据, i) - 1; continue; }
    if (c === '[' || c === '{' || c === '(') { d++; continue; }
    if (c === ']' || c === '}' || c === ')') { d--; continue; }
    if (d === 1) {
      if (c === ',') n++;
      else if (!/\s/.test(c)) 有 = true;
    }
  }
  return 有 ? n + 1 : 0;
}

/* 回读落盘的 Rust（**独立于发射器**：只按产物文本解析，口径 = 条目数）。
   产物格式写死（本生成器产出）：`pub static 名: &[T] = &[ … ];`（单行或多行，多行者 `];` 独占一行）。 */
function 回读静态表(文本) {
  const 出 = {};
  const 段 = 文本.split('\npub static ');
  for (let k = 1; k < 段.length; k++) {
    const 片 = 段[k];
    const 名m = /^([A-Za-z_\u4e00-\u9fff][A-Za-z0-9_\u4e00-\u9fff]*)/.exec(片);
    if (!名m) continue;
    const 名 = 名m[1];
    let 体;
    const 多行止 = 片.indexOf('\n];');
    if (多行止 >= 0) 体 = 片.slice(0, 多行止);
    else {
      const 单行止 = 片.indexOf(';');
      if (单行止 < 0) throw new Error('回读：未找到静态项结尾：' + 名);
      体 = 片.slice(0, 单行止);
    }
    const 数据起 = 体.lastIndexOf('= &[');
    if (数据起 < 0) throw new Error('回读：未找到数据段：' + 名);
    const 数据 = 体.slice(数据起 + 3);            // 从 `[` 起（含）到片段末尾
    const 标量 = /: &\[(?:&'static )?(?:str|f64)\]/.test(体.slice(0, 数据起));
    出[名] = 标量 ? 数条目_标量(数据) : 数条目_记录(数据);
  }
  // 常量
  const re3 = /pub const ([A-Za-z_\u4e00-\u9fff][A-Za-z0-9_\u4e00-\u9fff]*)[ \t]*:[ \t]*i64[ \t]*=[ \t]*\d+;/g;
  let m3;
  while ((m3 = re3.exec(文本))) 出[m3[1]] = 1;
  return 出;
}

主();
