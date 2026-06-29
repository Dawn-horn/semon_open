# Semon Sprite Repair Notes

Use these notes with `prompts/repair-<action>.md` and regenerate only the failing action row.

## Action Repair Notes

### idle

- Clean possible chroma fringe in frames: 3.

Suggested workflow:
- Use `prompts/repair-idle.md`.
- Replace `decoded/idle.png`.
- Rerun compose, validate, contact sheet, and previews.

### hit

- Regenerate this row with the creature centered more consistently in each frame.
- Clean possible chroma fringe in frames: 0.

Suggested workflow:
- Use `prompts/repair-hit.md`.
- Replace `decoded/hit.png`.
- Rerun compose, validate, contact sheet, and previews.

### faint

- Regenerate this row with the creature centered more consistently in each frame.

Suggested workflow:
- Use `prompts/repair-faint.md`.
- Replace `decoded/faint.png`.
- Rerun compose, validate, contact sheet, and previews.
