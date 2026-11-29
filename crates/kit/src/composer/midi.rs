//! Read Standard MIDI files and explicitly distribute polyphony over physical voices.
use super::*;
use anyhow::bail;
use std::collections::{BTreeMap, VecDeque};
#[derive(Serialize)]
pub struct Channel {
    pub channel: u8,
    pub notes: usize,
    pub polyphony: usize,
    pub program: u8,
}
#[derive(Serialize)]
pub struct Info {
    pub bpm: u16,
    pub beats: u8,
    pub channels: Vec<Channel>,
    pub steps: u16,
}
#[derive(Clone)]
struct Event {
    ch: u8,
    pitch: u8,
    velocity: u8,
    start: u32,
    end: u32,
}
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InstrumentMap {
    pub preset: Option<String>,
    pub sample: Option<String>,
}
pub struct Midi {
    pub info: Info,
    events: Vec<Event>,
}
struct Reader<'a> {
    buf: &'a [u8],
    at: usize,
}
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let end = self.at.checked_add(n).context("invalid MIDI length")?;
        let bytes = self.buf.get(self.at..end).context("truncated MIDI file")?;
        self.at = end;
        Ok(bytes)
    }
    fn byte(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }
    fn data(&mut self) -> Result<u8> {
        let b = self.byte()?;
        ensure!(b < 128, "invalid MIDI data byte");
        Ok(b)
    }
    fn number(&mut self) -> Result<u32> {
        let mut n = 0;
        for _ in 0..4 {
            let b = self.byte()?;
            n = n * 128 + u32::from(b & 127);
            if b < 128 {
                return Ok(n);
            }
        }
        bail!("invalid MIDI variable-length quantity")
    }
    fn chunk(&mut self, id: &[u8]) -> Result<&'a [u8]> {
        ensure!(self.take(4)? == id, "missing MIDI chunk");
        let n = u32::from_be_bytes(self.take(4)?.try_into()?);
        self.take(n as usize)
    }
}
impl Midi {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() <= 10_000_000, "MIDI exceeds 10 MB");
        let mut r = Reader { buf: bytes, at: 0 };
        let hdr = r.chunk(b"MThd")?;
        ensure!(hdr.len() >= 6, "short MIDI header");
        let field = |o: usize| u16::from_be_bytes([hdr[o], hdr[o + 1]]);
        let ppq = field(4);
        ensure!(
            field(0) <= 1 && (1..=256).contains(&field(2)) && (1..=32767).contains(&ppq),
            "use a format 0 or 1 MIDI file with PPQ timing"
        );
        let mut events = vec![];
        let mut tempo = None;
        let mut meter = None;
        let mut programs = [0u8; 16];
        let mut last = 0;
        for _ in 0..field(2) {
            let mut tr = Reader {
                buf: r.chunk(b"MTrk")?,
                at: 0,
            };
            let mut clock = 0u32;
            let mut running = 0;
            let mut on: BTreeMap<(u8, u8), VecDeque<(u32, u8)>> = BTreeMap::new();
            while tr.at < tr.buf.len() {
                clock = clock
                    .checked_add(tr.number()?)
                    .context("MIDI time overflow")?;
                let raw = tr.byte()?;
                let status = if raw < 128 {
                    ensure!(running >= 0x80, "invalid MIDI running status");
                    tr.at -= 1;
                    running
                } else {
                    raw
                };
                if status >= 0xf0 {
                    running = 0;
                    if status == 0xff {
                        let kind = tr.byte()?;
                        let n = tr.number()?;
                        let data = tr.take(n as usize)?;
                        match kind {
                            0x51 => {
                                ensure!(data.len() == 3, "invalid MIDI tempo");
                                let us = u32::from_be_bytes([0, data[0], data[1], data[2]]);
                                ensure!(us>0 && tempo.is_none_or(|t|t==us),"each song has one tempo. Split MIDI tempo changes into separate songs.");
                                tempo = Some(us);
                            }
                            0x58 => {
                                ensure!(
                                    data.len() >= 2 && data[1] == 2 && (1..=12).contains(&data[0]),
                                    "use a quarter-note MIDI meter from 1/4 to 12/4"
                                );
                                ensure!(
                                    meter.is_none_or(|m| m == data[0]),
                                    "split MIDI meter changes into separate songs"
                                );
                                meter = Some(data[0]);
                            }
                            0x2f => break,
                            _ => {}
                        }
                    } else if matches!(status, 0xf0 | 0xf7) {
                        let n = tr.number()?;
                        tr.take(n as usize)?;
                    } else {
                        bail!("unsupported MIDI system event");
                    }
                    continue;
                }
                running = status;
                let ch = (status & 15) + 1;
                let k = status >> 4;
                let a = tr.data()?;
                let b = if k == 12 || k == 13 { 0 } else { tr.data()? };
                if k == 9 && b > 0 {
                    on.entry((ch, a)).or_default().push_back((clock, b));
                } else if k == 8 || k == 9 {
                    if let Some((start, v)) = on.get_mut(&(ch, a)).and_then(|q| q.pop_front()) {
                        events.push(Event {
                            ch,
                            pitch: a,
                            velocity: v,
                            start,
                            end: clock,
                        });
                    }
                } else if k == 12 {
                    programs[usize::from(ch - 1)] = a;
                }
                ensure!(events.len() <= 8192, "MIDI exceeds 8,192 notes");
            }
            ensure!(
                on.values().all(|q| q.is_empty()),
                "MIDI contains notes without note-off events"
            );
            last = last.max(clock);
        }
        ensure!(!events.is_empty(), "MIDI contains no notes");
        ensure!(
            u64::from(last) * 4 <= u64::from(ppq) * 64 * 12 * 4 + u64::from(ppq),
            "import up to 64 measures per MIDI file"
        );
        let grid = |v: u32| ((u64::from(v) * 4 + u64::from(ppq) / 2) / u64::from(ppq)) as u32;
        events.sort_by_key(|e| (e.start, e.ch, e.pitch));
        for e in &mut events {
            e.start = grid(e.start);
            e.end = grid(e.end).max(e.start + 1);
        }
        let beats = meter.unwrap_or(4);
        let steps = grid(last).max(events.iter().map(|e| e.end).max().unwrap());
        ensure!(
            steps <= 64 * u32::from(beats) * 4,
            "import up to 64 measures per MIDI file"
        );
        let bpm = (60_000_000. / f64::from(tempo.unwrap_or(500000))).round() as u16;
        ensure!(
            (40..=300).contains(&bpm),
            "MIDI tempo is outside 40–300 BPM"
        );
        let mut channels = vec![];
        for ch in 1..=16 {
            let mut ends = Vec::new();
            let mut poly = 0;
            let mut n = 0;
            for e in events.iter().filter(|e| e.ch == ch) {
                n += 1;
                ends.retain(|&end| end > e.start);
                ends.push(e.end);
                poly = poly.max(ends.len());
            }
            if n > 0 {
                channels.push(Channel {
                    channel: ch,
                    notes: n,
                    polyphony: poly,
                    program: programs[usize::from(ch - 1)],
                });
            }
        }
        Ok(Self {
            info: Info {
                bpm,
                beats,
                channels,
                steps: steps as u16,
            },
            events,
        })
    }
    pub fn song(
        &self,
        lib: &Library,
        name: &str,
        map: &BTreeMap<u8, Vec<u8>>,
        sample: Option<&str>,
        instruments: &BTreeMap<u8, InstrumentMap>,
    ) -> Result<Song> {
        let id = unique(name, lib.songs.iter().map(|s| s.id.clone()));
        let mut song = blank_song(name, id, lib.next_command(true)?, 0);
        song.bpm = self.info.bpm;
        song.beats = self.info.beats;
        song.tracks.clear();
        let p = &mut song.patterns[0];
        p.bars = self.info.steps.div_ceil(u16::from(song.beats) * 4) as u8;
        ensure!(name_ok(name), "choose a song name of 1–64 UTF-8 bytes");
        ensure!(
            map.keys().chain(instruments.keys()).all(|ch| self
                .info
                .channels
                .iter()
                .any(|c| c.channel == *ch)),
            "mapping contains a channel absent from the MIDI file"
        );
        let used: BTreeSet<_> = map.values().flatten().copied().collect();
        for &v in &used {
            ensure!(
                v < 14 && !lib.reserved.contains(&v),
                "MIDI destination is reserved or outside the chip"
            );
            let mut t = Track::new(VOICES[usize::from(v)], v);
            let choices: BTreeSet<_> = map
                .iter()
                .filter(|(_, voices)| voices.contains(&v))
                .map(|(ch, _)| {
                    let m = instruments.get(ch);
                    if v < 4 {
                        m.and_then(|i| i.preset.as_deref()).unwrap_or("Silk lead")
                    } else if v >= 7 {
                        m.and_then(|i| i.sample.as_deref()).or(sample).unwrap_or("")
                    } else {
                        "Square"
                    }
                })
                .collect();
            ensure!(
                choices.len() == 1,
                "assign matching instruments to MIDI channels sharing {}",
                VOICES[usize::from(v)]
            );
            let chosen = *choices.first().unwrap();
            if v < 4 {
                t.instrument = presets()
                    .get(chosen)
                    .with_context(|| format!("unknown FM preset {chosen}"))?
                    .clone();
            } else if v >= 7 {
                let sample = lib
                    .samples
                    .iter()
                    .find(|s| s.id == chosen)
                    .context("select a WAV instrument for the ADPCM destination")?;
                t.sample = Some(sample.id.clone());
                t.instrument.preset = sample.name.clone();
            } else {
                t.instrument.preset = chosen.into();
            }
            song.tracks.push(t);
        }
        let mut busy = [0; 14];
        for e in &self.events {
            let choices = map
                .get(&e.ch)
                .with_context(|| format!("choose destinations for MIDI channel {}", e.ch))?;
            if choices.is_empty() {
                continue;
            } // An explicitly empty destination mutes this source channel.
            let v = choices
                .iter()
                .copied()
                .find(|&v| busy[usize::from(v)] <= e.start)
                .with_context(|| {
                    format!(
                        "MIDI channel {} needs another voice for the chord at step {}",
                        e.ch,
                        e.start + 1
                    )
                })?;
            busy[usize::from(v)] = e.end;
            p.notes.push(Note {
                voice: v,
                step: e.start as u16,
                length: (e.end - e.start) as u16,
                pitch: e.pitch,
                velocity: e.velocity,
            });
        }
        ensure!(!p.notes.is_empty(), "map at least one MIDI channel");
        Ok(song)
    }
}
