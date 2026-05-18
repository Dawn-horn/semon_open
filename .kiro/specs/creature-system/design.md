# 技术设计文档：生灵系统（creature-system）

## 概述

生灵系统是 Semon 游戏的核心玩法模块，在现有用户认证、网络通信框架之上，新增属相克制数据解析、生灵静态数据加载、玩家生灵实例持久化、服务端业务逻辑处理以及客户端展示功能。本系统为后续战斗系统提供完整的数据基础。

### 设计目标

- 静态数据（生灵模板、技巧）启动时一次性加载到内存，请求路径零 DB 查询
- 动态写操作通过 `spawn_blocking` 包装，不阻塞 Tokio 异步线程
- 单用户同时最多 1 个生灵操作请求（DashMap + Semaphore）
- 数据库熔断器：30 秒内连续失败 5 次进入快速失败，60 秒后自动恢复

---

## 架构

### 组件图

```
┌─────────────────────────────────────────────────────────────────┐
│                         客户端                                   │
│  ┌──────────────┐    ┌──────────────────────────────────────┐   │
│  │  gui.rs      │◄──►│  network_task.rs                     │   │
│  │  (新增生灵页) │    │  (新增 GUI指令/网络事件 变体)         │   │
│  └──────────────┘    └──────────────────────────────────────┘   │
└─────────────────────────────────────────────────────────────────┘
                              │ TCP (bincode 帧协议)
                              ▼
┌─────────────────────────────────────────────────────────────────┐
│                         服务端                                   │
│  ┌──────────────┐    ┌──────────────────────────────────────┐   │
│  │  core.rs     │───►│  creature_core.rs                    │   │
│  │  (消息路由)  │    │  (业务逻辑、熔断器、单用户限流)       │   │
│  └──────────────┘    └──────────────────────────────────────┘   │
│                              │                                   │
│                    ┌─────────┴──────────┐                       │
│                    ▼                    ▼                        │
│  ┌──────────────────────┐  ┌────────────────────────────────┐   │
│  │  creature_db.rs      │  │  Arc<RwLock<生灵数据缓存>>      │   │
│  │  (用户.db CRUD)      │  │  (生灵模板 + 技巧 内存缓存)    │   │
│  └──────────────────────┘  └────────────────────────────────┘   │
│           │                              │                       │
│           ▼                              ▼                       │
│  data/用户.db (读写)          data/生灵.db (只读)                │
└─────────────────────────────────────────────────────────────────┘
                              │
                    ┌─────────┴──────────┐
                    ▼                    ▼
         src/common/creature.rs    src/common/types.rs
         (属相解析器、克制矩阵)    (新增枚举和结构体)
```

### 数据流：捕获生灵请求

```
客户端 GUI
  │ GUI指令::捕获生灵
  ▼
network_task.rs
  │ 消息类型::捕获生灵请求
  ▼ (TCP)
core.rs::处理客户端消息
  │
  ▼
creature_core.rs::处理捕获请求(用户id)
  ├─ 检查熔断器状态 → 快速失败?
  ├─ 获取/创建用户 Semaphore → try_acquire → 失败返回"操作进行中"
  ├─ 从 Arc<RwLock<生灵数据缓存>>.read() 随机选模板
  └─ spawn_blocking { creature_db::插入生灵(用户id, 模板编号) }
       ├─ 成功 → 更新熔断器(成功) → 返回 捕获生灵响应(成功, 生灵实例)
       └─ 失败 → 更新熔断器(失败) → 返回 捕获生灵响应(失败, 错误消息)
  ▼ (TCP)
network_task.rs
  │ 网络事件::捕获成功(生灵实例) 或 网络事件::捕获失败(原因)
  ▼
gui.rs::轮询网络消息 → 刷新生灵列表页
```

---

## 组件与接口

### 新增文件

#### `src/common/creature.rs`

属相解析器与克制矩阵，服务端/客户端共用。

```rust
/// 12 种属相的顺序索引（与 config/属相.txt 列顺序一致）
pub const 属相顺序: [属相; 12] = [
    属相::水, 属相::木, 属相::火, 属相::土, 属相::金, 属相::气,
    属相::雷, 属相::冰, 属相::蛊, 属相::岩, 属相::毒, 属相::斗,
];

pub struct 克制矩阵 {
    数据: [[f32; 12]; 12],  // [攻击方索引][防御方索引]
}

impl 克制矩阵 {
    /// 从文件路径解析克制矩阵
    pub fn 从文件解析(路径: &str) -> 结果<Self>;

    /// 从字符串内容解析克制矩阵（便于测试）
    pub fn 从字符串解析(内容: &str) -> 结果<Self>;

    /// 查询克制倍率
    pub fn 查询克制倍率(&self, 攻击: 属相, 防御: 属相) -> f32;

    /// 序列化回与 config/属相.txt 相同格式的字符串（用于 round-trip 测试）
    pub fn 序列化为字符串(&self) -> String;
}

/// 将属相枚举转换为矩阵索引
fn 属相转索引(属相: 属相) -> usize;
```

**解析逻辑**：`config/属相.txt` 第一行为制表符分隔的列标题（属相名），后续每行首列为行标题（攻击方属相名），其余 12 列为 f32 倍率值。解析时按行列标题确定矩阵位置，不依赖固定行列顺序。


#### `src/server/creature_db.rs`

生灵静态数据加载器 + 用户生灵实例 DB 操作。

```rust
/// 内存缓存：启动时从 data/生灵.db 加载
pub struct 生灵数据缓存 {
    pub 模板表: HashMap<u32, 生灵模板>,
    pub 技巧表: HashMap<u32, 技巧>,
}

impl 生灵数据缓存 {
    /// 以只读模式打开 data/生灵.db，加载全部模板和技巧到内存
    pub fn 加载(路径: &str) -> 结果<Self>;

    pub fn 查询生灵模板(&self, 编号: u32) -> Option<&生灵模板>;
    pub fn 查询技巧(&self, id: u32) -> Option<&技巧>;

    /// 随机选取一个模板编号（用于捕获逻辑）
    pub fn 随机模板编号(&self) -> Option<u32>;
}

/// 用户生灵实例的数据库操作（操作 data/用户.db）
pub struct 生灵实例数据库;

impl 生灵实例数据库 {
    /// 建表（在 db.rs 的 初始化表 中调用）
    pub fn 建表语句() -> &'static str;

    pub fn 插入生灵(连接: &Connection, 用户id: u64, 模板编号: u32) -> 结果<生灵实例>;
    pub fn 查询用户生灵列表(连接: &Connection, 用户id: u64) -> 结果<Vec<生灵实例>>;
    pub fn 查询生灵详情(连接: &Connection, 实例id: u64, 用户id: u64) -> 结果<Option<生灵实例>>;
    pub fn 更新生灵成长(连接: &Connection, 实例id: u64, 成长阶段: &成长阶段, 成长度: u32) -> 结果<()>;
}

/// 将数据库行解析为生灵实例（含 JSON 反序列化 已学技巧 字段）
fn 行转生灵实例(行: &Row) -> rusqlite::Result<生灵实例>;
```

#### `src/server/creature_core.rs`

生灵业务逻辑处理器，含熔断器和单用户限流。

```rust
/// 熔断器状态枚举
#[derive(Debug, Clone, PartialEq)]
pub enum 熔断状态枚举 {
    正常,
    熔断,
}

/// 熔断器内部状态
pub struct 熔断状态 {
    pub 连续失败次数: u32,
    pub 最后失败时间: Option<Instant>,
    pub 状态: 熔断状态枚举,
}

/// 生灵业务逻辑处理器
pub struct 生灵处理器 {
    数据缓存: Arc<RwLock<生灵数据缓存>>,
    数据库: Arc<Mutex<数据库>>,
    用户限流表: Arc<DashMap<u64, Arc<Semaphore>>>,
    熔断器: Arc<Mutex<熔断状态>>,
}

impl 生灵处理器 {
    pub fn 新建(
        数据缓存: Arc<RwLock<生灵数据缓存>>,
        数据库: Arc<Mutex<数据库>>,
    ) -> Self;

    /// 处理捕获生灵请求
    pub async fn 处理捕获请求(&self, 用户id: u64) -> 捕获生灵响应;

    /// 处理生灵列表请求
    pub async fn 处理列表请求(&self, 用户id: u64) -> 生灵列表响应;

    /// 处理生灵详情请求
    pub async fn 处理详情请求(&self, 实例id: u64, 用户id: u64) -> 生灵详情响应;

    /// 处理成长晋升逻辑（内部调用）
    fn 计算成长晋升(当前阶段: &成长阶段, 当前成长度: u32, 增量: u32)
        -> 结果<(成长阶段, u32)>;

    /// 获取或创建用户的 Semaphore(1)
    fn 获取用户信号量(&self, 用户id: u64) -> Arc<Semaphore>;

    /// 检查熔断器，返回是否允许操作
    async fn 检查熔断器(&self) -> bool;

    /// 记录数据库操作结果到熔断器
    async fn 更新熔断器(&self, 成功: bool);
}
```

**熔断器逻辑**：
- 正常状态：连续失败次数 < 5，允许操作
- 熔断状态：连续失败次数 >= 5，且距最后失败时间 < 60 秒，拒绝操作
- 恢复：距最后失败时间 >= 60 秒，重置为正常状态

**成长晋升阈值**（设计决策）：

| 当前阶段 | 晋升阈值 | 晋升后阶段 |
|---------|---------|-----------|
| 婴      | 100     | 幼        |
| 幼      | 200     | 青        |
| 青      | 300     | 熟        |
| 熟      | —       | 巅（局外不可达）|


### 修改文件

#### `src/common/types.rs` — 新增枚举和结构体

```rust
// ── 属相 ──────────────────────────────────────────────────────────
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum 属相 {
    水, 木, 火, 土, 金, 气, 雷, 冰, 蛊, 岩, 毒, 斗,
}

// ── 成长阶段 ──────────────────────────────────────────────────────
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum 成长阶段 {
    婴, 幼, 青, 熟, 巅,
}

// ── 技巧类型 ──────────────────────────────────────────────────────
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum 技巧类型 {
    攻法物理,
    攻法能量,
    妙窍,
}

// ── 精准度 ────────────────────────────────────────────────────────
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum 精准度 {
    数值(u32),
    必中,  // 对应 DB 中的 '*'
}

// ── 损伤程度 ──────────────────────────────────────────────────────
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum 损伤程度 {
    轻症,
    重症,
}

// ── 损伤状态 ──────────────────────────────────────────────────────
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum 损伤状态 {
    渗蚀(损伤程度),  // 触发属相：毒、蛊
    眠靡(损伤程度),  // 触发属相：气、木
    霜凝(损伤程度),  // 触发属相：冰、水
    烬焰(损伤程度),  // 触发属相：火、斗
    痹滞(损伤程度),  // 触发属相：雷、金
}

/// 损伤值阈值常量
pub const 轻症阈值: u32 = 60;
pub const 重症阈值: u32 = 120;

// ── 技巧解锁条目 ──────────────────────────────────────────────────
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 技巧解锁条目 {
    pub 技巧id: u32,
    pub 解锁成长度: u32,
}

// ── 技巧 ──────────────────────────────────────────────────────────
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 技巧 {
    pub id: u32,
    pub 名称: String,
    pub 类型: 技巧类型,
    pub 攻击性: u32,
    pub 精准度: 精准度,
    pub 怒气消耗: u32,
    pub 作用: Option<serde_json::Value>,  // 战斗系统扩展点
}

// ── 生灵模板 ──────────────────────────────────────────────────────
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 生灵模板 {
    pub 编号: u32,
    pub 形态: String,
    pub 名称: String,
    pub 属相: 属相,
    pub 成长阶段: 成长阶段,
    pub 成长度: u32,
    pub 群类_物理: u32,
    pub 群类_能量: u32,
    pub 群类_物甲: u32,
    pub 群类_能抗: u32,
    pub 群类_敏捷: u32,
    pub 群类_生存: u32,
    pub 技巧列表: Vec<技巧解锁条目>,
}

// ── 生灵实例 ──────────────────────────────────────────────────────
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 生灵实例 {
    pub 实例id: u64,
    pub 模板编号: u32,
    pub 昵称: Option<String>,
    pub 成长阶段: 成长阶段,
    pub 成长度: u32,
    pub 已学技巧: Vec<u32>,          // 技巧 id 列表
    pub 当前损伤状态: Vec<损伤状态>,
}

// ── 消息类型新增变体 ──────────────────────────────────────────────
// 在现有 消息类型 枚举中追加：
//   捕获生灵请求,
//   捕获生灵响应(捕获生灵响应),
//   生灵列表请求,
//   生灵列表响应(生灵列表响应),
//   生灵详情请求(u64),
//   生灵详情响应(生灵详情响应),

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 捕获生灵响应 {
    pub 成功: bool,
    pub 消息: String,
    pub 生灵实例: Option<生灵实例>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 生灵列表响应 {
    pub 生灵列表: Vec<生灵实例>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 生灵详情响应 {
    pub 成功: bool,
    pub 消息: String,
    pub 生灵实例: Option<生灵实例>,
}
```

#### `src/server/db.rs` — 新增生灵表

在 `建表语句` 常量中追加：

```sql
CREATE TABLE IF NOT EXISTS 生灵 (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    用户id      INTEGER NOT NULL REFERENCES 用户(id),
    模板编号    INTEGER NOT NULL,
    昵称        TEXT,
    成长阶段    TEXT NOT NULL DEFAULT '婴',
    成长度      INTEGER NOT NULL DEFAULT 0,
    已学技巧    TEXT NOT NULL DEFAULT '[]'
);
```

在 `数据库` impl 中新增委托方法，调用 `生灵实例数据库` 的静态方法。

#### `src/server/core.rs` — 集成生灵处理器

- 在 `服务器核心` 结构体中新增 `生灵处理器: Arc<生灵处理器>` 字段
- 在 `处理客户端消息` 的 match 分支中新增：
  - `消息类型::捕获生灵请求` → 调用 `生灵处理器.处理捕获请求(用户id)`
  - `消息类型::生灵列表请求` → 调用 `生灵处理器.处理列表请求(用户id)`
  - `消息类型::生灵详情请求(实例id)` → 调用 `生灵处理器.处理详情请求(实例id, 用户id)`
- 在 `启动` 方法中初始化 `生灵数据缓存` 并构建 `生灵处理器`

#### `src/client/network_task.rs` — 新增通道变体

```rust
// GUI指令 新增：
pub enum GUI指令 {
    // ... 现有变体 ...
    捕获生灵,
    请求生灵列表,
    请求生灵详情(u64),
}

// 网络事件 新增：
pub enum 网络事件 {
    // ... 现有变体 ...
    生灵列表已更新(Vec<生灵实例>),
    生灵详情已更新(生灵实例),
    捕获成功(生灵实例),
    捕获失败(String),
}
```

在 `已连接循环` 的 `处理服务器消息` 函数中新增对应消息类型的处理分支。

#### `src/client/gui.rs` — 新增生灵页面

```rust
// 页面类型 新增：
enum 页面类型 {
    // ... 现有变体 ...
    生灵列表,
    生灵详情(u64),
}

// 客户端应用 新增字段：
pub struct 客户端应用 {
    // ... 现有字段 ...
    生灵列表: Vec<生灵实例>,
    当前生灵详情: Option<生灵实例>,
    生灵操作等待中: bool,
    生灵错误消息: Option<String>,
}
```

新增渲染方法：
- `渲染生灵列表页(&mut self, ui: &mut egui::Ui)` — 展示持有生灵列表，含捕获按钮
- `渲染生灵详情页(&mut self, ui: &mut egui::Ui, 实例id: u64)` — 展示单只生灵详情

在导航菜单中新增"生灵"入口，在 `轮询网络消息` 中处理新增网络事件变体。


---

## 数据模型

### `data/生灵.db` Schema（只读静态数据）

```sql
CREATE TABLE 生灵模板 (
    编号        INTEGER PRIMARY KEY,
    形态        TEXT NOT NULL,
    名称        TEXT NOT NULL,
    属相        TEXT NOT NULL,
    成长阶段    TEXT NOT NULL,
    成长度      INTEGER NOT NULL DEFAULT 0,
    群类_物理   INTEGER NOT NULL,
    群类_能量   INTEGER NOT NULL,
    群类_物甲   INTEGER NOT NULL,
    群类_能抗   INTEGER NOT NULL,
    群类_敏捷   INTEGER NOT NULL,
    群类_生存   INTEGER NOT NULL,
    技巧列表    TEXT NOT NULL DEFAULT '[]'  -- JSON: [{技巧id, 解锁成长度}]
);

CREATE TABLE 技巧 (
    id          INTEGER PRIMARY KEY,
    名称        TEXT NOT NULL,
    类型        TEXT NOT NULL,  -- '攻法物理'|'攻法能量'|'妙窍'
    攻击性      INTEGER NOT NULL DEFAULT 0,
    精准度      TEXT NOT NULL,  -- 数字字符串或 '*'
    怒气消耗    INTEGER NOT NULL DEFAULT 0,
    作用        TEXT            -- JSON 或 NULL
);
```

### `data/用户.db` 新增表

```sql
CREATE TABLE IF NOT EXISTS 生灵 (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    用户id      INTEGER NOT NULL REFERENCES 用户(id),
    模板编号    INTEGER NOT NULL,
    昵称        TEXT,
    成长阶段    TEXT NOT NULL DEFAULT '婴',
    成长度      INTEGER NOT NULL DEFAULT 0,
    已学技巧    TEXT NOT NULL DEFAULT '[]'
);
```

### 并发数据结构

```
Arc<RwLock<生灵数据缓存>>
  ├── HashMap<u32, 生灵模板>   (启动时加载，运行时只读)
  └── HashMap<u32, 技巧>       (启动时加载，运行时只读)

Arc<Mutex<数据库>>             (用户.db 写操作，通过 spawn_blocking 调用)

Arc<DashMap<u64, Arc<Semaphore(1)>>>  (每用户一个，单用户限流)

Arc<Mutex<熔断状态>>
  ├── 连续失败次数: u32
  ├── 最后失败时间: Option<Instant>
  └── 状态: 熔断状态枚举 { 正常 | 熔断 }
```

### 损伤状态规则

| 损伤状态 | 触发属相 | 轻症效果 | 重症效果 |
|---------|---------|---------|---------|
| 渗蚀    | 毒、蛊  | 中毒：每回合 HP -1/8 | 剧毒：每回合 HP -1/4 |
| 眠靡    | 气、木  | 困顿：1/4 概率无法行动，受伤 +1/5 | 睡眠：无法行动 |
| 霜凝    | 冰、水  | 冻伤：每回合 HP -1/16，造成物理伤害减半 | 冰冻：无法行动，物甲 -1/5 |
| 烬焰    | 火、斗  | 烧伤：每回合 HP -1/16，造成能量伤害减半 | 焚烬：无法行动，能抗 -1/5 |
| 痹滞    | 雷、金  | 麻痹：1/4 概率无法行动，敏捷 -1/5 | 瘫痪：无法行动，无法切换生灵 |

损伤值阈值：轻症 = 60，重症 = 120。

---

## 正确性属性

*属性是在系统所有合法执行中都应成立的特征或行为——本质上是对系统应做什么的形式化陈述。属性是人类可读规范与机器可验证正确性保证之间的桥梁。*

### 属性 1：克制矩阵 round-trip

*对任意* 合法的 12×12 克制矩阵内容字符串，解析后再序列化为相同格式，再次解析所得矩阵中每个元素应与原矩阵完全一致。

**验证需求：1.7**

### 属性 2：克制矩阵值域不变量

*对任意* 合法的 `config/属相.txt` 内容，解析后矩阵中每个元素都应属于 {0.0, 0.5, 1.0, 2.0}。

**验证需求：1.2**

### 属性 3：非法格式返回错误

*对任意* 不符合预期格式的字符串（行数不足 12、列数不足 12、含非法浮点值），解析器应返回 `Err` 而不是 panic。

**验证需求：1.3**

### 属性 4：新增消息类型序列化 round-trip

*对任意* 合法的新增消息变体（`捕获生灵请求`、`捕获生灵响应`、`生灵列表请求`、`生灵列表响应`、`生灵详情请求`、`生灵详情响应`），使用 bincode 序列化后再反序列化，所得结果应与原消息完全一致。

**验证需求：6.6、3.1–3.6**

### 属性 5：生灵实例 CRUD round-trip

*对任意* 合法的用户 id 和模板编号，插入生灵后查询该用户的生灵列表，列表中应包含刚插入的生灵实例，且其模板编号、成长阶段、成长度与插入时一致。

**验证需求：4.2、4.3**

### 属性 6：生灵用户隔离

*对任意* 两个不同用户 A 和 B，用户 A 的生灵实例不应出现在用户 B 的生灵列表中，且用户 B 查询用户 A 的生灵详情应返回 `None`。

**验证需求：4.4、4.7、5.3**

### 属性 7：成长晋升状态转换

*对任意* 处于婴/幼/青阶段的生灵实例，当累加成长度达到当前阶段晋升阈值时，成长阶段应提升一级且成长度重置为 0；未达到阈值时成长阶段不变，成长度正确累加。

**验证需求：5.4、5.5**

### 属性 8：熔断阶段为巅不可晋升

*对任意* 成长阶段为 `熟` 的生灵实例，调用局外成长晋升逻辑应返回错误，不将阶段提升至 `巅`。

**验证需求：5.6、3.7**

### 属性 9：熔断器状态转换

*对任意* 初始为正常状态的熔断器，连续记录 5 次失败后状态应变为熔断；处于熔断状态时，若模拟距最后失败时间超过 60 秒，检查熔断器应返回允许操作（恢复正常）。

**验证需求：9.5、9.6、9.7**

### 属性 10：损伤程度判定

*对任意* 损伤值 v，若 60 ≤ v < 120 则判定为轻症，若 v ≥ 120 则判定为重症，若 v < 60 则无损伤状态。

**验证需求：8.4、8.5**

---

## 错误处理

| 错误场景 | 处理方式 | 返回给客户端 |
|---------|---------|------------|
| `config/属相.txt` 不存在或格式非法 | 服务端启动失败，记录错误日志 | 服务端不启动 |
| `data/生灵.db` 不存在或表结构不符 | 服务端启动失败，记录错误日志 | 服务端不启动 |
| 捕获时模板表为空 | 返回 `捕获生灵响应 { 成功: false, 消息: "暂无可捕获的生灵" }` | 客户端显示错误 |
| 用户未登录发送生灵请求 | 返回 `消息类型::错误("未登录")` | 客户端显示错误 |
| 同一用户并发操作 | 返回 `捕获生灵响应 { 成功: false, 消息: "操作进行中，请稍后重试" }` | 客户端显示错误 |
| 熔断器开启 | 返回 `捕获生灵响应 { 成功: false, 消息: "数据库暂时不可用" }` | 客户端显示错误 |
| `spawn_blocking` 数据库任务失败 | 记录错误日志，更新熔断器计数，返回描述性错误响应 | 客户端显示错误 |
| 查询不属于当前用户的生灵 | 返回 `生灵详情响应 { 成功: false, 消息: "生灵不存在或无权访问" }` | 客户端显示错误 |
| 客户端收到捕获失败响应 | 更新 `生灵错误消息` 字段，UI 显示错误，不崩溃 | — |

`错误类型` 枚举无需新增变体，现有 `数据库错误`、`服务器错误` 已覆盖新增场景。

---

## 测试策略

### 双轨测试方法

单元测试和属性测试互补，共同保证正确性：
- **单元测试**：验证具体示例、边界条件、错误处理
- **属性测试**：验证普遍性规则，覆盖大量随机输入

### 属性测试配置

使用 `proptest` crate（已在 `[dev-dependencies]` 中），每个属性测试最少运行 100 次迭代。测试与被测代码放在同一文件的 `#[cfg(test)]` 模块中。

每个属性测试必须包含注释标注对应的设计属性：

```rust
// Feature: creature-system, Property N: <属性描述>
// 验证需求：X.Y
proptest! {
    #[test]
    fn prop_xxx(...) { ... }
}
```

### 各文件测试规划

#### `src/common/creature.rs`

```rust
#[cfg(test)]
mod tests {
    // 属性 1：克制矩阵 round-trip
    // Feature: creature-system, Property 1: 克制矩阵 round-trip
    proptest! {
        fn prop_克制矩阵_round_trip(内容 in 合法矩阵内容生成器()) {
            let 矩阵1 = 克制矩阵::从字符串解析(&内容).unwrap();
            let 序列化 = 矩阵1.序列化为字符串();
            let 矩阵2 = 克制矩阵::从字符串解析(&序列化).unwrap();
            // 验证 144 个元素全部相等
        }
    }

    // 属性 2：值域不变量
    // Feature: creature-system, Property 2: 克制矩阵值域不变量
    proptest! {
        fn prop_克制矩阵_值域(内容 in 合法矩阵内容生成器()) {
            let 矩阵 = 克制矩阵::从字符串解析(&内容).unwrap();
            // 验证所有元素 ∈ {0.0, 0.5, 1.0, 2.0}
        }
    }

    // 属性 3：非法格式返回错误
    // Feature: creature-system, Property 3: 非法格式返回错误
    proptest! {
        fn prop_非法格式返回错误(内容 in 非法矩阵内容生成器()) {
            assert!(克制矩阵::从字符串解析(&内容).is_err());
        }
    }

    // 示例：144 种组合全覆盖
    #[test]
    fn test_144种组合全覆盖() { ... }
}
```

#### `src/common/types.rs`

```rust
#[cfg(test)]
mod tests {
    // 属性 4：新增消息类型序列化 round-trip
    // Feature: creature-system, Property 4: 新增消息类型序列化 round-trip
    proptest! {
        fn prop_消息类型_round_trip(消息 in 生灵消息生成器()) {
            let 编码 = bincode::serialize(&消息).unwrap();
            let 解码: 消息类型 = bincode::deserialize(&编码).unwrap();
            // 验证相等
        }
    }

    // 属性 10：损伤程度判定
    // Feature: creature-system, Property 10: 损伤程度判定
    proptest! {
        fn prop_损伤程度判定(v in 0u32..=200u32) {
            let 程度 = 计算损伤程度(v);
            if v < 60 { assert_eq!(程度, None); }
            else if v < 120 { assert_eq!(程度, Some(损伤程度::轻症)); }
            else { assert_eq!(程度, Some(损伤程度::重症)); }
        }
    }

    // 示例：损伤状态触发属相正确
    #[test]
    fn test_损伤状态触发属相() { ... }

    // 示例：阈值常量正确
    #[test]
    fn test_阈值常量() {
        assert_eq!(轻症阈值, 60);
        assert_eq!(重症阈值, 120);
    }
}
```

#### `src/server/creature_db.rs`

```rust
#[cfg(test)]
mod tests {
    // 属性 5：生灵实例 CRUD round-trip
    // Feature: creature-system, Property 5: 生灵实例 CRUD round-trip
    proptest! {
        fn prop_生灵实例_round_trip(模板编号 in 1u32..=100u32) {
            let db = 内存数据库().unwrap();
            let 用户id = 插入测试用户(&db);
            let 实例 = 生灵实例数据库::插入生灵(&db.连接, 用户id, 模板编号).unwrap();
            let 列表 = 生灵实例数据库::查询用户生灵列表(&db.连接, 用户id).unwrap();
            assert!(列表.iter().any(|i| i.实例id == 实例.实例id));
        }
    }

    // 属性 6：生灵用户隔离
    // Feature: creature-system, Property 6: 生灵用户隔离
    proptest! {
        fn prop_生灵用户隔离(模板编号 in 1u32..=100u32) {
            // 用户A插入生灵，用户B查询应为空
        }
    }

    // 属性 7：成长晋升状态转换
    // Feature: creature-system, Property 7: 成长晋升状态转换
    proptest! {
        fn prop_成长晋升(增量 in 0u32..=500u32) {
            // 验证晋升逻辑正确
        }
    }

    // 示例：巅阶段不可晋升（属性 8）
    #[test]
    fn test_熟阶段不可晋升至巅() { ... }
}
```

#### `src/server/creature_core.rs`

```rust
#[cfg(test)]
mod tests {
    // 属性 9：熔断器状态转换
    // Feature: creature-system, Property 9: 熔断器状态转换
    proptest! {
        fn prop_熔断器状态转换(失败次数 in 0u32..=10u32) {
            let mut 状态 = 熔断状态 { 连续失败次数: 0, 最后失败时间: None, 状态: 熔断状态枚举::正常 };
            for _ in 0..失败次数 {
                记录失败(&mut 状态);
            }
            if 失败次数 >= 5 {
                assert_eq!(状态.状态, 熔断状态枚举::熔断);
            } else {
                assert_eq!(状态.状态, 熔断状态枚举::正常);
            }
        }
    }

    // 示例：熔断恢复
    #[test]
    fn test_熔断器恢复() { ... }
}
```

### 单元测试重点

- `test_144种组合全覆盖`：枚举所有 144 种属相组合，验证均可查询
- `test_生灵db文件不存在返回错误`：验证错误处理
- `test_捕获时模板表为空返回错误`：验证边界条件
- `test_未登录用户请求返回认证失败`：验证认证检查
- `test_建表语句包含生灵表`：验证 DB schema

---

## 依赖变更

`Cargo.toml` 需新增以下依赖：

```toml
[dependencies]
dashmap = "6"   # 用于 Arc<DashMap<u64, Arc<Semaphore>>> 单用户限流表
rand = "0.8"    # 用于 生灵数据缓存::随机模板编号
```
