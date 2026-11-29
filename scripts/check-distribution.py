#!/usr/bin/env python3
"""Test a freshly extracted release with only macOS system commands on PATH."""

import argparse
import errno
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import socket
import tarfile
import tempfile
from urllib.parse import unquote, urlsplit
import zipfile


def sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("archive", type=Path)
    p.add_argument("--output", type=Path, required=True)
    p.add_argument(
        "--check-network-denied",
        action="store_true",
        help="Verify the enclosing macOS sandbox blocks network connections.",
    )
    args = p.parse_args()
    if args.check_network_denied:
        with socket.socket() as sock:
            assert sock.connect_ex(("127.0.0.1", 9)) in (errno.EPERM, errno.EACCES), (
                "launch with sandbox-exec and (deny network*)"
            )
    env = {
        k: v for k, v in os.environ.items() if k in ["HOME", "TMPDIR", "LANG", "USER"]
    }
    env.update(PATH="/usr/bin:/bin", LC_ALL="C")
    output = args.output.resolve()
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="PixelRonin kit test ☕ ") as tmp:
        dest = Path(tmp)
        with tarfile.open(args.archive, "r:gz") as package:
            package.extractall(dest, filter="data")
        root = dest / "PixelRonin-macOS-arm64"
        cli = root / "bin/pixelronin"
        for row in (root / "SHA256SUMS").read_text().splitlines():
            h, name = row.split("  ", 1)
            assert sha(root / name) == h, name
        links = 0
        for doc in [
            root / "README.md",
            root / "TASKS.md",
            root / "ARCHITECTURE.md",
            *(root / "docs").rglob("*.md"),
        ]:
            for href in re.findall(r"\]\(([^()]+)\)", doc.read_text()):
                target = urlsplit(href.strip("<>"))
                if not target.scheme and target.path:
                    assert (doc.parent / unquote(target.path)).is_file(), (
                        doc.name,
                        href,
                    )
                    links += 1

        def run(cwd, *cmd):
            proc = subprocess.run(
                [cli, "--json", *cmd],
                cwd=cwd,
                env=env,
                capture_output=True,
                text=True,
                timeout=60,
            )
            assert proc.returncode == 0, (cmd, proc.stdout, proc.stderr)
            return json.loads(proc.stdout)["data"]

        # The source manual, shipped notices and embedded MAME instructions must agree.
        assert (
            (root / "licenses/cargo-index.md")
            .read_text()
            .startswith("# Distributed Cargo packages")
        )
        with zipfile.ZipFile(root / "examples/Ronin-Dodge-MAME.zip") as mame:
            assert mame.read("README.md").startswith(b"# Ronin Dodge in MAME")
            assert "licenses/ngdevkit/COPYING" in mame.namelist()
        d = run(dest, "doctor")
        assert Path(d["toolchain"]).samefile(root / "toolchain")
        binaries = [
            cli,
            *sorted((root / "toolchain/bin").iterdir()),
            *sorted((root / "toolchain/dylibs").iterdir()),
        ]
        deployment_targets = {}
        for binary in binaries:
            architectures = subprocess.check_output(
                ["/usr/bin/lipo", "-archs", binary], env=env, text=True
            ).split()
            assert architectures == ["arm64"], (binary.name, architectures)
            subprocess.run(
                ["/usr/bin/codesign", "--verify", "--strict", binary],
                env=env,
                check=True,
                capture_output=True,
            )
            depends = subprocess.check_output(
                ["/usr/bin/otool", "-L", binary], env=env, text=True
            )
            for line in depends.splitlines()[1:]:
                dep = line.strip().split(" (compatibility")[0]
                assert dep.startswith(("/System/", "/usr/lib/", "@loader_path/")), (
                    binary,
                    dep,
                )
                if dep.startswith("@loader_path/"):
                    assert (binary.parent / dep[len("@loader_path/") :]).is_file(), (
                        binary,
                        dep,
                    )
            cmds = subprocess.check_output(
                ["/usr/bin/otool", "-l", binary], env=env, text=True
            )
            minimum = re.search(r"^\s*minos\s+([\d.]+)\s*$", cmds, re.M)
            assert minimum, (binary.name, "missing macOS deployment target")
            deployment_targets[str(binary.relative_to(root))] = minimum.group(1)
            assert "@@HOMEBREW_PREFIX@@" not in cmds and "/opt/homebrew" not in cmds, (
                binary
            )
        project = dest / "My test cartridge"
        sample = root / "examples"
        run(dest, "open", sample / "Ronin-Dodge.wdoc", project)
        build = run(project, "build")
        assert not build["cache_hit"] and run(project, "build")["cache_hit"]
        new = dest / "demo"
        run(dest, "new", new, "--template", "ronin-dodge")
        new_build = run(new, "build")
        cart = sample / "Ronin-Dodge.zip"
        assert (
            sha(project / build["package"])
            == sha(cart)
            == sha(new / new_build["package"])
        )
        guide = run(dest, "docs", "show", "c-sdk")["markdown"]
        example = re.search(r"```c\n(#include.*?)\n```", guide, re.S).group(1)
        (new / "src/main.c").write_text(example + "\n")
        run(new, "build")
        assert run(new, "check", "--hardware", "--frames", "60")["status"] == "PASS"
        shot = run(
            dest,
            "render",
            "--cart",
            cart,
            "--frame",
            "90",
            "--replay",
            sample / "replay.json",
            "--out",
            dest / "capture.png",
        )
        golden = json.loads((root / "source/tests/golden/frames.json").read_text())
        assert shot["rgba_sha256"] == golden["replay"]["90"]
        result = run(
            project,
            "check",
            "--hardware",
            "--frames",
            "430",
            "--replay",
            sample / "replay.json",
        )
        assert (
            result["status"] == "PASS"
            and result["diagnostics"]["ram"]["game_best"] == 50
        )
        run(dest, "web", "--cart", cart, "--out", dest / "clone.html")
        assert sha(dest / "clone.html") == sha(sample / "Ronin-Dodge.html")
        run(
            dest,
            "export",
            "--cart",
            cart,
            "--target",
            "neosd",
            "--out",
            dest / "clone.neo",
        )
        assert sha(dest / "clone.neo") == sha(sample / "Ronin-Dodge.neo")
        isolated_dir = dest / "Standalone binary"
        isolated_dir.mkdir()
        standalone = isolated_dir / "pixelronin"
        shutil.copy2(cli, standalone)

        def read_standalone(*args):
            return json.loads(
                subprocess.check_output(
                    [standalone, "--json", *args], cwd=isolated_dir, env=env
                )
            )["data"]

        manuals = dest / "My manual"
        pages = read_standalone("docs", "export", manuals)["count"]
        guide_files = sorted((root / "docs/guide").glob("*.md"))
        assert pages == len(guide_files) == d["manual_pages"]
        assert {f.name for f in manuals.iterdir()} == {
            "README.md",
            *(f.name for f in guide_files),
        }
        index = (manuals / "README.md").read_text()
        for f in guide_files:
            assert (
                manuals / f.name
            ).read_bytes() == f.read_bytes() and f"]({f.name})" in index
        assert (
            read_standalone("docs", "show", "graphics")["markdown"]
            == (manuals / "graphics.md").read_text()
        )
        assert (
            read_standalone("docs", "search", "palette", "transparency")["results"][0][
                "id"
            ]
            == "graphics"
        )
        isolated = read_standalone(
            "render",
            "--cart",
            cart,
            "--frame",
            "90",
            "--replay",
            sample / "replay.json",
            "--out",
            dest / "standalone.png",
        )
        assert isolated["rgba_sha256"] == shot["rgba_sha256"]
        relink = dest / "relink"
        with zipfile.ZipFile(sample / "relink.zip") as z:
            z.extractall(relink)
        subprocess.run(
            ["/bin/sh", "relink-game.sh", root / "toolchain", "relinked.elf"],
            cwd=relink,
            env=env,
            capture_output=True,
            check=True,
        )
        binary = (relink / "relinked.elf.bin").read_bytes().ljust(0x100000, b"\xff")
        p1 = bytearray(binary)
        p1[::2], p1[1::2] = binary[1::2], binary[::2]
        with zipfile.ZipFile(cart) as z:
            assert z.read("pr-p1.p1") == p1
        report = {
            "status": "PASS",
            "offline_path": env["PATH"],
            "pages": pages,
            "macho_signatures_verified": len(binaries),
            "macho_architectures": ["arm64"],
            "macho_minimum_macos": deployment_targets,
            "kit_minimum_macos": max(
                deployment_targets.values(),
                key=lambda value: tuple(map(int, value.split("."))),
            ),
            "network_denial_verified": args.check_network_denied,
            "cli_sha256": sha(cli),
            "local_document_links": links,
            "manual_c_example_built": True,
            "standalone_read_and_render": True,
            "standalone_manual_pages_verified": pages,
            "package_sha256": sha(args.archive),
            "cart_sha256": sha(cart),
            "kernel_sha256": d["kernel_sha256"],
            "neo_sha256": sha(sample / "Ronin-Dodge.neo"),
            "relinked_p1_sha256": hashlib.sha256(p1).hexdigest(),
            "web_sha256": sha(sample / "Ronin-Dodge.html"),
            "frame90_rgba_sha256": shot["rgba_sha256"],
            "cache_hit_on_second_build": True,
        }
        output.write_text(json.dumps(report, indent=2) + "\n")
        print(json.dumps(report))


if __name__ == "__main__":
    main()
