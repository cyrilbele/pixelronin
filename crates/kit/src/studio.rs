//! Document sessions shared by the Finder app and headless integration checks.
use crate::{
    build,
    project::{project_path, Project},
    template,
    wdoc::Document,
    workspace,
};
use anyhow::{bail, ensure, Context, Result};
use pixelronin_core::{
    archive::{Files, MAX_ARCHIVE},
    hash,
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

pub type Changes = BTreeMap<String, Option<Vec<u8>>>;

struct State {
    archive: Vec<u8>,
    files: Files,
    version: String,
    revision: String,
    config: Project,
    config_error: Option<String>,
}

#[derive(Serialize)]
pub struct FileInfo<'a> {
    pub path: &'a str,
    pub bytes: usize,
}

#[derive(Serialize)]
pub struct Info<'a> {
    pub path: &'a Path,
    pub checkout: bool,
    pub version: &'a str,
    pub revision: &'a str,
    pub config: &'a Project,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub config_error: Option<&'a str>,
    pub files: Vec<FileInfo<'a>>,
}

pub struct Session {
    path: PathBuf,
    checkout: bool,
    cache: PathBuf,
    state: State,
}

fn state(archive: Vec<u8>, doc: &Document, files: Files) -> Result<State> {
    // A CLI checkout can contain unfinished settings. Keep its working bytes editable
    // and use the archived settings to locate assets until the user corrects them.
    let (config, config_error) = match Project::read(&files) {
        Ok(config) => (config, None),
        Err(error) => (
            Project::read(&doc.projection())?,
            Some(format!("{error:#}")),
        ),
    };
    let mut digest = Sha256::new();
    digest.update(Sha256::digest(&archive));
    for (name, data) in &files {
        digest.update((name.len() as u64).to_le_bytes());
        digest.update(name.as_bytes());
        digest.update(Sha256::digest(data));
    }
    Ok(State {
        archive,
        files,
        version: hex::encode(digest.finalize()),
        revision: doc.revision()?,
        config,
        config_error,
    })
}

fn load(path: &Path, checkout: bool) -> Result<State> {
    let archive = workspace::read_bounded(path, MAX_ARCHIVE)?;
    let doc = Document::read(&archive)?;
    let files = if checkout {
        let root = path.parent().context("project folder is missing")?;
        let files = workspace::working_files(root)?;
        let base = workspace::read_bounded(&root.join(workspace::BASE), 64)?;
        ensure!(base == hash(&archive).as_bytes() || files == doc.projection(),
            "WDoc conflict: the archive and the working files have diverged. Open a separate copy to compare changes.");
        files
    } else {
        doc.projection()
    };
    state(archive, &doc, files)
}

fn new_file(path: &Path, data: &[u8]) -> Result<()> {
    let parent = path.parent().context("choose a WDoc file in a directory")?;
    let mut temp = NamedTempFile::new_in(parent)?;
    temp.write_all(data)?;
    temp.as_file().sync_all()?;
    temp.persist_noclobber(path)
        .with_context(|| format!("choose a new WDoc filename: {}", path.display()))?;
    Ok(())
}

impl Session {
    pub fn create(path: &Path, cache: &Path) -> Result<Self> {
        Self::create_from(path, cache, "ronin-dodge")
    }

    pub fn create_from(path: &Path, cache: &Path, template_name: &str) -> Result<Self> {
        let stem = path
            .file_stem()
            .and_then(|v| v.to_str())
            .context("choose a project name")?;
        let mut files = template::named(template_name, stem)?;
        let mut config = Project::read(&files)?;
        if !stem.trim().is_empty() && stem.len() <= 32 && !stem.chars().any(char::is_control) {
            config.title = stem.trim().to_owned();
            let mut data = serde_json::to_vec_pretty(&config)?;
            data.push(b'\n');
            files.insert("pixelronin.json".into(), data);
        }
        new_file(path, &Document::create(&files)?.encode()?)?;
        Self::open(path, cache)
    }

    pub fn open(path: &Path, cache: &Path) -> Result<Self> {
        let selection = path
            .canonicalize()
            .with_context(|| format!("cannot open {}", path.display()))?;
        let path = if selection.is_dir() {
            selection.join(workspace::ARCHIVE)
        } else {
            selection
        };
        let parent = path.parent().context("missing project folder")?;
        let checkout = path.file_name().is_some_and(|v| v == workspace::ARCHIVE)
            && parent.join(workspace::BASE).is_file();
        let cache = if checkout {
            parent.to_owned()
        } else {
            fs::create_dir_all(cache)?;
            workspace::private_dir(cache, &hash(path.as_os_str().as_encoded_bytes()))?
        };
        let _guard = workspace::lock(&cache)?;
        let state = load(&path, checkout)?;
        Ok(Self {
            path,
            checkout,
            cache,
            state,
        })
    }

    pub fn info(&self) -> Result<Info<'_>> {
        Ok(Info {
            path: &self.path,
            checkout: self.checkout,
            version: &self.state.version,
            revision: &self.state.revision,
            config: &self.state.config,
            config_error: self.state.config_error.as_deref(),
            files: self
                .state
                .files
                .iter()
                .map(|(name, data)| FileInfo {
                    path: name,
                    bytes: data.len(),
                })
                .collect(),
        })
    }

    pub fn file(&self, path: &str) -> Result<&[u8]> {
        self.state
            .files
            .get(path)
            .map(Vec::as_slice)
            .context("file is not in this project")
    }

    pub fn draft(&self, changes: &Changes) -> Result<Files> {
        let mut files = self.state.files.clone();
        for (name, data) in changes {
            ensure!(project_path(name), "unsupported project path {name:?}");
            match data {
                Some(data) => {
                    ensure!(data.len() <= 10_000_000, "project file exceeds 10 MB");
                    files.insert(name.clone(), data.clone());
                }
                None => {
                    ensure!(files.remove(name).is_some(), "file does not exist: {name}");
                }
            }
        }
        ensure!(
            files.len() <= 1000 && files.values().map(Vec::len).sum::<usize>() <= 30_000_000,
            "project exceeds WDoc limits"
        );
        Ok(files)
    }

    pub fn sync_graphics(&self, files: &mut Files) -> Result<()> {
        crate::graphics::synchronize(&Document::read(&self.state.archive)?.projection(), files)
    }

    fn next(&self, changes: &Changes) -> Result<(Files, Document, Vec<u8>)> {
        let mut files = self.draft(changes)?;
        let mut doc = Document::read(&self.state.archive)?;
        crate::graphics::synchronize(&doc.projection(), &mut files)?;
        let archive = if doc.save(&files)? {
            doc.encode()?
        } else {
            self.state.archive.clone()
        };
        Ok((files, doc, archive))
    }

    fn verify(&self, version: &str) -> Result<()> {
        ensure!(
            version == self.state.version
                && load(&self.path, self.checkout)
                    .context("Cannot verify the project on disk. Save a copy to keep your edits.")?
                    .version
                    == version,
            "Project changed on disk. Save a copy to keep your edits, or reload the project."
        );
        Ok(())
    }

    pub fn save(&mut self, version: &str, changes: &Changes) -> Result<()> {
        let _guard = workspace::lock(&self.cache)?;
        self.verify(version)?;
        let (files, doc, archive) = self.next(changes)?;
        let next = state(archive, &doc, files)?;
        if next.version != self.state.version {
            let parent = self.path.parent().context("missing project folder")?;
            if self.checkout {
                let changes = differences(&self.state.files, &next.files);
                publish_checkout(
                    parent,
                    &self.state.files,
                    &self.state.archive,
                    &next.archive,
                    &changes,
                )?;
            } else {
                ensure!(
                    workspace::read_bounded(&self.path, MAX_ARCHIVE)? == self.state.archive,
                    "WDoc changed during save"
                );
                workspace::write_atomic(&self.path, &next.archive)?;
            }
        }
        self.state = next;
        Ok(())
    }

    pub fn save_copy(&self, path: &Path, changes: &Changes) -> Result<()> {
        let (_, _, archive) = self.next(changes)?;
        new_file(path, &archive)
    }

    pub fn reload(&mut self) -> Result<()> {
        let _guard = workspace::lock(&self.cache)?;
        self.state = load(&self.path, self.checkout)?;
        Ok(())
    }

    pub fn build(&self, version: &str) -> Result<build::Build> {
        build::build_with(&self.cache, || {
            let _guard = workspace::lock(&self.cache)?;
            self.verify(version)?;
            if self.checkout {
                ensure!(
                    Document::read(&self.state.archive)?.projection() == self.state.files,
                    "Save the working files before building this WDoc revision."
                );
            }
            Ok(workspace::Snapshot {
                files: self.state.files.clone(),
                revision: self.state.revision.clone(),
                changed: false,
            })
        })
    }

    pub fn audition(&self, changes: &Changes) -> Result<build::Build> {
        let mut draft = self.draft(changes)?;
        let mut lib = crate::composer::seed(&mut draft)?;
        // Audition transport sends its own start command after the sound CPU boots.
        lib.startup = None;
        let mut board = crate::template::ronin_dodge();
        for sample in &lib.samples {
            board.insert(sample.path.clone(), draft[&sample.path].clone());
        }
        lib.store(&mut board)?;
        board.insert(
            "src/main.c".into(),
            b"#include \"pixelronin.h\"\nint main(void){pr_init();for(;;)pr_vblank();}\n".to_vec(),
        );
        let scratch = workspace::private_dir(&self.cache, ".pixelronin")?;
        let root = workspace::private_dir(&scratch, "audition")?;
        build::build_with(&root, || {
            Ok(workspace::Snapshot {
                files: board,
                revision: self.state.revision.clone(),
                changed: false,
            })
        })
    }
    pub fn last_build(&self) -> Result<PathBuf> {
        build::current(&self.cache)
    }
}

// Project names have already passed Project::read. Recheck each parent on disk
// before publishing so an unrelated link cannot redirect an edit outside the checkout.
fn location(root: &Path, name: &str) -> Result<PathBuf> {
    let mut at = root.to_owned();
    let mut parts = name.split('/').peekable();
    while let Some(part) = parts.next() {
        if parts.peek().is_some() {
            at = workspace::private_dir(&at, part)?;
        } else {
            at.push(part);
        }
    }
    Ok(at)
}

/// Compute the byte-level overlay needed to turn one project draft into another.
pub fn differences(old: &Files, new: &Files) -> Changes {
    let mut changes: Changes = new
        .iter()
        .filter(|(k, v)| old.get(*k) != Some(v))
        .map(|(k, v)| (k.clone(), Some(v.clone())))
        .collect();
    changes.extend(
        old.keys()
            .filter(|k| !new.contains_key(*k))
            .map(|k| (k.clone(), None)),
    );
    changes
}

pub(crate) fn publish_checkout(
    root: &Path,
    prior_files: &Files,
    prior_archive: &[u8],
    next_archive: &[u8],
    changes: &Changes,
) -> Result<()> {
    let stage = tempfile::Builder::new()
        .prefix(".studio-save-")
        .tempdir_in(root.join(".pixelronin"))?;
    let mut updates = Vec::new();
    for (name, data) in changes {
        if prior_files.get(name) == data.as_ref() {
            continue;
        }
        let path = location(root, name)?;
        let prior = prior_files.get(name);
        match prior {
            Some(bytes) => ensure!(
                &workspace::read_bounded(&path, 10_000_000)? == bytes,
                "file changed during save: {name}"
            ),
            None => ensure!(
                matches!(fs::symlink_metadata(&path), Err(ref err) if err.kind() == std::io::ErrorKind::NotFound),
                "file already exists: {name}"
            ),
        }
        let staged = stage.path().join(updates.len().to_string());
        if let Some(data) = data {
            fs::write(&staged, data)?;
            if prior.is_some() {
                fs::set_permissions(&staged, fs::metadata(&path)?.permissions())?;
            }
        }
        updates.push((path, staged, prior, data.is_some()));
    }
    let archive = root.join(workspace::ARCHIVE);
    ensure!(
        workspace::read_bounded(&archive, MAX_ARCHIVE)? == prior_archive,
        "WDoc changed during save"
    );
    let mut written = 0;
    let result = (|| -> Result<()> {
        for (path, staged, _, exists) in &updates {
            if *exists {
                fs::rename(staged, path)?;
            } else {
                fs::remove_file(path)?;
            }
            written += 1;
        }
        workspace::write_atomic(&archive, next_archive)?;
        Ok(())
    })();
    if let Err(err) = result {
        for (path, _, prior, _) in updates[..written].iter().rev() {
            match prior {
                Some(bytes) => workspace::write_atomic(path, bytes)
                    .context("restoring the previous working file")?,
                None => fs::remove_file(path).context("rolling back the new working file")?,
            }
        }
        bail!("could not save project: {err:#}");
    }
    // The CLI also reconciles a stale base if the committed archive matches the projection.
    workspace::write_atomic(&root.join(workspace::BASE), hash(next_archive).as_bytes())
}

#[cfg(test)]
#[path = "../tests/unit/session.rs"]
mod tests;
