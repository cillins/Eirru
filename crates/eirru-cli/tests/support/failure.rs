/// Device suites check failures using the same JSON contract as successful renders.
pub fn failure(root: &std::path::Path, args: &[&str]) -> serde_json::Value {
    let p = std::process::Command::new(env!("CARGO_BIN_EXE_eirru"))
        .arg("--json")
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    assert_eq!(p.status.code(), Some(2), "{args:?}: {p:?}");
    let reply: serde_json::Value = serde_json::from_slice(&p.stdout).unwrap();
    assert_eq!(reply["ok"], false);
    reply["error"].clone()
}
