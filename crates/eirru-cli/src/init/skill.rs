//! A user skill carries its own CLI and examples. It must keep working after
//! the download directory or the original project has gone away.
use crate::{Failure, VERSION};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    env, fs,
    io::{self, Read},
    path::{Path, PathBuf},
};
use tempfile::TempDir;

pub(super) const NAME: &str = "eirru-model";
const FILES: &str = include_str!("../../../../scripts/agent-files.txt");
const MARKER: &str = ".eirru-install.json";
const EXE: &str = if cfg!(windows) {
    "bin/eirru.exe"
} else {
    "bin/eirru"
};

pub(super) struct Install {
    dest: PathBuf,
    stage: TempDir,
    previous: Option<Value>,
    unchanged: bool,
}

fn conflict(path: &Path) -> Failure {
    Failure::input(
        "SKILL_CONFLICT",
        path.display().to_string(),
        "existing skill is unmanaged or modified; keep it and use --no-skill, or choose another --skills-dir",
    )
}

fn skills_dir(explicit: Option<&Path>) -> Result<PathBuf, Failure> {
    let dir = explicit
        .map(Path::to_owned)
        .or_else(|| env::var_os("EIRRU_SKILLS_DIR").map(PathBuf::from))
        .or_else(|| env::home_dir().map(|p| p.join(".agents/skills")))
        .filter(|p| p.is_absolute())
        .ok_or_else(|| {
            Failure::input(
                "INVALID_PATH",
                "--skills-dir",
                "specify the absolute user skills directory",
            )
        })?;
    fs::create_dir_all(&dir)
        .and_then(|_| dir.canonicalize())
        .map_err(|e| Failure::file("WRITE_ERROR", &dir, e))
}

// Detect local edits before replacing a managed install. Walk the real tree,
// never paths supplied by the marker. Include extra files and empty directories.
fn inventory(root: &Path) -> io::Result<Value> {
    let mut files = BTreeMap::new();
    let mut dirs = vec![root.to_owned()];
    let mut buf = [0; 32 * 1024];
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            let name = path
                .strip_prefix(root)
                .expect("child")
                .to_str()
                .ok_or(io::ErrorKind::InvalidData)?
                .to_owned();
            let ty = entry.file_type()?;
            if ty.is_dir() {
                files.insert(name, Value::Null);
                dirs.push(path);
            } else if !ty.is_file() {
                return Err(io::ErrorKind::InvalidData.into());
            } else if name != MARKER {
                let mut file = fs::File::open(path)?;
                let mut hash = crc32fast::Hasher::new();
                loop {
                    let n = file.read(&mut buf)?;
                    if n == 0 {
                        break;
                    }
                    hash.update(&buf[..n]);
                }
                let metadata = file.metadata()?;
                #[cfg(unix)]
                let executable = {
                    use std::os::unix::fs::PermissionsExt;
                    metadata.permissions().mode() & 0o111 != 0
                };
                #[cfg(not(unix))]
                let executable = false;
                files.insert(name, json!([metadata.len(), hash.finalize(), executable]));
            }
        }
    }
    Ok(json!(files))
}

fn managed(path: &Path) -> Result<Value, Failure> {
    let marker = path.join(MARKER);
    if !path.symlink_metadata().is_ok_and(|m| m.is_dir())
        || !marker
            .symlink_metadata()
            .is_ok_and(|m| m.is_file() && m.len() < 1024 * 1024)
    {
        return Err(conflict(path));
    }
    let saved: Value = fs::read(&marker)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .ok_or_else(|| conflict(path))?;
    if saved["name"] != NAME || saved["files"] != inventory(path).map_err(|_| conflict(path))? {
        return Err(conflict(path));
    }
    Ok(saved)
}

pub(super) fn prepare(
    explicit: Option<&Path>,
    root: &Path,
    guide: &Path,
    bin: &Path,
) -> Result<Install, Failure> {
    // Only install the instructions that belong to this build.
    for (path, expected) in [
        (
            guide.to_owned(),
            include_bytes!("../../../../skills/SKILL.md").as_slice(),
        ),
        (
            root.join("docs/init.md"),
            include_bytes!("../../../../docs/init.md").as_slice(),
        ),
    ] {
        let data = fs::read(&path).map_err(|e| Failure::file("READ_ERROR", &path, e))?;
        if data != expected {
            return Err(Failure::input(
                "SKILL_MISMATCH",
                path.display().to_string(),
                "use the instructions bundled with this CLI or rebuild from the same checkout",
            ));
        }
    }
    let parent = skills_dir(explicit)?;
    let dest = parent.join(NAME);
    let previous = match dest.symlink_metadata() {
        Ok(_) => Some(managed(&dest)?),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(Failure::file("READ_ERROR", &dest, e)),
    };
    let write = |e| Failure::file("WRITE_ERROR", &dest, e);
    let stage = tempfile::Builder::new()
        .prefix(".eirru-")
        .tempdir_in(parent)
        .map_err(write)?;
    let next = stage.path().join("new");
    fs::create_dir_all(next.join("agents")).map_err(write)?;
    fs::create_dir_all(next.join("bin")).map_err(write)?;
    fs::write(
        next.join("SKILL.md"),
        include_bytes!("../../../../skills/SKILL.md"),
    )
    .map_err(write)?;
    fs::write(
        next.join("agents/openai.yaml"),
        include_bytes!("../../../../skills/agents/openai.yaml"),
    )
    .map_err(write)?;
    fs::copy(bin, next.join(EXE)).map_err(write)?;
    for name in FILES
        .lines()
        .chain(["LICENSE", "THIRD_PARTY_NOTICES.txt", "CHANGELOG.md"])
    {
        let from = root.join(name);
        // A minimal bundle need not contain the SDK or the extra examples.
        if !from
            .try_exists()
            .map_err(|e| Failure::file("READ_ERROR", &from, e))?
        {
            continue;
        }
        if from
            .canonicalize()
            .map_err(|e| Failure::file("READ_ERROR", &from, e))?
            != from
            || !from.is_file()
        {
            return Err(Failure::input(
                "INVALID_PATH",
                name,
                "expected a regular bundle file",
            ));
        }
        let to = next.join(name);
        fs::create_dir_all(to.parent().expect("bundle path")).map_err(write)?;
        fs::copy(from, to).map_err(write)?;
    }
    let record =
        json!({"name": NAME, "version": VERSION, "files": inventory(&next).map_err(write)?});
    fs::write(next.join(MARKER), record.to_string()).map_err(write)?;
    Ok(Install {
        dest,
        stage,
        unchanged: previous.as_ref() == Some(&record),
        previous,
    })
}

impl Install {
    pub(super) fn report(&self) -> Value {
        let status = if self.unchanged {
            "reused"
        } else if self.previous.is_some() {
            "updated"
        } else {
            "installed"
        };
        json!({"name": NAME, "status": status, "scope": "user", "root": self.dest,
               "guide": self.dest.join("SKILL.md"), "bin": self.dest.join(EXE)})
    }

    pub(super) fn publish(self) -> Result<(), Failure> {
        if self.unchanged {
            return Ok(());
        }
        let dest = &self.dest;
        let old = self.stage.path().join("old");
        let next = self.stage.path().join("new");
        let write = |e| Failure::file("WRITE_ERROR", dest, e);
        if self.previous.is_none() {
            return fs::rename(next, dest).map_err(write);
        }
        // Check the exact directory we moved, even if another init raced us.
        fs::rename(dest, &old).map_err(write)?;
        let result = if managed(&old).ok() == self.previous {
            fs::rename(next, dest).map_err(write)
        } else {
            Err(conflict(dest))
        };
        if result.is_err()
            && let Err(e) = fs::rename(&old, dest)
        {
            let _ = self.stage.keep();
            return Err(Failure::file("SKILL_RESTORE_FAILED", &old, e));
        }
        result
    }
}
