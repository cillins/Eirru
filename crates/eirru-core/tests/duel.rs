use eirru_core::{
    Action, Animation, Document, FIST_RADIUS, Hand, Response, Scene, SceneError, arm_centers,
};
use glam::Vec3;
use serde_json::{Value, json};

const DUEL: &[u8] = include_bytes!("../../../examples/duel.json");
const STREET: &[u8] = include_bytes!("../../../artifacts/v0.6/street/director/scene.json");

fn movie(bytes: &[u8]) -> Result<Box<Animation>, SceneError> {
    let Document::Animated(a) = Document::parse(bytes)? else {
        panic!("expected animation")
    };
    Ok(a)
}

fn changed(f: impl FnOnce(&mut Value)) -> Result<Box<Animation>, SceneError> {
    let mut data: Value = serde_json::from_slice(DUEL).unwrap();
    f(&mut data);
    movie(&serde_json::to_vec(&data).unwrap())
}

fn actor(scene: &Scene, id: &str) -> usize {
    scene.objects().iter().position(|o| o.id() == id).unwrap()
}

#[test]
fn all_frames_follow_archived_camera_traffic_and_forward_motion() {
    let duel = movie(DUEL).unwrap();
    let street = movie(STREET).unwrap();
    assert_eq!(
        (duel.fps(), duel.frame_count(), duel.preview_frame()),
        (24, 192, 67)
    );
    for i in 0..192 {
        let a = duel.sample_frame(i).unwrap().scene;
        let b = street.sample_frame(i).unwrap().scene;
        assert_eq!(json!(a.camera()), json!(b.camera()), "camera at {i}");
        assert_eq!(
            json!(a.motion(actor(&a, "car"))),
            json!(b.motion(actor(&b, "car"))),
            "car at {i}"
        );
        let lead = a.motion(actor(&a, "actor")).unwrap();
        let base = b.motion(actor(&b, "actor")).unwrap();
        assert_eq!(&lead.position[1..], &base.position[1..]);
        assert_eq!(lead.position[0], -0.36);
        assert_eq!(lead.speed_m_s, base.speed_m_s);
        assert_eq!(lead.clip.as_deref() == Some("approach"), i < 48);
        for name in ["actor", "actor_2"] {
            let m = a.motion(actor(&a, name)).unwrap();
            if (48..89).contains(&i) {
                assert_eq!(m.speed_m_s, 0.);
            }
            assert_eq!(m.action == Action::Shuffle, i >= 89);
        }
    }
    let review = duel.review().unwrap();
    assert!(review.warnings.is_empty() && review.all_landmarks_in_frame);
    for name in ["actor", "actor_2"] {
        let g = &review.grounding[name];
        assert_eq!(g.supported_frames, 192);
        assert!(g.locked_samples > 160 && g.max_locked_drift_mm < 0.01);
        assert!(g.max_leg_length_error_mm < 0.002 && g.max_support_error_mm < 0.002);
        assert!(g.max_landmark_penetration_mm < 0.002);
    }
}

#[test]
fn six_blocks_and_two_clean_ducks_come_from_the_same_world_space_rig() {
    let a = movie(DUEL).unwrap();
    let pair = a.duel().unwrap();
    let scale = [1., 1.74 / 1.8];
    let mut blocks = 0;
    let mut ducks = 0;
    for beat in &pair.beats {
        let scene = a.sample_time(beat.at_s).unwrap().scene;
        let joints: Vec<_> = scene.joints().collect();
        let who = usize::from(beat.attacker == pair.actors[1]);
        let hand = usize::from(beat.hand == Hand::Left);
        let fist = Vec3::from(joints[who].sides[hand].wrist_m);
        let guard = Vec3::from(joints[1 - who].sides[1 - hand].wrist_m);
        let reach = fist.distance(joints[who].sides[hand].shoulder_m.into());
        assert!(reach > 0.48 * scale[who]);
        match beat.response {
            Response::Block => {
                blocks += 1;
                assert!((fist.distance(guard) - FIST_RADIUS * (scale[0] + scale[1])).abs() < 1e-5);
            }
            Response::Duck => {
                ducks += 1;
                assert!(fist.y - FIST_RADIUS * scale[who] > joints[1 - who].crown_m[1] + 0.05);
                assert!(fist.distance(guard) > 0.22);
            }
        }
    }
    assert_eq!((blocks, ducks), (6, 2));
    // Inspect the transitions too, including subframes between encoded samples.
    for i in 0..=960 {
        let sample = a.sample_time(i as f64 / 120.).unwrap();
        let joints: Vec<_> = sample.scene.joints().collect();
        for (j, actor) in joints.iter().enumerate() {
            assert!(actor.pose.feet.iter().any(|f| f.planted));
            for side in &actor.sides {
                let [s, e, w] = [side.shoulder_m, side.elbow_m, side.wrist_m].map(Vec3::from);
                let [rs, re, rw] = arm_centers(1.);
                assert!((s.distance(e) - rs.distance(re) * scale[j]).abs() < 1e-5);
                assert!((e.distance(w) - re.distance(rw) * scale[j]).abs() < 1e-5);
                for other in &joints[1 - j].sides {
                    let gap =
                        w.distance(other.wrist_m.into()) - FIST_RADIUS * (scale[0] + scale[1]);
                    assert!(gap >= -0.0001, "glove overlap {gap} at {i}/120 s");
                }
            }
        }
    }
}

#[test]
fn seeking_retiming_and_reopening_preserve_the_paired_performance() {
    let a = movie(DUEL).unwrap();
    let snapshot = |a: &Animation, n| {
        let s = a.sample_frame(n).unwrap().scene;
        json!([s.camera(), s.joints().collect::<Vec<_>>()])
    };
    let b = movie(&serde_json::to_vec(&a).unwrap()).unwrap();
    let c = a.retime("drive", 1.2, 2.8).unwrap();
    for f in [191, 58, 104, 79, 0, 67, 155, 121, 136, 171, 67, 35, 89] {
        assert_eq!(snapshot(&a, f), snapshot(&b, f));
        assert_eq!(snapshot(&a, f), snapshot(&c, f));
    }
    assert!(
        a.sample_frame(191)
            .unwrap()
            .scene
            .joints()
            .all(|j| j.pose.arm_ik.is_some())
    );
}

#[test]
fn invalid_pairs_unreachable_beats_and_forward_shuffles_fail_at_compile_time() {
    for (path, value) in [
        ("/timeline/duel/actors/1", json!("actor")),
        ("/timeline/duel/actors/1", json!("car")),
        ("/timeline/duel/actors/0", json!("missing")),
        ("/timeline/duel/beats/0/attacker", json!("car")),
        ("/timeline/duel/beats/1/at_s", json!(2.44)),
        ("/timeline/duel/beats/2/target", json!("body")),
        ("/timeline/duel/end_s", json!(8.01)),
        ("/timeline/duel/beats", json!([])),
        ("/timeline/clips/1/to/0", json!(1.96)),
    ] {
        let err = changed(|doc| *doc.pointer_mut(path).unwrap() = value).unwrap_err();
        assert_eq!(err.code, "INVALID_DUEL", "{path}: {err}");
    }
    let err =
        changed(|doc| doc["timeline"]["clips"][6]["to"] = json!([0.7, 0., 0.25])).unwrap_err();
    assert_eq!(err.code, "INVALID_ACTION");
}

#[test]
fn a_stationary_pair_does_not_need_dummy_walk_tracks() {
    let take=changed(|doc|{
        doc["objects"]=json!([
            {"kind":"mannequin","id":"actor","feet":[-0.51,0.,0.],"forward":[1.,0.,0.],"height":1.8},
            {"kind":"mannequin","id":"actor_2","feet":[0.51,0.,0.],"forward":[-1.,0.,0.],"height":1.8}
        ]);
        doc["timeline"]["clips"]=json!([]);
        doc["timeline"]["duel"]["end_s"]=json!(7.7);
    }).unwrap();
    for (i, guard) in [(0, false), (67, true), (191, false)] {
        let s = take.sample_frame(i).unwrap().scene;
        for j in s.joints() {
            assert_eq!(j.pose.arm_ik.is_some(), guard);
            assert!(j.pose.feet.iter().all(|f| f.planted && f.ik.is_some()));
        }
    }
}

#[test]
fn split_stance_is_planted_through_the_exchange_and_first_weight_transfer() {
    let a = movie(DUEL).unwrap();
    let mut locked = None;
    for f in 59..=89 {
        let sample = a.sample_frame(f).unwrap();
        let mut feet = Vec::new();
        for joint in sample.scene.joints() {
            let [one, two] = joint.sides;
            let heading = Vec3::from(
                sample
                    .scene
                    .motion(actor(&sample.scene, &joint.id))
                    .unwrap()
                    .forward
                    .unwrap(),
            );
            assert!(joint.pose.feet.iter().all(|f| f.planted));
            let ankles = [one.ankle_m, two.ankle_m].map(Vec3::from);
            assert!((ankles[1] - ankles[0]).dot(heading).abs() > 0.33);
            feet.extend(ankles);
        }
        let last = locked.get_or_insert_with(|| feet.clone());
        for (before, after) in last.iter().zip(feet) {
            assert!(before.distance(after) < 1e-5, "planted ankle moved at {f}");
        }
    }
    for i in [0, 1, 3, 6] {
        let err = changed(|v| {
            v["timeline"]["clips"][i]["stagger_m"] = json!(if i == 3 { 0.3 } else { 0.1 })
        })
        .unwrap_err();
        assert_eq!(err.code, "INVALID_ACTION");
    }
}
