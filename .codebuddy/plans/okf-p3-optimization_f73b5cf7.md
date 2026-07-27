---
name: okf-p3-optimization
overview: P3 可选优化：type 值按领域细化中文化、补全 description 字段、修复少量跨域正文链接
todos:
  - id: run-batch-fix
    content: 运行批量处理脚本，对 34 个 OKF 文件执行 type 中文替换和 description 插入（跳过 okf-cn-spec.md 和 log.md）
    status: completed
  - id: update-index
    content: 更新根 index.md：类型体系表替换为新中文值，版本号更新至 0.2.3
    status: completed
    dependencies:
      - run-batch-fix
  - id: update-log
    content: 追加 log.md 变更记录——P3 优化完成，type 中文化与 description 补全
    status: completed
    dependencies:
      - update-index
  - id: verify
    content: 验证：确认零英文旧 type 残留、全部非跳过文件有 description、类型体系表已更新
    status: completed
    dependencies:
      - update-log
---

## 产品概述

执行 OKF-CN v0.2 审计报告的 P3 可选优化项。经过讨论确认修正方案：type 值中文对齐（策略 B，§10 扩展）、仅修正已知断裂的跨域链接（约 4 处）、补全全部文件的 description 字段。跳过已完全合规的 okf-cn-spec.md。

## 核心功能

### 一、type 值中文对齐（策略 B）

在 OKF-CN §10 推荐分类体系上扩展，保留领域细粒度。§10 原文明确"不强制 type 取值"，因此扩展完全合规。

**映射表（26 个概念文件）：**

| 当前英文 type | 新中文 type | 影响文件 |
| --- | --- | --- |
| data-table | 配置表 | 1 个 |
| message-type | 网络协议 | 1 个 |
| enum-definition | 枚举定义 | 1 个 |
| reference | 术语参考 | 1 个 |
| architecture | 系统架构设计 | 4 个 |
| gameplay-concept | 玩法系统设计 | 6 个 |
| battle-concept | 战斗系统设计 | 3 个 |
| exploration-concept | 探索系统设计 | 3 个 |
| client-design | 客户端设计 | 4 个 |
| 系统设计 | 算法描述 | 1 个（技巧评分系统） |
| player-guide | 玩家指南 | 1 个 |


### 二、链接修正（仅修正已知断裂点）

仅修正正文中约 4 处跨域相对路径引用（如 `../战斗系统/效果管线.md` → 维持原样，因为相对路径在本地 Markdown 生态中完全正常工作）。relates 字段和子目录 index.md 中的相对路径保持不变。

### 三、description 字段补全

为 27 个概念文档 + 8 个子域索引 + 1 个根索引共 36 个文件补全 `description` 字段。从各域 index.md 导航表提取一句话描述，便于 AI Agent 的 RAG 检索。

## 技术方案

### 实现策略

分为四个步骤：

1. **批量脚本**：Python 脚本一次性处理 type 替换 + description 插入
2. **type 值替换**：单行精确替换，正则匹配 `^type: (英文旧值) → `type: (中文新值)`
3. **description 插入**：在 frontmatter 的 `lang: zh` 行后插入 `description:` 行
4. **手动收尾**：更新根 index.md 类型体系表、版本号，追加 log.md

### description 插入规则

- 检测 frontmatter 中是否已有 `description:` 行，如有则跳过
- 在 `lang: zh` 行之后插入 `description:` 行，保持 frontmatter 结构整洁
- 每个文件的 description 从对应 index.md 导航表提取，确保准确

### description 数据源

从 7 个 index.md 导航表提取，确保 description 与已有文档描述一致。数据字典域从 `index.md` 的"数据字典"段提取；其他域同理。

### 验证策略

- grep 确认无英文旧 type 残留（`data-table|message-type|enum-definition|reference|architecture|gameplay-concept|battle-concept|exploration-concept|client-design|player-guide`）
- 确认全部 36 个文件（含 8 个 index + 1 个根 index + 27 个概念文档，跳过 okf-cn-spec.md 和 log.md）都有 `description:` 行
- 确认根 index.md 类型体系表已更新为新中文值