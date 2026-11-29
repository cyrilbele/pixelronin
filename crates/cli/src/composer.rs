use crate::{done, machine::Machine, Reply};
use anyhow::{ensure, Context, Result};
use clap::{Subcommand, ValueEnum};
use pixelronin_kit::{
    composer::{self as lib, midi::Midi, sample::Wave, Library},
    studio::{Changes, Session},
    workspace,
};
use serde_json::json;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};
#[derive(Clone, ValueEnum)]
pub enum Kind {
    Song,
    Effect,
}
#[derive(Subcommand)]
pub enum Action {
    /// List songs, effects, samples, stable commands and reserved hardware voices.
    List,
    /// Export the complete editable WDoc library as JSON.
    Get {
        #[arg(long)]
        out: PathBuf,
    },
    /// Apply a complete library, including notes, arrangements, layers, envelopes and reservations.
    Set {
        file: PathBuf,
        #[arg(long)]
        if_version: Option<String>,
    },
    /// Create a named empty arrangement.
    NewSong {
        name: String,
        #[arg(long, default_value_t = 112)]
        bpm: u16,
    },
    /// Create a named effect on an available reserved voice.
    NewEffect { name: String },
    /// Rename a song or effect while keeping its C identifier and command.
    Rename {
        #[arg(value_enum)]
        kind: Kind,
        id: String,
        name: String,
    },
    /// Copy an arrangement or layered effect into a new library item.
    Duplicate {
        #[arg(value_enum)]
        kind: Kind,
        id: String,
        name: String,
    },
    /// Add a PCM WAV to the WDoc sample library.
    ImportWav {
        file: PathBuf,
        #[arg(long)]
        name: Option<String>,
        #[arg(long, default_value_t = 60)]
        root: u8,
    },
    /// Inspect MIDI channels, programs and peak polyphony before mapping.
    MidiInfo { file: PathBuf },
    /// Import MIDI. Example mapping: '{"1":[0,1],"10":[7]}' (zero-based chip voices).
    ImportMidi {
        file: PathBuf,
        #[arg(long)]
        name: String,
        #[arg(long)]
        map: String,
        /// Per-channel FM preset or sample ID as a JSON object.
        #[arg(long, default_value = "{}")]
        instruments: String,
        #[arg(long)]
        sample: Option<String>,
    },
    /// Render real stereo YM2610 output from the cartridge driver to a WAV file.
    Audition {
        #[arg(long)]
        song: Option<String>,
        #[arg(long)]
        effect: Option<String>,
        #[arg(long, default_value_t = 0)]
        effect_at_ms: u32,
        #[arg(long, default_value_t = 2000)]
        duration_ms: u32,
        #[arg(long)]
        out: PathBuf,
    },
}
fn diff(
    before: &pixelronin_core::archive::Files,
    after: &pixelronin_core::archive::Files,
) -> Changes {
    after
        .iter()
        .filter(|(k, v)| before.get(*k) != Some(*v))
        .map(|(k, v)| (k.clone(), Some(v.clone())))
        .collect()
}
pub fn run(root: &Path, action: Action) -> Result<Reply> {
    if let Action::MidiInfo { file } = &action {
        let midi = Midi::parse(&workspace::read_bounded(file, 10_000_000)?)?;
        return Ok(done(
            "audio",
            json!(midi.info),
            serde_json::to_string_pretty(&midi.info)?,
        ));
    }
    let cache = PathBuf::from(std::env::var_os("HOME").context("missing home directory")?)
        .join("Library/Caches/org.pixelronin.studio/Projects");
    let mut session = Session::open(root, &cache)?;
    let version = session.info()?.version.to_owned();
    let mut files = session.draft(&Changes::new())?;
    let before = files.clone();
    let mut library = if let Action::Set { file, if_version } = &action {
        ensure!(
            if_version.as_ref().is_none_or(|v| v == &version),
            "WDoc version has changed; read the current library before applying edits"
        );
        let replacement: Library =
            serde_json::from_slice(&workspace::read_bounded(file, 10_000_000)?)?;
        // An exported virtual starter library may refer to its bundled WAV before the first save.
        if !files.contains_key(lib::PATH)
            && !files.contains_key(pixelronin_kit::audio::SCORE_PATH)
            && replacement
                .samples
                .iter()
                .any(|s| !files.contains_key(&s.path))
        {
            lib::seed(&mut files)?;
        }
        replacement
    } else {
        lib::seed(&mut files)?
    };
    let mut write = true;
    match action {
        Action::List => write = false,
        Action::Get { out } => {
            workspace::write_atomic(&out, &serde_json::to_vec_pretty(&library)?)?;
            write = false;
        }
        Action::Set { .. } => {}
        Action::NewSong { name, bpm } => {
            let id = lib::unique(&name, library.songs.iter().map(|x| x.id.clone()));
            let voice = (0..7).find(|v| !library.reserved.contains(v));
            let mut s = lib::blank_song(&name, id, library.next_command(true)?, voice.unwrap_or(0));
            if voice.is_none() {
                s.tracks.clear();
            }
            s.bpm = bpm;
            library.songs.push(s);
        }
        Action::NewEffect { name } => {
            let id = lib::unique(&name, library.effects.iter().map(|x| x.id.clone()));
            let mut layers = vec![];
            if let Some(&v) = library
                .reserved
                .iter()
                .find(|v| **v < 7 || !library.samples.is_empty())
            {
                let mut layer = lib::Layer::new("Layer 1", v);
                if v >= 7 {
                    layer.sample = Some(library.samples[0].id.clone());
                }
                layers.push(layer);
            }
            library.effects.push(lib::Effect {
                id,
                name,
                command: library.next_command(false)?,
                priority: 1,
                instances: 1,
                layers,
            });
        }
        Action::Rename { kind, id, name } => match kind {
            Kind::Song => {
                library
                    .songs
                    .iter_mut()
                    .find(|x| x.id == id)
                    .context("unknown song")?
                    .name = name
            }
            Kind::Effect => {
                library
                    .effects
                    .iter_mut()
                    .find(|x| x.id == id)
                    .context("unknown effect")?
                    .name = name
            }
        },
        Action::Duplicate { kind, id, name } => match kind {
            Kind::Song => {
                let mut s = library
                    .songs
                    .iter()
                    .find(|x| x.id == id)
                    .context("unknown song")?
                    .clone();
                s.id = lib::unique(&name, library.songs.iter().map(|x| x.id.clone()));
                s.name = name;
                s.command = library.next_command(true)?;
                library.songs.push(s);
            }
            Kind::Effect => {
                let mut e = library
                    .effects
                    .iter()
                    .find(|x| x.id == id)
                    .context("unknown effect")?
                    .clone();
                e.id = lib::unique(&name, library.effects.iter().map(|x| x.id.clone()));
                e.name = name;
                e.command = library.next_command(false)?;
                library.effects.push(e);
            }
        },
        Action::ImportWav { file, name, root } => {
            let wav = workspace::read_bounded(&file, 10_000_000)?;
            Wave::parse(&wav)?;
            let name = name.unwrap_or_else(|| {
                file.file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into()
            });
            let id = lib::unique(&name, library.samples.iter().map(|s| s.id.clone()));
            let path = format!("assets/samples/{id}.wav");
            ensure!(
                !files.contains_key(&path),
                "sample path is already occupied"
            );
            files.insert(path.clone(), wav);
            library.samples.push(lib::Sample {
                id,
                name,
                path,
                root,
                edit: Default::default(),
            });
        }
        Action::ImportMidi {
            file,
            name,
            map,
            instruments,
            sample,
        } => {
            let mapping: BTreeMap<u8, Vec<u8>> =
                serde_json::from_str(&map).context("invalid MIDI channel map")?;
            let mid = Midi::parse(&workspace::read_bounded(&file, 10_000_000)?)?;
            library.songs.push(mid.song(
                &library,
                &name,
                &mapping,
                sample.as_deref(),
                &serde_json::from_str(&instruments).context("invalid MIDI instruments")?,
            )?);
        }
        Action::Audition {
            song,
            effect,
            duration_ms,
            effect_at_ms,
            out,
        } => {
            ensure!(
                (1..=120_000).contains(&duration_ms) && effect_at_ms < duration_ms,
                "audition must run for 1–120,000 ms and include the effect onset"
            );
            let song = song
                .map(|id| {
                    library
                        .songs
                        .iter()
                        .find(|x| x.id == id)
                        .map(|s| s.command)
                        .context("unknown song")
                })
                .transpose()?;
            let effect = effect
                .map(|id| {
                    library
                        .effects
                        .iter()
                        .find(|x| x.id == id)
                        .map(|s| s.command)
                        .context("unknown effect")
                })
                .transpose()?;
            ensure!(
                song.is_some() || effect.is_some(),
                "choose a song or an effect"
            );
            library.store(&mut files)?;
            let build = session.audition(&diff(&before, &files))?;
            let mut m = Machine::new(&std::fs::read(build.package)?)?;
            for _ in 0..12 {
                m.step(0)?;
            }
            if let Some(cmd) = song {
                m.sound_command(cmd)?;
                if effect.is_some() && effect_at_ms == 0 {
                    // Let the Z80 read the song latch before triggering the effect at sample zero.
                    m.step(0)?;
                }
            }
            let want = (u64::from(duration_ms) * 55556 / 1000) as usize;
            let mut pcm = vec![];
            let mut fired = false;
            while pcm.len() / 2 < want {
                if !fired && pcm.len() / 2 >= ((u64::from(effect_at_ms) * 55556 / 1000) as usize) {
                    if let Some(cmd) = effect {
                        m.sound_command(cmd)?;
                    }
                    fired = true;
                }
                m.step(0)?;
                pcm.extend(m.sound()?);
            }
            pcm.truncate(want * 2);
            let peak = pcm.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
            let bytes = (pcm.len() * 2) as u32;
            let mut wav = Vec::with_capacity(bytes as usize + 44);
            wav.extend(b"RIFF");
            wav.extend((36 + bytes).to_le_bytes());
            wav.extend(b"WAVEfmt ");
            wav.extend(16u32.to_le_bytes());
            wav.extend(1u16.to_le_bytes());
            wav.extend(2u16.to_le_bytes());
            wav.extend(55556u32.to_le_bytes());
            wav.extend((55556u32 * 4).to_le_bytes());
            wav.extend(4u16.to_le_bytes());
            wav.extend(16u16.to_le_bytes());
            wav.extend(b"data");
            wav.extend(bytes.to_le_bytes());
            for n in pcm {
                wav.extend(n.to_le_bytes());
            }
            workspace::write_atomic(&out, &wav)?;
            return Ok(done(
                "audio",
                json!({"path":out,"sample_rate":55556,"frames":want,"peak":peak}),
                format!("Rendered {} ms to {}", duration_ms, out.display()),
            ));
        }
        Action::MidiInfo { .. } => unreachable!(),
    }
    if write {
        library.store(&mut files)?;
        session.save(&version, &diff(&before, &files))?;
    }
    let text = summary(&library);
    Ok(done(
        "audio",
        json!({"library":library,"version":session.info()?.version,"revision":session.info()?.revision}),
        text,
    ))
}
fn summary(lib: &Library) -> String {
    let mut lines = vec![format!(
        "Reserved for effects: {}",
        lib.reserved
            .iter()
            .map(|&v| lib::VOICES[v as usize])
            .collect::<Vec<_>>()
            .join(", ")
    )];
    for s in &lib.songs {
        lines.push(format!(
            "Song  {}  [{}]  {} BPM  {} blocks  0x{:02X}",
            s.name,
            s.id,
            s.bpm,
            s.order.len(),
            s.command
        ));
    }
    for e in &lib.effects {
        lines.push(format!(
            "Effect  {}  [{}]  {} layers  0x{:02X}",
            e.name,
            e.id,
            e.layers.len(),
            e.command
        ));
    }
    for s in &lib.samples {
        lines.push(format!("Sample  {}  [{}]  {}", s.name, s.id, s.path));
    }
    lines.join("\n")
}
