---
name: okf-knowledge-system
overview: 为 semon 项目一次性创建完整的 OKF 知识管理体系，包含 17 个中文 Markdown 文件，覆盖数据字典、系统架构、核心玩法、战斗引擎、探索系统和客户端六大知识域。
todos:
  - id: create-index-and-dir
    content: 创建 okf/ 目录结构与总索引 okf/index.md，更新 README.md 添加知识库入口链接
    status: completed
  - id: create-data-dict
    content: 创建数据字典文件：数据库表结构.md、消息类型枚举.md、枚举与常量.md
    status: completed
    dependencies:
      - create-index-and-dir
  - id: create-architecture-gameplay
    content: 创建系统架构与核心玩法文件：项目结构.md、消息流程.md、生灵系统.md、属相克制矩阵.md、技巧系统.md、损伤状态.md
    status: completed
    dependencies:
      - create-index-and-dir
  - id: create-battle
    content: 创建战斗引擎文件：回合流程.md、伤害计算.md、效果管线.md
    status: completed
    dependencies:
      - create-architecture-gameplay
  - id: create-exploration-client
    content: 创建探索系统与客户端文件：星域结构.md、探索引擎.md、界面与交互.md、网络层.md
    status: completed
    dependencies:
      - create-architecture-gameplay
---

## 产品概述

为 Semon 项目创建完整 OKF（Open Knowledge Format）知识库，使 AI Agent 能通过统一格式理解项目的全部知识资产。知识库覆盖数据字典、系统架构、核心玩法、战斗引擎、探索系统、客户端六大知识域，共 17 个 Markdown 文件。

## 核心功能

- **总索引入口**：`okf/index.md` 作为知识库总索引，按知识域分类导航到各概念文件
- **数据字典**：完整记录 3 个数据库的表结构、50+ 消息类型枚举、15+ 枚举值定义及常量
- **系统架构**：项目模块结构、编译模式、核心技术栈、关键消息流程的文本化描述
- **核心玩法**：生灵系统的养成规则、13 种属相克制关系、技巧系统、损伤状态机制
- **战斗引擎**：回合制战斗的完整生命周期、伤害计算公式、42 种效果管线架构
- **探索系统**：星域/星球/大陆/格子层级结构、旅行与探索引擎核心逻辑
- **客户端知识**：GUI 页面清单与交互设计、网络层熔断器与断线重连机制
- **现有资产保护**：README.md 保留为精简项目入口；docs/ 目录保持不变，OKF 通过 relates 字段引用

## 技术方案

### 技术选型

- **文件格式**：Markdown（`.md`），纯文本，Git 友好
- **元数据格式**：YAML Frontmatter（OKF 规范要求）
- **命名规范**：文件名和内容全部使用中文
- **目录位置**：`okf/` 与 `docs/` 平级，互不干扰

### 实施方法

**内容提取策略**：从以下源文件中提取并结构化知识：

- README.md（680行）— 项目概述、功能说明、架构图
- docs/（12个文件）— 战斗设计、游戏机制、业务逻辑梳理
- src/common/types.rs（1757行）— 所有类型定义、枚举、常量
- src/server/*.rs — 数据库 Schema、核心逻辑

**OKF 规范要点**：每个文件包含：

1. YAML Frontmatter：`type`（概念分类）、`title`（中文标题）、`tags`（标签列表）、`relates`（关联文件）、`timestamp`（更新时间）、`status`（draft/stable/deprecated）
2. Markdown Body：结构化文档内容，含标题、表格、代码块、交叉引用

**类型体系**：

| type 值 | 用途 |
| --- | --- |
| `index` | 索引/总览页 |
| `data-table` | 数据库表结构 |
| `message-type` | 网络消息类型 |
| `enum-definition` | 枚举值定义 |
| `architecture` | 架构/模块/流程 |
| `gameplay-concept` | 玩法设计 |
| `battle-concept` | 战斗设计 |
| `exploration-concept` | 探索设计 |
| `client-design` | 客户端设计 |


### 目录结构

```
okf/
├── index.md                          # [NEW] 知识库总索引，按六大知识域分类导航
├── 数据字典/
│   ├── 数据库表结构.md                # [NEW] 用户.db(用户表/生灵表+探索4表)、生灵.db(模板/技巧/作用模板/效果模板)、星域.db(9表)
│   ├── 消息类型枚举.md                # [NEW] 50+消息变体，含登录/注册/生灵/战斗/探索/客户端推送分区
│   └── 枚举与常量.md                  # [NEW] 属相13/成长阶段5/技巧类型3/损伤状态5/战斗时点19/效果类型42等全部枚举+阈值常量
├── 系统架构/
│   ├── 项目结构.md                    # [NEW] 模块地图、文件职责、编译模式(feature-gated)、技术栈
│   └── 消息流程.md                    # [NEW] 登录/注册/捕获生灵/战斗回合/调整技巧/星域探索完整消息流
├── 玩法设计/
│   ├── 生灵系统.md                    # [NEW] 成长阶段晋升、经验值曲线、群类值/天赋值/练习度/喜好、已学技巧vs常用技巧、蛋孵化
│   ├── 属相克制矩阵.md                # [NEW] 13种属相、4档倍率矩阵、免疫关系、解析器
│   ├── 技巧系统.md                    # [NEW] 三种类型属性、解锁机制、常用技巧调整流程
│   └── 损伤状态.md                    # [NEW] 5种损伤×2程度、症状BUFF效果表、损伤值积累与衰减
├── 战斗系统/
│   ├── 回合流程.md                    # [NEW] 完整回合生命周期(8阶段)、先后手判定、换场与力竭中断栈、PVP/PVE差异
│   ├── 伤害计算.md                    # [NEW] 伤害公式、能力值系统、超常发挥、状态修正
│   └── 效果管线.md                    # [NEW] 42种效果清单、19个战斗时点、效果注册表架构
├── 探索系统/
│   ├── 星域结构.md                    # [NEW] 星域/星球/大陆/格子层级、地形类型7种、高度系统
│   └── 探索引擎.md                    # [NEW] 旅行/探测舱着陆/八方向移动/能源/救援/事件触发
└── 客户端/
    ├── 界面与交互.md                  # [NEW] 10+页面清单、弹窗系统、账号记忆、熔断状态展示
    └── 网络层.md                      # [NEW] 熔断器状态机、断线重连(PVP累计时间差/PVE12小时)、帧协议、心跳
```

### 实施要点

- **内容准确性**：所有数据库字段、枚举值、常量数值必须与源代码一致，不可编造
- **交叉引用**：使用 `relates` 字段建立概念间关联，引用 docs/ 中的详细设计文档路径
- **简化图表**：战斗时间线等复杂逻辑优先用文字描述+简单表格，避免需要渲染的 mermaid 图表
- **README.md 更新**：在现有 README.md 顶部添加指向 `okf/index.md` 的链接，标记为"AI 知识库入口"