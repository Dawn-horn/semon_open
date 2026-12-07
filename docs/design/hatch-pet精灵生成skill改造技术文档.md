# hatch-pet 精灵生成 Skill 改造技术文档

> 文档版本：v0.1  
> 目标方向：将现有 `hatch-pet` skill 改造为面向 Semon 游戏与后续 Unity 客户端的精灵资产生成流水线。  
> 当前结论：可行，建议新建 `semon-sprite` skill，复用 `hatch-pet` 的生成、抽帧、合成、QA 与修复思想，不直接覆盖原 skill。

---

## 一、背景与目标

现有 `hatch-pet` skill 的定位是生成 Codex app 可加载的自定义 pet。它已经具备完整的 AI 视觉生成流水线：

1. 根据概念、品牌、参考图生成基础角色形象。
2. 为多个动画状态生成 row strip。
3. 使用确定性脚本抽帧、合成 atlas、验证透明背景与几何规格。
4. 生成 contact sheet 与 GIF 预览进行视觉 QA。
5. 针对失败行进行最小范围修复。
6. 打包为 Codex pet 可识别的 `pet.json` 与 `spritesheet.webp`。

Semon 后续计划迁移到 Unity。游戏中的“生灵”需要稳定的角色精灵资源，包括静态形象、战斗动作、受击、倒下、技能动作等。`hatch-pet` 的流程与这些需求高度重合，但其当前输出契约绑定 Codex pet，不适合直接用于 Unity。

本技术文档定义一个改造方向：基于 `hatch-pet` 思路创建新的 `semon-sprite` skill，用于生成 Semon 生灵精灵包，并为 Unity 导入做准备。

---

## 二、现有 hatch-pet 能力分析

### 2.1 现有优势

`hatch-pet` 最有价值的部分不是单次图片生成，而是它围绕“可用动画资产”建立的完整约束链：

- 角色身份一致性：每个 row strip 都以 canonical base 作为视觉源。
- 状态语义清晰：不同状态有独立 prompt，避免动作混用。
- 几何稳定：固定 cell、固定 atlas、固定透明背景要求。
- 自动化 QA：检查帧数量、空帧、裁切、透明像素残留、组件提取等。
- 人工视觉复核：contact sheet 和 GIF 预览用于确认角色一致性与动作语义。
- 最小修复范围：失败时优先修复单行，而不是整套重做。

这些能力同样适用于游戏精灵生成。

### 2.2 当前限制

`hatch-pet` 当前合约强绑定 Codex pet：

| 项目 | hatch-pet 当前规格 | 对 Semon/Unity 的问题 |
| --- | --- | --- |
| atlas 尺寸 | `1536x1872` | 固定尺寸，不适配不同角色规格 |
| cell 尺寸 | `192x208` | Unity 项目可能需要 `128x128`、`192x192`、`256x256` 等 |
| 行列 | `8 columns x 9 rows` | 游戏动作集不一定是 9 行 |
| 动作状态 | `idle/running-right/running-left/waving/...` | 包含 Codex 专用状态，不是游戏战斗动作 |
| 输出目录 | `${CODEX_HOME}/pets/<pet-name>` | 不适合 Unity `Assets/` 资源目录 |
| manifest | `pet.json` | Unity 需要 sprite slicing、pivot、PPU、AnimationClip 数据 |
| 语义 | Codex app pet | Semon 需要“生灵、成长阶段、属相、战斗定位” |

因此建议保留 `hatch-pet` 原始 skill，用新 skill 承接游戏资产生成。

---

## 三、目标 Skill：semon-sprite

### 3.1 Skill 定位

`semon-sprite` 是面向 Semon 的精灵资产生成与 QA 工作流。它负责从文字描述、生灵模板、属相、成长阶段或参考图生成 Unity 可导入的 sprite atlas。

目标产物：

```text
generated_sprites/<creature_id>/
  request.json
  sprite-jobs.json
  prompts/
  decoded/
  frames/
  final/
    <creature_id>_atlas.png
    <creature_id>_atlas.webp
    <creature_id>_metadata.json
  qa/
    contact-sheet.png
    review.json
    previews/
      idle.gif
      attack.gif
      hit.gif
      faint.gif
  unity/
    <creature_id>.spriteimport.json
```

Unity 项目落地后，可将最终产物复制或直接输出到：

```text
Assets/GeneratedSprites/<creature_id>/
```

### 3.2 第一阶段目标

第一阶段只实现“单只生灵、单视角或左右朝向、少量战斗动作”的稳定生成。

推荐 MVP 动作集：

| 动作 | 帧数 | 用途 |
| --- | ---: | --- |
| `idle` | 4-6 | 战斗待机 |
| `attack` | 4-6 | 普通攻击 |
| `hit` | 2-4 | 受击反馈 |
| `faint` | 4-6 | 战败或濒死 |

可选扩展动作：

| 动作 | 帧数 | 用途 |
| --- | ---: | --- |
| `cast` | 4-6 | 技能释放 |
| `defend` | 2-4 | 防御或护盾 |
| `move` | 6-8 | 地图或战斗位移 |
| `enter` | 4-6 | 出场 |
| `victory` | 4-6 | 胜利 |

不建议第一版直接做 8 方向移动。AI 生成跨方向一致性难度高，会显著增加返工。

---

## 四、与 Semon 数据模型的关系

Semon 当前已经有较明确的“生灵”数据结构：

- `编号`
- `形态`
- `名称`
- `属相`
- `成长阶段`
- `成长度`
- `成长速度`
- 六项群类属性
- 技巧列表与常用技巧

`semon-sprite` 不应直接改动游戏数据库，而应读取或接收这些字段作为生成输入。

### 4.1 输入建议

```json
{
  "creature_id": "waterling_001_young",
  "display_name": "潮沫幼灵",
  "form": "幼体",
  "element": "水",
  "growth_stage": "幼",
  "combat_role": "高能量输出",
  "description": "一只半透明水滴状的小型生灵，性格警觉，动作轻盈。",
  "style_preset": "game-sprite",
  "view_mode": "side",
  "cell": {
    "width": 192,
    "height": 192
  },
  "actions": [
    { "id": "idle", "frames": 6 },
    { "id": "attack", "frames": 6 },
    { "id": "hit", "frames": 3 },
    { "id": "faint", "frames": 5 }
  ]
}
```

### 4.2 生灵字段到视觉提示的映射

| 游戏字段 | 视觉用途 |
| --- | --- |
| `名称` | display name，不直接要求写入图片 |
| `形态` | 控制身体轮廓、成长版本、局部特征 |
| `属相` | 控制主色、材质、特效倾向 |
| `成长阶段` | 控制体型、复杂度、威胁感 |
| `群类_物理` | 强壮程度、爪/角/肢体力量感 |
| `群类_能量` | 发光器官、符文感、能量核心，但避免文字 |
| `群类_物甲` | 甲壳、硬质结构 |
| `群类_能抗` | 护膜、晶体、能量屏障感 |
| `群类_敏捷` | 身体线条、姿态、轻盈感 |
| `群类_生存` | 体积、稳定感、生命力 |
| `常用技巧` | 可选影响 `attack/cast` 动作语义 |

注意：生成图片时不应写入文字、编号、UI 元素、技能名或 logo。

---

## 五、Unity 输出契约

### 5.1 Atlas 建议

第一版建议沿用 row-based atlas，方便从 `hatch-pet` 迁移：

```text
atlas_width  = max_frames * cell_width
atlas_height = action_count * cell_height
```

示例：

```text
cell: 192x192
actions:
  idle   6 frames
  attack 6 frames
  hit    3 frames
  faint  5 frames

max_frames = 6
rows = 4
atlas = 1152x768
```

未使用 cell 必须完全透明。

### 5.2 Metadata 建议

`<creature_id>_metadata.json`：

```json
{
  "id": "waterling_001_young",
  "displayName": "潮沫幼灵",
  "cellWidth": 192,
  "cellHeight": 192,
  "pixelsPerUnit": 100,
  "pivot": {
    "x": 0.5,
    "y": 0.15
  },
  "atlas": "waterling_001_young_atlas.png",
  "animations": [
    {
      "name": "idle",
      "row": 0,
      "frames": 6,
      "fps": 8,
      "loop": true
    },
    {
      "name": "attack",
      "row": 1,
      "frames": 6,
      "fps": 12,
      "loop": false
    },
    {
      "name": "hit",
      "row": 2,
      "frames": 3,
      "fps": 12,
      "loop": false
    },
    {
      "name": "faint",
      "row": 3,
      "frames": 5,
      "fps": 8,
      "loop": false
    }
  ]
}
```

### 5.3 Unity Importer 对接

后续 Unity 工程中建议增加 Editor 脚本：

```text
Assets/Editor/SemonSpriteImporter.cs
```

职责：

1. 读取 `*_metadata.json`。
2. 设置 TextureImporter：
   - `Sprite Mode = Multiple`
   - `Pixels Per Unit = metadata.pixelsPerUnit`
   - `Filter Mode = Point` 或 `Bilinear`，取决于美术风格
   - `Compression = None` 或高质量压缩
3. 按 row/column 创建 sprite slices。
4. 根据 metadata 生成或更新 `AnimationClip`。
5. 可选生成 `AnimatorController`。

生成 skill 本身不强依赖 Unity 工程，避免资源生成流程被 Unity 版本、Editor API 或项目目录结构锁死。

---

## 六、改造后的流水线设计

### 6.1 总体流程

```text
输入请求
  ↓
准备 run 目录与 request.json
  ↓
生成 canonical base
  ↓
生成动作 row strip
  ↓
复制选中输出到 decoded/
  ↓
抽帧与透明背景处理
  ↓
检查帧与几何规格
  ↓
合成 atlas
  ↓
生成 metadata
  ↓
生成 contact sheet 与 GIF previews
  ↓
视觉 QA
  ↓
失败行最小修复
  ↓
输出 Unity-ready sprite package
```

### 6.2 视觉生成层

沿用 `hatch-pet` 的原则：

- 正常视觉生成仍走 `$imagegen`。
- base job 可以纯文本生成。
- row job 必须附带 canonical base。
- 如果有用户参考图，base 和 row 都要把参考图纳入上下文。
- 每个动作 row 单独生成，不用本地脚本伪造动作。

### 6.3 确定性处理层

从 `hatch-pet` 迁移并泛化以下脚本能力：

| 原脚本 | 改造方向 |
| --- | --- |
| `prepare_pet_run.py` | 改为 `prepare_sprite_run.py`，支持可配置 actions/cell/style |
| `extract_strip_frames.py` | 保留，增加可变 row/action 配置 |
| `inspect_frames.py` | 保留，检查透明、裁切、空帧、组件 |
| `compose_atlas.py` | 改为根据 metadata 动态合成 |
| `validate_atlas.py` | 改为读取 sprite contract |
| `make_contact_sheet.py` | 保留，显示 action 名、帧序 |
| `render_animation_previews.py` | 保留，按 action 输出 GIF |

`derive_running_left_from_running_right.py` 可以暂不迁移。只有当后续需要左右朝向移动，并且角色视觉设计适合镜像时，再泛化为：

```text
derive_direction_from_direction.py
```

---

## 七、Prompt 设计原则

### 7.1 Base Prompt

Base prompt 负责确定角色身份：

- 整体轮廓
- 头身比例
- 主色与辅助色
- 材质
- 脸部特征
- 属相特征
- 成长阶段特征
- 是否有固定道具或器官

禁止：

- 文字
- UI
- 背景场景
- 复杂地面阴影
- 与角色分离的漂浮装饰
- 过小的纹理和符号

### 7.2 Action Prompt

每个动作 prompt 只改变动作，不改变角色身份。

示例动作语义：

| 动作 | Prompt 重点 |
| --- | --- |
| `idle` | 呼吸、眨眼、轻微身体起伏 |
| `attack` | 明确出招动作，身体前压或挥击 |
| `cast` | 聚能、释放、收势，避免复杂特效 |
| `hit` | 受击后仰、压缩、恢复 |
| `faint` | 失去战斗力、倒下或低伏 |
| `move` | 步伐或漂浮移动，不使用速度线 |

特效第一版应保守。允许贴近身体的小型能量形变，不建议生成大范围粒子、光晕、烟尘、速度线或背景效果。

---

## 八、QA 标准

### 8.1 几何 QA

必须通过：

- atlas 尺寸符合 metadata。
- 每个 used cell 非空。
- unused cell 完全透明。
- 所有帧完整位于 cell 内。
- 透明像素无隐藏 RGB 残留。
- 没有白底、黑底、棋盘格背景。

### 8.2 角色一致性 QA

必须通过：

- 所有动作仍是同一只生灵。
- 轮廓、脸、材质、主色、器官、道具一致。
- 不出现额外角色。
- 不把参考图裁成碎片塞入 cell。
- 不因动作生成改变成长阶段或物种。

### 8.3 动作语义 QA

必须通过：

- `idle` 不应像攻击、移动或大幅表演。
- `attack` 应能看出攻击准备、攻击峰值、收势。
- `hit` 应能看出受击反馈。
- `faint` 应区别于 idle 和 hit。
- GIF 预览不应出现明显尺寸跳变、基线跳变、裁切或抽帧错误。

### 8.4 Unity 适配 QA

必须通过：

- pivot 位置合理，角色站立或漂浮基准稳定。
- PPU 与目标场景比例一致。
- 单帧静态显示时也可读。
- 循环动画首尾无明显突兀跳变。
- 非循环动画结束帧适合作为动作收束。

---

## 九、技术风险与应对

| 风险 | 影响 | 应对 |
| --- | --- | --- |
| 跨动作身份漂移 | 角色看起来像不同生物 | 强制 canonical base；失败行单独重生 |
| 动作帧像静态图平移 | 动画僵硬 | QA 检查姿态变化，不接受纯缩放/位移 |
| 特效污染透明背景 | 抽帧失败或有脏边 | 限制 detached effects，保守使用特效 |
| Unity pivot 不稳定 | 动画播放上下跳 | metadata 固定 pivot；必要时 stable slot 抽帧 |
| 多方向生成不一致 | 左右/前后像不同角色 | 第一版只做 side 或 front；多方向后置 |
| atlas 规格频繁变化 | Unity 导入脚本复杂 | 用 metadata 驱动，不硬编码 |
| AI 输出无法严格按格 | 抽帧失败 | 使用 layout guide + deterministic extraction |

---

## 十、建议实施路线

### 阶段 1：文档与合约

- 定义 `semon-sprite` skill 的输入 JSON。
- 定义 sprite atlas metadata。
- 明确第一版动作集。
- 明确 cell 尺寸与风格要求。

### 阶段 2：复制并泛化 hatch-pet

- 新建 skill 目录，不破坏原 `hatch-pet`。
- 将 `prepare_pet_run.py` 泛化为 `prepare_sprite_run.py`。
- 将固定 9 行状态改为 actions 配置。
- 将 Codex pet contract 改为 Semon sprite contract。

### 阶段 3：生成 MVP 资产

- 选 1 只测试生灵。
- 生成 `idle/attack/hit/faint`。
- 输出 atlas、metadata、contact sheet、GIF previews。
- 人工确认 Unity 可用性。

### 阶段 4：Unity 导入

- 编写 Unity Editor importer。
- 根据 metadata 自动切片。
- 自动生成 AnimationClip。
- 在 Unity 测试战斗场景中播放。

### 阶段 5：接入生灵模板

- 从 Semon 数据库或导出的 JSON 读取生灵字段。
- 自动生成视觉 brief。
- 批量生成生灵资产。
- 建立资产版本号与模板编号对应关系。

---

## 十一、推荐第一版规格

第一版建议保持克制：

```json
{
  "cellWidth": 192,
  "cellHeight": 192,
  "pixelsPerUnit": 100,
  "viewMode": "side",
  "maxWorkers": 2,
  "actions": [
    { "id": "idle", "frames": 6, "fps": 8, "loop": true },
    { "id": "attack", "frames": 6, "fps": 12, "loop": false },
    { "id": "hit", "frames": 3, "fps": 12, "loop": false },
    { "id": "faint", "frames": 5, "fps": 8, "loop": false }
  ]
}
```

推荐默认风格：

```text
清晰、完整身体、透明背景、游戏精灵、轮廓紧凑、色块明确、少量材质细节、无文字、无 UI、无场景背景。
```

如果 Unity 目标是 2D 回合制战斗，第一版不需要复杂骨骼动画。row-based sprite atlas 足够验证玩法与视觉方向。

---

## 十二、结论

`hatch-pet` 改造成 Semon 游戏精灵生成工具是可行的，而且基础很好。它已经解决了 AI 生成游戏资产时最容易失控的部分：一致性、切帧、透明背景、预览、验证与最小修复。

建议不要直接修改原 `hatch-pet`，而是新建 `semon-sprite` skill：

1. 保留原 skill 给 Codex pet 使用。
2. 抽象出可配置动作、cell、atlas、metadata。
3. 产物面向 Unity，而不是 Codex pet。
4. 第一版只做少量战斗动作，先跑通完整生成到 Unity 播放链路。

这条路线能最快验证“AI 生成生灵精灵资产”是否真的能进入游戏生产流，同时保留后续扩展到成长阶段、多方向、技能动画和批量生成的空间。
