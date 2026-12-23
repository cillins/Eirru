//! A library is a directory of immutable revisions. Only save publishes;
//! loading a scene never resolves a path or evaluates generator code.
use super::{Kind, Result, problem};
use crate::{Failure, reference};
use eirru_core::{MAX_INPUT_BYTES, valid_key};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::Read,
    path::{Component, Path, PathBuf},
};

const TOTAL: usize = 64 * 1024 * 1024;
const MANIFEST: &str = "manifest.json";

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub kind: Kind,
    pub id: String,
    pub version: u32,
    pub title: String,
    pub tags: Vec<String>,
    pub details: Value,
    pub files_crc32: BTreeMap<String, String>,
}
pub struct Bundle {
    pub manifest: Manifest,
    pub files: BTreeMap<String, Vec<u8>>,
    used: usize,
}
pub fn digest(bytes: &[u8]) -> String {
    format!("{:08x}", crc32fast::hash(bytes))
}

pub fn read(path: &Path) -> Result<Vec<u8>> {
    let fail = |e| Failure::file("READ_ERROR", path, e);
    if !path.symlink_metadata().map_err(fail)?.is_file() {
        return Err(problem("INVALID_PATH", path, "expected a regular file"));
    }
    let mut bytes = vec![];
    File::open(path)
        .and_then(|file| {
            file.take(MAX_INPUT_BYTES as u64 + 1)
                .read_to_end(&mut bytes)
        })
        .map_err(fail)?;
    if bytes.len() > MAX_INPUT_BYTES {
        return Err(problem("INPUT_LIMIT", path, "file exceeds 8 MiB"));
    }
    Ok(bytes)
}

fn regular_dir(path: &Path) -> Result<bool> {
    match path.symlink_metadata() {
        Ok(m) if m.is_dir() => Ok(true),
        Ok(_) => Err(problem(
            "INVALID_PATH",
            path,
            "expected a directory without a symbolic link",
        )),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(Failure::file("READ_ERROR", path, e)),
    }
}

/// Paths in a screenplay or integrity manifest are relative to their own file.
pub fn child(dir: &Path, name: &str) -> Result<PathBuf> {
    let p = Path::new(name);
    if name.is_empty()
        || name.contains('\\')
        || name.contains(':')
        || p.components().any(|c| !matches!(c, Component::Normal(_)))
    {
        return Err(problem(
            "INVALID_PATH",
            p,
            "use a path inside this directory",
        ));
    }
    let mut path = dir.to_owned();
    for component in p.components() {
        path.push(component);
        if path.symlink_metadata().is_ok_and(|m| m.is_symlink()) {
            return Err(problem(
                "INVALID_PATH",
                &path,
                "symbolic links are not accepted",
            ));
        }
    }
    Ok(path)
}

pub(super) fn write(path: &Path, data: &[u8]) -> Result<()> {
    fs::create_dir_all(path.parent().unwrap())
        .and_then(|_| fs::write(path, data))
        .map_err(|e| Failure::file("WRITE_ERROR", path, e))
}

pub fn publish_dir<T>(dest: &Path, stage: impl FnOnce(&Path) -> Result<T>) -> Result<T> {
    reference::protect_history(dest)?;
    if dest.symlink_metadata().is_ok() {
        return Err(problem("OUTPUT_CONFLICT", dest, "choose a new directory"));
    }
    let parent = dest
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let fail = |e| Failure::file("WRITE_ERROR", dest, e);
    fs::create_dir_all(parent).map_err(fail)?;
    let tmp = tempfile::Builder::new()
        .prefix(".building-")
        .tempdir_in(parent)
        .map_err(fail)?;
    let result = stage(tmp.path())?;
    if dest.symlink_metadata().is_ok() {
        return Err(problem(
            "OUTPUT_CONFLICT",
            dest,
            "another writer already published this revision",
        ));
    }
    fs::rename(tmp.path(), dest).map_err(fail)?;
    Ok(result)
}

impl Bundle {
    pub fn new(
        kind: Kind,
        id: &str,
        version: u32,
        title: &str,
        tags: &[String],
        details: Value,
    ) -> Self {
        Self {
            manifest: Manifest {
                kind,
                id: id.into(),
                version,
                title: title.into(),
                tags: tags.to_vec(),
                details,
                files_crc32: BTreeMap::new(),
            },
            files: BTreeMap::new(),
            used: 0,
        }
    }
    pub fn add(&mut self, name: &str, data: Vec<u8>) -> Result<()> {
        self.used += data.len();
        if self.used > TOTAL || data.len() > MAX_INPUT_BYTES || self.files.len() >= 512 {
            return Err(Failure::input(
                "INPUT_LIMIT",
                name,
                "up to 512 files, 8 MiB each and 64 MiB total",
            ));
        }
        if self.files.keys().any(|k| k.eq_ignore_ascii_case(name)) {
            return Err(Failure::input(
                "DUPLICATE_FILE",
                name,
                "duplicate filename in archive",
            ));
        }
        self.manifest
            .files_crc32
            .insert(name.to_owned(), digest(&data));
        self.files.insert(name.to_owned(), data);
        Ok(())
    }
    pub fn add_sources(&mut self, paths: &[PathBuf]) -> Result<()> {
        for p in paths {
            let name = p
                .file_name()
                .and_then(|s| s.to_str())
                .filter(|s| !s.starts_with('.') && !s.contains(['\\', ':']))
                .ok_or_else(|| problem("INVALID_PATH", p, "expected a UTF-8 source filename"))?;
            let data = read(p)?;
            if std::str::from_utf8(&data).is_err() || data.contains(&0) {
                return Err(problem(
                    "INVALID_SOURCE",
                    p,
                    "source must be plain UTF-8 text",
                ));
            }
            self.add(&format!("source/{name}"), data)?;
        }
        Ok(())
    }
    pub fn write_to(&self, dest: &Path) -> Result<()> {
        let receipt = serde_json::to_vec_pretty(&self.manifest).unwrap();
        if receipt.len() > MAX_INPUT_BYTES {
            return Err(problem("INPUT_LIMIT", dest, "manifest exceeds 8 MiB"));
        }
        publish_dir(dest, |dir| {
            for (name, content) in &self.files {
                write(&child(dir, name)?, content)?;
            }
            write(&dir.join(MANIFEST), &receipt)
        })
    }
    pub fn save(&self, root: &Path) -> Result<PathBuf> {
        regular_dir(root)?;
        let kind = self.manifest.kind;
        let category = root.join(kind.dir());
        regular_dir(&category)?;
        let dir = category.join(&self.manifest.id);
        regular_dir(&dir)?;
        let dest = dir.join(format!("v{}", self.manifest.version));
        self.write_to(&dest)?;
        Ok(dest)
    }
}

fn load_manifest(root: &Path, kind: Kind, id: &str, version: u32) -> Result<Manifest> {
    let file = root.join(MANIFEST);
    let record: Manifest = serde_json::from_slice(&read(&file)?)
        .map_err(|e| problem("INVALID_RECORD", &file, e.to_string()))?;
    if record.kind != kind
        || record.id != id
        || record.version != version
        || record.files_crc32.len() > 512
        || !record.files_crc32.contains_key(kind.file())
    {
        return Err(problem(
            "INVALID_RECORD",
            &file,
            "record does not match its path or type",
        ));
    }
    Ok(record)
}

fn entries(dir: &Path) -> Result<Vec<(String, PathBuf)>> {
    if !regular_dir(dir)? {
        return Ok(vec![]);
    }
    let error = |e| Failure::file("READ_ERROR", dir, e);
    let mut list = vec![];
    for e in fs::read_dir(dir).map_err(error)? {
        let e = e.map_err(error)?;
        let name = e.file_name().to_string_lossy().into_owned();
        if valid_key(&name) && regular_dir(&e.path())? {
            list.push((name, e.path()))
        }
    }
    Ok(list)
}
fn versions(dir: &Path) -> Result<Vec<(u32, PathBuf)>> {
    let mut out = vec![];
    for (name, path) in entries(dir)? {
        if let Some(n) = name.strip_prefix('v').and_then(|s| s.parse::<u32>().ok())
            && n > 0
            && name == format!("v{n}")
        {
            out.push((n, path))
        }
    }
    out.sort_by_key(|(v, _)| *v);
    Ok(out)
}

pub fn list(root: &Path, kind: Kind, query: &str) -> Result<Vec<Value>> {
    regular_dir(root)?;
    let key = query.trim().to_lowercase();
    let mut out = vec![];
    for (id, dir) in entries(&root.join(kind.dir()))? {
        for (version, d) in versions(&dir)? {
            let m = load_manifest(&d, kind, &id, version)?;
            let hit = [&id, &m.title]
                .into_iter()
                .chain(&m.tags)
                .any(|s| s.to_lowercase().contains(&key));
            if !hit
                && !(kind == Kind::Story
                    && super::story::matches(&read(&d.join(kind.file()))?, &key)?)
            {
                continue;
            }
            let details = match kind {
                Kind::Asset => m.details,
                Kind::Story => {
                    json!({"shot_count":m.details["shots"].as_array().map(Vec::len),"attached_video_s":m.details["attached_video_s"]})
                }
            };
            out.push(
                json!({"id":id,"version":version,"title":m.title,"tags":m.tags,"details":details}),
            );
        }
    }
    out.sort_by(|a, b| {
        a["id"]
            .as_str()
            .cmp(&b["id"].as_str())
            .then(a["version"].as_u64().cmp(&b["version"].as_u64()))
    });
    Ok(out)
}

pub fn load(root: &Path, kind: Kind, key: &super::Key) -> Result<Bundle> {
    if !valid_key(&key.id) {
        return Err(Failure::input("INVALID_ID", "id", "expected a library ID"));
    }
    regular_dir(root)?;
    let category = root.join(kind.dir());
    regular_dir(&category)?;
    let (version, dir) = versions(&category.join(&key.id))?
        .into_iter()
        .rev()
        .find(|(v, _)| key.version.is_none_or(|n| n == *v))
        .ok_or_else(|| Failure::input("NOT_FOUND", "id", "no matching library revision"))?;
    let mut manifest = load_manifest(&dir, kind, &key.id, version)?;
    let files = std::mem::take(&mut manifest.files_crc32);
    let mut b = Bundle {
        manifest,
        files: BTreeMap::new(),
        used: 0,
    };
    for (name, crc) in files {
        if name == MANIFEST
            || !(name == kind.file()
                || name.starts_with("source/")
                || name.starts_with("scenes/")
                || name.starts_with("prompts/"))
        {
            return Err(Failure::input(
                "INVALID_RECORD",
                &name,
                "unknown record file",
            ));
        }
        let file = child(&dir, &name)?;
        let data = read(&file)?;
        if digest(&data) != crc {
            return Err(problem(
                "CHECKSUM_MISMATCH",
                &file,
                "file changed since publication",
            ));
        }
        b.add(&name, data)?;
    }
    Ok(b)
}
