#!/usr/bin/env python3
"""Rebuild the shipped source tree in another path, using the local locked Cargo cache."""

import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from package import ROOT, copy_sources, sha


def bundle_contents(app):
    return {
        str(p.relative_to(app)): sha(p) for p in sorted(app.rglob("*")) if p.is_file()
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    output = args.output.resolve()
    output.parent.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory(prefix="PixelRonin source rebuild ☕ ") as stage:
        source = Path(stage).resolve()
        copy_sources(source)
        env = {
            **os.environ,
            "CARGO_NET_OFFLINE": "true",
            "CARGO_TARGET_DIR": str(source / "target"),
        }
        subprocess.run(
            ["sh", "scripts/build-kernel.sh"], cwd=source, env=env, check=True
        )
        subprocess.run(
            ["python3", "scripts/cargo-build.py", "cli"],
            cwd=source,
            env=env,
            check=True,
        )
        subprocess.run(
            [sys.executable, "scripts/build-studio.py"], cwd=source, env=env, check=True
        )
        app = Path("target/studio/PixelRonin Studio.app")
        reference_app = ROOT / app
        if not (reference_app / "Contents/MacOS/PixelRoninStudio").is_file():
            raise SystemExit(
                "Build the reference Studio app with python3 scripts/build-studio.py first."
            )
        expected = bundle_contents(reference_app)
        rebuilt = bundle_contents(source / app)
        differences = sorted(
            name
            for name in expected.keys() | rebuilt.keys()
            if expected.get(name) != rebuilt.get(name)
        )
        results = {}
        for artifact in [
            "runtime/pixelronin.wasm",
            "target/release/pixelronin",
            str(app / "Contents/MacOS/PixelRoninStudio"),
            str(app / "Contents/_CodeSignature/CodeResources"),
        ]:
            results[artifact] = {
                "reference": sha(ROOT / artifact),
                "rebuild": sha(source / artifact),
            }
        identical = not differences and all(
            v["reference"] == v["rebuild"] for v in results.values()
        )
        report = {
            "status": "PASS" if identical else "FAIL",
            "artifact_sha256": results,
            "cargo_offline": True,
            "studio_files_compared": len(expected),
            "studio_files_differing": differences,
        }
        output.write_text(json.dumps(report, indent=2) + "\n")
        if not identical:
            raise SystemExit("Rebuilt artifacts differ; see " + str(output))
        print(json.dumps(report))


if __name__ == "__main__":
    main()
