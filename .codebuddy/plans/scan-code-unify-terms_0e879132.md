---
name: scan-code-unify-terms
overview: 扫描 Rust 代码和 okf 文档中的术语，统一后写入术语表，并同步更新所有引用文档。分四个阶段：代码深层扫描 → 术语比对与归一 → 术语表更新 → 全文档引用同步。
todos:
  - id: dedup-frontmatter
    content: 去重术语表 frontmatter relates 中重复引用的 ../玩法设计/技巧系统.md
    status: completed
  - id: add-chapter-19
    content: 新增第十九章"实体标识与ID体系"（实例id/用户id/战斗id/挑战id/NPC ID/模板编号等 8-10 条术语）
    status: completed
    dependencies:
      - dedup-frontmatter
  - id: supplement-existing
    content: 补充第十节（数据与存储）和第十四节（系统架构）中代码扫描发现的遗漏术语
    status: completed
    dependencies:
      - add-chapter-19
  - id: update-index
    content: 更新 index.md 术语表描述从 18 领域→19 领域
    status: completed
    dependencies:
      - add-chapter-19
  - id: sync-docs
    content: 同步更新 okf 其他文档中受影响的术语引用（frontmatter relates 和正文内链）
    status: completed
    dependencies:
      - add-chapter-19
      - supplement-existing
---

## 产品概述

对 semon 项目进行代码→术语表的全面对齐：扫描 Rust 源码中的领域术语与术语表现有 18 章对比，识别遗漏与不一致，统一新增"实体标识与ID体系"章节，去重 frontmatter relates，并同步更新 okf 目录中受影响文档的术语引用。

## 核心功能

1. 从代码扫描结果中提取术语表现有 18 章遗漏的领域术语（struct/enum/const/函数名/DB列名）
2. 新增第十九章"实体标识与ID体系"，集中定义实例id/用户id/战斗id/挑战id/NPC ID/模板编号等ID体系术语
3. 去重术语表 frontmatter relates 中的重复引用（`../玩法设计/技巧系统.md` 重复两次）
4. 补充现有章节中遗漏的术语（如经验值/u64类型ID、数据库层相关术语）
5. 更新 index.md 术语表描述从 18 领域→19 领域
6. 同步检查并更新 okf 其他文档中可能存在的术语漂移引用

## 技术方案

### 实现策略

基于已完成的代码扫描和文档扫描结果，采用"逐章对比→补漏→新建→全局同步"四步策略。不新建架构模式，直接在现有术语表结构和 okf 文档体系内操作。

### 核心执行步骤

1. **代码术语去重提取**：从 code-explorer 扫描结果中，提取术语表已有 18 章中未收录的领域术语，去重后按类别分组
2. **新建第十九章**：集中定义 ID 体系与实体标识术语（8-10 条）
3. **现有章节补漏**：在第十节（数据与存储）中补充数据库层术语，在第十四节（系统架构）中补充遗漏术语
4. **frontmatter 修复**：去重 `技巧系统.md` 重复引用
5. **全局术语引用同步**：遍历 26 个 okf 文档，修复过时或漂移的术语引用（包括 frontmatter relates 和正文内引用）

### 性能考量

- 术语表为纯文本 Markdown，操作所有修改的文件总行数约 500+ 行，无性能瓶颈
- 使用 replace_in_file 批量替换，减少上下文切换次数

### 影响范围控制

- 仅修改 okf/ 目录下的 .md 文件
- 不涉及 src/ 下 Rust 源码修改
- 不涉及数据库文件或配置文件