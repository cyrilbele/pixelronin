#!/usr/bin/env python3
"""Package a standalone x86_64 macOS reader and test the extracted archive."""

import argparse
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import tarfile
import tempfile

from package import ROOT, archive, sha, write_manifest

NAME = "PixelRonin-lecteur-macOS-x86_64"


def package(args):
    args.out.mkdir(parents=True, exist_ok=True)
    kit = args.kit.resolve()
    with tempfile.TemporaryDirectory(dir=args.out) as stage:
        tree = Path(stage) / NAME
        (tree / "bin").mkdir(parents=True)
        reader = tree / "bin/pixelronin"
        shutil.copy2(args.cli, reader)
        subprocess.run(
            [
                "/usr/bin/codesign",
                "--sign",
                "-",
                "--force",
                "--timestamp=none",
                "--identifier",
                "org.pixelronin.reader",
                reader,
            ],
            check=True,
        )
        shutil.copy2(ROOT / "docs/guide/lecteur-intel.md", tree / "README.md")
        (tree / "examples").mkdir()
        for sample in [
            "Ronin-Dodge.zip",
            "Ronin-Dodge.wdoc",
            "Ronin-Dodge.html",
            "replay.json",
            "relink.zip",
        ]:
            shutil.copy2(kit / "examples" / sample, tree / "examples" / sample)
        subprocess.run(
            [kit / "bin/pixelronin", "docs", "export", tree / "manuel"], check=True
        )
        subprocess.run(
            [
                "python3",
                ROOT / "scripts/notices.py",
                "--scope",
                "reader",
                "--platform",
                "x86_64-apple-darwin",
                "--directory",
                tree / "licences",
            ],
            check=True,
        )
        write_manifest(tree)
        output = args.out / (NAME + ".tar.gz")
        archive(tree, output)
        print(
            json.dumps(
                {
                    "archive": str(output),
                    "sha256": sha(output),
                    "cli_sha256": sha(reader),
                }
            )
        )


def check(args):
    env = {
        k: v for k, v in os.environ.items() if k in ("HOME", "TMPDIR", "LANG", "USER")
    }
    env.update(PATH="/usr/bin:/bin", SDL_VIDEODRIVER="dummy", SDL_AUDIODRIVER="dummy")
    with tempfile.TemporaryDirectory(prefix="PixelRonin vérification Intel ") as stage:
        dest = Path(stage)
        with tarfile.open(args.archive, "r:gz") as tar:
            tar.extractall(dest, filter="data")
        tree = dest / NAME
        for row in (tree / "SHA256SUMS").read_text().splitlines():
            digest, name = row.split("  ", 1)
            assert sha(tree / name) == digest, name
        reader = tree / "bin/pixelronin"
        subprocess.run(
            ["/usr/bin/codesign", "--verify", "--strict", reader], check=True, env=env
        )
        assert (
            subprocess.check_output(
                ["/usr/bin/lipo", "-archs", reader], text=True
            ).strip()
            == "x86_64"
        )
        for line in subprocess.check_output(
            ["/usr/bin/otool", "-L", reader], text=True
        ).splitlines()[1:]:
            assert line.strip().startswith(("/System/", "/usr/lib/")), line

        def run(*argv):
            result = subprocess.check_output(
                ["/usr/bin/arch", "-x86_64", reader, "--json", *argv],
                cwd=dest,
                env=env,
                timeout=60,
            )
            return json.loads(result)["data"]

        samples = tree / "examples"
        cart = samples / "Ronin-Dodge.zip"
        replay = samples / "replay.json"
        assert (
            run("docs", "search", "palette", "transparence")["results"][0]["id"]
            == "graphismes"
        )
        assert run("inspect", "--cart", cart)["package_sha256"] == sha(cart)
        shot = run(
            "render",
            "--cart",
            cart,
            "--replay",
            replay,
            "--frame",
            "90",
            "--out",
            dest / "jeu.png",
        )
        golden = json.loads((ROOT / "tests/golden/frames.json").read_text())
        assert shot["rgba_sha256"] == golden["replay"]["90"]
        report = run(
            "check", "--hardware", "--cart", cart, "--replay", replay, "--frames", "430"
        )
        assert (
            report["status"] == "PASS"
            and report["diagnostics"]["rgba_sha256"] == golden["replay"]["430"]
        )
        session = run("play", "--cart", cart, "--replay", replay, "--frames", "150")[
            "session"
        ]
        assert session["emulated_frames"] == 150 and session["audio_peak_i16"] == 10921
        run("web", "--cart", cart, "--out", dest / "lecture.html")
        assert sha(dest / "lecture.html") == sha(samples / "Ronin-Dodge.html")
        run("export", "--target", "neosd", "--cart", cart, "--out", dest / "export.neo")
        assert (
            sha(dest / "export.neo")
            == json.loads((ROOT / "docs/validation/mame.json").read_text())[
                "neosd_sha256"
            ]
        )
        result = {
            "status": "PASS",
            "host_arch": platform.machine(),
            "binary_arch": "x86_64",
            # The execution architecture also reports x86_64 for a translated Python.
            "physical_intel": "NOT TESTED"
            if platform.machine() == "arm64"
            else "NOT IDENTIFIED",
            "archive_sha256": sha(args.archive),
            "cli_sha256": sha(reader),
            "cart_sha256": sha(cart),
            "frame90_rgba_sha256": shot["rgba_sha256"],
            "frame430_rgba_sha256": report["diagnostics"]["rgba_sha256"],
            "native_sdl_virtual_drivers": session,
            "html_sha256": sha(dest / "lecture.html"),
            "neo_sha256": sha(dest / "export.neo"),
        }
        args.output.parent.mkdir(parents=True, exist_ok=True)
        args.output.write_text(json.dumps(result, indent=2) + "\n")
        print(json.dumps(result))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="action", required=True)
    build = commands.add_parser("package")
    build.add_argument("--kit", type=Path, required=True)
    build.add_argument(
        "--cli",
        type=Path,
        default=ROOT / "target/x86_64-apple-darwin/release/pixelronin",
    )
    build.add_argument("--out", type=Path, default=ROOT / "dist")
    verify = commands.add_parser("check")
    verify.add_argument("archive", type=Path)
    verify.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    (package if args.action == "package" else check)(args)


if __name__ == "__main__":
    main()
