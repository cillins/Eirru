//! A small, purely numeric track for the optional overlay in compare.html.
//! The clean video and its bytes in portable mode are never modified.
use crate::Failure;
use eirru_core::{Action, Animation, Contact, Foot, Motion, Scene};

fn phase(scene: &Scene, m: &Motion) -> i32 {
    match m.action {
        Action::Turn => 2,
        Action::Shuffle => 6,
        Action::Walk => {
            let Some(t) = scene.terrain() else { return 1 };
            let normal = t.normal(m.position.into());
            let travel = -normal.dot(m.forward.unwrap().into());
            if travel > 0.0001 {
                3
            } else if travel < -0.0001 {
                4
            } else if normal.x.hypot(normal.z) > 0.0001 {
                5
            } else {
                1
            }
        }
        _ => 0,
    }
}

fn mark(scene: &Scene, foot: Foot) -> [i32; 3] {
    let state = match foot.contact() {
        Contact::Air => return [0, -1, -1],
        Contact::Heel => 1,
        Contact::Sole => 2,
        Contact::Toe => 3,
    };
    // Save tenths of a source pixel. Off-camera support still gets a label.
    let xy = foot
        .ik
        .and_then(|ik| ik.anchor_m)
        .and_then(|p| scene.project(p));
    match xy {
        Some([x, y])
            if x >= 0.
                && y >= 0.
                && x < scene.output().width as f32
                && y < scene.output().height as f32 =>
        {
            [state, (10. * x).round() as i32, (10. * y).round() as i32]
        }
        _ => [state, -1, -1],
    }
}

type Track = Vec<[i32; 7]>;

pub(super) fn tracks(a: &Animation) -> Result<(Track, Track), Failure> {
    let target = |id: &str| {
        a.base()
            .objects()
            .iter()
            .position(|o| o.id() == id)
            .expect("compiled motion has a target")
    };
    let (first, second) = if let Some(d) = a.duel() {
        (target(&d.actors[0]), Some(target(&d.actors[1])))
    } else if let Some(clip) = a
        .clips()
        .iter()
        .find(|c| matches!(c.action, Action::Walk | Action::Shuffle | Action::Turn))
    {
        (target(&clip.target), None)
    } else {
        return Ok(Default::default());
    };
    let mut a_feet = Vec::with_capacity(a.frame_count() as usize);
    let mut b_feet = Vec::new();
    for frame in 0..a.frame_count() {
        let s = a.sample_frame(frame)?;
        let row = |index| {
            let m = s.scene.motion(index).expect("tracked actor");
            let feet = m.render_pose().expect("animated actor").feet;
            let [[r, rx, ry], [l, lx, ly]] = feet.map(|f| mark(&s.scene, f));
            [phase(&s.scene, m), r, rx, ry, l, lx, ly]
        };
        a_feet.push(row(first));
        if let Some(i) = second {
            b_feet.push(row(i));
        }
    }
    Ok((a_feet, b_feet))
}
