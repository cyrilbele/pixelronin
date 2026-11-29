use super::*;

fn checkout(root: &Path) -> Result<std::path::PathBuf> {
    let p = root.join("project");
    command(root, &["new", "project"])?;
    Ok(p)
}
#[test]
fn project_commands_keep_revisions_and_open_an_independent_copy() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let root = checkout(temp.path())?;
    let old = command(&root, &["history"])?.data["revisions"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(command(&root, &["save"])?.data["changed"], false);
    fs::write(root.join("README.md"), "new content")?;
    assert_eq!(command(&root, &["save"])?.data["changed"], true);
    let restored = temp.path().join("restored");
    command(&root, &["restore", &old, restored.to_str().unwrap()])?;
    assert_ne!(fs::read(restored.join("README.md"))?, b"new content");
    let opened = temp.path().join("copy");
    command(
        &root,
        &[
            "open",
            root.join("game.wdoc").to_str().unwrap(),
            opened.to_str().unwrap(),
        ],
    )?;
    assert_eq!(fs::read(opened.join("README.md"))?, b"new content");
    Ok(())
}
