//! Resolve the public examples even when the CLI runs in a fresh project directory.
pub fn example(file: &str) -> String {
    format!(
        "{}/../../examples/language/{file}",
        env!("CARGO_MANIFEST_DIR")
    )
}

pub fn intent(name: &str) -> serde_json::Value {
    let bytes = std::fs::read(example(&format!("{name}.intent.json"))).unwrap();
    serde_json::from_slice(&bytes).unwrap()
}
