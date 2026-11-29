#!/usr/bin/env python3
"""Run a deterministic long replay through SDL or the accelerated hardware diagnostic."""

import argparse
import datetime
import hashlib
import json
import os
import subprocess
import time
from pathlib import Path


def utc():
    return datetime.datetime.now(datetime.timezone.utc).isoformat()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cli", type=Path, required=True)
    parser.add_argument("--cart", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--frames", type=int, default=552000)
    parser.add_argument("--mode", choices=["play", "check"], default="play")
    parser.add_argument(
        "--project", type=Path, help="Read debug symbols from this build when checking."
    )
    args = parser.parse_args()
    if args.frames < 1:
        parser.error("--frames must be positive")
    if args.project and args.mode != "check":
        parser.error("--project is used with --mode check")
    binary = args.cli.resolve()
    # A copied reader can play a cartridge with no compiler next to it. Doctor also checks the compiler.
    doctor = subprocess.run([binary, "--json", "doctor"], capture_output=True)
    kernel = (
        json.loads(doctor.stdout)["data"]["kernel_sha256"]
        if doctor.returncode == 0
        else None
    )
    dest = args.output.resolve()
    dest.mkdir(parents=True, exist_ok=True)
    cart = args.cart.resolve()
    sha = hashlib.sha256(cart.read_bytes()).hexdigest()
    events = []
    for first in range(20, args.frames, 480):
        for dt, buttons in [
            (0, 16),
            (1, 0),
            (35, 4),
            (70, 0),
            (110, 8),
            (144, 0),
            (225, 16),
            (226, 0),
            (245, 1),
            (270, 0),
            (308, 2),
            (335, 0),
        ]:
            if first + dt <= args.frames:
                events.append({"frame": first + dt, "buttons": buttons})
    record = dest / "inputs.json"
    record.write_text(
        json.dumps(
            {"schema": 1, "cartridge_sha256": sha, "events": events},
            separators=(",", ":"),
        )
    )
    metadata = {
        "start_utc": utc(),
        "frames": args.frames,
        "mode": args.mode,
        "cartridge_sha256": sha,
        "cli_sha256": hashlib.sha256(binary.read_bytes()).hexdigest(),
        "kernel_sha256": kernel,
        "replay_sha256": hashlib.sha256(record.read_bytes()).hexdigest(),
        "events": len(events),
    }
    start = time.monotonic()
    (dest / "run.json").write_text(json.dumps(metadata, indent=2))
    env = {**os.environ, "SDL_VIDEODRIVER": "dummy", "SDL_AUDIODRIVER": "dummy"}
    source = ["--cart", cart]
    if args.project:
        inspection = json.loads(
            subprocess.check_output(
                [binary, "--json", "--project", args.project, "inspect"]
            )
        )
        if inspection["data"]["package_sha256"] != sha:
            raise ValueError("Project and cartridge differ")
        source = ["--project", args.project]
    command = [
        binary,
        "--json",
        args.mode,
        *source,
        "--frames",
        str(args.frames),
        "--replay",
        record,
    ]
    if args.mode == "check":
        command.append("--hardware")
    run = subprocess.run(command, env=env, capture_output=True, text=True)
    (dest / "stderr.log").write_text(run.stderr)
    metadata.update(
        end_utc=utc(),
        elapsed_seconds=time.monotonic() - start,
        exit_code=run.returncode,
        result=json.loads(run.stdout) if run.stdout else {},
    )
    (dest / "run.json").write_text(json.dumps(metadata, indent=2) + "\n")
    if run.returncode:
        raise RuntimeError(run.stderr or run.stdout)
    data = metadata["result"]["data"]
    if args.mode == "play":
        session = data["session"]
        assert (
            session["emulated_frames"] == args.frames
            and session["stats"]["watchdog_resets"] == 0
        )
        assert session["audio_peak_i16"] > 0 and session["peak_columns"] <= 96
    else:
        diag = data["diagnostics"]
        assert (
            data["status"] == "PASS"
            and data["cartridge_sha256"] == sha
            and not data["findings"]
        )
        assert diag["last_frame"]["frame"] == args.frames and diag["audio_peak_i16"] > 0
    print(json.dumps(metadata))


if __name__ == "__main__":
    main()
