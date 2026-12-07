# Semon Creature Visual Mapping

Use this guide when turning Semon creature data into sprite prompts.

## Field Mapping

| Semon field | Visual use |
| --- | --- |
| `名称` | Display name only; do not render text in sprites. |
| `形态` | Body plan, silhouette, local features, and growth variant. |
| `属相` | Palette, material, and motif direction. |
| `成长阶段` | Scale, complexity, threat level, and maturity. |
| `群类_物理` | Claws, horns, muscle, stance weight, striking limbs. |
| `群类_能量` | Energy core, glow-like material, crystalline or fluid motifs. |
| `群类_物甲` | Armor plates, shell, bark, stone, metal-like hard surfaces. |
| `群类_能抗` | Membranes, protective aura-like body material, crystal shielding. |
| `群类_敏捷` | Lean proportions, poised limbs, light silhouette, dynamic posture. |
| `群类_生存` | Sturdy volume, grounded pose, robust body. |
| `常用技巧` | Optional action flavor for `attack` or `cast`, never readable text. |

## Element Motifs

- 水: fluid forms, translucent fins, droplets attached to body, blue/teal accents.
- 木: leaves, bark, vines attached to body, green/olive accents.
- 火: ember-like markings, warm palette, flame-shaped silhouette parts attached to body.
- 土: stone, clay, compact grounded forms, ochre/gray accents.
- 金: metallic plates, polished edges, gold/silver accents.
- 气: airy ribbons attached to body, pale cyan/white accents, light posture.
- 雷: angular markings, charged horns or tail tips, yellow/violet accents.
- 冰: crystalline facets, frosty material, pale blue/white accents.
- 虫: chitin, antennae, segmented body, readable insect traits.
- 岩: rugged rock plates, heavy silhouette, slate/brown-gray accents.
- 毒: warning colors, sacs, spines, purple/green accents.
- 斗: strong limbs, martial stance, red/orange accents.
- 普: natural creature features with balanced palette and simple silhouette.

## Growth Stages

- 蛋: egg-like or cocoon-like, minimal limbs, very simple animation.
- 幼: small, rounder, cute, oversized head or eyes, simple markings.
- 青: more defined body, clearer combat posture, moderate details.
- 熟: mature, stable proportions, stronger silhouette, readable power source.
- 巅: elite form, more complex silhouette, stronger material contrast, still readable at cell size.

## Prompt Safety

Never request logos, UI screenshots, readable text, labels, complex scenery, detached particles, floor shadows, speed lines, motion blur, or background effects. All visual motifs should be part of the creature body or tightly attached to it.
