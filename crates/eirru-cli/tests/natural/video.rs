use super::*;

fn probe(dir: &Path, frames: usize) -> Vec<Value> {
    let output = Command::new("ffprobe")
        .current_dir(dir)
        .args([
            "-v",
            "error",
            "-count_frames",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=width,height,avg_frame_rate,duration,nb_read_frames,codec_name",
            "-of",
            "json",
            "reference.mp4",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let probe: Value = serde_json::from_slice(&output.stdout).unwrap();
    let stream = &probe["streams"][0];
    assert_eq!(stream["nb_read_frames"], frames.to_string());
    assert_eq!(stream["avg_frame_rate"], "24/1");
    assert_eq!(stream["width"], 1280);
    assert_eq!(stream["height"], 720);
    assert_eq!(stream["codec_name"], "h264");
    near(
        stream["duration"].as_str().unwrap().parse().unwrap(),
        frames as f64 / 24.,
    );
    let rows = fs::read_to_string(dir.join("trajectory.jsonl"))
        .unwrap()
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect::<Vec<Value>>();
    assert_eq!(rows.len(), frames);
    for (i, row) in rows.iter().enumerate() {
        assert_eq!(row["frame"], i);
        assert_eq!(row["projections"][0]["in_frame"], true);
        near(row["time_s"].as_f64().unwrap(), i as f64 / 24.);
    }
    let v = get(dir.join("validation.json"));
    assert_eq!(v["video_verified"], true);
    assert_eq!(v["warnings"], json!([]));
    let status = Command::new("ffmpeg")
        .current_dir(dir)
        .args([
            "-v",
            "error",
            "-n",
            "-nostdin",
            "-i",
            "reference.mp4",
            "-vf",
            if frames == 192 {
                "fps=1,scale=480:-2,tile=4x2:padding=4:color=white"
            } else {
                "fps=1,scale=384:-2,tile=5x1:padding=4:color=white"
            },
            "-frames:v",
            "1",
            "contact.png",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    println!("ffprobe {stream}");
    rows
}

#[test]
#[ignore = "requires a working GPU, ffmpeg and ffprobe"]
fn crossing_followup_keeps_every_camera_and_actor_sample() {
    let root = folder();
    let a = cli(
        &root,
        &[
            "build",
            "--intent",
            &example("street.intent.json"),
            "--out",
            "street",
            "--request-id",
            "street-open",
            "--video",
        ],
    );
    assert_eq!(a["appearance"], "director");
    let b = cli(
        &root,
        &[
            "patch",
            "street",
            &example("faster.json"),
            "--request-id",
            "faster",
            "--base-revision",
            "1",
            "--video",
            "--lock",
            "camera,actor",
        ],
    );
    assert_eq!(b["diff"]["changed_ids"], json!(["car"]));
    let [before, after] = [&a, &b].map(|v| {
        let dir = root
            .join("street")
            .join(v["paths"]["video"].as_str().unwrap());
        let video = dir.parent().unwrap();
        for (file, key) in [
            ("prompt.txt", "prompt"),
            ("prompt-short.txt", "prompt_short"),
        ] {
            let t = fs::read_to_string(video.join(file)).unwrap();
            assert_eq!(t.trim(), v[key]);
            assert_eq!(
                t,
                fs::read_to_string(video.parent().unwrap().join(file)).unwrap()
            );
        }
        probe(video, 192)
    });
    for (i, (a, b)) in before.iter().zip(&after).enumerate() {
        assert_eq!(a["camera"], b["camera"]);
        assert_eq!(a["motions"][0]["id"], "actor");
        assert_eq!(a["motions"][0], b["motions"][0]);
        assert_eq!(a["projections"], b["projections"]);
        if (48..=88).contains(&i) {
            assert_eq!(a["motions"][0]["speed_m_s"], 0.);
        }
        for row in [a, b] {
            if i >= 89 {
                assert_eq!(row["motions"][0]["clip"], "cross");
                assert!(row["motions"][1]["position"][0].as_f64().unwrap() > 3.01);
            }
        }
    }
    for (rev, speed) in [(1, 8.), (2, 9.6)] {
        let report = cli(
            &root,
            &[
                "validate",
                &format!("street/rev-{rev:06}/scene.json"),
                "--time",
                "2.8",
            ],
        );
        let car = &report["sample"]["motions"][1];
        near(car["position"][0].as_f64().unwrap(), 0.);
        near(car["speed_m_s"].as_f64().unwrap(), speed);
    }
    assert_ne!(
        before[55]["motions"][1]["position"],
        after[55]["motions"][1]["position"]
    );
    save(
        root.join("street-report.json"),
        json!({"unchanged_actor_and_camera_frames":192,"seconds":8,"fps":24,"center_s":2.8,"speed_m_s":[8.,9.6],"diff":b["diff"]}),
    );
}

#[test]
#[ignore = "requires a working GPU, ffmpeg and ffprobe"]
fn cli_exports_and_samples_a_new_walk_through_the_door() {
    let root = folder();
    let receipt = cli(
        &root,
        &[
            "build",
            "--intent",
            &example("through.intent.json"),
            "--out",
            "through",
            "--request-id",
            "walk",
            "--appearance",
            "clay",
        ],
    );
    assert_eq!(receipt["timeline"]["frame_count"], 120);
    let export = [
        "reference",
        "through",
        "--revision",
        "1",
        "--video",
        "--reuse",
    ];
    let m = cli(&root, &export);
    assert_eq!(cli(&root, &export), m);
    let dir = PathBuf::from(m["directory"].as_str().unwrap());
    assert_eq!(
        dir,
        root.join("through/export-000001").canonicalize().unwrap()
    );
    assert_eq!(m["prompt"], receipt["prompt"]);
    assert_eq!(
        fs::read_to_string(dir.join("prompt.txt")).unwrap().trim(),
        m["prompt"]
    );
    let rows = probe(&dir, 120);
    let z = |i: usize| rows[i]["motions"][0]["position"][2].as_f64().unwrap();
    assert!(z(0) < 0. && z(95) > 0.);
    near(z(96), 1.9);
    for (i, row) in rows.iter().enumerate().skip(96) {
        near(z(i), z(96));
        assert_eq!(row["motions"][0]["speed_m_s"], 0.);
    }
    cli(
        &root,
        &["render", "through", "--frame", "0", "--out", "start.png"],
    );
    assert_eq!(
        fs::read(root.join("start.png")).unwrap(),
        fs::read(dir.join("first.png")).unwrap()
    );
    let plan = cli(
        &root,
        &[
            "render",
            "through",
            "--time",
            "2",
            "--plan-view",
            "--out",
            "top.png",
        ],
    );
    assert_eq!(plan["output"]["width"], 960);
    save(
        root.join("blocked.json"),
        json!([{"op":"place","id":"chair","place":{"anchor":"door","side":"front"}}]),
    );
    let failed = failure(
        &root,
        &[
            "patch",
            "through",
            "blocked.json",
            "--base-revision",
            "1",
            "--request-id",
            "blocked",
        ],
    );
    assert_eq!(failed["code"], "PATH_BLOCKED");
    assert_eq!(cli(&root, &["query", "through"])["current_revision"], 1);
    save(
        root.join("through-report.json"),
        json!({"fps":24,"frames":120,"path_z_m":[z(0),z(119)],"last_24_frames_stopped":true,"blocked_edit_rejected":true,"export_reused":true}),
    );
}
