---
name: battle-architecture-complete-overhaul
overview: 完全重构生灵.db作用模板表（每行一种效果，JSON整合多参数）、实现事件驱动效果管线架构、将所有实现路线写入战斗流程设计.md，使新增效果只需调整数据库参数+注册一个handler。
todos:
  - id: restructure-db-schema
    content: 重构作用模板数据库 Schema：每行一种效果，新增时点/优先级列，重写 import_effect_templates.rs 和 default_creature_db.sql
    status: completed
  - id: update-cache-layer
    content: 更新 creature_db.rs 中的缓存加载逻辑，适配新作用模板单行结构
    status: completed
    dependencies:
      - restructure-db-schema
  - id: add-core-types
    content: 在 types.rs 中新增战斗时点枚举、效果处理器 trait、战斗上下文、效果模板定义、效果注册表等核心类型
    status: completed
    dependencies:
      - restructure-db-schema
  - id: create-effects-module
    content: 创建 src/server/effects/ 模块目录结构，实现效果注册表（按时点分组+优先级排序）和标记机制
    status: completed
    dependencies:
      - add-core-types
  - id: implement-handlers-batch1
    content: 实现攻击修正类效果处理器（必中/速击/突袭/随蓄/挣扎/士气/叠浪/连击/惩罚/随心）共10个handler
    status: completed
    dependencies:
      - create-effects-module
  - id: implement-handlers-batch2
    content: 实现伤害后效果处理器（吸取/舍身/克制/固伤/扣挠/秒杀/仁慈）共7个handler
    status: completed
    dependencies:
      - create-effects-module
  - id: implement-handlers-batch3
    content: 实现状态施加类效果处理器（解弱/消强/强化/虚弱/折寿/静心/治疗/损伤）共8个handler
    status: completed
    dependencies:
      - create-effects-module
  - id: implement-handlers-batch4
    content: 实现持续效果处理器（荆棘/缓疗/充能/锁定/障壁/招架/免弱/抗损/闪躲/转置/镜像/瞄准/复制/刺击/观察）共15个handler，以及特殊效果处理器（牺牲）共1个handler
    status: completed
    dependencies:
      - create-effects-module
  - id: rewrite-battle-pipeline
    content: 重写 battle_core.rs 为管线式调用：结算单次技巧按顺序触发各时点事件，集成效果注册表
    status: completed
    dependencies:
      - implement-handlers-batch1
      - implement-handlers-batch2
      - implement-handlers-batch3
      - implement-handlers-batch4
  - id: implement-force-interrupt
    content: 实现力竭实时中断机制和损伤值实时监测（战斗流程设计 §三◆）
    status: completed
    dependencies:
      - rewrite-battle-pipeline
  - id: adapt-npc-and-client
    content: 适配 npc_battle_core.rs、npc_ai.rs 和客户端消息格式，确保向后兼容
    status: completed
    dependencies:
      - rewrite-battle-pipeline
  - id: write-design-doc
    content: 将完整架构设计、新数据库 Schema、模块拆分和实现路线写入战斗流程设计.md
    status: completed
    dependencies:
      - rewrite-battle-pipeline
  - id: compile-and-verify
    content: 编译项目并运行现有测试套件，确保重构后功能正常
    status: completed
    dependencies:
      - adapt-npc-and-client
      - write-design-doc
---

## 用户需求

### 1. 重构作用模板数据库

当前`data/生灵.db`中的`作用模板`表采用多行描述一种效果（如"强化"占用4行：目标/概率/能力列表/等级列表），需重构为每行=一种效果，所有参数用 TOML 数组整合到单行。不兼容现有数据，可完全重建数据库。

**效果编号表（编号 1-41，0 为无效果占位）**：共 41 种活跃效果。与现有代码差异——新增「连击(#20)」（原模板有但未实现），合并「损伤」「增加损伤值」为统一 #17，去除已废弃的「属性修正」「解除状态」「回复生命值」。

参数格式约定：`{}`=数值参数、`[]`=目标选择、`()`=能力名称列表、`<>`=损伤类型。完整协议表见设计文档 §七。

### 2. 完全重构战斗架构

采用事件驱动效果管线（对标游戏王时点模型）。核心目标：后期新增效果时，只需在数据库新增一行 + 注册一行 Rust 代码，无需修改战斗核心逻辑。不需要兼容现有数据。

### 3. 写入战斗流程设计.md

将完整的实现路线（包括新架构设计、数据库 Schema 变更、代码模块拆分、迁移步骤）写入该文档。

### 4. 数据驱动优先

技巧的效果列表改为引用效果类型字符串，执行时从作用模板缓存中获取参数定义和默认值。技巧自身只需提供覆盖参数。在效果体系中，技巧引用"作用模板"而不再内嵌完整的参数说明。

## 技术栈

- **语言**：Rust (edition 2024)
- **序列化**：serde + toml（数据库字段保持 TOML，与项目其他地方一致）
- **数据库**：SQLite（rusqlite bundled），`data/生灵.db`
- **异步运行时**：tokio
- **关键依赖**：dashmap（并发安全注册表）、rand、rayon（并行构建快照）

## 架构设计

### 新架构总览

```mermaid
flowchart TB
    subgraph 数据库层
        DB[(data/生灵.db)]
        T1["作用模板表<br/>每行=一种效果<br/>参数用TOML"]
        T2["技巧表<br/>效果列表引用效果类型"]
    end

    subgraph 缓存层
        CACHE["生灵数据缓存"]
        TC["技巧缓存"]
        EC["作用模板缓存<br/>HashMap&lt;String, 效果模板定义&gt;"]
    end

    subgraph 引擎层
        PIPELINE["战斗管线<br/>按阶段顺序推进"]
        REGISTRY["效果注册表<br/>按时点分组+优先级排序"]
        CTX["战斗上下文<br/>攻击方/防御方/事件日志"]
    end

    subgraph 处理器层
        H1["必中Handler"]
        H2["吸取Handler"]
        H3["荆棘Handler"]
        HN["... 41个Handler"]
    end

    DB -->|"启动时加载"| CACHE
    CACHE -->|"提供模板"| REGISTRY
    PIPELINE -->|"触发时点事件"| REGISTRY
    REGISTRY -->|"查询+优先级排序"| CTX
    REGISTRY -->|"分发"| H1
    REGISTRY -->|"分发"| H2
    REGISTRY -->|"分发"| HN
```

### 关键设计决策

1. **参数格式保持 TOML**：项目全线使用 TOML（技巧效果列表、配置文件、损伤值序列化），保持统一序列化格式，`toml::Value` 已在大量使用，无需引入新依赖。

2. **作用模板新增 `时点` 和 `优先级` 字段**：让数据库本身即可描述效果的触发时机和执行顺序，实现真正的数据驱动。新增效果只需 INSERT 一行。

3. **技巧效果列表改为引用**：技巧的 `效果列表` 字段从内嵌完整 TOML 参数变为 `[{效果类型: "吸取", 覆盖参数: {比例: 0.5}}]`，参数优先使用技巧中的覆盖值，缺省则使用作用模板中的默认值。

4. **Handler 文件拆分**：每个效果类型一个独立文件（如 `handlers/必中.rs`），放在 `src/server/effects/` 目录下。持续效果使用 `标记` 机制自动在对应时点触发，而非硬编码数组匹配。

### 新数据库 Schema

```sql
-- 重构后的作用模板表
CREATE TABLE 作用模板 (
    效果类型    TEXT PRIMARY KEY,                          -- 唯一标识
    时点        TEXT NOT NULL,                             -- 触发时点（如"命中判定前"）
    优先级      INTEGER NOT NULL DEFAULT 0,                -- 同时间的执行顺序
    参数定义    TEXT NOT NULL DEFAULT '',                    -- TOML: [[参数]]\n名称="比例"\n类型="浮点"\n默认=0.5
    说明        TEXT NOT NULL DEFAULT ''
);

-- 技巧表效果列表字段保持不变（仍为 TEXT/TOML），但内容格式简化
-- 从: 效果类型="吸取"[效果.参数]比例=0.5
-- 到: 效果类型="吸取"，参数只提供覆盖值；缺失参数从作用模板取默认值
```

### 核心 Rust 类型设计

```rust
// ── 新增：战斗时点枚举 ──
pub enum 战斗时点 {
    回合开始前, 回合开始后,
    先后手判定前, 先后手判定后,
    技巧使用宣告时, 命中判定前, 命中判定后,
    伤害计算前, 伤害计算后,
    生命值扣减前, 生命值扣减后,
    受击后, 损伤值积累前, 损伤值积累后,
    效果结算时, 技巧结算完成时,
    力竭时, 换场前, 换场后,
    回合结束扣血前, 回合结束扣血后,
    损伤值衰减前, 损伤值衰减后,
    战场状态变化时,
}

// ── 新增：效果处理器 Trait ──
pub trait 效果处理器: Send + Sync {
    fn 关注时点(&self) -> Vec<战斗时点>;
    fn 优先级(&self) -> i32 { 0 }
    fn 触发条件(&self, ctx: &战斗上下文, 参数: &toml::Value) -> bool;
    fn 执行(&self, ctx: &mut 战斗上下文, 参数: &toml::Value) -> Vec<String>;
}

// ── 新增：战斗上下文 ──
pub struct 战斗上下文<'a> {
    pub 攻击方: &'a mut 战斗生灵快照,
    pub 防御方: &'a mut 战斗生灵快照,
    pub 当前技巧: Option<&'a 技巧>,
    pub 当前时点: 战斗时点,
    pub 事件日志: Vec<String>,
}

// ── 修改：技巧作用步骤（简化） ──
pub struct 技巧作用步骤 {
    pub 效果类型: String,                    // 引用作用模板的效果类型
    pub 覆盖参数: Option<toml::Value>,       // 技巧特化的覆盖参数（缺省从作用模板取默认值）
}
```

### 模块目录结构

> **命名约束**：Rust 不允许中文文件名/目录。所有 handler 按分类合并到 5 个英文文件中，文件内用 `// ── 必中 ──` 等注释分隔各效果。

```
src/
├── common/
│   └── types.rs                  # [MODIFY] 新增战斗时点/更新技巧作用步骤
├── server/
│   ├── battle_core.rs            # [MODIFY] 重写为管线式调用
│   ├── effects/                  # [NEW] 效果处理器模块（5个handler文件）
│   │   ├── mod.rs                # [NEW] pub mod 声明 + 注册所有handler
│   │   ├── registry.rs           # [NEW] 效果注册表结构
│   │   ├── handlers_attack.rs    # [NEW] 10种攻击修正（必中/速击/突袭/随蓄/挣扎/士气/叠浪/连击/惩罚/随心）
│   │   ├── handlers_damage.rs    # [NEW]  7种伤害后  （吸取/舍身/克制/仁慈/固伤/扣挠/秒杀）
│   │   ├── handlers_status.rs    # [NEW]  8种状态施加（解弱/消强/强化/虚弱/折寿/静心/治疗/损伤）
│   │   ├── handlers_buff.rs      # [NEW] 15种持续效果（荆棘/缓疗/充能/锁定/障壁/招架/免弱/抗损/闪躲/转置/镜像/瞄准/复制/刺击/观察）
│   │   └── handlers_special.rs   # [NEW]  1种特殊    （牺牲）
│   ├── creature_db.rs            # [MODIFY] 适配新作用模板缓存结构
│   ├── npc_battle_core.rs        # [MODIFY] 适配新管线接口
│   └── npc_ai.rs                 # [MODIFY] 适配新技巧引用格式
├── examples/
│   └── import_effect_templates.rs  # [REWRITE] 适配新Schema
└── docs/
    └── 战斗流程设计.md           # [MODIFY] 写入完整架构设计和实现路线
```

每个 handler 文件内使用注释分隔 + 结构体命名规则：

```rust
// handlers_attack.rs 示例
// ── 必中（#1）───────────────────────────────────
pub struct 必中处理器;
impl 效果处理器 for 必中处理器 { ... }

// ── 速击（#2）───────────────────────────────────
pub struct 速击处理器;
impl 效果处理器 for 速击处理器 { ... }
// ...
```

## 实现路线（6 个阶段）

### 阶段 0：数据库 Schema 重构

1. 重新设计 `作用模板` 表为每行一种效果，新增 `时点` 和 `优先级` 列
2. 重写 `import_effect_templates.rs`，生成新格式的 41 条效果模板记录（含 TOML 参数定义和默认值）
3. 重写 `default_creature_db.sql`，更新技巧中的效果列表引用格式为简化版
4. 更新 `creature_db.rs` 中的缓存加载逻辑：从 `HashMap<String, Vec<参数规范>>` 改为 `HashMap<String, 效果模板定义>`

### 阶段 1：核心类型层

1. 在 `types.rs` 中新增 `战斗时点` 枚举（~20 个变体）
2. 新增 `效果处理器` trait + `战斗上下文` struct
3. 新增 `效果模板定义` struct（含时点/优先级/参数定义TOML/说明）
4. 新增 `效果注册表` struct
5. 修改 `技巧作用步骤` 为引用模式（`覆盖参数: Option<toml::Value>`）

### 阶段 2：效果处理器实现

1. 创建 `src/server/effects/` 模块目录结构
2. 实现 `效果注册表`（按时点分组+优先级排序）
3. 逐个实现 41 个效果处理器（按分类分批迁移）
4. 持续效果从硬编码数组迁移到标记机制

### 阶段 3：战斗管线重构

1. 重写 `结算单次技巧()` 为管线式：按顺序触发各时点事件
2. 将 `执行效果列表()` 的 8 阶段逻辑映射为管线时点触发
3. 集成效果注册表到战斗处理器中
4. 实现力竭实时中断机制

### 阶段 4：NPC/客户端适配

1. 适配 `npc_battle_core.rs` 和 `npc_ai.rs`
2. 确保客户端消息格式向后兼容

### 阶段 5：设计文档与验证

1. 将完整架构设计写入 `战斗流程设计.md`
2. 编译验证 + 运行现有测试确保通过