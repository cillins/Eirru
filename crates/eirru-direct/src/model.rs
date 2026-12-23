use crate::{Issue, Result};
use eirru_core::Camera;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

pub const INTENT_SCHEMA: &str = "director.intent/0.3";
pub const MAX_ENTITIES: usize = 64;
pub const MAX_PROMPT: usize = 4096;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Actor,
    Chair,
    Stool,
    Table,
    Bench,
    Box,
    Lamp,
    Plant,
    Sofa,
    Cabinet,
    Bed,
    Car,
}

impl Kind {
    pub const ALL: [Self; 12] = [
        Self::Actor,
        Self::Chair,
        Self::Stool,
        Self::Table,
        Self::Bench,
        Self::Box,
        Self::Lamp,
        Self::Plant,
        Self::Sofa,
        Self::Cabinet,
        Self::Bed,
        Self::Car,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Actor => "actor",
            Self::Chair => "chair",
            Self::Stool => "stool",
            Self::Table => "table",
            Self::Bench => "bench",
            Self::Box => "box",
            Self::Lamp => "lamp",
            Self::Plant => "plant",
            Self::Sofa => "sofa",
            Self::Cabinet => "cabinet",
            Self::Bed => "bed",
            Self::Car => "car",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Actor => "人物",
            Self::Chair => "椅子",
            Self::Stool => "凳子",
            Self::Table => "桌子",
            Self::Bench => "长椅",
            Self::Box => "箱子",
            Self::Lamp => "灯",
            Self::Plant => "盆栽",
            Self::Sofa => "沙发",
            Self::Cabinet => "柜子",
            Self::Bed => "床",
            Self::Car => "汽车",
        }
    }
    /// Nominal width, height and depth in metres, including the visible trim.
    pub fn size(self) -> [f32; 3] {
        match self {
            Self::Actor => [0.66, 1.80, 0.40],
            Self::Chair => [0.51, 0.93, 0.54],
            Self::Stool => [0.41, 0.46, 0.41],
            Self::Table => [1.38, 0.76, 0.76],
            Self::Bench => [1.65, 0.86, 0.55],
            Self::Box => [0.50, 0.50, 0.50],
            Self::Lamp => [0.44, 1.62, 0.44],
            Self::Plant => [0.62, 1.02, 0.62],
            Self::Sofa => [1.94, 0.89, 0.89],
            Self::Cabinet => [1.16, 1.44, 0.47],
            Self::Bed => [1.65, 0.98, 2.12],
            Self::Car => [1.84, 1.47, 4.40],
        }
    }
    pub fn supports(self) -> bool {
        matches!(self, Self::Table | Self::Stool | Self::Box | Self::Cabinet)
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Template {
    #[default]
    Doorway,
    Studio,
    Street,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct World {
    pub template: Template,
    pub door_width_m: f32,
    pub door_height_m: f32,
    pub road_width_m: f32,
    pub bar: bool,
}

impl Default for World {
    fn default() -> Self {
        Self {
            template: Template::Doorway,
            door_width_m: 1.6,
            door_height_m: 2.25,
            road_width_m: 6.,
            bar: false,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    #[default]
    Center,
    Left,
    Right,
    Front,
    Behind,
    On,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Space {
    #[default]
    World,
    Screen,
    Local,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Placement {
    pub anchor: String,
    pub side: Side,
    pub space: Space,
    pub gap_m: Option<f32>,
    pub offset_m: [f32; 2],
}
impl Default for Placement {
    fn default() -> Self {
        Self::at("center", Side::Center)
    }
}
impl Placement {
    pub fn at(anchor: &str, side: Side) -> Self {
        Self {
            anchor: anchor.to_owned(),
            side,
            space: Space::World,
            gap_m: None,
            offset_m: [0., 0.],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Entity {
    pub id: String,
    pub kind: Kind,
    #[serde(default)]
    pub place: Placement,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size_m: Option<[f32; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facing: Option<String>,
}

impl Entity {
    pub fn size(&self) -> [f32; 3] {
        self.size_m.unwrap_or_else(|| {
            if self.place.side == Side::On {
                match self.kind {
                    Kind::Lamp => [0.27, 0.45, 0.27],
                    Kind::Plant => [0.32, 0.47, 0.32],
                    Kind::Box => [0.28, 0.24, 0.28],
                    _ => self.kind.size(),
                }
            } else {
                self.kind.size()
            }
        })
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum View {
    #[default]
    Front,
    Left,
    Right,
    High,
    Overhead,
    Behind,
}
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Movement {
    #[default]
    Fixed,
    Follow,
    Orbit,
    Dolly,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Shot {
    pub view: View,
    pub movement: Movement,
    pub fov_y_deg: Option<f32>,
    pub height_m: Option<f32>,
    pub distance_m: Option<f32>,
    pub orbit_deg: Option<f32>,
    pub dolly_m: Option<f32>,
    /// Persist the initially fitted lens and position across unrelated edits.
    pub camera: Option<Camera>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Story {
    Crossing,
    Traverse,
    Hold,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TravelAxis {
    #[default]
    Horizontal,
    Forward,
    Backward,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SlopeMode {
    #[default]
    Straight,
    Crest,
    Return,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Slope {
    /// Signed rise per horizontal metre in the initial travel direction.
    pub grade: f32,
    #[serde(default)]
    pub mode: SlopeMode,
    /// Signed distance after a quarter turn. Positive is the actor's right.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub across_m: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sequence {
    pub story: Story,
    pub subject: String,
    /// Second performer for a paired crossing. Ordinary takes stay identical.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opponent: Option<String>,
    #[serde(default = "duration")]
    pub duration_s: f64,
    #[serde(default = "fps")]
    pub fps: u32,
    #[serde(default)]
    pub right_to_left: bool,
    #[serde(default = "travel")]
    pub distance_m: f32,
    #[serde(default)]
    pub axis: TravelAxis,
    #[serde(default)]
    pub stop_s: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub car_speed_m_s: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slope: Option<Slope>,
}
fn duration() -> f64 {
    8.
}
fn fps() -> u32 {
    24
}
fn travel() -> f32 {
    4.
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Intent {
    pub schema: String,
    pub id: String,
    #[serde(default = "first")]
    pub revision: u64,
    #[serde(default = "seed")]
    pub seed: u64,
    #[serde(default)]
    pub world: World,
    pub entities: Vec<Entity>,
    #[serde(default)]
    pub shot: Shot,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sequence: Option<Sequence>,
    #[serde(default = "resolution")]
    pub resolution: [u32; 2],
    #[serde(default)]
    pub focus: Option<String>,
    #[serde(default)]
    pub counters: BTreeMap<String, u32>,
}
fn first() -> u64 {
    1
}
fn seed() -> u64 {
    42
}
fn resolution() -> [u32; 2] {
    [1280, 720]
}

impl Intent {
    pub fn default_appearance(&self) -> eirru_core::Appearance {
        eirru_core::Appearance::PRIMARY
    }

    pub fn empty(id: &str, seed: u64) -> Self {
        Self {
            schema: INTENT_SCHEMA.to_owned(),
            id: id.into(),
            revision: 1,
            seed,
            world: World::default(),
            entities: vec![],
            shot: Shot::default(),
            sequence: None,
            resolution: resolution(),
            focus: None,
            counters: BTreeMap::new(),
        }
    }
    pub fn entity(&self, id: &str) -> Option<&Entity> {
        self.entities.iter().find(|e| e.id == id)
    }
    pub fn entity_mut(&mut self, id: &str) -> Result<&mut Entity> {
        self.entities
            .iter_mut()
            .find(|e| e.id == id)
            .ok_or_else(|| Issue::new("UNKNOWN_TARGET", "entities", format!("找不到对象 {id}")))
    }
    pub fn add(&mut self, kind: Kind, place: Placement) -> Result<String> {
        if self.entities.len() >= MAX_ENTITIES {
            return Err(Issue::new(
                "ENTITY_LIMIT",
                "entities",
                "单个镜头最多支持 64 个语义对象",
            ));
        }
        let key = kind.id();
        let counter = self.counters.entry(key.into()).or_default();
        let id = loop {
            *counter = counter
                .checked_add(1)
                .ok_or_else(|| Issue::new("ENTITY_LIMIT", "counters", "对象编号已用尽"))?;
            let id = if *counter == 1 {
                key.into()
            } else {
                format!("{key}_{counter}")
            };
            if self.entities.iter().all(|e| e.id != id) {
                break id;
            }
        };
        self.entities.push(Entity {
            id: id.clone(),
            kind,
            place,
            size_m: None,
            facing: None,
        });
        Ok(id)
    }
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        if bytes.len() > eirru_core::MAX_INPUT_BYTES {
            return Err(Issue::new("INPUT_LIMIT", "intent", "意图文件超过 8 MiB"));
        }
        let mut d = serde_json::Deserializer::from_slice(bytes);
        let result = serde_path_to_error::deserialize(&mut d)
            .map_err(|e| Issue::new("INVALID_INTENT", e.path().to_string(), e.to_string()))?;
        d.end()
            .map_err(|e| Issue::new("INVALID_INTENT", "intent", e.to_string()))?;
        Ok(result)
    }
}

#[derive(Debug, Serialize)]
pub struct Draft {
    pub intent: Intent,
    pub assumptions: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Solved {
    pub scene: Value,
    pub layout: Value,
    pub validation: Value,
}
