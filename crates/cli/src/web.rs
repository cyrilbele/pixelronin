use super::machine::KERNEL;
use anyhow::Result;
use base64::{engine::general_purpose::STANDARD, Engine};
use pixelronin_core::Cartridge;
use std::path::Path;
pub fn write(package: &[u8], out: &Path) -> Result<()> {
    Cartridge::decode(package)?;
    let page = include_str!("../../../studio/index.html")
        .replace("{{CSS}}", include_str!("../../../studio/style.css"))
        .replace("{{JS}}", include_str!("../../../studio/runner.js"))
        .replace(
            "{{ICON}}",
            &STANDARD.encode(include_bytes!("../../../branding/icon.png")),
        )
        .replace(
            "{{NOTICES}}",
            &STANDARD.encode(include_bytes!("../../../runtime/notices.zip")),
        )
        .replace("{{WASM}}", &STANDARD.encode(KERNEL))
        .replace("{{ROM}}", &STANDARD.encode(package));
    pixelronin_kit::workspace::write_atomic(out, page.as_bytes())
}
