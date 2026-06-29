#!/usr/bin/env python3
import argparse
import json
from pathlib import Path

from PIL import Image


def hex_to_rgb(value: str):
    value = value.lstrip("#")
    return tuple(int(value[i : i + 2], 16) for i in (0, 2, 4))


def is_key_fringe(r: int, g: int, b: int, chroma_rgb, strength: int) -> bool:
    # Catch compressed/antialiased chroma pixels that drift away from exact key.
    # This is intentionally conservative for non-magenta keys, and stricter for
    # the common #ff00ff sprite-production key that produces purple edge halos.
    cr, cg, cb = chroma_rgb
    key_distance = abs(r - cr) + abs(g - cg) + abs(b - cb)
    if key_distance <= strength:
        return True
    if cr > 200 and cg < 80 and cb > 200:
        magenta_dominance = min(r, b) - g
        return r > 90 and b > 120 and g < 80 and magenta_dominance > 80
    if cg > 200 and cr < 80 and cb < 80:
        green_dominance = g - max(r, b)
        return g > 120 and green_dominance > 80
    return False


def chroma_to_alpha(image: Image.Image, chroma_rgb, tolerance: int = 18, remove_key_fringe: bool = False, fringe_strength: int = 96) -> Image.Image:
    rgba = image.convert("RGBA")
    pixels = rgba.load()
    width, height = rgba.size
    for y in range(height):
        for x in range(width):
            r, g, b, a = pixels[x, y]
            if abs(r - chroma_rgb[0]) <= tolerance and abs(g - chroma_rgb[1]) <= tolerance and abs(b - chroma_rgb[2]) <= tolerance:
                pixels[x, y] = (0, 0, 0, 0)
            elif remove_key_fringe and is_key_fringe(r, g, b, chroma_rgb, fringe_strength):
                pixels[x, y] = (0, 0, 0, 0)
    return rgba


def main():
    parser = argparse.ArgumentParser(description="Compose processed Semon sprite row strips into an atlas.")
    parser.add_argument("--run-dir", required=True)
    parser.add_argument("--tolerance", type=int, default=18)
    parser.add_argument("--remove-key-fringe", action="store_true", help="Remove compressed chroma-key fringe pixels such as magenta halos.")
    parser.add_argument("--fringe-strength", type=int, default=96)
    args = parser.parse_args()

    run_dir = Path(args.run_dir).resolve()
    request = json.loads((run_dir / "request.json").read_text(encoding="utf-8"))
    creature_id = request["id"]
    cell_w = int(request["cellWidth"])
    cell_h = int(request["cellHeight"])
    actions = request["actions"]
    max_frames = max(int(action["frames"]) for action in actions)
    chroma = hex_to_rgb(request.get("chroma", "#00ff7f"))

    atlas = Image.new("RGBA", (max_frames * cell_w, len(actions) * cell_h), (0, 0, 0, 0))
    frames_manifest = {"actions": []}

    for action in actions:
        action_id = action["id"]
        frames = int(action["frames"])
        row = int(action["row"])
        source_path = run_dir / "decoded" / f"{action_id}.png"
        if not source_path.exists():
            raise SystemExit(f"Missing decoded row strip: {source_path}")

        row_image = Image.open(source_path).convert("RGB")
        expected_size = (frames * cell_w, cell_h)
        if row_image.size != expected_size:
            row_image = row_image.resize(expected_size, Image.Resampling.LANCZOS)
        row_rgba = chroma_to_alpha(row_image, chroma, args.tolerance, args.remove_key_fringe, args.fringe_strength)

        frame_entries = []
        for frame in range(frames):
            frame_img = row_rgba.crop((frame * cell_w, 0, (frame + 1) * cell_w, cell_h))
            atlas.alpha_composite(frame_img, (frame * cell_w, row * cell_h))
            bbox = frame_img.getbbox()
            frame_entries.append({"frame": frame, "bbox": list(bbox) if bbox else None})

        frames_manifest["actions"].append({
            "name": action_id,
            "row": row,
            "frames": frames,
            "source": str(source_path),
            "frameEntries": frame_entries,
        })

    final_dir = run_dir / "final"
    final_dir.mkdir(parents=True, exist_ok=True)
    atlas_png = final_dir / f"{creature_id}_atlas.png"
    atlas_webp = final_dir / f"{creature_id}_atlas.webp"
    atlas.save(atlas_png)
    atlas.save(atlas_webp, lossless=True)

    metadata = {
        "id": creature_id,
        "displayName": request["displayName"],
        "description": request.get("description", ""),
        "cellWidth": cell_w,
        "cellHeight": cell_h,
        "pixelsPerUnit": request.get("pixelsPerUnit", 100),
        "pivot": request.get("pivot", {"x": 0.5, "y": 0.15}),
        "atlas": atlas_png.name,
        "animations": [
            {
                "name": action["id"],
                "row": int(action["row"]),
                "frames": int(action["frames"]),
                "fps": int(action.get("fps", 8)),
                "loop": bool(action.get("loop", False)),
            }
            for action in actions
        ],
    }
    (final_dir / f"{creature_id}_metadata.json").write_text(json.dumps(metadata, ensure_ascii=False, indent=2), encoding="utf-8")
    (run_dir / "frames-manifest.json").write_text(json.dumps(frames_manifest, ensure_ascii=False, indent=2), encoding="utf-8")
    print(f"atlas={atlas_png}")
    print(f"metadata={final_dir / f'{creature_id}_metadata.json'}")


if __name__ == "__main__":
    main()
