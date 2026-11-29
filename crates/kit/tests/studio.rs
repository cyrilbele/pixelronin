use pixelronin_kit::{
    audio::Score,
    studio::{Changes, Session},
    template,
    wdoc::Document,
    workspace,
};
use serde_json::{json, Value};
use std::{
    fs,
    sync::{Arc, Barrier},
    thread,
};
use tempfile::tempdir;

fn edit(path: &str, data: &[u8]) -> Changes {
    Changes::from([(path.to_owned(), Some(data.to_vec()))])
}

#[test]
fn standalone_project_saves_all_assets_and_does_not_rewrite_an_unchanged_revision() {
    let temp = tempdir().unwrap();
    let path = temp.path().join("My game Ω.wdoc");
    let cache = temp.path().join("cache");
    let mut session = Session::create(&path, &cache).unwrap();
    let first = fs::read(&path).unwrap();
    assert_eq!(session.info().unwrap().config.title, "My game Ω");
    let version = session.info().unwrap().version.to_owned();
    session.save(&version, &Changes::new()).unwrap();
    assert_eq!(fs::read(&path).unwrap(), first);
    assert!(Session::create(&path, &cache).is_err());
    let score = serde_json::to_vec(&Score::default()).unwrap();
    let mut changes = edit("src/main.c", b"int main(void){return 0;}\n");
    let new_png = session.file("assets/fix.png").unwrap().to_vec();
    changes.insert("assets/sprites.png".to_owned(), Some(new_png.clone()));
    changes.insert("assets/audio.json".into(), Some(score.clone()));
    session.save(&version, &changes).unwrap();
    let reopened = Session::open(&path, &cache).unwrap();
    assert_eq!(reopened.file("assets/sprites.png").unwrap(), new_png);
    assert_eq!(reopened.file("assets/audio.json").unwrap(), score);
    assert_eq!(
        reopened.file("src/main.c").unwrap(),
        b"int main(void){return 0;}\n"
    );
    let doc = Document::read(&fs::read(path).unwrap()).unwrap();
    assert_eq!(doc.history().unwrap().len(), 2);
    assert_eq!(
        doc.from_revision(&Document::read(&first).unwrap().revision().unwrap())
            .unwrap(),
        Document::read(&first).unwrap().projection()
    );
}

#[test]
fn simultaneous_studio_saves_detect_a_conflict_and_the_losing_edits_can_be_forked() {
    let temp = tempdir().unwrap();
    let path = temp.path().join("One.wdoc");
    let cache = temp.path().join("cache");
    let left = Session::create(&path, &cache).unwrap();
    let right = Session::open(&path, &cache).unwrap();
    let barrier = Arc::new(Barrier::new(2));
    let handles = [left, right]
        .into_iter()
        .enumerate()
        .map(|(i, mut session)| {
            let barrier = Arc::clone(&barrier);
            thread::spawn(move || {
                let version = session.info().unwrap().version.to_owned();
                let data = format!("// author {i}\n").into_bytes();
                let changes = edit("src/main.c", &data);
                barrier.wait();
                let saved = session.save(&version, &changes);
                (session, data, saved)
            })
        })
        .collect::<Vec<_>>();
    let mut rows = handles
        .into_iter()
        .map(|h| h.join().unwrap())
        .collect::<Vec<_>>();
    rows.sort_by_key(|(_, _, r)| r.is_err());
    assert!(rows[0].2.is_ok());
    assert!(rows[1]
        .2
        .as_ref()
        .unwrap_err()
        .to_string()
        .contains("changed on disk"));
    let copy = temp.path().join("Recovered.wdoc");
    let losing = &rows[1];
    losing
        .0
        .save_copy(&copy, &edit("src/main.c", &losing.1))
        .unwrap();
    assert!(losing.0.save_copy(&path, &Changes::new()).is_err());
    assert_eq!(
        Session::open(&path, &cache)
            .unwrap()
            .file("src/main.c")
            .unwrap(),
        rows[0].1
    );
    assert_eq!(
        Session::open(&copy, &cache)
            .unwrap()
            .file("src/main.c")
            .unwrap(),
        rows[1].1
    );
}

#[test]
fn checkout_tracks_external_sources_and_rejects_failed_multi_file_edits_without_partial_changes() {
    let temp = tempdir().unwrap();
    let root = temp.path().join("Working checkout");
    workspace::create(&root, &template::ronin_dodge()).unwrap();
    let original = fs::read(root.join("game.wdoc")).unwrap();
    let src = root.join("src/main.c");
    fs::write(&src, b"// saved by another editor\n").unwrap();
    let mut session = Session::open(&root, &temp.path().join("cache")).unwrap();
    assert!(session.info().unwrap().checkout);
    let version = session.info().unwrap().version.to_owned();
    assert_eq!(
        session.file("src/main.c").unwrap(),
        b"// saved by another editor\n"
    );
    let mut invalid = edit("include/tools.h", b"void jump(void);\n");
    invalid.insert("src/main.c".to_owned(), None);
    assert!(session.save(&version, &invalid).is_err());
    assert_eq!(fs::read(root.join("game.wdoc")).unwrap(), original);
    assert!(!root.join("include/tools.h").exists());
    assert!(src.is_file());
    session
        .save(&version, &edit("include/tools.h", b"void jump(void);\n"))
        .unwrap();
    assert_eq!(
        fs::read(root.join("include/tools.h")).unwrap(),
        b"void jump(void);\n"
    );
    assert_eq!(
        workspace::read(&root).unwrap().projection()["src/main.c"],
        b"// saved by another editor\n"
    );
    let version = session.info().unwrap().version.to_owned();
    fs::write(&src, b"// new outside edit\n").unwrap();
    assert!(session
        .save(&version, &edit("src/main.c", b"// competing edit\n"))
        .is_err());
    session.reload().unwrap();
    assert_eq!(
        session.file("src/main.c").unwrap(),
        b"// new outside edit\n"
    );
}

#[test]
fn score_limits_and_compilation_keep_notes_and_effects_in_the_sound_rom() {
    let initial = serde_json::to_value(Score::default()).unwrap();
    let parse = |value: &Value| Score::read(&serde_json::to_vec(value).unwrap());
    let base = parse(&initial).unwrap().assembly();
    for (path, value) in [
        ("/schema", json!(2)),
        ("/bpm", json!(39)),
        ("/bpm", json!(301)),
        ("/voices/0/steps", json!([])),
        ("/voices/1/steps", json!([null])),
        ("/voices/0/steps/0", json!(97)),
        ("/voices/1/steps/0", json!(23)),
        ("/voices/0/volume", json!(16)),
        ("/effects/2/duration_ms", json!(961)),
        ("/effects/1/duration_ms", json!(19)),
        ("/effects/0/note", json!(97)),
    ] {
        let mut score = initial.clone();
        *score.pointer_mut(path).unwrap() = value;
        assert!(parse(&score).is_err(), "{path}");
    }
    let mut unknown = initial.clone();
    unknown["typo"] = json!(true);
    assert!(parse(&unknown).is_err());
    for (path, value) in [
        ("/voices/0/steps/0", json!(70)),
        ("/voices/0/steps/4", Value::Null),
        ("/bpm", json!(113)),
        ("/effects/1/note", json!(80)),
        ("/effects/2/duration_ms", json!(600)),
        ("/music_enabled", json!(true)),
        ("/looped", json!(false)),
    ] {
        let mut score = initial.clone();
        *score.pointer_mut(path).unwrap() = value;
        assert_ne!(parse(&score).unwrap().assembly(), base, "{path}");
    }
}

#[test]
fn unfinished_checkout_settings_can_be_repaired_in_the_open_session() {
    let temp = tempdir().unwrap();
    let root = temp.path().join("checkout");
    let original = template::ronin_dodge();
    workspace::create(&root, &original).unwrap();
    fs::write(root.join("pixelronin.json"), b"{").unwrap();
    let mut session = Session::open(&root, &temp.path().join("cache")).unwrap();
    let info = session.info().unwrap();
    assert_eq!(info.config.title, "Ronin Dodge");
    assert!(info
        .config_error
        .unwrap()
        .contains("invalid pixelronin.json"));
    let version = info.version.to_owned();
    assert_eq!(session.file("pixelronin.json").unwrap(), b"{");
    assert!(session.save(&version, &Changes::new()).is_err());
    session
        .save(
            &version,
            &edit("pixelronin.json", &original["pixelronin.json"]),
        )
        .unwrap();
    assert!(session.info().unwrap().config_error.is_none());
    assert_eq!(
        fs::read(root.join("pixelronin.json")).unwrap(),
        original["pixelronin.json"]
    );
}
