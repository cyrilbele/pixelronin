"""Collect LLVM source coverage from Rust unit targets and isolated public-API tests."""

import json
import os
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
# These Cargo integration targets also contain focused public-API tests. The filters
# leave the multi-component save/build/reopen workflows in their own suite.
PUBLIC_UNIT_TESTS = {
    # Each test in these targets is scoped to one in-memory SDK/API component.
    "assets": None,
    "format": None,
    "composer": None,
    # Mixed targets require explicit positive selection.
    "projects": [
        "wdoc_roundtrips_binary_assets_and_retains_prior_revisions_on_revert",
        "manifestless_wrapped_project_migrates_and_preserves_custom_cover_and_attachments",
        "corruption_repeated_json_members_and_unsupported_signatures_fail_closed",
        "paths_denormalizing_to_the_same_file_or_folder_are_rejected",
        "replay_masks_have_frame_boundaries_validate_hashes_and_reject_bad_events",
        "embedded_markdown_can_be_found_by_terms_in_different_paragraphs",
    ],
    "studio": ["score_limits_and_compilation_keep_notes_and_effects_in_the_sound_rom"],
    "graphics": [
        "legacy_sheets_and_reserved_names_survive_migration_without_guessing_poses"
    ],
}


def collect(output):
    output.mkdir(parents=True, exist_ok=True)
    env = dict(
        os.environ,
        RUSTC_WORKSPACE_WRAPPER=str(ROOT / "tests/coverage/rustc.sh"),
        CARGO_INCREMENTAL="0",
        LLVM_PROFILE_FILE=str(output / "instrument-%p-%m.profraw"),
    )
    host = next(
        x.split(": ")[1]
        for x in subprocess.check_output(["rustc", "-vV"], text=True).splitlines()
        if x.startswith("host:")
    )
    toolbin = (
        Path(
            subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip()
        )
        / "lib/rustlib"
        / host
        / "bin"
    )
    if not (toolbin / "llvm-cov").is_file():
        raise RuntimeError(
            "Install coverage tools with rustup component add llvm-tools-preview"
        )
    objects = set()
    units = []
    for subcommand in (["build", "--bins"], ["test", "--no-run"]):
        result = subprocess.run(
            ["cargo", *subcommand, "--workspace", "--locked", "--message-format=json"],
            env=env,
            cwd=ROOT,
            stdout=subprocess.PIPE,
            text=True,
            check=False,
        )
        if result.returncode:
            for line in result.stdout.splitlines():
                msg = json.loads(line)
                if msg.get("reason") == "compiler-message":
                    print(msg["message"].get("rendered") or msg["message"]["message"])
            result.check_returncode()
        for row in result.stdout.splitlines():
            m = json.loads(row)
            if m.get("reason") != "compiler-artifact" or not m.get("executable"):
                continue
            test = m["profile"]["test"]
            target = m["target"]
            if (
                test
                and target["kind"] == ["test"]
                and target["name"] not in PUBLIC_UNIT_TESTS
            ):
                continue
            objects.add(m["executable"])
            if test:
                names = (
                    PUBLIC_UNIT_TESTS.get(target["name"])
                    if target["kind"] == ["test"]
                    else None
                )
                if names:
                    listed = subprocess.check_output(
                        [m["executable"], "--list", "--format", "terse"],
                        env=env,
                        cwd=ROOT,
                        text=True,
                    )
                    available = {
                        line.removesuffix(": test")
                        for line in listed.splitlines()
                        if line.endswith(": test")
                    }
                    if missing := set(names) - available:
                        raise RuntimeError(
                            f"Selected unit tests disappeared: {sorted(missing)}"
                        )
                    units.extend([m["executable"], name, "--exact"] for name in names)
                else:
                    units.append([m["executable"]])
    for command in units:
        subprocess.run(
            [*command, "--skip", "::workflows::"], env=env, cwd=ROOT, check=True
        )
    profiles = sorted(output.glob("instrument-*.profraw"))
    merged = output / "rust.profdata"
    subprocess.run(
        [toolbin / "llvm-profdata", "merge", "-sparse", *profiles, "-o", merged],
        check=True,
    )
    args = [
        toolbin / "llvm-cov",
        "export",
        "--format=lcov",
        "--skip-functions",
        f"--instr-profile={merged}",
    ]
    for obj in sorted(objects):
        args += ["--object", obj]
    with (output / "rust.lcov").open("w") as f:
        subprocess.run(args, cwd=ROOT, stdout=f, check=True)
