//! GPU-independent modeling and constraint solving for structured scene intents.
mod model;
pub mod modeling;
mod patch;
pub use patch::{Change, parse_changes, patch};
mod solve;

pub use model::*;
pub use solve::solve;

use serde::Serialize;
use serde_json::{Value, json};

pub type Result<T> = std::result::Result<T, Issue>;

#[derive(Debug, thiserror::Error, Serialize)]
#[error("{path}: {message}")]
pub struct Issue {
    pub code: &'static str,
    pub path: String,
    pub message: String,
}

impl Issue {
    pub fn new(code: &'static str, path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code,
            path: path.into(),
            message: message.into(),
        }
    }
}

impl From<eirru_core::SceneError> for Issue {
    fn from(e: eirru_core::SceneError) -> Self {
        Self::new(e.code, e.path, e.message)
    }
}

pub fn capabilities() -> Value {
    let mut result = json!({
        "intent_schema":INTENT_SCHEMA,"templates":["doorway","studio","street"],
        "library":{"asset_schema":eirru_core::ASSET_SCHEMA,"story_schema":"eirru.story/1","instances":"embedded","units":"m","instance_motion":["move"],"generator_execution":false},
        "resolved_schemas":[eirru_core::LAYOUT_SCHEMA,eirru_core::SHOT_SCHEMA],
        "assets":Kind::ALL.map(|k|json!({"kind":k,"name":k.label(),"size_m":k.size(),"supports_items":k.supports(),
            "anchors":match k {Kind::Actor=>vec!["ground","front","top","feet","pelvis","eyes"],
                Kind::Chair|Kind::Stool|Kind::Sofa|Kind::Bench=>vec!["ground","front","top","seat"],_=>vec!["ground","front","top"]}})),
        "relations":["left","right","front","behind","on","center","facing"],
        "reference_frames":["world","screen","local"],
        "appearances":eirru_core::Appearance::ALL.map(|level|json!({"key":level,"label":level.label()})),
        "appearance_defaults":{"reference":"director","project":"director","project_edit":"inherit","legacy":"clay","duel":"director"},
        "video_prompt":{"locale":"zh-CN","offline":true,"schema":"eirru.prompt/0.8","files":["prompt.txt","prompt-short.txt","prompt.json"],"variants":["text","short_text"]},
        "duel":{"sequence":"crossing","opponent":"second actor id","action":"shuffle","response":["block","duck"],"target":["high","body"],
            "example":"examples/language/duel.intent.json"},
        "views":["front","left","right","high","overhead","behind"],
        "camera_motion":["fixed","follow","orbit","dolly"],
        "sequences":["crossing","traverse","hold"],
        "slope":{"sequence":"traverse","template":"studio","mode":["straight","crest","return"],"grade":0.18,
            "across_m":"人物右转为正，左转为负，折返模式在横穿后再转 90°",
            "example":"examples/language/footing-turn.intent.json"},
        "walk_model":eirru_core::WALK_MODEL,
        "pose_export":{"file":"poses.jsonl","positions":"world_m","sides":["-X","+X"],
            "contacts":["heel","sole","toe","air"],"foot_ik":"pose.feet[].ik","review":"grounding"},
        "terrain":{"schemas":[eirru_core::ANIMATION_SCHEMA,eirru_core::SHOT_SCHEMA],
            "profile_m":["horizontal_run","world_y"],"width_m":"positive","max_abs_grade":0.6,
            "direction_xz":[1,0],"origin_xz":[0,0],"actions":["walk","turn","idle","stop"]},
        "project_inputs":["intent","changes"],"offline":true,
        "limits":{"entities":MAX_ENTITIES,"note_chars":MAX_PROMPT,"fps":120,"frames":7200},
        "axes":{"units":"m","floor":"XZ","up":"+Y","front":"+Z","offset_m":["x","z"]},
        "change_ops":["add","remove","place","move","face","resize","retime","shot","sequence"],
        "change_example":[{"op":"move","id":"desk","offset_m":[0.2,0.0]}],
        "world_anchors":{"doorway":["center","door"],"studio":["center"],"street":["road","exit","center"]},
        "intent_example":{"schema":INTENT_SCHEMA,"id":"study","world":{"template":"doorway"},"entities":[
            {"id":"desk","kind":"table","place":{"anchor":"door","side":"right","gap_m":0.5}},
            {"id":"light","kind":"lamp","place":{"anchor":"desk","side":"on"}},
            {"id":"visitor","kind":"actor","place":{"anchor":"door","side":"front"},"facing":"light"}]},
        "examples":["examples/language/doorway.intent.json","examples/language/studio.intent.json",
            "examples/language/study.intent.json","examples/language/through.intent.json",
            "examples/language/street.intent.json","examples/language/duel.intent.json",
            "examples/language/footing.intent.json","examples/language/footing-turn.intent.json"]
    });
    let animation = json!({
        "modeling":{
            "python":modeling::python_names(),
            "cli":modeling::capabilities(),
            "closed_sweep":true,
            "layout_examples":["examples/agent/lounge.py","examples/agent/rotunda.py"],
            "layout":{"grid_spacing":["dx","dz"],"grid_layers_spacing":["dx","dy","dz"],
                      "radial_facing":["out","in","tangent","fixed"],
                      "align":["center","left","right","bottom","top","back","front"],
                      "max_placements":4096},
            "surface":"instances[].asset.parts[].surface",
            "max_rings":512,"max_sides":64,"max_points_per_part":8192,
            "mesh":"instances[].asset.parts[].mesh",
            "max_mesh_vertices":eirru_core::TriangleMesh::MAX_VERTICES,
            "max_mesh_triangles":eirru_core::TriangleMesh::MAX_TRIANGLES,
            "opening_shapes":["rect","arch","circle"],
            "solid_example":"examples/agent/moongate.py",
            "guide":"docs/modeling.zh-CN.md","example":"examples/agent/footbridge.py"
        },
        "keyframes":{
            "schema":eirru_core::SHOT_SCHEMA,
            "input":"scene_json",
            "targets":["box","car","instance"],
            "transforms":"timeline.transforms",
            "track_fields":["target","parent","pivot","keys"],
            "key_fields":["time_s","at","rotation_deg","scale","visible","interpolation"],
            "rotation_deg":{"axes":["X","Y","Z"],"apply_order":["Z","X","Y"],"unwrapped":true},
            "interpolation":["linear","smooth","step"],
            "frame_alignment_tolerance_s":eirru_core::FRAME_ALIGNMENT_TOLERANCE_S,
            "camera":{"mode":"keyframes","fields":["time_s","eye","target","up","fov_y_deg","cut","interpolation"]},
            "example":"examples/agent/keyframes.py"
        },
        "detail":{"fields":["instances[].detail","instances[].asset.parts[].detail"],"levels":["core","action","decor"]},
        "shots":{
            "field":"timeline.shots","python":"shot_cue","shot_number_base":1,"frame_base":0,
            "fields":["start_frame","intent","subjects","events","highlight"],
            "event_fields":["frame","text"],"input_clock":"global_frames","output_clock":"shot_local",
            "end_frame":"exclusive","select":"prompt --shot N","export":"animate --split-shots","paths":"manifest.json#/shots","inspection":"timeline.shots",
            "example":"examples/agent/keyframes.py"
        },
        "framing":{
            "command":"validate --all-frames","appearance":"--appearance",
            "field":"review.framing_warnings","sample_field":"framing_warnings","advisory":true,
            "subjects":["timeline.shots[].subjects","camera.subject","sole moving object","sole object"],
            "codes":["PARTIAL_OUT_OF_FRAME","OUT_OF_FRAME"],
            "edge_names":["left","right","top","bottom","near","far"]
        },
        "autorig":{
            "schema":eirru_core::SHOT_SCHEMA, "field":"timeline.rigs",
            "vehicle_kinds":["motorcycle","car"],"rider_bones":15,
            "coordinates":{"right":"+X","up":"+Y","vehicle_front":"-Z"},
            "drive_fields":["time_s","at","yaw_deg","pitch_deg","bank_deg","airborne","motion_s"],
            "controls":["look_deg","tuck","duck","left_hand","right_hand"],
            "python":["autorig","drive_key","rider_key","hand_goal"],
            "inspection":"poses.rigs","example":"examples/agent/autorig.py"
        },
    });
    result
        .as_object_mut()
        .unwrap()
        .extend(animation.as_object().unwrap().clone());
    result
}
