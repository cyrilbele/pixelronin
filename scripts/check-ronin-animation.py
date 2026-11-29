#!/usr/bin/env python3
"""Check both Ronin Dodge poses in the rendered cartridge on the title and in play."""

import argparse
from collections import Counter
import json
from pathlib import Path
import subprocess
import tempfile

from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
REPLAY = ROOT / "tests/fixtures/dodge-replay.json"


def color_mask(image, color):
    return bytes(pixel == color for pixel in image.getdata())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--project", required=True, type=Path, help="A built Ronin Dodge checkout"
    )
    parser.add_argument("--cli", type=Path, default=ROOT / "target/release/pixelronin")
    parser.add_argument("--output", type=Path, help="Write the measurements as JSON")
    parser.add_argument(
        "--preview", type=Path, help="Save a magnified GIF from the title frames"
    )
    args = parser.parse_args()
    with Image.open(ROOT / "tests/golden/title-120.png") as reference:
        hero = reference.convert("RGB").crop((227, 146, 259, 178))
    gold = hero.getpixel((16, 8))
    red = hero.getpixel((12, 16))
    hat = (0, 0, 32, 14)
    scarf = (3, 14, 15, 20)
    expected = color_mask(hero.crop(hat), gold)
    captures = []
    scenes = {}
    cartridge = None
    with tempfile.TemporaryDirectory(prefix="ronin-animation-") as tmp:
        png = Path(tmp) / "frame.png"
        for scene, start, inputs in (
            ("title", 120, []),
            ("gameplay", 24, ["--replay", REPLAY]),
        ):
            crowns = set()
            scarves = Counter()
            largest_difference = 0
            for frame in range(start, start + 16):
                command = [
                    args.cli,
                    "--json",
                    "--project",
                    args.project,
                    "render",
                    "--frame",
                    str(frame),
                    "--out",
                    png,
                    *inputs,
                ]
                result = json.loads(subprocess.check_output(command))["data"]
                ram = result["ram"]
                if result["frame"] != frame or ram["game_scene"] != int(
                    scene == "gameplay"
                ):
                    raise RuntimeError(f"Unexpected scene at frame {frame} in {scene}")
                if cartridge is None:
                    cartridge = result["cartridge_sha256"]
                if result["cartridge_sha256"] != cartridge:
                    raise RuntimeError(
                        "The project's active cartridge changed during the test"
                    )
                x, y = ram["game_x"], ram["game_y"]
                with Image.open(png) as rendered:
                    image = rendered.convert("RGB")
                sprite = image.crop((x, y, x + 32, y + 32))
                # The sword tip reaches row 12. The crown above it should be stationary.
                crowns.add(sprite.crop((0, 0, 32, 12)).tobytes())
                actual = color_mask(sprite.crop(hat), gold)
                largest_difference = max(
                    largest_difference, sum(a != b for a, b in zip(actual, expected))
                )
                scarves[color_mask(sprite.crop(scarf), red)] += 1
                if args.preview and scene == "title":
                    crop = image.crop((x - 10, y - 9, x + 42, y + 38))
                    captures.append(crop.resize((260, 235), Image.Resampling.NEAREST))
            counts = sorted(scarves.values())
            scenes[scene] = {
                "frames": [start, start + 15],
                "crown_variants": len(crowns),
                "max_differing_gold_hat_pixels": largest_difference,
                "frames_per_scarf_pose": counts,
                "passed": len(crowns) == 1
                and largest_difference == 0
                and counts == [8, 8],
            }
    passed = all(scene["passed"] for scene in scenes.values())
    report = {
        "status": "PASS" if passed else "FAIL",
        "cartridge_sha256": cartridge,
        "scenes": scenes,
    }
    text = json.dumps(report, indent=2) + "\n"
    if args.output:
        args.output.parent.mkdir(parents=True, exist_ok=True)
        args.output.write_text(text)
    if captures and passed:
        # The GIF time base is 10 ms. Each pose lasts eight emulated video frames.
        ticks = [round(i * 100 / 59.1856) for i in range(len(captures) + 1)]
        durations = [(end - start) * 10 for start, end in zip(ticks, ticks[1:])]
        args.preview.parent.mkdir(parents=True, exist_ok=True)
        captures[0].save(
            args.preview,
            save_all=True,
            append_images=captures[1:],
            duration=durations,
            loop=0,
        )
    print(text, end="")
    return 0 if passed else 1


if __name__ == "__main__":
    raise SystemExit(main())
