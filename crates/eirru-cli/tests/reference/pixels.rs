//! Independent measurements on PNGs and decoded movie frames.
use super::*;
use std::{collections::HashSet, fs::File, io::BufReader};

fn rgba(file: &Path, width: u32, height: u32) -> Vec<u8> {
    let mut r = png::Decoder::new(BufReader::new(File::open(file).unwrap()))
        .read_info()
        .unwrap();
    let mut raw = vec![0; r.output_buffer_size().unwrap()];
    let info = r.next_frame(&mut raw).unwrap();
    assert_eq!(
        (info.width, info.height, info.color_type),
        (width, height, png::ColorType::Rgba)
    );
    r.finish().unwrap();
    assert!(raw.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
    raw
}

pub fn gray(file: &Path, width: u32, height: u32) -> Vec<u8> {
    rgba(file, width, height)
        .as_chunks::<4>()
        .0
        .iter()
        .map(|&[r, g, b, a]| {
            assert_eq!(a, 255);
            assert!(r.abs_diff(g) <= 1 && g.abs_diff(b) <= 1);
            g
        })
        .collect()
}

pub fn luma(file: &Path, level: &str) -> Vec<u8> {
    if !matches!(level, "director" | "action") {
        return gray(file, 1280, 720);
    }
    rgba(file, 1280, 720)
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| {
            let [r, g, b, _] = p.map(u32::from);
            ((77 * r + 150 * g + 29 * b + 128) >> 8) as u8
        })
        .collect()
}

pub fn actor_pixels(file: &Path) -> usize {
    rgba(file, 1280, 720)
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|[r, g, b, _]| r.saturating_sub(*g) > 60 && r.saturating_sub(*b) > 60)
        .count()
}

pub fn compare(dir: &Path) -> Value {
    let grid = rgba(&dir.join("comparison.png"), 2560, 2160);
    let mut report = json!({});
    let mut unique = HashSet::new();
    let html = fs::read_to_string(dir.join("compare.html")).unwrap();
    assert!(html.contains("select('director')") && !html.contains("{{"));
    let prompts = review_prompts(&html);
    let records = get(dir.join("reference.json"));
    assert_eq!(records["primary_appearance"], "director");
    for file in ["prompt.txt", "prompt-short.txt", "prompt.json"] {
        equal(dir.join(file), dir.join("director").join(file));
    }
    for (i, level) in LEVELS.iter().enumerate() {
        let folder = dir.join(level);
        let record = get(folder.join("manifest.json"));
        assert_eq!(record["appearance"], *level);
        let guide = get(folder.join("prompt.json"));
        assert_eq!(guide["appearance"], *level);
        for key in ["text", "short_text"] {
            assert_eq!(prompts[*level][key], guide[key], "{level} {key}");
        }
        assert_eq!(record["paths"]["prompt"], "prompt.txt");
        assert_eq!(
            guide["text"],
            fs::read_to_string(folder.join("prompt.txt"))
                .unwrap()
                .trim_end()
        );
        assert_eq!(
            guide["short_text"],
            fs::read_to_string(folder.join("prompt-short.txt"))
                .unwrap()
                .trim_end()
        );
        assert_eq!(
            records["outputs"][i]["prompt"],
            format!("{level}/prompt.txt")
        );
        assert_eq!(record["source_crc32"], records["source_crc32"]);
        assert_eq!(records["outputs"][i]["appearance"], *level);
        equal(folder.join("scene.json"), dir.join("clay/scene.json"));
        let file = folder.join("preview.png");
        let image = luma(&file, level);
        assert!(unique.insert(crc32fast::hash(&image)));
        let raw = rgba(&file, 1280, 720);
        for (y, row) in raw.as_chunks::<5120>().0.iter().enumerate() {
            let k = ((y + i / 2 * 720) * 2560 + i % 2 * 1280) * 4;
            assert!(
                row == &grid[k..k + 5120],
                "sheet differs from {level} row {y}"
            );
        }
        if matches!(*level, "director" | "action") {
            let colored = raw
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|p| p[0].abs_diff(p[1]) > 35 || p[1].abs_diff(p[2]) > 35)
                .count();
            assert!(colored > 10000, "missing {level} actor");
            report[*level] = json!({"colored_pixels":colored});
            continue;
        }
        let dark = image.iter().filter(|&&v| v < 96).count();
        let changes = image
            .as_chunks::<1280>()
            .0
            .iter()
            .map(|row| row.windows(2).filter(|p| p[0].abs_diff(p[1]) >= 10).count())
            .sum::<usize>();
        let tones = image.iter().collect::<HashSet<_>>().len();
        report[*level] =
            json!({"dark_pixels":dark,"horizontal_transitions":changes,"gray_levels":tones});
    }
    let measure = |level: &str, key: &str| report[level][key].as_u64().unwrap();
    assert!(measure("pose", "dark_pixels") > 2000, "{report}");
    assert!(
        measure("pose", "dark_pixels") * 2 < measure("minimal", "dark_pixels"),
        "{report}"
    );
    assert!(
        measure("minimal", "horizontal_transitions") < measure("clay", "horizontal_transitions"),
        "{report}"
    );
    assert!(
        measure("minimal", "gray_levels") < measure("structure", "gray_levels"),
        "{report}"
    );
    println!("PNG {report}");
    report
}

pub fn decoded(dir: &Path) -> Value {
    let m = get(dir.join("manifest.json"));
    let stream = &m["encoding"]["probe"];
    assert_eq!(stream["codec_name"], "h264");
    assert_eq!(stream["nb_read_frames"], "192");
    assert_eq!(stream["avg_frame_rate"], "24/1");
    assert_eq!(stream["pix_fmt"], "yuv420p");
    assert_eq!(stream["width"], 1280);
    assert_eq!(stream["height"], 720);
    let output = Command::new("ffmpeg")
        .current_dir(dir)
        .args([
            "-v",
            "error",
            "-nostdin",
            "-i",
            "reference.mp4",
            "-vf",
            r"select=eq(n\,0)+eq(n\,67)+eq(n\,191)",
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
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let size = 1280 * 720;
    assert_eq!(output.stdout.len(), size * 3);
    let mut errors = vec![];
    for (i, still) in ["first.png", "preview.png", "last.png"].iter().enumerate() {
        let png = luma(&dir.join(still), m["appearance"].as_str().unwrap());
        let video = &output.stdout[i * size..(i + 1) * size];
        let mae = png
            .iter()
            .zip(video)
            .map(|(a, b)| f64::from(a.abs_diff(*b)))
            .sum::<f64>()
            / size as f64;
        assert!(mae < 3.0, "{} {still} decoded MAE={mae}", dir.display());
        errors.push(mae);
    }
    println!(
        "{} · decoded first/preview/last MAE {errors:?}",
        m["appearance"]
    );
    json!({"probe":stream,"decoded_mae":errors,"trajectory_rows":192})
}
