use super::*;

#[test]
fn opening_a_checkout_does_not_depend_on_a_standalone_document_cache() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let checkout = tmp.path().join("checkout");
    workspace::create(&checkout, &crate::template::for_directory("Checkout")?)?;
    let unavailable = tmp.path().join("unavailable");
    fs::write(&unavailable, b"regular file")?;
    let session = Session::open(&checkout, &unavailable)?;
    assert_eq!(
        session.file("src/main.c")?,
        crate::template::ronin_dodge()["src/main.c"]
    );
    assert_eq!(fs::read(unavailable)?, b"regular file");
    Ok(())
}

#[test]
fn draft_overlays_validate_paths_and_keep_the_saved_document_intact() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("Notes.wdoc");
    let mut session = Session::create(&path, &tmp.path().join("cache"))?;
    let info = session.info()?;
    assert_eq!(info.config.title, "Notes");
    let version = info.version.to_owned();
    let original = fs::read(&path)?;
    let changes = Changes::from([
        ("src/file.c".into(), Some(b"/*draft*/".to_vec())),
        ("README.md".into(), None),
    ]);
    let draft = session.draft(&changes)?;
    assert!(!draft.contains_key("README.md"));
    assert_eq!(draft["src/file.c"], b"/*draft*/");
    assert!(session.file("src/file.c").is_err());
    assert!(session
        .draft(&Changes::from([("README.md/wrong".into(), None)]))
        .is_err());
    assert!(session.save("old-version", &changes).is_err());
    assert_eq!(fs::read(&path)?, original);
    session.save(&version, &Changes::new())?;
    assert_eq!(fs::read(&path)?, original);
    session.save(&version, &changes)?;
    assert_ne!(session.info()?.version, version);
    assert_eq!(session.file("src/file.c")?, b"/*draft*/");
    assert!(session.file("README.md").is_err());
    Ok(())
}

#[test]
fn checkout_publisher_stages_all_writes_before_replacing_the_archive() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    fs::create_dir(root.join(".pixelronin"))?;
    fs::create_dir(root.join("src"))?;
    fs::write(root.join(workspace::ARCHIVE), b"old")?;
    let old = Files::from([
        ("src/old.c".into(), b"previous".to_vec()),
        ("src/keep.h".into(), b"header".to_vec()),
    ]);
    for (k, v) in &old {
        fs::write(root.join(k), v)?;
    }
    let next = Files::from([
        ("src/new.c".into(), b"new".to_vec()),
        ("src/keep.h".into(), b"new header".to_vec()),
    ]);
    let delta = differences(&old, &next);
    fs::write(root.join("src/old.c"), b"concurrent edit")?;
    assert!(publish_checkout(root, &old, b"old", b"new", &delta).is_err());
    assert_eq!(fs::read(root.join("src/keep.h"))?, b"header");
    assert!(!root.join("src/new.c").exists());
    assert_eq!(fs::read(root.join(workspace::ARCHIVE))?, b"old");
    fs::write(root.join("src/old.c"), b"previous")?;
    publish_checkout(root, &old, b"old", b"new", &delta)?;
    assert_eq!(
        fs::read(root.join(workspace::BASE))?,
        hash(b"new").as_bytes()
    );
    assert!(!root.join("src/old.c").exists());
    assert_eq!(fs::read(root.join("src/new.c"))?, b"new");
    Ok(())
}

#[test]
fn malformed_working_settings_keep_the_last_valid_asset_paths() -> Result<()> {
    let base = crate::template::for_directory("Fixture")?;
    let doc = Document::create(&base)?;
    let mut files = base.clone();
    files.insert("pixelronin.json".into(), b"{".to_vec());
    let st = state(doc.encode()?, &doc, files)?;
    assert!(st.config_error.is_some());
    assert_eq!(st.config.sprites, Project::read(&base)?.sprites);
    assert_eq!(st.files["pixelronin.json"], b"{");
    Ok(())
}
