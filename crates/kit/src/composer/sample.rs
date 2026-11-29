//! Decode PCM WAV, apply non-destructive edits, resample and encode YM2610 sample banks.
use super::Cut;
use anyhow::{ensure, Context, Result};
pub const RATE: u32 = 18_519;
pub struct Wave {
    pub rate: u32,
    pub pcm: Vec<f64>,
}
impl Wave {
    pub fn parse(data: &[u8]) -> Result<Self> {
        ensure!(
            data.len() >= 12
                && data.len() <= 10_000_000
                && &data[..4] == b"RIFF"
                && &data[8..12] == b"WAVE",
            "choose a RIFF PCM WAV file (up to 10 MB)"
        );
        let limit = u32::from_le_bytes(data[4..8].try_into()?) as usize + 8;
        ensure!(limit <= data.len(), "truncated RIFF container");
        let mut fmt = None;
        let mut pcm = None;
        let mut offset = 12;
        while offset + 8 <= limit {
            let size = u32::from_le_bytes(data[offset + 4..offset + 8].try_into()?) as usize;
            let start = offset + 8;
            let end = start
                .checked_add(size)
                .filter(|end| *end <= limit)
                .context("truncated WAV chunk")?;
            match &data[offset..offset + 4] {
                b"fmt " => {
                    ensure!(size >= 16, "short WAV format chunk");
                    fmt = Some(&data[start..end]);
                }
                b"data" => pcm = Some(&data[start..end]),
                _ => {}
            }
            offset = end + (size & 1);
        }
        let f = fmt.context("WAV has no format")?;
        let raw = pcm.context("WAV has no samples")?;
        let word = |i: usize| u16::from_le_bytes([f[i], f[i + 1]]);
        let channels = word(2) as usize;
        let rate = u32::from_le_bytes(f[4..8].try_into()?);
        let bits = word(14);
        ensure!(
            matches!((word(0), bits), (1, 8 | 16 | 24 | 32) | (3, 32))
                && (1..=2).contains(&channels)
                && (4000..=192000).contains(&rate),
            "use mono or stereo PCM WAV (8/16/24/32-bit or 32-bit float, 4–192 kHz)"
        );
        let bytes = usize::from(bits / 8);
        let align = channels * bytes;
        ensure!(
            word(12) as usize == align && !raw.is_empty() && raw.len() % align == 0,
            "incomplete WAV frame"
        );
        let mut pcm = Vec::with_capacity(raw.len() / align);
        for frame in raw.chunks_exact(align) {
            let mut sum = 0.;
            for s in frame.chunks_exact(bytes) {
                let n = match (word(0), bits) {
                    (1, 8) => (f64::from(s[0]) - 128.) / 128.,
                    (1, 16) => f64::from(i16::from_le_bytes(s.try_into()?)) / 32768.,
                    (1, 24) => f64::from(i32::from_le_bytes([0, s[0], s[1], s[2]])) / 2147483648.,
                    (1, 32) => f64::from(i32::from_le_bytes(s.try_into()?)) / 2147483648.,
                    (3, 32) => f64::from(f32::from_le_bytes(s.try_into()?)),
                    _ => unreachable!(),
                };
                ensure!(n.is_finite(), "WAV contains a non-finite sample");
                sum += n.clamp(-1., 1.);
            }
            pcm.push(sum / channels as f64);
        }
        Ok(Self { rate, pcm })
    }
    pub fn bounds(&self, edit: &Cut) -> Result<(usize, usize)> {
        let pos = |ms: u32| ((u64::from(ms) * u64::from(self.rate) + 500) / 1000) as usize;
        let start = pos(edit.start_ms);
        let end = edit
            .end_ms
            .map(pos)
            .unwrap_or(self.pcm.len())
            .min(self.pcm.len());
        let duration = (self.pcm.len() as u64 * 1000).div_ceil(u64::from(self.rate));
        ensure!(
            start < end
                && edit.end_ms.is_none_or(|n| u64::from(n) <= duration)
                && u64::from(edit.fade_in_ms.max(edit.fade_out_ms))
                    <= ((end - start) as u64 * 1000).div_ceil(u64::from(self.rate)),
            "sample trim or fade exceeds the selected waveform"
        );
        Ok((start, end))
    }
    pub fn encode(&self, edit: &Cut, delta: bool, available: usize) -> Result<Vec<u8>> {
        let (start, end) = self.bounds(edit)?;
        let source = &self.pcm[start..end];
        let frames =
            (source.len() as u64 * u64::from(RATE)).div_ceil(u64::from(self.rate)) as usize;
        let bytes = frames.div_ceil(2).next_multiple_of(256);
        ensure!(
            bytes <= available,
            "ADPCM samples exceed the 512 KiB V1 ROM"
        );
        let mut gain = 1.;
        if edit.normalize {
            let peak = source.iter().fold(0.0_f64, |a, s| a.max(s.abs()));
            if peak > 0. {
                gain = 0.98 / peak;
            }
        }
        let mut enc = Encoder {
            signal: 0,
            step: if delta { 127 } else { 0 },
            delta,
        };
        let mut data = vec![0u8; bytes];
        // Continue encoding silence to the last addressable 256-byte block.
        for i in 0..bytes * 2 {
            let mut value = 0.;
            if i < frames {
                let at = i as f64 * f64::from(self.rate) / f64::from(RATE);
                let a = (at as usize).min(source.len() - 1);
                let b = (a + 1).min(source.len() - 1);
                let fade = |n: u32, length: usize| {
                    if n == 0 {
                        1.
                    } else {
                        (length as f64 * 1000. / (f64::from(n) * f64::from(RATE))).min(1.)
                    }
                };
                value = (source[a] + (source[b] - source[a]) * at.fract())
                    * gain
                    * fade(edit.fade_in_ms, i)
                    * fade(edit.fade_out_ms, frames - 1 - i);
            }
            let nybble = enc
                .push((value.clamp(-1., 1.) * if delta { 32767. } else { 2047. }).round() as i32);
            data[i / 2] |= if i % 2 == 0 { nybble << 4 } else { nybble };
        }
        Ok(data)
    }
}
struct Encoder {
    signal: i32,
    step: i32,
    delta: bool,
}
const STEPS: [i32; 49] = [
    16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66, 73, 80, 88, 97, 107, 118, 130,
    143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449, 494, 544, 598, 658, 724, 796,
    876, 963, 1060, 1166, 1282, 1411, 1552,
];
impl Encoder {
    fn push(&mut self, target: i32) -> u8 {
        let step = if self.delta {
            self.step
        } else {
            STEPS[self.step as usize]
        };
        // Choose the nearest representable delta. ADPCM-A wraps its 12-bit accumulator.
        let mut best = (i32::MAX, 0, 0);
        for code in 0..16 {
            let m = code & 7;
            let d = if self.delta {
                (2 * m + 1) * step / 8
            } else {
                ((2 * m + 1) * step) >> 3
            };
            let raw = self.signal + if code < 8 { d } else { -d };
            let next = if self.delta {
                raw.clamp(-32768, 32767)
            } else {
                ((raw + 2048) & 4095) - 2048
            };
            let err = (target - next).abs();
            if err < best.0 {
                best = (err, code, next);
            }
        }
        let (_, code, next) = best;
        self.signal = next;
        let m = (code & 7) as usize;
        self.step = if self.delta {
            (step * [57, 57, 57, 57, 77, 102, 128, 153][m] / 64).clamp(127, 24576)
        } else {
            (self.step + [-1, -1, -1, -1, 2, 5, 7, 9][m]).clamp(0, 48)
        };
        code as u8
    }
}
