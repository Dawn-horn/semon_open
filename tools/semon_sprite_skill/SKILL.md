---
name: semon-sprite
description: Generate, process, QA, and package Unity-ready 2D sprite atlases for Semon creature assets from creature descriptions, Semon creature template fields, reference art, or generated images. Use when Codex needs to create or repair row-based game sprite sheets, Unity sprite metadata, battle animation rows such as idle/attack/hit/faint/cast/move, contact sheets, GIF previews, or a repeatable AI-assisted creature sprite workflow for the Semon game.
---

# Semon Sprite

## Overview

Create Unity-ready sprite packages for Semon creatures. This skill adapts the hatch-pet production pattern to game assets: create a canonical creature look, generate action row strips, process them into a transparent row-based atlas, validate geometry, produce contact sheets and GIF previews, and repair only failing action rows.

Use this skill for Semon creature sprites, battle sprites, generated sprite atlases, Unity slicing metadata, and repair/QA of generated row strips. For detailed specs, read:

- `references/unity-sprite-contract.md` when choosing atlas, metadata, pivot, PPU, or Unity import behavior.
- `references/semon-creature-visuals.md` when mapping Semon creature fields such as element, growth stage, form, and combat stats into visual prompts.
- `references/skill-improvement-roadmap.md` when improving this skill itself, extending action rows, QA checks, repair flow, prompt quality, or usage docs.

## MVP Contract

Default to a conservative first-pass contract unless the user provides stronger art direction:

- Cell: `192x192`.
- View: side-facing battle sprite.
- Actions: `idle`, `attack`, `hit`, `faint`.
- Frames: `idle=6`, `attack=6`, `hit=3`, `faint=5`.
- Output: atlas PNG/WebP, metadata JSON, contact sheet, GIF previews, validation JSON, QA report JSON, repair notes.

Keep first runs small. Improve the skill's sprite quality, action semantics, QA, and repair loop before adding external API features, database automation, Unity editor tooling, directional views, or growth-stage batch generation.

## Workflow

1. Prepare the run:

```bash
python scripts/prepare_sprite_run.py \
  --creature-id "<id>" \
  --display-name "<name>" \
  --description "<one sentence creature description>" \
  --output-dir "<absolute run dir>"
```

Use `--actions "idle:6:8:true,attack:6:12:false,hit:3:12:false,faint:5:8:false"` to override actions. Use `--cell-width`, `--cell-height`, `--pixels-per-unit`, and `--pivot-x/--pivot-y` to match the Unity project.

Use `--style-preset pixel`, `--style-preset painterly`, `--style-preset chibi`, or `--style-preset toy` to start from a stable art direction. Add `--style-notes` only for creature-specific art direction.

2. Generate the base and row strips with `$imagegen`.

Use concise prompts from the run's `prompts/` folder. The base image establishes the creature identity. Every action row must use the canonical base and any user references as grounding images. Do not locally draw or synthesize missing action rows.

Expected selected visual outputs:

```text
run/decoded/base.png
run/decoded/idle.png
run/decoded/attack.png
run/decoded/hit.png
run/decoded/faint.png
```

Each action row strip should contain the requested frame count laid out horizontally on the run's chroma background. The deterministic scripts can resize a row strip to the expected grid, but they cannot fix identity drift, wrong action semantics, clipped bodies, or copied guide marks.

3. Compose and validate the sprite package:

```bash
python scripts/compose_sprite_atlas.py --run-dir "<absolute run dir>"
python scripts/validate_sprite_atlas.py --run-dir "<absolute run dir>"
python scripts/make_sprite_contact_sheet.py --run-dir "<absolute run dir>"
python scripts/render_sprite_previews.py --run-dir "<absolute run dir>"
```

4. Visually QA the final outputs:

- `qa/contact-sheet.png`
- `qa/previews/*.gif`
- `final/<creature-id>_metadata.json`
- `final/validation.json`
- `final/qa_report.json`
- `final/repair-notes.md`

Accept only if the same creature identity, style, palette, silhouette, and materials hold across all actions; action semantics are readable; no frames are blank, cropped, white-backed, or filled with detached effects; and preview GIFs do not show unintended size or baseline popping.

5. Repair the smallest failing scope.

If one action fails, regenerate only that action row using the same canonical base, the failed row, `prompts/repair-<action>.md`, and the QA note. Replace `decoded/<action>.png`, then rerun compose, validate, contact sheet, and previews.

## Visual Rules

- Preserve the same creature identity across all rows.
- Use transparent-capable output with clean chroma-key extraction.
- Keep the whole creature inside each cell with stable scale and baseline.
- Avoid text, UI, labels, speech bubbles, logos, guide marks, scenery, white backgrounds, black backgrounds, checkerboards, and detached decorative effects.
- Prefer clear pose changes over particles, speed lines, smoke, dust, glow, blur, floor shadows, or large magic effects.
- Keep details large enough to read inside one cell.

Action guidance:

- `idle`: calm breathing, blink, tiny hover, or subtle material motion.
- `attack`: wind-up, strike peak, and return; avoid excessive scene effects.
- `cast`: gather and release energy close to the body; no text or UI symbols.
- `hit`: compressed or recoiling body pose; no floating punctuation.
- `faint`: clear loss of battle posture; distinct from idle and hit.
- `move`: readable locomotion or hover drift; avoid speed lines and dust.

## Scripts

All script paths below are relative to this skill directory:

- `scripts/prepare_sprite_run.py`: create request, jobs, prompts, and layout guide images.
- `scripts/compose_sprite_atlas.py`: chroma-key row strips, normalize row size, compose atlas, and write metadata.
- `scripts/validate_sprite_atlas.py`: verify atlas geometry, transparency, used cells, and metadata consistency.
- `scripts/validate_sprite_atlas.py` also writes `final/qa_report.json` with per-frame bbox, key-fringe, tiny-component, baseline, and center-drift warnings, plus `final/repair-notes.md` with action-level repair guidance.
- `scripts/make_sprite_contact_sheet.py`: make a readable review sheet.
- `scripts/render_sprite_previews.py`: make per-action GIF previews.

The scripts own deterministic raster and metadata processing only. They do not replace visual generation and should not be used to fake action art.

## Output Layout

```text
run/
  request.json
  sprite-jobs.json
  prompts/
  references/layout-guides/
  decoded/
  final/
    <creature-id>_atlas.png
    <creature-id>_atlas.webp
    <creature-id>_metadata.json
    validation.json
    qa_report.json
    repair-notes.md
  qa/
    contact-sheet.png
    previews/*.gif
```

When a Unity project exists, copy or emit `final/` assets into `Assets/GeneratedSprites/<creature-id>/` and use the metadata to slice sprites and create animation clips.
