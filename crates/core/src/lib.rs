//! Portable cartridge format, clock, input and frame contract. All I/O belongs to a host.
pub mod archive;
use anyhow::{ensure, Context, Result};
use archive::Files;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

pub const WIDTH: usize = 320;
pub const HEIGHT: usize = 224;
pub const MASTER_HZ: u32 = 24_000_000;
pub const FRAME_CLOCKS: u32 = 1536 * 264;
pub const FPS: f64 = MASTER_HZ as f64 / FRAME_CLOCKS as f64;
pub const SAMPLE_RATE: u32 = 55_556;
pub const PROFILE: &str = "mvs-linear-v1";
pub const PACKAGE_LIMIT: usize = 4 * 1024 * 1024;
pub const NGH: u16 = 0x0999;
pub const CHIPS: [(&str, usize); 6] = [
    ("pr-p1.p1", 0x100000),
    ("pr-c1.c1", 0x80000),
    ("pr-c2.c2", 0x80000),
    ("pr-s1.s1", 0x20000),
    ("pr-m1.m1", 0x20000),
    ("pr-v1.v1", 0x80000),
];

pub const UP: u16 = 1;
pub const DOWN: u16 = 2;
pub const LEFT: u16 = 4;
pub const RIGHT: u16 = 8;
pub const A: u16 = 16;
pub const B: u16 = 32;
pub const C: u16 = 64;
pub const D: u16 = 128;
pub const START: u16 = 256;
pub fn hash(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct CartManifest {
    pub schema: u32,
    pub profile: String,
    pub title: String,
    pub id: String,
    pub chips: BTreeMap<String, String>,
}

pub fn valid_id(id: &str) -> bool {
    (1..=16).contains(&id.len())
        && id.as_bytes()[0].is_ascii_lowercase()
        && id
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
}

pub struct Cartridge {
    pub manifest: CartManifest,
    pub chips: Files,
}
impl Cartridge {
    pub fn new(id: &str, title: &str, chips: Files) -> Result<Self> {
        let manifest = CartManifest {
            schema: 1,
            profile: PROFILE.to_owned(),
            title: title.to_owned(),
            id: id.to_owned(),
            chips: chips.iter().map(|(k, v)| (k.clone(), hash(v))).collect(),
        };
        let cart = Self { manifest, chips };
        cart.validate()?;
        Ok(cart)
    }
    pub fn decode(data: &[u8]) -> Result<Self> {
        ensure!(
            data.len() <= PACKAGE_LIMIT,
            "cartridge package exceeds 4 MiB"
        );
        let mut chips = archive::unpack(data)?;
        let manifest = serde_json::from_slice(
            &chips
                .remove("cartridge.json")
                .context("missing cartridge.json")?,
        )?;
        let cart = Self { manifest, chips };
        cart.validate()?;
        Ok(cart)
    }
    fn validate(&self) -> Result<()> {
        let m = &self.manifest;
        ensure!(
            m.schema == 1 && m.profile == PROFILE,
            "unsupported cartridge profile or version"
        );
        ensure!(valid_id(&m.id),"cartridge id must be 1–16 lowercase ASCII letters, digits or underscores and start with a letter");
        ensure!(
            !m.title.trim().is_empty()
                && m.title.len() <= 32
                && !m.title.chars().any(char::is_control),
            "cartridge title must be 1–32 UTF-8 bytes"
        );
        ensure!(
            self.chips.len() == CHIPS.len() && m.chips.len() == CHIPS.len(),
            "expected six cartridge ROMs"
        );
        for (name, size) in CHIPS {
            let bytes = self
                .chips
                .get(name)
                .with_context(|| format!("missing chip {name}"))?;
            ensure!(
                bytes.len() == size,
                "wrong size for {name}: {} (expected {size})",
                bytes.len()
            );
            ensure!(
                m.chips.get(name) == Some(&hash(bytes)),
                "SHA-256 mismatch for {name}"
            );
        }
        let mut header = self.chips[CHIPS[0].0][..0x188].to_vec();
        for w in header.chunks_exact_mut(2) {
            w.swap(0, 1);
        }
        ensure!(
            &header[0x100..0x108] == b"NEO-GEO\0" && header[0x108..0x10a] == NGH.to_be_bytes(),
            "invalid Neo Geo cartridge header"
        );
        ensure!(
            header[0x10a..0x10e] == 0x10_0000u32.to_be_bytes()
                && header[0x122..0x124] == [0x4e, 0xf9],
            "invalid P-ROM size or USER entry"
        );
        Ok(())
    }
    pub fn encode(&self) -> Result<Vec<u8>> {
        self.validate()?;
        let mut files = self.chips.clone();
        files.insert(
            "cartridge.json".into(),
            serde_json::to_vec_pretty(&self.manifest)?,
        );
        archive::pack(&files)
    }
    pub fn neo(&self) -> Result<Vec<u8>> {
        self.validate()?;
        let p = &self.chips[CHIPS[0].0];
        let c1 = &self.chips[CHIPS[1].0];
        let c2 = &self.chips[CHIPS[2].0];
        let s = &self.chips[CHIPS[3].0];
        let m = &self.chips[CHIPS[4].0];
        let v = &self.chips[CHIPS[5].0];
        let mut out = vec![0; 4096];
        out[..4].copy_from_slice(b"NEO\x01");
        for (i, val) in [
            p.len(),
            s.len(),
            m.len(),
            v.len(),
            0,
            c1.len() + c2.len(),
            2026,
            1,
            0,
            NGH as usize,
        ]
        .into_iter()
        .enumerate()
        {
            out[4 + i * 4..8 + i * 4].copy_from_slice(&(val as u32).to_le_bytes());
        }
        out[44..44 + self.manifest.title.len()].copy_from_slice(self.manifest.title.as_bytes());
        out[77..87].copy_from_slice(b"PixelRonin");
        for chip in [p, s, m, v] {
            out.extend_from_slice(chip);
        }
        for (&a, &b) in c1.iter().zip(c2) {
            out.extend_from_slice(&[a, b]);
        }
        Ok(out)
    }
}
