#!/usr/bin/env python3
"""Install the release-engineering cross tools in the checkout. End users use the extracted kit."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
RELEASES = "https://github.com/dciabrin/homebrew-ngdevkit/releases/download/"
COMPILER = (
    "ngdevkit-toolchain",
    "0.1+202611221216-1",
    "toolchain.tgz",
    "735225d2254118325ea6fe767981530aafe799b0d4ed843188e6794a38f20799",
)
RUNTIME = (
    "ngdevkit",
    "0.5+202611251130-1",
    "ngdevkit.tgz",
    "736377272c41e7f791654c673245e5b72d45dcc98c0d7103479094dd43114d54",
)
WASI = "wasi-sdk-25.0-arm64-macos"
WASI_URL = (
    "https://github.com/WebAssembly/wasi-sdk/releases/download/wasi-sdk-25/"
    + WASI
    + ".tar.gz"
)


def digest(path):
    with path.open("rb") as f:
        h = hashlib.sha256()
        for chunk in iter(lambda: f.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def download(path, url, expected):
    if path.is_file() and digest(path) == expected:
        return
    path.parent.mkdir(exist_ok=True, parents=True)
    with tempfile.NamedTemporaryFile(dir=path.parent) as tmp:
        subprocess.run(
            [
                "curl",
                "--fail",
                "--location",
                "--silent",
                "--show-error",
                "--retry",
                "2",
                "--output",
                tmp.name,
                url,
            ],
            check=True,
        )
        if digest(Path(tmp.name)) != expected:
            raise SystemExit("Unexpected SHA-256 for " + url)
        shutil.copyfile(tmp.name, path)


def unpack_verified(archive, folder, destination):
    # Archives are pinned before extraction. Publish the complete tree from the same volume.
    path = destination / folder
    with tempfile.TemporaryDirectory(dir=destination) as stage:
        subprocess.run(["tar", "-xzf", archive, "-C", stage], check=True)
        root = Path(stage) / folder
        if not root.is_dir():
            raise ValueError("Missing archive root " + str(folder))
        if path.exists():
            return path
        path.parent.mkdir(exist_ok=True, parents=True)
        os.rename(root, path)
    return path


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--directory", type=Path, default=ROOT / ".tools")
    args = parser.parse_args()
    if (platform.system(), platform.machine()) != ("Darwin", "arm64"):
        raise SystemExit("The prebuilt development tools target macOS arm64.")
    dest = args.directory.resolve()
    dest.mkdir(exist_ok=True, parents=True)
    roots = []
    for name, version, file, sha in [COMPILER, RUNTIME]:
        tag = (name + "-" + version).replace("+", "%2B")
        url = RELEASES + tag + "/" + tag + ".arm64_tahoe.bottle.tar.gz"
        archive = dest / file
        download(archive, url, sha)
        roots.append(unpack_verified(archive, Path(name) / version, dest))
    dl = dest / "wasi-sdk.tgz"
    download(
        dl, WASI_URL, "e1e529ea226b1db0b430327809deae9246b580fa3cae32d31c82dfe770233587"
    )
    unpack_verified(dl, Path(WASI), dest)
    # Relocation happens in a fresh tree. A release with a different library set gets a new cache key.
    with tempfile.TemporaryDirectory(dir=dest) as stage:
        tools = Path(stage) / "toolchain"
        host_archive = ROOT / "third_party/toolchain/host-libs-macos-arm64.tar.gz"
        pins = json.loads((ROOT / "third_party/toolchain/host-libs.json").read_text())
        if digest(host_archive) != pins["archive_sha256"]:
            raise SystemExit(
                "Pinned compiler libraries do not pass the archive checksum"
            )
        subprocess.run(["tar", "-xzf", host_archive, "-C", stage], check=True)
        host_libraries = Path(stage) / "dylibs"
        observed = {f.name: digest(f) for f in host_libraries.iterdir()}
        if observed != pins["members"]:
            raise SystemExit("Unexpected compiler library set")
        subprocess.run(
            [
                "python3",
                ROOT / "scripts/relocate-toolchain.py",
                *roots,
                tools,
                "--host-libraries",
                host_libraries,
            ],
            check=True,
        )
        current = dest / "embedded"
        previous = Path(stage) / "previous"
        if current.exists():
            os.rename(current, previous)
        try:
            os.rename(tools, current)
        except OSError:
            if previous.exists():
                os.rename(previous, current)
            raise
    print("WASI_SDK_PATH=" + str(dest / WASI))
    print("PIXELRONIN_TOOLCHAIN=" + str(dest / "embedded"))


if __name__ == "__main__":
    main()
