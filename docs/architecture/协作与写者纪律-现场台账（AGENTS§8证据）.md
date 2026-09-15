# 协作与写者纪律 —— 现场台账（原 `AGENTS.md` §8 证据段）

> ★ **`t2` 追加承接块登记（2026-09-14 · 波次 2）**：本文件新承接 **14** 块 —— 源 = `docs/AGENTS.md`（`t2` 预算裁剪 ⇒ 同批渲染 `≤ 65536`）；★ **移动，不是删除**（逐块锚见下表）；★ 逐块锚口径 = 块正文的 `SHA256` ＋ UTF-8 字节；★ 块正文见文末「`t2` 承接块正文（逐块，逐字节原文）」。
>
> | 块 | 来源条目 | `SHA256` | 规模 |
> |---|---|---|---|
> | `S8-01` | §8 · `deps` 含 failed 永久阻塞（现场等级原词） | `ED8DAD5773CBE47BDAA6011B49599C669A3CBB0ABFF6012036C72E06F41B1CB5` | 163 B |
> | `S8-02` | §8 · 同上（`claim_task` 恒拒回执原词） | `3D4F2675C69357725E8A673BA2263C00FE56F9BC5C4DD18FC44D2E94DEE9F4D1` | 92 B |
> | `S8-03` | §8 · `deps` 阻塞最坏形态（四路全被拒 · 实测） | `FAE822BFE47BDE4FAF44619DDAE325C43C89674BFD0913DEBE2F3167AF0AD161` | 492 B |
> | `S8-04` | §8 · 冻结后果（被冻单与其 inScope 路径 · 实测） | `5757DA3495EC8CAFE202DD1F64FF3171D86BFDF7E454AC5EE209623619D79801` | 256 B |
> | `S8-05` | §8 · 透明绕行出路的依据（两条正规路都断 · 逐字回执） | `7C010DEC0926AB13E167DC224C9C7DE755C7BB1DC823651AC5AE944AB593231B` | 223 B |
> | `S8-06` | §8 · 「正文承诺条数 == 结构化字段条数」现场（`t249`） | `629F360AD0B23413B5F0E8CE732ACDCE569C27EDD3C070B7A3A71A8A86D6929D` | 584 B |
> | `S8-07` | §8 · 平台参数台账（七次调用逐条 ＋ 限定） | `528DD628191BD92850C3DDED84F36A8F0A554F372C74596801D20278EEC36373` | 644 B |
> | `S8-08` | §8 · 「锚必须写回 ＋ 结构性清单」现场（`t228`） | `F574A1544932569EDA4399676F27694C639BD636D6C5AEE1AC71049D7EFC6EDC` | 486 B |
> | `S8-09` | §8 · 「描述现状 vs 要求目标」现场实例（重判表） | `F79700CCF4222C2DC4C9857EDA4C46E080580C4D5EADAE5E65090DD1C56E9A90` | 217 B |
> | `S8-10` | §8 · 现役结论的读数（0 胜 / 9 败） | `A2925FA64D15BADB2D7D8DB7D40C327A4EE8D6765F8C1C871D6B9CA53ED53B57` | 141 B |
> | `S8-11` | §8 · `verification` 终态门禁回执原词 | `A9227BA326A3F4A49ACF8CECCF739C60B7822F431434EC791EA31F69F4F1AC7F` | 98 B |
> | `S8-12` | §8 · 「换发不保证奏效」现场（`t315` 7 连拒） | `75093EF33B490E00D05002A62B6C3035766D9CB9540FEF7F5DACB92C52D5B9C3` | 158 B |
> | `S8-14` | §8 · 同轮裁定 (b) 的判据清单全文 | `BEEBB844737D60C15F548837F842892F0A082AEAF54BE1642E80767929C24498` | 158 B |
> | `S8-15` | §8 · 同轮裁定 (c) 的缺口立项内容 | `DFE757199F27C0779D1769D178166D6C4474BA07FBC80717FC3FD19DF4299924` | 74 B |
> | — | **合计** | — | **3786 B** |

> **本文件 = `AGENTS.md` §8 中「`acceptanceResults` 逐参数提交」的_现场台账_全文（移动，不是删除）。**
> **2026-09-14 captain 第二次拆分**（同 §1 的手法）—— 目的 = 让 `AGENTS.md` 的**规则**与**证据**分离，为**加载期字节预算**腾出余量。
> **移动的逐字节证明**：被移动块 = `
CEB1FDE5E21B62FCDE420C18C09F7AEFCB86F40DF773B8AB7AD282696EAA0F22
`（口径 = **以 `LF` 连接的原文行**、UTF-8 字节）；规模 = **
24
 行 / 
9890
 B**；拆分前 `AGENTS.md` = `
73672FDC54223CCF8A8AE77FE7C12E02A4CD7888A4C84BE1F3196FA8AD9B580B
`。
> ★ **规则未被移走**：`AGENTS.md` §8 仍保留**现役结论／处置纪律／（乙）的适用边界／三条规范化事实／同轮三条裁定／现行做法**（见该处条目 1~6），本文件只承载**逐次调用台账**与**被证伪的两条假说**等证据。
> ⚠️ **本文件内一切胜负计数与回执原词都是 _当时值_**（`P-20`／`P-21`）⇒ 引用必须带「工具 ＋ 口径 ＋ 读数 ＋ 退出码 ＋ 读数时刻」或标「当时值」。

---

（以下为 `AGENTS.md` 原 §8 该段全文，**逐字未改**）

- **★ 逐参数提交：`acceptanceResults` 会「_偶发_」被拒（`stale attempt`）；处置 = **先 `claim_task` 同一任务、再重试同一 payload**（**有成功先例**）。**
  **现场台账（逐次调用，回执原词；等级 = 可复现）**：
  - **`t216`**：`in_progress` ✓ → `changedPaths` ✓ → `commandsRun` ✓ → **`acceptanceResults` ＋ `status=completed` ✗**（`stale attempt`）→ **`claim_task` ✓（同一 `attempt_id`、`in_progress`）** → **`acceptanceResults` ＋ `status=completed` ✓**（★ **同一 payload：先前失败、其后成功**）。
  - **`t221`**：`in_progress` ✓ → `changedPaths` ✓ → **`acceptanceResults` ＋ `in_progress` ✗**（★ **非终态也失败**）→ `claim` ✓（同一 `attempt_id`）→ **`acceptanceResults` ＋ `in_progress` ✗**（re-claim 后第 1 次即失败）→ **`acceptanceResults` ＋ `completed` ✗** → `claim` ✓ → `output` ＋ `completed` **✓** → `commandsRun` ＋ `completed` **✓** → **`acceptanceResults` ＋ `completed` ✗** → `claim` ✗（`task status cannot move from "completed" to "claimed"`）。
  - **`t222`（★ 关键格的 _首个成功_ 样本）**：`claim_task` ✓ → `changedPaths` ✓ → **`acceptanceResults` ＋ `status=in_progress`（★ 非终态）✓ _一次通过_** → `commandsRun` ✓ → `output` ✓ → **最后** `status=completed` ✓（**零次 `stale attempt`**）。
    ★ **该格合计（当时值）＝ 1 胜 / `t221` 2 败** ⇒ 与 `H3 = 偶发` 一致。★ **两条限定（不得省略）**：① 该成功样本把 `changedPaths` 放在 `acceptanceResults` **之前** ⇒ 「两字段之间的先后」这一子问题**该样本判别不了**；② **n = 1 ⇒ 不得据此声称「放前面 / 非终态」是原因**（`P-18`）。
  - **`t223`（★ 反方向样本，5 次全拒）**：`claim` ✓ → **`acceptanceResults` ＋ `in_progress`（★ 该 attempt 的 _第 1 次_ update）✗** → `claim` ✓（**同一 `attempt_id`**）→ 同 payload 重试 **✗** → `claim` ✓ → **`changedPaths` ＋ `in_progress` ✓**（状态**成功转 `in_progress`**）→ **`acceptanceResults` ＋ `in_progress` ✗**（★ **与 `t222` 那条已证成的形状完全一致，仍被拒**）→ `commandsRun` ✓ → `output` ✓ → 重试 4／5 **✗✗** → `status=completed` ✓。
    ★ **该格合计更新（当时值）＝ 1 胜 / 7 败**（`t222` 1 胜；`t221` 2 败；`t223` 5 败）；而**其它三字段**（`changedPaths`／`commandsRun`／`output`）在同一批 attempt 下 **≈ 11 胜 / 0 败**。
    ★★ **`t223` 带来的三条新事实（比 `t221` 更细，必须并入）**：① 该字段在**状态尚未转 `in_progress`** 时的**第 1 次 update** 就被拒；② ★ **`changedPaths` 已成功、状态已 `in_progress` 之后，该字段仍被拒** ⇒ 「**先做一次成功的小更新**」**不是充分条件** ⇒ **削弱「放前面／非终态」这条启发式**（`H3 = 偶发` 仍是最简解释）；③ **`re-claim` 不换 `attempt_id`**（`t216` 与 `t223` **都不成立**"re-claim 会重新签发 id"），且 re-claim 后状态**保留** `in_progress`。
  - **`t225`（3 次全拒）**：`claim` ✓ → **`acceptanceResults` ＋ `in_progress`（第 1 次 update）✗** → `claim` ✓（同一 `attempt_id`）→ 同 payload **✗** → **`changedPaths` ＋ `in_progress` ✓** → **`acceptanceResults` ＋ `in_progress` ✗** → `commandsRun` ✓ → `output` ✓ → `status=completed` ✓。★ **再次复现 `t223` 的两条事实**。
  - **`t227`（★ **终态位置成功**）**：`claim` ✓ → `in_progress` ✓ → **`acceptanceResults` ＋ `status=completed`（随 `changedPaths`／`commandsRun` 同批）✓ _一次通过_、零 stale**。
  ★★ **由此得出的现行结论（覆盖此前的"放前面"启发式）**：**该字段的成败与 `status` 位置 _无关_** —— 它在**非终态**位置成功过（`t222`）、在**终态**位置成功过（`t216` 第 6 步／`t227`）、也在**两种位置都失败过**（`t221`／`t223`／`t225`）⇒ **不是顺序问题**。★★ **`t248` 现场细化（以此为准）：该字段的拒绝是 _attempt 作用域_ 的** —— 同一份 payload 在**同一 `attempt_id`** 下 **0 胜 / 9 败**（含紧凑载荷对照 ⇒ 排除"载荷太大"；含 `criterion` 逐字照抄 ⇒ 排除"必须逐字"；含 `re-claim` 后重试），而 `reassign_task(<同一成员>)` **换发新 `attempt_id`** 后**第 1 次即被接受**（`t248` attempt 2）⇒ ★★ **出路 = 请 captain 换发一次 attempt（不必换人、不得改 `failed`）**；★ `re-claim` **不换 id** ⇒ 对旧 attempt **无用**。
  ★ **累计（当时值）**：**该字段 ≈ 4 胜 / 14 败**；**其它三字段 ≈ 15 胜 / 0 败**。★ **另注（`t227` 提供，必须计入）**：`t201` 与 `t204` 那两次被拒**是载荷错误**（漏传 `status`；多传未声明属性 `severity`）⇒ **不得计入"平台偶发"分子**（`P-18`：不得把他因计入本因）。
  ★★ **由台账 _证伪_ 的两条假说**（captain 曾在 `docs/audit/05 §7.41③` 并立 H1／H2，**已由 `§7.42` 更正** —— 本条即更正后的现行版）：
  ① **「带 `status: completed` 的那次提交会把 attempt 收走」—— _假_**：`t221` 第 8／9 步是**连续两次终态提交且都成功**；`t216` 第 6 步是**终态 ＋ `acceptanceResults` 成功**。
  ② **「`acceptanceResults` 这条字段路径恒坏」—— _假_**：`t216` 第 6 步**成功过**。
  ⇒ **（当时登记 —— ★ 已被上文 `t248` 现场细化取代：现役口径 = _attempt 作用域_）`H3 = 偶发性`**（与**字段**相关、**非确定**：`t221` 该字段 **5/5 失败**，而同 `attempt` 下其它三字段 **4/4 成功**且与之**交错**）。★ **样本极小（仅两单）⇒ 只作 _信息项_，不得定性为"平台缺陷"、也不得定性为"顺序所致"**（`P-18`：等级不得升级）。
  ⇒ **处置（纪律）**：① `acceptanceResults` 被拒 ⇒ **先 `claim_task` 同一任务，再重试同一 payload**（`t216` 第 5–6 步即成功先例）；② **重试上限 = 5 次**（`t221` 5 次全败 ⇒ 再多无益）；③ 用尽仍被拒 ⇒ **停手上报**，由 captain 按「**以已入账的 `output` 为准（乙）**」闭合该单（`t221` 先例）；④ **仍建议**把 `acceptanceResults` 放在**较早**位置（非终态字段先提交）—— 但**那只是启发式，不是已证因果**。
  ⇒ **判别实验（低成本、已做过）**：把「**非终态 ＋ `acceptanceResults`**」当**关键格** —— ★ **当时值 = 1 胜 / 7 败**（`t222` 胜；`t221` 2 败；`t223` 5 败），而其它三字段在同一批 attempt 下 **≈ 11 胜 / 0 败**。
  ⇒ ★★ **因此本仓的现行做法：每单的 `output` 必须「自证为验收记录」** —— 即 `output` 内**逐条**列出该单 `acceptance` 的**全部条目**（条数一致、内容对应）并在开头写明**「`acceptanceResults` 未入账 ⇒ 以本 `output` 为准（乙）」**；captain 收单时**按（乙）闭合**并在 `docs/audit/05` 记「该单缺结构化验收字段」。⇒ **不得**因为该字段常被拒就**省略 `output` 里的验收证据**（那是把工具侧限制升级成"证据可以少给"）。
  ★★ **（乙）路线的 _适用边界_（`t289` 现场，等级 = 可复现；★ 由「未测之数不得进证据位」同族的**承诺与载荷一致性**推广而来）**：**（乙）只对 `kind=work`（及不强制该字段的 kind）成立；`kind=implementation` / `repair` 的 _终态_ 硬依赖 `acceptanceResults` —— 该字段在本 attempt 下死掉时，这些单的终态会被门禁卡死。**
  **现场逐字**：`t289` 的 `acceptanceResults` **5 次被拒**（均 `Error: stale attempt for task t289: expected the current attempt_id; stop work and request fresh assignment`；长/同长/紧凑/短/`criterion` 逐字照抄五种载荷都试过），而同 attempt 下 `changedPaths`／`commandsRun`／非终态 `output` **全部成功**；★ **决定性一格** = **极小载荷的 `status=completed` 探针**回的**不是** `stale attempt`，而是逐字 **`Error: implementation completion requires passed acceptanceResults for every acceptance item`** ⇒ **该 kind 的终态 = 「必须带该字段」而「该字段不可提交」= 死锁**（`t221`／`t225` 能靠（乙）收住，**它们的 kind 与本条不同**）。
  ⇒ **纪律**：① `kind=implementation` / `repair` 的单，该字段被拒 ⇒ **停手上报，唯一出路 = 请 captain 换发 attempt**（`reassign_task(<同一成员>)`，**不换人**、**不得**自行标 `failed`、**不得**自行重开 —— `t248`／`t289` 先例：换发后第 1 次即被接受）；② ★ **`reassign_task` 会 _重置_ `output`** ⇒ 终态那次调用**必须把 `output` 一并重发**；③ ★ **（乙）与 ① 不得互相套用** —— 把 `kind=work` 的经验用到 `implementation` 上，等于把「工具侧限制」升级成「终态可以不合规」。
  ★ **同轮三条裁定（`t289` 上报，已裁）**：**(a)** 判定面**不扩到全仓**（扩面 = 改判定面规模 `P-23` ＋ 跨文件不可归因 `§1.16` 缺 ③）⇒ 另开独立单；**(b)** 「禁止持连接再取」的**源码级两段式检查法**（**配对定界符**取整段体 ＋ 字面量/`//` 注释**不进判定面** ＋ 可失败对照 ＋ 正对照 ＋ 反自指 ＋ 不可判出口）**升为 `P-` 规则**，登记 `docs/design/决策记录（已定稿）.md §3.10` ＋ `okf/技术债/`（**由主线另开单落地**）；**(c)** **块注释 `/* */` 与原始字符串 `r#"…"#` 的跳过缺口立项**（现役只跳字符串/字符字面量 ＋ `//`）⇒ `okf/技术债/` 待办。

## `t2` 承接块正文（逐块，逐字节原文）

> ★ 源 = `docs/AGENTS.md`（`t2`，2026-09-14）；★ **逐字节**（生成器直接取自 `.t2-preimage/spans.json`，非手抄）；★ 每块的 `SHA256`／规模亦登记于文首。

### 块 `S8-01`（来源 = §8 · `deps` 含 failed 永久阻塞（现场等级原词））

`ED8DAD5773CBE47BDAA6011B49599C669A3CBB0ABFF6012036C72E06F41B1CB5`／163 B

（**captain 本会话现场**，等级 = 可复现；与上一条「`repair` 不得依赖 failed 任务」**同族**，那条只是它的一个**显式子类**）

### 块 `S8-02`（来源 = §8 · 同上（`claim_task` 恒拒回执原词））

`3D4F2675C69357725E8A673BA2263C00FE56F9BC5C4DD18FC44D2E94DEE9F4D1`／92 B

（逐字 `task t259 is blocked by unfinished dependencies: t247 — complete them first`）

### 块 `S8-03`（来源 = §8 · `deps` 阻塞最坏形态（四路全被拒 · 实测））

`FAE822BFE47BDE4FAF44619DDAE325C43C89674BFD0913DEBE2F3167AF0AD161`／492 B

  ★★ **最坏形态（本会话实测）：该阻塞 _不可解_** —— 同一个 `t259` 上，**四条路全被拒**：`claim_task`（依赖）／`reassign_task(assignee="captain")`（`… complete them before captain takeover`）／`update_task(status=cancelled)`（`task t259 is owned by member "技术债"; call agent_teams_reassign_task … before takeover` ⇒ 而 `reassign` 本身又被依赖拒）／**新建同路径单**（`inScope overlaps t259 at src/server/core.rs`）。

### 块 `S8-04`（来源 = §8 · 冻结后果（被冻单与其 inScope 路径 · 实测））

`5757DA3495EC8CAFE202DD1F64FF3171D86BFDF7E454AC5EE209623619D79801`／256 B

  ⇒ ★ **后果：该单与其 `inScope` 路径一起被"冻住"**（本会话：`core.rs` 被 `t259` ＋ `t260` 冻住、`star_region_db.rs` 被 `t260` 冻住）⇒ 该路径上的**一切后续工作**在**该团队生命周期内**都无法派单。

### 块 `S8-05`（来源 = §8 · 透明绕行出路的依据（两条正规路都断 · 逐字回执））

`7C010DEC0926AB13E167DC224C9C7DE755C7BB1DC823651AC5AE944AB593231B`／223 B

依据：`kind=repair` ＋ `inScope=[]` 被拒（逐字 `repair tasks require a non-empty inScope`），而把真实路径写进 `inScope` 又被 `inScope overlaps <被冻单> at <路径>` 拒 ⇒ 两条"正规"路都断。

### 块 `S8-06`（来源 = §8 · 「正文承诺条数 == 结构化字段条数」现场（`t249`））

`629F360AD0B23413B5F0E8CE732ACDCE569C27EDD3C070B7A3A71A8A86D6929D`／584 B

（**captain 本会话现场**，等级 = 可复现）：`t249` 的**正文**写了「逐条列出 `acceptance` 的**全部 4 条**」，而我建单时**漏传 `acceptance` 字段**（该单存储里**既无 `acceptance` 也无 `verify` 数组**）⇒ 成员只能**猜**那 4 条是哪 4 条（它映射到正文「§二 纪律 1~4」并逐条标明，处置**正确**）。★ 后果：本节的**两条门禁**（「`acceptanceResults` 条数 == 派单 `acceptance` 条数」「`commandsRun` 逐条覆盖 `verify`」）在**契约层无法核对** ⇒ **只能靠正文散文**。

### 块 `S8-07`（来源 = §8 · 平台参数台账（七次调用逐条 ＋ 限定））

`528DD628191BD92850C3DDED84F36A8F0A554F372C74596801D20278EEC36373`／644 B

（**`t243` 提供**，等级 = 可复现；★ **只作信息项**）：`t243` 7 次调用逐条 = `claim` ✓ → `in_progress` ✓ → **`acceptanceResults`（单数组）✓** → **`changedPaths` ＋ `commandsRun`（同批两个数组）✗**（回执逐字 `"changedPaths" must be an array`）→ `changedPaths`（单数组）✓ → `commandsRun`（单数组）✓ → `output`＋`completed` ✓ ⇒ **单次调用只放一个数组参数 ⇒ 6 胜 0 败**。★ **限定（不得省略）**：**n = 1 单**，且 `t206` **曾同批三数组成功**过 ⇒ **不得**定性为规则；但这是目前**最具体**的一条可用启发式

### 块 `S8-08`（来源 = §8 · 「锚必须写回 ＋ 结构性清单」现场（`t228`））

`F574A1544932569EDA4399676F27694C639BD636D6C5AEE1AC71049D7EFC6EDC`／486 B

（**`t228` 现场**，等级 = 可复现）：`t228` 用 `## 五、架构概览` 当锚插入新小节，**`old_string` 只含该标题** ⇒ 编辑**把该标题一并替换掉**（标题消失）；它**当场复核标题清单**发现并**恢复**。同批它还踩到：**合并编辑的 `old_string` 跨过了一整条**（`NPC 系统（剧情核心）`）⇒ **该条正文被删**，由 `rg -c '驻留在大陆格子上'` = **0 命中 / exit 1** **暴露**后**逐字恢复**。

### 块 `S8-09`（来源 = §8 · 「描述现状 vs 要求目标」现场实例（重判表））

`F79700CCF4222C2DC4C9857EDA4C46E080580C4D5EADAE5E65090DD1C56E9A90`／217 B

（现场实例：captain 在给验证者的重判表说明里写了"F-1 的判定面是提到计数对象的散文行"，未标"当时形态"，成员据此询问是否要恢复已被实测证伪的整行判据。）

### 块 `S8-10`（来源 = §8 · 现役结论的读数（0 胜 / 9 败））

`A2925FA64D15BADB2D7D8DB7D40C327A4EE8D6765F8C1C871D6B9CA53ED53B57`／141 B

（同一份 payload 在同一 `attempt_id` 下 **0 胜 / 9 败**；`reassign_task` 换发新 `attempt_id` 后曾**第 1 次即被接受**）

### 块 `S8-11`（来源 = §8 · `verification` 终态门禁回执原词）

`A9227BA326A3F4A49ACF8CECCF739C60B7822F431434EC791EA31F69F4F1AC7F`／98 B

（逐字 `verification completion requires passed acceptanceResults for every acceptance item`）

### 块 `S8-12`（来源 = §8 · 「换发不保证奏效」现场（`t315` 7 连拒））

`75093EF33B490E00D05002A62B6C3035766D9CB9540FEF7F5DACB92C52D5B9C3`／158 B

 —— `t315` 上 **attempt 1 拒 4 次 ＋ 换发后 attempt 2 拒 3 次 = 7 连拒**（与 `t248`／`t257` 的"换发后第 1 次即接受"**不一致**）

### 块 `S8-14`（来源 = §8 · 同轮裁定 (b) 的判据清单全文）

`BEEBB844737D60C15F548837F842892F0A082AEAF54BE1642E80767929C24498`／158 B

（**配对定界符**取整段体 ＋ 字面量/`//` 注释**不进判定面** ＋ 可失败对照 ＋ 正对照 ＋ **反自指** ＋ **不可判出口**）

### 块 `S8-15`（来源 = §8 · 同轮裁定 (c) 的缺口立项内容）

`DFE757199F27C0779D1769D178166D6C4474BA07FBC80717FC3FD19DF4299924`／74 B

**块注释 `/* */` 与原始字符串 `r#"…"#` 的跳过缺口立项** 

