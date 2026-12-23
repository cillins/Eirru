//! Section 11 video acceptance. Run scripts/accept-animation.sh to retain files.
mod decoded;
mod recovery;

use serde_json::{Value, json};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

const CROSSING: &[u8] = include_bytes!("../../../../examples/crossing.json");
const STUDY: &[u8] = include_bytes!("../../../../examples/motion-study.json");
const BIN: &str = env!("CARGO_BIN_EXE_eirru");

fn save(path: PathBuf, data: &Value) {
    fs::write(
        path,
        format!("{}\n", serde_json::to_string_pretty(data).unwrap()),
    )
    .unwrap();
}

fn run(dir: &Path, args: &[&str], path: Option<&Path>, expected: i32) -> Value {
    let mut cmd = Command::new(BIN);
    if let Some(path) = path {
        cmd.env("PATH", path);
    }
    let result = cmd
        .args(args)
        .arg("--json")
        .current_dir(dir)
        .output()
        .unwrap();
    let text = String::from_utf8(result.stdout).unwrap();
    assert_eq!(
        result.status.code(),
        Some(expected),
        "{text} {}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(text.lines().count(), 1);
    let receipt: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(receipt["ok"], expected == 0);
    assert_eq!(receipt["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(receipt["op"], args[0]);
    println!("{} -> exit {expected}", args.join(" "));
    receipt[if expected == 0 { "result" } else { "error" }].clone()
}

fn get(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

fn timing(shot: &Path) -> Value {
    let lines = fs::read_to_string(shot.join("trajectory.jsonl")).unwrap();
    let rows: Vec<Value> = lines
        .lines()
        .map(|row| serde_json::from_str(row).unwrap())
        .collect();
    assert_eq!(rows.len(), 192);
    let mut prev_z = 4.0;
    let mut prev_x = -1e9;
    for (i, row) in rows.iter().enumerate() {
        assert_eq!(row["frame"], i);
        assert!((row["time_s"].as_f64().unwrap() - i as f64 / 24.0).abs() < 1e-10);
        let actor = &row["motions"][0];
        let car = &row["motions"][1];
        assert_eq!(row["projections"][0]["in_frame"], true);
        let z = actor["position"][2].as_f64().unwrap();
        assert!(z <= prev_z);
        prev_z = z;
        if (48..=88).contains(&i) {
            assert_eq!(z, 0.25);
            assert_eq!(actor["speed_m_s"], 0.0);
        }
        if (53..81).contains(&i) {
            let x = car["screen_center_px"][0].as_f64().unwrap();
            assert!(x > prev_x);
            prev_x = x;
        }
        if i >= 89 {
            assert_eq!(actor["clip"], "cross");
            assert!(car["position"][0].as_f64().unwrap() - 2.2 > 0.36 + 0.45);
        }
    }
    assert!(prev_z > -6.3 && (prev_z + 6.3).abs() < 0.02);
    let validation = get(&shot.join("validation.json"));
    assert_eq!(validation["video_verified"], true);
    assert_eq!(validation["warnings"], json!([]));
    assert_eq!(validation["all_landmarks_in_frame"], true);
    let cross = &validation["timeline"]["clips"][8];
    let clearance = cross["clearance_s"].as_f64().unwrap();
    assert!((clearance - 3.17625).abs() < 1e-5);
    assert_eq!(cross["start_s"], 3.7);
    json!({"samples":rows.len(),"in_frame":validation["framing"],"wait_frames":[48,88],
        "rear_clear_s":clearance,"crossing_start_s":cross["start_s"],"last_z_m":prev_z})
}

#[test]
#[ignore = "requires a real renderer, ffmpeg (libx264) and ffprobe"]
fn crossing_delivery_and_decoded_motion() {
    let temp = tempfile::tempdir().unwrap();
    let dir = env::var_os("EIRRU_VIDEO_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| temp.path().to_owned());
    fs::write(dir.join("crossing.json"), CROSSING).unwrap();
    let result = run(
        &dir,
        &["animate", "crossing.json", "--out", "crossing"],
        None,
        0,
    );
    save(dir.join("export.json"), &result);
    let shot = dir.join("crossing");
    let manifest = get(&shot.join("manifest.json"));
    assert_eq!(
        manifest["source_crc32"],
        format!("{:08x}", crc32fast::hash(CROSSING))
    );
    assert_eq!(manifest["frame_count"], 192);
    assert_eq!(manifest["last_frame"], 191);
    assert_eq!(manifest["preview_frame"], 67);
    assert_eq!(manifest["last_time_s"], json!(191.0 / 24.0));
    assert_eq!(manifest["encoding"], result["encoding"]);
    assert_eq!(manifest["paths"]["video"], "reference.mp4");
    assert_eq!(fs::read(shot.join("scene.json")).unwrap(), CROSSING);
    assert!(!shot.join("frames").exists());
    for (i, key) in [
        ("0", "first.png"),
        ("67", "preview.png"),
        ("191", "last.png"),
    ] {
        let path = format!("seek-{i}.png");
        run(
            &dir,
            &[
                "render",
                "crossing/resolved.json",
                "--frame",
                i,
                "--out",
                &path,
            ],
            None,
            0,
        );
        assert_eq!(
            fs::read(dir.join(path)).unwrap(),
            fs::read(shot.join(key)).unwrap()
        );
    }
    let edit = run(
        &dir,
        &[
            "retime",
            "crossing.json",
            "--clip",
            "drive",
            "--factor",
            "1.2",
            "--anchor",
            "2.8",
            "--out",
            "faster.json",
        ],
        None,
        0,
    );
    save(dir.join("retime.json"), &edit);
    let fast = run(
        &dir,
        &["animate", "faster.json", "--out", "faster"],
        None,
        0,
    );
    assert_eq!(fast["revision"], 2);
    assert_eq!(fast["frame_count"], 192);
    let report = json!({"version":env!("CARGO_PKG_VERSION"),"gpu":manifest["gpu"],"timeline":timing(&shot),
        "retime":decoded::compare_speed(&dir),"video":decoded::verify(&shot),"resolved_frames_reproduced":[0,67,191]});
    save(dir.join("video-report.json"), &report);
    println!("Verified {report}");
}
