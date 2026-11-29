#!/usr/bin/env python3
"""Author the original Studio starter arrangements and percussion sample."""

import json
import math
import random
import struct
import wave
from pathlib import Path

DEST = Path(__file__).resolve().parents[1] / "sdk/audio"
patch = dict(
    preset="Silk lead",
    volume=78,
    pan=3,
    algorithm=4,
    feedback=2,
    brightness=72,
    attack=27,
    release=8,
    operators=[
        dict(multiple=multiple, level=level)
        for multiple, level in [(2, 34), (1, 6), (1, 40), (1, 6)]
    ],
)
cut = dict(
    start_ms=0, end_ms=None, fade_in_ms=0, fade_out_ms=0, normalize=False, repeat=False
)
sample = dict(
    id="studio_drum",
    name="Frame drum",
    path="assets/samples/studio_drum.wav",
    root=60,
    edit=cut,
)


def track(name, voice, preset, **settings):
    return dict(
        name=name,
        voice=voice,
        instrument=dict(patch, preset=preset, **settings),
        sample=sample["id"] if voice >= 7 else None,
    )


tracks = [
    track("Lead", 0, "Silk lead"),
    track("Bass", 1, "Round bass", algorithm=0, volume=74),
    track("High harmony", 2, "Glass bell", algorithm=4, volume=60, pan=2),
    track("Low harmony", 3, "Silk lead", volume=55, pan=1),
    track("Arpeggio", 4, "Square", volume=42),
    track("Drums", 7, "Frame drum", volume=85),
]


def song(name, key, cmd, bpm, root, count):
    patterns = []
    for pi, title in enumerate(("Intro", "Theme A", "Theme B")[:count]):
        notes = []
        for b in range(2):
            for ti, tr in enumerate(tracks):
                pulses = (
                    [0, 3, 6, 9, 12]
                    if ti == 0
                    else [0, 6, 10]
                    if ti == 1
                    else [2, 8, 12]
                    if ti < 4
                    else [0, 2, 4, 6, 8, 10, 12, 14]
                    if ti == 4
                    else [0, 4, 7, 8, 12]
                )
                melody = [0, 3, 7, 10, 7, 5, 3, 0]
                for i, t in enumerate(pulses):
                    pitch = [root, root - 24, root - 5, root - 12, root + 12, 60][ti]
                    pitch += 0 if ti == 5 else melody[(i + pi + b) % 8]
                    notes.append(
                        dict(
                            voice=tr["voice"],
                            step=16 * b + t,
                            length=1 if ti >= 4 else 2,
                            pitch=pitch,
                            velocity=112 if i % 2 == 0 else 92,
                        )
                    )
        patterns.append(
            dict(
                name=title,
                id=title.lower().replace(" ", "_"),
                bars=2,
                steps=None,
                notes=notes,
            )
        )
    order = [p["id"] for p in patterns]
    if len(order) > 1:
        order.insert(2, order[1])
    return dict(
        id=key,
        name=name,
        command=cmd,
        bpm=bpm,
        beats=4,
        looped=True,
        tracks=tracks,
        patterns=patterns,
        order=order,
    )


def layer(name, voice, pitch, duration, offset=0, volume=80, end_pitch=-5):
    return dict(
        name=name,
        voice=voice,
        offset_ms=offset,
        duration_ms=duration,
        pitch=pitch,
        instrument=dict(patch, volume=volume),
        sample=sample["id"] if voice >= 7 else None,
        cut=dict(
            cut,
            end_ms=duration if voice >= 7 else None,
            fade_out_ms=15 if voice >= 7 else 0,
        ),
        envelope=[
            dict(at=0, volume=100, pitch=0),
            dict(at=100, volume=0, pitch=end_pitch),
        ],
    )


def effect(key, name, cmd, ls, priority=1):
    return dict(
        id=key, name=name, command=cmd, priority=priority, instances=1, layers=ls
    )


effects = [
    effect("start", "Start", 128, [layer("Chime", 6, 76, 160)]),
    effect("point", "Coin", 129, [layer("Ring", 6, 84, 180, end_pitch=7)]),
    effect(
        "hit",
        "Impact",
        130,
        [
            layer("Impact", 10, 60, 180),
            layer("Debris", 11, 60, 280, 58, 56),
            layer("Tail", 12, 60, 385, 115, 40),
        ],
        3,
    ),
]
lib = dict(
    schema=1,
    reserved=[6, 10, 11, 12],
    startup=None,
    samples=[sample],
    songs=[
        song("Caravan Road", "caravan_road", 64, 112, 69, 3),
        song("Title Theme", "title_theme", 65, 96, 62, 1),
    ],
    effects=effects,
)
(DEST / "studio-library.json").write_text(json.dumps(lib, separators=(",", ":")) + "\n")
rng = random.Random(2610)
with wave.open(str(DEST / "studio-drum.wav"), "wb") as w:
    rate = 18519
    w.setparams((1, 2, rate, 0, "NONE", "not compressed"))
    phase = 0
    data = bytearray()
    for i in range(round(0.405 * rate)):
        t = i / rate
        phase += 2 * math.pi * (68 + 155 * math.exp(-35 * t)) / rate
        x = 0.72 * math.sin(phase) * math.exp(-15 * t) + 0.22 * rng.uniform(
            -1, 1
        ) * math.exp(-27 * t)
        data.extend(struct.pack("<h", round(31000 * x)))
    w.writeframes(data)
