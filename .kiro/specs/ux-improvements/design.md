# 设计文档：用户体验完善（ux-improvements）

## 概述

本功能集修复并完善 Semon 游戏的六项用户体验问题：

1. **强制昵称设置**：首次登录时弹窗不可跳过，客户端与服务端双重字符集校验。
2. **真实注册时间**：修复 T-10，`用户信息` 携带 `创建时间` 字段，个人中心正确显示。
3. **断线重连**：服务端保留战斗房间 180 秒，客户端自动重连并恢复战斗界面。
4. **挑战超时清理**：统一后台任务每 10 秒扫描，超过 30 秒的挑战自动取消。
5. **服务端日志完善**：在登录/注册/战斗/断线/数据库错误等关键路径补充结构化日志。
6. **多线程并发优化**：数据库改用 `r2d2` 连接池，连接池改用 `DashMap`，快照初始化用 `rayon` 并行。

---

## 架构

### 整体分层

```
客户端 (egui)
  └── gui.rs          ← 昵称弹窗强制逻辑、注册时间显示、断线重连 UI
  └── network_task.rs ← 断线重连自动重试逻辑

公共层 (common)
  └── types.rs        ← 用户信息 新增 创建时间 字段

服务端 (tokio)
  └── db.rs           ← 数据库改用 r2d2 连接池，Arc<数据库> 无 Mutex
  └── core.rs         ← 活跃连接池改 DashMap，断线时标记 已断线，日志补充
  └── battle_core.rs  ← 活跃连接池改 DashMap，挑战超时清理任务，断线重连处理，rayon 并行快照
```

### 关键变更点

| 模块 | 变更前 | 变更后 |
|------|--------|--------|
| `db.rs` | `Arc<Mutex<数据库>>` 单连接 | `Arc<数据库>` + `r2d2` 连接池 |
| `core.rs` 战斗连接池 | `Arc<Mutex<HashMap<...>>>` | `Arc<DashMap<...>>` |
| `battle_core.rs` 连接池 | `Arc<Mutex<HashMap<...>>>` | `Arc<DashMap<...>>` |
| `battle_core.rs` 挑战清理 | 每挑战单独 `tokio::spawn` | 统一后台扫描任务（10s 间隔） |
| `battle_core.rs` 快照构建 | 串行 `for` 循环 | `rayon::par_iter` 并行 |
| `common/types.rs` | `用户信息 { id, 昵称 }` | `用户信息 { id, 昵称, 创建时间 }` |
| `client/gui.rs` | 昵称弹窗可跳过，注册时间硬编码 | 弹窗强制，注册时间从 `用户信息` 读取 |
| `client/network_task.rs` | 断线直接发 `已断开` 事件 | 断线后自动重连，超时再发 `已断开` |

---

## 组件与接口

### 1. 强制昵称设置

#### 客户端变更（`client/gui.rs`）

- 移除昵称弹窗中的"稍后设置"按钮。
- 在 `update()` 中，当 `显示昵称弹窗 == true` 时，禁止导航菜单响应（不渲染导航按钮或点击无效）。
- 昵称输入校验逻辑（客户端侧）：

```rust
fn 校验昵称(昵称: &str) -> Option<&'static str> {
    let 字符列表: Vec<char> = 昵称.chars().collect();
    let 长度 = 字符列表.len();
    if 长度 == 0 || 长度 > 20 { return None; } // 禁用按钮，不显示错误
    let 合法字符 = |c: char| -> bool {
        c.is_ascii_alphanumeric()
            || ('\u{4E00}'..='\u{9FFF}').contains(&c)
            || c == ' ' || c == '_' || c == '-'
    };
    let 合法首末 = |c: char| -> bool {
        c.is_ascii_alphanumeric() || ('\u{4E00}'..='\u{9FFF}').contains(&c)
    };
    if !合法首末(字符列表[0]) || !合法首末(字符列表[长度 - 1]) {
        return Some("昵称首末字符不能为空格、下划线或连字符");
    }
    if 字符列表.iter().any(|&c| !合法字符(c)) {
        return Some("昵称包含非法字符");
    }
    None
}
```

#### 服务端变更（`server/core.rs`）

在 `处理设置昵称请求` 中，将现有长度校验扩展为完整字符集校验，复用与客户端相同的规则（服务端二次校验）。

### 2. 真实注册时间

#### 公共类型变更（`common/types.rs`）

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct 用户信息 {
    pub id: u64,
    pub 昵称: String,
    pub 创建时间: i64,  // Unix 时间戳（秒），新增字段
}
```

#### 服务端变更（`server/db.rs`）

`From<用户记录> for 用户信息` 补充 `创建时间` 映射：

```rust
impl From<用户记录> for 用户信息 {
    fn from(记录: 用户记录) -> Self {
        用户信息 {
            id: 记录.id as u64,
            昵称: 记录.昵称,
            创建时间: 记录.创建时间,
        }
    }
}
```

#### 客户端变更（`client/gui.rs`）

`渲染个人中心` 中将硬编码替换为：

```rust
let 注册时间显示 = if 用户信息.创建时间 > 0 {
    // 使用 chrono 或手动计算格式化为 YYYY-MM-DD
    格式化时间戳(用户信息.创建时间)
} else {
    "未知".to_string()
};
ui.label(&注册时间显示);
```

### 3. 断线重连机制

#### 服务端变更（`server/core.rs`）

断线检测时，检查用户是否在战斗中：

```rust
// 断线时
let 在战斗中 = 战斗处理器.用户是否在战斗中(用户id);
if 在战斗中 {
    warn!("用户 id={} 断线，处于战斗中，保留战斗房间", 用户id);
    战斗处理器.标记玩家断线(用户id).await;
    // 不立即从战斗连接池移除，等待重连或超时
} else {
    // 正常移除
}
```

#### 服务端变更（`server/battle_core.rs`）

新增方法：

```rust
pub fn 用户是否在战斗中(&self, 用户id: u64) -> bool {
    self.用户战斗状态.contains_key(&用户id)
}

pub async fn 标记玩家断线(&self, 用户id: u64) {
    let 战斗id = match self.用户战斗状态.get(&用户id) {
        Some(id) => *id,
        None => return,
    };
    if let Some(房间) = self.活跃战斗.get(&战斗id) {
        let mut 房间锁 = 房间.lock().await;
        if 房间锁.甲方.用户id == 用户id {
            房间锁.甲方.已断线 = true;
            房间锁.甲方.断线时刻 = Some(Instant::now());
        } else if 房间锁.乙方.用户id == 用户id {
            房间锁.乙方.已断线 = true;
            房间锁.乙方.断线时刻 = Some(Instant::now());
        }
    }
}

pub async fn 处理玩家重连(&self, 用户id: u64) -> Option<回合结算结果快照> {
    // 查找该用户的战斗房间，重置 已断线，返回当前战斗快照
}
```

`战斗玩家状态` 新增字段：

```rust
struct 战斗玩家状态 {
    // ...已有字段...
    已断线: bool,
    断线时刻: Option<Instant>,  // 新增
}
```

后台断线超时检查（在 `战斗处理器::新建` 中启动）：

```rust
// 每 10 秒扫描一次断线超时（与挑战超时共用同一后台任务）
tokio::spawn(async move {
    let mut 间隔 = tokio::time::interval(Duration::from_secs(10));
    loop {
        间隔.tick().await;
        self_arc.清理断线超时战斗().await;
        self_arc.清理超时挑战().await;
    }
});
```

#### 客户端变更（`client/network_task.rs`）

在 `已连接循环` 断线后，若当前有活跃战斗，进入重连循环：

```rust
// 断线后
if 有活跃战斗 {
    事件发送端.send(网络事件::断线重连中);
    // 尝试重连，最多 180 秒
    let 截止时间 = Instant::now() + Duration::from_secs(180);
    loop {
        if Instant::now() > 截止时间 { break; }
        tokio::time::sleep(Duration::from_secs(3)).await;
        if let Ok(mut 新流) = 连接并登录(...).await {
            // 重连成功，恢复已连接循环
            事件发送端.send(网络事件::重连成功);
            已连接循环(&mut 新流, ...).await;
            return;
        }
    }
    事件发送端.send(网络事件::重连失败);
}
```

新增网络事件：

```rust
pub enum 网络事件 {
    // ...已有...
    断线重连中,
    重连成功,
    重连失败,
}
```

### 4. 挑战超时自动清理

#### 服务端变更（`server/battle_core.rs`）

移除现有的每挑战单独 `tokio::spawn` 超时逻辑，改为统一后台任务：

```rust
async fn 清理超时挑战(&self) {
    let 超时阈值 = Duration::from_secs(30);
    let 超时挑战id列表: Vec<u64> = self.待处理挑战
        .iter()
        .filter(|entry| entry.创建时间.elapsed() > 超时阈值)
        .map(|entry| *entry.key())
        .collect();

    for 挑战id in 超时挑战id列表 {
        if let Some((_, 上下文)) = self.待处理挑战.remove(&挑战id) {
            info!("挑战 id={} 超时（{:.1}s），已自动清理",
                挑战id, 上下文.创建时间.elapsed().as_secs_f32());
            // 向发起方推送取消通知
            self.推送挑战取消通知(上下文.发起方用户id, 挑战id).await;
        }
    }
}
```

### 5. 服务端日志完善

在以下位置补充日志（使用已有 `log` crate）：

| 位置 | 级别 | 内容 |
|------|------|------|
| `core.rs` 登录成功 | `info!` | `用户 id={} 登录成功，时间戳={}` |
| `core.rs` 登录失败 | `warn!` | `登录失败，邮箱={}，原因={}` （邮箱脱敏） |
| `core.rs` 注册成功 | `info!` | `用户 id={} 注册成功` |
| `battle_core.rs` 挑战发起 | `info!` | `挑战 id={} 发起，发起方={}，被挑战方={}` |
| `battle_core.rs` 战斗开始 | `info!` | `战斗 id={} 开始，甲方={}，乙方={}，规模={:?}` |
| `battle_core.rs` 战斗结束 | `info!` | `战斗 id={} 结束，原因={:?}，胜利方={:?}` |
| `core.rs` 玩家断线 | `warn!` | `用户 id={} 断线，在战斗中={}` |
| `db.rs` 数据库错误 | `error!` | `数据库操作 {} 失败: {}` |

邮箱脱敏函数：

```rust
fn 脱敏邮箱(邮箱: &str) -> String {
    if let Some(at_pos) = 邮箱.find('@') {
        let 前缀首字符 = 邮箱.chars().next().unwrap_or('?');
        let 域名 = &邮箱[at_pos..];
        format!("{}***{}", 前缀首字符, 域名)
    } else {
        "***".to_string()
    }
}
```

### 6. 多线程并发优化

#### 数据库连接池（`server/db.rs`）

```rust
use r2d2::Pool;
use r2d2_sqlite::SqliteConnectionManager;

pub struct 数据库 {
    连接池: Pool<SqliteConnectionManager>,
}

impl 数据库 {
    pub fn 打开(路径: &str) -> 结果<Self> {
        let 管理器 = SqliteConnectionManager::file(路径);
        let 池 = Pool::builder()
            .max_size(8)
            .build(管理器)
            .map_err(|e| 错误类型::数据库错误(e.to_string()))?;
        let db = Self { 连接池: 池 };
        db.初始化表()?;
        Ok(db)
    }

    fn 获取连接(&self) -> 结果<r2d2::PooledConnection<SqliteConnectionManager>> {
        self.连接池.get().map_err(|e| 错误类型::数据库错误(e.to_string()))
    }
}
```

所有调用方将 `Arc<Mutex<数据库>>` 改为 `Arc<数据库>`，去掉 `.lock().await`，改为直接调用 `db.查询用户(...)` 等方法（方法内部通过连接池获取连接）。

#### DashMap 替换（`server/core.rs` + `server/battle_core.rs`）

```rust
use dashmap::DashMap;

// 战斗连接池类型变更
pub type 战斗连接池类型 = Arc<DashMap<String, 活跃连接推送句柄>>;

// 使用示例（无需 .lock().await）
战斗连接池.insert(连接键.clone(), 句柄);
战斗连接池.remove(&连接键);
if let Some(句柄) = 战斗连接池.get(&连接键) { ... }
```

#### Rayon 并行快照（`server/battle_core.rs`）

```rust
use rayon::prelude::*;

fn 构建参战快照列表(
    实例列表: &[生灵实例],
    缓存: &生灵数据缓存,
) -> Vec<战斗生灵快照> {
    实例列表.par_iter()
        .filter_map(|实例| {
            缓存.模板表.get(&实例.模板编号)
                .map(|模板| Self::构建战斗快照(实例, 模板))
        })
        .collect()
}
```

---

## 数据模型

### `用户信息`（`common/types.rs`）

```rust
pub struct 用户信息 {
    pub id: u64,
    pub 昵称: String,
    pub 创建时间: i64,  // 新增：Unix 时间戳（秒）
}
```

### `战斗玩家状态`（`server/battle_core.rs`）

```rust
struct 战斗玩家状态 {
    用户id: u64,
    昵称: String,
    携行队伍: Vec<战斗生灵快照>,
    在场索引: usize,
    已参战索引: Vec<usize>,
    已断线: bool,
    断线时刻: Option<Instant>,  // 新增：用于计算断线时长
}
```

### `数据库`（`server/db.rs`）

```rust
pub struct 数据库 {
    // 变更前：连接: Connection
    连接池: Pool<SqliteConnectionManager>,  // 变更后
}
```

### 新增网络事件（`client/network_task.rs`）

```rust
pub enum 网络事件 {
    // ...已有事件...
    断线重连中,   // 新增：正在尝试重连
    重连成功,     // 新增：重连成功，战斗已恢复
    重连失败,     // 新增：重连超时或失败
}
```

### 新增消息类型（`common/types.rs`）

```rust
pub enum 消息类型 {
    // ...已有消息...
    挑战已取消推送 { 挑战id: u64 },  // 新增：服务端推送挑战超时取消
}
```

---

## 正确性属性

*属性（Property）是在系统所有合法执行路径上都应成立的特征或行为——本质上是对系统应做什么的形式化陈述。属性是人类可读规范与机器可验证正确性保证之间的桥梁。*


### 属性 1：昵称校验规则一致性

*对于任意* 字符串，昵称校验函数的结果应与以下规则完全一致：长度 1-20 字符；仅包含中文（U+4E00–U+9FFF）、ASCII 字母数字、空格、下划线、连字符；首末字符不得为空格、下划线或连字符。客户端与服务端使用相同规则，对相同输入应产生相同的接受/拒绝结论。

**Validates: Requirements 1.3, 1.4, 1.5, 1.6, 1.10**

### 属性 2：创建时间字段传递完整性

*对于任意* 用户记录（含 `创建时间` 字段），通过 `From<用户记录> for 用户信息` 转换后，`用户信息.创建时间` 应与原记录的 `创建时间` 完全相等，不得丢失或截断。

**Validates: Requirements 2.1**

### 属性 3：时间戳格式化正确性

*对于任意* 大于 0 的 Unix 时间戳（秒），格式化函数应返回符合 `YYYY-MM-DD` 格式的字符串（年份 4 位、月份 2 位、日期 2 位，以 `-` 分隔）；对于时间戳 0，应返回 `"未知"`。

**Validates: Requirements 2.2, 2.3**

### 属性 4：断线后战斗房间保留

*对于任意* 处于活跃战斗中的玩家，当其 TCP 连接断开时，`战斗玩家状态.已断线` 应被设置为 `true`，且对应战斗房间在 180 秒内应仍存在于 `活跃战斗` 映射中（不被清理）。

**Validates: Requirements 3.1, 3.2**

### 属性 5：断线重连 round-trip

*对于任意* 已断线的战斗玩家，若在 180 秒内重新连接，`战斗玩家状态.已断线` 应被重置为 `false`，且该玩家的战斗房间应仍然存在。

**Validates: Requirements 3.3**

### 属性 6：超时挑战清理完整性

*对于任意* 创建时间超过 30 秒的待处理挑战，执行 `清理超时挑战` 后，该挑战应不再存在于 `待处理挑战` 映射中；创建时间未超过 30 秒的挑战应保持不变。

**Validates: Requirements 4.2**

### 属性 7：过期挑战响应拒绝

*对于任意* 不存在于 `待处理挑战` 映射中的挑战 id，`处理响应挑战` 应返回失败响应（`成功: false`），不得产生副作用。

**Validates: Requirements 4.5**

### 属性 8：rayon 并行快照结果一致性

*对于任意* 生灵实例列表和模板缓存，使用 `rayon` 并行构建的快照列表，与串行逐一构建的快照列表，应包含相同数量的元素，且每个快照的 `实例id`、`最大生命值`、`能力值表` 应完全一致。

**Validates: Requirements 6.4**

---

## 错误处理

### 昵称校验错误

- 客户端实时校验，禁用确认按钮并显示具体错误提示。
- 服务端二次校验失败时，返回 `设置昵称响应 { 成功: false, 消息: "..." }`，客户端在弹窗内显示错误，弹窗保持打开。

### 数据库连接池错误

- `r2d2` 连接池获取连接失败时，返回 `错误类型::数据库错误`，并记录 `error!` 日志。
- 连接池耗尽（超时等待）时，同样返回错误，不阻塞其他请求。

### 断线重连超时

- 服务端：超过 180 秒后，调用现有的战斗结束流程，以 `战斗结束原因::双方断线` 结束战斗，判定断线方负。
- 客户端：重连循环超时后，发送 `网络事件::重连失败`，GUI 显示提示并跳转主页。

### 挑战超时

- 超时挑战从 `待处理挑战` 中移除后，后续对该挑战 id 的任何操作均返回"挑战已过期"错误。
- 推送通知失败（发起方已离线）时，静默忽略，记录 `debug!` 日志。

### 时间戳格式化

- 时间戳为 0 或负数时，显示"未知"，不崩溃。
- 使用标准库或 `chrono` crate 进行格式化，避免手动计算溢出。

---

## 测试策略

### 双轨测试方法

本功能集采用单元测试与属性测试相结合的方式：

- **单元测试**：验证具体示例、边界条件和错误路径。
- **属性测试**：验证对所有输入都成立的普遍规则。

### 单元测试重点

- `test_昵称弹窗_登录成功后显示`：登录成功且昵称为空时，`显示昵称弹窗` 为 `true`。
- `test_昵称弹窗_设置成功后关闭`：收到 `昵称已更新` 事件后，`显示昵称弹窗` 为 `false`。
- `test_创建时间_零值显示未知`：时间戳 0 格式化为"未知"。
- `test_挑战创建时间_已记录`：创建挑战后，`创建时间.elapsed()` 应接近 0。
- `test_数据库连接池_初始化成功`：`数据库::打开` 后可正常执行建表和查询。

### 属性测试配置

使用 `proptest` crate，每个属性测试最少运行 100 次迭代。

每个属性测试需在注释中标注对应设计属性：

```
// Feature: ux-improvements, Property N: <属性描述>
```

#### 属性 1 测试：昵称校验规则一致性

```rust
// Feature: ux-improvements, Property 1: 昵称校验规则一致性
proptest! {
    #[test]
    fn prop_昵称校验_合法字符串通过(
        昵称 in "[a-zA-Z\u{4E00}-\u{9FFF}][a-zA-Z0-9\u{4E00}-\u{9FFF} _-]{0,18}[a-zA-Z\u{4E00}-\u{9FFF}]"
    ) {
        prop_assert_eq!(校验昵称(&昵称), None);
    }

    #[test]
    fn prop_昵称校验_非法首末字符拒绝(
        前缀 in "[ _-]",
        中间 in "[a-zA-Z]{1,18}",
    ) {
        let 昵称 = format!("{}{}", 前缀, 中间);
        prop_assert!(校验昵称(&昵称).is_some());
    }
}
```

#### 属性 2 测试：创建时间字段传递完整性

```rust
// Feature: ux-improvements, Property 2: 创建时间字段传递完整性
proptest! {
    #[test]
    fn prop_用户记录转换保留创建时间(
        id in 1i64..=i64::MAX,
        创建时间 in 0i64..=i64::MAX,
        昵称 in ".*",
    ) {
        let 记录 = 用户记录 { id, 邮箱: "a@b.com".to_string(), 昵称, 密码哈希: "h".to_string(), 创建时间 };
        let 信息 = 用户信息::from(记录.clone());
        prop_assert_eq!(信息.创建时间, 记录.创建时间);
    }
}
```

#### 属性 3 测试：时间戳格式化正确性

```rust
// Feature: ux-improvements, Property 3: 时间戳格式化正确性
proptest! {
    #[test]
    fn prop_时间戳格式化_正值符合格式(时间戳 in 1i64..=i64::MAX) {
        let 结果 = 格式化时间戳(时间戳);
        // YYYY-MM-DD 格式：10 个字符，第 5、8 位为 '-'
        prop_assert_eq!(结果.len(), 10);
        prop_assert_eq!(结果.chars().nth(4), Some('-'));
        prop_assert_eq!(结果.chars().nth(7), Some('-'));
    }

    #[test]
    fn prop_时间戳格式化_零值返回未知(时间戳 in i64::MIN..=0i64) {
        prop_assert_eq!(格式化时间戳(时间戳), "未知");
    }
}
```

#### 属性 6 测试：超时挑战清理完整性

```rust
// Feature: ux-improvements, Property 6: 超时挑战清理完整性
proptest! {
    #[test]
    fn prop_超时挑战被清理(挑战id in 1u64..=u64::MAX) {
        // 构造一个创建时间超过 30 秒的挑战上下文（通过 mock Instant）
        // 执行清理后，该挑战不应存在
        // ...
    }
}
```

#### 属性 8 测试：rayon 并行快照结果一致性

```rust
// Feature: ux-improvements, Property 8: rayon 并行快照结果一致性
proptest! {
    #[test]
    fn prop_并行快照与串行快照一致(实例列表 in ...) {
        let 并行结果 = 构建参战快照列表_并行(&实例列表, &缓存);
        let 串行结果 = 构建参战快照列表_串行(&实例列表, &缓存);
        prop_assert_eq!(并行结果.len(), 串行结果.len());
        for (并行快照, 串行快照) in 并行结果.iter().zip(串行结果.iter()) {
            prop_assert_eq!(并行快照.实例id, 串行快照.实例id);
            prop_assert_eq!(并行快照.最大生命值, 串行快照.最大生命值);
            prop_assert_eq!(并行快照.能力值表, 串行快照.能力值表);
        }
    }
}
```
