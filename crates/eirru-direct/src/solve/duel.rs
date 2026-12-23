//! Reuse the crossing's approach, traffic and camera. A fixed lateral shift
//! keeps the camera displacement identical while freeing half the shot for B.
use super::layout::Layout;
use crate::{Intent, Sequence};
use serde_json::{Value, json};

pub(super) fn crossing(
    p: &Intent,
    seq: &Sequence,
    poses: &Layout,
    other: &str,
    camera: Value,
    drive: Value,
) -> Value {
    let a = &seq.subject;
    let b = other;
    let start = poses[a].origin;
    let rival = poses[b].origin;
    let end = -p.world.road_width_m - 0.3;
    let t = |seconds: f64| seq.duration_s * seconds / 8.;
    let beat = |frame: u32, attacker: &str, hand: &str, response: &str, target: &str| {
        json!({
            "at_s":t(f64::from(frame)/24.),"attacker":attacker,"hand":hand,"response":response,"target":target
        })
    };
    let gate = json!({"clip":"drive","margin_m":0.45});
    json!({
        "fps":seq.fps,"duration_s":seq.duration_s,"preview_s":t(2.8),"camera":camera,
        "clips":[
            {"id":"approach","target":a,"action":"walk","start_s":0,"end_s":t(2.),"to":[start.x,start.y,0.25],"ramp_s":t(0.22)},
            {"id":"intercept","target":b,"action":"walk","start_s":t(1.03),"end_s":t(1.91),"to":[start.x+1.02,rival.y,rival.z],"ramp_s":t(0.23)},
            drive,
            {"id":"square_up","target":a,"action":"turn","start_s":t(2.),"end_s":t(2.43),"forward":[0.96,0.,-0.28],"stagger_m":0.19},
            {"id":"hold","target":a,"action":"stop","start_s":t(2.43),"end_s":t(3.7)},
            {"id":"guard","target":b,"action":"turn","start_s":t(1.91),"end_s":t(2.36),"forward":[-0.99,0.,0.14],"stagger_m":-0.17},
            {"id":"cross","target":a,"action":"shuffle","start_s":t(3.7),"end_s":seq.duration_s,"to":[start.x,start.y,end],
                "ramp_s":t(0.25),"after_clear":gate},
            {"id":"counterstep","target":b,"action":"shuffle","start_s":t(3.7),"end_s":seq.duration_s,"to":[start.x+1.02,rival.y,end-0.26],
                "ramp_s":t(0.42),"after_clear":gate}
        ],
        "duel":{
            "actors":[a,b],"start_s":t(1.38),"end_s":seq.duration_s,
            "beats":[
                beat(58,b,"left","block","high"),
                beat(67,a,"right","block","high"),
                beat(79,b,"right","duck","high"),
                beat(104,a,"left","block","body"),
                beat(121,b,"left","block","high"),
                beat(136,a,"right","duck","high"),
                beat(155,b,"right","block","body"),
                beat(171,a,"right","block","high")
            ]
        }
    })
}
