use crate::{
    assets::{self, AssetInfo, Layer},
    audio, composer,
    project::Project,
    workspace::{self, read_bounded, write_atomic},
};
use anyhow::{bail, ensure, Context, Result};
use fs2::FileExt;
use pixelronin_core::{archive::Files, hash, Cartridge, CHIPS, PACKAGE_LIMIT};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    ffi::OsStr,
    fs::{self, File},
    path::{Path, PathBuf},
    process::Command,
};

const SDK: [(&str, &[u8]); 6] = [
    (
        "sdk/include/pixelronin.h",
        include_bytes!("../../../sdk/include/pixelronin.h"),
    ),
    (
        "sdk/include/string.h",
        include_bytes!("../../../sdk/include/string.h"),
    ),
    ("sdk/logic.c", include_bytes!("../../../sdk/src/logic.c")),
    ("sdk/video.c", include_bytes!("../../../sdk/src/video.c")),
    ("sdk/memory.c", include_bytes!("../../../sdk/src/memory.c")),
    ("sdk/audio.s", include_bytes!("../../../sdk/audio/driver.s")),
];
const OUTPUTS: [&str; 7] = [
    "game.zip",
    "game.elf",
    "game.map",
    "game.sym",
    "symbols.json",
    "report.json",
    "relink.zip",
];
const TOOLS: [&str; 8] = [
    "gcc", "cc1", "as", "ld", "objcopy", "nm", "sdasz80", "sdldz80",
];
const LIBS: [&str; 7] = [
    "ngdevkit-crt0.o",
    "ngdevkit-crti.o",
    "ngdevkit-crtn.o",
    "ngdevkit.ld",
    "libngdevkit.a",
    "libsyscalls.a",
    "libgcc.a",
];

pub fn toolchain() -> Result<PathBuf> {
    let mut choices = Vec::new();
    if let Some(path) = std::env::var_os("PIXELRONIN_TOOLCHAIN") {
        choices.push(PathBuf::from(path));
    } else {
        let bin = std::env::current_exe()?;
        for p in bin.ancestors().skip(1).take(5) {
            choices.push(p.join("toolchain"));
            if p.join("Cargo.toml").is_file() {
                choices.push(p.join(".tools/embedded"));
            }
        }
    }
    for dir in choices {
        if TOOLS.iter().all(|t| dir.join("bin").join(t).is_file())
            && LIBS.iter().all(|l| dir.join("lib").join(l).is_file())
        {
            return Ok(dir.canonicalize()?);
        }
    }
    bail!("complete m68k toolchain missing. Use the SDK bundle or set PIXELRONIN_TOOLCHAIN (pixelronin docs show installation).")
}
fn add(hasher: &mut Sha256, name: &str, bytes: &[u8]) {
    hasher.update((name.len() as u64).to_le_bytes());
    hasher.update(name.as_bytes());
    hasher.update((bytes.len() as u64).to_le_bytes());
    hasher.update(bytes);
}
fn fingerprint(files: &Files, tc: &Path) -> Result<String> {
    let mut h = Sha256::new();
    for (name, data) in [
        ("build", include_bytes!("build.rs").as_slice()),
        ("assets", include_bytes!("assets.rs").as_slice()),
        ("graphics", include_bytes!("graphics.rs").as_slice()),
        ("raster", include_bytes!("raster.rs").as_slice()),
        ("score", include_bytes!("audio.rs").as_slice()),
        ("score-driver", audio::DRIVER.as_bytes()),
        ("composer", include_bytes!("composer/mod.rs").as_slice()),
        ("ym2610", include_bytes!("composer/chip.rs").as_slice()),
        ("samples", include_bytes!("composer/sample.rs").as_slice()),
        ("library-driver", composer::chip::DRIVER.as_bytes()),
        ("rom", include_bytes!("../../core/src/lib.rs").as_slice()),
        (
            "zip",
            include_bytes!("../../core/src/archive.rs").as_slice(),
        ),
        ("lock", include_bytes!("../../../Cargo.lock").as_slice()),
        (
            "relink",
            include_bytes!("../../../scripts/relink-game.sh").as_slice(),
        ),
    ] {
        add(&mut h, name, data);
    }
    for (name, data) in SDK {
        add(&mut h, name, data);
    }
    for (name, data) in files {
        add(&mut h, name, data);
    }
    // Mach-O signatures and relocated dependency paths are part of the tool identity.
    let mut entries = Vec::new();
    for d in ["include", "dylibs"] {
        if tc.join(d).is_dir() {
            collect_files(&tc.join(d), &mut entries)?;
        }
    }
    entries.extend(TOOLS.iter().map(|n| tc.join("bin").join(n)));
    entries.extend(LIBS.iter().map(|n| tc.join("lib").join(n)));
    entries.sort();
    for path in entries {
        add(
            &mut h,
            path.strip_prefix(tc)?
                .to_str()
                .context("invalid toolchain path")?,
            &fs::read(&path)?,
        );
    }
    Ok(hex::encode(h.finalize()))
}
fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            collect_files(&path, out)?;
        } else if path.is_file() {
            out.push(path);
        }
    }
    Ok(())
}
fn run(
    tool: &Path,
    dir: &Path,
    args: impl IntoIterator<Item = impl AsRef<OsStr>>,
) -> Result<String> {
    let mut cmd = Command::new(tool);
    cmd.current_dir(dir)
        .args(args)
        .env("LC_ALL", "C")
        .env("SOURCE_DATE_EPOCH", "315532800")
        .env("TZ", "UTC");
    for k in [
        "GCC_EXEC_PREFIX",
        "COMPILER_PATH",
        "CPATH",
        "C_INCLUDE_PATH",
        "LIBRARY_PATH",
        "DEPENDENCIES_OUTPUT",
    ] {
        cmd.env_remove(k);
    }
    let output = cmd
        .output()
        .with_context(|| format!("could not run {}", tool.display()))?;
    ensure!(
        output.status.success(),
        "{} failed ({})\n{}{}",
        tool.file_name().unwrap_or_default().to_string_lossy(),
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[derive(Serialize)]
struct Report<'a> {
    schema: u32,
    profile: &'a str,
    toolchain: String,
    cache_key: &'a str,
    cartridge_sha256: String,
    program_bytes: usize,
    ram_static_bytes: u32,
    ram_stack_boundary: u32,
    sprites: &'a AssetInfo,
    fix: &'a AssetInfo,
    driver_bytes: usize,
    chip_sha256: BTreeMap<String, String>,
}
#[derive(Serialize, Deserialize)]
struct Pointer {
    schema: u32,
    key: String,
    sha256: String,
}
#[derive(Debug, Serialize)]
pub struct Build {
    pub directory: PathBuf,
    pub package: PathBuf,
    pub key: String,
    pub cache_hit: bool,
    pub revision: String,
}

fn assemble_audio(tc: &Path, dir: &Path) -> Result<Vec<u8>> {
    run(
        &tc.join("bin/sdasz80"),
        dir,
        ["-o", "obj/sound.rel", "sdk/audio.s"],
    )?;
    run(
        &tc.join("bin/sdldz80"),
        dir,
        ["-n", "-i", "obj/sound.ihx", "obj/sound.rel"],
    )?;
    let mut bytes = Vec::new();
    let mut filled = std::collections::BTreeSet::new();
    let mut eof = false;
    for line in fs::read_to_string(dir.join("obj/sound.ihx"))?.lines() {
        let row = hex::decode(line.strip_prefix(':').context("invalid Intel HEX record")?)?;
        ensure!(
            !eof && row.len() >= 5
                && row.len() == row[0] as usize + 5
                && row.iter().copied().fold(0u8, u8::wrapping_add) == 0,
            "invalid Z80 Intel HEX size or checksum"
        );
        let start = u16::from_be_bytes([row[1], row[2]]) as usize;
        let end = start + row[0] as usize;
        match row[3] {
            0 => {
                ensure!(end <= 0x8000, "Z80 driver exceeds fixed ROM window");
                bytes.resize(bytes.len().max(end), 0xff);
                for (i, v) in row[4..row.len() - 1].iter().enumerate() {
                    ensure!(filled.insert(start + i), "overlapping Intel HEX records");
                    bytes[start + i] = *v;
                }
            }
            1 => {
                ensure!(row[0] == 0 && start == 0, "invalid Z80 EOF");
                eof = true;
            }
            _ => bail!("unsupported Z80 Intel HEX record"),
        }
    }
    ensure!(eof && !bytes.is_empty(), "incomplete Z80 driver");
    Ok(bytes)
}
fn pad(mut bytes: Vec<u8>, size: usize, value: u8, name: &str) -> Result<Vec<u8>> {
    ensure!(bytes.len() <= size, "{name} exceeds {size} bytes");
    bytes.resize(size, value);
    Ok(bytes)
}
fn symbols(text: &str) -> BTreeMap<String, u32> {
    text.lines()
        .filter_map(|line| {
            let mut f = line.split_whitespace();
            let address = u32::from_str_radix(f.next()?, 16).ok()?;
            f.next()?;
            Some((f.next()?.to_owned(), address))
        })
        .collect()
}
fn compile(files: &Files, tc: &Path, dir: &Path, out: &Path, key: &str) -> Result<String> {
    let p = Project::read(files)?;
    workspace::materialize(dir, files)?;
    for (name, bytes) in SDK {
        let dest = dir.join(name);
        fs::create_dir_all(dest.parent().unwrap())?;
        fs::write(dest, bytes)?;
    }
    let library = if files.contains_key(composer::PATH) {
        let lib = composer::Library::read(files)?;
        Some(composer::chip::compile(&lib, files)?)
    } else {
        None
    };
    if let Some(compiled) = &library {
        fs::write(dir.join("sdk/audio.s"), &compiled.assembly)?;
    } else if let Some(data) = files.get(audio::SCORE_PATH) {
        let score = audio::Score::read(data).context(audio::SCORE_PATH)?;
        fs::write(dir.join("sdk/audio.s"), score.assembly())?;
    }
    fs::create_dir(dir.join("obj"))?;
    fs::create_dir(dir.join("generated"))?;
    fs::write(
        dir.join("generated/pr_audio.h"),
        library
            .as_ref()
            .map_or("#include \"pixelronin.h\"\n", |l| l.header.as_str()),
    )?;
    fs::create_dir(dir.join("libs"))?;
    for name in LIBS {
        fs::copy(tc.join("lib").join(name), dir.join("libs").join(name))?;
    }
    let (spr, named_header) = crate::graphics::pack(files, &p)?;
    fs::write(dir.join("generated/pr_sprites.h"), named_header)?;
    let fix = assets::convert(&files[&p.fix], Layer::Fix, p.strict_palette)
        .with_context(|| p.fix.clone())?;
    let (header, source) = assets::c_assets(&spr, &fix);
    fs::write(dir.join("generated/pr_assets.h"), header)?;
    fs::write(dir.join("generated/pr_assets.c"), source)?;
    let mut sources = vec![
        "sdk/video.c",
        "sdk/logic.c",
        "sdk/memory.c",
        "generated/pr_assets.c",
    ];
    sources.extend(
        files
            .keys()
            .filter(|n| n.starts_with("src/") && n.ends_with(".c"))
            .map(String::as_str),
    );
    let mut objects = Vec::new();
    let prefix = format!("-B{}/", tc.join("bin").display());
    let include = tc.join("include");
    let srcmap = format!("-ffile-prefix-map={}=/project", dir.display());
    let tcmap = format!("-ffile-prefix-map={}=/toolchain", tc.display());
    for (i, file) in sources.iter().enumerate() {
        let obj = format!("obj/{i:04}.o");
        run(
            &tc.join("bin/gcc"),
            dir,
            [
                prefix.as_str(),
                "-m68000",
                "-std=c11",
                "-ffreestanding",
                "-nostdinc",
                "-isystem",
                include.to_str().context("invalid toolchain location")?,
                "-Os",
                "-g",
                "-fno-common",
                "-fno-ident",
                "-Wall",
                "-Wextra",
                &srcmap,
                &tcmap,
                "-Igenerated",
                "-Isdk/include",
                "-Iinclude",
                "-Isrc",
                "-c",
                file,
                "-o",
                &obj,
            ],
        )?;
        objects.push(obj);
    }
    let mut link = vec![
        "-Llibs",
        "--defsym",
        "rom_NGH_ID=0x0999",
        "--defsym",
        "rom_eye_catcher_mode=2",
        "-T",
        "libs/ngdevkit.ld",
        "-Map",
        "game.map",
        "-o",
        "game.elf",
        "libs/ngdevkit-crt0.o",
        "libs/ngdevkit-crti.o",
    ];
    link.extend(objects.iter().map(String::as_str));
    link.extend(["libs/ngdevkit-crtn.o", "-lngdevkit", "-lgcc"]);
    run(&tc.join("bin/ld"), dir, link)?;
    run(
        &tc.join("bin/objcopy"),
        dir,
        ["-O", "binary", "game.elf", "obj/game.bin"],
    )?;
    let symtext = run(&tc.join("bin/nm"), dir, ["-n", "game.elf"])?;
    let sym = symbols(&symtext);
    let get = |k: &str| {
        sym.get(k)
            .copied()
            .with_context(|| format!("missing linker symbol {k}"))
    };
    let ram_end = get("__data_start_in_ram")? + (get("__data_end")? - get("__data_start")?);
    ensure!(
        (0x100000..=0x10e300).contains(&ram_end),
        "static data would leave less than 4096 bytes for the 68000 stack"
    );
    let mut program = fs::read(dir.join("obj/game.bin"))?;
    let program_bytes = program.len();
    program = pad(program, CHIPS[0].1, 0xff, "P1")?;
    for w in program.chunks_exact_mut(2) {
        w.swap(0, 1);
    }
    let sound = assemble_audio(tc, dir)?;
    let driver_bytes = sound.len();
    let chips = Files::from([
        (CHIPS[0].0.into(), program),
        (CHIPS[1].0.into(), pad(spr.first, CHIPS[1].1, 0, "C1")?),
        (CHIPS[2].0.into(), pad(spr.second, CHIPS[2].1, 0, "C2")?),
        (CHIPS[3].0.into(), pad(fix.first, CHIPS[3].1, 0, "S1")?),
        (CHIPS[4].0.into(), pad(sound, CHIPS[4].1, 0xff, "M1")?),
        (
            CHIPS[5].0.into(),
            pad(
                library.map_or_else(Vec::new, |l| l.samples),
                CHIPS[5].1,
                0,
                "V1",
            )?,
        ),
    ]);
    let cart = Cartridge::new(&p.id, &p.title, chips)?;
    let package = cart.encode()?;
    let sha = hash(&package);
    let gcc = run(&tc.join("bin/gcc"), dir, ["-dumpfullversion"])?;
    let report = Report {
        schema: 1,
        profile: &p.profile,
        toolchain: format!("GCC {} m68000", gcc.trim()),
        cache_key: key,
        cartridge_sha256: sha.clone(),
        program_bytes,
        ram_static_bytes: ram_end - 0x100000,
        ram_stack_boundary: 0x10f300,
        sprites: &spr.info,
        fix: &fix.info,
        driver_bytes,
        chip_sha256: cart.manifest.chips,
    };
    for name in ["game.elf", "game.map"] {
        fs::copy(dir.join(name), out.join(name))?;
    }
    fs::write(out.join("game.sym"), symtext)?;
    fs::write(out.join("symbols.json"), serde_json::to_vec_pretty(&sym)?)?;
    fs::write(out.join("game.zip"), package)?;
    fs::write(out.join("report.json"), serde_json::to_vec_pretty(&report)?)?;
    // Keep objects and generated C available for relinking with another LGPL runtime.
    let mut relink = Files::from([(
        "relink-game.sh".into(),
        include_bytes!("../../../scripts/relink-game.sh").to_vec(),
    )]);
    for obj in objects {
        relink.insert(obj.clone(), fs::read(dir.join(obj))?);
    }
    for file in ["pr_assets.h", "pr_assets.c", "pr_sprites.h"] {
        relink.insert(
            format!("generated/{file}"),
            fs::read(dir.join("generated").join(file))?,
        );
    }
    fs::write(
        out.join("relink.zip"),
        pixelronin_core::archive::pack(&relink)?,
    )?;
    Ok(sha)
}
fn checked_build(dir: &Path, key: &str) -> Result<String> {
    workspace::require_dir(dir)?;
    let bytes = read_bounded(&dir.join("game.zip"), PACKAGE_LIMIT)?;
    let sha = hash(&bytes);
    let report: serde_json::Value =
        serde_json::from_slice(&read_bounded(&dir.join("report.json"), 1_000_000)?)?;
    ensure!(
        report["cache_key"] == key && report["cartridge_sha256"] == sha,
        "cached build checksum mismatch"
    );
    let inventory: BTreeMap<String, String> =
        serde_json::from_slice(&read_bounded(&dir.join("artifacts.json"), 4096)?)?;
    ensure!(
        inventory == output_hashes(dir)?,
        "cached build outputs changed"
    );
    Ok(sha)
}
fn output_hashes(dir: &Path) -> Result<BTreeMap<String, String>> {
    OUTPUTS
        .iter()
        .map(|&name| {
            Ok((
                name.to_owned(),
                hash(&read_bounded(&dir.join(name), 32_000_000)?),
            ))
        })
        .collect()
}
pub fn build(root: &Path) -> Result<Build> {
    build_with(root, || workspace::save(root))
}

/// Resolve the requested snapshot while holding the build lock so publication follows request order.
pub(crate) fn build_with(
    root: &Path,
    snapshot: impl FnOnce() -> Result<workspace::Snapshot>,
) -> Result<Build> {
    build_with_tools(root, &toolchain()?, snapshot)
}

fn build_with_tools(
    root: &Path,
    tc: &Path,
    snapshot: impl FnOnce() -> Result<workspace::Snapshot>,
) -> Result<Build> {
    let build_root = workspace::private_dir(root, "build")?;
    let lock_path = build_root.join(".build.lock");
    if let Ok(m) = fs::symlink_metadata(&lock_path) {
        ensure!(m.is_file(), "invalid build lock");
    }
    let guard = File::options()
        .create(true)
        .write(true)
        .truncate(false)
        .open(lock_path)?;
    guard.lock_exclusive()?;
    let snapshot = snapshot()?;
    let key = fingerprint(&snapshot.files, tc)?;
    let dir = build_root.join(&key);
    let (sha, hit) = if let Ok(sha) = checked_build(&dir, &key) {
        (sha, true)
    } else {
        let stage = tempfile::Builder::new()
            .prefix(".compile-")
            .tempdir_in(&build_root)?;
        let work = stage.path().join("workspace");
        let out = stage.path().join("output");
        fs::create_dir(&work)?;
        fs::create_dir(&out)?;
        let sha = compile(&snapshot.files, tc, &work.canonicalize()?, &out, &key)?;
        fs::write(
            out.join("artifacts.json"),
            serde_json::to_vec_pretty(&output_hashes(&out)?)?,
        )?;
        checked_build(&out, &key)?;
        let previous = stage.path().join("previous");
        let replacing = fs::symlink_metadata(&dir).is_ok();
        if replacing {
            fs::rename(&dir, &previous)?;
        }
        if let Err(err) = fs::rename(out, &dir) {
            if replacing {
                fs::rename(previous, &dir).context("restoring previous cache entry")?;
            }
            return Err(err.into());
        }
        (sha, false)
    };
    let pointer = Pointer {
        schema: 1,
        key: key.clone(),
        sha256: sha,
    };
    write_atomic(
        &build_root.join("current.json"),
        &serde_json::to_vec(&pointer)?,
    )?;
    Ok(Build {
        package: dir.join("game.zip"),
        directory: dir,
        key,
        cache_hit: hit,
        revision: snapshot.revision,
    })
}
pub fn current(root: &Path) -> Result<PathBuf> {
    let build_root = root.join("build");
    workspace::require_dir(&build_root)?;
    let p: Pointer = serde_json::from_slice(
        &read_bounded(&build_root.join("current.json"), 4096)
            .context("run pixelronin build first")?,
    )?;
    ensure!(
        p.schema == 1 && p.key.len() == 64 && p.key.bytes().all(|c| c.is_ascii_hexdigit()),
        "invalid current build key"
    );
    let dir = build_root.join(&p.key);
    ensure!(
        checked_build(&dir, &p.key)? == p.sha256,
        "current build integrity mismatch"
    );
    Ok(dir)
}

#[cfg(test)]
#[path = "../tests/unit/build.rs"]
mod tests;
