#!/usr/bin/env python3
"""Run an offline-file smoke test in the installed Safari using Apple WebDriver."""

import argparse
import json
from pathlib import Path
import socket
import subprocess
import time
import urllib.error
import urllib.request


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("player", type=Path)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    with socket.socket() as local:
        local.bind(("127.0.0.1", 0))
        port = local.getsockname()[1]
    service = subprocess.Popen(
        ["/usr/bin/safaridriver", "-p", str(port)], stdout=subprocess.DEVNULL
    )
    sid = None

    def call(method, path, data=None):
        body = None if data is None else json.dumps(data).encode()
        request = urllib.request.Request(
            f"http://127.0.0.1:{port}" + path,
            data=body,
            method=method,
            headers={"Content-Type": "application/json"},
        )
        try:
            with urllib.request.urlopen(request, timeout=40) as r:
                return json.load(r)["value"]
        except urllib.error.HTTPError as error:
            raise RuntimeError(error.read().decode()) from error

    try:
        for _ in range(50):
            try:
                call("GET", "/status")
                break
            except urllib.error.URLError:
                time.sleep(0.1)
        session = call(
            "POST",
            "/session",
            {"capabilities": {"alwaysMatch": {"browserName": "Safari"}}},
        )
        sid = "/session/" + session["sessionId"]
        call("POST", sid + "/url", {"url": args.player.resolve().as_uri()})

        def execute(script, vals=None):
            return call(
                "POST", sid + "/execute/sync", {"script": script, "args": vals or []}
            )

        for _ in range(100):
            if execute("return document.querySelector('#play')?.disabled === false"):
                break
            time.sleep(0.1)
        assert (
            execute("return document.querySelector('#title').textContent")
            == "Ronin Dodge"
        )
        assert (
            execute("return document.querySelector('#status').textContent")
            == "Prêt à jouer"
        )
        verify = """
          const done = arguments[arguments.length - 1];
          const bytes = id => Uint8Array.from(atob(document.getElementById(id).textContent.trim()), c => c.charCodeAt(0));
          (async () => {
            const mod = await WebAssembly.compile(bytes('kernel'));
            const e = (await WebAssembly.instantiate(mod, {})).exports;
            const rom = bytes('cartridge');
            const romAddress=e.pr_reserve(rom.length);
            new Uint8Array(e.memory.buffer).set(rom,romAddress);
            if (e.pr_load()) throw Error('ROM rejected');
            for(let i=0;i<120;i++) if(e.pr_step(0)) throw Error('step');
            const rgba = new Uint8Array(e.memory.buffer,e.pr_pixels(),320*224*4);
            const sha = Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256',rgba)),b=>b.toString(16).padStart(2,'0')).join('');
            done({rgba_sha256:sha, imports: WebAssembly.Module.imports(mod).length, frame:e.pr_stat(0)});
          })().catch(err => done({error:String(err)}));
        """
        result = call("POST", sid + "/execute/async", {"script": verify, "args": []})
        assert (
            result.get("rgba_sha256")
            == "0fbc12eea9ab6320a78f86058dbbb33d57febb23b984922e015c5e96c5ba6fbe"
        ), result
        play_elem = call(
            "POST", sid + "/element", {"using": "css selector", "value": "#play"}
        )
        play_id = next(iter(play_elem.values()))
        call("POST", sid + "/element/" + play_id + "/click", {})
        time.sleep(0.25)
        assert (
            execute("return document.querySelector('#status').textContent") == "En jeu"
        )
        call("POST", sid + "/element/" + play_id + "/click", {})
        assert (
            execute("return document.querySelector('#status').textContent")
            == "En pause"
        )
        result["browser"] = session["capabilities"]["browserVersion"]
        result["status"] = "PASS"
        if args.output:
            args.output.write_text(json.dumps(result, indent=2) + "\n")
        print(json.dumps(result))
    finally:
        if sid:
            call("DELETE", sid)
        service.terminate()
        service.wait(timeout=10)


if __name__ == "__main__":
    main()
