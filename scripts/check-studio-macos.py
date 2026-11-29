#!/usr/bin/env python3
"""Cold-launch the actual Mac app, then exercise its production WKWebView and SDK with a separate WDoc."""

import argparse
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import uuid

ROOT = Path(__file__).resolve().parents[1]


def swift(exe, *sources):
    cache = ROOT / "target/studio/swift-cache"
    cache.mkdir(parents=True, exist_ok=True)
    subprocess.run(
        [
            "xcrun",
            "swiftc",
            "-swift-version",
            "5",
            "-O",
            "-target",
            "arm64-apple-macos26.0",
            "-module-cache-path",
            cache,
            "-framework",
            "AppKit",
            "-framework",
            "WebKit",
            *sources,
            "-o",
            exe,
        ],
        cwd=ROOT,
        check=True,
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--app", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--minutes", type=float, default=0)
    args = parser.parse_args()
    if not 0 <= args.minutes <= 180:
        parser.error("Choose 0–180 minutes for the native window test.")
    app = args.app.resolve()
    out = args.output.resolve()
    out.mkdir(exist_ok=True, parents=True)
    resources = app / "Contents/Resources"
    cli = resources / "SDK/bin/pixelronin"
    with tempfile.TemporaryDirectory(prefix="studio-native-") as tmp:
        tmp = Path(tmp)
        native = tmp / "studio-probe"
        cold = tmp / "studio-launch-check"
        reconnect = tmp / "studio-reconnect-check"
        swift(cold, ROOT / "tests/studio/launch.swift")
        swift(
            reconnect,
            ROOT / "studio/macos/Backend.swift",
            ROOT / "tests/studio/reconnect.swift",
        )
        swift(
            native,
            ROOT / "studio/macos/Backend.swift",
            ROOT / "studio/macos/StudioWindow.swift",
            ROOT / "tests/studio/main.swift",
        )
        project = tmp / "starter"
        subprocess.run([cli, "new", project], check=True, capture_output=True)
        fresh = tmp / ("Cold launch " + uuid.uuid4().hex + ".wdoc")
        shutil.copy2(project / "game.wdoc", fresh)
        check = json.loads(
            subprocess.check_output([cold, app, fresh], text=True, timeout=45)
        )
        check["macho_uuid"] = subprocess.check_output(
            ["xcrun", "dwarfdump", "--uuid", app / "Contents/MacOS/PixelRoninStudio"],
            text=True,
        ).split()[1]
        (out / "launch.json").write_text(json.dumps(check, indent=2) + "\n")
        relocated = tmp / "Applications" / "My PixelRonin Ω.app"
        shutil.copytree(app, relocated)
        cli_document = tmp / ("CLI launch " + uuid.uuid4().hex + ".wdoc")
        shutil.copy2(project / "game.wdoc", cli_document)
        cli_launch = json.loads(
            subprocess.check_output(
                [cold, relocated, cli_document, "--cli"], text=True, timeout=45
            )
        )
        (out / "cli-launch.json").write_text(json.dumps(cli_launch, indent=2) + "\n")
        recovery = json.loads(
            subprocess.check_output([reconnect, resources], text=True, timeout=30)
        )
        (out / "sdk-recovery.json").write_text(json.dumps(recovery, indent=2) + "\n")
        # Keep this WDoc available for inspection and the independent WDoc validator.
        document = out / "Edited in Studio.wdoc"
        if document.exists():
            document = out / ("Edited in Studio " + uuid.uuid4().hex[:8] + ".wdoc")
        shutil.copy2(project / "game.wdoc", document)
        subprocess.run(
            [
                native,
                resources,
                document,
                ROOT / "tests/studio/native.js",
                out,
                str(args.minutes),
            ],
            check=True,
            timeout=args.minutes * 60 + 135,
        )
    print("Packaged app launch and native editor workflow passed.")


if __name__ == "__main__":
    main()
