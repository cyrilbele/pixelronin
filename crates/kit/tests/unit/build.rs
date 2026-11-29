use super::*;
use std::os::unix::fs::PermissionsExt;
#[path = "../../../../tests/unit/rust/cartridge.rs"]
mod cartridge;

// Controlled tool outputs exercise the build cache, independent of compiler versions and host tools.
fn tools(dir: &Path) -> Result<()> {
    for sub in ["bin", "lib", "include/sub"] {
        fs::create_dir_all(dir.join(sub))?;
    }
    for lib in LIBS {
        fs::write(dir.join("lib").join(lib), lib)?;
    }
    fs::write(dir.join("include/sub/types.h"), "/* fixture */")?;
    let mut cpu = cartridge::original_cart().chips.remove("pr-p1.p1").unwrap();
    cpu.truncate(0x124);
    for word in cpu.chunks_exact_mut(2) {
        word.swap(0, 1);
    }
    fs::write(dir.join("bin/program"), cpu)?;
    let script = r#"#!/bin/sh
set -eu
case "$(basename "$0")" in
  gcc) if [ "$1" = "-dumpfullversion" ]; then echo 1.2.3; else for arg do obj=$arg; done; echo object > "$obj"; fi;;
  ld) echo map > game.map; echo ELF > game.elf;;
  objcopy) cp "$(dirname "$0")/program" "$4";;
  nm) echo '00100040 B __data_start_in_ram'; echo '00000008 D __data_end'; echo '00000004 D __data_start';;
  sdasz80) touch "$2";;
  sdldz80) cp "$(dirname "$0")/sound.hex" "$3";;
esac
"#;
    for name in TOOLS {
        let path = dir.join("bin").join(name);
        fs::write(&path, script)?;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755))?;
    }
    fs::write(
        dir.join("bin/sound.hex"),
        ":01000000C33C\n:0100020000FD\n:00000001FF\n",
    )?;
    Ok(())
}

#[test]
fn builds_publish_checked_outputs_and_repair_damaged_cache_entries() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let tc = tmp.path().join("toolchain");
    tools(&tc)?;
    let root = tmp.path().join("game");
    fs::create_dir(&root)?;
    let files = crate::template::for_directory("Unit game")?;
    let make = || {
        build_with_tools(&root, &tc, || {
            Ok(workspace::Snapshot {
                files: files.clone(),
                revision: "unit".into(),
                changed: false,
            })
        })
    };
    assert!(current(&root).is_err());
    let first = make()?;
    assert!(!first.cache_hit);
    assert_eq!(first.directory, current(&root)?);
    let report: serde_json::Value =
        serde_json::from_slice(&fs::read(first.directory.join("report.json"))?)?;
    assert_eq!(report["ram_static_bytes"], 68);
    assert_eq!(report["driver_bytes"], 3);
    assert_eq!(report["toolchain"], "GCC 1.2.3 m68000");
    let cart = Cartridge::decode(&fs::read(first.package)?)?;
    assert_eq!(&cart.chips["pr-m1.m1"][..4], &[0xc3, 0xff, 0, 0xff]);
    assert!(make()?.cache_hit);
    fs::write(first.directory.join("game.sym"), "changed")?;
    assert!(current(&root).is_err());
    assert!(!make()?.cache_hit);
    fs::write(tc.join("include/sub/types.h"), "/* new compiler input */")?;
    fs::write(tc.join("bin/sound.hex"), "missing record")?;
    assert!(make().is_err());
    assert_eq!(current(&root)?, first.directory);
    Ok(())
}

#[test]
fn driver_records_reject_overlaps_checksum_errors_overflow_and_missing_eof() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let tc = tmp.path().join("tools");
    tools(&tc)?;
    fs::create_dir(tmp.path().join("obj"))?;
    for (hex, reason) in [
        (":01000000C33D\n", "checksum"),
        (":01000000C33C\n:01000000C33C\n", "overlapping"),
        (":01800000007F\n", "fixed ROM window"),
        (":01000000C33C\n", "incomplete"),
        (":00000002FE\n", "unsupported"),
    ] {
        fs::write(tc.join("bin/sound.hex"), hex)?;
        assert!(
            assemble_audio(&tc, tmp.path())
                .unwrap_err()
                .to_string()
                .contains(reason),
            "{reason}"
        );
    }
    Ok(())
}
