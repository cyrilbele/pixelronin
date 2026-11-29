#!/usr/bin/env python3
"""Serve an unchanged player to real Safari and collect its in-page regression result."""

import argparse
import http.server
import json
from pathlib import Path
import secrets
import subprocess
import time

ROOT = Path(__file__).resolve().parents[1]


def main():
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("player", type=Path)
    args.add_argument("--output", type=Path, required=True)
    options = args.parse_args()
    token = "/" + secrets.token_urlsafe(24) + "/"
    player = options.player.read_bytes()
    template = (ROOT / "tests/browser/safari-selftest.html").read_text()
    expected = (ROOT / "tests/golden/frames.json").read_text()
    events = json.loads((ROOT / "tests/fixtures/dodge-replay.json").read_text())[
        "events"
    ]
    harness = (
        template.replace("{{EXPECTED}}", expected)
        .replace("{{REPLAY}}", json.dumps(events))
        .encode()
    )
    report = {}

    class Handler(http.server.BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def do_GET(self):
            data = {token: harness, token + "player.html": player}.get(self.path)
            if data is None:
                self.send_error(404)
                return
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.send_header("Cache-Control", "no-store")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

        def do_POST(self):
            size = int(self.headers.get("Content-Length", "0"))
            if self.path != token + "result" or not 0 < size <= 16384:
                self.send_error(400)
                return
            report.update(json.loads(self.rfile.read(size)))
            self.send_response(204)
            self.end_headers()

    with http.server.HTTPServer(("127.0.0.1", 0), Handler) as server:
        server.timeout = 0.5
        url = f"http://127.0.0.1:{server.server_port}" + token
        subprocess.run(["open", "-a", "Safari", url], check=True)
        deadline = time.monotonic() + 45
        while not report and time.monotonic() < deadline:
            server.handle_request()
    if not report:
        raise SystemExit("Safari did not return a local test result within 45 seconds.")
    options.output.write_text(json.dumps(report, indent=2) + "\n")
    assert (
        report["status"] == "PASS"
        and "Version/" in report["user_agent"]
        and "Safari/" in report["user_agent"]
    ), report
    print(json.dumps(report))


if __name__ == "__main__":
    main()
