//! Checks on decoded pixels, independent of both the camera code and GPU receipts.
use png::{BitDepth, ColorType, Decoder};
use std::{fs::File, io::BufReader, path::Path};

pub struct Image {
    width: usize,
    gray: Vec<u8>,
}

impl Image {
    pub fn load(path: &Path, width: u32, height: u32) -> Self {
        let mut reader = Decoder::new(BufReader::new(File::open(path).unwrap()))
            .read_info()
            .unwrap();
        let mut rgba = vec![0; reader.output_buffer_size().unwrap()];
        let frame = reader.next_frame(&mut rgba).unwrap();
        assert_eq!((frame.width, frame.height), (width, height));
        assert_eq!(
            (frame.color_type, frame.bit_depth),
            (ColorType::Rgba, BitDepth::Eight)
        );
        assert_eq!(frame.buffer_size(), (width * height * 4) as usize);
        reader.finish().unwrap();
        let gray: Vec<_> = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&[r, g, b, a]| {
                assert_eq!(a, 255);
                assert!(r.abs_diff(g) <= 1 && b.abs_diff(g) <= 1);
                g
            })
            .collect();
        Self {
            width: width as usize,
            gray,
        }
    }

    fn at(&self, x: usize, y: usize) -> u8 {
        self.gray[y * self.width + x]
    }

    pub fn doorway(&self) {
        // In the supplied shot, wall > sky, floor > wall, clay head > sky.
        // An inverted, all-clear or all-wall image must fail these checks.
        let sky = self.at(560, 220);
        let wall = self.at(300, 220);
        let floor = self.at(300, 630);
        assert!(wall.saturating_sub(sky) > 25 && floor.saturating_sub(wall) > 15);
        assert!(self.at(640, 205).saturating_sub(sky) > 45);
        assert!(self.at(640, 280).saturating_sub(sky) > 45);
        assert!(self.at(640, 115).saturating_sub(sky) > 25);
        assert!(self.at(640, 162).abs_diff(sky) < 3);
    }

    pub fn jambs(&self) -> [usize; 2] {
        // This scanline is below the lintel and above either head position.
        let edge = |x| self.at(x, 162).abs_diff(self.at(640, 162)) > 22;
        let left = (0..640).rev().find(|&x| edge(x)).unwrap();
        let right = (640..1280).find(|&x| edge(x)).unwrap();
        assert!(left.abs_diff(505) < 10 && right.abs_diff(775) < 10);
        [left, right]
    }

    pub fn head_x(&self) -> f64 {
        // The brightest region on this scanline must move with the head.
        let threshold = self.at(300, 205).saturating_add(18);
        let xs: Vec<usize> = (530..850)
            .filter(|&x| self.at(x, 205) > threshold)
            .collect();
        assert!(
            (8..45).contains(&xs.len()),
            "unexpected head width {}",
            xs.len()
        );
        xs.iter().sum::<usize>() as f64 / xs.len() as f64
    }

    pub fn changed(&self, other: &Self, tolerance: u8) -> usize {
        assert_eq!(self.gray.len(), other.gray.len());
        self.gray
            .iter()
            .zip(&other.gray)
            .filter(|(a, b)| a.abs_diff(**b) > tolerance)
            .count()
    }

    pub fn half_size_error(&self, small: &Self) -> f64 {
        // 641×360 has the same vertical FOV but half a pixel more on both
        // sides than an exact half-size render. Check all rows, not just corners.
        let mut sum = 0.0;
        for y in 0..360 {
            for x in 1..640 {
                let reference = [
                    self.at(2 * x - 1, 2 * y),
                    self.at(2 * x, 2 * y),
                    self.at(2 * x - 1, 2 * y + 1),
                    self.at(2 * x, 2 * y + 1),
                ]
                .map(f64::from)
                .iter()
                .sum::<f64>()
                    * 0.25;
                sum += (reference - f64::from(small.at(x, y))).abs();
            }
        }
        sum / (639.0 * 360.0)
    }

    pub fn check_occluded(&self) {
        // The front box covers the viewport. An actor drawn last without depth
        // testing would leave a visible silhouette at the frame centre.
        let wall = self.at(75, 90);
        assert!(wall > 145);
        for x in 135..185 {
            for y in 55..125 {
                assert!(self.at(x, y).abs_diff(wall) <= 4);
            }
        }
    }
}
