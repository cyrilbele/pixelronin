use super::*;

#[test]
fn dispatch_preserves_pending_overlays_and_reports_version_conflicts() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let cache = tmp.path().join("cache");
    let mut session = None;
    let mut send = |msg: Value| dispatch(serde_json::from_value(msg)?, &mut session, &cache);
    assert!(send(json!({"method":"create","path":"relative.wdoc"})).is_err());
    let doc = tmp.path().join("game.wdoc");
    let version = send(json!({"method":"create","path":doc}))?["version"].clone();
    let source = |m: &str| json!({"method":m,"path":"src/main.c"});
    let original = send(source("read"))?["content"].clone();
    let music = send(json!({"method":"audioLibrary"}))?;
    assert!(music["library"]["songs"].as_array().unwrap().len() >= 2);
    assert!(music["presets"]["Silk lead"].is_object());
    let op = send(json!({"method":"spriteOp","op":{"type":"list"}}))?;
    assert!(op["library"]["resources"]
        .as_array()
        .unwrap()
        .iter()
        .any(|r| r["id"] == "ronin"));
    assert!(
        send(json!({"method":"save","version":version,"changes":{"src/main.c":"!*"}})).is_err()
    );
    assert_eq!(send(source("read"))?["content"], original);
    let v = send(json!({"method":"save","version":version,"changes":{"src/unit.c":"aW50IHg7"}}))?;
    assert_ne!(v["version"], version);
    assert!(send(json!({"method":"save","version":version,"changes":{}})).is_err());
    let copy = tmp.path().join("other.wdoc");
    let other = send(json!({"method":"copy","path":copy,"changes":{"src/unit.c":null}}))?;
    assert_eq!(other["path"], json!(copy.canonicalize()?));
    assert!(send(json!({"method":"read","path":"src/unit.c"})).is_err());
    send(json!({"method":"open","path":doc}))?;
    assert!(send(json!({"method":"lastBuild"}))?.is_null());
    assert_eq!(send(json!({"method":"reload"}))?["version"], v["version"]);
    assert_eq!(
        send(json!({"method":"read","path":"src/unit.c"}))?["content"],
        "aW50IHg7"
    );
    assert!(!send(json!({"method":"manual"}))?
        .as_array()
        .unwrap()
        .is_empty());
    assert!(send(json!({"method":"page","id":"studio"}))?["markdown"]
        .as_str()
        .unwrap()
        .contains("Studio"));
    assert!(!send(json!({"method":"search","query":"sound"}))?
        .as_array()
        .unwrap()
        .is_empty());
    let midi =
        b"MThd\0\0\0\x06\0\0\0\x01\0\x60MTrk\0\0\0\x0c\0\x90\x3c\x7f\x60\x80\x3c\0\0\xff\x2f\0";
    let data = STANDARD.encode(midi);
    assert_eq!(
        send(json!({"method":"midiInfo","data":data}))?["channels"][0]["polyphony"],
        1
    );
    let song = send(
        json!({"method":"midiSong","name":"Bridge","data":data,"mapping":{"1":[0]},"instruments":{"1":{"preset":"Silk lead","sample":null}},"sample":null,"changes":{}}),
    )?;
    assert_eq!(song["name"], "Bridge");
    Ok(())
}
