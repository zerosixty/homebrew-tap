use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

/// Compiles tests/fixtures/<name>.rs once per test run into Cargo's test
/// scratch directory. The stable name keeps old builds from piling up.
fn compile(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let output = dir.join(format!("fixture-{name}"));
    let staged = dir.join(format!("fixture-{name}-{}", std::process::id()));
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/{name}.rs"));
    let status = Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
        .args(["--edition=2024", "-o"])
        .arg(&staged)
        .arg(source)
        .status()
        .unwrap();
    assert!(status.success(), "Rust fixture compilation failed");
    fs::rename(&staged, &output).unwrap();
    output
}

pub fn compiled_fixture() -> &'static Path {
    static BINARY: OnceLock<PathBuf> = OnceLock::new();
    BINARY.get_or_init(|| compile("cli"))
}

pub fn compiled_no_markers_fixture() -> &'static Path {
    static BINARY: OnceLock<PathBuf> = OnceLock::new();
    BINARY.get_or_init(|| compile("no_markers"))
}
