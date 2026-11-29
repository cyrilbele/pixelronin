#!/usr/bin/env python3
"""Measure Studio's compiled notes, rests, tempo, transport and envelopes in the SDK and independent MAME."""

import argparse
from array import array
import hashlib
import json
import os
from pathlib import Path
import statistics
import subprocess
import sys
import tempfile
import wave
import zipfile

ROOT = Path(__file__).resolve().parents[1]
RATE = 55556


def channel(data):
    samples = array("h")
    samples.frombytes(data)
    if sys.byteorder != "little":
        samples.byteswap()
    return samples[::2]


def frequency(samples, rate, fraction=0.5):
    low, high = min(samples), max(samples)
    assert high - low > 12, (low, high)
    mid = low + (high - low) * fraction
    up = [i for i in range(1, len(samples)) if samples[i - 1] < mid <= samples[i]]
    assert len(up) >= 3, (len(up), high)
    return (len(up) - 1) * rate / (up[-1] - up[0])


def regions(samples, rate, active, quantum=0.004):
    width = max(1, round(rate * quantum))
    runs = []
    for i in range(0, len(samples) - width + 1, width):
        part = samples[i : i + width]
        present = max(part) - min(part) > 16
        if present == active:
            if runs and runs[-1][1] == i:
                runs[-1][1] += width
            else:
                runs.append([i, i + width])
    return [(a / rate, b / rate) for a, b in runs]


def pattern(samples, rate):
    # One quarter note each of A4, A5, rest and A3; the score loops every two seconds.
    rests = [
        (a, b) for a, b in regions(samples, rate, False) if b - a > 0.42 and a > 0.3
    ]
    assert len(rests) >= 3, rests
    bars = [b[0] - a[0] for a, b in zip(rests, rests[1:])]
    bpm = 240 / statistics.mean(bars)
    assert abs(bpm - 120) < 1, (bpm, rests)
    first_rest = rests[0][0]
    frequencies = []
    for offset, expected in [(-0.75, 440), (-0.25, 880), (0.75, 220)]:
        a = round((first_rest + offset) * rate)
        actual = frequency(samples[a : a + round(0.12 * rate)], rate)
        assert abs(actual / expected - 1) < 0.012, (actual, expected)
        frequencies.append(round(actual, 3))
    assert all(0.47 < b - a < 0.53 for a, b in rests[:3]), rests
    return {
        "tempo_bpm": round(bpm, 3),
        "pitches_hz": frequencies,
        "rest_seconds": [round(b - a, 4) for a, b in rests[:3]],
    }


def effects(samples, rate):
    sounds = [(a, b) for a, b in regions(samples, rate, True, 0.004) if b - a >= 0.012]
    assert len(sounds) == 4, sounds
    lengths = [b - a for a, b in sounds]
    assert 1.30 < lengths[0] < 1.42, sounds
    for actual, target in zip(lengths[1:], [0.020, 0.180, 0.650]):
        assert abs(actual - target) < 0.027, (actual, target, sounds)
    # The stop command leaves a gap; each subsequent game command starts the intended effect.
    assert sounds[1][0] - sounds[0][1] > 0.25 and sounds[0][0] > 0.25, sounds
    frequencies = []
    for (a, b), pitch in zip(sounds, [220, 440, 659.255, 880]):
        start = round((a + 0.002) * rate)
        width = round(min(0.085, (b - a) * 0.5) * rate)
        hz = frequency(samples[start : start + width], rate, 0.1)
        assert abs(hz / pitch - 1) < 0.09, (hz, pitch, sounds)
        frequencies.append(round(hz, 3))
    return {
        "voice_c_and_effect_hz": frequencies,
        "music_seconds": round(lengths[0], 4),
        "effect_seconds": [round(n, 4) for n in lengths[1:]],
    }


COMMAND_GAME = """#include "pixelronin.h"
int main(void) {
    pr_init();
    uint16_t frame = 0;
    for (;;) {
        pr_vblank();
        switch (++frame) {
            case 20: pr_sound(PR_MUSIC_START); break;
            case 100: pr_sound(PR_MUSIC_STOP); break;
            case 120: pr_sound(PR_SFX_START); break;
            case 150: pr_sound(PR_SFX_POINT); break;
            case 200: pr_sound(PR_SFX_HIT); break;
        }
    }
}
"""


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--cli", type=Path, default=ROOT / "target/release/pixelronin")
    p.add_argument("--output", type=Path, required=True)
    p.add_argument("--mame", default="mame")
    args = p.parse_args()
    cli = args.cli.resolve()
    out = args.output.resolve()
    out.mkdir(parents=True, exist_ok=True)

    def run(*args):
        return json.loads(subprocess.check_output([cli, "--json", *args], text=True))[
            "data"
        ]

    report = {
        "mame_version": subprocess.check_output(
            [args.mame, "-version"], text=True
        ).strip()
    }
    with tempfile.TemporaryDirectory(dir=out, prefix="score-check-") as tmp:
        stage = Path(tmp)
        project = stage / "melody"
        run("new", project)
        score = json.loads((ROOT / "sdk/audio/starting-score.json").read_text())
        score.update(bpm=120, music_enabled=True, looped=True)
        score["voices"] = [
            {"volume": 15, "steps": [69] * 4 + [81] * 4 + [None] * 4 + [57] * 4},
            {"volume": 0, "steps": [None] * 16},
        ]
        for mode, measure in [("pattern", pattern), ("commands", effects)]:
            folder = stage / mode
            folder.mkdir()
            if mode == "commands":
                score.update(music_enabled=False)
                score["voices"] = [
                    {"volume": 0, "steps": [None] * 4},
                    {"volume": 15, "steps": [57] * 4},
                ]
                score["effects"] = [
                    dict(note=n, volume=15, duration_ms=ms)
                    for n, ms in [(69, 20), (76, 180), (81, 650)]
                ]
                (project / "src/main.c").write_text(COMMAND_GAME)
            (project / "assets/audio.json").write_text(json.dumps(score))
            built = run("--project", project, "build")
            cart = Path(built["package"])
            pcm = folder / "capture.pcm"
            subprocess.run(
                [
                    "node",
                    ROOT / "tests/studio/pcm.mjs",
                    ROOT / "runtime/pixelronin.wasm",
                    cart,
                    "415",
                    pcm,
                ],
                check=True,
            )
            rows = {
                "cartridge_sha256": hashlib.sha256(cart.read_bytes()).hexdigest(),
                "portable_kernel": measure(channel(pcm.read_bytes()), RATE),
            }
            package = folder / "mame.zip"
            run("--project", project, "export", "--target", "mame", "--out", package)
            with zipfile.ZipFile(package) as archive:
                archive.extractall(folder)
            for machine in ["neogeo", "aes"]:
                recording = folder / (machine + ".wav")
                result = subprocess.run(
                    [
                        args.mame,
                        machine,
                        "melody",
                        "-rompath",
                        "roms",
                        "-hashpath",
                        "hash",
                        "-video",
                        "none",
                        "-sound",
                        "none",
                        "-nothrottle",
                        "-skip_gameinfo",
                        "-window",
                        "-cfg_directory",
                        "cfg",
                        "-nvram_directory",
                        "nvram",
                        "-wavwrite",
                        recording,
                        "-seconds_to_run",
                        "7",
                        *(["-bios", "euro"] if machine == "neogeo" else []),
                    ],
                    cwd=folder,
                    env={
                        **os.environ,
                        "SDL_AUDIODRIVER": "dummy",
                        "SDL_VIDEODRIVER": "dummy",
                    },
                    text=True,
                    capture_output=True,
                    timeout=45,
                )
                assert result.returncode == 0, result.stderr
                assert not any(
                    "pr-" in line and ("WRONG" in line or "NOT FOUND" in line)
                    for line in result.stderr.splitlines()
                ), result.stderr
                with wave.open(str(recording), "rb") as wav:
                    assert (wav.getnchannels(), wav.getsampwidth()) == (2, 2)
                    rows[machine] = measure(
                        channel(wav.readframes(wav.getnframes())), wav.getframerate()
                    )
            report[mode] = rows
    report["status"] = "PASS"
    (out / "score.json").write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report))


if __name__ == "__main__":
    main()
