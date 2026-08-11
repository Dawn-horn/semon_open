---
type: 目录索引
description: 客户端知识域索引——界面交互、网络层、账号安全、动画增强与音频
lang: zh
title: 客户端 - 知识域索引
tags: [客户端, 索引]
generated:
  by: human:administrator
  at: '2026-07-28T00:00:00+08:00'
status: stable
---

# 客户端

> 客户端架构与实现文档，涵盖界面交互、网络通信、动画系统和账号安全。

## 文档清单

| 文件 | 说明 |
|------|------|
| [界面与交互.md](界面与交互.md) | Bevy + egui 客户端界面设计与交互逻辑 |
| [Bevy新UI重构计划.md](Bevy新UI重构计划.md) | v4.2 —— 校准到 Bevy 0.18.1（对照 src/client/ui 已验证代码与依赖源；修正 StateTransition 调度位置、bevy_tweening TweenAnim、霓虹材质 AsBindGroup 写法；标注待验证项） |
| [动画增强计划.md](动画增强计划.md) | Bevy + bevy_egui 战斗动画系统迁移计划 |
| [音频.md](音频.md) | fundsp 程序化合成 + Bevy AudioPlugin —— 零外部音频资产的音效/BGM 方案 |
| [网络层.md](网络层.md) | 客户端-服务端消息协议、编解码与连接管理 |
| [账号与密码安全.md](账号与密码安全.md) | 密码哈希（Argon2id）、令牌管理与数据库表设计 |
