//! Independent checks on decoded pixels. These measurements use no layout math.
use png::{BitDepth, ColorType, Decoder};
use serde_json::{Value, json};
use std::{fs::File, io::BufReader, ops::Range, path::Path, process::Command};

type Pair = [Vec<u8>; 2];

fn gray(p: &Path, w: u32, h: u32) -> Vec<u8> {
    let mut reader = Decoder::new(BufReader::new(File::open(p).unwrap()))
        .read_info()
        .unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut pixels).unwrap();
    assert_eq!((info.width, info.height), (w, h));
    assert_eq!(
        (info.color_type, info.bit_depth),
        (ColorType::Rgba, BitDepth::Eight)
    );
    reader.finish().unwrap();
    let out = pixels
        .as_chunks::<4>()
        .0
        .iter()
        .map(|&[r, g, b, a]| {
            assert_eq!(a, 255);
            assert!(r.abs_diff(g) <= 1 && g.abs_diff(b) <= 1);
            g
        })
        .collect::<Vec<_>>();
    assert!(out.iter().max().unwrap() - out.iter().min().unwrap() > 60);
    out
}

pub fn pair(root: &Path, name: &str) -> Pair {
    let images = [1, 2].map(|n| {
        let folder = root.join(format!("{name}/rev-{n:06}"));
        gray(&folder.join("plan.png"), 960, 640);
        gray(&folder.join("preview.png"), 1280, 720)
    });
    let status = Command::new("ffmpeg")
        .current_dir(root)
        .args([
            "-v",
            "error",
            "-nostdin",
            "-n",
            "-i",
            &format!("{name}/rev-000001/preview.png"),
            "-i",
            &format!("{name}/rev-000002/preview.png"),
            "-filter_complex",
            "[0:v]pad=iw+8:ih:0:0:white[a];[a][1:v]hstack=inputs=2",
            "-frames:v",
            "1",
            &format!("{name}-pair.png"),
        ])
        .status()
        .unwrap();
    assert!(status.success());
    images
}

pub fn different([a, b]: &Pair, x: Range<usize>, y: Range<usize>) -> usize {
    y.map(|r| {
        x.clone()
            .filter(|&c| a[1280 * r + c].abs_diff(b[1280 * r + c]) > 8)
            .count()
    })
    .sum()
}
pub fn regions(images: &Pair) -> Value {
    let left = different(images, 322..495, 324..532);
    let right = different(images, 785..958, 324..532);
    let body = different(images, 570..710, 224..553);
    let lintel = different(images, 480..800, 95..206);
    assert!(
        left > 2400 && right > 2400 && body > 1100,
        "{left} {right} {body}"
    );
    assert_eq!(lintel, 0);
    json!({"left":left,"right":right,"body":body,"door_top":lintel,"threshold_gray":8})
}
