//! Section 11 runs the installed CLI as a child and reads its files back.
//! Run scripts/accept.sh to retain all receipts and PNGs in a new directory.
mod pixels;

use pixels::Image;
use serde_json::{Value, json};
use std::{env, fs, io::Write, path::PathBuf, process::Command, time::Instant};

const ORIGINAL: &[u8] = include_bytes!("../../../../examples/doorway.json");
const STAGING: &[u8] = include_bytes!("../../../../examples/staging.json");

struct Run {
    dir: PathBuf,
    bin: PathBuf,
}

impl Run {
    fn save(&self, file: &str, value: &Value) {
        let mut bytes = serde_json::to_vec_pretty(value).unwrap();
        bytes.push(b'\n');
        fs::write(self.dir.join(file), bytes).unwrap();
    }

    fn cli(&self, args: &[&str], receipt_name: &str, exit: i32) -> Value {
        let start = Instant::now();
        let result = Command::new(&self.bin)
            .current_dir(&self.dir)
            .args(args)
            .arg("--json")
            .output()
            .unwrap();
        let wall_ms = start.elapsed().as_micros() as f64 / 1000.0;
        fs::write(self.dir.join(receipt_name), &result.stdout).unwrap();
        let mut log = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.dir.join("commands.jsonl"))
            .unwrap();
        let record = json!({
            "program": self.bin.file_name().unwrap().to_string_lossy(),
            "args": ([args, &["--json"]].concat()), "exit": result.status.code(),
            "wall_ms": wall_ms, "receipt": receipt_name, "stderr": String::from_utf8_lossy(&result.stderr),
        });
        writeln!(log, "{record}").unwrap();
        println!("{record}");
        assert_eq!(
            result.status.code(),
            Some(exit),
            "{}",
            String::from_utf8_lossy(&result.stdout)
        );
        let receipt: Value = serde_json::from_slice(&result.stdout).unwrap();
        assert_eq!(receipt["ok"], exit == 0);
        assert_eq!(receipt["op"], args[0]);
        assert_eq!(receipt["version"], env!("CARGO_PKG_VERSION"));
        receipt
    }

    fn render(&self, input: &str, png: &str, receipt: &str) -> (Value, Image) {
        let data = self.cli(&["render", input, "--out", png], receipt, 0);
        let result = &data["result"];
        let load = |key: &str| result["output"][key].as_u64().unwrap() as u32;
        let (width, height) = (load("width"), load("height"));
        assert_eq!(result["path"], png);
        assert_eq!(result["gpu"]["probe"]["verified"], true);
        assert_eq!(result["row_pitch_bytes"], (width * 4).next_multiple_of(256));
        let path = self.dir.join(png);
        assert_eq!(result["bytes"], fs::metadata(&path).unwrap().len());
        (result.clone(), Image::load(&path, width, height))
    }

    fn errors(&self, original: &Value) {
        for (name, pointer, value, path, code) in [
            (
                "duplicate",
                "/objects/2/id",
                json!("wall_l"),
                "objects[2].id",
                "DUPLICATE_ID",
            ),
            (
                "negative",
                "/objects/1/size/0",
                json!(-1),
                "objects[1].size[0]",
                "INVALID_SIZE",
            ),
            (
                "fov",
                "/camera/fov_y_deg",
                json!(181),
                "camera.fov_y_deg",
                "INVALID_FOV",
            ),
            (
                "camera",
                "/camera/target",
                original["camera"]["eye"].clone(),
                "camera.target",
                "INVALID_CAMERA",
            ),
            (
                "schema",
                "/schema",
                json!("director.scene/99"),
                "schema",
                "UNSUPPORTED_SCHEMA",
            ),
        ] {
            let mut data = original.clone();
            *data.pointer_mut(pointer).unwrap() = value;
            let file = format!("invalid/{name}.json");
            self.save(&file, &data);
            let error = self.cli(
                &["validate", &file],
                &format!("invalid/{name}.receipt.json"),
                2,
            );
            assert_eq!(error["error"]["code"], code);
            assert_eq!(error["error"]["path"], path);
        }
    }
}

fn check_landmarks(base: &Value, moved: &Value) -> Value {
    let a = &base["projections"][0];
    let b = &moved["projections"][0];
    let at = |p: &Value, key: &str, index: usize| p[key][index].as_f64().unwrap();
    let delta = |key: &str| [0, 1].map(|i| at(b, key, i) - at(a, key, i));
    for key in ["head_px", "feet_px"] {
        assert!((at(a, key, 0) - 640.0).abs() < 0.05);
        assert!((delta(key)[0] - 110.0).abs() < 3.0);
        assert!(delta(key)[1].abs() < 0.05);
    }
    for actor in [a, b] {
        assert_eq!(actor["id"], "actor");
        assert_eq!(actor["in_frame"], true);
        let height = at(actor, "feet_px", 1) - at(actor, "head_px", 1);
        assert!((height - 393.0).abs() < 8.0);
        assert!((actor["height_px"].as_f64().unwrap() - height).abs() < 0.01);
    }
    json!({
        "before": a, "after": b, "translation_m": [0.5, 0.0, 0.0],
        "head_delta_px": delta("head_px"), "feet_delta_px": delta("feet_px")
    })
}

#[test]
#[ignore = "requires a real headless graphics adapter, including software adapters"]
fn doorway_acceptance() {
    let temp = tempfile::tempdir().unwrap();
    let run = Run {
        dir: env::var_os("EIRRU_RUN_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| temp.path().to_path_buf()),
        bin: env::var_os("EIRRU_BIN")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_director"))),
    };
    // Refuse to reuse an old evidence directory.
    fs::create_dir(run.dir.join("invalid")).unwrap();
    fs::write(run.dir.join("scene.json"), ORIGINAL).unwrap();
    let scene: Value = serde_json::from_slice(ORIGINAL).unwrap();
    let doctor = run.cli(&["doctor"], "doctor.json", 0);
    assert_eq!(doctor["result"]["probe"]["verified"], true);
    let check = run.cli(&["validate", "scene.json"], "check.json", 0);
    let (base, image) = run.render("scene.json", "preview.png", "render.json");
    assert_eq!(check["result"]["projections"], base["projections"]);
    assert_eq!(
        base["output"],
        json!({"width":1280,"height":720,"pass":"clay"})
    );
    image.doorway();

    let (repeat, identical) = run.render("scene.json", "repeat.png", "repeat.json");
    assert_eq!(base["projections"], repeat["projections"]);
    let repeat_changes = image.changed(&identical, 0);
    assert!(image.changed(&identical, 2) < 100);

    let mut shifted = scene.clone();
    let actor = shifted["objects"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|o| o["id"] == "actor")
        .unwrap();
    actor["feet"][0] = json!(0.5);
    run.save("shifted.json", &shifted);
    let (moved, right) = run.render("shifted.json", "shifted.png", "render-shifted.json");
    let delta = check_landmarks(&base, &moved);
    run.save("projection-delta.json", &delta);
    let head_shift = right.head_x() - image.head_x();
    assert!((head_shift - 110.0).abs() < 6.0);
    let changed_pixels = image.changed(&right, 12);
    assert!(changed_pixels > 15_000);
    assert_eq!(image.jambs(), right.jambs());

    let mut odd = scene.clone();
    odd["output"] = json!({"width":641,"height":360,"pass":"clay"});
    run.save("width-641.json", &odd);
    let (small, thumbnail) = run.render("width-641.json", "width-641.png", "render-641.json");
    assert_eq!(small["row_pitch_bytes"], 2816);
    let mean_error = image.half_size_error(&thumbnail);
    assert!(mean_error < 2.5, "641px alignment mismatch {mean_error}");

    fs::write(run.dir.join("staging.json"), STAGING).unwrap();
    let (stage, picture) = run.render("staging.json", "staging.png", "render-staging.json");
    assert_eq!(stage["projections"].as_array().unwrap().len(), 2);
    assert!(image.changed(&picture, 12) > 100_000);

    let mut occluded = scene.clone();
    occluded["output"] = json!({"width":320,"height":180,"pass":"clay"});
    occluded["objects"].as_array_mut().unwrap().push(json!({
        "id":"blocker","kind":"box","center":[0,1,2.5],"size":[7,4,0.1]
    }));
    run.save("occluded.json", &occluded);
    let (hidden, covered) = run.render("occluded.json", "occluded.png", "render-occluded.json");
    assert_eq!(hidden["projections"][0]["in_frame"], true);
    covered.check_occluded();
    run.errors(&scene);

    let summary = json!({
        "ok": true, "version": env!("CARGO_PKG_VERSION"), "adapter": doctor["result"],
        "binary_bytes": fs::metadata(&run.bin).unwrap().len(),
        "projection": delta, "render_ms": base["timing_ms"], "repeat_ms": repeat["timing_ms"],
        "pixels": {
            "door_edges_x_before": image.jambs(), "door_edges_x_after": right.jambs(),
            "head_shift_x": head_shift, "changed_above_12": changed_pixels,
            "repeat_changed": repeat_changes, "width_641_mean_abs_error": mean_error,
            "width_641_row_pitch": small["row_pitch_bytes"], "top_down_rgba8": true,
            "foreground_depth_test": true, "multi_actor_staging": true
        },
        "invalid_scenes_rejected": 5
    });
    run.save("report.json", &summary);
    println!("{summary}");
}
