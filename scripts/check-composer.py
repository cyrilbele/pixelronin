#!/usr/bin/env python3
"""Measure the fourteen original YM2610 voices in the shipped kernel and independent MAME."""

import argparse
import array
import hashlib
import json
import math
import os
from pathlib import Path
import statistics
import struct
import subprocess
import tempfile
import wave
import zipfile

ROOT = Path(__file__).resolve().parents[1]
VOICES = [
    "FM1",
    "FM2",
    "FM3",
    "FM4",
    "SSG1",
    "SSG2",
    "SSG3",
    "A1",
    "A2",
    "A3",
    "A4",
    "A5",
    "A6",
    "B1",
]


def mono(data):
    return array.array("h", data)


def inspect(data, rate):
    stereo = mono(data)
    # The boards have different boot times and output filters. Discover the first note.
    hop = round(rate * 0.01)
    total = len(stereo) // 2
    levels = [
        max((abs(x) for x in stereo[n * 2 : (n + hop) * 2]), default=0)
        for n in range(0, total, hop)
    ]
    first = next(i * 0.01 for i, x in enumerate(levels) if x > 150)
    result = {}
    for v, name in enumerate(VOICES):
        at = first + v * 28 * 405504 / 24_000_000
        start = round((at + 0.052) * rate)
        length = round(0.105 * rate)
        left = stereo[start * 2 : (start + length) * 2 : 2]
        right = stereo[start * 2 + 1 : (start + length) * 2 : 2]

        def rms(samples):
            return math.sqrt(sum(n * n for n in samples) / max(1, len(samples)))

        left_level, right_level = rms(left), rms(right)
        samples = left if left_level > right_level else right
        assert max(left_level, right_level) > 30, (
            name,
            round(at, 2),
            left_level,
            right_level,
        )
        low = min(samples)
        high = max(samples)
        mid = (low + high) / 2
        up = [n for n in range(1, len(samples)) if samples[n - 1] < mid <= samples[n]]
        hz = rate / statistics.median([b - a for a, b in zip(up, up[1:])])
        target = 440 if v < 7 else 660 if v == 13 else 330
        assert abs(hz / target - 1) < 0.045, (name, hz, target)
        if v not in (4, 5, 6):
            loud, quiet = (
                (left_level, right_level) if v % 2 == 0 else (right_level, left_level)
            )
            assert loud > quiet * 4, (name, "pan", left_level, right_level)
        else:
            assert abs(left_level - right_level) < 0.1 * max(left_level, right_level), (
                name,
                "SSG mono",
                left_level,
                right_level,
            )
        result[name] = {
            "hz": round(hz, 2),
            "left_rms": round(left_level),
            "right_rms": round(right_level),
        }
    return result


def capture(run, project, d, mame, measure):
    built = run("--project", project, "build")
    rom = Path(built["package"])
    pcm = d / "board.pcm"
    subprocess.run(
        [
            "node",
            ROOT / "tests/studio/pcm.mjs",
            ROOT / "runtime/pixelronin.wasm",
            rom,
            "450",
            pcm,
        ],
        check=True,
    )
    report = {
        "cartridge": hashlib.sha256(rom.read_bytes()).hexdigest(),
        "portable": measure(pcm.read_bytes(), 55556),
    }
    export = d / "mame.zip"
    run("--project", project, "export", "--target", "mame", "--out", export)
    with zipfile.ZipFile(export) as z:
        z.extractall(d)
    for machine in ("neogeo", "aes"):
        recording = d / (machine + ".wav")
        cmd = [
            mame,
            machine,
            "chiptest",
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
            "8",
        ]
        if machine == "neogeo":
            cmd.extend(["-bios", "euro"])
        p = subprocess.run(
            cmd,
            cwd=d,
            env={
                **os.environ,
                "SDL_AUDIODRIVER": "dummy",
                "SDL_VIDEODRIVER": "dummy",
            },
            capture_output=True,
            text=True,
            timeout=45,
        )
        assert p.returncode == 0, p.stderr
        with wave.open(str(recording), "rb") as f:
            report[machine] = measure(f.readframes(f.getnframes()), f.getframerate())
    return report


MIX_PROGRAM = """#include "pr_audio.h"
int main(void){
    pr_init();
    for (unsigned frame = 0;;) {
        pr_vblank();
        switch (++frame) {
            case 20: pr_song_play(PR_SONG_PROBE_FM3); break;
            case 40: pr_effect_play(PR_EFFECT_HIGH); break;
            case 49: pr_effect_play(PR_EFFECT_LOW); break;
            case 85: pr_effect_play(PR_EFFECT_LOW); break;
            case 110: pr_effect_play(PR_EFFECT_TWIN); break;
            case 140: pr_effect_play(PR_EFFECT_TWIN); pr_effect_play(PR_EFFECT_TWIN); break;
            case 165: pr_song_stop(); pr_effects_stop(); break;
            case 180: pr_song_play(PR_SONG_PROBE_FM3); pr_effect_play(PR_EFFECT_LOW); break;
        }
    }
}
"""


def inspect_mix(data, rate):
    stereo = array.array("h", data)
    right = stereo[1::2]
    origin = next(i / rate for i, n in enumerate(right) if abs(n) > 150)

    def level_at(frame, hz, ch):
        start = round((origin + (frame - 20) * 405504 / 24000000) * rate)
        window = stereo[start * 2 + ch : (start + round(0.08 * rate)) * 2 + ch : 2]
        real = sum(
            n * math.cos(2 * math.pi * hz * i / rate) for i, n in enumerate(window)
        )
        imag = sum(
            n * math.sin(2 * math.pi * hz * i / rate) for i, n in enumerate(window)
        )
        return 2 * math.hypot(real, imag) / len(window)

    high = level_at(54, 440, 0)
    refused = level_at(54, 880, 0)
    accepted = level_at(89, 880, 0)
    music = level_at(54, 220, 1)
    single = level_at(114, 55, 0)
    double = level_at(144, 55, 0)
    together = [level_at(184, 220, 1), level_at(184, 880, 0)]
    assert min(high, accepted, music, single, *together) > 150, (
        high,
        accepted,
        music,
        single,
        together,
    )
    assert refused < high * 0.12, (refused, high)
    assert double > single * 1.4, (double, single)
    assert level_at(171, 220, 1) < music * 0.08
    return dict(
        protected_high=round(high),
        refused_low=round(refused),
        accepted_low=round(accepted),
        music_during_effect=round(music),
        single=round(single),
        double=round(double),
        same_frame_song_and_effect=list(map(round, together)),
    )


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--cli", type=Path, default=ROOT / "target/release/pixelronin")
    p.add_argument("--output", type=Path, required=True)
    p.add_argument("--mame", default="mame")
    args = p.parse_args()
    cli = args.cli.resolve()
    out = args.output.resolve()
    out.mkdir(parents=True, exist_ok=True)

    def run(*a):
        return json.loads(subprocess.check_output([cli, "--json", *a], text=True))[
            "data"
        ]

    with tempfile.TemporaryDirectory(dir=out, prefix="chip-") as d:
        d = Path(d)
        project = d / "chiptest"
        run("new", project)

        def audio(*a):
            return run("--project", project, "audio", *a)

        wavfile = d / "tuning.wav"
        with wave.open(str(wavfile), "wb") as f:
            f.setparams((1, 2, 22050, 0, "NONE", ""))
            f.writeframes(
                b"".join(
                    struct.pack(
                        "<h", round(20000 * math.sin(2 * math.pi * 330 * n / 22050))
                    )
                    for n in range(8820)
                )
            )
        audio("import-wav", wavfile, "--name", "Tuning")
        library = audio("list")["library"]
        base = library["songs"][0]["tracks"][0]["instrument"]
        base.update(
            algorithm=7,
            attack=31,
            release=15,
            brightness=100,
            feedback=0,
            volume=90,
            operators=[dict(multiple=1, level=n) for n in [4, 127, 127, 127]],
        )
        library.update(
            songs=[],
            effects=[],
            reserved=[6, 11, 12],
            samples=[s for s in library["samples"] if s["id"] == "tuning"],
            startup=None,
        )
        cut = library["samples"][0]["edit"]
        commands = []
        for v, name in enumerate(VOICES):
            key = "probe_" + name.lower()
            ins = dict(base, pan=3 if v in (4, 5, 6) else 1 + v % 2)
            instrument = "tuning" if v >= 7 else None
            if v in library["reserved"]:
                cmd = 128 + v
                commands.append("PR_EFFECT_" + key.upper())
                layer = dict(
                    name=name,
                    voice=v,
                    offset_ms=0,
                    duration_ms=250,
                    pitch=69,
                    instrument=ins,
                    sample=instrument,
                    cut=cut,
                    envelope=[
                        dict(at=0, pitch=0, volume=100),
                        dict(at=100, pitch=0, volume=100),
                    ],
                )
                library["effects"].append(
                    dict(
                        id=key,
                        name=name,
                        command=cmd,
                        priority=2,
                        instances=1,
                        layers=[layer],
                    )
                )
            else:
                cmd = 64 + v
                commands.append("PR_SONG_" + key.upper())
                n = dict(
                    voice=v, step=0, length=2, pitch=72 if v == 13 else 69, velocity=127
                )
                library["songs"].append(
                    dict(
                        id=key,
                        name=name,
                        command=cmd,
                        bpm=120,
                        beats=4,
                        looped=False,
                        tracks=[
                            dict(name=name, voice=v, instrument=ins, sample=instrument)
                        ],
                        patterns=[
                            dict(id="test", name="Test", bars=1, steps=2, notes=[n])
                        ],
                        order=["test"],
                    )
                )
        spec = d / "library.json"
        spec.write_text(json.dumps(library))
        audio("set", spec)
        (project / "src/main.c").write_text(
            '#include "pr_audio.h"\nstatic const unsigned char cues[]={'
            + ",".join(commands)
            + "};\nint main(void){pr_init();unsigned frame=0,next=20,cue=0;for(;;){pr_vblank();if(++frame==next && cue<14){pr_sound(cues[cue++]);next+=28;}}}\n"
        )
        report = capture(run, project, d, args.mame, inspect)
        music = library["songs"][2]
        music["looped"] = True
        music["tracks"][0]["instrument"]["pan"] = 2
        music["patterns"][0].update(steps=16)
        music["patterns"][0]["notes"][0].update(pitch=57, length=16)
        library.update(songs=[music], effects=[], reserved=[0, 1], samples=[])
        for i, (name, note, priority, instances, length) in enumerate(
            [("high", 69, 3, 1, 650), ("low", 81, 0, 1, 260), ("twin", 33, 1, 2, 280)]
        ):
            layer = dict(
                name=name,
                voice=0,
                offset_ms=0,
                duration_ms=length,
                pitch=note,
                instrument=dict(base, pan=1),
                sample=None,
                cut=cut,
                envelope=[
                    dict(at=0, pitch=0, volume=100),
                    dict(at=100, pitch=0, volume=100),
                ],
            )
            library["effects"].append(
                dict(
                    name=name,
                    id=name,
                    command=128 + i,
                    priority=priority,
                    instances=instances,
                    layers=[layer],
                )
            )
        spec.write_text(json.dumps(library))
        audio("set", spec)
        (project / "src/main.c").write_text(MIX_PROGRAM)
        mix = d / "mix"
        mix.mkdir()
        report["mix"] = capture(run, project, mix, args.mame, inspect_mix)
        (out / "voices.json").write_text(json.dumps(report, indent=2) + "\n")
        print(
            "All 14 voices passed pitch, stereo routing and cartridge playback checks on all three boards."
        )


if __name__ == "__main__":
    main()
