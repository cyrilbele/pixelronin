#!/usr/bin/env python3
"""Regenerate Ronin Dodge's original pixel atlases.

The reference PNGs use the macOS arm64 Pillow 11.3.0 wheel for CPython 3.13.
"""

import argparse
from pathlib import Path
from math import sin
from random import Random
from PIL import Image, ImageDraw

DEFAULT_OUTPUT = Path(__file__).resolve().parents[1] / "examples/ronin-dodge/assets"
PALETTE = [
    "#121621",
    "#22263a",
    "#343247",
    "#484056",
    "#655368",
    "#947184",
    "#bc9091",
    "#e9b88d",
    "#d54b43",
    "#f27955",
    "#efb65f",
    "#45616c",
    "#789294",
    "#f4e9cc",
    "#29202e",
]
(
    INK,
    NIGHT,
    PLUM,
    MOUNT,
    SHADE,
    SMOKE,
    ROSE,
    PEACH,
    RED,
    FIRE,
    GOLD,
    TEAL,
    JADE,
    CREAM,
    BARK,
) = PALETTE
CLEAR = (0, 0, 0, 0)
GLYPHS = {
    " ": ["00000"] * 7,
    "A": "01110 10001 10001 11111 10001 10001 10001",
    "B": "11110 10001 10001 11110 10001 10001 11110",
    "C": "01111 10000 10000 10000 10000 10000 01111",
    "D": "11110 10001 10001 10001 10001 10001 11110",
    "E": "11111 10000 10000 11110 10000 10000 11111",
    "F": "11111 10000 10000 11110 10000 10000 10000",
    "G": "01111 10000 10000 10111 10001 10001 01110",
    "H": "10001 10001 10001 11111 10001 10001 10001",
    "I": "01110 00100 00100 00100 00100 00100 01110",
    "J": "00111 00010 00010 00010 10010 10010 01100",
    "K": "10001 10010 10100 11000 10100 10010 10001",
    "L": "10000 10000 10000 10000 10000 10000 11111",
    "M": "10001 11011 10101 10101 10001 10001 10001",
    "N": "10001 11001 11001 10101 10011 10011 10001",
    "O": "01110 10001 10001 10001 10001 10001 01110",
    "P": "11110 10001 10001 11110 10000 10000 10000",
    "Q": "01110 10001 10001 10001 10101 10010 01101",
    "R": "11110 10001 10001 11110 10100 10010 10001",
    "S": "01111 10000 10000 01110 00001 00001 11110",
    "T": "11111 00100 00100 00100 00100 00100 00100",
    "U": "10001 10001 10001 10001 10001 10001 01110",
    "V": "10001 10001 10001 10001 10001 01010 00100",
    "W": "10001 10001 10001 10101 10101 11011 10001",
    "X": "10001 10001 01010 00100 01010 10001 10001",
    "Y": "10001 10001 01010 00100 00100 00100 00100",
    "Z": "11111 00001 00010 00100 01000 10000 11111",
    "0": "01110 10001 10011 10101 11001 10001 01110",
    "1": "00100 01100 00100 00100 00100 00100 01110",
    "2": "01110 10001 00001 00010 00100 01000 11111",
    "3": "11110 00001 00001 01110 00001 00001 11110",
    "4": "00010 00110 01010 10010 11111 00010 00010",
    "5": "11111 10000 10000 11110 00001 00001 11110",
    "6": "01110 10000 10000 11110 10001 10001 01110",
    "7": "11111 00001 00010 00100 01000 01000 01000",
    "8": "01110 10001 10001 01110 10001 10001 01110",
    "9": "01110 10001 10001 01111 00001 00001 01110",
    "/": "00001 00001 00010 00100 01000 10000 10000",
    "-": "00000 00000 00000 11111 00000 00000 00000",
    ".": "00000 00000 00000 00000 00000 00110 00110",
    "!": "00100 00100 00100 00100 00100 00000 00100",
}
GLYPHS = {k: v.split() if isinstance(v, str) else v for k, v in GLYPHS.items()}


def lettering(draw, x, y, text, color, scale=1, step=6, slant=False):
    for ci, ch in enumerate(text):
        for row, pattern in enumerate(GLYPHS[ch]):
            for col, bit in enumerate(pattern):
                if bit == "1":
                    xx = (
                        x
                        + (step * ci + col) * scale
                        + ((6 - row) // 3 if slant else 0) * scale
                    )
                    yy = y + row * scale
                    draw.rectangle((xx, yy, xx + scale - 1, yy + scale - 1), fill=color)


def backdrop():
    im = Image.new("RGBA", (320, 224), NIGHT)
    d = ImageDraw.Draw(im)
    rng = Random(1849)
    # Sparse star field above the cloud bands. All stippling is seeded.
    for _ in range(105):
        x, y = rng.randrange(320), rng.randrange(86)
        d.point((x, y), fill=rng.choice([MOUNT, SHADE, SMOKE]))
    for top, height, col in [
        (43, 44, PLUM),
        (75, 46, MOUNT),
        (99, 52, SHADE),
        (135, 41, SMOKE),
    ]:
        d.rectangle((0, top, 319, top + height), fill=col)
        for _ in range(22):
            x = rng.randrange(-25, 320)
            y = top + rng.randrange(-3, 4)
            w = rng.randrange(5, 50)
            d.line((x, y, x + w, y), fill=col)
    d.ellipse((210, 35, 281, 106), fill=RED)
    d.ellipse((213, 36, 278, 101), fill=FIRE)
    for y, col, w in [
        (48, PEACH, 14),
        (82, RED, 33),
        (89, RED, 47),
        (95, RED, 45),
        (100, MOUNT, 84),
    ]:
        x = 243 - w // 2
        d.line((x, y, x + w, y), fill=col, width=2)
    for x, y, w in [
        (172, 57, 40),
        (243, 64, 52),
        (22, 63, 54),
        (57, 80, 32),
        (274, 71, 50),
        (133, 90, 51),
    ]:
        d.line((x, y, x + w, y), fill=SMOKE)
        d.line((x + 9, y - 2, x + w - 6, y - 2), fill=SHADE)
    far = [
        (-5, 127),
        (20, 117),
        (48, 122),
        (73, 107),
        (94, 111),
        (119, 99),
        (140, 107),
        (164, 91),
        (181, 99),
        (208, 83),
        (232, 95),
        (251, 87),
        (274, 103),
        (294, 98),
        (323, 111),
    ]
    d.polygon(far + [(320, 167), (0, 167)], fill=SMOKE)
    crest = [
        (-4, 139),
        (20, 128),
        (48, 134),
        (72, 116),
        (97, 122),
        (120, 112),
        (149, 119),
        (171, 102),
        (188, 95),
        (199, 83),
        (207, 80),
        (218, 94),
        (226, 98),
        (241, 111),
        (264, 117),
        (278, 107),
        (304, 118),
        (324, 113),
    ]
    d.polygon(crest + [(320, 170), (0, 170)], fill=MOUNT)
    d.polygon(
        [
            (184, 100),
            (199, 83),
            (207, 80),
            (217, 94),
            (211, 91),
            (211, 96),
            (205, 88),
            (202, 94),
            (199, 91),
            (192, 98),
        ],
        fill=ROSE,
    )
    for x, y in [(202, 97), (197, 103), (210, 100), (207, 108)]:
        d.line((x, y, x - 8, y + 9), fill=SHADE)
    near = [
        (x, round(141 + 11 * sin(x / 28) + 6 * sin(x / 13))) for x in range(-5, 330, 4)
    ]
    d.polygon(near + [(325, 183), (0, 183)], fill=PLUM)
    for x in range(-8, 332, 6):
        y = round(142 + 11 * sin(x / 28) + 6 * sin(x / 13))
        height = rng.randrange(3, 13)
        d.polygon([(x - 4, y + 2), (x, y - height), (x + 4, y + 2)], fill=PLUM)
    # A gate in the middle distance, with the curved silhouette of its cap.
    for x in (267, 287):
        d.polygon([(x, 113), (x + 3, 113), (x + 1, 158), (x - 2, 158)], fill=NIGHT)
    d.polygon(
        [(255, 105), (262, 108), (296, 108), (305, 104), (300, 111), (262, 112)],
        fill=NIGHT,
    )
    d.rectangle((262, 116, 297, 118), fill=NIGHT)
    d.rectangle((277, 110, 280, 116), fill=NIGHT)
    d.line((256, 105, 262, 107), fill=ROSE)
    d.line((264, 108, 294, 108), fill=ROSE)
    # The roof silhouette and small tile rhythms mark the playable foreground.
    d.polygon(
        [
            (0, 167),
            (42, 162),
            (94, 164),
            (140, 159),
            (190, 162),
            (240, 157),
            (320, 159),
            (320, 224),
            (0, 224),
        ],
        fill=INK,
    )
    for x in range(-40, 350, 17):
        d.line((x, 166, x - 21, 223), fill=NIGHT, width=2)
        for y in (176, 192, 209):
            d.line((x - (y - 166) // 3, y, x + 10 - (y - 166) // 3, y), fill=NIGHT)
    for _ in range(130):
        x, y = rng.randrange(320), rng.randrange(166, 224)
        d.line(
            (x, y, x + rng.randrange(1, 5), y), fill=rng.choice([PLUM, NIGHT, NIGHT])
        )
    return im


def ronin(phase=0):
    im = Image.new("RGBA", (32, 32), CLEAR)
    d = ImageDraw.Draw(im)
    shift = phase % 2
    d.ellipse((3, 28, 29, 31), fill=INK)
    d.polygon(
        [
            (13, 17),
            (21, 17),
            (25, 27),
            (21, 28),
            (18, 25),
            (14, 30),
            (9, 30),
            (13, 24),
            (7, 25),
        ],
        fill=INK,
    )
    d.polygon([(13, 17), (20, 17), (21, 22), (15, 25), (10, 26), (13, 21)], fill=TEAL)
    d.line((14, 20, 12, 24), fill=JADE)
    d.line((19, 23, 22, 27), fill=MOUNT)
    d.rectangle((16, 10, 21, 16), fill=BARK)
    d.rectangle((18, 12, 22, 14), fill=PEACH)
    d.point((22, 12), fill=CREAM)
    d.polygon(
        [
            (14, 14),
            (20, 16),
            (21, 18),
            (14, 17),
            (9, 19 - shift),
            (3, 16 + shift),
            (9, 16),
        ],
        fill=RED,
    )
    d.line((10, 16, 14, 15), fill=FIRE)
    d.line((20, 15, 16, 15), fill=FIRE)
    d.polygon(
        [(3, 11), (11, 6), (16, 2), (20, 4), (23, 8), (29, 11), (27, 13), (5, 13)],
        fill=INK,
    )
    d.polygon(
        [(4, 10), (12, 6), (16, 3), (19, 4), (23, 9), (27, 10), (18, 10), (10, 12)],
        fill=GOLD,
    )
    d.polygon([(15, 4), (17, 3), (20, 5), (24, 10), (20, 9)], fill=PEACH)
    d.line((6, 11, 25, 10), fill=SHADE)
    d.point((14, 5), fill=CREAM)
    d.line((20, 20, 28, 13 + shift), fill=INK, width=3)
    d.line((21, 19, 28, 12 + shift), fill=JADE)
    d.point((28, 12 + shift), fill=CREAM)
    d.rectangle((19, 18, 21, 20), fill=PEACH)
    d.point((19, 18), fill=GOLD)
    return im


def star(phase):
    im = Image.new("RGBA", (16, 16), CLEAR)
    d = ImageDraw.Draw(im)
    if phase:
        d.polygon(
            [
                (1, 2),
                (7, 4),
                (10, 4),
                (14, 1),
                (12, 7),
                (12, 10),
                (15, 14),
                (9, 12),
                (6, 12),
                (1, 15),
                (4, 9),
                (4, 6),
            ],
            fill=INK,
        )
        d.polygon(
            [(2, 2), (7, 5), (12, 4), (10, 7), (14, 13), (8, 11), (3, 13), (5, 9)],
            fill=JADE,
        )
        d.line((3, 3, 7, 7), fill=CREAM)
        d.line((9, 10, 13, 13), fill=TEAL)
    else:
        d.polygon(
            [(8, 0), (10, 5), (15, 7), (11, 9), (8, 15), (6, 11), (0, 8), (5, 6)],
            fill=INK,
        )
        d.polygon(
            [(8, 1), (9, 6), (14, 7), (9, 9), (8, 14), (6, 9), (1, 8), (6, 6)],
            fill=JADE,
        )
        d.line((8, 2, 7, 7), fill=CREAM)
        d.line((8, 8, 13, 7), fill=TEAL)
    d.rectangle((7, 7, 8, 8), fill=RED)
    return im


def lantern():
    im = Image.new("RGBA", (16, 16), CLEAR)
    d = ImageDraw.Draw(im)
    d.polygon([(7, 0), (13, 5), (12, 11), (8, 15), (2, 10), (3, 4)], fill=INK)
    d.polygon([(7, 1), (12, 5), (11, 10), (7, 13), (3, 9), (4, 5)], fill=GOLD)
    d.polygon([(7, 3), (10, 6), (7, 10), (5, 7)], fill=FIRE)
    d.point((7, 5), fill=CREAM)
    return im


def generate(output):
    output.mkdir(parents=True, exist_ok=True)
    atlas = Image.new("RGBA", (320, 256), CLEAR)
    atlas.paste(backdrop(), (0, 0))
    atlas.paste(ronin(0), (0, 224))
    atlas.paste(ronin(1), (32, 224))
    atlas.paste(star(0), (64, 224))
    atlas.paste(star(1), (80, 224))
    atlas.paste(lantern(), (96, 224))
    atlas.save(output / "sprites.png", optimize=True)
    # Rows 0..3 contain ASCII. Rows 4..31 contain the transparent title overlay.
    fix = Image.new("RGBA", (320, 256), CLEAR)
    d = ImageDraw.Draw(fix)
    for ch in GLYPHS:
        n = ord(ch)
        lettering(d, n % 40 * 8 + 1, n // 40 * 8, ch, CREAM)
    d.rectangle(
        (127 % 40 * 8, 127 // 40 * 8, 127 % 40 * 8 + 7, 127 // 40 * 8 + 7), fill=INK
    )
    layer = Image.new("RGBA", (320, 224), CLEAR)
    d = ImageDraw.Draw(layer)
    lettering(d, 25, 42, "RONIN", INK, 4, 6, True)
    lettering(d, 24, 39, "RONIN", CREAM, 4, 6, True)
    lettering(d, 24, 79, "DODGE", INK, 4, 6, True)
    lettering(d, 23, 76, "DODGE", GOLD, 4, 6, True)
    d.rectangle((26, 116, 119, 116), fill=RED)
    d.rectangle((124, 116, 134, 116), fill=FIRE)
    lettering(d, 25, 131, "EVADE THE SHURIKEN", CREAM)
    lettering(d, 25, 143, "CATCH THE GOLD SEALS", PEACH)
    d.rectangle((25, 177, 145, 194), fill=INK, outline=RED)
    lettering(d, 32, 182, "PRESS A OR START", CREAM)
    fix.alpha_composite(layer, (0, 32))
    fix.save(output / "fix.png", optimize=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, default=DEFAULT_OUTPUT)
    generate(parser.parse_args().out)
