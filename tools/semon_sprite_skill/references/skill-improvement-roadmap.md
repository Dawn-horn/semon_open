# Semon Sprite Skill Improvement Roadmap

Use this roadmap when the user asks how to expand or polish `semon-sprite` itself. Keep the near-term work focused on the skill pipeline, not external API servers, database automation, web dashboards, or Unity editor plugins.

## Current Priority

The main goal is to make the skill reliably produce clean, readable, game-ready creature sprites:

1. Stronger prompt templates.
2. More precise action definitions.
3. Better cutout and chroma cleanup.
4. Better QA reports.
5. Faster smallest-scope repair.
6. Clearer usage docs for repeated generation.

External integrations are useful later, but they should not drive the first polishing pass.

## P0: Usage And Prompt Quality

Improve the everyday request path so the user can ask for a creature naturally and still get consistent output.

- Add request examples for common styles: pixel art, painterly, toy-like, chibi battle sprite.
- Add style presets with concrete rules, especially for pixel art.
- Add negative prompt blocks that strongly reject text, scenery, shadows, particles, detached effects, speed lines, and white backgrounds.
- Add a canonical identity checklist before generating action rows.
- Add short repair prompt templates for common failures.

Recommended first examples:

```text
Generate a pixel-art water youngling with idle/attack/hit/faint.
Repair only attack: remove detached effects and keep the body inside every cell.
Regenerate hit only: keep the same creature identity and reduce baseline popping.
```

## P1: Action Semantics

The skill should define each action well enough that generated rows are visually distinct and useful in combat.

Keep the default MVP:

```text
idle / attack / hit / faint
```

Add next:

```text
cast
```

Do not add many actions at once. `cast` is the best next action because Semon needs a clear difference between normal attack and skill release.

Action rules:

- `idle`: readable breathing, blink, hover, or subtle material motion.
- `attack`: body-driven strike, lunge, bite, tackle, claw, or tail hit.
- `cast`: energy gathers close to the body, then releases from a body part; avoid large loose VFX.
- `hit`: recoil, squash, flinch, or compressed pose.
- `faint`: loss of battle posture, collapse, dimming, or droop.

## P2: Cutout And Cleanup

Prioritize the problems already seen in testing:

- Magenta or green chroma fringe.
- Dirty transparent pixels.
- White or gray background residue.
- Semi-transparent halos.
- Cropped frame edges.
- Small detached droplets, sparks, dust, or magic bits.

The compose script should continue to improve automatic cleanup, but visual repair is still required when the generated art has detached objects or wrong body motion.

## P3: QA Report

Upgrade validation from basic geometry checks to a useful art QA report.

Useful checks:

- Count key-color fringe pixels.
- Count nonzero RGB under fully transparent pixels.
- Detect empty used cells.
- Detect nontransparent unused cells.
- Compare bounding boxes frame to frame.
- Flag extreme baseline jumps.
- Flag very small disconnected components.
- Report per-action warnings in `qa_report.json`.

Current baseline:

- `validate_sprite_atlas.py` writes `final/qa_report.json`.
- The report includes per-frame alpha bbox, possible key-fringe pixels, tiny connected components, action-level baseline jump warnings, and action-level center drift warnings.
- `validate_sprite_atlas.py` also writes `final/repair-notes.md` with action-level repair guidance that can be paired with `prompts/repair-<action>.md`.
- Treat the report as repair guidance, not as a replacement for checking the contact sheet and GIF previews.

The report should be direct enough to become a repair note, for example:

```text
attack: frame 3 has detached component at top-right; regenerate attack only with no loose effects.
idle: baseline jumps by 18 px; regenerate idle with stable feet/body anchor.
```

## P4: Repair Flow

The skill should make repair cheap and local.

Preferred repair order:

1. Inspect `qa/contact-sheet.png`.
2. Inspect the failing `qa/previews/<action>.gif`.
3. Regenerate only `decoded/<action>.png`.
4. Recompose atlas.
5. Rerun validation, contact sheet, and previews.

Avoid full regeneration unless the base identity is wrong.

## P5: Documentation

Add a compact user guide to the project docs after the skill behavior is stable.

It should explain:

- What inputs the user should provide.
- What files the skill creates.
- How to judge contact sheets and GIF previews.
- How to request a repair.
- What is considered acceptable for Semon combat sprites.

## Deferred

These are useful, but not the current focus:

- Reading directly from `shengling.db` / creature template databases.
- Public HTTP generation endpoints.
- Unity editor importer.
- Web management page.
- Batch generation for every growth stage.
- Multi-direction sprites.

Only start these after the core skill reliably creates and repairs clean sprites.
