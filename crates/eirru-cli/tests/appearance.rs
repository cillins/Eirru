//! Defaults, project persistence and error cases work without a graphics device.
#[path = "support/fixtures.rs"]
mod fixtures;
use fixtures::{example, intent};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

fn run(dir: &Path, args: &[&str], error: Option<&str>) -> Value {
    let p = Command::new(env!("CARGO_BIN_EXE_eirru"))
        .current_dir(dir)
        .env("WGPU_BACKEND", "webgpu")
        .arg("--json")
        .args(args)
        .output()
        .unwrap();
    let row: Value = serde_json::from_slice(&p.stdout).unwrap();
    assert_eq!(row["op"], args[0], "{args:?}");
    assert_eq!(row["ok"], error.is_none(), "{row}");
    if let Some(code) = error {
        assert_eq!(p.status.code(), Some(2));
        assert_eq!(row["error"]["code"], code, "{row}");
    }
    row["result"].clone()
}

#[test]
fn changing_only_level_inherits_restores_and_honors_request_ids() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let call = |a: &[&str]| run(dir, a, None);
    let create = call(&[
        "build",
        "--intent",
        &example("doorway.intent.json"),
        "--out",
        "room",
        "--no-preview",
    ]);
    assert_eq!(create["appearance"], "director");
    let edit = [
        "edit",
        "room",
        "--detail",
        "极简",
        "--lock",
        "actor,camera,chair",
        "--no-preview",
        "--request-id",
        "minimal",
    ];
    let result = call(&edit);
    assert_eq!(result["diff"]["changed_ids"], json!([]));
    assert_eq!(result["diff"]["camera_changed"], false);
    assert_eq!(result["diff"]["appearance_changed"], true);
    assert_eq!(result["appearance"], "minimal");
    assert_eq!(call(&edit), result);
    let mut other = edit;
    other[3] = "pose";
    run(dir, &other, Some("REQUEST_CONFLICT"));
    for file in ["intent.json", "layout.json", "scene.json"] {
        let revision = |n| -> Value {
            let file = dir.join(format!("room/rev-{n:06}/{file}"));
            let mut v: Value = serde_json::from_slice(&fs::read(file).unwrap()).unwrap();
            v.as_object_mut().unwrap().remove("revision");
            v
        };
        assert_eq!(revision(1), revision(2), "{file}");
    }
    let change = call(&[
        "patch",
        "room",
        &example("chair-right.json"),
        "--no-preview",
    ]);
    assert_eq!(change["appearance"], "minimal");
    assert_eq!(change["diff"]["appearance_changed"], false);
    let third = call(&["edit", "room", "--appearance", "structure", "--no-preview"]);
    assert_eq!(third["appearance"], "structure");
    let undo = call(&["restore", "room", "2", "--no-preview"]);
    assert_eq!(undo["appearance"], "minimal");
    let result = call(&["query", "room", "--history"]);
    assert_eq!(result["history"][3]["appearance"], "structure");
    assert_eq!(result["history"].as_array().unwrap().len(), 5);
}

#[test]
fn v03_receipts_without_a_level_remain_clay_and_retryable() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let request = [
        "build",
        "--intent",
        &example("doorway.intent.json"),
        "--out",
        "room",
        "--no-preview",
        "--request-id",
        "once",
    ];
    let mut original = run(dir, &request, None);
    original.as_object_mut().unwrap().remove("appearance");
    let file = dir.join("room/rev-000001/receipt.json");
    fs::write(&file, serde_json::to_vec(&original).unwrap()).unwrap();
    assert_eq!(run(dir, &request, None), original);
    assert_eq!(run(dir, &["query", "room"], None)["appearance"], "clay");
    let first = fs::read(&file).unwrap();
    run(
        dir,
        &["edit", "room", "--appearance", "pose", "--no-preview"],
        None,
    );
    assert_eq!(
        run(dir, &["restore", "room", "1", "--no-preview"], None)["appearance"],
        "clay"
    );
    assert_eq!(first, fs::read(&file).unwrap());
}

#[test]
fn invalid_or_ambiguous_selection_cannot_publish_or_overwrite() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    fs::write(
        dir.join("door.json"),
        include_bytes!("../../../examples/doorway.json"),
    )
    .unwrap();
    for args in [
        vec!["reference", "door.json", "--out", "x", "--portable"],
        vec![
            "reference",
            "door.json",
            "--out",
            "x",
            "--all",
            "--appearance",
            "minimal",
        ],
        vec![
            "reference",
            "door.json",
            "--out",
            "x",
            "--frame",
            "2",
            "--video",
        ],
        vec!["reference", "door.json", "--out", "x", "--revision", "2"],
        vec!["render", "door.json", "--appearance", "real", "--out", "x"],
        vec!["animate", "door.json", "--detail", "wrong", "--out", "x"],
        vec!["build", "--out", "x", "--appearance", "pose"],
        vec!["edit", "room"],
    ] {
        run(dir, &args, Some("INVALID_ARGUMENTS"));
    }
    run(
        dir,
        &["reference", "door.json", "--out", "x", "--video"],
        Some("ANIMATION_REQUIRED"),
    );
    assert!(!dir.join("x").exists());
    fs::create_dir(dir.join("x")).unwrap();
    let marker = dir.join("x/keep");
    fs::write(&marker, "safe").unwrap();
    run(
        dir,
        &["reference", "door.json", "--out", "x"],
        Some("OUTPUT_CONFLICT"),
    );
    assert_eq!(fs::read_to_string(marker).unwrap(), "safe");
    run(
        dir,
        &[
            "build",
            "--intent",
            &example("doorway.intent.json"),
            "--no-preview",
            "--out",
            "room",
        ],
        None,
    );
    run(
        dir,
        &[
            "edit",
            "room",
            "切换成骨架模式",
            "--appearance",
            "minimal",
            "--no-preview",
        ],
        Some("INVALID_ARGUMENTS"),
    );
    assert!(!dir.join("room/rev-000002").exists());
}

#[test]
fn cli_advertises_six_modes_and_allows_an_appearance_only_edit() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path();
    let call = |args: &[&str]| run(dir, args, None);
    let caps = call(&["capabilities"]);
    assert_eq!(caps["appearances"].as_array().unwrap().len(), 6);
    assert_eq!(
        caps["appearances"][5],
        json!({"key":"action","label":"动作白模"})
    );
    assert_eq!(
        caps["appearances"][4],
        json!({"key":"director","label":"导演白模"})
    );
    let file = example("doorway.intent.json");
    for mode in ["pose", "minimal", "structure", "clay", "director", "action"] {
        let preview = call(&[
            "build",
            "--intent",
            &file,
            "--appearance",
            mode,
            "--dry-run",
        ]);
        assert_eq!(preview["appearance"], mode);
    }
    let created = call(&[
        "build",
        "--intent",
        &file,
        "--appearance",
        "minimal",
        "--no-preview",
        "--out",
        "demo",
        "--request-id",
        "first",
    ]);
    assert_eq!(created["appearance"], "minimal");
    let changed = call(&[
        "edit",
        "demo",
        "--base-revision",
        "1",
        "--appearance",
        "pose",
        "--lock",
        "camera,actor",
        "--request-id",
        "again",
        "--no-preview",
    ]);
    assert_eq!(changed["appearance"], "pose");
    assert_eq!(changed["diff"]["changed_ids"], json!([]));
    for invalid in ["unknown", "2"] {
        run(
            dir,
            &[
                "render",
                "demo",
                "--appearance",
                invalid,
                "--out",
                "bad.png",
            ],
            Some("INVALID_ARGUMENTS"),
        );
    }
    let undo = call(&[
        "restore",
        "demo",
        "1",
        "--base-revision",
        "2",
        "--request-id",
        "restore",
        "--no-preview",
    ]);
    assert_eq!(undo["appearance"], "minimal");
}

#[test]
fn director_is_a_persistent_presentation_choice_with_no_change_to_the_shot() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let call = |args: &[&str]| run(root, args, None);

    call(&[
        "build",
        "--intent",
        &example("street.intent.json"),
        "--out",
        "street",
        "--appearance",
        "clay",
        "--no-preview",
    ]);
    let edit = call(&[
        "edit",
        "street",
        "--appearance",
        "director",
        "--lock",
        "camera,actor,car",
        "--no-preview",
    ]);
    assert_eq!(edit["appearance"], "director");
    assert_eq!(edit["diff"]["changed_ids"], json!([]));
    assert_eq!(edit["diff"]["camera_changed"], false);
    assert_eq!(edit["diff"]["appearance_changed"], true);
    assert_eq!(call(&["query", "street"])["appearance"], "director");
    let scene = |n| {
        let mut doc: Value = serde_json::from_slice(
            &fs::read(root.join(format!("street/rev-{n:06}/scene.json"))).unwrap(),
        )
        .unwrap();
        doc.as_object_mut().unwrap().remove("revision");
        doc
    };
    assert_eq!(scene(1), scene(2));
    run(
        root,
        &[
            "edit",
            "street",
            "切回白模",
            "--appearance",
            "director",
            "--no-preview",
        ],
        Some("INVALID_ARGUMENTS"),
    );
    assert_eq!(
        call(&["restore", "street", "1", "--no-preview"])["appearance"],
        "clay"
    );
    assert_eq!(
        call(&["restore", "street", "2", "--no-preview"])["appearance"],
        "director"
    );
}

#[test]
fn reference_cannot_write_into_published_or_future_revision_directories() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    run(
        dir,
        &[
            "build",
            "--intent",
            &example("doorway.intent.json"),
            "--no-preview",
            "--out",
            "room",
        ],
        None,
    );
    for destination in ["room/rev-000001/review", "room/rev-000002"] {
        run(
            dir,
            &["reference", "room", "--out", destination],
            Some("OUTPUT_CONFLICT"),
        );
        assert!(!dir.join(destination).exists());
    }
    assert_eq!(run(dir, &["query", "room"], None)["revision"], 1);
}

#[test]
fn crossing_can_gain_an_opponent_with_camera_and_vehicle_locked() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let ok = |args: &[&str]| run(root, args, None);

    ok(&[
        "build",
        "--intent",
        &example("street.intent.json"),
        "--out",
        "source",
        "--appearance",
        "director",
        "--no-preview",
    ]);
    let first = root.join("source/rev-000001/scene.json");
    let original = fs::read(&first).unwrap();
    let mut pair = intent("duel");
    pair["id"] = json!("street");
    fs::write(root.join("pair.json"), pair.to_string()).unwrap();
    let change = ok(&[
        "edit",
        "source",
        "--intent",
        "pair.json",
        "--appearance",
        "action",
        "--lock",
        "camera,car",
        "--no-preview",
    ]);
    assert_eq!(change["diff"]["camera_changed"], false);
    assert_eq!(change["diff"]["changed_ids"], json!(["actor", "actor_2"]));
    assert_eq!(change["appearance"], "action");
    let saved = ok(&["query", "source", "--full"]);
    assert_eq!(
        saved["validation"]["duel"]["actors"],
        json!(["actor", "actor_2"])
    );
    let edit = ok(&[
        "edit",
        "source",
        "--appearance",
        "director",
        "--lock",
        "camera,actor,actor_2,car",
        "--no-preview",
    ]);
    assert_eq!(edit["appearance"], "director");
    assert_eq!(edit["diff"]["changed_ids"], json!([]));
    let restore = ok(&["restore", "source", "2", "--no-preview"]);
    assert_eq!(restore["appearance"], "action");
    assert!(fs::read(&first).unwrap() == original);
    let mut intent = saved["intent"].clone();
    intent["sequence"]["duration_s"] = json!(9.);
    fs::write(root.join("longer.json"), intent.to_string()).unwrap();
    run(
        root,
        &[
            "edit",
            "source",
            "--intent",
            "longer.json",
            "--lock",
            "camera",
            "--no-preview",
        ],
        Some("LOCK_CONFLICT"),
    );
}

#[test]
fn duel_intent_and_project_choose_director_unless_explicitly_overridden() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let file = example("duel.intent.json");
    let call = |args: &[&str]| run(dir, args, None);
    let solve = call(&["build", "--intent", &file, "--dry-run"]);
    assert_eq!(solve["appearance"], "director");
    assert!(solve["prompt"].as_str().unwrap().contains("乙先出拳"));
    assert_eq!(solve["validation"]["frame_count"], 192);
    assert_eq!(
        solve["validation"]["duel"]["beats"]
            .as_array()
            .unwrap()
            .len(),
        8
    );
    fs::write(dir.join("solved.json"), solve["intent"].to_string()).unwrap();
    let project = call(&[
        "build",
        "--intent",
        "solved.json",
        "--no-preview",
        "--request-id",
        "paired",
        "--out",
        "duel",
    ]);
    assert_eq!(project["appearance"], "director");
    assert_eq!(project["prompt"], solve["prompt"]);
    let other = call(&[
        "build",
        "--intent",
        &file,
        "--dry-run",
        "--appearance",
        "action",
    ]);
    assert_eq!(other["appearance"], "action");
    assert_eq!(other["validation"]["duel"], solve["validation"]["duel"]);
}
