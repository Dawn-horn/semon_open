# 技术设计文档：基础通信打通（basic-communication）

## 概述

本阶段目标是将 Semon 客户端从"模拟登录 + 硬编码端口"升级为"真实 TCP 登录 + 配置驱动 + GUI/网络完全分离 + 熔断保护"。

核心变化：
- 新增 `src/common/config.rs`：统一配置加载，替换所有硬编码参数
- 新增 `src/client/network_task.rs`：客户端后台网络任务，持有 TCP 连接，通过 mpsc channel 与 GUI 通信
- 改造 `src/client/gui.rs`：移除模拟登录，接入真实 channel，实现熔断状态机
- 改造 `src/server/core.rs`：从配置对象读取监听地址，移除硬编码 `8080`

---

## 架构

### 整体架构图

```mermaid
graph TD
    subgraph 主线程 [主线程 / GUI 线程]
        GUI[客户端应用\nsrc/client/gui.rs]
    end

    subgraph Tokio运行时
        NET[网络任务\nsrc/client/network_task.rs]
        TCP[TcpStream\n127.0.0.1:9060]
    end

    subgraph 服务端进程
        SRV[服务器核心\nsrc/server/core.rs]
    end

    subgraph 配置
        CFG[配置加载器\nsrc/common/config.rs]
        TOML[config/配置文件.toml]
    end

    TOML -->|toml::from_str| CFG
    CFG -->|服务器配置| SRV
    CFG -->|客户端配置| GUI

    GUI -->|GUI指令\nmpsc::unbounded_channel| NET
    NET -->|网络事件\nmpsc::unbounded_channel| GUI

    NET <-->|TCP 帧协议\nbincode| TCP
    TCP <-->|TCP| SRV
```

### 线程/任务模型

```mermaid
sequenceDiagram
    participant Main as main()
    participant GUI as GUI线程 (eframe)
    participant NET as 网络任务 (tokio::spawn)
    participant SRV as 服务器

    Main->>Main: 加载配置
    Main->>GUI: eframe::run_native(客户端应用)
    GUI->>NET: tokio::spawn(网络任务循环)
    
    Note over GUI: update() 每帧调用
    GUI->>GUI: 非阻塞轮询 网络→GUI 通道
    GUI->>NET: 发送 GUI指令::登录(用户名, 密码)
    NET->>SRV: TCP connect + 发送消息::登录请求
    SRV-->>NET: 消息::登录响应
    NET-->>GUI: 网络事件::登录结果(Ok/Err)
    GUI->>GUI: 更新登录状态 + request_repaint()
```

---

## 组件与接口

### 新增模块：`src/common/config.rs`

负责读取 `config/配置文件.toml`，暴露两个配置结构体供服务端和客户端使用。

**公开接口：**
```rust
pub fn 加载配置() -> 应用配置
```
- 读取 `config/配置文件.toml`
- 文件不存在或解析失败时记录 warn 日志，返回 `应用配置::default()`
- 单个字段缺失时使用字段级默认值（通过 `#[serde(default)]`）

---

### 新增模块：`src/client/network_task.rs`

客户端后台网络任务，在独立 Tokio task 中运行，持有 TCP 连接生命周期。

**公开接口：**
```rust
pub async fn 运行网络任务(
    服务器地址: String,
    mut 指令接收端: mpsc::UnboundedReceiver<GUI指令>,
    事件发送端: mpsc::UnboundedSender<网络事件>,
)
```

内部状态机：
- 等待登录指令 → 发起 TCP 连接 → 发送登录请求 → 等待响应 → 转发事件
- 登录成功后进入"已连接"循环：持续接收服务器消息并转发给 GUI
- 收到 `GUI指令::退出` 或通道关闭时，关闭 TCP 连接并退出

---

### 改造模块：`src/client/gui.rs`

- 移除 `创建通信通道()` 中的模拟后台任务
- 新增 `熔断器` 字段，管理熔断状态机
- `新建()` 接收 `客户端配置` 参数，初始化服务器地址
- `update()` 开头调用 `轮询网络消息(ctx)`
- `尝试登录()` 改为向 `GUI→网络通道` 发送 `GUI指令::登录`

---

### 改造模块：`src/server/core.rs`

- `服务器配置::default()` 中的 `监听地址` 改为 `"127.0.0.1:9060"`
- `main()` 中通过 `加载配置()` 构建 `服务器配置`，传入 `服务器核心::新建()`

---

## 数据模型

### 配置结构体

```rust
// src/common/config.rs

#[derive(Debug, Clone, Deserialize)]
pub struct 应用配置 {
    #[serde(rename = "网络", default)]
    pub 网络: 网络配置,
    #[serde(rename = "服务器", default)]
    pub 服务器: 服务器节配置,
    #[serde(rename = "客户端", default)]
    pub 客户端: 客户端节配置,
}

#[derive(Debug, Clone, Deserialize)]
pub struct 网络配置 {
    #[serde(rename = "服务端地址", default = "默认服务端地址")]
    pub 服务端地址: String,
    #[serde(rename = "服务端端口", default = "默认服务端端口")]
    pub 服务端端口: u16,
}

impl 网络配置 {
    pub fn 完整地址(&self) -> String {
        format!("{}:{}", self.服务端地址, self.服务端端口)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct 服务器节配置 {
    #[serde(rename = "最大连接数", default = "默认最大连接数")]
    pub 最大连接数: usize,
    #[serde(rename = "心跳间隔秒数", default = "默认心跳间隔秒数")]
    pub 心跳间隔秒数: u64,
    #[serde(rename = "连接超时秒数", default = "默认连接超时秒数")]
    pub 连接超时秒数: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct 客户端节配置 {
    #[serde(rename = "自动连接", default)]
    pub 自动连接: bool,
    #[serde(rename = "默认用户名", default)]
    pub 默认用户名: String,
    #[serde(rename = "熔断阈值", default = "默认熔断阈值")]
    pub 熔断阈值: u32,
    #[serde(rename = "熔断冷却秒数", default = "默认熔断冷却秒数")]
    pub 熔断冷却秒数: u64,
}
```

默认值函数（`fn 默认服务端地址() -> String { "127.0.0.1".to_string() }` 等）在同文件中定义。

---

### Channel 消息类型

```rust
// src/client/network_task.rs（或 src/common/types.rs 中扩展）

/// GUI 线程 → 网络任务
#[derive(Debug)]
pub enum GUI指令 {
    登录 { 用户名: String, 密码: String, 客户端版本: String },
    退出,
}

/// 网络任务 → GUI 线程
#[derive(Debug)]
pub enum 网络事件 {
    登录成功 { 会话令牌: String, 服务器时间: u64 },
    登录失败 { 原因: String },
    连接失败 { 原因: String },
    连接超时,
    用户信息已更新(用户信息),
    已断开,
}
```

---

### 熔断状态机

```rust
// src/client/gui.rs 内部

#[derive(Debug, Clone, PartialEq)]
pub enum 熔断状态 {
    关闭,                          // 正常，允许连接
    开启 { 触发时间: Instant },    // 禁止连接，等待冷却
    半开,                          // 允许一次试探
}

pub struct 熔断器 {
    pub 状态: 熔断状态,
    pub 连续失败次数: u32,
    pub 阈值: u32,           // 默认 3
    pub 冷却时长: Duration,  // 默认 30s
}
```

**状态转换图：**

```mermaid
stateDiagram-v2
    [*] --> 关闭

    关闭 --> 关闭 : 连接成功\n(失败计数归零)
    关闭 --> 关闭 : 连接失败\n(失败计数 < 阈值)
    关闭 --> 开启 : 连续失败 >= 阈值\n记录触发时间

    开启 --> 半开 : 冷却时间到期\n(now - 触发时间 >= 冷却时长)
    开启 --> 开启 : 冷却未到期\n(禁止登录按钮)

    半开 --> 关闭 : 试探连接成功\n失败计数归零
    半开 --> 开启 : 试探连接失败\n重置触发时间
```

**熔断器方法：**

```rust
impl 熔断器 {
    /// 记录一次失败，返回是否刚进入熔断开启状态
    pub fn 记录失败(&mut self) -> bool;

    /// 记录成功，重置状态
    pub fn 记录成功(&mut self);

    /// 检查是否允许发起连接（同时处理开启→半开的自动转换）
    pub fn 允许连接(&mut self) -> bool;

    /// 返回熔断剩余冷却秒数（用于 UI 显示）
    pub fn 剩余冷却秒数(&self) -> Option<u64>;
}
```

---

## 关键代码流程

### 启动流程

```mermaid
flowchart TD
    A[main 启动] --> B[加载配置\nconfig::加载配置]
    B --> C{feature = server?}
    C -->|是| D[构建服务器配置\n监听地址来自配置]
    D --> E[服务器核心::新建\n服务器核心::启动]
    C -->|否| F[构建客户端配置]
    F --> G[客户端应用::新建\n传入客户端配置]
    G --> H[创建 GUI→网络 channel\n创建 网络→GUI channel]
    H --> I[tokio::spawn 网络任务]
    I --> J[eframe::run_native]
```

### 登录流程（含熔断）

```mermaid
flowchart TD
    A[用户点击登录] --> B{熔断器.允许连接?}
    B -->|否| C[显示冷却倒计时\n禁用登录按钮]
    B -->|是| D[设置登录状态=登录中\n发送 GUI指令::登录]

    D --> E[网络任务收到指令]
    E --> F[TCP connect with 30s timeout]
    F -->|失败| G[发送 网络事件::连接失败]
    F -->|成功| H[发送 消息类型::登录请求]
    H --> I[等待响应 30s timeout]
    I -->|超时| J[发送 网络事件::连接超时]
    I -->|登录响应.成功=true| K[发送 网络事件::登录成功]
    I -->|登录响应.成功=false| L[发送 网络事件::登录失败]

    G --> M[GUI: 熔断器.记录失败\n更新登录状态=登录失败]
    J --> M
    L --> M
    K --> N[GUI: 熔断器.记录成功\n更新登录状态=已登录\n发送 GUI指令::用户信息请求]
```

### GUI update() 轮询流程

```mermaid
flowchart TD
    A[update 被调用] --> B[loop: try_recv]
    B -->|Ok 网络事件| C{事件类型}
    B -->|Empty| D[渲染 UI]
    B -->|Disconnected| D

    C -->|登录成功| E[更新状态\nrequest_repaint]
    C -->|登录失败/连接失败/超时| F[更新错误消息\n熔断器记录失败\nrequest_repaint]
    C -->|用户信息已更新| G[存储用户信息\nrequest_repaint]
    C -->|已断开| H[清空会话\nrequest_repaint]

    E --> B
    F --> B
    G --> B
    H --> B
```

---

## 错误处理

| 错误场景 | 处理方式 | 用户可见反馈 |
|---|---|---|
| 配置文件不存在 | warn 日志 + 使用默认值 | 无（静默降级） |
| 配置字段格式错误 | warn 日志 + 字段使用默认值 | 无（静默降级） |
| TCP 连接失败 | 发送 `网络事件::连接失败` | 登录页显示错误原因 |
| 登录 30s 超时 | 关闭连接 + 发送 `网络事件::连接超时` | 显示"连接超时" |
| 服务器拒绝登录 | 发送 `网络事件::登录失败` | 显示服务器返回的错误消息 |
| 连续失败 >= 阈值 | 熔断器进入开启状态 | 显示冷却倒计时，禁用登录按钮 |
| 半开状态试探失败 | 重新进入熔断开启 | 重置冷却计时器 |
| 网络任务 panic | tokio task 退出，通道关闭 | GUI 收到 `Disconnected`，显示断开提示 |

---


## 正确性属性

*属性（Property）是在系统所有合法执行路径上都应成立的行为特征——本质上是对系统应做什么的形式化陈述。属性是人类可读规范与机器可验证正确性保证之间的桥梁。*

### 属性 1：配置解析 round-trip

*对任意*合法的 TOML 配置字符串（包含网络、服务器、客户端三节），将其解析为 `应用配置` 后，各字段的值应与原始 TOML 中对应的值完全一致。

**验证需求：1.1、1.4、1.5**

---

### 属性 2：无效配置降级为默认值

*对任意*格式错误或空的 TOML 字符串，调用配置解析函数后应返回 `应用配置::default()` 而非 panic 或返回错误。

**验证需求：1.2**

---

### 属性 3：字段缺失时使用默认值

*对任意*缺少某个字段的 TOML 配置，解析结果中该字段的值应等于该字段的预定义默认值，其余字段不受影响。

**验证需求：1.6**

---

### 属性 4：地址拼接格式正确

*对任意*合法的 IP 地址字符串和端口号，`网络配置::完整地址()` 返回的字符串应满足格式 `"{地址}:{端口}"`，且可被标准库的 `SocketAddr::parse` 成功解析。

**验证需求：1.3**

---

### 属性 5：配置驱动地址

*对任意*配置对象，服务器核心的监听地址字段和客户端应用的初始服务器地址字段，应分别等于配置对象中 `网络配置::完整地址()` 的返回值。

**验证需求：2.1、2.2**

---

### 属性 6：登录响应处理一致性

*对任意*登录响应事件（成功或失败），客户端应用处理该事件后的登录状态应与响应的 `成功` 字段一致：`成功=true` 时状态为 `已登录`，`成功=false` 时状态为 `登录失败`。

**验证需求：4.3、4.4、4.5**

---

### 属性 7：网络错误事件处理

*对任意*网络错误事件（连接失败或连接超时），客户端应用处理该事件后，登录状态应为 `登录失败`，且错误消息字段不为 `None`。

**验证需求：4.6、4.7**

---

### 属性 8：批量消息轮询完整性

*对任意*数量 N（N >= 1）的网络事件预先放入通道，单次调用轮询函数后，所有 N 条消息均应被处理（通道变为空），且每条消息对应的状态变更均已生效。

**验证需求：6.1、6.3**

---

### 属性 9：失败计数器行为

*对任意*连续失败次数序列，熔断器的 `连续失败次数` 字段应等于自上次成功以来的失败次数；调用 `记录成功()` 后，`连续失败次数` 应归零。

**验证需求：7.1**

---

### 属性 10：熔断开启状态

*对任意*阈值配置，当连续失败次数达到阈值时，熔断器状态应变为 `开启`，且此后调用 `允许连接()` 应返回 `false`（冷却期内）。

**验证需求：7.2、7.3**

---

### 属性 11：冷却到期进入半开

*对任意*处于 `开启` 状态且触发时间早于当前时间减去冷却时长的熔断器，调用 `允许连接()` 后状态应变为 `半开`，且返回值为 `true`。

**验证需求：7.4**

---

### 属性 12：半开状态转换

*对任意*处于 `半开` 状态的熔断器：
- 调用 `记录成功()` 后，状态应变为 `关闭`，失败计数归零
- 调用 `记录失败()` 后，状态应变为 `开启`，冷却计时器重置

**验证需求：7.5、7.6**

---

### 属性 13：熔断参数可配置

*对任意*合法的熔断阈值（>= 1）和冷却时长（>= 1s），从配置对象构建的熔断器应使用配置中的阈值和冷却时长，而非硬编码默认值。

**验证需求：7.7**

---

### 属性 14：退出登录清空状态

*对任意*已登录状态（含会话令牌和用户信息），执行退出登录操作后，会话令牌、用户信息应为 `None`，登录状态应为 `未登录`，当前页面应为 `登录页`。

**验证需求：5.4**

---

## 测试策略

### 双轨测试方法

本功能采用单元测试与基于属性的测试（PBT）相结合的方式：

- **单元测试**：验证具体示例、边界条件和错误场景
- **属性测试**：验证对所有合法输入都成立的普遍规律

两者互补，共同保证正确性。

### 属性测试配置

- 使用 [`proptest`](https://github.com/proptest-rs/proptest) crate（Rust 生态主流 PBT 库）
- 每个属性测试最少运行 **100 次**随机输入
- 每个属性测试必须包含注释，引用设计文档中对应的属性编号
- 格式：`// Feature: basic-communication, Property N: <属性描述>`
- 每个正确性属性由**一个**属性测试覆盖

### 属性测试列表

| 属性 | 测试函数名 | 生成器策略 |
|---|---|---|
| 属性 1：配置解析 round-trip | `prop_config_parse_roundtrip` | 随机合法 TOML 字符串 |
| 属性 2：无效配置降级 | `prop_invalid_config_uses_defaults` | 随机格式错误字符串 |
| 属性 3：字段缺失默认值 | `prop_missing_field_uses_default` | 随机缺少某字段的 TOML |
| 属性 4：地址拼接格式 | `prop_address_format` | 随机 IP + 端口 |
| 属性 5：配置驱动地址 | `prop_config_drives_address` | 随机配置对象 |
| 属性 6：登录响应处理 | `prop_login_response_handling` | 随机登录响应事件 |
| 属性 7：网络错误处理 | `prop_network_error_handling` | 随机错误原因字符串 |
| 属性 8：批量消息轮询 | `prop_batch_message_polling` | 随机消息列表（1-50条）|
| 属性 9：失败计数器 | `prop_failure_counter` | 随机失败/成功序列 |
| 属性 10：熔断开启 | `prop_circuit_breaker_open` | 随机阈值（1-10）|
| 属性 11：冷却到期半开 | `prop_circuit_breaker_half_open` | 随机冷却时长 |
| 属性 12：半开状态转换 | `prop_half_open_transitions` | 随机成功/失败结果 |
| 属性 13：熔断参数可配置 | `prop_circuit_breaker_config` | 随机阈值和冷却时长 |
| 属性 14：退出登录清空 | `prop_logout_clears_state` | 随机已登录状态 |

### 单元测试列表

| 测试场景 | 测试函数名 |
|---|---|
| 配置文件不存在时返回默认值 | `test_config_file_not_found` |
| 端口 9060 拼接为正确地址 | `test_default_address_9060` |
| 熔断器初始状态为关闭 | `test_circuit_breaker_initial_state` |
| 熔断冷却期内禁止连接 | `test_circuit_breaker_blocks_during_cooldown` |
| 退出登录后页面回到登录页 | `test_logout_navigates_to_login` |
| 登录中状态禁用登录按钮 | `test_login_button_disabled_while_loading` |

### 测试文件组织

```
src/
  common/
    config.rs          # 单元测试 + 属性测试（属性 1-5）
  client/
    network_task.rs    # 属性测试（属性 6-8）
    gui.rs             # 属性测试（属性 9-14）
```

属性测试与被测代码放在同一文件的 `#[cfg(test)]` 模块中，使用 `proptest!` 宏。
