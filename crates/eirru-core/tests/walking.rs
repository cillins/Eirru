//! Test the evaluated joints used by the renderer independently of the
//! backwards-compatible blocking track.
use eirru_core::{Animation, Contact, Document, JointSample, Side, leg_centers};
use glam::Vec3;
use serde_json::{Value, json};

const PROFILE: &[u8] = include_bytes!("../../../examples/walk-profile.json");

fn walk(height: f32, length: f32, heading: [f32; 3], ramp: f32) -> Box<Animation> {
    let mut scene: Value = serde_json::from_slice(PROFILE).unwrap();
    scene["objects"][0]["height"] = json!(height);
    scene["objects"][0]["forward"] = json!(heading);
    scene["timeline"]["clips"][1]["to"] = json!([length - 3.4, 0, 0]);
    scene["timeline"]["clips"][1]["ramp_s"] = json!(ramp);
    let Document::Animated(a) = Document::parse(&serde_json::to_vec(&scene).unwrap()).unwrap()
    else {
        panic!()
    };
    a
}

fn actor(a: &Animation, time: f64) -> JointSample {
    a.sample_time(time).unwrap().scene.joints().next().unwrap()
}

fn bend(s: &Side) -> f32 {
    let knee = Vec3::from(s.knee_m);
    (Vec3::from(s.hip_m) - knee)
        .angle_between(knee - Vec3::from(s.ankle_m))
        .to_degrees()
}

#[test]
fn heel_to_toe_roll_has_no_slip_penetration_or_stretched_bones() {
    let forward = [1., 0., 0.];
    for (height, distance, heading, ramp) in [
        (1.8, 6.8, forward, 0.32),
        (1.2, 4.3, [0., 0., 1.], 0.22),
        (2.1, 10.4, [0., 0., -1.], 0.),
        (1.8, 5.7, [-1., 0., 0.], 0.8),
        (1.7, 0.12, forward, 0.1),
        (1.7, 1.0, forward, 2.4),
    ] {
        let a = walk(height, distance, heading, ramp);
        let mut anchors = [[None; 2]; 2];
        let mut contact = [[0; 4]; 2];
        for i in 0..=720 {
            let tracked = actor(&a, f64::from(i) / 120.);
            assert!(tracked.sides.iter().any(|s| s.contact != Contact::Air));
            for (j, s) in tracked.sides.iter().enumerate() {
                let [h, k, f] = leg_centers([-1., 1.][j]);
                for (a, b, len) in [
                    (s.hip_m, s.knee_m, h.distance(k)),
                    (s.knee_m, s.ankle_m, k.distance(f)),
                ] {
                    let delta = (Vec3::from(a).distance(b.into()) - len * height / 1.8).abs();
                    assert!(delta < 1e-5, "bone error {delta} at tick {i}, side {j}");
                }
                let active = match s.contact {
                    Contact::Heel => [true, false],
                    Contact::Sole => [true, true],
                    Contact::Toe => [false, true],
                    Contact::Air => [false, false],
                };
                contact[j][s.contact as usize] += 1;
                for (n, point) in [s.heel_m, s.toe_m].into_iter().enumerate() {
                    let point = Vec3::from(point);
                    assert!(
                        point.is_finite() && point.y >= -1e-6,
                        "penetration {point:?}"
                    );
                    if active[n] {
                        let anchor = anchors[j][n].get_or_insert(point);
                        assert!(point.y.abs() < 1e-6, "hovering at {point:?}");
                        assert!(
                            point.distance(*anchor) < 1e-5,
                            "slip at {i}, {j}: {anchor:?} → {point:?}"
                        );
                    } else {
                        anchors[j][n] = None;
                    }
                }
            }
        }
        if distance > 2. {
            assert!(contact.iter().flatten().all(|&n| n > 0), "{contact:?}");
        }
    }
}

#[test]
fn stride_has_a_soft_knee_recovery_and_a_smooth_weight_transfer() {
    let a = walk(1.8, 6.8, [1., 0., 0.], 0.32);
    let mut knees = [vec![], vec![]];
    let mut heights = vec![];
    let mut double_support = 0;
    let mut swing = [0_f32; 2];
    for i in 24..115 {
        let frame = a.sample_frame(i).unwrap();
        let joints = frame.scene.joints().next().unwrap();
        let pose = &joints.pose;
        assert!(pose.body.unwrap().chest_pitch_rad > 0.03);
        let px = frame.scene.project(joints.crown_m).unwrap();
        assert_eq!(frame.scene.projections()[0].head_px, Some(px));
        heights.push(joints.crown_m[1]);
        if joints.sides.iter().all(|s| s.contact != Contact::Air) {
            double_support += 1;
        }
        for (j, s) in joints.sides.iter().enumerate() {
            knees[j].push(bend(s));
            swing[j] = swing[j].max((s.wrist_m[0] - s.hip_m[0]).abs());
        }
    }
    for k in knees {
        assert!(k.iter().all(|&n| (5.0..70.0).contains(&n)));
        assert!(k.iter().any(|&n| n > 55.));
        for w in k.windows(3) {
            assert!((w[1] - w[0]).abs() < 15.0, "snap {w:?}");
            assert!((w[2] - 2. * w[1] + w[0]).abs() < 12.0, "reversal {w:?}");
        }
    }
    assert!((7..23).contains(&double_support));
    assert!(swing.iter().all(|&x| (0.23..0.34).contains(&x)));
    let travel = heights.iter().copied().fold(f32::MIN, f32::max)
        - heights.iter().copied().fold(f32::MAX, f32::min);
    assert!((0.03..0.05).contains(&travel));
    for w in heights.windows(3) {
        assert!((w[2] - 2. * w[1] + w[0]).abs() < 0.008, "bob {w:?}");
    }
}

#[test]
fn walk_eases_in_and_settles_to_the_exact_stationary_pose() {
    let a = walk(1.8, 6.8, [1., 0., 0.], 0.32);
    for t in [0.35, 5.35] {
        let before = actor(&a, t - 0.0001);
        let after = actor(&a, t + 0.0001);
        for (s, b) in before.sides.iter().zip(&after.sides) {
            for (p, q) in [
                (s.hip_m, b.hip_m),
                (s.knee_m, b.knee_m),
                (s.wrist_m, b.wrist_m),
                (s.toe_m, b.toe_m),
                (s.heel_m, b.heel_m),
            ] {
                assert!(
                    Vec3::from(p).distance(q.into()) < 0.00005,
                    "jump at {t}: {p:?} → {q:?}"
                );
            }
        }
        assert!(
            actor(&a, t)
                .sides
                .iter()
                .all(|s| s.contact == Contact::Sole)
        );
    }
    for start in [0.35, 4.75] {
        let samples: Vec<_> = (0..=14)
            .map(|i| actor(&a, start + f64::from(i) / 24.))
            .collect();
        for step in samples.windows(2) {
            for (s, b) in step[0].sides.iter().zip(&step[1].sides) {
                assert!((bend(s) - bend(b)).abs() < 16.);
            }
        }
    }
}

#[test]
fn evaluated_pose_seeks_match_at_any_frame_rate_and_after_reframing() {
    let mut scene: Value = serde_json::from_slice(PROFILE).unwrap();
    scene["timeline"]["fps"] = json!(60);
    let Document::Animated(b) = Document::parse(&serde_json::to_vec(&scene).unwrap()).unwrap()
    else {
        panic!()
    };
    let Document::Animated(a) = Document::parse(PROFILE).unwrap() else {
        panic!()
    };
    for i in [26, 1, 41, 26, 60, 0, 53] {
        let scene = a.sample_frame(2 * i).unwrap().scene;
        let other = b.sample_frame(5 * i).unwrap().scene;
        let view = scene.reframe(scene.camera().clone(), 640, 360).unwrap();
        let read = |s: &eirru_core::Scene| json!(s.joints().collect::<Vec<_>>());
        assert_eq!(read(&scene), read(&other));
        assert_eq!(read(&scene), read(&view));
    }
}

#[test]
fn a_slow_walk_shortens_the_step_and_softens_the_arm_swing() {
    let evaluate = |duration: f64| {
        let mut scene: Value = serde_json::from_slice(PROFILE).unwrap();
        let clips = &mut scene["timeline"]["clips"];
        clips[1]["to"] = json!([-0.4, 0, 0]);
        clips[1]["end_s"] = json!(0.35 + duration);
        clips[1]["ramp_s"] = json!(0.22);
        clips[2]["start_s"] = json!(0.35 + duration);
        let Document::Animated(a) = Document::parse(&serde_json::to_vec(&scene).unwrap()).unwrap()
        else {
            panic!()
        };
        let mut last = [Contact::Sole; 2];
        let mut landings = 0;
        let mut swing = 0_f32;
        for n in 0..=600 {
            let s = actor(&a, 0.35 + duration * f64::from(n) / 600.);
            for (i, foot) in s.sides.iter().enumerate() {
                if last[i] == Contact::Air && foot.contact == Contact::Heel {
                    landings += 1;
                }
                last[i] = foot.contact;
                swing = swing.max(s.pose.arm_swing_rad[i].abs());
            }
        }
        (landings, swing)
    };
    let (slow_count, slow_swing) = evaluate(4.);
    let (brisk_count, brisk_swing) = evaluate(2.);
    assert!(slow_count > brisk_count && brisk_count >= 3);
    assert!(slow_swing > 0.1 && slow_swing < 0.8 * brisk_swing);
}

#[test]
fn long_steps_release_the_trailing_foot_without_a_knee_snap() {
    let Document::Animated(a) =
        Document::parse(include_bytes!("../../../examples/crossing.json")).unwrap()
    else {
        panic!()
    };
    let mut previous = [None; 2];
    let mut steps = 0;
    for i in 0..a.frame_count() {
        let frame = a.sample_frame(i).unwrap();
        let motion = frame.scene.motion(0).unwrap();
        if motion.action != eirru_core::Action::Walk {
            previous = [None; 2];
            continue;
        }
        let sample = frame.scene.joints().next().unwrap();
        for (index, side) in sample.sides.iter().enumerate() {
            let flex = bend(side);
            if let Some((last, contact)) = previous[index] {
                let change: f32 = flex - last;
                assert!(
                    change.abs() < 16.,
                    "knee snap at frame {i}: {last} → {flex}"
                );
                if contact == Contact::Toe && side.contact == Contact::Air {
                    assert!(flex > 24., "stiff trailing knee at frame {i}: {flex}");
                    steps += 1;
                }
            }
            previous[index] = Some((flex, side.contact));
        }
    }
    assert!(steps >= 10, "only {steps} toe-offs");
}
