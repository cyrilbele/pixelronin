"""Exercise the user-facing relink helper against a recording linker and objcopy."""

import json
import os
import re
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SOURCE = "scripts/relink-game.sh"


def collect(out):
    out.mkdir(parents=True, exist_ok=True)
    tc = out / "tool chain"
    (tc / "bin").mkdir(parents=True)
    (tc / "lib").mkdir()
    (out / "obj").mkdir()
    (out / "obj/0000.o").write_bytes(b"object")
    linker = tc / "bin/ld"
    linker.write_text(
        '#!/bin/sh\nprintf "%s\\n" "$@" > ld.args\nwhile [ "$1" != "-o" ]; do shift; done\nprintf elf > "$2"\n'
    )
    copier = tc / "bin/objcopy"
    copier.write_text(
        '#!/bin/sh\nset -eu\ntest "$1" = "-O" && test "$2" = "binary"\ncp "$3" "$4"\n'
    )
    for tool in (linker, copier):
        tool.chmod(0o755)
    src = ROOT / SOURCE
    counts = {}
    continuation = False
    for i, line in enumerate(src.read_text().splitlines(), 1):
        if not continuation and line.strip() and not line.lstrip().startswith("#"):
            counts[i] = 0
        continuation = line.endswith("\\")
    env = dict(os.environ, PS4=":unit-line:$LINENO: ")
    for args, expected, dest in [
        ([], 2, None),
        ([str(tc)], 0, "relinked.elf"),
        ([str(tc), "my game.elf"], 0, "my game.elf"),
    ]:
        result = subprocess.run(
            ["/bin/sh", "-x", src, *args],
            cwd=out,
            env=env,
            text=True,
            capture_output=True,
        )
        if result.returncode != expected:
            raise RuntimeError(result.stderr)
        if dest:
            assert result.stdout.strip() == dest + ".bin"
            assert (out / (dest + ".bin")).read_bytes() == b"elf"
            args = (out / "ld.args").read_text().splitlines()
            assert (
                "obj/0000.o" in args
                and "-L" + str(tc / "lib") in args
                and args[args.index("-o") + 1] == dest
            )
        else:
            assert "Usage:" in result.stderr
        for match in re.finditer(r"^:+unit-line:(\d+): ", result.stderr, re.M):
            i = int(match[1])
            if i in counts:
                counts[i] += 1
    (out / "shell.json").write_text(json.dumps({SOURCE: counts}))
