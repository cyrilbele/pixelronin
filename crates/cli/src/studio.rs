use crate::web;
use anyhow::{bail, ensure, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use pixelronin_core::{hash, PACKAGE_LIMIT};
use pixelronin_kit::{
    audio, composer, docs,
    studio::{Changes, Session},
    workspace::read_bounded,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    io::{self, BufRead, Read, Write},
    path::{Path, PathBuf},
    process::Command,
};

const APP: &str = "PixelRonin Studio.app";
const MESSAGE_LIMIT: u64 = 48 * 1024 * 1024;

fn find_app(exe: &Path) -> Result<PathBuf> {
    let mut choices = Vec::new();
    for parent in exe.ancestors().skip(1) {
        if parent
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("app"))
        {
            choices.push(parent.to_owned());
        }
        choices.push(parent.join(APP));
        if parent.join("Cargo.toml").is_file() {
            choices.push(parent.join("dist/PixelRonin-macOS-arm64").join(APP));
            choices.push(parent.join("target/studio").join(APP));
        }
    }
    choices.into_iter().find(|p| p.join("Contents/MacOS/PixelRoninStudio").is_file())
        .context("PixelRonin Studio.app was not found. Open the app in the extracted Mac kit or run python3 scripts/build-studio.py from the source tree.")
}

pub fn launch(path: Option<&Path>) -> Result<PathBuf> {
    let app = find_app(&std::env::current_exe()?)?;
    let mut open = Command::new("/usr/bin/open");
    open.arg("-a").arg(&app);
    if let Some(path) = path {
        open.arg(path.canonicalize().context("project path does not exist")?);
    }
    ensure!(
        open.status()?.success(),
        "macOS could not open PixelRonin Studio"
    );
    Ok(app)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", tag = "method")]
enum Request {
    Create {
        path: PathBuf,
        template: Option<String>,
    },
    Open {
        path: PathBuf,
    },
    Reload,
    Read {
        path: String,
    },
    Save {
        version: String,
        changes: BTreeMap<String, Option<String>>,
    },
    Copy {
        path: PathBuf,
        changes: BTreeMap<String, Option<String>>,
    },
    Build {
        version: String,
    },
    LastBuild,
    Manual,
    Page {
        id: String,
    },
    Search {
        query: String,
    },
    ScoreDefaults,
    AudioLibrary {
        #[serde(default)]
        changes: BTreeMap<String, Option<String>>,
    },
    AudioPreview {
        changes: BTreeMap<String, Option<String>>,
        kernel: bool,
    },
    MidiInfo {
        data: String,
    },
    MidiSong {
        data: String,
        name: String,
        mapping: BTreeMap<String, Vec<u8>>,
        #[serde(default)]
        instruments: BTreeMap<String, composer::midi::InstrumentMap>,
        sample: Option<String>,
        changes: BTreeMap<String, Option<String>>,
    },
    SpriteOp {
        op: pixelronin_kit::graphics::Operation,
        #[serde(default)]
        changes: BTreeMap<String, Option<String>>,
        png: Option<String>,
    },
}

fn changes(encoded: BTreeMap<String, Option<String>>) -> Result<Changes> {
    encoded
        .into_iter()
        .map(|(path, data)| {
            let decoded = data
                .map(|s| STANDARD.decode(s))
                .transpose()
                .context("invalid file encoding")?;
            Ok((path, decoded))
        })
        .collect()
}

fn preview(dir: &Path, play: bool) -> Result<Value> {
    let zip = read_bounded(&dir.join("game.zip"), PACKAGE_LIMIT)?;
    let report: Value =
        serde_json::from_slice(&read_bounded(&dir.join("report.json"), 1_000_000)?)?;
    let mode = if play { "play" } else { "ready" };
    let html = web::page(&zip)?
        .replacen(
            "</head>",
            &format!(
                "<style>{}</style></head>",
                include_str!("../../../studio/editor/preview.css")
            ),
            1,
        )
        .replacen("<body>", &format!("<body data-studio=\"{mode}\">"), 1)
        .replacen(
            "</body>",
            &format!(
                "<script>{}</script></body>",
                include_str!("../../../studio/editor/preview.js")
            ),
            1,
        );
    Ok(json!({"html":html,"sha256":hash(&zip),"report":report}))
}

fn dispatch(req: Request, open: &mut Option<Session>, cache: &Path) -> Result<Value> {
    match req {
        Request::Create { path, .. } | Request::Open { path } if !path.is_absolute() => {
            bail!("choose an absolute project path")
        }
        Request::Create { path, template } => {
            *open = Some(Session::create_from(
                &path,
                cache,
                template.as_deref().unwrap_or("ronin-dodge"),
            )?);
        }
        Request::Open { path } => {
            *open = Some(Session::open(&path, cache)?);
        }
        Request::Manual => {
            return Ok(json!(docs::PAGES
                .iter()
                .map(|p| json!({"id":p.id,"title":p.title()}))
                .collect::<Vec<_>>()))
        }
        Request::Page { id } => {
            let p = docs::find(&id).context("unknown manual page")?;
            return Ok(json!({"id":p.id,"title":p.title(),"markdown":p.markdown}));
        }
        Request::Search { query } => return Ok(serde_json::to_value(docs::search(&query))?),
        Request::MidiInfo { data } => {
            return Ok(serde_json::to_value(
                composer::midi::Midi::parse(&STANDARD.decode(data)?)?.info,
            )?)
        }
        Request::ScoreDefaults => return Ok(serde_json::to_value(audio::Score::default())?),
        op => {
            let session = open.as_mut().context("open a project first")?;
            match op {
                Request::AudioLibrary { changes: pending } => {
                    let mut files = session.draft(&changes(pending)?)?;
                    let before = files.clone();
                    let library = composer::seed(&mut files)?;
                    let assets: BTreeMap<_, _> = files
                        .iter()
                        .filter(|(k, v)| before.get(*k) != Some(v))
                        .map(|(k, v)| (k, STANDARD.encode(v)))
                        .collect();
                    return Ok(
                        json!({"library":library,"assets":assets,"presets":composer::presets()}),
                    );
                }
                Request::AudioPreview {
                    changes: pending,
                    kernel,
                } => {
                    let build = session.audition(&changes(pending)?)?;
                    let rom = read_bounded(&build.package, PACKAGE_LIMIT)?;
                    return Ok(
                        json!({"rom":STANDARD.encode(rom),"kernel":kernel.then(||STANDARD.encode(crate::machine::KERNEL))}),
                    );
                }
                Request::MidiSong {
                    data,
                    name,
                    mapping,
                    instruments,
                    sample,
                    changes: pending,
                } => {
                    let mut files = session.draft(&changes(pending)?)?;
                    let lib = composer::seed(&mut files)?;
                    let mapping = mapping
                        .into_iter()
                        .map(|(ch, voices)| {
                            Ok((ch.parse::<u8>().context("invalid MIDI channel")?, voices))
                        })
                        .collect::<Result<BTreeMap<_, _>>>()?;
                    let instruments = instruments
                        .into_iter()
                        .map(|(ch, i)| {
                            Ok((
                                ch.parse::<u8>()
                                    .context("invalid MIDI instrument channel")?,
                                i,
                            ))
                        })
                        .collect::<Result<BTreeMap<_, _>>>()?;
                    let midi = composer::midi::Midi::parse(&STANDARD.decode(data)?)?;
                    return Ok(serde_json::to_value(midi.song(
                        &lib,
                        &name,
                        &mapping,
                        sample.as_deref(),
                        &instruments,
                    )?)?);
                }
                Request::Reload => session.reload()?,
                Request::Read { path } => {
                    return Ok(json!({"content": STANDARD.encode(session.file(&path)?)}))
                }
                Request::SpriteOp {
                    op,
                    changes: pending,
                    png,
                } => {
                    let mut files = session.draft(&changes(pending)?)?;
                    let before = files.clone();
                    session.sync_graphics(&mut files)?;
                    let image = png.map(|v| STANDARD.decode(v)).transpose()?;
                    let library =
                        pixelronin_kit::graphics::operate(&mut files, &op, image.as_deref())?;
                    let patch: BTreeMap<_, _> = files
                        .iter()
                        .filter(|(k, v)| before.get(*k) != Some(v))
                        .map(|(k, v)| (k, STANDARD.encode(v)))
                        .collect();
                    return Ok(json!({"library":library,"changes":patch}));
                }
                Request::Save {
                    version,
                    changes: patch,
                } => {
                    let patch = changes(patch)?;
                    let atlas = session.info()?.config.sprites.clone();
                    let graphics = patch
                        .keys()
                        .any(|key| key == &atlas || key.starts_with("sprites/"));
                    let submitted = if graphics {
                        Some(session.draft(&patch)?)
                    } else {
                        None
                    };
                    session.save(&version, &patch)?;
                    let mut info = serde_json::to_value(session.info()?)?;
                    if let Some(draft) = submitted {
                        let mut derived = BTreeMap::new();
                        for f in session.info()?.files {
                            if f.path != atlas && !f.path.starts_with("sprites/") {
                                continue;
                            }
                            let actual = session.file(f.path)?;
                            if draft.get(f.path).map(Vec::as_slice) != Some(actual) {
                                derived.insert(f.path, STANDARD.encode(actual));
                            }
                        }
                        info["synchronized_graphics"] = json!(derived);
                    }
                    return Ok(info);
                }
                Request::Copy {
                    path,
                    changes: patch,
                } => {
                    ensure!(path.is_absolute(), "choose an absolute WDoc path");
                    session.save_copy(&path, &changes(patch)?)?;
                    *session = Session::open(&path, cache)?;
                }
                Request::Build { version } => {
                    let build = session.build(&version)?;
                    let mut reply = preview(&build.directory, true)?;
                    reply["cache_hit"] = json!(build.cache_hit);
                    reply["revision"] = json!(build.revision);
                    return Ok(reply);
                }
                Request::LastBuild => {
                    return match session.last_build() {
                        Ok(dir) => preview(&dir, false),
                        Err(_) => Ok(Value::Null),
                    }
                }
                _ => unreachable!(),
            }
        }
    }
    Ok(serde_json::to_value(open.as_ref().unwrap().info()?)?)
}

/// One editor window owns a private pipe. stdout contains only framed JSON replies.
pub fn serve(cache: &Path) -> Result<()> {
    let mut open = None;
    let mut stdin = io::stdin().lock();
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    let mut buffer = Vec::new();
    loop {
        buffer.clear();
        let n = (&mut stdin)
            .take(MESSAGE_LIMIT + 1)
            .read_until(b'\n', &mut buffer)?;
        if n == 0 {
            break;
        }
        ensure!(
            n as u64 <= MESSAGE_LIMIT && buffer.last() == Some(&b'\n'),
            "studio message exceeds size limit or is incomplete"
        );
        let reply = match serde_json::from_slice(&buffer)
            .context("invalid studio request")
            .and_then(|r| dispatch(r, &mut open, cache))
        {
            Ok(value) => json!({"ok":true,"data":value}),
            Err(e) => json!({"ok":false,"error":format!("{e:#}")}),
        };
        serde_json::to_writer(&mut stdout, &reply)?;
        stdout.write_all(b"\n")?;
        stdout.flush()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_cli_opens_its_own_renamed_app() {
        let tmp = tempfile::tempdir().unwrap();
        let renamed = tmp.path().join("My Studio Ω.app");
        for bundle in [&renamed, &tmp.path().join(APP)] {
            let bin = bundle.join("Contents/MacOS");
            std::fs::create_dir_all(&bin).unwrap();
            std::fs::write(bin.join("PixelRoninStudio"), []).unwrap();
        }
        let cli = renamed.join("Contents/Resources/SDK/bin/pixelronin");
        assert_eq!(find_app(&cli).unwrap(), renamed);
    }
}
