//! Exercise the installed command surface while explicitly disabling adapters.
#[path = "support/fixtures.rs"]
mod fixtures;
use fixtures::{example, intent};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

const BIN: &str = env!("CARGO_BIN_EXE_eirru");
const ALIAS: &str = env!("CARGO_BIN_EXE_director");
fn changes(dir: &Path, ops: Value) -> &'static str {
    fs::write(dir.join("changes.json"), ops.to_string()).unwrap();
    "changes.json"
}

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
        "--intent",
        &example("doorway.intent.json"),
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
        "patch",
        "room",
        &example("chair-right.json"),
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
            "patch",
            "room",
            changes(p, json!([{"op":"move","id":"chair","offset_m":[-0.1,0]}])),
            "--request-id",
            "move",
            "--no-preview",
        ],
        "REQUEST_CONFLICT",
    );
    fails(
        p,
        &[
            "patch",
            "room",
            &example("chair-right.json"),
            "--base-revision",
            "1",
            "--no-preview",
        ],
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
    assert_eq!(now["history"][1]["changes"][0]["place"]["side"], "right");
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
            &[
                "patch",
                "room",
                &example("chair-right.json"),
                "--lock",
                target,
                "--no-preview",
            ],
            "LOCK_CONFLICT",
        );
    }
    fails(
        p,
        &[
            "patch",
            "room",
            &example("chair-right.json"),
            "--lock",
            "bad",
            "--no-preview",
        ],
        "UNKNOWN_TARGET",
    );
    fails(
        p,
        &[
            "patch",
            "room",
            &example("chair-right.json"),
            "--lock",
            "actor,door",
            "--no-preview",
        ],
        "LOCK_CONFLICT",
    );
    let changed = ok(
        p,
        &[
            "patch",
            "room",
            &example("chair-right.json"),
            "--lock",
            "door,camera,actor.position",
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
        &[
            "build",
            "--intent",
            &example("doorway.intent.json"),
            "--out",
            "room",
            "--no-preview",
        ],
        "OUTPUT_CONFLICT",
    );
    fails(
        p,
        &[
            "patch",
            "room",
            changes(p, json!([{"op":"remove","id":"chair"}])),
            "--no-preview",
        ],
        "UNKNOWN_TARGET",
    );
    fails(
        p,
        &["edit", "room", "让人物坐在椅子上", "--no-preview"],
        "INVALID_ARGUMENTS",
    );
    fails(
        p,
        &[
            "patch",
            "room",
            changes(
                p,
                json!([{"op":"move","id":"chair","offset_m":[0.1,0]},{"op":"add","entity":{"id":"ufo","kind":"spaceship"}}]),
            ),
            "--no-preview",
        ],
        "INVALID_CHANGE",
    );
    fails(
        p,
        &["patch", "room", &example("chair-right.json"), "--video"],
        "ANIMATION_REQUIRED",
    );
    assert_eq!(
        run(p, &["patch", "room", &example("chair-right.json")], 3)["code"],
        "NO_ADAPTER"
    );
    assert_eq!(fs::read_dir(p.join("room")).unwrap().count(), 2);
    assert_eq!(ok(p, &["query", "room"])["revision"], 1);
    let marker = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(p.join("room/.eirru"))
        .unwrap();
    marker.lock().unwrap();
    fails(
        p,
        &[
            "patch",
            "room",
            &example("chair-right.json"),
            "--no-preview",
        ],
        "PROJECT_BUSY",
    );
    drop(marker);
    assert_eq!(
        ok(
            p,
            &[
                "patch",
                "room",
                &example("chair-right.json"),
                "--no-preview"
            ]
        )["revision"],
        2
    );
}

#[test]
fn agent_intents_round_trip_without_resetting_the_camera() {
    let tmp = tempfile::tempdir().unwrap();
    let p = tmp.path();
    let mut study = intent("study");
    study["entities"]
        .as_array_mut()
        .unwrap()
        .retain(|e| e["id"] == "table" || e["id"] == "lamp");
    fs::write(p.join("study.json"), study.to_string()).unwrap();
    ok(
        p,
        &[
            "build",
            "--intent",
            "study.json",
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
            "--intent",
            &example("doorway.intent.json"),
            "--prompt-file",
            "brief.txt",
            "--out",
            "other",
        ],
        "INVALID_ARGUMENTS",
    );
}

#[test]
fn restore_retains_counters_for_agent_assigned_ids() {
    let dir = project();
    let p = dir.path();
    let add = |id: &str| {
        let patch = changes(
            p,
            json!([{"op":"add","entity":{"id":id,"kind":"plant","place":{"anchor":"door","side":"right"}}}]),
        );
        ok(p, &["patch", "room", patch, "--no-preview"])
    };
    assert_eq!(add("plant")["diff"]["changed_ids"], json!(["plant"]));
    let remove = changes(p, json!([{"op":"remove","id":"plant"}]));
    assert_eq!(
        ok(p, &["patch", "room", remove, "--no-preview"])["diff"]["changes"][0]["op"],
        "removed"
    );
    ok(p, &["restore", "room", "1", "--no-preview"]);
    let restored = ok(p, &["query", "room", "--full"]);
    assert_eq!(restored["intent"]["counters"]["plant"], 1);
    assert_eq!(add("plant_2")["diff"]["changed_ids"], json!(["plant_2"]));
    assert_eq!(
        ok(
            p,
            &[
                "patch",
                "room",
                changes(p, json!([{"op":"move","id":"plant_2","offset_m":[0.2,0]}])),
                "--no-preview"
            ]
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
        &[
            "build",
            "--intent",
            &example("doorway.intent.json"),
            "--out",
            "busy",
            "--no-preview",
        ],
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
        &[
            "patch",
            "room",
            &example("chair-right.json"),
            "--no-preview",
        ],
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
        &[
            "patch",
            "alias",
            &example("chair-right.json"),
            "--no-preview",
        ],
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
            "patch",
            "room",
            changes(
                p,
                json!([{"op":"sequence","sequence":{"story":"traverse","subject":"actor","axis":"forward","distance_m":1,"stop_s":0.5,"duration_s":3}}]),
            ),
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
    let still = ok(
        p,
        &[
            "patch",
            "room",
            changes(p, json!([{"op":"sequence","sequence":null}])),
            "--no-preview",
        ],
    );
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

#[test]
fn removed_text_inputs_are_rejected_without_writing_a_revision() {
    let dir = project();
    let p = dir.path();
    fs::write(p.join("brief.txt"), "门左边摆椅子").unwrap();
    for args in [
        vec!["build", "门左边摆椅子", "--out", "new"],
        vec!["build", "--prompt-file", "brief.txt", "--out", "new"],
        vec!["build", "--note", "门左边摆椅子", "--out", "new"],
        vec!["edit", "room", "把椅子移到右边", "--no-preview"],
        vec![
            "edit",
            "room",
            "--prompt-file",
            "brief.txt",
            "--note",
            "黄昏",
        ],
    ] {
        fails(p, &args, "INVALID_ARGUMENTS");
    }
    fails(
        p,
        &["build", "--intent", "brief.txt", "--out", "new"],
        "INVALID_INTENT",
    );
    assert!(!p.join("new").exists());
    assert_eq!(ok(p, &["query", "room"])["revision"], 1);
    let note = ok(
        p,
        &[
            "edit",
            "room",
            "--note",
            "把椅子移到右边，改成骨架模式",
            "--no-preview",
        ],
    );
    assert_eq!(note["appearance"], "director");
    assert_eq!(note["diff"]["changed_ids"], json!([]));
    assert_eq!(note["prompt_note"], "把椅子移到右边，改成骨架模式");
}

#[test]
fn previous_request_formats_are_read_without_replaying_the_parser() {
    let dir = project();
    let p = dir.path();
    let path = p.join("room/rev-000001/request.json");
    let mut request: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    request["seed"] = json!(42);
    request["scene_id"] = json!("shot");
    fs::write(&path, request.to_string()).unwrap();
    let retry = ok(
        p,
        &[
            "build",
            "--intent",
            &example("doorway.intent.json"),
            "--out",
            "room",
            "--no-preview",
            "--request-id",
            "create-a",
        ],
    );
    assert_eq!(retry["revision"], 1);
    request["source"] = json!({"text":"门左侧放一把椅子"});
    fs::write(&path, request.to_string()).unwrap();
    let before = fs::read(&path).unwrap();
    let result = ok(
        p,
        &[
            "patch",
            "room",
            &example("chair-right.json"),
            "--no-preview",
        ],
    );
    assert_eq!(result["revision"], 2);
    assert_eq!(
        ok(p, &["restore", "room", "1", "--no-preview"])["revision"],
        3
    );
    assert_eq!(
        ok(p, &["query", "room", "--history"])["history"][0]["text"],
        "门左侧放一把椅子"
    );
    assert_eq!(fs::read(path).unwrap(), before);
}

#[test]
fn advertised_layout_examples_build_without_free_text_or_a_gpu() {
    let dir = tempfile::tempdir().unwrap();
    let caps = ok(dir.path(), &["capabilities"]);
    let examples = caps["examples"].as_array().unwrap();
    assert!(examples.contains(&caps["duel"]["example"]));
    assert!(examples.contains(&caps["slope"]["example"]));
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for file in examples {
        let path = root.join(file.as_str().unwrap());
        let input: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(input["schema"], caps["intent_schema"]);
        let result = ok(
            dir.path(),
            &[
                "build",
                "--intent",
                path.to_str().unwrap(),
                "--out",
                input["id"].as_str().unwrap(),
                "--no-preview",
            ],
        );
        assert_eq!(result["scene_id"], input["id"]);
        assert_eq!(result["revision"], 1);
        assert_eq!(result["warnings"], json!([]));
    }
}

#[test]
fn discover_and_solve_without_publishing() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let caps = ok(dir, &["capabilities"]);
    assert_eq!(caps["project_inputs"], json!(["intent", "changes"]));
    assert!(caps.get("language").is_none());
    assert_eq!(caps["assets"].as_array().unwrap().len(), 12);
    assert_eq!(caps["keyframes"]["schema"], "director.animation/0.3");
    assert_eq!(caps["keyframes"]["camera"]["mode"], "keyframes");
    assert_eq!(caps["autorig"]["field"], "timeline.rigs");
    assert_eq!(caps["autorig"]["rider_bones"], 15);
    assert!(
        caps["autorig"]["drive_fields"]
            .as_array()
            .unwrap()
            .iter()
            .any(|field| field == "bank_deg")
    );
    assert_eq!(
        caps["autorig"]["vehicle_kinds"],
        json!(["motorcycle", "car"])
    );

    assert!(
        caps["assets"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["kind"] == "table" && a["name"].as_str().unwrap().contains('桌'))
    );
    let solved = ok(
        dir,
        &[
            "build",
            "--dry-run",
            "--intent",
            &example("studio.intent.json"),
        ],
    );
    assert_eq!(solved["layout"]["entities"].as_array().unwrap().len(), 4);
    assert_eq!(solved["layout"]["entities"][3]["place"]["anchor"], "table");
    assert_eq!(fs::read_dir(dir).unwrap().count(), 0);
    fs::write(dir.join("plan.json"), caps["intent_example"].to_string()).unwrap();
    let other = ok(dir, &["build", "--dry-run", "--intent", "plan.json"]);
    assert_eq!(other["layout"]["entities"][1]["place"]["side"], "on");
    let created = ok(
        dir,
        &[
            "build",
            "--intent",
            "plan.json",
            "--out",
            "study",
            "--no-preview",
        ],
    );
    let saved = ok(dir, &["query", "study", "--full"]);
    assert_eq!(other["validation"], saved["validation"]);
    assert_eq!(other["intent"], saved["intent"]);
    assert_eq!(other["prompt"], created["prompt"]);
}

#[test]
fn cabinet_patch_keeps_dependents_and_reports_stale_revision_details() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    ok(
        dir,
        &[
            "build",
            "--intent",
            &example("studio.intent.json"),
            "--out",
            "study",
            "--no-preview",
            "--request-id",
            "start",
        ],
    );
    let change = &example("move-cabinet.json");
    let args = [
        "patch",
        "study",
        change,
        "--lock",
        "camera,lamp,table,chair",
        "--base-revision",
        "1",
        "--no-preview",
        "--request-id",
        "move",
    ];
    let second = ok(dir, &args);
    assert_eq!(second["diff"]["changed_ids"], json!(["cabinet"]));
    assert_eq!(ok(dir, &args), second);
    let check = ok(dir, &["query", "study", "--id", "cabinet", "--full"]);
    assert_eq!(check["revision"], 2);
    assert_eq!(check["validation"]["warnings"], json!([]));
    assert!((check["object"]["place"]["offset_m"][0].as_f64().unwrap() - 0.4).abs() < 1e-5);
    let small = changes(
        dir,
        json!([{"op":"move","id":"cabinet","offset_m":[-0.1,0]}]),
    );
    let next = ok(
        dir,
        &[
            "patch",
            "study",
            small,
            "--base-revision",
            "2",
            "--no-preview",
        ],
    );
    assert_eq!(next["diff"]["changed_ids"], json!(["cabinet"]));
    ok(
        dir,
        &[
            "restore",
            "study",
            "1",
            "--base-revision",
            "3",
            "--no-preview",
        ],
    );
    let err = run(
        dir,
        &[
            "patch",
            "study",
            change,
            "--base-revision",
            "2",
            "--no-preview",
        ],
        2,
    );
    assert_eq!(err["code"], "REVISION_CONFLICT");
    assert_eq!(err["current_revision"], 4);
    assert_eq!(err["last_diff"]["changed_ids"], json!(["cabinet"]));
    let history = ok(dir, &["query", "study", "--history"]);
    assert_eq!(history["history"].as_array().unwrap().len(), 4);
}

#[test]
fn conflicting_preview_and_export_options_do_not_publish() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let file = example("studio.intent.json");
    for args in [
        vec!["build", "--intent", &file, "--dry-run", "--out", "new"],
        vec!["build", "--intent", &file, "--dry-run", "--video"],
        vec![
            "build",
            "--intent",
            &file,
            "--dry-run",
            "--request-id",
            "abc",
        ],
        vec!["reference", &file, "--reuse", "--video"],
        vec!["reference", "new", "--reuse"],
        vec!["reference", "new", "--reuse", "--video", "--out", "new"],
        vec!["reference", "new", "--reuse", "--video", "--all"],
        vec!["reference", "new", "--reuse", "--video", "--split-shots"],
        vec!["reference", "new", "--reuse", "--video", "--note", "note"],
        vec!["render", &file, "--plan-view", "--out", "bad.png"],
        vec!["render", &file, "--revision", "1", "--out", "bad.png"],
    ] {
        fails(dir, &args, "INVALID_ARGUMENTS");
    }
    assert_eq!(fs::read_dir(dir).unwrap().count(), 0);
    let root = project();
    fails(
        root.path(),
        &["render", "room", "--out", "room/rev-000001/scene.json"],
        "OUTPUT_CONFLICT",
    );
    fails(
        root.path(),
        &["render", "room", "--out", "room/.eirru"],
        "OUTPUT_CONFLICT",
    );
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("room/rev-000001", root.path().join("alias")).unwrap();
        fails(
            root.path(),
            &["render", "room", "--out", "alias/preview.png"],
            "OUTPUT_CONFLICT",
        );
    }
    fails(
        root.path(),
        &["render", "room", "--revision", "2", "--out", "bad.png"],
        "UNKNOWN_REVISION",
    );
    fails(
        root.path(),
        &["reference", "room", "--video", "--reuse"],
        "ANIMATION_REQUIRED",
    );
    assert_eq!(ok(root.path(), &["query", "room"])["revision"], 1);
}

#[test]
fn patch_and_full_intent_retime_produce_identical_scenes() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let mut plan = intent("street");
    for project in ["patched", "full"] {
        ok(
            dir,
            &[
                "build",
                "--intent",
                &example("street.intent.json"),
                "--out",
                project,
                "--no-preview",
            ],
        );
    }
    plan["sequence"]["car_speed_m_s"] = json!(9.6);
    fs::write(dir.join("faster.json"), plan.to_string()).unwrap();
    let patch = ok(
        dir,
        &[
            "patch",
            "patched",
            &example("faster.json"),
            "--lock",
            "actor,camera",
            "--no-preview",
        ],
    );
    let edit = ok(
        dir,
        &[
            "edit",
            "full",
            "--intent",
            "faster.json",
            "--lock",
            "actor,camera",
            "--no-preview",
        ],
    );
    for v in [patch, edit] {
        assert_eq!(v["diff"]["changed_ids"], json!(["car"]));
    }
    let saved = |name: &str| fs::read(dir.join(name).join("rev-000002/scene.json")).unwrap();
    assert_eq!(saved("patched"), saved("full"));
    let check = ok(
        dir,
        &["validate", "patched/rev-000002/scene.json", "--time", "2.8"],
    );
    assert_eq!(check["sample"]["time_s"], 2.8);
    assert_eq!(check["timeline"]["frame_count"], 192);
}
