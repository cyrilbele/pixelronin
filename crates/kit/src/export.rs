use crate::workspace::write_atomic;
use anyhow::{ensure, Result};
use pixelronin_core::{
    archive::{pack, Files},
    Cartridge, CHIPS,
};
use sha1::{Digest, Sha1};
use std::path::Path;

pub fn mame_xml(cart: &Cartridge) -> String {
    let title = cart
        .manifest
        .title
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let mut s=format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<softwarelist name=\"neogeo\" description=\"PixelRonin cartridges\"><software name=\"{}\"><description>{title}</description><year>2026</year><publisher>PixelRonin</publisher><part name=\"cart\" interface=\"neo_cart\">\n",cart.manifest.id);
    for (area, indices, extra, load) in [
        (
            "maincpu",
            &[0][..],
            " width=\"16\" endianness=\"big\"",
            " loadflag=\"load16_word_swap\"",
        ),
        ("fixed", &[3], "", ""),
        ("audiocpu", &[4], "", ""),
        ("ymsnd:adpcma", &[5], "", ""),
        ("sprites", &[1, 2], "", " loadflag=\"load16_byte\""),
    ] {
        let size: usize = indices.iter().map(|&i| CHIPS[i].1).sum();
        s.push_str(&format!(
            "<dataarea name=\"{area}\" size=\"0x{size:x}\"{extra}>\n"
        ));
        for (offset, &i) in indices.iter().enumerate() {
            let (name, len) = CHIPS[i];
            let data = &cart.chips[name];
            s.push_str(&format!("<rom name=\"{name}\" offset=\"{offset}\" size=\"0x{len:x}\" crc=\"{:08x}\" sha1=\"{:x}\"{load}/>\n",crc32fast::hash(data),Sha1::digest(data)));
        }
        s.push_str("</dataarea>\n");
    }
    s.push_str("</part></software></softwarelist>\n");
    s
}
pub fn export(package: &[u8], target: &str, out: &Path) -> Result<()> {
    let cart = Cartridge::decode(package)?;
    let output = match target {
        pixelronin_core::PROFILE => package.to_vec(),
        "neosd" => cart.neo()?,
        "mame" => {
            let files=Files::from([
            ("hash/neogeo.xml".into(),mame_xml(&cart).into_bytes()),(format!("roms/{}.zip",cart.manifest.id),package.to_vec()),
            ("roms/aes.zip".into(),include_bytes!("../../../third_party/ngdevkit/aes.zip").to_vec()),("roms/neogeo.zip".into(),include_bytes!("../../../third_party/ngdevkit/neogeo.zip").to_vec()),
            ("README.md".into(),format!("# {} in MAME\n\nIn the extracted directory, run `mame aes {} -rompath roms -hashpath hash` or `mame neogeo {} -bios euro -rompath roms -hashpath hash`. MAME reports a checksum warning because this package includes the open-source replacement BIOS.\n",cart.manifest.title,cart.manifest.id,cart.manifest.id).into_bytes()),
            ("licenses/ngdevkit/COPYING".into(),include_bytes!("../../../third_party/ngdevkit/COPYING").to_vec()),("licenses/ngdevkit/COPYING.LESSER".into(),include_bytes!("../../../third_party/ngdevkit/COPYING.LESSER").to_vec()),("licenses/ngdevkit/source.tar.gz".into(),include_bytes!("../../../third_party/ngdevkit/ngdevkit-source.tar.gz").to_vec()),
        ]);
            pack(&files)?
        }
        _ => anyhow::bail!("unknown export target {target:?}; choose mvs-linear-v1, neosd or mame"),
    };
    ensure!(!out.is_dir(), "choose an output filename");
    write_atomic(out, &output)
}
