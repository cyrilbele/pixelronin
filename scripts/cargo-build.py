#!/usr/bin/env python3
"""Build release targets with stable virtual paths for the checkout and dependency registry."""

import argparse
from contextlib import contextmanager
import os
from pathlib import Path
import shlex
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]


@contextmanager
def compiler_flags(flags):
    # cmake-rs forwards cc's parsed arguments to SDL as a single CMake string.
    # Clang response files preserve arguments with spaces across both parsers.
    if any(any(c.isspace() for c in flag) for flag in flags):
        with tempfile.NamedTemporaryFile(
            mode="w", encoding="utf-8", dir="/tmp", suffix=".rsp"
        ) as response:
            for flag in flags:
                response.write(
                    '"' + flag.replace("\\", "\\\\").replace('"', '\\"') + '"\n'
                )
            response.flush()
            yield "@" + response.name
    else:
        yield shlex.join(flags)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("target", choices=["kernel", "cli"])
    p.add_argument(
        "--darwin-target",
        choices=["aarch64-apple-darwin", "x86_64-apple-darwin"],
        help="Build the native reader for a specific macOS architecture.",
    )
    args = p.parse_args()
    if args.darwin_target and args.target != "cli":
        p.error("--darwin-target requires cli")
    env = os.environ.copy()
    flags = (
        env["CARGO_ENCODED_RUSTFLAGS"].split("\x1f")
        if env.get("CARGO_ENCODED_RUSTFLAGS")
        else shlex.split(env.get("RUSTFLAGS", ""))
    )
    cargo = Path(env.get("CARGO_HOME", Path.home() / ".cargo")).resolve()
    # SDL's CMake asks Git for a revision even in the published crate. When a
    # Cargo cache lives in a checkout, that query must stop before the parent
    # repository or the binary records PixelRonin's unrelated commit.
    ceilings = [str(cargo), str(ROOT)]
    if env.get("GIT_CEILING_DIRECTORIES"):
        ceilings.append(env["GIT_CEILING_DIRECTORIES"])
    env["GIT_CEILING_DIRECTORIES"] = os.pathsep.join(ceilings)
    sysroot = Path(
        subprocess.check_output(
            ["rustc", "--print", "sysroot"], cwd=ROOT, text=True
        ).strip()
    ).resolve()
    # rustc uses the last applicable mapping. Nested directory rules come last.
    maps = [(ROOT, "/pixelronin"), (cargo, "/cargo"), (sysroot, "/rust")]
    flags.extend(f"--remap-path-prefix={local}={stable}" for local, stable in maps)
    env["CARGO_ENCODED_RUSTFLAGS"] = "\x1f".join(flags)
    cflags = shlex.split(env.get("CFLAGS", "")) + [
        f"-ffile-prefix-map={local}={stable}" for local, stable in maps
    ]
    env["CC_SHELL_ESCAPED_FLAGS"] = "1"
    options = (
        [
            "-p",
            "pixelronin-wasm",
            "--profile",
            "wasm",
            "--target",
            "wasm32-unknown-unknown",
        ]
        if args.target == "kernel"
        else ["--release", "-p", "pixelronin"]
    )
    if args.darwin_target:
        options.extend(["--target", args.darwin_target])
    with compiler_flags(cflags) as value:
        env["CFLAGS"] = value
        subprocess.run(
            ["cargo", "build", "--locked", *options], cwd=ROOT, env=env, check=True
        )


if __name__ == "__main__":
    main()
