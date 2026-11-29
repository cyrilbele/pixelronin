#!/usr/bin/env python3
"""Collect license texts from the precise Cargo build graph and vendored components."""

import argparse
import json
from pathlib import Path
import re
import subprocess
import zipfile

ROOT = Path(__file__).resolve().parents[1]
LICENSE_PREFIXES = ("LICENSE", "LICENCE", "COPYING", "COPYRIGHT", "NOTICE", "UNLICENSE")


def cargo_graph(package, platform):
    cmd = [
        "cargo",
        "metadata",
        "--locked",
        "--offline",
        "--format-version",
        "1",
        "--filter-platform",
        platform,
    ]
    tree = json.loads(subprocess.check_output(cmd, cwd=ROOT))
    packages = {p["id"]: p for p in tree["packages"]}
    nodes = {n["id"]: n for n in tree["resolve"]["nodes"]}
    todo = [next(p["id"] for p in packages.values() if p["name"] == package)]
    seen = set()
    while todo:
        item = todo.pop()
        if item not in seen:
            seen.add(item)
            todo.extend(dep["pkg"] for dep in nodes[item]["deps"])
    return [packages[p] for p in sorted(seen) if packages[p]["source"]]


def cargo_notices(packages):
    rows = [
        "# Dépendances Cargo distribuées",
        "",
        "La liste inclut les dépendances de construction verrouillées pour la cible.",
        "",
        "| Paquet | Version | Licence du manifeste |",
        "|---|---|---|",
    ]
    files = {}
    by_name = {p["name"]: Path(p["manifest_path"]).parent for p in packages}
    for p in sorted(packages, key=lambda p: (p["name"], p["version"])):
        name, version, license = p["name"], p["version"], p["license"]
        directory = Path(p["manifest_path"]).parent
        texts = {
            f.name: f
            for f in directory.iterdir()
            if f.is_file() and f.name.upper().startswith(LICENSE_PREFIXES)
        }
        if p["license_file"]:
            f = directory / p["license_file"]
            texts[f.name] = f
        if name == "sdl2-sys":
            texts["LICENSE-bindings"] = by_name["sdl2"] / "LICENSE"
            texts["LICENSE-SDL.txt"] = directory / "SDL/LICENSE.txt"
            for f in (directory / "SDL/src").rglob("LICENSE*"):
                if f.is_file():
                    texts[str(f.relative_to(directory))] = f
        if not texts and (
            "wasmtime" in (p["repository"] or "")
            or name.startswith(("cranelift-", "pulley-"))
        ):
            texts["LICENSE"] = by_name["wasmtime"] / "LICENSE"
        if not texts and "wasm-tools" in (p["repository"] or ""):
            # The upstream repository offers the same Apache 2.0 + LLVM exception as Wasmtime.
            texts["Apache-2.0-with-LLVM-exception"] = by_name["wasmtime"] / "LICENSE"
        if not texts or not license:
            raise ValueError("License review required for " + name + " " + version)
        bound = Path("cargo") / (name + "-" + version)
        for label, path in texts.items():
            files[str(bound / label)] = path.read_bytes()
        rows.append(
            f"| [{name}](https://crates.io/crates/{name}/{version}) | {version} | {license} |"
        )
    files["cargo-index.md"] = ("\n".join(rows) + "\n").encode()
    return files


def collect(scope, platform):
    packages = cargo_graph("pixelronin-wasm", "wasm32-unknown-unknown")
    if scope in ("native", "reader"):
        host = cargo_graph("pixelronin", platform)
        packages = list({p["id"]: p for p in packages + host}.values())
    files = cargo_notices(packages)
    for directory in ["ngdevkit", "wdoc"]:
        for f in (ROOT / "third_party" / directory).iterdir():
            if f.is_file() and not f.name.endswith(".zip"):
                files[directory + "/" + f.name] = f.read_bytes()
    for short, src in [
        ("geolith/LICENSE", "LICENSE"),
        ("geolith/Z80-LICENSE", "src/z80/LICENSE"),
        ("geolith/PIXELRONIN.md", "PIXELRONIN.md"),
    ]:
        files[short] = (ROOT / "third_party/geolith" / src).read_bytes()
    for short, src, token in [
        ("YMFM", "ymfm/ymfm_opn.c", "Copyright (c) 2021 Aaron Giles"),
        ("Musashi", "m68k/m68kcpu.c", "MUSASHI"),
    ]:
        text = (ROOT / "third_party/geolith/src" / src).read_text()
        notice = next(
            s for s in re.findall(r"/\*(.*?)\*/", text, flags=re.S) if token in s
        )
        files["geolith/" + short + "-LICENSE"] = notice.strip().encode() + b"\n"
    sysroot = Path(
        subprocess.check_output(
            ["rustc", "--print", "sysroot"], text=True, cwd=ROOT
        ).strip()
    )
    std = sysroot / "share/doc/rust"
    files["rust-standard/COPYRIGHT-library.html"] = (
        std / "COPYRIGHT-library.html"
    ).read_bytes()
    for f in (std / "licenses").iterdir():
        if f.is_file():
            files["rust-standard/" + f.name] = f.read_bytes()
    files["THIRD_PARTY_NOTICES.md"] = (ROOT / "THIRD_PARTY_NOTICES.md").read_bytes()
    if scope == "native":
        for f in (ROOT / "third_party/toolchain/licences").rglob("*"):
            if f.is_file():
                files[
                    "toolchain/"
                    + str(f.relative_to(ROOT / "third_party/toolchain/licences"))
                ] = f.read_bytes()
    return files


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--scope", choices=["native", "web", "reader"], required=True)
    parser.add_argument(
        "--platform",
        choices=["aarch64-apple-darwin", "x86_64-apple-darwin"],
        default="aarch64-apple-darwin",
    )
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--directory", type=Path)
    group.add_argument("--zip", type=Path)
    args = parser.parse_args()
    files = collect(args.scope, args.platform)
    if args.zip:
        with zipfile.ZipFile(args.zip, "w") as bundle:
            for k, data in sorted(files.items()):
                entry = zipfile.ZipInfo(k, date_time=(1980, 1, 1, 0, 0, 0))
                entry.external_attr = 0o100644 << 16
                bundle.writestr(entry, data, zipfile.ZIP_DEFLATED, compresslevel=9)
    else:
        for k, data in files.items():
            f = args.directory / k
            f.parent.mkdir(parents=True, exist_ok=True)
            f.write_bytes(data)
    print(f"{len(files)} notices et ressources ({args.scope})")


if __name__ == "__main__":
    main()
