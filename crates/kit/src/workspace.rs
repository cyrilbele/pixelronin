use crate::{
    project::{project_path, Project},
    wdoc::Document,
};
use anyhow::{bail, ensure, Context, Result};
use fs2::FileExt;
use pixelronin_core::{
    archive::{Files, MAX_ARCHIVE},
    hash,
};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

pub const ARCHIVE: &str = "game.wdoc";
pub(crate) const BASE: &str = ".pixelronin/base.sha256";

pub fn read_bounded(path: &Path, limit: usize) -> Result<Vec<u8>> {
    ensure!(
        fs::symlink_metadata(path)
            .with_context(|| format!("cannot open {}", path.display()))?
            .is_file(),
        "expected regular file {}",
        path.display()
    );
    let mut file = File::open(path)?;
    ensure!(
        file.metadata()?.len() <= limit as u64,
        "file exceeds size limit: {}",
        path.display()
    );
    let mut bytes = Vec::new();
    (&mut file).take(limit as u64 + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= limit, "file grew beyond size limit");
    Ok(bytes)
}
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = parent_dir(path);
    let mut tmp = NamedTempFile::new_in(parent)?;
    tmp.write_all(bytes)?;
    tmp.as_file().sync_all()?;
    tmp.persist(path)?;
    Ok(())
}
fn parent_dir(path: &Path) -> &Path {
    path.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}
pub fn require_dir(path: &Path) -> Result<()> {
    ensure!(
        fs::symlink_metadata(path)
            .with_context(|| format!("missing directory {}", path.display()))?
            .is_dir(),
        "expected a directory, found a link or file at {}",
        path.display()
    );
    Ok(())
}
pub fn private_dir(root: &Path, name: &str) -> Result<PathBuf> {
    let p = root.join(name);
    match fs::create_dir(&p) {
        Ok(()) => (),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => require_dir(&p)?,
        Err(e) => return Err(e.into()),
    }
    Ok(p)
}
pub(crate) fn lock(root: &Path) -> Result<File> {
    let dir = private_dir(root, ".pixelronin")?;
    let path = dir.join("write.lock");
    if let Ok(meta) = fs::symlink_metadata(&path) {
        ensure!(meta.is_file(), "invalid project lock");
    }
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    file.lock_exclusive()?;
    Ok(file)
}
pub(crate) fn working_files(root: &Path) -> Result<Files> {
    let mut files = Files::new();
    let mut total = 0;
    for p in [
        "pixelronin.json",
        "README.md",
        "src",
        "include",
        "assets",
        "sprites",
    ] {
        match fs::symlink_metadata(root.join(p)) {
            Ok(_) => walk(root, Path::new(p), &mut files, &mut total)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(e) => return Err(e.into()),
        }
    }
    crate::project::validate_paths(&files)?;
    Ok(files)
}
fn walk(root: &Path, rel: &Path, files: &mut Files, total: &mut usize) -> Result<()> {
    let path = root.join(rel);
    let meta = fs::symlink_metadata(&path)?;
    if meta.is_dir() {
        ensure!(
            rel.components().count() <= 32,
            "project folders nested too deeply"
        );
        for entry in fs::read_dir(path)? {
            let name = entry?.file_name();
            if name == ".DS_Store" {
                continue;
            }
            walk(root, &rel.join(name), files, total)?;
        }
    } else {
        ensure!(
            meta.is_file(),
            "unsupported link or special file {}",
            rel.display()
        );
        let name = rel
            .to_str()
            .context("project paths must be UTF-8")?
            .replace(std::path::MAIN_SEPARATOR, "/");
        ensure!(project_path(&name), "unsupported project path {name:?}");
        let data = read_bounded(&path, 10_000_000)?;
        *total += data.len();
        ensure!(
            *total <= 30_000_000 && files.len() < 1000,
            "project exceeds WDoc limits"
        );
        files.insert(name, data);
    }
    Ok(())
}
/// A projection is written only into our private staging directory, never over an existing project.
pub fn materialize(root: &Path, files: &Files) -> Result<()> {
    Project::read(files)?;
    for (name, data) in files {
        let path = root.join(name);
        fs::create_dir_all(parent_dir(&path))?;
        fs::write(path, data)?;
    }
    Ok(())
}
/// Fill a private staging tree and publish it under a new user-selected directory name.
pub fn publish_directory(destination: &Path, fill: impl FnOnce(&Path) -> Result<()>) -> Result<()> {
    let parent = parent_dir(destination);
    ensure!(
        destination.file_name().is_some(),
        "choose a new directory name"
    );
    fs::create_dir_all(parent)?;
    let stage = tempfile::Builder::new()
        .prefix(".pr-new-")
        .tempdir_in(parent)?;
    fill(stage.path())?;
    fs::create_dir(destination).with_context(|| {
        format!(
            "destination must be a new directory: {}",
            destination.display()
        )
    })?;
    if let Err(err) = fs::rename(stage.path(), destination) {
        // Only an empty placeholder created by this call can be removed here.
        let _ = fs::remove_dir(destination);
        return Err(err).context("could not publish new directory");
    }
    Ok(())
}
fn publish_new(destination: &Path, doc: &Document, bytes: &[u8]) -> Result<()> {
    publish_directory(destination, |stage| {
        materialize(stage, &doc.projection())?;
        fs::create_dir(stage.join(".pixelronin"))?;
        fs::write(stage.join(ARCHIVE), bytes)?;
        fs::write(stage.join(BASE), hash(bytes))?;
        Ok(())
    })
}
pub fn create(destination: &Path, files: &Files) -> Result<()> {
    let doc = Document::create(files)?;
    let bytes = doc.encode()?;
    publish_new(destination, &doc, &bytes)
}
pub fn open(archive: &Path, destination: &Path) -> Result<()> {
    let bytes = read_bounded(archive, MAX_ARCHIVE)?;
    let doc = Document::read(&bytes)?;
    publish_new(destination, &doc, &bytes)
}
fn current(root: &Path) -> Result<(Vec<u8>, Document)> {
    let bytes = read_bounded(&root.join(ARCHIVE), MAX_ARCHIVE)?;
    let doc = Document::read(&bytes)?;
    Ok((bytes, doc))
}
pub fn read(root: &Path) -> Result<Document> {
    Ok(current(root)?.1)
}

pub struct Snapshot {
    pub files: Files,
    pub revision: String,
    pub changed: bool,
}
pub fn save(root: &Path) -> Result<Snapshot> {
    require_dir(root)?;
    let _guard = lock(root)?;
    let (bytes, mut doc) = current(root)?;
    let baseline = String::from_utf8(read_bounded(&root.join(BASE), 64)?)?;
    let before = hash(&bytes);
    let working = working_files(root)?;
    let mut files = working.clone();
    Project::read(&files)?;
    if baseline != before && doc.projection() != files {
        bail!("WDoc conflict: game.wdoc changed outside this checkout. Preserve the local edits and use `pixelronin open game.wdoc another-folder` to compare both versions.");
    }
    crate::graphics::synchronize(&doc.projection(), &mut files)?;
    let changed = doc.save(&files)?;
    let after = if changed {
        let updated = doc.encode()?;
        ensure!(
            read_bounded(&root.join(ARCHIVE), MAX_ARCHIVE)? == bytes,
            "WDoc changed during save"
        );
        let derived = crate::studio::differences(&working, &files);
        if derived.is_empty() {
            write_atomic(&root.join(ARCHIVE), &updated)?;
        } else {
            crate::studio::publish_checkout(root, &working, &bytes, &updated, &derived)?;
        }
        hash(&updated)
    } else {
        before
    };
    if after != baseline {
        write_atomic(&root.join(BASE), after.as_bytes())?;
    }
    Ok(Snapshot {
        files: doc.projection(),
        revision: doc.revision()?,
        changed,
    })
}
/// Restore into a new checkout to keep any unsaved files in the original directory intact.
pub fn checkout_revision(root: &Path, id: &str, destination: &Path) -> Result<()> {
    let mut doc = read(root)?;
    let files = doc.from_revision(id)?;
    doc.save(&files)?;
    let bytes = doc.encode()?;
    publish_new(destination, &doc, &bytes)
}
