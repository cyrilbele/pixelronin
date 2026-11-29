//! The asset commands edit an in-memory draft. Only a successful mutation is published to the WDoc.
use crate::Reply;
use anyhow::{Context, Result};
use pixelronin_core::archive::Files;
use pixelronin_kit::studio::{differences, Changes, Session};
use std::path::{Path, PathBuf};

pub(crate) fn run(
    path: &Path,
    command: impl FnOnce(&Session, &str, &Files, &mut Files) -> Result<(Reply, bool)>,
) -> Result<Reply> {
    let cache = PathBuf::from(std::env::var_os("HOME").context("missing user home directory")?)
        .join("Library/Caches/org.pixelronin.studio/Projects");
    let mut session = Session::open(path, &cache)?;
    let version = session.info()?.version.to_owned();
    let before = session.draft(&Changes::new())?;
    let mut draft = before.clone();
    let (mut reply, save) = command(&session, &version, &before, &mut draft)?;
    if save {
        session.save(&version, &differences(&before, &draft))?;
    }
    if reply.data.get("library").is_some() {
        let info = session.info()?;
        reply.data["revision"] = info.revision.into();
        reply.data["version"] = info.version.into();
    }
    Ok(reply)
}
