---
name: docs迁移入okf
overview: 将 docs/ 12个文件完全迁移入 okf/ 知识体系：4个深度合并到现有OKF、6个新建迁入、2个时间线归档；新增"玩家指南"知识域；更新 index.md 导航与所有交叉引用；最终删除 docs/ 目录。
todos:
  - id: deep-merge-4
    content: 深度合并4个docs文件内容到现有OKF：克制矩阵→属相克制矩阵.md、常用技巧→技巧系统.md、战斗流程当前实现+战斗流程设计→回合流程.md/伤害计算.md/效果管线.md
    status: completed
  - id: create-new-8
    content: 新建8个OKF文件：生灵生成逻辑.md、生灵获取流程.md、账号与密码安全.md、动画增强计划.md、探索引擎开发计划.md、开发日志.md、开发方向决策记录.md、玩家指南/玩家机制指南.md
    status: completed
  - id: update-index
    content: 更新 okf/index.md：新增8个文件入口+玩家指南知识域、移除docs/关联引用、更新关联资产描述
    status: completed
    dependencies:
      - deep-merge-4
      - create-new-8
  - id: update-refs
    content: 用 [subagent:code-explorer] 搜索全部 docs/ 引用并批量更新9处路径，修正数据库表结构.md的错误引用
    status: completed
    dependencies:
      - deep-merge-4
      - create-new-8
  - id: delete-docs
    content: 删除 docs/ 目录，确认 okf/ 体系完整无遗漏
    status: completed
    dependencies:
      - update-index
      - update-refs
---

## 用户需求

将 `docs/` 目录下全部 12 个 Markdown 文件完全迁移入 `okf/` 知识管理体系，迁移完成后删除 `docs/` 目录。

### 补充澄清

- docs/ 目录迁移完成后直接删除，避免双重知识源
- 同步更新所有引用 `docs/` 路径的位置（OKF frontmatter relates 字段、README.md、OKF 项目结构文档中的目录树）
- 游戏机制wiki.md 单独新建"玩家指南"知识域，不归入玩法设计

### 迁移分类

**深度合并（4个）**：docs 文件内容与现有 OKF 高度重叠，提取独有实现细节合并进对应 OKF 文件，原文件不单独保留。

**新建迁入（6个）**：docs 文件内容在 OKF 中无对应，添加 OKF frontmatter 后新建文件迁入对应知识域。

**时间线归档（2个）**：开发日志和开发方向决策记录，添加 frontmatter 后归入系统架构知识域。

### 最终 OKF 结构

25 个文件，7 个知识域（新增"玩家指南"知识域）。

## 核心功能

- 将 12 个 docs 文件的内容无损迁移到 okf/ 体系
- 4 个深度合并文件保留原 docs 的独有实现细节（解析器流程、消息协议表、发包时序、NPC AI 策略等）
- 8 个新建文件添加标准 OKF frontmatter（type/tags/relates/timestamp/status）
- 更新 okf/index.md 导航，新增 8 个文件入口和 1 个知识域
- 批量更新 9 处 docs/ 路径引用，指向新的 okf/ 位置
- 删除 docs/ 目录

## 技术方案

### 迁移策略

采用"三分类处理"策略，确保零信息丢失：

1. **深度合并类**：逐行对比 docs 源文件与 OKF 目标文件，提取 OKF 未收录的独有章节（如解析器实现流程、消息协议表、发包时序图、NPC AI 评分算法等），通过 `replace_in_file` 精准插入到 OKF 文件的对应章节末尾
2. **新建迁入类**：读取 docs 原文全文，在文件头部添加标准 OKF YAML frontmatter（含 type/tags/relates/timestamp/status），通过 `write_to_file` 创建新文件
3. **引用更新**：grep 已确认 9 处 docs/ 引用位置，逐个替换为 okf/ 内部相对路径

### 关键技术决策

- **合并而非替换**：深度合并时保留 OKF 现有的精炼结构和 frontmatter，仅追加 docs 中的独有实现细节章节，避免破坏现有 AI 可读性
- **relates 字段更新策略**：合并类文件的 relates 中移除 `../docs/xxx.md` 引用（内容已合并），改为引用 okf 内部相关文件；新建类文件的 relates 指向其源码位置和关联 OKF 文件
- **路径引用修复**：`okf/数据字典/数据库表结构.md` 中存在错误路径 `../docs/业务逻辑梳理/生成生灵业务逻辑梳理.md`（实际无 `业务逻辑梳理/` 子目录），迁移后修正为 `../玩法设计/生灵生成逻辑.md`

### 引用更新清单（9处）

| 文件 | 行号 | 旧引用 | 新引用 |
| --- | --- | --- | --- |
| okf/index.md | 7 | `../docs/` | 删除 |
| okf/index.md | 103 | `docs/` 描述行 | 移除或改为"知识已迁入 okf/" |
| okf/玩法设计/生灵系统.md | 9-10 | `../docs/生成生灵...`, `../docs/常用技巧...` | `生灵生成逻辑.md`, `技巧系统.md` |
| okf/玩法设计/技巧系统.md | 9 | `../docs/常用技巧...` | 删除（内容已合并） |
| okf/玩法设计/属相克制矩阵.md | 8 | `../docs/克制矩阵...` | 删除（内容已合并） |
| okf/客户端/界面与交互.md | 7 | `../docs/egui客户端动画...` | `动画增强计划.md` |
| okf/数据字典/数据库表结构.md | 6-7 | `../docs/业务逻辑梳理/...`, `../文档/...` | `../玩法设计/生灵生成逻辑.md`, `../战斗系统/回合流程.md` |
| okf/战斗系统/回合流程.md | 8-9 | `../docs/战斗流程设计.md`, `../docs/战斗流程当前实现.md` | 删除（内容已合并） |
| okf/系统架构/项目结构.md | 71 | `├── docs/` 目录树行 | 移除 |
| README.md | 406 | `docs/战斗流程设计.md` | `okf/战斗系统/回合流程.md` |


### 实施注意事项

- **性能**：docs 文件总量约 15,000 字，批量读取后一次性合并，避免多次 IO
- **blast radius**：仅修改 markdown 文件，不涉及 Rust 源代码（已确认 0 处 .rs 文件引用 docs/），不影响编译
- **一致性**：合并完成后需确保 index.md 导航与实际文件列表完全一致

## Agent Extensions

### SubAgent

- **code-explorer**
- Purpose: 在迁移前全面搜索项目中所有引用 `docs/` 路径的位置，确保引用更新无遗漏
- Expected outcome: 生成完整的引用位置清单（文件+行号+旧路径+新路径），供批量更新使用