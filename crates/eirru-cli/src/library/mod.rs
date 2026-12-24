//! Explicit local publication of reusable assets and screenplays.
mod storage;
mod story;

use crate::{Failure, export, read_scene, reference};
use clap::{Args, Subcommand};
use eirru_core::{Asset, Document, MAX_INPUT_BYTES};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use storage::{Bundle, read};
type Result<T> = std::result::Result<T, Failure>;
pub(crate) const DEFAULT_DIR: &str = "eirru-library";

fn problem(code: &'static str, path: &Path, why: impl Into<String>) -> Failure {
    Failure::input(code, path.display().to_string(), why)
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Kind {
    Asset,
    Story,
}
impl Kind {
    fn dir(self) -> &'static str {
        match self {
            Self::Asset => "assets",
            Self::Story => "stories",
        }
    }
    fn file(self) -> &'static str {
        match self {
            Self::Asset => "asset.json",
            Self::Story => "story.json",
        }
    }
}

#[derive(Args)]
pub struct AssetArgs {
    #[arg(long,global=true,default_value=DEFAULT_DIR)]
    library: PathBuf,
    #[command(subcommand)]
    command: AssetCommand,
}
#[derive(Subcommand)]
enum AssetCommand {
    #[command(flatten)]
    Common(Common),
    /// Insert a frozen library asset into a new 0.3 scene file
    Place(Placement),
    /// Recover a local-space asset from a shot without publishing it
    Extract {
        scene: PathBuf,
        #[arg(long)]
        instance: String,
        #[arg(long)]
        out: PathBuf,
    },
}
#[derive(Args)]
pub struct StoryArgs {
    #[arg(long,global=true,default_value=DEFAULT_DIR)]
    library: PathBuf,
    #[command(subcommand)]
    command: StoryCommand,
}
#[derive(Subcommand)]
enum StoryCommand {
    #[command(flatten)]
    Common(Common),
    /// Start a draft from a UTF-8 script or Markdown file. Does not publish it
    Draft {
        text: PathBuf,
        #[arg(long)]
        id: String,
        #[arg(long)]
        title: String,
        #[arg(long, default_value_t = 1)]
        version: u32,
        #[arg(long)]
        out: PathBuf,
    },
    /// Reproduce a shot from its frozen scene, without running any source code
    Replay {
        #[command(flatten)]
        key: Key,
        #[arg(long)]
        shot: String,
        #[arg(long)]
        out: PathBuf,
        /// Render the whole shot instead of one frame
        #[arg(long)]
        video: bool,
    },
}
#[derive(Args)]
struct Key {
    id: String,
    /// Exact version. By default use the highest saved version
    #[arg(long)]
    version: Option<u32>,
}
#[derive(Subcommand)]
enum Common {
    /// Validate a local document without adding it to the library
    Inspect { file: PathBuf },
    /// Publish an immutable snapshot. Explicit source files are stored as inert text
    Save {
        file: PathBuf,
        #[arg(long)]
        source: Vec<PathBuf>,
    },
    /// Find saved revisions by ID, title or tag
    List {
        #[arg(long, default_value = "")]
        query: String,
    },
    /// Inspect a saved revision and optionally copy its files for editing
    Show {
        #[command(flatten)]
        key: Key,
        /// New checkout directory, not part of the library
        #[arg(long)]
        out: Option<PathBuf>,
    },
}

#[derive(Args)]
struct Placement {
    #[command(flatten)]
    key: Key,
    #[arg(long)]
    scene: PathBuf,
    #[arg(long)]
    instance: String,
    /// Optional display name for this instance in prompts
    #[arg(long)]
    label: Option<String>,
    /// Place a named asset anchor at --at (otherwise the local origin)
    #[arg(long)]
    anchor: Option<String>,
    /// World XYZ position in metres
    #[arg(
        long,
        default_value = "0,0,0",
        value_delimiter = ',',
        allow_hyphen_values = true
    )]
    at: Vec<f32>,
    #[arg(long, default_value_t = 0., allow_hyphen_values = true)]
    yaw_deg: f32,
    #[arg(long, default_value_t = 1.)]
    scale: f32,
    #[arg(long)]
    out: PathBuf,
}

fn description(asset: &Asset) -> Value {
    json!({"parts":asset.part_count(),"bounds":asset.bounds(),"parameters":asset.parameters,
        "anchors":asset.anchors,"front":[0,0,1],"unit":"m","asset_crc32":storage::digest(&serde_json::to_vec(asset).unwrap())})
}

fn prepare(kind: Kind, path: &Path) -> Result<Bundle> {
    match kind {
        Kind::Story => story::prepare(path),
        Kind::Asset => {
            let bytes = read(path)?;
            let asset = Asset::parse(&bytes)?;
            let mut b = Bundle::new(
                kind,
                &asset.id,
                asset.version,
                &asset.label,
                &asset.tags,
                description(&asset),
            );
            b.add(kind.file(), bytes)?;
            Ok(b)
        }
    }
}

fn common(root: &Path, kind: Kind, cmd: &Common) -> Result<Value> {
    match cmd {
        Common::Inspect { file } => Ok(json!(prepare(kind, file)?.manifest)),
        Common::Save { file, source } => {
            let mut bundle = prepare(kind, file)?;
            bundle.add_sources(source)?;
            let dest = bundle.save(root)?;
            Ok(json!({"directory":dest,"manifest":bundle.manifest}))
        }
        Common::List { query } => Ok(json!({"entries":storage::list(root,kind,query)?})),
        Common::Show { key, out } => {
            let b = storage::load(root, kind, key)?;
            let mut record = json!(b.manifest);
            if kind == Kind::Story {
                record["story"] = story::document(&b)?;
            }
            if let Some(dest) = out {
                b.write_to(dest)?;
                record["out"] = json!(dest);
            }
            Ok(record)
        }
    }
}

fn place(root: &Path, p: &Placement) -> Result<Value> {
    if p.at.len() != 3
        || p.at.iter().any(|a| !a.is_finite())
        || !p.scale.is_finite()
        || !p.yaw_deg.is_finite()
    {
        return Err(Failure::input(
            "INVALID_TRANSFORM",
            "--at",
            "use finite x,y,z and finite scale/yaw",
        ));
    }
    let b = storage::load(root, Kind::Asset, &p.key)?;
    let asset = Asset::parse(&b.files[Kind::Asset.file()])?;
    if asset.version != b.manifest.version || asset.id != b.manifest.id {
        return Err(Failure::input(
            "INVALID_RECORD",
            "asset",
            "asset version or ID mismatch",
        ));
    }
    let at: [f32; 3] = p.at.as_slice().try_into().unwrap();
    let at = match &p.anchor {
        Some(anchor) => asset.align(anchor, at, p.yaw_deg, p.scale)?,
        None => at,
    };
    let (_, bytes) = read_scene(&p.scene)?;
    let mut scene: Value = serde_json::from_slice(&bytes).unwrap();
    let mut entry =
        json!({"id":p.instance,"at":at,"yaw_deg":p.yaw_deg,"scale":p.scale,"asset":asset});
    if let Some(label) = &p.label {
        entry["label"] = json!(label);
    }
    scene
        .as_object_mut()
        .unwrap()
        .entry("instances")
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .unwrap()
        .push(entry);
    let bytes = serde_json::to_vec(&scene).unwrap();
    if bytes.len() > MAX_INPUT_BYTES {
        return Err(problem("INPUT_LIMIT", &p.out, "scene exceeds 8 MiB"));
    }
    let doc = Document::parse(&bytes)?;
    let scene = match &doc {
        Document::Still(s) => s.as_ref(),
        Document::Animated(a) => a.base(),
    };
    write_new(&p.out, &bytes)?;
    Ok(json!({"out":p.out,"instances":crate::instance_summary(scene)}))
}

pub(crate) fn write_new(out: &Path, bytes: &[u8]) -> Result<()> {
    reference::protect_history(out)?;
    if out.symlink_metadata().is_ok() {
        return Err(problem("OUTPUT_CONFLICT", out, "choose a new file"));
    }
    if let Some(parent) = out.parent() {
        fs::create_dir_all(parent).map_err(|e| Failure::file("WRITE_ERROR", parent, e))?;
    }
    export::write_file(out, |w| {
        w.write_all(bytes)
            .map_err(|e| Failure::file("WRITE_ERROR", out, e))
    })
}

fn extract(path: &Path, id: &str, out: &Path) -> Result<Value> {
    let (doc, _) = read_scene(path)?;
    let scene = match &doc {
        Document::Still(s) => s.as_ref(),
        Document::Animated(a) => a.base(),
    };
    let asset = &scene
        .instances()
        .iter()
        .find(|v| v.id == id)
        .ok_or_else(|| Failure::input("UNKNOWN_INSTANCE", "instance", id))?
        .asset;
    let bytes = serde_json::to_vec(asset).unwrap();
    if bytes.len() > MAX_INPUT_BYTES {
        return Err(problem("INPUT_LIMIT", out, "asset exceeds 8 MiB"));
    }
    write_new(out, &bytes)?;
    Ok(json!({"out":out,"id":asset.id,"version":asset.version,"details":description(asset)}))
}
fn respond(result: Value) -> (Value, String) {
    let display = serde_json::to_string_pretty(&result).unwrap();
    (result, display)
}
pub fn asset(args: &AssetArgs) -> Result<(Value, String)> {
    let root = &args.library;
    match &args.command {
        AssetCommand::Common(cmd) => common(root, Kind::Asset, cmd),
        AssetCommand::Place(p) => place(root, p),
        AssetCommand::Extract {
            scene,
            instance,
            out,
        } => extract(scene, instance, out),
    }
    .map(respond)
}
pub fn story(args: &StoryArgs) -> Result<(Value, String)> {
    let root = &args.library;
    match &args.command {
        StoryCommand::Common(cmd) => common(root, Kind::Story, cmd),
        StoryCommand::Draft {
            text,
            id,
            title,
            version,
            out,
        } => story::draft(text, id, title, *version, out),
        StoryCommand::Replay {
            key,
            shot,
            out,
            video,
        } => story::replay(storage::load(root, Kind::Story, key)?, shot, out, *video),
    }
    .map(respond)
}

pub fn search(root: &Path, query: &str) -> Result<Vec<Value>> {
    storage::list(&root.join(DEFAULT_DIR), Kind::Asset, query)
}
