//! The visual language is enforced by the same check CI runs: a literal or a base control that
//! creeps into a screen fails here first.

use std::path::{Path, PathBuf};
use std::process::Command;

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("the workspace root")
}

struct Check {
    ok: bool,
    report: String,
}

fn check(files: &[&Path]) -> Check {
    let script = workspace().join("scripts/check-tokens.sh");
    let mut command = Command::new("bash");
    command.arg(&script).current_dir(workspace());
    for file in files {
        command.arg(file);
    }
    let output = command.output().expect("the check runs");
    Check {
        ok: output.status.success(),
        report: String::from_utf8_lossy(&output.stderr).into_owned()
            + &String::from_utf8_lossy(&output.stdout),
    }
}

fn planted(source: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("a temp dir");
    let file = dir.path().join("screen.rs");
    std::fs::write(&file, source).expect("the screen");
    (dir, file)
}

fn planted_renderer(source: &str) -> (tempfile::TempDir, PathBuf) {
    planted_in("ui", source)
}

fn planted_in(layer: &str, source: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("a temp dir");
    let src = dir.path().join("typr/src").join(layer);
    std::fs::create_dir_all(&src).expect("the layer's dir");
    let file = src.join("widget.rs");
    std::fs::write(&file, source).expect("the widget");
    (dir, file)
}

/// `Screen::shows` compares whole texts, so a selector handed to it is never found and an absence
/// check written that way cannot fail. `count` is the query that reads selectors.
#[test]
fn no_test_hands_shows_a_selector() {
    let tests = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    for entry in std::fs::read_dir(tests).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|extension| extension != "rs") {
            continue;
        }
        let source: String = std::fs::read_to_string(&path)
            .unwrap()
            .split_whitespace()
            .collect();
        for prefix in ["id", "label", "role", "text", "view"] {
            assert!(
                !source.contains(&format!("shows(\"{prefix}:")),
                "{} hands `shows` a {prefix}: selector",
                path.display()
            );
        }
    }
}

#[test]
fn every_screen_draws_with_the_tokens() {
    let result = check(&[]);
    assert!(
        result.ok,
        "a screen writes a literal or a base control:\n{}",
        result.report
    );
}

#[test]
fn a_pixel_literal_is_refused() {
    let (_dir, file) = planted("fn view() {\n    view().h(px(24.0));\n}\n");
    let result = check(&[&file]);
    assert!(!result.ok, "the check let a pixel literal through");
    assert!(result.report.contains("px(24.0)"), "{}", result.report);
}

#[test]
fn a_colour_literal_is_refused() {
    let (_dir, file) = planted("fn view() {\n    view().bg(rgb(0x1e1e1e));\n}\n");
    let result = check(&[&file]);
    assert!(!result.ok, "the check let a colour literal through");
    assert!(result.report.contains("rgb(0x1e1e1e)"), "{}", result.report);
}

#[test]
fn a_base_control_import_is_refused() {
    let (_dir, file) = planted("use nsh_base::button;\nfn view() {}\n");
    let result = check(&[&file]);
    assert!(!result.ok, "the check let a base control through");
    assert!(
        result.report.contains("use nsh_base::button"),
        "{}",
        result.report
    );
}

#[test]
fn the_theme_import_is_allowed() {
    let (_dir, file) = planted("use nsh_base::theme;\nfn view() { let _ = theme(); }\n");
    let result = check(&[&file]);
    assert!(result.ok, "the check refused the theme: {}", result.report);
}

#[test]
fn a_variable_pixel_call_is_refused() {
    let (_dir, file) = planted("fn view(left: f32) {\n    view().left(px(left));\n}\n");
    let result = check(&[&file]);
    assert!(!result.ok, "the check let a variable px() call through");
    assert!(result.report.contains("px(left)"), "{}", result.report);
}

#[test]
fn a_qualified_base_type_is_refused() {
    let (_dir, file) = planted("fn items() -> Vec<nsh_base::TreeItem> { Vec::new() }\n");
    let result = check(&[&file]);
    assert!(!result.ok, "the check let nsh_base::TreeItem through");
    assert!(
        result.report.contains("nsh_base::TreeItem"),
        "{}",
        result.report
    );
}

#[test]
fn a_missing_screen_is_reported_rather_than_skipped() {
    let dir = tempfile::tempdir().expect("a temp dir");
    let file = dir.path().join("gone.rs");
    let result = check(&[&file]);
    assert!(!result.ok, "a missing file passed the check");
    assert!(result.report.contains("missing"), "{}", result.report);
}

#[test]
fn a_component_binding_keys_is_refused() {
    let (_dir, file) = planted_renderer("fn view() {\n    on_key_with(\"escape\", o, f);\n}\n");
    let result = check(&[&file]);
    assert!(!result.ok, "the check let a key binding through");
    assert!(result.report.contains("widget.rs"), "{}", result.report);
    assert!(
        result.report.contains("handles keys or roles"),
        "{}",
        result.report
    );
}

#[test]
fn a_component_setting_a_role_is_refused() {
    let (_dir, file) =
        planted_renderer("fn view() {\n    el.role(|| AccessibilityRole::Switch);\n}\n");
    let result = check(&[&file]);
    assert!(!result.ok, "the check let a role through");
}

#[test]
fn an_import_from_a_layer_above_is_refused() {
    let passed: Vec<_> = [
        ("components", "use crate::pages::library::view_of;"),
        ("components", "use crate::{shell, ui};"),
        ("components", "use crate::{pages as p, ui::tokens};"),
        ("components", "use super::super::pages;"),
        ("components", "use super::super::{pages as p};"),
        (
            "components",
            "use crate::{
    // the page
    pages as p,
    ui,
};",
        ),
        ("components", "pub(crate) use crate::{ui, shell as s};"),
        (
            "components",
            "fn f() {
    crate::pages::library::view_of();
}",
        ),
        ("scope", "use crate::{components as c};"),
        (
            "scope",
            "use crate::
    pages as p;",
        ),
    ]
    .into_iter()
    .filter(|(layer, source)| {
        let (_dir, file) = planted_in(layer, source);
        let result = check(&[&file]);
        result.ok || !result.report.contains("imports from a layer above it")
    })
    .collect();
    assert!(
        passed.is_empty(),
        "the check let these through: {passed:#?}"
    );
}

#[test]
fn a_name_that_only_looks_like_a_layer_above_is_allowed() {
    for (layer, source) in [
        (
            "components",
            "use crate::ui::pages_list;
use crate::scope::key;",
        ),
        (
            "components",
            "//! As [crate::pages::NAMES].
use crate::ui; // not crate::shell::App",
        ),
        (
            "components",
            "fn f() {
    let shell = 1;
    let pages = shell;
}",
        ),
        ("components", "use crate::components::sidebar;"),
        (
            "scope",
            "use crate::{
    // not pages
    keymap,
};
fn f(shell: u8) {}",
        ),
    ] {
        let (_dir, file) = planted_in(layer, source);
        let result = check(&[&file]);
        assert!(result.ok, "the check refused {source}: {}", result.report);
    }
}

#[test]
fn the_review_card_tokens_hold_their_values() {
    assert_eq!(typr::ui::tokens::review_card_min_height().0, 320.0);
    assert_eq!(typr::ui::tokens::review_top_buffer().0, 48.0);
    assert_eq!(
        typr::ui::tokens::review_card_min_height_for(nsh_core::prelude::px(520.0)).0,
        220.0
    );
    assert_eq!(
        typr::ui::tokens::review_card_min_height_for(nsh_core::prelude::px(640.0)).0,
        320.0
    );
    assert_eq!(
        typr::ui::tokens::review_top_buffer_for(nsh_core::prelude::px(520.0)).0,
        16.0
    );
    assert_eq!(
        typr::ui::tokens::review_top_buffer_for(nsh_core::prelude::px(640.0)).0,
        48.0
    );
    assert_eq!(
        typr::ui::tokens::column_list_width_for(nsh_core::prelude::px(720.0)).0,
        220.0
    );
    assert_eq!(
        typr::ui::tokens::column_list_width_for(nsh_core::prelude::px(960.0)).0,
        280.0
    );
    assert!(typr::ui::tokens::column_reading_scrolls_info(
        nsh_core::prelude::px(520.0)
    ));
    assert!(!typr::ui::tokens::column_reading_scrolls_info(
        nsh_core::prelude::px(640.0)
    ));
}

fn collect_rs_files(dir: &Path, files: &mut Vec<PathBuf>) {
    let entries = std::fs::read_dir(dir).expect("read directory");
    for entry in entries {
        let path = entry.expect("dir entry").path();
        if path.is_dir() {
            collect_rs_files(&path, files);
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
            files.push(path);
        }
    }
}

#[test]
fn no_screen_module_uses_variant_primary() {
    let root = workspace();
    let mut files = Vec::new();
    for rel in [
        "crates/typr/src/pages",
        "crates/typr/src/components",
        "crates/typr/src/shell",
    ] {
        collect_rs_files(&root.join(rel), &mut files);
    }
    files.sort();
    assert!(!files.is_empty(), "expected screen files to scan");

    let mut offenders = Vec::new();
    for path in files {
        let source = std::fs::read_to_string(&path).expect("read screen source");
        if source.contains("Variant::Primary") {
            offenders.push(path.display().to_string());
        }
    }
    assert!(
        offenders.is_empty(),
        "screen modules must not use Variant::Primary:\n{}",
        offenders.join("\n")
    );
}

#[test]
fn shell_uses_native_window_controls_instead_of_hardcoded_inset() {
    let shell_source = std::fs::read_to_string(workspace().join("crates/typr/src/shell/mod.rs"))
        .expect("read shell/mod.rs");
    assert!(
        !shell_source.contains("traffic_light_inset"),
        "shell/mod.rs must not hardcode traffic_light_inset"
    );
    assert!(
        shell_source.contains("window_controls::title_bar("),
        "shell/mod.rs must build its title bar with window_controls::title_bar"
    );
}

#[test]
fn search_min_width_keeps_placeholder_readable() {
    assert_eq!(typr::ui::tokens::search_min_width().0, 140.0);
}
