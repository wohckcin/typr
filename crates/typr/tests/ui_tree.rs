//! The ui tree contract: the app's controlled `value` and `expanded` drive the rows, a press
//! reports the selection and the fold, a disabled row reads as disabled, and the selected row wears
//! the row fill.

use nsh_core::platform::Os;
use nsh_core::prelude::*;
use nsh_engine::EngineConfig;
use nsh_icon_lucide::Lucide;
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
fn TrailingProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    view().flex_1().p_4().child(
        tree()
            .items(vec![
                TreeItemData::new("a", "alpha"),
                TreeItemData::new("b", "beta"),
            ])
            .trailing(|ev: &TreeValueChange| {
                let id = ev.value.clone().unwrap_or_default();
                view().children((id == "b").then(|| text(format!("act:{id}"))))
            }),
    )
}

#[test]
fn a_trailing_renderer_draws_after_the_row() -> Result<(), String> {
    let mut app = start::<TrailingProbe>();
    app.wait_for("text:act:b")?;
    assert!(!app.screen().shows("act:a"));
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

    let row = app
        .screen()
        .layout("id:tree-row:due")?
        .ok_or("missing layout for tree-row:due")?;
    let label = app
        .screen()
        .layout("text:Due today")?
        .ok_or("missing layout for Due today")?;
    let badge = app
        .screen()
        .layout("text:4")?
        .ok_or("missing layout for badge 4")?;
    assert!(!badge.hidden, "badge should be visible");
    assert!(!badge.clipped, "badge should not be clipped");
    assert!(badge.bounds.size.width.0 > 0.0, "badge has zero width");
    assert!(
        badge.bounds.origin.x.0 >= label.bounds.origin.x.0 + label.bounds.size.width.0,
        "badge {:?} should sit to the right of label {:?}",
        badge.bounds,
        label.bounds
    );
    let row_right = row.bounds.origin.x.0 + row.bounds.size.width.0;
    let badge_right = badge.bounds.origin.x.0 + badge.bounds.size.width.0;
    assert!(
        row_right - badge_right < 32.0,
        "badge should sit near trailing edge of row: row_right={row_right} badge_right={badge_right}"
    );
    Ok(())
}

#[component]
fn NarrowBadgeProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    view().w(px(160.0)).child(
        tree()
            .accessibility_label(Some("Narrow decks".into()))
            .items(vec![
                TreeItemData::new(
                    "long",
                    "A very long deck name that truncates before the badge",
                )
                .icon(Lucide::Inbox)
                .badge("99")
                .children([TreeItemData::new("child", "Child")]),
            ]),
    )
}

#[test]
fn a_narrow_tree_row_truncates_label_without_clipping_its_badge() -> Result<(), String> {
    let mut app = start::<NarrowBadgeProbe>();
    app.wait_for("99")?;
    let row = app
        .screen()
        .layout("id:tree-row:long")?
        .ok_or("missing layout for tree-row:long")?;
    let label = app
        .screen()
        .layout("text:A very long deck name that truncates before the badge")?
        .ok_or("missing layout for long label")?;
    let badge = app
        .screen()
        .layout("text:99")?
        .ok_or("missing layout for badge 99")?;

    assert!(!badge.hidden, "badge must stay visible in narrow container");
    assert!(
        !badge.clipped,
        "badge must not be clipped in narrow container"
    );
    assert!(
        badge.bounds.size.width.0 > 0.0,
        "badge must keep non-zero width"
    );
    assert!(
        label.bounds.size.width.0 < 160.0,
        "label should flex inside 160pt container: {:?}",
        label.bounds
    );
    assert!(
        badge.bounds.origin.x.0 >= label.bounds.origin.x.0 + label.bounds.size.width.0,
        "badge {:?} should sit after label {:?}",
        badge.bounds,
        label.bounds
    );
    let row_right = row.bounds.origin.x.0 + row.bounds.size.width.0;
    let badge_right = badge.bounds.origin.x.0 + badge.bounds.size.width.0;
    assert!(
        badge_right <= row_right + 0.5,
        "badge right {badge_right} should stay inside row right {row_right}"
    );
    Ok(())
}

#[component]
fn AlignmentProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let expanded = signal(vec![SharedString::from("folder")]);
    view().flex_1().p_4().child(
        tree()
            .accessibility_label(Some("Decks".into()))
            .items(vec![
                TreeItemData::new("folder", "Folder")
                    .icon(Lucide::Book)
                    .children([TreeItemData::new("child", "Child").icon(Lucide::Book)]),
                TreeItemData::new("leaf", "Leaf").icon(Lucide::Book),
            ])
            .expanded(move || expanded.get()),
    )
}

#[test]
fn sibling_folder_and_leaf_nodes_align_icons_on_one_spine() -> Result<(), String> {
    let mut config = EngineConfig {
        viewport: size(px(400.0), px(400.0)),
        ..EngineConfig::new(nsh_testing::windowed_root::<AlignmentProbe>())
    };
    config.environment.os = Os::MacOs;
    let mut app = Headless::start(config).unwrap();
    app.first_render().unwrap();
    app.wait_for("role:treeitem[Folder]")?;
    app.wait_for("role:treeitem[Leaf]")?;
    let folder_label = app
        .screen()
        .layout("text:Folder")?
        .ok_or("missing layout for text:Folder")?;
    let leaf_label = app
        .screen()
        .layout("text:Leaf")?
        .ok_or("missing layout for text:Leaf")?;
    let child_label = app
        .screen()
        .layout("text:Child")?
        .ok_or("missing layout for text:Child")?;
    assert!(
        (folder_label.bounds.origin.x.0 - leaf_label.bounds.origin.x.0).abs() < 0.5,
        "folder label x {} != leaf label x {}",
        folder_label.bounds.origin.x.0,
        leaf_label.bounds.origin.x.0
    );
    assert!(
        child_label.bounds.origin.x.0 > folder_label.bounds.origin.x.0,
        "child label x {} should be indented past folder label x {}",
        child_label.bounds.origin.x.0,
        folder_label.bounds.origin.x.0
    );
    Ok(())
}

#[component]
fn FlatAlignmentProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    view().flex_1().p_4().child(
        tree()
            .accessibility_label(Some("Flat".into()))
            .items(vec![TreeItemData::new("flat", "Flat").icon(Lucide::Book)]),
    )
}

#[test]
fn foldered_and_flat_trees_share_the_same_leading_spine() -> Result<(), String> {
    let mut folder_cfg = EngineConfig {
        viewport: size(px(400.0), px(400.0)),
        ..EngineConfig::new(nsh_testing::windowed_root::<AlignmentProbe>())
    };
    folder_cfg.environment.os = Os::MacOs;
    let mut folder_app = Headless::start(folder_cfg).unwrap();
    folder_app.first_render().unwrap();
    folder_app.wait_for("role:treeitem[Leaf]")?;
    let foldered_leaf = folder_app
        .screen()
        .layout("text:Leaf")?
        .ok_or("missing layout for text:Leaf")?;
    let folder_label = folder_app
        .screen()
        .layout("text:Folder")?
        .ok_or("missing layout for text:Folder")?;
    let chevron = folder_app
        .screen()
        .layout("id:tree-chevron:folder")?
        .ok_or("missing layout for id:tree-chevron:folder")?;
    assert!(
        chevron.bounds.origin.x.0
            >= folder_label.bounds.origin.x.0 + folder_label.bounds.size.width.0,
        "folder chevron {:?} must sit to the right of label {:?}",
        chevron.bounds,
        folder_label.bounds
    );
    let chevron_style = folder_app
        .screen()
        .view_style("id:tree-chevron:folder")?
        .ok_or("missing style for id:tree-chevron:folder")?;
    assert_eq!(
        chevron_style.effective_opacity, 0.0,
        "folder chevron must stay hidden at rest until hovered"
    );

    let mut flat_cfg = EngineConfig {
        viewport: size(px(400.0), px(400.0)),
        ..EngineConfig::new(nsh_testing::windowed_root::<FlatAlignmentProbe>())
    };
    flat_cfg.environment.os = Os::MacOs;
    let mut flat_app = Headless::start(flat_cfg).unwrap();
    flat_app.first_render().unwrap();
    flat_app.wait_for("role:treeitem[Flat]")?;
    let flat_leaf = flat_app
        .screen()
        .layout("text:Flat")?
        .ok_or("missing layout for text:Flat")?;
    assert!(
        (foldered_leaf.bounds.origin.x.0 - flat_leaf.bounds.origin.x.0).abs() < 0.5,
        "foldered and flat rows must share one leading spine: foldered={} flat={}",
        foldered_leaf.bounds.origin.x.0,
        flat_leaf.bounds.origin.x.0
    );
    Ok(())
}
