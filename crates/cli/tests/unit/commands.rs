use super::*;
use std::fs;
#[path = "../../../../tests/unit/rust/cartridge.rs"]
pub(super) mod fixture;

fn command(root: &Path, argv: &[&str]) -> Result<Reply> {
    let mut args = Args::try_parse_from(std::iter::once("pixelronin").chain(argv.iter().copied()))?;
    args.project = root.to_owned();
    args.json = true;
    run_with_machine(args, machine::fixture)
}
#[test]
fn manual_commands_format_hits_and_export_the_embedded_pages() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let list = command(root, &["docs"])?;
    assert!(list.human.contains("docs search"));
    assert_eq!(
        list.data["pages"].as_array().unwrap().len(),
        docs::PAGES.len()
    );
    let match_ = command(root, &["docs", "search", "piano", "roll"])?;
    assert_eq!(match_.data["results"][0]["id"], "music");
    assert!(match_.human.contains("line "));
    assert!(command(root, &["docs", "search", "zzneverfoundzz"])?
        .human
        .contains("No results"));
    assert!(command(root, &["docs", "show", "no-such-page"]).is_err());
    let dir = root.join("docs");
    let dest = dir.to_str().unwrap();
    let exported = command(root, &["docs", "export", dest])?;
    assert_eq!(exported.data["count"], docs::PAGES.len());
    assert_eq!(
        fs::read_to_string(dir.join("music.md"))?,
        command(root, &["docs", "show", "music"])?.data["markdown"]
    );
    assert!(command(root, &["docs", "export", dest]).is_err());
    Ok(())
}
#[test]
fn cartridge_output_commands_respect_the_selected_fixture_and_profile() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let cart = fixture::original_cart();
    let bytes = cart.encode()?;
    let cart_path = root.join("game.zip");
    fs::write(&cart_path, &bytes)?;
    let file = cart_path.to_str().unwrap();
    let check = command(root, &["check", "--cart", file])?;
    assert_eq!(check.data["status"], "PASS");
    let inspected = command(root, &["inspect", "--cart", file])?;
    assert!(inspected.human.contains("Test ROM"));
    let html = root.join("game.html");
    command(
        root,
        &["web", "--cart", file, "--out", html.to_str().unwrap()],
    )?;
    assert!(fs::read_to_string(html)?.contains("id=\"cartridge\""));
    for target in [PROFILE, "neosd", "mame"] {
        let dest = root.join(target);
        let out = command(
            root,
            &[
                "export",
                "--target",
                target,
                "--cart",
                file,
                "--out",
                dest.to_str().unwrap(),
            ],
        )?;
        let written = fs::read(dest)?;
        assert_eq!(out.data["sha256"], hash(&written));
        if target == "mame" {
            let exported = pixelronin_core::archive::unpack(&written)?;
            assert_eq!(exported["roms/fixture.zip"], bytes);
            assert!(std::str::from_utf8(&exported["hash/neogeo.xml"])?.contains("load16_word_swap"));
        }
        if target == "neosd" {
            assert_eq!(written, cart.neo()?);
        }
    }
    let mut machine = machine::fixture(&bytes)?;
    machine.step(0)?;
    assert_eq!(machine.stats()?.frame, 1);
    assert_eq!(machine.pixels()?.len(), WIDTH * HEIGHT * 4);
    assert!(!machine.sound()?.is_empty());
    machine.reset(&bytes)?;
    assert_eq!(machine.stats()?.frame, 0);
    machine.sound_command(64)?;
    assert_eq!(machine.pixels()?[1], 64);
    assert_eq!(machine.sound()?, [-1234, 4321, 0, 123]);
    assert_eq!(machine.word(0x100123)?, 0x2324);
    assert!(machine.word(0x110000).is_err());
    let png = root.join("render.png");
    let reply = command(
        root,
        &[
            "render",
            "--cart",
            file,
            "--frame",
            "2",
            "--out",
            png.to_str().unwrap(),
        ],
    )?;
    assert!(reply.data["rgba_sha256"].as_str().is_some());
    assert_eq!(&fs::read(png)?[..8], b"\x89PNG\r\n\x1a\n");
    let hardware = command(
        root,
        &["check", "--cart", file, "--hardware", "--frames", "2"],
    )?;
    assert_eq!(hardware.data["diagnostics"]["frames"], 2);
    assert_eq!(hardware.data["diagnostics"]["work_ram_capacity"], 65536);
    assert!(machine::fixture(&[]).is_err());
    assert!(machine::fixture(&[0]).is_err());
    Ok(())
}

#[path = "../workflows/commands.rs"]
mod workflows;

#[path = "asset_commands.rs"]
mod asset_commands;
