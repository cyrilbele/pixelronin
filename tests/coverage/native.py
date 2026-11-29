"""Native line maps include the unexecuted Cocoa app entry point and all window delegates."""

import os
import shutil
import subprocess
from zipfile import ZipFile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def collect(out):
    out.mkdir(parents=True, exist_ok=True)
    resources = out / "resources"
    tools = resources / "SDK/bin"
    tools.mkdir(parents=True)
    sdk = tools / "pixelronin"
    shutil.copyfile(ROOT / "tests/unit/native/fake-sdk.py", sdk)
    sdk.chmod(0o755)
    env = dict(os.environ, LLVM_PROFILE_FILE=str(out / "native-%p-%m.profraw"))
    xcrun = ["xcrun"]
    cc = [
        *xcrun,
        "clang",
        "-std=c11",
        "-O0",
        "-g",
        "-fprofile-instr-generate",
        "-fcoverage-mapping",
    ]
    swift = [
        *xcrun,
        "swiftc",
        "-Onone",
        "-profile-generate",
        "-profile-coverage-mapping",
        "-module-cache-path",
        str(out / "modules"),
    ]

    def run(args):
        subprocess.run(args, cwd=ROOT, env=env, check=True)

    sdk_test, video, board = [out / n for n in ("sdk-logic", "sdk-video", "board")]
    memory = out / "memory.o"
    run([*cc, "-Isdk/include", "tests/host/sdk.c", "sdk/src/logic.c", "-o", sdk_test])
    run(
        [
            *cc,
            "-ffreestanding",
            "-Dmemcpy=unit_memcpy",
            "-Dmemset=unit_memset",
            "-c",
            "sdk/src/memory.c",
            "-o",
            memory,
        ]
    )
    run(
        [
            *cc,
            "-Isdk/include",
            "-Itests/host/video",
            "-include",
            "tests/host/video/bus.h",
            "tests/host/video.c",
            "sdk/src/logic.c",
            "sdk/src/video.c",
            memory,
            "-o",
            video,
        ]
    )
    run([*cc, "-Ithird_party/geolith/src", "tests/host/board.c", "-o", board])
    ronin = out / "ronin-unit"
    run(
        [
            *cc,
            "-Isdk/include",
            "tests/host/games/ronin.c",
            "sdk/src/logic.c",
            "-o",
            ronin,
        ]
    )
    caravan = out / "caravan-unit"
    name = "examples/Caravan-Pass.wdoc"
    with ZipFile(ROOT / name) as archive:
        source = archive.read("wdoc-attachment/project/src/main.c")
    (out / "caravan.c.inc").write_bytes(source)
    run(
        [
            *cc,
            "-Isdk/include",
            "-Itests/host/games",
            "-I",
            out,
            "-include",
            "tests/host/video/bus.h",
            "tests/host/games/caravan.c",
            "-o",
            caravan,
        ]
    )
    backend, app = out / "backend-tests", out / "studio-entry"
    run(
        [
            *swift,
            "-parse-as-library",
            "studio/macos/Backend.swift",
            "tests/unit/native/BackendTests.swift",
            "-o",
            backend,
        ]
    )
    run(
        [
            *swift,
            *sorted((ROOT / "studio/macos").glob("*.swift")),
            "-framework",
            "WebKit",
            "-framework",
            "AppKit",
            "-o",
            app,
        ]
    )
    window = out / "window-tests"
    controllers = sorted(
        path
        for path in (ROOT / "studio/macos").glob("*.swift")
        if path.name != "main.swift"
    )
    run(
        [
            *swift,
            "-parse-as-library",
            *controllers,
            "tests/unit/native/WindowTests.swift",
            "-framework",
            "WebKit",
            "-framework",
            "AppKit",
            "-o",
            window,
        ]
    )
    for test in [sdk_test, video, board, ronin, caravan]:
        run([test])
    run([backend, resources])
    run([window, resources])
    prof = out / "native.profdata"
    run(
        [
            *xcrun,
            "llvm-profdata",
            "merge",
            "-sparse",
            *sorted(out.glob("native-*.profraw")),
            "-o",
            prof,
        ]
    )
    args = [
        *xcrun,
        "llvm-cov",
        "export",
        "--format=lcov",
        "--skip-functions",
        f"--instr-profile={prof}",
    ]
    for obj in [sdk_test, video, board, ronin, caravan, backend, window, app]:
        args.extend(["--object", obj])
    with (out / "native.lcov").open("w") as result:
        subprocess.run(args, stdout=result, cwd=ROOT, check=True)
