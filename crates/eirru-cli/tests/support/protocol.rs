//! Real stdio client used for CPU protocol checks and GPU acceptance.
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Child, ChildStdout, Command, Stdio},
};

pub struct Client {
    child: Child,
    lines: BufReader<ChildStdout>,
    id: u32,
}
impl Client {
    pub fn start(root: &Path, gpu: bool) -> Self {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_director"));
        if !gpu {
            cmd.env("WGPU_BACKEND", "webgpu");
        }
        let mut child = cmd
            .args(["mcp", "--root"])
            .arg(root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let lines = BufReader::new(child.stdout.take().unwrap());
        let mut c = Self {
            child,
            lines,
            id: 0,
        };
        let init=c.request("initialize",json!({"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"eirru-test","version":"1.0"}}));
        assert_eq!(init["result"]["protocolVersion"], "2025-06-18");
        c.send(&json!({"jsonrpc":"2.0","method":"notifications/initialized"}).to_string());
        assert_eq!(c.request("ping", json!({}))["result"], json!({}));
        c
    }
    pub fn send(&mut self, line: &str) {
        writeln!(self.child.stdin.as_mut().unwrap(), "{line}").unwrap();
    }
    pub fn recv(&mut self) -> Value {
        let mut line = String::new();
        assert!(
            self.lines.read_line(&mut line).unwrap() > 0,
            "server closed its output early"
        );
        let message: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(message["jsonrpc"], "2.0");
        message
    }
    pub fn request(&mut self, method: &str, params: Value) -> Value {
        self.id += 1;
        self.send(
            &json!({"jsonrpc":"2.0","method":method,"id":self.id,"params":params}).to_string(),
        );
        let msg = self.recv();
        assert_eq!(msg["id"], self.id);
        msg
    }
    pub fn invoke(&mut self, name: &str, args: Value) -> Value {
        let msg = self.request("tools/call", json!({"name":name,"arguments":args}));
        assert!(msg.get("error").is_none(), "{name}: {msg}");
        let result = &msg["result"];
        let data: Value =
            serde_json::from_str(result["content"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(result["structuredContent"], data);
        result.clone()
    }
    pub fn call(&mut self, name: &str, args: Value) -> Value {
        let result = self.invoke(name, args);
        assert_eq!(
            result["isError"], false,
            "{name}: {}",
            result["structuredContent"]
        );
        result["structuredContent"].clone()
    }
    pub fn finish(mut self) {
        drop(self.child.stdin.take());
        let mut trailing = String::new();
        assert_eq!(
            self.lines.read_line(&mut trailing).unwrap(),
            0,
            "extra output {trailing}"
        );
        assert!(self.child.wait().unwrap().success());
    }
}
