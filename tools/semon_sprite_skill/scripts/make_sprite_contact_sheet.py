#!/usr/bin/env python3
import argparse
import json
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


def main():
    parser = argparse.ArgumentParser(description="Create a contact sheet for a Semon sprite atlas.")
    parser.add_argument("--run-dir", required=True)
    args = parser.parse_args()

    run_dir = Path(args.run_dir).resolve()
    request = json.loads((run_dir / "request.json").read_text(encoding="utf-8"))
    creature_id = request["id"]
    cell_w = int(request["cellWidth"])
    cell_h = int(request["cellHeight"])
    actions = request["actions"]
    max_frames = max(int(action["frames"]) for action in actions)
    atlas = Image.open(run_dir / "final" / f"{creature_id}_atlas.png").convert("RGBA")

    label_w = 140
    label_h = 26
    margin = 12
    sheet_w = label_w + max_frames * cell_w + margin * 2
    sheet_h = label_h + len(actions) * cell_h + margin * 2
    sheet = Image.new("RGBA", (sheet_w, sheet_h), (245, 245, 245, 255))
    draw = ImageDraw.Draw(sheet)
    font = ImageFont.load_default()

    for frame in range(max_frames):
        x = margin + label_w + frame * cell_w
        draw.text((x + 6, margin + 6), str(frame), fill=(30, 30, 30), font=font)

    for action in actions:
        row = int(action["row"])
        y = margin + label_h + row * cell_h
        draw.text((margin + 8, y + 8), f"{action['id']} ({action['frames']})", fill=(30, 30, 30), font=font)
        for frame in range(max_frames):
            x = margin + label_w + frame * cell_w
            draw.rectangle([x, y, x + cell_w, y + cell_h], outline=(180, 180, 180))
            cell = atlas.crop((frame * cell_w, row * cell_h, (frame + 1) * cell_w, (row + 1) * cell_h))
            checker = Image.new("RGBA", (cell_w, cell_h), (255, 255, 255, 255))
            cdraw = ImageDraw.Draw(checker)
            step = 16
            for cy in range(0, cell_h, step):
                for cx in range(0, cell_w, step):
                    if (cx // step + cy // step) % 2 == 0:
                        cdraw.rectangle([cx, cy, cx + step - 1, cy + step - 1], fill=(225, 225, 225, 255))
            checker.alpha_composite(cell)
            sheet.alpha_composite(checker, (x, y))

    out = run_dir / "qa" / "contact-sheet.png"
    out.parent.mkdir(parents=True, exist_ok=True)
    sheet.convert("RGB").save(out)
    print(f"contact_sheet={out}")


if __name__ == "__main__":
    main()
