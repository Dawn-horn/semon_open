# 精灵生成 API 接口说明

> 版本：v0.1  
> 目标：让没有 Codex 的开发者也能使用 Semon 精灵资产流水线。

## 一、定位

`semon-sprite` skill 适合 Codex 内部使用，但外部开发者不一定有 Codex。为了解耦，项目提供一个独立 HTTP API：

```text
tools/semon_sprite_api/
```

第一版 API 不负责绑定某个图片生成服务。它负责稳定的资产处理：

- 创建 sprite run
- 生成 prompts 和 layout guides
- 接收 base/action row PNG
- chroma-key 抠图与边缘清理
- 合成 Unity atlas
- 写出 metadata
- 验证 atlas
- 生成 contact sheet 和 GIF previews
- 提供产物下载

AI 图片生成后续可以作为 provider 插件接入；当前外部开发者可以用任意图片模型或手工绘制结果上传。

## 二、运行方式

安装依赖：

```bash
python -m pip install pillow
```

启动：

```bash
python tools/semon_sprite_api/server.py
```

默认地址：

```text
http://127.0.0.1:8787
```

环境变量：

| 变量 | 默认值 | 说明 |
| --- | --- | --- |
| `SEMON_SPRITE_API_HOST` | `127.0.0.1` | 监听地址 |
| `SEMON_SPRITE_API_PORT` | `8787` | 监听端口 |
| `SEMON_SPRITE_API_ROOT` | `semon/generated_sprites_api` | run 与产物根目录 |

## 三、接口流程

### 1. 健康检查

```http
GET /health
```

### 2. 创建 run

```http
POST /v1/runs
Content-Type: application/json
```

示例：

```json
{
  "creatureId": "chaomo-youngling",
  "displayName": "潮沫幼灵",
  "description": "水系幼体像素风生灵",
  "styleNotes": "pixel art, crisp square pixels, limited palette",
  "chroma": "#ff00ff",
  "cellWidth": 192,
  "cellHeight": 192,
  "pixelsPerUnit": 100,
  "actions": [
    { "id": "idle", "frames": 6, "fps": 8, "loop": true },
    { "id": "attack", "frames": 6, "fps": 12, "loop": false },
    { "id": "hit", "frames": 3, "fps": 12, "loop": false },
    { "id": "faint", "frames": 5, "fps": 8, "loop": false }
  ]
}
```

返回内容包含 run 目录、request、decoded/final/qa 文件列表。

### 3. 上传图片

```http
POST /v1/runs/{runId}/assets/{slot}
Content-Type: application/json
```

body：

```json
{
  "contentBase64": "<PNG 文件 base64>"
}
```

slot 第一版包括：

```text
base
idle
attack
hit
faint
```

其中 `base` 是角色基准图，动作行是横向 row strip。

### 4. 打包产物

```http
POST /v1/runs/{runId}/package
Content-Type: application/json
```

示例：

```json
{
  "tolerance": 42,
  "removeKeyFringe": true,
  "fringeStrength": 120
}
```

该接口会依次执行：

1. 合成 atlas
2. 验证 atlas
3. 生成 contact sheet
4. 生成 GIF previews

### 5. 单步接口

如果需要调试，也可以单步调用：

```http
POST /v1/runs/{runId}/compose
POST /v1/runs/{runId}/validate
POST /v1/runs/{runId}/contact-sheet
POST /v1/runs/{runId}/previews
```

### 6. 获取状态

```http
GET /v1/runs/{runId}
```

### 7. 下载产物

```http
GET /v1/runs/{runId}/artifact?path=final/<creature_id>_atlas.png
GET /v1/runs/{runId}/artifact?path=final/<creature_id>_metadata.json
GET /v1/runs/{runId}/artifact?path=qa/contact-sheet.png
GET /v1/runs/{runId}/artifact?path=qa/previews/idle.gif
```

### 8. OpenAPI 摘要

```http
GET /openapi.json
```

## 四、第一版边界

当前 API 是“资产处理 API”，不是完整托管式 AI 生成服务。

已支持：

- 无 Codex 运行
- 创建 run
- 上传 PNG
- 抠图和 key fringe 清理
- atlas/metadata/contact sheet/GIF 输出
- HTTP 下载产物

暂不支持：

- 内置图片模型调用
- 用户鉴权
- 队列与异步任务
- 云存储
- Unity Editor 自动导入

## 五、后续扩展

建议下一步扩展：

1. 增加 provider 层：
   - `manual`
   - `openai-image`
   - `comfyui`
   - `local-model`
2. 增加异步 job：
   - `queued`
   - `running`
   - `failed`
   - `complete`
3. 增加 Unity importer：
   - 读取 metadata
   - 自动切片
   - 自动生成 AnimationClip
4. 增加鉴权：
   - API key
   - 请求限流
   - 产物清理策略
