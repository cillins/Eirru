//! Black-box native modeling contract, including file and pipe semantics.
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

const BIN: &str = env!("CARGO_BIN_EXE_eirru");

fn invoke(dir: &Path, args: &[&str], data: Option<&[u8]>, exit: i32) -> Value {
    let mut child = Command::new(BIN)
        .args(args)
        .current_dir(dir)
        .env("PATH", dir)
        .env("WGPU_BACKEND", "webgpu")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    if let Some(data) = data {
        child.stdin.take().unwrap().write_all(data).unwrap();
    }
    let out = child.wait_with_output().unwrap();
    assert_eq!(
        out.status.code(),
        Some(exit),
        "{args:?} {} {}",
        String::from_utf8_lossy(&out.stderr),
        String::from_utf8_lossy(&out.stdout)
    );
    let value: Value = serde_json::from_slice(&out.stdout).unwrap();
    if args.contains(&"--json") {
        assert_eq!(value["ok"], exit == 0);
        if args.contains(&"model") {
            assert_eq!(value["op"], "model")
        }
    }
    value
}

fn batch(dir: &Path, data: Value, exit: i32) -> Value {
    invoke(
        dir,
        &["--json", "model", "batch", "-", "--out", "made/scene.json"],
        Some(&serde_json::to_vec(&data).unwrap()),
        exit,
    )
}

#[test]
fn flags_stdin_and_json_files_are_interchangeable() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let raw = invoke(
        d,
        &[
            "model",
            "round-box",
            "--size",
            "2,1,3",
            "--radius",
            ".125",
            "--center",
            "-1,.5,0",
        ],
        None,
        0,
    );
    let payload = br#"{"size":[2,1,3],"center":[-1,0.5,0]}"#;
    fs::write(d.join("my params.json"), payload).unwrap();
    let file = invoke(
        d,
        &[
            "model",
            "round_box",
            "--args",
            "@my params.json",
            "--radius",
            "0.125",
            "--json",
        ],
        None,
        0,
    );
    assert_eq!(raw, file["result"]["value"]);
    let bounds = invoke(
        d,
        &["model", "bounds", "--obj", "-"],
        Some(&serde_json::to_vec(&raw).unwrap()),
        0,
    );
    assert_eq!(bounds["min"], json!([-2., 0., -1.5]));
    assert_eq!(bounds["size"], json!([2., 1., 3.]));
    let receipt = invoke(
        d,
        &[
            "model",
            "round_box",
            "--args",
            "-",
            "--radius",
            "0.125",
            "--as",
            "asset",
            "-o",
            "seat.json",
            "--json",
        ],
        Some(payload),
        0,
    );
    assert!(receipt["result"].get("value").is_none());
    let bytes = fs::read(d.join("seat.json")).unwrap();
    assert_eq!(receipt["result"]["bytes"], bytes.len());
    assert_eq!(eirru_core::Asset::parse(&bytes).unwrap().part_count(), 1);
    let scene = invoke(
        d,
        &[
            "model",
            "instance",
            "--asset",
            "@seat.json",
            "--at",
            "2,0,-1",
            "--yaw",
            "30",
            "--as",
            "scene",
        ],
        None,
        0,
    );
    eirru_core::Document::parse(&serde_json::to_vec(&scene).unwrap()).unwrap();
    assert_eq!(scene["instances"][0]["asset"]["parts"][0], raw);
}

#[test]
fn prior_values_can_be_reused_without_mutation_or_python() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let data = json!({"schema":"eirru.model/1","steps":[
        {"id":"source","op":"box","size":[0.4,2,0.4],"center":[0,1,0]},
        {"id":"post","op":"taper","obj":{"$ref":"source"},"factor":0.6},
        {"id":"size","op":"bounds","obj":{"$ref":"post"}},
        {"id":"positions","op":"array-radial","count":8,"radius":3,"center":[0,{"$ref":"size/max/1"},0]},
        {"id":"ring","op":"Builder.sweep_closed","args":{"profile":[0.7,0.18],"path":{"$ref":"positions","pluck":"at"}}},
        {"id":"columns","op":"array_radial","template":{"$ref":"post"},"count":8,"radius":3},
        {"id":"hall","op":"asset","parts":[{"$ref":"columns"},{"$ref":"ring"}],"anchors":{"top":{"position":[0,2,0]}}},
        {"id":"placed","op":"instance","asset":{"$ref":"hall"},"anchor":"top","at":[0,4,0],"scale":2},
        {"id":"room","op":"scene","items":[{"$ref":"placed"},{"$ref":"source"}],"output":{"width":450,"height":800,"pass":"clay"}}
    ]});
    let receipt = batch(d, data.clone(), 0);
    assert_eq!(receipt["result"]["steps"], 9);
    let bytes = fs::read(d.join("made/scene.json")).unwrap();
    assert_eq!(receipt["result"]["bytes"], bytes.len());
    let doc = eirru_core::Scene::parse(&bytes).unwrap();
    assert_eq!(doc.objects().len(), 10);
    let scene: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(scene["instances"][0]["at"], json!([0., 0., 0.]));
    assert!(
        scene["instances"][1]["asset"]["parts"][0]
            .get("mesh")
            .is_none()
    );
    assert_eq!(batch(d, data, 2)["error"]["code"], "OUTPUT_CONFLICT");
    assert_eq!(fs::read(d.join("made/scene.json")).unwrap(), bytes);
    assert_eq!(fs::read_dir(d.join("made")).unwrap().count(), 1);
}

#[test]
fn batch_file_output_selection_and_raw_array_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let steps = json!([
        {"op":"box","size":[1,2,3]},
        {"op":"array_along","path":[[0,0,0],[2,0,0]],"count":3,"template":{"$ref":"step_1"}},
        {"op":"bounds","id":"extent","obj":{"$ref":"step_2"}}
    ]);
    let raw = invoke(
        d,
        &["model", "batch"],
        Some(&serde_json::to_vec(&steps).unwrap()),
        0,
    );
    // Local +Z follows +X, so the three-metre depth spans world X.
    let size: [f64; 3] = serde_json::from_value(raw["size"].clone()).unwrap();
    for (actual, expected) in size.into_iter().zip([5., 2., 1.]) {
        assert!((actual - expected).abs() < 1e-10);
    }
    let batch = json!({"steps":steps,"output":[{"$ref":"step_2/0"},{"$ref":"step_2/2"}]});
    fs::write(d.join("台阶 plan.json"), batch.to_string()).unwrap();
    for args in [
        vec!["model", "batch", "台阶 plan.json"],
        vec!["model", "batch", "--file", "台阶 plan.json"],
        vec!["model", "batch", "--args", "@台阶 plan.json"],
    ] {
        let out = invoke(d, &args, None, 0);
        assert_eq!(out[0]["id"], "along_0_step_1");
        assert_eq!(out[1]["center"], json!([2., 0., 0.]));
        assert_eq!(out[1]["yaw_deg"], 90.);
    }
}

#[test]
fn invalid_batches_have_actionable_paths_and_leave_no_output() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    for (steps, code, path) in [
        (json!([]), "INVALID_FIELD", "steps"),
        (
            json!([{"op":"not_an_op"}]),
            "UNKNOWN_OPERATION",
            "steps[0].op",
        ),
        (
            json!([{"op":"bounds","obj":{"$ref":"later"}}]),
            "UNKNOWN_REFERENCE",
            "steps[0].obj.$ref",
        ),
        (
            json!([{"op":"box","id":"x","size":[1,2,3]},{"op":"box","id":"x","size":[1,2,3]}]),
            "INVALID_FIELD",
            "steps[1].id",
        ),
        (
            json!([{"op":"box","id":"x","size":[1,2,3]},{"op":"bounds","args":{"obj":{"$ref":"x/absent"}}}]),
            "UNKNOWN_REFERENCE",
            "steps[1].args.obj.$ref",
        ),
        (
            json!([{"op":"box","id":"x","size":[1,2,3]},{"op":"box","args":{"size":[1,2,3]},"center":[0,0,0]}]),
            "INVALID_FIELD",
            "steps[1].center",
        ),
        (
            json!([{"op":"round-box","args":{"radius":2,"size":[1,1,1]}}]),
            "INVALID_FIELD",
            "steps[0].args.radius",
        ),
        (
            json!([{"op":"taper","obj":"@secret.json"}]),
            "MISSING_FIELD",
            "steps[0].factor",
        ),
        (
            json!([{"op":"opening","shape":"circle","radius":1,"sids":8}]),
            "INVALID_FIELD",
            "steps[0].sids",
        ),
        (
            json!([{"op":"box","size":[1,1,1]},{"op":"array_grid","template":{"$ref":"step_1"},"columns":4096,"rows":2,"spacing":[1,1]}]),
            "INPUT_LIMIT",
            "steps[1].rows",
        ),
    ] {
        let e = batch(d, steps, 2);
        assert_eq!(e["error"]["code"], code, "{e}");
        assert_eq!(e["error"]["path"], path, "{e}");
        assert!(!d.join("made").exists());
    }
    let e = batch(d, json!({"schema":"eirru.model/2","steps":[]}), 2);
    assert_eq!(e["error"]["path"], "schema");
    let e = batch(
        d,
        json!({"steps":[{"op":"box","size":[1,1,1]}],"output":{"$ref":"step_1/bad"}}),
        2,
    );
    assert_eq!(e["error"]["path"], "output.$ref");
    assert_eq!(fs::read_dir(d).unwrap().count(), 0);
}

#[test]
fn file_input_and_argument_failures_have_distinct_receipts() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    for (args, code, exit) in [
        (vec!["batch", "missing.json"], "READ_ERROR", 4),
        (vec!["bounds", "--obj", "@missing.json"], "READ_ERROR", 4),
        (vec!["batch", "--args", "{"], "INVALID_JSON", 2),
        (
            vec!["box", "--args", r#"{"size":[1,1,1]}"#, "--size", "2,2,2"],
            "INVALID_ARGUMENTS",
            2,
        ),
        (vec!["box", "--foo", "1"], "INVALID_ARGUMENTS", 2),
        (
            vec![
                "array-grid",
                "--columns",
                "2",
                "--rows",
                "2",
                "--spacing",
                "1,1",
                "--as",
                "scene",
            ],
            "INVALID_FIELD",
            2,
        ),
        (
            vec!["offset", "--distance", "1", "--path", "[[0,0],[0,0]]"],
            "INVALID_FIELD",
            2,
        ),
    ] {
        let mut cmd = vec!["--json", "model"];
        cmd.extend(args);
        let result = invoke(d, &cmd, None, exit);
        assert_eq!(result["error"]["code"], code, "{result}");
    }
    let bytes = vec![b' '; eirru_core::MAX_INPUT_BYTES + 1];
    let result = invoke(d, &["model", "batch", "--json"], Some(&bytes), 2);
    assert_eq!(result["error"]["code"], "INPUT_LIMIT");
}
