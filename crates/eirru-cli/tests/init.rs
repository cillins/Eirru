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
        .env("HOME", dir.join("test home"))
        .env("USERPROFILE", dir.join("test home"))
        .env_remove("EIRRU_SKILLS_DIR")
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
        "docs/init.md",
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
    assert_eq!(init["skill"]["default"], true);
    assert_eq!(init["skill"]["scope"], "user");
    assert_eq!(init["skill"]["name"], "eirru-model");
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
    let installed = dir
        .canonicalize()
        .unwrap()
        .join("test home/.agents/skills/eirru-model");
    assert_eq!(result["skill"]["root"], json!(installed));
    assert_eq!(result["skill"]["status"], "installed");
    assert_eq!(result["skill"]["name"], "eirru-model");
    assert_eq!(result["skill"]["scope"], "user");
    assert_eq!(result["skill"]["guide"], json!(installed.join("SKILL.md")));
    for name in ["SKILL.md", "agents/openai.yaml"] {
        assert_eq!(
            fs::read(installed.join(name)).unwrap(),
            fs::read(root.join("skills").join(name)).unwrap()
        );
    }
    for name in include_str!("../../../scripts/agent-files.txt").lines() {
        assert_eq!(
            fs::read(installed.join(name)).unwrap(),
            fs::read(root.join(name)).unwrap(),
            "{name}"
        );
    }
    assert!(!installed.join("init.py").exists());
    let scene = result["scene"].as_str().unwrap();
    let review = run(dir, &["validate", scene, "--all-frames"], 0);
    assert_eq!(review["result"]["review"]["frame_count"], 96);
    let second = run(dir, &args, 0);
    assert_eq!(second["result"]["skill"]["status"], "reused");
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
    assert!(!dir.join("test home").exists());
}

#[test]
fn installed_cli_is_self_contained_in_another_project() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let root = package(dir);
    let receipt = run(dir, &["init", "--root", root.to_str().unwrap()], 0);
    let skill = &receipt["result"]["skill"];
    fs::rename(&root, dir.join("moved")).unwrap();
    let project = dir.join("另一个项目");
    fs::create_dir(&project).unwrap();
    let output = Command::new(skill["bin"].as_str().unwrap())
        .current_dir(&project)
        .env("HOME", dir.join("test home"))
        .env("USERPROFILE", dir.join("test home"))
        .env_remove("EIRRU_SKILLS_DIR")
        .env("PATH", dir.join("no-executables"))
        .args(["--json", "init"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let other: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(other["result"]["root"], skill["root"]);
    assert_eq!(other["result"]["skill"]["status"], "reused");
    assert_eq!(other["result"]["frames"], 96);
    assert!(
        Path::new(other["result"]["scene"].as_str().unwrap())
            .starts_with(project.canonicalize().unwrap())
    );
    assert!(
        !Path::new(skill["root"].as_str().unwrap())
            .join("out")
            .exists()
    );
}

#[test]
fn agent_override_beats_environment_and_opt_out_leaves_both_alone() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().canonicalize().unwrap();
    let root = package(&dir);
    let env_path = dir.join("custom skills");
    let explicit = dir.join("another agent");
    let launch = |extra: &[&str]| {
        let out = command(&dir)
            .env("EIRRU_SKILLS_DIR", &env_path)
            .args(["--json", "init", "--root", root.to_str().unwrap()])
            .args(extra)
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        serde_json::from_slice::<Value>(&out.stdout).unwrap()["result"]["skill"].clone()
    };
    assert!(launch(&["--no-skill"]).is_null());
    assert!(!env_path.exists());
    assert_eq!(
        launch(&["--skills-dir", explicit.to_str().unwrap()])["root"],
        json!(explicit.join("eirru-model"))
    );
    assert!(!env_path.exists());
    assert_eq!(launch(&[])["root"], json!(env_path.join("eirru-model")));
    assert!(!dir.join("test home").exists());
    assert_eq!(
        run(
            &dir,
            &[
                "init",
                "--root",
                root.to_str().unwrap(),
                "--skills-dir",
                ".agents/skills"
            ],
            2
        )["error"]["code"],
        "INVALID_PATH"
    );
    assert!(!dir.join(".agents").exists());
}

#[test]
fn only_clean_managed_skills_are_upgraded() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let root = package(dir);
    let args = ["init", "--root", root.to_str().unwrap()];
    let skill = dir.join("test home/.agents/skills/eirru-model");
    let guide = skill.join("SKILL.md");
    fs::create_dir_all(&skill).unwrap();
    fs::write(&guide, "custom").unwrap();
    assert_eq!(run(dir, &args, 2)["error"]["code"], "SKILL_CONFLICT");
    assert_eq!(fs::read_to_string(&guide).unwrap(), "custom");
    assert_eq!(fs::read_dir(dir.join("out")).unwrap().count(), 0);
    fs::rename(&skill, dir.join("saved")).unwrap();
    assert_eq!(run(dir, &args, 0)["result"]["skill"]["status"], "installed");
    let extra = "docs/compose.zh-CN.md";
    fs::copy(checkout().join(extra), root.join(extra)).unwrap();
    assert_eq!(run(dir, &args, 0)["result"]["skill"]["status"], "updated");
    assert!(skill.join(extra).is_file());
    fs::write(skill.join("notes.md"), "mine").unwrap();
    assert_eq!(run(dir, &args, 2)["error"]["code"], "SKILL_CONFLICT");
    assert_eq!(fs::read_to_string(skill.join("notes.md")).unwrap(), "mine");
    fs::remove_file(skill.join("notes.md")).unwrap();
    fs::write(&guide, "edited by hand").unwrap();
    assert_eq!(run(dir, &args, 2)["error"]["code"], "SKILL_CONFLICT");
    assert_eq!(fs::read_to_string(&guide).unwrap(), "edited by hand");
    assert_eq!(fs::read_dir(dir.join("out")).unwrap().count(), 2);
}

#[test]
fn outdated_skill_is_never_installed() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let root = package(dir);
    for file in ["SKILL.md", "docs/init.md"] {
        let path = root.join(file);
        let original = fs::read(&path).unwrap();
        fs::write(&path, "stale instructions").unwrap();
        let out = run(dir, &["init", "--root", root.to_str().unwrap()], 2);
        assert_eq!(out["error"]["code"], "SKILL_MISMATCH");
        fs::write(&path, original).unwrap();
    }
    assert!(!dir.join("test home/.agents/skills/eirru-model").exists());
    assert_eq!(fs::read_dir(dir.join("out")).unwrap().count(), 0);
}

#[cfg(unix)]
#[test]
fn existing_symlink_is_preserved() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let root = package(dir);
    let parent = dir.join("test home/.agents/skills");
    fs::create_dir_all(&parent).unwrap();
    let dest = parent.join("eirru-model");
    std::os::unix::fs::symlink(&root, &dest).unwrap();
    let out = run(dir, &["init", "--root", root.to_str().unwrap()], 2);
    assert_eq!(out["error"]["code"], "SKILL_CONFLICT");
    assert_eq!(fs::read_link(dest).unwrap(), root);
    assert!(!root.join("bin").exists());
}
