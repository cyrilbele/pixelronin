#!/usr/bin/env python3
"""Assemble the source companion to the binary developer tools from pinned archives."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tarfile
import tempfile

ROOT = Path(__file__).resolve().parents[1]


def sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def pinned_source(cache, row):
    path = cache / row["file"]
    if path.is_file() and sha(path) == row["sha256"]:
        return path
    with tempfile.TemporaryDirectory(dir=cache) as stage:
        download = Path(stage) / "source"
        subprocess.run(
            ["curl", "-fLsS", "--retry", "2", "-o", download, row["url"]], check=True
        )
        if sha(download) != row["sha256"]:
            raise SystemExit("Source archive checksum mismatch: " + path.name)
        os.replace(download, path)
    return path


def portable_metadata(info):
    info.mtime = 315532800
    info.uid = info.gid = 0
    info.uname = info.gname = ""
    info.mode = 0o755 if info.isdir() or info.mode & 0o111 else 0o644
    return info


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cache", type=Path, default=ROOT / ".work/sources")
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    args.cache.mkdir(parents=True, exist_ok=True)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    sources = json.loads((ROOT / "third_party/toolchain/sources.json").read_text())
    with tempfile.TemporaryDirectory(dir=args.out.parent) as stage:
        archive = Path(stage) / "sources.tar"
        with tarfile.open(archive, mode="w") as bundle:
            for row in sources:
                path = pinned_source(args.cache, row)
                bundle.add(
                    path,
                    arcname="PixelRonin-toolchain-sources/archives/" + path.name,
                    filter=portable_metadata,
                )
            for item in [
                "third_party/toolchain",
                "third_party/ngdevkit",
                "scripts/relocate-toolchain.py",
                "scripts/bootstrap-macos.py",
                "scripts/toolchain-sources.py",
                "scripts/check-toolchain-sources.py",
                "THIRD_PARTY_NOTICES.md",
            ]:
                bundle.add(
                    ROOT / item,
                    arcname="PixelRonin-toolchain-sources/" + item,
                    filter=portable_metadata,
                )
        os.replace(archive, args.out)
    print(args.out)


if __name__ == "__main__":
    main()
