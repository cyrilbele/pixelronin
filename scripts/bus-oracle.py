#!/usr/bin/env python3
"""Use an original 68000 fixture to compare bus readbacks with independent MAME."""

import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parents[1]
LABELS = [
    "ram_high",
    "ram_low",
    "ram_mirror",
    "rom_first_word",
    "ngh",
    "rom_mirror",
    "user_jump",
    "palette_mirror",
    "palette_high",
    "palette_low",
    "palette_write_high",
    "palette_write_low",
    "palette_second_bank",
    "palette_first_bank",
    "done",
]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--cli", type=Path, default=ROOT / "target/release/pixelronin")
    parser.add_argument("--mame", default="mame")
    a = parser.parse_args()
    out = a.output.resolve()
    out.mkdir(exist_ok=True, parents=True)
    binary = a.cli.resolve()
    with tempfile.TemporaryDirectory(dir=out) as d:
        project = Path(d) / "busprobe"
        subprocess.run([binary, "new", project], capture_output=True, check=True)
        shutil.copyfile(ROOT / "tests/fixtures/memory.c", project / "src/main.c")
        build = json.loads(
            subprocess.check_output(
                [binary, "--json", "--project", project, "build"], text=True
            )
        )["data"]
        symbols = json.loads((Path(build["directory"]) / "symbols.json").read_text())
        addr = symbols["bus_observations"]
        cartridge = Path(build["package"])
        subprocess.run(
            [
                binary,
                "export",
                "--cart",
                cartridge,
                "--target",
                "mame",
                "--out",
                out / "probe.zip",
            ],
            check=True,
            capture_output=True,
        )
        with zipfile.ZipFile(out / "probe.zip") as z:
            z.extractall(out)
        script = out / "bus.lua"
        script.write_text(f"""
local n=0
local m=manager.machine
local space=m.devices[':maincpu'].spaces['program']
emu.register_frame_done(function()
    n=n+1
    if n==30 then
        local t={{}}
        for i=0,{len(LABELS) - 1} do t[i+1]=space:read_u16({addr}+2*i) end
        print('BUS',table.concat(t,','))
        m:exit()
    end
end,'frame')
""")
        env = {**os.environ, "SDL_VIDEODRIVER": "dummy", "SDL_AUDIODRIVER": "dummy"}
        mame = subprocess.run(
            [
                a.mame,
                "neogeo",
                "busprobe",
                "-bios",
                "euro",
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
                "-autoboot_delay",
                "0",
                "-autoboot_script",
                script,
                "-cfg_directory",
                "cfg",
                "-nvram_directory",
                "nvram",
                "-seconds_to_run",
                "3",
            ],
            cwd=out,
            env=env,
            check=True,
            capture_output=True,
            text=True,
            timeout=30,
        )
        expected = list(
            map(int, re.search(r"BUS\s+([0-9,]+)", mame.stdout).group(1).split(","))
        )
        inspect = """
import fs from 'node:fs';
const [wasm,cart,address,length]=process.argv.slice(1);
const {instance:{exports:e}}=await WebAssembly.instantiate(fs.readFileSync(wasm),{});
const bytes=fs.readFileSync(cart),at=e.pr_reserve(bytes.length);
new Uint8Array(e.memory.buffer).set(bytes,at);
if(e.pr_load()) throw Error('load');
for(let n=0;n<30;++n)if(e.pr_step(0))throw Error('step');
const base=Number(address)-0x100000;
console.log(JSON.stringify(Array.from({length:Number(length)},(_,n)=>e.pr_ram(base+2*n)*256+e.pr_ram(base+2*n+1))));
"""
        got = json.loads(
            subprocess.check_output(
                [
                    "node",
                    "--input-type=module",
                    "-e",
                    inspect,
                    ROOT / "runtime/pixelronin.wasm",
                    cartridge,
                    str(addr),
                    str(len(LABELS)),
                ]
            )
        )
        report = {
            "status": "PASS" if expected == got else "FAIL",
            "mame": dict(zip(LABELS, expected)),
            "pixelronin": dict(zip(LABELS, got)),
        }
        (out / "bus.json").write_text(json.dumps(report, indent=2) + "\n")
        print(json.dumps(report))
        assert got[-1] == expected[-1] == 0xCAFE and expected == got, [
            (n, x, y) for n, x, y in zip(LABELS, expected, got) if x != y
        ]


if __name__ == "__main__":
    main()
