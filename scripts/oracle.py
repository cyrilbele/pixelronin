#!/usr/bin/env python3
"""Compare the distributed ROM with standalone MAME and ngdevkit's NeoSD writer."""

import argparse
import array
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import wave
import zipfile

from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
NAMES = ["game_scene", "game_score", "game_best", "game_x", "game_y", "game_tick"]
FRAMES = [16, 49, 90, 142, 239, 400, 430]
# MAME snapshots read the screen being updated at its end-of-frame callback.
# The portable core returns the last completed visible raster before the VBlank game update.
VIDEO_CALLBACK_OFFSET = 1


def cli(binary, project, *args):
    reply = subprocess.run(
        [binary, "--project", project, "--json", *args],
        check=True,
        capture_output=True,
        text=True,
    )
    return json.loads(reply.stdout)["data"]


def entries(mapping):
    return "{" + ",".join(f"[{k}]={v}" for k, v in mapping.items()) + "}"


def compare_pixels(a, b):
    """Compare palette-index geometry while measuring the analogue RGB model difference."""
    left, right = Image.open(a).convert("RGB"), Image.open(b).convert("RGB")
    assert left.size == right.size == (320, 224), (left.size, right.size)
    from collections import Counter, defaultdict

    matches = defaultdict(Counter)
    for left_color, right_color in zip(left.getdata(), right.getdata()):
        matches[left_color][right_color] += 1
    colors = {k: v.most_common(1)[0][0] for k, v in matches.items()}
    same = sum(count[colors[k]] for k, count in matches.items())
    return {
        "differing_pixels_after_palette_mapping": 320 * 224 - same,
        "distinct_colors": len(colors),
        "mapped_colors": len(set(colors.values())),
        "max_channel_delta": max(
            abs(i - j) for k, v in colors.items() for i, j in zip(k, v)
        ),
    }


def wav_peak(path):
    with wave.open(str(path), "rb") as wav:
        assert (wav.getsampwidth(), wav.getnchannels()) == (2, 2)
        samples = array.array("h", wav.readframes(wav.getnframes()))
        if sys.byteorder != "little":
            samples.byteswap()
        return max(map(abs, samples)), wav.getframerate()


def run_mame(machine, dest, package, config, capture, mame):
    dest.mkdir(exist_ok=True)
    lua = dest / "verify.lua"
    lua.write_text(config + (ROOT / "tests/fixtures/mame-replay.lua").read_text())
    wav = dest / "sound.wav"
    args = [
        mame,
        machine,
        package,
        "-rompath",
        dest.parent / "roms",
        "-hashpath",
        dest.parent / "hash",
        "-video",
        "none",
        "-sound",
        "none",
        "-nothrottle",
        "-skip_gameinfo",
        "-window",
        "-autoboot_delay",
        "0",
        "-autoboot_script",
        lua,
        "-cfg_directory",
        dest / "cfg",
        "-nvram_directory",
        dest / "nvram",
        "-snapshot_directory",
        dest / "snaps",
        "-snapname",
        "frame%i",
        "-wavwrite",
        wav,
        "-seconds_to_run",
        "12",
    ]
    if machine == "neogeo":
        args.extend(["-bios", "euro"])
    env = {**os.environ, "SDL_AUDIODRIVER": "dummy", "SDL_VIDEODRIVER": "dummy"}
    result = subprocess.run(
        args, cwd=dest, env=env, capture_output=True, text=True, timeout=45
    )
    (dest / "mame.log").write_text(result.stdout + result.stderr)
    assert result.returncode == 0, result.stderr
    assert not re.search(r"pr-\S+ (?:WRONG|NOT FOUND)", result.stderr), result.stderr
    states = {
        int(frame): dict(zip(NAMES, map(int, words.split(","))))
        for frame, words in re.findall(r"PIXELRONIN\s+(\d+)\s+([\d,]+)", result.stdout)
    }
    shots = sorted((dest / "snaps").rglob("*.png"))[-len(FRAMES) :]
    assert len(shots) == len(FRAMES) and all(f in states for f in FRAMES), result.stdout
    peak, rate = wav_peak(wav)
    video = {}
    for frame, png in zip(FRAMES, shots):
        # The title animation uses the IRQ count since boot; gameplay has its own tick.
        # Keep both measurements so a change of one frame cannot silently pass.
        same = compare_pixels(capture[frame], png)
        following = compare_pixels(capture[frame + VIDEO_CALLBACK_OFFSET], png)
        offset = 0 if states[frame]["game_scene"] == 0 else VIDEO_CALLBACK_OFFSET
        video[str(frame)] = {
            **(same if offset == 0 else following),
            "aligned_offset": offset,
            "same_frame_mismatches": same["differing_pixels_after_palette_mapping"],
            "next_frame_mismatches": following[
                "differing_pixels_after_palette_mapping"
            ],
        }
    return {
        "ram": {str(f): states[f] for f in FRAMES},
        "audio_peak_i16": peak,
        "audio_rate": rate,
        "video": video,
    }


def check_neo(args, directory, manifest):
    sys.path.insert(0, str(args.romtool.resolve().parent))
    import romtool

    chips = directory / "chips"
    chips.mkdir(exist_ok=True)
    with zipfile.ZipFile(directory / "roms" / (manifest["id"] + ".zip")) as z:
        for name in manifest["chips"]:
            (chips / name).write_bytes(z.read(name))
    regions = [
        [str(chips / n) for n in sorted(manifest["chips"]) if n.startswith("pr-" + c)]
        for c in "pmvsc"
    ]
    cart = romtool.make_cartridge(
        manifest["id"], manifest["title"], 2026, "PixelRonin", *regions
    )
    expected = directory / "ngdevkit.neo"
    romtool.neo_build_cartridge(cart, str(expected), genre="Action", ngh="0999")
    output = directory / "pixelronin.neo"
    cli(args.cli, args.project, "export", "--target", "neosd", "--out", output)
    assert output.read_bytes() == expected.read_bytes(), "NeoSD files differ"
    return hashlib.sha256(output.read_bytes()).hexdigest()


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--cli", type=Path, default=ROOT / "target/release/pixelronin")
    p.add_argument("--project", type=Path, required=True)
    p.add_argument("--output", type=Path, required=True)
    p.add_argument(
        "--romtool", type=Path, required=True, help="ngdevkit/tools/romtool.py"
    )
    p.add_argument("--mame", default="mame")
    args = p.parse_args()
    args.cli, args.project = args.cli.resolve(), args.project.resolve()
    out = args.output.resolve()
    out.mkdir(exist_ok=True, parents=True)
    recording = ROOT / "tests/fixtures/dodge-replay.json"
    source = json.loads(recording.read_text())["events"]
    metadata = cli(args.cli, args.project, "inspect")
    build = cli(args.cli, args.project, "build")
    symbols = json.loads((Path(build["directory"]) / "symbols.json").read_text())
    package = out / "mame.zip"
    cli(args.cli, args.project, "export", "--target", "mame", "--out", package)
    with zipfile.ZipFile(package) as z:
        z.extractall(out)
    config = (
        "addresses={"
        + ",".join(str(symbols[k]) for k in NAMES)
        + "}\n"
        + "inputs="
        + entries({row["frame"]: row["buttons"] for row in source})
        + "\n"
        + "samples="
        + entries({f: "true" for f in FRAMES})
        + "\n"
        + "snapshots="
        + entries({f: "true" for f in FRAMES})
        + "\n"
        + "last_frame="
        + str(max(FRAMES))
        + "\n"
    )
    graph_frames = sorted(set(FRAMES) | {f + VIDEO_CALLBACK_OFFSET for f in FRAMES})
    captures = {f: out / f"native-{f}.png" for f in graph_frames}
    native = {
        str(f): cli(
            args.cli,
            args.project,
            "render",
            "--frame",
            str(f),
            "--replay",
            recording,
            "--out",
            captures[f],
        )["ram"]
        for f in graph_frames
    }
    native = {str(f): native[str(f)] for f in FRAMES}
    report = {
        "video_callback_offset_frames": VIDEO_CALLBACK_OFFSET,
        "cartridge_sha256": metadata["package_sha256"],
        "mame_version": subprocess.check_output(
            [args.mame, "-version"], text=True
        ).strip(),
        "neosd_sha256": check_neo(args, out, metadata["manifest"]),
        "native_ram": native,
    }
    for machine in ["aes", "neogeo"]:
        report[machine] = run_mame(
            machine,
            out / machine,
            metadata["manifest"]["id"],
            config,
            captures,
            args.mame,
        )
    errors = []
    for machine in ["aes", "neogeo"]:
        result = report[machine]
        if result["audio_peak_i16"] <= 0:
            errors.append(f"{machine} audio silent")
        if result["ram"] != native:
            errors.append(f"{machine} RAM mismatch")
        if any(
            s["differing_pixels_after_palette_mapping"] != 0
            or s["distinct_colors"] != s["mapped_colors"]
            for s in result["video"].values()
        ):
            errors.append(f"{machine} video mismatch")
    report.update(status="FAIL" if errors else "PASS", errors=errors)
    (out / "result.json").write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report, indent=2))
    if errors:
        raise SystemExit(", ".join(errors))


if __name__ == "__main__":
    main()
