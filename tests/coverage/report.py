"""Inventory first-party executable product sources and merge observed counters by source line."""

import hashlib
import json
from pathlib import Path
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[2]
RUST = "Rust CLI, SDK and cartridge runtime"
JS = "Studio and browser player (JavaScript)"
SWIFT = "Native Mac Studio (Swift)"
C = "Cartridge SDK and board adapter (C)"
Z80 = "Sound drivers (Z80)"
GAMES = "Bundled games (C)"
SHELL = "Cartridge relink helper (shell)"
GROUPS = [RUST, JS, SWIFT, C, Z80, GAMES, SHELL]
DECLARATIONS = {"crates/kit/src/lib.rs", "sdk/include/string.h"}


def inventory():
    sources = {}
    patterns = {
        RUST: ["crates/*/src/**/*.rs"],
        JS: ["studio/*.js", "studio/editor/*.js", "studio/editor/src/**/*.js"],
        SWIFT: ["studio/macos/**/*.swift"],
        C: ["crates/wasm/native/**/*.[ch]", "sdk/src/**/*.[ch]", "sdk/include/**/*.h"],
        Z80: ["sdk/audio/**/*.s"],
        GAMES: ["examples/**/*.c", "examples/**/*.h"],
        SHELL: ["scripts/relink-game.sh"],
    }
    for group, globs in patterns.items():
        for pattern in globs:
            for path in ROOT.glob(pattern):
                sources[path.relative_to(ROOT).as_posix()] = (group, path.read_bytes())
    for doc in (ROOT / "examples").glob("*.wdoc"):
        prefix = "wdoc-attachment/project/"
        with ZipFile(doc) as archive:
            for name in archive.namelist():
                if name.startswith(prefix) and Path(name).suffix in (".c", ".h"):
                    key = f"{doc.relative_to(ROOT)}!/{name[len(prefix) :]}"
                    sources[key] = (GAMES, archive.read(name))
    return sources


def lcov_lines(path, aliases=None):
    result = {}
    current = None
    aliases = aliases or {}
    for line in path.read_text().splitlines():
        if line.startswith("SF:"):
            source = Path(line[3:]).resolve()
            if source in aliases:
                key = aliases[source]
            elif source.is_relative_to(ROOT):
                key = source.relative_to(ROOT).as_posix()
            else:
                current = None
                continue
            current = result.setdefault(key, {})
        elif current is not None and line.startswith("DA:"):
            number, count, *_ = line[3:].split(",")
            n = int(number)
            # Compilers may emit several functions or monomorphizations on one source line.
            current[n] = max(current.get(n, 0), int(count))
        elif line == "end_of_record":
            current = None
    return result


def ranges(numbers):
    spans = []
    for n in numbers:
        if spans and spans[-1][1] == n - 1:
            spans[-1][1] = n
        else:
            spans.append([n, n])
    return [str(a) if a == b else f"{a}-{b}" for a, b in spans]


def score(covered, total):
    return {
        "covered": covered,
        "executable": total,
        "percent": round(100 * covered / total, 2) if total else None,
    }


def report(sources, maps, minimum):
    merged = {}
    for mapping in maps:
        for path, counts in mapping.items():
            if path not in sources:
                continue
            lines = merged.setdefault(path, {})
            for number, count in counts.items():
                n = int(number)
                lines[n] = max(lines.get(n, 0), int(count))
    files = {}
    checksum = hashlib.sha256()
    lcov = []
    for path, (group, raw) in sorted(sources.items()):
        checksum.update(path.encode() + b"\0" + hashlib.sha256(raw).digest())
        lines = merged.get(path, {})
        if not lines:
            # These files are pure declarations. A body added in either must produce a line map.
            if path not in DECLARATIONS or b"{" in raw:
                raise ValueError(f"Missing executable line map for {path}")
        last = len(raw.splitlines())
        if any(n < 1 or n > last or count < 0 for n, count in lines.items()):
            raise ValueError(f"Invalid line map for {path} (source length {last})")
        missed = [n for n, v in sorted(lines.items()) if v == 0]
        hit = len(lines) - len(missed)
        files[path] = {
            **score(hit, len(lines)),
            "group": group,
            "uncovered": ranges(missed),
        }
        if lines:
            lcov += ["TN:PixelRonin units", "SF:" + path]
            lcov += [f"DA:{n},{count}" for n, count in sorted(lines.items())]
            lcov += [f"LF:{len(lines)}", f"LH:{hit}", "end_of_record"]
    groups = {}
    for g in GROUPS:
        rows = [row for row in files.values() if row["group"] == g]
        total = sum(row["executable"] for row in rows)
        if not total:
            raise ValueError("No measurement for " + g)
        groups[g] = score(sum(row["covered"] for row in rows), total)
    overall = score(
        sum(g["covered"] for g in groups.values()),
        sum(g["executable"] for g in groups.values()),
    )
    passed = 100 * overall["covered"] >= minimum * overall["executable"]
    result = {
        "schema": 1,
        "metric": "executable source lines",
        "source_sha256": checksum.hexdigest(),
        "minimum": minimum,
        "passed": passed,
        "total": overall,
        "groups": groups,
        "files": files,
    }
    return result, "\n".join(lcov) + "\n"


def collect_reports(run, minimum):
    def read(path):
        return json.loads((run / path).read_text())

    native = run / "native"
    maps = [
        lcov_lines(run / "rust/rust.lcov"),
        lcov_lines(
            native / "native.lcov",
            {
                (
                    native / "caravan.c.inc"
                ).resolve(): "examples/Caravan-Pass.wdoc!/src/main.c"
            },
        ),
        read("studio.json"),
        read("z80/z80.json"),
        read("relink/shell.json"),
    ]
    return report(inventory(), maps, minimum)
