use pixelronin_core::archive::{self, Files};
use pixelronin_kit::{docs, project::Project, replay::Replay, template, wdoc::Document, workspace};
use std::fs;
use tempfile::tempdir;

#[test]
fn wdoc_roundtrips_binary_assets_and_retains_prior_revisions_on_revert() {
    let original = template::ronin_dodge();
    let mut modified = original.clone();
    modified.insert("assets/notes.bin".into(), vec![0, 1, 255, 0, 109]);
    let mut doc = Document::create(&original).unwrap();
    let first = doc.revision().unwrap();
    assert!(!doc.save(&original).unwrap());
    assert!(doc.save(&modified).unwrap());
    let second = doc.revision().unwrap();
    assert!(doc.save(&original).unwrap());
    let last = doc.revision().unwrap();
    assert_ne!(first, last);
    let bytes = doc.encode().unwrap();
    let loaded = Document::read(&bytes).unwrap();
    assert_eq!(loaded.projection(), original);
    assert_eq!(loaded.from_revision(&first).unwrap(), original);
    assert_eq!(loaded.from_revision(&second).unwrap(), modified);
    assert_eq!(
        loaded
            .history()
            .unwrap()
            .into_iter()
            .map(|r| r.0)
            .collect::<Vec<_>>(),
        [first, second, last]
    );
    assert_eq!(bytes, loaded.encode().unwrap());
}

#[test]
fn manifestless_wrapped_project_migrates_and_preserves_custom_cover_and_attachments() {
    let initial = template::ronin_dodge();
    let mut contents =
        archive::unpack(&Document::create(&initial).unwrap().encode().unwrap()).unwrap();
    contents.remove("manifest.json");
    contents.insert(
        "index.html".into(),
        b"<!doctype html><h1>Mon jeu</h1>".to_vec(),
    );
    contents.insert("wdoc-attachment/notes.txt".into(), b"a note".to_vec());
    let wrapped: Files = contents
        .iter()
        .map(|(name, bytes)| (format!("Dossier/{name}"), bytes.clone()))
        .collect();
    let mut doc = Document::read(&archive::pack(&wrapped).unwrap()).unwrap();
    assert!(doc.save(&initial).unwrap());
    assert_eq!(doc.history().unwrap().len(), 1);
    let mut updated = initial;
    updated.insert("src/extra.c".into(), vec![]);
    doc.save(&updated).unwrap();
    let saved = archive::unpack(&doc.encode().unwrap()).unwrap();
    assert_eq!(saved["index.html"], contents["index.html"]);
    assert_eq!(saved["wdoc-attachment/notes.txt"], b"a note");
    assert!(saved.contains_key("manifest.json"));
}

#[test]
fn corruption_repeated_json_members_and_unsupported_signatures_fail_closed() {
    let source = template::ronin_dodge();
    let mut doc = Document::create(&source).unwrap();
    let mut changed = source.clone();
    changed.insert("README.md".into(), b"version 2".to_vec());
    doc.save(&changed).unwrap();
    let original = archive::unpack(&doc.encode().unwrap()).unwrap();
    for key in [
        String::from("wdoc-attachment/project/src/main.c"),
        original
            .keys()
            .find(|n| n.starts_with("revisions/") && n.ends_with("main.c"))
            .unwrap()
            .clone(),
    ] {
        let mut bad = original.clone();
        bad.get_mut(&key).unwrap().push(7);
        assert!(Document::read(&archive::pack(&bad).unwrap()).is_err());
    }
    let mut duplicates = original.clone();
    let manifest = std::str::from_utf8(&original["manifest.json"]).unwrap();
    let dup = format!(r#"{{"manifestV\u0065rsion":"0.1",{}"#, &manifest[1..]);
    duplicates.insert("manifest.json".into(), dup.into_bytes());
    assert!(Document::read(&archive::pack(&duplicates).unwrap()).is_err());
    let mut signed = doc;
    signed.manifest["signatures"]["document"] = serde_json::json!([{}]);
    assert!(signed.encode().is_err());
}

#[test]
fn existing_destinations_conflicts_and_recovery_preserve_user_edits() {
    let temp = tempdir().unwrap();
    let a = temp.path().join("A");
    let b = temp.path().join("B");
    let original = template::ronin_dodge();
    workspace::create(&a, &original).unwrap();
    workspace::open(&a.join("game.wdoc"), &b).unwrap();
    assert!(workspace::open(&a.join("game.wdoc"), &b).is_err());
    let initial = workspace::read(&a).unwrap().revision().unwrap();
    fs::write(a.join("README.md"), "first editor").unwrap();
    fs::write(b.join("README.md"), "second editor").unwrap();
    workspace::save(&a).unwrap();
    let external = fs::read(a.join("game.wdoc")).unwrap();
    fs::write(b.join("game.wdoc"), &external).unwrap();
    assert!(workspace::save(&b)
        .err()
        .unwrap()
        .to_string()
        .contains("conflict"));
    assert_eq!(fs::read(b.join("game.wdoc")).unwrap(), external);
    assert_eq!(
        fs::read_to_string(b.join("README.md")).unwrap(),
        "second editor"
    );
    let restored = temp.path().join("restored");
    workspace::checkout_revision(&a, &initial, &restored).unwrap();
    assert_eq!(
        fs::read(restored.join("README.md")).unwrap(),
        original["README.md"]
    );
    assert_eq!(
        fs::read_to_string(a.join("README.md")).unwrap(),
        "first editor"
    );
}

#[test]
fn paths_denormalizing_to_the_same_file_or_folder_are_rejected() {
    for (first, next) in [
        ("src/A/a.c", "src/a/b.c"),
        ("assets/é.bin", "assets/e\u{301}.bin"),
        ("src/branch", "src/branch/child.c"),
        ("include/a.h", "include/../a.h"),
    ] {
        let mut files = template::ronin_dodge();
        files.insert(first.into(), vec![1]);
        files.insert(next.into(), vec![2]);
        assert!(Project::read(&files).is_err(), "{first} {next}");
    }
}

#[test]
fn replay_masks_have_frame_boundaries_validate_hashes_and_reject_bad_events() {
    let bytes=br#"{"schema":1,"cartridge_sha256":"abc","events":[{"frame":2,"buttons":8},{"frame":5,"buttons":0}]}"#;
    let r = Replay::read(bytes, "abc").unwrap();
    assert_eq!(
        (1..7).map(|f| r.buttons(f)).collect::<Vec<_>>(),
        [0, 8, 8, 8, 0, 0]
    );
    assert!(Replay::read(bytes, "xyz").is_err());
    for bad in [
        r#"[{"frame":1,"buttons":512}]"#,
        r#"[{"frame":0,"buttons":1}]"#,
        r#"[{"frame":2,"buttons":0},{"frame":1,"buttons":1}]"#,
    ] {
        assert!(Replay::read(
            format!(r#"{{"schema":1,"events":{bad}}}"#).as_bytes(),
            "abc"
        )
        .is_err());
    }
}

#[test]
fn embedded_markdown_can_be_found_by_terms_in_different_paragraphs() {
    let hits = docs::search("RÉVISION sauvegarder");
    assert_eq!(hits.first().unwrap().id, "projets-wdoc");
    assert!(docs::search("inexistantdsjr").is_empty());
    assert!(docs::search(" ").is_empty());
    assert_eq!(docs::search("palette")[0].id, "graphismes");
    let heart = docs::search("coeur");
    assert!(heart.iter().any(|hit| hit.excerpt.contains("cœur")));
    let stereo = docs::search("entrelacés")
        .into_iter()
        .find(|hit| hit.id == "machine")
        .unwrap();
    assert!(stereo.excerpt.contains("entrelacés"));
    let network = docs::search("reseau")
        .into_iter()
        .find(|hit| hit.id == "machine")
        .unwrap();
    assert!(network.excerpt.starts_with('…') && network.excerpt.contains("réseau"));
    let index = docs::markdown_index();
    assert!(docs::PAGES
        .iter()
        .all(|page| index.contains(&format!("]({}.md)", page.id))));
    for h in docs::search("VBlank") {
        let page = docs::PAGES.iter().find(|p| p.id == h.id).unwrap();
        assert!((1..=page.markdown.lines().count()).contains(&h.line));
    }
}
