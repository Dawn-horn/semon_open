#!/usr/bin/env python3
import argparse
import json
from collections import deque
from pathlib import Path

from PIL import Image


def is_empty(image: Image.Image) -> bool:
    return image.convert("RGBA").getbbox() is None


def transparent_rgb_residue_count(image: Image.Image) -> int:
    rgba = image.convert("RGBA")
    count = 0
    for r, g, b, a in rgba.getdata():
        if a == 0 and (r != 0 or g != 0 or b != 0):
            count += 1
    return count


def hex_to_rgb(value: str):
    value = value.lstrip("#")
    return tuple(int(value[i : i + 2], 16) for i in (0, 2, 4))


def key_fringe_count(image: Image.Image, chroma_rgb, tolerance: int = 72) -> int:
    rgba = image.convert("RGBA")
    count = 0
    cr, cg, cb = chroma_rgb
    for r, g, b, a in rgba.getdata():
        if a == 0:
            continue
        key_distance = abs(r - cr) + abs(g - cg) + abs(b - cb)
        if key_distance <= tolerance:
            count += 1
            continue
        if cr > 200 and cg < 80 and cb > 200 and r > 90 and b > 120 and g < 90 and min(r, b) - g > 70:
            count += 1
        elif cg > 200 and cr < 80 and cb < 80 and g > 120 and g - max(r, b) > 70:
            count += 1
    return count


def alpha_bbox(image: Image.Image):
    alpha = image.convert("RGBA").getchannel("A")
    bbox = alpha.getbbox()
    return list(bbox) if bbox else None


def small_component_count(image: Image.Image, min_pixels: int = 24) -> int:
    alpha = image.convert("RGBA").getchannel("A")
    width, height = alpha.size
    data = alpha.load()
    seen = set()
    small = 0
    for y in range(height):
        for x in range(width):
            if (x, y) in seen or data[x, y] == 0:
                continue
            queue = deque([(x, y)])
            seen.add((x, y))
            size = 0
            while queue:
                cx, cy = queue.popleft()
                size += 1
                for nx, ny in ((cx + 1, cy), (cx - 1, cy), (cx, cy + 1), (cx, cy - 1)):
                    if 0 <= nx < width and 0 <= ny < height and (nx, ny) not in seen and data[nx, ny] > 0:
                        seen.add((nx, ny))
                        queue.append((nx, ny))
            if size < min_pixels:
                small += 1
    return small


def bbox_bottom(bbox):
    return bbox[3] if bbox else None


def bbox_center_x(bbox):
    return (bbox[0] + bbox[2]) / 2 if bbox else None


def build_repair_notes(qa_report) -> str:
    lines = [
        "# Semon Sprite Repair Notes",
        "",
        "Use these notes with `prompts/repair-<action>.md` and regenerate only the failing action row.",
        "",
    ]
    if qa_report["errors"]:
        lines.extend(["## Blocking Errors", ""])
        for error in qa_report["errors"]:
            lines.append(f"- {error}")
        lines.append("")

    action_notes = []
    for action in qa_report["actions"]:
        notes = []
        for warning in action.get("warnings", []):
            if "baseline jump" in warning:
                notes.append("Regenerate this row with a more stable body baseline and less vertical popping.")
            elif "center drift" in warning:
                notes.append("Regenerate this row with the creature centered more consistently in each frame.")
            else:
                notes.append(warning)

        fringe_total = sum(int(frame.get("keyFringePixels", 0)) for frame in action.get("frames", []))
        tiny_frames = [
            frame["frame"]
            for frame in action.get("frames", [])
            if int(frame.get("smallComponents", 0)) >= 3
        ]
        dirty_frames = [
            frame["frame"]
            for frame in action.get("frames", [])
            if int(frame.get("keyFringePixels", 0)) >= 3
        ]
        if fringe_total >= 12:
            notes.append("Rerun compose with stronger key-fringe removal, or regenerate this row with a cleaner flat chroma background.")
        elif dirty_frames:
            notes.append(f"Clean possible chroma fringe in frames: {', '.join(map(str, dirty_frames))}.")
        if tiny_frames:
            notes.append(f"Remove tiny detached components in frames: {', '.join(map(str, tiny_frames))}.")

        if notes:
            action_notes.append((action["id"], notes))

    if action_notes:
        lines.extend(["## Action Repair Notes", ""])
        for action_id, notes in action_notes:
            lines.append(f"### {action_id}")
            lines.append("")
            for note in dict.fromkeys(notes):
                lines.append(f"- {note}")
            lines.append("")
            lines.append("Suggested workflow:")
            lines.append(f"- Use `prompts/repair-{action_id}.md`.")
            lines.append(f"- Replace `decoded/{action_id}.png`.")
            lines.append("- Rerun compose, validate, contact sheet, and previews.")
            lines.append("")
    elif not qa_report["errors"]:
        lines.extend([
            "## Result",
            "",
            "No automatic repair notes were generated. Still inspect `qa/contact-sheet.png` and `qa/previews/*.gif` before accepting the asset.",
            "",
        ])

    return "\n".join(lines)


def main():
    parser = argparse.ArgumentParser(description="Validate a Semon sprite atlas.")
    parser.add_argument("--run-dir", required=True)
    args = parser.parse_args()

    run_dir = Path(args.run_dir).resolve()
    request = json.loads((run_dir / "request.json").read_text(encoding="utf-8"))
    creature_id = request["id"]
    cell_w = int(request["cellWidth"])
    cell_h = int(request["cellHeight"])
    actions = request["actions"]
    max_frames = max(int(action["frames"]) for action in actions)
    atlas_path = run_dir / "final" / f"{creature_id}_atlas.png"
    chroma_rgb = hex_to_rgb(request.get("chroma", "#00ff7f"))

    errors = []
    warnings = []
    qa_actions = []
    if not atlas_path.exists():
        errors.append(f"Missing atlas: {atlas_path}")
    else:
        atlas = Image.open(atlas_path).convert("RGBA")
        expected_size = (max_frames * cell_w, len(actions) * cell_h)
        if atlas.size != expected_size:
            errors.append(f"Atlas size {atlas.size} does not match expected {expected_size}")
        residue = transparent_rgb_residue_count(atlas)
        if residue:
            errors.append(f"Transparent pixels contain RGB residue: {residue}")

        for action in actions:
            row = int(action["row"])
            frames = int(action["frames"])
            action_report = {"id": action["id"], "row": row, "frames": []}
            used_bboxes = []
            for frame in range(max_frames):
                cell = atlas.crop((frame * cell_w, row * cell_h, (frame + 1) * cell_w, (row + 1) * cell_h))
                if frame < frames:
                    if is_empty(cell):
                        errors.append(f"Used cell is empty: {action['id']} frame {frame}")
                    bbox = alpha_bbox(cell)
                    used_bboxes.append(bbox)
                    frame_fringe = key_fringe_count(cell, chroma_rgb)
                    frame_small_components = small_component_count(cell)
                    frame_warnings = []
                    if frame_fringe:
                        frame_warnings.append(f"possible chroma fringe pixels: {frame_fringe}")
                    if frame_small_components >= 3:
                        frame_warnings.append(f"many tiny detached components: {frame_small_components}")
                    action_report["frames"].append({
                        "frame": frame,
                        "bbox": bbox,
                        "keyFringePixels": frame_fringe,
                        "smallComponents": frame_small_components,
                        "warnings": frame_warnings,
                    })
                else:
                    if not is_empty(cell):
                        errors.append(f"Unused cell is not transparent: {action['id']} frame {frame}")
            bottoms = [bbox_bottom(bbox) for bbox in used_bboxes if bbox]
            centers = [bbox_center_x(bbox) for bbox in used_bboxes if bbox]
            action_warnings = []
            if bottoms and max(bottoms) - min(bottoms) > max(12, int(cell_h * 0.08)):
                action_warnings.append(f"baseline jump may be too large: {max(bottoms) - min(bottoms)} px")
            if centers and max(centers) - min(centers) > max(18, int(cell_w * 0.12)):
                action_warnings.append(f"horizontal center drift may be too large: {max(centers) - min(centers):.1f} px")
            action_report["warnings"] = action_warnings
            warnings.extend([f"{action['id']}: {warning}" for warning in action_warnings])
            qa_actions.append(action_report)

    result = {"ok": not errors, "errors": errors, "warnings": warnings, "atlas": str(atlas_path)}
    out = run_dir / "final" / "validation.json"
    out.write_text(json.dumps(result, ensure_ascii=False, indent=2), encoding="utf-8")
    qa_report = {
        "ok": not errors,
        "atlas": str(atlas_path),
        "cellWidth": cell_w,
        "cellHeight": cell_h,
        "actions": qa_actions,
        "errors": errors,
        "warnings": warnings,
    }
    qa_out = run_dir / "final" / "qa_report.json"
    qa_out.write_text(json.dumps(qa_report, ensure_ascii=False, indent=2), encoding="utf-8")
    repair_notes = run_dir / "final" / "repair-notes.md"
    repair_notes.write_text(build_repair_notes(qa_report), encoding="utf-8")
    print(f"validation={out}")
    print(f"qa_report={qa_out}")
    print(f"repair_notes={repair_notes}")
    if errors:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
