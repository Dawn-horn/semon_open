---
name: refactor-skills-system
overview: 重构已学技巧为动态计算（不存储），常用技巧保持存储（最多4个手动调整）。删除生灵实例表的已学技巧列及相关读写代码，已学技巧改为每次从生灵.db模板按成长度实时计算。
todos:
  - id: update-doc
    content: 重写 docs/常用技巧与已学技巧逻辑梳理.md，反映已学技巧按需计算不做存储、常用技巧持久化手动调整的新设计
    status: pending
  - id: remove-db-learned
    content: 从 creature_db.rs 和 db.rs 的建表/SELECT/INSERT 语句中删除已学技巧列；删除 db.rs 的更新生灵已学技巧()方法；creature_db.rs 行转生灵实例添加读取常用技巧列
    status: pending
    dependencies:
      - update-doc
  - id: remove-types-learned
    content: 从 types.rs 的 生灵实例 struct 中删除已学技巧字段
    status: pending
    dependencies:
      - update-doc
  - id: refactor-creature-core
    content: 重构 creature_core.rs：删除选择常用技巧()函数；移除捕获/初始生灵中的已学技巧DB写入和常用技巧自动赋值；调整常用技巧校验改为基于计算已学技巧()
    status: pending
    dependencies:
      - remove-types-learned
      - remove-db-learned
  - id: fix-battle-core
    content: 修复 battle_core.rs：构建战斗快照中的已解锁技巧计算改为直接基于模板+成长度过滤，移除实例.已学技巧交叉过滤；更新测试中的生灵实例构造
    status: pending
    dependencies:
      - remove-types-learned
  - id: fix-gui
    content: 修复 gui.rs：详情页已学技巧展示改用服务端响应中的已解锁技巧详情数据
    status: pending
    dependencies:
      - remove-types-learned
  - id: verify-all-refs
    content: 使用 [subagent:code-explorer] 全局搜索已学技巧、更新生灵已学技巧、实例.已学技巧 残留引用，确保全部清理完毕
    status: pending
    dependencies:
      - remove-db-learned
      - remove-types-learned
      - refactor-creature-core
      - fix-battle-core
      - fix-gui
---

## 产品概述

重构 Semon 游戏中生灵的"已学技巧"和"常用技巧"系统，实现按需计算与持久化分离。

## 核心功能

- **已学技巧（按需计算）**：不再存储在生灵实例表中。当用户查看生灵详情时，服务端根据生灵的成长阶段和成长度，实时查询生灵.db模板表，动态计算出已解锁的所有技巧 ID 列表返回给客户端，不做任何持久化保存。
- **常用技巧（持久化存储）**：存储在生灵实例表中的常用技巧列（TEXT，TOML格式），最多 4 个。获取生灵时初始化为空数组；玩家可在生灵详情页通过弹窗手动勾选调整；战斗中常用技巧为空时 fallback 取计算出的已解锁技巧前 4 个。
- **校验规则**：调整常用技巧时，校验所选技巧必须是服务端动态计算出的已学技巧列表的子集。

## 技术栈

- 语言：Rust
- 数据库：SQLite（rusqlite + r2d2 连接池）
- 序列化：TOML 格式（`ids = [...]`）
- 客户端 UI：egui

## 实现方案

### 核心策略

将已学技巧从"持久化字段"改为"纯计算属性"。`计算已学技巧()` 函数已存在于 `creature_core.rs`，只需移除所有对已学技巧列的数据库读写操作。常用技巧保持持久化存储不变。

### 关键改动点

1. **`types.rs`**：从 `生灵实例` 删除 `已学技巧` 字段；保留 `战斗生灵快照.已解锁技巧`（战斗中运行时计算值）

2. **`creature_core.rs`**：

- 删除 `选择常用技巧()` 函数
- 捕获/初始生灵不再写入已学技巧到DB，不再自动设置常用技巧（初始化为空）
- `处理调整常用技巧请求()` 校验改为基于 `计算已学技巧()` 的动态结果

3. **`creature_db.rs`**：

- 建表语句删除 `已学技巧` 列
- 所有 SELECT 查询删除 `已学技巧` 列，添加 `常用技巧` 列
- INSERT 语句删除 `已学技巧` 列
- `行转生灵实例()` 读取常用技巧列替代硬编码空数组

4. **`db.rs`**：

- 建表语句删除 `已学技巧` 列
- 删除 `更新生灵已学技巧()` 方法

5. **`battle_core.rs`**：

- `构建战斗快照()` 中已解锁技巧计算改为直接基于模板的 `技巧列表` + 成长度过滤，不再交叉过滤 `实例.已学技巧`
- 测试代码中删除 `生灵实例.已学技巧` 引用

6. **`gui.rs`**：详情页的已学技巧展示改为使用服务端响应中的 `已解锁技巧详情`（已有的 `已解锁技巧列表` 变量）

### 性能考量

- `计算已学技巧()` 从模板缓存（内存 HashMap）读取，无数据库 I/O，性能无影响
- 删除已学技巧列后，生灵实例表每行减少 ~20 字节，INSERT/SELECT 略快
- 详情请求多了一次模板缓存读取（HashMap 查询），耗时 < 1μs

## 目录结构

```
semon/
├── docs/
│   └── 常用技巧与已学技巧逻辑梳理.md    # [MODIFY] 全文重写，反映已学技巧按需计算、常用技巧持久化的新设计
├── src/
│   ├── common/
│   │   └── types.rs                     # [MODIFY] 生灵实例删除已学技巧字段；战斗生灵快照保留已解锁技巧
│   ├── server/
│   │   ├── creature_core.rs             # [MODIFY] 删除选择常用技巧()；移除已学技巧DB写入；调整校验逻辑
│   │   ├── creature_db.rs              # [MODIFY] 建表/SELECT/INSERT删除已学技巧列；读取常用技巧列
│   │   ├── battle_core.rs              # [MODIFY] 构建战斗快照改用模板计算已解锁技巧；更新测试
│   │   └── db.rs                       # [MODIFY] 建表删除已学技巧列；删除更新生灵已学技巧()
│   └── client/
│       └── gui.rs                       # [MODIFY] 已学技巧展示改用服务端已有响应数据
```

## 关键代码结构

### 生灵实例 struct 变更

```rust
pub struct 生灵实例 {
    pub 实例id: u64,
    pub 模板编号: u32,
    pub 昵称: Option<String>,
    pub 成长阶段: 成长阶段,
    pub 成长度: u32,
    pub 经验值: u64,
    pub 孵化进度: u32,
    // 已学技巧: Vec<u32>,  ← 删除此字段
    pub 常用技巧: Vec<u32>,  // 保留，持久化存储
    pub 损伤值表: HashMap<损伤状态类型, u32>,
    pub 天赋值: [u32; 6],
    pub 练习度: [u32; 6],
    pub 喜好: u8,
}
```

### 战斗快照已解锁技巧计算变更

```rust
// 旧（battle_core.rs 第417-422行）：
let 已解锁技巧: Vec<u32> = 模板.技巧列表.iter()
    .filter(|条目| 实例.成长度 >= 条目.解锁成长度)
    .map(|条目| 条目.技巧id)
    .filter(|id| 实例.已学技巧.contains(id))  // ← 删除此行
    .collect();

// 新：直接基于模板+成长度计算，无需交叉过滤
let 已解锁技巧: Vec<u32> = 模板.技巧列表.iter()
    .filter(|条目| 实例.成长度 >= 条目.解锁成长度)
    .map(|条目| 条目.技巧id)
    .collect();
```

### 调整常用技巧校验变更

```rust
// 旧（creature_core.rs 第489-501行）：基于计算已解锁技巧池校验
let 技巧池 = self.计算已解锁技巧池(实例.模板编号, 成长阶段字符串, 实例.成长度).await;
let 技巧池集合: HashSet<u32> = 技巧池.into_iter().collect();
for &技巧id in &新常用技巧 {
    if !技巧池集合.contains(&技巧id) { return 错误响应; }
}

// 新：基于计算已学技巧()校验
let 已学技巧 = self.计算已学技巧(实例.模板编号, 成长阶段字符串, 实例.成长度).await;
let 已学集合: HashSet<u32> = 已学技巧.iter().copied().collect();
for &技巧id in &新常用技巧 {
    if !已学集合.contains(&技巧id) { return 错误响应; }
}
```

### 行转生灵实例读取常用技巧

```rust
// creature_db.rs 第533行变更
// 旧：常用技巧: vec![],
// 新：读取常用技巧列（索引在已学技巧删除后需要重新计算）
let 常用技巧字符串: String = 行.get(13).unwrap_or_default();
let 常用技巧: Vec<u32> = if 常用技巧字符串.is_empty() {
    vec![]
} else {
    toml::from_str::<技巧id列表>(&常用技巧字符串).map(|v| v.ids).unwrap_or_default()
};
```

## Agent Extensions

### SubAgent

- **code-explorer**
- 用途：在实施变更前及变更后，扫描全项目所有引用 `已学技巧`、`更新生灵已学技巧`、`实例.已学技巧` 的位置，确保无一遗漏地修改或删除
- 预期结果：生成完整的引用清单，验证所有修改点均已处理