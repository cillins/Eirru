//! Each successful directory rename publishes one complete revision. There
//! is no second "current" pointer that could get out of sync on interruption.
use super::{Failure, Intent};
use eirru_core::MAX_INPUT_BYTES;
use serde::Serialize;
use serde_json::Value;
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
};

pub(super) fn path(root: &Path, n: u64) -> PathBuf {
    root.join(format!("rev-{n:06}"))
}

pub(super) fn regular(path: &Path) -> Result<(), Failure> {
    if path
        .symlink_metadata()
        .is_ok_and(|m| !m.is_dir() && !m.is_file())
    {
        return Err(Failure::input(
            "INVALID_PROJECT",
            "project",
            format!("项目记录必须为普通文件或目录 {}", path.display()),
        ));
    }
    Ok(())
}

pub(super) fn read(path: &Path) -> Result<Vec<u8>, Failure> {
    regular(path)?;
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| {
            file.take(MAX_INPUT_BYTES as u64 + 1)
                .read_to_end(&mut bytes)
        })
        .map_err(|e| Failure::file("READ_ERROR", path, e))?;
    if bytes.len() > MAX_INPUT_BYTES {
        return Err(Failure::input(
            "INPUT_LIMIT",
            "project",
            "输入文件超过 8 MiB",
        ));
    }
    Ok(bytes)
}

pub(super) fn load(path: &Path) -> Result<Value, Failure> {
    serde_json::from_slice(&read(path)?).map_err(|e| Failure::file("READ_ERROR", path, e))
}

pub(super) fn write(path: &Path, data: &impl Serialize) -> Result<(), Failure> {
    let file = File::create_new(path).map_err(|e| Failure::file("WRITE_ERROR", path, e))?;
    let mut buf = std::io::BufWriter::new(file);
    serde_json::to_writer_pretty(&mut buf, data)
        .map_err(|e| Failure::file("WRITE_ERROR", path, e))?;
    buf.write_all(b"\n")
        .and_then(|()| buf.flush())
        .map_err(|e| Failure::file("WRITE_ERROR", path, e))?;
    if buf
        .get_ref()
        .metadata()
        .map_err(|e| Failure::file("WRITE_ERROR", path, e))?
        .len()
        > MAX_INPUT_BYTES as u64
    {
        return Err(Failure::input(
            "INPUT_LIMIT",
            "project",
            "生成的项目文件不能超过 8 MiB",
        ));
    }
    Ok(())
}

pub(super) fn revisions(root: &Path) -> Result<Vec<u64>, Failure> {
    regular(root)?;
    let mut versions = vec![];
    let err = |e| Failure::file("READ_ERROR", root, e);
    for entry in fs::read_dir(root).map_err(err)? {
        let entry = entry.map_err(err)?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if let Some(n) = name
            .strip_prefix("rev-")
            .and_then(|s| s.parse::<u64>().ok())
        {
            if n == 0 || entry.path() != path(root, n) || !entry.file_type().map_err(err)?.is_dir()
            {
                return Err(Failure::input(
                    "INVALID_PROJECT",
                    "project",
                    "发现格式不正确的版本目录",
                ));
            }
            versions.push(n);
        }
    }
    versions.sort_unstable();
    if versions.iter().enumerate().any(|(i, &v)| v != i as u64 + 1) {
        return Err(Failure::input(
            "INVALID_PROJECT",
            "project",
            "版本目录不连续，请确认没有丢失历史记录",
        ));
    }
    Ok(versions)
}

pub(super) fn load_intent(root: &Path, n: u64) -> Result<Intent, Failure> {
    let d = path(root, n);
    regular(&d)?;
    let intent = Intent::parse(&read(&d.join("intent.json"))?)?;
    if intent.revision != n {
        return Err(Failure::input(
            "INVALID_PROJECT",
            "revision",
            "意图文件与目录版本不一致",
        ));
    }
    Ok(intent)
}

pub(super) fn writer(root: &Path, create: bool) -> Result<File, Failure> {
    if create {
        fs::create_dir_all(root).map_err(|e| Failure::file("WRITE_ERROR", root, e))?;
    }
    regular(root)?;
    let token = root.join(".eirru");
    regular(&token)?;
    if !token.exists() {
        if !create {
            return Err(Failure::input(
                "INVALID_PROJECT",
                "project",
                "这里没有 Eirru 项目，请先使用 build",
            ));
        }
        let err = |e| Failure::file("READ_ERROR", root, e);
        for item in fs::read_dir(root).map_err(err)? {
            let entry = item.map_err(err)?;
            if entry.file_name() != ".DS_Store" && entry.file_name() != ".eirru" {
                return Err(Failure::input(
                    "OUTPUT_CONFLICT",
                    "out",
                    "请选择新目录或空目录，已有文件未修改",
                ));
            }
        }
    }
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(create)
        .truncate(false)
        .open(&token)
        .map_err(|e| Failure::file("WRITE_ERROR", &token, e))?;
    lock.try_lock().map_err(|_| {
        Failure::input(
            "PROJECT_BUSY",
            "project",
            "项目正在写入，请稍后重试相同请求",
        )
    })?;
    Ok(lock)
}
