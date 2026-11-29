#!/usr/bin/env python3
"""Assemble a standalone Darwin compiler from the verified ngdevkit bottles."""

import argparse
import os
import re
import shutil
import subprocess
from pathlib import Path


def run(*args):
    return subprocess.check_output(args, text=True).strip()


def relocate(binary, libraries, brew_prefix, visited, allow_host_sources):
    binary = binary.resolve()
    if binary in visited:
        return
    visited.add(binary)
    binary.chmod(0o755)
    changes = []
    for line in run("otool", "-L", binary).splitlines()[1:]:
        old = line.strip().split(" (compatibility version")[0]
        if old.startswith(("/usr/lib/", "/System/", "@loader_path/", "@rpath/")):
            continue
        source = Path(old.replace("@@HOMEBREW_PREFIX@@", str(brew_prefix)))
        # The first load command of a dylib is its own install name.
        if binary.parent == libraries and source.name == binary.name:
            continue
        target = libraries / source.name
        if not target.exists():
            if not allow_host_sources or not source.is_file():
                raise ValueError(f"Missing dependency of {binary.name}: {source}")
            shutil.copy2(source, target)
        relocate(target, libraries, brew_prefix, visited, allow_host_sources)
        changes.extend(
            ["-change", old, "@loader_path/" + os.path.relpath(target, binary.parent)]
        )
    for rpath in re.findall(
        r"cmd LC_RPATH\s+cmdsize \d+\s+path (.+?) \(offset", run("otool", "-l", binary)
    ):
        if rpath.startswith(("@@HOMEBREW_PREFIX@@/", str(brew_prefix) + "/")):
            changes.extend(["-delete_rpath", rpath])
    if binary.parent == libraries:
        changes.extend(["-id", "@loader_path/" + binary.name])
    if changes:
        subprocess.run(
            ["install_name_tool", *changes, binary], check=True, capture_output=True
        )
    subprocess.run(
        ["codesign", "--force", "--sign", "-", binary], check=True, capture_output=True
    )


def assemble(toolchain, runtime, dest, brew_prefix, host_libraries=None):
    bin_dir = dest / "bin"
    lib = dest / "lib"
    libs = dest / "dylibs"
    for path in (bin_dir, lib, libs):
        path.mkdir(exist_ok=True, parents=True)
    if host_libraries:
        for library in host_libraries.iterdir():
            if library.is_file():
                shutil.copy2(library, libs / library.name)
    (gcc_dir,) = (toolchain / "m68k-neogeo-elf/lib/gcc/m68k-neogeo-elf").iterdir()
    drivers = {
        name: toolchain / "bin" / ("m68k-neogeo-elf-" + name)
        for name in ("gcc", "as", "ld", "objcopy", "nm", "size")
    }
    drivers["cc1"] = gcc_dir / "cc1"
    drivers["sdasz80"] = toolchain / "z80-neogeo-ihx/bin/sdasz80"
    drivers["sdldz80"] = toolchain / "z80-neogeo-ihx/bin/sdldz80"
    visited = set()
    for name, source in drivers.items():
        target = bin_dir / name
        shutil.copy2(source, target)
        relocate(target, libs, brew_prefix, visited, host_libraries is None)
    shutil.copytree(gcc_dir / "include", dest / "include", dirs_exist_ok=True)
    shutil.copy2(gcc_dir / "libgcc.a", lib)
    for name in (
        "ngdevkit-crt0.o",
        "ngdevkit-crti.o",
        "ngdevkit-crtn.o",
        "libngdevkit.a",
        "libsyscalls.a",
        "ngdevkit.ld",
    ):
        shutil.copy2(runtime / "m68k-neogeo-elf/lib" / name, lib)
    print(run(bin_dir / "gcc", "--version").splitlines()[0])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("toolchain", "runtime", "destination"):
        parser.add_argument(arg, type=Path)
    parser.add_argument("--brew-prefix", type=Path, default=Path("/opt/homebrew"))
    parser.add_argument(
        "--host-libraries",
        type=Path,
        help="Pinned, relocated dylibs to use before searching the build host",
    )
    args = parser.parse_args()
    assemble(
        args.toolchain,
        args.runtime,
        args.destination.resolve(),
        args.brew_prefix,
        args.host_libraries,
    )
