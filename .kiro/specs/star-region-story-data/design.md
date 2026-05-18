# 设计文档：星域与剧情数据（star-region-story-data）

## 概述

本模块为 Semon 游戏阶段六（PVE 内容）奠定数据基础，实现 2D 大地图资源消耗型探索的数据层。层级结构为：星域 → 星球（7 个）→ 大陆（每星球 3~9 个）→ 格子地图（不规则形状，256~4096 格）。

核心职责：
- 在 `data/星域.db`（只读）中定义星域层级静态数据的表结构
- 在 `data/用户.db` 中新增探索进度、玩家资源、事件链记忆、已触发剧情四张表
- 在 `src/common/types.rs` 中定义所有新增 Rust 类型（结构体、枚举）
- 实现 `Arc<RwLock<星域缓存>>` 内存缓存，启动时从星域数据库一次性加载
- TOML 格式的序列化/反序列化用于数据库 TEXT 字段存储

本模块不包含探索引擎逻辑、客户端界面、NPC 战斗处理器。

---

## 架构设计

### 涉及文件

| 文件 | 变更类型 | 说明 |
|------|---------|------|
| `src/common/types.rs` | 修改 | 新增星域探索相关结构体和枚举（约 15 个类型） |
| `src/common/mod.rs` | 不变 | 已通过 `pub use types::*` 导出 |
| `src/server/star_region_db.rs` | 新增 | 星域数据库加载、星域缓存结构体、查询接口 |
| `src/server/exploration_db.rs` | 新增 | 探索进度/玩家资源/事件链记忆/已触发剧情的 CRUD 操作 |
| `src/server/db.rs` | 修改 | 初始化表中新增四张用户侧表的建表语句和迁移逻辑 |
| `src/server/mod.rs` | 修改 | 新增 `pub mod star_region_db; pub mod exploration_db;` |
| `src/server/core.rs` | 修改 | 启动时初始化星域缓存（`Arc<RwLock<星域缓存>>`） |

### 架构图

```mermaid
graph TD
    subgraph 服务端启动
        A[core.rs] -->|打开只读| B[data/星域.db]
        A -->|打开读写| C[data/用户.db]
        B -->|一次性加载| D["Arc&lt;RwLock&lt;星域缓存&gt;&gt;"]
        C -->|CREATE TABLE IF NOT EXISTS| E[探索进度/玩家资源/事件链记忆/已触发剧情]
    end

    subgraph 运行时查询
        F[探索引擎 6.2] -->|只读| D
        F -->|读写| G[exploration_db.rs]
        G --> C
    end

    subgraph 数据分发
        H[客户端] -->|预打包| I[大陆格子坐标+地形]
        F -->|下发| J[动态事件/探索进度]
    end
```

### 与现有架构的一致性

- **缓存模式**：`Arc<RwLock<星域缓存>>` 与现有 `Arc<RwLock<生灵数据缓存>>` 完全一致
- **数据库模式**：星域数据库以只读模式打开（`SQLITE_OPEN_READ_ONLY`），与 `生灵数据缓存::加载` 一致
- **连接池**：用户侧表操作复用现有 `数据库` 结构体的 r2d2 连接池
- **序列化**：数据库 TEXT 字段使用 TOML 格式，与现有技巧列表、损伤值表的存储方式一致
- **错误处理**：使用现有 `错误类型::数据库错误`，TOML 解析失败记录 `warn!` 日志并跳过

---

## 组件与接口

### 星域缓存（`star_region_db.rs`）

```rust
pub struct 星域缓存 {
    pub 星域表: HashMap<u32, 星域>,
    pub 星球表: HashMap<u32, 星球>,
    pub 大陆表: HashMap<u32, 大陆>,
    pub 格子表: HashMap<u32, Vec<格子>>,           // 键=大陆id，值=该大陆所有格子
    pub 格子索引: HashMap<(u32, i32, i32), 格子>,  // 键=(大陆id, x, y)
    pub 事件表: HashMap<u32, 事件>,
    pub 事件链表: HashMap<u32, 事件链>,
    pub 事件链节点表: HashMap<u32, Vec<事件链节点>>, // 键=事件链id
    pub 剧情节点表: HashMap<u32, Vec<剧情节点>>,    // 键=大陆id（或星球id）
    pub 地形能源消耗表: HashMap<地形类型, f32>,
}
```

#### 公开接口

```rust
impl 星域缓存 {
    /// 从星域数据库一次性加载所有数据到内存
    pub fn 加载(路径: &str) -> 结果<Self>;

    /// 按星域id查询
    pub fn 查询星域(&self, 星域id: u32) -> Option<&星域>;

    /// 按星球id查询
    pub fn 查询星球(&self, 星球id: u32) -> Option<&星球>;

    /// 按大陆id查询
    pub fn 查询大陆(&self, 大陆id: u32) -> Option<&大陆>;

    /// 按大陆id查询所有有效格子列表
    pub fn 查询大陆格子列表(&self, 大陆id: u32) -> Option<&Vec<格子>>;

    /// 按(大陆id, x, y)查询单个格子
    pub fn 查询格子(&self, 大陆id: u32, x: i32, y: i32) -> Option<&格子>;

    /// 按事件id查询
    pub fn 查询事件(&self, 事件id: u32) -> Option<&事件>;

    /// 按大陆id查询该大陆所有剧情节点
    pub fn 查询大陆剧情节点(&self, 大陆id: u32) -> Option<&Vec<剧情节点>>;

    /// 按事件链id查询事件链及其所有节点
    pub fn 查询事件链(&self, 事件链id: u32) -> Option<&事件链>;
    pub fn 查询事件链节点(&self, 事件链id: u32) -> Option<&Vec<事件链节点>>;

    /// 按地形类型查询能源消耗
    pub fn 查询地形能源消耗(&self, 地形: &地形类型) -> Option<f32>;
}
```

### 探索数据库操作（`exploration_db.rs`）

```rust
pub struct 探索数据库;

impl 探索数据库 {
    /// 建表语句（四张表）
    pub fn 建表语句() -> &'static str;

    // ── 探索进度 ──
    pub fn 查询探索进度(连接: &Connection, 用户id: u64, 大陆id: u32) -> 结果<Option<探索进度>>;
    pub fn 查询所有探索进度(连接: &Connection, 用户id: u64) -> 结果<Vec<探索进度>>;
    pub fn 创建探索进度(连接: &Connection, 用户id: u64, 大陆id: u32, 位图大小: usize) -> 结果<()>;
    pub fn 批量更新探索位图(连接: &Connection, 用户id: u64, 大陆id: u32, 新位图: &[u8]) -> 结果<()>;

    // ── 玩家资源 ──
    pub fn 查询能源总量(连接: &Connection, 用户id: u64) -> 结果<u32>;
    pub fn 增加能源(连接: &Connection, 用户id: u64, 数量: u32) -> 结果<()>;
    pub fn 扣减能源(连接: &Connection, 用户id: u64, 数量: u32) -> 结果<()>;

    // ── 事件链记忆 ──
    pub fn 记录事件链选择(连接: &Connection, 用户id: u64, 事件链id: u32, 节点id: u32, 选择结果: &str) -> 结果<()>;
    pub fn 查询事件链记忆(连接: &Connection, 用户id: u64, 事件链id: u32) -> 结果<Vec<事件链记忆条目>>;
    pub fn 查询所有事件链记忆(连接: &Connection, 用户id: u64) -> 结果<Vec<事件链记忆条目>>;

    // ── 已触发剧情 ──
    pub fn 记录已触发剧情(连接: &Connection, 用户id: u64, 节点id: u32) -> 结果<()>;
    pub fn 查询已触发剧情(连接: &Connection, 用户id: u64) -> 结果<Vec<u32>>;
}
```

### 数据库层集成（`db.rs` 修改）

在 `数据库::初始化表` 中追加调用 `探索数据库::建表语句()`，使用 `CREATE TABLE IF NOT EXISTS` 确保幂等。现有表结构不变。

---

## 数据模型

### 星域数据库表结构（`data/星域.db`，只读）

#### 星域表

```sql
CREATE TABLE IF NOT EXISTS 星域 (
    星域id    INTEGER PRIMARY KEY,
    名称      TEXT NOT NULL,
    描述      TEXT
);
```

#### 星球表

```sql
CREATE TABLE IF NOT EXISTS 星球 (
    星球id      INTEGER PRIMARY KEY,
    所属星域id  INTEGER NOT NULL REFERENCES 星域(星域id),
    名称        TEXT NOT NULL,
    描述        TEXT,
    解锁条件    TEXT NOT NULL DEFAULT ''
);
```

解锁条件 TOML 格式：
- 空字符串 → 初始可用
- `前置星球 = [1, 2]` → 需完成指定星球主线

#### 大陆表

```sql
CREATE TABLE IF NOT EXISTS 大陆 (
    大陆id      INTEGER PRIMARY KEY,
    所属星球id  INTEGER NOT NULL REFERENCES 星球(星球id),
    名称        TEXT NOT NULL,
    描述        TEXT,
    宽度        INTEGER NOT NULL,
    高度        INTEGER NOT NULL,
    生态系统预留 TEXT NOT NULL DEFAULT ''
);
```

#### 格子表

```sql
CREATE TABLE IF NOT EXISTS 格子 (
    格子id      INTEGER PRIMARY KEY,
    所属大陆id  INTEGER NOT NULL REFERENCES 大陆(大陆id),
    x坐标       INTEGER NOT NULL,
    y坐标       INTEGER NOT NULL,
    地形类型    TEXT NOT NULL,
    高度        REAL NOT NULL DEFAULT 0,
    初始迷雾    INTEGER NOT NULL DEFAULT 1,
    事件id      INTEGER
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_格子_坐标 ON 格子(所属大陆id, x坐标, y坐标);
```

仅存储有效格子坐标，不使用二维数组。

#### 地形能源消耗表

```sql
CREATE TABLE IF NOT EXISTS 地形能源消耗 (
    地形类型    TEXT PRIMARY KEY,
    能源消耗    REAL NOT NULL
);
```

#### 事件表

```sql
CREATE TABLE IF NOT EXISTS 事件 (
    事件id      INTEGER PRIMARY KEY,
    所属大陆id  INTEGER NOT NULL REFERENCES 大陆(大陆id),
    事件类型    TEXT NOT NULL,
    事件数据    TEXT NOT NULL,
    所属事件链id INTEGER
);
```

事件数据 TOML 格式示例（遭遇战）：
```toml
类型 = "遭遇战"
生灵模板编号 = 42
成长度范围 = [10, 30]
```

#### 事件链表

```sql
CREATE TABLE IF NOT EXISTS 事件链 (
    事件链id    INTEGER PRIMARY KEY,
    所属大陆id  INTEGER NOT NULL REFERENCES 大陆(大陆id),
    名称        TEXT NOT NULL,
    描述        TEXT
);
```

#### 事件链节点表

```sql
CREATE TABLE IF NOT EXISTS 事件链节点 (
    节点id          INTEGER PRIMARY KEY,
    所属事件链id    INTEGER NOT NULL REFERENCES 事件链(事件链id),
    关联事件id      INTEGER NOT NULL REFERENCES 事件(事件id),
    前置节点id列表  TEXT NOT NULL DEFAULT '',
    前置选择条件    TEXT NOT NULL DEFAULT ''
);
```

前置节点id列表 TOML 格式：`ids = [1, 2, 3]`
前置选择条件 TOML 格式：
```toml
条件类型 = "选择匹配"
节点id = 1
期望选择 = "A"
```

#### 剧情节点表

```sql
CREATE TABLE IF NOT EXISTS 剧情节点 (
    节点id          INTEGER PRIMARY KEY,
    所属星球id      INTEGER NOT NULL REFERENCES 星球(星球id),
    所属大陆id      INTEGER,
    节点名称        TEXT NOT NULL,
    触发条件        TEXT NOT NULL,
    对话序列        TEXT NOT NULL,
    后续效果        TEXT NOT NULL,
    前置节点id列表  TEXT NOT NULL DEFAULT '',
    是否主线        INTEGER NOT NULL DEFAULT 0
);
```

触发条件 TOML 格式：
```toml
类型 = "踩到指定格子"
格子id = 42
```

对话序列 TOML 格式：
```toml
[[对话]]
说话者 = "博士"
文本 = "欢迎来到这个星球。"

[[对话]]
说话者 = "玩家"
文本 = "这里是什么地方？"
```

后续效果 TOML 格式：
```toml
[[效果]]
类型 = "解锁新星球"
星球id = 3

[[效果]]
类型 = "给予蛋"
模板编号 = 42
```

### 用户数据库新增表（`data/用户.db`）

#### 探索进度表

```sql
CREATE TABLE IF NOT EXISTS 探索进度 (
    用户id          INTEGER NOT NULL,
    大陆id          INTEGER NOT NULL,
    已探索位图      BLOB NOT NULL,
    最后探索时间    INTEGER NOT NULL,
    PRIMARY KEY (用户id, 大陆id)
);
```

位图编码：每个格子占 1 bit，按格子id排序。位图大小 = ceil(大陆格子总数 / 8) 字节。

#### 玩家资源表

```sql
CREATE TABLE IF NOT EXISTS 玩家资源 (
    用户id      INTEGER PRIMARY KEY,
    能源总量    INTEGER NOT NULL DEFAULT 0
);
```

#### 事件链记忆表

```sql
CREATE TABLE IF NOT EXISTS 事件链记忆 (
    用户id      INTEGER NOT NULL,
    事件链id    INTEGER NOT NULL,
    节点id      INTEGER NOT NULL,
    选择结果    TEXT NOT NULL,
    触发时间    INTEGER NOT NULL,
    PRIMARY KEY (用户id, 事件链id, 节点id)
);
```

#### 已触发剧情表

```sql
CREATE TABLE IF NOT EXISTS 已触发剧情 (
    用户id      INTEGER NOT NULL,
    节点id      INTEGER NOT NULL,
    触发时间    INTEGER NOT NULL,
    PRIMARY KEY (用户id, 节点id)
);
```

### Rust 类型定义（`src/common/types.rs`）


#### 星域层级结构体

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 星域 {
    pub 星域id: u32,
    pub 名称: String,
    pub 描述: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 星球 {
    pub 星球id: u32,
    pub 所属星域id: u32,
    pub 名称: String,
    pub 描述: Option<String>,
    pub 解锁条件: 星球解锁条件,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 星球解锁条件 {
    pub 前置星球: Vec<u32>,  // 空列表表示初始可用
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 大陆 {
    pub 大陆id: u32,
    pub 所属星球id: u32,
    pub 名称: String,
    pub 描述: Option<String>,
    pub 宽度: u32,
    pub 高度: u32,
    pub 生态系统预留: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 格子 {
    pub 格子id: u32,
    pub 所属大陆id: u32,
    pub x坐标: i32,
    pub y坐标: i32,
    pub 地形类型: 地形类型,
    pub 高度: f32,
    pub 初始迷雾: bool,
    pub 事件id: Option<u32>,
}
```

#### 地形类型枚举

```rust
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum 地形类型 {
    平原,
    山地,
    水域,
    森林,
    沙漠,
    岩浆,
    海洋,
}

impl 地形类型 {
    pub fn from_str(s: &str) -> Result<Self, ()> {
        match s {
            "平原" => Ok(地形类型::平原),
            "山地" => Ok(地形类型::山地),
            "水域" => Ok(地形类型::水域),
            "森林" => Ok(地形类型::森林),
            "沙漠" => Ok(地形类型::沙漠),
            "岩浆" => Ok(地形类型::岩浆),
            "海洋" => Ok(地形类型::海洋),
            _ => Err(()),
        }
    }
}
```

#### 事件相关类型

```rust
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum 事件类型 {
    遭遇战,
    拾取,
    剧情节点,
    补给站,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 事件 {
    pub 事件id: u32,
    pub 所属大陆id: u32,
    pub 事件类型: 事件类型,
    pub 事件数据: toml::Value,  // TOML 解析后的动态数据
    pub 所属事件链id: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 事件链 {
    pub 事件链id: u32,
    pub 所属大陆id: u32,
    pub 名称: String,
    pub 描述: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 事件链节点 {
    pub 节点id: u32,
    pub 所属事件链id: u32,
    pub 关联事件id: u32,
    pub 前置节点id列表: Vec<u32>,
    pub 前置选择条件: toml::Value,  // TOML 解析后的条件数据
}
```

#### 剧情节点相关类型

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum 触发条件 {
    踩到指定格子(u32),
    满足事件链条件(String),
    累计探索格子数(u32),
    持有特定生灵(u32),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum 后续效果 {
    解锁新星球(u32),
    给予蛋(u32),
    推进主线标记,
    解锁大陆区域(u32),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 对话条目 {
    pub 说话者: String,
    pub 文本: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 剧情节点 {
    pub 节点id: u32,
    pub 所属星球id: u32,
    pub 所属大陆id: Option<u32>,
    pub 节点名称: String,
    pub 触发条件: 触发条件,
    pub 对话序列: Vec<对话条目>,
    pub 后续效果: Vec<后续效果>,
    pub 前置节点id列表: Vec<u32>,
    pub 是否主线: bool,
}
```

#### 玩家探索相关类型

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 探索进度 {
    pub 用户id: u64,
    pub 大陆id: u32,
    pub 已探索位图: Vec<u8>,
    pub 最后探索时间: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 玩家资源 {
    pub 用户id: u64,
    pub 能源总量: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 事件链记忆条目 {
    pub 用户id: u64,
    pub 事件链id: u32,
    pub 节点id: u32,
    pub 选择结果: String,
    pub 触发时间: i64,
}
```

---

## 正确性属性

*属性（Property）是在系统所有合法执行中都应成立的特征或行为——本质上是对系统应做什么的形式化陈述。属性是人类可读规格说明与机器可验证正确性保证之间的桥梁。*

### 属性 1：地形类型枚举字符串转换完备性

*对于所有*合法地形类型字符串（"平原"、"山地"、"水域"、"森林"、"沙漠"、"岩浆"、"海洋"），`地形类型::from_str` 必须返回 `Ok`；*对于任意*其他字符串，必须返回 `Err`。

**验证需求：2.5, 3.1, 3.2**

### 属性 2：事件类型枚举字符串转换完备性

*对于所有*合法事件类型字符串（"遭遇战"、"拾取"、"剧情节点"、"补给站"），字符串转事件类型函数必须返回 `Some`；*对于任意*其他字符串，必须返回 `None`。

**验证需求：4.2**

### 属性 3：星球解锁条件 TOML round-trip

*对于任意*合法的 `星球解锁条件` 对象（前置星球列表为任意长度的 u32 列表），序列化为 TOML 字符串后再反序列化，应产生等价的对象。空前置列表序列化为空字符串，反序列化回空列表。

**验证需求：1.3, 1.4, 1.5, 12.1, 12.7**

### 属性 4：剧情节点数据 TOML round-trip

*对于任意*合法的剧情节点数据（包含触发条件、对话序列、后续效果、前置节点id列表），序列化为 TOML 格式后再反序列化，应产生等价的数据对象。

**验证需求：6.6, 6.7, 12.3, 12.4, 12.5, 12.9**

### 属性 5：事件链节点数据 TOML round-trip

*对于任意*合法的事件链节点数据（包含前置节点id列表和前置选择条件），序列化为 TOML 格式后再反序列化，应产生等价的数据对象。

**验证需求：5.5, 5.6, 12.6, 12.10**


### 属性 6：非法 TOML 输入不导致 panic

*对于任意*字符串（包括空字符串、随机字节、格式错误的 TOML），星域缓存的 TOML 解析逻辑不应 panic，应返回默认值或跳过该记录。

**验证需求：4.4, 12.11**

### 属性 7：缓存查询一致性

*对于任意*已加载到星域缓存中的数据集，按 id 查询应返回 `Some` 且内容与原始数据一致；按未加载的 id 查询应返回 `None`。

**验证需求：7.2, 7.3, 7.4, 7.5, 7.6, 7.7, 7.8, 7.9**

### 属性 8：探索位图 round-trip

*对于任意*大陆格子数量（256~4096）和任意已探索格子索引子集，创建探索进度后设置对应 bit，写入数据库再读回，已探索格子集合应与写入时一致。

**验证需求：8.2, 8.3, 8.4, 8.5, 8.6, 8.7**

### 属性 9：能源增减守恒

*对于任意*初始能源量和一系列合法的增加/扣减操作序列，最终能源总量应等于初始量加上所有增加量减去所有扣减量。

**验证需求：9.2, 9.3, 9.5**

### 属性 10：能源超额扣减拒绝

*对于任意*当前能源总量 N 和扣减量 M（M > N），扣减操作应返回错误，且操作后能源总量仍为 N。

**验证需求：9.4**


### 属性 11：事件链记忆 round-trip

*对于任意*用户id、事件链id、节点id 和选择结果字符串，记录到事件链记忆表后查询回来，所有字段应与写入时一致。

**验证需求：10.2, 10.3, 10.4**

### 属性 12：已触发剧情 round-trip

*对于任意*用户id 和节点id 集合，记录到已触发剧情表后查询回来，节点id 集合应与写入时一致。

**验证需求：11.2, 11.3**

### 属性 13：建表幂等性

*对于任意*次数的重复调用建表语句（`CREATE TABLE IF NOT EXISTS`），不应产生错误，且表结构保持不变。

**验证需求：14.2**

---

## 错误处理

| 场景 | 处理方式 |
|------|---------|
| `data/星域.db` 文件不存在 | 星域缓存初始化为空，记录 `warn!` 日志，服务端正常启动 |
| `data/星域.db` 为空数据库 | 同上 |
| 星球解锁条件 TOML 解析失败 | 记录 `warn!` 日志，跳过该星球记录 |
| 事件数据 TOML 解析失败 | 记录 `warn!` 日志，跳过该事件记录 |
| 剧情节点 TOML 字段解析失败 | 记录 `warn!` 日志，跳过该剧情节点 |
| 未知地形类型字符串 | 记录 `warn!` 日志，跳过该格子记录 |
| 未知事件类型字符串 | 记录 `warn!` 日志，跳过该事件记录 |
| 能源扣减超额 | 返回 `错误类型::数据库错误`，不执行扣减 |
| 探索位图写入失败 | 返回 `错误类型::数据库错误` |
| 用户侧表建表失败 | 返回 `错误类型::数据库错误`，阻止服务端启动 |

---


## 测试策略

### 测试框架

- **属性测试**：`proptest`（已在项目中使用），每个属性测试最少 100 次迭代
- **单元测试**：标准 `#[test]`，用于具体示例和边界情况
- 测试代码放在对应源文件的 `#[cfg(test)] mod tests` 中，与项目现有风格一致

### 双重测试方法

**属性测试**（验证通用属性）：
- 每个正确性属性对应一个 `proptest!` 测试
- 每个测试以注释标注对应的设计属性编号
- 标注格式：`// Feature: star-region-story-data, Property {N}: {标题}`
- 最少 100 次迭代（proptest 默认 256 次，满足要求）

**单元测试**（验证具体示例和边界情况）：
- 星域数据库不存在时缓存为空
- 空字符串解锁条件解析为初始可用
- 格子坐标唯一索引约束
- 建表语句幂等执行
- 能源扣减边界值（恰好等于余额、余额为零）

### 属性测试与正确性属性的映射

| 属性编号 | 测试位置 | 测试内容 |
|---------|---------|---------|
| 1 | `types.rs` | 地形类型枚举 from_str 完备性 |
| 2 | `types.rs` | 事件类型枚举字符串转换完备性 |
| 3 | `types.rs` | 星球解锁条件 TOML round-trip |
| 4 | `types.rs` | 剧情节点数据 TOML round-trip |
| 5 | `types.rs` | 事件链节点数据 TOML round-trip |
| 6 | `star_region_db.rs` | 非法 TOML 输入不 panic |
| 7 | `star_region_db.rs` | 缓存查询一致性 |
| 8 | `exploration_db.rs` | 探索位图 round-trip |
| 9 | `exploration_db.rs` | 能源增减守恒 |
| 10 | `exploration_db.rs` | 能源超额扣减拒绝 |
| 11 | `exploration_db.rs` | 事件链记忆 round-trip |
| 12 | `exploration_db.rs` | 已触发剧情 round-trip |
| 13 | `exploration_db.rs` | 建表幂等性 |
