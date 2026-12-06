//! The ui tree contract: the app's controlled `value` and `expanded` drive the rows, a press
//! reports the selection and the fold, a disabled row reads as disabled, and the selected row wears
//! the row fill.

use nsh_core::platform::Os;
use nsh_core::prelude::*;
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use typr::ui::tree::{TreeExpandedChange, TreeItemData, TreeValueChange, tree};

fn start<C: Component<Props = ()>>() -> Headless {
    let mut config = EngineConfig {
        viewport: Size::new(px(520.0), px(680.0)),
        ..EngineConfig::new(nsh_testing::windowed_root::<C>())
    };
    config.environment.os = Os::MacOs;
    let mut app = Headless::start(config).unwrap();
    app.first_render().unwrap();
    app
}

#[component]
fn Probe() -> impl IntoElement {
    typr::ui::tokens::install();
    let selected = signal(None::<SharedString>);
    let expanded = signal(vec![SharedString::from("src")]);
    view()
        .flex_1()
        .gap_2()
        .p_4()
        .child(text(move || {
            format!(
                "sel={} open={}",
                selected.get().as_deref().unwrap_or("none"),
                expanded.get().join(",")
            )
        }))
        .child(
            view().child(
                tree()
                    .accessibility_label(Some("Files".into()))
                    .items(vec![
                        TreeItemData::new("src", "src")
                            .icon("folder")
                            .children([TreeItemData::new("src/main.rs", "main.rs")]),
                        TreeItemData::new("locked", "locked.md").disabled(true),
                        TreeItemData::new("readme", "README.md"),
                    ])
                    .expanded(move || expanded.get())
                    .value(move || selected.get())
                    .on_value_change(move |ev: &TreeValueChange| selected.set(ev.value.clone()))
                    .on_expanded_change(move |ev: &TreeExpandedChange| {
                        expanded.set(ev.expanded.clone())
                    }),
            ),
        )
}

#[test]
fn rows_nest_under_their_open_parent_in_order() -> Result<(), String> {
    let mut app = start::<Probe>();
    app.wait_for("role:tree[Files]")?;
    app.wait_for("role:treeitem[main.rs]")?;
    let texts: Vec<String> = app.screen().texts().iter().map(|t| t.to_string()).collect();
    let at = |label: &str| texts.iter().position(|t| t == label).unwrap_or(usize::MAX);
    assert!(at("src") < at("main.rs"), "{texts:?}");
    assert!(at("main.rs") < at("locked.md"), "{texts:?}");
    assert!(at("locked.md") < at("README.md"), "{texts:?}");
    Ok(())
}

#[test]
fn a_press_selects_the_row_and_folds_a_folder() -> Result<(), String> {
    let mut app = start::<Probe>();
    app.wait_for("sel=none open=src")?;
    app.press("role:treeitem[src]")?;
    app.wait_for("sel=src open=")?;
    app.wait_for_gone("main.rs", std::time::Duration::from_secs(2))?;
    app.press("role:treeitem[src]")?;
    app.wait_for("role:treeitem[main.rs]")?;
    app.press("role:treeitem[README.md]")?;
    app.wait_for("sel=readme open=src")?;
    Ok(())
}

#[test]
fn a_disabled_row_reads_as_disabled() -> Result<(), String> {
    let mut app = start::<Probe>();
    app.wait_for("role:treeitem[locked.md]")?;
    assert!(!app.screen().enabled("role:treeitem[locked.md]")?);
    app.wait_for("sel=none open=src")?;
    Ok(())
}

#[test]
fn the_selected_row_wears_the_row_fill() -> Result<(), String> {
    let mut app = start::<Probe>();
    app.wait_for("role:treeitem[README.md]")?;
    app.press("role:treeitem[README.md]")?;
    app.wait_for("sel=readme open=src")?;
    let fill = |app: &Headless, id: &str| {
        app.screen()
            .view_style(&format!("id:tree-row:{id}"))
            .map(|style| style.and_then(|s| s.background_color))
    };
    let chosen = fill(&app, "readme")?;
    assert!(chosen.is_some(), "the selected row has no fill");
    assert_ne!(chosen, fill(&app, "src/main.rs")?);
    Ok(())
}

#[component]
fn BadgeProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    view().child(
        tree()
            .accessibility_label(Some("Deck counts".into()))
            .items(vec![
                TreeItemData::new("due", "Due today").badge("4"),
                TreeItemData::new("notes", "Notes"),
            ]),
    )
}

#[test]
fn a_tree_row_renders_its_optional_badge() -> Result<(), String> {
    let mut app = start::<BadgeProbe>();
    app.wait_for("role:treeitem[Due today]")?;
    app.wait_for("4")?;
    let texts: Vec<String> = app.screen().texts().iter().map(|t| t.to_string()).collect();
    let due_idx = texts
        .iter()
        .position(|t| t == "Due today")
        .ok_or_else(|| format!("missing Due today in {texts:?}"))?;
    let badge_idx = texts
        .iter()
        .position(|t| t == "4")
        .ok_or_else(|| format!("missing 4 in {texts:?}"))?;
    assert!(due_idx < badge_idx, "{texts:?}");
    assert!(app.screen().shows("Notes"));
    Ok(())
}
