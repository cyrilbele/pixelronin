#!/usr/bin/env python3
"""Rebuild the shipped source tree in another path, using the local locked Cargo cache."""

import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile
from package import ROOT, copy_sources, sha


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    output = args.output.resolve()
    output.parent.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory(prefix="PixelRonin sources déplacées ") as stage:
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
        results = {}
        for artifact in ["runtime/pixelronin.wasm", "target/release/pixelronin"]:
            results[artifact] = {
                "reference": sha(ROOT / artifact),
                "rebuild": sha(source / artifact),
            }
        identical = all(v["reference"] == v["rebuild"] for v in results.values())
        report = {
            "status": "PASS" if identical else "FAIL",
            "artifact_sha256": results,
            "cargo_offline": True,
        }
        output.write_text(json.dumps(report, indent=2) + "\n")
        if not identical:
            raise SystemExit("Rebuilt artifacts differ; see " + str(output))
        print(json.dumps(report))


if __name__ == "__main__":
    main()
