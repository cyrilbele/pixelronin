#!/usr/bin/env python3
"""Assemble the macOS SDK, runnable example, source tree and offline manual."""

import argparse
import gzip
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tarfile
import tempfile

ROOT = Path(__file__).resolve().parents[1]
NAME = "PixelRonin-macOS-arm64"


def sha(p):
    with p.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def copy_sources(target):
    for name in [
        ".github",
        "crates",
        "sdk",
        "studio",
        "runtime",
        "third_party",
        "docs",
        "examples",
        "scripts",
        "branding",
        "tests",
    ]:
        shutil.copytree(
            ROOT / name,
            target / name,
            ignore=shutil.ignore_patterns("node_modules", "__pycache__", ".DS_Store"),
        )
    for name in [
        ".cargo/config.toml",
        ".gitignore",
        "AGENTS.md",
        "Cargo.lock",
        "Cargo.toml",
        "rust-toolchain.toml",
        "README.md",
        "TASKS.md",
        "PROMPT.md",
        "ARCHITECTURE.md",
        "design-qa.md",
        "THIRD_PARTY_NOTICES.md",
    ]:
        destination = target / name
        destination.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(ROOT / name, destination)
    # Git does not track empty directories. A working copy and a fresh clone must ship the same tree.
    for directory, _, _ in os.walk(target, topdown=False):
        folder = Path(directory)
        if folder != target and not any(folder.iterdir()):
            folder.rmdir()


def archive(tree, output):
    temp = tree.parent / (tree.name + ".tmp")
    with (
        temp.open("wb") as writer,
        gzip.GzipFile(
            filename="", mode="wb", fileobj=writer, mtime=0, compresslevel=6
        ) as compressed,
    ):
        with tarfile.open(fileobj=compressed, mode="w|") as tar:
            for path in [tree, *sorted(tree.rglob("*"))]:
                info = tar.gettarinfo(
                    str(path), arcname=str(Path(tree.name) / path.relative_to(tree))
                )
                info.mtime = 315532800
                info.uid = info.gid = 0
                info.uname = info.gname = ""
                if path.is_file():
                    info.mode = 0o755 if os.access(path, os.X_OK) else 0o644
                    with path.open("rb") as f:
                        tar.addfile(info, f)
                else:
                    info.mode = 0o755
                    tar.addfile(info)
    os.replace(temp, output)


def write_manifest(tree):
    manifest = {
        str(f.relative_to(tree)): sha(f) for f in sorted(tree.rglob("*")) if f.is_file()
    }
    (tree / "SHA256SUMS").write_text(
        "".join(f"{h}  {n}\n" for n, h in manifest.items())
    )
    return manifest


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--cli", type=Path, default=ROOT / "target/release/pixelronin")
    p.add_argument("--project", type=Path, required=True)
    p.add_argument("--out", type=Path, default=ROOT / "dist")
    p.add_argument("--evidence", type=Path)
    args = p.parse_args()
    binary, project, dist = (
        args.cli.resolve(),
        args.project.resolve(),
        args.out.resolve(),
    )
    dist.mkdir(exist_ok=True, parents=True)

    def cli(*cmd):
        return json.loads(
            subprocess.check_output(
                [binary, "--json", "--project", project, *cmd], text=True
            )
        )["data"]

    info = cli("doctor")
    if (
        info["os"] != "macos"
        or info["arch"] != "aarch64"
        or subprocess.check_output(
            ["/usr/bin/lipo", "-archs", binary], text=True
        ).strip()
        != "arm64"
    ):
        raise SystemExit("The release requires a native arm64 macOS CLI.")
    b = cli("build")
    build = Path(b["directory"])
    with tempfile.TemporaryDirectory(dir=dist, prefix=".kit-") as stage:
        tree = Path(stage) / NAME
        tree.mkdir()
        examples = tree / "examples"
        examples.mkdir()
        shutil.copy2(
            ROOT / "examples/Caravan-Pass.wdoc", examples / "Caravan-Pass.wdoc"
        )
        app_name = "PixelRonin Studio.app"
        subprocess.run(
            [
                "python3",
                ROOT / "scripts/build-studio.py",
                "--cli",
                binary,
                "--out",
                tree / app_name,
            ],
            check=True,
            stdout=subprocess.DEVNULL,
        )
        (tree / "bin").mkdir()
        sdk_path = Path(app_name) / "Contents/Resources/SDK"
        (tree / "bin/pixelronin").symlink_to(Path("..") / sdk_path / "bin/pixelronin")
        (tree / "toolchain").symlink_to(
            sdk_path / "toolchain", target_is_directory=True
        )
        for name in [
            "README.md",
            "THIRD_PARTY_NOTICES.md",
            "TASKS.md",
            "ARCHITECTURE.md",
            "design-qa.md",
            "PROMPT.md",
        ]:
            shutil.copy2(ROOT / name, tree / name)
        shutil.copytree(ROOT / "docs", tree / "docs")
        shutil.copytree(ROOT / "tests/golden", tree / "tests/golden")
        copy_sources(tree / "source")
        cli("web", "--out", examples / "Ronin-Dodge.html")
        cli("export", "--target", "neosd", "--out", examples / "Ronin-Dodge.neo")
        cli("export", "--target", "mame", "--out", examples / "Ronin-Dodge-MAME.zip")
        for source, name in [
            (build / "game.zip", "Ronin-Dodge.zip"),
            (project / "game.wdoc", "Ronin-Dodge.wdoc"),
            (build / "relink.zip", "relink.zip"),
            (build / "report.json", "build-report.json"),
            (build / "game.elf", "game.elf"),
            (build / "game.map", "game.map"),
            (build / "game.sym", "game.sym"),
        ]:
            shutil.copy2(source, examples / name)
        data = json.loads((ROOT / "tests/fixtures/dodge-replay.json").read_text())
        data["cartridge_sha256"] = sha(examples / "Ronin-Dodge.zip")
        (examples / "replay.json").write_text(json.dumps(data, indent=2) + "\n")
        subprocess.run(
            [
                "python3",
                ROOT / "scripts/notices.py",
                "--scope",
                "native",
                "--directory",
                tree / "licenses",
            ],
            check=True,
        )
        if args.evidence:
            shutil.copytree(args.evidence, tree / "validation")
        manifest = write_manifest(tree)
        output = dist / (NAME + ".tar.gz")
        archive(tree, output)
        target = dist / NAME
        previous = Path(stage) / "previous"
        if target.exists():
            os.rename(target, previous)
        try:
            os.rename(tree, target)
        except OSError:
            if previous.exists():
                os.rename(previous, target)
            raise
        print(
            json.dumps(
                {
                    "archive": str(output),
                    "bytes": output.stat().st_size,
                    "sha256": sha(output),
                    "cartridge_sha256": data["cartridge_sha256"],
                    "files": len(manifest),
                }
            )
        )


if __name__ == "__main__":
    main()
