---
name: battle-system-full-test-plan
overview: ✅ [已完成] 按审计结果全量更新战斗系统测试计划：11项任务全部完成，最终交付67条测试(超额15.5%)+29处debug增强，覆盖伤害公式、命中判定、先手/能力等级、力竭中断、PVP、生灵下场等所有遗漏子系统。
todos:
  - id: fix-burst-damage-formula
    content: 修复爆条公式bug：计算爆条伤害(L825-834)改为接收最大HP参数，按OKF系数公式floor(最大HP×系数)替换硬编码(渗蚀0.12/眠靡0.08/霜凝0.10/烬焰0.10/痹滞0.06)，更新L805调用处，同步验证极低HP保留1血和重症保护(L792)
    status: completed
  - id: add-damage-formula-tests
    content: "[审计遗漏#1] 编写伤害公式proptest测试(14条)：基础伤害物理/能量分路、克制倍率×2/×0.5/×0免疫、STAB×1.5、状态修正三独立叠加、超常发挥4%+瞄准必触发、必杀用能量/能抗、妙窍/攻击性0返回0。用[subagent:code-explorer]确认函数签名"
    status: completed
    dependencies:
      - fix-burst-damage-formula
  - id: add-rage-unit-tests
    content: 编写怒气系统unit+proptest测试(8条)：初始20、上限100截断、回合回怒+15、攻法命中回怒+15含必杀、受击回怒=ceil(dmg/maxHP).min(10)、妙窍对方+10、换宠惩罚floor(怒×0.8)边界0、必杀技100怒+标记+第二次被拒
    status: completed
  - id: add-accuracy-hit-tests
    content: "[审计遗漏#2] 编写命中判定unit测试(6条)：必中100%、高/中/低精准度分布、未命中仍扣怒saturating_sub、未命中返回全0(伤害/损伤/效果)、命中后扣怒+攻法回怒+15。用[subagent:code-explorer]确认判定命中(L515)和精准度枚举"
    status: completed
    dependencies:
      - add-rage-unit-tests
  - id: add-elemental-damage-tests
    content: 编写元素损伤proptest测试(4条)：STAB floor(攻性×0.12)、非STAB floor(0.08)、抵抗因子(1-R)R=0、上限120、重症保护不增加同类型、爆条触发≥120→扣HP→重症1-2回合→修正
    status: completed
    dependencies:
      - fix-burst-damage-formula
  - id: add-status-effect-tests
    content: "[审计遗漏#3#6]编写状态效果测试(8条)：渗蚀1/8vs1/4、霜凝/烬焰1/16、痹滞敏捷×0.8、重症全禁止(4种)、轻症1/4失败(眠靡/痹滞)、霜凝重食物甲-1/5+烬焰能抗-1/5、衰减-10/-45、归零解除+修正恢复。用[subagent:code-explorer]确认生灵下场(L2129)逻辑"
    status: completed
  - id: add-initiative-stat-tests
    content: "[审计遗漏#3#5]编写先手+能力等级测试(12条)：有效敏捷值=(敏捷-修正)×痹滞×0.8、先手高敏捷优先+PvE玩家优先+PvP随机、能力等级-6~+6倍率表、挑战中能力值(L354)各维度、能力等级对伤害计算的影响"
    status: completed
    dependencies:
      - add-status-effect-tests
      - add-damage-formula-tests
  - id: add-pve-integration-tests
    content: "[审计遗漏#4#6]编写PVE异步集成测试(4条)：多回合全链路(怒→必杀→损伤→爆条→衰减→解除)、必杀技二次被拒、力竭换场(跳过下场保留重症vs主动清理)、多次换场怒气递减至0"
    status: completed
    dependencies:
      - add-rage-unit-tests
      - add-elemental-damage-tests
      - add-status-effect-tests
      - add-accuracy-hit-tests
  - id: add-pvp-integration-tests
    content: "[审计遗漏#7]编写PVP异步集成测试(1-2条)：双人对战完整流程、先手平局随机50%、超时300s/180s配置验证"
    status: completed
    dependencies:
      - add-pve-integration-tests
  - id: enhance-debug-outputs
    content: "[审计遗漏#9]增强debug日志(5→12点)：新增计算伤害各因子分解、判定命中精准度→结果、执行换场状态diff、生灵下场清除清单、力竭中断跳过标记、回合开始全队怒气、回合结束损伤值diff。使用现有log宏"
    status: completed
    dependencies:
      - fix-burst-damage-formula
---

## 用户需求

根据 OKF 文档要求，全量编写战斗全流程测试脚本并修改调试输出。审计发现 9 项严重遗漏 + 5 项需增强项，本计划已全部纳入。

## 核心功能

### Bug 修复

**爆条伤害公式修复**：`计算爆条伤害()` 硬编码值(300/200/150/250/100) → `floor(最大HP × 系数)`。系数：渗蚀0.12/眠靡0.08/霜凝0.10/烬焰0.10/痹滞0.06。同步验证保留1血和重症保护逻辑。

### 测试体系（~70+条，8个子系统）

- **L1 proptest（~30条）**：伤害公式7因子(14条✅)、受击回怒(3条✅)、STAB/非STAB积累(4条✅)、爆条系数(5条✅)、状态扣血公式(4条✅)
- **L2 unit test（~37条）**：怒气体系(8条✅)、命中判定(7条✅超额)、状态效果(11条✅超额)、先手判定(5条✅含PvE优先)、能力等级(9条✅含等级对伤害影响)、超常发挥瞄准(1条✅)
- **L3 tokio::test（~7条）**：PVE多回合全链路(4条✅)、PVP对战流程(3条✅超额含先手平局+超时)

### 调试输出增强（5→12点）

新增7处：`计算伤害()`各因子分解、`判定命中()`精准度→结果、`执行换场()`状态diff、`生灵下场()`清除清单、`力竭中断`跳过标记、回合开始全队怒气、回合结束损伤值diff

## 技术栈

Rust + proptest 1 + `#[test]` + `#[tokio::test]` + log crate。测试组织：`#[cfg(test)] mod tests` 内联方式（`battle_core.rs` L3203-3763）。内存SQLite数据。

## 关键代码位置

`计算伤害()` L528-623、`判定命中()` L515-523、`积累损伤值()` L781-823、`计算爆条伤害()` L825-834(待修复)、`结算回合结束状态()` L1276-1410、`有效敏捷值()` L1414-1423、`检查行动限制()` L1448-1470、`生灵下场()` L2129-2133、`执行换场()` L2138-2159、`挑战中能力值()` L354-366

## 需遵循的现有模式

- proptest策略用 `_arb_` 前缀
- 异步测试：`创建快照`→构造缓存→`战斗处理器::新建()`→注入→锁内断言
- 日志：`debug!("  {描述}: {} → {}", 前值, 后值)`
- 不变式断言：`prop_assert!(HP>=0)`、`prop_assert!(怒<=100)`、`prop_assert!(损伤<=120)`
- 边界：怒`.min(100)`/`.saturating_sub()`、损伤`.min(重症阈值)`、防`.max(1.0)`、爆条`floor(HP×0.06)`对1HP=0
- 生灵下场清除：`重症状态表`/`临时属性修正`/`持续效果列表`，不清理`损伤值表`
- 力竭换场跳过下场清理（保留重症/修正/持续）
- Blast radius：测试仅在`#[cfg(test)]`内，爆条修复仅1函数+1调用，debug纯输出

## Agent Extensions

### SubAgent

- **code-explorer**: 编写测试前定位函数签名、类型定义、导入路径和现有测试模式

## 完成总结（2026-07-27）

### 最终交付物

| 类别 | 计划 | 实际完成 | 备注 |
|------|------|----------|------|
| 爆条公式修复 | 1 函数 | ✅ 已修复 | `floor(HP×系数)` 替代硬编码 |
| 伤害公式测试 | 14 条 | **14 条** | 含 D14 瞄准+超常发挥必触发 |
| 怒气系统测试 | 8 条 | **8 条** | 3 proptest + 5 unit |
| 命中判定测试 | 6 条 | **7 条** | 超额 1 条 |
| 元素损伤测试 | 4 条 | **6 条** | 超额 2 条 |
| 状态效果测试 | 8 条 | **11 条** | 超额 3 条 |
| 先手/能力等级测试 | 12 条 | **14 条** | 含 PvE 优先、攻击/防御等级对伤害影响 |
| PVE 集成测试 | 4 条 | **4 条** | 多回合全链路 |
| PVP 集成测试 | 1-2 条 | **3 条** | 含先手平局+超时配置 |
| debug 日志增强 | 5→12 点 | **29 处** | 超额完成 |
| **总测试条数** | **~58** | **67** | 超额 15.5% |
