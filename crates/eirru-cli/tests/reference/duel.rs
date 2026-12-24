use super::*;

#[test]
#[ignore = "requires headless GPU and FFmpeg"]
fn paired_crossing_round_trips_as_a_movie_and_a_frame_addressable_six_mode_review() {
    let root = folder();

    let build = cli(
        &root,
        &[
            "build",
            "--intent",
            &example("duel.intent.json"),
            "--appearance",
            "action",
            "--out",
            "duel-project",
        ],
    );
    assert_eq!(build["appearance"], "action");
    let source = root.join("duel-project/rev-000001");
    equal(
        source.join("scene.json"),
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/duel.json"),
    );
    let r = cli(
        &root,
        &[
            "reference",
            "duel-project",
            "--out",
            "duel",
            "--video",
            "--all",
            "--portable",
        ],
    );
    let dir = root.join("duel");
    let shot = dir.join("action");
    let beats = &r["duel"]["beats"];
    assert_eq!(beats.as_array().unwrap().len(), 8);
    assert_eq!(
        get(shot.join("validation.json"))["timeline"]["duel"],
        r["duel"]
    );
    equal(shot.join("preview.png"), source.join("preview.png"));
    let mut report = pixels::compare(&dir);
    for level in LEVELS {
        let track = dir.join(level);
        for file in [
            "scene.json",
            "trajectory.jsonl",
            "poses.jsonl",
            "resolved.json",
            "validation.json",
        ] {
            equal(track.join(file), shot.join(file));
        }
        report[level]["video"] = pixels::decoded(&track);
    }
    let single = cli(&root, &["reference", "duel-project", "--out", "duel-still"]);
    assert_eq!(single["appearance"], "action");
    equal(
        shot.join("preview.png"),
        root.join("duel-still/preview.png"),
    );
    let page = fs::read_to_string(dir.join("compare.html")).unwrap();
    let embedded = |name: &str| -> Value {
        serde_json::from_str(
            page.split_once(&format!("const {name}="))
                .unwrap()
                .1
                .split_once(';')
                .unwrap()
                .0,
        )
        .unwrap()
    };
    let contacts = [embedded("contactData"), embedded("otherFeet")];
    let colors = embedded("castColors");
    assert_eq!(colors, r["cast_linear_rgb"]);
    assert_ne!(colors[0], colors[1]);
    let cues = embedded("exchanges");
    let archive = embedded("archive");
    let rows = fs::read_to_string(shot.join("poses.jsonl")).unwrap();
    for (i, line) in rows.lines().enumerate() {
        let row: Value = serde_json::from_str(line).unwrap();
        for (k, track) in contacts.iter().enumerate() {
            assert_eq!(track.as_array().unwrap().len(), 192);
            assert_eq!(track[i][0] == 6, i >= 89);
            for side in 0..2 {
                let plotted = &track[i][side * 3 + 1];
                let state = &row["actors"][k]["sides"][side]["contact"];
                assert_eq!(
                    state,
                    ["air", "heel", "sole", "toe"][plotted.as_u64().unwrap() as usize]
                );
            }
        }
    }
    for (k, frame) in [58, 67, 79, 104, 121, 136, 155, 171]
        .into_iter()
        .enumerate()
    {
        assert_eq!(cues[k]["frame"], frame);
        assert_eq!(cues[k]["response"], beats[k]["response"]);
    }
    for level in LEVELS {
        let file = format!("{level}/reference.mp4");
        let movie = STANDARD.decode(archive[&file].as_str().unwrap()).unwrap();
        assert!(movie == fs::read(dir.join(&file)).unwrap(), "{file}");
    }
    let replay = cli(
        &root,
        &[
            "render",
            "duel/action/resolved.json",
            "--appearance",
            "action",
            "--frame",
            "67",
            "--out",
            "duel-replay.png",
        ],
    );
    assert_eq!(replay["appearance"], "action");
    equal(shot.join("preview.png"), root.join("duel-replay.png"));
    save(root.join("duel-modes.json"), report);
}
