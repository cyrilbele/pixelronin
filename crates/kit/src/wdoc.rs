//! WDoc 0.1 archive producer and project reader. The attachment namespace is PixelRonin's.
use crate::project::Project;
use anyhow::{bail, ensure, Context, Result};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use pixelronin_core::archive::{self, Files};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use time::{macros::format_description, OffsetDateTime};
use uuid::Uuid;

const PREFIX: &str = "wdoc-attachment/project/";
const FORMAT: &str = "0.1";
fn stamp(time: OffsetDateTime) -> Result<String> {
    Ok(time.format(format_description!(
        "[year]-[month]-[day]T[hour]:[minute]:[second].[subsecond digits:3]Z"
    ))?)
}
fn digest(b: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(b))
}
fn runtime(p: &str) -> bool {
    [
        ".git/",
        "revisions/",
        "seals/",
        "submissions/",
        "wdoc-form/",
        "wdoc-font-cache/",
    ]
    .iter()
    .any(|s| p.starts_with(s))
}
fn original(p: &str) -> bool {
    p != "manifest.json" && !runtime(p)
}
fn inventory(files: &Files) -> Value {
    Value::Object(
        files
            .iter()
            .filter(|(p, _)| original(p))
            .map(|(p, b)| (p.to_owned(), Value::String(digest(b))))
            .collect(),
    )
}
fn scope(manifest: &Value) -> Value {
    json!({"manifestVersion":manifest["manifestVersion"],"meta":manifest["meta"],"content":manifest["content"]})
}
fn scope_digest(value: &Value) -> Result<String> {
    Ok(digest(&serde_json_canonicalizer::to_vec(value)?))
}
fn html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
fn cover(project: &Project, files: &Files) -> Vec<u8> {
    let links: String = files
        .keys()
        .map(|p| format!("<li><a href=\"{PREFIX}{}\">{}</a></li>\n", html(p), html(p)))
        .collect();
    format!("<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"><title>{0}</title></head><body><main><h1>{0}</h1><p>This Neo Geo project was created with PixelRonin. To edit the game in C, open this document with <code>pixelronin open</code>.</p><ul>{1}</ul></main></body></html>\n",html(&project.title),links).into_bytes()
}
fn initial_manifest(project: &Project, files: &Files) -> Result<Value> {
    let timestamp = stamp(OffsetDateTime::now_utc())?;
    Ok(
        json!({"manifestVersion":FORMAT,"meta":{"docId":Uuid::new_v4().to_string(),"docTitle":project.title,"appVersion":concat!("PixelRonin ", env!("CARGO_PKG_VERSION")),"createdAt":timestamp,"contentUpdatedAt":timestamp},"content":{"hashAlgorithm":"SHA-256","files":inventory(files)},"runtime":{"submissions":{},"revisions":[]},"signatures":{"document":[],"forms":[]}}),
    )
}

pub struct Document {
    files: Files,
    pub manifest: Value,
    manifestless: bool,
}
impl Document {
    pub fn create(project_files: &Files) -> Result<Self> {
        let p = Project::read(project_files)?;
        let mut files = Files::from([("index.html".into(), cover(&p, project_files))]);
        files.extend(
            project_files
                .iter()
                .map(|(k, v)| (format!("{PREFIX}{k}"), v.clone())),
        );
        let manifest = initial_manifest(&p, &files)?;
        Ok(Self {
            files,
            manifest,
            manifestless: false,
        })
    }
    pub fn read(bytes: &[u8]) -> Result<Self> {
        let mut files = archive::unpack(bytes)?;
        if !files.contains_key("index.html") {
            let (root, _) = files
                .keys()
                .next()
                .and_then(|p| p.split_once('/'))
                .context("missing WDoc index.html")?;
            let prefix = format!("{root}/");
            ensure!(
                files.keys().all(|p| p.starts_with(&prefix)),
                "ambiguous WDoc root"
            );
            files = files
                .into_iter()
                .map(|(p, b)| (p[prefix.len()..].into(), b))
                .collect();
        }
        std::str::from_utf8(files.get("index.html").context("missing WDoc index.html")?)?;
        let manifestless = !files.contains_key("manifest.json");
        let mut doc = Self {
            files,
            manifest: Value::Null,
            manifestless,
        };
        let project = Project::read(&doc.projection())?;
        doc.manifest = if let Some(data) = doc.files.remove("manifest.json") {
            crate::json::read_unique(&data).context("invalid WDoc manifest JSON")?
        } else {
            initial_manifest(&project, &doc.files)?
        };
        doc.verify()?;
        Ok(doc)
    }
    pub fn projection(&self) -> Files {
        self.files
            .iter()
            .filter_map(|(p, b)| {
                p.strip_prefix(PREFIX)
                    .map(|name| (name.to_owned(), b.clone()))
            })
            .collect()
    }
    pub fn revision(&self) -> Result<String> {
        scope_digest(&scope(&self.manifest))
    }
    pub fn history(&self) -> Result<Vec<(String, String)>> {
        let mut result = Vec::new();
        for r in self.manifest["runtime"]["revisions"]
            .as_array()
            .context("invalid WDoc revisions")?
        {
            result.push((
                scope_digest(&r["scope"])?,
                r["scope"]["meta"]["contentUpdatedAt"]
                    .as_str()
                    .context("revision date")?
                    .into(),
            ));
        }
        result.push((
            self.revision()?,
            self.manifest["meta"]["contentUpdatedAt"]
                .as_str()
                .context("current date")?
                .into(),
        ));
        Ok(result)
    }
    fn verify(&self) -> Result<()> {
        let m = &self.manifest;
        ensure!(
            m.as_object().is_some_and(|m| m.len() == 5)
                && m["manifestVersion"] == FORMAT
                && m["content"]["hashAlgorithm"] == "SHA-256",
            "unsupported WDoc manifest"
        );
        verify_meta(&m["meta"])?;
        ensure!(
            m["content"]["files"] == inventory(&self.files),
            "WDoc current resource inventory or SHA-256 mismatch"
        );
        // The project editor implements unsigned local projects and their §10 revisions.
        ensure!(m["signatures"]==json!({"document":[],"forms":[]}) && m["runtime"]["submissions"]==json!({}) && m["runtime"].get("forms").is_none_or(|v|v==&json!({})),"project contains WDoc signatures, submissions or form drafts; open it in the WDoc editor");
        ensure!(
            !self
                .files
                .keys()
                .any(|p| runtime(p) && !p.starts_with("revisions/")),
            "unsupported WDoc runtime data; use the WDoc editor"
        );
        let mut known = std::collections::BTreeSet::from([self.revision()?]);
        let mut archive_paths = std::collections::BTreeSet::new();
        for r in m["runtime"]["revisions"]
            .as_array()
            .context("missing WDoc revisions")?
        {
            let old = &r["scope"];
            verify_meta(&old["meta"])?;
            ensure!(
                old.as_object().is_some_and(|o| o.len() == 3)
                    && old["manifestVersion"] == FORMAT
                    && old["meta"]["docId"] == m["meta"]["docId"]
                    && old["content"]["hashAlgorithm"] == "SHA-256"
                    && r["signatures"] == json!([]),
                "invalid or signed WDoc revision"
            );
            let id = scope_digest(old)?;
            ensure!(known.insert(id.clone()), "duplicate WDoc revision");
            let paths = r["files"]
                .as_object()
                .context("invalid WDoc revision files")?;
            let hashes = old["content"]["files"]
                .as_object()
                .context("invalid WDoc revision inventory")?;
            ensure!(
                paths.len() == hashes.len() && hashes.contains_key("index.html"),
                "incomplete WDoc revision"
            );
            for (p, hash) in hashes {
                let at = format!("revisions/{id}/files/{p}");
                ensure!(
                    original(p)
                        && archive::safe_path(p)
                        && paths.get(p).and_then(Value::as_str) == Some(&at)
                        && self
                            .files
                            .get(&at)
                            .is_some_and(|b| hash.as_str() == Some(&digest(b))),
                    "corrupted WDoc revision {p}"
                );
                archive_paths.insert(at);
            }
        }
        ensure!(
            self.files
                .keys()
                .filter(|p| p.starts_with("revisions/"))
                .all(|p| archive_paths.contains(p)),
            "unreferenced WDoc revision data"
        );
        Ok(())
    }
    pub fn save(&mut self, next: &Files) -> Result<bool> {
        let p = Project::read(next)?;
        let old = self.projection();
        if old == *next && !self.manifestless {
            return Ok(false);
        }
        if old != *next {
            let old_scope = scope(&self.manifest);
            let id = scope_digest(&old_scope)?;
            let mut mapping = BTreeMap::new();
            let saved: Vec<_> = self
                .files
                .iter()
                .filter(|(p, _)| original(p))
                .map(|(p, b)| {
                    let at = format!("revisions/{id}/files/{p}");
                    mapping.insert(p.clone(), at.clone());
                    (at, b.clone())
                })
                .collect();
            self.files.extend(saved);
            self.manifest["runtime"]["revisions"]
                .as_array_mut()
                .context("missing WDoc revisions")?
                .push(json!({"scope":old_scope,"files":mapping,"signatures":[]}));
            if self.files["index.html"] == cover(&Project::read(&old)?, &old) {
                self.files.insert("index.html".into(), cover(&p, next));
            }
            self.files.retain(|path, _| !path.starts_with(PREFIX));
            self.files.extend(
                next.iter()
                    .map(|(p, b)| (format!("{PREFIX}{p}"), b.clone())),
            );
            self.manifest["meta"]["docTitle"] = json!(p.title);
            let previous = OffsetDateTime::parse(
                self.manifest["meta"]["contentUpdatedAt"]
                    .as_str()
                    .context("missing WDoc date")?,
                &time::format_description::well_known::Rfc3339,
            )?;
            let next = previous
                .checked_add(time::Duration::milliseconds(1))
                .context("WDoc timestamp out of range")?;
            self.manifest["meta"]["contentUpdatedAt"] = json!(stamp(
                OffsetDateTime::now_utc()
                    .max(next)
                    .to_offset(time::UtcOffset::UTC)
            )?);
            self.manifest["content"]["files"] = inventory(&self.files);
        }
        self.manifestless = false;
        self.verify()?;
        Ok(true)
    }
    pub fn encode(&self) -> Result<Vec<u8>> {
        self.verify()?;
        let mut files = self.files.clone();
        files.insert(
            "manifest.json".into(),
            serde_json::to_vec_pretty(&self.manifest)?,
        );
        archive::pack(&files)
    }
    pub fn from_revision(&self, id: &str) -> Result<Files> {
        if id == self.revision()? {
            return Ok(self.projection());
        }
        for r in self.manifest["runtime"]["revisions"]
            .as_array()
            .context("missing history")?
        {
            if scope_digest(&r["scope"])? == id {
                let mut files = Files::new();
                for (p, at) in r["files"].as_object().context("revision files")? {
                    if let Some(k) = p.strip_prefix(PREFIX) {
                        files.insert(
                            k.into(),
                            self.files[at.as_str().context("revision path")?].clone(),
                        );
                    }
                }
                return Ok(files);
            }
        }
        bail!("unknown WDoc revision {id}")
    }
}
fn verify_meta(m: &Value) -> Result<()> {
    let id = m["docId"].as_str().context("missing docId")?;
    ensure!(
        (1..=128).contains(&id.len())
            && archive::safe_path(id)
            && id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-'),
        "invalid docId"
    );
    ensure!(
        m["appVersion"].as_str().is_some_and(|s| !s.is_empty()),
        "missing WDoc appVersion"
    );
    for key in ["createdAt", "contentUpdatedAt"] {
        let d = m[key].as_str().context("missing WDoc date")?;
        OffsetDateTime::parse(d, &time::format_description::well_known::Rfc3339)
            .context("invalid WDoc date")?;
    }
    Ok(())
}
