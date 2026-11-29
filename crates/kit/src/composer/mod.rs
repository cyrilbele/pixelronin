//! The same WDoc instrument library drives Studio, the CLI and the cartridge.
pub mod chip;
pub mod midi;
pub mod sample;
use crate::audio::{Score, SCORE_PATH};
use anyhow::{ensure, Context, Result};
use pixelronin_core::archive::Files;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const PATH: &str = "assets/audio-library.json";
pub const VOICES: [&str; 14] = [
    "FM1", "FM2", "FM3", "FM4", "SSG1", "SSG2", "SSG3", "A1", "A2", "A3", "A4", "A5", "A6", "B1",
];

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Library {
    pub schema: u8,
    pub noise_period: Option<u8>,
    pub reserved: Vec<u8>,
    pub startup: Option<u8>,
    pub songs: Vec<Song>,
    pub effects: Vec<Effect>,
    pub samples: Vec<Sample>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Song {
    pub id: String,
    pub name: String,
    pub command: u8,
    pub bpm: u16,
    pub beats: u8,
    pub looped: bool,
    pub tracks: Vec<Track>,
    pub patterns: Vec<Pattern>,
    pub order: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Track {
    pub name: String,
    pub voice: u8,
    pub instrument: Instrument,
    pub sample: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Instrument {
    pub preset: String,
    pub volume: u8,
    pub pan: u8,
    pub algorithm: u8,
    pub feedback: u8,
    pub brightness: u8,
    pub attack: u8,
    pub release: u8,
    pub operators: [Operator; 4],
    pub ssg: Option<SsgMode>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum SsgMode {
    Tone,
    Noise,
    ToneNoise,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Operator {
    pub multiple: u8,
    pub level: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pattern {
    pub id: String,
    pub name: String,
    pub bars: u8,
    pub steps: Option<u16>,
    pub notes: Vec<Note>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Note {
    pub voice: u8,
    pub step: u16,
    pub length: u16,
    pub pitch: u8,
    pub velocity: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sample {
    pub id: String,
    pub name: String,
    pub path: String,
    pub root: u8,
    pub edit: Cut,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cut {
    pub start_ms: u32,
    pub end_ms: Option<u32>,
    pub fade_in_ms: u32,
    pub fade_out_ms: u32,
    pub normalize: bool,
    pub repeat: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Effect {
    pub id: String,
    pub name: String,
    pub command: u8,
    pub priority: u8,
    pub instances: u8,
    pub layers: Vec<Layer>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layer {
    pub name: String,
    pub voice: u8,
    pub offset_ms: u16,
    pub duration_ms: u16,
    pub pitch: u8,
    pub instrument: Instrument,
    pub sample: Option<String>,
    pub cut: Cut,
    pub envelope: Vec<Point>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Point {
    pub at: u8,
    pub pitch: i8,
    pub volume: u8,
}

fn name_ok(name: &str) -> bool {
    !name.trim().is_empty() && name.len() <= 64 && !name.chars().any(char::is_control)
}
pub fn slug(name: &str) -> String {
    let mut id = name
        .to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("_");
    if !id.starts_with(|c: char| c.is_ascii_lowercase()) {
        id.insert_str(0, "item_");
    }
    id.truncate(48);
    id
}
pub fn unique(name: &str, taken: impl Iterator<Item = String>) -> String {
    let used: BTreeSet<_> = taken.collect();
    let base = slug(name);
    if !used.contains(&base) {
        return base;
    }
    (2..)
        .map(|i| format!("{base}_{i}"))
        .find(|id| !used.contains(id))
        .unwrap()
}
pub fn blank_song(name: &str, id: String, command: u8, voice: u8) -> Song {
    Song {
        id,
        name: name.into(),
        command,
        bpm: 112,
        beats: 4,
        looped: true,
        tracks: vec![Track::new("Lead", voice)],
        patterns: vec![Pattern {
            id: "theme".into(),
            name: "Theme".into(),
            bars: 1,
            steps: None,
            notes: vec![],
        }],
        order: vec!["theme".into()],
    }
}
pub fn presets() -> &'static std::collections::BTreeMap<String, Instrument> {
    static BANK: std::sync::OnceLock<std::collections::BTreeMap<String, Instrument>> =
        std::sync::OnceLock::new();
    BANK.get_or_init(|| {
        serde_json::from_str(include_str!("../../../../sdk/audio/presets.json"))
            .expect("valid factory presets")
    })
}
impl Instrument {
    pub fn lead() -> Self {
        presets()["Silk lead"].clone()
    }
    fn validate(&self, voice: u8) -> Result<()> {
        ensure!(
            name_ok(&self.preset)
                && self.volume <= 100
                && (1..=3).contains(&self.pan)
                && self.algorithm < 8
                && self.feedback < 8
                && self.brightness <= 100
                && self.attack < 32
                && self.release < 16
                && self
                    .operators
                    .iter()
                    .all(|o| o.multiple < 16 && o.level < 128),
            "invalid instrument parameters"
        );
        ensure!(
            !(4..7).contains(&voice) || self.pan == 3,
            "SSG output is shared mono"
        );
        Ok(())
    }
}
impl Track {
    pub fn new(name: &str, voice: u8) -> Self {
        Self {
            name: name.into(),
            voice,
            instrument: Instrument::lead(),
            sample: None,
        }
    }
}
impl Layer {
    pub fn new(name: &str, voice: u8) -> Self {
        Self {
            name: name.into(),
            voice,
            offset_ms: 0,
            duration_ms: 210,
            pitch: 69,
            instrument: Instrument::lead(),
            sample: None,
            cut: Cut::default(),
            envelope: vec![
                Point {
                    at: 0,
                    pitch: 0,
                    volume: 100,
                },
                Point {
                    at: 100,
                    pitch: 0,
                    volume: 0,
                },
            ],
        }
    }
}
fn ids<'a>(items: impl Iterator<Item = (&'a String, &'a String)>) -> Result<()> {
    let mut seen = BTreeSet::new();
    for (id, name) in items {
        ensure!(
            name_ok(name)
                && !id.is_empty()
                && id.len() <= 64
                && id.as_bytes()[0].is_ascii_lowercase()
                && id
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
                && seen.insert(id),
            "invalid or duplicate identifier {id:?} or display name"
        );
    }
    Ok(())
}
pub fn family(v: u8) -> u8 {
    match v {
        0..=3 => 0,
        4..=6 => 1,
        7..=12 => 2,
        _ => 3,
    }
}
impl Library {
    pub fn read(files: &Files) -> Result<Self> {
        let lib: Self = serde_json::from_slice(files.get(PATH).context("missing audio library")?)
            .context(PATH)?;
        lib.validate(files)?;
        Ok(lib)
    }
    pub fn store(&self, files: &mut Files) -> Result<()> {
        self.validate(files)?;
        let mut data = serde_json::to_vec_pretty(self)?;
        data.push(b'\n');
        files.insert(PATH.into(), data);
        Ok(())
    }
    pub fn next_command(&self, song: bool) -> Result<u8> {
        let (range, used): (std::ops::RangeInclusive<u8>, Vec<u8>) = if song {
            (64..=127, self.songs.iter().map(|s| s.command).collect())
        } else {
            (128..=223, self.effects.iter().map(|e| e.command).collect())
        };
        range
            .into_iter()
            .find(|v| !used.contains(v))
            .context("sound command slots are full")
    }
    pub fn validate(&self, files: &Files) -> Result<()> {
        ensure!(
            self.schema == 1
                && self.songs.len() <= 64
                && self.effects.len() <= 96
                && self.samples.len() <= 128,
            "unsupported library schema or library exceeds capacity"
        );
        ids(self.songs.iter().map(|s| (&s.id, &s.name)))?;
        ids(self.effects.iter().map(|e| (&e.id, &e.name)))?;
        ids(self.samples.iter().map(|s| (&s.id, &s.name)))?;
        ensure!(
            self.noise_period.is_none_or(|n| (1..=31).contains(&n)),
            "SSG noise period must be 1–31"
        );
        let reserved: BTreeSet<_> = self.reserved.iter().copied().collect();
        ensure!(
            reserved.len() == self.reserved.len() && reserved.iter().all(|v| *v < 14),
            "invalid reserved voice list"
        );
        ensure!(
            self.startup
                .is_none_or(|c| self.songs.iter().any(|s| s.command == c)),
            "startup song is missing"
        );
        let mut commands = BTreeSet::new();
        let mut waves = std::collections::BTreeMap::new();
        for s in &self.samples {
            ensure!(
                s.path == format!("assets/samples/{}.wav", s.id) && s.root <= 127,
                "invalid sample path or root note"
            );
            let wav = sample::Wave::parse(
                files
                    .get(&s.path)
                    .with_context(|| format!("missing {}", s.path))?,
            )?;
            wav.bounds(&s.edit)?;
            waves.insert(s.id.as_str(), wav);
        }
        let check_voice = |voice: u8, sample: &Option<String>, inst: &Instrument| -> Result<()> {
            ensure!(voice < 14, "invalid YM2610 voice");
            ensure!(
                if voice >= 7 {
                    sample
                        .as_ref()
                        .is_some_and(|id| waves.contains_key(id.as_str()))
                } else {
                    sample.is_none()
                },
                "{} needs a compatible instrument or WAV sample",
                VOICES[voice as usize]
            );
            inst.validate(voice)
        };
        for s in &self.songs {
            ensure!(
                (64..128).contains(&s.command) && commands.insert(s.command),
                "invalid or duplicate song command"
            );
            ensure!(
                (40..=300).contains(&s.bpm) && (1..=12).contains(&s.beats),
                "tempo must be 40–300 BPM and meter 1–12 quarter notes"
            );
            ensure!(
                !s.patterns.is_empty()
                    && s.patterns.len() <= 64
                    && !s.order.is_empty()
                    && s.order.len() <= 128,
                "use 1–64 patterns and 1–128 arrangement blocks"
            );
            ids(s.patterns.iter().map(|p| (&p.id, &p.name)))?;
            ensure!(
                s.order
                    .iter()
                    .all(|id| s.patterns.iter().any(|p| p.id == *id)),
                "unknown arrangement block"
            );
            let mut used = BTreeSet::new();
            for t in &s.tracks {
                check_voice(t.voice, &t.sample, &t.instrument)?;
                ensure!(
                    !(7..13).contains(&t.voice)
                        || !self
                            .samples
                            .iter()
                            .any(|s| Some(&s.id) == t.sample.as_ref() && s.edit.repeat),
                    "ADPCM-A has no hardware repeat"
                );
                ensure!(
                    name_ok(&t.name) && used.insert(t.voice) && !reserved.contains(&t.voice),
                    "{} is shared or reserved for effects",
                    VOICES[t.voice as usize]
                );
            }
            for p in &s.patterns {
                ensure!(
                    (1..=64).contains(&p.bars) && p.notes.len() <= 8192,
                    "invalid pattern size"
                );
                let end = p.length(s.beats);
                ensure!(
                    end > 0 && end <= u16::from(p.bars) * u16::from(s.beats) * 4,
                    "invalid pattern length"
                );
                let mut ordered: Vec<_> = p.notes.iter().collect();
                ordered.sort_by_key(|n| (n.voice, n.step));
                let mut ends = [0u16; 14];
                for n in ordered {
                    ensure!(
                        used.contains(&n.voice)
                            && n.length > 0
                            && n.step.checked_add(n.length).is_some_and(|v| v <= end)
                            && n.pitch < 128
                            && n.velocity <= 127
                            && n.velocity > 0,
                        "note outside pattern or track in {}",
                        p.name
                    );
                    ensure!(
                        ends[n.voice as usize] <= n.step,
                        "overlapping notes on {} in {}. Assign chord notes to separate voices.",
                        VOICES[n.voice as usize],
                        p.name
                    );
                    ends[n.voice as usize] = n.step + n.length;
                }
            }
        }
        for e in &self.effects {
            ensure!(
                (128..224).contains(&e.command)
                    && commands.insert(e.command)
                    && e.priority <= 3
                    && (1..=6).contains(&e.instances),
                "invalid effect command, priority or instance count"
            );
            let mut used = BTreeSet::new();
            for l in &e.layers {
                check_voice(l.voice, &l.sample, &l.instrument)?;
                ensure!(
                    name_ok(&l.name) && reserved.contains(&l.voice) && used.insert(l.voice),
                    "each effect layer needs a distinct reserved voice"
                );
                ensure!(
                    l.duration_ms > 0
                        && l.duration_ms <= 30000
                        && l.offset_ms <= 30000
                        && l.pitch < 128,
                    "invalid layer duration, offset or pitch"
                );
                if let Some(id) = &l.sample {
                    waves[id.as_str()].bounds(&l.cut)?;
                    ensure!(
                        l.voice == 13 || !l.cut.repeat,
                        "ADPCM-A has no hardware repeat"
                    );
                }
                ensure!(
                    (2..=16).contains(&l.envelope.len())
                        && l.envelope[0].at == 0
                        && l.envelope.last().unwrap().at == 100
                        && l.envelope.windows(2).all(|p| p[0].at < p[1].at)
                        && l.envelope
                            .iter()
                            .all(|p| p.volume <= 100 && (-48..=48).contains(&p.pitch)),
                    "envelope must span 0–100%, with ascending points"
                );
            }
            self.variants(e)?;
        }
        Ok(())
    }
    /// Every simultaneous instance gets its own set of physical voices of matching families.
    pub fn variants(&self, e: &Effect) -> Result<Vec<Vec<u8>>> {
        let mut used: BTreeSet<u8> = e.layers.iter().map(|l| l.voice).collect();
        let mut result = vec![e.layers.iter().map(|l| l.voice).collect()];
        for _ in 1..e.instances {
            let mut voices = vec![];
            for l in &e.layers {
                let v = self
                    .reserved
                    .iter()
                    .find(|v| !used.contains(v) && family(**v) == family(l.voice))
                    .copied()
                    .with_context(|| {
                        format!(
                            "reserve more voices for {} simultaneous instances of {}",
                            e.instances, e.name
                        )
                    })?;
                used.insert(v);
                voices.push(v);
            }
            result.push(voices);
        }
        Ok(result)
    }
}
pub fn seed(files: &mut Files) -> Result<Library> {
    if files.contains_key(PATH) {
        return Library::read(files);
    }
    if let Some(data) = files.get(SCORE_PATH) {
        let old = Score::read(data)?;
        let mut song = blank_song("Project score", "project_score".into(), 64, 5);
        song.bpm = old.bpm;
        song.looped = old.looped;
        song.tracks = vec![Track::new("Melody", 5), Track::new("Bass", 6)];
        // A legacy sequence can end between bar lines.
        let steps = old.voices[0].steps.len();
        song.patterns[0].bars = steps.div_ceil(16) as u8;
        for (v, part) in old.voices.iter().enumerate() {
            song.tracks[v].instrument.volume = (u16::from(part.volume) * 100 / 15) as u8;
            for (i, n) in part.steps.iter().enumerate() {
                if let Some(pitch) = n {
                    song.patterns[0].notes.push(Note {
                        voice: 5 + v as u8,
                        step: i as u16,
                        length: 1,
                        pitch: *pitch,
                        velocity: 127,
                    });
                }
            }
        }
        song.patterns[0].steps = Some(steps as u16);
        let effects = ["Start", "Point", "Hit"]
            .iter()
            .enumerate()
            .map(|(i, name)| {
                let fx = &old.effects[i];
                let mut l = Layer::new(name, 4);
                l.pitch = fx.note;
                l.duration_ms = fx.duration_ms;
                l.instrument.volume = (u16::from(fx.volume) * 100 / 15) as u8;
                Effect {
                    id: slug(name),
                    name: name.to_string(),
                    command: 128 + i as u8,
                    priority: 1,
                    instances: 1,
                    layers: vec![l],
                }
            })
            .collect();
        return Ok(Library {
            schema: 1,
            noise_period: None,
            reserved: vec![4, 10, 11, 12],
            startup: old.music_enabled.then_some(64),
            songs: vec![song],
            effects,
            samples: vec![],
        });
    }
    let mut lib: Library =
        serde_json::from_str(include_str!("../../../../sdk/audio/studio-library.json"))?;
    let wav = include_bytes!("../../../../sdk/audio/studio-drum.wav");
    let original = lib.samples[0].id.clone();
    let mut id = original.clone();
    let mut candidate = lib.samples[0].path.clone();
    for n in 2.. {
        match files.get(&candidate) {
            Some(bytes) if bytes.as_slice() != wav => {
                id = format!("{original}_{n}");
                candidate = format!("assets/samples/{id}.wav");
            }
            Some(_) => break,
            None => {
                files.insert(candidate.clone(), wav.to_vec());
                break;
            }
        }
    }
    if id != original {
        lib.samples[0].id = id.clone();
        lib.samples[0].path = candidate;
        for slot in lib
            .songs
            .iter_mut()
            .flat_map(|s| &mut s.tracks)
            .map(|t| &mut t.sample)
            .chain(
                lib.effects
                    .iter_mut()
                    .flat_map(|e| &mut e.layers)
                    .map(|l| &mut l.sample),
            )
        {
            if slot.as_ref() == Some(&original) {
                *slot = Some(id.clone());
            }
        }
    }
    lib.validate(files)?;
    Ok(lib)
}
impl Pattern {
    pub fn length(&self, beats: u8) -> u16 {
        self.steps
            .unwrap_or(u16::from(self.bars) * u16::from(beats) * 4)
    }
}
