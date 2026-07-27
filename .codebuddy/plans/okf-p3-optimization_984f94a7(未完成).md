---
name: okf-p3-optimization
overview: P3 可选优化：type 值按领域细化中文化、交叉链接改为包内绝对路径、为概念文档补充 description 字段
todos:
  - id: write-python-script
    content: 编写 Python 批处理脚本，实现 type 中文映射、链接绝对路径化、description 插入三项功能
    status: pending
  - id: run-batch-fix
    content: 运行脚本，批量修改 35 个 OKF 文件（跳过 okf-cn-spec.md）
    status: pending
    dependencies:
      - write-python-script
  - id: update-index-and-log
    content: 更新根 index.md 类型体系表为新中文值、版本号至 0.2.3；追加 log.md 变更记录
    status: pending
    dependencies:
      - run-batch-fix
  - id: verify
    content: 验证：确认零英文旧 type 残留、链接全为包内绝对路径、description 全覆盖
    status: pending
    dependencies:
      - update-index-and-log
---

## 用户需求

执行 OKF-CN v0.2 审计报告中列出的 P3 可选优化项（三项），采用策略 B：在 §10 推荐分类体系基础上扩展更精确的中文 type 值，保留原有细粒度。

## 优化内容

### 一、type 值中文对齐

将 27 个概念文档 + 1 个根索引的英文 type 值，按策略 B 映射为中文扩展体系（8 个索引文件 `目录索引`、1 个规范文件 `规范标准`、1 个根索引 `KnowledgeBundle` 无需改动）。

### 二、交叉链接改用包内绝对路径

将所有 Markdown 正文链接和 frontmatter `relates` 字段中的相对路径改为以 `/` 开头的包内绝对路径。子目录 `index.md` 中的链接补全域前缀。`../README.md` 等外部引用保留。

### 三、补全 description 字段

为 27 个概念文档 + 8 个索引文件 + 1 个根索引添加 `description` 摘要。

## 技术方案

### 实现策略

使用 Python 脚本批量处理，一次遍历完成三项修改，避免多次 IO 往返。

#### type 值映射表

| 当前 type | 文件范围 | 新 type |
| --- | --- | --- |
| `data-table` | 数据字典/数据库表结构.md | `配置表` |
| `message-type` | 数据字典/消息类型枚举.md | `网络协议` |
| `enum-definition` | 数据字典/枚举与常量.md | `枚举定义` |
| `reference` | 数据字典/术语表.md | `术语参考` |
| `architecture` | 系统架构/ 全部 4 个文件 | `系统架构设计` |
| `gameplay-concept` | 玩法设计/ 全部 6 个文件（除技巧评分） | `玩法系统设计` |
| `battle-concept` | 战斗系统/ 全部 3 个文件 | `战斗系统设计` |
| `exploration-concept` | 探索系统/ 全部 3 个文件 | `探索系统设计` |
| `client-design` | 客户端/ 全部 4 个文件 | `客户端设计` |
| `系统设计` | 玩法设计/技巧评分系统.md | `算法描述` |
| `player-guide` | 玩家指南/游戏机制指南.md | `玩家指南` |


#### 链接转换规则

1. **正文内链接**：相对路径（如 `../战斗系统/回合流程.md`、`数据字典/数据库表结构.md`）→ 包内绝对路径（`/战斗系统/回合流程.md`、`/数据字典/数据库表结构.md`）
2. **frontmatter relates**：同样转为 `/` 开头的绝对路径
3. **子目录 index.md**：同目录文件名引用（如 `(项目结构.md)`）补全为绝对路径（`(/系统架构/项目结构.md)`）
4. **外部引用**：`../README.md`、`../src/` 等保留不变

#### description 生成策略

从 index.md 的导航表中提取每个文件的一句话描述，作为 `description` 字段值。index.md 自身从头部说明行提取。

### 实施细节

- 使用 Python 正则替换，按文件逐个处理
- 先处理 type 值替换（单行精确替换），再处理链接转换（多行跨度），最后插入 description
- 跳过 `okf-cn-spec.md`（规范文件已完全合规）
- 处理完成后验证：`grep` 确认无英文旧 type 残留、无相对路径链接残留
- 更新根 `index.md` 类型体系表、版本号至 0.2.3、log.md 追加记录