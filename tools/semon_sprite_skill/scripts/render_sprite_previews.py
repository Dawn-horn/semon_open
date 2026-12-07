#!/usr/bin/env python3
import argparse
import json
from pathlib import Path

from PIL import Image


def main():
    parser = argparse.ArgumentParser(description="Render per-action GIF previews for a Semon sprite atlas.")
    parser.add_argument("--run-dir", required=True)
    args = parser.parse_args()

    run_dir = Path(args.run_dir).resolve()
    request = json.loads((run_dir / "request.json").read_text(encoding="utf-8"))
    creature_id = request["id"]
    cell_w = int(request["cellWidth"])
    cell_h = int(request["cellHeight"])
    atlas = Image.open(run_dir / "final" / f"{creature_id}_atlas.png").convert("RGBA")
    out_dir = run_dir / "qa" / "previews"
    out_dir.mkdir(parents=True, exist_ok=True)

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
        print(f"preview={out}")


if __name__ == "__main__":
    main()
