/* =====================================================================
 * tools/galaxy-db-gen/verify.js —— `data/星域.db` 的**独立核对**（★ `t243`／T-28 `N6b`）
 *
 * 定位：**独立**于 `gen.js` ——
 *   · **自己**再解析一遍 `src/server/star_region_db.rs`（实现方式与 `contract.js` **不同**：
 *     它按 `加载<表>表` **函数块**切分再取块内的 SELECT 与类型注解；`contract.js` 是整文件扫 SELECT 字面）；
 *   · **经 `sqlite3.exe` 只读查询**核对（`AGENTS.md §1` 第 19 条：不得由 DDL 推断运行行为）；
 *   · TOML 单元格用 **Python `tomllib`**（**独立于 Rust `toml` crate 的另一种实现**）做语法与形状校验。
 *
 * 判据（逐条，任一不过 ⇒ **响亮失败**，退出码 3）：
 *   V-1  实际表集合 **恰为** 9 张（`P-23`：判定面规模必须被断言；多一张/少一张都红）
 *   V-2  逐表**列名与顺序** 与代码派生契约**逐列一致**
 *   V-3  逐表**声明类型**（`PRAGMA table_info.type`）与契约类型类一致（INTEGER/REAL/TEXT）
 *   V-4  逐表**可空性**（`notnull`）与契约一致；主键列 == 契约第 1 列
 *   V-5  逐表**行数** == manifest 记载（且 MVP 硬要求：星域=1／星球=2／大陆=2／格子=8192／地形能源消耗=7）
 *   V-6  **引用抽查**（LEFT JOIN 孤儿数必须为 0）：格子→大陆／大陆→星球／星球→星域／事件→大陆／事件→事件链／
 *        事件链节点→事件链／事件链节点→事件／剧情节点→星球／剧情节点→大陆／格子→事件
 *   V-7  **字面值集合**：`格子.地形类型` 与 `地形能源消耗.地形类型` ⊆ 7 个地形（取自代码）且**每种至少 1 行**；
 *        `事件.事件类型` ⊆ 4 个事件类型（取自代码）
 *   V-8  格子**覆盖与唯一性**：坐标 ∈ [0,64)×[0,64)、`(所属大陆id,x,y)` 全局唯一、行数 = Σ大陆面积
 *   V-9  TOML 单元格（星球.解锁条件／事件.事件数据／事件链节点.前置节点id列表／前置选择条件／
 *        剧情节点.触发条件／对话序列／后续效果／前置节点id列表）**语法可解析** 且**形状**符合 serde 结构
 *   V-10 `manifest.json`：种子/版本为固定常量；`数据库.SHA256` == 文件实算；`字节` == 文件大小；`各表行数` == 实读
 *
 * `--control`（**判别力对照**；全部在**副本**上做，绝不碰交付物）：
 *   C-1 删一列（副本）⇒ 必须红（V-2）
 *   C-2 删一行并同步改写清单（副本 + 副本清单）⇒ 必须红（V-5）
 *   C-3 把一行地形改成不存在的字面值并同步清单 ⇒ 必须红（V-7）
 *   C-4 只改 manifest 里的 SHA256 **一个 hex 字符**（针对**真库**）⇒ 必须红（V-10）
 *   外加 C-5：正常态必须**绿**（否则上面那些"红"没有判别力）
 * 退出码：0 = 全过（或对照全部符预期）；3 = **响亮失败**；1 = 用法错。
 * ===================================================================== */
'use strict';

const fs = require('fs');
const path = require('path');
const crypto = require('crypto');
const { spawnSync } = require('child_process');
const C = require('./contract.js');
const S = require('./sqlite.js');           // ★ 唯一 SQL 调用层（文件式 SQL；中文库名走 ASCII 别名）

const HERE = __dirname;
const 仓库根 = path.join(HERE, '..', '..');
const RS = path.join(仓库根, 'src', 'server', 'star_region_db.rs');
const TYPES = path.join(仓库根, 'src', 'common', 'types.rs');
const 默认库 = path.join(仓库根, 'data', '星域.db');
const 默认清单 = path.join(仓库根, 'data', '星域.db.manifest.json');
const 临时目录 = path.join(HERE, '.verify-tmp');
const 临时出 = path.join(临时目录, 'out.txt');
const 临时JSON = path.join(临时目录, 'toml.json');
const 临时PY = path.join(临时目录, 'toml_check.py');
const 大陆边长 = 64;
const 期望种子 = 20260913;

const sha256 = (b) => crypto.createHash('sha256').update(b).digest('hex');
const 引 = C.引;

const 找sqlite3 = S.找sqlite3;

/** 只读查询（实现见唯一调用层 `sqlite.js`；中文库名自动走 ASCII 硬链接别名）。 */
const 查询 = S.查询;

/* ---------- ① 自己的契约解析（与 contract.js 不同实现） ---------- */
function 自解析契约() {
  const 源 = fs.readFileSync(RS, 'utf8');
  const 起点 = [...源.matchAll(/fn\s+加载([^\s(]+)表\s*\(/g)].map((m) => ({ 表: m[1], 起: m.index }));
  起点.push({ 表: null, 起: 源.length });
  const 出 = [];
  for (let i = 0; i < 起点.length - 1; i++) {
    const 表 = 起点[i].表;
    if (C.期望表.indexOf(表) < 0) { continue; }
    const 体 = 源.slice(起点[i].起, 起点[i + 1].起);
    const sel = 体.match(/prepare\(\s*"SELECT\s+([^"]+?)\s+FROM\s+[^"]+"\s*\)/s);
    if (!sel) { throw new Error('函数块里找不到 SELECT：加载' + 表 + '表'); }
    const 列名 = sel[1].split(',').map((s) => s.trim()).filter(Boolean);
    const 类型 = new Map();
    for (const m of 体.matchAll(/let\s+[^:：]+:\s*([A-Za-z0-9_]+(?:\s*<[^>]*>)?)\s*=\s*行\.get\((\d+)\)/g)) {
      类型.set(Number(m[2]), m[1].trim());
    }
    const 列 = 列名.map((名, 序) => {
      const t = 类型.get(序);
      if (!t) { throw new Error('第 ' + 序 + ' 列缺类型注解：' + 表 + '.' + 名); }
      const { 亲和, 可空 } = C.类型映射(t);
      return { 序, 名, 亲和, 可空, rust类型: t };
    });
    出.push({ 表, 主键: 列[0].名, 列 });
  }
  if (出.length !== C.期望表.length) { throw new Error('自解析契约表数 ' + 出.length + ' ≠ ' + C.期望表.length); }
  return 出;
}

/** 从 `types.rs` 取「文中真实命名」（`AGENTS.md §1` 第 20 条：词表必须取自被判定对象）。 */
function 取枚举字面(枚举名) {
  const 源 = fs.readFileSync(TYPES, 'utf8');
  const m = 源.match(new RegExp('enum\\s+' + 枚举名 + '\\s*\\{([\\s\\S]*?)\\}'));
  if (!m) { throw new Error('找不到枚举：' + 枚举名); }
  return [...m[1].matchAll(/^\s*([^\s,()]+)\s*(?:\([^)]*\))?\s*,/gm)].map((x) => x[1]).filter(Boolean);
}

/* ---------- ② 检查主体 ---------- */
function 跑检查(EXE, { db, 清单路径 }) {
  const 契约 = 自解析契约();
  const 失败 = [];
  const 通过 = [];
  const 记 = (ok, 编号, 说明, 证据) => {
    (ok ? 通过 : 失败).push(编号 + ' ' + 说明 + '   — ' + 证据);
  };
  const 清单 = JSON.parse(fs.readFileSync(清单路径, 'utf8'));

  // V-1 表集合恰为 9 张
  const 表集 = 查询(EXE, db, "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name", 'json');
  const 实际表 = JSON.parse(表集.出 || '[]').map((r) => r.name).sort();
  const 期望表 = C.期望表.slice().sort();
  记(JSON.stringify(实际表) === JSON.stringify(期望表), 'V-1', '实际表集合恰为 9 张（规模断言）',
    '实际 ' + 实际表.length + ' 张：' + 实际表.join('、') + (JSON.stringify(实际表) === JSON.stringify(期望表) ? '' : '｜★ 期望：' + 期望表.join('、')));

  for (const t of 契约) {
    // V-2/V-3/V-4 列表/类型/可空性/主键
    const ti = 查询(EXE, db, 'PRAGMA table_info(' + 引(t.表) + ')', 'json');
    const 行 = JSON.parse(ti.出 || '[]');
    const 名序 = 行.map((r) => r.name);
    记(JSON.stringify(名序) === JSON.stringify(t.列.map((c) => c.名)), 'V-2', t.表 + ' 列名与顺序逐列一致',
      '实际 ' + 名序.join(',') + (JSON.stringify(名序) === JSON.stringify(t.列.map((c) => c.名)) ? '' : '｜★ 期望 ' + t.列.map((c) => c.名).join(',')));
    const 型错 = 行.filter((r, i) => t.列[i] && String(r.type).toUpperCase() !== t.列[i].亲和).map((r) => r.name + ':' + r.type);
    记(型错.length === 0, 'V-3', t.表 + ' 声明类型与契约类型类一致', 型错.length ? '★ ' + 型错.join('、') : 行.map((r) => r.name + '=' + r.type).join(' '));
    // ★ SQLite 语义（**实跑**得来）：`INTEGER PRIMARY KEY` 是 rowid 的别名 ⇒ `PRAGMA table_info.notnull` 对它**报 0**，
    //   即便该列语义上非空。故**主键列不参与可空性比对**，只断言「它就是主键」（否则会把正确的库判红 —— 那是判据错，不是产物错）。
    const 空错 = 行.filter((r, i) => t.列[i] && r.pk !== 1 && (r.notnull === 1) === t.列[i].可空).map((r) => r.name);
    const 主键列 = 行.filter((r) => r.pk === 1).map((r) => r.name);
    const 主键行 = 行.find((r) => r.pk === 1);
    记(空错.length === 0 && 主键列.length === 1 && 主键列[0] === t.主键, 'V-4', t.表 + ' 非主键列可空性 ＋ 主键列一致',
      '非主键可空不符 ' + JSON.stringify(空错) + '｜主键 ' + JSON.stringify(主键列) + '（期望 ' + t.主键 +
      '，其 notnull=' + (主键行 ? 主键行.notnull : '?') + '〔INTEGER PRIMARY KEY 的 rowid 别名语义，实测〕）');

    // V-5 行数 == manifest
    const c = 查询(EXE, db, 'SELECT COUNT(*) AS n FROM ' + 引(t.表), 'json');
    const n = JSON.parse(c.出 || '[{"n":null}]')[0].n;
    记(清单.各表行数[t.表] === n, 'V-5', t.表 + ' 行数 == manifest', '实测 ' + n + '｜manifest ' + 清单.各表行数[t.表]);
  }

  // V-5b MVP 硬要求
  const 硬 = { 星域: 1, 星球: 2, 大陆: 2, 格子: 2 * 大陆边长 * 大陆边长, 地形能源消耗: 7 };
  for (const [表, 期望] of Object.entries(硬)) {
    const n = JSON.parse(查询(EXE, db, 'SELECT COUNT(*) AS n FROM ' + 引(表), 'json').出)[0].n;
    记(n === 期望, 'V-5b', 'MVP 行数要求 ' + 表 + ' = ' + 期望, '实测 ' + n);
  }

  // V-6 引用抽查（孤儿数必须为 0）
  const 引用 = [
    ['格子.所属大陆id → 大陆', 'SELECT COUNT(*) AS n FROM 格子 a LEFT JOIN 大陆 b ON a.所属大陆id=b.大陆id WHERE b.大陆id IS NULL'],
    ['大陆.所属星球id → 星球', 'SELECT COUNT(*) AS n FROM 大陆 a LEFT JOIN 星球 b ON a.所属星球id=b.星球id WHERE b.星球id IS NULL'],
    ['星球.所属星域id → 星域', 'SELECT COUNT(*) AS n FROM 星球 a LEFT JOIN 星域 b ON a.所属星域id=b.星域id WHERE b.星域id IS NULL'],
    ['事件.所属大陆id → 大陆', 'SELECT COUNT(*) AS n FROM 事件 a LEFT JOIN 大陆 b ON a.所属大陆id=b.大陆id WHERE b.大陆id IS NULL'],
    ['事件.所属事件链id → 事件链（非空时）', 'SELECT COUNT(*) AS n FROM 事件 a LEFT JOIN 事件链 b ON a.所属事件链id=b.事件链id WHERE a.所属事件链id IS NOT NULL AND b.事件链id IS NULL'],
    ['事件链节点.所属事件链id → 事件链', 'SELECT COUNT(*) AS n FROM 事件链节点 a LEFT JOIN 事件链 b ON a.所属事件链id=b.事件链id WHERE b.事件链id IS NULL'],
    ['事件链节点.关联事件id → 事件', 'SELECT COUNT(*) AS n FROM 事件链节点 a LEFT JOIN 事件 b ON a.关联事件id=b.事件id WHERE b.事件id IS NULL'],
    ['剧情节点.所属星球id → 星球', 'SELECT COUNT(*) AS n FROM 剧情节点 a LEFT JOIN 星球 b ON a.所属星球id=b.星球id WHERE b.星球id IS NULL'],
    ['剧情节点.所属大陆id → 大陆（非空时）', 'SELECT COUNT(*) AS n FROM 剧情节点 a LEFT JOIN 大陆 b ON a.所属大陆id=b.大陆id WHERE a.所属大陆id IS NOT NULL AND b.大陆id IS NULL'],
    ['格子.事件id → 事件（非空时）', 'SELECT COUNT(*) AS n FROM 格子 a LEFT JOIN 事件 b ON a.事件id=b.事件id WHERE a.事件id IS NOT NULL AND b.事件id IS NULL'],
  ];
  for (const [名, sql] of 引用) {
    const n = JSON.parse(查询(EXE, db, sql, 'json').出)[0].n;
    记(n === 0, 'V-6', '引用抽查无孤儿：' + 名, '孤儿行数 = ' + n);
  }

  // V-7 字面值集合（取自代码）
  const 地形集 = 取枚举字面('地形类型');
  const 事件集 = 取枚举字面('事件类型');
  for (const [列, 表, 集合] of [['地形类型', '格子', 地形集], ['地形类型', '地形能源消耗', 地形集], ['事件类型', '事件', 事件集]]) {
    const r = 查询(EXE, db, 'SELECT ' + 引(列) + ' AS v, COUNT(*) AS n FROM ' + 引(表) + ' GROUP BY 1 ORDER BY 1', 'json');
    const 分组 = JSON.parse(r.出 || '[]');
    const 非法 = 分组.filter((g) => 集合.indexOf(g.v) < 0).map((g) => g.v);
    const 缺失 = 集合.filter((v) => !分组.some((g) => g.v === v));
    const 要求全覆盖 = (表 === '地形能源消耗');
    记(非法.length === 0 && (!要求全覆盖 || 缺失.length === 0), 'V-7', 表 + '.' + 列 + ' 字面值合法' + (要求全覆盖 ? '且覆盖全部 ' + 集合.length + ' 种' : ''),
      '取值 ' + 分组.map((g) => g.v + '×' + g.n).join(' ') + '｜非法 ' + JSON.stringify(非法) + '｜缺失 ' + JSON.stringify(缺失));
  }

  // V-8 格子覆盖与唯一性
  const 越界 = JSON.parse(查询(EXE, db, 'SELECT COUNT(*) AS n FROM 格子 WHERE x坐标<0 OR x坐标>=' + 大陆边长 + ' OR y坐标<0 OR y坐标>=' + 大陆边长, 'json').出)[0].n;
  const 唯一 = JSON.parse(查询(EXE, db, 'SELECT COUNT(*) AS n FROM (SELECT DISTINCT 所属大陆id, x坐标, y坐标 FROM 格子)', 'json').出)[0].n;
  const 总格 = JSON.parse(查询(EXE, db, 'SELECT COUNT(*) AS n FROM 格子', 'json').出)[0].n;
  const 面积 = JSON.parse(查询(EXE, db, 'SELECT COALESCE(SUM(宽度*高度),0) AS n FROM 大陆', 'json').出)[0].n;
  记(越界 === 0 && 唯一 === 总格 && 总格 === 面积, 'V-8', '格子坐标合法、坐标三元组唯一、行数 = Σ大陆面积',
    '越界 ' + 越界 + '｜唯一 ' + 唯一 + '/总 ' + 总格 + '｜Σ面积 ' + 面积);

  // V-9 TOML 单元格（导出 → Python tomllib 独立校验）
  const TOML列 = [
    ['星球', '星球id', '解锁条件', { 形状: '前置星球' }],
    ['事件', '事件id', '事件数据', { 形状: '任意表' }],
    ['事件链节点', '节点id', '前置节点id列表', { 形状: 'ids' }],
    ['事件链节点', '节点id', '前置选择条件', { 形状: '任意表' }],
    ['剧情节点', '节点id', '触发条件', { 形状: '单键枚举', 集合: 取枚举字面('触发条件') }],
    ['剧情节点', '节点id', '对话序列', { 形状: '对话' }],
    ['剧情节点', '节点id', '后续效果', { 形状: '效果', 集合: 取枚举字面('后续效果') }],
    ['剧情节点', '节点id', '前置节点id列表', { 形状: 'ids' }],
  ];
  const 导出 = {};
  for (const [表, 主键, 列, 期望形状] of TOML列) {
    const r = 查询(EXE, db, 'SELECT ' + 引(主键) + ' AS pk, ' + 引(列) + ' AS v FROM ' + 引(表), 'json');
    导出[表 + '.' + 列] = { 期望: 期望形状, 行: JSON.parse(r.出 || '[]') };
  }
  fs.mkdirSync(临时目录, { recursive: true });
  fs.writeFileSync(临时JSON, JSON.stringify(导出), 'utf8');
  fs.writeFileSync(临时PY, `import json,sys,tomllib
d=json.load(open(sys.argv[1],encoding='utf-8'))
失效=[]; 检查=0; 空串=0
for 键,包 in d.items():
    形=包['期望']
    for r in 包['行']:
        v=r['v']; 检查+=1
        if v=='':
            空串+=1
            if 形['形状'] not in ('前置星球','ids','任意表','单键枚举'):
                失效.append(f"{键}#{r['pk']}: 空串不被该列形状允许")
            continue
        try: o=tomllib.loads(v)
        except Exception as e: 失效.append(f"{键}#{r['pk']}: TOML 语法错 {e}"); continue
        if not isinstance(o,dict): 失效.append(f"{键}#{r['pk']}: 顶层不是表"); continue
        s=形['形状']
        if s=='前置星球': 失效+=[] if (set(o)=={'前置星球'} and isinstance(o['前置星球'],list)) else [f"{键}#{r['pk']}: 形状不符"]
        elif s=='ids': 失效+=[] if (set(o)=={'ids'} and all(isinstance(x,int) for x in o['ids'])) else [f"{键}#{r['pk']}: 形状不符 {list(o)}"]
        elif s=='单键枚举':
            失效+=[] if (len(o)==1 and list(o)[0] in 形['集合']) else [f"{键}#{r['pk']}: 变体名不在 {形['集合']}：{list(o)}"]
        elif s=='对话':
            ok = set(o)=={'对话'} and isinstance(o['对话'],list) and all(isinstance(x,dict) and set(x)=={'说话者','文本'} for x in o['对话'])
            失效+=[] if ok else [f"{键}#{r['pk']}: 对话形状不符"]
        elif s=='效果':
            ok = set(o)=={'效果'} and isinstance(o['效果'],list) and all(isinstance(x,dict) and '类型' in x and x['类型'] in 形['集合'] for x in o['效果'])
            失效+=[] if ok else [f"{键}#{r['pk']}: 效果形状不符 {o.get('效果')}"]
print('tomllib 校验完成：单元格 %d，失效 %d' % (检查, len(失效)))
open(sys.argv[2],'w',encoding='utf-8').write(json.dumps({'检查单元格':检查,'空串单元格':空串,'失效':失效},ensure_ascii=False,indent=1))
`);
  const 报告 = 临时PY + '.report.json';
  const py2 = spawnSync('python', [临时PY, 临时JSON, 报告], {
    stdio: ['ignore', 'ignore', 'inherit'],
    env: Object.assign({}, process.env, { PYTHONIOENCODING: 'utf-8' }),
  });
  let py判 = null;
  try { py判 = JSON.parse(fs.readFileSync(报告, 'utf8')); } catch (e) { py判 = null; }
  记(py2.status === 0 && py判 && py判.失效.length === 0 && py判.检查单元格 > 0, 'V-9',
    'TOML 单元格可用 Python tomllib 独立解析且形状符合 serde 结构（判定面 = ' + Object.keys(导出).length + ' 列）',
    py判 ? ('单元格 ' + py判.检查单元格 + '（空串 ' + py判.空串单元格 + '）｜失效 ' + py判.失效.length + (py判.失效.length ? '：' + py判.失效.join('；') : ''))
      : ('★ python 校验未产出可读报告（退出码 ' + py2.status + '）'));

  // V-10 manifest 自洽
  const buf = fs.readFileSync(db);
  const 实算 = sha256(buf);
  记(清单.数据库 && 清单.数据库.SHA256 === 实算, 'V-10a', 'manifest 的 SHA256 == 文件实算', (清单.数据库 ? 清单.数据库.SHA256.slice(0, 32) : '缺失') + '… vs ' + 实算.slice(0, 32) + '…');
  记(清单.数据库 && 清单.数据库.字节 === buf.length, 'V-10b', 'manifest 的字节数 == 文件大小', (清单.数据库 ? 清单.数据库.字节 : '?') + ' vs ' + buf.length);
  记(清单.种子 === 期望种子 && typeof 清单.版本 === 'string' && 清单.版本.length > 0, 'V-10c', 'manifest 记录种子（==' + 期望种子 + '）与版本', '种子 ' + 清单.种子 + '｜版本 ' + 清单.版本);
  const 现役列数 = Object.fromEntries(契约.map((t) => [t.表, t.列.length]));
  const 排序串 = (o) => JSON.stringify(Object.keys(o || {}).sort().map((k) => k + '=' + o[k]));
  记(排序串(清单.表列数) === 排序串(现役列数), 'V-10d', 'manifest 的逐表列数 == 契约列数（口径 = 按表名排序后逐表比对）',
    'manifest ' + 排序串(清单.表列数) + '｜契约 ' + 排序串(现役列数));

  return { 失败, 通过, 契约 };
}

function 打印并判定(结果, 标题) {
  console.log('=== ' + 标题 + ' ===');
  for (const s of 结果.通过) { console.log('  [PASS] ' + s); }
  for (const s of 结果.失败) { console.log('  [FAIL] ' + s); }
  const 规模 = 结果.通过.length + 结果.失败.length;
  console.log('');
  console.log('判定面规模（通过的判据数，P-23）= ' + 规模 + '（PASS ' + 结果.通过.length + ' ／ FAIL ' + 结果.失败.length + '）');
  return 结果.失败.length === 0;
}

/* ---------- 主流程 ---------- */
function 主流程(EXE) {
  console.log('=== `verify.js`：独立核对 `data/星域.db`（sqlite3 只读 ＋ Python tomllib 独立 TOML）===');
  const 结果 = 跑检查(EXE, { db: 默认库, 清单路径: 默认清单 });
  const 绿 = 打印并判定(结果, '核对结果');
  console.log('结论：' + (绿 ? '**全部通过**（exit 0）' : '★ **响亮失败**（exit 3）'));
  process.exitCode = 绿 ? 0 : 3;
}

/* ---------- 判别力对照（只在副本上动刀） ---------- */
function 对照(EXE) {
  console.log('=== `verify.js --control`：判别力对照（改一处 ⇒ 必须红；全部在**副本**上做）===');
  fs.mkdirSync(临时目录, { recursive: true });
  const 结果 = [];
  const 绿 = (r) => r.失败.length === 0;
  // C-5 正常态必须绿
  const 正常 = 跑检查(EXE, { db: 默认库, 清单路径: 默认清单 });
  结果.push(['C-5 ★ 正常态（真库 ＋ 真清单）必须 **绿**', 绿(正常), 'FAIL 数 = ' + 正常.失败.length]);
  const 改清单 = (体, 覆盖) => {
    const o = JSON.parse(JSON.stringify(体));
    if (覆盖) { 覆盖(o); }
    return o;
  };
  const 造副本 = (名, sql) => {
    const p = path.join(临时目录, 名);
    if (fs.existsSync(p)) { fs.rmSync(p); }
    if (!sql) { fs.copyFileSync(默认库, p); return p; }
    const r = S.改副本(EXE, 默认库, sql);            // ★ ASCII 副本 + 文件式 SQL（见 sqlite.js 文件头 ①②）
    if (r.状态 !== 0) { throw new Error('副本改动失败：' + sql); }
    fs.renameSync(r.路径, p);
    return p;
  };
  const 同步清单 = (db, 名, 覆盖) => {
    const buf = fs.readFileSync(db);
    const 表集 = C.期望表;
    const 行数 = {};
    for (const t of 表集) { 行数[t] = JSON.parse(查询(EXE, db, 'SELECT COUNT(*) AS n FROM ' + 引(t), 'json').出)[0].n; }
    const 原 = JSON.parse(fs.readFileSync(默认清单, 'utf8'));
    const 新 = 改清单(原, (o) => { o.数据库 = { 路径: 'data/星域.db', 字节: buf.length, SHA256: sha256(buf) }; o.各表行数 = 行数; if (覆盖) { 覆盖(o); } });
    const p = path.join(临时目录, 名);
    fs.writeFileSync(p, JSON.stringify(新, null, 2) + '\n', 'utf8');
    return p;
  };
  // C-1 删一列
  {
    const db = 造副本('c1.db', 'ALTER TABLE "格子" DROP COLUMN "高度";');
    const 清 = 同步清单(db, 'c1.json');
    const r = 跑检查(EXE, { db, 清单路径: 清 });
    结果.push(['C-1 ★ 删一列（`格子.高度`）⇒ 必须红（V-2 列存在性）', !绿(r) && r.失败.some((s) => s.startsWith('V-2')), 'FAIL 数 = ' + r.失败.length + '｜' + (r.失败[0] || '').slice(0, 90)]);
  }
  // C-2 删一行（清单同步 ⇒ 规模判据必须抓住）
  {
    const db = 造副本('c2.db', 'DELETE FROM "格子" WHERE "格子id"=1;');
    const 清 = 同步清单(db, 'c2.json');
    const r = 跑检查(EXE, { db, 清单路径: 清 });
    结果.push(['C-2 ★ 删一行 `格子`（清单已同步）⇒ 必须红（V-5b MVP 规模）', !绿(r) && r.失败.some((s) => s.startsWith('V-5b')), 'FAIL 数 = ' + r.失败.length + '｜' + (r.失败[0] || '').slice(0, 90)]);
  }
  // C-3 改成不存在的字面值
  {
    const db = 造副本('c3.db', 'UPDATE "格子" SET "地形类型"=\'熔岩\' WHERE "格子id"=1;');
    const 清 = 同步清单(db, 'c3.json');
    const r = 跑检查(EXE, { db, 清单路径: 清 });
    结果.push(['C-3 ★ 改一行地形为不存在字面值（清单已同步）⇒ 必须红（V-7 字面值集合）', !绿(r) && r.失败.some((s) => s.startsWith('V-7')), 'FAIL 数 = ' + r.失败.length + '｜' + (r.失败[0] || '').slice(0, 90)]);
  }
  // C-4 manifest 的 SHA256 改一个 hex 字符（针对真库）
  {
    const 原 = JSON.parse(fs.readFileSync(默认清单, 'utf8'));
    const s = 原.数据库.SHA256;
    const 新串 = (s[0] === 'a' ? 'b' : 'a') + s.slice(1);          // 只动 1 个 hex 字符
    const p = 改清单(原, (o) => { o.数据库.SHA256 = 新串; });
    const 路径 = path.join(临时目录, 'c4.json');
    fs.writeFileSync(路径, JSON.stringify(p, null, 2) + '\n', 'utf8');
    const r = 跑检查(EXE, { db: 默认库, 清单路径: 路径 });
    结果.push(['C-4 ★ manifest 的 SHA256 改 1 个 hex 字符 ⇒ 必须红（V-10a）', !绿(r) && r.失败.some((s) => s.startsWith('V-10a')), 'FAIL 数 = ' + r.失败.length + '｜' + (r.失败[0] || '').slice(0, 90)]);
  }
  for (const 尾 of ['c1.db', 'c1.json', 'c2.db', 'c2.json', 'c3.db', 'c3.json', 'c4.json']) {
    const p = path.join(临时目录, 尾);
    if (fs.existsSync(p)) { fs.rmSync(p); }
  }
  fs.rmSync(临时目录, { recursive: true, force: true });
  let 失败 = 0;
  for (const [名, ok, 证] of 结果) { if (!ok) { 失败++; } console.log('  [' + (ok ? 'PASS' : 'FAIL') + '] ' + 名 + '   — ' + 证); }
  console.log('');
  console.log('对照汇总：' + (失败 === 0 ? '**PASS**（正常态绿；删列/删行/坏字面值/坏哈希 各自被点名的判据抓住）' : '★ **FAIL**（' + 失败 + ' 条）'));
  console.log('★ 副本与临时目录已清理：' + (fs.existsSync(临时目录) ? '**否**（残留！）' : '是'));
  process.exitCode = 失败 === 0 ? 0 : 3;
}

const 参 = process.argv.slice(2);
/* ★ `t256` **根治**：本脚本的临时目录 `.verify-tmp/` 原先只在 `--control` 分支末尾清，
 *   而**主流程（默认运行）不清** ⇒ 实测每跑一次 `node verify.js` 都留下 `.verify-tmp/`（3 个文件：
 *   `toml.json`／`toml_check.py`／`toml_check.py.report.json`）⇒ 改为**进程退出时自动清**。 */
process.on('exit', () => { try { fs.rmSync(临时目录, { recursive: true, force: true }); } catch (e) { /* 忽略 */ } });
try {
  const EXE = 找sqlite3();
  if (参.indexOf('--control') >= 0) { 对照(EXE); }
  else if (参.length && !/^--/.test(参[0])) { console.log('用法：node verify.js ｜ --control'); process.exitCode = 1; }
  else { 主流程(EXE); }
} catch (e) {
  console.log('★ 响亮失败：' + e.message);
  process.exitCode = 3;
}
