//! A single-client MCP server. Transport has no network listener and stdout
//! carries JSON-RPC messages only. All writes go through the CLI project store.
mod catalog;
mod commands;
use base64::{Engine, engine::general_purpose::STANDARD};
use eirru_core::MAX_INPUT_BYTES;
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, BufRead, Read, Write},
    path::Path,
};

const PROTOCOL: &str = "2025-06-18";
#[derive(PartialEq)]
enum Phase {
    New,
    Negotiated,
    Ready,
}

fn error(id: &Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
}

fn respond(output: commands::Output) -> Value {
    let (result, photo, failed) = match output {
        Ok((value, photo)) => (value, photo, false),
        Err(e) => (json!({"error":e}), None, true),
    };
    let mut content = vec![json!({"type":"text","text":result.to_string()})];
    if let Some(image) = photo {
        content.push(json!({"type":"image","mimeType":"image/png","data":STANDARD.encode(image)}));
    }
    json!({"content":content,"structuredContent":result,"isError":failed})
}

fn message(root: &Path, tools: &[Value], phase: &mut Phase, request: Value) -> Option<Value> {
    let id = &request["id"];
    let params = &request["params"];
    if request["jsonrpc"] != "2.0" || !request["method"].is_string() {
        return Some(error(&Value::Null, -32600, "Invalid Request"));
    }
    let method = request["method"].as_str().unwrap();
    if request.get("id").is_none() {
        if method == "notifications/initialized" && *phase == Phase::Negotiated {
            *phase = Phase::Ready;
        }
        return None;
    }
    if !id.is_string() && !id.is_i64() && !id.is_u64() {
        return Some(error(&Value::Null, -32600, "Invalid request id"));
    }
    let result = match method {
        "initialize" if *phase == Phase::New => {
            if !params["protocolVersion"].is_string() {
                return Some(error(id, -32602, "Missing protocolVersion"));
            }
            *phase = Phase::Negotiated;
            json!({"protocolVersion":PROTOCOL,"capabilities":{"tools":{"listChanged":false}},
                "serverInfo":{"name":"eirru","version":crate::VERSION},
                "instructions":"Query capabilities or dry-run layout_solve. Use stable project names and unique request_id values. Query current revision before a patch. Review with preview_render."})
        }
        "ping" => json!({}),
        _ if *phase != Phase::Ready => {
            return Some(error(id, -32002, "Initialize the session first"));
        }
        "tools/list" => json!({"tools":tools}),
        "tools/call" => {
            let Some(name) = params["name"].as_str() else {
                return Some(error(id, -32602, "Missing tool name"));
            };
            let Some(tool) = tools.iter().find(|tool| tool["name"] == name) else {
                return Some(error(id, -32602, "Unknown tool"));
            };
            let empty = json!({});
            let input = params.get("arguments").unwrap_or(&empty);
            if let Err(msg) = catalog::validate(&tool["inputSchema"], input) {
                return Some(error(id, -32602, &msg));
            }
            respond(commands::call(root, name, input))
        }
        _ => return Some(error(id, -32601, "Method not found")),
    };
    Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
}

pub fn serve(root: &Path) -> io::Result<()> {
    fs::create_dir_all(root)?;
    let root = fs::canonicalize(root)?;
    let mut phase = Phase::New;
    let tools = catalog::tools();
    let mut stdin = io::stdin().lock();
    let mut stdout = io::stdout().lock();
    let mut line = Vec::new();
    loop {
        line.clear();
        let n = stdin
            .by_ref()
            .take(MAX_INPUT_BYTES as u64 + 1)
            .read_until(b'\n', &mut line)?;
        if n == 0 {
            break;
        }
        let reply = if n > MAX_INPUT_BYTES {
            if !line.ends_with(b"\n") {
                stdin.skip_until(b'\n')?;
            }
            Some(error(&Value::Null, -32600, "Message exceeds 8 MiB"))
        } else {
            match serde_json::from_slice(&line) {
                Ok(req) => message(&root, &tools, &mut phase, req),
                Err(_) => Some(error(&Value::Null, -32700, "Parse error")),
            }
        };
        if let Some(value) = reply {
            writeln!(stdout, "{value}")?;
            stdout.flush()?;
        }
    }
    Ok(())
}
