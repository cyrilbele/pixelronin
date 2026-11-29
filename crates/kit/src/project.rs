use anyhow::{ensure, Context, Result};
use pixelronin_core::{
    archive::{safe_path, Files},
    valid_id, PROFILE,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use unicode_normalization::UnicodeNormalization;

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Project {
    pub schema: u32,
    pub id: String,
    pub title: String,
    pub profile: String,
    pub sprites: String,
    pub fix: String,
    #[serde(default)]
    pub strict_palette: bool,
}
impl Project {
    pub fn read(files: &Files) -> Result<Self> {
        let config: Self = serde_json::from_slice(
            files
                .get("pixelronin.json")
                .context("missing pixelronin.json")?,
        )
        .context("invalid pixelronin.json")?;
        ensure!(
            config.schema == 1 && config.profile == PROFILE,
            "unsupported project schema or cartridge profile"
        );
        ensure!(valid_id(&config.id),"id must start with a lowercase letter and contain at most 16 lowercase ASCII letters, digits or underscores");
        ensure!(
            !config.title.trim().is_empty()
                && config.title.len() <= 32
                && !config.title.chars().any(char::is_control),
            "title must be 1–32 UTF-8 bytes"
        );
        for name in [&config.sprites, &config.fix] {
            ensure!(
                name.starts_with("assets/") && name.ends_with(".png") && files.contains_key(name),
                "missing configured PNG asset {name:?}"
            );
        }
        ensure!(files.contains_key("src/main.c"), "missing src/main.c");
        validate_paths(files)?;
        Ok(config)
    }
}

pub fn project_path(name: &str) -> bool {
    safe_path(name)
        && (matches!(name, "pixelronin.json" | "README.md")
            || ["src/", "include/", "assets/", "sprites/"]
                .iter()
                .any(|p| name.starts_with(p)))
        && name.split('/').all(|s| {
            !s.starts_with('.')
                && !s.ends_with(['.', ' '])
                && !s.to_ascii_lowercase().starts_with(".git")
        })
}
pub(crate) fn validate_paths(files: &Files) -> Result<()> {
    let mut normalized = BTreeSet::new();
    let mut directories = BTreeMap::new();
    for name in files.keys() {
        ensure!(project_path(name), "unsupported project path {name:?}");
        let key = name.nfd().flat_map(char::to_lowercase).collect::<String>();
        for (i, _) in name.match_indices('/') {
            let spelling = &name[..i];
            let folded: String = spelling.nfd().flat_map(char::to_lowercase).collect();
            if let Some(previous) = directories.insert(folded, spelling) {
                ensure!(
                    previous == spelling,
                    "project directory aliases {previous} and {spelling}"
                );
            }
        }
        ensure!(
            normalized.insert(key),
            "project paths collide on macOS at {name}"
        );
    }
    ensure!(
        directories.keys().all(|key| !normalized.contains(key)),
        "a project file is also a directory"
    );
    Ok(())
}
