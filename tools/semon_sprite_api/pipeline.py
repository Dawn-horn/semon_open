from __future__ import annotations

import base64
import json
import re
from dataclasses import dataclass
from pathlib import Path
from typing import Any

from PIL import Image, ImageDraw, ImageFont


DEFAULT_ACTIONS = [
    {"id": "idle", "frames": 6, "fps": 8, "loop": True, "row": 0},
    {"id": "attack", "frames": 6, "fps": 12, "loop": False, "row": 1},
    {"id": "hit", "frames": 3, "fps": 12, "loop": False, "row": 2},
    {"id": "faint", "frames": 5, "fps": 8, "loop": False, "row": 3},
]


def slugify(value: str) -> str:
    value = value.strip().lower()
    value = re.sub(r"[^a-z0-9]+", "-", value)
    value = re.sub(r"-+", "-", value).strip("-")
    return value or "semon-creature"


def hex_to_rgb(value: str) -> tuple[int, int, int]:
    value = value.lstrip("#")
    if len(value) != 6:
        raise ValueError(f"Expected #RRGGBB color, got {value}")
    return tuple(int(value[i : i + 2], 16) for i in (0, 2, 4))


def normalize_actions(actions: list[dict[str, Any]] | None) -> list[dict[str, Any]]:
    source = actions or DEFAULT_ACTIONS
    result = []
    for row, action in enumerate(source):
        action_id = slugify(str(action.get("id", f"action-{row}")))
        frames = int(action.get("frames", 1))
        if frames <= 0:
            raise ValueError(f"Action {action_id} must have at least one frame")
        result.append(
            {
                "id": action_id,
                "frames": frames,
                "fps": int(action.get("fps", 8)),
                "loop": bool(action.get("loop", False)),
                "row": row,
            }
        )
    return result


def prompt_for_base(request: dict[str, Any]) -> str:
    return f"""Generate the canonical Semon creature sprite reference.

Creature: {request["displayName"]}
Description: {request.get("description", "")}
Style notes: {request.get("styleNotes") or "Unity-ready 2D game sprite, compact readable full body."}

Create one centered full-body creature on a flat chroma background {request["chroma"]}. No text, logos, UI, scenery, shadows, detached effects, or background objects.
"""


def prompt_for_action(request: dict[str, Any], action: dict[str, Any]) -> str:
    cell_w = int(request["cellWidth"])
    cell_h = int(request["cellHeight"])
    width = int(action["frames"]) * cell_w
    return f"""Generate one horizontal Semon sprite action row.

Creature: {request["displayName"]}
Description: {request.get("description", "")}
Action: {action["id"]}
Frame count: {action["frames"]}
Expected strip size: {width}x{cell_h}, arranged as {action["frames"]} frames of {cell_w}x{cell_h}.
Style notes: {request.get("styleNotes") or "Unity-ready 2D game sprite, compact readable full body."}

Use the canonical base image as the identity source. Keep the same species, face, markings, palette, materials, proportions, and props in every frame. Put the row on a flat chroma background {request["chroma"]}. Do not include visible frame boxes, guide lines, text, UI, scenery, floor shadows, speed lines, dust, blur, detached particles, or copied guide marks.
"""


def write_layout_guide(path: Path, action: dict[str, Any], cell_w: int, cell_h: int, chroma: tuple[int, int, int]) -> None:
    image = Image.new("RGB", (int(action["frames"]) * cell_w, cell_h), chroma)
    draw = ImageDraw.Draw(image)
    for frame in range(int(action["frames"])):
        x0 = frame * cell_w
        x1 = x0 + cell_w - 1
        draw.rectangle([x0, 0, x1, cell_h - 1], outline=(255, 255, 255), width=2)
        draw.line([x0 + cell_w // 2, 0, x0 + cell_w // 2, cell_h - 1], fill=(20, 20, 20))
        draw.line([x0, int(cell_h * 0.85), x1, int(cell_h * 0.85)], fill=(20, 20, 20))
    image.save(path)


def create_run(root: Path, payload: dict[str, Any]) -> dict[str, Any]:
    display_name = str(payload.get("displayName") or payload.get("creatureId") or "Semon Creature")
    creature_id = slugify(str(payload.get("creatureId") or display_name))
    run_id = slugify(str(payload.get("runId") or creature_id))
    run_dir = (root / run_id).resolve()
    if root.resolve() not in run_dir.parents and run_dir != root.resolve():
        raise ValueError("Run id resolves outside API root")
    run_dir.mkdir(parents=True, exist_ok=True)
    for sub in ["prompts", "decoded", "final", "qa/previews", "references/layout-guides"]:
        (run_dir / sub).mkdir(parents=True, exist_ok=True)

    actions = normalize_actions(payload.get("actions"))
    request = {
        "id": creature_id,
        "runId": run_id,
        "displayName": display_name,
        "description": str(payload.get("description") or ""),
        "cellWidth": int(payload.get("cellWidth", 192)),
        "cellHeight": int(payload.get("cellHeight", 192)),
        "pixelsPerUnit": int(payload.get("pixelsPerUnit", 100)),
        "pivot": payload.get("pivot") or {"x": 0.5, "y": 0.15},
        "chroma": str(payload.get("chroma") or "#ff00ff"),
        "styleNotes": str(payload.get("styleNotes") or ""),
        "actions": actions,
    }
    chroma = hex_to_rgb(request["chroma"])
    (run_dir / "request.json").write_text(json.dumps(request, ensure_ascii=False, indent=2), encoding="utf-8")
    (run_dir / "prompts" / "base.md").write_text(prompt_for_base(request), encoding="utf-8")

    jobs = [
        {
            "id": "base",
            "kind": "base",
            "status": "pending",
            "promptFile": "prompts/base.md",
            "outputPath": "decoded/base.png",
        }
    ]
    for action in actions:
        action_id = action["id"]
        guide_path = run_dir / "references" / "layout-guides" / f"{action_id}.png"
        write_layout_guide(guide_path, action, request["cellWidth"], request["cellHeight"], chroma)
        prompt_file = run_dir / "prompts" / f"{action_id}.md"
        prompt_file.write_text(prompt_for_action(request, action), encoding="utf-8")
        jobs.append(
            {
                "id": action_id,
                "kind": "action-row",
                "status": "pending",
                "dependsOn": ["base"],
                "promptFile": f"prompts/{action_id}.md",
                "outputPath": f"decoded/{action_id}.png",
                "frames": action["frames"],
                "row": action["row"],
            }
        )
    (run_dir / "sprite-jobs.json").write_text(json.dumps({"jobs": jobs}, ensure_ascii=False, indent=2), encoding="utf-8")
    return run_status(root, run_id)


def run_status(root: Path, run_id: str) -> dict[str, Any]:
    run_dir = safe_run_dir(root, run_id)
    request_path = run_dir / "request.json"
    if not request_path.exists():
        raise FileNotFoundError("Run not found")
    request = json.loads(request_path.read_text(encoding="utf-8"))
    decoded = sorted(p.name for p in (run_dir / "decoded").glob("*.png"))
    final = sorted(str(p.relative_to(run_dir)).replace("\\", "/") for p in (run_dir / "final").glob("*") if p.is_file())
    qa = sorted(str(p.relative_to(run_dir)).replace("\\", "/") for p in (run_dir / "qa").rglob("*") if p.is_file())
    return {"runId": run_id, "runDir": str(run_dir), "request": request, "decoded": decoded, "final": final, "qa": qa}


def safe_run_dir(root: Path, run_id: str) -> Path:
    run_dir = (root / slugify(run_id)).resolve()
    if root.resolve() not in run_dir.parents and run_dir != root.resolve():
        raise ValueError("Run id resolves outside API root")
    return run_dir


def save_asset(root: Path, run_id: str, slot: str, content_base64: str) -> dict[str, Any]:
    run_dir = safe_run_dir(root, run_id)
    if not (run_dir / "request.json").exists():
        raise FileNotFoundError("Run not found")
    slot = slugify(slot)
    if slot == "":
        raise ValueError("Asset slot is required")
    raw = base64.b64decode(content_base64)
    out = run_dir / "decoded" / f"{slot}.png"
    out.write_bytes(raw)
    Image.open(out).verify()
    return {"ok": True, "path": str(out), "slot": slot}


def is_key_fringe(r: int, g: int, b: int, chroma: tuple[int, int, int], strength: int) -> bool:
    cr, cg, cb = chroma
    if abs(r - cr) + abs(g - cg) + abs(b - cb) <= strength:
        return True
    if cr > 200 and cg < 80 and cb > 200:
        return r > 90 and b > 120 and g < 80 and min(r, b) - g > 80
    if cg > 200 and cr < 80 and cb < 80:
        return g > 120 and g - max(r, b) > 80
    return False


def chroma_to_alpha(image: Image.Image, chroma: tuple[int, int, int], tolerance: int, remove_fringe: bool, fringe_strength: int) -> Image.Image:
    rgba = image.convert("RGBA")
    pixels = rgba.load()
    for y in range(rgba.height):
        for x in range(rgba.width):
            r, g, b, a = pixels[x, y]
            if abs(r - chroma[0]) <= tolerance and abs(g - chroma[1]) <= tolerance and abs(b - chroma[2]) <= tolerance:
                pixels[x, y] = (0, 0, 0, 0)
            elif remove_fringe and is_key_fringe(r, g, b, chroma, fringe_strength):
                pixels[x, y] = (0, 0, 0, 0)
    return rgba


@dataclass
class ComposeOptions:
    tolerance: int = 42
    remove_key_fringe: bool = True
    fringe_strength: int = 120


def compose(root: Path, run_id: str, options: ComposeOptions | None = None) -> dict[str, Any]:
    options = options or ComposeOptions()
    run_dir = safe_run_dir(root, run_id)
    request = json.loads((run_dir / "request.json").read_text(encoding="utf-8"))
    cell_w = int(request["cellWidth"])
    cell_h = int(request["cellHeight"])
    actions = request["actions"]
    max_frames = max(int(a["frames"]) for a in actions)
    chroma = hex_to_rgb(request["chroma"])
    atlas = Image.new("RGBA", (max_frames * cell_w, len(actions) * cell_h), (0, 0, 0, 0))
    manifest = {"actions": []}

    for action in actions:
        action_id = action["id"]
        frames = int(action["frames"])
        row = int(action["row"])
        source = run_dir / "decoded" / f"{action_id}.png"
        if not source.exists():
            raise FileNotFoundError(f"Missing decoded row strip: {action_id}")
        row_image = Image.open(source).convert("RGB")
        expected = (frames * cell_w, cell_h)
        if row_image.size != expected:
            row_image = row_image.resize(expected, Image.Resampling.LANCZOS)
        row_rgba = chroma_to_alpha(row_image, chroma, options.tolerance, options.remove_key_fringe, options.fringe_strength)
        entries = []
        for frame in range(frames):
            frame_image = row_rgba.crop((frame * cell_w, 0, (frame + 1) * cell_w, cell_h))
            atlas.alpha_composite(frame_image, (frame * cell_w, row * cell_h))
            bbox = frame_image.getbbox()
            entries.append({"frame": frame, "bbox": list(bbox) if bbox else None})
        manifest["actions"].append({"name": action_id, "row": row, "frames": frames, "source": str(source), "frameEntries": entries})

    final = run_dir / "final"
    creature_id = request["id"]
    atlas_png = final / f"{creature_id}_atlas.png"
    atlas_webp = final / f"{creature_id}_atlas.webp"
    atlas.save(atlas_png)
    atlas.save(atlas_webp, lossless=True)
    metadata = {
        "id": creature_id,
        "displayName": request["displayName"],
        "description": request.get("description", ""),
        "cellWidth": cell_w,
        "cellHeight": cell_h,
        "pixelsPerUnit": request["pixelsPerUnit"],
        "pivot": request["pivot"],
        "atlas": atlas_png.name,
        "animations": [
            {"name": a["id"], "row": int(a["row"]), "frames": int(a["frames"]), "fps": int(a.get("fps", 8)), "loop": bool(a.get("loop", False))}
            for a in actions
        ],
    }
    metadata_path = final / f"{creature_id}_metadata.json"
    metadata_path.write_text(json.dumps(metadata, ensure_ascii=False, indent=2), encoding="utf-8")
    (run_dir / "frames-manifest.json").write_text(json.dumps(manifest, ensure_ascii=False, indent=2), encoding="utf-8")
    return {"ok": True, "atlas": str(atlas_png), "webp": str(atlas_webp), "metadata": str(metadata_path)}


def image_empty(image: Image.Image) -> bool:
    return image.convert("RGBA").getbbox() is None


def transparent_rgb_residue_count(image: Image.Image) -> int:
    return sum(1 for r, g, b, a in image.convert("RGBA").getdata() if a == 0 and (r != 0 or g != 0 or b != 0))


def validate(root: Path, run_id: str) -> dict[str, Any]:
    run_dir = safe_run_dir(root, run_id)
    request = json.loads((run_dir / "request.json").read_text(encoding="utf-8"))
    creature_id = request["id"]
    cell_w = int(request["cellWidth"])
    cell_h = int(request["cellHeight"])
    actions = request["actions"]
    max_frames = max(int(a["frames"]) for a in actions)
    atlas_path = run_dir / "final" / f"{creature_id}_atlas.png"
    errors: list[str] = []
    warnings: list[str] = []
    if not atlas_path.exists():
        errors.append(f"Missing atlas: {atlas_path}")
    else:
        atlas = Image.open(atlas_path).convert("RGBA")
        expected = (max_frames * cell_w, len(actions) * cell_h)
        if atlas.size != expected:
            errors.append(f"Atlas size {atlas.size} does not match expected {expected}")
        residue = transparent_rgb_residue_count(atlas)
        if residue:
            errors.append(f"Transparent pixels contain RGB residue: {residue}")
        for action in actions:
            row = int(action["row"])
            frames = int(action["frames"])
            for frame in range(max_frames):
                cell = atlas.crop((frame * cell_w, row * cell_h, (frame + 1) * cell_w, (row + 1) * cell_h))
                if frame < frames and image_empty(cell):
                    errors.append(f"Used cell is empty: {action['id']} frame {frame}")
                if frame >= frames and not image_empty(cell):
                    errors.append(f"Unused cell is not transparent: {action['id']} frame {frame}")
    result = {"ok": not errors, "errors": errors, "warnings": warnings, "atlas": str(atlas_path)}
    out = run_dir / "final" / "validation.json"
    out.write_text(json.dumps(result, ensure_ascii=False, indent=2), encoding="utf-8")
    return result


def make_contact_sheet(root: Path, run_id: str) -> dict[str, Any]:
    run_dir = safe_run_dir(root, run_id)
    request = json.loads((run_dir / "request.json").read_text(encoding="utf-8"))
    creature_id = request["id"]
    cell_w = int(request["cellWidth"])
    cell_h = int(request["cellHeight"])
    actions = request["actions"]
    max_frames = max(int(a["frames"]) for a in actions)
    atlas = Image.open(run_dir / "final" / f"{creature_id}_atlas.png").convert("RGBA")
    label_w = 140
    label_h = 26
    margin = 12
    sheet = Image.new("RGBA", (label_w + max_frames * cell_w + margin * 2, label_h + len(actions) * cell_h + margin * 2), (245, 245, 245, 255))
    draw = ImageDraw.Draw(sheet)
    font = ImageFont.load_default()
    for frame in range(max_frames):
        draw.text((margin + label_w + frame * cell_w + 6, margin + 6), str(frame), fill=(30, 30, 30), font=font)
    for action in actions:
        row = int(action["row"])
        y = margin + label_h + row * cell_h
        draw.text((margin + 8, y + 8), f"{action['id']} ({action['frames']})", fill=(30, 30, 30), font=font)
        for frame in range(max_frames):
            x = margin + label_w + frame * cell_w
            checker = Image.new("RGBA", (cell_w, cell_h), (255, 255, 255, 255))
            cdraw = ImageDraw.Draw(checker)
            for cy in range(0, cell_h, 16):
                for cx in range(0, cell_w, 16):
                    if (cx // 16 + cy // 16) % 2 == 0:
                        cdraw.rectangle([cx, cy, cx + 15, cy + 15], fill=(225, 225, 225, 255))
            cell = atlas.crop((frame * cell_w, row * cell_h, (frame + 1) * cell_w, (row + 1) * cell_h))
            checker.alpha_composite(cell)
            sheet.alpha_composite(checker, (x, y))
            draw.rectangle([x, y, x + cell_w, y + cell_h], outline=(180, 180, 180))
    out = run_dir / "qa" / "contact-sheet.png"
    sheet.convert("RGB").save(out)
    return {"ok": True, "contactSheet": str(out)}


def render_previews(root: Path, run_id: str) -> dict[str, Any]:
    run_dir = safe_run_dir(root, run_id)
    request = json.loads((run_dir / "request.json").read_text(encoding="utf-8"))
    creature_id = request["id"]
    cell_w = int(request["cellWidth"])
    cell_h = int(request["cellHeight"])
    atlas = Image.open(run_dir / "final" / f"{creature_id}_atlas.png").convert("RGBA")
    out_dir = run_dir / "qa" / "previews"
    out_dir.mkdir(parents=True, exist_ok=True)
    previews = []
    for action in request["actions"]:
        frames = []
        duration = max(20, int(1000 / int(action.get("fps", 8))))
        row = int(action["row"])
        for frame in range(int(action["frames"])):
            cell = atlas.crop((frame * cell_w, row * cell_h, (frame + 1) * cell_w, (row + 1) * cell_h))
            bg = Image.new("RGBA", (cell_w, cell_h), (245, 245, 245, 255))
            bg.alpha_composite(cell)
            frames.append(bg.convert("P", palette=Image.Palette.ADAPTIVE))
        out = out_dir / f"{action['id']}.gif"
        frames[0].save(out, save_all=True, append_images=frames[1:], duration=duration, loop=0 if action.get("loop", False) else 1)
        previews.append(str(out))
    return {"ok": True, "previews": previews}


def package(root: Path, run_id: str, options: ComposeOptions | None = None) -> dict[str, Any]:
    composed = compose(root, run_id, options)
    validation = validate(root, run_id)
    contact = make_contact_sheet(root, run_id)
    previews = render_previews(root, run_id)
    return {"ok": validation["ok"], "compose": composed, "validation": validation, "contact": contact, "previews": previews}
