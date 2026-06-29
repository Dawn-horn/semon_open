# Unity Sprite Contract

Use this contract when generating or validating Semon sprite packages for Unity.

## Atlas

The MVP atlas is row-based:

```text
atlas_width = max(action.frames) * cell_width
atlas_height = action_count * cell_height
```

Each row maps to one action. Frames start at column 0. Unused cells after an action's final frame must be fully transparent.

Recommended first-pass values:

- `cellWidth`: `192`
- `cellHeight`: `192`
- `pixelsPerUnit`: `100`
- `pivot`: `{ "x": 0.5, "y": 0.15 }`
- `filterMode`: `Bilinear` for painterly/sticker/toy styles, `Point` for pixel art
- `compression`: none or high quality during iteration

## Metadata

Write metadata beside the atlas:

```json
{
  "id": "creature-id",
  "displayName": "Creature Name",
  "cellWidth": 192,
  "cellHeight": 192,
  "pixelsPerUnit": 100,
  "pivot": { "x": 0.5, "y": 0.15 },
  "atlas": "creature-id_atlas.png",
  "animations": [
    { "name": "idle", "row": 0, "frames": 6, "fps": 8, "loop": true }
  ]
}
```

Unity importer responsibilities:

1. Read metadata.
2. Set texture import mode to multiple sprites.
3. Slice `cellWidth x cellHeight` rectangles by animation row and frame column.
4. Apply pivot to every sprite.
5. Create or update `AnimationClip` assets using `fps` and `loop`.

## QA Checks

- Exact atlas dimensions match metadata.
- Used cells are non-empty.
- Unused cells are transparent.
- Transparent pixels have zero RGB residue when exported.
- Per-action GIFs do not show unintended size or baseline popping.
- Pivot feels stable when animation loops in Unity.
