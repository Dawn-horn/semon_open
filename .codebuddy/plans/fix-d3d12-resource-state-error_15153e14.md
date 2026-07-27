---
name: fix-d3d12-resource-state-error
overview: 修复 Bevy 0.15 + bevy_egui 在 Windows D3D12 后端的 swapchain 资源状态转换错误 (INVALID_SUBRESOURCE_STATE)，方案为强制使用 Vulkan 后端并设置安全的 PresentMode。
todos:
  - id: fix-d3d12-swapchain
    content: 在 src/client/gui.rs 中新增 WgpuSettings/Backends/PresentMode 导入，并在 客户端启动() 函数中插入 Vulkan 后端强制选择与 Fifo 呈现模式
    status: completed
  - id: verify-build
    content: 编译 client feature 验证修改正确性
    status: completed
    dependencies:
      - fix-d3d12-swapchain
---

## 问题描述

Bevy 0.15 客户端在 Windows D3D12 后端运行时，交换链纹理状态转换失败，抛出 `INVALID_SUBRESOURCE_STATE` 错误。错误表现为 `ClearRenderTargetView` 期望 RENDER_TARGET 状态但实际为 COMMON|PRESENT，以及 `Present` 期望 COMMON|PRESENT 但实际为 RENDER_TARGET。这是 Bevy 0.15 内置 wgpu 0.20+ 与 bevy_egui 的已知兼容性问题。

## 修复目标

强制使用 Vulkan 图形后端替代默认的 D3D12，绕过 D3D12 严格的资源状态验证。同时设置 `PresentMode::Fifo` 避免异步呈现模式下的时序竞争。

## 核心改动

- 通过 `WgpuSettings` 设定 `backends: Some(Backends::VULKAN)`
- Window 配置中添加 `present_mode: PresentMode::Fifo`

## 技术方案

### 修复策略

通过 `WgpuSettings` 资源在 Bevy 初始化前注入后端选择，强制 wgpu 使用 Vulkan 而非默认的 D3D12。同时将呈现模式设为 `Fifo`（垂直同步）以减少 desync 风险。

### 实现细节

**修改文件**: `src/client/gui.rs`

**变更点 1 — 新增导入**（第 2 行附近）:

```rust
#[cfg(feature = "client")]
use bevy::render::settings::{WgpuSettings, Backends};
#[cfg(feature = "client")]
use bevy::window::PresentMode;
```

**变更点 2 — `客户端启动()` 函数**:

- 在 `App::new()` 之后、`add_plugins(DefaultPlugins...)` 之前插入 `WgpuSettings` 资源
- 在 `Window` 结构体中添加 `present_mode: PresentMode::Fifo`

关键时序要求：`WgpuSettings` 必须在 `DefaultPlugins` 之前插入，因为 Bevy 的 `RenderPlugin` 在构建时读取该资源。

### 性能考量

- Vulkan 在 Windows 上的性能与 D3D12 相当，不存在退化
- `PresentMode::Fifo` 会限制帧率到显示器刷新率，对回合制/UI 为主的客户端无影响且更节能
- 仅影响 `client` feature 编译路径，不影响 `server` feature

### 向后兼容

- 不改变任何公开 API 或数据结构
- 不影响服务器端逻辑
- 用户系统若未安装 Vulkan 驱动，运行时会降级到其他可用后端