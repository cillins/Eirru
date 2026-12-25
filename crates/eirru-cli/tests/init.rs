//! Installation checks must work offline without an interpreter or a graphics adapter.
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const BIN: &str = env!("CARGO_BIN_EXE_eirru");
const EXAMPLE: &str = "examples/agent/sliding-doors.model.json";

fn checkout() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn command(dir: &Path) -> Command {
    let mut cmd = Command::new(BIN);
    cmd.current_dir(dir)
        .env("PATH", dir.join("no-executables"))
        .env("WGPU_BACKEND", "webgpu");
    cmd
}

fn run(dir: &Path, args: &[&str], status: i32) -> Value {
    let out = command(dir).arg("--json").args(args).output().unwrap();
    assert_eq!(out.status.code(), Some(status), "{out:?}");
    let receipt: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(receipt["op"], args[0]);
    assert_eq!(receipt["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(receipt["ok"], status == 0);
    receipt
}

fn package(dir: &Path) -> PathBuf {
    let root = dir.join("Eirru 发布包");
    for file in [
        "SKILL.md",
        "docs/modeling.zh-CN.md",
        "docs/cli-modeling.zh-CN.md",
        EXAMPLE,
    ] {
        let path = root.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let source = if file == "SKILL.md" {
            "skills/SKILL.md"
        } else {
            file
        };
        fs::copy(checkout().join(source), path).unwrap();
    }
    root
}

#[test]
fn native_init_saves_a_validated_animation_and_matching_receipt_in_the_project() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let caps = run(dir, &["capabilities"], 0);
    let init = &caps["result"]["initialization"];
    assert_eq!(init["native"], true);
    assert_eq!(init["example"], EXAMPLE);
    assert_eq!(init["frames"], 96);
    let root = checkout();
    let args = ["init", "--root", root.to_str().unwrap()];
    let first = run(dir, &args, 0);
    let result = &first["result"];
    assert_eq!(result["guide"], json!(root.join("skills/SKILL.md")));
    assert_eq!(result["sdk"], json!(root.join("sdk/python")));
    assert_eq!(result["frames"], init["frames"]);
    assert_eq!(result["warnings"], json!([]));
    assert_eq!(result["framing_warnings"], json!([]));
    assert_eq!(result.get("preview"), Some(&Value::Null));
    let scene = result["scene"].as_str().unwrap();
    let review = run(dir, &["validate", scene, "--all-frames"], 0);
    assert_eq!(review["result"]["review"]["frame_count"], 96);
    let second = run(dir, &args, 0);
    assert_ne!(second["result"]["scene"], scene);
    let receipt = Path::new(result["receipt"].as_str().unwrap());
    assert!(receipt.starts_with(dir.canonicalize().unwrap().join("out")));
    assert_eq!(receipt.parent(), Path::new(scene).parent());
    assert!(!receipt.with_file_name("preview.png").exists());
    let saved: Value = serde_json::from_slice(&fs::read(receipt).unwrap()).unwrap();
    assert_eq!(first, saved);
}

#[test]
fn package_needs_neither_an_sdk_nor_a_python_script() {
    let tmp = tempfile::tempdir().unwrap();
    let root = package(tmp.path());
    let args = ["init", "--root", root.to_str().unwrap()];
    let receipt = run(tmp.path(), &args, 0);
    let result = &receipt["result"];
    assert_eq!(
        result["guide"],
        json!(root.canonicalize().unwrap().join("SKILL.md"))
    );
    assert_eq!(result.get("sdk"), Some(&Value::Null));
    assert!(!root.join("out").exists());
    let human = command(tmp.path()).args(args).output().unwrap();
    assert!(human.status.success());
    assert_eq!(
        String::from_utf8(human.stdout).unwrap().trim(),
        "Eirru 初始化成功"
    );
}

#[test]
fn bad_installations_and_failed_previews_leave_no_success_receipt() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let root = package(dir);
    let args = ["init", "--root", root.to_str().unwrap()];
    let preview = run(dir, &["init", "--root", args[2], "--preview"], 3);
    assert_eq!(preview["error"]["code"], "NO_ADAPTER");

    let path = root.join(EXAMPLE);
    let original: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let mut plan = original.clone();
    let scene = plan["steps"].as_array_mut().unwrap().last_mut().unwrap();
    scene["id"] = json!("unrelated");
    fs::write(&path, plan.to_string()).unwrap();
    assert_eq!(run(dir, &args, 2)["error"]["code"], "INIT_CHECK_FAILED");

    let mut plan = original;
    let steps = plan["steps"].as_array_mut().unwrap();
    let timeline = &mut steps.last_mut().unwrap()["timeline"];
    timeline["duration_s"] = json!(5);
    timeline["camera"]["keys"]
        .as_array_mut()
        .unwrap()
        .last_mut()
        .unwrap()["time_s"] = json!(5);
    fs::write(&path, plan.to_string()).unwrap();
    assert_eq!(run(dir, &args, 2)["error"]["code"], "INIT_CHECK_FAILED");
    fs::write(&path, "{").unwrap();
    assert_eq!(run(dir, &args, 2)["error"]["code"], "INVALID_JSON");
    fs::remove_file(&path).unwrap();
    assert_eq!(run(dir, &args, 4)["error"]["code"], "READ_ERROR");
    assert_eq!(fs::read_dir(dir.join("out")).unwrap().count(), 0);
}
