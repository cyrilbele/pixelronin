use anyhow::{bail, ensure, Context, Result};
use png::{BitDepth, ColorType, Decoder, Transformations};
use serde::Serialize;
use std::{
    collections::{BTreeMap, HashMap},
    fmt::Write,
    io::Cursor,
};

#[derive(Clone, Copy, PartialEq)]
pub enum Layer {
    Sprite,
    Fix,
}
impl Layer {
    fn size(self) -> usize {
        if self == Self::Sprite {
            16
        } else {
            8
        }
    }
}

#[derive(Debug, Serialize)]
pub struct AssetInfo {
    pub width: usize,
    pub height: usize,
    pub source_colors: usize,
    pub visible_colors: usize,
    pub source_tiles: usize,
    pub packed_tiles: usize,
    pub quantized: bool,
}
pub struct Atlas {
    pub palette: Vec<u16>,
    pub tiles: Vec<u16>,
    pub flips: Vec<u8>,
    pub first: Vec<u8>,
    pub second: Vec<u8>,
    pub info: AssetInfo,
}

fn channels(c: u16) -> [u16; 3] {
    [c >> 10, (c >> 5) & 31, c & 31]
}
fn rgb555(r: u16, g: u16, b: u16) -> u16 {
    (r << 10) | (g << 5) | b
}
fn neogeo(c: u16) -> u16 {
    let [r, g, b] = channels(c);
    ((r & 1) << 14)
        | ((g & 1) << 13)
        | ((b & 1) << 12)
        | ((r >> 1) << 8)
        | ((g >> 1) << 4)
        | (b >> 1)
}
fn distance(a: u16, b: u16) -> u32 {
    let [r, g, b] = std::array::from_fn(|i| i32::from(channels(a)[i]) - i32::from(channels(b)[i]));
    (2 * r * r + 4 * g * g + b * b) as u32
}
type ColorBin = Vec<(u16, u32)>;
fn spread(bin: &ColorBin) -> (u32, usize) {
    let mut min = [31; 3];
    let mut max = [0; 3];
    let mut total = 0;
    for &(c, n) in bin {
        total += n;
        for (i, ch) in channels(c).into_iter().enumerate() {
            min[i] = min[i].min(ch);
            max[i] = max[i].max(ch);
        }
    }
    let axis = (0..3)
        .max_by_key(|&i| (max[i] - min[i], std::cmp::Reverse(i)))
        .unwrap();
    (total * u32::from(max[axis] - min[axis]), axis)
}
fn quantize(hist: &BTreeMap<u16, u32>) -> Vec<u16> {
    if hist.len() <= 15 {
        return hist.keys().copied().collect();
    }
    let mut bins = vec![hist.iter().map(|(&k, &v)| (k, v)).collect::<ColorBin>()];
    while bins.len() < 15 {
        let Some((index, (_, axis))) = bins
            .iter()
            .enumerate()
            .filter(|(_, b)| b.len() > 1)
            .map(|(i, b)| (i, spread(b)))
            .max_by_key(|(i, (score, _))| (*score, std::cmp::Reverse(*i)))
        else {
            break;
        };
        let bin = &mut bins[index];
        bin.sort_by_key(|(c, _)| (channels(*c)[axis], *c));
        let halfway = bin.iter().map(|x| x.1).sum::<u32>().div_ceil(2);
        let mut acc = 0;
        let mut cut = 1;
        for (i, &(_, n)) in bin.iter().take(bin.len() - 1).enumerate() {
            acc += n;
            cut = i + 1;
            if acc >= halfway {
                break;
            }
        }
        let rest = bin.split_off(cut);
        bins.push(rest);
    }
    let mut palette: Vec<_> = bins
        .iter()
        .map(|bin| {
            let count = bin.iter().map(|x| x.1).sum::<u32>();
            let mut sums = [0; 3];
            for &(c, n) in bin {
                for (i, ch) in channels(c).into_iter().enumerate() {
                    sums[i] += u32::from(ch) * n;
                }
            }
            let [r, g, b] = sums.map(|v| ((v + count / 2) / count) as u16);
            rgb555(r, g, b)
        })
        .collect();
    palette.sort_unstable();
    palette.dedup();
    palette
}

fn packed_tile(layer: Layer, pixels: &[u8], first: &mut Vec<u8>, second: &mut Vec<u8>) {
    if layer == Layer::Fix {
        for x in [4, 6, 0, 2] {
            for row in pixels.chunks_exact(8) {
                first.push(row[x] | row[x + 1] << 4);
            }
        }
    } else {
        for start in [8, 136, 0, 128] {
            for y in 0..8 {
                let mut planes = [0u8; 4];
                for x in 0..8 {
                    let color = pixels[start + y * 16 + x];
                    for (p, byte) in planes.iter_mut().enumerate() {
                        *byte |= ((color >> p) & 1) << x;
                    }
                }
                first.extend_from_slice(&planes[..2]);
                second.extend_from_slice(&planes[2..]);
            }
        }
    }
}
fn flip(tile: &[u8], size: usize, flags: u8) -> Vec<u8> {
    (0..tile.len())
        .map(|i| {
            let x = i % size;
            let y = i / size;
            let sx = if flags & 1 == 0 { x } else { size - 1 - x };
            let sy = if flags & 2 == 0 { y } else { size - 1 - y };
            tile[sy * size + sx]
        })
        .collect()
}

pub fn convert(data: &[u8], layer: Layer, strict: bool) -> Result<Atlas> {
    let mut decoder = Decoder::new(Cursor::new(data));
    decoder.set_transformations(Transformations::EXPAND | Transformations::STRIP_16);
    decoder.set_limits(png::Limits { bytes: 24_000_000 });
    let mut reader = decoder.read_info().context("invalid PNG header")?;
    let size = layer.size();
    let w = reader.info().width as usize;
    let h = reader.info().height as usize;
    ensure!(
        w > 0 && h > 0 && w.is_multiple_of(size) && h.is_multiple_of(size),
        "PNG {w}×{h}: dimensions must be multiples of {size}"
    );
    ensure!(
        w.checked_mul(h).is_some_and(|n| n <= 2_097_152),
        "PNG exceeds 2097152 pixels"
    );
    ensure!(
        reader.info().animation_control.is_none(),
        "provide a single atlas PNG, with frames arranged in tiles"
    );
    ensure!(
        w / size * (h / size) <= u16::MAX as usize,
        "too many logical tiles"
    );
    let mut data = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut data)?;
    ensure!(
        info.bit_depth == BitDepth::Eight,
        "PNG decoder must produce 8-bit channels"
    );
    let nc = info.color_type.samples();
    let mut colors = Vec::with_capacity(w * h);
    let mut hist = BTreeMap::new();
    for (i, v) in data[..info.buffer_size()].chunks_exact(nc).enumerate() {
        let (r, g, b, a) = match info.color_type {
            ColorType::Grayscale => (v[0], v[0], v[0], 255),
            ColorType::GrayscaleAlpha => (v[0], v[0], v[0], v[1]),
            ColorType::Rgb => (v[0], v[1], v[2], 255),
            ColorType::Rgba => (v[0], v[1], v[2], v[3]),
            ColorType::Indexed => bail!("unexpanded indexed PNG"),
        };
        ensure!(
            a == 0 || a == 255,
            "partial alpha at ({}, {}): Neo Geo expects opaque or transparent pixels",
            i % w,
            i / w
        );
        let color = if a == 0 {
            None
        } else {
            Some(rgb555((r >> 3) as u16, (g >> 3) as u16, (b >> 3) as u16))
        };
        if let Some(c) = color {
            *hist.entry(c).or_insert(0) += 1;
            ensure!(
                !strict || hist.len() <= 15,
                "16th visible RGB555 color at ({}, {})",
                i % w,
                i / w
            );
        }
        colors.push(color);
    }
    let palette = quantize(&hist);
    let indices: BTreeMap<_, _> = hist
        .keys()
        .map(|&c| {
            (
                c,
                (1 + palette
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, p)| distance(c, **p))
                    .unwrap()
                    .0) as u8,
            )
        })
        .collect();
    let indexed: Vec<u8> = colors
        .into_iter()
        .map(|p| p.map_or(0, |c| indices[&c]))
        .collect();
    let blank = vec![0; size * size];
    let mut first = Vec::new();
    let mut second = Vec::new();
    packed_tile(layer, &blank, &mut first, &mut second);
    let mut known = HashMap::from([(blank, (0u16, 0u8))]);
    let mut count = 1;
    let mut tiles = Vec::new();
    let mut flips = Vec::new();
    for y in (0..h).step_by(size) {
        for x in (0..w).step_by(size) {
            let tile: Vec<_> = (y..y + size)
                .flat_map(|row| indexed[row * w + x..row * w + x + size].iter().copied())
                .collect();
            if !known.contains_key(&tile) {
                ensure!(
                    count < if layer == Layer::Fix { 4096 } else { 8192 },
                    "ROM tile capacity exceeded at ({x}, {y})"
                );
                packed_tile(layer, &tile, &mut first, &mut second);
                for f in 0..if layer == Layer::Sprite { 4 } else { 1 } {
                    known
                        .entry(flip(&tile, size, f))
                        .or_insert((count as u16, f));
                }
                count += 1;
            }
            let (index, flags) = known[&tile];
            tiles.push(index);
            flips.push(flags);
        }
    }
    let info = AssetInfo {
        width: w,
        height: h,
        source_colors: hist.len(),
        visible_colors: palette.len(),
        source_tiles: tiles.len(),
        packed_tiles: count,
        quantized: hist.len() > 15,
    };
    let mut words = vec![0];
    words.extend(palette.into_iter().map(neogeo));
    words.resize(16, 0);
    Ok(Atlas {
        palette: words,
        tiles,
        flips,
        first,
        second,
        info,
    })
}

pub fn c_assets(sprite: &Atlas, fix: &Atlas) -> (String, String) {
    let mut h = String::from("#ifndef PR_ASSETS_H\n#define PR_ASSETS_H\n#include <stdint.h>\n");
    let mut c = String::from("#include \"pr_assets.h\"\n");
    for (name, atlas) in [("sprite", sprite), ("fix", fix)] {
        writeln!(
            h,
            "#define PR_{}_COUNT {}",
            name.to_uppercase(),
            atlas.tiles.len()
        )
        .unwrap();
        for (suffix, kind, values) in [
            ("tile", "uint16_t", atlas.tiles.clone()),
            (
                "flip",
                "uint8_t",
                atlas.flips.iter().copied().map(u16::from).collect(),
            ),
            ("palette", "uint16_t", atlas.palette.clone()),
        ] {
            if name == "fix" && suffix == "flip" {
                continue;
            }
            let symbol = format!("pr_asset_{name}_{suffix}");
            writeln!(h, "extern const {kind} {symbol}[{}];", values.len()).unwrap();
            writeln!(c, "const {kind} {symbol}[] = {{").unwrap();
            for chunk in values.chunks(16) {
                for val in chunk {
                    write!(c, " {val},").unwrap();
                }
                c.push('\n');
            }
            c.push_str("};\n");
        }
    }
    h.push_str("#endif\n");
    (h, c)
}
