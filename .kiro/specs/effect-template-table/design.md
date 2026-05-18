# 设计文档：效果模板表（effect-template-table）

## 概述

本功能在 `data/生灵.db` 中新建 `效果模板` 表，将 42 种效果类型的参数规范从 `battle_core.rs` 的隐式代码逻辑提取为显式数据库元数据。服务器启动时将表内容加载到内存缓存，并在战斗执行效果时利用缓存校验必填参数。

---

## 架构设计

### 涉及文件

| 文件 | 变更类型 | 说明 |
|------|---------|------|
| `src/common/types.rs` | 新增 | `参数类型枚举`、`参数规范` 结构体 |
| `src/server/creature_db.rs` | 修改 | `生灵数据缓存` 新增 `效果模板缓存` 字段及加载逻辑、`查询效果参数规范` 方法 |
| `src/server/battle_core.rs` | 修改 | `执行效果列表` 函数签名新增 `效果模板缓存` 参数，添加必填参数校验逻辑 |
| `examples/import_effect_templates.rs` | 新增 | 建表 + 写入 37 种有参数效果的标准参数规范 |

---

## 数据结构设计

### 参数类型枚举（`src/common/types.rs`）

```rust
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum 参数类型枚举 {
    整数,
    浮点,
    字符串,
    整数数组,
    字符串数组,
}

impl 参数类型枚举 {
    pub fn from_str(s: &str) -> Result<Self, ()> {
        match s {
            "整数"     => Ok(参数类型枚举::整数),
            "浮点"     => Ok(参数类型枚举::浮点),
            "字符串"   => Ok(参数类型枚举::字符串),
            "整数数组" => Ok(参数类型枚举::整数数组),
            "字符串数组" => Ok(参数类型枚举::字符串数组),
            _          => Err(()),
        }
    }
}
```

### 参数规范结构体（`src/common/types.rs`）

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 参数规范 {
    pub 参数名: String,
    pub 参数类型: 参数类型枚举,
    pub 默认值: String,   // TOML 字面量字符串，空字符串表示无默认值
    pub 必填: bool,
    pub 说明: String,
}
```

### 生灵数据缓存（`src/server/creature_db.rs`）

```rust
pub struct 生灵数据缓存 {
    pub 模板表: HashMap<(u32, String, String), 生灵模板>,
    pub 技巧表: HashMap<u32, 技巧>,
    pub 效果模板缓存: HashMap<String, Vec<参数规范>>,  // 新增字段
}
```

---

## 数据库表结构

### `效果模板` 表 DDL

```sql
CREATE TABLE IF NOT EXISTS 效果模板 (
    效果类型  TEXT NOT NULL,
    参数名    TEXT NOT NULL,
    参数类型  TEXT NOT NULL,
    默认值    TEXT NOT NULL DEFAULT '',
    必填      INTEGER NOT NULL DEFAULT 0,
    说明      TEXT NOT NULL DEFAULT '',
    PRIMARY KEY (效果类型, 参数名)
);
```

- 联合主键 `(效果类型, 参数名)` 确保同一效果类型下参数名唯一
- 无参数效果（`必中`、`突袭`、`随蓄`、`仁慈`、`惩罚`）在表中无记录

---

## 加载逻辑设计

### `生灵数据缓存::加载` 修改点

在现有加载技巧表和生灵模板表之后，追加效果模板缓存加载逻辑：

```
伪代码：
1. 检查 效果模板 表是否存在（通过 sqlite_master 查询）
2. 若不存在：
   - 记录 warn! 日志
   - 效果模板缓存 = HashMap::new()
3. 若存在：
   - SELECT 效果类型, 参数名, 参数类型, 默认值, 必填, 说明 FROM 效果模板
   - 按效果类型分组，构建 HashMap<String, Vec<参数规范>>
   - 遇到未知参数类型字符串：跳过该行，记录 warn! 日志
   - 若查询结果为空：记录 warn! 日志，缓存为空 HashMap
```

**注意**：`生灵数据缓存::加载` 以只读模式打开数据库，不执行建表 DDL。建表由 `import_effect_templates.rs` 脚本负责。

### `查询效果参数规范` 方法

```rust
pub fn 查询效果参数规范(&self, 效果类型: &str) -> Option<&Vec<参数规范>> {
    self.效果模板缓存.get(效果类型)
}
```

---

## 战斗校验逻辑设计

### `执行效果列表` 函数签名变更

```rust
fn 执行效果列表(
    攻击方: &mut 战斗生灵快照,
    防御方: &mut 战斗生灵快照,
    效果列表: &[技巧作用步骤],
    是否先出手: bool,
    本回合已受伤害: u32,
    技巧id: u32,
    技巧攻击性: u32,
    后续存活生灵: Option<&mut 战斗生灵快照>,
    效果模板缓存: Option<&HashMap<String, Vec<参数规范>>>,  // 新增参数
) -> Vec<String>
```

### 校验逻辑（在函数入口处，效果执行前）

```
伪代码：
for 步骤 in 效果列表:
    if let Some(缓存) = 效果模板缓存:
        if let Some(规范列表) = 缓存.get(&步骤.效果类型):
            for 规范 in 规范列表:
                if 规范.必填:
                    if 步骤.参数.get(&规范.参数名).is_none():
                        error!("效果 {} 缺少必填参数：{}", 步骤.效果类型, 规范.参数名)
                        // 不中断执行，继续
```

- 校验仅记录 `error!` 日志，不中断效果执行流程
- 调用方传入 `None` 时跳过校验

### 调用方更新

所有调用 `执行效果列表` 的地方需传入 `效果模板缓存` 参数。调用方从 `生灵数据缓存` 中获取缓存引用，通过 `Some(&缓存.效果模板缓存)` 传入；若无缓存可用则传 `None`。

---

## 导入脚本设计

### `examples/import_effect_templates.rs`

参考 `examples/import_creatures.rs` 的风格：

```
运行方式：cargo run --example import_effect_templates --no-default-features

流程：
1. 打开 data/生灵.db（读写模式）
2. 执行建表 DDL（CREATE TABLE IF NOT EXISTS 效果模板 ...）
3. 使用 INSERT OR REPLACE 写入全部 37 种有参数效果的参数规范（约 70 行）
4. 打印写入统计
```

脚本使用 `rusqlite` 直接操作数据库，不依赖服务器运行时代码。

---

## 正确性属性

### 属性 1：参数类型枚举字符串转换的完备性

对于所有合法参数类型字符串（`"整数"`、`"浮点"`、`"字符串"`、`"整数数组"`、`"字符串数组"`），`参数类型枚举::from_str` 必须返回 `Ok`；对于任意其他字符串，必须返回 `Err`。

**验证需求：5.4**

### 属性 2：效果模板缓存加载的幂等性

对同一数据库文件多次调用 `生灵数据缓存::加载`，每次得到的 `效果模板缓存` 内容相同（键集合相同，每个键对应的 `Vec<参数规范>` 长度相同）。

**验证需求：3.1、3.2**

### 属性 3：查询效果参数规范的只读性

对任意效果类型字符串调用 `查询效果参数规范`，调用前后 `效果模板缓存` 的键集合不变。

**验证需求：4.3**

### 属性 4：未知参数类型跳过不 panic

当数据库中存在 `参数类型` 字段为未知值的行时，`生灵数据缓存::加载` 不 panic，且其余行正常加载。

**验证需求：3.4**
