#!/usr/bin/env python3
"""Exercise the public graphics CLI, WDoc and the C API in a rendered Neo Geo cartridge."""

import argparse
import json
from pathlib import Path
import shutil
import subprocess
import zipfile

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[1]
PROGRAM = """#include "pixelronin.h"
#include "pr_sprites.h"
volatile uint16_t game_scene, game_score, game_best, game_tick;
volatile int16_t game_x, game_y;
int main(void) {
    pr_init();
    pr_graphic_palette(&pr_night_sky_still);
    pr_graphic_palette(&pr_clockwork_tank_drive);
    pr_graphic_draw(&pr_night_sky_still, 0, 1, 0, 0);
    game_x = 72; game_y = 76;
    pr_sound(PR_SFX_START);
    pr_graphic_draw(&pr_clockwork_tank_drive, 0, 24, game_x, game_y);
    uint16_t started = 0;
    for (;;) {
        pr_vblank();
        if (!started) {
            if (!(pr_input().pressed & PR_A)) continue;
            started = 1;
        } else ++game_tick;
        uint16_t phase = (game_tick / 30u) % 4u;
        game_scene = phase;
        game_score = pr_graphic_frame(&pr_clockwork_tank_drive, game_tick);
        const int16_t scroll[] = {0, -7, 16, 331};
        pr_background_scroll_x(&pr_night_sky_still, 1, scroll[phase], 0);
        pr_graphic_draw(&pr_clockwork_tank_drive, phase & 1u, 24, game_x, game_y);
        if (phase >= 2) pr_graphic_zoom(&pr_clockwork_tank_drive, 24, 7, 127);
    }
}
"""


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cli", type=Path, default=ROOT / "target/release/pixelronin")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    cli = args.cli.resolve()
    out = args.output.resolve()
    out.mkdir(parents=True, exist_ok=True)
    game = out / "graphics"
    document = out / "Graphics.wdoc"

    def run(*args, success=True):
        proc = subprocess.run([cli, "--json", *args], capture_output=True, text=True)
        if success != (proc.returncode == 0):
            raise RuntimeError(proc.stderr + proc.stdout)
        return json.loads(proc.stdout)

    def sprites(*args, success=True):
        return run("--project", document, "sprites", *args, success=success)

    run("new", game)
    shutil.copy2(game / "game.wdoc", document)
    assert {r["id"] for r in sprites("list")["data"]["library"]["resources"]} >= {
        "ronin",
        "mountain_pass",
    }
    for name in ["bg", "BG", "../outside"]:
        assert not sprites(
            "new", name, "--width", "16", "--height", "16", success=False
        )["ok"]
    assert not sprites("new", "Tank", "--width", "17", "--height", "32", success=False)[
        "ok"
    ]
    sprites("new", "Clockwork tank", "--width", "128", "--height", "64")
    sprites("add-animation", "clockwork_tank", "Drive", "--frames", "2", "--fps", "12")
    sprites("timing", "clockwork_tank", "drive", "--fps", "10", "--once")
    sprites("new", "Night sky", "--kind", "background")
    assert not sprites(
        "add-animation", "night_sky", "Rain", "--frames", "2", success=False
    )["ok"]
    background = Image.new("RGB", (320, 224), "#203050")
    sky_art = ImageDraw.Draw(background)
    sky_art.rectangle((64, 0, 70, 39), fill="#d0c078")
    for left, right in [(0, 1), (8, 12), (27, 35), (312, 317)]:
        sky_art.rectangle((left, 46, right, 50), fill="#d0c078")
    background.save(out / "sky.png")
    sprites("import", "night_sky", "still", "1", out / "sky.png")
    for f in (1, 2):
        img = Image.new("RGBA", (128, 64), "#389870")
        draw = ImageDraw.Draw(img)
        draw.rectangle(
            (10 if f == 1 else 86, 12, 35 if f == 1 else 111, 32), fill="#e09058"
        )
        for x in range(8, 128, 16):
            draw.rectangle((x, 52, x + 3, 57), fill="#283c50")
        img.save(out / f"tank-{f}.png")
        sprites("import", "clockwork_tank", "drive", str(f), out / f"tank-{f}.png")
    revision = sprites("list")["data"]["revision"]
    assert not sprites(
        "paint", "clockwork_tank", "drive", "3", "1", "1", "#389870", success=False
    )["ok"]
    assert not sprites(
        "paint", "clockwork_tank", "drive", "2", "128", "0", "#389870", success=False
    )["ok"]
    assert not sprites(
        "import", "clockwork_tank", "drive", "2", out / "sky.png", success=False
    )["ok"]
    assert revision == sprites("list")["data"]["revision"]
    sprites("paint", "clockwork_tank", "idle", "1", "127", "63", "#d0c078")
    sprites("fill", "clockwork_tank", "idle", "1", "0", "0", "#203050")
    sprites("paint", "clockwork_tank", "idle", "1", "0", "0", "transparent")
    sample = sprites("sample", "clockwork_tank", "idle", "1", "127", "63")["data"]
    assert sample["rgba"] == [208, 192, 120, 255]
    sequence = sprites("play", "clockwork_tank", "drive")["data"]
    assert sequence["fps"] == 10 and sequence["frames"] == [
        "sprites/clockwork_tank/drive/001.png",
        "sprites/clockwork_tank/drive/002.png",
    ]
    sprites("export", "clockwork_tank", "idle", "1", "--out", out / "idle.png")
    with Image.open(out / "idle.png") as img:
        assert img.getpixel((127, 63)) == (208, 192, 120, 255)
        assert img.getpixel((0, 0))[3] == 0 and img.getpixel((0, 1)) == (
            32,
            48,
            80,
            255,
        )
    sprites("preview", "clockwork_tank", "drive", "--out", out / "drive.png")
    with Image.open(out / "drive.png") as anim:
        assert anim.n_frames == 2 and anim.info["loop"] == 1
        for i in (0, 1):
            anim.seek(i)
            with Image.open(out / f"tank-{i + 1}.png") as expected:
                assert anim.convert("RGBA").tobytes() == expected.tobytes()
            assert abs(anim.info["duration"] - 100) < 1
    checkout = out / "reopened"
    run("open", document, checkout)
    assert (checkout / "sprites/bg/night_sky/still/001.png").is_file()
    assert (checkout / "sprites/ronin/idle/002.png").is_file()
    assert (checkout / "sprites/clockwork_tank/drive/002.png").is_file()
    (checkout / "src/main.c").write_text(PROGRAM)
    built = run("--project", checkout, "build")["data"]
    with zipfile.ZipFile(Path(built["directory"]) / "relink.zip") as z:
        assert b"pr_clockwork_tank_drive" in z.read("generated/pr_sprites.h")
    scenes = []
    reference_row = None
    for f, offset in zip((40, 69, 100, 130), (0, -7, 16, 331), strict=True):
        data = run(
            "--project",
            checkout,
            "render",
            "--frame",
            str(f),
            "--replay",
            ROOT / "tests/fixtures/dodge-replay.json",
            "--out",
            out / f"game-{f}.png",
        )["data"]
        with Image.open(out / f"game-{f}.png") as image:
            im = image.convert("RGB")
            row = [im.getpixel((x, 48)) for x in range(320)]
            if reference_row is None:
                reference_row = row
                assert len(set(row)) == 2
            assert row == [reference_row[(x + offset) % 320] for x in range(320)]
            color = im.getpixel((73, 77))
            pts = [
                (i % 320, i // 320) for i, c in enumerate(im.getdata()) if c == color
            ]
            box = [
                min(x for x, y in pts),
                min(y for x, y in pts),
                max(x for x, y in pts) + 1,
                max(y for x, y in pts) + 1,
            ]
            sky = [
                x
                for x in range(320)
                if im.getpixel((x, 16)) != im.getpixel((0, 16))
                and im.getpixel((x, 16)) != im.getpixel((319, 16))
            ]
            scenes.append(
                {
                    "frame": f,
                    "phase": data["ram"]["game_scene"],
                    "sprite_bounds": box,
                    "background_mark_x": min(sky),
                    "background_offset": offset,
                    "near_window": im.getpixel(
                        (91 if f < 80 else 81, 94 if f < 80 else 85)
                    ),
                    "rgba_sha256": data["rgba_sha256"],
                }
            )
    assert [s["phase"] for s in scenes] == [0, 1, 2, 3], scenes
    assert [s["sprite_bounds"] for s in scenes[:2]] == [[72, 76, 200, 140]] * 2, scenes
    assert [s["sprite_bounds"] for s in scenes[2:]] == [[72, 76, 136, 108]] * 2, scenes
    assert (
        scenes[0]["near_window"] != scenes[1]["near_window"]
        and scenes[2]["near_window"] != scenes[3]["near_window"]
    ), scenes
    assert [s["background_mark_x"] for s in scenes] == [64, 71, 48, 53], scenes
    report = {
        "status": "PASS",
        "frame_size": [128, 64],
        "hardware_columns": 8,
        "row_tiles": 4,
        "preview_fps": 10,
        "apng_frames": 2,
        "full_width_wrapping_row": True,
        "sampled_rgba": sample["rgba"],
        "cli_play_fps": sequence["fps"],
        "negative_inputs_preserved_revision": True,
        "wdoc_round_trip": True,
        "rendered": scenes,
        "cartridge_sha256": data["cartridge_sha256"],
    }
    (out / "sprites.json").write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report))


if __name__ == "__main__":
    main()
