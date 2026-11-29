//! Compile an optional project score into the cartridge's Z80/YM2610 sound ROM.
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use std::fmt::Write;

pub const SCORE_PATH: &str = "assets/audio.json";
pub const DRIVER: &str = include_str!("../../../sdk/audio/sequencer.s");
// Timer B counts 14 × 16 × 24 operators × prescale 6 periods of the 8 MHz YM2610 clock.
const TICK_SECONDS: f64 = 0.004032;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Voice {
    pub volume: u8,
    pub steps: Vec<Option<u8>>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Effect {
    pub note: u8,
    pub volume: u8,
    pub duration_ms: u16,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Score {
    pub schema: u8,
    pub bpm: u16,
    pub music_enabled: bool,
    pub looped: bool,
    pub voices: [Voice; 2],
    pub effects: [Effect; 3],
}

impl Default for Score {
    fn default() -> Self {
        serde_json::from_str(include_str!("../../../sdk/audio/starting-score.json"))
            .expect("valid built-in score")
    }
}

impl Score {
    pub fn read(bytes: &[u8]) -> Result<Self> {
        let score: Self = serde_json::from_slice(bytes)?;
        ensure!(score.schema == 1, "unsupported score version");
        ensure!((40..=300).contains(&score.bpm), "tempo must be 40–300 BPM");
        let len = score.voices[0].steps.len();
        ensure!((1..=64).contains(&len), "choose 1–64 sixteenth-note steps");
        for voice in &score.voices {
            ensure!(
                voice.steps.len() == len,
                "both voices need the same number of steps"
            );
            ensure!(voice.volume <= 15, "voice volume must be 0–15");
            ensure!(
                voice.steps.iter().flatten().all(|n| (24..=96).contains(n)),
                "music notes must be MIDI 24–96 (C1–C7)"
            );
        }
        for fx in &score.effects {
            ensure!(
                (24..=96).contains(&fx.note) && fx.volume <= 15,
                "invalid sound effect note or volume"
            );
            ensure!(
                (20..=960).contains(&fx.duration_ms),
                "sound effect decay must be 20–960 ms"
            );
        }
        Ok(score)
    }

    pub fn assembly(&self) -> String {
        // A phase accumulator keeps the average tempo independent of timer tick quantization.
        let increment = (65536.0 * TICK_SECONDS * f64::from(self.bpm) / 15.0).round() as u16;
        let mut text = format!(
            "PHASE_INCREMENT = {increment}\nSTEP_COUNT = {}\nAUTO_START = {}\nLOOP_SONG = {}\n{DRIVER}\n",
            self.voices[0].steps.len(), u8::from(self.music_enabled), u8::from(self.looped)
        );
        for (i, fx) in self.effects.iter().enumerate() {
            let p = period(fx.note);
            let ticks = (f64::from(fx.duration_ms) / (1000.0 * TICK_SECONDS)).round() as u16;
            writeln!(text, "fx_{i}: .db {}, {}, {}", p & 255, p >> 8, ticks).unwrap();
            // A tick-indexed table also represents decays shorter than one tick per volume level.
            for elapsed in 0..=ticks {
                let level = (u16::from(fx.volume) * (ticks - elapsed)).div_ceil(ticks);
                writeln!(text, "    .db {level}").unwrap();
            }
        }
        text.push_str("song:\n");
        for index in 0..self.voices[0].steps.len() {
            for voice in &self.voices {
                let (p, volume) = match voice.steps[index] {
                    Some(note) => (period(note), voice.volume),
                    None => (1, 0),
                };
                writeln!(text, "    .db {}, {}, {}", p & 255, p >> 8, volume).unwrap();
            }
        }
        text
    }
}

fn period(note: u8) -> u16 {
    let hz = 440.0 * 2.0_f64.powf((f64::from(note) - 69.0) / 12.0);
    (125000.0 / hz).round().clamp(1.0, 4095.0) as u16
}
