---
name: comprehensive-three-round-audit-fix
overview: 将三轮审计发现的全部问题组成一个修正计划：第1轮战斗流程代码修复（5项）、第2轮OKF文档对齐三大参考系统（文档7项+隐含代码4项）、第3轮代码质量重构（3项），共涵盖文档与代码的跨层修正。
todos:
  - id: verify-commit-okf-docs
    content: 验证并提交 Round 2 的 6 个 OKF 文档修改（技巧系统.md、损伤状态.md、回合流程.md、效果管线.md、枚举与常量.md、log.md）
    status: completed
  - id: fix-rage-initial-20
    content: 修正初始怒气 10→20：battle_core.rs 5 处（行 473/3184/3470/3588/3678）和 npc_battle_core.rs 1 处（行 427）
    status: completed
  - id: rage-switch-penalty
    content: 实现换宠怒气惩罚：在 battle_core.rs 结算回合() 主动换场路径（行 1762-1769）中，执行换场前对旧在场生灵应用 floor(当前怒×0.8)
    status: completed
    dependencies:
      - fix-rage-initial-20
  - id: rage-ultimate-skill
    content: 实现必杀技支持：types.rs 技巧类型枚举新增必杀、战斗生灵快照新增必杀技已用字段、battle_core.rs 出招校验 + 结算时标记、creature_db.rs 加载时识别
    status: completed
    dependencies:
      - fix-rage-initial-20
  - id: rage-miaoqiao-gain
    content: 实现对手妙窍回怒：在 battle_core.rs 结算单次技巧() 中，对手使用妙窍成功后我方 +10 怒
    status: completed
    dependencies:
      - fix-rage-initial-20
  - id: elemental-burst-damage
    content: 实现爆条瞬间伤害：在 battle_core.rs 积累损伤值() 行 797 处，新值≥120 时先按类型结算爆发伤害并扣血，再施加重症 BUFF
    status: completed
  - id: elemental-cooldown-reset
    content: 实现冷却结束损伤值归零：在 battle_core.rs 结算回合结束状态() 中，重症到期解除时对应损伤值归零，并在 积累损伤值() 行 786 补充冷却模型注释
    status: completed
    dependencies:
      - elemental-burst-damage
  - id: elemental-resistance-placeholder
    content: 新增损伤抵抗因子预留：在积累损伤值() 积累公式中增加 (1-R) 因子，R 默认 0.0，标注供后期开发
    status: completed
  - id: refactor-unify-converters
    content: 统一属相转换函数：creature.rs 行 10/15/35 改为 pub fn，删除 creature_db.rs 行 427 重复函数，添加 use 引用
    status: completed
  - id: refactor-registry-o1
    content: 效果注册表 O(1) 优化：types.rs 效果注册表 结构体新增 名称索引 HashMap，修改 new()/注册()/按名称查找() 实现 O(1)
    status: completed
  - id: refactor-enumify-key
    content: 模板表键枚举化：types.rs 成长阶段 添加 Eq/Hash/Copy derive，creature_db.rs 模板表 Key 改为 (u32,成长阶段,String)，同步更新 creature_db.rs 和 creature_core.rs 所有调用方
    status: completed
---

## 产品概述

将 Semon 项目的三轮审计发现整合为一套综合修正方案。第一轮代码修复（管线时点激活、中断栈恢复）已实施于代码库；第二轮 OKF 文档修改已在工作树中但未提交，对应代码修改尚未实施；第三轮代码重构完全未实施。

## 核心修复项

### Round 2 代码：怒气系统（对标赛尔号2）

- **初始怒气 10→20**：battle_core.rs 5 处 + npc_battle_core.rs 1 处，全部从 10 改为 20
- **换宠怒气惩罚**：在 结算回合() 主动换场路径中，换场前对在场生灵执行 `当前怒气值 = (当前怒气值 as f32 * 0.8).floor() as u32`
- **必杀技支持**：技巧类型枚举新增 `必杀`，每场战斗中每只生灵必杀技限用 1 次，固定消耗 100 怒气
- **对手妙窍回怒**：在 结算单次技巧() 中，对手使用妙窍成功后我方 +10 怒

### Round 2 代码：元素损伤（对标明日方舟）

- **爆条瞬间伤害**：在 积累损伤值() 中，损伤值突破 120 时先按类型结算爆发伤害（渗蚀×0.12/眠靡×0.08/霜凝×0.10/烬焰×0.10/痹滞×0.06 ×最大HP），再施加重症 BUFF
- **冷却模型调整**：当前 积累损伤值() 已有同类型重症保护（line 786），需补充「冷却结束后损伤值归零」逻辑于 结算回合结束状态() 中
- **损伤抵抗因子预留**：在 积累损伤值() 的积累公式中新增 `(1 - R)` 因子，R 默认为 0.0，标注供后期开发

### Round 3 代码重构

- **统一属相转换函数**：creature.rs 中 3 个私有函数改为 pub，删除 creature_db.rs 中重复实现并添加 use 引用
- **效果注册表 O(1) 查找**：效果注册表 新增 `名称索引` HashMap，修改 `new()`/`注册()`/`按名称查找()` 实现 O(1)
- **模板表键枚举化**：成长阶段 添加 Eq/Hash/Copy derive，模板表 Key 从 `(u32,String,String)` 改为 `(u32,成长阶段,String)`，同步更新 creature_db.rs 和 creature_core.rs 调用方

### Round 2 文档提交

- 验证并提交 working tree 中 6 个 OKF 文档修改

## 技术栈

- 语言：Rust
- 核心文件：`src/server/battle_core.rs`（战斗核心）、`src/server/npc_battle_core.rs`（NPC战斗）、`src/common/creature.rs`（克制矩阵）、`src/server/creature_db.rs`（数据缓存）、`src/server/creature_core.rs`（业务处理器）、`src/common/types.rs`（类型定义）
- 文档：`okf/` 目录下 6 个 Markdown 文件

## 实现方案

### 整体策略

Round 1 的代码修改已存在于代码库中（管线时点、中断栈、初始怒气=10），本轮需要在 Round 1 的基础上实施 Round 2 的设计变更（初始怒气=20、换宠惩罚、必杀技、妙窍回怒、爆条伤害）和 Round 3 的代码重构。各改动之间互不阻塞，可按分组并行实施。

### 关键架构决策

**初始怒气**：Round 1 设置了初始怒气=10，Round 2 文档修改将其修正为 20。代码需要同步更新全部 6 处。注意：Round 1 已将 NPC 从 50 修正为 10，测试从 0 修正为 10，现在全部需要再更新为 20。

**换宠惩罚位置**：在 `结算回合()` 的主动换场路径（~line 1762-1769），于 `执行换场()` 之前对旧在场生灵应用 `floor(当前怒 × 0.8)`，力竭换场（被动换场 path）不触发惩罚。

**必杀技实现**：`技巧类型` 枚举新增 `必杀` 变体，数据库加载时需识别。`战斗生灵快照` 新增 `必杀技已用: bool` 字段。在 `提交出招()` 中校验：必杀技需「熟」阶段以上、怒气 ≥ 100、本场未使用。`结算单次技巧()` 中必杀技使用后标记已用。

**爆条伤害位置**：在 `积累损伤值()` 的 line 797 处，新值 ≥ 120 且无已有重症时，**先计算爆发伤害并扣血**，再施加重症 BUFF。若扣血触发力竭，直接返回力竭信号。

**O(1) 注册表查找**：`效果注册表` 已有 `按名称查找()` 但为 O(n)。新增字段 `名称索引: HashMap<String, (战斗时点, usize)>` 实现 O(1)。`注册()` 方法中同步维护索引。

**模板表键枚举化**：`成长阶段` 枚举已有 `Debug, Clone, PartialEq`，需补充 `Eq, Hash, Copy`（Copy 要求所有变体无关联数据，当前 5 个变体均为纯枚举，满足条件）。Key 改为 `(u32, 成长阶段, String)` 后，`creature_db.rs` 中 `查询生灵模板完整()` 的参数从 `&str` 改为 `&成长阶段`，调用方 `creature_core.rs` 无需再做字符串中转。

### 实现注意事项

- **借用检查**：`积累损伤值()` 中增加爆发伤害调用 `扣减生命值()` 后需检查返回的 `管线控制流`
- **日志**：关键变更点使用 `info!()` 记录（换宠惩罚、爆条伤害、必杀技使用）
- **向后兼容**：`成长阶段` 添加 Copy 不影响现有 match 逻辑；`效果注册表` 新增字段不影响外部调用方
- **性能**：O(1) 查找优化无运行时开销增加；换宠惩罚和爆条伤害为 O(1) 计算