#!/usr/bin/env python3
import argparse
import json
import re
from pathlib import Path

from PIL import Image, ImageDraw


DEFAULT_ACTIONS = "idle:6:8:true,attack:6:12:false,hit:3:12:false,faint:5:8:false"
DEFAULT_CHROMA = "#00ff7f"

STYLE_PRESETS = {
    "default": "Unity-ready 2D game sprite, compact readable full body, clean silhouette.",
    "pixel": (
        "pixel art game sprite, crisp silhouette, limited readable palette, no anti-aliased haze, "
        "large clustered details, clean edges suitable for Point filtering"
    ),
    "painterly": (
        "hand-painted 2D game sprite, clean readable shape, controlled brush detail, compact body, "
        "soft material variation without loose background effects"
    ),
    "chibi": (
        "chibi battle sprite, compact cute proportions, oversized head or eyes if appropriate, "
        "simple readable body language, clean silhouette"
    ),
    "toy": (
        "small toy-like collectible creature sprite, simple materials, chunky readable forms, "
        "clean silhouette, no realistic scene lighting"
    ),
}

NEGATIVE_RULES = (
    "No readable text, logos, UI, labels, speech bubbles, scenery, props not attached to the creature, "
    "floor shadows, cast shadows, checkerboards, guide marks, frame boxes, speed lines, motion blur, "
    "dust clouds, smoke, glow fields, loose droplets, loose sparks, loose magic particles, or white/black/gray background."
)

IDENTITY_RULES = (
    "Preserve the exact same species, face, body plan, markings, palette, materials, proportions, "
    "and attached body features across every frame."
)


def slugify(value: str) -> str:
    value = value.strip().lower()
    value = re.sub(r"[^a-z0-9]+", "-", value)
    value = re.sub(r"-+", "-", value).strip("-")
    return value or "semon-creature"


def parse_bool(value: str) -> bool:
    return value.strip().lower() in {"1", "true", "yes", "y", "loop"}


def parse_actions(spec: str):
    actions = []
    for index, chunk in enumerate(spec.split(",")):
        parts = [p.strip() for p in chunk.split(":")]
        if len(parts) not in {2, 3, 4}:
            raise SystemExit(f"Invalid action spec: {chunk}")
        action = {
            "id": slugify(parts[0]),
            "frames": int(parts[1]),
            "fps": int(parts[2]) if len(parts) >= 3 else 8,
            "loop": parse_bool(parts[3]) if len(parts) >= 4 else False,
            "row": index,
        }
        if action["frames"] <= 0:
            raise SystemExit(f"Action must have at least one frame: {chunk}")
        actions.append(action)
    if not actions:
        raise SystemExit("At least one action is required")
    return actions


def hex_to_rgb(value: str):
    value = value.lstrip("#")
    if len(value) != 6:
        raise SystemExit(f"Expected #RRGGBB chroma color, got {value}")
    return tuple(int(value[i : i + 2], 16) for i in (0, 2, 4))


def write_layout_guide(path: Path, action, cell_width: int, cell_height: int, chroma_rgb):
    width = action["frames"] * cell_width
    image = Image.new("RGB", (width, cell_height), chroma_rgb)
    draw = ImageDraw.Draw(image)
    guide_color = (255, 255, 255)
    center_color = (20, 20, 20)
    for frame in range(action["frames"]):
        x0 = frame * cell_width
        x1 = x0 + cell_width - 1
        draw.rectangle([x0, 0, x1, cell_height - 1], outline=guide_color, width=2)
        draw.line([x0 + cell_width // 2, 0, x0 + cell_width // 2, cell_height - 1], fill=center_color)
        draw.line([x0, int(cell_height * 0.85), x1, int(cell_height * 0.85)], fill=center_color)
    image.save(path)


def resolve_style(style_preset: str, style_notes: str) -> str:
    preset = STYLE_PRESETS.get(style_preset, STYLE_PRESETS["default"])
    extra = style_notes.strip()
    return f"{preset}. {extra}" if extra else preset


def prompt_for_base(display_name: str, description: str, style_notes: str, chroma: str):
    return f"""Generate the canonical Semon creature sprite reference.

Creature: {display_name}
Description: {description}
Style notes: {style_notes}

Create one centered full-body creature on a flat chroma background {chroma}. Preserve readable proportions and large details suitable for small battle sprites.

Identity rules: {IDENTITY_RULES}
Negative rules: {NEGATIVE_RULES}
"""


def prompt_for_action(display_name: str, description: str, action, style_notes: str, chroma: str, cell_width: int, cell_height: int):
    action_id = action["id"]
    action_notes = {
        "idle": "calm breathing, blink, tiny hover, or subtle material motion; no attack or travel.",
        "attack": "clear wind-up, strike peak, and return pose; keep effects minimal and attached to the body.",
        "cast": "gather and release energy close to the body; no UI symbols, text, or detached particles.",
        "hit": "compressed or recoiling body pose, then partial recovery; no floating punctuation.",
        "faint": "clear loss of battle posture or collapse, distinct from idle and hit.",
        "move": "readable locomotion or hover drift without speed lines, dust, floor shadows, or motion blur.",
        "defend": "guarding or bracing posture, protective body language, no large detached shield effects.",
    }.get(action_id, "make the action readable while preserving the exact same creature identity.")
    width = action["frames"] * cell_width
    return f"""Generate one horizontal Semon sprite action row.

Creature: {display_name}
Description: {description}
Action: {action_id}
Action guidance: {action_notes}
Frame count: {action["frames"]}
Expected strip size: {width}x{cell_height}, arranged as {action["frames"]} frames of {cell_width}x{cell_height}.
Style notes: {style_notes or "Unity-ready 2D game sprite, compact readable full body, clean silhouette."}

Use the canonical base image as the identity source. Place the row on a flat chroma background {chroma}.

Identity rules: {IDENTITY_RULES}
Negative rules: {NEGATIVE_RULES}
"""


def repair_prompt(display_name: str, description: str, action, style_notes: str, chroma: str):
    action_id = action["id"]
    return f"""Repair only the `{action_id}` action row for this Semon creature.

Creature: {display_name}
Description: {description}
Action to repair: {action_id}
Frame count: {action["frames"]}
Style notes: {style_notes}
Background: flat chroma {chroma}

Use the canonical base image and the previous failed `{action_id}` row as references. Regenerate only this action row; do not redesign the creature.

Repair goals:
- Remove dirty background residue, chroma fringe, halos, and white/gray backing.
- Remove detached effects such as loose particles, droplets, sparks, dust, smoke, or speed lines.
- Keep the full body inside every frame.
- Keep scale, baseline, palette, markings, materials, and face consistent.
- Make the action readable through body pose changes, not scene effects.

Identity rules: {IDENTITY_RULES}
Negative rules: {NEGATIVE_RULES}
"""


def main():
    parser = argparse.ArgumentParser(description="Prepare a Semon sprite generation run.")
    parser.add_argument("--creature-id", default="")
    parser.add_argument("--display-name", default="")
    parser.add_argument("--description", default="A compact Semon creature for Unity battle sprites.")
    parser.add_argument("--output-dir", required=True)
    parser.add_argument("--actions", default=DEFAULT_ACTIONS)
    parser.add_argument("--cell-width", type=int, default=192)
    parser.add_argument("--cell-height", type=int, default=192)
    parser.add_argument("--pixels-per-unit", type=int, default=100)
    parser.add_argument("--pivot-x", type=float, default=0.5)
    parser.add_argument("--pivot-y", type=float, default=0.15)
    parser.add_argument("--chroma", default=DEFAULT_CHROMA)
    parser.add_argument("--style-preset", choices=sorted(STYLE_PRESETS.keys()), default="default")
    parser.add_argument("--style-notes", default="")
    parser.add_argument("--force", action="store_true")
    args = parser.parse_args()

    display_name = args.display_name.strip() or args.creature_id.strip() or "Semon Creature"
    creature_id = slugify(args.creature_id or display_name)
    run_dir = Path(args.output_dir).resolve()
    if run_dir.exists() and any(run_dir.iterdir()) and not args.force:
        raise SystemExit(f"Output directory is not empty; use --force to reuse it: {run_dir}")

    actions = parse_actions(args.actions)
    chroma_rgb = hex_to_rgb(args.chroma)
    style_notes = resolve_style(args.style_preset, args.style_notes)

    for subdir in ["prompts", "decoded", "final", "qa/previews", "references/layout-guides"]:
        (run_dir / subdir).mkdir(parents=True, exist_ok=True)

    request = {
        "id": creature_id,
        "displayName": display_name,
        "description": args.description,
        "cellWidth": args.cell_width,
        "cellHeight": args.cell_height,
        "pixelsPerUnit": args.pixels_per_unit,
        "pivot": {"x": args.pivot_x, "y": args.pivot_y},
        "chroma": args.chroma,
        "stylePreset": args.style_preset,
        "styleNotes": style_notes,
        "actions": actions,
    }
    (run_dir / "request.json").write_text(json.dumps(request, ensure_ascii=False, indent=2), encoding="utf-8")

    jobs = []
    base_prompt = run_dir / "prompts" / "base.md"
    base_prompt.write_text(prompt_for_base(display_name, args.description, style_notes, args.chroma), encoding="utf-8")
    jobs.append({
        "id": "base",
        "kind": "base",
        "status": "pending",
        "promptFile": "prompts/base.md",
        "inputImages": [],
        "outputPath": "decoded/base.png",
    })

    for action in actions:
        guide_path = run_dir / "references" / "layout-guides" / f"{action['id']}.png"
        write_layout_guide(guide_path, action, args.cell_width, args.cell_height, chroma_rgb)
        prompt_path = run_dir / "prompts" / f"{action['id']}.md"
        prompt_path.write_text(
            prompt_for_action(display_name, args.description, action, style_notes, args.chroma, args.cell_width, args.cell_height),
            encoding="utf-8",
        )
        repair_path = run_dir / "prompts" / f"repair-{action['id']}.md"
        repair_path.write_text(
            repair_prompt(display_name, args.description, action, style_notes, args.chroma),
            encoding="utf-8",
        )
        jobs.append({
            "id": action["id"],
            "kind": "action-row",
            "status": "pending",
            "dependsOn": ["base"],
            "promptFile": f"prompts/{action['id']}.md",
            "inputImages": [
                {"path": "decoded/base.png", "role": "canonical-base"},
                {"path": f"references/layout-guides/{action['id']}.png", "role": "layout-guide"},
            ],
            "outputPath": f"decoded/{action['id']}.png",
            "frames": action["frames"],
            "row": action["row"],
        })

    (run_dir / "sprite-jobs.json").write_text(json.dumps({"jobs": jobs}, ensure_ascii=False, indent=2), encoding="utf-8")
    print(f"run_dir={run_dir}")
    print(f"request={run_dir / 'request.json'}")
    print(f"jobs={run_dir / 'sprite-jobs.json'}")


if __name__ == "__main__":
    main()
