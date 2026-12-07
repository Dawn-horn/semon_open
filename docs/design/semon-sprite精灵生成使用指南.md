# semon-sprite 精灵生成使用指南

这份指南说明如何使用 `semon-sprite` skill 生成、检查、修复 Semon 生灵战斗精灵。当前重点是把精灵流水线做稳，不把 API、数据库自动读取、Unity 插件作为近期主线。

## 适用场景

用它来生成一只生灵的 2D 战斗精灵：

- 默认动作：`idle / attack / hit / faint`
- 默认格子：`192x192`
- 默认输出：atlas、metadata、contact sheet、GIF 预览、QA 报告、修复建议
- 推荐第一版风格：像素风 `--style-preset pixel`

## 基本流程

先准备 run 目录：

```powershell
python "C:\Users\A1499\.codex\skills\semon-sprite\scripts\prepare_sprite_run.py" `
  --creature-id "chaomo-youngling" `
  --display-name "潮沫幼灵" `
  --description "原创水系幼体，圆润水滴身形，短小鳍状手足，额头浅青色潮泡核心，警觉轻盈。" `
  --style-preset pixel `
  --output-dir "D:\2024 fa fan\About-5.26\semon\generated_sprites\chaomo-youngling_pixel_mvp"
```

然后用生成出的 prompt 创建图片：

```text
prompts/base.md
prompts/idle.md
prompts/attack.md
prompts/hit.md
prompts/faint.md
```

把图片放到：

```text
decoded/base.png
decoded/idle.png
decoded/attack.png
decoded/hit.png
decoded/faint.png
```

每个动作图片应该是一整行动画帧，横向排列，背景使用 run 中指定的 chroma 色。

## 合成与检查

图片准备好以后运行：

```powershell
python "C:\Users\A1499\.codex\skills\semon-sprite\scripts\compose_sprite_atlas.py" --run-dir "<run目录>" --remove-key-fringe --fringe-strength 120
python "C:\Users\A1499\.codex\skills\semon-sprite\scripts\validate_sprite_atlas.py" --run-dir "<run目录>"
python "C:\Users\A1499\.codex\skills\semon-sprite\scripts\make_sprite_contact_sheet.py" --run-dir "<run目录>"
python "C:\Users\A1499\.codex\skills\semon-sprite\scripts\render_sprite_previews.py" --run-dir "<run目录>"
```

重点查看：

```text
qa/contact-sheet.png
qa/previews/*.gif
final/validation.json
final/qa_report.json
final/repair-notes.md
```

## 通过标准

一套精灵可以接受，至少要满足：

- 每个动作都是同一只生灵，没有换脸、换体型、换材质。
- 每帧主体都在格子内，没有裁切。
- 背景透明干净，没有明显紫边、绿边、白边、灰边。
- 动作含义清楚：idle 是待机，attack 是攻击，hit 是受击，faint 是倒下。
- 没有散落的水滴、火花、烟、尘、速度线、文字、UI、影子、场景物。
- GIF 播放时没有不自然的基线跳动或尺寸跳动。

## 局部修复

如果只有某个动作坏了，不要整只重做。只修对应动作。

例如 attack 有散碎特效：

```text
查看 final/repair-notes.md
使用 prompts/repair-attack.md
重新生成 decoded/attack.png
重新运行 compose / validate / contact sheet / previews
```

常见问题对应处理：

| 问题 | 处理 |
| --- | --- |
| 紫边/绿边 | 先用 `--remove-key-fringe --fringe-strength 120` 重新合成 |
| 白边/灰边 | 重新生成该动作，强调 flat chroma background |
| 散碎特效 | 重新生成该动作，强调 no detached particles/effects |
| 身体跳动太大 | 重新生成该动作，强调 stable baseline and centered body |
| 身份漂移 | 用 base 图作为强参考，只重做漂移动作 |
| base 本身不对 | 重新生成 base，再重做全部动作 |

## 下一步建议

当前先维持默认四动作。等这条流程稳定后，再加 `cast` 动作，用于区分普通攻击和技能释放。
