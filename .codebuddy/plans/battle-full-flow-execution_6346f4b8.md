---
name: battle-full-flow-execution
overview: 修复所有预存编译错误使项目编译通过，然后运行67条战斗系统测试，收集结果并修复失败用例。
todos:
  - id: fix-proptest-f32
    content: 修复 battle_core.rs 中 2 个 proptest 块的 f32 策略问题（prop_全因子伤害公式、prop_爆条伤害保留1血）：将 f32 离散值改为 usize 索引+查表模式
    status: completed
  - id: fix-type-imports-and-conflicts
    content: 修复 battle_core.rs 和 npc_battle_core.rs 的测试模块类型导入与变量冲突：2 个文件添加 use 作用（battle_core 测试模块 + npc L586）、重命名重症阈值局部变量、修复 format! in assert!、移除 2 处 unused mut
    status: completed
  - id: fix-type-mismatches
    content: 修复 battle_core.rs 和 npc_battle_core.rs 的类型不匹配：模板表 key 从 String 改为成长阶段枚举、方前缀移除 .to_string()
    status: completed
  - id: fix-types-arb-snapshot
    content: 修复 common/types.rs 的 arb_战斗快照() 缺失已使用必杀技字段
    status: completed
  - id: fix-examples
    content: 修复示例文件编译错误：skill_rating_demo.rs 添加必杀 match arm、check_creature_integrity.rs 成长阶段用 {:?}
    status: completed
  - id: compile-and-run-tests
    content: 编译通过后运行 cargo test --lib 全量 67 条测试，收集并分析结果
    status: completed
    dependencies:
      - fix-proptest-f32
      - fix-type-imports-and-conflicts
      - fix-type-mismatches
      - fix-types-arb-snapshot
      - fix-examples
  - id: debug-failures
    content: 对任何失败的测试用例进行排查和修复，重新运行直到全部通过
    status: completed
    dependencies:
      - compile-and-run-tests
---

## 用户需求

执行战斗全流程测试——运行已有的 67 条测试用例。当前项目 `cargo test --no-run` 存在 29 个编译错误，需先全部修复使测试可编译，再运行全量测试并调试失败用例。

## 产品概述

确保 `battle_core.rs` 中 67 条战斗系统测试（覆盖伤害公式、怒气系统、命中判定、元素损伤、状态效果、先手与能力等级、PVE 集成、PVP 集成）可编译通过并全部执行，验证战斗系统全流程正确性。

## 核心功能

- 修复 29 个编译错误（分布在 5 个文件中）
- 使 `cargo test` 可编译通过
- 运行全部 67 条测试
- 对失败用例进行调试和修复
- 输出最终测试报告

## 技术栈

- Rust + proptest + tokio-test
- 测试类型：proptest（属性测试）、`#[test]`（单元测试）、`#[tokio::test]`（异步集成测试）
- 编译目标：`cargo test --lib`（lib test target）, `cargo test --examples`（示例文件）

## 实现方案

### 策略

按文件分组修复编译错误，优先修复影响面最大的类型导入和宏问题，然后消解类型不匹配，最后处理示例文件。

### 关键修复模式

**proptest f32 策略**: proptest 的 `in [f32 values]` 会将值解释为数组策略。使用 `usize` 索引 + 函数体内查表模式替代：

```rust
克制_idx in 0usize..=3usize,
// 函数体内:
let 克制表 = [0.0f32, 0.5, 1.0, 2.0];
let 克制 = 克制表[克制_idx];
```

**模板表 key 类型**: `生灵数据缓存.模板表` 是 `HashMap<(u32, 成长阶段, String), 生灵模板>`（creature_db.rs L18），需用 `成长阶段::幼` 等枚举值替代 `"幼".to_string()`。

**`作用` 类型导入**: 位于 `src/common/types.rs` L371-373，测试模块需显式 `use crate::common::types::作用;`。

**`方前缀` 字段类型**: `&'static str`，移除 `.to_string()` 直接赋值。

### 性能与正确性

- 修复全部为类型层面调整，不影响运行时逻辑
- proptest 回归种子文件（`proptest-regressions/`）保持不变
- 示例文件修复独立于库测试，互不影响

## LLM 执行清单（AI-Friendly）

以下按 task 分组列出每个修改点的精确行号与操作，AI 执行时逐条处理即可。

### Task 1: fix-proptest-f32（battle_core.rs）

| # | 行号 | 块名 | 操作 |
| --- | --- | --- | --- |
| 1a | L4414 | `prop_全因子伤害公式` | 将 `克制 in`、`stab in`、`状态修正 in`、`超常 in` 的 `[f32值]` 改为 `usize in 0..=N`，函数体内用查表 |
| 1b | L4423 | 同上块内 | 修复 `基础 * 克制` 等（原为 `f32` 乘 `[f32;N]` 数组），改为新策略后的变量乘法 |
| 1c | L4426 | 同上块内 | 修复 `if 基础 * 克制 > 0` 等比较（原为数组与 f32 比较） |
| 1d | L4430 | 同上块内 | 修复 `if 克制 >= 1.0 ...` 四个比较断言 |
| 1e | L4556 | `prop_爆条伤害保留1血` | 将 `系数 in [0.06f32, ...]` 改为 `系数_idx in 0usize..=3usize` + 查表 |
| 1f | L4563 | 同上块内 | 修复 `系数 * 最大hp` 乘法，改为新变量 |


### Task 2: fix-type-imports-and-conflicts（battle_core.rs + npc_battle_core.rs）

| # | 行号 | 文件 | 操作 |
| --- | --- | --- | --- |
| 2a | ~L3230 | battle_core.rs | 测试模块顶部添加 `use crate::common::types::作用;` |
| 2b | L4537 | battle_core.rs | `let 重症阈值: u32 = 120;` → 重命名为 `let 阈值上限: u32 = 120;`（避免与 const 冲突） |
| 2c | L4609 | battle_core.rs | `assert!(..., format!(...))` → `assert!(条件, "{}应在轻症范围[60,119]", v)` |
| 2d | L4747 | battle_core.rs | 移除 `let mut` 中不必要的 `mut` |
| 2e | L5129 | battle_core.rs | 移除 `let mut` 中不必要的 `mut` |
| 2f | L586 | **npc_battle_core.rs** | 测试模块顶部添加 `use crate::common::types::作用;` |


### Task 3: fix-type-mismatches（battle_core.rs + npc_battle_core.rs）

| # | 行号 | 文件 | 操作 |
| --- | --- | --- | --- |
| 3a | L3399-3418 | battle_core.rs | 模板表 `.entry((编号, "幼".to_string(), ...))` → `.entry((编号, 阶段::幼, ...))` |
| 3b | L3817 | battle_core.rs | 同上模式修改 |
| 3c | L605 | npc_battle_core.rs | 同上模式修改 |
| 3d | L627 | npc_battle_core.rs | 同上模式修改 |
| 3e | L4970,4975 | battle_core.rs | `方前缀: "xxx".to_string()` → `方前缀: "xxx"` |
| 3f | L5062,5067 | battle_core.rs | 同上 |
| 3g | L5223,5228 | battle_core.rs | 同上 |


### Task 4: fix-types-arb-snapshot（types.rs）

| # | 行号 | 文件 | 操作 |
| --- | --- | --- | --- |
| 4a | L1323 | types.rs | `arb_战斗快照()` 构造体中补上 `已使用必杀技: false,` |


### Task 5: fix-examples

| # | 行号 | 文件 | 操作 |
| --- | --- | --- | --- |
| 5a | L55 | examples/skill_rating_demo.rs | match arm 补 `技巧类型::必杀 => ...` |
| 5b | L81 | examples/skill_rating_demo.rs | match arm 补 `技巧类型::必杀 => ...` |
| 5c | L85 | examples/check_creature_integrity.rs | `println!("{}", 阶段)` → `println!("{:?}", 阶段)` |
| 5d | L90 | examples/check_creature_integrity.rs | 同上 |


### 执行命令

```
# 编译验证（无运行）
cargo test --lib --no-run

# 运行全部 67 条测试（单线程，避免 tokio 冲突）
cargo test --lib -- --test-threads=1 --nocapture

# 仅运行失败用例（调试用）
cargo test --lib -- --test-threads=1 --nocapture <FAILED_TEST_NAME>
```