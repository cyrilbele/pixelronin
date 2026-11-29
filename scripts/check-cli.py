#!/usr/bin/env python3
"""Exercise public CLI commands, WDoc revisions, cache recovery and hardware findings."""

import argparse
import concurrent.futures
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parents[1]


def run(binary, cwd, *args, code=0, env=None):
    proc = subprocess.run(
        [binary, "--json", *args],
        cwd=cwd,
        env=env,
        capture_output=True,
        text=True,
        timeout=90,
    )
    reply = json.loads(proc.stdout)
    assert (
        proc.returncode == code and reply["schema"] == 1 and reply["ok"] == (code == 0)
    ), (args, proc.returncode, reply, proc.stderr)
    return reply.get("data", reply)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--cli", type=Path, default=ROOT / "target/release/pixelronin")
    p.add_argument("--output", type=Path, required=True)
    args = p.parse_args()
    cli = args.cli.resolve()
    out = args.output.resolve()
    out.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory(dir=out, prefix="Build tests ☕ ") as directory:
        folder = Path(directory)
        first = folder / "demo"
        alias = folder / "Copy to compile"
        language_env = {**os.environ, "LC_ALL": "fr_FR.UTF-8"}
        help_text = subprocess.check_output(
            [cli, "--help"], cwd=folder, env=language_env, text=True
        )
        assert (
            "Search the offline manual with pixelronin docs search <words>" in help_text
        )
        no_match = subprocess.check_output(
            [cli, "docs", "search", "absentxyzzy"],
            cwd=folder,
            env=language_env,
            text=True,
        )
        assert no_match.strip() == "No results for “absentxyzzy”."
        result = {"cli_locale_tested": language_env["LC_ALL"], "output_language": "en"}
        run(cli, folder, "new", "demo", "--template", "ronin-dodge")
        run(cli, folder, "new", "demo", code=1)
        run(cli, folder, "--unknown", code=2)
        assert run(cli, folder, "docs", "search", "ReViSion", "archive")["results"]
        run(cli, folder, "docs", "show", "unknown", code=1)
        doc = run(cli, folder, "docs", "show", "quickstart")
        assert doc["markdown"].startswith("# Create and play your first game")
        with zipfile.ZipFile(first / "game.wdoc") as archive:
            assert b'lang="en"' in archive.read("index.html")
            assert b"# Ronin Dodge\n\nCross the mountain pass" in archive.read(
                "wdoc-attachment/project/README.md"
            )
        docs_dir = folder / "Offline manual"
        assert run(cli, folder, "docs", "export", docs_dir)["count"] == len(
            list((ROOT / "docs/guide").glob("*.md"))
        )
        index = (docs_dir / "README.md").read_text()
        for page in (ROOT / "docs/guide").glob("*.md"):
            assert (
                docs_dir / page.name
            ).read_bytes() == page.read_bytes() and f"]({page.name})" in index, page
        run(cli, folder, "docs", "export", docs_dir, code=1)
        run(cli, folder, "open", first / "game.wdoc", alias)
        old = run(cli, first, "history")["revisions"][0]["id"]
        assert not run(cli, first, "save")["changed"]
        b = run(cli, first, "build")
        assert not b["cache_hit"]
        initial_sha = run(cli, first, "inspect")["package_sha256"]
        result["rom_sha256"] = initial_sha
        assert run(cli, first, "build")["cache_hit"]
        with concurrent.futures.ThreadPoolExecutor(2) as pool:
            both = list(pool.map(lambda _: run(cli, alias, "build"), range(2)))
        assert sorted(x["cache_hit"] for x in both) == [False, True]
        for name in [
            "game.zip",
            "game.elf",
            "game.map",
            "game.sym",
            "symbols.json",
            "report.json",
            "relink.zip",
            "artifacts.json",
        ]:
            assert (first / b["directory"] / name).read_bytes() == (
                alias / both[0]["directory"] / name
            ).read_bytes(), name
        broken = first / b["directory"] / "game.sym"
        broken.write_text("interrupted cache write")
        run(cli, first, "inspect", code=1)
        assert not run(cli, first, "build")["cache_hit"]
        assert run(cli, first, "inspect")["package_sha256"] == initial_sha
        src = first / "src/main.c"
        original = src.read_text()
        src.write_text(original.replace("game_x = 227", "game_x = 187"))
        assert run(cli, first, "save")["changed"]
        (out / "revised.wdoc").write_bytes((first / "game.wdoc").read_bytes())
        run(cli, first, "build")
        png = folder / "new.png"
        assert (
            run(cli, first, "render", "--frame", "120", "--out", png)["ram"]["game_x"]
            == 187
        )
        src.write_text("this is not C")
        run(cli, first, "build", code=1)
        assert (
            run(cli, first, "render", "--frame", "120", "--out", png)["ram"]["game_x"]
            == 187
        )
        restored = folder / "restored"
        run(cli, first, "restore", old, restored)
        assert (restored / "src/main.c").read_text() == original
        (out / "restored.wdoc").write_bytes((restored / "game.wdoc").read_bytes())
        # A document made without a manifest is a format-defined input to migration.
        with (
            zipfile.ZipFile(alias / "game.wdoc") as source,
            zipfile.ZipFile(folder / "legacy.wdoc", "w") as partial,
        ):
            for name in source.namelist():
                if name != "manifest.json":
                    partial.writestr("legacy/" + name, source.read(name))
        migrated = folder / "legacy"
        run(cli, folder, "open", folder / "legacy.wdoc", migrated)
        assert run(cli, migrated, "save")["changed"]
        (out / "migrated.wdoc").write_bytes((migrated / "game.wdoc").read_bytes())
        run(cli, restored, "build")
        assert run(cli, restored, "inspect")["package_sha256"] == initial_sha
        raw = folder / "chips.zip"
        run(cli, restored, "export", "--target", "mvs-linear-v1", "--out", raw)
        assert hashlib.sha256(raw.read_bytes()).hexdigest() == initial_sha
        run(
            cli,
            folder,
            "export",
            "--cart",
            raw,
            "--target",
            "wrong",
            "--out",
            folder / "wrong",
            code=1,
        )
        assert not (folder / "wrong").exists()
        record = ROOT / "tests/fixtures/dodge-replay.json"
        golden = json.loads((ROOT / "tests/golden/frames.json").read_text())
        for mode, frames in golden.items():
            for f, sha in frames.items():
                opt = ["--replay", record] if mode == "replay" else []
                assert (
                    run(
                        cli,
                        folder,
                        "render",
                        "--cart",
                        raw,
                        "--frame",
                        f,
                        "--out",
                        png,
                        *opt,
                    )["rgba_sha256"]
                    == sha
                )
        report = run(
            cli, restored, "check", "--hardware", "--frames", "430", "--replay", record
        )
        d = report["diagnostics"]
        assert report["status"] == "PASS" and report["physical_mvs"] == "NOT TESTED"
        assert (
            d["audio_peak_i16"] > 0
            and d["max_sprite_columns_per_line"] == 23
            and d["max_enabled_sprite_columns"] == 27
            and d["ram"]["game_best"] == 50
        )
        inputs = folder / "native-replay.json"
        env = {**os.environ, "SDL_VIDEODRIVER": "dummy", "SDL_AUDIODRIVER": "dummy"}
        run(
            cli,
            folder,
            "play",
            "--cart",
            raw,
            "--frames",
            "20",
            "--record",
            inputs,
            env=env,
        )
        assert json.loads(inputs.read_text())["cartridge_sha256"] == initial_sha
        assert (
            run(
                cli,
                folder,
                "play",
                "--cart",
                raw,
                "--frames",
                "20",
                "--replay",
                inputs,
                env=env,
            )["session"]["emulated_frames"]
            == 20
        )
        overload = """#include "pixelronin.h"
int main(void) {
    pr_init();
    for (uint16_t i=1; i<=99; ++i) pr_sprite(i,16,80,280,1,0);
    for (;;) pr_vblank();
}"""
        src.write_text(overload)
        run(cli, first, "build")
        limit = run(cli, first, "check", "--hardware", "--frames", "20")
        assert (
            limit["status"] == "WARNING"
            and limit["findings"][0]["columns"] == 99
            and limit["findings"][0]["y"] == 80
        ), limit
        src.write_text(
            'int main(void) { __asm__ volatile ("move.w #0x2700,%sr"); for (;;) {} }'
        )
        run(cli, first, "build")
        watchdog = run(cli, first, "check", "--hardware", "--frames", "50", code=3)
        assert (
            watchdog["status"] == "FAIL"
            and watchdog["findings"][0]["kind"] == "watchdog_reset"
        )
        src.write_text(
            '#include "pixelronin.h"\nint main(void) { pr_init(); *(volatile uint16_t *)0x2ffff0=0; for (;;) pr_vblank(); }'
        )
        run(cli, first, "build")
        bank = run(cli, first, "check", "--hardware", "--frames", "20", code=3)[
            "findings"
        ]
        assert (
            len(bank) == 1
            and bank[0]["kind"] == "unsupported_bank_select"
            and bank[0]["count"] == 1
        )
        assert (
            bank[0]["address"] == 0x2FFFF0
            and 0 < bank[0]["pc"] < 0x100000
            and 0 < bank[0]["first_frame"] < 20
        )
        result.update(
            status="PASS",
            diagnostics=d,
            overflow=limit["findings"],
            watchdog=watchdog["findings"],
            unsupported_bank=bank,
            compared_artifacts=8,
            golden_frames=sum(map(len, golden.values())),
        )
        (out / "cli.json").write_text(json.dumps(result, indent=2) + "\n")
        print(json.dumps(result))


if __name__ == "__main__":
    main()
