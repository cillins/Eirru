//! A parametric block, built around the two road edges. Lane, sidewalk,
//! markings and storefronts all move with the requested road width.
use super::assets::Set;
use crate::World;

pub(super) fn street(set: &mut Set, world: &World) {
    let w = world.road_width_m;
    set.block(
        "road.asphalt",
        [0., -0.081, -0.5 * w],
        [36., 0.16, w],
        0.155,
    );
    set.block("road.near_walk", [0., -0.09, 5.], [36., 0.18, 10.], 0.52);
    set.block(
        "road.far_walk",
        [0., -0.09, -w - 2.35],
        [36., 0.18, 4.7],
        0.52,
    );
    let stripes = (w / 0.73).round() as i32;
    for i in 0..stripes {
        let pitch = w / stripes as f32;
        set.block(
            format!("road.crosswalk_{i}"),
            [0., 0.0002, -(i as f32 + 0.5) * pitch],
            [2.72, 0.002, pitch * 0.51],
            0.81,
        );
    }
    for i in -8..8 {
        let x = 1.43 * i as f32 + 0.715;
        for (key, z) in [("near", 1.46), ("far", -w - 1.46)] {
            set.block(
                format!("road.{key}_joint_{i}"),
                [x, 0.0002, z],
                [0.009, 0.0005, 2.9],
                0.29,
            );
        }
    }
    for (key, s) in [("left", -1.), ("right", 1.)] {
        for (edge, z) in [("near", 0.155), ("far", -w - 0.155)] {
            set.block(
                format!("road.{edge}_{key}_curb"),
                [s * 9.74, 0.065, z],
                [16., 0.13, 0.31],
                0.71,
            );
        }
        for i in 0..6 {
            set.block(
                format!("road.{key}_mark_{i}"),
                [s * (2.84 + 2.8 * i as f32), 0.0001, -w * 0.5],
                [1.47, 0.002, 0.08],
                0.78,
            );
        }
        set.block(
            format!("road.{key}_post"),
            [s * 3.54, 1.74, -w - 0.81],
            [0.092, 3.48, 0.092],
            0.18,
        );
        set.block(
            format!("road.{key}_base"),
            [s * 3.54, 0.18, -w - 0.81],
            [0.205, 0.36, 0.205],
            0.3,
        );
        set.block(
            format!("road.{key}_light"),
            [s * 3.54, 3.45, -w - 0.49],
            [0.32, 0.15, 0.87],
            0.3,
        );
        for (j, z) in [-0.7, -0.91, -1.12].into_iter().enumerate() {
            set.block(
                format!("road.{key}_bench_{j}"),
                [s * 2.27, 0.47, -w - 1.08 + z],
                [1.73, 0.06, 0.184],
                0.37,
            );
            set.block(
                format!("road.{key}_back_{j}"),
                [s * 2.27, 0.595 + j as f32 * 0.129, -w - 2.31],
                [1.73, 0.105, 0.066],
                0.37,
            );
        }
        for i in [0, 1] {
            let x = s * 2.27 - 0.655 + 1.31 * i as f32;
            set.block(
                format!("road.{key}_leg_{i}"),
                [x, 0.22, -w - 2.],
                [0.086, 0.44, 0.53],
                0.2,
            );
            set.block(
                format!("road.{key}_end_{i}"),
                [x, 0.64, -w - 2.355],
                [0.07, 0.52, 0.07],
                0.2,
            );
        }
    }
    let facade = -w - 3.89;
    set.block("road.facade", [0., 3.7, facade], [28., 7.4, 0.44], 0.53);
    set.block(
        "road.course",
        [0., 3.48, facade + 0.3],
        [28., 0.26, 0.64],
        0.73,
    );
    set.block(
        "road.base",
        [0., 0.147, facade + 0.28],
        [28., 0.295, 0.45],
        0.46,
    );
    for i in -3..=3 {
        let x = i as f32 * 3.48;
        let id = format!("road.shop_{i}");
        set.block(
            format!("{id}_glass"),
            [x, 1.61, facade + 0.31],
            [3.48 - 0.34, 2.66, 0.2],
            0.091,
        );
        set.block(
            format!("{id}_column"),
            [x + 1.74, 1.74, facade + 0.39],
            [0.34, 3.48, 0.62],
            0.62,
        );
        set.block(
            format!("{id}_rail"),
            [x, 2.23, facade + 0.44],
            [3.48 - 0.34, 0.078, 0.16],
            0.34,
        );
        set.block(
            format!("{id}_awning"),
            [x, 3., facade + 0.85],
            [3.48 - 0.34, 0.155, 1.45],
            0.28,
        );
        set.block(
            format!("{id}_rim"),
            [x, 2.902, facade + 1.54],
            [3.48 - 0.34, 0.186, 0.105],
            0.21,
        );
        for j in [-1, 1] {
            let s = j as f32;
            set.block(
                format!("{id}_mullion_{j}"),
                [x + 0.56 * s, 1.56, facade + 0.44],
                [0.06, 2.77, 0.15],
                0.31,
            );
            set.block(
                format!("{id}_window_{j}"),
                [x + 0.78 * s, 4.96, facade + 0.23],
                [1.27, 2.1, 0.18],
                0.21,
            );
            set.block(
                format!("{id}_sill_{j}"),
                [x + 0.78 * s, 3.92, facade + 0.33],
                [1.38, 0.097, 0.44],
                0.72,
            );
        }
    }
    set.block(
        "road.shop_door",
        [0., 1.11, facade + 0.535],
        [1.066, 2.22, 0.12],
        0.16,
    );
    set.block(
        "road.shop_pull",
        [0.37, 1.04, facade + 0.643],
        [0.043, 0.585, 0.102],
        0.8,
    );
    if world.bar {
        bar(set, world.door_width_m * 0.5, world.door_height_m);
    }
}

fn bar(set: &mut Set, half: f32, h: f32) {
    for (name, s) in [("left", -1.), ("right", 1.)] {
        let x = s * (half + 1.4);
        set.block(
            format!("bar.{name}_sill"),
            [x, 0.37, 2.85],
            [2.8, 0.74, 0.24],
            0.24,
        );
        set.block(
            format!("bar.{name}_glass"),
            [x, 0.37 + h * 0.5, 2.85],
            [2.8, h - 0.74, 0.04],
            0.072,
        );
        set.block(
            format!("bar.{name}_frame"),
            [s * (half + 0.075), h * 0.5, 2.85],
            [0.15, h, 0.33],
            0.18,
        );
        set.block(
            format!("bar.{name}_trim"),
            [s * half, h * 0.5, 2.93],
            [0.045, h, 0.14],
            0.69,
        );
        for i in 0..3 {
            set.block(
                format!("bar.{name}_mullion_{i}"),
                [s * (half + 0.72 + 0.66 * i as f32), h * 0.5 + 0.37, 2.9],
                [0.056, h - 0.74, 0.12],
                0.34,
            );
        }
        set.block(
            format!("bar.{name}_counter"),
            [x, 0.507, 4.85],
            [1.32, 1.014, 2.76],
            0.25,
        );
        set.block(
            format!("bar.{name}_top"),
            [x, 1.061, 4.85],
            [1.53, 0.094, 2.87],
            0.65,
        );
        for i in 0..3 {
            let j = i as f32;
            let z = 3.89 + 0.92 * j;
            let seat = s * (half + 0.364);
            set.block(
                format!("bar.{name}_seat_{i}"),
                [seat, 0.721, z],
                [0.417, 0.138, 0.417],
                0.17,
            );
            set.block(
                format!("bar.{name}_stem_{i}"),
                [seat, 0.328, z],
                [0.091, 0.656, 0.091],
                0.32,
            );
            set.block(
                format!("bar.{name}_foot_{i}"),
                [seat, 0.022, z],
                [0.35, 0.044, 0.35],
                0.33,
            );
            let bottle = s * (half + 0.748 + 0.13 * (i % 2) as f32);
            let z = 3.62 + 0.145 * j;
            let bh = 0.16 + 0.035 * j;
            set.block(
                format!("bar.{name}_bottle_{i}"),
                [bottle, 1.108 + bh * 0.5, z],
                [0.082, bh, 0.082],
                0.119,
            );
            set.block(
                format!("bar.{name}_label_{i}"),
                [bottle, 1.108 + bh * 0.55, z],
                [0.084, bh * 0.36, 0.084],
                0.68,
            );
            set.block(
                format!("bar.{name}_neck_{i}"),
                [bottle, 1.151 + bh, z],
                [0.04, 0.086, 0.04],
                0.24,
            );
        }
    }
    set.block(
        "bar.beam",
        [0., h + 0.42, 2.85],
        [2. * half + 5.6, 0.84, 0.28],
        0.35,
    );
    set.block(
        "bar.header",
        [0., h + 0.054, 2.86],
        [2. * half + 0.31, 0.11, 0.331],
        0.16,
    );
    set.block("bar.mat", [0., 0.0015, 3.53], [1.64, 0.003, 1.09], 0.16);
    let x = -half - 0.662;
    set.block("bar.sign", [x, 1.652, 3.01], [0.99, 0.474, 0.082], 0.04);
    for (i, s) in [-1., 1.].into_iter().enumerate() {
        set.block(
            format!("bar.border_{i}"),
            [x, 1.652 + s * 0.20, 3.058],
            [0.946, 0.015, 0.018],
            0.76,
        );
    }
    for (k, rows) in [
        [
            "11110", "10001", "10001", "11110", "10001", "10001", "11110",
        ],
        [
            "01110", "10001", "10001", "11111", "10001", "10001", "10001",
        ],
        [
            "11110", "10001", "10001", "11110", "10100", "10010", "10001",
        ],
    ]
    .iter()
    .enumerate()
    {
        for (i, row) in rows.iter().enumerate() {
            for (j, bit) in row.bytes().enumerate() {
                if bit == b'1' {
                    set.block(
                        format!("bar.glyph_{k}_{i}_{j}"),
                        [
                            x + 0.30 * (k as f32 - 1.) + 0.044 * (j as f32 - 2.),
                            1.652 + (3. - i as f32) * 0.042,
                            3.065,
                        ],
                        [0.044, 0.042, 0.025],
                        0.98,
                    );
                }
            }
        }
    }
}
