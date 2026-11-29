//! Whole-frame sprite resources. Project files remain ordinary JSON and PNGs inside WDoc.
use crate::{
    assets::{self, Atlas, Layer},
    project::Project,
    raster::Raster,
};
use anyhow::{ensure, Context, Result};
use pixelronin_core::archive::Files;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, fmt::Write};

pub const INDEX: &str = "sprites/index.json";
#[derive(Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Sprite,
    Background,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Animation {
    pub id: String,
    pub name: String,
    pub frames: u16,
    pub fps: u16,
    #[serde(rename = "loop")]
    pub looping: bool,
    /// Positions in a pre-resource atlas for code that still references numeric tile IDs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub atlas_origins: Vec<[u16; 2]>,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Resource {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub width: u16,
    pub height: u16,
    pub animations: Vec<Animation>,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Library {
    pub schema: u16,
    pub resources: Vec<Resource>,
}

pub fn identifier(name: &str) -> Result<String> {
    let name = name.trim();
    ensure!(
        !name.is_empty()
            && name.len() <= 48
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || " _-".contains(c)),
        "use 1–48 letters, numbers, spaces, underscores or hyphens for the name"
    );
    let id = name
        .split([' ', '_', '-'])
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("_")
        .to_ascii_lowercase();
    ensure!(
        id.starts_with(|c: char| c.is_ascii_lowercase()),
        "the name must start with a letter"
    );
    Ok(id)
}
impl Resource {
    pub fn frame_path(&self, a: &Animation, frame: u16) -> Result<String> {
        ensure!(
            (1..=a.frames).contains(&frame),
            "frame must be between 1 and {}",
            a.frames
        );
        let group = if self.kind == Kind::Background {
            "sprites/bg"
        } else {
            "sprites"
        };
        Ok(format!("{group}/{}/{}/{frame:03}.png", self.id, a.id))
    }
    pub fn animation(&self, id: &str) -> Result<&Animation> {
        self.animations
            .iter()
            .find(|a| a.id == id)
            .context("unknown animation")
    }
}
fn dimensions(kind: Kind, w: u16, h: u16) -> Result<()> {
    ensure!(
        (16..=512).contains(&w)
            && (16..=512).contains(&h)
            && w.is_multiple_of(16)
            && h.is_multiple_of(16),
        "sprite width and height must be multiples of 16 between 16 and 512 pixels"
    );
    ensure!(
        kind != Kind::Background || (w, h) == (320, 224),
        "this Neo Geo target uses a 320 × 224 background"
    );
    Ok(())
}
fn timing(frames: u16, fps: u16) -> Result<()> {
    ensure!(
        (1..=128).contains(&frames) && (1..=60).contains(&fps),
        "use 1–128 frames and 1–60 FPS"
    );
    Ok(())
}
impl Library {
    pub fn resource(&self, id: &str) -> Result<&Resource> {
        self.resources
            .iter()
            .find(|r| r.id == id)
            .context("unknown graphics resource")
    }
    pub fn read(files: &Files) -> Result<Self> {
        let lib: Self =
            serde_json::from_slice(files.get(INDEX).context("missing sprites/index.json")?)
                .context(INDEX)?;
        ensure!(lib.schema == 1, "unsupported sprite resource schema");
        let mut ids = BTreeSet::new();
        let mut symbols = BTreeSet::new();
        for r in &lib.resources {
            ensure!(
                r.id == identifier(&r.name)?
                    && (r.kind == Kind::Background || r.id != "bg")
                    && ids.insert(&r.id),
                "duplicate or reserved sprite resource name: {}",
                r.name
            );
            dimensions(r.kind, r.width, r.height)?;
            ensure!(!r.animations.is_empty(), "{} has no animation", r.name);
            ensure!(
                r.kind != Kind::Background
                    || (r.animations.len() == 1 && r.animations[0].frames == 1),
                "a background has one full-screen frame"
            );
            let mut names = BTreeSet::new();
            for a in &r.animations {
                ensure!(
                    a.id == identifier(&a.name)? && names.insert(&a.id),
                    "duplicate or invalid animation name on {}",
                    r.name
                );
                ensure!(
                    ["", "_frames", "_colors"]
                        .iter()
                        .all(|suffix| symbols.insert(format!("{}_{}{suffix}", r.id, a.id))),
                    "resource and animation names create a duplicate C symbol"
                );
                timing(a.frames, a.fps)?;
                ensure!(
                    a.atlas_origins.is_empty() || a.atlas_origins.len() == a.frames as usize,
                    "invalid legacy frame mapping"
                );
                ensure!(
                    u32::from(r.width) * u32::from(r.height) * u32::from(a.frames) <= 2_097_152,
                    "animation exceeds 2097152 source pixels"
                );
                for f in 1..=a.frames {
                    let path = r.frame_path(a, f)?;
                    ensure!(files.contains_key(&path), "missing animation frame {path}");
                }
            }
        }
        Ok(lib)
    }
    fn store(&self, files: &mut Files) -> Result<()> {
        let mut bytes = serde_json::to_vec_pretty(self)?;
        bytes.push(b'\n');
        files.insert(INDEX.into(), bytes);
        Ok(())
    }
}

fn clip(name: &str, frames: u16, fps: u16) -> Result<Animation> {
    timing(frames, fps)?;
    Ok(Animation {
        id: identifier(name)?,
        name: name.trim().into(),
        frames,
        fps,
        looping: true,
        atlas_origins: vec![],
    })
}
/// Older Ronin Dodge projects may contain hand-edited atlas pixels. Slice their own file.
pub fn seed(files: &mut Files) -> Result<Library> {
    if files.contains_key(INDEX) {
        return Library::read(files);
    }
    let mut lib = Library {
        schema: 1,
        resources: vec![],
    };
    let config = Project::read(files)?;
    let is_ronin = std::str::from_utf8(&files["src/main.c"])
        .unwrap_or("")
        .contains("HERO = 280");
    if is_ronin {
        if let Ok(image) = Raster::decode(&files[&config.sprites]) {
            if (image.width, image.height) == (320, 256) {
                for (name, kind, w, h, anim, origins) in [
                    (
                        "Mountain pass",
                        Kind::Background,
                        320,
                        224,
                        "Still",
                        vec![[0, 0]],
                    ),
                    (
                        "Ronin",
                        Kind::Sprite,
                        32,
                        32,
                        "Idle",
                        vec![[0, 224], [32, 224]],
                    ),
                    (
                        "Shuriken",
                        Kind::Sprite,
                        16,
                        16,
                        "Spin",
                        vec![[64, 224], [80, 224]],
                    ),
                    ("Gold seal", Kind::Sprite, 16, 16, "Idle", vec![[96, 224]]),
                ] {
                    let mut a = clip(anim, origins.len() as u16, 8)?;
                    a.atlas_origins = origins;
                    let r = Resource {
                        id: identifier(name)?,
                        name: name.into(),
                        kind,
                        width: w,
                        height: h,
                        animations: vec![a],
                    };
                    let a = &r.animations[0];
                    for (i, [x, y]) in a.atlas_origins.iter().enumerate() {
                        files.insert(
                            r.frame_path(a, i as u16 + 1)?,
                            image
                                .crop(*x as usize, *y as usize, w as usize, h as usize)?
                                .encode()?,
                        );
                    }
                    lib.resources.push(r);
                }
            }
        }
    }
    if lib.resources.is_empty() {
        if let Ok(image) = Raster::decode(&files[&config.sprites]) {
            if image.width.is_multiple_of(16) && image.height.is_multiple_of(16) {
                for y in (0..image.height).step_by(512) {
                    for x in (0..image.width).step_by(512) {
                        let (w, h) = ((image.width - x).min(512), (image.height - y).min(512));
                        // Origins fit the addressable tiles in a bounded project atlas.
                        if x > u16::MAX as usize || y > u16::MAX as usize {
                            continue;
                        }
                        let name = if image.width <= 512 && image.height <= 512 {
                            "Imported sheet".to_string()
                        } else {
                            format!("Imported sheet {} {}", 1 + x / 512, 1 + y / 512)
                        };
                        let mut a = clip("Still", 1, 8)?;
                        a.atlas_origins.push([x as u16, y as u16]);
                        let r = Resource {
                            id: identifier(&name)?,
                            name,
                            kind: Kind::Sprite,
                            width: w as u16,
                            height: h as u16,
                            animations: vec![a],
                        };
                        files.insert(
                            r.frame_path(&r.animations[0], 1)?,
                            image.crop(x, y, w, h)?.encode()?,
                        );
                        lib.resources.push(r);
                    }
                }
            }
        }
    }
    lib.store(files)?;
    Ok(lib)
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Operation {
    List,
    Create {
        name: String,
        kind: Kind,
        width: Option<u16>,
        height: Option<u16>,
        animation: Option<String>,
        frames: Option<u16>,
        fps: Option<u16>,
    },
    AddAnimation {
        id: String,
        name: String,
        frames: u16,
        fps: u16,
    },
    Timing {
        id: String,
        animation: String,
        fps: u16,
        looping: bool,
    },
    Paint {
        id: String,
        animation: String,
        frame: u16,
        x: u16,
        y: u16,
        color: String,
        #[serde(default)]
        fill: bool,
    },
    Import {
        id: String,
        animation: String,
        frame: u16,
    },
}
fn new_images(files: &mut Files, r: &Resource, a: &Animation) -> Result<()> {
    ensure!(
        u32::from(r.width) * u32::from(r.height) * u32::from(a.frames) <= 2_097_152,
        "animation exceeds 2097152 source pixels"
    );
    let empty = Raster::blank(r.width as usize, r.height as usize)?.encode()?;
    for f in 1..=a.frames {
        let p = r.frame_path(a, f)?;
        ensure!(!files.contains_key(&p), "frame file already exists: {p}");
        files.insert(p, empty.clone());
    }
    Ok(())
}
fn rgba(color: &str) -> Result<[u8; 4]> {
    if color.eq_ignore_ascii_case("transparent") {
        return Ok([0; 4]);
    }
    let hex = color.strip_prefix('#').unwrap_or(color);
    ensure!(hex.len() == 6, "choose #RRGGBB or transparent");
    let rgb = hex::decode(hex).context("invalid RGB color")?;
    Ok([rgb[0], rgb[1], rgb[2], 255])
}
fn draw(image: &mut Raster, x: u16, y: u16, color: [u8; 4], fill: bool) -> Result<()> {
    let (x, y) = (usize::from(x), usize::from(y));
    ensure!(
        x < image.width && y < image.height,
        "pixel is outside the full frame"
    );
    let at = y * image.width + x;
    let old: [u8; 4] = image.pixels[4 * at..4 * at + 4].try_into()?;
    if old == color {
        return Ok(());
    }
    let mut todo = vec![at];
    while let Some(p) = todo.pop() {
        let pixel = &mut image.pixels[p * 4..p * 4 + 4];
        if pixel != old {
            continue;
        }
        pixel.copy_from_slice(&color);
        if !fill {
            break;
        }
        if p % image.width != 0 {
            todo.push(p - 1)
        }
        if p % image.width + 1 < image.width {
            todo.push(p + 1)
        }
        if p >= image.width {
            todo.push(p - image.width)
        }
        if p + image.width < image.width * image.height {
            todo.push(p + image.width)
        }
    }
    Ok(())
}
pub fn operate(files: &mut Files, op: &Operation, png: Option<&[u8]>) -> Result<Library> {
    let mut lib = seed(files)?;
    match op {
        Operation::List => return Ok(lib),
        Operation::Create {
            name,
            kind,
            width,
            height,
            animation,
            frames,
            fps,
        } => {
            let id = identifier(name)?;
            ensure!(
                *kind == Kind::Background || id != "bg",
                "bg is reserved for backgrounds"
            );
            ensure!(
                !lib.resources.iter().any(|r| r.id == id),
                "a resource named {id} already exists"
            );
            let (w, h, a) = match kind {
                Kind::Background => {
                    ensure!(
                        width.is_none() && height.is_none(),
                        "background dimensions come from the target"
                    );
                    ensure!(
                        animation.is_none() && frames.is_none() && fps.is_none(),
                        "a background uses one still frame"
                    );
                    (320, 224, "Still")
                }
                Kind::Sprite => (
                    width.context("choose a sprite width")?,
                    height.context("choose a sprite height")?,
                    animation.as_deref().unwrap_or("Idle"),
                ),
            };
            dimensions(*kind, w, h)?;
            let r = Resource {
                id,
                name: name.trim().into(),
                kind: *kind,
                width: w,
                height: h,
                animations: vec![clip(a, frames.unwrap_or(1), fps.unwrap_or(8))?],
            };
            new_images(files, &r, &r.animations[0])?;
            lib.resources.push(r);
        }
        Operation::AddAnimation {
            id,
            name,
            frames,
            fps,
        } => {
            let r = lib
                .resources
                .iter_mut()
                .find(|r| r.id == *id)
                .context("unknown sprite")?;
            ensure!(r.kind == Kind::Sprite, "a background uses one frame");
            let a = clip(name, *frames, *fps)?;
            ensure!(
                !r.animations.iter().any(|old| old.id == a.id),
                "animation already exists"
            );
            new_images(files, r, &a)?;
            r.animations.push(a);
        }
        Operation::Timing {
            id,
            animation,
            fps,
            looping,
        } => {
            let r = lib
                .resources
                .iter_mut()
                .find(|r| r.id == *id)
                .context("unknown sprite")?;
            ensure!(r.kind == Kind::Sprite, "a background uses one frame");
            let a = r
                .animations
                .iter_mut()
                .find(|a| a.id == *animation)
                .context("unknown animation")?;
            timing(a.frames, *fps)?;
            a.fps = *fps;
            a.looping = *looping;
        }
        Operation::Import {
            id,
            animation,
            frame,
        }
        | Operation::Paint {
            id,
            animation,
            frame,
            ..
        } => {
            let r = lib.resource(id)?;
            let path = r.frame_path(r.animation(animation)?, *frame)?;
            let input = if matches!(op, Operation::Import { .. }) {
                png.context("choose a PNG to import")?
            } else {
                &files[&path]
            };
            let mut image = Raster::decode(input)?;
            ensure!(
                (image.width, image.height) == (r.width as usize, r.height as usize),
                "frame must be {} × {} pixels",
                r.width,
                r.height
            );
            if let Operation::Paint {
                x, y, color, fill, ..
            } = op
            {
                draw(&mut image, *x, *y, rgba(color)?, *fill)?;
            }
            assets::convert_image(&image, Layer::Sprite, Project::read(files)?.strict_palette)
                .with_context(|| path.clone())?;
            files.insert(path, image.encode()?);
        }
    }
    lib.store(files)?;
    Library::read(files)
}

pub fn preview(files: &Files, r: &Resource, a: &Animation) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    {
        let mut e = png::Encoder::new(&mut bytes, r.width.into(), r.height.into());
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        if a.frames > 1 {
            e.set_animated(a.frames.into(), if a.looping { 0 } else { 1 })?;
            e.set_frame_delay(1, a.fps)?;
        }
        let mut w = e.write_header()?;
        for f in 1..=a.frames {
            let frame = frame_image(files, r, a, f)?;
            w.write_image_data(&frame.pixels)?;
        }
    }
    Ok(bytes)
}
fn frame_image(files: &Files, r: &Resource, a: &Animation, f: u16) -> Result<Raster> {
    let path = r.frame_path(a, f)?;
    let im = Raster::decode(&files[&path]).with_context(|| path.clone())?;
    ensure!(
        (im.width, im.height) == (r.width as usize, r.height as usize),
        "{path} must be {} × {} pixels",
        r.width,
        r.height
    );
    Ok(im)
}

/// Preserve logical tile numbers in existing C games. New clips get independent hardware palettes.
pub(crate) fn pack(files: &Files, p: &Project) -> Result<(Atlas, String)> {
    let mut header =
        String::from("#ifndef PR_SPRITES_H\n#define PR_SPRITES_H\n#include \"pixelronin.h\"\n");
    let mut base = Raster::decode(&files[&p.sprites]).with_context(|| p.sprites.clone())?;
    let lib = if files.contains_key(INDEX) {
        Library::read(files)?
    } else {
        Library {
            schema: 1,
            resources: vec![],
        }
    };
    let stride = base.width / 16;
    for r in &lib.resources {
        for a in &r.animations {
            for (i, [x, y]) in a.atlas_origins.iter().enumerate() {
                ensure!(
                    x.is_multiple_of(16) && y.is_multiple_of(16),
                    "unaligned legacy frame in {}",
                    r.name
                );
                base.paste(
                    &frame_image(files, r, a, i as u16 + 1)?,
                    *x as usize,
                    *y as usize,
                )?;
            }
        }
    }
    let mut atlas = assets::convert_image(&base, Layer::Sprite, p.strict_palette)
        .with_context(|| p.sprites.clone())?;
    let mut bank = 3usize;
    for r in &lib.resources {
        for a in &r.animations {
            let name = format!("pr_{}_{}", r.id, a.id);
            let cols = usize::from(r.width / 16);
            let rows = usize::from(r.height / 16);
            let (starts, step, pal, colors) = if !a.atlas_origins.is_empty() {
                (
                    a.atlas_origins
                        .iter()
                        .map(|[x, y]| usize::from(y / 16) * stride + usize::from(x / 16))
                        .collect::<Vec<_>>(),
                    stride,
                    1,
                    String::from("0"),
                )
            } else {
                ensure!(bank <= 255, "hardware palette banks exhausted");
                let mut sheet = Raster::blank(
                    r.width as usize,
                    usize::from(r.height) * usize::from(a.frames),
                )?;
                for f in 1..=a.frames {
                    sheet.paste(
                        &frame_image(files, r, a, f)?,
                        0,
                        usize::from(f - 1) * usize::from(r.height),
                    )?;
                }
                let packed = assets::convert_image(&sheet, Layer::Sprite, p.strict_palette)
                    .with_context(|| format!("{} / {}", r.name, a.name))?;
                let logical = atlas.tiles.len();
                let offset = atlas.info.packed_tiles - 1;
                ensure!(
                    logical + packed.tiles.len() <= 65535
                        && offset + packed.info.packed_tiles <= 8192,
                    "sprite cartridge tile capacity exceeded"
                );
                atlas.tiles.extend(packed.tiles.iter().map(|&t| {
                    if t == 0 {
                        0
                    } else {
                        t + offset as u16
                    }
                }));
                atlas.flips.extend(packed.flips);
                atlas.first.extend_from_slice(&packed.first[64..]);
                atlas.second.extend_from_slice(&packed.second[64..]);
                atlas.info.packed_tiles = offset + packed.info.packed_tiles;
                atlas.info.source_tiles = atlas.tiles.len();
                atlas.info.quantized |= packed.info.quantized;
                let colors = format!("{name}_colors");
                writeln!(
                    header,
                    "static const uint16_t {colors}[16] = {{{}}};",
                    values(packed.palette.iter().copied())
                )?;
                let palette = bank;
                bank += 1;
                (
                    (0..usize::from(a.frames))
                        .map(|f| logical + f * cols * rows)
                        .collect(),
                    cols,
                    palette,
                    colors,
                )
            };
            writeln!(
                header,
                "static const uint16_t {name}_frames[] = {{{}}};",
                values(starts)
            )?;
            writeln!(header,"static const PrGraphic {name} = {{{cols}, {rows}, {step}, {}, {}, {}, {pal}, {colors}, {name}_frames}};",a.frames,a.fps,u8::from(a.looping))?;
        }
    }
    header.push_str("#endif\n");
    Ok((atlas, header))
}
fn values<T: ToString>(items: impl IntoIterator<Item = T>) -> String {
    items
        .into_iter()
        .map(|v| v.to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

/// Keep the original numeric atlas and the named frames coherent while older editors are in use.
pub(crate) fn synchronize(previous: &Files, next: &mut Files) -> Result<()> {
    if !next.contains_key(INDEX) {
        return Ok(());
    }
    let Ok(config) = Project::read(next) else {
        return Ok(());
    };
    let Some(old_png) = previous.get(&config.sprites) else {
        return Ok(());
    };
    let raw_changed = old_png != &next[&config.sprites];
    if !raw_changed
        && !next.iter().any(|(p, v)| {
            p.starts_with("sprites/") && p.ends_with(".png") && previous.get(p) != Some(v)
        })
    {
        return Ok(());
    }
    let lib = Library::read(next)?;
    let old = Raster::decode(old_png).ok();
    let Ok(mut atlas) = Raster::decode(&next[&config.sprites]) else {
        return Ok(());
    };
    let mut altered = false;
    for r in &lib.resources {
        for a in &r.animations {
            for (i, [x, y]) in a.atlas_origins.iter().enumerate() {
                let (x, y, w, h) = (
                    *x as usize,
                    *y as usize,
                    r.width as usize,
                    r.height as usize,
                );
                let path = r.frame_path(a, i as u16 + 1)?;
                if !raw_changed && previous.get(&path) == next.get(&path) {
                    continue;
                }
                let region = atlas.crop(x, y, w, h).with_context(|| path.clone())?;
                let frame = frame_image(next, r, a, i as u16 + 1)?;
                if region.pixels == frame.pixels {
                    continue;
                }
                let original = old.as_ref().and_then(|im| im.crop(x, y, w, h).ok());
                let changed_region = raw_changed
                    && original
                        .as_ref()
                        .is_none_or(|im| im.pixels != region.pixels);
                let changed_frame = if let Some(p) = previous.get(&path) {
                    p != &next[&path] && Raster::decode(p).is_ok_and(|im| im.pixels != frame.pixels)
                } else {
                    original
                        .as_ref()
                        .is_some_and(|im| im.pixels != frame.pixels)
                };
                ensure!(!(changed_region && changed_frame),"both the original atlas and {path} were edited differently. Keep one version before saving.");
                if changed_region {
                    next.insert(path, region.encode()?);
                } else if changed_frame {
                    atlas.paste(&frame, x, y)?;
                    altered = true;
                }
            }
        }
    }
    if altered {
        next.insert(config.sprites, atlas.encode()?);
    }
    Ok(())
}

pub fn frame_pixels(files: &Files, r: &Resource, a: &Animation, frame: u16) -> Result<Vec<u8>> {
    Ok(frame_image(files, r, a, frame)?.pixels)
}

#[cfg(test)]
#[path = "../tests/unit/graphics.rs"]
mod tests;
