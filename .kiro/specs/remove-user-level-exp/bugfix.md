# Bugfix 需求文档

## 简介

用户系统中的 `用户信息` 结构体、`用户记录` 结构体以及数据库表均包含 `等级`（level）和 `经验`（experience）字段。这些字段不属于用户账户体系的设计范围，属于误引入的冗余数据，需要从类型定义、数据库层和相关转换逻辑中完整移除。

## Bug 分析

### Current Behavior（缺陷）

1.1 WHEN 客户端或服务端使用 `用户信息` 结构体时，THEN 系统包含 `等级: u32` 和 `经验: u64` 两个不应存在的字段

1.2 WHEN 服务端查询或插入用户记录时，THEN 系统的 `用户记录` 结构体包含 `等级: i32` 和 `经验: i64` 两个不应存在的字段

1.3 WHEN 数据库初始化建表时，THEN 系统在 `用户` 表中创建 `等级 INTEGER NOT NULL DEFAULT 1` 和 `经验 INTEGER NOT NULL DEFAULT 0` 两列

1.4 WHEN `用户记录` 转换为 `用户信息` 时，THEN 系统将 `等级` 和 `经验` 字段包含在转换结果中

### Expected Behavior（正确行为）

2.1 WHEN 客户端或服务端使用 `用户信息` 结构体时，系统 SHALL 不包含 `等级` 和 `经验` 字段

2.2 WHEN 服务端查询或插入用户记录时，系统 SHALL 不包含 `等级` 和 `经验` 字段

2.3 WHEN 数据库初始化建表时，系统 SHALL 不在 `用户` 表中创建 `等级` 和 `经验` 列

2.4 WHEN `用户记录` 转换为 `用户信息` 时，系统 SHALL 不包含 `等级` 和 `经验` 字段的转换逻辑

### Unchanged Behavior（回归防护）

3.1 WHEN 用户注册成功时，系统 SHALL CONTINUE TO 返回包含 `id` 和 `昵称` 的 `用户信息`

3.2 WHEN 用户登录成功时，系统 SHALL CONTINUE TO 正常创建会话令牌并返回登录响应

3.3 WHEN 客户端请求用户信息时，系统 SHALL CONTINUE TO 返回 `用户信息响应` 消息

3.4 WHEN 数据库插入或查询用户时，系统 SHALL CONTINUE TO 正确处理 `id`、`邮箱`（用户名）、`昵称`、`密码哈希`、`创建时间` 字段
