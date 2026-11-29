#!/usr/bin/env python3
"""Build the original pre-studio cartridge and check an independently visible sprite in MAME."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import zipfile
from PIL import Image

ROOT = Path(__file__).resolve().parents[1]


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--output", type=Path, required=True)
    p.add_argument("--cli", type=Path, default=ROOT / "target/release/pixelronin")
    p.add_argument(
        "--toolchain",
        type=Path,
        default=os.environ.get("PIXELRONIN_TOOLCHAIN", ROOT / ".tools/embedded"),
    )
    p.add_argument("--mame", default="mame")
    a = p.parse_args()
    out = a.output.resolve()
    out.mkdir(exist_ok=True, parents=True)
    tools = a.toolchain.resolve()
    bin = tools / "bin"
    lib = tools / "lib"

    def run(command):
        return subprocess.check_output(command, cwd=out, text=True)

    run(
        [
            bin / "gcc",
            "-B" + str(bin) + "/",
            "-nostdinc",
            "-isystem",
            tools / "include",
            "-m68000",
            "-Os",
            "-ffreestanding",
            "-fno-common",
            "-c",
            ROOT / "tests/fixtures/spike.c",
            "-o",
            "spike.o",
        ]
    )
    run(
        [
            bin / "ld",
            "-L" + str(lib),
            "--defsym",
            "rom_NGH_ID=0x0999",
            "--defsym",
            "rom_eye_catcher_mode=2",
            "-T",
            lib / "ngdevkit.ld",
            "-o",
            "spike.elf",
            lib / "ngdevkit-crt0.o",
            lib / "ngdevkit-crti.o",
            "spike.o",
            lib / "ngdevkit-crtn.o",
            "-lngdevkit",
            "-lgcc",
        ]
    )
    run([bin / "objcopy", "-O", "binary", "spike.elf", "spike.bin"])
    symbols = {
        k: int(v, 16)
        for v, k in re.findall(
            r"^([0-9a-f]+) \w (spike_\w+)$", run([bin / "nm", "-n", "spike.elf"]), re.M
        )
    }
    native = (out / "spike.bin").read_bytes().ljust(0x100000, b"\xff")
    program = bytearray(native)
    program[::2], program[1::2] = native[1::2], native[::2]
    c1 = bytearray(0x80000)
    for row in range(32):
        c1[64 + row * 2] = 0xFC if row % 2 else 0x3F
    chips = {
        "pr-p1.p1": program,
        "pr-c1.c1": c1,
        "pr-c2.c2": bytes(len(c1)),
        "pr-s1.s1": bytes(0x20000),
        "pr-m1.m1": b"\xf3\x18\xfe".ljust(0x20000, b"\0"),
        "pr-v1.v1": bytes(0x80000),
    }
    manifest = {
        "schema": 1,
        "profile": "mvs-linear-v1",
        "title": "PixelRonin spike",
        "id": "prspike",
        "chips": {k: hashlib.sha256(v).hexdigest() for k, v in chips.items()},
    }
    rom = out / "spike.zip"
    with zipfile.ZipFile(rom, "w") as z:
        for name, data in sorted(
            {**chips, "cartridge.json": json.dumps(manifest).encode()}.items()
        ):
            z.writestr(
                zipfile.ZipInfo(name, date_time=(1980, 1, 1, 0, 0, 0)),
                data,
                zipfile.ZIP_DEFLATED,
            )
    replay = out / "spike-replay.json"
    replay.write_text(
        json.dumps(
            {
                "schema": 1,
                "events": [{"frame": 36, "buttons": 8}, {"frame": 51, "buttons": 0}],
            }
        )
    )
    binary = a.cli.resolve()
    result = json.loads(
        run(
            [
                binary,
                "--json",
                "render",
                "--cart",
                rom,
                "--frame",
                "120",
                "--replay",
                replay,
                "--out",
                "native.png",
            ]
        )
    )["data"]
    run([binary, "export", "--cart", rom, "--target", "mame", "--out", "oracle.zip"])
    with zipfile.ZipFile(out / "oracle.zip") as z:
        z.extractall(out)
    lua = out / "spike.lua"
    lua.write_text(f"""
local m=manager.machine
local space=m.devices[":maincpu"].spaces["program"]
local button=m.ioport.ports[":ctrl1:joy:JOY"].fields["P1 Right"]
local n=0
emu.register_frame_done(function()
    n=n+1
    if n==35 then button:set_value(1) end
    if n==50 then button:set_value(0) end
    if n==30 or n==120 then
        print("SPIKE",n,space:read_u16({symbols["spike_vblanks"]}),space:read_u16({symbols["spike_x"]}))
    end
    if n==120 then m.video:snapshot();m:exit() end
end,"frame")
""")
    env = {**os.environ, "SDL_VIDEODRIVER": "dummy", "SDL_AUDIODRIVER": "dummy"}
    proc = subprocess.run(
        [
            a.mame,
            "aes",
            "prspike",
            "-rompath",
            "roms",
            "-hashpath",
            "hash",
            "-video",
            "none",
            "-sound",
            "none",
            "-window",
            "-nothrottle",
            "-skip_gameinfo",
            "-autoboot_delay",
            "0",
            "-autoboot_script",
            lua,
            "-cfg_directory",
            "cfg",
            "-snapshot_directory",
            "snaps",
            "-seconds_to_run",
            "6",
        ],
        cwd=out,
        env=env,
        check=True,
        capture_output=True,
        text=True,
        timeout=30,
    )
    readings = [
        [int(v) for v in line]
        for line in re.findall(r"SPIKE\s+(\d+)\s+(\d+)\s+(\d+)", proc.stdout)
    ]
    assert readings == [[30, 29, 120], [120, 119, 135]], readings

    def mask(image):
        img = Image.open(image).convert("RGB")
        bg = img.getpixel((0, 0))
        return {
            (x, y)
            for y in range(img.height)
            for x in range(img.width)
            if img.getpixel((x, y)) != bg
        }

    native = mask(out / "native.png")
    mame = mask(sorted((out / "snaps").rglob("*.png"))[-1])
    assert native == mame and len(native) == 192
    box = [
        min(x for x, y in native),
        min(y for x, y in native),
        max(x for x, y in native),
        max(y for x, y in native),
    ]
    assert box == [135, 90, 150, 105], box
    data = {
        "status": "PASS",
        "mame": readings,
        "occupied_pixels": len(native),
        "box": box,
        "rgba_sha256": result["rgba_sha256"],
        "watchdog_resets": result["stats"]["watchdog_resets"],
    }
    (out / "spike.json").write_text(json.dumps(data, indent=2) + "\n")
    print(json.dumps(data))


if __name__ == "__main__":
    main()
