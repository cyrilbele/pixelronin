#!/usr/bin/env python3
"""Rebuild the SDK's cross tools from the source companion, then compare the demo ROM."""

import argparse
import hashlib
import io
import json
import os
from pathlib import Path
import shutil
import subprocess
import tarfile
import tempfile


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def unpack(companion, record, root):
    name = record["file"]
    if Path(name).name != name:
        raise ValueError(f"Invalid source archive name: {name}")
    archive = root / name
    with companion.extractfile(f"PixelRonin-toolchain-sources/archives/{name}") as src:
        with archive.open("wb") as output:
            shutil.copyfileobj(src, output)
    if digest(archive) != record["sha256"]:
        raise ValueError(f"Source checksum mismatch for {name}")
    with tarfile.open(archive) as src:
        src.extractall(root, filter="data")
    return root / name.split(".tar.")[0].replace("sdcc-src-", "sdcc-")


def build_binutils(source, root, env, jobs):
    build = root / "build-binutils"
    build.mkdir()
    subprocess.run(
        [
            source / "configure",
            "--target=m68k-neogeo-elf",
            "--disable-nls",
            "--disable-werror",
            "--without-zstd",
            "--without-debuginfod",
            "--with-system-zlib",
        ],
        cwd=build,
        env=env,
        check=True,
    )
    subprocess.run(
        ["make", f"-j{jobs}", "MAKEINFO=true", "all-gas", "all-ld", "all-binutils"],
        cwd=build,
        env=env,
        check=True,
    )
    return {
        "as": build / "gas/as-new",
        "ld": build / "ld/ld-new",
        "nm": build / "binutils/nm-new",
        "objcopy": build / "binutils/objcopy",
        "size": build / "binutils/size",
    }


def build_gcc(source, root, bin_dir, env, jobs, brew):
    build = root / "build-gcc"
    build.mkdir()
    cross = {
        f"{name.upper()}_FOR_TARGET": str(bin_dir / name)
        for name in ("as", "ld", "nm", "objcopy")
    }
    flags = "-O1 -g0 -mcpu=apple-m1"
    env = {**env, **cross, "CFLAGS": flags, "CXXFLAGS": flags + " -Wno-error"}
    options = [
        "--target=m68k-neogeo-elf",
        f"--prefix={root / 'prefix'}",
        "--with-cpu=m68000",
        "--with-threads=single",
        "--with-gnu-as",
        "--with-gnu-ld",
        "--with-newlib",
        "--with-system-zlib",
        "--without-headers",
        "--enable-languages=c",
        "--disable-bootstrap",
        "--disable-multilib",
        "--disable-nls",
        "--disable-libssp",
        "--disable-shared",
        "--disable-libquadmath",
        "--disable-libgomp",
        "--disable-libatomic",
    ]
    for lib, formula in [
        ("gmp", "gmp"),
        ("mpfr", "mpfr"),
        ("mpc", "libmpc"),
        ("isl", "isl"),
    ]:
        options.append(f"--with-{lib}={brew / 'opt' / formula}")
    subprocess.run([source / "configure", *options], cwd=build, env=env, check=True)
    subprocess.run(
        ["make", f"-j{jobs}", "MAKEINFO=true", "all-gcc"],
        cwd=build,
        env=env,
        check=True,
    )
    return {"gcc": build / "gcc/xgcc", "cc1": build / "gcc/cc1"}


def build_z80(source, root, recipe, env, jobs, boost):
    with tarfile.open(fileobj=io.BytesIO(recipe), mode="r:gz") as patches:
        for name in sorted(patches.getnames()):
            if name.startswith("ngdevkit-toolchain/patches/sdcc-") and name.endswith(
                ".patch"
            ):
                subprocess.run(
                    ["patch", "-p1"],
                    cwd=source,
                    env=env,
                    input=patches.extractfile(name).read(),
                    check=True,
                )
    build = root / "build-z80"
    build.mkdir()
    # Expose the headers through a stable path even if the caller's path contains spaces.
    include = root / "boost-include"
    include.symlink_to(boost, target_is_directory=True)
    env = {
        **env,
        "CPPFLAGS": f"-I{include}",
        "CXXFLAGS": env["CXXFLAGS"] + " -std=c++17",
    }
    subprocess.run(
        [
            source / "configure",
            "--without-ccache",
            "--disable-ucsim",
            "--disable-device-lib",
            "--disable-packihx",
            "--disable-sdcpp",
            "--disable-sdcdb",
            "--disable-sdbinutils",
            "--disable-non-free",
            "--enable-z80-port",
        ],
        cwd=build,
        env=env,
        check=True,
    )
    (build / "bin").mkdir(exist_ok=True)
    for folder, target in [("sdas/asz80", "all"), ("sdas/linksrc", "sdcc-ldz80")]:
        subprocess.run(
            ["make", f"-j{jobs}", "-C", folder, target], cwd=build, env=env, check=True
        )
    return {name: build / "bin" / name for name in ("sdasz80", "sdldz80")}


def install(tools, bin_dir):
    for name, product in tools.items():
        arch = subprocess.check_output(
            ["/usr/bin/lipo", "-archs", product], text=True
        ).strip()
        if arch != "arm64":
            raise ValueError(f"Expected arm64 for {name}, found {arch}")
        shutil.copy2(product, bin_dir / name)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--kit", type=Path, required=True)
    parser.add_argument("--sources", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--jobs", type=int, default=4)
    parser.add_argument(
        "--full",
        action="store_true",
        help="Also rebuild GCC's C compiler and the Z80 assembler/linker.",
    )
    parser.add_argument(
        "--brew-prefix",
        type=Path,
        default=Path("/opt/homebrew"),
        help="Prefix of the host math libraries for --full.",
    )
    parser.add_argument(
        "--boost-include",
        type=Path,
        help="Directory containing boost/ for SDCC's configure script.",
    )
    args = parser.parse_args()
    if args.jobs < 1:
        parser.error("--jobs must be positive")
    kit, brew = args.kit.resolve(), args.brew_prefix.resolve()
    boost = (args.boost_include or brew / "include").resolve()
    if args.full and not (boost / "boost/graph/adjacency_list.hpp").is_file():
        parser.error(
            "--full requires Boost headers; point --boost-include at the directory containing boost/"
        )
    manifest = json.loads(
        (kit / "source/third_party/toolchain/sources.json").read_text()
    )
    env = {
        **os.environ,
        "LC_ALL": "C",
        "PATH": "/usr/bin:/bin:/usr/sbin:/sbin",
        "CC": "/usr/bin/clang",
        "CXX": "/usr/bin/clang++",
        "CFLAGS": "-O2 -mcpu=apple-m1",
        "CXXFLAGS": "-O2 -mcpu=apple-m1",
    }
    # GNU configure requires a build path without spaces; the kit and both archives can reside elsewhere.
    with tempfile.TemporaryDirectory(
        dir="/private/tmp", prefix="pixelronin-tools-"
    ) as tmp:
        root = Path(tmp)
        toolchain = root / "toolchain"
        bin_dir = toolchain / "bin"
        shutil.copytree(kit / "toolchain", toolchain)
        hashes, sources = {}, {}
        with tarfile.open(args.sources) as companion:
            for component in (
                ["binutils", "gcc", "sdcc-src"] if args.full else ["binutils"]
            ):
                record = next(
                    item
                    for item in manifest
                    if item["file"].startswith(component + "-")
                )
                sources[component] = unpack(companion, record, root)
                hashes[record["file"]] = record["sha256"]
            if args.full:
                recipe_path = "third_party/toolchain/recipe.tar.gz"
                recipe = companion.extractfile(
                    "PixelRonin-toolchain-sources/" + recipe_path
                ).read()
                if hashlib.sha256(recipe).hexdigest() != digest(
                    kit / "source" / recipe_path
                ):
                    raise ValueError(
                        "The ngdevkit patch recipe differs between the kit and the companion."
                    )
        tools = build_binutils(sources["binutils"], root, env, args.jobs)
        install(tools, bin_dir)
        if args.full:
            other = build_gcc(sources["gcc"], root, bin_dir, env, args.jobs, brew)
            other.update(
                build_z80(sources["sdcc-src"], root, recipe, env, args.jobs, boost)
            )
            install(other, bin_dir)
            tools.update(other)
        env["PIXELRONIN_TOOLCHAIN"] = str(toolchain)
        gcc = bin_dir / "gcc"
        for name in ("cc1", "as", "ld"):
            selected = subprocess.check_output(
                [gcc, f"-B{bin_dir}/", "-print-prog-name=" + name], env=env, text=True
            ).strip()
            if not Path(selected).samefile(bin_dir / name):
                raise ValueError(f"GCC did not select the expected {name}")
        demo = root / "demo"
        cli = kit / "bin/pixelronin"
        subprocess.run([cli, "new", demo], env=env, cwd=root, check=True)

        def cartridge(environment):
            result = json.loads(
                subprocess.check_output(
                    [cli, "--json", "build"], env=environment, cwd=demo
                )
            )
            return digest(demo / result["data"]["package"])

        cart = cartridge(env)
        reference = digest(kit / "examples/Ronin-Dodge.zip")
        score = json.loads((kit / "source/sdk/audio/starting-score.json").read_text())
        score["music_enabled"] = True
        (demo / "assets/audio.json").write_text(json.dumps(score))
        score_cart = cartridge(env)
        score_reference = cartridge(
            {**env, "PIXELRONIN_TOOLCHAIN": str(kit / "toolchain")}
        )
        matched = (
            cart == reference and score_cart == score_reference and cart != score_cart
        )
        report = {
            "status": "PASS" if matched else "FAIL",
            "source_archives_sha256": hashes,
            "source_companion_sha256": digest(args.sources),
            "native_arch": "arm64",
            "native_target_cpu": "apple-m1",
            "assembler_target": "m68k-neogeo-elf",
            "rebuilt_tools": sorted(tools),
            "system_path": env["PATH"],
            "target_runtime": "from the extracted kit",
            "cartridge_sha256": cart,
            "reference_cartridge_sha256": reference,
            "score_cartridge_sha256": score_cart,
            "reference_score_cartridge_sha256": score_reference,
        }
        args.output.parent.mkdir(parents=True, exist_ok=True)
        args.output.write_text(json.dumps(report, indent=2) + "\n")
        if not matched:
            raise ValueError(f"Rebuilt cartridge differs; see {args.output}")
        print(json.dumps(report))


if __name__ == "__main__":
    main()
