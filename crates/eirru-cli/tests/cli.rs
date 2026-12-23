//! End-to-end process checks, including all four exit statuses. No GPU required.
use serde_json::Value;
use std::{fs, path::Path, process::Command};

const BIN: &str = env!("CARGO_BIN_EXE_eirru");
const ALIAS: &str = env!("CARGO_BIN_EXE_director");
const SCENE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/doorway.json");

fn command(binary: &str) -> Command {
    let mut command = Command::new(binary);
    // Only allow browser WebGPU in this child. The native build cannot use it.
    command.env("WGPU_BACKEND", "webgpu");
    command
}

fn run(binary: &str, args: &[&str], expected: i32) -> Value {
    let output = command(binary).args(args).output().unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    let text = String::from_utf8(output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(expected), "{text} {stderr}");
    assert_eq!(text.lines().count(), 1, "{text}");
    let receipt: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(receipt["ok"], expected == 0);
    assert_eq!(receipt["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(receipt.get("error").is_some(), expected != 0);
    assert_eq!(receipt.get("result").is_some(), expected == 0);
    receipt
}

fn error(args: &[&str], exit: i32, code: &str) -> Value {
    let receipt = run(BIN, args, exit);
    assert_eq!(receipt["error"]["code"], code, "{receipt}");
    receipt["error"].clone()
}

#[test]
fn both_names_validate_without_an_adapter() {
    let a = run(BIN, &["validate", SCENE, "--json"], 0);
    let b = run(ALIAS, &["--json", "validate", SCENE], 0);
    assert_eq!(a, b);
    assert_eq!(a["op"], "validate");
    assert_eq!(a["result"]["object_count"], 5);
    assert_eq!(a["result"]["projections"][0]["head_px"][0], 640.0);
}

#[test]
fn arguments_and_missing_files_have_distinct_exit_codes() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("missing.json");
    let missing = missing.to_str().unwrap();
    error(&["render", SCENE, "--json"], 2, "INVALID_ARGUMENTS");
    error(&["--json", "unknown"], 2, "INVALID_ARGUMENTS");
    error(&["validate", missing, "--json"], 4, "READ_ERROR");
    error(
        &[
            "render",
            SCENE,
            "--out",
            dir.path().to_str().unwrap(),
            "--json",
        ],
        4,
        "WRITE_ERROR",
    );
}

#[test]
fn invalid_scene_stops_before_writing_or_requesting_a_device() {
    let dir = tempfile::tempdir().unwrap();
    let scene = dir.path().join("invalid.json");
    fs::write(&scene, b"{").unwrap();
    let output = dir.path().join("absent/preview.png");
    error(
        &[
            "render",
            scene.to_str().unwrap(),
            "--out",
            output.to_str().unwrap(),
            "--json",
        ],
        2,
        "INVALID_JSON",
    );
    assert!(!output.parent().unwrap().exists());
}

#[test]
fn no_adapter_is_reported_and_does_not_destroy_a_previous_frame() {
    error(&["doctor", "--json"], 3, "NO_ADAPTER");
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("previous.png");
    fs::write(&output, b"previous data").unwrap();
    error(
        &["render", SCENE, "--out", output.to_str().unwrap(), "--json"],
        3,
        "NO_ADAPTER",
    );
    assert_eq!(fs::read(&output).unwrap(), b"previous data");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn cannot_replace_source_scene_with_png() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("input.json");
    fs::copy(SCENE, &path).unwrap();
    let input = path.to_str().unwrap();
    let e = error(
        &["render", input, "--out", input, "--json"],
        2,
        "OUTPUT_CONFLICT",
    );
    assert_eq!(e["path"], "--out");
    #[cfg(unix)]
    {
        let link = dir.path().join("alias.png");
        std::os::unix::fs::symlink(&path, &link).unwrap();
        error(
            &["render", input, "--out", link.to_str().unwrap(), "--json"],
            2,
            "OUTPUT_CONFLICT",
        );
    }
    assert_eq!(
        fs::read(&path).unwrap(),
        fs::read(Path::new(SCENE)).unwrap()
    );
}

#[test]
fn human_errors_are_written_to_stderr() {
    let output = command(BIN).arg("doctor").output().unwrap();
    assert_eq!(output.status.code(), Some(3));
    assert!(output.stdout.is_empty());
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("NO_ADAPTER")
    );
}
