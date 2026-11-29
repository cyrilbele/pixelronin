//! Lower the arrangement to timed YM2610 register streams and a block-aligned V ROM.
use super::{
    sample::{self, Wave},
    *,
};
use std::{collections::BTreeMap, fmt::Write};
pub const DRIVER: &str = include_str!("../../../../sdk/audio/library-driver.s");
const TICK_MS: f64 = 4.032;
pub struct Sound {
    pub assembly: String,
    pub samples: Vec<u8>,
    pub header: String,
}
#[derive(Clone, Copy)]
struct Region {
    start: u16,
    end: u16,
    root: u8,
    repeat: bool,
}
struct Bank<'a> {
    files: &'a Files,
    library: &'a Library,
    bytes: Vec<u8>,
    regions: BTreeMap<(String, bool, Cut), Region>,
}
impl Bank<'_> {
    fn region(
        &mut self,
        id: &Option<String>,
        voice: u8,
        edit: Option<&Cut>,
    ) -> Result<Option<Region>> {
        let Some(id) = id else { return Ok(None) };
        let s = self
            .library
            .samples
            .iter()
            .find(|s| s.id == *id)
            .context("unknown sample")?;
        let cut = edit.unwrap_or(&s.edit);
        let delta = voice == 13;
        ensure!(delta || !cut.repeat, "ADPCM-A samples are one-shot");
        let key = (id.clone(), delta, cut.clone());
        if let Some(r) = self.regions.get(&key) {
            return Ok(Some(*r));
        }
        let wave = Wave::parse(&self.files[&s.path])?;
        let data = wave.encode(cut, delta, 0x80000 - self.bytes.len())?;
        let start = self.bytes.len() / 256;
        self.bytes.extend(data);
        let r = Region {
            start: start as u16,
            end: (self.bytes.len() / 256 - 1) as u16,
            root: s.root,
            repeat: cut.repeat,
        };
        self.regions.insert(key, r);
        Ok(Some(r))
    }
}
#[derive(Default)]
struct Seq(Vec<u8>);
impl Seq {
    fn write(&mut self, bank: u8, r: u8, v: u8) {
        self.0.extend([5 + bank, r, v]);
    }
    fn wait(&mut self, mut ticks: u32) {
        while ticks > 0 {
            let n = ticks.min(255);
            self.0.extend([1, n as u8]);
            ticks -= n;
        }
    }
    fn emit(&mut self, asm: &mut String) {
        for line in self.0.chunks(24) {
            asm.push_str("    .db ");
            for (i, b) in line.iter().enumerate() {
                if i > 0 {
                    asm.push(',')
                }
                write!(asm, "{b}").unwrap();
            }
            asm.push('\n');
        }
        self.0.clear();
    }
}
fn fm(v: u8) -> (u8, u8) {
    (v / 2, 1 + v % 2)
}
fn key(v: u8) -> u8 {
    let (b, c) = fm(v);
    b * 4 + c
}
fn off(s: &mut Seq, v: u8) {
    match v {
        0..=3 => s.write(0, 0x28, key(v)),
        4..=6 => s.write(0, 8 + v - 4, 0),
        7..=12 => s.write(1, 0, 0x80 | (1 << (v - 7))),
        _ => s.write(0, 0x10, 1),
    }
}
fn stereo(p: u8) -> u8 {
    (if p & 1 != 0 { 0x80 } else { 0 }) | (if p & 2 != 0 { 0x40 } else { 0 })
}
fn patch(s: &mut Seq, v: u8, i: &Instrument, r: Option<Region>) {
    if v < 4 {
        let (bank, c) = fm(v);
        s.write(bank, 0xb0 + c, i.feedback * 8 + i.algorithm);
        s.write(bank, 0xb4 + c, stereo(i.pan));
        for (op, offset) in i.operators.iter().zip([0, 8, 4, 12]) {
            let n = c + offset;
            s.write(bank, 0x30 + n, op.multiple);
            s.write(bank, 0x50 + n, i.attack);
            s.write(bank, 0x60 + n, 8);
            s.write(bank, 0x70 + n, 2);
            s.write(bank, 0x80 + n, 0x30 | i.release);
        }
    } else if v < 7 {
        let bit = 1u8 << (v - 4);
        let bits = match i.ssg.unwrap_or(SsgMode::Tone) {
            SsgMode::Tone => bit << 3,
            SsgMode::Noise => bit,
            SsgMode::ToneNoise => 0,
        };
        s.0.extend([7, !(bit | bit << 3), bits]);
    } else if let Some(r) = r {
        let (lo, hi) = (r.start.to_le_bytes(), r.end.to_le_bytes());
        if v == 13 {
            for (reg, val) in [
                (0x11, stereo(i.pan)),
                (0x12, lo[0]),
                (0x13, lo[1]),
                (0x14, hi[0]),
                (0x15, hi[1]),
            ] {
                s.write(0, reg, val);
            }
        } else {
            let c = v - 7;
            for (reg, val) in [(0x10, lo[0]), (0x18, lo[1]), (0x20, hi[0]), (0x28, hi[1])] {
                s.write(1, reg + c, val);
            }
        }
    }
}
fn volume(s: &mut Seq, v: u8, i: &Instrument, velocity: u8) {
    let level = u32::from(i.volume) * u32::from(velocity); // 0..12,700
    match v {
        0..=3 => {
            let (bank, c) = fm(v);
            let carriers = [8, 8, 8, 8, 10, 14, 14, 15][i.algorithm as usize];
            for (n, (op, offset)) in i.operators.iter().zip([0, 8, 4, 12]).enumerate() {
                let attenuation = if carriers & (1 << n) != 0 {
                    if level == 0 {
                        127
                    } else {
                        (-20. * (level as f64 / 12700.).log10() / 0.75).round() as u8
                    }
                } else {
                    (100 - i.brightness) / 3
                };
                s.write(
                    bank,
                    0x40 + c + offset,
                    op.level.saturating_add(attenuation).min(127),
                );
            }
        }
        4..=6 => s.write(0, 8 + v - 4, ((level * 15 + 6350) / 12700) as u8),
        7..=12 => s.write(
            1,
            8 + v - 7,
            stereo(i.pan) | ((level * 31 + 6350) / 12700) as u8,
        ),
        _ => s.write(0, 0x1b, ((level * 255 + 6350) / 12700) as u8),
    }
}
fn pitch(s: &mut Seq, v: u8, n: f64, r: Option<Region>) {
    let hz = 440. * 2f64.powf((n - 69.) / 12.);
    match v {
        0..=3 => {
            let (bank, c) = fm(v);
            let mut block = 0;
            let mut fnum = hz * 144. * 2f64.powi(21) / 8_000_000.;
            while block < 7 && fnum > 2047. {
                fnum *= 0.5;
                block += 1;
            }
            let fnum = fnum.round().clamp(1., 2047.) as u16;
            s.write(bank, 0xa4 + c, (block << 3) | (fnum >> 8) as u8);
            s.write(bank, 0xa0 + c, fnum as u8);
        }
        4..=6 => {
            let val = (125000. / hz).round().clamp(1., 4095.) as u16;
            let c = (v - 4) * 2;
            s.write(0, c, val as u8);
            s.write(0, c + 1, (val >> 8) as u8);
        }
        13 => {
            let val = ((sample::RATE as f64 * 65536. / (8_000_000. / 144.))
                * 2f64.powf((n - f64::from(r.unwrap().root)) / 12.))
            .round()
            .clamp(1., 65535.) as u16;
            s.write(0, 0x19, val as u8);
            s.write(0, 0x1a, (val >> 8) as u8);
        }
        _ => {}
    }
}
fn note(s: &mut Seq, v: u8, i: &Instrument, n: u8, velocity: u8, r: Option<Region>) {
    off(s, v);
    pitch(s, v, f64::from(n), r);
    volume(s, v, i, velocity);
    match v {
        0..=3 => s.write(0, 0x28, 0xf0 | key(v)),
        7..=12 => s.write(1, 0, 1 << (v - 7)),
        13 => s.write(0, 0x10, if r.unwrap().repeat { 0xb0 } else { 0xa0 }),
        _ => {}
    }
}
fn ticks(ms: f64) -> u32 {
    (ms / TICK_MS).round() as u32
}
fn member(asm: &mut String, v: u8, label: &str) {
    writeln!(asm, "    .db {v}\n    .dw {label}").unwrap();
}
fn curve(l: &Layer, f: f64) -> (f64, u8) {
    let p = l
        .envelope
        .windows(2)
        .find(|p| f <= f64::from(p[1].at))
        .unwrap_or(&l.envelope[l.envelope.len() - 2..]);
    let mix = ((f - f64::from(p[0].at)) / f64::from(p[1].at - p[0].at)).clamp(0., 1.);
    let lerp = |a: f64, b: f64| a + (b - a) * mix;
    (
        f64::from(l.pitch) + lerp(f64::from(p[0].pitch), f64::from(p[1].pitch)),
        (lerp(f64::from(p[0].volume), f64::from(p[1].volume)) * 1.27).round() as u8,
    )
}
pub fn compile(lib: &Library, files: &Files) -> Result<Sound> {
    lib.validate(files)?;
    let mut bank = Bank {
        files,
        library: lib,
        bytes: vec![],
        regions: BTreeMap::new(),
    };
    let mut asm = format!(
        "AUTO_COMMAND = {}\nFIRST_SONG = {}\nNOISE_PERIOD = {}\n{DRIVER}\n",
        lib.startup.unwrap_or(0),
        lib.songs.first().map_or(0, |s| s.command),
        lib.noise_period.unwrap_or(16)
    );
    let mut header =
        String::from("#ifndef PR_AUDIO_H\n#define PR_AUDIO_H\n#include \"pixelronin.h\"\n");
    let mut seq = Seq::default();
    asm.push_str("off_table:\n");
    for v in 0..14 {
        writeln!(asm, "    .dw off_{v}").unwrap();
    }
    for v in 0..14 {
        writeln!(asm, "off_{v}:").unwrap();
        off(&mut seq, v);
        seq.0.push(0);
        seq.emit(&mut asm);
    }
    asm.push_str("commands:\n");
    for cmd in 64..224 {
        if lib.songs.iter().any(|s| s.command == cmd)
            || lib.effects.iter().any(|e| e.command == cmd)
        {
            writeln!(asm, "    .dw cmd_{cmd}").unwrap();
        } else {
            asm.push_str("    .dw 0\n");
        }
    }
    for song in &lib.songs {
        let c = song.command;
        writeln!(
            header,
            "#define PR_SONG_{} {c}u",
            song.id.to_ascii_uppercase()
        )
        .unwrap();
        writeln!(asm, "cmd_{c}: .db 0,1\n    .dw voices_{c}\nvoices_{c}:").unwrap();
        for t in &song.tracks {
            member(&mut asm, t.voice, &format!("track_{c}_{}", t.voice));
        }
        asm.push_str("    .db 255\n");
        for t in &song.tracks {
            let v = t.voice;
            let r = bank.region(&t.sample, v, None)?;
            writeln!(asm, "track_{c}_{v}:").unwrap();
            patch(&mut seq, v, &t.instrument, r);
            seq.emit(&mut asm);
            writeln!(asm, "loop_{c}_{v}:").unwrap();
            for id in &song.order {
                writeln!(asm, "    .db 3\n    .dw pat_{c}_{v}_{id}").unwrap();
            }
            if song.looped {
                writeln!(asm, "    .db 2\n    .dw loop_{c}_{v}").unwrap();
            } else {
                off(&mut seq, v);
                seq.0.push(0);
                seq.emit(&mut asm);
            }
            for p in &song.patterns {
                writeln!(asm, "pat_{c}_{v}_{}:", p.id).unwrap();
                let mut notes: Vec<_> = p.notes.iter().filter(|n| n.voice == v).collect();
                notes.sort_by_key(|n| n.step);
                let time = |step| ticks(f64::from(step) * 15000. / f64::from(song.bpm));
                let mut at = 0;
                for n in notes {
                    seq.wait(time(n.step) - at);
                    note(&mut seq, v, &t.instrument, n.pitch, n.velocity, r);
                    at = time(n.step + n.length);
                    seq.wait(at - time(n.step));
                    if !(7..13).contains(&v) {
                        off(&mut seq, v);
                    }
                }
                seq.wait(time(p.length(song.beats)) - at);
                seq.0.push(4);
                seq.emit(&mut asm);
            }
            ensure!(
                asm.len() < 350_000,
                "music and effects exceed the fixed Z80 ROM window"
            );
        }
    }
    for fx in &lib.effects {
        let c = fx.command;
        writeln!(
            header,
            "#define PR_EFFECT_{} {c}u",
            fx.id.to_ascii_uppercase()
        )
        .unwrap();
        let variants = lib.variants(fx)?;
        writeln!(asm, "cmd_{c}: .db {},{}", fx.priority + 1, variants.len()).unwrap();
        for n in 0..variants.len() {
            writeln!(asm, "    .dw fx_{c}_{n}").unwrap();
        }
        for (n, voices) in variants.iter().enumerate() {
            writeln!(asm, "fx_{c}_{n}:").unwrap();
            for v in voices {
                member(&mut asm, *v, &format!("layer_{c}_{n}_{v}"));
            }
            asm.push_str("    .db 255\n");
            for (l, &v) in fx.layers.iter().zip(voices) {
                let r = bank.region(&l.sample, v, Some(&l.cut))?;
                writeln!(asm, "layer_{c}_{n}_{v}:").unwrap();
                seq.wait(ticks(f64::from(l.offset_ms)));
                patch(&mut seq, v, &l.instrument, r);
                let (p, vol) = curve(l, 0.);
                note(
                    &mut seq,
                    v,
                    &l.instrument,
                    p.round().clamp(0., 127.) as u8,
                    vol,
                    r,
                );
                let duration = ticks(f64::from(l.duration_ms)).max(1);
                let mut at = 0;
                if v < 7 {
                    for tick in (4..duration).step_by(4) {
                        seq.wait(tick - at);
                        at = tick;
                        let (p, vol) = curve(l, 100. * f64::from(tick) / f64::from(duration));
                        pitch(&mut seq, v, p, r);
                        volume(&mut seq, v, &l.instrument, vol);
                    }
                }
                seq.wait(duration - at);
                off(&mut seq, v);
                seq.0.push(0);
                seq.emit(&mut asm);
                ensure!(
                    asm.len() < 350_000,
                    "music and effects exceed the fixed Z80 ROM window"
                );
            }
        }
    }
    header.push_str("#endif\n");
    Ok(Sound {
        assembly: asm,
        samples: bank.bytes,
        header,
    })
}
