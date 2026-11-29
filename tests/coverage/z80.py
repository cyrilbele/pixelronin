"""Map executed instruction addresses to source lines using the assembler's own listing."""

import json
import os
import re
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def data_tables(name):
    if name == "driver":
        return "", ""
    if name == "sequencer":
        header = "PHASE_INCREMENT=30000\nSTEP_COUNT=2\nAUTO_START=0\nLOOP_SONG=1\n"
        effects = "".join(f"fx_{i}: .db 42,2,3,15,10,5,0\n" for i in range(3))
        return header, effects + "song: .db 48,1,10,30,1,8,32,0,5,5,0,0\n"
    header = "AUTO_COMMAND=0\nFIRST_SONG=64\nNOISE_PERIOD=16\n"
    off = (
        "off_table:\n"
        + "    .dw silence_data\n" * 14
        + "silence_data: .db 5,8,0,6,8,0,0\n"
    )
    commands = {64: "song", 128: "effect", 129: "lower"}
    table = "commands:\n" + "".join(
        f"    .dw {commands.get(i, 0)}\n" for i in range(64, 224)
    )
    return (
        header,
        off
        + table
        + """
song: .db 0,1
    .dw music_voices
effect: .db 3,1
    .dw effect_voices
lower: .db 1,1
    .dw effect_voices
music_voices: .db 0
    .dw track
    .db 255
effect_voices: .db 1
    .dw oneshot
    .db 255
track: .db 3
    .dw pattern_data
    .db 2
    .dw track
pattern_data: .db 5,0x28,0xf0,6,0x18,0x80,7,0xf8,1,1,4,4
oneshot: .db 5,8,12,1,8,0
""",
    )


def collect(out):
    out.mkdir(parents=True, exist_ok=True)
    tc = (
        Path(os.environ.get("PIXELRONIN_TOOLCHAIN", ROOT / ".tools/embedded")).resolve()
        / "bin"
    )
    z80 = ROOT / "third_party/geolith/src/z80"
    runner = out / "z80-test"
    subprocess.run(
        [
            "cc",
            "-std=c11",
            "-O1",
            "-I",
            z80,
            ROOT / "tests/host/z80.c",
            z80 / "z80.c",
            "-o",
            runner,
        ],
        check=True,
    )
    files = {}
    for src in sorted((ROOT / "sdk/audio").glob("*.s")):
        name = src.stem
        case = out / name
        case.mkdir()
        prefix, suffix = data_tables(name)
        source = src.read_text()
        (case / "fixture.s").write_text(prefix + source + "\n" + suffix)
        subprocess.run(
            [tc / "sdasz80", "-los", "fixture.rel", "fixture.s"], cwd=case, check=True
        )
        subprocess.run(
            [tc / "sdldz80", "-n", "-i", "fixture.ihx", "fixture.rel"],
            cwd=case,
            check=True,
        )
        rom = bytearray(32768)
        for record in (case / "fixture.ihx").read_text().splitlines():
            row = bytes.fromhex(record[1:])
            if row[3] == 0:
                offset = int.from_bytes(row[1:3], "big")
                assert offset + row[0] <= len(rom)
                rom[offset : offset + row[0]] = row[4:-1]
        (case / "rom.bin").write_bytes(rom)
        subprocess.run([runner, "rom.bin", "trace.bin", name], cwd=case, check=True)
        trace = (case / "trace.bin").read_bytes()
        mapping = {}
        listing = re.compile(r"^\s*([0-9A-Fa-f]{6})\s+.+?\[\s*\d+\]\s+(\d+)\s")
        source_lines = source.splitlines()
        for line in (case / "fixture.lst").read_text().splitlines():
            match = listing.match(line)
            if match:
                n = int(match[2]) - len(prefix.splitlines())
                if 1 <= n <= len(source_lines):
                    mapping[n] = int(trace[int(match[1], 16)])
        instructions = {
            i
            for i, s in enumerate(source_lines, 1)
            if re.match(r"^[a-z]+\s*(?:\s|$)", s.split(";", 1)[0].strip())
        }
        if set(mapping) != instructions:
            raise ValueError(
                f"Unmapped Z80 instructions in {src}: {sorted(set(mapping) ^ instructions)}"
            )
        files[src.relative_to(ROOT).as_posix()] = mapping
    (out / "z80.json").write_text(json.dumps(files))
