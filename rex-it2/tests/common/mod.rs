use std::path::{Path, PathBuf};
use std::process::Command;

pub fn compiled_fixture() -> &'static Path {
    static BINARY: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    BINARY.get_or_init(|| {
        let output = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .join(format!("rex-it2-fixture-{}", std::process::id()));
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/cli.rs");
        let status = Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
            .args(["--edition=2024", "-o"])
            .arg(&output)
            .arg(source)
            .status()
            .unwrap();
        assert!(status.success(), "Rust fixture compilation failed");
        output
    })
}

pub fn compiled_no_markers_fixture() -> &'static Path {
    static BINARY: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    BINARY.get_or_init(|| {
        let output = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .join(format!("rex-it2-no-markers-{}", std::process::id()));
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/no_markers.rs");
        let status = Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
            .args(["--edition=2024", "-o"])
            .arg(&output)
            .arg(source)
            .status()
            .unwrap();
        assert!(status.success(), "Rust fixture compilation failed");
        output
    })
}
