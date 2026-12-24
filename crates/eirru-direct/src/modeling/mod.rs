//! Native authoring. All operations take inert JSON values and return new
//! values. The CLI supplies I/O. Nothing in a batch can invoke a process.
mod args;
mod batch;
mod compose;
mod geometry;
mod help;
mod layout;
mod paths;
mod placement;
mod shapes;
mod solids;

use super::{Issue, Result};
use args::*;
pub use batch::{BATCH_SCHEMA, batch};
pub use compose::wrap;
use glam::{DVec2 as V2, DVec3 as V3};
use serde_json::{Value, json};

pub struct Operation {
    pub name: &'static str,
    pub about: &'static str,
    pub required: &'static [&'static str],
    pub optional: &'static [&'static str],
    pub example: &'static str,
    call: fn(Args<'_>) -> Result<Value>,
}

impl Operation {
    pub fn command(&self) -> String {
        self.name.replace('_', "-")
    }

    pub fn parameters(&self) -> impl Iterator<Item = &'static str> {
        self.required.iter().chain(self.optional).copied()
    }

    pub fn describe(&self) -> Value {
        let parameters: serde_json::Map<_, _> = self
            .parameters()
            .map(|key| (key.to_owned(), json!(self.parameter_help(key))))
            .collect();
        json!({"op":self.name, "command":self.command(), "about":self.about,
               "required":self.required, "optional":self.optional, "parameters":parameters,
               "returns":self.returns(), "example":self.example})
    }
}

// A single registry drives dispatch, clap flags, help and capabilities.
// Local part builders share the same appearance and identity options.
macro_rules! op {
    ($name:literal, $fun:path, $desc:literal, [$($req:literal),*], [$($opt:literal),*], $eg:literal) => {
        Operation { name:$name, call:$fun, about:$desc, required:&[$($req),*],
                    optional:&[$($opt),*], example:$eg }
    };
}
macro_rules! part {
    ($name:literal, $fun:path, $desc:literal, $req:tt, [$($opt:literal),*], $eg:literal) => {
        op!($name, $fun, $desc, $req, [$($opt,)* "id","tone","tint","detail"], $eg)
    };
}

pub const OPERATIONS: &[Operation] = &[
    part!(
        "sweep",
        paths::sweep,
        "Sweep a diameter or rectangular cross-section along a 3D path",
        ["profile", "path"],
        ["up", "sides", "closed"],
        "--profile 0.12 --path '[[0,0,0],[2,1,0]]'"
    ),
    part!(
        "loft",
        paths::loft,
        "Join sections [position,width,depth,optional offset1,offset2]",
        ["sections"],
        ["axis", "profile", "sides"],
        "--sections '[[0,2,3],[2,1,2]]'"
    ),
    op!(
        "array_along",
        placement::along,
        "Place by count or spacing along a 3D path",
        ["path"],
        ["spacing", "count", "yaw_offset", "template", "prefix"],
        "--path '[[0,0,0],[4,0,0]]' --count 3"
    ),
    op!(
        "mirror",
        layout::mirror,
        "Reflect local parts across a coordinate plane",
        ["parts"],
        ["axis", "about", "prefix"],
        "--parts @post.json --axis x"
    ),
    op!(
        "place_on",
        layout::place_on,
        "Place an object on a height, terrain or named surface",
        ["obj", "surface"],
        ["part", "gap"],
        "--obj @post.json --surface 1 --gap 0.1"
    ),
    part!(
        "extrude",
        solids::extrude,
        "Thicken a polygon or [width,height] with optional through-openings",
        ["outline", "depth"],
        ["axis", "at", "openings"],
        "--outline 6,3 --depth 0.2 --openings @door.json"
    ),
    op!(
        "opening",
        solids::opening,
        "Make a rect, arch or circle outline for extrude",
        [],
        ["shape", "center", "width", "height", "radius", "sides"],
        "--shape arch --width 2 --height 2.6"
    ),
    part!(
        "revolve",
        solids::revolve,
        "Spin [radius,position] pairs around an axis",
        ["profile"],
        ["axis", "at", "sides", "closed", "smooth"],
        "--profile '[[0.5,0],[0.3,2]]'"
    ),
    op!(
        "curve",
        paths::curve,
        "Sample a smooth path through 2D or 3D points",
        ["points"],
        ["steps", "closed"],
        "--points '[[0,0,0],[2,0,3],[4,1,4]]' --steps 4"
    ),
    op!(
        "offset",
        paths::offset,
        "Offset a path horizontally in metres, retaining its grade",
        ["path", "distance"],
        ["miter_limit"],
        "--path @path.json --distance -0.2"
    ),
    op!(
        "transform",
        layout::transform,
        "Scale and rotate around a shared pivot, then translate",
        ["obj"],
        [
            "translate",
            "rotation_deg",
            "yaw_deg",
            "scale",
            "pivot",
            "prefix"
        ],
        "--obj @post.json --yaw-deg 30 --translate 2,0,0"
    ),
    op!(
        "bounds",
        layout::bounds,
        "Measure axis-aligned min, max, center and size",
        ["obj"],
        [],
        "--obj @post.json"
    ),
    op!(
        "align",
        layout::align,
        "Align centers or match left/right, bottom/top or back/front faces",
        ["obj", "target"],
        ["side", "axes", "gap", "outside"],
        "--obj @post.json --target @wall.json --side right --outside"
    ),
    op!(
        "array_grid",
        placement::grid,
        "Arrange copies or poses in an XZ grid with optional Y layers",
        ["rows", "columns", "spacing"],
        ["template", "layers", "center", "yaw_deg", "prefix"],
        "--rows 3 --columns 4 --spacing 1,2"
    ),
    op!(
        "array_radial",
        placement::radial,
        "Arrange on a ring or arc from +Z towards +X",
        ["count", "radius"],
        [
            "template",
            "center",
            "start_deg",
            "sweep_deg",
            "facing",
            "yaw_offset",
            "prefix"
        ],
        "--count 12 --radius 4.8 --facing in"
    ),
    op!(
        "scatter",
        placement::scatter,
        "Distribute origins in an XZ rectangle with a reproducible minimum distance",
        ["count", "size", "min_distance"],
        ["template", "center", "seed", "yaw_range", "prefix"],
        "--count 12 --size 10,8 --min-distance 1.2 --seed 7"
    ),
    op!(
        "bevel",
        shapes::bevel,
        "Chamfer a plain local box or a 2D outline",
        ["obj", "width"],
        ["segments"],
        "--obj @post.json --width 0.05"
    ),
    part!(
        "round_box",
        shapes::round_box,
        "Build a rounded box with the given outer dimensions",
        ["size", "radius"],
        ["center", "segments", "yaw_deg", "rotation_deg"],
        "--size 2,1,3 --radius 0.1"
    ),
    op!(
        "taper",
        shapes::taper,
        "Scale the far end by a positive ratio or pair of ratios",
        ["obj", "factor"],
        ["axis"],
        "--obj @post.json --factor 0.7"
    ),
    op!(
        "bend",
        shapes::bend,
        "Curve local geometry around the midpoint of its span",
        ["obj", "angle_deg"],
        ["axis", "toward", "segments"],
        "--obj @beam.json --angle -26"
    ),
    part!(
        "sweep_closed",
        paths::sweep_closed,
        "Sweep a continuous closed ring without end caps",
        ["profile", "path"],
        ["up", "sides"],
        "--profile 0.2 --path '[[0,0,0],[2,0,0],[2,0,2],[0,0,2]]'"
    ),
];

pub const HELPERS: &[Operation] = &[
    part!(
        "box",
        compose::box_part,
        "Create a local box or profiled primitive",
        ["size"],
        ["center", "profile", "rotation_deg", "yaw_deg"],
        "--size 0.4,3,0.4 --center 0,1.5,0 --id post"
    ),
    part!(
        "rod",
        compose::rod,
        "Connect two points with a cylinder",
        ["start", "end", "diameter"],
        [],
        "--start 0,0,0 --end 0,3,0 --diameter 0.25"
    ),
    op!(
        "asset",
        compose::asset,
        "Combine local parts into an editable eirru.asset/1",
        ["parts"],
        ["id", "label", "anchors", "parameters", "tags", "version"],
        "--parts @post.json --id post"
    ),
    op!(
        "instance",
        compose::instance,
        "Place an asset by origin or named anchor",
        ["asset"],
        ["id", "at", "scale", "yaw_deg", "anchor", "detail", "label"],
        "--asset @asset.json --at 1,0,3"
    ),
    op!(
        "scene",
        compose::scene,
        "Compose items into a renderable scene, fitting the camera by default",
        ["items"],
        [
            "id", "camera", "output", "seed", "revision", "timeline", "terrain"
        ],
        "--items @posts.json --out scene.json"
    ),
];

pub fn python_names() -> Vec<String> {
    OPERATIONS
        .iter()
        .map(|spec| match spec.name {
            "sweep" | "loft" | "extrude" | "revolve" | "round_box" | "sweep_closed" => {
                format!("Builder.{}", spec.name)
            }
            op => op.to_owned(),
        })
        .collect()
}

pub fn capabilities() -> Value {
    json!({"command":"model", "native":true, "batch_schema":BATCH_SCHEMA,
           "operations":OPERATIONS.iter().map(|s|s.name).collect::<Vec<_>>(),
           "helpers":HELPERS.iter().map(|s|s.name).collect::<Vec<_>>(),
           "formats":["value","asset","scene"],"describe":"eirru --json model list",
           "scene_schemas":[eirru_core::LAYOUT_SCHEMA,eirru_core::SHOT_SCHEMA],
           "guide":"docs/cli-modeling.zh-CN.md",
           "examples":["examples/agent/two-chairs.model.json","examples/agent/sliding-doors.model.json",
                       "examples/agent/arcade.model.json","examples/agent/lounge.model.json",
                       "examples/agent/rotunda.model.json","examples/agent/river-station.model.json"]})
}

pub fn catalog() -> Value {
    json!({"operations":OPERATIONS.iter().map(Operation::describe).collect::<Vec<_>>(),
           "helpers":HELPERS.iter().map(Operation::describe).collect::<Vec<_>>(),
           "batch":{"schema":BATCH_SCHEMA,"steps":[
                {"op":"box","id":"post","size":[0.4,3,0.4],"center":[0,1.5,0]},
                {"op":"taper","id":"shaft","obj":{"$ref":"post"},"factor":0.7},
                {"op":"array_radial","template":{"$ref":"shaft"},"count":8,"radius":3}]}})
}

pub fn operation(name: &str) -> Result<&'static Operation> {
    let key = name
        .strip_prefix("Builder.")
        .unwrap_or(name)
        .replace('-', "_");
    OPERATIONS
        .iter()
        .chain(HELPERS)
        .find(|s| s.name == key)
        .ok_or_else(|| {
            Issue::new(
                "UNKNOWN_OPERATION",
                "op",
                format!("unknown modeling operation {name:?}, see eirru model list"),
            )
        })
}

pub fn run(name: &str, args: &Value) -> Result<Value> {
    let spec = operation(name)?;
    let map = args
        .as_object()
        .ok_or_else(|| invalid("args", "expected a JSON object"))?;
    for k in map.keys() {
        if !spec.parameters().any(|p| p == k) {
            return Err(invalid(k, format!("unknown parameter for {}", spec.name)));
        }
    }
    for key in spec.required {
        if !map.contains_key(*key) {
            return Err(Issue::new(
                "MISSING_FIELD",
                *key,
                format!("{} requires {key}", spec.name),
            ));
        }
    }
    let result = (spec.call)(Args(args))?;
    check_size(&result, "result")?;
    Ok(result)
}
