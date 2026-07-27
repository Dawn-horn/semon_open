---
name: fix-code-audit-round3
overview: 修正第三轮代码层审计发现的 3 个问题：消除 creature.rs/creature_db.rs 中字符串转属相重复实现、效果注册表按名称查找 O(n)→O(1) 优化、生灵数据缓存键用枚举替代 String。
todos:
  - id: unify-attribute-converters
    content: 统一属相转换函数：将 creature.rs 中 `字符串转属相`、`属相转字符串`、`属相转索引` 改为 pub，删除 creature_db.rs 中重复的 `字符串转属相`，添加 use 引用
    status: pending
  - id: optimize-effect-registry-lookup
    content: 优化效果注册表查找：在 types.rs 的 `效果注册表` 中新增 `名称索引` 字段，修改 `new()`/`注册()`/`按名称查找()` 实现 O(1) 查找
    status: pending
  - id: enumify-template-cache-key
    content: 生灵数据缓存键枚举化：给 `成长阶段` 添加 Eq/Hash/Copy derive，将 `模板表` Key 从 `(u32,String,String)` 改为 `(u32,成长阶段,String)`，更新 creature_db.rs 和 creature_core.rs 中所有相关方法及调用方
    status: pending
---

## 用户需求

将三轮审计发现的所有问题组成修正 plan。第一、二轮（OKF 文档对齐三大参考系统）已全部完成，当前需要修正第三轮代码审计发现的 3 个代码层问题。

## 核心修复项

### 修复 1：统一属相转换函数，消除重复实现

- `src/common/creature.rs` 中的 `字符串转属相`、`属相转字符串`、`属相转索引` 三个函数（第 10、15、35 行）是 private (`fn`)
- `src/server/creature_db.rs` 第 427 行有一个**完全重复**的 private `字符串转属相`
- 需要将 creature.rs 中三个函数改为 `pub`，删除 creature_db.rs 中的重复实现，更新 creature_db.rs 中引用自身 `字符串转属相` 的代码改用 `crate::common::creature::字符串转属相`

### 修复 2：效果注册表按名称查找 O(1) 优化

- `src/common/types.rs` 第 1017-1026 行的 `按名称查找` 方法当前 O(n) 遍历所有时点组的所有处理器
- `src/server/battle_core.rs` 中有 4 处调用此方法（第 919、1000、1033、1171 行）
- 需要在 `效果注册表` 结构体中增加 HashMap 索引字段，在 `注册()` 中同步维护，使查找降为 O(1)

### 修复 3：生灵数据缓存键枚举化

- `src/server/creature_db.rs` 第 17 行 `模板表: HashMap<(u32, String, String), 生灵模板>` 的第二个 String 实际代表 `成长阶段`（蛋/幼/青/熟/巅 五个固定值）
- 需要给 `成长阶段` 枚举添加 `Eq, Hash, Copy` derive，将 Key 改为 `(u32, 成长阶段, String)`
- 同步更新 `查询生灵模板`、`聚合技巧列表`、`查询生灵模板完整` 及 `creature_core.rs` 中的调用方

## 技术方案

### 修复 1：统一属相转换函数

**策略**：将 `creature.rs` 中三个函数改为 `pub` 并公开导出，删除 `creature_db.rs` 中的重复实现，通过 `use` 引用统一入口。

**具体变更**：

| 文件 | 变更 |
| --- | --- |
| `src/common/creature.rs:10` | `fn 属相转索引` → `pub fn 属相转索引` |
| `src/common/creature.rs:15` | `fn 字符串转属相` → `pub fn 字符串转属相` |
| `src/common/creature.rs:35` | `fn 属相转字符串` → `pub fn 属相转字符串` |
| `src/server/creature_db.rs:427-436` | 删除重复的 `fn 字符串转属相` |
| `src/server/creature_db.rs:1` | 新增 `use crate::common::creature::字符串转属相;` |
| `src/server/creature_db.rs:76,131` | 两处调用已通过 `use` 自动解析，无需修改调用代码 |


**影响范围**：`creature_db.rs` 中仅删除重复函数定义 + 新增 1 行 import。现有调用代码（第 76、131 行）无需改动，因为 `use` 引入后同名函数自动覆盖。

---

### 修复 2：效果注册表 O(1) 名称查找

**策略**：在 `效果注册表` 结构体中新增 `名称索引: HashMap<String, (战斗时点, usize)>`，映射"效果类型名 → (时点, 在处理器列表中的位置)"。在 `注册()` 方法中同步维护索引，`按名称查找()` 改为 O(1) 索引查找。

**结构体变更**：

```rust
pub struct 效果注册表 {
    pub 处理器表: HashMap<战斗时点, Vec<(i32, String, Box<dyn 效果处理器>)>>,
    /// 名称 → (时点, 在该时点列表中的索引)，用于 O(1) 按名称查找
    名称索引: HashMap<String, (战斗时点, usize)>,
}
```

**关键逻辑变更**：

- `new()`：初始化 `名称索引: HashMap::new()`
- `注册()`：在 push 后记录索引：`self.名称索引.insert(效果类型.to_string(), (时点, self.处理器表[&时点].len() - 1));`
- `按名称查找()`：改为先查索引，再通过 `(时点, usize)` 定位：

```rust
pub fn 按名称查找(&self, 效果类型: &str) -> Option<&(i32, String, Box<dyn 效果处理器>)> {
let &(时点, 索引) = self.名称索引.get(效果类型)?;
self.处理器表.get(&时点)?.get(索引)
}
```

**影响范围**：仅修改 `src/common/types.rs` 中 `效果注册表` 结构体和 3 个方法（`new`、`注册`、`按名称查找`），不涉及调用方。42 个 handler 注册后索引自动建立。

**复杂度**：O(n) → O(1)，空间增加 O(k) 其中 k = 处理器数量（42 个字符串键）。

---

### 修复 3：模板表键枚举化

**策略**：将 `模板表` 的 Key 从 `(u32, String, String)` 改为 `(u32, 成长阶段, String)`。需要给 `成长阶段` 枚举添加 `Eq, Hash, Copy` derive（当前仅有 `Debug, Clone, PartialEq`）。然后逐层修改内部方法和调用方，消除字符串中转。

**枚举变更**：

`src/common/types.rs:293`：

```rust
// 原: #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
// 改: #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum 成长阶段 { 蛋, 幼, 青, 熟, 巅 }
```

**缓存 Key 变更**：

| 文件 | 行号 | 变更 |
| --- | --- | --- |
| `creature_db.rs:17` | 模板表类型 | `HashMap<(u32, String, String), 生灵模板>` → `HashMap<(u32, 成长阶段, String), 生灵模板>` |
| `creature_db.rs:182` | insert 调用 | `(编号, 成长阶段字符串.clone(), 形态.clone())` → `(编号, 成长阶段, 形态.clone())`（直接用已解析的枚举） |
| `creature_db.rs:211` | 查询生灵模板 | `阶段.to_string()` 改为直接使用 `成长阶段` 枚举；由于该方法当前用 `&["熟","青","幼"]` 迭代，需改为 `&[成长阶段::熟, 成长阶段::青, 成长阶段::幼]` |
| `creature_db.rs:218-228` | 聚合技巧列表 | `阶段顺序: Vec<&str>` 改为 `Vec<成长阶段>`，`阶段.to_string()` 改为直接用枚举值 |
| `creature_db.rs:241` | 查询生灵模板完整 | 参数 `成长阶段: &str` → `成长阶段: &成长阶段`，`.to_string()` 调用移除 |


**调用方变更**（creature_core.rs）：

| 行号 | 变更 |
| --- | --- |
| 126-135 | `计算已解锁技巧池` 中 `成长阶段: &str` 参数 + match 转为 enum，改为直接接受 `&成长阶段` |
| 226 | `查询生灵模板完整(模板编号, "幼", "基础")` → `查询生灵模板完整(模板编号, &成长阶段::幼, "基础")` |
| 292 | `查询生灵模板完整(模板编号, 阶段str, "基础")` → `查询生灵模板完整(模板编号, &实例.成长阶段, "基础")` |
| 160 | 移除 `字符串转成长阶段` 中转，直接使用 `实例.成长阶段` |
| 427 | `处理调整常用技巧请求` 中 `成长阶段字符串` 变量移除，直接使用 `实例.成长阶段` |


**影响范围**：仅限 `creature_db.rs`（缓存层）+ `creature_core.rs`（业务层），不涉及 `battle_core.rs` 等战斗逻辑。类型安全提升后，编译期即可捕获阶段名拼写错误。