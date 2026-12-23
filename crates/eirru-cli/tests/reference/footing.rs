use super::*;

#[test]
#[ignore = "requires headless GPU and FFmpeg"]
fn slope_turn_movies_match_each_other_and_the_cpu_contact_review() {
    let root = folder();
    let source = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/footing-turn.json"
    );
    let check = cli(&root, &["validate", source, "--all-frames"]);
    let report = &check["review"]["grounding"];
    assert_eq!(report["walker"]["supported_frames"], 240);
    assert!(report["walker"]["max_locked_drift_mm"].as_f64().unwrap() < 0.001);
    let result = cli(
        &root,
        &[
            "reference",
            source,
            "--video",
            "--all",
            "--portable",
            "--out",
            "footing",
        ],
    );
    let dir = root.join("footing");
    assert_eq!(result["preview_frame"], 111);
    let page = fs::read_to_string(dir.join("compare.html")).unwrap();
    let track: Vec<[i32; 7]> = serde_json::from_str(
        page.split_once("const contactData=")
            .unwrap()
            .1
            .split_once(';')
            .unwrap()
            .0,
    )
    .unwrap();
    assert_eq!(track.len(), 240);
    assert_eq!(
        [24, 84, 111, 150, 188].map(|i: usize| track[i][0]),
        [3, 2, 5, 2, 4]
    );
    let eirru_core::Document::Animated(shot) =
        eirru_core::Document::parse(&fs::read(source).unwrap()).unwrap()
    else {
        panic!()
    };
    let poses = dir.join("minimal/poses.jsonl");
    let rows = fs::read_to_string(&poses).unwrap();
    assert_eq!(rows.lines().count(), 240);
    let phases = [24, 84, 111, 150, 188];
    for (f, chunk) in rows.lines().enumerate() {
        let row: Value = serde_json::from_str(chunk).unwrap();
        let actor = &row["actors"][0];
        let feet = actor["pose"]["feet"].as_array().unwrap();
        assert!(feet.iter().any(|foot| foot["ik"]["anchor_m"].is_array()));
        let sample = shot.sample_frame(f as u32).unwrap();
        for (i, foot) in feet.iter().enumerate() {
            let k = 1 + 3 * i;
            let state = &actor["sides"][i]["contact"];
            assert_eq!(state, ["air", "heel", "sole", "toe"][track[f][k] as usize]);
            if foot["planted"] == true {
                let p = serde_json::from_value(foot["ik"]["anchor_m"].clone()).unwrap();
                let [x, y] = sample.scene.project(p).unwrap();
                assert_eq!(track[f][k + 1], (x * 10.).round() as i32);
                assert_eq!(track[f][k + 2], (y * 10.).round() as i32);
            } else {
                assert_eq!(&track[f][k + 1..=k + 2], &[-1, -1]);
            }
            assert!(foot["ik"]["on_geometry"].as_bool().unwrap());
            assert_eq!(foot["planted"], foot["ik"]["anchor_m"].is_array());
            assert_eq!(foot["ik"]["rotation_xyzw"].as_array().unwrap().len(), 4);
        }
        if phases.contains(&f) {
            let sample = cli(&root, &["validate", source, "--frame", &f.to_string()]);
            assert_eq!(sample["poses"], row);
        }
    }
    let mut checksums = std::collections::BTreeSet::new();
    for level in LEVELS {
        let movie = dir.join(level);
        equal(movie.join("poses.jsonl"), &poses);
        equal(
            movie.join("trajectory.jsonl"),
            dir.join("minimal/trajectory.jsonl"),
        );
        assert_eq!(get(movie.join("validation.json"))["grounding"], *report);
        let manifest = get(movie.join("manifest.json"));
        assert_eq!(manifest["encoding"]["probe"]["nb_read_frames"], "240");
        assert_eq!(manifest["walk_model"], eirru_core::WALK_MODEL);
        let decoded = Command::new("ffmpeg")
            .current_dir(&movie)
            .args([
                "-v",
                "error",
                "-xerror",
                "-nostdin",
                "-i",
                "reference.mp4",
                "-vf",
                r"select=eq(n\,111)",
                "-fps_mode",
                "passthrough",
                "-pix_fmt",
                "gray",
                "-f",
                "rawvideo",
                "-",
            ])
            .output()
            .unwrap();
        assert!(
            decoded.status.success(),
            "{}",
            String::from_utf8_lossy(&decoded.stderr)
        );
        let still = pixels::luma(&movie.join("preview.png"), level);
        assert_eq!(decoded.stdout.len(), still.len());
        assert!(checksums.insert(crc32fast::hash(&decoded.stdout)));
        let error: f64 = still
            .iter()
            .zip(decoded.stdout)
            .map(|(a, b)| f64::from(a.abs_diff(b)))
            .sum();
        assert!(error / (still.len() as f64) < 3.);
    }
    save(dir.join("grounding.json"), report.clone());
}
