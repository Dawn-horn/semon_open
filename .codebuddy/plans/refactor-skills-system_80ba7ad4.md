---
name: refactor-skills-system
overview: 重构已学技巧为动态计算（不存储），常用技巧持久化存储（最多4个手动调整）。战斗快照只使用常用技巧列表，删除已解锁技巧字段。
todos:
  - id: update-doc
    content: 重写 docs/常用技巧与已学技巧逻辑梳理.md，反映已学技巧动态计算不存储、常用技巧持久化手动调整、战斗快照只使用常用技巧的新设计
    status: completed
  - id: remove-types-learned
    content: 从 types.rs 的 生灵实例 struct 删除已学技巧字段；战斗生灵快照删除已解锁技巧字段；测试 arb_战斗生灵快照 删除已解锁技巧构造
    status: completed
  - id: remove-db-learned
    content: 从 creature_db.rs 和 db.rs 的建表/SELECT/INSERT 中删除已学技巧列；删除 db.rs 的更新生灵已学技巧()方法；行转生灵实例添加读取常用技巧列
    status: completed
    dependencies:
      - remove-types-learned
  - id: refactor-creature-core
    content: 重构 creature_core.rs：删除选择常用技巧()函数；移除捕获/初始生灵中的已学技巧DB写入和常用技巧自动赋值；调整常用技巧校验改为基于计算已学技巧()
    status: completed
    dependencies:
      - remove-db-learned
  - id: fix-battle-core
    content: 修复 battle_core.rs：构建战斗快照删已解锁技巧，常用技巧fallback从模板取前4个；技能验证/就绪检查/NPC AI全改用常用技巧；更新所有测试构造
    status: completed
    dependencies:
      - remove-types-learned
  - id: fix-npc-battle-core
    content: 修复 npc_battle_core.rs：快照构造删已解锁技巧字段；NPC行动选择简化直接用常用技巧去掉已解锁技巧交叉过滤；更新测试断言
    status: completed
    dependencies:
      - remove-types-learned
  - id: fix-gui
    content: 修复 gui.rs：详情页实例.已学技巧改为 self.已解锁技巧列表；战斗出招我方快照.已解锁技巧改为常用技巧
    status: completed
    dependencies:
      - remove-types-learned
  - id: verify-all-refs
    content: 使用 [subagent:code-explorer] 全局搜索已学技巧、已解锁技巧、更新生灵已学技巧、实例.已学技巧 残留引用，确保全部清理完毕并编译通过
    status: completed
    dependencies:
      - remove-db-learned
      - refactor-creature-core
      - fix-battle-core
      - fix-npc-battle-core
      - fix-gui
---

## 产品概述

重构 Semon 游戏中生灵的"已学技巧"和"常用技巧"系统，实现按需计算与持久化分离。

## 核心功能

- **已学技巧（纯动态计算）**：不再存储在生灵实例表中。当需要时，服务端根据生灵的成长阶段和成长度，实时查询生灵.db模板表，过滤出解锁成长度小于等于当前成长度的所有技巧ID，不做任何持久化保存。
- **常用技巧（持久化存储）**：存储在生灵实例表的常用技巧列（TEXT，TOML格式 `ids = [...]`），最多4个。获取生灵时初始化为空数组；玩家可在生灵详情页通过弹窗手动勾选调整；调整时校验所选技巧必须是服务端动态计算出的已学技巧列表的子集。
- **战斗快照（仅用常用技巧）**：战斗生灵快照删除已解锁技巧字段，只保留常用技巧。常用技巧为空时从模板取前4个已解锁技巧作为fallback。技能验证、NPC AI行动选择、战斗就绪检查全部基于常用技巧。

## 技术栈

- 语言：Rust
- 数据库：SQLite（rusqlite + r2d2 连接池）
- 序列化：TOML 格式（`ids = [...]`）
- 客户端 UI：egui

## 实现方案

### 核心策略

将已学技巧从"持久化字段"改为"纯计算属性"，删除整个存储链路。`计算已学技巧()` 已是纯模板查询函数，无需改动。战斗快照统一使用常用技巧作为战斗可用技巧池，消除已解锁技巧的冗余字段和交叉过滤逻辑。

### 关键改动点（共8个文件）

**1. types.rs — 数据结构层**

- `生灵实例` 删除 `已学技巧: Vec<u32>` 字段
- `战斗生灵快照` 删除 `已解锁技巧: Vec<u32>` 字段，保留 `常用技巧`
- 测试 `arb_战斗生灵快照()` 删除 `已解锁技巧: vec![]`

**2. creature_core.rs — 业务逻辑层**

- 删除 `选择常用技巧()` 函数（整个函数不再需要）
- `处理捕获请求()`：删除"自动习得已解锁技巧"代码块（写已学技巧到DB + 设置常用技巧）
- `处理选择初始生灵()`：同上，删除已学技巧写入和常用技巧自动赋值
- `处理调整常用技巧请求()`：校验从 `计算已解锁技巧池()` 改为 `计算已学技巧()`，变量名从 `技巧池` 改为 `已学技巧`

**3. creature_db.rs — 数据库访问层**

- `建表语句()`：删除 `已学技巧 TEXT NOT NULL DEFAULT 'ids = []'` 列
- `行转生灵实例()`：删除已学技巧列读取（索引8的解析代码块），添加常用技巧列读取
- `插入生灵()`：INSERT语句删除已学技巧列和 `'ids = []'` 默认值
- `查询用户生灵列表()` / `查询生灵详情()`：SELECT添加 `常用技巧` 列，删除 `已学技巧` 列
- 注意：行索引会因已学技巧列删除而变化，常用技巧是新增列需要正确计算索引

**4. db.rs — 数据库管理层**

- 建表语句删除 `已学技巧 TEXT NOT NULL DEFAULT 'ids = []'`
- 删除 `更新生灵已学技巧()` 方法（约8行）

**5. battle_core.rs — 战斗核心层**

- `构建战斗快照()`：删除已解锁技巧计算变量（417-422行）；常用技巧fallback从模板计算前4个而非已解锁技巧前4个；快照构造删除 `已解锁技巧` 字段
- 技能验证（2171行）：`在场快照.已解锁技巧` → `在场快照.常用技巧`
- 战斗就绪检查（1972, 1994行）：`s.已解锁技巧.is_empty()` → `s.常用技巧.is_empty()`
- NPC AI（1622-1647行）：删除已解锁技巧交叉过滤和fallback，直接用常用技巧
- 测试代码（2535, 2820, 2934, 3020行）：删除 `已解锁技巧: vec![]` 或 `vec![1]`
- 测试辅助函数（~2636行）：生灵实例构造删除 `已学技巧` 字段

**6. npc_battle_core.rs — NPC战斗层**

- 快照构造（414行）：删除 `已解锁技巧,`
- NPC行动选择（453-459行）：删除 `在场快照.已解锁技巧` 交叉过滤，直接用常用技巧
- 测试（622-623行）：删除相关的已解锁技巧断言

**7. gui.rs — 客户端界面层**

- 详情页（1252-1273行）：`实例.已学技巧`（会编译失败）→ 改用 `self.已解锁技巧列表`（服务端响应中的已解锁技巧详情数据）
- 战斗出招（1843行）：`我方快照.已解锁技巧` → `我方快照.常用技巧`
- 变量名：`已解锁技巧列表` → 可选重命名为 `已学技巧列表` 保持语义一致

**8. docs — 文档更新**

- `常用技巧与已学技巧逻辑梳理.md` 全文重写

### 性能考量

- `计算已学技巧()` 从内存HashMap读取，查询耗时 < 1μs
- 删除已学技巧列后每行减少可变长度TEXT列，INSERT/SELECT略快
- 战斗快照构建少一次已解锁技巧计算，简化构建路径

## 目录结构

```
semon/
├── docs/
│   └── 常用技巧与已学技巧逻辑梳理.md  # [MODIFY] 全文重写
├── src/
│   ├── common/
│   │   └── types.rs                   # [MODIFY] 生灵实例删已学技巧；战斗生灵快照删已解锁技巧；测试策略更新
│   ├── server/
│   │   ├── creature_core.rs           # [MODIFY] 删选择常用技巧()；移除捕获/初始中的已学技巧写入；校验切换到计算已学技巧()
│   │   ├── creature_db.rs            # [MODIFY] 建表/SELECT/INSERT删已学技巧列；行转生灵实例读常用技巧列
│   │   ├── battle_core.rs            # [MODIFY] 构建快照删已解锁技巧；战斗逻辑全部改常用技巧；测试更新
│   │   ├── npc_battle_core.rs        # [MODIFY] 快照构造删已解锁技巧；NPC AI改用常用技巧；测试更新
│   │   └── db.rs                     # [MODIFY] 建表删已学技巧列；删更新生灵已学技巧()
│   └── client/
│       └── gui.rs                     # [MODIFY] 详情页改用服务端已解锁技巧详情数据；战斗出招改用常用技巧
```

## 关键代码结构

### 战斗快照常用技巧fallback逻辑

```rust
// 新：构建战斗快照中常用技巧的计算
// 常用技巧：优先使用实例的持久化常用技巧（过滤出已解锁的），为空则从模板取前4个
let 常用技巧 = if !实例.常用技巧.is_empty() {
    实例.常用技巧.iter()
        .filter(|&&id| {
            模板.技巧列表.iter().any(|条目| 条目.技巧id == id && 实例.成长度 >= 条目.解锁成长度)
        })
        .copied()
        .collect()
} else {
    模板.技巧列表.iter()
        .filter(|条目| 实例.成长度 >= 条目.解锁成长度)
        .map(|条目| 条目.技巧id)
        .take(4)
        .collect()
};
```

### 技能验证变更

```rust
// 旧：if !在场快照.已解锁技巧.contains(&技巧id)
// 新：
if !在场快照.常用技巧.contains(&技巧id) {
    return 提交出招响应 { 成功: false, 消息: "常用技巧中无此技巧".to_string() };
}
```

### NPC AI 行动选择变更

```rust
// 旧：先用常用技巧过滤已解锁技巧，再fallback到已解锁技巧
// 新：直接使用常用技巧
let 可用技巧: Vec<技巧> = 在场快照.常用技巧.iter()
    .filter_map(|&id| 缓存.查询技巧(id).cloned())
    .collect();
```

## Agent Extensions

### SubAgent

- **code-explorer**
- 用途：在实施变更完成后，全局扫描项目中所有 `已学技巧`、`已解锁技巧`、`更新生灵已学技巧`、`实例.已学技巧` 的残留引用，确保无一遗漏
- 预期结果：输出完整的残留引用清单（如有），确认所有修改点均已处理完毕