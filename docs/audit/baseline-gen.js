#!/usr/bin/env node
'use strict';
/* ============================================================================
   docs/audit/baseline-gen.js —— 被审文件的**机器可读基线**生成器 / 校验器
   ----------------------------------------------------------------------------
   来历（t83 / 来源 = `docs/audit/05-波次一收口与续做清单.md` §B 组 B-9）：
     本波反复出现同一个病 —— **没有基线就没有 diff**：
       · `C-1`：`AGENTS.md` / `决策记录（已定稿）.md` 的「P-11~P-16 一字未改」
         **无法用历史快照证明**（两文件不在 git HEAD）；
       · `t76b` **记账 A**：变更集只能记「**作者自述、不可 diff 复验**」。
     ⇒ 本文件给**被审文件**建一份基线，此后"一字未改 / 变更集"即可 **diff 复验**。
       与 **P-20（锚的唯一形式：只有 SHA256 是锚；不登记行号）** 同族。

   用法（工作目录 = 仓库根；一律 stdout，**不加管道**）：
     node docs/audit/baseline-gen.js                  # 生成/覆盖 docs/audit/00-baseline.sha256
     node docs/audit/baseline-gen.js --stdout         # 只把基线打到 stdout，不写文件
     node docs/audit/baseline-gen.js --check          # 对现有树逐项比对；有差异 ⇒ 退出码 1
     node docs/audit/baseline-gen.js --selfcheck      # 连扫两次并**逐位比较**（确定性自证）
     node docs/audit/baseline-gen.js --selfcheck --samples 3 --interval 45
                                                      # 按**冻结判据**产出跨时间采样读数（N≥3、SEC≥45）
     node docs/audit/baseline-gen.js --check --root <dir> --sub <relpath前缀>
                                                      # 在**私有副本**上校验（不动真文件）
     node docs/audit/baseline-gen.js --check --base <path>
                                                      # 读**另一份基线**（私有副本上做判别力对照；不动真基线）
     node docs/audit/baseline-gen.js --out <path>     # 换输出路径（配默认模式；可把基线写到私有副本）

   退出码：0 = 一致 / 成功；1 = **条目差异**（changed/missing/added）或两次扫描不一致（--selfcheck）；
           **3 = 元信息失配**（B-17 生成器自哈希不符 / B-18 头部声明条目数不符 /
                ★ t3 判定面规模收缩：`COVERAGE-SHRINK` / `ENTRIES-SHRINK`）——
               与 exit 1 **独立**，便于把"内容变了"与"头部声明漂了/不是本生成器产的"分开判；
           2 = 用法或 IO 错误（含"生成模式下覆盖清单里有文件缺失"）。
           **优先级**：元信息失配(3) > 条目差异(1)；两者同时存在 ⇒ 返回 **3**，且**两侧读数都打印**。
   ★ 只读保证：本脚本对**被扫描文件**只做 readFileSync/readdir/stat；唯一的写入目标是
     输出文件（默认 `docs/audit/00-baseline.sha256`），且它**不在**覆盖范围内（自引用）。
   ★★ **验证侧只读纪律（t107 定稿；务必遵守）**：
     `--selfcheck` / `--check` / `--stdout` **三种都只读**；
     **无参数默认模式 = 写盘**（重写基线）⇒ 会**移动锚点**（按 P-14① 令在跑轮 verdict 作废），
     且加固前若覆盖目录内恰有瞬态文件，**内容**也会变。⇒ **验证禁用默认模式**。
   ★★ 已知边界（t83 现场实测，务必写明，别让下一个人踩）：
     基线是**当时值**快照。若被审文件**正被别的进程写**（本波实测：`wrsk/tetra-smooth/README.md`
     在一次 `[GEN]` 与紧随的 `--check` 之间从 15002 B 变成 22056 B），则：
       ① `--check` 会**如实报 CHANGED**（这是设计意图，不是缺陷）；
       ② `fs.writeFileSync` **不是原子写** ⇒ 扫描有可能读到**半写状态**（半写也会被如实记为一条条目）。
     缓解：生成/校验前先确认**无在跑写者**；出现 CHANGED 时先定位是"真变更"还是"移动中/半写"，
     移动中重跑一次即可。`--selfcheck` 就是用来暴露这一点的。

   ★★★ t107 根因加固：**瞬态类静默排除**（语义只收窄，不放松）
     缺口（`t93-self.tmp` 现场暴露，t107 的 A 段实测复现）：原先 `[EXCLUDE]` 段把**逐条排除路径
     与总条数**都写进**文件本体** ⇒ 任何写者在覆盖目录里留一个临时文件，就会让**渲染文本/基线文件哈希**
     随无关垃圾变动（实测：放一个 `.tmp` ⇒ 渲染 12140 → 12220 B、sha 变）。
     ⇒ 现改为：**瞬态类**（`.tmp` / `.log` / `.bak` / `~$*` / `*.swp`）**静默排除** ——
       文件本体**不逐条列举、也不出现其条数**；其条数只印在 **stdout** 的 `[GEN] excluded-transient=`。
     ⇒ **非瞬态类**（如两个 `.txt` 产物）**保留逐条列举**（其路径是静态的；"新 `.txt` 出现"是
       **应当被检出的合法变更**），但**不再打印会随扫描结果变化的合计条数**。
     ⇒ 结果：**基线文本 = 条目集的纯函数**（瞬态垃圾不进文件）。

   ★★★ t122 整改（B-17 ＋ B-18）：**把"谁生成的/声明了多少条"也纳入机器校验**
     · **B-17 生成器自锚**：生成时在基线头部写一行 `# generator-sha256=<hex>`（**生成器自身**哈希）；
       `--check` **显式读取该行**并与**运行中生成器**的自哈希比对 ⇒ 不一致印
       `[CHECK] generator-mismatch` 并返回 **退出码 3**。
       解决：此前"基线是哪个版本的工具产的"无从机器判定（工具自身不在锚链内）。
     · **B-18 头部条目数机器校验**：`--check` 把头部散文 `本基线共 N 条` 与 `parsed.map.size` 比对 ⇒
       不一致印 `[CHECK] count-mismatch` 并返回 **退出码 3**。
       解决：`parseBaseline` 跳过 `#`/`[` 行 ⇒ 头部散文与机器状态**可静默漂移**（改 N 不报错）。
     · **向后兼容（必须保持）**：基线头部**没有** `generator-sha256` 行（旧基线）⇒
       印 `[CHECK] WARN generator-sha256 未登记（旧基线，向后兼容 ⇒ 不判 fail）`，**退出码不受影响**；
       头部无条目数声明时同理 WARN。⇒ **旧基线仍可 `--check`**（不因本整改被"锁死"）。
     · **只读性未被破坏**：新增逻辑全在 `--check` 分支内；`--check` / `--selfcheck` / `--stdout`
       三条路径依旧**结构性不写盘**（唯一 `fs.writeFileSync` 仍在默认生成分支内）。
   ★★★ t3 整改（波次 11 封口批；主上已批准立案）：**覆盖集扩容 ＋ 判定面规模预注册（P-23）**
     缺口（波次 9 收口 `docs/audit/05 §7.192⑫` 登记）：覆盖集是**硬编码清单** ⇒ 波次 8~11 的**新载体
     不在判定面内**（当场实测：`96-`/`97-`/`99-`/`101-`/`102-`/`103-` 命中行各 `0`）⇒ **被写坏时 `--check` 检不出**。
     · **COVERAGE 扩容（只新增；既有 `13` 个条目的文本与顺序一字未动，`P-20` 历史不删）**：见 `COVERAGE` 注释块。
     · **EXT 白名单增补 `.rs`**：波次 7~11 的探针（`examples/*.rs`）与实现（`src/render/*.rs`）是 `.rs`；
       不增补则上述**目录条目扫不进任何文件**（`.rs` 会落进"非瞬态排除项"而**不入基线**）。
       ★ 实测（开工当场）：既有覆盖目录内 `.rs` = `0` 件（`wrsk/**` 递归 `0`）⇒ 该扩宽
       **不改变既有任一条目的成员资格**（控制臂 = 同一**冻结副本**上跑新旧两版生成器，条目集逐位相同）。
     · **判定面规模预注册（`P-23`）**：`COVERAGE_MIN`（覆盖清单**条数**下界）＋ `ENTRIES_MIN`
       （纳入基线的**文件路径条数**下界）⇒ **规模小于预注册值 ⇒ 响亮失败**（回显实际/预注册，
       打印 `COVERAGE-SHRINK` / `ENTRIES-SHRINK`，返回 **退出码 3**）。确需收缩 ⇒ **必须**就地改写
       这两个常量**并在本段登记「收缩项清单 / 理由 / 批准者」**（**不得静默**；未登记即当缺陷处理）。
     · **判定面规模只印 stdout**；**不得**写入基线本体（自指处置：保持"基线文本 = 条目集的纯函数"）。
   ============================================================================ */

const fs = require('fs');
const path = require('path');
const crypto = require('crypto');

const ROOT = path.resolve(__dirname, '..', '..');          // 仓库根（脚本位于 docs/audit/）
const OUT_DEFAULT = 'docs/audit/00-baseline.sha256';
const ROOT_AGENTS = 'AGENTS.md';

// 自引用项：不进覆盖（否则"改基线就会改自己的哈希" → 永远无法自洽）
const SELF = [OUT_DEFAULT, 'docs/audit/baseline-gen.js'];

// 覆盖范围（acceptance 要求"至少"这些）。dir 条目递归扫描；file 条目必须存在。
const COVERAGE = [
  { rel: ROOT_AGENTS, kind: 'file', why: '项目级强制纪律（C-1 曾被指"一字未改"而不可证）' },
  { rel: 'docs/design/决策记录（已定稿）.md', kind: 'file', why: 'P-* 预防规则的正式登记处（C-1 同款）' },
  { rel: 'docs/design/密度场与种子链规格.md', kind: 'file', why: '三份世界表示文档之一' },
  { rel: 'docs/design/三角形-四面体世界落地方案.md', kind: 'file', why: '三份世界表示文档之一' },
  { rel: 'docs/design/G-7-真实感地形生成落地方案.md', kind: 'file', why: '三份世界表示文档之一' },
  { rel: 'docs/audit/04-波次一成果总结.md', kind: 'file', why: '波次一成果（被引用对象）' },
  { rel: 'docs/audit/05-波次一收口与续做清单.md', kind: 'file', why: '本任务来源文档（被引用对象）' },
  { rel: 'wrsk/tetra-demo', kind: 'dir', why: '探针目录 ①' },
  { rel: 'wrsk/tetra-smooth', kind: 'dir', why: '探针目录 ②' },
  { rel: 'wrsk/tetra-ridge', kind: 'dir', why: '探针目录 ③' },
  { rel: 'wrsk/terrain-lab', kind: 'dir', why: '探针目录 ④' },
  { rel: 'wrsk/world-parity', kind: 'dir', why: '探针目录 ⑤（世界核逐值对照 harness：ref/dump-js/compare/digest）' },
  { rel: 'docs/design/世界核MVP-接口契约.md', kind: 'file', why: '世界核 MVP 接口契约（D1/D2/D3 → 可跑核的签名、逐值对照矩阵与预注册容差）' },

  // ★★ t3（波次 11 封口批；主上已批准立案）：**波次 8~11 的新载体**纳入判定面。
  //   ★ 上列 `13` 个既有条目**一字未动**（只新增；`P-20` 历史不删）。
  //   ★ 规则（**先预注册**，再取数）：① 波次 8~11 的**载体目录**（dir 递归）；② 波次 8~11 的**具名单件载体**。
  //   ★ 目录条目会连带扫入同目录的**更早件**（如 `examples/` 的波次 2 示例、`okf/技术债/` 的 `T-22`~`T-35`）
  //     —— 这是**目录递归**这一根治形态的必然代价：只**新增**条目，**不改变**既有任一条目的含义。
  { rel: 'docs/audit/checks-93', kind: 'dir', why: '波次 9~11 门禁目录（渲染判据面.check.js / m1-落地记录.md）' },
  { rel: 'docs/architecture', kind: 'dir', why: 'AGENTS §11 证据台账目录（`t356` 搬移产物，5 件）' },
  { rel: 'examples', kind: 'dir', why: '显式探针目录（含具名的 examples/w9t2_m5_probe.rs；★ 需 EXT 增 `.rs`）' },
  { rel: 'src/render', kind: 'dir', why: '渲染自研实现模块（m1.rs / mod.rs；★ 需 EXT 增 `.rs`）' },
  { rel: 'okf/技术债', kind: 'dir', why: 'okf 技术债出口登记目录（含波次 10 新增 T-36）' },
  { rel: 'docs/design/渲染自研-判据面与里程碑.md', kind: 'file', why: '渲染自研判据面（被其 `§6` / `§11` 大量引用）' },
  { rel: 'docs/audit/93-渲染自研M1独立验证.md', kind: 'file', why: '渲染自研线报告（此前不在判定面内）' },
  { rel: 'docs/audit/94-渲染线重核.md', kind: 'file', why: '渲染线重核报告（此前不在判定面内）' },
  { rel: 'docs/audit/95-U2U3探针核验.md', kind: 'file', why: '`U-2` / `U-3` 非作者核验报告' },
  { rel: 'docs/audit/96-M5探针与登记源复核.md', kind: 'file', why: '`M5` 探针与登记源复核报告' },
  { rel: 'docs/audit/97-t4落地与失锚订正复核.md', kind: 'file', why: '`t4` 落地与失锚订正复核报告' },
  { rel: 'docs/audit/98-波次9收口写入复核.md', kind: 'file', why: '波次 9 收口写入复核报告' },
  { rel: 'docs/audit/99-§8订正独立复核.md', kind: 'file', why: '`§8` 订正独立复核报告' },
  { rel: 'docs/audit/100-本地提交基线与准备.md', kind: 'file', why: '本地提交基线与准备报告' },
  { rel: 'docs/audit/101-t3落地非作者复核.md', kind: 'file', why: '`t3` 落地非作者复核报告' },
  { rel: 'docs/audit/102-spec残项收口复核.md', kind: 'file', why: 'spec 残项收口复核报告' },
  { rel: 'docs/audit/103-b1与修正口径复核.md', kind: 'file', why: '`B1` 与修正口径复核报告' }

  // ★★ t5（波次 13 续做新队；出口 `E-1`，来源 = `docs/audit/05 §7.208⑥`）：基线判定面扩容。
  //   ★ **只追加** —— 上列既有 `30` 个条目的文本与顺序**一字未动**（`P-20` 历史不删；`P-23`：判定面只允许扩张，不得收缩）；★ 首条新条目用**前导逗号**形态 ⇒ `103` 行行尾保持无逗号、既有行零字节变动。
  //   ★ 新增 = `docs/AGENTS.md`（1）＋ 报告件 `104-*`~`109-*`（6）＋ 门禁目录 `checks-82` ∕ `86` ∕ `88` ∕ `89`（dir 递归 4）= **11 条**。
  ,{ rel: 'docs/AGENTS.md', kind: 'file', why: 'docs 分区纪律载体（§2~§8 ＋ §8.1 波次 13 增补；t43 ∕ t2 ∕ t3 改动后须入判定面）' },
  { rel: 'docs/audit/104-U1残余非作者独立重写复算.md', kind: 'file', why: '`U1` 残余非作者独立重写复算报告（`E-1` 扩容）' },
  { rel: 'docs/audit/105-禁则入册复核.md', kind: 'file', why: '禁则入册复核报告（`E-1` 扩容）' },
  { rel: 'docs/audit/106-出口45非作者复核.md', kind: 'file', why: '出口 `45` 非作者复核报告（`E-1` 扩容）' },
  { rel: 'docs/audit/107-§12判别力闭环复核.md', kind: 'file', why: '`§12` 判别力闭环复核报告（`E-1` 扩容）' },
  { rel: 'docs/audit/108-基线覆盖集改造复核.md', kind: 'file', why: '基线覆盖集改造复核报告（`E-1` 扩容）' },
  { rel: 'docs/audit/109-U1核提取层非作者独立重写.md', kind: 'file', why: '`U1` 核提取层非作者独立重写报告（`E-1` 扩容）' },
  { rel: 'docs/audit/checks-82', kind: 'dir', why: '波次门禁目录（a5 ∕ a16 ∕ b1 ∕ t11 ∕ t13 ∕ t14 判据脚本；`E-1` 扩容）' },
  { rel: 'docs/audit/checks-86', kind: 'dir', why: '`S0` 数据面门禁目录（s0-第一组 ＋ probe；`E-1` 扩容）' },
  { rel: 'docs/audit/checks-88', kind: 'dir', why: '复用需求面门禁目录（`E-1` 扩容）' },
  { rel: 'docs/audit/checks-89', kind: 'dir', why: '复用需求到代码门禁目录（`E-1` 扩容）' }

  // ★★ t12（波次 13 续做新队；`E-1` 余量扩容）：`docs/audit/*.md` 全部未覆盖件逐条纳入（方案 α，理由与口径见 `.w13-e1exp-preimage/方案.md`）。
  //   ★ **只追加** —— 既有 `41` 个条目的文本与顺序**一字未动**（`P-20` 历史不删；`P-23`：判定面只允许扩张）；★ 首条用**前导逗号**（与 t5 同体例 ⇒ 既有行零字节变动）。
  //   ★ 生成口径 = `docs/audit/` 顶层 `*.md` ∖ 已具名 19 条，排序 = JS 逐字序；由 `.w13-e1exp-preimage/生成追加块.js` 机械生成（留痕 = `COVERAGE追加块.txt`）。
  ,{ rel: 'docs/audit/00-审计总报告.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/01-semon-engine.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/01-semon-world.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/01-wrsk-assets.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/01-wrsk-runtime-findings.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/02-bevy-port.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/02-integration.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/02-node-refactor.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/03-verification.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/06-代码漏洞审计.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/07-安全修复独立验证.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/08-t193修复复验.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/09-t211f1修复复验.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/10-安全与技术债收口总纲.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/11-t235判定面独立复算.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/110-F1F2修复非作者复核.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/111-t4撤臂复核-round2.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/112-review-r3-t6复核.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/113-②收口合并单（草案＋自审）.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/114-非作者复核-t8收口.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/115-非作者复核-t10收口.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/116-非作者复核-t12收口.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/117-非作者复核-t14（M2落地）.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/118-非作者复核-t20（M3落地）.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/119-非作者复核-t24（M4落地）.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/12-T239F1F2修复复验.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/120-非作者复核-t26（E-15判据式）.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/121-非作者复核-t28（E-16）.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/122-非作者复核-t30（E-16复核r2）.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/123-非作者复核-t31-补正（三条事实）.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/124-非作者复核-t31-补正（F-1 problem 撤回）.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/125-非作者复核-t33（E-17）.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/126-非作者复核-t35（E-17复核r2）.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/127-非作者复核-t37（证据面归位）.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/128-非作者复核-t39（口径修复）.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/129-非作者复核-t41（证据面归位2）.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/13-T244判定面收窄独立复核.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/130-非作者复核-t43（AGENTS增补）.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/131-非作者复核-t43重跑与t45（新队首单）.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/132-渲染自研里程碑整体判定（M1~M5）.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/133-非作者复核-M1（补缺册）.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/14-T244段边界追加复核.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/15-T239F1F2复验第三轮.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/16-T251F1闭合性独立复核.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/17-§7.75①五条读数独立复算.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/18-T289独立复算.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/19-改名工程独立复核.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/20-T23传输抽象收口核验.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/21-T23收口复核.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/22-T37握手DoS复核.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/23-T319交付独立复核.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/24-T37收口复核.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/25-世界核契约门禁覆盖矩阵.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/26-世界核删除原语门禁.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/27-世界核契约时效标注.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/28-世界核契约第二单.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/29-B1核阈值与契约ε取证.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/30-世界核B1词表与依据口径更正.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/31-B1表述更正与引用纪律.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/32-t262残留收口.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/33-B6法向p95取证.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/34-06判定面规模重登记.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/35-B6口径统一登记.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/36-A14发帧点逐臂清单.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/37-环32红修复.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/38-B6同口径落地路线.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/39-环33三条红修复.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/40-B6同口径方案B落地.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/41-comparejs最小必要步复核.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/42-B6真残差取证.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/43-B6同口径收口落地.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/44-B6口径收口独立验证.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/45-strict开关落地.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/46-strict开关独立验证.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/49-AGENTS分区文件（纯新增）.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/50-AGENTS根改写.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/51-AGENTS导引化独立验证.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/52-AGENTS订正（attempt_id与行号）.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/53-AGENTS订正独立验证.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/54-t20残留F1订正.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/55-t20残留F1订正独立验证.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/56-t20残留F2F5订正.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/59-§11规则入册（25-32）.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/60-裁docs分区预算.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/61-S0数据面第一片规格.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/62-波次2收口独立验证.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/63-S0数据面第一片规格独立验证.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/64-AC引用错ID更正.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/65-音乐S0判据预注册.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/66-F1F2书证更正.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/67-F1F2书证更正独立验证.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/68-AC定义侧多载体收口.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/69-跨载体S0口径同步.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/70-P规则入册（AC单一权威）.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/71-t10t11独立验证.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/72-P25落地补完与F1归属更正.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/73-t15独立验证.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/75-t4残留收口复核.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/76-S0冻结契约入登记源.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/77-t8F1收口复核.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/81-S0冻结契约独立验证.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/82-安全面收口判定面契约.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/83-安全面收口独立验证.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/84-A5T36复核.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/85-starforge可复用板块鉴定.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/86-S0数据面第一组独立验证.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/87-S0数据面第一组复核.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/88-starforge复用-需求与判定面.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/89-starforge复用-需求到代码验证.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/90-S0数据面第一组复核round2.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/91-S0数据面第一组复核round3.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
  { rel: 'docs/audit/92-S0数据面第一组复核round4.md', kind: 'file', why: '早期审计报告（`E-1` 余量扩容）' },
];

// ★★★ t3：判定面规模**预注册下界**（`P-23`：判据只允许由**预注册的集合**定义，**不得事后收缩**）
//   `COVERAGE_MIN` = `COVERAGE` 清单**条数**下界；`ENTRIES_MIN` = 纳入基线的**文件路径条数**下界。
//   ★ 小于下界 ⇒ `COVERAGE-SHRINK` / `ENTRIES-SHRINK` **响亮失败**（退出码 3），并回显实际值与预注册值。
//   ★ 确需收缩 ⇒ **必须**就地改写下面两值，**并在文件头 ★★★ t3 段登记「收缩项清单 / 理由 / 批准者」**。
const COVERAGE_MIN = 153;  // t3 改造后 = 13（既有）＋ 17（新增：目录 5 ＋ 具名文件 12）；★ t5 扩容后 = 30 ＋ 11（`docs/AGENTS.md` 1 ＋ 报告 6 ＋ 门禁目录 4）；★ t12 余量扩容后 = 41 ＋ 112（`docs/audit/*.md` 未覆盖件，脚本机械生成，见 `.w13-e1exp-preimage/方案.md`）
const ENTRIES_MIN = 246;   // t3 改造后 = 65（既有）＋ 43（新增；开工当场实测，口径 = 文件路径条数）；★ t5 扩容后 = 117（t3 后现役）＋ 17（文件 7 ＋ 目录递归 10；按覆盖清单**先于运行**推导的预注册值）；★ t12 = 134 ＋ 112（逐条具名 `.md`，同上推导口径）

// 扩展名白名单 = "源文件"的机器可读定义（**不用**"我认识的那些文件"这种口语定义）
// ★ t3：增补 `.rs` —— 波次 7~11 的探针（`examples/*.rs`）与实现（`src/render/*.rs`）是 `.rs`；
//   不增补则相应**目录条目扫不进任何文件**（`.rs` 会落进"非瞬态排除项"而**不入基线**）。
//   ★ 实测（开工当场）：既有覆盖目录内 `.rs` = `0` 件（`wrsk/**` 递归 `0`）⇒ 该扩宽**不改变既有条目的成员资格**。
const EXT = ['.js', '.mjs', '.cjs', '.html', '.md', '.css', '.json', '.rs'];

// ★ t107：**瞬态类**的机器可读定义 —— 命中者**静默排除**（不进文件本体；条数只进 stdout）
//   理由：它们是"写者正在干活"的痕迹，不是被审内容；让它们进文件 = 让任何写者都能伪造"基线变了"。
const TRANSIENT_RULES = [
  '后缀 .tmp',
  '后缀 .log',
  '后缀 .bak',
  '后缀 .swp',
  '前缀 ~$'
];
function transientReason(name) {
  const lower = name.toLowerCase();
  if (lower.endsWith('.tmp')) return 'transient: 后缀 .tmp';
  if (lower.endsWith('.log')) return 'transient: 后缀 .log';
  if (lower.endsWith('.bak')) return 'transient: 后缀 .bak';
  if (lower.endsWith('.swp')) return 'transient: 后缀 .swp';
  if (name.startsWith('~$')) return 'transient: 前缀 ~$';
  return null;
}

// 采集命令模板（第 4 列）：逐项可复现该行的 SHA256，且与 AGENTS §9 的读法一致
function collectCmd(rel) { return 'Get-FileHash ' + rel + ' -Algorithm SHA256'; }

// 自身哈希（Q3：只印 stdout，**绝不写入基线** —— 与工具自身"自引用永不入基线"的设计一致）
function selfInfo() {
  try {
    const b = fs.readFileSync(__filename);
    return { sha256: crypto.createHash('sha256').update(b).digest('hex'), bytes: b.length };
  } catch (e) { return { sha256: '(unreadable:' + e.code + ')', bytes: -1 }; }
}

// 同步睡眠（供 --selfcheck --interval 用；不引外部依赖）
function sleepMs(ms) {
  if (!(ms > 0)) return;
  const sab = new SharedArrayBuffer(4);
  Atomics.wait(new Int32Array(sab), 0, 0, ms);
}

/* ---------------------------------------------------------------- 扫描 */
function walkDir(absDir, relDir, out, nonTransient, transient) {
  let ents;
  try { ents = fs.readdirSync(absDir, { withFileTypes: true }); }
  catch (e) { nonTransient.push({ rel: relDir, reason: 'unreadable-dir: ' + e.code }); return; }
  for (const ent of ents) {
    const rel = relDir ? (relDir + '/' + ent.name) : ent.name;
    const abs = path.join(absDir, ent.name);
    if (ent.isDirectory()) { walkDir(abs, rel, out, nonTransient, transient); continue; }
    if (!ent.isFile()) { nonTransient.push({ rel: rel, reason: 'not-a-regular-file' }); continue; }
    if (SELF.indexOf(rel) >= 0) { nonTransient.push({ rel: rel, reason: 'self-reference' }); continue; }
    const ext = path.extname(ent.name).toLowerCase();
    if (EXT.indexOf(ext) < 0) {
      const tr = transientReason(ent.name);
      if (tr) { transient.push({ rel: rel, reason: tr }); continue; }   // ★ 静默：不进文件本体
      nonTransient.push({ rel: rel, reason: 'ext-not-in-whitelist: ' + (ext || '(none)') });
      continue;
    }
    out.push(rel);
  }
}

// 逐位可复现的排序：按 relpath 的 **UTF-8 字节序**（不受 locale / 平台影响）
function sortByUtf8(a, b) { return Buffer.compare(Buffer.from(a, 'utf8'), Buffer.from(b, 'utf8')); }

function scan(rootAbs) {
  const rels = [];
  const nonTransient = [];
  const transient = [];
  const missingCoverage = [];
  for (const c of COVERAGE) {
    const abs = path.join(rootAbs, c.rel);
    if (c.kind === 'file') {
      let st = null;
      try { st = fs.statSync(abs); } catch (e) { st = null; }
      if (!st || !st.isFile()) { missingCoverage.push({ rel: c.rel, reason: 'coverage-file-missing' }); continue; }
      rels.push(c.rel);
    } else {
      let st = null;
      try { st = fs.statSync(abs); } catch (e) { st = null; }
      if (!st || !st.isDirectory()) { missingCoverage.push({ rel: c.rel, reason: 'coverage-dir-missing' }); continue; }
      walkDir(abs, c.rel, rels, nonTransient, transient);
    }
  }
  const uniq = Array.from(new Set(rels)).sort(sortByUtf8);
  const entries = uniq.map(function (rel) {
    const buf = fs.readFileSync(path.join(rootAbs, rel));       // ★ 只读
    return { rel: rel, sha256: crypto.createHash('sha256').update(buf).digest('hex'), bytes: buf.length };
  });
  const byRel = function (a, b) { return sortByUtf8(a.rel, b.rel); };
  nonTransient.sort(byRel);
  transient.sort(byRel);
  return {
    entries: entries, nonTransient: nonTransient, transient: transient,
    missingCoverage: missingCoverage
  };
}

/* ------------------------------------------------------------ 序列化 */
function render(scanRes) {
  const L = [];
  L.push('# ============================================================================');
  L.push('# docs/audit/00-baseline.sha256 —— 被审文件的**机器可读基线**');
  L.push('# 生成器：docs/audit/baseline-gen.js（t83 立；t107 根因加固：瞬态类静默排除。只读扫描）');
  L.push('# 用途：此后「一字未改 / 变更集」必须**diff 复验**本文件，而不是靠作者自述（P-18 / P-20）。');
  L.push('# 本文件不含时间戳、不含行号、不含行数 —— 只有 SHA256 是锚（P-20）。');
  L.push('# ★ 本文件**不含任何随扫描结果变化的计数**（除条目数本身）：瞬态类不逐条列举、其条数只印 stdout；');
  L.push('#   非瞬态排除项逐条列举但**不印合计**。⇒ 基线文本 = 条目集的纯函数。');
  L.push('# columns: 1=relpath(repo-root-relative, POSIX 分隔符) 2=sha256(hex,len=64) 3=bytes 4=collect-cmd');
  L.push('# 复现：node docs/audit/baseline-gen.js --check  （条目差异 ⇒ 退出码 1；元信息失配 ⇒ 退出码 3）');
  L.push('# ⚠ 验证侧：--selfcheck / --check / --stdout 三种只读；**无参数默认模式 = 写盘**，验证禁用。');
  // ★ t122 / B-17：把**生成器自身**也放进锚链（--check 会显式读这一行并与运行中生成器比对）
  L.push('# generator-sha256=' + selfInfo().sha256);
  L.push('# ============================================================================');
  L.push('[COVERAGE]');
  for (const c of COVERAGE) L.push('# ' + (c.kind === 'file' ? 'file ' : 'dir  ') + c.rel + '   # ' + c.why);
  L.push('[EXCLUDE]');
  L.push('# self-reference（自引用，永不入基线）：' + SELF.join(', '));
  L.push('# 扩展名白名单（"源文件"的机器可读定义）：' + EXT.join(' '));
  L.push('# ★ 瞬态类（**静默排除**：不逐条列举、文件内不出现其条数；条数只印 stdout 的 [GEN] excluded-transient=）：');
  for (const r of TRANSIENT_RULES) L.push('#   规则：' + r);
  L.push('# 非瞬态排除项（**逐条列举**；其路径是静态的，故不随扫描结果变化。不印合计条数）：');
  if (scanRes.nonTransient.length) {
    for (const s of scanRes.nonTransient) L.push('#   ' + s.rel + '   # ' + s.reason);
  } else {
    L.push('#   （无）');
  }
  L.push('[ENTRIES]');
  L.push('# 计数对象 = 纳入基线的**文件路径条数**；本基线共 ' + scanRes.entries.length + ' 条');
  for (const e of scanRes.entries) L.push(e.rel + '\t' + e.sha256 + '\t' + e.bytes + '\t' + collectCmd(e.rel));
  return L.join('\n') + '\n';
}

/* ------------------------------------------------------------ 解析 */
function parseBaseline(text) {
  const map = new Map();
  const bad = [];
  const lines = text.split(/\r?\n/);
  for (let i = 0; i < lines.length; i++) {
    const ln = lines[i];
    if (!ln || ln.charAt(0) === '#' || ln.charAt(0) === '[') continue;
    const f = ln.split('\t');
    if (f.length < 4 || !/^[0-9a-f]{64}$/.test(f[1]) || !/^[0-9]+$/.test(f[2])) { bad.push(ln); continue; }
    map.set(f[0], { sha256: f[1], bytes: Number(f[2]), cmd: f[3] });
  }
  return { map: map, bad: bad };
}

/* ------------------------------------------------------------ 主流程 */
function main(argv) {
  const opt = {
    check: false, selfcheck: false, stdout: false,
    root: null, sub: null, out: OUT_DEFAULT, base: OUT_DEFAULT,
    samples: 2, interval: 0
  };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === '--check') opt.check = true;
    else if (a === '--selfcheck') opt.selfcheck = true;
    else if (a === '--stdout') opt.stdout = true;
    else if (a === '--help' || a === '-h') { usage(); return 0; }
    else if (a === '--root') { opt.root = argv[++i]; }
    else if (a === '--sub') { opt.sub = argv[++i]; }
    else if (a === '--out') { opt.out = argv[++i]; }
    else if (a === '--base') { opt.base = argv[++i]; }   // ★ t122：读另一份基线（私有副本对照用）
    else if (a === '--samples') { opt.samples = parseInt(argv[++i], 10); }
    else if (a === '--interval') { opt.interval = parseInt(argv[++i], 10); }
    else { console.log('[ERROR] 未知参数：' + a); usage(); return 2; }
  }
  const rootAbs = opt.root ? path.resolve(opt.root) : ROOT;

  // ★ t3（P-23）：判定面规模下界 —— 覆盖清单**条数**（一切模式，含只读三路；收缩 ⇒ 响亮失败）
  if (COVERAGE.length < COVERAGE_MIN) {
    console.log('[COVERAGE] COVERAGE-SHRINK 实际=' + COVERAGE.length + ' 预注册下界=' + COVERAGE_MIN +
      ' ⇒ 判定面被收缩（P-23）；未登记收缩即当缺陷处理（登记格式见文件头 ★★★ t3 段）。');
    return 3;
  }

  if (opt.selfcheck) {
    const si = selfInfo();
    const n = (isFinite(opt.samples) && opt.samples >= 2) ? opt.samples : 2;
    const iv = (isFinite(opt.interval) && opt.interval >= 0) ? opt.interval : 0;
    console.log('[SELFCHECK] root=' + rootAbs);
    console.log('[SELFCHECK] 冻结判据（t96 立 · t107 落进工具）：**≥3 次采样、相邻间隔 ≥45 s、连续两次渲染 sha 逐位相同** ⇒ 认静止。');
    console.log('[SELFCHECK]   本命令 `--samples N --interval SEC` 即按该判据采样；**默认（无参）= 同进程两次扫描**（毫秒级，只证渲染确定性）。');
    console.log('[SELFCHECK] generator-self-sha256=' + si.sha256 + ' bytes=' + si.bytes + '（只印 stdout，**不入基线**）');
    const renders = [];
    const t0 = Date.now();
    for (let i = 0; i < n; i++) {
      if (i > 0) sleepMs(iv * 1000);
      const sc = scan(rootAbs);
      const text = render(sc);
      const buf = Buffer.from(text, 'utf8');
      renders.push({
        sha256: crypto.createHash('sha256').update(buf).digest('hex'),
        bytes: buf.length,
        entries: sc.entries.length,
        nTransient: sc.transient.length,
        nNonTransient: sc.nonTransient.length
      });
    }
    for (let i = 0; i < renders.length; i++) {
      const r = renders[i];
      console.log('[SELFCHECK] sample' + (i + 1) + ' render-sha256=' + r.sha256 +
        ' bytes=' + r.bytes + ' entries=' + r.entries +
        ' excluded-transient=' + r.nTransient + ' excluded-nontransient=' + r.nNonTransient);
    }
    let identical = true;
    for (let i = 1; i < renders.length; i++) {
      if (renders[i].sha256 !== renders[0].sha256 || renders[i].bytes !== renders[0].bytes) identical = false;
    }
    console.log('[SELFCHECK] identical=' + (identical ? 'true' : 'false') +
      '  (逐位比较 ' + renders.length + ' 次渲染；判据 = 连续两次渲染 sha 逐位相同)');
    console.log('[SELFCHECK] elapsed=' + (Date.now() - t0) + ' ms  samples=' + n + ' interval=' + iv + ' s');
    return identical ? 0 : 1;
  }

  const sc = scan(rootAbs);

  // ★ t3（P-23）：判定面规模**断言 ＋ 常报**（口径 = 纳入基线的**文件路径条数**）
  //   ★ `--stdout` 的契约 = "只把基线打到 stdout" ⇒ 该路径**只断言、不额外打印**（保持字节契约不变）。
  if (!opt.stdout) {
    console.log('[ENTRIES] 判定面规模=' + sc.entries.length + '（口径 = 纳入基线的文件路径条数；预注册下界 = ' + ENTRIES_MIN + '）');
  }
  if (sc.entries.length < ENTRIES_MIN) {
    console.log('[ENTRIES] ENTRIES-SHRINK 实际=' + sc.entries.length + ' 预注册下界=' + ENTRIES_MIN +
      ' ⇒ 判定面被收缩（P-23）；缺失/消失项见下；未登记收缩即当缺陷处理（登记格式见文件头 ★★★ t3 段）。');
    for (const m of sc.missingCoverage) console.log('  MISSING-COVERAGE ' + m.rel + '  # ' + m.reason);
    return 3;
  }

  if (!opt.check) {
    if (sc.missingCoverage.length) {
      console.log('[ERROR] 覆盖清单里有条目缺失/类型不符 —— 拒绝写入不完整的基线（退出码 2）：');
      for (const m of sc.missingCoverage) console.log('  MISSING-COVERAGE ' + m.rel + '  # ' + m.reason);
      return 2;
    }
    const text = render(sc);
    if (opt.stdout) { process.stdout.write(text); return 0; }
    const outAbs = path.join(ROOT, opt.out);
    fs.writeFileSync(outAbs, text, 'utf8');                     // ★ 唯一写入（且不在覆盖范围内）
    // 写后自证：把文件读回来与将要写的内容逐位比较（证明"写入完整"，不证明"树静止"）
    let post = 'UNREADABLE';
    try { post = (fs.readFileSync(outAbs, 'utf8') === text) ? 'OK' : 'DIFF'; } catch (e) { post = 'UNREADABLE:' + e.code; }
    const si = selfInfo();
    console.log('[GEN] root=' + rootAbs);
    console.log('[GEN] entries=' + sc.entries.length + '  (计数对象 = 纳入基线的文件路径条数)');
    console.log('[GEN] excluded-transient=' + sc.transient.length + '  (计数对象 = 命中瞬态类的文件路径条数；**只印 stdout，不入文件**)');
    console.log('[GEN] excluded-nontransient=' + sc.nonTransient.length + '  (计数对象 = 命中非瞬态排除项的文件路径条数；逐条列举但文件内不印合计)');
    console.log('[GEN] self-sha256=' + si.sha256 + ' bytes=' + si.bytes + '  (生成器自身；只印 stdout，不入基线)');
    console.log('[GEN] wrote=' + opt.out + '  bytes=' + Buffer.byteLength(text, 'utf8'));
    console.log('[GEN] post-write-verify=' + post + '（回读与原文逐位比较；不证明被扫文件静止）');
    if (post !== 'OK') { console.log('[ERROR] 写入后回读不一致（退出码 2）'); return 2; }
    console.log('[GEN] 复验：node docs/audit/baseline-gen.js --check');
    return 0;
  }

  // ---- --check：重扫 + 逐项比对（只读，不写任何文件）----
  // ★ t124（T122-F1 根治）：`path.join` **不会**把绝对段重置为绝对 ——
  //   实测 `path.join('C:/root','D:/x/b.sha256')` ⇒ `C:\root\D:\x\b.sha256`（假路径 ⇒ ENOENT）。
  //   ⇒ 绝对路径直接采用；相对路径仍按仓库根解析（默认行为逐字不变）。
  const baseAbs = path.isAbsolute(opt.base) ? opt.base : path.join(ROOT, opt.base);
  let baseText;
  try { baseText = fs.readFileSync(baseAbs, 'utf8'); }
  catch (e) { console.log('[ERROR] 基线不可读：' + opt.base + '（' + e.code + '）'); return 2; }
  const parsed = parseBaseline(baseText);
  if (parsed.bad.length) {
    console.log('[ERROR] 基线里有 ' + parsed.bad.length + ' 行无法解析（计数对象 = 无法解析的行数）：');
    for (const b of parsed.bad) console.log('  BADLINE ' + b);
    return 2;
  }
  const inSub = function (rel) { return !opt.sub || rel.indexOf(opt.sub) === 0; };

  let ok = 0; const changed = [], missing = [], added = [];
  for (const [rel, exp] of parsed.map) {
    if (!inSub(rel)) continue;
    const cur = sc.entries.find(function (e) { return e.rel === rel; });
    if (!cur) { missing.push(rel); continue; }
    if (cur.sha256 !== exp.sha256 || cur.bytes !== exp.bytes) changed.push({ rel: rel, exp: exp, cur: cur });
    else ok++;
  }
  for (const e of sc.entries) { if (inSub(e.rel) && !parsed.map.has(e.rel)) added.push(e.rel); }

  console.log('[CHECK] root=' + rootAbs + '  base=' + opt.base + (opt.sub ? ('  sub=' + opt.sub) : ''));
  console.log('[CHECK] baseline-self-sha256=' + crypto.createHash('sha256').update(baseText, 'utf8').digest('hex') +
    ' bytes=' + Buffer.byteLength(baseText, 'utf8') + '（对被读取的基线文本计算 ⇒ 可把 verdict 钉到唯一基线版本）' +
    // ★ `t45`（`#98`；★ **只加注，不改判定语义**）：本行是**自指字段** —— 基线件一旦被刷新（captain 职责），
    //   本行 `sha` 即随之改变（★ **同为 `bytes` 亦可不同 `sha`**）⇒ ★ **（易失）**：引用必须**连带该 `sha` 整串**，
    //   且**不得**主张「本输出逐字节可复现」；★ 可复现的是**结论** `result=IDENTICAL`。
    //   ★ **规范化读数（剔除本行后比对）** = `node .w13-p2-preimage/规范化读数.js`（两次 `--check` 的原始输出
    //   剔除本行后**逐位相同** ⇒ 证明**其余部分可复现**）。
    '（★ **易失（`t45` ∕ `#98`）**：随基线刷新而变 ⇒ 引用须连带此 `sha` 整串、**不得**主张本行逐字节可复现；★ 规范化读数 = `node .w13-p2-preimage/规范化读数.js`）');
  console.log('[CHECK] 基线条目=' + parsed.map.size + '（含子范围内 ' + Array.from(parsed.map.keys()).filter(inSub).length + ' 条）');
  console.log('[CHECK] 计数对象：OK / CHANGED / MISSING / ADDED 均为**文件路径条数**');
  console.log('[CHECK] 本次扫描排除：transient=' + sc.transient.length + '（静默，不入基线）/ nontransient=' + sc.nonTransient.length + '（逐条列举）');
  // ---- ★ t122 / B-17 ＋ B-18：**头部声明 vs 机器状态**（全部只读；不满足 ⇒ 退出码 3）----
  const selfNow = selfInfo();
  let metaBad = false;
  const genM = baseText.match(/^#\s*generator-sha256=([0-9a-f]{64})\s*$/m);          // B-17
  if (!genM) {
    console.log('[CHECK] WARN generator-sha256 未登记（旧基线，向后兼容 ⇒ 不判 fail）；本运行中生成器自哈希=' + selfNow.sha256);
  } else if (genM[1] !== selfNow.sha256) {
    console.log('[CHECK] generator-mismatch declared=' + genM[1] + ' actual=' + selfNow.sha256 +
      ' ⇒ 该基线**不是本次运行的这个生成器**产出的（或生成器在其后被改）');
    metaBad = true;
  } else {
    console.log('[CHECK] generator-sha256 OK = ' + genM[1] + '（与运行中生成器逐位相同）');
  }
  const cntM = baseText.match(/本基线共\s*(\d+)\s*条/);                              // B-18
  if (!cntM) {
    console.log('[CHECK] WARN 头部未声明条目数（旧基线，向后兼容 ⇒ 不判 fail）');
  } else {
    const declared = parseInt(cntM[1], 10);
    if (declared !== parsed.map.size) {
      console.log('[CHECK] count-mismatch 头部声明「共 ' + declared + ' 条」vs 实测解析 ' + parsed.map.size +
        ' 条 ⇒ 头部散文与机器状态已漂移');
      metaBad = true;
    } else {
      console.log('[CHECK] count-declared OK = ' + declared + ' 条（= 实测解析条目数）');
    }
  }
  for (const c of changed) {
    console.log('  CHANGED ' + c.rel);
    console.log('          expected sha256=' + c.exp.sha256 + ' bytes=' + c.exp.bytes);
    console.log('          actual   sha256=' + c.cur.sha256 + ' bytes=' + c.cur.bytes);
  }
  for (const m of missing) console.log('  MISSING ' + m);
  for (const a of added) console.log('  ADDED   ' + a);
  console.log('[CHECK] summary: ok=' + ok + ' changed=' + changed.length + ' missing=' + missing.length + ' added=' + added.length);
  // ★ t5（`E-2`；★ **只加新输出行，不改既有任何行**）：内容级检出量 —— N = 实际逐项比对（SHA256 ＋ 字节数双比对）的条目数 ∕ M = COVERAGE 声明的总条目数。
  console.log('[CHECK] 内容级检出量 = ' + (ok + changed.length) + ' ∕ ' + COVERAGE.length +
    '（口径 = 逐项 SHA256 ＋ 字节数双比对；N = 实际逐项比对的条目数 = ok ＋ changed ∕ M = COVERAGE 声明的总条目数；MISSING 未比对故不计入 N）');
  const bad = changed.length + missing.length + added.length;
  // ★ t122：**元信息失配优先**（exit 3 > exit 1）；两者同时存在 ⇒ 返回 3，且两侧读数都已打印
  if (metaBad) {
    console.log('[CHECK] result=META-MISMATCH（退出码 3）—— 头部声明与机器状态不一致' +
      (bad === 0 ? '' : '；同时还有条目差异 ' + bad + ' 条（见上）'));
    console.log('[CHECK]       含义：基线不是本生成器产出 / 头部散文漂移；**不得**把本表当"当前一致"引用。');
    return 3;
  }
  if (bad === 0) { console.log('[CHECK] result=IDENTICAL（逐项 SHA256 与字节数一致）'); return 0; }
  console.log('[CHECK] result=DIFFERENT（退出码 1）—— 本表不得直接引用；先按上面条目定位变更来源');
  console.log('[CHECK] 注意：CHANGED 也可能是「**另一进程正在写该文件**」（fs.writeFileSync 非原子 ⇒ 可能读到半写状态）。');
  console.log('[CHECK]       判据：在**确认无写者**时复跑本命令；若仍 CHANGED ⇒ 才是真变更。');
  return 1;
}

function usage() {
  console.log('用法：node docs/audit/baseline-gen.js [--check|--selfcheck|--stdout] [--samples N] [--interval SEC] [--root <dir>] [--sub <前缀>] [--base <path>] [--out <path>]');
  console.log('  (默认)          生成/覆盖 docs/audit/00-baseline.sha256（★ 写盘；验证禁用）');
  console.log('  --check         对现有树逐项比对；条目差异 ⇒ 退出码 1；元信息失配 ⇒ **退出码 3**（只读）');
  console.log('  --selfcheck     连扫两次并逐位比较（只读）；--samples N --interval SEC 产出跨时间采样读数');
  console.log('  --stdout        只打印，不写文件（只读）');
  console.log('  --root <dir>    换扫描根（用于在私有副本上演示）');
  console.log('  --sub <前缀>    只比对 relpath 以该前缀开头的条目');
  console.log('  --base <path>   读另一份基线（默认 docs/audit/00-baseline.sha256）；私有副本判别力对照用；**支持绝对路径**（t124 修）');
  console.log('退出码：0 一致 / 1 条目差异或自检不一致 / 3 元信息失配（B-17 生成器自哈希、B-18 头部条目数、★ t3 判定面规模收缩 COVERAGE-SHRINK／ENTRIES-SHRINK）/ 2 用法或 IO 错误');
}

process.exitCode = main(process.argv.slice(2));

