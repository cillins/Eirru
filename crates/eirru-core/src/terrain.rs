//! A bounded walking surface, extruded across its width. Terrain queries,
//! route length and the GPU mesh all use the same piecewise planar profile.
use crate::SceneError;
use glam::{Vec3, vec3};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Terrain {
    /// XZ origin and horizontal run direction in world space.
    #[serde(default)]
    pub origin_xz: [f32; 2],
    #[serde(default = "unit_x")]
    pub direction_xz: [f32; 2],
    pub width_m: f32,
    /// Pairs of horizontal run and absolute Y, in metres.
    pub profile_m: Vec<[f32; 2]>,
    /// Optional surface marks for reviewing contact in a fixed camera.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub markers_m: Option<f32>,
}

fn unit_x() -> [f32; 2] {
    [1., 0.]
}

impl Terrain {
    pub(crate) fn check(&self) -> Result<(), SceneError> {
        let bad = |field: &str, msg: &str| {
            SceneError::new("INVALID_TERRAIN", format!("terrain.{field}"), msg)
        };
        if !self.origin_xz.iter().all(|x| x.is_finite()) {
            return Err(bad("origin_xz", "expected a finite horizontal origin"));
        }
        if vec3(self.direction_xz[0], 0., self.direction_xz[1])
            .try_normalize()
            .is_none()
        {
            return Err(bad(
                "direction_xz",
                "expected a nonzero horizontal direction",
            ));
        }
        if !self.width_m.is_finite() || self.width_m <= 0. {
            return Err(bad("width_m", "expected a positive finite terrain width"));
        }
        if !(2..=256).contains(&self.profile_m.len()) {
            return Err(bad("profile_m", "expected 2 to 256 [run, elevation] pairs"));
        }
        for (i, &[run, y]) in self.profile_m.iter().enumerate() {
            let field = format!("profile_m[{i}]");
            if !run.is_finite() || !y.is_finite() {
                return Err(bad(&field, "expected finite distances in metres"));
            }
            if i > 0 {
                let [prev, height] = self.profile_m[i - 1];
                if run <= prev || !(run - prev).is_finite() {
                    return Err(bad(&field, "run coordinates must strictly increase"));
                }
                let grade = (y - height) / (run - prev);
                if !grade.is_finite() || grade.abs() > 0.60 + 2. * f32::EPSILON {
                    return Err(bad(
                        &field,
                        "walking grade must be at most 0.60 in magnitude",
                    ));
                }
            }
        }
        let (min, max) = self.bounds();
        if !(max - min).length().is_finite() {
            return Err(bad("profile_m", "terrain bounds overflow"));
        }
        if let Some(gap) = self.markers_m {
            let (a, b) = self.extent();
            if !gap.is_finite() || gap < 0.05 || (b - a) / gap > 2048. {
                return Err(bad(
                    "markers_m",
                    "use a spacing of at least 0.05 m and at most 2048 marks",
                ));
            }
        }
        Ok(())
    }

    pub fn axis(&self) -> Vec3 {
        vec3(self.direction_xz[0], 0., self.direction_xz[1]).normalize()
    }

    pub fn origin(&self) -> Vec3 {
        vec3(self.origin_xz[0], 0., self.origin_xz[1])
    }

    pub fn extent(&self) -> (f32, f32) {
        (self.profile_m[0][0], self.profile_m.last().unwrap()[0])
    }

    pub fn run(&self, p: Vec3) -> f32 {
        self.axis().dot(p - self.origin())
    }

    pub fn contains(&self, p: Vec3, margin: f32) -> bool {
        let (lo, hi) = self.extent();
        let s = self.run(p);
        let lateral = self.axis().cross(Vec3::Y).dot(p - self.origin());
        s >= lo + margin && s <= hi - margin && lateral.abs() + margin <= self.width_m * 0.5
    }

    /// Height and signed grade along the run axis. Use the terminal planes
    /// at the ends for small numerical differences in boundary samples.
    pub fn sample(&self, run: f32) -> (f32, f32) {
        let i = self
            .profile_m
            .partition_point(|p| p[0] <= run)
            .clamp(1, self.profile_m.len() - 1);
        let [s0, y0] = self.profile_m[i - 1];
        let [s1, y1] = self.profile_m[i];
        let grade = (y1 - y0) / (s1 - s0);
        (y0 + (run - s0) * grade, grade)
    }

    pub fn point(&self, run: f32, lateral: f32) -> Vec3 {
        (self.origin() + self.axis() * run + self.axis().cross(Vec3::Y) * lateral)
            .with_y(self.sample(run).0)
    }

    pub fn project(&self, p: Vec3) -> Vec3 {
        p.with_y(self.sample(self.run(p)).0)
    }

    pub fn normal(&self, p: Vec3) -> Vec3 {
        (Vec3::Y - self.axis() * self.sample(self.run(p)).1).normalize()
    }

    pub fn bounds(&self) -> (Vec3, Vec3) {
        let mut lo = Vec3::INFINITY;
        let mut hi = Vec3::NEG_INFINITY;
        for &[s, _] in &self.profile_m {
            for sign in [-0.5, 0.5] {
                let p = self.point(s, sign * self.width_m);
                lo = lo.min(p);
                hi = hi.max(p);
            }
        }
        (lo, hi)
    }

    /// Split a straight XZ walk where it crosses the profile creases. This
    /// keeps distance and timing correct even for a hill with equal end heights.
    pub(crate) fn route(&self, from: Vec3, to: Vec3) -> Vec<(f32, Vec3)> {
        let mut knots = vec![(0., from)];
        let a = self.run(from);
        let b = self.run(to);
        let mut track = |s: f32, y: f32| {
            if s > a.min(b) && s < a.max(b) {
                let position = from.lerp(to, (s - a) / (b - a)).with_y(y);
                let &(distance, prev) = knots.last().unwrap();
                knots.push((distance + prev.distance(position), position));
            }
        };
        if b > a {
            for &[s, y] in &self.profile_m {
                track(s, y);
            }
        } else {
            for &[s, y] in self.profile_m.iter().rev() {
                track(s, y);
            }
        }
        let &(distance, prev) = knots.last().unwrap();
        knots.push((distance + prev.distance(to), to));
        knots
    }
}
