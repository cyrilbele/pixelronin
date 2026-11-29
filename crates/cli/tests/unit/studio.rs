use super::*;

#[test]
fn embedded_cli_opens_its_own_renamed_app() {
    let tmp = tempfile::tempdir().unwrap();
    let renamed = tmp.path().join("My Studio Ω.app");
    for bundle in [&renamed, &tmp.path().join(APP)] {
        let bin = bundle.join("Contents/MacOS");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(bin.join("PixelRoninStudio"), []).unwrap();
    }
    let cli = renamed.join("Contents/Resources/SDK/bin/pixelronin");
    assert_eq!(find_app(&cli).unwrap(), renamed);
}

#[test]
fn pipe_framing_keeps_later_requests_after_a_bad_record() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let mut out = Vec::new();
    serve_io(
        tmp.path(),
        b"oops\n{\"method\":\"scoreDefaults\"}\n{\"method\":\"reload\"}\n".as_slice(),
        &mut out,
    )?;
    let rows: Vec<Value> = String::from_utf8(out)?
        .lines()
        .map(serde_json::from_str)
        .collect::<std::result::Result<_, _>>()?;
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0]["ok"], false);
    assert_eq!(rows[1]["data"]["voices"].as_array().unwrap().len(), 2);
    assert!(rows[2]["error"]
        .as_str()
        .unwrap()
        .contains("open a project"));
    assert!(serve_io(tmp.path(), b"{}".as_slice(), Vec::new()).is_err());
    Ok(())
}

#[test]
fn preview_embeds_the_selected_transport_and_exact_rom_digest() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let bytes = crate::tests::fixture::original_cart().encode()?;
    std::fs::write(tmp.path().join("game.zip"), &bytes)?;
    std::fs::write(tmp.path().join("report.json"), br#"{"schema":1}"#)?;
    for (play, tag) in [(true, "play"), (false, "ready")] {
        let reply = preview(tmp.path(), play)?;
        assert_eq!(reply["sha256"], hash(&bytes));
        assert!(reply["html"]
            .as_str()
            .unwrap()
            .contains(&format!("data-studio=\"{tag}\"")));
    }
    Ok(())
}

#[path = "../workflows/studio.rs"]
mod workflows;

#[test]
fn bridge_queries_translate_native_messages_to_read_only_asset_overlays() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let cache = tmp.path().join("cache");
    let mut open = Some(Session::create(&tmp.path().join("Fixture.wdoc"), &cache)?);
    let version = open.as_ref().unwrap().info()?.version.to_owned();
    let mut send = |msg| dispatch(serde_json::from_value(msg)?, &mut open, &cache);
    let old = send(json!({"method":"read","path":"src/main.c"}))?;
    assert!(STANDARD
        .decode(old["content"].as_str().unwrap())?
        .starts_with(b"/* Ronin Dodge"));
    let score = send(json!({"method":"audioLibrary"}))?;
    assert_eq!(score["library"]["songs"][0]["id"], "caravan_road");
    assert!(score["presets"]["Silk lead"].is_object());
    let sprites = send(
        json!({"method":"spriteOp","op":{"type":"create","name":"Lens","kind":"sprite","width":16,"height":16}}),
    )?;
    assert!(sprites["changes"]["sprites/lens/idle/001.png"].is_string());
    assert!(send(json!({"method":"read","path":"sprites/lens/idle/001.png"})).is_err());
    assert!(
        send(json!({"method":"save","version":version,"changes":{"src/main.c":"@@"}})).is_err()
    );
    assert_eq!(open.as_ref().unwrap().info()?.version, version);
    Ok(())
}

#[test]
fn bridge_manual_midi_and_projectless_errors_are_framed_as_values() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let mut none = None;
    let mut send = |msg| dispatch(serde_json::from_value(msg)?, &mut none, tmp.path());
    assert!(send(json!({"method":"create","path":"relative.wdoc"})).is_err());
    assert!(send(json!({"method":"lastBuild"})).is_err());
    let pages = send(json!({"method":"manual"}))?;
    assert!(pages.as_array().unwrap().iter().any(|p| p["id"] == "music"));
    assert!(send(json!({"method":"page","id":"music"}))?["markdown"]
        .as_str()
        .unwrap()
        .contains("YM2610"));
    assert!(send(json!({"method":"search","query":"ADPCM"}))?
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p["id"] == "music"));
    let data = STANDARD.encode(
        b"MThd\0\0\0\x06\0\0\0\x01\0\x60MTrk\0\0\0\x0c\0\x90\x3c\x7f\x60\x80\x3c\0\0\xff\x2f\0",
    );
    assert_eq!(
        send(json!({"method":"midiInfo","data":data}))?["channels"][0]["polyphony"],
        1
    );
    Ok(())
}
