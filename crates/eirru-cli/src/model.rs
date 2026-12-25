//! Thin file/pipe adapter around the same registry used for JSON batches.
use crate::{Failure, library};
use clap::{Arg, ArgMatches, Args, Command, FromArgMatches};
use eirru_core::MAX_INPUT_BYTES;
use eirru_direct::modeling::{self, HELPERS, OPERATIONS, Operation};
use serde_json::{Value, json};
use std::{
    fs::File,
    io::{self, Read},
    path::Path,
};

type Result<T> = std::result::Result<T, Failure>;

pub struct Options {
    name: String,
    flags: ArgMatches,
}

impl FromArgMatches for Options {
    fn from_arg_matches(args: &ArgMatches) -> clap::error::Result<Self> {
        let (name, flags) = args.subcommand().ok_or_else(|| {
            clap::Error::raw(
                clap::error::ErrorKind::MissingSubcommand,
                "choose a modeling operation or batch",
            )
        })?;
        Ok(Self {
            name: name.to_owned(),
            flags: flags.clone(),
        })
    }
    fn update_from_arg_matches(&mut self, args: &ArgMatches) -> clap::error::Result<()> {
        *self = Self::from_arg_matches(args)?;
        Ok(())
    }
}

fn common(cmd: Command) -> Command {
    cmd.arg(
        Arg::new("args")
            .long("args")
            .value_name("JSON|@FILE|-")
            .help("Read JSON from an argument, a file or stdin"),
    )
    .arg(
        Arg::new("as")
            .long("as")
            .value_parser(["value", "asset", "scene"])
            .default_value("value")
            .help("Return raw geometry, an editable asset, or a renderable scene"),
    )
    .arg(
        Arg::new("out")
            .long("out")
            .short('o')
            .value_name("FILE")
            .value_parser(clap::value_parser!(std::path::PathBuf))
            .help("Write JSON atomically to a new file instead of stdout"),
    )
}

fn single(spec: &Operation) -> Command {
    let name = spec.command();
    let mut cmd = common(Command::new(name.clone()).about(spec.about));
    if name != spec.name {
        cmd = cmd.visible_alias(spec.name);
    }
    for k in spec.parameters() {
        let flag = k.replace('_', "-");
        let mut arg = Arg::new(k).long(flag.clone());
        if flag != k {
            arg = arg.alias(k);
        }
        if let Some(short) = k.strip_suffix("_deg") {
            arg = arg.visible_alias(short);
        }
        let desc = spec.parameter_help(k);
        let desc = if spec.required.contains(&k) {
            format!("{desc} (required via flag or --args)")
        } else {
            desc.to_owned()
        };
        if matches!(k, "closed" | "outside" | "smooth") {
            arg = arg
                .num_args(0..=1)
                .default_missing_value("true")
                .value_name("BOOL");
        } else {
            arg = arg
                .allow_hyphen_values(true)
                .value_name(k.to_ascii_uppercase());
        }
        cmd = cmd.arg(arg.help(desc));
    }
    cmd.after_help(format!(
        "Example: eirru model {name} {}\n\
         Use metres, degrees, comma-separated vectors or JSON. @FILE reads JSON. - reads stdin.",
        spec.example
    ))
}

fn batch_command() -> Command {
    let cmd = Command::new("batch")
        .about(r#"Run an ordered JSON step list; use {"$ref":"id"} to reuse earlier results"#)
        .arg(
            Arg::new("source")
                .value_name("FILE")
                .conflicts_with("args")
                .help("JSON batch (defaults to stdin)"),
        )
        .arg(
            Arg::new("file")
                .long("file")
                .visible_alias("input")
                .value_name("FILE")
                .conflicts_with_all(["source", "args"])
                .help("Read a JSON batch from a file"),
        );
    common(cmd).after_help(
        r#"Examples:
  eirru model batch examples/agent/rotunda.model.json --out scene.json
  eirru model batch --args '[{"op":"box","id":"post","size":[1,2,1]},{"op":"bounds","obj":{"$ref":"post"}}]'

Provide a step array or {"schema":"eirru.model/1","steps":[...]}.
Steps can refer to earlier IDs. Only the last result or explicit output is written."#,
    )
}

impl Args for Options {
    fn augment_args(cmd: Command) -> Command {
        let list = Command::new("list")
            .about("List operation names, parameters, returns and examples")
            .arg(
                Arg::new("operation")
                    .value_name("OP")
                    .help("Only describe one operation"),
            );
        let mut cmd = cmd
            .subcommand_required(true)
            .arg_required_else_help(true)
            .subcommand(list)
            .subcommand(batch_command());
        for spec in OPERATIONS.iter().chain(HELPERS) {
            cmd = cmd.subcommand(single(spec));
        }
        cmd.after_help(
            "Examples:
  eirru model round-box --size 2,1,3 --radius 0.1 --as scene -o demo.json
  eirru model box --size 4,0.3,0.2 | eirru model bend --obj - --angle 30
  eirru model batch plan.json --as scene -o scene.json
Run eirru --json model list for the complete catalog. No Python or GPU required.",
        )
    }
    fn augment_args_for_update(cmd: Command) -> Command {
        Self::augment_args(cmd)
    }
}

#[derive(Default)]
struct Input {
    stdin: bool,
    bytes: usize,
}

impl Input {
    fn parse(&mut self, key: &str, data: &[u8]) -> Result<Value> {
        self.bytes += data.len();
        if self.bytes > MAX_INPUT_BYTES {
            return Err(Failure::input(
                "INPUT_LIMIT",
                key,
                "model input exceeds 8 MiB",
            ));
        }
        serde_json::from_slice(data).map_err(|e| Failure::input("INVALID_JSON", key, e.to_string()))
    }

    fn file(&mut self, key: &str, path: &str) -> Result<Value> {
        let mut data = Vec::new();
        let limit = (MAX_INPUT_BYTES + 1 - self.bytes) as u64;
        let err = |e| Failure::file("READ_ERROR", Path::new(path), e);
        if path == "-" {
            if self.stdin {
                return Err(Failure::input(
                    "INVALID_ARGUMENTS",
                    key,
                    "use stdin for only one parameter",
                ));
            }
            self.stdin = true;
            io::stdin()
                .lock()
                .take(limit)
                .read_to_end(&mut data)
                .map_err(err)?;
        } else {
            File::open(path)
                .and_then(|f| f.take(limit).read_to_end(&mut data))
                .map_err(err)?;
        }
        self.parse(key, &data)
    }

    fn value(&mut self, key: &str, s: &str) -> Result<Value> {
        if let Some(path) = s.strip_prefix('@') {
            return self.file(key, path);
        }
        if s == "-" {
            return self.file(key, s);
        }
        if matches!(
            key,
            "id" | "prefix"
                | "label"
                | "anchor"
                | "detail"
                | "part"
                | "shape"
                | "axis"
                | "axes"
                | "side"
                | "facing"
                | "toward"
        ) || key == "profile" && s.starts_with(|c: char| c.is_ascii_alphabetic())
        {
            return Ok(json!(s));
        }
        if key != "args" && !s.trim_start().starts_with(['[', '{', '"']) {
            // Allow -.5 and -1,0,2 as well as strict JSON arrays and numbers.
            if s.contains(',') {
                let values = s
                    .split(',')
                    .map(|v| {
                        number(v.trim()).ok_or_else(|| {
                            Failure::input(
                                "INVALID_FIELD",
                                key,
                                "expected comma-separated numbers or JSON",
                            )
                        })
                    })
                    .collect::<Result<Vec<_>>>()?;
                return Ok(Value::Array(values));
            }
            if let Some(n) = number(s) {
                return Ok(n);
            }
        }
        self.parse(key, s.as_bytes())
    }
}

fn number(s: &str) -> Option<Value> {
    if let Ok(n) = s.parse::<i64>() {
        return Some(json!(n));
    }
    if let Ok(n) = s.parse::<u64>() {
        return Some(json!(n));
    }
    s.parse::<f64>()
        .ok()
        .filter(|n| n.is_finite())
        .map(Value::from)
}

pub(super) fn batch_file(path: &Path) -> Result<Value> {
    let path = path.to_str().ok_or_else(|| {
        Failure::input("INVALID_ARGUMENTS", "batch", "expected a UTF-8 file path")
    })?;
    modeling::batch(&Input::default().file("batch", path)?).map_err(Into::into)
}

pub fn run(opts: &Options) -> Result<(Value, String)> {
    let cmd = &opts.name;
    let matches = &opts.flags;
    if cmd == "list" {
        let catalog = match matches.get_one::<String>("operation") {
            Some(name) => modeling::operation(name)?.describe(),
            None => modeling::catalog(),
        };
        let text = serde_json::to_string_pretty(&catalog).expect("JSON value");
        return Ok((catalog, text));
    }
    let arg = |key: &str| matches.get_one::<String>(key).map(String::as_str);
    let mut input = Input::default();
    let mut steps = 1;
    let mut op = cmd.as_str();
    let value = if cmd == "batch" {
        let batch = match arg("args") {
            Some(s) => input.value("args", s)?,
            None => input.file(
                "batch",
                arg("source").or_else(|| arg("file")).unwrap_or("-"),
            )?,
        };
        let result = modeling::batch(&batch)?;
        steps = batch
            .as_array()
            .or_else(|| batch["steps"].as_array())
            .expect("validated batch")
            .len();
        result
    } else {
        let spec = modeling::operation(cmd)?;
        op = spec.name;
        let mut args = match arg("args") {
            Some(s) => input.value("args", s)?,
            None => json!({}),
        };
        let fields = args
            .as_object_mut()
            .ok_or_else(|| Failure::input("INVALID_FIELD", "args", "expected a JSON object"))?;
        for k in spec.parameters() {
            if let Some(s) = arg(k) {
                if fields.contains_key(k) {
                    return Err(Failure::input(
                        "INVALID_ARGUMENTS",
                        k,
                        "parameter supplied both in --args and by flag",
                    ));
                }
                fields.insert(k.to_owned(), input.value(k, s)?);
            }
        }
        modeling::run(spec.name, &args)?
    };
    let format = arg("as").unwrap_or("value");
    let value = modeling::wrap(value, format)?;
    let bytes = serde_json::to_vec(&value).expect("JSON value");
    let mut receipt = json!({"operation":op,"steps":steps,"format":format,"bytes":bytes.len()});
    if let Some(schema) = value.get("schema") {
        receipt["schema"] = schema.clone();
    }
    let text = if let Some(path) = matches.get_one::<std::path::PathBuf>("out") {
        library::write_new(path, &bytes)?;
        receipt["path"] = json!(path.display().to_string());
        format!(
            "{op} · {steps} step(s) · {} bytes → {}",
            bytes.len(),
            path.display()
        )
    } else {
        receipt["value"] = value;
        String::from_utf8(bytes).expect("JSON is UTF-8")
    };
    Ok((receipt, text))
}
