#!/usr/bin/env python3
"""Run isolated product tests on Apple Silicon and enforce executable-line coverage."""

import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]


def main():
    # The source checkout supplies these collectors alongside the test fixtures.
    sys.path.insert(0, str(ROOT / "tests/coverage"))
    import native
    import relink
    import report
    import rust
    import z80

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, default=ROOT / ".work/unit-coverage")
    parser.add_argument("--minimum", type=int, default=80, metavar="PERCENT")
    args = parser.parse_args()
    if not 0 <= args.minimum <= 100:
        parser.error("--minimum must be between 0 and 100")
    subprocess.run(
        [sys.executable, ROOT / "tests/coverage/test_report.py"], check=True, cwd=ROOT
    )
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix=".run-", dir=output) as scratch:
        run = Path(scratch)
        print("Collecting Rust unit coverage", flush=True)
        rust.collect(run / "rust")
        print("Testing isolated Studio panels and the browser transport", flush=True)
        subprocess.run(
            ["node", "tests/browser/unit.mjs", run / "studio.json"],
            check=True,
            cwd=ROOT,
        )
        print(
            "Testing native Mac controllers, C cartridge code and bundled games",
            flush=True,
        )
        native.collect(run / "native")
        print("Testing sound driver instructions and the relink helper", flush=True)
        z80.collect(run / "z80")
        relink.collect(run / "relink")
        result, lcov = report.collect_reports(run, args.minimum)
        for name, body in [
            ("lcov.info", lcov),
            ("report.json", json.dumps(result, indent=2) + "\n"),
        ]:
            candidate = run / name
            candidate.write_text(body)
            os.replace(candidate, output / name)
    for name, row in [*result["groups"].items(), ("Total", result["total"])]:
        print(
            f"{name:40} {row['covered']:5} / {row['executable']:<5} {row['percent']:6.2f}%"
        )
    print(
        f"{'PASS' if result['passed'] else 'FAIL'} {args.minimum}% minimum · {output / 'report.json'}"
    )
    return 0 if result["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
