---
type: 规范标准
title: 开放知识格式·中文适配版 (OKF-CN) v0.2
description: 基于 Google Cloud Open Knowledge Format v0.2 规范全文的汉化版本，融合中文社区 i18n 扩展提案，定义面向中国开发者与 AI Agent 的中文知识表示标准。
lang: zh
canonical: /spec/okf-cn-spec.md
tags: [规范, 标准, OKF-CN, 知识格式, Markdown, 中文适配]
generated:
  by: human:administrator
  at: '2026-07-26T00:00:00+08:00'
status: stable
sources:
  - resource: https://github.com/GoogleCloudPlatform/knowledge-catalog/blob/main/okf/SPEC.md
    id: okf-v0.2-spec
    title: OKF v0.2 官方规范
  - resource: https://github.com/yzfly/awesome-okf
    id: awesome-okf
    title: OKF 中文社区资料与工具库
  - resource: https://okf.md/
    id: okf-home
    title: OKF 官方网站
---

# 开放知识格式·中文适配版 (OKF-CN)

**版本**: 0.2  
**发布状态**: 稳定版 (stable)  
**基线规范**: [Open Knowledge Format v0.2](https://github.com/GoogleCloudPlatform/knowledge-catalog/blob/main/okf/SPEC.md)  
**许可协议**: MIT  
**适用语言**: 中文（zh / zh-Hans）

---

## 1. 动机与目标

### 1.1 问题背景

在 AI Agent（智能体）时代，知识管理面临三大困境：

1. **碎片化**：企业知识散落在 Wiki、飞书文档、Notion、GitHub Issue、代码注释等数十个系统中，缺少统一表达方式；
2. **不可消费**：大多数知识格式是针对人类阅读设计的（富文本、PDF），Agent 难以解析和交叉引用；
3. **缺乏溯源**：知识从何处来、经过何人审核、是否已过期——这些关键信息无可查证。

### 1.2 OKF 的解决方案

OKF 提供了一种**极简但严格**的知识表示约定：纯 Markdown 文件 + YAML 前置元数据（frontmatter） + 目录树组织。它不绑定任何数据库、工具链、或 Schema 注册中心。任何 AI Agent 或人类读者只需阅读 `index.md` 即可理解整个知识包的结构。

### 1.3 OKF-CN 的定位

OKF-CN 是 OKF 规范的**中文本地化适配版本**，在 100% 兼容 OKF v0.2 的基础上增加了：

- 全文汉化翻译（术语中英对照，保留英文原词便于搜索）
- 中文社区 i18n 扩展（`lang` 与 `canonical` 字段）
- 面向中文项目的类型（type）分类体系建议
- 中文化完整示例
- 中文场景最佳实践

> **兼容性承诺**：任何符合 OKF-CN 的知识包，也必然符合 OKF v0.2 规范。OKF-CN 仅增加推荐约定，不修改任何硬性要求（MUST）。

---

## 2. 术语表

本文档中使用的关键术语及其中文/英文对照：

| 英文术语 | 中文术语 | 定义 |
|----------|----------|------|
| Knowledge Bundle | 知识包 | 一个自包含的目录树，包含多个概念文档。是知识分发的基本单位。 |
| Concept | 概念 | 单个知识单元，对应一个 Markdown 文件。 |
| Concept ID | 概念标识符 | 文件路径去掉 `.md` 后缀后的字符串。 |
| Frontmatter | 前置元数据 | 文件开头 `---` 包裹的 YAML 块，包含所有结构化元数据。 |
| Body | 正文 | frontmatter 之后的所有 Markdown 内容。 |
| Source | 来源 | 概念所派生或引用的外部材料，记录在 `sources` 字段中。 |
| Provenance | 溯源 | `sources` 字段记录的一组来源信息，用于追溯知识的出处。 |
| Credibility Signal | 可信信号 | 每个来源可携带的客观信息（作者、使用次数、最近修改日期），由消费者自行推断信任度。 |
| Actor | 执行者 | 动作的执行者标识，分为 agent（智能体）、human（人）、process（自动化流程）三类。 |
| Trust Tier | 信任等级 | 根据 `verified` 字段推导的等级：未验证、机器确认、人工审核。 |
| Attested Computation | 可证明计算 | 一种特殊概念类型（`type: Attested Computation`），携带可被独立审核的计算逻辑。 |
| Executor | 执行器 | 运行计算的指令/代码，返回 receipt（收据）。 |
| Attester | 审核器 | 确定性代码，检查 receipt 并返回通过/失败裁决。 |
| Receipt | 执行收据 | 每次计算运行时产生的证据，不在知识包中持久存储。 |

---

## 3. 知识包结构

### 3.1 目录约定

知识包以目录树形式组织，每个子目录代表一个知识领域分组：

```
知识包根目录/
├── index.md            # 可选：包级目录清单
├── log.md              # 可选：包级变更日志
├── 根级概念文件.md     # 放在根目录的概念
└── 子领域/             # 子目录用于领域分组
    ├── index.md        # 领域目录清单
    ├── log.md          # 领域变更日志
    ├── 概念文档.md
    └── ...
```

### 3.2 保留文件名

以下文件名具有特殊用途，不应作为普通概念文档使用：

| 文件名 | 中文名称 | 用途 |
|--------|----------|------|
| `index.md` | 目录索引 | 列出该目录下所有概念的清单，支持渐进式暴露。包根目录的 `index.md` 可以包含 `okf_version` 声明。 |
| `log.md` | 变更日志 | 按日期倒序记录该范围内所有知识的增删改历史。 |

### 3.3 分发形式

知识包可以以下列形式分发：

- **Git 仓库**（推荐）：利用 Git 的版本控制、diff 对比和分支协作能力
- **tar/zip 压缩包**：离线分发场景
- **现有仓库的子目录**：嵌入已有项目中

---

## 4. 概念文档规范

### 4.1 文件结构

每个概念文档是一个 UTF-8 编码的 Markdown 文件，包含两部分：

1. **YAML 前置元数据（frontmatter）**：以 `---` 开头和结尾的 YAML 块
2. **Markdown 正文（body）**：frontmatter 之后的所有内容

```markdown
---
type: 数据库表
title: 用户订单表
lang: zh
---

# 用户订单表

## 概述
存储所有用户的订单数据……
```

### 4.2 Frontmatter 字段完整定义

#### 4.2.1 必需字段

| 字段 | 类型 | 说明 |
|------|------|------|
| `type` | 字符串 | **唯一必需字段**。描述概念的种类。没有中央注册表，生产者自行定义，消费者应容错未知值。 |

#### 4.2.2 推荐字段

| 字段 | 类型 | 说明 |
|------|------|------|
| `title` | 字符串 | 人类可读的概念标题。缺失时消费者可从文件名推导。 |
| `description` | 字符串 | 一句话摘要，描述该概念的核心内容。 |
| `resource` | 字符串 | URI，指向该概念描述的实际资产（数据库表链接、API 端点、文件路径等）。纯抽象概念可省略。 |
| `tags` | 字符串数组 | 跨概念的分类标签，例如 `[销售, 订单]`。支持中文标签。 |

#### 4.2.3 溯源头（Provenance）字段

用于追溯知识的来源和出处。每个概念的 `sources` 字段是一个来源对象数组：

```yaml
sources:
  - resource: https://example.com/doc   # 必需：URL 或包内路径
    id: doc-v1                           # 推荐：稳定标识，正文脚注引用
    title: 原始设计文档                   # 推荐：可读标签
    author: human:张三                    # 可选：来源作者（Actor 约定）
    usage_count: 1523                    # 可选：使用次数（需配合 usage_window）
    last_modified: '2026-06-15'          # 可选：来源最后修改日期
```

**全局 `usage_window`**：当多个来源共享同一统计周期时，可在 `sources` 同级设置：

```yaml
sources:
  - resource: ... usage_count: 100
  - resource: ... usage_count: 200
usage_window:
  from: '2026-01-01'
  to: '2026-06-30'
```

**正文脚注溯源**：在 Markdown 正文中使用脚注引用来源：

```markdown
该字段的定义参照了官方文档[^doc-v1]。

[^doc-v1]: 原始设计文档 v1.0
```

脚注标签必须与 `sources[].id` 严格对应，确保即使列表重排也能稳定溯源。

#### 4.2.4 信任信号（Trust）字段

```yaml
generated:
  by: human:李四           # 必需：创建/最后修改者（Actor 约定）
  at: '2026-07-26T14:30:00+08:00'  # 必需：ISO 8601 时间戳

verified:
  - by: human:王五         # 审核者
    at: '2026-07-26T16:00:00+08:00'  # 审核时间
```

**信任等级推导规则**：

1. 无 `verified` 字段 → **未验证（unverified）**
2. `verified` 中无 `human:` 前缀 → **机器确认（machine-confirmed）**
3. `verified` 中至少一个 `human:` → **人工审核（human-reviewed）**

#### 4.2.5 生命周期（Lifecycle）字段

```yaml
status: stable            # draft（草稿）| stable（稳定）| deprecated（已弃用）
stale_after: '2027-01-01' # 绝对过期日期 YYYY-MM-DD
```

- `status` 未设置时默认为 `stable`
- `stale_after`：当当前日期 ≥ 该日期时概念标记为"已过期"
- 采用**绝对日期**而非相对 TTL，避免计算依赖链

#### 4.2.6 OKF-CN 扩展字段（i18n）

基于中文社区 [awesome-okf](https://github.com/yzfly/awesome-okf) 的 i18n 提案，OKF-CN 正式纳入以下可选字段：

```yaml
lang: zh                  # BCP 47 语言标签，标识正文语言
canonical: /path/to/main.md  # 指向同概念的主语言版本
```

| 字段 | 类型 | 说明 |
|------|------|------|
| `lang` | 字符串 | BCP 47 语言标签。中文知识包必须使用 `zh` 或 `zh-Hans`。缺省表示未声明。 |
| `canonical` | 字符串 | 指向同概念"主语言"版本的概念 ID。使多语言变体收敛到同一个源头。 |

**多语言文件组织**（二选一）：

1. **并列文件**：`orders.md`（主语言） + `orders.zh.md`（中文变体）
2. **并列目录**：`en/orders.md` + `zh/orders.md`

#### 4.2.7 Actor 约定（执行者标识）

所有涉及身份标识的字段（`generated.by`、`verified[].by`、`sources[].author`）使用统一前缀：

| 前缀 | 含义 | 示例 |
|------|------|------|
| `agent/` | AI 智能体或工具 | `agent/gemini-2.5-pro`、`agent/claude-code` |
| `human:` | 人类个人 | `human:张三`、`human:ahormati` |
| `process:` | 自动化流程 | `process:finance-nightly`、`process:每日数据同步` |

**信任等级判断完全依赖 `human:` 前缀**。`agent/` 和 `process:` 均视为机器角色。

#### 4.2.8 自定义扩展字段

生产者可以添加**任意额外字段**。消费者必须保留未知字段且不得因未知字段而拒绝文档。

### 4.3 正文结构约定

正文为自由 Markdown，但推荐使用结构化内容（标题层级、列表、表格、代码块）。

以下标题具有**约定含义**：

| 标题（英文） | 标题（中文） | 用途 |
|--------------|--------------|------|
| `# Schema` | `# 结构定义` | 描述资产的字段/列结构 |
| `# Examples` | `# 使用示例` | 具体的使用案例 |
| `# Computation` | `# 计算逻辑` | 代码块，用于 Attested Computation 类型的计算定义 |
| `# Notes` | `# 备注` | 补充说明、注意事项 |

---

## 5. 可证明计算（Attested Computation）

OKF v0.2 引入的核心新能力——让消费者能**证明**某个数值是按官方核准方式计算得出的。

### 5.1 设计理念

- 每个计算是一个独立概念（`type: Attested Computation`）
- 普通概念（如指标 Metric）通过 Markdown 链接引用计算定义
- 计算逻辑、参数、审核者与知识叙述分离
- 一个计算可用于多个业务场景

### 5.2 专用字段

```yaml
type: Attested Computation
runtime: bigquery          # 必需：运行环境（bigquery/dbt/python/...）
parameters:                # 参数列表
  - name: fiscal_year
    type: integer
    required: true
  - name: segment
    type: string
    required: false
computation: /references/revenue.sql  # 可选：计算文件路径。缺失时取正文 # Computation 下代码块
executor:
  resource: /references/runner.py     # 执行指令路径
  receipt: [job_id, executed_sql, result]  # 执行必须返回的字段
attester:
  resource: /references/check.py      # 确定性审核代码路径
```

### 5.3 审核流程

```
参数绑定的计算逻辑 → 执行器运行 → 产生收据(receipt)
                                    ↓
                              审核器检查收据
                              ↙            ↘
                         通过(attested)   失败(failed)
```

**审核（Attestation）与验证（verified）的区别**：
- `verified`：文档级审核，确保"定义本身"符合政策（慢速，记录在包内）
- `Attestation`：运行时审核，确保"本次执行"合规（快速，不存入包内）

---

## 6. 交叉链接

概念之间使用**标准 Markdown 链接**建立关系。

### 6.1 链接形式

**包内绝对路径**（推荐）：以 `/` 开头，相对于知识包根目录。

```markdown
参见 [用户订单表](/data/tables/orders.md)
```

**包内相对路径**：Markdown 标准相对路径。

```markdown
参见 [订单结构](./orders.md)
```

### 6.2 链接语义

- 链接表示两个概念之间存在**某种关系**
- 关系的具体类型由上下文描述，不由链接本身定义
- 消费者**必须容忍断链**（目标文件不存在不视为格式错误，视为尚未创建的知识）

### 6.3 URL 与路径接受位置

以下字段均接受 URL、包内路径或相对路径：
- `resource`
- `sources[].resource`
- `computation`
- `executor.resource`
- `attester.resource`

**约定目录**：`references/` 可用于存放外部材料的镜像、执行脚本、审核代码等辅助文件。

---

## 7. 目录索引（index.md）

任何目录都可以有 `index.md`，提供该目录下知识的导航清单。

### 7.1 格式约定

```markdown
# 领域名称

## 第一组
- [概念标题](./concept-a.md) — 一句话描述
- [概念标题](./concept-b.md) — 一句话描述

## 第二组
- [概念标题](./concept-c.md) — 一句话描述
```

### 7.2 包根 index.md 特殊规定

包根目录的 `index.md` 可以包含 frontmatter，用于声明知识包元信息：

```yaml
---
type: KnowledgeBundle
title: 我的知识库
okf_version: "0.2"
lang: zh
---
```

非根目录的 `index.md` 不应包含 frontmatter。

---

## 8. 变更日志（log.md）

任何层级都可以有 `log.md`，记录该范围内的变更历史。

### 8.1 格式约定

- **最新日志在最上面**（倒序）
- 日期标题使用 `## YYYY-MM-DD`
- 每条日志以**加粗的动作词**开头

```markdown
## 2026-07-26
* **创建**：新增 [订单表](/data/tables/orders.md) 概念文档
* **更新**：修正 [用户表](/data/tables/users.md) 中的字段类型

## 2026-07-25
* **初始化**：建立知识包基础结构
```

### 8.2 推荐动作词

| 中文动作词 | 含义 |
|------------|------|
| **创建** | 新增概念文档 |
| **更新** | 修改已有概念的内容或元数据 |
| **弃用** | 标记概念为 deprecated |
| **归档** | 移除概念（移至归档目录） |
| **初始化** | 知识包创建 |
| **审核** | 通过人工审核 |

---

## 9. 合规性（Conformance）

### 9.1 最小合规要求

一个 OKF-CN 知识包必须满足：

1. 所有非保留文件名的 `.md` 文件**必须**包含可解析的 YAML frontmatter
2. Frontmatter 中**必须**包含非空的 `type` 字段
3. 如存在 `index.md` 或 `log.md`，必须遵循本文档约定的结构
4. **OKF-CN 额外要求**：所有概念文档建议声明 `lang: zh`

### 9.2 消费者容错规则

消费者**必须**能处理以下情况，不得因此拒绝整个知识包：

- 缺失推荐字段（`title`、`description`、`sources` 等）
- 未知的 `type` 值
- Frontmatter 中存在未知的自定义字段
- 断链（目标文件不存在）
- 缺失 `index.md`

消费者**应当**：
- 正确解析信任等级（未验证/机器确认/人工审核）
- 根据 `stale_after` 标记过期概念
- 呈现 Attestation 失败信息（而非静默丢弃）

---

## 10. OKF-CN 类型（type）分类体系

OKF 规范不强制 `type` 的取值，但 OKF-CN 推荐以下分类体系以提升一致性。以下分类基于本知识库的实际使用经验，按知识域组织，便于 AI 和人类读者按领域快速定位。

### 10.1 元类型

用于知识包自身的结构化文件，不与具体游戏知识域绑定：

| type 值 | 适用场景 |
|---------|----------|
| `KnowledgeBundle` | 知识包根 `index.md` |
| `规范标准` | 规范、标准、协议定义文档（如本文件） |
| `目录索引` | 子目录的 `index.md`，用于知识域导航 |

### 10.2 知识域类型

知识内容按所属知识域分类，每个 type 对应一个明确的语义边界：

| type 值 | 所属知识域 | 适用场景 |
|---------|-----------|----------|
| `配置表` | 数据字典 | 数据库表结构定义 |
| `网络协议` | 数据字典 | 网络消息类型与格式定义 |
| `枚举定义` | 数据字典 | 枚举值与常量定义 |
| `术语参考` | 数据字典 | 项目术语的权威定义文档 |
| `系统架构设计` | 系统架构 | 项目结构、模块组织、消息流程、开发日志、架构决策 |
| `玩法系统设计` | 核心玩法 | 生灵、技巧、属相克制、损伤状态等游戏机制定义 |
| `算法描述` | 核心玩法 | 系统级机制算法（如评分公式、生成逻辑） |
| `战斗系统设计` | 战斗引擎 | 回合流程、伤害计算、效果管线 |
| `探索系统设计` | 探索系统 | 星域结构、探索引擎 |
| `客户端设计` | 客户端 | 界面交互、网络层、账号安全、动画设计 |
| `玩家指南` | 玩家指南 | 面向玩家的游戏机制说明 |

> **一致性要求**：同一知识域内应统一使用对应的 type 值。为新增概念分配 type 时，先判断其所属知识域，再从上表选择匹配的类型。如确需新增 type 值，应在 `index.md` 类型体系表中同步注册。

### 10.3 命名模式与启发式规则

OKF-CN 的 type 值遵循以下命名约定，AI 可据此推断未知 type 的语义：

- **元类型**（`KnowledgeBundle`、`规范标准`、`目录索引`）：描述知识包自身的元结构，不承载游戏知识内容。
- **数据型**（`配置表`、`网络协议`、`枚举定义`、`术语参考`）：以名词命名，描述静态数据结构或协议定义。
- **设计型**（`{领域}系统设计`、`客户端设计`）：以 `设计` 结尾，描述某领域/模块的架构与机制设计。命名模式为「领域名 + 系统设计」，如 `玩法系统设计`、`战斗系统设计`、`探索系统设计`。
- **算法型**（`算法描述`）：描述独立于具体系统的通用算法机制。
- **指南型**（`玩家指南`）：以 `指南` 结尾，面向终端用户而非开发者。

> **向后兼容提示**：OKF-CN v0.2 初版曾推荐 `系统设计`、`游戏数据`、`项目概述` 等通用 type 值，现已被上述领域特化 type 取代。新知识包应优先使用本表定义；已有知识包可逐步迁移，迁移时在 `log.md` 中记录变更。

---

## 11. 版本声明

知识包在根 `index.md` 中用 frontmatter 声明目标规范版本：

```yaml
okf_version: "0.2"
```

版本策略：
- 向后兼容的变更（新增可选字段）→ 次版本号递增
- 破坏性变更（修改或删除现有字段）→ 主版本号递增

---

## 12. 完整示例

### 12.1 基础知识概念

```markdown
---
type: 数据库表
title: 用户订单表 (orders)
description: 存储所有用户的订单主数据，按创建时间分区存储
resource: bigquery://project.dataset.orders
lang: zh
tags: [销售, 订单, 核心数据]
generated:
  by: human:张三
  at: '2026-07-26T10:00:00+08:00'
verified:
  - by: human:李四
    at: '2026-07-26T15:00:00+08:00'
status: stable
sources:
  - resource: https://wiki.example.com/orders-design
    id: orders-design
    title: 订单系统设计文档
    author: human:王五
    last_modified: '2026-06-01'
---

# 用户订单表

## 概述

`orders` 表存储所有已确认的用户订单，按 `created_date` 分区。

## 结构定义

| 字段名 | 类型 | 说明 |
|--------|------|------|
| `order_id` | STRING | 订单唯一标识，UUID v4 |
| `user_id` | STRING | 关联用户 ID |
| `amount` | FLOAT64 | 订单金额（元） |
| `status` | STRING | 状态：pending/confirmed/shipped/cancelled |
| `created_date` | DATE | 创建日期（分区键） |

## 使用示例

```sql
SELECT status, COUNT(*) AS cnt
FROM orders
WHERE created_date >= '2026-01-01'
GROUP BY status;
```

## 备注

- 金额单位为人民币（元）
- 表设计依据 [原始设计文档][^orders-design]
- 数据保留策略：保留最近 3 年数据
```

### 12.2 Attested Computation 示例

```markdown
---
type: Attested Computation
title: 年度营收计算
description: 按财年汇总已确认收入的营收计算
runtime: bigquery
lang: zh
parameters:
  - name: fiscal_year
    type: integer
    required: true
tags: [财务, 营收]
generated:
  by: human:财务组
  at: '2026-07-01T00:00:00+08:00'
verified:
  - by: human:审计组
    at: '2026-07-15T00:00:00+08:00'
status: stable
stale_after: '2027-01-01'
---

# 年度营收计算

## 计算逻辑

```sql
SELECT SUM(amount) AS revenue
FROM finance.recognized_revenue
WHERE fiscal_year = @fiscal_year;
```
```

### 12.3 多语言概念（中文变体指向主版本）

```markdown
---
type: 数据库表
title: 用户订单表
lang: zh
canonical: /data/tables/orders.md
description: 存储所有用户订单数据（中文翻译版）
generated:
  by: agent/gemini-2.5-pro
  at: '2026-07-26T00:00:00+08:00'
---

# 用户订单表

本文件为 `/data/tables/orders.md` 的中文翻译版本。
关于字段定义和最新更新，请参考 [主语言版本](/data/tables/orders.md)。
```

---

## 13. 从 v0.1 迁移

OKF v0.1 用户如需迁移至 v0.2 / OKF-CN：

1. 将 `timestamp` 字段替换为 `generated: { by, at }`
2. 将正文中的 `# Citations` 部分移至 frontmatter 的 `sources` 字段
3. 添加 `lang: zh` 声明（OKF-CN 特有）
4. （可选）添加 `status`、`verified`、`stale_after` 等生命周期字段

---

## 附录 A：与官方 OKF v0.2 的差异对照

| 维度 | OKF v0.2 | OKF-CN v0.2 |
|------|----------|-------------|
| 基础规范 | 英文原文 | 全文汉化翻译 |
| `lang` 字段 | 未定义 | 正式纳入，推荐 `zh` |
| `canonical` 字段 | 未定义 | 正式纳入，支持多语言溯源 |
| type 分类 | 无推荐 | 提供中文 type 分类体系 |
| 示例 | 英文示例 | 全中文示例 |
| 文档语言 | English | 中文（术语保留英文原文） |
| 兼容性 | OKF v0.2 合规 | 100% 向下兼容 OKF v0.2 |

---

## 附录 B：快速检查清单

创建一个符合 OKF-CN 的知识包时，请确认：

- [ ] 根目录包含 `index.md`
- [ ] 每个 `.md` 文件前端使用 `---` 包裹的 YAML frontmatter
- [ ] 每个概念文档的 frontmatter 包含非空 `type` 字段
- [ ] 所有文档声明 `lang: zh`
- [ ] `type` 值来自推荐的分类体系（或自定义但保持一致）
- [ ] `title` 使用中文
- [ ] 交叉链接使用包内绝对路径（以 `/` 开头）
- [ ] `log.md` 记录变更历史（按 `## YYYY-MM-DD` 分组）
- [ ] 首次出现的专业术语使用 "英文原词（中文翻译）" 格式
- [ ] 存在 `index.md` 的子目录均正确列出其下概念
