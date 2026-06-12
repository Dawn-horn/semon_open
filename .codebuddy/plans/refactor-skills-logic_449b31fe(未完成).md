---
name: refactor-skills-logic
overview: 将已学技巧改为无上限存储所有已学会的技巧ID，常用技巧改为战斗中可用的最多4个技巧（由玩家手动调整），并更新文档及相关代码。
todos:
  - id: update-doc
    content: 重写 docs/常用技巧与已学技巧逻辑梳理.md，反映已学技巧无上限、常用技巧手动设置的新设计
    status: pending
  - id: remove-auto-select
    content: 删除 creature_core.rs 中 选择常用技巧() 函数，并移除捕获和初始生灵中自动设置常用技巧的代码
    status: pending
  - id: fix-validation
    content: 修改 creature_core.rs 中 处理详情请求() 和 处理调整常用技巧请求()，使用实例.已学技巧 替代 已解锁技巧池
    status: pending
    dependencies:
      - remove-auto-select
  - id: fix-db-read
    content: 修复 creature_db.rs 中 SELECT 查询添加常用技巧列，行转生灵实例() 读取并反序列化常用技巧
    status: pending
  - id: fix-db-schema
    content: 统一 db.rs 建表语句和迁移中常用技巧默认值为 TOML 格式（ids = []）
    status: pending
  - id: rename-fields
    content: 重命名 types.rs 战斗生灵快照.已解锁技巧 为 已学技巧，同步更新 battle_core.rs 和 gui.rs 中的字段引用与变量名
    status: pending
    dependencies:
      - fix-db-read
---

## 产品概述

重构 Semon 游戏中生灵的"已学技巧"和"常用技巧"系统逻辑。核心变化：已学技巧不再有 4 个上限，表示生灵已学会的所有技巧；常用技巧由玩家手动设置（最多 4 个），系统不再自动从已学技巧推导。

## 核心功能

- **已学技巧（扩容）**：存储生灵已学会的所有技巧 ID，无数量限制；获取生灵时自动习得当成长度的全部已解锁技巧；成长/进化时新解锁技巧自动加入
- **常用技巧（手动化）**：最多 4 个，由玩家在生灵详情页通过弹窗手动勾选；获取生灵时初始化为空；战斗中常用技巧为空则 fallback 取已学技巧前 4 个
- **校验规则调整**：调整常用技巧时，校验所选技巧必须是已学技巧的子集（而非已解锁技巧池的子集）
- **数据库读写修复**：`行转生灵实例` 正确读取 `常用技巧` 列

## 技术栈

- 语言：Rust
- 数据库：SQLite（rusqlite + r2d2 连接池）
- 序列化：TOML 格式（`ids = [...]`）
- 客户端 UI：egui

## 实现方案

### 核心策略

移除"系统自动推导常用技巧"的旧逻辑（`选择常用技巧()` 函数），让常用技巧完全由玩家控制。所有代码中对常用技巧的自动赋值改为空数组初始化。校验逻辑从"技巧必须在已解锁技巧池中"改为"技巧必须在已学技巧中"。

### 关键改动点

1. **`creature_core.rs`**：

- 删除 `选择常用技巧()` 函数（已被废弃）
- 捕获/初始生灵时不再自动设置常用技巧
- `处理详情请求()` 使用 `实例.已学技巧` 替代 `计算已解锁技巧池`
- `处理调整常用技巧请求()` 校验改为基于 `实例.已学技巧`

2. **`creature_db.rs`**：

- SELECT 查询添加 `常用技巧` 列
- `行转生灵实例()` 读取并反序列化常用技巧

3. **`gui.rs`**：变量重命名（`已解锁技巧列表` → `已学技巧列表`），数据源从 `已解锁技巧详情` 改为 `实例.已学技巧`

4. **`types.rs`**：`战斗生灵快照.已解锁技巧` 重命名为 `已学技巧`，消除歧义

5. **`battle_core.rs`**：同步字段重命名，fallback 逻辑保持不变

### 性能考量

- `计算已学技巧()` 已无截断随机操作，无需额外性能优化
- 数据库读写增加 `常用技巧` 列不会影响查询性能

## 目录结构

```
semon/
├── docs/
│   └── 常用技巧与已学技巧逻辑梳理.md    # [MODIFY] 全文重写，反映新设计
├── src/
│   ├── common/
│   │   └── types.rs                     # [MODIFY] 战斗生灵快照字段重命名
│   ├── server/
│   │   ├── creature_core.rs             # [MODIFY] 删除选择常用技巧()，调整自动赋值和校验逻辑
│   │   ├── creature_db.rs              # [MODIFY] SELECT添加常用技巧列，行转生灵实例读取常用技巧
│   │   ├── battle_core.rs              # [MODIFY] 同步字段重命名
│   │   └── db.rs                       # [MODIFY] 建表语句和迁移中常用技巧默认值统一
│   └── client/
│       └── gui.rs                       # [MODIFY] 变量重命名，数据源切换
```

## 关键代码结构

### 调整常用技巧校验逻辑变更

```rust
// 旧：基于已解锁技巧池校验
let 技巧池 = self.计算已解锁技巧池(...).await;
// 新：基于实例.已学技巧校验
let 已学技巧集合: HashSet<u32> = 实例.已学技巧.iter().copied().collect();
for &技巧id in &新常用技巧 {
    if !已学技巧集合.contains(&技巧id) {
        return 错误响应;
    }
}
```

### 行转生灵实例读取常用技巧

```rust
// creature_db.rs 第 533 行变更
// 旧：常用技巧: vec![],
// 新：读取并解析 常用技巧 列（索引 13）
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
- 用途：在实施过程中验证所有调用 `选择常用技巧()`、`已解锁技巧`、`已解锁技巧列表` 的位置，确保无遗漏
- 预期结果：找到所有需要修改的引用，生成完整的变更清单