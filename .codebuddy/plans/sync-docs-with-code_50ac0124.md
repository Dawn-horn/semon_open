---
name: sync-docs-with-code
overview: 根据当前代码实际情况，修正战斗流程设计和README中与代码不一致的描述，同时保留设计文档中的远期设计目标。
todos:
  - id: fix-design-sec2
    content: 修正战斗流程设计.md §二：删除 3 项误标待办(L37-39)、修正先后手和命中回充描述、新增 4 项真正未实现/不一致项
    status: completed
  - id: fix-design-sec10
    content: 修正战斗流程设计.md §十：删除已完成项(1 损伤阈值、5 BUFF系统)、重新排序剩余项
    status: completed
    dependencies:
      - fix-design-sec2
  - id: fix-readme-tree
    content: 修正 README.md §二：文件树补充 npc_battle_core.rs 和 npc_ai.rs、更新版本号与日期
    status: completed
  - id: fix-readme-battle
    content: 修正 README.md §4.9：标注重症BUFF阻挡为设计目标待实现、新增「与设计目标差距」小节列出 5 项不一致
    status: completed
  - id: verify-consistency
    content: 校验两份文档：确认§二代码事实描述一致、未实现项对齐、设计目标章节（§三-§九）未误改
    status: completed
    dependencies:
      - fix-design-sec10
      - fix-readme-battle
---

## 需求概述

根据已验证的代码实际情况修正两份文档中的不准确描述，同时保留战斗流程设计文档中的远期设计目标。

## 修正范围

### 一、战斗流程设计.md §二「当前代码事实」

- **删除 3 项误标的"待实现"**：损伤值公式 STAB/non-STAB、阈值 60/120、5 类 BUFF 效果表——这三项代码已实现，不应出现在"需要补齐"清单中
- **修正 2 项代码描述错误**：
- L29「敏捷相同则玩家先手」→ 代码实际是 `gen_bool(0.5)` 随机
- L30「命中后怒气回充」→ 恢复描述（代码仍保留 +5 回充），但标注与设计目标不一致
- **新增 4 项真正未实现**：重症BUFF阻挡损伤积累、先后手平局与设计不符、命中回充待移除、下场清除BUFF范围不足

### 二、战斗流程设计.md §十「近期实现顺序建议」

- 删除第 1 项「重写损伤值结算逻辑」（已完成）和第 5 项「重写症状BUFF系统」（已完成）
- 剩余项重新排序：重症BUFF阻挡 → 移除命中回充 → 统一初始怒气 → 回怒系统 → 力竭中断 → 先后手 → 换场模型 → 探索回写 → 道具逃跑

### 三、README.md §4.9「战斗系统」

- L344 将「重症BUFF阻挡损伤积累」从已实现描述改为 `[设计目标，代码待实现]` 标注
- 新增一个「与设计目标差距」小节，列出 5 项代码与设计文档不一致之处（初始怒气、命中回充、受击回怒、回合开始回怒、力竭中断）
- 先后手描述 L387 保持「相同时随机」（与代码一致）

### 四、README.md §二「项目结构」

- 文件树中补充 `npc_battle_core.rs` 和 `npc_ai.rs`
- 版本号更新为 `0.1.5`，更新日期

## 技术方案

纯文档编辑任务，不涉及代码修改。两份文件均为 Markdown，使用 replace_in_file 工具进行精确替换。

## 修改文件清单

| 文件 | 修改点 | 操作 |
| --- | --- | --- |
| `docs/战斗流程设计.md` | §二 L29 | 「敏捷相同则玩家先手」→「敏捷相同则随机」 |
| `docs/战斗流程设计.md` | §二 L30 | 保留「命中后怒气回充」，加注与设计目标不一致 |
| `docs/战斗流程设计.md` | §二 清单 L37-39 | 删除 3 项已实现的待办 |
| `docs/战斗流程设计.md` | §二 清单 | 新增 4 项真正未实现/不一致项 |
| `docs/战斗流程设计.md` | §十 列项 | 删除已完成的第 1、5 条，重新排序 |
| `README.md` | §二 文件树 | 补充 npc_battle_core.rs、npc_ai.rs |
| `README.md` | L3 版本 | 0.1.4 → 0.1.5，更新日期 |
| `README.md` | §4.9 L344 | 标注为设计目标、代码待实现 |
| `README.md` | §4.9 末尾 | 新增「与设计目标差距」小节 |