//! The behaviour crate must build without Native Shell; the same check CI runs, so a stray
//! dependency fails here first.

use std::path::Path;
use std::process::Command;

#[test]
fn builds_without_the_toolkit() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.toml");
    let output = Command::new(env!("CARGO"))
        .args([
            "tree",
            "--offline",
            "-p",
            "typr-ui-core",
            "-e",
            "normal",
            "--manifest-path",
        ])
        .arg(&manifest)
        .output()
        .expect("cargo tree runs");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let graph = String::from_utf8_lossy(&output.stdout);
    let leaked: Vec<&str> = graph.lines().filter(|line| line.contains("nsh-")).collect();
    assert!(
        leaked.is_empty(),
        "typr-ui-core depends on Native Shell: {leaked:?}"
    );
}
