//! Exercise the installed command surface while explicitly disabling adapters.
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

const BIN: &str = env!("CARGO_BIN_EXE_eirru");
const ALIAS: &str = env!("CARGO_BIN_EXE_director");
const CREATE: &str = "在门左边放一把椅子，让人物面向它";
const EDIT: &str = "把椅子挪到右边，其他保持不变";

fn run(root: &Path, args: &[&str], status: i32) -> Value {
    let output = Command::new(if args[0] == "edit" { ALIAS } else { BIN })
        .current_dir(root)
        .env("WGPU_BACKEND", "webgpu")
        .arg("--json")
        .args(args)
        .output()
        .unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        output.status.code(),
        Some(status),
        "{args:?}\n{stdout}\n{stderr}"
    );
    assert_eq!(stdout.lines().count(), 1);
    let v: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(v["ok"], status == 0);
    assert_eq!(v["op"], args[0]);
    if status == 0 {
        v["result"].clone()
    } else {
        v["error"].clone()
    }
}
fn ok(root: &Path, args: &[&str]) -> Value {
    run(root, args, 0)
}
fn fails(root: &Path, args: &[&str], code: &str) {
    let err = run(root, args, 2);
    assert_eq!(err["code"], code, "{args:?}: {err}");
}

fn project() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let initial = [
        "build",
        CREATE,
        "--out",
        "room",
        "--no-preview",
        "--request-id",
        "create-a",
    ];
    let first = ok(tmp.path(), &initial);
    assert_eq!(first["revision"], 1);
    assert_eq!(first, ok(tmp.path(), &initial));
    assert!(first["paths"]["preview"].is_null());
    assert!(!tmp.path().join("room/rev-000001/preview.png").exists());
    tmp
}

#[test]
fn retry_conflict_history_and_restore_are_append_only() {
    let dir = project();
    let p = dir.path();
    let original = fs::read(p.join("room/rev-000001/intent.json")).unwrap();
    let change = [
        "edit",
        "room",
        EDIT,
        "--base-revision",
        "1",
        "--request-id",
        "move",
        "--no-preview",
        "--lock",
        "door,camera",
    ];
    let second = ok(p, &change);
    assert_eq!(second["diff"]["changed_ids"], json!(["actor", "chair"]));
    assert_eq!(second["diff"]["changes"][0]["fields"], json!(["forward"]));
    fails(
        p,
        &[
            "edit",
            "room",
            "把椅子向左移10厘米",
            "--request-id",
            "move",
            "--no-preview",
        ],
        "REQUEST_CONFLICT",
    );
    fails(
        p,
        &["edit", "room", EDIT, "--base-revision", "1", "--no-preview"],
        "REVISION_CONFLICT",
    );
    fails(
        p,
        &["restore", "room", "9", "--no-preview"],
        "UNKNOWN_REVISION",
    );
    let restored = ok(
        p,
        &[
            "restore",
            "room",
            "1",
            "--base-revision",
            "2",
            "--no-preview",
        ],
    );
    assert_eq!(restored["revision"], 3);
    assert_eq!(ok(p, &change), second);
    let past = ok(p, &["query", "room", "--revision", "1", "--full"]);
    let now = ok(p, &["query", "room", "--history", "--full"]);
    assert_eq!(past["current_revision"], 3);
    assert_eq!(past["entities"], now["entities"]);
    assert_eq!(past["camera"], now["camera"]);
    assert_eq!(now["history"][1]["text"], EDIT);
    assert_eq!(now["history"][2]["restored_from"], 1);
    assert_eq!(now["history"].as_array().unwrap().len(), 3);
    assert_eq!(
        fs::read(p.join("room/rev-000001/intent.json")).unwrap(),
        original
    );
}

#[test]
fn locks_apply_to_indirect_changes_and_allow_turns_in_place() {
    let dir = project();
    let p = dir.path();
    for target in ["actor", "actor.forward", "chair", "chair.position"] {
        fails(
            p,
            &["edit", "room", EDIT, "--lock", target, "--no-preview"],
            "LOCK_CONFLICT",
        );
    }
    fails(
        p,
        &["edit", "room", EDIT, "--lock", "bad", "--no-preview"],
        "UNKNOWN_TARGET",
    );
    fails(
        p,
        &[
            "edit",
            "room",
            "将椅子换到另一侧，人物保持不变",
            "--no-preview",
        ],
        "LOCK_CONFLICT",
    );
    let changed = ok(
        p,
        &[
            "edit",
            "room",
            "把椅子移到右侧，人物位置不变，门和摄影机不变",
            "--no-preview",
        ],
    );
    assert_eq!(changed["revision"], 2);
    assert_eq!(
        changed["diff"]["locked"],
        json!(["actor.position", "camera", "door"])
    );
    let actor = ok(p, &["query", "room", "--id", "actor"]);
    assert!(actor["object"]["forward"][0].as_f64().unwrap() > 0.);
    assert_eq!(
        actor["object"]["position"],
        actor["object"]["anchors"]["feet"]
    );
    assert_eq!(
        ok(p, &["query", "room", "--id", "door"])["object"]["position"],
        json!([0., 0., 0.])
    );
}

#[test]
fn failed_input_and_device_failure_do_not_publish_partial_revisions() {
    let dir = project();
    let p = dir.path();
    fails(
        p,
        &["build", CREATE, "--out", "room", "--no-preview"],
        "OUTPUT_CONFLICT",
    );
    fails(
        p,
        &["edit", "room", "删除椅子", "--no-preview"],
        "UNKNOWN_TARGET",
    );
    fails(
        p,
        &["edit", "room", "让人物坐在椅子上", "--no-preview"],
        "UNSUPPORTED_ACTION",
    );
    fails(
        p,
        &[
            "edit",
            "room",
            "把椅子移到右边，再添加一艘飞船",
            "--no-preview",
        ],
        "UNSUPPORTED_ASSET",
    );
    fails(p, &["edit", "room", EDIT, "--video"], "ANIMATION_REQUIRED");
    assert_eq!(run(p, &["edit", "room", EDIT], 3)["code"], "NO_ADAPTER");
    assert_eq!(fs::read_dir(p.join("room")).unwrap().count(), 2);
    assert_eq!(ok(p, &["query", "room"])["revision"], 1);
    let marker = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(p.join("room/.eirru"))
        .unwrap();
    marker.lock().unwrap();
    fails(p, &["edit", "room", EDIT, "--no-preview"], "PROJECT_BUSY");
    drop(marker);
    assert_eq!(
        ok(p, &["edit", "room", EDIT, "--no-preview"])["revision"],
        2
    );
}

#[test]
fn prompts_and_agent_intents_round_trip_without_resetting_the_camera() {
    let tmp = tempfile::tempdir().unwrap();
    let p = tmp.path();
    fs::write(p.join("brief.txt"), "门右侧放一张桌子\n桌上放一盏台灯\n").unwrap();
    ok(
        p,
        &[
            "build",
            "--prompt-file",
            "brief.txt",
            "--name",
            "study",
            "--out",
            "room",
            "--no-preview",
        ],
    );
    let start = ok(p, &["query", "room", "--full"]);
    let mut intent = start["intent"].clone();
    intent["entities"][0]["place"]["offset_m"] = json!([0.24, 0.]);
    let path = p.join("edit.json");
    fs::write(&path, intent.to_string()).unwrap();
    fails(
        p,
        &[
            "edit",
            "room",
            "--intent",
            "edit.json",
            "--lock",
            "lamp",
            "--no-preview",
        ],
        "LOCK_CONFLICT",
    );
    let args = [
        "edit",
        "room",
        "--intent",
        "edit.json",
        "--base-revision",
        "1",
        "--request-id",
        "edit",
        "--no-preview",
    ];
    let second = ok(p, &args);
    assert_eq!(second, ok(p, &args));
    assert_eq!(second["diff"]["changed_ids"], json!(["lamp", "table"]));
    assert_eq!(ok(p, &["query", "room"])["camera"], start["camera"]);
    intent["entities"][0]["command"] = json!("unknown");
    fs::write(&path, intent.to_string()).unwrap();
    fails(
        p,
        &["edit", "room", "--intent", "edit.json", "--no-preview"],
        "INVALID_INTENT",
    );
    fails(
        p,
        &[
            "build",
            CREATE,
            "--prompt-file",
            "brief.txt",
            "--out",
            "other",
        ],
        "INVALID_ARGUMENTS",
    );
}

#[test]
fn add_remove_restore_never_reuses_deleted_object_ids() {
    let dir = project();
    let p = dir.path();
    let add = ["edit", "room", "门右侧添加一盆绿植", "--no-preview"];
    assert_eq!(ok(p, &add)["diff"]["changed_ids"], json!(["plant"]));
    assert_eq!(
        ok(p, &["edit", "room", "删除绿植", "--no-preview"])["diff"]["changes"][0]["op"],
        "removed"
    );
    ok(p, &["restore", "room", "1", "--no-preview"]);
    assert_eq!(ok(p, &add)["diff"]["changed_ids"], json!(["plant_2"]));
    assert_eq!(
        ok(
            p,
            &["edit", "room", "把#plant_2往右挪0.2米", "--no-preview"]
        )["revision"],
        6
    );
}

#[test]
fn existing_data_and_non_contiguous_revisions_are_protected() {
    let dir = project();
    let p = dir.path();
    fs::create_dir(p.join("busy")).unwrap();
    fs::write(p.join("busy/file"), "unrelated").unwrap();
    fails(
        p,
        &["build", CREATE, "--out", "busy", "--no-preview"],
        "OUTPUT_CONFLICT",
    );
    assert_eq!(
        fs::read_to_string(p.join("busy/file")).unwrap(),
        "unrelated"
    );
    fs::create_dir(p.join("room/rev-000004")).unwrap();
    fails(p, &["query", "room"], "INVALID_PROJECT");
    fails(
        p,
        &["edit", "room", EDIT, "--no-preview"],
        "INVALID_PROJECT",
    );
}

#[cfg(unix)]
#[test]
fn project_and_revision_links_cannot_redirect_reads_or_writes() {
    use std::os::unix::fs::symlink;
    let dir = project();
    let p = dir.path();
    symlink("room", p.join("alias")).unwrap();
    fails(p, &["query", "alias"], "INVALID_PROJECT");
    fails(
        p,
        &["edit", "alias", EDIT, "--no-preview"],
        "INVALID_PROJECT",
    );
    symlink("rev-000001", p.join("room/rev-000002")).unwrap();
    fails(p, &["query", "room"], "INVALID_PROJECT");
}

#[test]
fn follow_up_walk_adds_an_animation_to_the_static_take() {
    let dir = project();
    let p = dir.path();
    let before = ok(p, &["query", "room", "--id", "actor"]);
    let changed = ok(
        p,
        &[
            "edit",
            "room",
            "让他向前走一米，停留半秒，时长3秒，镜头不变",
            "--no-preview",
            "--lock",
            "door,chair,camera",
        ],
    );
    assert_eq!(changed["diff"]["changed_ids"], json!(["actor"]));
    assert_eq!(changed["timeline"]["frame_count"], 72);
    let sample = ok(
        p,
        &["validate", "room/rev-000002/scene.json", "--time", "2.9"],
    );
    let actor = &sample["sample"]["motions"][0];
    assert_eq!(actor["action"], "stop");
    assert!(
        (actor["position"][2].as_f64().unwrap()
            - before["object"]["position"][2].as_f64().unwrap()
            - 1.)
            .abs()
            < 1e-5
    );
    let still = ok(p, &["edit", "room", "改成静帧", "--no-preview"]);
    assert!(still["timeline"].is_null());
}

#[test]
fn patch_commits_once_and_rejects_the_whole_batch_on_a_bad_change() {
    let dir = project();
    let p = dir.path();
    let file = p.join("patch.json");
    let args = [
        "patch",
        "room",
        "patch.json",
        "--no-preview",
        "--request-id",
        "changes",
        "--base-revision",
        "1",
        "--lock",
        "camera,actor.position",
    ];
    for (changes, code) in [
        (
            json!([{"op":"remove","id":"chair"},{"op":"move","id":"missing","offset_m":[1.,0.]}]),
            "UNKNOWN_TARGET",
        ),
        (
            json!([{"op":"move","id":"chair","offset_m":[0.,1.],"command":"invalid"}]),
            "INVALID_CHANGE",
        ),
        (
            json!([{"op":"place","id":"chair","place":{"anchor":"missing"}}]),
            "UNKNOWN_TARGET",
        ),
        (
            json!([{"op":"move","id":"actor","offset_m":[0.,0.1]}]),
            "LOCK_CONFLICT",
        ),
        (json!([]), "INVALID_CHANGE"),
    ] {
        fs::write(&file, changes.to_string()).unwrap();
        fails(p, &args, code);
        assert!(!p.join("room/rev-000002").exists());
    }
    fs::write(
        file,
        json!([{"op":"remove","id":"chair"},{"op":"face","id":"actor","target":"camera"}])
            .to_string(),
    )
    .unwrap();
    let result = ok(p, &args);
    assert_eq!(result["entity_ids"], json!(["actor"]));
    assert_eq!(result, ok(p, &args));
    assert_eq!(result["revision"], 2);
}
