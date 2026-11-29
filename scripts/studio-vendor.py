#!/usr/bin/env python3
"""Rebuild Studio's checked-in offline editor library and its license inventory."""

import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1] / "studio/editor"
BUN = "1.3.8"


def main():
    version = subprocess.check_output(["bun", "--version"], text=True).strip()
    if version != BUN:
        raise SystemExit(f"Use Bun {BUN} to reproduce the editor library.")
    vendor = ROOT / "vendor"
    vendor.mkdir(exist_ok=True)
    lock = json.loads((ROOT / "package-lock.json").read_text())
    notices = ["# PixelRonin Studio editor dependencies", ""]
    for name, record in sorted(lock["packages"].items()):
        if not name:
            continue
        directory = ROOT / name
        package = json.loads((directory / "package.json").read_text())
        if package["version"] != record["version"]:
            raise ValueError(f"Run npm ci --ignore-scripts in {ROOT}")
        licenses = sorted(
            p
            for p in directory.iterdir()
            if p.is_file()
            and p.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE"))
        )
        if not licenses:
            raise ValueError(f"Review the license of {name}")
        notices.extend(
            [f"## {package['name']} {package['version']}", "", record["license"], ""]
        )
        for source in licenses:
            notices.extend([source.read_text().strip(), ""])
    (vendor / "NOTICES.md").write_text("\n".join(notices))
    subprocess.run(
        [
            "bun",
            "build",
            "src/dependencies.js",
            "--target",
            "browser",
            "--format",
            "iife",
            "--minify",
            "--outfile",
            "vendor/editor-libs.js",
        ],
        cwd=ROOT,
        check=True,
    )


if __name__ == "__main__":
    main()
