---
name: npc-difficulty-gradient
overview: 为 NPC 难度配置添加天赋值梯度范围和练习度总值，修改生成逻辑：天赋值按梯度随机，练习度按总值随机分配到 6 项。
todos:
  - id: extend-struct
    content: 扩展 Npc难度配置 struct，增加 天赋下限、天赋上限、练习度总值 三个 u32 字段
    status: completed
  - id: update-constructors
    content: 更新 简单()/普通()/困难() 构造函数，填入对应梯度值
    status: completed
    dependencies:
      - extend-struct
  - id: refactor-talent
    content: 修改 生成野生生灵快照 中天赋生成逻辑，用配置范围替代硬编码 0..21
    status: completed
    dependencies:
      - update-constructors
  - id: refactor-practice
    content: 实现练习度总值随机分配算法，替代原有单项 0..101 随机
    status: completed
    dependencies:
      - update-constructors
  - id: compile-test
    content: 编译验证并运行测试
    status: completed
    dependencies:
      - refactor-talent
      - refactor-practice
---

## 用户需求

为 NPC 难度配置增加天赋值和练习度的差异化梯度：

- 天赋值按难度三档：简单 0~20、普通 10~30、困难 25~45
- 练习度按难度设总值：简单 100、普通 260、困难 400
- 取消练习度的单项随机，改为将总值随机分配到 6 项数值

## 核心功能

- 扩展 `Npc难度配置` struct，增加天赋范围字段和练习度总值字段
- 修改三个难度构造函数，填入对应数值
- 修改 `生成野生生灵快照` 中的天赋生成逻辑，从硬编码改为读取配置范围
- 实现「总值随机分配」算法替代原有练习度单项随机

## Tech Stack

- 语言：Rust
- 随机：`rand::Rng`（已导入）
- 类型：`u32`

## 实现方案

### 1. 扩展 `Npc难度配置` struct

在 `src/server/npc_battle_core.rs` L25-33 的 struct 末尾增加三个字段：

```rust
/// 天赋值随机范围下限（含）
pub 天赋下限: u32,
/// 天赋值随机范围上限（含）
pub 天赋上限: u32,
/// 练习度总值（随机分配到6项）
pub 练习度总值: u32,
```

### 2. 更新三个构造函数

| 构造函数 | 天赋下限 | 天赋上限 | 练习度总值 |
| --- | --- | --- | --- |
| `简单()` | 0 | 20 | 100 |
| `普通()` | 10 | 30 | 260 |
| `困难()` | 25 | 45 | 400 |


### 3. 修改天赋生成逻辑（L357-366）

从硬编码 `0..21` 改为使用配置：

```rust
for i in 0..6 {
    天赋值[i] = rng.gen_range(难度.天赋下限..=难度.天赋上限);
}
```

### 4. 实现练习度「总值随机分配」算法（L368-376）

算法：生成 5 个随机分割点，将总值切分为 6 段。过程：

1. 在 `0..=总值` 范围内随机生成 5 个 `u32`
2. 排序
3. 若前后重复则退化为均分兜底
4. 相邻差得出 6 项分配值

伪代码：

```rust
let mut splits = [0u32; 5];
for s in &mut splits { *s = rng.gen_range(0..=练习度总值); }
splits.sort();
let 练习度 = [splits[0], splits[1]-splits[0], splits[2]-splits[1],
              splits[3]-splits[2], splits[4]-splits[3], 练习度总值-splits[4]];
```

### 5. 架构影响

所有调用 `Npc难度配置::简单()`、`普通()`、`困难()`、`从字符串()` 的代码无需修改——新字段由构造函数自动填入。仅 `生成野生生灵快照` 内部的天赋值/练习度生成逻辑需要改。

### 6. 不影响的部分

- `从字符串()` 方法（L67-74）：通过已有构造函数间接继承新值
- `生成野生队伍()`（L235-277）：难度配置传递链不变
- 战斗公式中的天赋值/练习度使用方式不变