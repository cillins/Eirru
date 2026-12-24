//! A drive path specifies the centre of the road under the axles. Keep the
//! wheel hubs on this plane while the sprung body pitches, banks and settles.
//! Local X points right, Y up, -Z down the vehicle's centreline.
use super::{Bone, Pose, RigSpec, Timeline, VehicleKind, WheelSample, invalid, keyframe};
use crate::SceneError;
use glam::{DQuat, DVec3, Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Waypoint {
    time_s: f64,
    at: [f64; 3],
    #[serde(skip_serializing_if = "Option::is_none")]
    motion_s: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    yaw_deg: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pitch_deg: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    bank_deg: Option<f64>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    airborne: bool,
}
impl keyframe::Key for Waypoint {
    fn time(&self) -> f64 {
        self.time_s
    }
    fn curve(&self) -> keyframe::Curve {
        keyframe::Curve::Linear
    }
}

#[derive(Debug, Clone, Copy)]
struct PathPoint {
    at: DVec3,
    clock: f64,
    yaw: f64,
    grade: f64,
    bank: Option<f64>,
    airborne: bool,
}

fn blend(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn short(angle: f64) -> f64 {
    angle.sin().atan2(angle.cos())
}

// Interpolate on the motion clock. A change in playback rate must not
// become an acceleration impulse at the next sparse waypoint.
fn motion_time(key: &Waypoint) -> f64 {
    key.motion_s.unwrap_or(key.time_s)
}

// Monotone Hermite slopes avoid overshoot at a stop or lane reversal.
fn tangent(keys: &[Waypoint], i: usize) -> DVec3 {
    let slope = |i: usize| {
        (DVec3::from(keys[i + 1].at) - DVec3::from(keys[i].at))
            / (motion_time(&keys[i + 1]) - motion_time(&keys[i]))
    };
    if i == 0 {
        return slope(0);
    }
    if i + 1 == keys.len() {
        return slope(i - 1);
    }
    let (a, b) = (slope(i - 1), slope(i));
    let mut m = DVec3::ZERO;
    for j in 0..3 {
        if a[j] * b[j] > 0. {
            m[j] = 2. * a[j] * b[j] / (a[j] + b[j]);
        }
    }
    m
}

fn point(keys: &[Waypoint], t: f64) -> PathPoint {
    let j = keys.partition_point(|k| k.time_s <= t);
    let i = j.saturating_sub(1);
    let a = &keys[i];
    let b = &keys[j.min(keys.len() - 1)];
    let dt = b.time_s - a.time_s;
    let k = if dt == 0. { 0. } else { (t - a.time_s) / dt };
    let mut at = DVec3::from(a.at);
    if k != 0. {
        at = at.lerp(b.at.into(), k * k * (3. - 2. * k))
            + (motion_time(b) - motion_time(a))
                * k
                * (1. - k)
                * ((1. - k) * tangent(keys, i) - k * tangent(keys, j));
    }
    let clock = match (a.motion_s, b.motion_s) {
        (Some(s), Some(e)) if dt > 0. => blend(s, e, k),
        (Some(s), _) => s + t - a.time_s,
        _ => t,
    };
    let yaw = a.yaw_deg.unwrap_or_default().to_radians();
    PathPoint {
        at,
        clock,
        yaw: yaw + short(b.yaw_deg.unwrap_or_default().to_radians() - yaw) * k,
        grade: blend(
            a.pitch_deg.unwrap_or_default(),
            b.pitch_deg.unwrap_or_default(),
            k,
        )
        .to_radians(),
        bank: a
            .bank_deg
            .zip(b.bank_deg)
            .map(|(a, b)| blend(a, b, k).to_radians()),
        airborne: a.airborne,
    }
}

fn route(
    i: usize,
    spec: &RigSpec,
    timeline: &Timeline,
    count: u32,
) -> Result<Vec<PathPoint>, SceneError> {
    let mut keys = spec.path.clone();
    for k in &mut keys {
        keyframe::sync_time(&mut k.time_s, timeline.fps);
    }
    keyframe::validate_times(
        &keys,
        &format!("timeline.rigs[{i}].path"),
        timeline.duration_s,
    )?;
    let first = &keys[0];
    for (j, k) in keys.iter().enumerate() {
        let error = |field: &str, msg: &str| invalid(i, &format!("path[{j}].{field}"), msg);
        if !DVec3::from(k.at).as_vec3().is_finite() {
            return Err(error("at", "expected finite coordinates"));
        }
        if k.yaw_deg.is_some() != first.yaw_deg.is_some()
            || k.pitch_deg.is_some() != first.pitch_deg.is_some()
            || k.bank_deg.is_some() != first.bank_deg.is_some()
        {
            return Err(invalid(
                i,
                &format!("path[{j}]"),
                "specify each angle for all waypoints or let the route determine it",
            ));
        }
        if k.pitch_deg.is_some_and(|p| p.abs() >= 90.) {
            return Err(error(
                "pitch_deg",
                "road pitch must be between -90 and 90 degrees",
            ));
        }
        if k.bank_deg.is_some_and(|a| !a.is_finite() || a.abs() >= 90.) {
            return Err(error(
                "bank_deg",
                "body bank must be strictly between -90 and 90 degrees",
            ));
        }
        if k.motion_s.is_some() != first.motion_s.is_some()
            || k.motion_s
                .is_some_and(|s| s < 0. || (j > 0 && k.motion_s <= keys[j - 1].motion_s))
        {
            return Err(error(
                "motion_s",
                "provide an increasing nonnegative motion clock at every waypoint or omit it",
            ));
        }
    }
    let mut frames: Vec<_> = (0..=count)
        .map(|f| {
            point(
                &keys,
                if f == count {
                    timeline.duration_s
                } else {
                    f as f64 / timeline.fps as f64
                },
            )
        })
        .collect();
    let mut last_yaw = 0.;
    let mut last_grade = 0.;
    let mut started = false;
    for f in 0..frames.len() {
        if !frames[f].at.as_vec3().is_finite() || (f > 0 && frames[f].clock <= frames[f - 1].clock)
        {
            return Err(invalid(
                i,
                "path",
                "the sampled path or clock is outside the numerical range",
            ));
        }
        let before = frames[f.saturating_sub(1)];
        let after = frames[(f + 1).min(frames.len() - 1)];
        let d = after.at - before.at;
        let run = d.x.hypot(d.z);
        if run > 1e-7 {
            last_yaw = (-d.x).atan2(-d.z);
            last_grade = d.y.atan2(run);
            if !started {
                for p in &mut frames[..f] {
                    if first.yaw_deg.is_none() {
                        p.yaw = last_yaw;
                    }
                    if first.pitch_deg.is_none() {
                        p.grade = last_grade;
                    }
                }
                started = true;
            }
        }
        if first.yaw_deg.is_none() {
            frames[f].yaw = last_yaw;
        }
        if first.pitch_deg.is_none() {
            frames[f].grade = last_grade;
        }
    }
    Ok(frames)
}

#[derive(Debug, Clone, Copy, Default)]
struct Spring {
    x: f64,
    v: f64,
}
impl Spring {
    /// Closed-form response to a constant target over dt. No dependence on
    /// prior seeks, no unstable integration when motion is played at 1 fps.
    fn follow(&mut self, goal: f64, dt: f64, w: f64, damping: f64) -> f64 {
        let decay = w * damping;
        let rate = w * (1. - damping * damping).sqrt();
        let (s, c) = (rate * dt).sin_cos();
        let drop = (-decay * dt).exp();
        let d = self.x - goal;
        self.x = goal + drop * (d * c + (self.v + decay * d) * s / rate);
        self.v = drop * (self.v * c - (decay * self.v + w * w * d) * s / rate);
        self.x
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct State {
    pub(super) speed: f32,
    pub(super) steer: f32,
    pub(super) bank: f32,
    pub(super) pitch: f32,
    pub(super) compression: f32,
    pub(super) load: f32,
    pub(super) lead: f32,
    pub(super) air_lift: f32,
    pub(super) airborne: bool,
    pub(super) clock: f64,
    pub(super) road_rotation: Quat,
    at: Vec3,
    spin: [f64; 4],
}
#[derive(Debug)]
struct Wheel {
    bone: Bone,
    hub: Vec3,
    front: bool,
    // Optional unsprung part, its sprung attachment and rest direction.
    linkage: Option<(Bone, Vec3, Vec3)>,
}

// A lane-change spline may have a discontinuous second derivative at a
// knot. Smooth just the dynamic channels, leaving path and wheel contacts
// intact. Symmetric passes allow anticipation without delaying a turn.
fn smooth_drive(frames: &mut [State], points: &[PathPoint], bike: bool, wheelbase: f32) {
    fn toward(current: &mut State, near: State, bike: bool) {
        let dt = (current.clock - near.clock).abs();
        let relax = |x: f32, y: f32, lag: f64| x + (y - x) * (-dt / lag).exp() as f32;
        current.bank = relax(current.bank, near.bank, if bike { 0.117 } else { 0.052 });
        current.steer = relax(current.steer, near.steer, 0.057);
        current.lead = relax(current.lead, near.lead, 0.063);
    }
    // At a crest the two axles change grade quickly. Ease the chassis
    // across the break, limiting wheel travel to 8 cm per end.
    let mut grade: Vec<_> = points.iter().map(|p| p.grade).collect();
    let damp = |i: usize, j: usize, grade: &mut [f64]| {
        let dt = (points[i].clock - points[j].clock).abs();
        grade[i] = blend(grade[i], grade[j], (-dt / 0.042).exp());
    };
    for _ in 0..2 {
        for i in 1..frames.len() {
            let near = frames[i - 1];
            toward(&mut frames[i], near, bike);
            damp(i, i - 1, &mut grade);
        }
        for i in (0..frames.len() - 1).rev() {
            let near = frames[i + 1];
            toward(&mut frames[i], near, bike);
            damp(i, i + 1, &mut grade);
        }
    }
    let limit = (0.16 / wheelbase).atan();
    for ((state, point), filtered) in frames.iter_mut().zip(points).zip(grade) {
        state.pitch += ((filtered - point.grade) as f32).clamp(-limit, limit);
        // Explicit lean is already directed. Preserve its timing, even when the
        // steering and suspension of the same vehicle need smoothing.
        if let Some(bank) = point.bank {
            state.bank = bank as f32;
        }
    }
}
#[derive(Debug)]
pub(super) struct Drive {
    frames: Vec<State>,
    fps: f64,
    bike: bool,
    wheels: Vec<Wheel>,
    wheelbase: f32,
    steering: Vec3,
}

impl Drive {
    pub(super) fn compile(
        i: usize,
        spec: &RigSpec,
        timeline: &Timeline,
        count: u32,
        anchor: &impl Fn(&str) -> Result<Vec3, SceneError>,
    ) -> Result<Self, SceneError> {
        let bike = spec.kind == VehicleKind::Motorcycle;
        let steering = anchor("steering")?;
        let mut wheels = Vec::new();
        for &(bone, name) in spec.kind.wheels() {
            let hub = anchor(name)?;
            let front = matches!(bone, Bone::FrontLeft | Bone::FrontRight | Bone::FrontWheel);
            if !(0.02..=4.).contains(&hub.y) || (if front { hub.z >= 0. } else { hub.z <= 0. }) {
                return Err(invalid(
                    i,
                    "target",
                    format!(
                        "{name} needs positive wheel radius in Y, negative Z in front and positive Z at the rear"
                    ),
                ));
            }
            let linkage = match bone {
                Bone::FrontWheel if spec.bones.contains_key(&Bone::FrontFork) => {
                    Some((Bone::FrontFork, steering))
                }
                Bone::RearWheel if spec.bones.contains_key(&Bone::Swingarm) => {
                    Some((Bone::Swingarm, anchor("rear_pivot")?))
                }
                _ => None,
            };
            let linkage = if let Some((role, mount)) = linkage {
                if mount.distance(hub) < 0.1 {
                    return Err(invalid(
                        i,
                        "target",
                        "the suspension pivot is too close to its hub",
                    ));
                }
                Some((role, mount, (mount - hub).normalize()))
            } else {
                None
            };
            wheels.push(Wheel {
                bone,
                hub,
                front,
                linkage,
            });
        }
        if !bike
            && wheels.as_chunks::<2>().0.iter().any(|axle| {
                let (a, b) = (axle[0].hub, axle[1].hub);
                a.x >= 0. || b.x <= 0. || (a.z - b.z).abs() > 0.001
            })
        {
            return Err(invalid(
                i,
                "target",
                "car axles need a left (-X) and a right (+X) hub at the same Z",
            ));
        }
        let wheelbase = wheels.last().unwrap().hub.z - wheels[0].hub.z;
        if wheelbase < 0.1 {
            return Err(invalid(i, "target", "wheelbase is too short"));
        }
        let points = route(i, spec, timeline, count)?;
        let mut frames = Vec::with_capacity(points.len());
        let [
            mut bank,
            mut pitch,
            mut steering_spring,
            mut heave,
            mut load,
            mut head,
            mut lift,
        ] = [Spring::default(); 7];
        let mut spin = [0.; 4];
        let mut spin_rate = [0.; 4];
        for (f, p) in points.iter().enumerate() {
            let prev = points[f.saturating_sub(1)];
            let next = points[(f + 1).min(points.len() - 1)];
            let dt = if f == 0 {
                next.clock - p.clock
            } else {
                p.clock - prev.clock
            };
            let span = next.clock - prev.clock;
            let vel = (next.at - prev.at) / span;
            let acc = if f > 0 && f + 1 < points.len() {
                ((next.at - p.at) / (next.clock - p.clock) - (p.at - prev.at) / dt) * (2. / span)
            } else {
                DVec3::ZERO
            };
            let (s, c) = p.yaw.sin_cos();
            let right = DVec3::new(c, 0., -s);
            let forward = DVec3::new(-s, 0., -c);
            let speed = vel.dot(forward);
            let yaw_rate = short(next.yaw - prev.yaw) / span;
            if !vel.as_vec3().is_finite() || !acc.as_vec3().is_finite() || !yaw_rate.is_finite() {
                return Err(invalid(i, "path", "path velocities must be finite"));
            }
            let lateral = if p.airborne { 0. } else { -acc.dot(right) };
            let longitudinal = if p.airborne { 0. } else { acc.dot(forward) };
            let steer = if speed.abs() > 0.35 {
                (wheelbase as f64 * yaw_rate / speed)
                    .atan()
                    .clamp(-0.61, 0.61)
            } else {
                0.
            };
            // Lean towards a turn on two wheels, roll outwards on four.
            let desired_bank = if bike {
                0.74 * (lateral / 9.81).atan().clamp(-0.92, 0.92)
            } else {
                -0.058 * (lateral / 9.).tanh()
            };
            let roll = bank.follow(desired_bank, dt, if bike { 16. } else { 21. }, 0.81);
            let turn = steering_spring.follow(steer, dt, 33., 0.84);
            let tilt = (if bike { 0.044 } else { 0.035 }) * (longitudinal / 7.).tanh();
            if prev.airborne && !p.airborne {
                // Dampen relative to the landing surface, not world Y.
                let approach = (prev.at - p.at).y / dt + speed * p.grade.tan();
                let impact = (0.93 + 0.33 * approach).clamp(0., 2.6);
                heave.v += impact;
                pitch.v -= impact * 0.86;
                load.v += impact * 10.;
            }
            let compression = heave.follow(if p.airborne { -0.019 } else { 0. }, dt, 23., 0.47);
            let body_pitch = pitch.follow(tilt, dt, 17., 0.61);
            let weight = load.follow((-longitudinal / 10.).clamp(-1., 1.), dt, 15., 0.60);
            let lead = head.follow((yaw_rate * 0.42).clamp(-0.41, 0.41), dt, 18., 0.83);
            let air_lift = lift.follow(if p.airborne { 1. } else { 0. }, dt, 10., 0.81);
            if f > 0 {
                let dyaw = short(p.yaw - prev.yaw);
                let delta = p.at - prev.at;
                let horizontal = delta.x.hypot(delta.z);
                let travel = horizontal
                    * (0.5 * (p.grade + prev.grade)).cos().max(0.15).recip()
                    * if delta.dot(forward) < 0. { -1. } else { 1. };
                for (j, w) in wheels.iter().enumerate() {
                    // Inner wheels travel a shorter arc. In flight preserve
                    // take-off angular velocity on the motion clock.
                    if !p.airborne {
                        let arc = travel + dyaw * w.hub.x as f64;
                        let arc = if w.front {
                            arc.hypot(dyaw * wheelbase as f64).copysign(arc)
                        } else {
                            arc
                        };
                        spin_rate[j] = -arc / (dt * w.hub.y as f64);
                    }
                    spin[j] += spin_rate[j] * dt;
                    if !spin[j].is_finite() {
                        return Err(invalid(i, "path", "wheel travel overflows"));
                    }
                }
            }
            let road_rotation =
                Quat::from_rotation_y(short(p.yaw) as f32) * Quat::from_rotation_x(p.grade as f32);
            frames.push(State {
                at: p.at.as_vec3(),
                road_rotation,
                clock: p.clock,
                speed: speed as f32,
                steer: turn as f32,
                bank: roll as f32,
                pitch: body_pitch as f32,
                compression: compression as f32,
                load: weight as f32,
                lead: lead as f32,
                air_lift: air_lift as f32,
                airborne: p.airborne,
                spin,
            });
        }
        smooth_drive(&mut frames, &points, bike, wheelbase);
        Ok(Self {
            frames,
            fps: timeline.fps as f64,
            bike,
            wheels,
            wheelbase,
            steering,
        })
    }

    pub(super) fn sample(&self, t: f64) -> State {
        let tick = t * self.fps;
        let aligned = if (tick - tick.round()).abs() <= 4. * f64::EPSILON * tick {
            tick.round()
        } else {
            tick
        };
        let index = (aligned as usize).min(self.frames.len() - 1);
        let a = self.frames[index];
        let Some(b) = self.frames.get(index + 1) else {
            return a;
        };
        let u = (aligned - index as f64) as f32;
        if u == 0. {
            return a;
        }
        let m = |x: f32, y: f32| x + (y - x) * u;
        State {
            at: a.at.lerp(b.at, u),
            road_rotation: a.road_rotation.slerp(b.road_rotation, u),
            clock: blend(a.clock, b.clock, u.into()),
            speed: m(a.speed, b.speed),
            steer: m(a.steer, b.steer),
            bank: m(a.bank, b.bank),
            pitch: m(a.pitch, b.pitch),
            compression: m(a.compression, b.compression),
            load: m(a.load, b.load),
            lead: m(a.lead, b.lead),
            air_lift: m(a.air_lift, b.air_lift),
            airborne: a.airborne,
            spin: std::array::from_fn(|j| blend(a.spin[j], b.spin[j], u.into())),
        }
    }

    pub(super) fn bind(
        &self,
        s: &State,
        bones: &mut BTreeMap<Bone, Pose>,
        output: &mut Vec<WheelSample>,
    ) {
        let road = Pose::new(s.at, s.road_rotation);
        let lean = Quat::from_rotation_z(s.bank);
        // A bike pivots close to its contact patch, a car about its roll centre.
        let body_q = Quat::from_rotation_x(s.pitch) * lean;
        let center = Vec3::Y * if self.bike { 0. } else { 0.45 };
        // Width of the standard bike tread. Use the same support model
        // for the rider's frame, the hubs and the reported ground contact.
        let half_width = 0.082;
        let rise = if self.bike {
            s.bank.sin().abs() * half_width
        } else {
            0.
        };
        let body = road.child(
            center - body_q * center + Vec3::Y * (rise - s.compression),
            body_q,
        );
        bones.insert(Bone::Body, body);
        let turn = if self.bike {
            Quat::from_rotation_y(s.steer)
        } else {
            Quat::from_axis_angle(
                Vec3::new(0., 0.258, 0.966).normalize(),
                (s.steer * 11.).clamp(-1.19, 1.19),
            )
        };
        bones.insert(Bone::Steering, body.child(self.steering, turn));
        for (j, w) in self.wheels.iter().enumerate() {
            let curvature = s.steer.tan() / self.wheelbase;
            let yaw = if w.front {
                (curvature * self.wheelbase).atan2(1. + curvature * w.hub.x)
            } else {
                0.
            };
            let lean = if self.bike { lean } else { Quat::IDENTITY };
            let axle = lean * Quat::from_rotation_y(yaw);
            let axis = axle * Vec3::X;
            let radial = Vec3::NEG_Y.reject_from_normalized(axis).normalize() * w.hub.y;
            let edge = if axis.y.abs() > 1e-6 {
                -axis * axis.y.signum() * half_width
            } else {
                Vec3::ZERO
            };
            let support = radial + edge;
            let mut hub = lean * w.hub;
            hub.y = -support.y;
            let spin = (s.spin[j] % std::f64::consts::TAU) as f32;
            let wheel = road.child(hub, axle * Quat::from_rotation_x(spin));
            bones.insert(w.bone, wheel);
            if let Some((role, mount, rest)) = w.linkage {
                // The lower fork and swingarm ride the axle, independent of
                // tyre spin. Aim both tubes at the sprung mount so they
                // telescope on a common axis when the suspension moves.
                let q = if w.front {
                    bones[&Bone::Steering].q
                } else {
                    body.q
                };
                let direction = (body.point(mount) - wheel.at)
                    .try_normalize()
                    .unwrap_or(q * rest);
                // Even a tiny change in rake must move the telescoping
                // tubes. The single-precision arc snaps small angles to zero.
                let aligned = DQuat::from_rotation_arc(
                    (q * rest).as_dvec3().normalize(),
                    direction.as_dvec3().normalize(),
                )
                .as_quat()
                    * q;
                let linkage = Pose::new(wheel.at, aligned);
                bones.insert(role, linkage);
                if w.front {
                    bones.get_mut(&Bone::Steering).unwrap().q = linkage.q;
                }
            }
            let contact = road.point(hub + support);
            output.push(WheelSample {
                bone: w.bone,
                steer_deg: yaw.to_degrees(),
                spin_rad: s.spin[j],
                radius_m: w.hub.y,
                contact: (!s.airborne).then_some(contact.to_array()),
            });
        }
    }
}
