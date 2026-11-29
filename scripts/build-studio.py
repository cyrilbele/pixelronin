#!/usr/bin/env python3
"""Assemble the standalone Apple Silicon Studio app from the local SDK."""

import argparse
import json
import os
from pathlib import Path
import platform
import plistlib
import shutil
import struct
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
NAME = "PixelRonin Studio.app"


def version(cli):
    return subprocess.check_output([cli, "--version"], text=True).split()[-1]


def assemble(out, binary, tools, notices=None):
    if (platform.system(), platform.machine()) != ("Darwin", "arm64"):
        raise ValueError("Studio requires an Apple Silicon Mac.")
    if (
        subprocess.check_output(["/usr/bin/lipo", "-archs", binary], text=True).strip()
        != "arm64"
    ):
        raise ValueError("The SDK executable must be arm64.")
    out.parent.mkdir(parents=True, exist_ok=True)
    cache = ROOT / "target/studio/swift-cache"
    cache.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix=".studio-", dir=out.parent) as staging:
        staging = Path(staging)
        bundle = staging / NAME
        contents = bundle / "Contents"
        macos, resources = contents / "MacOS", contents / "Resources"
        editor, sdk = resources / "Editor", resources / "SDK"
        macos.mkdir(parents=True)
        editor.mkdir(parents=True)
        (sdk / "bin").mkdir(parents=True)
        for name in ["index.html", "theme.css", "composer.css"]:
            shutil.copyfile(ROOT / "studio/editor" / name, editor / name)
        (editor / "src").mkdir()
        shutil.copyfile(ROOT / "studio/gamepad.js", editor / "src/gamepad.js")
        for file in sorted((ROOT / "studio/editor/src").glob("*.js")):
            if file.name != "dependencies.js":
                shutil.copyfile(file, editor / "src" / file.name)
        shutil.copytree(ROOT / "studio/editor/vendor", editor / "vendor")
        shutil.copyfile(ROOT / "branding/icon.png", editor / "icon.png")
        shutil.copyfile(ROOT / "tests/golden/title-120.png", editor / "ronin-dodge.png")
        icon = (editor / "icon.png").read_bytes()
        (resources / "Studio.icns").write_bytes(
            b"icns"
            + struct.pack(">I", len(icon) + 16)
            + b"ic09"
            + struct.pack(">I", len(icon) + 8)
            + icon
        )
        shutil.copy2(binary, sdk / "bin/pixelronin")
        shutil.copytree(tools, sdk / "toolchain")
        if notices:
            shutil.copy2(notices, resources / "licenses.zip")
        else:
            subprocess.run(
                [
                    "python3",
                    ROOT / "scripts/notices.py",
                    "--scope",
                    "native",
                    "--zip",
                    resources / "licenses.zip",
                ],
                check=True,
            )
        release = version(binary)
        info = {
            "CFBundleIdentifier": "org.pixelronin.studio",
            "CFBundleName": "PixelRonin Studio",
            "CFBundleDisplayName": "PixelRonin Studio",
            "CFBundleExecutable": "PixelRoninStudio",
            "CFBundleIconFile": "Studio.icns",
            "CFBundlePackageType": "APPL",
            "CFBundleInfoDictionaryVersion": "6.0",
            "CFBundleDevelopmentRegion": "en",
            "CFBundleShortVersionString": release,
            "CFBundleVersion": release,
            "LSMinimumSystemVersion": "26.0",
            "LSApplicationCategoryType": "public.app-category.developer-tools",
            "NSHighResolutionCapable": True,
            "CFBundleDocumentTypes": [
                {
                    "CFBundleTypeName": "WDoc project",
                    "CFBundleTypeRole": "Editor",
                    "LSHandlerRank": "Alternate",
                    "LSItemContentTypes": ["org.pixelronin.wdoc"],
                }
            ],
            "UTImportedTypeDeclarations": [
                {
                    "UTTypeIdentifier": "org.pixelronin.wdoc",
                    "UTTypeDescription": "WDoc project",
                    "UTTypeConformsTo": ["public.zip-archive"],
                    "UTTypeTagSpecification": {"public.filename-extension": ["wdoc"]},
                }
            ],
        }
        (contents / "Info.plist").write_bytes(plistlib.dumps(info))
        subprocess.run(
            [
                "/usr/bin/xcrun",
                "swiftc",
                "-swift-version",
                "5",
                "-O",
                "-target",
                "arm64-apple-macos26.0",
                "-module-cache-path",
                cache,
                "-module-name",
                "PixelRoninStudio",
                "-file-prefix-map",
                f"{ROOT}=/pixelronin",
                "-framework",
                "AppKit",
                "-framework",
                "WebKit",
                *sorted((ROOT / "studio/macos").glob("*.swift")),
                "-o",
                macos / "PixelRoninStudio",
            ],
            cwd=ROOT,
            check=True,
        )
        load_commands = subprocess.check_output(
            ["/usr/bin/otool", "-l", macos / "PixelRoninStudio"], text=True
        )
        if "cmd LC_UUID" not in load_commands:
            raise ValueError(
                "The Studio executable needs LC_UUID for the macOS loader."
            )
        subprocess.run(
            ["/usr/bin/codesign", "--force", "--sign", "-", "--timestamp=none", bundle],
            check=True,
            capture_output=True,
        )
        subprocess.run(
            ["/usr/bin/codesign", "--verify", "--deep", "--strict", bundle], check=True
        )
        previous = staging / "previous"
        if out.exists():
            os.rename(out, previous)
        try:
            os.rename(bundle, out)
        except OSError:
            if previous.exists():
                os.rename(previous, out)
            raise
    return out


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cli", type=Path, default=ROOT / "target/release/pixelronin")
    parser.add_argument("--out", type=Path, default=ROOT / "target/studio" / NAME)
    args = parser.parse_args()
    cli = args.cli.resolve()
    tools = json.loads(subprocess.check_output([cli, "--json", "doctor"], text=True))[
        "data"
    ]["toolchain"]
    print(assemble(args.out.absolute(), cli, Path(tools)))


if __name__ == "__main__":
    main()
