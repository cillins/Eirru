//! A single plane has a closed-form heel or toe pivot. At a break of
//! grade or the edge of a mat, find the actual support on the shoe mesh,
//! then roll from the neutral stance about it, independent of frame rate.
use super::{ik::roll, rig::sole};
use crate::{Object, Scene, Terrain};
use glam::{Quat, Vec3, vec3};
use std::{collections::BTreeMap, f32::consts::TAU};

#[derive(Debug)]
struct Pad {
    center: Vec3,
    half: Vec3,
    inverse: Quat,
}

#[derive(Debug)]
pub(super) struct Floor(Vec<Pad>);

impl Floor {
    pub(super) fn from_scene(
        scene: &Scene,
        tracks: &BTreeMap<usize, Vec<usize>>,
        transforms: &super::transform::Plan,
    ) -> Self {
        let mut pads = Vec::new();
        for (i, obj) in scene.objects().iter().enumerate() {
            if let Object::Box { center, size, .. } = obj
                && scene.horizontal_support(i)
                && !tracks.contains_key(&scene.controller(i))
                && !transforms.contains(scene.controller(i))
            {
                pads.push(Pad {
                    center: Vec3::from(*center),
                    half: Vec3::from(*size) * 0.5,
                    inverse: obj.orientation().conjugate(),
                });
            }
        }
        Self(pads)
    }
}

pub(super) struct ContactSurface {
    pub ankle: Vec3,
    pub basis: Quat,
    pub support: Vec3,
    pub on_geometry: bool,
}

struct Shoe {
    basis: Quat,
    side: f32,
    scale: f32,
}

#[derive(Clone, Copy)]
struct Fit {
    ankle: Vec3,
    pressure: Vec3,
    pitch: f32,
}

enum Ground<'a> {
    Profile(&'a Terrain, &'a [[f32; 2]]),
    Pads(Vec<&'a Pad>, Option<f32>),
}

impl Floor {
    /// Vertical clearance of an evaluated point, also valid at a pad edge.
    pub fn gap(&self, terrain: Option<&Terrain>, p: Vec3, root_y: f32, height: f32) -> f32 {
        if let Some(t) = terrain {
            return p.y - t.project(p).y;
        }
        let mut top: Option<f32> = None;
        for pad in &self.0 {
            let h = pad.top();
            if (h - root_y).abs() > 0.015 * height {
                continue;
            }
            let d = (pad.inverse * (p - pad.center)).abs() - pad.half;
            if d.x.max(d.z) <= 1e-6 {
                top = Some(top.map_or(h, |y| y.max(h)));
            }
        }
        p.y - top.unwrap_or(root_y)
    }

    pub fn fit(
        &self,
        terrain: Option<&Terrain>,
        at: Vec3,
        heading: Quat,
        scale: f32,
        side: f32,
        pitch: f32,
    ) -> ContactSurface {
        let mut shoe = Shoe {
            basis: heading,
            side,
            scale,
        };
        // Include the whole sole, even at the most extended phase of a roll.
        let reach = 0.24 * scale;
        let (point, ground) = if let Some(t) = terrain {
            let point = t.project(at);
            let run = t.run(point);
            let low = t.profile_m.partition_point(|p| p[0] < run - reach);
            let high = t.profile_m.partition_point(|p| p[0] <= run + reach);
            let knots = &t.profile_m[low..high];
            let mut grade = t.sample(run).1;
            if !knots.is_empty() {
                // Take the secant over the actual projected sole. A crease
                // just behind the heel must not tilt a fully supported shoe.
                let dir = Quat::from_rotation_y(-side * 0.10) * heading.conjugate() * t.axis();
                let [_, rx, rz, z] = super::SOLE_RINGS[0];
                // Use the extrema of the tessellated ring. A continuous
                // ellipse has a slightly longer chord and would leave a
                // microscopic gap at toe-off at the bottom of a slope.
                let mut min = f32::INFINITY;
                let mut max = f32::NEG_INFINITY;
                for i in 0..32 {
                    let (s, c) = (TAU * i as f32 / 32.).sin_cos();
                    let x = rx * c * dir.x + (z + rz * s) * dir.z;
                    min = min.min(x);
                    max = max.max(x);
                }
                for _ in 0..7 {
                    let m = scale / (1. + grade * grade).sqrt();
                    let a = run + min * m;
                    let b = run + max * m;
                    if a >= b {
                        break;
                    }
                    grade = if knots.iter().any(|p| p[0] > a && p[0] < b) {
                        (t.sample(b).0 - t.sample(a).0) / (b - a)
                    } else {
                        t.sample(a + (b - a) * 0.5).1
                    };
                }
            }
            shoe.basis = Quat::from_axis_angle(t.axis().cross(Vec3::Y), grade.atan()) * heading;
            if knots.is_empty() {
                return shoe.plane(point, pitch, true);
            }
            (point, Ground::Profile(t, knots))
        } else {
            let mut full: Option<f32> = None;
            let mut partial = vec![];
            for pad in &self.0 {
                // Restrict incidental ground details to 1.5% of body height.
                let top = pad.top();
                if (top - at.y).abs() > 0.027 * scale {
                    continue;
                }
                let d = (pad.inverse * (at - pad.center)).abs() - pad.half;
                let edge = d.x.max(d.z);
                if edge < -reach {
                    full = Some(full.map_or(top, |y| y.max(top)));
                } else if edge < reach {
                    partial.push(pad);
                }
            }
            partial.retain(|p| full.is_none_or(|h| p.top() > h));
            let point = at.with_y(full.unwrap_or(at.y));
            if partial.is_empty() {
                return shoe.plane(point, pitch, full.is_some());
            }
            (point, Ground::Pads(partial, full))
        };
        let neutral = point + shoe.basis * Vec3::Y * (0.092 * scale);
        let Some(start) = shoe.fit(&ground, neutral, 0., pitch) else {
            return shoe.plane(at, pitch, false);
        };
        let fit = shoe.rotate(&ground, start, pitch, 0);
        ContactSurface {
            ankle: fit.ankle,
            basis: shoe.basis,
            support: fit.pressure,
            on_geometry: true,
        }
    }
}

impl Shoe {
    fn plane(&self, point: Vec3, pitch: f32, on_geometry: bool) -> ContactSurface {
        let pivot = if pitch == 0. {
            sole(self.side, true).lerp(sole(self.side, false), 0.5)
        } else {
            sole(self.side, pitch > 0.)
        };
        ContactSurface {
            ankle: point + self.basis * (Vec3::Y * 0.092 + roll(pitch)) * self.scale,
            basis: self.basis,
            support: point + self.basis * pivot.with_y(0.) * self.scale,
            on_geometry,
        }
    }

    // Re-evaluate only when the pressure transfers to another edge. Splitting
    // by angle (not by frame) keeps reverse scrubbing and retiming repeatable.
    fn rotate(&self, ground: &Ground, start: Fit, pitch: f32, depth: u8) -> Fit {
        let angle = pitch - start.pitch;
        if angle == 0. {
            return start;
        }
        let change = self.basis * Quat::from_rotation_x(angle) * self.basis.conjugate();
        let ankle = start.pressure + change * (start.ankle - start.pressure);
        let Some(fit) = self.fit(ground, ankle, pitch, pitch) else {
            return Fit {
                ankle,
                pitch,
                ..start
            };
        };
        if depth < 14 && (fit.ankle.y - ankle.y).abs() > 0.000002 * self.scale {
            let mid = self.rotate(ground, start, start.pitch + 0.5 * angle, depth + 1);
            self.rotate(ground, mid, pitch, depth + 1)
        } else {
            fit
        }
    }

    fn fit(&self, ground: &Ground, ankle: Vec3, pitch: f32, direction: f32) -> Option<Fit> {
        let rotation = self.basis * Quat::from_rotation_x(pitch);
        let rim = rotation * Quat::from_rotation_y(0.1 * self.side);
        let preferred = if direction == 0. {
            ankle + rim * vec3(0., -0.092, 0.057) * self.scale
        } else {
            ankle + rotation * sole(self.side, direction > 0.) * self.scale
        };
        let mut lift = f32::NEG_INFINITY;
        let mut pressure = Vec3::ZERO;
        let mut cost = f32::INFINITY;
        let mut check = |p: Vec3, height: f32| {
            let d = height - p.y;
            // Break coplanar ties towards the anatomical roll pivot.
            let c = p.distance_squared(preferred);
            if d > lift + 5e-7 || (d >= lift - 5e-7 && c < cost) {
                pressure = p.with_y(height);
                cost = c;
            }
            lift = lift.max(d);
        };
        match ground {
            Ground::Profile(t, _) => check(preferred, t.project(preferred).y),
            Ground::Pads(pads, h) => {
                if let Some(y) = h {
                    check(preferred, *y)
                }
                for pad in pads {
                    let d = (pad.inverse * (preferred - pad.center)).abs();
                    if d.x <= pad.half.x && d.z <= pad.half.z {
                        check(preferred, pad.top());
                    }
                }
            }
        }
        for [y, rx, rz, z] in super::SOLE_RINGS {
            let points: [Vec3; 32] = std::array::from_fn(|i| {
                let (s, c) = (TAU * i as f32 / 32.).sin_cos();
                ankle + rim * vec3(rx * c, y - 0.092, z + rz * s) * self.scale
            });
            match ground {
                Ground::Profile(t, knots) => {
                    let mut a = points[31];
                    let mut sa = t.run(a);
                    for b in points {
                        let sb = t.run(b);
                        check(b, t.sample(sb).0);
                        for &[s, h] in *knots {
                            if s > sa.min(sb) && s < sa.max(sb) {
                                check(a.lerp(b, (s - sa) / (sb - sa)), h);
                            }
                        }
                        a = b;
                        sa = sb;
                    }
                }
                Ground::Pads(pads, _) => {
                    for pad in pads {
                        pad.probe(&points, rim * Vec3::Y, &mut check);
                    }
                }
            }
        }
        lift.is_finite().then_some(Fit {
            ankle: ankle + Vec3::Y * lift,
            pressure,
            pitch,
        })
    }
}

impl Pad {
    fn top(&self) -> f32 {
        self.center.y + self.half.y
    }

    /// Clip the actual footprint against a rotated rectangular top. An edge
    /// can be under the arch with neither heel nor toe on the higher face.
    fn probe(&self, points: &[Vec3; 32], normal: Vec3, check: &mut impl FnMut(Vec3, f32)) {
        let local = points.map(|p| self.inverse * (p - self.center));
        let top = self.top();
        let mut a = local[31];
        for (i, &b) in local.iter().enumerate() {
            if b.x.abs() <= self.half.x && b.z.abs() <= self.half.z {
                check(points[i], top);
            }
            for (x, z) in [(0, 2), (2, 0)] {
                for edge in [-self.half[x], self.half[x]] {
                    if edge > a[x].min(b[x]) && edge < a[x].max(b[x]) {
                        let t = (edge - a[x]) / (b[x] - a[x]);
                        if (a[z] + t * (b[z] - a[z])).abs() <= self.half[z] {
                            check(points[(i + 31) % 32].lerp(points[i], t), top);
                        }
                    }
                }
            }
            a = b;
        }
        // Also cover a narrow pad entirely inside the projected polygon.
        for x in [-self.half.x, self.half.x] {
            for z in [-self.half.z, self.half.z] {
                let corner = vec3(x, 0., z);
                let inside = (0..32).all(|i| {
                    let a = local[i];
                    let b = local[(i + 1) % 32];
                    (b - a).cross(corner - a).y <= 0.
                });
                if inside {
                    let mut p = self.center + self.inverse.conjugate() * corner;
                    p.y += (points[0] - p).dot(normal) / normal.y;
                    check(p, top);
                }
            }
        }
    }
}
