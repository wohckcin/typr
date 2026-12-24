#![expect(
    clippy::let_underscore_must_use,
    reason = "tests clean up temp dirs and drive the UI best-effort"
)]
#![allow(
    clippy::cast_possible_truncation,
    reason = "on-screen points and row indexes in a test window are far inside i64 and u32"
)]
//! The shell over a library snapshot: the sidebar's rows come from the snapshot, and a library
//! that did not open is said so.

use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::{DragOptions, Headless};
use typr_core::model::{CardSummary, Deck, Snapshot};

fn deck(id: i64, parent: Option<i64>, name: &str) -> Deck {
    let mut deck = Deck::new(id, name);
    deck.parent = parent;
    deck
}

fn fixture() -> Snapshot {
    let spanish = deck(1, None, "Spanish");
    let verbs = deck(2, Some(1), "Verbs");
    let biology = deck(3, None, "Biology");
    let mut due_card = CardSummary::default();
    due_card.id = 10;
    due_card.deck = 2;
    due_card.prompts = 1;
    due_card.due_at = Some(100);
    let mut snapshot = Snapshot::default();
    snapshot.decks = vec![spanish, verbs, biology];
    snapshot.cards = vec![due_card];
    snapshot
}

#[component]
fn Probe() -> impl IntoElement {
    typr::ui::tokens::install();
    typr::shell::shell(fixture(), true)
}

fn start() -> Headless {
    Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap()
}

fn open_all_cards(app: &mut Headless) -> Result<(), String> {
    app.wait_for("role:treeitem[All cards]")?;
    app.press("role:treeitem[All cards]")
}

#[test]
fn the_decks_of_the_library_are_listed_with_their_due_counts() -> Result<(), String> {
    let mut app = start();
    open_all_cards(&mut app)?;
    // The decks are one tree, and a row's due count is its badge, not part of its name.
    app.wait_for("role:treeitem[Spanish]")?;
    assert!(app.screen().shows("Biology"));
    // The due card is in Verbs, so Spanish above it counts it too: a badge on each.
    app.wait_for("role:treeitem[Verbs]")?;
    assert_eq!(
        app.screen().count("text:/^1$/")?,
        3,
        "Due today, Spanish and Verbs"
    );
    Ok(())
}

#[test]
fn a_parent_deck_counts_the_cards_due_under_it() -> Result<(), String> {
    #[component]
    fn TwoDue() -> impl IntoElement {
        typr::ui::tokens::install();
        let mut snapshot = fixture();
        let mut second = CardSummary::default();
        second.id = 11;
        second.deck = 2;
        second.prompts = 1;
        second.due_at = Some(100);
        snapshot.cards.push(second);
        typr::shell::shell(snapshot, true)
    }
    let mut app = Headless::start(EngineConfig::new(Root::of::<TwoDue>())).unwrap();
    open_all_cards(&mut app)?;
    // The count is the row's badge, and a parent counts what sits under it.
    app.wait_for("role:treeitem[Spanish]")?;
    app.wait_for("role:treeitem[Verbs]")?;
    assert_eq!(
        app.screen().count("text:/^2$/")?,
        3,
        "Due today, Spanish and Verbs"
    );
    Ok(())
}

#[test]
fn an_empty_library_says_it_is_closed() -> Result<(), String> {
    #[component]
    fn Closed() -> impl IntoElement {
        typr::ui::tokens::install();
        typr::shell::shell(Snapshot::default(), false)
    }
    let mut app = Headless::start(EngineConfig::new(Root::of::<Closed>())).unwrap();
    app.wait_for("Library closed")?;
    Ok(())
}

#[test]
fn a_tag_draws_a_sidebar_row() -> Result<(), String> {
    #[component]
    fn Tagged() -> impl IntoElement {
        typr::ui::tokens::install();
        let mut tagged = CardSummary::default();
        tagged.id = 1;
        tagged.tags = vec!["spanish/verbs".to_owned()];
        let mut snapshot = Snapshot::default();
        snapshot.cards = vec![tagged];
        typr::shell::shell(snapshot, true)
    }
    let mut app = Headless::start(EngineConfig::new(Root::of::<Tagged>())).unwrap();
    app.wait_for("role:treeitem[spanish]")?;
    app.wait_for("role:treeitem[verbs]")?;
    assert!(
        !app.screen().shows("Diagnostics"),
        "Diagnostics is not a sidebar row"
    );
    Ok(())
}

#[test]
fn the_settings_row_opens_settings_and_escape_returns() -> Result<(), String> {
    let mut app = start();
    in_the_real_window(&mut app)?;
    app.wait_for("Settings")?;
    app.press("Settings")?;
    app.wait_for("id:settings-modal")?;
    app.wait_for("Theme")?;
    app.press_key("escape")?;
    app.wait_for_gone("id:settings-modal", std::time::Duration::from_secs(5))?;
    app.wait_for("Reviewed today")?;
    app.wait_for("role:treeitem[Spanish]")?;
    Ok(())
}

/// The headless default viewport is about 390pt wide and drops views whose origin is past its right edge,
/// so the deck toolbar's "Delete deck" button (at x=390 with the 240pt sidebar) vanishes; the app's real
/// window is `tokens::window_size()`.
fn in_the_real_window(app: &mut Headless) -> Result<(), String> {
    app.set_viewport(typr::ui::tokens::window_size())
}

/// A library in a temporary folder: one deck with one card, so `App` opens it from the environment.
fn library_on_disk(name: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!("typr-shell-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let db = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
    let deck = match db.apply(
        &typr_core::store::Command::CreateDeck {
            parent: None,
            name: "Spanish".to_owned(),
        },
        0,
    ) {
        Ok(typr_core::store::Outcome::Deck(id)) => id,
        other => panic!("deck: {other:?}"),
    };
    db.apply(
        &typr_core::store::Command::CreateCard {
            deck,
            markdown: "gato\n---\ncat".to_owned(),
        },
        0,
    )
    .unwrap();
    root
}

/// The environment is process-wide, so the tests that set it take turns.
static ENV: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn a_tile_opens_the_card_and_escape_returns_to_the_grid() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("open");
    // `App` opens the library the environment names, which the engine thread shares.
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    open_all_cards(&mut app)?;
    app.wait_for("gato")?;
    app.press("role:button[gato]")?;
    app.wait_for("Attach image…")?;
    app.press_key("escape")?;
    app.wait_for_gone("Attach image…", std::time::Duration::from_secs(5))?;
    Ok(())
}

/// The bounds of the view with test id `id`.
fn bounds_of(app: &Headless, id: &str) -> Result<nsh_core::geometry::Bounds<Points>, String> {
    app.screen()
        .layout_nodes()
        .into_iter()
        .find(|node| node.test_id.as_deref() == Some(id))
        .map(|node| node.bounds)
        .ok_or_else(|| format!("no view with test id {id}"))
}

#[test]
fn the_modal_splits_the_source_and_preview_evenly_and_keeps_the_toolbar_on_one_row()
-> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("split");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    app.set_viewport(Size {
        width: px(1920.0),
        height: px(1080.0),
    })?;
    open_all_cards(&mut app)?;
    app.wait_for("gato")?;
    app.press("role:button[gato]")?;
    app.wait_for("Attach image…")?;
    let (source, preview) = (
        bounds_of(&app, "source-pane")?.size.width.0,
        bounds_of(&app, "preview-pane")?.size.width.0,
    );
    assert!(
        (source - preview).abs() <= preview * 0.1,
        "source {source} pt, preview {preview} pt"
    );
    let ys: Vec<f32> = ["+ Add side", "Hide text", "Attach image…"]
        .iter()
        .map(|name| {
            Ok(app
                .screen()
                .layout(&format!("role:button[{name}]"))?
                .ok_or_else(|| format!("no {name} button"))?
                .bounds
                .origin
                .y
                .0)
        })
        .collect::<Result<_, String>>()?;
    assert!(ys.windows(2).all(|w| (w[0] - w[1]).abs() < 1.0), "{ys:?}");
    Ok(())
}

/// Height of the source editor inside `source-pane` (field-table slot, source editor, toolbar).
fn source_editor_height(app: &Headless) -> Result<f32, String> {
    let nodes = app.screen().layout_nodes();
    let pane = nodes
        .iter()
        .find(|node| node.test_id.as_deref() == Some("source-pane"))
        .ok_or("no view with test id source-pane")?;
    let mut children: Vec<_> = nodes.iter().filter(|node| node.parent == pane.id).collect();
    children.sort_by(|a, b| a.bounds.origin.y.0.total_cmp(&b.bounds.origin.y.0));
    if children.len() != 3 {
        return Err(format!(
            "expected 3 direct children in source-pane (fields, editor, toolbar), found {}",
            children.len()
        ));
    }
    Ok(children[1].bounds.size.height.0)
}

#[test]
fn the_modal_source_editor_stays_visible_in_edit_mode() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("modal-edit-height");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    app.set_viewport(Size {
        width: px(960.0),
        height: px(640.0),
    })?;
    open_all_cards(&mut app)?;
    app.wait_for("gato")?;
    app.press("role:button[gato]")?;
    app.wait_for("role:button[Close]")?;
    app.press("role:button[Edit]")?;
    app.settle();
    let height = source_editor_height(&app)?;
    assert!(
        height >= 200.0,
        "source editor collapsed in Edit mode: height={height}pt"
    );
    Ok(())
}

#[test]
fn the_modal_source_editor_stays_visible_on_a_new_empty_card() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("modal-new-card-height");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    app.set_viewport(Size {
        width: px(960.0),
        height: px(640.0),
    })?;
    open_all_cards(&mut app)?;
    app.wait_for("role:button[New card] >> nth=0")?;
    app.press("role:button[New card] >> nth=0")?;
    app.wait_for("role:button[Close]")?;
    app.settle();
    let height = source_editor_height(&app)?;
    assert!(
        height >= 200.0,
        "source editor collapsed on a new empty card: height={height}pt"
    );
    Ok(())
}

#[test]
fn the_modal_source_editor_keeps_a_usable_height_on_a_short_card() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = std::env::temp_dir().join(format!("typr-shell-short-height-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let db = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
    let deck = match db.apply(
        &typr_core::store::Command::CreateDeck {
            parent: None,
            name: "Spanish".to_owned(),
        },
        0,
    ) {
        Ok(typr_core::store::Outcome::Deck(id)) => id,
        other => panic!("deck: {other:?}"),
    };
    db.apply(
        &typr_core::store::Command::CreateCard {
            deck,
            markdown: "Hello".to_owned(),
        },
        0,
    )
    .unwrap();
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    app.set_viewport(Size {
        width: px(960.0),
        height: px(640.0),
    })?;
    open_all_cards(&mut app)?;
    app.wait_for("Hello")?;
    app.press("role:button[Hello]")?;
    app.wait_for("role:button[Close]")?;
    app.settle();
    let height = source_editor_height(&app)?;
    assert!(
        height >= 200.0,
        "source editor squeezed on a short card: height={height}pt"
    );
    Ok(())
}

/// The source pane's width is within 10% of the preview pane's.
fn assert_even_split(app: &Headless) -> Result<(), String> {
    let (source, preview) = (
        bounds_of(app, "source-pane")?.size.width.0,
        bounds_of(app, "preview-pane")?.size.width.0,
    );
    assert!(
        (source - preview).abs() <= preview * 0.1,
        "source {source} pt, preview {preview} pt"
    );
    Ok(())
}

#[test]
fn the_full_screen_editor_splits_evenly() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("split-more");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    app.set_viewport(Size {
        width: px(1920.0),
        height: px(1080.0),
    })?;
    open_all_cards(&mut app)?;
    app.wait_for("gato")?;
    app.press("role:button[gato]")?;
    app.wait_for("role:button[Expand]")?;
    app.press("role:button[Expand]")?;
    app.wait_for("role:button[Shrink]")?;
    assert_even_split(&app)
}

#[test]
fn the_drawer_sits_inside_the_modal() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("drawer");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    app.set_viewport(Size {
        width: px(1920.0),
        height: px(1080.0),
    })?;
    open_all_cards(&mut app)?;
    app.wait_for("gato")?;
    app.press("role:button[gato]")?;
    app.wait_for("role:button[Card info]")?;
    app.press("role:button[Card info]")?;
    app.wait_for("text:/^Review history$/")?;
    let drawer = bounds_of(&app, "inspector")?;
    let close = app
        .screen()
        .layout("role:button[Close]")?
        .ok_or("no Close button")?
        .bounds;
    // Close is the header's last control, so it marks the modal's right edge.
    let right = close.origin.x.0 + close.size.width.0;
    assert!(
        drawer.origin.x.0 + drawer.size.width.0 <= right + 1.0,
        "drawer ends at {}, modal content at {right}",
        drawer.origin.x.0 + drawer.size.width.0
    );
    assert!(
        (drawer.size.width.0 - 280.0).abs() <= 1.0,
        "{}",
        drawer.size.width.0
    );
    Ok(())
}

/// A library with one diagram card, whose picture is named and captioned.
fn diagram_on_disk(name: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!("typr-shell-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let db = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
    let deck = match db.apply(
        &typr_core::store::Command::CreateDeck {
            parent: None,
            name: "Biology".to_owned(),
        },
        0,
    ) {
        Ok(typr_core::store::Outcome::Deck(id)) => id,
        other => panic!("deck: {other:?}"),
    };
    db.apply(
        &typr_core::store::Command::CreateDiagram {
            deck,
            image: "cell.png".to_owned(),
            caption: "the cell".to_owned(),
        },
        0,
    )
    .unwrap();
    root
}

#[test]
fn a_drag_on_a_diagram_card_writes_its_rectangle_to_the_library() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = diagram_on_disk("mask");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    // A diagram with no rectangle has no prompt, so the Inbox does not hold it: open its deck.
    app.wait_for("role:treeitem[Biology]")?;
    app.press("role:treeitem[Biology]")?;
    app.wait_for("the cell")?;
    app.press("role:button[the cell]")?;
    app.wait_for("diagram")?;
    let by = Point {
        x: px(80.0),
        y: px(60.0),
    };
    app.drag("text:diagram", by, DragOptions::default())?;
    app.wait_for("group 1")?;
    // The editor writes through the store, so a second look at the library file sees the rectangle.
    let reader = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
    let mut masks = Vec::new();
    for _ in 0..40 {
        let cards = reader.snapshot().unwrap().cards;
        masks = cards
            .first()
            .map(|card| card.masks.clone())
            .unwrap_or_default();
        if !masks.is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(!masks.is_empty(), "the rectangle reached the library");
    Ok(())
}

/// The rectangles of the library's one card, in hundredths of the picture, once they are `want`.
fn wait_for_masks(root: &std::path::Path, want: &[[f32; 4]]) -> Result<(), String> {
    let reader = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
    let mut got = Vec::new();
    for _ in 0..40 {
        got = reader.snapshot().unwrap().cards[0]
            .masks
            .iter()
            .map(|mask| {
                let r = mask.rect;
                [r.x, r.y, r.w, r.h].map(|v| (v * 100.0).round())
            })
            .collect();
        if got == want {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    Err(format!("the library holds {got:?}, not {want:?}"))
}

#[test]
fn a_mask_keeps_the_keyboard_while_its_steps_are_written_to_the_library() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = diagram_on_disk("mask-keys");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    // The headless app reports keys to a focused view only as its Linux backend does.
    let mut config = EngineConfig::new(nsh_testing::windowed_root::<typr::shell::App>());
    config.environment.os = nsh_core::platform::Os::Linux;
    config.environment.idiom = nsh_core::platform::Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.wait_for("role:treeitem[Biology]")?;
    app.press("role:treeitem[Biology]")?;
    app.wait_for("the cell")?;
    app.press("role:button[the cell]")?;
    app.wait_for("role:button[Add mask]")?;
    app.press("role:button[Add mask]")?;
    wait_for_masks(&root, &[[40.0, 40.0, 20.0, 20.0]])?;
    app.wait_for("role:button[Group 1, mask 1 of 1]")?;
    app.press_key("right")?;
    wait_for_masks(&root, &[[41.0, 40.0, 20.0, 20.0]])?;
    app.press_key("shift+down")?;
    wait_for_masks(&root, &[[41.0, 40.0, 20.0, 21.0]])?;
    app.press_key("delete")?;
    wait_for_masks(&root, &[])?;
    // Escape still leaves while a mask has the keyboard.
    app.press("role:button[Add mask]")?;
    wait_for_masks(&root, &[[40.0, 40.0, 20.0, 20.0]])?;
    app.press_key("escape")?;
    app.wait_for_gone("role:button[Add mask]", std::time::Duration::from_secs(5))?;
    Ok(())
}

/// Opens the library's one diagram card in the editor.
fn open_diagram(app: &mut Headless) -> Result<(), String> {
    app.wait_for("role:treeitem[Biology]")?;
    app.press("role:treeitem[Biology]")?;
    app.wait_for("the cell")?;
    app.press("role:button[the cell]")?;
    app.wait_for("role:button[Add mask]")?;
    Ok(())
}

#[test]
fn a_short_windows_diagram_modal_stacks_its_controls_and_scrolls_to_clear() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    for (width, height, expanded) in [
        (720.0, 520.0, false),
        (1200.0, 620.0, false),
        (720.0, 520.0, true),
    ] {
        let case = format!("{width}x{height} expanded={expanded}");
        let root = diagram_on_disk(&format!("diagram-short-{width}-{expanded}"));
        add_masks(&root);
        unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
        let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
        app.set_viewport(Size {
            width: px(width),
            height: px(height),
        })?;
        open_diagram(&mut app)?;
        if expanded {
            app.press("role:button[Expand]")?;
            app.wait_for("role:button[Shrink]")?;
        }
        app.settle();
        let middle = |selector: &str| -> Result<f32, String> {
            let at = app.screen().layout(selector)?.ok_or("missing")?.bounds;
            Ok(at.origin.y.0 + at.size.height.0 / 2.0)
        };
        assert_eq!(
            middle("role:button[Close]")?,
            middle("role:combobox[Deck]")?,
            "Close wrapped at {case}"
        );
        let names = [
            "label:the picture",
            "text:the cell >> nth=0",
            "role:button[Group 1, mask 1 of 1]",
            "role:button[Add mask]",
            "role:button[Merge group]",
            "role:button[Remove group]",
            "role:button[Clear the diagram…]",
        ];
        let mut boxes = Vec::new();
        for name in names {
            let at = app.screen().layout(name)?.ok_or(name)?.bounds;
            let (x, y) = (at.origin.x.0, at.origin.y.0);
            boxes.push((name, x, y, x + at.size.width.0, y + at.size.height.0));
        }
        for (i, a) in boxes.iter().enumerate() {
            for b in &boxes[i + 1..] {
                assert!(
                    a.3 <= b.1 || b.3 <= a.1 || a.4 <= b.2 || b.4 <= a.2,
                    "{} covers {} at {case}: {a:?} {b:?}",
                    b.0,
                    a.0
                );
            }
        }
        // A body that fits has nowhere to go and refuses; where Clear ends up is checked below.
        let _ = app.scroll("role:button[Add mask]", px(2000.0));
        app.settle();
        let frame = if expanded { "work-pane" } else { "dialog-card" };
        let card = bounds_of(&app, frame)?;
        let clear = app
            .screen()
            .layout("role:button[Clear the diagram…]")?
            .ok_or("no Clear")?
            .bounds;
        assert!(
            clear.origin.y.0 + clear.size.height.0 <= card.origin.y.0 + card.size.height.0,
            "Clear is out of reach at {case}: {clear:?} in {card:?}"
        );
    }
    Ok(())
}

#[test]
fn card_info_opens_in_sight_of_a_scrolled_long_card() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("info-scrolled");
    let db = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
    let id = db.snapshot().unwrap().cards[0].id;
    let side = "The zebra crosses the plain at dawn. ".repeat(12);
    db.apply(
        &typr_core::store::Command::SaveCard {
            id,
            markdown: format!("# Zebra\n\n{side}\n---\n{side}"),
        },
        1,
    )
    .unwrap();
    drop(db);
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    app.set_viewport(Size {
        width: px(720.0),
        height: px(520.0),
    })?;
    open_all_cards(&mut app)?;
    app.wait_for("role:button[New card]")?;
    app.press_key("down")?;
    app.press_key("enter")?;
    app.wait_for("label:Card source")?;
    app.settle();
    app.scroll("role:button[+ Add side]", px(2000.0))?;
    app.press("role:button[Card info]")?;
    app.wait_for("id:inspector")?;
    app.settle();
    let card = bounds_of(&app, "dialog-card")?;
    let header = app
        .screen()
        .layout("role:combobox[Deck]")?
        .ok_or("no header")?
        .bounds;
    let tags = app
        .screen()
        .layout("id:inspector")?
        .ok_or("no drawer")?
        .bounds;
    assert!(
        tags.origin.y.0 >= header.origin.y.0 + header.size.height.0
            && tags.origin.y.0 < card.origin.y.0 + card.size.height.0,
        "the drawer opened out of sight: {tags:?} in {card:?}"
    );
    Ok(())
}

fn add_masks(root: &std::path::Path) {
    let db = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
    let card = db.snapshot().unwrap().cards[0].id;
    // Enough that their buttons wrap to a second row in the narrow expanded editor.
    for x in [0.0, 0.25, 0.5, 0.75] {
        db.apply(
            &typr_core::store::Command::AddMask {
                card,
                group: None,
                rect: typr_core::model::MaskRect::new(x, 0.2, 0.2, 0.2),
            },
            0,
        )
        .unwrap();
    }
}

#[test]
fn escape_leaves_the_expanded_diagram_editor_once_nothing_else_is_open() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = diagram_on_disk("diagram-expanded-escape");
    let mut app = open_desktop_library(&root);
    open_diagram(&mut app)?;
    app.press("role:button[Expand]")?;
    app.wait_for("role:button[Shrink]")?;

    app.press("role:button[More]")?;
    app.wait_for("Delete card")?;
    app.press_key("escape")?;
    app.wait_for_gone("Delete card", FIVE)?;
    app.wait_for("role:button[Shrink]")?;

    app.press("role:button[Clear the diagram…]")?;
    app.wait_for("Clear this diagram?")?;
    app.press_key("escape")?;
    app.wait_for_gone("Clear this diagram?", FIVE)?;
    app.wait_for("role:button[Shrink]")?;

    std::thread::sleep(std::time::Duration::from_millis(400));
    app.press_key("escape")?;
    app.wait_for_gone("role:button[Add mask]", FIVE)?;
    Ok(())
}

/// The headless app reports keys as its Linux backend does here: the question closes on the key
/// before the editor hears it.
#[test]
fn escape_on_the_clear_question_keeps_the_diagram_editor_open_on_linux() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = diagram_on_disk("diagram-linux-escape");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut config = EngineConfig::new(nsh_testing::windowed_root::<typr::shell::App>());
    config.environment.os = nsh_core::platform::Os::Linux;
    config.environment.idiom = nsh_core::platform::Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    open_diagram(&mut app)?;
    app.press("role:button[Clear the diagram…]")?;
    app.wait_for("Clear this diagram?")?;
    app.press_key("escape")?;
    app.wait_for_gone("Clear this diagram?", FIVE)?;
    std::thread::sleep(std::time::Duration::from_millis(400));
    app.settle();
    app.wait_for("role:button[Add mask]")
}

/// The group of each rectangle of the library's one card, once they are `want`.
fn wait_for_groups(root: &std::path::Path, want: &[u32]) -> Result<(), String> {
    let reader = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
    let mut got = Vec::new();
    for _ in 0..40 {
        got = reader.snapshot().unwrap().cards[0]
            .masks
            .iter()
            .map(|mask| mask.group)
            .collect();
        if got == want {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    Err(format!("the library holds groups {got:?}, not {want:?}"))
}

#[test]
fn a_refused_move_puts_the_mask_back_where_the_library_holds_it() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = diagram_on_disk("mask-refused");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut config = EngineConfig::new(nsh_testing::windowed_root::<typr::shell::App>());
    config.environment.os = nsh_core::platform::Os::Linux;
    config.environment.idiom = nsh_core::platform::Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    open_diagram(&mut app)?;
    app.press("role:button[Add mask]")?;
    wait_for_masks(&root, &[[40.0, 40.0, 20.0, 20.0]])?;
    app.wait_for("role:button[Group 1, mask 1 of 1]")?;
    // Another writer takes the place one step to the right, so the store refuses that step.
    let other = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
    let card = other.snapshot().unwrap().cards[0].id;
    let rect = other.snapshot().unwrap().cards[0].masks[0].rect;
    let mut taken = rect;
    taken.x += 0.01;
    other
        .apply(
            &typr_core::store::Command::AddMask {
                card,
                group: None,
                rect: taken,
            },
            0,
        )
        .unwrap();
    app.press_key("right")?;
    app.wait_for("text:/Not moved: /")?;
    app.press_key("down")?;
    wait_for_masks(&root, &[[40.0, 41.0, 20.0, 20.0], [41.0, 40.0, 20.0, 20.0]])?;
    app.press("role:button[Group 1, mask 1 of 1]")?;
    app.press("role:button[Merge group]")?;
    wait_for_masks(&root, &[[40.0, 41.0, 20.0, 20.0], [41.0, 40.0, 20.0, 20.0]])?;
    Ok(())
}

#[test]
fn a_new_mask_never_takes_a_removed_groups_number() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = diagram_on_disk("mask-numbers");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    open_diagram(&mut app)?;
    let remove = |app: &mut Headless, group: u32| -> Result<(), String> {
        app.press(&format!("role:button[Group {group}, mask 1 of 1]"))?;
        app.press("role:button[Remove group]")?;
        app.wait_for_gone(
            &format!("role:button[Group {group}, mask 1 of 1]"),
            std::time::Duration::from_secs(5),
        )?;
        Ok(())
    };
    let by = Point {
        x: px(80.0),
        y: px(60.0),
    };
    app.press("role:button[Add mask]")?;
    wait_for_groups(&root, &[1])?;
    remove(&mut app, 1)?;
    // By the pointer, on a picture with no mask left.
    app.drag("text:diagram", by, DragOptions::default())?;
    wait_for_groups(&root, &[2])?;
    remove(&mut app, 2)?;
    // And by the button.
    app.press("role:button[Add mask]")?;
    wait_for_groups(&root, &[3])?;
    Ok(())
}

#[test]
fn leaving_with_an_arrow_still_down_stores_its_steps() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = diagram_on_disk("mask-leave");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    // As macOS here, this app reports no release to the view: every arrow stays down.
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    open_diagram(&mut app)?;
    app.press("role:button[Add mask]")?;
    wait_for_masks(&root, &[[40.0, 40.0, 20.0, 20.0]])?;
    app.wait_for("role:button[Group 1, mask 1 of 1]")?;
    app.press_key("right")?;
    app.press_key("right")?;
    app.press_key("escape")?;
    app.wait_for_gone("role:button[Add mask]", std::time::Duration::from_secs(5))?;
    wait_for_masks(&root, &[[42.0, 40.0, 20.0, 20.0]])?;
    Ok(())
}

#[test]
fn clearing_a_diagram_turns_the_card_into_text_in_the_library() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = diagram_on_disk("clear");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    // A diagram with no rectangle has no prompt, so the Inbox does not hold it: open its deck.
    app.wait_for("role:treeitem[Biology]")?;
    app.press("role:treeitem[Biology]")?;
    app.wait_for("the cell")?;
    app.press("role:button[the cell]")?;
    app.wait_for("Clear the diagram…")?;
    app.press("role:button[Clear the diagram…]")?;
    app.wait_for("Clear this diagram?")?;
    app.press("role:button[Clear]")?;
    // The card is text again, so the editor offers its source and the diagram's tag is gone.
    app.wait_for("Save")?;
    app.wait_for_gone("Clear the diagram…", std::time::Duration::from_secs(5))?;
    let reader = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
    let card = reader
        .snapshot()
        .unwrap()
        .cards
        .first()
        .cloned()
        .expect("the card");
    assert_eq!(
        card.kind,
        typr_core::model::CardKind::Text,
        "the library holds a text card now"
    );
    assert!(
        card.image.is_none() && card.masks.is_empty(),
        "the picture and rectangles are gone"
    );
    Ok(())
}

#[test]
fn a_draft_survives_a_restart_until_it_is_discarded() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("draft");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    // Type into the card, then stay, so the draft is written down.
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    open_all_cards(&mut app)?;
    app.wait_for("gato")?;
    app.press("role:button[gato]")?;
    app.wait_for("Card source")?;
    app.type_text("label:Card source", "!")?;
    // The focused source keeps Escape for itself; the header's way back asks instead.
    app.press("role:button[Close]")?;
    app.wait_for("Save this card before leaving?")?;
    app.press("role:button[Stay]")?;
    app.wait_for_gone(
        "Save this card before leaving?",
        std::time::Duration::from_secs(5),
    )?;
    drop(app);

    // A second launch opens on the draft it left behind, marked unsaved.
    let mut again = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    open_all_cards(&mut again)?;
    again.wait_for("gato")?;
    again.press("role:button[gato]")?;
    again.wait_for("Unsaved")?;

    // Discarding throws it away: the next launch opens the saved card again.
    again.press("role:button[Close]")?;
    again.wait_for("Save this card before leaving?")?;
    again.press("role:button[Discard]")?;
    again.wait_for_gone("Attach image…", std::time::Duration::from_secs(5))?;
    drop(again);

    let mut once_more = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    open_all_cards(&mut once_more)?;
    once_more.wait_for("gato")?;
    once_more.press("role:button[gato]")?;
    once_more.wait_for("Save")?;
    assert!(
        !once_more.screen().shows("Unsaved"),
        "the draft was discarded, so the card opens saved"
    );
    Ok(())
}

#[test]
fn the_diagnostics_row_opens_the_screen_with_both_transfer_entry_points() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("diagnostics");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    in_the_real_window(&mut app)?;
    app.wait_for("Settings")?;
    app.press("Settings")?;
    app.wait_for("id:settings-modal")?;
    app.press("role:button[Library & Diagnostics]")?;
    app.wait_for("Slow commands")?;
    app.wait_for("No slow commands recorded")?;
    app.wait_for("Healthy")?;
    app.press("role:button[Import & Export]")?;
    app.wait_for("role:button[Import archive]")?;
    app.wait_for("role:button[Export library]")?;
    app.press_key("escape")?;
    app.wait_for_gone("id:settings-modal", std::time::Duration::from_secs(5))?;
    Ok(())
}

#[test]
fn an_export_opens_as_a_library_and_a_foreign_file_is_refused_by_name() {
    let dir = tempfile::tempdir().expect("a temp dir");
    let db = typr_core::store::Db::open(&dir.path().join("typr.sqlite3")).expect("the library");
    let deck = match db
        .apply(
            &typr_core::store::Command::CreateDeck {
                parent: None,
                name: "Spanish".to_owned(),
            },
            0,
        )
        .expect("deck")
    {
        typr_core::store::Outcome::Deck(id) => id,
        other => panic!("deck: {other:?}"),
    };
    db.apply(
        &typr_core::store::Command::CreateCard {
            deck,
            markdown: "gato\n---\ncat".to_owned(),
        },
        0,
    )
    .expect("card");

    let target = dir.path().join("export.sqlite3");
    let line = typr::shell::export_to(&db, &target);
    assert_eq!(line, format!("Exported to {}", target.display()));
    assert_eq!(
        typr_core::store::Db::open(&target)
            .expect("the export opens")
            .snapshot()
            .expect("snapshot")
            .cards
            .len(),
        1,
        "the export reopens as a library with the card in it"
    );
    // Exporting again to the same path is refused rather than overwriting the earlier export.
    assert!(
        typr::shell::export_to(&db, &target).contains("already exists")
            || typr::shell::export_to(&db, &target).contains("exists")
    );

    // A file the transfer cannot recognise is refused, and the line names it.
    let foreign = dir.path().join("holiday.zip");
    std::fs::write(&foreign, b"not an archive").expect("the file");
    let refused = typr::shell::import_from(&db, &foreign, dir.path());
    assert!(
        refused.contains("holiday.zip"),
        "the line names the file: {refused}"
    );
    assert_eq!(
        db.snapshot().expect("snapshot").cards.len(),
        1,
        "nothing was written"
    );
}

#[test]
fn the_keyboard_walks_the_library_and_opens_the_chosen_card() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("keys");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    open_all_cards(&mut app)?;
    app.wait_for("role:button[gato]")?;
    // Down walks the grid; Enter edits the card in force, which opens the editor on it.
    app.press_key("down")?;
    app.press_key("enter")?;
    app.wait_for("Attach image…")?;
    Ok(())
}

#[test]
fn a_due_session_opens_from_the_library_and_grades_back_to_the_store() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("session");
    // A card with a prompt that is due now: the library's `s` serves it.
    {
        let db = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
        let cards = db.snapshot().unwrap().cards;
        let card = cards.first().expect("the card").id;
        db.apply(
            &typr_core::store::Command::Grade {
                card,
                key: "fwd".to_owned(),
                grade: typr_core::model::Grade::Remembered,
                duration_ms: None,
            },
            86_400_000,
        )
        .expect("a review that schedules the card");
    }
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    open_all_cards(&mut app)?;
    app.wait_for("role:button[gato]")?;
    app.press_key("s")?;
    // The session asks the card's first side; revealing offers the grades, and grading completes it.
    app.wait_for("role:button[Show answer]")?;
    app.press("role:button[Show answer]")?;
    app.press("role:button[Remembered]")?;
    app.wait_for("text:You're done!")?;
    // The grade reached the store: the card has a review recorded through the shell.
    let reader = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
    let card = reader
        .snapshot()
        .unwrap()
        .cards
        .first()
        .cloned()
        .expect("the card");
    let reviews = reader.review_count(card.id).expect("the reviews");
    assert!(
        reviews >= 1,
        "the session's grade was written through the shell: {reviews}"
    );
    Ok(())
}

#[test]
fn a_slow_grade_is_recorded_on_the_diagnostics_screen() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("slow-grade");
    let path = root.join("typr.sqlite3");
    {
        let db = typr_core::store::Db::open(&path).unwrap();
        let card = db.snapshot().unwrap().cards.first().expect("the card").id;
        db.apply(
            &typr_core::store::Command::Grade {
                card,
                key: "fwd".to_owned(),
                grade: typr_core::model::Grade::Remembered,
                duration_ms: None,
            },
            86_400_000,
        )
        .expect("a review that schedules the card");
    }
    // Every review now takes well over the slow-command threshold, so the grade is slow.
    rusqlite::Connection::open(&path)
        .unwrap()
        .execute_batch(
            "CREATE TRIGGER IF NOT EXISTS slow_review AFTER INSERT ON review_log BEGIN
                 SELECT count(*) FROM (WITH RECURSIVE c(x) AS
                     (SELECT 1 UNION ALL SELECT x + 1 FROM c WHERE x < 1000000) SELECT x FROM c);
             END;",
        )
        .unwrap();
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    in_the_real_window(&mut app)?;
    open_all_cards(&mut app)?;
    app.wait_for("role:button[gato]")?;
    app.press_key("s")?;
    app.wait_for("role:button[Show answer]")?;
    app.press("role:button[Show answer]")?;
    app.press("role:button[Remembered]")?;
    app.wait_for("text:You're done!")?;
    app.press("Back to library")?;
    app.press("Settings")?;
    app.wait_for("id:settings-modal")?;
    app.press("role:button[Library & Diagnostics]")?;
    app.wait_for("text:/Grade · \\d+ ms/")?;
    Ok(())
}

#[test]
fn the_librarys_keys_do_nothing_while_a_card_is_open() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("guarded");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    open_all_cards(&mut app)?;
    app.wait_for("role:button[gato]")?;
    app.press("role:button[gato]")?;
    app.wait_for("Attach image…")?;
    // `c` makes a card on the library screen; here it must make nothing and leave the editor alone.
    app.press_key("c")?;
    app.wait_for("Attach image…")?;
    let reader = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
    let cards = reader.snapshot().unwrap().cards.len();
    assert_eq!(cards, 1, "no card was made while the editor was open");
    Ok(())
}

#[test]
fn choosing_a_deck_leaves_the_open_card() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("deck-pick");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    in_the_real_window(&mut app)?;
    open_all_cards(&mut app)?;
    app.wait_for("role:button[gato]")?;
    app.press("role:button[gato]")?;
    app.wait_for("Attach image…")?;
    app.wait_for("role:button[Expand]")?;
    app.press("role:button[Expand]")?;
    app.wait_for("role:button[Shrink]")?;
    // A row in the sidebar opens the grid for that row, so the card on screen goes away.
    app.press("role:treeitem[Spanish]")?;
    app.wait_for("text:/^Search cards/")?;
    let editor_rows = app.screen().count("Attach image…")?;
    assert_eq!(editor_rows, 0, "the editor is gone");
    Ok(())
}

/// A library of two decks with one card each, so a row change repaints a different card first.
fn two_decks_on_disk(name: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!("typr-shell-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let db = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
    for (deck_name, markdown) in [
        ("Spanish", "gato\n---\ncat"),
        ("Biology", "perro\n---\ndog"),
    ] {
        let deck = match db.apply(
            &typr_core::store::Command::CreateDeck {
                parent: None,
                name: deck_name.to_owned(),
            },
            0,
        ) {
            Ok(typr_core::store::Outcome::Deck(id)) => id,
            other => panic!("deck: {other:?}"),
        };
        db.apply(
            &typr_core::store::Command::CreateCard {
                deck,
                markdown: markdown.to_owned(),
            },
            0,
        )
        .unwrap();
    }
    root
}

#[test]
fn a_filtered_out_card_does_not_leave_the_next_one_selected() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = two_decks_on_disk("filtered");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    open_all_cards(&mut app)?;
    app.wait_for("gato")?;
    // Select the first card, then filter it out. Nothing is in force afterwards, so Enter opens
    // nothing rather than the card that took its place.
    app.press_key("down")?;
    app.type_text("text:/^Search cards/", "perro")?;
    app.wait_for_gone("gato", std::time::Duration::from_secs(5))?;
    // Escape leaves the field and shows the whole library again, which is where Enter acts.
    app.press_key("escape")?;
    app.press_key("enter")?;
    assert!(
        !app.screen().shows("Attach image…"),
        "no card opened, because the card that was selected had left the list"
    );
    Ok(())
}

#[test]
fn a_row_change_keeps_the_selected_card_when_it_still_shows() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = two_decks_on_disk("kept");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    open_all_cards(&mut app)?;
    app.wait_for("perro")?;
    // Select the second card, then choose the deck that holds only it: it stays in force, and Enter
    // opens it rather than acting on a position that no longer exists.
    app.press_key("down")?;
    app.press_key("down")?;
    app.press("role:treeitem[Biology]")?;
    app.press_key("enter")?;
    app.wait_for("Attach image…")?;
    app.wait_for("text:perro")?;
    Ok(())
}

#[test]
fn the_arrow_keys_step_the_grid_from_the_selected_card() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = two_decks_on_disk("arrows");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    open_all_cards(&mut app)?;
    app.wait_for("perro")?;
    // Right selects the first card, Right again the second, and Left steps back to the first.
    app.press_key("right")?;
    app.press_key("right")?;
    app.press_key("left")?;
    app.press_key("enter")?;
    app.wait_for("Attach image…")?;
    app.wait_for("text:gato")?;
    Ok(())
}

#[test]
fn home_and_end_reach_the_ends_of_the_grid() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = two_decks_on_disk("ends");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    open_all_cards(&mut app)?;
    app.wait_for("perro")?;
    app.press_key("end")?;
    app.press_key("enter")?;
    app.wait_for("Attach image…")?;
    app.wait_for("text:perro")?;
    app.press_key("escape")?;
    app.wait_for_gone("Attach image…", std::time::Duration::from_secs(5))?;
    app.press_key("home")?;
    app.press_key("enter")?;
    app.wait_for("Attach image…")?;
    app.wait_for("text:gato")?;
    Ok(())
}

#[test]
fn delete_trashes_the_highlighted_card_and_no_other() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = two_decks_on_disk("delete-selected");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    open_all_cards(&mut app)?;
    app.wait_for("perro")?;
    // Select the second card and trash it. The card left in the list is the first one.
    app.press_key("down")?;
    app.press_key("down")?;
    app.press_key("backspace")?;
    app.wait_for_gone("perro", std::time::Duration::from_secs(5))?;
    let reader = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
    let cards = reader.snapshot().unwrap().cards;
    assert!(
        cards.iter().any(|card| card.markdown.starts_with("gato")),
        "the pair of the selected card is still in the library: {cards:?}"
    );
    Ok(())
}

/// A library in a temporary folder with one deck and no cards: the empty grid's button has a deck
/// to put its card in.
fn empty_library_on_disk(name: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!("typr-shell-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let db = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
    match db.apply(
        &typr_core::store::Command::CreateDeck {
            parent: None,
            name: "Spanish".to_owned(),
        },
        0,
    ) {
        Ok(typr_core::store::Outcome::Deck(_)) => {}
        other => panic!("deck: {other:?}"),
    }
    root
}

#[test]
fn an_empty_deck_offers_a_new_card_that_opens_its_editor() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = empty_library_on_disk("empty");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    // All cards says why it is empty and still offers the first card.
    open_all_cards(&mut app)?;
    app.wait_for("No cards yet")?;
    app.press("role:button[New card] >> nth=1")?;
    app.wait_for("Attach image…")?;
    // The card is in the library, not only on the screen: the button writes through the store.
    let reader = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
    assert_eq!(reader.snapshot().unwrap().cards.len(), 1);
    Ok(())
}

#[test]
fn the_library_opens_on_home_and_escape_returns_to_it() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = two_decks_on_disk("home-default");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    in_the_real_window(&mut app)?;
    app.wait_for("Reviewed today")?;
    assert!(app.screen().shows("Activity"), "Home opened the Dashboard");
    app.press("role:treeitem[Biology]")?;
    app.wait_for_gone("Reviewed today", std::time::Duration::from_secs(5))?;
    app.wait_for("perro")?;
    app.press("Settings")?;
    app.wait_for("id:settings-modal")?;
    app.wait_for("Theme")?;
    app.press_key("escape")?;
    app.wait_for_gone("id:settings-modal", std::time::Duration::from_secs(5))?;
    app.wait_for("perro")?;
    assert!(
        !app.screen().shows("Reviewed today"),
        "Escape from Settings returns to Biology, not Home"
    );
    std::thread::sleep(typr::pages::editor::ESCAPE_ONCE);
    app.press_key("escape")?;
    app.wait_for("Reviewed today")?;
    assert!(app.screen().shows("Activity"), "Escape went back to Home");
    Ok(())
}

#[test]
fn the_home_row_shows_the_library_from_another_screen() -> Result<(), String> {
    let mut app = start();
    app.wait_for("Trash")?;
    app.press("Trash")?;
    app.wait_for("Trash is empty")?;
    app.press("role:treeitem[Home]")?;
    app.wait_for_gone("Trash is empty", std::time::Duration::from_secs(5))?;
    app.wait_for("Reviewed today")?;
    app.wait_for("Activity")?;
    // The search field names its chord on All cards, now that no sidebar row does.
    open_all_cards(&mut app)?;
    let chord = typr::components::sidebar::search_chord();
    assert!(!chord.is_empty(), "the library binds no search chord");
    app.wait_for("text:Search cards")?;
    app.wait_for(&format!("text:{chord}"))?;
    Ok(())
}

#[test]
fn the_trash_row_lists_a_trashed_card_and_restore_brings_it_back() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("trash");
    {
        let db = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
        let card = db.snapshot().unwrap().cards[0].id;
        db.apply(&typr_core::store::Command::TrashCard { id: card }, 1)
            .unwrap();
    }
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    in_the_real_window(&mut app)?;
    app.wait_for("Trash")?;
    assert!(
        !app.screen().shows("gato"),
        "a trashed card is not in the Inbox"
    );
    app.press("Trash")?;
    app.wait_for("gato")?;
    app.press("role:button[Restore]")?;
    app.wait_for("Trash is empty")?;
    app.press_key("escape")?;
    app.wait_for("Reviewed today")?;
    open_all_cards(&mut app)?;
    app.wait_for("role:button[gato]")?;
    Ok(())
}

#[test]
fn a_named_deck_is_created_and_selected() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("new-deck");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    in_the_real_window(&mut app)?;
    app.wait_for("role:button[New deck]")?;
    app.press("role:button[New deck]")?;
    app.type_text("text:Deck name", " Maths ")?;
    app.press_key("enter")?;
    app.wait_for("role:treeitem[Maths]")?;
    let reader = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
    let decks = reader.snapshot().unwrap().decks;
    assert!(
        decks
            .iter()
            .any(|d| d.name == "Maths" && d.parent.is_none()),
        "{decks:?}"
    );
    Ok(())
}

#[test]
fn escape_cancels_naming_a_deck() -> Result<(), String> {
    let mut app = start();
    app.wait_for("role:button[New deck]")?;
    app.press("role:button[New deck]")?;
    app.type_text("text:Deck name", "Spa")?;
    app.press_key("escape")?;
    app.wait_for_gone("text:Deck name", FIVE)?;
    assert_eq!(
        app.screen().count("text:Spa")?,
        0,
        "the name field is still up"
    );
    Ok(())
}

#[test]
fn a_new_card_from_the_inbox_skips_an_archived_first_deck() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = two_decks_on_disk("archived-first");
    let db = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
    // The snapshot lists decks by name, so Biology is its first deck.
    let first = db.snapshot().unwrap().decks[0].id;
    db.apply(
        &typr_core::store::Command::ArchiveDeck {
            id: first,
            archived: true,
        },
        0,
    )
    .unwrap();
    drop(db);
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    app.wait_for("Spanish")?;
    app.press_key("c")?;
    app.wait_for("Attach image…")?;
    let reader = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
    let snapshot = reader.snapshot().unwrap();
    let made = snapshot
        .cards
        .iter()
        .find(|card| card.markdown.is_empty())
        .expect("the new card");
    let deck = snapshot
        .decks
        .iter()
        .find(|deck| deck.id == made.deck)
        .unwrap();
    assert_eq!(deck.name, "Spanish");
    Ok(())
}

#[test]
fn a_forgotten_cards_relearning_step_comes_back_when_the_shell_wakes_the_session() {
    use typr::shell::wake_session;
    use typr_core::model::Grade;
    use typr_core::session::{Entry, Queue, Session};
    use typr_core::time::LEARNING_STEP_MS;
    let noon = 1_768_132_800_000;
    let mut session = Session::new(Queue::Due, vec![Entry::sides(1, ["front", "back"], 0)]);
    while session.hidden() > 0 {
        session.reveal();
    }
    session.grade(Grade::Forgot).expect("the grade is offered");
    session.sent(1);
    session.acknowledge(1, noon);
    assert!(session.current().is_none(), "the only card is waiting");
    assert!(!session.finished(), "a waiting card keeps the session open");

    let session = std::cell::RefCell::new(session);
    assert!(!wake_session(&session, noon + LEARNING_STEP_MS - 1));
    assert!(wake_session(&session, noon + LEARNING_STEP_MS));
    assert_eq!(session.borrow().current().map(|entry| entry.card), Some(1));
}

/// A library whose one card was reviewed long ago, so its prompt is due now and nothing is new.
fn due_library_on_disk(name: &str) -> std::path::PathBuf {
    let root = library_on_disk(name);
    let db = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
    let card = db.snapshot().unwrap().cards.first().expect("the card").id;
    db.apply(
        &typr_core::store::Command::Grade {
            card,
            key: "fwd".to_owned(),
            grade: typr_core::model::Grade::Remembered,
            duration_ms: None,
        },
        86_400_000,
    )
    .expect("a review that schedules the card");
    root
}

#[test]
fn review_due_opens_the_study_screen() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = due_library_on_disk("review-due");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    open_all_cards(&mut app)?;
    app.wait_for("role:button[Review due 1]")?;
    app.press("role:button[Review due 1]")?;
    app.wait_for("role:button[Show answer]")?;
    Ok(())
}

#[test]
fn review_offers_new_then_cram() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    // Nothing is due, so the one primary action offers the new card; it starts a session.
    let root = library_on_disk("review-new");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    open_all_cards(&mut app)?;
    app.wait_for("role:button[Review new 1]")?;
    assert_eq!(app.screen().count("text:/^Review due/")?, 0);
    assert_eq!(app.screen().count("role:button[Cram]")?, 0);
    app.press("role:button[Review new 1]")?;
    app.wait_for("role:button[Show answer]")?;
    Ok(())
}

#[test]
fn review_due_hides_the_new_offer() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = due_library_on_disk("review-due-only");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    open_all_cards(&mut app)?;
    app.wait_for("role:button[Review due 1]")?;
    assert_eq!(app.screen().count("text:/^Review new/")?, 0);
    Ok(())
}

#[test]
fn a_spent_new_card_cap_counts_no_new_reviews() -> Result<(), String> {
    use typr_core::model::{SettingKey, SettingValue};
    use typr_core::store::Command;
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    // One new card, and a cap that admits none of it today: nothing to review, so the primary
    // action is a cram.
    let root = library_on_disk("spent-cap");
    typr_core::store::Db::open(&root.join("typr.sqlite3"))
        .unwrap()
        .apply(
            &Command::SetSetting {
                key: SettingKey::NewPerDay,
                value: SettingValue::Number(0),
            },
            0,
        )
        .unwrap();
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    open_all_cards(&mut app)?;
    app.wait_for("role:button[Cram]")?;
    assert_eq!(app.screen().count("text:/^Review new/")?, 0);
    Ok(())
}

#[test]
fn an_empty_due_filter_offers_no_new_card_button() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    // One new card, nothing due.
    let root = library_on_disk("empty-due");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    app.wait_for("Due today")?;
    app.press("Due today")?;
    app.wait_for("Nothing is due. You're done for today")?;
    assert_eq!(app.screen().count("role:button[New card]")?, 0);
    Ok(())
}

/// Names a second top-level deck "Spanish" and waits for the sidebar to explain the refusal.
/// The caller holds the `ENV` turn.
fn name_a_duplicate_deck(name: &str) -> Result<Headless, String> {
    let root = library_on_disk(name);
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    in_the_real_window(&mut app)?;
    app.wait_for("role:button[New deck]")?;
    app.press("role:button[New deck]")?;
    app.type_text("text:Deck name", "Spanish")?;
    app.press_key("enter")?;
    app.wait_for(r#"a deck under that parent called "Spanish" already exists"#)?;
    Ok(app)
}

#[test]
fn a_duplicate_deck_name_is_explained_in_the_sidebar() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    name_a_duplicate_deck("duplicate")?;
    Ok(())
}

#[test]
fn a_refused_command_does_not_stop_the_library() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut app = name_a_duplicate_deck("refused")?;
    app.wait_for("Settings")?;
    app.press("Settings")?;
    app.wait_for("id:settings-modal")?;
    app.press("role:button[Library & Diagnostics]")?;
    app.wait_for("Slow commands")?;
    app.wait_for("Healthy")?;
    let stopped = app
        .screen()
        .texts()
        .iter()
        .any(|t| t.starts_with("The library work stopped"));
    assert!(!stopped, "a duplicate name is a refusal, not a stoppage");
    Ok(())
}

#[test]
fn a_snapshot_that_cannot_be_re_read_is_toasted_and_does_not_stop_the_library() -> Result<(), String>
{
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("reread");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    in_the_real_window(&mut app)?;
    app.wait_for("role:button[New deck]")?;
    // A card of a kind typr never wrote: the next snapshot refuses it, the worker keeps running.
    let other = rusqlite::Connection::open(root.join("typr.sqlite3")).unwrap();
    other
        .execute("UPDATE card SET kind = 'frozen'", [])
        .unwrap();
    app.press("role:button[New deck]")?;
    app.type_text("text:Deck name", " Maths ")?;
    app.press_key("enter")?;
    app.press("Settings")?;
    app.wait_for("id:settings-modal")?;
    app.press("role:button[Library & Diagnostics]")?;
    app.wait_for("text:/The library could not be re-read/")?;
    app.wait_for("Healthy")?;
    let stopped = "The library work stopped";
    assert!(
        app.wait_for(&format!("text:{stopped}")).is_err(),
        "the banner must not show"
    );
    Ok(())
}

#[test]
fn a_tile_delete_button_trashes_the_card_and_blocks_deck_delete_until_trash_is_emptied()
-> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("tile-delete-and-deck");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    in_the_real_window(&mut app)?;
    app.wait_for("role:treeitem[Spanish]")?;
    app.press("role:treeitem[Spanish]")?;
    app.press("role:button[Deck menu]")?;
    app.wait_for("role:menuitem[Delete deck (has 1 card)]")?;
    assert!(
        !app.screen()
            .enabled("role:menuitem[Delete deck (has 1 card)]")?
    );
    app.press_key("escape")?;
    app.wait_for_gone("role:menuitem[Delete deck (has 1 card)]", FIVE)?;

    app.press("role:button[Trash gato]")?;
    app.wait_for_gone("gato", std::time::Duration::from_secs(5))?;
    app.press("role:button[Deck menu]")?;
    app.wait_for("role:menuitem[Delete deck (has 1 card in Trash)]")?;
    assert!(
        !app.screen()
            .enabled("role:menuitem[Delete deck (has 1 card in Trash)]")?
    );
    app.press_key("escape")?;
    app.wait_for_gone("role:menuitem[Delete deck (has 1 card in Trash)]", FIVE)?;

    app.press("Trash")?;
    app.wait_for("Empty trash")?;
    app.press("Empty trash")?;
    app.press("role:button[Destroy]")?;
    app.wait_for("Trash is empty")?;

    app.press("role:treeitem[Spanish]")?;
    app.press("role:button[Deck menu]")?;
    app.wait_for("role:menuitem[Delete deck]")?;
    assert!(app.screen().enabled("role:menuitem[Delete deck]")?);
    app.press("role:menuitem[Delete deck]")?;
    app.wait_for_gone("role:treeitem[Spanish]", std::time::Duration::from_secs(5))?;
    app.wait_for("No cards yet")?;

    let reader = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
    assert!(reader.snapshot().unwrap().decks.is_empty());
    Ok(())
}

#[test]
fn deleting_an_empty_subdeck_returns_to_its_parent_deck() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = empty_library_on_disk("delete-subdeck");
    {
        let db = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
        let parent = db.snapshot().unwrap().decks[0].id;
        db.apply(
            &typr_core::store::Command::CreateDeck {
                parent: Some(parent),
                name: "Verbs".to_owned(),
            },
            0,
        )
        .unwrap();
    }
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    app.wait_for("role:treeitem[Spanish]")?;
    app.press("role:treeitem[Spanish]")?;
    app.press("role:button[Deck menu]")?;
    app.wait_for("role:menuitem[Delete deck (has 1 sub-deck)]")?;
    assert!(
        !app.screen()
            .enabled("role:menuitem[Delete deck (has 1 sub-deck)]")?
    );
    app.press_key("escape")?;
    app.wait_for_gone("role:menuitem[Delete deck (has 1 sub-deck)]", FIVE)?;
    // Pressing the parent folder folded its child; pressing it again opens it so Verbs shows.
    app.press("role:treeitem[Spanish]")?;
    app.wait_for("role:treeitem[Verbs]")?;

    app.press("role:treeitem[Verbs]")?;
    app.press("role:button[Deck menu]")?;
    app.wait_for("role:menuitem[Delete deck]")?;
    app.press("role:menuitem[Delete deck]")?;
    app.wait_for_gone("role:menuitem[Delete deck]", FIVE)?;
    app.wait_for_gone("role:treeitem[Verbs]", std::time::Duration::from_secs(5))?;
    // The parent is selected and, now empty, can be deleted too.
    app.press("role:button[Deck menu]")?;
    app.wait_for("role:menuitem[Delete deck]")?;
    assert!(
        app.screen().enabled("role:menuitem[Delete deck]")?,
        "parent deck is now empty and selected"
    );
    Ok(())
}

#[test]
fn deleting_a_card_from_the_editor_trashes_it_and_clears_its_draft() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("editor-delete");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    in_the_real_window(&mut app)?;
    open_all_cards(&mut app)?;
    app.wait_for("role:button[gato]")?;
    app.press("role:button[gato]")?;
    app.wait_for("Card source")?;
    app.type_text("label:Card source", "!")?;
    app.wait_for("Unsaved")?;
    app.press("role:button[More]")?;
    app.press("role:menuitem[Delete card]")?;
    app.wait_for_gone("Card source", std::time::Duration::from_secs(5))?;
    assert!(!app.screen().shows("Save this card before leaving?"));
    assert!(!app.screen().shows("gato"));

    app.press("Trash")?;
    app.wait_for("gato")?;
    app.press("role:button[Restore]")?;
    app.wait_for("Trash is empty")?;
    app.press_key("escape")?;
    app.wait_for("Reviewed today")?;
    open_all_cards(&mut app)?;
    app.wait_for("role:button[gato]")?;
    app.press("role:button[gato]")?;
    app.wait_for("Saved")?;
    assert!(!app.screen().shows("Unsaved"));
    Ok(())
}

#[test]
fn deleting_a_diagram_card_from_the_editor_trashes_it() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = diagram_on_disk("editor-delete-diagram");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    app.wait_for("role:treeitem[Biology]")?;
    app.press("role:treeitem[Biology]")?;
    app.wait_for("the cell")?;
    app.press("role:button[the cell]")?;
    app.wait_for("Clear the diagram…")?;
    app.press("role:button[More]")?;
    app.press("role:menuitem[Delete card]")?;
    app.wait_for_gone("Clear the diagram…", std::time::Duration::from_secs(5))?;
    app.wait_for("This deck is empty")?;
    let reader = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
    assert!(
        reader
            .snapshot()
            .unwrap()
            .cards
            .iter()
            .all(|card| card.trashed_at.is_some()),
        "the diagram card is in Trash"
    );
    Ok(())
}

const FIVE: std::time::Duration = std::time::Duration::from_secs(5);

/// Waits until the sidebar row `selector` is the one in force.
fn wait_selected(app: &mut Headless, selector: &str) -> Result<(), String> {
    app.wait_for(selector)?;
    for _ in 0..100 {
        if app.screen().selected(selector)? {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    Err(format!("{selector} never became the selected row"))
}

/// A library in a temporary folder: Spanish (one card) with an empty Verbs under it.
fn nested_on_disk(name: &str) -> std::path::PathBuf {
    let root = library_on_disk(name);
    let db = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
    let spanish = db.snapshot().unwrap().decks[0].id;
    db.apply(
        &typr_core::store::Command::CreateDeck {
            parent: Some(spanish),
            name: "Verbs".to_owned(),
        },
        0,
    )
    .unwrap();
    root
}

fn open_library(root: &std::path::Path) -> Headless {
    unsafe { std::env::set_var("TYPR_DATA_DIR", root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    in_the_real_window(&mut app).unwrap();
    app
}

fn open_desktop_library(root: &std::path::Path) -> Headless {
    unsafe { std::env::set_var("TYPR_DATA_DIR", root) };
    let mut config = EngineConfig::new(Root::of::<typr::shell::App>());
    config.environment.os = nsh_core::platform::Os::MacOs;
    config.environment.idiom = nsh_core::platform::Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    in_the_real_window(&mut app).unwrap();
    app
}

#[test]
fn hiding_the_sidebar_offers_show_sidebar() -> Result<(), String> {
    let mut app = start();
    app.wait_for("Jump to…")?;
    app.press("Hide sidebar")?;
    app.wait_for_gone("Jump to…", FIVE)?;
    app.wait_for("role:button[Show sidebar]")?;
    app.press("role:button[Show sidebar]")?;
    app.wait_for("Jump to…")?;
    Ok(())
}

#[test]
fn command_backslash_toggles_the_sidebar_on_any_screen() -> Result<(), String> {
    let mut app = start();
    app.wait_for("Trash")?;
    app.press("Trash")?;
    app.wait_for("Trash is empty")?;
    app.press_key("cmd+\\")?;
    app.wait_for_gone("Jump to…", FIVE)?;
    app.press_key("cmd+\\")?;
    app.wait_for("Jump to…")?;
    Ok(())
}

#[test]
fn renaming_a_deck_from_its_menu_renames_it() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut app = open_library(&library_on_disk("menu-rename"));
    app.wait_for("role:treeitem[Spanish]")?;
    app.press("role:treeitem[Spanish]")?;
    app.press("Deck actions")?;
    app.press("Rename")?;
    app.type_text("text:Spanish", "")?;
    for _ in "Spanish".chars() {
        app.press_key("backspace")?;
    }
    app.type_text("text:New name", "Español")?;
    app.press_key("enter")?;
    app.wait_for("role:treeitem[Español]")?;
    app.wait_for_gone("role:treeitem[Spanish]", FIVE)?;
    Ok(())
}

#[test]
fn a_sub_deck_from_the_menu_nests_under_its_parent() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut app = open_library(&library_on_disk("menu-subdeck"));
    app.wait_for("role:treeitem[Spanish]")?;
    app.press("role:treeitem[Spanish]")?;
    app.press("Deck actions")?;
    app.press("New sub-deck")?;
    app.type_text("text:Sub-deck name", "Verbs")?;
    app.press_key("enter")?;
    wait_selected(&mut app, "role:treeitem[Verbs]")?;
    let reader = typr_core::store::Db::open(
        &std::env::temp_dir()
            .join(format!("typr-shell-menu-subdeck-{}", std::process::id()))
            .join("typr.sqlite3"),
    )
    .unwrap();
    let decks = reader.snapshot().unwrap().decks;
    let spanish = decks.iter().find(|d| d.name == "Spanish").unwrap().id;
    assert!(
        decks
            .iter()
            .any(|d| d.name == "Verbs" && d.parent == Some(spanish))
    );
    Ok(())
}

#[test]
fn archiving_the_selected_deck_moves_to_its_parent_or_all_cards() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut app = open_library(&nested_on_disk("menu-archive"));
    app.wait_for("role:treeitem[Verbs]")?;
    app.press("role:treeitem[Verbs]")?;
    app.press("Deck actions")?;
    app.press("Archive")?;
    wait_selected(&mut app, "role:treeitem[Spanish]")?;
    app.press("Deck actions")?;
    app.press("Archive")?;
    wait_selected(&mut app, "role:treeitem[All cards]")?;
    Ok(())
}

#[test]
fn an_archived_deck_is_restored_from_the_archived_view() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut app = open_library(&library_on_disk("menu-restore"));
    app.wait_for("role:treeitem[Spanish]")?;
    app.press("role:treeitem[Spanish]")?;
    app.press("Deck actions")?;
    app.press("Archive")?;
    app.wait_for_gone("role:treeitem[Spanish]", FIVE)?;
    app.press("Archived")?;
    app.wait_for("Restore")?;
    app.press("Restore")?;
    app.wait_for("role:treeitem[Spanish]")?;
    Ok(())
}

#[test]
fn a_jump_to_command_from_another_screen_lands_in_the_library() -> Result<(), String> {
    let mut app = start();
    app.wait_for("Trash")?;
    app.press("Trash")?;
    app.wait_for("Trash is empty")?;
    app.press("Jump to…")?;
    app.wait_for(JUMP)?;
    app.type_text(JUMP, "Focus the search field")?;
    app.press_key("enter")?;
    app.wait_for_gone("Trash is empty", FIVE)?;
    app.wait_for("role:treeitem[Spanish]")?;
    Ok(())
}

#[test]
fn deleting_an_empty_deck_from_its_menu_selects_its_parent() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut app = open_library(&nested_on_disk("menu-delete"));
    app.wait_for("role:treeitem[Verbs]")?;
    app.press("role:treeitem[Verbs]")?;
    app.press("Deck actions")?;
    app.press("Delete")?;
    app.wait_for_gone("role:treeitem[Verbs]", FIVE)?;
    wait_selected(&mut app, "role:treeitem[Spanish]")?;
    Ok(())
}

#[test]
fn a_blocked_delete_from_the_menu_says_why() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut app = open_library(&library_on_disk("menu-blocked"));
    app.wait_for("role:treeitem[Spanish]")?;
    app.press("role:treeitem[Spanish]")?;
    // The header's menu states the reason in the label; only the sidebar's refusal is body text.
    app.wait_for("role:button[Deck menu]")?;
    assert_eq!(app.screen().count("text:Has 1 card")?, 0);
    app.press("Deck actions")?;
    app.press("role:menuitem[Delete]")?;
    app.wait_for("text:Has 1 card")?;
    Ok(())
}

#[test]
fn new_view_saves_the_current_scope() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut app = open_library(&library_on_disk("new-view"));
    app.wait_for("role:treeitem[Spanish]")?;
    app.press("role:treeitem[Spanish]")?;
    app.press("role:button[New view] >> nth=0")?;
    app.type_text("text:View name", "Mine")?;
    app.press_key("enter")?;
    wait_selected(&mut app, "role:treeitem[Mine]")?;
    Ok(())
}

#[test]
fn deleting_the_selected_view_selects_all_cards() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut app = open_library(&library_on_disk("delete-view"));
    app.wait_for("role:treeitem[Spanish]")?;
    app.press("role:button[New view] >> nth=0")?;
    app.type_text("text:View name", "Mine")?;
    app.press_key("enter")?;
    wait_selected(&mut app, "role:treeitem[Mine]")?;
    app.press("View actions")?;
    app.press("role:menuitem[Delete]")?;
    app.wait_for_gone("role:treeitem[Mine]", FIVE)?;
    wait_selected(&mut app, "role:treeitem[All cards]")?;
    Ok(())
}

const JUMP: &str = "Jump to a deck, card, or command…";

#[test]
fn command_k_jumps_to_a_deck() -> Result<(), String> {
    let mut app = start();
    app.wait_for("role:treeitem[Spanish]")?;
    app.press_key("cmd+k")?;
    app.wait_for(JUMP)?;
    app.type_text(JUMP, "Biology")?;
    app.press_key("enter")?;
    app.wait_for_gone(JUMP, FIVE)?;
    wait_selected(&mut app, "role:treeitem[Biology]")
}

#[test]
fn escape_closes_jump_to() -> Result<(), String> {
    let mut app = start();
    app.wait_for("role:treeitem[Spanish]")?;
    app.press_key("cmd+k")?;
    app.wait_for(JUMP)?;
    app.press_key("escape")?;
    app.wait_for_gone(JUMP, FIVE)
}

#[test]
fn jump_to_opens_a_card_in_the_editor() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut app = open_library(&library_on_disk("jump-card"));
    app.wait_for("Reviewed today")?;
    app.press_key("cmd+k")?;
    app.wait_for(JUMP)?;
    app.type_text(JUMP, "gato")?;
    app.press_key("enter")?;
    app.wait_for("Attach image…")?;
    Ok(())
}

/// Spanish with two cards, "hola" and "gato", so a search can tell them apart.
fn two_cards_on_disk(name: &str) -> std::path::PathBuf {
    let root = library_on_disk(name);
    let db = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
    let deck = db.snapshot().unwrap().decks[0].id;
    db.apply(
        &typr_core::store::Command::CreateCard {
            deck,
            markdown: "hola\n---\nhello".to_owned(),
        },
        0,
    )
    .unwrap();
    root
}

fn decks_on_disk(root: &std::path::Path) -> Vec<typr_core::model::Deck> {
    typr_core::store::Db::open(&root.join("typr.sqlite3"))
        .unwrap()
        .snapshot()
        .unwrap()
        .decks
}

/// Opens the library at `name` and selects the Spanish deck.
fn open_spanish(root: &std::path::Path) -> Result<Headless, String> {
    let mut app = open_library(root);
    app.wait_for("role:treeitem[Spanish]")?;
    app.press("role:treeitem[Spanish]")?;
    app.wait_for("role:button[Rename Spanish]")?;
    Ok(app)
}

#[test]
fn the_header_shows_the_deck_path() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut app = open_library(&nested_on_disk("header-path"));
    app.wait_for("role:treeitem[Spanish]")?;
    app.press("role:treeitem[Spanish]")?;
    // Pressing the parent folded its child; pressing it again opens it so Verbs shows.
    app.press("role:treeitem[Spanish]")?;
    app.wait_for("role:treeitem[Verbs]")?;
    app.press("role:treeitem[Verbs]")?;
    app.wait_for("role:button[Home]")?;
    app.wait_for("role:button[Spanish]")?;
    assert_eq!(app.screen().count("text:›")?, 0);
    app.press("role:button[Home]")?;
    wait_selected(&mut app, "role:treeitem[Home]")?;
    Ok(())
}

#[test]
fn renaming_the_title_saves_on_enter() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("title-rename");
    let mut app = open_spanish(&root)?;
    app.press("role:button[Rename Spanish]")?;
    app.wait_for("label:Deck title")?;
    for _ in "Spanish".chars() {
        app.press_key("backspace")?;
    }
    app.type_text("label:Deck title", "Español")?;
    app.press_key("enter")?;
    app.wait_for("role:button[Rename Español]")?;
    app.wait_for("role:treeitem[Español]")?;
    assert_eq!(decks_on_disk(&root)[0].name, "Español");
    Ok(())
}

#[test]
fn an_empty_or_taken_title_is_refused() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = two_decks_on_disk("title-refused");
    let mut app = open_library(&root);
    app.wait_for("role:treeitem[Biology]")?;
    app.press("role:treeitem[Biology]")?;
    app.press("role:button[Rename Biology]")?;
    app.wait_for("label:Deck title")?;
    for _ in "Biology".chars() {
        app.press_key("backspace")?;
    }
    app.type_text("label:Deck title", "Spanish")?;
    app.press_key("enter")?;
    app.wait_for(r#"a deck under that parent called "Spanish" already exists"#)?;
    app.wait_for("role:button[Rename Biology]")?;

    app.press("role:button[Rename Biology]")?;
    app.wait_for("label:Deck title")?;
    for _ in "Biology".chars() {
        app.press_key("backspace")?;
    }
    app.press_key("enter")?;
    app.wait_for("A deck needs a name")?;
    app.wait_for("role:button[Rename Biology]")?;
    assert!(decks_on_disk(&root).iter().any(|d| d.name == "Biology"));
    Ok(())
}

#[test]
fn escape_cancels_the_title_edit() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("title-escape");
    let mut app = open_spanish(&root)?;
    app.press("role:button[Rename Spanish]")?;
    app.wait_for("label:Deck title")?;
    app.type_text("label:Deck title", "x")?;
    app.press_key("escape")?;
    // Back to the title, and still on the deck rather than Home.
    app.wait_for("role:button[Rename Spanish]")?;
    std::thread::sleep(std::time::Duration::from_millis(300));
    app.settle();
    assert_eq!(decks_on_disk(&root)[0].name, "Spanish");
    assert!(app.screen().matches("role:button[Rename Spanish]")?);
    Ok(())
}

/// The header over a snapshot that changes under it every 50 ms, as a store refresh would.
#[component]
fn RefreshingHeader() -> impl IntoElement {
    typr::ui::tokens::install();
    let snapshot = signal(fixture());
    let refreshes = signal(0_u32);
    set_interval(std::time::Duration::from_millis(50), move || {
        refreshes.update(|n| *n += 1);
        snapshot.update(|s| s.decks[0].reverse = Some(refreshes.get_untracked().is_multiple_of(2)));
    });
    let key = computed(|| Some(SharedString::from("deck:1")));
    view()
        .child(text(move || format!("refreshes {}", refreshes.get())))
        .child(typr::components::deck_header::deck_header(
            snapshot,
            computed(|| 0),
            signal(None),
            key,
            signal(typr::scope::filter::Filter::for_scope(
                &fixture(),
                Some("deck:1"),
            )),
            computed(|| typr_core::model::ViewMode::Grid),
            computed(|| false),
            component_ref::<typr::ui::input::Input>(),
            signal(false),
            |_| {},
            |_| {},
        ))
}

#[test]
fn a_refresh_keeps_the_title_field() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<RefreshingHeader>())).unwrap();
    app.wait_for("role:button[Rename Spanish]")?;
    app.press("role:button[Rename Spanish]")?;
    app.wait_for("label:Deck title")?;
    app.type_text("label:Deck title", "ish")?;
    // Wait for refreshes after the typing, then look for the field and what was typed.
    app.wait_for("text:/^refreshes (1[0-9]|[2-9][0-9])/")?;
    assert!(
        app.screen().matches("label:Deck title")?,
        "the field survived"
    );
    assert_eq!(
        app.screen().input_text("label:Deck title")?,
        Some("Spanishish")
    );
    Ok(())
}

#[test]
fn the_reverse_choice_is_stored_from_the_deck_menu() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("menu-reverse");
    let mut app = open_spanish(&root)?;
    app.press("role:button[Deck menu]")?;
    app.press("Reverse cards: On")?;
    for _ in 0..40 {
        if decks_on_disk(&root)[0].reverse == Some(true) {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    Err("the deck did not take the reverse choice".into())
}

#[test]
fn x_crams_the_filtered_cards() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = two_cards_on_disk("cram-filtered");
    let mut app = open_library(&root);
    open_all_cards(&mut app)?;
    app.wait_for("gato")?;
    app.type_text("text:/^Search cards/", "hola")?;
    app.wait_for_gone("gato", std::time::Duration::from_secs(5))?;
    // Leave the field so the key is not typed into it: open the card and come back, which keeps
    // the search. Then cram.
    app.press("role:button[hola]")?;
    app.wait_for("Attach image…")?;
    app.press_key("escape")?;
    app.wait_for("role:button[hola]")?;
    assert_eq!(app.screen().input_text("text:/^hola/")?, Some("hola"));
    app.press_key("x")?;
    app.wait_for("role:button[Show answer]")?;
    assert!(app.screen().shows("hola"));
    assert!(!app.screen().shows("gato"), "the search kept only hola");
    Ok(())
}

#[test]
fn saving_a_cram_as_a_view() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = two_cards_on_disk("cram-save-view");
    let mut app = open_library(&root);
    open_all_cards(&mut app)?;
    app.wait_for("gato")?;
    app.press_key("x")?;
    for _ in 0..2 {
        app.wait_for("role:button[Show answer]")?;
        app.press_key("space")?;
        app.press_key("j")?;
    }
    app.wait_for("text:You're done!")?;
    assert!(
        !app.screen().shows("Exam drill"),
        "a cram alone makes no view"
    );
    app.press("role:button[Save as view…]")?;
    app.type_text("text:/^View name/", "Exam drill")?;
    app.press("role:button[Save]")?;
    app.wait_for("Saved view Exam drill")?;
    app.wait_for("Saved as Exam drill")?;
    assert_eq!(app.screen().count("role:button[Save as view…]")?, 0);
    app.press("role:button[Back to library]")?;
    app.wait_for("Exam drill")?;
    app.press("Exam drill")?;
    app.wait_for("role:button[gato]")?;
    app.wait_for("role:button[hola]")?;
    Ok(())
}

#[test]
fn the_summary_counts_what_is_due_after_the_last_grade() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = due_library_on_disk("summary-due-now");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    open_all_cards(&mut app)?;
    app.wait_for("role:button[Review due 1]")?;
    app.press("role:button[Review due 1]")?;
    app.wait_for("role:button[Show answer]")?;
    app.press_key("space")?;
    app.press_key("j")?;
    app.wait_for("text:You're done!")?;
    app.wait_for("text:/0 due now/")?;
    Ok(())
}

#[test]
fn the_summary_of_an_inbox_session_offers_no_cram() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = due_library_on_disk("summary-no-cram");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    app.wait_for("Due today")?;
    app.press("Due today")?;
    app.press_key("s")?;
    app.wait_for("role:button[Show answer]")?;
    app.press_key("space")?;
    app.press_key("j")?;
    app.wait_for("text:You're done!")?;
    assert_eq!(app.screen().count("role:button[Cram]")?, 0);
    Ok(())
}

#[test]
fn a_cram_answer_writes_no_review() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = two_cards_on_disk("cram-writes-nothing");
    let before = cards_on_disk(&root);
    let mut app = open_library(&root);
    open_all_cards(&mut app)?;
    app.wait_for("gato")?;
    app.press_key("x")?;
    app.wait_for("role:button[Show answer]")?;
    app.press_key("space")?;
    app.press_key("j")?;
    app.wait_for("role:button[Show answer]")?;
    app.press_key("space")?;
    app.press_key("f")?;
    app.press_key("escape")?;
    app.wait_for("role:button[gato]")?;
    let reader = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
    for card in cards_on_disk(&root) {
        assert_eq!(reader.review_count(card.id).unwrap(), 0, "no review row");
        let was = before.iter().find(|c| c.id == card.id).unwrap();
        assert_eq!(card.due_at, was.due_at, "the schedule did not move");
    }
    Ok(())
}

#[test]
fn a_session_hides_the_sidebar() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = due_library_on_disk("session-hides-sidebar");
    let mut app = open_library(&root);
    open_all_cards(&mut app)?;
    app.wait_for("role:button[Review due 1]")?;
    assert_eq!(app.screen().count("id:faux-unhide-sidebar")?, 0);
    app.press("role:button[Review due 1]")?;
    app.wait_for("role:button[Show answer]")?;
    app.wait_for("id:faux-unhide-sidebar")?;
    Ok(())
}

#[test]
fn leaving_restores_the_sidebar() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = due_library_on_disk("leaving-restores-sidebar");
    // Open before the session: open after it.
    let mut app = open_library(&root);
    open_all_cards(&mut app)?;
    app.wait_for("role:button[Review due 1]")?;
    app.press("role:button[Review due 1]")?;
    app.wait_for("id:faux-unhide-sidebar")?;
    app.press_key("escape")?;
    app.wait_for_gone("id:faux-unhide-sidebar", FIVE)?;
    app.wait_for("role:button[Review due 1]")?;
    // Closed before the session: closed after it.
    app.press("Hide sidebar")?;
    app.wait_for("id:faux-unhide-sidebar")?;
    app.press_key("s")?;
    app.wait_for("role:button[Show answer]")?;
    app.press_key("escape")?;
    app.wait_for("role:button[gato]")?;
    app.wait_for("id:faux-unhide-sidebar")?;
    Ok(())
}

#[test]
fn leaving_a_session_for_settings_restores_the_sidebar() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = due_library_on_disk("settings-restores-sidebar");
    let mut app = open_library(&root);
    open_all_cards(&mut app)?;
    app.wait_for("role:button[Review due 1]")?;
    app.press("role:button[Review due 1]")?;
    app.wait_for("id:faux-unhide-sidebar")?;
    // Opening Settings from a Study session overlays it without leaving the session; closing
    // Settings returns to the session, and leaving the session restores the sidebar.
    app.press("id:review-menu")?;
    app.press("text:Settings")?;
    app.wait_for("id:settings-modal")?;
    app.wait_for("Theme")?;
    app.wait_for("id:faux-unhide-sidebar")?;
    app.press("role:button[Close settings]")?;
    app.wait_for_gone("id:settings-modal", FIVE)?;
    app.wait_for("role:button[Show answer]")?;
    app.press_key("escape")?;
    app.wait_for_gone("id:faux-unhide-sidebar", FIVE)?;
    app.wait_for("role:button[gato]")?;
    Ok(())
}

#[test]
fn edit_card_opens_the_editor_on_that_card() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = due_library_on_disk("session-edit-card");
    let mut app = open_library(&root);
    open_all_cards(&mut app)?;
    app.wait_for("role:button[Review due 1]")?;
    app.press("role:button[Review due 1]")?;
    app.wait_for("role:button[Show answer]")?;
    app.press("id:review-menu")?;
    app.press("text:Edit card")?;
    app.wait_for_gone("role:button[Show answer]", FIVE)?;
    app.wait_for("gato")?;
    // The session ended, so the sidebar is back.
    app.wait_for_gone("id:faux-unhide-sidebar", FIVE)?;
    Ok(())
}

#[test]
fn reset_history_asks_then_resets() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    // The card was graded once before the app opens, so its log holds one review.
    let root = due_library_on_disk("session-reset-history");
    let reviews = |root: &std::path::Path| {
        let db = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
        let card = db.snapshot().unwrap().cards.first().expect("the card").id;
        db.review_count(card).unwrap()
    };
    assert_eq!(reviews(&root), 1);
    let mut app = open_library(&root);
    open_all_cards(&mut app)?;
    app.wait_for("role:button[Review due 1]")?;
    app.press("role:button[Review due 1]")?;
    app.wait_for("role:button[Show answer]")?;
    app.press("id:review-menu")?;
    app.press("text:Reset history")?;
    app.wait_for("Reset this card's history?")?;
    app.press("role:button[Cancel]")?;
    app.wait_for_gone("Reset this card's history?", FIVE)?;
    assert_eq!(reviews(&root), 1, "Cancel leaves the log");
    app.press("id:review-menu")?;
    app.press("text:Reset history")?;
    app.wait_for("Reset this card's history?")?;
    app.press("role:button[Reset]")?;
    for _ in 0..60 {
        if reviews(&root) == 0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert_eq!(reviews(&root), 0, "Reset empties the log");
    Ok(())
}

#[test]
fn a_cram_offers_no_reset_history() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = two_cards_on_disk("cram-no-reset");
    let mut app = open_library(&root);
    open_all_cards(&mut app)?;
    app.wait_for("gato")?;
    app.press_key("x")?;
    app.wait_for("role:button[Show answer]")?;
    app.press("id:review-menu")?;
    app.wait_for("Shuffle queue")?;
    assert!(app.screen().shows("Edit card"));
    assert!(!app.screen().shows("Reset history"));
    Ok(())
}

#[test]
fn the_view_switch_persists_on_a_deck() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("view-persists");
    let mut app = open_spanish(&root)?;
    app.press("role:button[Notebook]")?;
    for _ in 0..40 {
        if decks_on_disk(&root)[0].view == typr_core::model::ViewMode::Notebook {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert_eq!(
        decks_on_disk(&root)[0].view,
        typr_core::model::ViewMode::Notebook
    );
    drop(app);
    let mut again = open_spanish(&root)?;
    again.wait_for("role:button[Notebook]")?;
    Ok(())
}

#[test]
fn a_scope_view_is_not_stored() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("scope-view");
    let mut app = open_library(&root);
    open_all_cards(&mut app)?;
    app.wait_for("role:button[Notebook]")?;
    app.press("role:button[Notebook]")?;
    std::thread::sleep(std::time::Duration::from_millis(400));
    assert!(
        decks_on_disk(&root)
            .iter()
            .all(|d| d.view == typr_core::model::ViewMode::Grid),
        "Home's layout lives in memory only"
    );
    Ok(())
}

#[test]
fn the_deck_menu_blocks_delete_with_cards() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("menu-blocks");
    let mut app = open_spanish(&root)?;
    app.press("role:button[Deck menu]")?;
    app.wait_for("role:menuitem[Delete deck (has 1 card)]")?;
    assert!(
        !app.screen()
            .enabled("role:menuitem[Delete deck (has 1 card)]")?
    );
    assert!(
        app.press("role:menuitem[Delete deck (has 1 card)]")
            .is_err()
    );
    assert_eq!(decks_on_disk(&root).len(), 1);
    Ok(())
}

/// A Spanish deck of three cards, made at 1s, 2s and 3s, so Home reads them newest first. alfa has
/// been reviewed (so it has a due date) and is pinned; beta carries the tag `verbs`.
fn filter_on_disk(name: &str) -> std::path::PathBuf {
    use typr_core::store::Command;
    let root = library_on_disk(name);
    let db = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
    let deck = db.snapshot().unwrap().decks[0].id;
    let mut made = Vec::new();
    for (at, markdown) in [
        (1_000, "alfa\n---\na"),
        (2_000, "beta\n---\nb"),
        (3_000, "gamma\n---\nc"),
    ] {
        let command = Command::CreateCard {
            deck,
            markdown: markdown.to_owned(),
        };
        match db.apply(&command, at) {
            Ok(typr_core::store::Outcome::Card(id)) => made.push(id),
            other => panic!("card: {other:?}"),
        }
    }
    let snapshot = db.snapshot().unwrap();
    let id_of = |preview: &str| {
        snapshot
            .cards
            .iter()
            .find(|c| c.preview.starts_with(preview))
            .unwrap()
            .id
    };
    let (alfa, beta) = (id_of("alfa"), id_of("beta"));
    // New cards all sit at position 0; number the deck so Deck order has an order to reverse.
    for (at, name) in ["alfa", "beta", "gamma"].into_iter().enumerate() {
        let card = id_of(name);
        db.apply(
            &Command::MoveCardTo {
                card,
                position: at as u32 + 1,
            },
            4_000,
        )
        .unwrap();
    }
    db.apply(
        &Command::SetPinned {
            card: alfa,
            pinned: true,
        },
        4_000,
    )
    .unwrap();
    db.apply(
        &Command::SetTags {
            card: beta,
            tags: vec!["verbs".to_owned()],
        },
        4_000,
    )
    .unwrap();
    // Reviewed on different days, so Due date reads beta, then gamma: the reverse of the default.
    for (card, at) in [
        (alfa, 86_400_000),
        (beta, 86_400_000),
        (id_of("gamma"), 172_800_000),
    ] {
        let grade = Command::Grade {
            card,
            key: "fwd".to_owned(),
            grade: typr_core::model::Grade::Remembered,
            duration_ms: None,
        };
        db.apply(&grade, at).unwrap();
    }
    root
}

/// The names in the order they are drawn on screen: top to bottom, then left to right.
fn drawn_order(app: &Headless, names: &[&str]) -> Vec<String> {
    let mut found: Vec<(i64, i64, String)> = names
        .iter()
        .filter_map(|name| {
            let at = app.screen().layout(&format!("text:{name}")).ok()??.bounds;
            Some((
                at.origin.y.0 as i64,
                at.origin.x.0 as i64,
                (*name).to_owned(),
            ))
        })
        .collect();
    found.sort();
    found.into_iter().map(|(_, _, name)| name).collect()
}

fn open_filter(app: &mut Headless) -> Result<(), String> {
    app.press("role:button[Filter & Sort]")?;
    app.wait_for("Pinned only")
}

#[test]
fn sorting_by_due_reorders_the_grid() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut app = open_library(&filter_on_disk("filter-due"));
    open_all_cards(&mut app)?;
    app.wait_for("gamma")?;
    let names = ["alfa", "beta", "gamma"];
    // All cards opens on the latest edit; alfa is pinned and so first.
    assert_eq!(drawn_order(&app, &names), ["alfa", "gamma", "beta"]);
    open_filter(&mut app)?;
    app.press("role:button[Due date]")?;
    app.press_key("escape")?;
    // alfa stays first (pinned); beta falls due before gamma, which the default order had reversed.
    for _ in 0..40 {
        if drawn_order(&app, &names) == ["alfa", "beta", "gamma"] {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    Err(format!("{:?}", drawn_order(&app, &names)))
}

#[test]
fn the_direction_toggle_flips_the_order() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut app = open_library(&filter_on_disk("filter-dir"));
    open_all_cards(&mut app)?;
    app.wait_for("gamma")?;
    open_filter(&mut app)?;
    app.press("role:button[Deck order]")?;
    app.press("role:button[Descending]")?;
    app.press_key("escape")?;
    // Pinned cards still lead; the rest run in reverse deck order.
    let names = ["alfa", "beta", "gamma"];
    for _ in 0..40 {
        if drawn_order(&app, &names) == ["alfa", "gamma", "beta"] {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    Err(format!("{:?}", drawn_order(&app, &names)))
}

#[test]
fn pinned_only_hides_unpinned() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut app = open_library(&filter_on_disk("filter-pinned"));
    open_all_cards(&mut app)?;
    app.wait_for("gamma")?;
    open_filter(&mut app)?;
    app.press("role:button[Pinned only]")?;
    app.wait_for_gone("gamma", FIVE)?;
    assert!(app.screen().shows("alfa"));
    assert!(!app.screen().shows("beta"));
    Ok(())
}

#[test]
fn a_tag_chip_filters_and_unfilters() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut app = open_library(&filter_on_disk("filter-tag"));
    open_all_cards(&mut app)?;
    app.wait_for("gamma")?;
    open_filter(&mut app)?;
    app.press("role:button[verbs] >> nth=0")?;
    app.wait_for_gone("gamma", FIVE)?;
    assert!(app.screen().shows("beta"));
    assert!(!app.screen().shows("alfa"));
    app.press("role:button[verbs] >> nth=0")?;
    app.wait_for("gamma")?;
    assert!(app.screen().shows("alfa"));
    Ok(())
}

#[test]
fn save_as_view_stores_the_whole_filter() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = filter_on_disk("filter-save");
    let mut app = open_library(&root);
    app.wait_for("role:treeitem[Spanish]")?;
    app.press("role:treeitem[Spanish]")?;
    app.wait_for("role:button[Rename Spanish]")?;
    open_filter(&mut app)?;
    app.press("role:button[Created]")?;
    app.press("role:button[Pinned only]")?;
    app.press("role:button[verbs] >> nth=0")?;
    app.press("role:button[Save as view…]")?;
    app.type_text("text:View name", "Mine")?;
    app.press_key("enter")?;
    wait_selected(&mut app, "role:treeitem[Mine]")?;
    let views = typr_core::store::Db::open(&root.join("typr.sqlite3"))
        .unwrap()
        .snapshot()
        .unwrap()
        .views;
    let spec = &views[0].spec;
    assert_eq!(spec.sort, typr_core::model::Sort::Created);
    assert_eq!(spec.tags, ["verbs"]);
    assert!(spec.pinned_only);
    assert_eq!(spec.deck, Some(decks_on_disk(&root)[0].id));
    Ok(())
}

#[test]
fn reset_filter_restores_the_scope_default() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut app = open_library(&filter_on_disk("filter-reset"));
    open_all_cards(&mut app)?;
    app.wait_for("gamma")?;
    open_filter(&mut app)?;
    app.press("role:button[Pinned only]")?;
    app.wait_for_gone("gamma", FIVE)?;
    app.press("role:button[Reset filter]")?;
    app.wait_for("gamma")?;
    assert!(app.screen().shows("beta"));
    assert!(!app.screen().enabled("role:button[Reset filter]")?);
    Ok(())
}

#[test]
fn switching_decks_clears_the_search() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut app = open_library(&two_decks_on_disk("filter-decks"));
    app.wait_for("role:treeitem[Spanish]")?;
    app.press("role:treeitem[Spanish]")?;
    app.wait_for("gato")?;
    app.type_text("text:/^Search cards/", "zzz")?;
    app.wait_for_gone("gato", FIVE)?;
    app.press("role:treeitem[Biology]")?;
    app.wait_for("perro")?;
    assert_eq!(app.screen().input_text("text:/^Search cards/")?, Some(""));
    Ok(())
}

#[test]
fn child_decks_open_on_press() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut app = open_library(&nested_on_disk("child-open"));
    app.wait_for("role:treeitem[Spanish]")?;
    app.press("role:treeitem[Spanish]")?;
    app.wait_for("role:button[Open Verbs]")?;
    app.press("role:button[Open Verbs]")?;
    // Verbs is empty, and Spanish's own card is no longer shown.
    app.wait_for("This deck is empty")?;
    app.wait_for_gone("gato", FIVE)?;
    app.wait_for("role:button[Home]")?;
    app.wait_for("role:button[Spanish]")?;
    assert_eq!(app.screen().count("text:›")?, 0);
    Ok(())
}

#[test]
fn an_archived_child_is_not_shown() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = nested_on_disk("child-archived");
    let db = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
    let verbs = db
        .snapshot()
        .unwrap()
        .decks
        .iter()
        .find(|d| d.name == "Verbs")
        .unwrap()
        .id;
    db.apply(
        &typr_core::store::Command::ArchiveDeck {
            id: verbs,
            archived: true,
        },
        0,
    )
    .unwrap();
    let mut app = open_library(&root);
    app.wait_for("role:treeitem[Spanish]")?;
    app.press("role:treeitem[Spanish]")?;
    app.wait_for("gato")?;
    assert_eq!(app.screen().count("role:button[Open Verbs]")?, 0);
    Ok(())
}

#[test]
fn a_filtered_empty_deck_offers_reset() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut app = open_library(&filter_on_disk("child-reset"));
    open_all_cards(&mut app)?;
    app.wait_for("gamma")?;
    app.type_text("text:/^Search cards/", "zzz")?;
    app.wait_for("No cards match this filter")?;
    app.press("role:button[Reset filter]")?;
    app.wait_for("gamma")?;
    assert_eq!(app.screen().input_text("text:/^Search cards/")?, Some(""));
    Ok(())
}

#[test]
fn an_empty_deck_offers_new_card() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = empty_library_on_disk("child-empty");
    let mut app = open_library(&root);
    app.wait_for("role:treeitem[Spanish]")?;
    app.press("role:treeitem[Spanish]")?;
    app.wait_for("This deck is empty")?;
    // The header's button is first; the empty state's is the second.
    app.press("role:button[New card] >> nth=1")?;
    app.wait_for("Attach image…")?;
    let reader = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
    assert_eq!(reader.snapshot().unwrap().cards.len(), 1);
    Ok(())
}

#[test]
fn archived_cards_and_decks_restore() -> Result<(), String> {
    use typr_core::store::Command;
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = nested_on_disk("archived-restore");
    let db = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
    let snapshot = db.snapshot().unwrap();
    let verbs = snapshot
        .decks
        .iter()
        .find(|d| d.name == "Verbs")
        .unwrap()
        .id;
    let card = snapshot.cards[0].id;
    // A scheduled card, so a restore that reset its due date would show.
    db.apply(
        &Command::Grade {
            card,
            key: "fwd".to_owned(),
            grade: typr_core::model::Grade::Remembered,
            duration_ms: None,
        },
        86_400_000,
    )
    .unwrap();
    let scheduled = db.snapshot().unwrap().cards[0].due_at;
    assert!(scheduled.is_some());
    db.apply(
        &Command::ArchiveDeck {
            id: verbs,
            archived: true,
        },
        0,
    )
    .unwrap();
    db.apply(
        &Command::ArchiveCard {
            id: card,
            archived: true,
        },
        0,
    )
    .unwrap();
    let mut app = open_library(&root);
    app.wait_for("Archived")?;
    app.press("Archived")?;
    app.wait_for("role:button[Restore] >> nth=1")?;
    assert_eq!(app.screen().count("role:button[Restore]")?, 2);
    app.press("role:button[Restore] >> nth=0")?;
    app.wait_for_gone("role:button[Restore] >> nth=1", FIVE)?;
    app.press("role:button[Restore] >> nth=0")?;
    app.wait_for("Nothing is archived")?;
    let after = db.snapshot().unwrap();
    assert!(after.decks.iter().all(|d| !d.archived));
    assert!(!after.cards[0].archived);
    // An archived card's summary hides its due date, so it is read once the card is live again.
    assert_eq!(after.cards[0].due_at, scheduled);
    Ok(())
}

fn cards_on_disk(root: &std::path::Path) -> Vec<typr_core::model::CardSummary> {
    typr_core::store::Db::open(&root.join("typr.sqlite3"))
        .unwrap()
        .snapshot()
        .unwrap()
        .cards
}

#[test]
fn a_tile_toggle_sets_the_cards_reverse_and_not_the_decks() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("tile-reverse");
    let mut app = open_spanish(&root)?;
    app.wait_for("gato")?;
    app.press("Ask both ways")?;
    for _ in 0..40 {
        if cards_on_disk(&root)[0].reverse == Some(true) {
            assert_eq!(decks_on_disk(&root)[0].reverse, None);
            app.wait_for("id:tile-both-ways")?;
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    Err("the card did not take the reverse choice".into())
}

#[test]
fn pin_from_the_tile() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("tile-pin");
    let mut app = open_spanish(&root)?;
    app.wait_for("gato")?;
    app.press("role:button[Pin gato]")?;
    for _ in 0..40 {
        if cards_on_disk(&root)[0].pinned {
            app.wait_for("role:button[Unpin gato]")?;
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    Err("the card was not pinned".into())
}

/// How many of `names` share the first row of the grid.
fn first_row(app: &Headless, names: &[&str]) -> usize {
    let ys: Vec<i64> = names
        .iter()
        .filter_map(|name| {
            let at = app.screen().layout(&format!("text:{name}")).ok()??.bounds;
            Some(at.origin.y.0 as i64)
        })
        .collect();
    let top = ys.iter().min().copied().unwrap_or_default();
    ys.iter().filter(|y| **y == top).count()
}

#[test]
fn grid_columns_follow_the_sidebar() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut app = open_library(&filter_on_disk("columns-sidebar"));
    open_all_cards(&mut app)?;
    let names = ["alfa", "beta", "gamma", "gato"];
    app.wait_for("gamma")?;
    let open = first_row(&app, &names);
    app.press("Hide sidebar")?;
    app.wait_for_gone("Jump to…", FIVE)?;
    for _ in 0..40 {
        if first_row(&app, &names) > open {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    Err(format!(
        "{} per row with the sidebar open, {} with it hidden",
        open,
        first_row(&app, &names)
    ))
}

#[test]
fn arrow_keys_follow_grid_order() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut app = open_library(&filter_on_disk("arrows-order"));
    open_all_cards(&mut app)?;
    let names = ["alfa", "beta", "gamma", "gato"];
    app.wait_for("gamma")?;
    // alfa is pinned and gamma the latest edit: the drawn order is not the order the cards were made
    // in (gato, alfa, beta, gamma), so a keyboard that walked by id would fail below.
    let drawn = drawn_order(&app, &names);
    assert_eq!(drawn, ["alfa", "gamma", "beta", "gato"]);
    // Each Down moves the ring one card along the drawn order; Enter opens the card it holds.
    for name in drawn {
        app.press_key("down")?;
        app.press_key("enter")?;
        app.wait_for("Attach image…")?;
        app.wait_for(&format!("text:{name}"))?;
        app.press_key("escape")?;
        app.wait_for_gone("Attach image…", FIVE)?;
    }
    Ok(())
}

#[test]
fn switching_views_keeps_the_selected_card() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut app = open_library(&filter_on_disk("list-keeps"));
    open_all_cards(&mut app)?;
    app.wait_for("gamma")?;
    app.press_key("down")?;
    app.press_key("down")?;
    app.press("role:button[Table]")?;
    app.wait_for("text:Status / Due")?;
    // Down again moves from the card chosen in the grid (gamma, second) to the third: beta.
    app.press_key("down")?;
    app.press_key("enter")?;
    app.wait_for("Attach image…")?;
    app.wait_for("text:beta")?;
    Ok(())
}

/// Two cards in one deck, numbered so the Column view reads alfa first; alfa's second side repeats
/// a word the find row can count.
fn column_on_disk(name: &str) -> std::path::PathBuf {
    use typr_core::store::{Command, Db, Outcome};
    let root = library_on_disk(name);
    let db = Db::open(&root.join("typr.sqlite3")).unwrap();
    let deck = db.snapshot().unwrap().decks[0].id;
    for (at, markdown) in [(1, "alfa\n---\nCanción y canción"), (2, "beta\n---\ndos")] {
        match db.apply(
            &Command::CreateCard {
                deck,
                markdown: markdown.to_owned(),
            },
            1_000,
        ) {
            Ok(Outcome::Card(card)) => {
                let moved = Command::MoveCardTo { card, position: at };
                db.apply(&moved, 1_000).unwrap();
            }
            other => panic!("card: {other:?}"),
        }
    }
    root
}

#[test]
fn a_notebook_card_edits_in_place() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut app = open_library(&column_on_disk("notebook-inline"));
    open_all_cards(&mut app)?;
    app.wait_for("role:button[Notebook]")?;
    app.press("role:button[Notebook]")?;
    app.wait_for("text:dos")?;
    assert_eq!(app.screen().count("label:Card source")?, 0);
    app.press("role:button[Edit] >> nth=0")?;
    app.wait_for("label:Card source")?;
    // The other note still renders its text.
    app.wait_for("text:dos")?;
    Ok(())
}

// Final review C1: the modal over Column must not take the Column card's stored draft.
// R7: an inline editor has no leave guard, so Escape never asks.
#[test]
fn a_modal_over_the_notebook_closes_on_escape_and_takes_no_draft() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut app = open_library(&column_on_disk("notebook-modal"));
    open_all_cards(&mut app)?;
    app.wait_for("role:button[Notebook]")?;
    app.press("role:button[Notebook]")?;
    app.wait_for("text:dos")?;
    app.press("role:button[Edit] >> nth=0")?;
    app.wait_for("label:Card source")?;
    app.type_text("label:Card source", "LEAKED")?;
    app.wait_for("Unsaved")?;
    std::thread::sleep(std::time::Duration::from_millis(400));
    app.press("role:button[New card] >> nth=0")?;
    app.wait_for("role:button[Close]")?;
    std::thread::sleep(std::time::Duration::from_millis(600));
    app.press("role:button[Expand] >> nth=0")?;
    app.wait_for("role:button[Shrink]")?;
    std::thread::sleep(std::time::Duration::from_millis(400));
    app.settle();
    let texts = app.screen().texts();
    assert!(
        !texts.iter().any(|t| t.contains("LEAKED")),
        "the new card shows the note's draft: {texts:?}"
    );
    app.press("role:button[Shrink]")?;
    app.wait_for("role:button[Expand]")?;
    std::thread::sleep(std::time::Duration::from_millis(400));
    app.press_key("escape")?;
    app.wait_for_gone("role:button[Close]", FIVE)?;
    Ok(())
}

#[test]
fn the_notebook_drawer_shows_the_edited_cards_history() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = due_library_on_disk("notebook-history");
    let mut app = open_library(&root);
    open_all_cards(&mut app)?;
    app.wait_for("role:button[Notebook]")?;
    app.press("role:button[Notebook]")?;
    app.press("role:button[Edit] >> nth=0")?;
    app.wait_for("label:Card source")?;
    app.press("role:button[Card info]")?;
    app.wait_for("text:/^Remembered$/")?;
    Ok(())
}

/// The cards of the one deck on disk, in the store's order.
fn deck_order_on_disk(root: &std::path::Path) -> Vec<String> {
    let snapshot = typr_core::store::Db::open(&root.join("typr.sqlite3"))
        .unwrap()
        .snapshot()
        .unwrap();
    let mut cards: Vec<_> = snapshot.cards.iter().collect();
    cards.sort_by_key(|c| (c.position, c.id));
    cards.iter().map(|c| c.markdown.clone()).collect()
}

/// Waits until the deck on disk reads `want`.
fn wait_for_order(root: &std::path::Path, want: &[&str]) {
    for _ in 0..100 {
        if deck_order_on_disk(root) == want {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert_eq!(deck_order_on_disk(root), want);
}

#[test]
fn o_adds_a_card_below_the_selection() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = two_cards_on_disk("add-below");
    let mut app = open_spanish(&root)?;
    app.wait_for("role:button[gato]")?;
    app.press_key("down")?;
    app.press_key("o")?;
    app.wait_for("Attach image…")?;
    assert_eq!(
        deck_order_on_disk(&root),
        ["gato\n---\ncat", "", "hola\n---\nhello"],
        "the new card sits between the selected card and the next"
    );
    Ok(())
}

#[test]
fn a_adds_a_card_above() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = two_cards_on_disk("add-above");
    let mut app = open_spanish(&root)?;
    app.wait_for("role:button[gato]")?;
    app.press_key("down")?;
    app.press_key("down")?;
    app.press_key("a")?;
    app.wait_for("Attach image…")?;
    assert_eq!(
        deck_order_on_disk(&root),
        ["gato\n---\ncat", "", "hola\n---\nhello"],
        "the new card sits above the selected second card"
    );
    Ok(())
}

#[test]
fn move_keys_do_nothing_under_another_sort() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = two_cards_on_disk("move-other-sort");
    let mut app = open_spanish(&root)?;
    app.wait_for("role:button[gato]")?;
    // All cards reads by latest edit, not by the deck's order.
    app.press("role:treeitem[All cards]")?;
    app.wait_for("role:button[hola]")?;
    app.press_key("down")?;
    app.press_key("down")?;
    app.press_key("alt+up")?;
    app.press_key("o")?;
    std::thread::sleep(std::time::Duration::from_millis(500));
    app.settle();
    assert_eq!(
        deck_order_on_disk(&root),
        ["gato\n---\ncat", "hola\n---\nhello"]
    );
    assert!(!app.screen().shows("Attach image…"));
    Ok(())
}

/// Spanish with A, B, C, D in that order, D pinned so the grid draws it first.
fn pinned_last_on_disk(name: &str) -> std::path::PathBuf {
    let root = library_on_disk(name);
    let db = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
    let deck = db.snapshot().unwrap().decks[0].id;
    for text in ["B", "C", "D"] {
        db.apply(
            &typr_core::store::Command::CreateCard {
                deck,
                markdown: text.to_owned(),
            },
            0,
        )
        .unwrap();
    }
    let snapshot = db.snapshot().unwrap();
    let pinned = snapshot
        .cards
        .iter()
        .find(|c| c.markdown == "D")
        .unwrap()
        .id;
    db.apply(
        &typr_core::store::Command::SetPinned {
            card: pinned,
            pinned: true,
        },
        0,
    )
    .unwrap();
    root
}

#[test]
fn alt_up_steps_one_place_in_deck_order_past_a_pinned_card() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = pinned_last_on_disk("move-pinned-up");
    let a = "gato\n---\ncat";
    let mut app = open_spanish(&root)?;
    app.wait_for("role:button[gato]")?;
    // The grid draws D, A, B, C: three Downs select B.
    for _ in 0..3 {
        app.press_key("down")?;
    }
    app.press_key("alt+up")?;
    wait_for_order(&root, &["B", a, "C", "D"]);
    Ok(())
}

#[test]
fn alt_down_steps_one_place_in_deck_order_past_a_pinned_card() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = pinned_last_on_disk("move-pinned-down");
    let a = "gato\n---\ncat";
    let mut app = open_spanish(&root)?;
    app.wait_for("role:button[gato]")?;
    // Two Downs select A, the second card drawn.
    app.press_key("down")?;
    app.press_key("down")?;
    app.press_key("alt+down")?;
    wait_for_order(&root, &["B", a, "C", "D"]);
    Ok(())
}

/// Two cards in a table, with what the table changes read out: the filter's order, the chosen card
/// and the card opened.
#[component]
fn TableProbe() -> impl IntoElement {
    use typr::scope::filter::Filter;
    typr::ui::tokens::install();
    let filter = signal(Filter::for_scope(&Snapshot::default(), None));
    let chosen = signal(None::<i64>);
    let opened = signal(None::<i64>);
    let cards = computed(|| {
        [(1, "alfa"), (2, "beta")]
            .into_iter()
            .map(|(id, markdown)| {
                let mut card = CardSummary::default();
                card.id = id;
                card.markdown = markdown.to_owned();
                card.sides = 1;
                card
            })
            .collect::<Vec<_>>()
    });
    view()
        .flex_1()
        .child(text(move || {
            filter.with(|f| format!("sort={:?} dir={:?}", f.sort, f.dir))
        }))
        .child(text(move || {
            format!("chosen={:?} opened={:?}", chosen.get(), opened.get())
        }))
        .child(typr::pages::table::table(
            cards,
            filter,
            chosen,
            signal(Default::default()),
            move |id| opened.set(Some(id)),
        ))
}

fn start_table() -> Result<Headless, String> {
    let mut config = EngineConfig::new(nsh_testing::windowed_root::<TableProbe>());
    // A desktop, where Tab stops at the table as well as at fields.
    config.environment.os = nsh_core::platform::Os::MacOs;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    in_the_real_window(&mut app)?;
    app.wait_for("text:alfa")?;
    Ok(app)
}

#[test]
fn the_table_lists_six_columns() -> Result<(), String> {
    let mut app = start_table()?;
    for title in [
        "Card",
        "Sides",
        "Tags",
        "Status / Due",
        "Reviews",
        "Updated",
    ] {
        app.wait_for(&format!("text:{title}"))?;
    }
    Ok(())
}

#[test]
fn a_header_press_sorts_then_flips() -> Result<(), String> {
    let mut app = start_table()?;
    app.press("text:Status / Due")?;
    app.wait_for("text:sort=DueDate dir=Ascending")?;
    app.press("text:Status / Due")?;
    app.wait_for("text:sort=DueDate dir=Descending")?;
    // The header's sort button flips it once, not once for it and again for the title under it.
    app.press("id:sort:due")?;
    app.wait_for("text:sort=DueDate dir=Ascending")?;
    Ok(())
}

#[test]
fn an_unsortable_header_does_nothing() -> Result<(), String> {
    let mut app = start_table()?;
    app.wait_for("text:sort=LastEdited dir=Descending")?;
    app.press("text:Tags")?;
    app.press("text:Sides")?;
    std::thread::sleep(std::time::Duration::from_millis(200));
    app.wait_for("text:sort=LastEdited dir=Descending")?;
    Ok(())
}

#[test]
fn pressing_a_selected_row_opens_it() -> Result<(), String> {
    let mut app = start_table()?;
    app.press("text:beta")?;
    app.wait_for("text:chosen=Some(2) opened=None")?;
    app.press("text:beta")?;
    app.wait_for("text:chosen=Some(2) opened=Some(2)")?;
    Ok(())
}

#[test]
fn the_tables_own_keys_move_the_chosen_card() -> Result<(), String> {
    let mut app = start_table()?;
    // Tab gives the table the keyboard; its arrows and Enter act on the workspace's card.
    app.press_key("tab")?;
    app.press_key("down")?;
    app.wait_for("text:chosen=Some(1) opened=None")?;
    app.press_key("down")?;
    app.wait_for("text:chosen=Some(2) opened=None")?;
    app.press_key("enter")?;
    app.wait_for("text:chosen=Some(2) opened=Some(2)")?;
    Ok(())
}

#[test]
fn arrow_keys_follow_table_order() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut app = open_library(&filter_on_disk("table-arrows"));
    open_all_cards(&mut app)?;
    let names = ["alfa", "beta", "gamma", "gato"];
    app.wait_for("gamma")?;
    app.press("role:button[Table]")?;
    app.wait_for("text:Status / Due")?;
    let drawn = drawn_order(&app, &names);
    assert_eq!(drawn, ["alfa", "gamma", "beta", "gato"]);
    // A press chooses the first row; the keys go on from it, not from inside the table.
    app.press("text:alfa")?;
    for name in &drawn[1..] {
        app.press_key("down")?;
        app.press_key("enter")?;
        app.wait_for("Attach image…")?;
        app.wait_for(&format!("text:{name}"))?;
        app.press_key("escape")?;
        app.wait_for_gone("Attach image…", FIVE)?;
        app.wait_for("text:Status / Due")?;
    }
    Ok(())
}

// --- Multi-select and the floating action bar ---

/// Spanish with "gato" (tagged Verb) and "hola", and an empty Biology deck.
fn picking_on_disk(name: &str) -> std::path::PathBuf {
    let root = two_cards_on_disk(name);
    let db = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
    let snapshot = db.snapshot().unwrap();
    let gato = snapshot
        .cards
        .iter()
        .find(|c| c.markdown.starts_with("gato"))
        .unwrap()
        .id;
    db.apply(
        &typr_core::store::Command::SetTags {
            card: gato,
            tags: vec!["Verb".to_owned()],
        },
        0,
    )
    .unwrap();
    db.apply(
        &typr_core::store::Command::CreateDeck {
            parent: None,
            name: "Biology".to_owned(),
        },
        0,
    )
    .unwrap();
    root
}

/// Polls the library on disk until `done` holds for its cards.
fn wait_on_disk(
    root: &std::path::Path,
    done: impl Fn(&[typr_core::model::CardSummary]) -> bool,
) -> Vec<typr_core::model::CardSummary> {
    for _ in 0..60 {
        let cards = cards_on_disk(root);
        if done(&cards) {
            return cards;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    cards_on_disk(root)
}

fn pick_both(root: &std::path::Path) -> Result<Headless, String> {
    let mut app = open_spanish(root)?;
    app.wait_for("gato")?;
    app.press("role:checkbox[Select gato]")?;
    app.press("role:checkbox[Select hola]")?;
    app.wait_for("2 selected")?;
    Ok(app)
}

#[test]
fn checking_two_cards_shows_the_bar() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = picking_on_disk("pick-two");
    let mut app = pick_both(&root)?;
    for label in ["Move to…", "Tag…", "Pin", "Archive", "Trash", "Clear"] {
        app.wait_for(&format!("role:button[{label}]"))?;
    }
    app.press("role:button[Clear]")?;
    app.wait_for_gone("2 selected", FIVE)?;
    Ok(())
}

#[test]
fn shift_press_on_a_tile_toggles_it() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = picking_on_disk("pick-shift");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    // A desktop, which has a pointer to hover with.
    let mut config = EngineConfig::new(Root::of::<typr::shell::App>());
    config.environment.os = nsh_core::platform::Os::MacOs;
    let mut app = Headless::start(config).unwrap();
    in_the_real_window(&mut app)?;
    app.wait_for("role:treeitem[Spanish]")?;
    app.press("role:treeitem[Spanish]")?;
    app.wait_for("gato")?;
    // The pointer arrives on the tile with Shift down, as a Shift-click does.
    app.hold_keys("shift", true)?;
    app.hover("role:button[gato]")?;
    app.press("role:button[gato]")?;
    app.hold_keys("shift", false)?;
    app.wait_for("1 selected")?;
    assert!(
        !app.screen().shows("Attach image…"),
        "a shift-press does not open the card"
    );
    Ok(())
}

/// Clear must empty the pick in the real window too, where the bar is a desktop surface.
#[test]
fn clear_empties_the_pick_in_the_real_window() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = picking_on_disk("pick-clear-real");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut config = EngineConfig::new(Root::of::<typr::shell::App>());
    config.environment.os = nsh_core::platform::Os::MacOs;
    let mut app = Headless::start(config).unwrap();
    in_the_real_window(&mut app)?;
    app.wait_for("role:treeitem[Spanish]")?;
    app.press("role:treeitem[Spanish]")?;
    app.wait_for("role:checkbox[Select gato]")?;
    app.press("role:checkbox[Select gato]")?;
    app.press("role:checkbox[Select hola]")?;
    app.wait_for("2 selected")?;
    app.press("role:button[Clear]")?;
    app.wait_for_gone("2 selected", FIVE)?;
    Ok(())
}

#[test]
fn the_selection_survives_a_view_switch() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = picking_on_disk("pick-switch");
    let mut app = pick_both(&root)?;
    app.press("role:button[Table]")?;
    app.wait_for("text:Status / Due")?;
    app.wait_for("2 selected")?;
    Ok(())
}

#[test]
fn a_trashed_or_filtered_card_leaves_the_selection() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = picking_on_disk("pick-prune");
    let mut app = pick_both(&root)?;
    // Filtering "gato" out leaves one.
    app.type_text("text:/^Search cards/", "hola")?;
    app.wait_for("1 selected")?;
    // Trashing the last picked card hides the bar.
    app.press("role:button[Trash hola]")?;
    app.wait_for_gone("1 selected", FIVE)?;
    Ok(())
}

#[test]
fn changing_scope_clears_the_selection() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = picking_on_disk("pick-scope");
    let mut app = pick_both(&root)?;
    app.press("role:treeitem[Biology]")?;
    app.wait_for_gone("2 selected", FIVE)?;
    app.press("role:treeitem[Spanish]")?;
    app.wait_for("role:checkbox[Select gato]")?;
    assert!(
        !app.screen().shows("2 selected"),
        "the selection did not come back"
    );
    Ok(())
}

#[test]
fn batch_trash_moves_every_picked_card() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = picking_on_disk("pick-trash");
    let mut app = pick_both(&root)?;
    app.press("id:selection-bar >> role:button[Trash]")?;
    let cards = wait_on_disk(&root, |c| c.iter().all(|c| c.trashed_at.is_some()));
    assert!(
        cards.len() == 2 && cards.iter().all(|c| c.trashed_at.is_some()),
        "{cards:?}"
    );
    app.wait_for_gone("2 selected", FIVE)?;
    Ok(())
}

#[test]
fn batch_move_and_tag() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = picking_on_disk("pick-move-tag");
    let mut app = pick_both(&root)?;
    app.press("role:button[Tag…]")?;
    app.type_text("label:Tag", "verb")?;
    app.press_key("enter")?;
    // Adding a tag picks nothing, so the cards are picked again to move them.
    app.wait_for_gone("2 selected", FIVE)?;
    let cards = wait_on_disk(&root, |c| c.iter().all(|c| !c.tags.is_empty()));
    let tags_of = |cards: &[typr_core::model::CardSummary], start: &str| {
        cards
            .iter()
            .find(|c| c.markdown.starts_with(start))
            .unwrap()
            .tags
            .clone()
    };
    assert_eq!(
        tags_of(&cards, "gato"),
        vec!["Verb".to_owned()],
        "an existing tag in another case is not added again"
    );
    // The library keeps one spelling of a tag, so the card that had none takes the existing one.
    let hola = tags_of(&cards, "hola");
    assert!(
        hola.len() == 1 && hola[0].eq_ignore_ascii_case("verb"),
        "{hola:?}"
    );

    app.press("role:checkbox[Select gato]")?;
    app.press("role:checkbox[Select hola]")?;
    app.wait_for("2 selected")?;
    app.press("role:button[Move to…]")?;
    app.press("role:menuitem[Biology]")?;
    let biology = typr_core::store::Db::open(&root.join("typr.sqlite3"))
        .unwrap()
        .snapshot()
        .unwrap()
        .decks
        .iter()
        .find(|d| d.name == "Biology")
        .unwrap()
        .id;
    let cards = wait_on_disk(&root, |c| c.iter().all(|c| c.deck == biology));
    assert!(cards.iter().all(|c| c.deck == biology), "{cards:?}");
    Ok(())
}

#[test]
fn pin_turns_to_unpin_when_all_are_pinned() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = picking_on_disk("pick-pin");
    let mut app = pick_both(&root)?;
    app.wait_for("id:selection-bar >> role:button[Pin]")?;
    app.press("id:selection-bar >> role:button[Pin]")?;
    let cards = wait_on_disk(&root, |c| c.iter().all(|c| c.pinned));
    assert!(cards.iter().all(|c| c.pinned), "{cards:?}");
    // The action picked nothing; picking both again, every one is pinned, so the bar offers Unpin.
    app.wait_for_gone("2 selected", FIVE)?;
    app.press("role:checkbox[Select gato]")?;
    app.press("role:checkbox[Select hola]")?;
    app.wait_for("id:selection-bar >> role:button[Unpin]")?;
    app.press("id:selection-bar >> role:button[Unpin]")?;
    let cards = wait_on_disk(&root, |c| c.iter().all(|c| !c.pinned));
    assert!(cards.iter().all(|c| !c.pinned), "{cards:?}");
    Ok(())
}

/// A table over two cards with the action bar, to see a Shift-press pick a row.
#[component]
fn PickTableProbe() -> impl IntoElement {
    use typr::scope::filter::Filter;
    typr::ui::tokens::install();
    let filter = signal(Filter::for_scope(&Snapshot::default(), None));
    let chosen = signal(None::<i64>);
    let picked = signal(std::collections::BTreeSet::<i64>::new());
    let cards = computed(|| {
        [(1, "alfa"), (2, "beta")]
            .into_iter()
            .map(|(id, markdown)| {
                let mut card = CardSummary::default();
                card.id = id;
                card.markdown = markdown.to_owned();
                card.sides = 1;
                card
            })
            .collect::<Vec<_>>()
    });
    view()
        .flex_1()
        .relative()
        .child(typr::pages::table::table(
            cards,
            filter,
            chosen,
            picked,
            |_| {},
        ))
        .child(typr::components::selection_bar::selection_bar(
            computed(move || picked.with(|p| p.len())),
            computed(|| false),
            computed(Vec::new),
            |_| {},
        ))
}

#[test]
fn a_shift_press_on_a_table_row_picks_it() -> Result<(), String> {
    let mut config = EngineConfig::new(nsh_testing::windowed_root::<PickTableProbe>());
    config.environment.os = nsh_core::platform::Os::MacOs;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    in_the_real_window(&mut app)?;
    app.wait_for("text:alfa")?;
    app.hold_keys("shift", true)?;
    app.press("text:alfa")?;
    app.hold_keys("shift", false)?;
    app.wait_for("1 selected")?;
    // A plain press picks nothing more.
    app.press("text:beta")?;
    std::thread::sleep(std::time::Duration::from_millis(200));
    app.settle();
    assert!(app.screen().shows("1 selected"));
    Ok(())
}

#[test]
fn unticking_a_table_row_by_its_box_leaves_the_arrows_working() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = picking_on_disk("table-untick");
    let mut app = open_spanish(&root)?;
    app.wait_for("gato")?;
    app.press("role:button[Table]")?;
    app.wait_for("text:hola")?;
    app.hold_keys("shift", true)?;
    app.press("text:hola")?;
    app.hold_keys("shift", false)?;
    app.press("role:checkbox[Select hola]")?;
    app.wait_for_gone("1 selected", FIVE)?;
    app.press_key("down")?;
    app.press_key("enter")?;
    app.wait_for("label:Card source")?;
    Ok(())
}

// --- Fix wave: phase 3 review ---

/// The dashed New card tile shows where a new card would: in a deck, but not under a search or in a
/// tag scope, where the card it makes would not be drawn.
#[test]
fn the_new_card_tile_shows_only_where_a_new_card_would() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = picking_on_disk("new-slot");
    let mut app = open_spanish(&root)?;
    app.wait_for("gato")?;
    // The header's button and the dashed tile.
    app.wait_for("role:button[New card] >> nth=1")?;
    app.type_text("text:/^Search cards/", "gato")?;
    app.wait_for_gone("hola", FIVE)?;
    assert_eq!(app.screen().count("role:button[New card]")?, 0);
    app.press("role:treeitem[Verb]")?;
    app.wait_for("Tag: Verb")?;
    app.wait_for("gato")?;
    assert_eq!(app.screen().count("role:button[New card]")?, 0);
    Ok(())
}

#[test]
fn escape_lets_go_of_the_picked_cards_before_the_deck() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = picking_on_disk("pick-escape");
    let mut app = pick_both(&root)?;
    app.press_key("escape")?;
    app.wait_for_gone("2 selected", FIVE)?;
    // Still in Spanish: the first Escape only let go of the cards.
    assert!(app.screen().matches("role:button[Rename Spanish]")?);
    app.press_key("escape")?;
    app.wait_for_gone("role:button[Rename Spanish]", FIVE)?;
    Ok(())
}

#[test]
fn cram_is_off_in_the_study_filters() -> Result<(), String> {
    use typr_core::model::{SettingKey, SettingValue};
    use typr_core::store::Command;
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    // Nothing to review anywhere, so every scope's primary action is a cram.
    let root = library_on_disk("cram-inbox");
    typr_core::store::Db::open(&root.join("typr.sqlite3"))
        .unwrap()
        .apply(
            &Command::SetSetting {
                key: SettingKey::NewPerDay,
                value: SettingValue::Number(0),
            },
            0,
        )
        .unwrap();
    let mut app = open_library(&root);
    open_all_cards(&mut app)?;
    app.wait_for("role:button[Cram]")?;
    assert!(app.screen().enabled("role:button[Cram]")?);
    app.press("Due today")?;
    app.wait_for("Nothing is due. You're done for today")?;
    assert!(!app.screen().enabled("role:button[Cram]")?);
    Ok(())
}

#[test]
fn the_toolbar_keeps_one_row_in_the_window() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = picking_on_disk("toolbar-row");
    let mut app = open_spanish(&root)?;
    app.wait_for("role:button[Deck menu]")?;
    let top = |app: &Headless, selector: &str| -> Result<i64, String> {
        let at = app
            .screen()
            .layout(selector)?
            .ok_or_else(|| format!("{selector} is not on screen"))?;
        Ok((at.bounds.origin.y.0 + at.bounds.size.height.0 / 2.0) as i64)
    };
    let row = top(&app, "role:button[Grid]")?;
    assert_eq!(top(&app, "role:button[Filter & Sort]")?, row);
    assert_eq!(top(&app, "role:button[Deck menu]")?, row);
    Ok(())
}

#[test]
fn an_archived_scope_says_when_the_filter_hides_every_card() -> Result<(), String> {
    use typr_core::store::Command;
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = nested_on_disk("archived-filtered");
    let db = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
    let snapshot = db.snapshot().unwrap();
    let verbs = snapshot
        .decks
        .iter()
        .find(|d| d.name == "Verbs")
        .unwrap()
        .id;
    db.apply(
        &Command::ArchiveDeck {
            id: verbs,
            archived: true,
        },
        0,
    )
    .unwrap();
    db.apply(
        &Command::ArchiveCard {
            id: snapshot.cards[0].id,
            archived: true,
        },
        0,
    )
    .unwrap();
    let mut app = open_library(&root);
    app.wait_for("Archived")?;
    app.press("Archived")?;
    app.wait_for("role:button[Restore] >> nth=1")?;
    app.type_text("text:/^Search cards/", "zzz")?;
    app.wait_for("No cards match this filter")?;
    // The archived deck still shows, with its Restore.
    assert_eq!(app.screen().count("role:button[Restore]")?, 1);
    Ok(())
}

/// Polls the library file until `done` holds for its snapshot; the editor writes through the store
/// worker, so the file lags the screen.
fn on_disk(root: &std::path::Path, done: impl Fn(&typr_core::model::Snapshot) -> bool) -> bool {
    let reader = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
    for _ in 0..40 {
        if done(&reader.snapshot().unwrap()) {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    false
}

#[test]
fn a_tile_opens_the_card_in_a_modal_over_the_grid() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("modal");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    in_the_real_window(&mut app)?;
    open_all_cards(&mut app)?;
    app.wait_for("role:button[gato]")?;
    app.press("role:button[gato]")?;
    app.wait_for("role:button[Close]")?;
    assert!(
        app.screen().shows("1 hidden side"),
        "the grid is still under the modal"
    );
    let close = app
        .screen()
        .layout("role:button[Close]")?
        .ok_or("no Close")?;
    let deck = app
        .screen()
        .layout("role:combobox[Deck]")?
        .ok_or("no Deck")?;
    let header = close.bounds.origin.x.0 + close.bounds.size.width.0 - deck.bounds.origin.x.0;
    let max_width = typr::ui::tokens::editor_modal_width().0;
    assert!(
        header <= max_width,
        "the header is {header} wide, so the modal is wider than {max_width}"
    );
    Ok(())
}

#[test]
fn expanding_keeps_the_draft_and_replaces_the_grid() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("expand");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    in_the_real_window(&mut app)?;
    open_all_cards(&mut app)?;
    app.wait_for("role:button[gato]")?;
    app.press("role:button[gato]")?;
    app.wait_for("label:Card source")?;
    app.type_text("label:Card source", "xyz")?;
    app.wait_for("Unsaved")?;
    app.press("role:button[Expand]")?;
    app.wait_for("role:button[Shrink]")?;
    app.wait_for_gone("1 hidden side", FIVE)?;
    app.wait_for("text:/xyz/")?;
    app.wait_for("Unsaved")?;
    Ok(())
}

#[test]
fn a_backdrop_press_on_a_dirty_modal_asks() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("modal-dirty");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    in_the_real_window(&mut app)?;
    open_all_cards(&mut app)?;
    app.wait_for("role:button[gato]")?;
    app.press("role:button[gato]")?;
    app.wait_for("label:Card source")?;
    app.type_text("label:Card source", "xyz")?;
    app.wait_for("Unsaved")?;
    app.press_at("id:dialog-backdrop", point(px(4.0), px(4.0)))?;
    app.wait_for("role:button[Stay]")?;
    assert_eq!(
        app.screen().count("role:button[Stay]")?,
        1,
        "one ask, not two"
    );
    app.press("role:button[Stay]")?;
    app.wait_for_gone("role:button[Stay]", FIVE)?;
    app.wait_for("text:/xyz/")?;
    // The modal is still there to be asked again.
    app.press_at("id:dialog-backdrop", point(px(4.0), px(4.0)))?;
    app.wait_for("role:button[Stay]")?;
    Ok(())
}

#[test]
fn escape_off_the_source_asks_once_and_a_second_escape_stays_closed() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("modal-escape");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    in_the_real_window(&mut app)?;
    open_all_cards(&mut app)?;
    app.wait_for("role:button[gato]")?;
    app.press("role:button[gato]")?;
    app.wait_for("label:Card source")?;
    app.type_text("label:Card source", "xyz")?;
    app.wait_for("Unsaved")?;
    // Focus leaves the source, so Escape reaches the editor and the dialog.
    app.press("role:button[Preview]")?;
    app.press_key("escape")?;
    app.wait_for("role:button[Stay]")?;
    std::thread::sleep(std::time::Duration::from_millis(300));
    app.settle();
    assert_eq!(
        app.screen().count("role:button[Stay]")?,
        1,
        "one ask, not two"
    );
    // Escape cancels the ask and does not bring it back.
    app.press_key("escape")?;
    app.wait_for_gone("role:button[Stay]", FIVE)?;
    std::thread::sleep(std::time::Duration::from_millis(300));
    app.settle();
    assert_eq!(
        app.screen().count("role:button[Stay]")?,
        0,
        "the ask came back"
    );
    assert!(app.screen().shows("Unsaved"), "the editor is still open");
    Ok(())
}

#[test]
fn the_modal_editors_header_stays_put_while_its_body_scrolls() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let sentences = "The zebra crosses the plain at dawn. Its stripes confuse the flies that \
                     follow it. The herd waits by the river for the rest.";
    let long = format!("# Zebra\n\n{sentences}\n---\n{sentences}");
    for (name, markdown) in [("long", long.as_str()), ("short", "gato")] {
        // 720 wide leaves the modal 688; 1200 gives it its full 780.
        for (width, height) in [(720.0, 520.0), (1200.0, 520.0)] {
            let root = library_on_disk(&format!("modal-header-{name}-{width}"));
            let db = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
            let id = db.snapshot().unwrap().cards[0].id;
            db.apply(
                &typr_core::store::Command::SaveCard {
                    id,
                    markdown: markdown.to_owned(),
                },
                1,
            )
            .unwrap();
            drop(db);
            unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
            let mut app =
                Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
            app.set_viewport(Size {
                width: px(width),
                height: px(height),
            })?;
            open_all_cards(&mut app)?;
            app.wait_for("role:button[New card]")?;
            app.press_key("down")?;
            app.press_key("enter")?;
            app.wait_for("label:Card source")?;
            app.settle();
            let y = |app: &Headless, selector: &str| -> Result<f32, String> {
                Ok(app
                    .screen()
                    .layout(selector)?
                    .ok_or("missing")?
                    .bounds
                    .origin
                    .y
                    .0)
            };
            let before = (
                y(&app, "role:combobox[Deck]")?,
                y(&app, "role:button[+ Add side]")?,
            );
            // A body that fits has nowhere to go and refuses; the long card's move is checked below.
            let _ = app.scroll("role:button[+ Add side]", px(2000.0));
            app.settle();
            let card = bounds_of(&app, "dialog-card")?.origin.y.0;
            let after = (
                y(&app, "role:combobox[Deck]")?,
                y(&app, "role:button[+ Add side]")?,
            );
            let case = format!("{name} card at {width}x{height}");
            assert!(
                after.0 - card >= 15.0,
                "{case}: the header is {}pt under the dialog's top edge",
                after.0 - card
            );
            assert_eq!(after.0, before.0, "{case}: the header scrolled");
            if name == "long" {
                assert!(after.1 < before.1, "{case}: the body did not scroll");
            }
        }
    }
    Ok(())
}

#[test]
fn a_long_card_keeps_the_modal_within_85_percent_of_the_window() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("modal-tall");
    let db = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
    let card = db.snapshot().unwrap().cards[0].id;
    let long = (0..200)
        .map(|n| format!("line {n}"))
        .collect::<Vec<_>>()
        .join("\n");
    db.apply(
        &typr_core::store::Command::SaveCard {
            id: card,
            markdown: long,
        },
        1,
    )
    .unwrap();
    drop(db);
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    app.set_viewport(Size {
        width: px(1200.0),
        height: px(1000.0),
    })?;
    open_all_cards(&mut app)?;
    app.wait_for("text:/^line 0 line 1/")?;
    app.press("text:/^line 0 line 1/")?;
    app.wait_for("role:button[Close]")?;
    let close = app
        .screen()
        .layout("role:button[Close]")?
        .ok_or("no Close")?;
    assert!(
        close.bounds.origin.y.0 + close.bounds.size.height.0 <= 1000.0,
        "Close is off the window: {:?}",
        close.bounds
    );
    // The card is centred below the title-bar clearance, so its top edge says its height: an
    // uncapped card would start at 64pt (clearance plus padding); 85% starts it near 118pt.
    let top = app
        .screen()
        .layout("role:combobox[Deck]")?
        .ok_or("no Deck")?;
    assert!(
        top.bounds.origin.y.0 >= 100.0,
        "the modal reaches {}pt from the top",
        top.bounds.origin.y.0
    );
    Ok(())
}

#[test]
fn escape_with_focus_inside_the_ask_closes_it_once() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("modal-escape-focus");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    in_the_real_window(&mut app)?;
    open_all_cards(&mut app)?;
    app.wait_for("role:button[gato]")?;
    app.press("role:button[gato]")?;
    app.wait_for("label:Card source")?;
    app.type_text("label:Card source", "xyz")?;
    app.wait_for("Unsaved")?;
    app.press("role:button[Close]")?;
    app.wait_for("role:button[Stay]")?;
    // Tab moves focus into the ask, whose own Escape then answers it.
    app.press_key("tab")?;
    app.press_key("escape")?;
    app.wait_for_gone("role:button[Stay]", FIVE)?;
    std::thread::sleep(std::time::Duration::from_millis(300));
    app.settle();
    assert_eq!(
        app.screen().count("role:button[Stay]")?,
        0,
        "the ask came back"
    );
    assert!(app.screen().shows("Unsaved"), "the editor is still open");
    Ok(())
}

#[test]
fn a_clean_modal_closes_on_escape() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("modal-clean");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    in_the_real_window(&mut app)?;
    open_all_cards(&mut app)?;
    app.wait_for("role:button[gato]")?;
    app.press("role:button[gato]")?;
    app.wait_for("role:button[Close]")?;
    app.press_key("escape")?;
    app.wait_for_gone("role:button[Close]", FIVE)?;
    app.wait_for("role:button[gato]")?;
    Ok(())
}

#[test]
fn moving_the_card_to_another_deck_keeps_the_editor_open() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = two_decks_on_disk("modal-move");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    in_the_real_window(&mut app)?;
    // A deck's own view holds only its cards, so a move takes the card out of the filter.
    app.wait_for("role:treeitem[Spanish]")?;
    app.press("role:treeitem[Spanish]")?;
    app.wait_for("role:button[gato]")?;
    app.press("role:button[gato]")?;
    app.wait_for("role:combobox[Deck]")?;
    app.press("role:combobox[Deck]")?;
    app.press("role:option[Biology]")?;
    assert!(
        on_disk(&root, |s| {
            let biology = s.decks.iter().find(|d| d.name == "Biology").map(|d| d.id);
            s.cards
                .iter()
                .any(|c| c.markdown.starts_with("gato") && Some(c.deck) == biology)
        }),
        "the card is in Biology on disk"
    );
    std::thread::sleep(std::time::Duration::from_millis(300));
    app.settle();
    assert!(
        app.screen().shows("Attach image…"),
        "the editor stayed open: {:?}",
        app.screen().texts()
    );
    Ok(())
}

#[test]
fn pinning_from_the_menu_writes_the_library() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("modal-pin");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    in_the_real_window(&mut app)?;
    open_all_cards(&mut app)?;
    app.wait_for("role:button[gato]")?;
    app.press("role:button[gato]")?;
    app.wait_for("role:button[More]")?;
    app.press("role:button[More]")?;
    app.press("role:menuitemcheckbox[Pin card]")?;
    assert!(
        on_disk(&root, |s| s.cards.iter().all(|c| c.pinned)),
        "the card is pinned on disk"
    );
    Ok(())
}

#[test]
fn the_drawer_shows_the_cards_review_history() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    // The card was graded Remembered before the app opens, so its history holds one review.
    let root = due_library_on_disk("drawer-history");
    let mut app = open_library(&root);
    open_all_cards(&mut app)?;
    app.wait_for("role:button[gato]")?;
    app.press_key("down")?;
    app.press_key("enter")?;
    app.wait_for("Attach image…")?;
    app.press("role:button[Card info]")?;
    app.wait_for("text:/^Remembered$/")?;
    Ok(())
}

// --- Phase 6: Home Dashboard & Activity Heatmap ---

fn timestamp_in_previous_year(now_ms: i64, offset_ms: i64) -> i64 {
    let current_year = typr::pages::dashboard::current_study_year(now_ms, offset_ms);
    let mut ts = now_ms - 180 * typr_core::time::DAY_MS;
    while typr::pages::dashboard::current_study_year(ts, offset_ms) > current_year - 1 {
        ts -= 180 * typr_core::time::DAY_MS;
    }
    ts
}

#[test]
fn an_empty_library_opens_on_the_dashboard_with_zero_activity() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = empty_library_on_disk("dash-empty");
    let mut app = open_library(&root);
    app.wait_for("Reviewed today")?;
    app.wait_for("No reviews yet")?;
    app.wait_for("Activity")?;
    app.wait_for("0 days")?;
    Ok(())
}

#[test]
fn populated_dashboard_shows_activity_switches_year_and_opens_decks() -> Result<(), String> {
    use typr_core::model::Grade;
    use typr_core::store::Command;
    use typr_core::time::{Clock, SystemClock};

    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = two_cards_on_disk("dash-populated");
    let now_ms = SystemClock.now_ms();
    let offset_ms = typr::day_offset::local_offset_ms();
    let current_year = typr::pages::dashboard::current_study_year(now_ms, offset_ms);
    let prev_year_at = timestamp_in_previous_year(now_ms, offset_ms);
    let prev_year = typr::pages::dashboard::current_study_year(prev_year_at, offset_ms);
    assert_eq!(prev_year, current_year - 1);

    {
        let db = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
        let cards = db.snapshot().unwrap().cards;
        let first = cards[0].id;
        let second = cards[1].id;
        for (card, at) in [(first, prev_year_at), (first, now_ms), (second, now_ms)] {
            db.apply(
                &Command::Grade {
                    card,
                    key: "fwd".to_owned(),
                    grade: Grade::Remembered,
                    duration_ms: None,
                },
                at,
            )
            .unwrap();
        }
    }

    let mut app = open_library(&root);
    app.wait_for("Reviewed today")?;
    app.wait_for("text:2")?;
    app.wait_for("100% recall")?;
    app.wait_for("1 day")?;
    app.wait_for(&format!("2 reviews in {current_year}"))?;

    app.press("label:Activity year")?;
    app.press(&format!("role:option[{prev_year}]"))?;
    app.wait_for_gone(&format!("role:option[{prev_year}]"), FIVE)?;
    app.wait_for(&format!("1 review in {prev_year}"))?;

    app.press("role:button[Open Spanish]")?;
    app.wait_for("role:button[gato]")?;
    app.wait_for("role:button[hola]")?;
    Ok(())
}

#[test]
fn grading_from_dashboard_returns_home_and_updates_stats_and_heatmap() -> Result<(), String> {
    use typr_core::time::{Clock, SystemClock};

    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = due_library_on_disk("dash-grade");
    let current_year = typr::pages::dashboard::current_study_year(
        SystemClock.now_ms(),
        typr::day_offset::local_offset_ms(),
    );

    let mut app = open_library(&root);
    app.wait_for("Reviewed today")?;
    app.wait_for(&format!("0 reviews in {current_year}"))?;
    app.press("role:button[Review]")?;
    app.wait_for("role:button[Show answer]")?;
    app.press("role:button[Show answer]")?;
    app.press("role:button[Remembered]")?;
    app.wait_for("text:You're done!")?;
    app.press_key("escape")?;

    app.wait_for("Reviewed today")?;
    app.wait_for("text:1")?;
    app.wait_for("100% recall")?;
    app.wait_for(&format!("1 review in {current_year}"))?;
    Ok(())
}

#[test]
fn dashboard_new_available_subtracts_cards_learned_today() -> Result<(), String> {
    use typr_core::model::{Grade, SettingKey, SettingValue};
    use typr_core::store::{Command, Outcome};
    use typr_core::time::{Clock, SystemClock};

    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = empty_library_on_disk("dash-new-cap");
    let now_ms = SystemClock.now_ms();
    {
        let db = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
        let deck = db.snapshot().unwrap().decks[0].id;
        db.apply(
            &Command::SetSetting {
                key: SettingKey::NewPerDay,
                value: SettingValue::Number(2),
            },
            now_ms,
        )
        .unwrap();
        let mut ids = Vec::new();
        for markdown in ["uno\n---\none", "dos\n---\ntwo", "tres\n---\nthree"] {
            match db
                .apply(
                    &Command::CreateCard {
                        deck,
                        markdown: markdown.to_owned(),
                    },
                    now_ms,
                )
                .unwrap()
            {
                Outcome::Card(id) => ids.push(id),
                other => panic!("card: {other:?}"),
            }
        }
        // Graduate one new card today so only 1 remains under the daily cap of 2.
        db.apply(
            &Command::Grade {
                card: ids[0],
                key: "fwd".to_owned(),
                grade: Grade::Remembered,
                duration_ms: None,
            },
            now_ms,
        )
        .unwrap();
    }

    let mut app = open_library(&root);
    app.wait_for("New available")?;
    app.wait_for_gone("text:2", FIVE)?;
    assert_eq!(
        app.screen().count("text:1")?,
        2,
        "Reviewed today and New available both show 1"
    );

    app.press("role:button[Study new]")?;
    app.wait_for("role:button[Show answer]")?;
    app.press("role:button[Show answer]")?;
    app.press("role:button[Remembered]")?;
    app.wait_for("text:You're done!")?;
    Ok(())
}

#[test]
fn pressing_review_on_a_dashboard_deck_starts_that_decks_session() -> Result<(), String> {
    use typr_core::model::Grade;
    use typr_core::store::{Command, Outcome};

    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("dash-deck-review");
    {
        let db = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
        let spanish_card = db.snapshot().unwrap().cards[0].id;
        let biology = match db
            .apply(
                &Command::CreateDeck {
                    parent: None,
                    name: "Biology".to_owned(),
                },
                0,
            )
            .unwrap()
        {
            Outcome::Deck(id) => id,
            other => panic!("deck: {other:?}"),
        };
        let biology_card = match db
            .apply(
                &Command::CreateCard {
                    deck: biology,
                    markdown: "mitosis\n---\ncell division".to_owned(),
                },
                0,
            )
            .unwrap()
        {
            Outcome::Card(id) => id,
            other => panic!("card: {other:?}"),
        };
        for card in [spanish_card, biology_card] {
            db.apply(
                &Command::Grade {
                    card,
                    key: "fwd".to_owned(),
                    grade: Grade::Remembered,
                    duration_ms: None,
                },
                86_400_000,
            )
            .unwrap();
        }
    }

    let mut app = open_library(&root);
    app.wait_for("role:button[Review Spanish]")?;
    app.press("role:button[Review Spanish]")?;
    app.wait_for("Reviewing Spanish")?;
    app.wait_for("gato")?;
    assert!(!app.screen().shows("mitosis"));
    Ok(())
}

#[test]
fn jump_to_command_from_dashboard_preserves_home_or_selects_all_cards() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = two_decks_on_disk("dash-jump-command");
    let mut app = open_library(&root);
    app.wait_for("Reviewed today")?;

    // Dashboard-compatible command (`ToggleSidebar`) stays on Home Dashboard.
    app.press_key("cmd+k")?;
    app.wait_for(JUMP)?;
    app.type_text(JUMP, "Show or hide the sidebar")?;
    app.press_key("enter")?;
    app.wait_for_gone(JUMP, FIVE)?;
    app.wait_for("id:faux-unhide-sidebar")?;
    assert!(
        app.screen().shows("Reviewed today"),
        "ToggleSidebar from Jump to... should keep the Dashboard open"
    );
    app.press("role:button[Show sidebar]")?;
    wait_selected(&mut app, "role:treeitem[Home]")?;

    // Dashboard-compatible command (`ShowShortcuts`) also stays on Home Dashboard.
    app.press_key("cmd+k")?;
    app.wait_for(JUMP)?;
    app.type_text(JUMP, "Keyboard shortcuts")?;
    app.press_key("enter")?;
    app.wait_for_gone(JUMP, FIVE)?;
    app.wait_for("Review cards that are due")?;
    app.press_key("escape")?;
    app.wait_for_gone("Review cards that are due", FIVE)?;
    assert!(
        app.screen().shows("Reviewed today"),
        "ShowShortcuts from Jump to... should keep the Dashboard open"
    );

    // Grid-only command (`FocusSearch`) switches to Screen::Library with All cards selected.
    app.press_key("cmd+k")?;
    app.wait_for(JUMP)?;
    app.type_text(JUMP, "Focus the search field")?;
    app.press_key("enter")?;
    app.wait_for_gone("Reviewed today", FIVE)?;
    app.wait_for("gato")?;
    wait_selected(&mut app, "role:treeitem[All cards]")?;
    Ok(())
}

#[test]
fn cramming_after_a_dashboard_deck_session_stays_in_that_deck() -> Result<(), String> {
    use typr_core::model::Grade;
    use typr_core::store::{Command, Outcome};

    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("dash-deck-cram");
    {
        let db = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
        let spanish_card = db.snapshot().unwrap().cards[0].id;
        db.apply(
            &Command::Grade {
                card: spanish_card,
                key: "fwd".to_owned(),
                grade: Grade::Remembered,
                duration_ms: None,
            },
            86_400_000,
        )
        .unwrap();
        let biology = match db
            .apply(
                &Command::CreateDeck {
                    parent: None,
                    name: "Biology".to_owned(),
                },
                172_800_000,
            )
            .unwrap()
        {
            Outcome::Deck(id) => id,
            other => panic!("deck: {other:?}"),
        };
        db.apply(
            &Command::CreateCard {
                deck: biology,
                markdown: "mitosis\n---\ncell division".to_owned(),
            },
            172_800_000,
        )
        .unwrap();
    }

    let mut app = open_library(&root);
    app.wait_for("role:button[Review Spanish]")?;
    app.press("role:button[Review Spanish]")?;
    app.wait_for("Reviewing Spanish")?;
    app.wait_for("gato")?;
    app.press("role:button[Show answer]")?;
    app.press("role:button[Remembered]")?;
    app.wait_for("text:You're done!")?;

    app.press("role:button[Cram]")?;
    app.wait_for("role:button[Show answer]")?;
    app.wait_for("0 / 1")?;
    assert!(app.screen().shows("gato"));
    assert!(!app.screen().shows("mitosis"));

    app.press("role:button[Show answer]")?;
    app.press("role:button[Remembered]")?;
    app.wait_for("text:You're done!")?;
    app.wait_for("1 answer · nothing was scheduled")?;

    // Save as view… from this cram also keeps the Spanish deck scope.
    app.press("role:button[Save as view…]")?;
    app.type_text("text:/^View name/", "Spanish cram")?;
    app.press("role:button[Save]")?;
    app.wait_for("Saved view Spanish cram")?;
    app.press("role:button[Back to library]")?;
    app.wait_for("Spanish cram")?;
    app.press("Spanish cram")?;
    app.wait_for("role:button[gato]")?;
    assert!(!app.screen().shows("mitosis"));
    Ok(())
}

#[test]
fn settings_modal_overlays_previous_screen_and_returns_on_escape_close_and_backdrop()
-> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = two_decks_on_disk("settings-modal-return");
    let mut app = open_library(&root);
    app.wait_for("role:treeitem[Biology]")?;
    app.press("role:treeitem[Biology]")?;
    app.wait_for("perro")?;

    // 1. Open via sidebar "Settings" -> Escape closes modal and returns to Biology (not Home).
    app.press("Settings")?;
    app.wait_for("id:settings-modal")?;
    app.wait_for("Theme")?;
    app.press_key("escape")?;
    app.wait_for_gone("id:settings-modal", FIVE)?;
    app.wait_for("perro")?;
    assert!(
        !app.screen().shows("Reviewed today"),
        "Escape from Settings must stay on Biology"
    );
    wait_selected(&mut app, "role:treeitem[Biology]")?;

    // 2. Open via `,` -> Close settings button closes modal and returns to Biology.
    app.press_key(",")?;
    app.wait_for("id:settings-modal")?;
    app.press("role:button[Close settings]")?;
    app.wait_for_gone("id:settings-modal", FIVE)?;
    app.wait_for("perro")?;
    assert!(
        !app.screen().shows("Reviewed today"),
        "Close button from Settings must stay on Biology"
    );

    // 3. Open again -> backdrop click closes modal and returns to Biology.
    app.press("Settings")?;
    app.wait_for("id:settings-modal")?;
    app.press_at("id:dialog-backdrop", point(px(4.0), px(4.0)))?;
    app.wait_for_gone("id:settings-modal", FIVE)?;
    app.wait_for("perro")?;
    assert!(
        !app.screen().shows("Reviewed today"),
        "Backdrop click from Settings must stay on Biology"
    );
    Ok(())
}

#[test]
fn settings_modal_from_study_session_blocks_session_keys_and_returns_to_same_card()
-> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = due_library_on_disk("settings-study-guard");
    let mut app = open_desktop_library(&root);
    open_all_cards(&mut app)?;
    app.wait_for("role:button[Review due 1]")?;
    app.press("role:button[Review due 1]")?;
    app.wait_for("role:button[Show answer]")?;
    app.wait_for("gato")?;

    // Open Settings via `,` while the card is unrevealed.
    app.press_key(",")?;
    app.wait_for("id:settings-modal")?;
    app.wait_for("Theme")?;

    // Study single-key bindings must be suppressed while Settings is open (no input focused).
    app.press_key("space")?;
    app.press_key("j")?;
    app.press_key("f")?;
    app.press_key(",")?;

    // Switch to Review & FSRS, type into New cards a day, apply (blurs the input on desktop),
    // and press space / j / f again with no input focused.
    app.press("role:button[Review & FSRS]")?;
    app.wait_for("label:New cards a day")?;
    app.clear("label:New cards a day")?;
    app.type_text("label:New cards a day", "25")?;
    app.press("role:button[Apply new cards a day]")?;
    app.press_key("space")?;
    app.press_key("j")?;
    app.press_key("f")?;

    // Escape closes only the Settings modal; the exact same unrevealed card remains active.
    app.press_key("escape")?;
    app.wait_for_gone("id:settings-modal", FIVE)?;
    app.wait_for("role:button[Show answer]")?;
    app.wait_for("gato")?;
    assert!(
        !app.screen().shows("Remembered"),
        "card must not have been revealed while Settings was open"
    );
    Ok(())
}

#[test]
fn escape_cancels_empty_trash_dialog_without_leaving_trash() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("trash-dialog-escape");
    {
        let db = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
        let card = db.snapshot().unwrap().cards[0].id;
        db.apply(&typr_core::store::Command::TrashCard { id: card }, 1)
            .unwrap();
    }
    let mut app = open_library(&root);
    app.wait_for("Trash")?;
    app.press("Trash")?;
    app.wait_for("gato")?;
    app.wait_for("role:button[Empty trash]")?;

    app.press("role:button[Empty trash]")?;
    app.wait_for("Destroy 1 card? This cannot be undone.")?;
    app.press_key("escape")?;
    app.wait_for_gone("Destroy 1 card? This cannot be undone.", FIVE)?;

    // Must remain on Trash with the trashed card still intact, not navigate to Dashboard.
    app.wait_for("gato")?;
    app.wait_for("role:button[Empty trash]")?;
    assert!(
        !app.screen().shows("Reviewed today"),
        "Escape from Empty trash dialog must stay on Trash"
    );
    Ok(())
}

#[test]
fn study_card_uses_preview_font_size_and_updates_live() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = due_library_on_disk("study-font-size");
    let mut app = open_desktop_library(&root);
    open_all_cards(&mut app)?;
    app.wait_for("role:button[Review due 1]")?;
    app.press("role:button[Review due 1]")?;
    app.wait_for("role:button[Show answer]")?;
    app.wait_for("gato")?;

    let initial = app.screen().span_style("text:gato")?.font_size;
    assert_eq!(initial, px(18.0), "default preview font size is 18pt");

    app.press_key(",")?;
    app.wait_for("id:settings-modal")?;
    app.clear("label:Preview font size")?;
    app.type_text("label:Preview font size", "20")?;
    app.press("role:button[Apply preview font size]")?;
    app.wait_for("id:font-size-preview >> text:/20 pt/")?;

    app.press_key("escape")?;
    app.wait_for_gone("id:settings-modal", FIVE)?;
    app.wait_for("gato")?;
    let updated = app.screen().span_style("text:gato")?.font_size;
    assert_eq!(
        updated,
        px(20.0),
        "study card text should update live to 20pt"
    );
    Ok(())
}

#[test]
fn settings_shortcuts_section_escape_does_not_leave_underlying_screen() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = two_decks_on_disk("settings-shortcuts-escape");
    let mut app = open_desktop_library(&root);
    app.wait_for("role:treeitem[Biology]")?;
    app.press("role:treeitem[Biology]")?;
    app.wait_for("perro")?;

    // 1. Escape in Settings -> Shortcuts must record dismissal (not clear overlay_dismissed_ms)
    //    so a rapid second Escape within ESCAPE_ONCE stays on Biology.
    app.press("Settings")?;
    app.wait_for("id:settings-modal")?;
    app.press("role:button[Shortcuts]")?;
    app.wait_for("Keyboard shortcuts")?;
    app.press_keys(&["escape", "escape"])?;
    app.wait_for_gone("id:settings-modal", FIVE)?;
    app.wait_for("perro")?;
    assert!(
        !app.screen().shows("Reviewed today"),
        "Escape in Settings -> Shortcuts must arm ESCAPE_ONCE so an immediate Escape stays on Biology"
    );

    // 2. Same for Jump to… (`cmd+k`) Escape over Biology.
    app.press_key("cmd+k")?;
    app.wait_for(JUMP)?;
    app.press_keys(&["escape", "escape"])?;
    app.wait_for_gone(JUMP, FIVE)?;
    app.wait_for("perro")?;
    assert!(
        !app.screen().shows("Reviewed today"),
        "Escape in Jump to... must arm ESCAPE_ONCE so an immediate Escape stays on Biology"
    );

    // 3. Same for Shortcuts modal (`shift+/`) Escape over Biology.
    app.press_key("shift+/")?;
    app.wait_for("Keyboard shortcuts")?;
    app.press_keys(&["escape", "escape"])?;
    app.wait_for_gone("Keyboard shortcuts", FIVE)?;
    app.wait_for("perro")?;
    assert!(
        !app.screen().shows("Reviewed today"),
        "Escape in Shortcuts modal must arm ESCAPE_ONCE so an immediate Escape stays on Biology"
    );

    // 4. Explicit Close button (`close_overlay`) clears ESCAPE_ONCE immediately, and Settings -> Shortcuts
    //    Escape over a Study session does not leave the session.
    app.press("Settings")?;
    app.wait_for("id:settings-modal")?;
    app.press("role:button[Close settings]")?;
    app.press_key("escape")?;
    app.wait_for_gone("id:settings-modal", FIVE)?;
    app.wait_for("Reviewed today")?;

    drop(app);
    let root = due_library_on_disk("settings-shortcuts-study-escape");
    let mut app = open_desktop_library(&root);
    open_all_cards(&mut app)?;
    app.wait_for("role:button[Review due 1]")?;
    app.press("role:button[Review due 1]")?;
    app.wait_for("role:button[Show answer]")?;
    app.wait_for("gato")?;
    app.press_key(",")?;
    app.wait_for("id:settings-modal")?;
    app.press("role:button[Shortcuts]")?;
    app.wait_for("Keyboard shortcuts")?;
    app.press_keys(&["escape", "escape"])?;
    app.wait_for_gone("id:settings-modal", FIVE)?;
    app.wait_for("role:button[Show answer]")?;
    app.wait_for("gato")?;
    assert!(
        app.screen().shows("gato") && app.screen().matches("role:button[Show answer]")?,
        "Escape in Settings -> Shortcuts over Study must arm ESCAPE_ONCE and keep the session open"
    );
    Ok(())
}

#[test]
fn inner_select_escape_then_modal_escape_preserves_underlying_screen() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = two_decks_on_disk("select-escape-guard");
    let mut app = open_desktop_library(&root);
    app.wait_for("role:treeitem[Biology]")?;
    app.press("role:treeitem[Biology]")?;
    app.wait_for("perro")?;

    app.press("Settings")?;
    app.wait_for("id:settings-modal")?;
    app.press("role:button[Import & Export]")?;
    app.wait_for("label:Target deck")?;
    app.press("label:Target deck")?;
    app.wait_for("role:option[Biology]")?;

    // First Escape closes only the inner Target deck dropdown; Settings stays open.
    app.press_key("escape")?;
    app.wait_for_gone("role:option[Biology]", FIVE)?;
    app.wait_for("id:settings-modal")?;

    // Second Escape closes Settings and stays on Biology, with ESCAPE_ONCE armed for rapid Escape.
    app.press_keys(&["escape", "escape"])?;
    app.wait_for_gone("id:settings-modal", FIVE)?;
    app.wait_for("perro")?;
    assert!(
        !app.screen().shows("Reviewed today"),
        "inner select Escape must not leave a stale flag that disables ESCAPE_ONCE on modal close"
    );

    // Repeat over a Study session so a stale flag or premature clear cannot leak into Study Leave.
    drop(app);
    let root = due_library_on_disk("select-escape-study-guard");
    let mut app = open_desktop_library(&root);
    open_all_cards(&mut app)?;
    app.wait_for("role:button[Review due 1]")?;
    app.press("role:button[Review due 1]")?;
    app.wait_for("role:button[Show answer]")?;
    app.wait_for("gato")?;
    app.press_key(",")?;
    app.wait_for("id:settings-modal")?;
    app.press("role:button[Import & Export]")?;
    app.wait_for("label:Target deck")?;
    app.press("label:Target deck")?;
    app.wait_for("role:option[Spanish]")?;
    app.press_key("escape")?;
    app.wait_for_gone("role:option[Spanish]", FIVE)?;
    app.wait_for("id:settings-modal")?;
    app.press_key("escape")?;
    app.wait_for_gone("id:settings-modal", FIVE)?;
    app.wait_for("role:button[Show answer]")?;
    app.wait_for("gato")?;
    Ok(())
}

#[test]
fn fullscreen_editor_settings_and_jump_escape_and_history_blocked() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("fullscreen-editor-overlay");
    let mut app = open_desktop_library(&root);
    open_all_cards(&mut app)?;
    app.wait_for("role:button[gato]")?;
    app.press("role:button[gato]")?;
    app.wait_for("role:button[Expand]")?;
    app.press("role:button[Expand]")?;
    app.wait_for("role:button[Shrink]")?;

    // Open Settings over FullScreen Editor: ToggleHistory (`h` / `cmd+i`) must be blocked and Escape
    // must close Settings cleanly without closing the FullScreen Editor.
    app.press("Settings")?;
    app.wait_for("id:settings-modal")?;
    app.press_key("h")?;
    app.press_key("cmd+i")?;
    assert!(
        !app.screen().matches("id:inspector")? && !app.screen().shows("Review history"),
        "ToggleHistory must be blocked while Settings is open over FullScreen Editor"
    );
    app.press_key("escape")?;
    app.wait_for_gone("id:settings-modal", FIVE)?;
    app.wait_for("role:button[Shrink]")?;
    app.wait_for("label:Card source")?;
    assert!(!app.screen().shows("Save this card before leaving?"));

    // Dirty FullScreen Editor: Escape over Settings must not open "Save this card before leaving?".
    app.type_text("label:Card source", "!")?;
    app.wait_for("Unsaved")?;
    app.press("Settings")?;
    app.wait_for("id:settings-modal")?;
    app.press_key("escape")?;
    app.wait_for_gone("id:settings-modal", FIVE)?;
    app.wait_for("Unsaved")?;
    app.wait_for("role:button[Shrink]")?;
    assert!(!app.screen().shows("Save this card before leaving?"));

    // Jump to… over FullScreen Editor: Escape closes only Jump to….
    app.press("Jump to…")?;
    app.wait_for(JUMP)?;
    app.press_key("escape")?;
    app.wait_for_gone(JUMP, FIVE)?;
    app.wait_for("role:button[Shrink]")?;
    assert!(!app.screen().shows("Save this card before leaving?"));
    Ok(())
}

#[test]
fn shell_has_no_outer_titlebar_padding_and_sidebar_starts_at_top() -> Result<(), String> {
    struct NoopWindows;
    impl nsh_core::desktop::WindowBackend for NoopWindows {
        fn command(&self, _: nsh_core::NodeId, _: &nsh_core::desktop::DesktopCommand) {}
    }

    let mut config = EngineConfig::new(Root::of::<Probe>());
    config.environment.os = nsh_core::platform::Os::MacOs;
    config.environment.idiom = nsh_core::platform::Idiom::Desktop;
    config.environment.title_bar = nsh_core::geometry::Edges {
        top: px(32.0),
        left: px(78.0),
        ..Default::default()
    };
    config.windows = Some(std::sync::Arc::new(NoopWindows));
    config.viewport = size(px(1200.0), px(900.0));
    let mut app = Headless::start(config).unwrap();
    app.wait_for("Jump to…")?;

    let sidebar_col = app
        .screen()
        .layout("id:sidebar-column")?
        .ok_or("missing sidebar-column")?;
    assert_eq!(
        sidebar_col.bounds.origin.y.0, 0.0,
        "sidebar-column must start at y = 0: {:?}",
        sidebar_col.bounds
    );
    assert_eq!(
        sidebar_col.bounds.size.height.0, 900.0,
        "sidebar-column must fill full height: {:?}",
        sidebar_col.bounds
    );

    let jump_to = app
        .screen()
        .layout("text:Jump to…")?
        .ok_or("missing Jump to…")?;
    assert!(
        jump_to.bounds.origin.y.0 >= 32.0,
        "Jump to… must sit below title_bar().top (32pt): {:?}",
        jump_to.bounds
    );

    let work_area = app
        .screen()
        .layout("id:work-area")?
        .ok_or("missing work-area")?;
    assert_eq!(
        work_area.bounds.origin.y.0, 0.0,
        "work-area must start at y = 0: {:?}",
        work_area.bounds
    );
    assert_eq!(
        work_area.bounds.size.height.0, 900.0,
        "work-area must fill full height: {:?}",
        work_area.bounds
    );

    let chrome = app
        .screen()
        .layout("id:window-chrome")?
        .ok_or("missing window-chrome")?;
    assert!(
        chrome.bounds.origin.y.0 >= 0.0
            && chrome.bounds.origin.y.0 + chrome.bounds.size.height.0 <= 50.0,
        "window-chrome must sit inside the 50pt titlebar strip: {:?}",
        chrome.bounds
    );

    let work_pane = app
        .screen()
        .layout("id:work-pane")?
        .ok_or("missing work-pane")?;
    let right_gap = 1200.0 - (work_pane.bounds.origin.x.0 + work_pane.bounds.size.width.0);
    let bottom_gap = 900.0 - (work_pane.bounds.origin.y.0 + work_pane.bounds.size.height.0);
    assert_eq!(
        work_pane.bounds.origin.y.0, 8.0,
        "work-pane top gap must equal 8pt: {:?}",
        work_pane.bounds
    );
    assert_eq!(
        right_gap, 8.0,
        "work-pane right gap must equal 8pt: {:?}",
        work_pane.bounds
    );
    assert_eq!(
        bottom_gap, 8.0,
        "work-pane bottom gap must equal 8pt: {:?}",
        work_pane.bounds
    );

    let dashboard_content = app
        .screen()
        .layout("id:dashboard-content")?
        .ok_or("missing dashboard-content")?;
    assert_eq!(
        dashboard_content.bounds.origin.y.0, 9.0,
        "dashboard-content must start immediately inside work-pane's 8pt top gap + 1pt border: {:?}",
        dashboard_content.bounds
    );
    let reviewed = app
        .screen()
        .layout("text:Reviewed today")?
        .ok_or("missing Reviewed today")?;
    assert!(
        reviewed.bounds.origin.y.0 >= 32.0,
        "Dashboard card text must clear 32pt: {:?}",
        reviewed.bounds
    );

    app.press("Hide sidebar")?;
    app.wait_for("id:faux-unhide-sidebar")?;
    let collapsed_pane = app
        .screen()
        .layout("id:work-pane")?
        .ok_or("missing collapsed work-pane")?;
    assert_eq!(collapsed_pane.bounds.origin.x.0, 8.0);
    assert_eq!(collapsed_pane.bounds.origin.y.0, 8.0);
    assert_eq!(collapsed_pane.bounds.size.width.0, 1184.0);
    assert_eq!(collapsed_pane.bounds.size.height.0, 884.0);

    let collapsed_chrome = app
        .screen()
        .view_style("id:window-chrome")?
        .ok_or("missing window-chrome style")?;
    assert_eq!(
        collapsed_chrome.effective_opacity, 0.0,
        "window-chrome must auto-hide at rest until hovered"
    );
    let unhide = app
        .screen()
        .layout("id:faux-unhide-sidebar")?
        .ok_or("missing faux-unhide-sidebar")?;
    assert!(
        unhide.bounds.origin.y.0 >= 0.0
            && unhide.bounds.origin.y.0 + unhide.bounds.size.height.0 <= 50.0,
        "faux-unhide-sidebar must sit inside the top 50pt band: {:?}",
        unhide.bounds
    );
    Ok(())
}

#[test]
fn title_bar_shows_native_controls_at_rex_offset_only_while_chrome_is_shown() {
    use nsh_core::desktop::{TitleBarControls, TitleBarStyle};
    use typr::ui::window_controls::title_bar;

    let shown = title_bar(true);
    assert_eq!(shown.style, TitleBarStyle::Hidden);
    assert_eq!(shown.controls, TitleBarControls::System);
    assert_eq!(
        shown.controls_offset.map(|offset| (offset.x.0, offset.y.0)),
        Some((17.0, 17.0))
    );

    let hidden = title_bar(false);
    assert_eq!(
        hidden.controls,
        TitleBarControls::App,
        "hidden chrome hands the controls to the app, which draws none"
    );
}

#[component]
fn DesktopShellProbe() -> impl IntoElement {
    use std::path::PathBuf;
    use std::rc::Rc;
    use std::sync::Arc;
    use typr_core::store::{Db, Handle, Store};
    use typr_core::time::SystemClock;

    typr::ui::tokens::install();
    let dir = PathBuf::from(std::env::var_os("TYPR_DATA_DIR").expect("TYPR_DATA_DIR"));
    let db = Db::open(&dir.join("typr.sqlite3")).expect("open test library");
    let wake = Arc::new(typr::shell::WakeSignal::new());
    let handle = Handle::spawn(db, Box::new(SystemClock), wake.waker()).expect("spawn handle");
    let snapshot = (*handle.snapshot()).clone();
    typr::shell::shell_over(
        Some((Rc::new(handle), wake)),
        snapshot,
        true,
        typr::pages::settings::LibraryInfo::default(),
        None,
    )
}

#[component]
fn SidebarBgRef() -> impl IntoElement {
    typr::ui::tokens::install();
    view()
        .test_id("ref")
        .bg(typr::ui::tokens::sidebar_bg)
        .child(text("ref"))
}

#[component]
fn BackdropRef() -> impl IntoElement {
    typr::ui::tokens::install();
    view()
        .test_id("ref")
        .bg(typr::ui::tokens::review_backdrop)
        .child(text("ref"))
}

#[component]
fn BackgroundRef() -> impl IntoElement {
    typr::ui::tokens::install();
    view()
        .test_id("ref")
        .bg(typr::ui::tokens::background)
        .child(text("ref"))
}

fn ref_fill<C: nsh_core::element::Component>(scheme: nsh_core::platform::ColorScheme) -> u32
where
    C::Props: Default,
{
    let mut cfg = EngineConfig::new(Root::of::<C>());
    cfg.environment.color_scheme = scheme;
    let mut app = Headless::start(cfg).unwrap();
    app.first_render().unwrap();
    app.screen()
        .view_style("id:ref")
        .unwrap()
        .and_then(|s| s.background_color)
        .expect("ref background color")
}

#[test]
fn theme_switch_repaints_full_height_sidebar_and_study_backdrop() -> Result<(), String> {
    use nsh_core::platform::ColorScheme;

    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = due_library_on_disk("theme-switch-full-chrome");
    {
        let db = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
        db.apply(
            &typr_core::store::Command::SetSetting {
                key: typr_core::model::SettingKey::Theme,
                value: typr_core::model::SettingValue::Theme(typr_core::model::Theme::Light),
            },
            1,
        )
        .unwrap();
    }
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };

    let light_sidebar = ref_fill::<SidebarBgRef>(ColorScheme::Light);
    let dark_sidebar = ref_fill::<SidebarBgRef>(ColorScheme::Dark);
    let light_backdrop = ref_fill::<BackdropRef>(ColorScheme::Light);
    let dark_backdrop = ref_fill::<BackdropRef>(ColorScheme::Dark);
    let light_bg = ref_fill::<BackgroundRef>(ColorScheme::Light);
    let dark_bg = ref_fill::<BackgroundRef>(ColorScheme::Dark);
    assert_ne!(light_sidebar, dark_sidebar);
    assert_ne!(light_backdrop, dark_backdrop);
    assert_ne!(light_bg, dark_bg);

    struct NoopWindows;
    impl nsh_core::desktop::WindowBackend for NoopWindows {
        fn command(&self, _: nsh_core::NodeId, _: &nsh_core::desktop::DesktopCommand) {}
    }

    let mut config = EngineConfig::new(Root::of::<DesktopShellProbe>());
    config.environment.os = nsh_core::platform::Os::MacOs;
    config.environment.idiom = nsh_core::platform::Idiom::Desktop;
    config.environment.title_bar = nsh_core::geometry::Edges {
        top: px(32.0),
        left: px(78.0),
        ..Default::default()
    };
    config.windows = Some(std::sync::Arc::new(NoopWindows));
    config.viewport = size(px(1200.0), px(900.0));
    let mut app = Headless::start(config).unwrap();
    app.wait_for("Jump to…")?;

    let sidebar_col = app
        .screen()
        .layout("id:sidebar-column")?
        .ok_or("missing sidebar-column")?;
    assert_eq!(sidebar_col.bounds.origin.y.0, 0.0);
    assert_eq!(sidebar_col.bounds.size.height.0, 900.0);
    assert_eq!(
        app.screen()
            .view_style("id:sidebar-column")?
            .and_then(|s| s.background_color),
        Some(light_sidebar),
        "sidebar_bg must start light"
    );
    assert_eq!(
        app.screen()
            .view_style("id:work-pane")?
            .and_then(|s| s.background_color),
        Some(light_bg),
        "work-pane background must start light"
    );

    // Switch Light -> Dark via Settings while sidebar is visible.
    app.press("Settings")?;
    app.wait_for("id:settings-modal")?;
    app.press("Dark")?;
    app.press_key("escape")?;
    app.wait_for_gone("id:settings-modal", FIVE)?;

    assert_eq!(
        app.screen()
            .layout("id:sidebar-column")?
            .ok_or("missing sidebar-column")?
            .bounds
            .origin
            .y
            .0,
        0.0
    );
    assert_eq!(
        app.screen()
            .view_style("id:sidebar-column")?
            .and_then(|s| s.background_color),
        Some(dark_sidebar),
        "sidebar_bg must repaint to dark without stale strip"
    );
    assert_eq!(
        app.screen()
            .view_style("id:work-pane")?
            .and_then(|s| s.background_color),
        Some(dark_bg),
        "work-pane must repaint to dark"
    );

    // Enter Study: review-backdrop fills the inset work-pane with uniform 8pt outer gaps.
    app.press("role:button[Review]")?;
    app.wait_for("role:button[Show answer]")?;
    app.wait_for("id:study-screen")?;
    app.wait_for("id:review-canvas")?;
    let study_root = app
        .screen()
        .layout("id:study-screen")?
        .ok_or("missing study-screen")?;
    assert_eq!(study_root.bounds.origin.y.0, 9.0);
    assert_eq!(study_root.bounds.size.height.0, 882.0);
    assert_eq!(
        app.screen()
            .view_style("id:study-screen")?
            .and_then(|s| s.background_color),
        Some(dark_backdrop),
        "study-screen must paint dark review-backdrop inside work-pane"
    );
    assert_eq!(
        app.screen()
            .view_style("id:review-canvas")?
            .and_then(|s| s.background_color),
        Some(dark_backdrop),
        "review-canvas must paint dark review-backdrop"
    );
    let progress = app
        .screen()
        .layout("id:review-progress")?
        .ok_or("missing review-progress")?;
    assert!(
        progress.bounds.origin.y.0 >= 32.0,
        "Study header must clear title_bar().top: {:?}",
        progress.bounds
    );
    app.wait_for("id:faux-unhide-sidebar")?;
    assert_eq!(
        app.screen()
            .view_style("id:window-chrome")?
            .ok_or("missing window-chrome style")?
            .effective_opacity,
        0.0
    );

    // Toggle Dark -> Light live while Study is open.
    app.press_key(",")?;
    app.wait_for("id:settings-modal")?;
    app.press("Light")?;
    app.press_key("escape")?;
    app.wait_for_gone("id:settings-modal", FIVE)?;

    assert_eq!(
        app.screen()
            .layout("id:study-screen")?
            .ok_or("missing study-screen")?
            .bounds
            .origin
            .y
            .0,
        9.0
    );
    assert_eq!(
        app.screen()
            .view_style("id:study-screen")?
            .and_then(|s| s.background_color),
        Some(light_backdrop),
        "study-screen must repaint live to light review-backdrop inside work-pane"
    );
    assert_eq!(
        app.screen()
            .view_style("id:review-canvas")?
            .and_then(|s| s.background_color),
        Some(light_backdrop),
        "review-canvas must repaint live to light review-backdrop"
    );

    // Leave Study and verify sidebar-column also repainted to Light.
    app.press_key("escape")?;
    app.wait_for("id:sidebar-column")?;
    assert_eq!(
        app.screen()
            .view_style("id:sidebar-column")?
            .and_then(|s| s.background_color),
        Some(light_sidebar),
        "sidebar_bg must match Light after leaving Study"
    );
    Ok(())
}

#[test]
fn window_title_syncs_with_active_screen_and_scope() -> Result<(), String> {
    use nsh_core::{Command, MountItem, desktop::DesktopCommand};
    use std::sync::{Arc, Mutex};

    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = due_library_on_disk("window-title-sync");
    let mut app = open_desktop_library(&root);
    app.wait_for("Reviewed today")?;

    let titles: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&titles);
    app.observe(move |_, batch| {
        for item in &batch.items {
            if let MountItem::Command {
                command: Command::Desktop(desktop),
                ..
            } = item
                && let DesktopCommand::SetAttributes(attrs) = desktop.as_ref()
                && let Some(title) = &attrs.title
            {
                sink.lock().unwrap().push(title.clone());
            }
        }
    });

    app.press("role:treeitem[Due today]")?;
    app.wait_for("role:button[Review due 1]")?;

    app.press("role:treeitem[All cards]")?;
    app.wait_for("role:button[gato]")?;

    app.press("role:treeitem[Spanish]")?;
    app.wait_for("role:button[Review due 1]")?;

    app.press("role:button[Review due 1]")?;
    app.wait_for("Reviewing Spanish")?;

    app.press_key("escape")?;
    app.wait_for("role:button[Review due 1]")?;

    app.press("Trash")?;
    app.wait_for("Trash is empty")?;

    app.press("role:treeitem[Home]")?;
    app.wait_for("Reviewed today")?;

    let recorded = titles.lock().unwrap().clone();
    assert_eq!(
        recorded,
        vec![
            "Due today",
            "All cards",
            "Spanish",
            "Reviewing Spanish",
            "Spanish",
            "Trash",
            "Home",
        ],
        "expected OS window title to track active object: {recorded:?}"
    );
    Ok(())
}

#[test]
fn deck_header_uses_icon_breadcrumb_and_keycap_search() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut app = open_desktop_library(&nested_on_disk("header-icon-keycap"));
    app.wait_for("role:treeitem[Spanish]")?;
    app.press("role:treeitem[Spanish]")?;
    app.press("role:treeitem[Spanish]")?;
    app.wait_for("role:treeitem[Verbs]")?;
    app.press("role:treeitem[Verbs]")?;
    app.wait_for("role:button[Home]")?;
    app.wait_for("role:button[Spanish]")?;
    app.wait_for("text:Search cards")?;

    let home_btn = app
        .screen()
        .layout("role:button[Home]")?
        .ok_or("missing Home breadcrumb button")?;
    let home_icon = app
        .screen()
        .layout("id:crumb-icon:Home")?
        .ok_or("missing Home breadcrumb icon")?;
    assert_eq!(home_icon.bounds.size.width.0, 14.0);
    assert_eq!(home_icon.bounds.size.height.0, 14.0);
    assert!(
        home_icon.bounds.origin.x.0 >= home_btn.bounds.origin.x.0 - 0.5
            && home_icon.bounds.origin.x.0 + home_icon.bounds.size.width.0
                < home_btn.bounds.origin.x.0 + home_btn.bounds.size.width.0,
        "home icon {home_icon:?} should sit beside Home label inside {home_btn:?}"
    );
    assert_eq!(
        app.screen().count("id:crumb-icon:Spanish")?,
        0,
        "non-home crumbs should not show an icon"
    );

    assert_eq!(
        app.screen().count("text:›")?,
        0,
        "breadcrumbs must use ChevronRight icon, not typographic ›"
    );
    let chord = typr::components::sidebar::search_chord();
    assert!(!chord.is_empty(), "expected non-empty search chord");
    assert_eq!(
        app.screen().count(&format!("text:Search cards  {chord}"))?,
        0,
        "search placeholder must not concatenate chord"
    );
    let search = app
        .screen()
        .layout("text:Search cards")?
        .ok_or("missing Search cards placeholder")?;
    let keycap = app
        .screen()
        .layout(&format!("text:{chord}"))?
        .ok_or("missing search keycap")?;
    assert!(
        keycap.bounds.origin.x.0 > search.bounds.origin.x.0,
        "keycap {keycap:?} should sit at trailing edge beside {search:?}"
    );

    app.type_text("text:/^Search cards/", "zzz")?;
    app.wait_for_gone(&format!("text:{chord}"), FIVE)?;
    Ok(())
}

#[test]
fn empty_due_today_offers_review_new_when_new_cards_exist_and_omits_when_zero() -> Result<(), String>
{
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root_with_new = empty_library_on_disk("due-zero-three-new");
    {
        let db = typr_core::store::Db::open(&root_with_new.join("typr.sqlite3")).unwrap();
        let deck = db.snapshot().unwrap().decks[0].id;
        for front in ["uno", "dos", "tres"] {
            db.apply(
                &typr_core::store::Command::CreateCard {
                    deck,
                    markdown: format!("{front}\n---\nnumber"),
                },
                0,
            )
            .unwrap();
        }
    }
    let mut app = open_desktop_library(&root_with_new);
    app.wait_for("role:treeitem[Due today]")?;
    app.press("role:treeitem[Due today]")?;
    app.wait_for("Nothing is due. You're done for today")?;
    assert_eq!(
        app.screen().count("role:button[Review new 3]")?,
        2,
        "Review new 3 should appear in both header and empty state"
    );
    let due_heading = app
        .screen()
        .layout("text:Due today >> nth=2")?
        .ok_or("missing Due today heading")?;
    let empty_msg = app
        .screen()
        .layout("text:Nothing is due. You're done for today")?
        .ok_or("missing empty Due today message")?;
    assert!(
        (empty_msg.bounds.origin.x.0 - due_heading.bounds.origin.x.0).abs() < 1.0,
        "empty Due today message x ({}) should align with heading x ({})",
        empty_msg.bounds.origin.x.0,
        due_heading.bounds.origin.x.0
    );
    app.press("role:button[Review new 3] >> nth=1")?;
    app.wait_for("role:button[Show answer]")?;
    drop(app);

    let root_zero = empty_library_on_disk("due-zero-zero");
    let mut app_zero = open_desktop_library(&root_zero);
    app_zero.wait_for("role:treeitem[Due today]")?;
    app_zero.press("role:treeitem[Due today]")?;
    app_zero.wait_for("Nothing is due. You're done for today")?;
    assert_eq!(
        app_zero.screen().count("text:/^Review new/")?,
        0,
        "no Review new CTA when new == 0"
    );
    assert!(
        !app_zero.screen().enabled("role:button[Cram]")?,
        "no enabled review CTA when both due and new are zero"
    );
    Ok(())
}

#[test]
fn empty_library_offers_new_card_action() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = empty_library_on_disk("empty-all-action");
    let mut app = open_desktop_library(&root);
    open_all_cards(&mut app)?;
    app.wait_for("No cards yet")?;
    assert_eq!(
        app.screen().count("role:button[New card]")?,
        2,
        "New card should appear in both header and empty state"
    );
    app.press("role:button[New card] >> nth=1")?;
    app.wait_for("Attach image…")?;
    Ok(())
}

#[test]
fn application_menu_covers_every_keymap_command_and_standard_roles() {
    use nsh_core::desktop::MenuRole;
    use nsh_core::keymap::When;
    use typr::keymap::{ALL, Command, Surface, chord_of};
    use typr::shell::menu::{
        MenuDescriptor, MenuState, chord_to_shortcut_str, describe_application_menu,
    };

    let library_state = MenuState {
        overlay_open: false,
        screen_is_library: true,
        screen_is_dashboard: false,
        screen_is_study: false,
        study_in_session: false,
        study_can_reveal: false,
        study_can_grade: false,
        screen_is_editor: false,
        editor_can_save: false,
        has_selection: true,
        has_due: true,
        has_new: true,
        can_cram: true,
        library_open: true,
        sidebar_open: true,
    };
    let descriptors: Vec<MenuDescriptor> = describe_application_menu(&library_state);

    let mut top_menus: Vec<&str> = Vec::new();
    for desc in &descriptors {
        if top_menus.last().copied() != Some(desc.menu) {
            top_menus.push(desc.menu);
        }
    }
    assert_eq!(
        top_menus,
        vec!["typr", "Edit", "View", "Study", "Cards", "Window", "Help"]
    );

    fn find_cmd(list: &[MenuDescriptor], cmd: Command) -> &MenuDescriptor {
        list.iter()
            .find(|d| d.command == Some(cmd))
            .unwrap_or_else(|| panic!("missing menu descriptor for {cmd:?}"))
    }
    fn find_role(list: &[MenuDescriptor], role: MenuRole) -> &MenuDescriptor {
        list.iter()
            .find(|d| d.role == Some(role))
            .unwrap_or_else(|| panic!("missing menu descriptor for role {role:?}"))
    }

    // Every command in typr::keymap::ALL appears with its shortcut string.
    for &cmd in ALL {
        let desc = find_cmd(&descriptors, cmd);
        let chord = chord_of(Surface::Library, cmd)
            .or_else(|| chord_of(Surface::Session, cmd))
            .or_else(|| chord_of(Surface::Editor, cmd))
            .unwrap_or_else(|| panic!("no chord for {cmd:?}"));
        let expected_shortcut = chord_to_shortcut_str(chord);
        assert_eq!(
            desc.shortcut.as_deref(),
            Some(expected_shortcut.as_str()),
            "shortcut mismatch for {cmd:?}"
        );
        // Review Focus #4 (R5): every non-mod shortcut uses When::NotEditing.
        if !expected_shortcut.starts_with("mod+") {
            assert_eq!(
                desc.when,
                When::NotEditing,
                "single/non-mod shortcut {expected_shortcut:?} for {cmd:?} must use When::NotEditing"
            );
        } else {
            assert!(
                matches!(desc.when, When::Auto | When::Always),
                "mod shortcut {expected_shortcut:?} for {cmd:?} should allow global dispatch"
            );
        }
    }

    // Standard macOS roles and items.
    let about = find_role(&descriptors, MenuRole::About);
    assert_eq!(about.menu, "typr");
    let settings = find_cmd(&descriptors, Command::Settings);
    assert_eq!(settings.menu, "typr");
    assert_eq!(settings.label, "Settings…");
    assert_eq!(settings.shortcut.as_deref(), Some("mod+,"));
    for role in [
        MenuRole::Hide,
        MenuRole::HideOthers,
        MenuRole::ShowAll,
        MenuRole::Quit,
    ] {
        assert_eq!(find_role(&descriptors, role).menu, "typr");
    }
    for role in [
        MenuRole::Undo,
        MenuRole::Redo,
        MenuRole::Cut,
        MenuRole::Copy,
        MenuRole::Paste,
        MenuRole::SelectAll,
    ] {
        assert_eq!(find_role(&descriptors, role).menu, "Edit");
    }
    assert_eq!(find_cmd(&descriptors, Command::ToggleSidebar).menu, "View");
    assert_eq!(find_cmd(&descriptors, Command::ShowPalette).menu, "View");
    assert_eq!(
        find_role(&descriptors, MenuRole::ToggleFullScreen).menu,
        "View"
    );
    for role in [MenuRole::Minimize, MenuRole::Zoom, MenuRole::Close] {
        assert_eq!(find_role(&descriptors, role).menu, "Window");
    }
    let shortcuts = find_cmd(&descriptors, Command::ShowShortcuts);
    assert_eq!(shortcuts.menu, "Help");
    assert_eq!(shortcuts.label, "Keyboard shortcuts");

    // Enabled state transitions across MenuState.
    assert!(find_cmd(&descriptors, Command::StartNewSession).enabled);
    assert!(find_cmd(&descriptors, Command::StartDueSession).enabled);
    assert!(find_cmd(&descriptors, Command::EditCard).enabled);
    assert!(find_cmd(&descriptors, Command::FocusSearch).enabled);
    assert!(find_cmd(&descriptors, Command::SelectionNext).enabled);
    assert!(!find_cmd(&descriptors, Command::Reveal).enabled);
    assert!(!find_cmd(&descriptors, Command::Save).enabled);
    assert!(!find_cmd(&descriptors, Command::PreviewCard).enabled);
    assert_eq!(
        find_cmd(&descriptors, Command::Save).shortcut.as_deref(),
        Some("mod+s")
    );

    let no_new_no_sel = describe_application_menu(&MenuState {
        has_new: false,
        has_due: false,
        has_selection: false,
        ..library_state.clone()
    });
    assert!(!find_cmd(&no_new_no_sel, Command::StartNewSession).enabled);
    assert!(!find_cmd(&no_new_no_sel, Command::StartDueSession).enabled);
    assert!(!find_cmd(&no_new_no_sel, Command::EditCard).enabled);

    let closed_lib = describe_application_menu(&MenuState {
        library_open: false,
        ..library_state.clone()
    });
    assert!(!find_cmd(&closed_lib, Command::StartNewSession).enabled);
    assert!(!find_cmd(&closed_lib, Command::NewCard).enabled);
    assert!(!find_cmd(&closed_lib, Command::FocusSearch).enabled);
    assert!(!find_cmd(&closed_lib, Command::SelectionNext).enabled);

    let dashboard_state = describe_application_menu(&MenuState {
        screen_is_library: false,
        screen_is_dashboard: true,
        ..library_state.clone()
    });
    assert!(find_cmd(&dashboard_state, Command::NewCard).enabled);
    assert!(find_cmd(&dashboard_state, Command::StartDueSession).enabled);
    assert!(find_cmd(&dashboard_state, Command::StartNewSession).enabled);
    assert!(!find_cmd(&dashboard_state, Command::CramSession).enabled);
    assert!(!find_cmd(&dashboard_state, Command::FocusSearch).enabled);
    assert!(!find_cmd(&dashboard_state, Command::SelectionNext).enabled);
    assert!(!find_cmd(&dashboard_state, Command::EditCard).enabled);

    let trash_state = describe_application_menu(&MenuState {
        screen_is_library: false,
        screen_is_dashboard: false,
        ..library_state.clone()
    });
    assert!(find_cmd(&trash_state, Command::Settings).enabled);
    assert!(find_cmd(&trash_state, Command::ToggleSidebar).enabled);
    assert!(find_cmd(&trash_state, Command::ShowPalette).enabled);
    assert!(find_cmd(&trash_state, Command::ShowShortcuts).enabled);
    assert!(!find_cmd(&trash_state, Command::NewCard).enabled);
    assert!(!find_cmd(&trash_state, Command::StartDueSession).enabled);
    assert!(!find_cmd(&trash_state, Command::FocusSearch).enabled);
    assert!(!find_cmd(&trash_state, Command::SelectionNext).enabled);

    // Save could otherwise run here, so its refusal is the overlay's doing.
    let overlay_state = describe_application_menu(&MenuState {
        overlay_open: true,
        screen_is_editor: true,
        editor_can_save: true,
        ..library_state.clone()
    });
    for &cmd in ALL {
        assert!(
            !find_cmd(&overlay_state, cmd).enabled,
            "{cmd:?} must be disabled when overlay_open is true"
        );
    }

    let study_before_reveal = describe_application_menu(&MenuState {
        screen_is_library: false,
        screen_is_study: true,
        study_in_session: true,
        study_can_reveal: true,
        study_can_grade: false,
        ..library_state.clone()
    });
    for cmd in [
        Command::Reveal,
        Command::Forward,
        Command::Back,
        Command::Shuffle,
        Command::Leave,
    ] {
        assert!(
            find_cmd(&study_before_reveal, cmd).enabled,
            "{cmd:?} before reveal"
        );
    }
    for cmd in [Command::GradeRemembered, Command::GradeForgot] {
        assert!(
            !find_cmd(&study_before_reveal, cmd).enabled,
            "{cmd:?} must be disabled before reveal"
        );
    }
    assert!(!find_cmd(&study_before_reveal, Command::StartDueSession).enabled);
    assert!(!find_cmd(&study_before_reveal, Command::NewCard).enabled);

    let study_revealed = describe_application_menu(&MenuState {
        screen_is_library: false,
        screen_is_study: true,
        study_in_session: true,
        study_can_reveal: false,
        study_can_grade: true,
        ..library_state.clone()
    });
    assert!(
        !find_cmd(&study_revealed, Command::Reveal).enabled,
        "Reveal must be disabled after answer is revealed"
    );
    for cmd in [
        Command::GradeRemembered,
        Command::GradeForgot,
        Command::Forward,
        Command::Back,
        Command::Shuffle,
        Command::Leave,
    ] {
        assert!(
            find_cmd(&study_revealed, cmd).enabled,
            "{cmd:?} after reveal"
        );
    }

    let study_summary = describe_application_menu(&MenuState {
        screen_is_library: false,
        screen_is_study: true,
        study_in_session: false,
        study_can_reveal: false,
        study_can_grade: false,
        ..library_state.clone()
    });
    assert!(
        find_cmd(&study_summary, Command::Leave).enabled,
        "Leave must remain enabled on Summary"
    );
    for cmd in [
        Command::Reveal,
        Command::GradeRemembered,
        Command::GradeForgot,
        Command::Forward,
        Command::Back,
        Command::Shuffle,
    ] {
        assert!(
            !find_cmd(&study_summary, cmd).enabled,
            "{cmd:?} must be disabled on Summary"
        );
    }

    let editor_clean_state = describe_application_menu(&MenuState {
        screen_is_library: false,
        screen_is_editor: true,
        editor_can_save: false,
        ..library_state.clone()
    });
    assert!(!find_cmd(&editor_clean_state, Command::Save).enabled);
    assert!(find_cmd(&editor_clean_state, Command::ToggleHistory).enabled);
    for cmd in [
        Command::AddRectangle,
        Command::WiderRectangle,
        Command::NarrowerRectangle,
        Command::TallerRectangle,
        Command::ShorterRectangle,
    ] {
        assert!(
            !find_cmd(&editor_clean_state, cmd).enabled,
            "{cmd:?} must be disabled until diagram menu handlers are wired"
        );
    }
    assert!(!find_cmd(&editor_clean_state, Command::StartDueSession).enabled);
    assert!(!find_cmd(&editor_clean_state, Command::NewCard).enabled);

    let editor_dirty_state = describe_application_menu(&MenuState {
        screen_is_library: false,
        screen_is_editor: true,
        editor_can_save: true,
        ..library_state
    });
    assert!(find_cmd(&editor_dirty_state, Command::Save).enabled);
}

#[test]
fn application_menu_emits_set_menu_reactively_and_triggers_actions() -> Result<(), String> {
    use nsh_core::{
        Command as NshCommand, EventKind, EventPayload, MountItem, PayloadValue, ROOT_ID,
        desktop::{DesktopCommand, Key as DesktopKey, MenuAction, MenuItem, MenuRole, Shortcut},
        keymap::When,
    };
    use std::sync::{Arc, Mutex};

    fn find_submenu<'a>(items: &'a [MenuItem], title: &str) -> &'a [MenuItem] {
        items
            .iter()
            .find_map(|item| match item {
                MenuItem::Submenu { label, items, .. } if label == title => Some(items.as_slice()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing submenu {title:?}"))
    }

    fn find_action<'a>(items: &'a [MenuItem], wanted: &str) -> &'a MenuAction {
        items
            .iter()
            .find_map(|item| match item {
                MenuItem::Action(action) if action.label == wanted => Some(action),
                MenuItem::Submenu { items, .. } => items.iter().find_map(|sub| match sub {
                    MenuItem::Action(action) if action.label == wanted => Some(action),
                    _ => None,
                }),
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing menu action {wanted:?}"))
    }

    fn has_role(items: &[MenuItem], role: MenuRole) -> bool {
        items.iter().any(|item| match item {
            MenuItem::Action(action) => action.role == Some(role),
            MenuItem::Submenu { items, .. } => has_role(items, role),
            MenuItem::Separator => false,
        })
    }

    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = due_library_on_disk("app-menu-reactive");
    {
        let db = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
        let deck = db.snapshot().unwrap().decks[0].id;
        db.apply(
            &typr_core::store::Command::CreateCard {
                deck,
                markdown: "nuevo\n---\nnew".to_owned(),
            },
            0,
        )
        .unwrap();
    }

    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut config = EngineConfig::new(Root::of::<typr::shell::App>());
    config.environment.os = nsh_core::platform::Os::MacOs;
    config.environment.idiom = nsh_core::platform::Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();

    let menus: Arc<Mutex<Vec<Vec<MenuItem>>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&menus);
    app.observe(move |_, batch| {
        for item in &batch.items {
            if let MountItem::Command {
                command: NshCommand::Desktop(desktop),
                ..
            } = item
                && let DesktopCommand::SetMenu(Some(items)) = desktop.as_ref()
            {
                sink.lock().unwrap().push(items.to_vec());
            }
        }
    });

    in_the_real_window(&mut app)?;
    app.wait_for("Reviewed today")?;

    let latest_menu = || -> Vec<MenuItem> {
        menus
            .lock()
            .unwrap()
            .last()
            .cloned()
            .expect("SetMenu command was emitted")
    };

    let initial = latest_menu();
    let titles: Vec<&str> = initial
        .iter()
        .filter_map(|item| match item {
            MenuItem::Submenu { label, .. } => Some(label.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        titles,
        vec!["typr", "Edit", "View", "Study", "Cards", "Window", "Help"]
    );

    let app_menu = find_submenu(&initial, "typr");
    assert!(has_role(app_menu, MenuRole::About));
    assert!(has_role(app_menu, MenuRole::Hide));
    assert!(has_role(app_menu, MenuRole::HideOthers));
    assert!(has_role(app_menu, MenuRole::ShowAll));
    assert!(has_role(app_menu, MenuRole::Quit));
    let settings_item = find_action(app_menu, "Settings…");
    assert_eq!(
        settings_item.shortcut,
        Some(Shortcut {
            meta: true,
            ..Shortcut::key(DesktopKey::Char(','))
        })
    );

    let edit_menu = find_submenu(&initial, "Edit");
    for role in [
        MenuRole::Undo,
        MenuRole::Redo,
        MenuRole::Cut,
        MenuRole::Copy,
        MenuRole::Paste,
        MenuRole::SelectAll,
    ] {
        assert!(has_role(edit_menu, role));
    }

    let window_menu = find_submenu(&initial, "Window");
    for role in [MenuRole::Minimize, MenuRole::Zoom, MenuRole::Close] {
        assert!(has_role(window_menu, role));
    }

    // Check R5: every unmodified bare-key shortcut in the emitted menu uses When::NotEditing.
    MenuItem::each_action(&initial, &mut |action| {
        if let Some(shortcut) = action.shortcut
            && !shortcut.meta
            && !shortcut.ctrl
        {
            assert_eq!(
                action.when,
                When::NotEditing,
                "menu item {:?} with shortcut {:?} must use When::NotEditing",
                action.label,
                shortcut
            );
        }
    });

    assert!(find_action(&initial, "Review cards that are due").enabled);
    assert!(find_action(&initial, "Review new cards").enabled);
    assert!(find_action(&initial, "New card").enabled);
    assert!(!find_action(&initial, "Edit the selected card").enabled);
    assert!(!find_action(&initial, "Reveal the side").enabled);
    assert_eq!(find_action(&initial, "Toggle Sidebar").checked, Some(true));

    // Selecting a card enables Edit the selected card reactively.
    open_all_cards(&mut app)?;
    app.wait_for("role:button[gato]")?;
    app.press_key("j")?;
    let after_select = latest_menu();
    assert!(find_action(&after_select, "Edit the selected card").enabled);

    // Triggering Toggle Sidebar via EventKind::Menu updates checked state reactively.
    let toggle_id = find_action(&after_select, "Toggle Sidebar").id;
    app.engine().control().dispatch_event(
        ROOT_ID,
        EventKind::Menu,
        EventPayload::Map(vec![("id", PayloadValue::Number(f64::from(toggle_id)))]),
    );
    app.wait_for_gone("Jump to…", FIVE)?;
    assert_eq!(
        find_action(&latest_menu(), "Toggle Sidebar").checked,
        Some(false)
    );
    let toggle_id = find_action(&latest_menu(), "Toggle Sidebar").id;
    app.engine().control().dispatch_event(
        ROOT_ID,
        EventKind::Menu,
        EventPayload::Map(vec![("id", PayloadValue::Number(f64::from(toggle_id)))]),
    );
    app.wait_for("Jump to…")?;
    assert_eq!(
        find_action(&latest_menu(), "Toggle Sidebar").checked,
        Some(true)
    );

    // Triggering Settings… via EventKind::Menu opens the Settings modal.
    let settings_id = find_action(&latest_menu(), "Settings…").id;
    app.engine().control().dispatch_event(
        ROOT_ID,
        EventKind::Menu,
        EventPayload::Map(vec![("id", PayloadValue::Number(f64::from(settings_id)))]),
    );
    app.wait_for("id:settings-modal")?;
    app.press("role:button[Close settings]")?;
    app.wait_for_gone("id:settings-modal", FIVE)?;

    // Triggering Review cards that are due enters Study and updates Study items reactively.
    let due_id = find_action(&latest_menu(), "Review cards that are due").id;
    app.engine().control().dispatch_event(
        ROOT_ID,
        EventKind::Menu,
        EventPayload::Map(vec![("id", PayloadValue::Number(f64::from(due_id)))]),
    );
    app.wait_for("role:button[Show answer]")?;
    let study_menu = latest_menu();
    assert!(find_action(&study_menu, "Reveal the side").enabled);
    assert!(!find_action(&study_menu, "Remembered").enabled);
    assert!(!find_action(&study_menu, "Forgot").enabled);
    assert!(find_action(&study_menu, "Forward").enabled);
    assert!(find_action(&study_menu, "Back").enabled);
    assert!(find_action(&study_menu, "Shuffle the queue").enabled);
    assert!(find_action(&study_menu, "Back to the library").enabled);
    assert!(!find_action(&study_menu, "Review cards that are due").enabled);
    assert!(!find_action(&study_menu, "New card").enabled);

    // Trigger Reveal: Reveal disables and grading items enable.
    let reveal_id = find_action(&study_menu, "Reveal the side").id;
    app.engine().control().dispatch_event(
        ROOT_ID,
        EventKind::Menu,
        EventPayload::Map(vec![("id", PayloadValue::Number(f64::from(reveal_id)))]),
    );
    app.wait_for("role:button[Remembered]")?;
    let revealed_menu = latest_menu();
    assert!(!find_action(&revealed_menu, "Reveal the side").enabled);
    assert!(find_action(&revealed_menu, "Remembered").enabled);
    assert!(find_action(&revealed_menu, "Forgot").enabled);
    assert!(find_action(&revealed_menu, "Forward").enabled);
    assert!(find_action(&revealed_menu, "Back").enabled);
    assert!(find_action(&revealed_menu, "Shuffle the queue").enabled);
    assert!(find_action(&revealed_menu, "Back to the library").enabled);

    // Trigger Remembered -> Surface::Summary: only Leave remains enabled.
    let remembered_id = find_action(&revealed_menu, "Remembered").id;
    app.engine().control().dispatch_event(
        ROOT_ID,
        EventKind::Menu,
        EventPayload::Map(vec![("id", PayloadValue::Number(f64::from(remembered_id)))]),
    );
    app.wait_for("text:You're done!")?;
    let summary_menu = latest_menu();
    assert!(!find_action(&summary_menu, "Reveal the side").enabled);
    assert!(!find_action(&summary_menu, "Remembered").enabled);
    assert!(!find_action(&summary_menu, "Forgot").enabled);
    assert!(!find_action(&summary_menu, "Forward").enabled);
    assert!(!find_action(&summary_menu, "Back").enabled);
    assert!(!find_action(&summary_menu, "Shuffle the queue").enabled);
    assert!(find_action(&summary_menu, "Back to the library").enabled);

    // Leave Study via menu.
    let leave_id = find_action(&summary_menu, "Back to the library").id;
    app.engine().control().dispatch_event(
        ROOT_ID,
        EventKind::Menu,
        EventPayload::Map(vec![("id", PayloadValue::Number(f64::from(leave_id)))]),
    );
    app.wait_for("role:button[gato]")?;
    assert!(!find_action(&latest_menu(), "Reveal the side").enabled);

    // Open Editor and verify Save/History enable while unwired diagram items remain disabled.
    app.press("role:button[gato]")?;
    app.wait_for("Attach image…")?;
    let editor_menu = latest_menu();
    assert!(!find_action(&editor_menu, "Save the card").enabled);
    assert!(find_action(&editor_menu, "Show this card's history").enabled);
    for label in [
        "Add a rectangle",
        "Widen the rectangle",
        "Narrow the rectangle",
        "Make the rectangle taller",
        "Make the rectangle shorter",
    ] {
        assert!(
            !find_action(&editor_menu, label).enabled,
            "{label} must remain disabled until wired"
        );
    }
    assert!(!find_action(&editor_menu, "Review cards that are due").enabled);
    assert!(!find_action(&editor_menu, "New card").enabled);

    // Triggering Show this card's history and Save the card via menu works cleanly.
    let history_id = find_action(&editor_menu, "Show this card's history").id;
    app.engine().control().dispatch_event(
        ROOT_ID,
        EventKind::Menu,
        EventPayload::Map(vec![("id", PayloadValue::Number(f64::from(history_id)))]),
    );
    app.wait_for("text:/^Review history$/")?;
    app.type_text("label:Card source", "hola ")?;
    app.wait_for("Unsaved")?;
    let save_menu = latest_menu();
    assert!(find_action(&save_menu, "Save the card").enabled);
    let save_id = find_action(&save_menu, "Save the card").id;
    app.engine().control().dispatch_event(
        ROOT_ID,
        EventKind::Menu,
        EventPayload::Map(vec![("id", PayloadValue::Number(f64::from(save_id)))]),
    );
    app.wait_for("text:Saved")?;
    assert!(!find_action(&latest_menu(), "Save the card").enabled);
    Ok(())
}

#[test]
fn single_key_menu_shortcuts_do_not_hijack_typing_in_input_or_editor() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = due_library_on_disk("menu-not-editing");
    {
        let db = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
        let deck = db.snapshot().unwrap().decks[0].id;
        db.apply(
            &typr_core::store::Command::CreateCard {
                deck,
                markdown: "nuevo\n---\nnew".to_owned(),
            },
            0,
        )
        .unwrap();
    }
    let mut app = open_desktop_library(&root);
    open_all_cards(&mut app)?;
    app.wait_for("role:button[gato]")?;

    // Typing single-key shortcuts ('s', 'n', 'c', 'f', 'j', '/') via press_key while Search
    // has keyboard focus inserts characters rather than firing menu commands.
    app.type_text("text:/^Search cards/", "")?;
    for key in ["s", "n", "c", "f", "j", "/"] {
        app.press_key(key)?;
    }
    app.wait_for("No cards match this filter")?;
    assert_eq!(app.screen().input_text("text:/^sncfj/")?, Some("sncfj/"));
    assert!(!app.screen().shows("Show answer"));
    assert!(!app.screen().shows("Attach image…"));

    app.press("Reset filter")?;
    app.wait_for("role:button[gato]")?;

    // Typing single-key shortcuts via press_key into the card Editor inserts text instead of
    // triggering Save or Study commands.
    app.press("role:button[gato]")?;
    app.wait_for("Attach image…")?;
    app.type_text("label:Card source", "")?;
    for key in ["s", "n", "c", "f", "j", "/"] {
        app.press_key(key)?;
    }
    app.wait_for("sncfj/gato")?;
    assert!(!app.screen().shows("Show answer"));
    Ok(())
}

#[test]
fn application_menu_gates_overlays_dashboard_and_trash() -> Result<(), String> {
    use nsh_core::{
        Command as NshCommand, EventKind, EventPayload, MountItem, PayloadValue, ROOT_ID,
        desktop::{DesktopCommand, MenuAction, MenuItem},
    };
    use std::sync::{Arc, Mutex};

    fn find_action<'a>(items: &'a [MenuItem], wanted: &str) -> &'a MenuAction {
        items
            .iter()
            .find_map(|item| match item {
                MenuItem::Action(action) if action.label == wanted => Some(action),
                MenuItem::Submenu { items, .. } => items.iter().find_map(|sub| match sub {
                    MenuItem::Action(action) if action.label == wanted => Some(action),
                    _ => None,
                }),
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing menu action {wanted:?}"))
    }

    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = due_library_on_disk("menu-guards");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut config = EngineConfig::new(Root::of::<typr::shell::App>());
    config.environment.os = nsh_core::platform::Os::MacOs;
    config.environment.idiom = nsh_core::platform::Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();

    let menus: Arc<Mutex<Vec<Vec<MenuItem>>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&menus);
    app.observe(move |_, batch| {
        for item in &batch.items {
            if let MountItem::Command {
                command: NshCommand::Desktop(desktop),
                ..
            } = item
                && let DesktopCommand::SetMenu(Some(items)) = desktop.as_ref()
            {
                sink.lock().unwrap().push(items.to_vec());
            }
        }
    });

    in_the_real_window(&mut app)?;
    app.wait_for("Reviewed today")?;
    let latest_menu = || menus.lock().unwrap().last().cloned().expect("SetMenu");

    // On Dashboard, library-grid-only actions are disabled and cannot hijack Dashboard.
    let dash_menu = latest_menu();
    assert!(find_action(&dash_menu, "New card").enabled);
    assert!(find_action(&dash_menu, "Review cards that are due").enabled);
    assert!(!find_action(&dash_menu, "Focus the search field").enabled);
    assert!(!find_action(&dash_menu, "Select the next card").enabled);
    assert!(!find_action(&dash_menu, "Cram the cards the filter selects").enabled);
    let focus_id = find_action(&dash_menu, "Focus the search field").id;
    let next_id = find_action(&dash_menu, "Select the next card").id;
    app.engine().control().dispatch_event(
        ROOT_ID,
        EventKind::Menu,
        EventPayload::Map(vec![("id", PayloadValue::Number(f64::from(focus_id)))]),
    );
    app.engine().control().dispatch_event(
        ROOT_ID,
        EventKind::Menu,
        EventPayload::Map(vec![("id", PayloadValue::Number(f64::from(next_id)))]),
    );
    app.wait_for("Reviewed today")?;

    // With Settings modal open, app menu commands are disabled and programmatic dispatch is blocked.
    let new_card_id = find_action(&dash_menu, "New card").id;
    let palette_id = find_action(&dash_menu, "Command palette").id;
    app.press("Settings")?;
    app.wait_for("id:settings-modal")?;
    let settings_menu = latest_menu();
    assert!(!find_action(&settings_menu, "Settings…").enabled);
    assert!(!find_action(&settings_menu, "Toggle Sidebar").enabled);
    assert!(!find_action(&settings_menu, "Command palette").enabled);
    assert!(!find_action(&settings_menu, "Keyboard shortcuts").enabled);
    assert!(!find_action(&settings_menu, "New card").enabled);
    assert!(!find_action(&settings_menu, "Review cards that are due").enabled);
    app.engine().control().dispatch_event(
        ROOT_ID,
        EventKind::Menu,
        EventPayload::Map(vec![("id", PayloadValue::Number(f64::from(new_card_id)))]),
    );
    app.engine().control().dispatch_event(
        ROOT_ID,
        EventKind::Menu,
        EventPayload::Map(vec![("id", PayloadValue::Number(f64::from(palette_id)))]),
    );
    app.wait_for("id:settings-modal")?;
    assert!(!app.screen().shows("Attach image…"));
    assert!(!app.screen().shows(JUMP));
    app.press("role:button[Close settings]")?;
    app.wait_for_gone("id:settings-modal", FIVE)?;

    // With Jump to… (palette_open) open, app menu commands are disabled and dispatch is blocked.
    app.press_key("cmd+k")?;
    app.wait_for(JUMP)?;
    let palette_menu = latest_menu();
    assert!(!find_action(&palette_menu, "Settings…").enabled);
    assert!(!find_action(&palette_menu, "New card").enabled);
    assert!(!find_action(&palette_menu, "Toggle Sidebar").enabled);
    app.engine().control().dispatch_event(
        ROOT_ID,
        EventKind::Menu,
        EventPayload::Map(vec![("id", PayloadValue::Number(f64::from(new_card_id)))]),
    );
    app.wait_for(JUMP)?;
    assert!(!app.screen().shows("Attach image…"));
    app.press_key("escape")?;
    app.wait_for_gone(JUMP, FIVE)?;

    // On Screen::Trash, New card, Study, FocusSearch, and Selection* are disabled and blocked.
    app.press("Trash")?;
    app.wait_for("Trash is empty")?;
    let trash_menu = latest_menu();
    assert!(!find_action(&trash_menu, "New card").enabled);
    assert!(!find_action(&trash_menu, "Review cards that are due").enabled);
    assert!(!find_action(&trash_menu, "Focus the search field").enabled);
    assert!(!find_action(&trash_menu, "Select the next card").enabled);
    let trash_new_id = find_action(&trash_menu, "New card").id;
    app.engine().control().dispatch_event(
        ROOT_ID,
        EventKind::Menu,
        EventPayload::Map(vec![("id", PayloadValue::Number(f64::from(trash_new_id)))]),
    );
    app.wait_for("Trash is empty")?;
    assert!(!app.screen().shows("Attach image…"));
    let reader = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
    assert_eq!(reader.snapshot().unwrap().cards.len(), 1);
    Ok(())
}

#[test]
fn editor_menu_save_requires_non_empty_content() -> Result<(), String> {
    use nsh_core::{
        Command as NshCommand, EventKind, EventPayload, MountItem, PayloadValue, ROOT_ID,
        desktop::{DesktopCommand, MenuAction, MenuItem},
    };
    use std::sync::{Arc, Mutex};

    fn find_action<'a>(items: &'a [MenuItem], wanted: &str) -> &'a MenuAction {
        items
            .iter()
            .find_map(|item| match item {
                MenuItem::Action(action) if action.label == wanted => Some(action),
                MenuItem::Submenu { items, .. } => items.iter().find_map(|sub| match sub {
                    MenuItem::Action(action) if action.label == wanted => Some(action),
                    _ => None,
                }),
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing menu action {wanted:?}"))
    }

    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("editor-menu-save-guard");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut config = EngineConfig::new(Root::of::<typr::shell::App>());
    config.environment.os = nsh_core::platform::Os::MacOs;
    config.environment.idiom = nsh_core::platform::Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();

    let menus: Arc<Mutex<Vec<Vec<MenuItem>>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&menus);
    app.observe(move |_, batch| {
        for item in &batch.items {
            if let MountItem::Command {
                command: NshCommand::Desktop(desktop),
                ..
            } = item
                && let DesktopCommand::SetMenu(Some(items)) = desktop.as_ref()
            {
                sink.lock().unwrap().push(items.to_vec());
            }
        }
    });

    in_the_real_window(&mut app)?;
    open_all_cards(&mut app)?;
    app.wait_for("role:button[gato]")?;
    app.press("role:button[gato]")?;
    app.wait_for("Attach image…")?;
    let latest_menu = || menus.lock().unwrap().last().cloned().expect("SetMenu");

    // Clean card has Save the card disabled.
    assert!(!find_action(&latest_menu(), "Save the card").enabled);

    // Replace text with whitespace only: Save the card remains disabled and dispatching it does
    // not send an invalid SaveCard command or surface an error.
    app.clear("label:Card source")?;
    app.type_text("label:Card source", "   ")?;
    app.wait_for("Unsaved")?;
    let whitespace_menu = latest_menu();
    assert!(!find_action(&whitespace_menu, "Save the card").enabled);
    let save_id = find_action(&whitespace_menu, "Save the card").id;
    app.engine().control().dispatch_event(
        ROOT_ID,
        EventKind::Menu,
        EventPayload::Map(vec![("id", PayloadValue::Number(f64::from(save_id)))]),
    );
    app.wait_for("Unsaved")?;
    assert_eq!(app.screen().count("text:/^Not saved/")?, 0);
    let reader = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
    assert_eq!(
        reader.snapshot().unwrap().cards[0].markdown,
        "gato\n---\ncat"
    );

    // Type valid content: Save the card enables and saves cleanly.
    app.clear("label:Card source")?;
    app.type_text("label:Card source", "valido\n---\nvalid")?;
    let valid_menu = latest_menu();
    assert!(find_action(&valid_menu, "Save the card").enabled);
    let save_id = find_action(&valid_menu, "Save the card").id;
    app.engine().control().dispatch_event(
        ROOT_ID,
        EventKind::Menu,
        EventPayload::Map(vec![("id", PayloadValue::Number(f64::from(save_id)))]),
    );
    app.wait_for("text:Saved")?;
    assert_eq!(
        reader.snapshot().unwrap().cards[0].markdown.trim(),
        "valido\n---\nvalid"
    );
    Ok(())
}

#[test]
fn editor_local_confirmation_dialogs_gate_menu_and_shortcuts() -> Result<(), String> {
    use nsh_core::{
        Command as NshCommand, EventKind, EventPayload, MountItem, PayloadValue, ROOT_ID,
        desktop::{DesktopCommand, MenuAction, MenuItem},
    };
    use std::sync::{Arc, Mutex};

    fn find_action<'a>(items: &'a [MenuItem], wanted: &str) -> &'a MenuAction {
        items
            .iter()
            .find_map(|item| match item {
                MenuItem::Action(action) if action.label == wanted => Some(action),
                MenuItem::Submenu { items, .. } => items.iter().find_map(|sub| match sub {
                    MenuItem::Action(action) if action.label == wanted => Some(action),
                    _ => None,
                }),
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing menu action {wanted:?}"))
    }

    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = due_library_on_disk("editor-local-modal-gate");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut config = EngineConfig::new(Root::of::<typr::shell::App>());
    config.environment.os = nsh_core::platform::Os::MacOs;
    config.environment.idiom = nsh_core::platform::Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();

    let menus: Arc<Mutex<Vec<Vec<MenuItem>>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&menus);
    app.observe(move |_, batch| {
        for item in &batch.items {
            if let MountItem::Command {
                command: NshCommand::Desktop(desktop),
                ..
            } = item
                && let DesktopCommand::SetMenu(Some(items)) = desktop.as_ref()
            {
                sink.lock().unwrap().push(items.to_vec());
            }
        }
    });

    in_the_real_window(&mut app)?;
    open_all_cards(&mut app)?;
    app.wait_for("role:button[gato]")?;
    app.press("role:button[gato]")?;
    app.wait_for("Attach image…")?;

    let latest_menu = || menus.lock().unwrap().last().cloned().expect("SetMenu");
    assert!(find_action(&latest_menu(), "Command palette").enabled);
    assert!(find_action(&latest_menu(), "Settings…").enabled);

    // 1. Dirty Editor -> Close opens "Save this card before leaving?" (`asking`).
    app.type_text("label:Card source", " edited")?;
    app.wait_for("Unsaved")?;
    let palette_id = find_action(&latest_menu(), "Command palette").id;
    app.press("role:button[Close]")?;
    app.wait_for("Save this card before leaving?")?;

    let asking_menu = latest_menu();
    assert!(
        !find_action(&asking_menu, "Command palette").enabled,
        "Command palette must be disabled while Editor leave confirmation is open"
    );
    assert!(!find_action(&asking_menu, "Settings…").enabled);
    assert!(!find_action(&asking_menu, "Toggle Sidebar").enabled);
    assert!(!find_action(&asking_menu, "Save the card").enabled);

    app.press_key("cmd+k")?;
    app.engine().control().dispatch_event(
        ROOT_ID,
        EventKind::Menu,
        EventPayload::Map(vec![("id", PayloadValue::Number(f64::from(palette_id)))]),
    );
    assert!(!app.screen().shows(JUMP));

    app.press("role:button[Stay]")?;
    app.wait_for_gone("Save this card before leaving?", FIVE)?;
    assert!(
        find_action(&latest_menu(), "Command palette").enabled,
        "Command palette must re-enable after Stay closes Editor modal"
    );

    // 2. Inspector -> Reset history… opens "Reset this card's history?" (`resetting`).
    app.press("role:button[Card info]")?;
    app.wait_for("role:button[Reset history…]")?;
    app.press("role:button[Reset history…]")?;
    app.wait_for("Reset this card's history?")?;

    let resetting_menu = latest_menu();
    assert!(
        !find_action(&resetting_menu, "Command palette").enabled,
        "Command palette must be disabled while Editor reset-history dialog is open"
    );
    assert!(!find_action(&resetting_menu, "Settings…").enabled);
    app.press_key("cmd+k")?;
    assert!(!app.screen().shows(JUMP));

    app.press("role:button[Cancel]")?;
    app.wait_for_gone("Reset this card's history?", FIVE)?;
    assert!(find_action(&latest_menu(), "Command palette").enabled);

    // ⌘K works again once Editor modal dialogs are dismissed.
    app.press_key("cmd+k")?;
    app.wait_for(JUMP)?;
    app.press_key("escape")?;
    app.wait_for_gone(JUMP, FIVE)?;
    Ok(())
}

#[test]
fn dashboard_whole_library_review_titles_study_and_window_as_review() -> Result<(), String> {
    use nsh_core::{Command, MountItem, desktop::DesktopCommand};
    use std::sync::{Arc, Mutex};

    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = due_library_on_disk("dash-review-title");
    let mut app = open_desktop_library(&root);
    app.wait_for("Reviewed today")?;

    let titles: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&titles);
    app.observe(move |_, batch| {
        for item in &batch.items {
            if let MountItem::Command {
                command: Command::Desktop(desktop),
                ..
            } = item
                && let DesktopCommand::SetAttributes(attrs) = desktop.as_ref()
                && let Some(title) = &attrs.title
            {
                sink.lock().unwrap().push(title.clone());
            }
        }
    });

    app.press("role:button[Review]")?;
    app.wait_for("role:button[Show answer]")?;
    app.wait_for("text:/^Review$/")?;
    assert_eq!(
        app.screen().count("text:/^Home$/")?,
        0,
        "Study header must show Review instead of Home when launched from Dashboard"
    );
    assert_eq!(
        titles.lock().unwrap().last().map(String::as_str),
        Some("Review"),
        "OS window title must be Review rather than Home: {:?}",
        *titles.lock().unwrap()
    );
    Ok(())
}

#[test]
fn collapsed_sidebar_unhide_button_has_nonzero_frame_when_title_bar_is_zero() -> Result<(), String>
{
    use nsh_core::geometry::Edges;
    use nsh_core::platform::{Idiom, Os};

    struct NoopWindows;
    impl nsh_core::desktop::WindowBackend for NoopWindows {
        fn command(&self, _: nsh_core::NodeId, _: &nsh_core::desktop::DesktopCommand) {}
    }

    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("unhide-zero-titlebar");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };

    let mut config = EngineConfig::new(Root::of::<DesktopShellProbe>());
    config.environment.os = Os::MacOs;
    config.environment.idiom = Idiom::Desktop;
    config.environment.title_bar = Edges::default();
    config.windows = Some(std::sync::Arc::new(NoopWindows));
    config.viewport = size(px(1200.0), px(900.0));
    let mut app = Headless::start(config).unwrap();
    app.wait_for("Jump to…")?;

    app.press("Hide sidebar")?;
    app.wait_for("id:faux-unhide-sidebar")?;
    let unhide = app
        .screen()
        .layout("id:faux-unhide-sidebar")?
        .ok_or("missing faux-unhide-sidebar")?;
    assert!(
        unhide.bounds.size.height.0 > 0.0 && unhide.bounds.size.width.0 > 0.0,
        "faux-unhide-sidebar must keep non-zero size when title_bar() is zero: {:?}",
        unhide.bounds
    );
    assert!(
        unhide.bounds.origin.x.0 >= 12.0 && unhide.bounds.origin.y.0 >= 0.0,
        "faux-unhide-sidebar must keep safe non-clipping inset when title_bar() is zero: {:?}",
        unhide.bounds
    );
    assert!(
        !unhide.clipped,
        "faux-unhide-sidebar must not be clipped: {:?}",
        unhide.bounds
    );
    app.press("role:button[Show sidebar]")?;
    app.wait_for("Jump to…")?;
    Ok(())
}

/// A library whose writes matching `event` (`UPDATE OF pinned ON card`) are refused, opened.
fn refusing(name: &str, trash: bool, event: &str) -> Result<Headless, String> {
    let root = library_on_disk(name);
    if trash {
        let db = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
        let card = db.snapshot().unwrap().cards[0].id;
        db.apply(&typr_core::store::Command::TrashCard { id: card }, 1)
            .unwrap();
    }
    refuse(&root, event);
    Ok(open_library(&root))
}

/// Refuses every write matching `event` to the library at `root`.
fn refuse(root: &std::path::Path, event: &str) {
    rusqlite::Connection::open(root.join("typr.sqlite3"))
        .unwrap()
        .execute_batch(&format!(
            "CREATE TRIGGER no BEFORE {event} BEGIN SELECT RAISE(ABORT,'nope'); END;"
        ))
        .unwrap();
}

/// Waits for the toast that starts with `lead`, and checks that it is the only one.
fn told_once(app: &mut Headless, lead: &str) -> Result<(), String> {
    let toast = format!("text:/^{lead}: .*nope/");
    app.wait_for(&toast)?;
    std::thread::sleep(std::time::Duration::from_millis(300));
    app.settle();
    assert_eq!(app.screen().count(&toast)?, 1);
    Ok(())
}

#[test]
fn a_refused_restore_is_told() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut app = refusing("no-restore", true, "UPDATE OF trashed_at ON card")?;
    app.wait_for("Trash")?;
    app.press("Trash")?;
    app.wait_for("gato")?;
    app.press("role:button[Restore]")?;
    told_once(&mut app, "Not done")
}

#[test]
fn a_refused_setting_is_told() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut app = refusing("no-setting", false, "INSERT ON settings")?;
    app.wait_for("Settings")?;
    app.press("Settings")?;
    app.wait_for("id:settings-modal")?;
    app.press("role:button[Review & FSRS]")?;
    app.wait_for("role:switch[Reverse cards by default]")?;
    app.press("role:switch[Reverse cards by default]")?;
    told_once(&mut app, "Not done")
}

#[test]
fn a_refused_delete_from_the_grid_is_told() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut app = refusing("no-delete", false, "UPDATE OF trashed_at ON card")?;
    open_all_cards(&mut app)?;
    app.wait_for("role:button[Trash gato]")?;
    app.press("role:button[Trash gato]")?;
    told_once(&mut app, "Not deleted")
}

#[test]
fn a_refused_draft_is_told_once_for_the_open_editor() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut app = refusing("no-draft", false, "INSERT ON editor_draft")?;
    open_all_cards(&mut app)?;
    app.wait_for("role:button[gato]")?;
    app.press("role:button[gato]")?;
    app.wait_for("label:Card source")?;
    app.type_text("label:Card source", "a")?;
    app.type_text("label:Card source", "b")?;
    told_once(&mut app, "Not done")
}

#[test]
fn save_and_leave_on_a_blank_card_stays_and_says_why() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("blank-leave");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    in_the_real_window(&mut app)?;
    open_all_cards(&mut app)?;
    app.wait_for("role:button[gato]")?;
    app.press("role:button[gato]")?;
    app.wait_for("label:Card source")?;
    app.clear("label:Card source")?;
    app.type_text("label:Card source", "  ")?;
    app.wait_for("Unsaved")?;
    app.press("role:button[Close]")?;
    app.wait_for("Save and leave")?;
    app.press("role:button[Save and leave]")?;
    app.wait_for("text:/^Not saved: card .* has no text to save/")?;
    app.wait_for("label:Card source")?;
    Ok(())
}

const LEAVE_ASK: &str = "Save this card before leaving?";

/// Spanish, whose template fills "gato" from its fields, beside Biology with "perro".
fn fields_on_disk(name: &str) -> std::path::PathBuf {
    use typr_core::store::{Command, Db};
    let root = two_decks_on_disk(name);
    let db = Db::open(&root.join("typr.sqlite3")).unwrap();
    let card = db.snapshot().unwrap().cards[0].clone();
    let template = Command::SetDeckTemplate {
        deck: card.deck,
        template: Some("<<Word>>\n---\n<<Meaning>>".to_owned()),
    };
    db.apply(&template, 0).unwrap();
    let fields = Command::SetFields {
        card: card.id,
        fields: vec![
            ("Word".to_owned(), "gato".to_owned()),
            ("Meaning".to_owned(), "cat".to_owned()),
        ],
    };
    db.apply(&fields, 0).unwrap();
    root
}

/// The Meaning of "gato" as saved, and what is kept of it unsaved.
fn meaning_on_disk(root: &std::path::Path) -> (String, Option<String>) {
    use typr_core::store::{Command, Db, Outcome};
    let db = Db::open(&root.join("typr.sqlite3")).unwrap();
    let card = db.snapshot().unwrap().cards[0].clone();
    let Ok(Outcome::FieldDraft(draft)) = db.apply(&Command::FieldDraft { card: card.id }, 0) else {
        panic!("no field draft answer");
    };
    let meaning = |rows: Vec<(String, String)>| {
        rows.into_iter()
            .find(|(name, _)| name == "Meaning")
            .map(|(_, value)| value)
    };
    (meaning(card.fields).unwrap_or_default(), meaning(draft))
}

fn open_gato(root: &std::path::Path) -> Result<Headless, String> {
    let mut app = open_library(root);
    open_all_cards(&mut app)?;
    app.wait_for("role:button[gato]")?;
    app.press("role:button[gato]")?;
    app.wait_for("role:button[Close]")?;
    Ok(app)
}

/// "gato" typed by hand, under a template it has no fields for: it keeps its text.
fn kept_text_on_disk(name: &str) -> std::path::PathBuf {
    use typr_core::store::{Command, Db};
    let root = two_decks_on_disk(name);
    let db = Db::open(&root.join("typr.sqlite3")).unwrap();
    let deck = db.snapshot().unwrap().cards[0].deck;
    let template = Some("<<Word>>\n---\n<<Meaning>>".to_owned());
    db.apply(&Command::SetDeckTemplate { deck, template }, 0)
        .unwrap();
    root
}

#[test]
fn reading_a_card_with_kept_text_changes_nothing() -> Result<(), String> {
    use typr_core::store::{Command, Db, Outcome};
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = kept_text_on_disk("kept-text");
    let open = || Db::open(&root.join("typr.sqlite3")).unwrap();
    let before = open().snapshot().unwrap().cards;

    let mut app = open_gato(&root)?;
    app.wait_for("Saved")?;
    for field in ["label:Word", "label:Meaning"] {
        assert_eq!(app.screen().input_text(field)?, Some(""), "{field}");
    }
    app.wait_for("id:preview-pane >> text:gato")?;
    app.wait_for("id:preview-pane >> text:cat")?;
    assert_eq!(
        app.screen().input_text("label:Card source")?,
        Some(before[0].markdown.as_str())
    );
    app.press("role:button[Close]")?;
    editor_closes(&mut app)?;
    drop(app);

    let db = open();
    assert_eq!(db.snapshot().unwrap().cards, before);
    let card = before[0].id;
    let draft = db.apply(&Command::Draft { card }, 0).unwrap();
    assert_eq!(draft, Outcome::Draft(None));
    let fields = db.apply(&Command::FieldDraft { card }, 0).unwrap();
    assert_eq!(fields, Outcome::FieldDraft(Vec::new()));
    Ok(())
}

#[test]
fn filling_a_field_replaces_kept_text() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = kept_text_on_disk("kept-filled");
    let mut app = open_gato(&root)?;
    app.type_text("label:Word", "x")?;
    app.wait_for("Unsaved")?;
    app.wait_for_gone("id:preview-pane >> text:cat", FIVE)?;
    // Blank again, the card is what it was.
    app.press_key("backspace")?;
    app.wait_for("text:/^Saved$/")?;
    app.wait_for("id:preview-pane >> text:cat")?;

    app.type_text("label:Word", "perro")?;
    app.wait_for("id:preview-pane >> text:perro")?;
    app.press("role:button[Save]")?;
    app.type_text("label:Meaning", "d")?;
    app.wait_for("text:/^perro$/ >> nth=1")?;
    // The first save gives the card its fields, and the keyboard stays where it is.
    keep_typing(&mut app, "og")?;
    app.wait_for("id:preview-pane >> text:dog")?;
    app.press("role:button[Save]")?;
    app.wait_for("text:/^Saved$/")?;
    drop(app);
    assert_eq!(text_on_disk(&root), ("perro\n---\ndog".to_owned(), None));
    Ok(())
}

/// The fields of a card can wait behind text typed while it had no template.
#[test]
fn kept_text_shows_over_stored_fields_until_one_changes() -> Result<(), String> {
    use typr_core::store::{Command, Db};
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = fields_on_disk("kept-over-fields");
    let db = Db::open(&root.join("typr.sqlite3")).unwrap();
    let cards = db.snapshot().unwrap().cards;
    let (id, spanish, biology) = (cards[0].id, cards[0].deck, cards[1].deck);
    let markdown = "gato\n---\nby hand".to_owned();
    for command in [
        Command::MoveCard { id, deck: biology },
        Command::SaveCard { id, markdown },
        Command::MoveCard { id, deck: spanish },
    ] {
        db.apply(&command, 0).unwrap();
    }
    drop(db);
    let mut app = open_gato(&root)?;
    app.wait_for("text:/^Saved$/")?;
    assert_eq!(app.screen().input_text("label:Meaning")?, Some("cat"));
    app.wait_for("id:preview-pane >> text:by hand")?;
    app.wait_for("Changing a field replaces this text.")?;
    app.type_text("label:Meaning", "s")?;
    app.wait_for("Unsaved")?;
    app.wait_for_gone("id:preview-pane >> text:by hand", FIVE)?;
    app.press("role:button[Save]")?;
    app.wait_for("text:/^Saved$/")?;
    drop(app);
    let (text, _) = text_on_disk(&root);
    assert!(text.starts_with("gato") && text.contains("cat"), "{text}");
    Ok(())
}

#[test]
fn a_new_templated_card_saves_its_first_field() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = fields_on_disk("new-fields");
    let db = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
    let deck = db.snapshot().unwrap().cards[0].deck;
    // Blank until its one field is filled.
    let template = Some("<<Word>>".to_owned());
    let command = typr_core::store::Command::SetDeckTemplate { deck, template };
    db.apply(&command, 0).unwrap();
    drop(db);
    let mut app = open_library(&root);
    app.wait_for("role:treeitem[Spanish]")?;
    app.press("role:treeitem[Spanish]")?;
    app.wait_for("role:button[New card]")?;
    app.press("role:button[New card] >> nth=0")?;
    app.wait_for("label:Word")?;
    app.type_text("label:Word", "perro")?;
    app.wait_for("Unsaved")?;
    app.press("role:button[Save]")?;
    app.wait_for("text:/^Saved$/")?;
    drop(app);
    let db = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
    let cards = db.snapshot().unwrap().cards;
    assert!(cards.iter().any(|card| card.markdown == "perro"));
    Ok(())
}

/// A card with a template is edited through its fields: nothing typed in its source is taken, so
/// nothing typed there is lost.
#[test]
fn the_source_of_a_templated_card_is_read_only() -> Result<(), String> {
    use typr_core::store::{Command, Db};
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    for root in [
        fields_on_disk("source-filled"),
        kept_text_on_disk("source-kept"),
    ] {
        // Typed before the card had its template.
        let db = Db::open(&root.join("typr.sqlite3")).unwrap();
        let card = db.snapshot().unwrap().cards[0].id;
        let text = Some("older words".to_owned());
        db.apply(&Command::SetDraft { card, text }, 0).unwrap();
        drop(db);
        let before = text_on_disk(&root);

        let mut app = open_desktop_library(&root);
        open_all_cards(&mut app)?;
        app.wait_for("role:button[gato]")?;
        app.press("role:button[gato]")?;
        app.wait_for("text:/^Saved$/")?;
        let source = "label:Card source";
        assert_eq!(app.screen().input_text(source)?, Some(before.0.as_str()));
        assert!(!app.screen().enabled(source)?, "not an editable field");
        // From the last field, Tab goes on to the source.
        app.type_text("label:Meaning", "")?;
        app.press_key("tab")?;
        keep_typing(&mut app, "zz")?;
        assert_eq!(app.screen().input_text(source)?, Some(before.0.as_str()));
        for adds_text in ["+ Add side", "Hide text", "Attach image…"] {
            assert_eq!(app.screen().count(adds_text)?, 0, "{adds_text}");
        }
        app.press_key("cmd+a")?;
        app.press_key("cmd+c")?;
        app.settle();
        assert_eq!(app.screen().clipboard(), Some(before.0.as_str()));
        app.wait_for("text:/^Saved$/")?;
        // Nothing to ask about.
        app.press("role:button[Close]")?;
        editor_closes(&mut app)?;
        drop(app);
        assert_eq!(text_on_disk(&root), before);
    }
    Ok(())
}

#[test]
fn a_view_whose_deck_was_deleted_says_so() -> Result<(), String> {
    use typr_core::model::ViewSpec;
    use typr_core::store::{Command, Db};
    const GONE: &str = "This view's deck was deleted, so it shows every card.";
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = nested_on_disk("view-deck-gone");
    let db = Db::open(&root.join("typr.sqlite3")).unwrap();
    let decks = db.snapshot().unwrap().decks;
    let mut spec = ViewSpec::default();
    spec.deck = decks.iter().find(|d| d.name == "Verbs").map(|d| d.id);
    let name = "Irregular".to_owned();
    db.apply(&Command::CreateView { spec, name }, 0).unwrap();
    drop(db);

    let mut app = open_library(&root);
    app.wait_for("role:treeitem[Irregular]")?;
    app.press("role:treeitem[Irregular]")?;
    wait_selected(&mut app, "role:treeitem[Irregular]")?;
    assert_eq!(app.screen().count(GONE)?, 0, "its deck is there");

    app.press("role:treeitem[Verbs]")?;
    app.press("role:button[Deck menu]")?;
    app.wait_for("role:menuitem[Delete deck]")?;
    app.press("role:menuitem[Delete deck]")?;
    app.wait_for_gone("role:treeitem[Verbs]", FIVE)?;
    assert_eq!(app.screen().count(GONE)?, 0, "only the view says it");
    app.press("role:treeitem[Irregular]")?;
    app.wait_for(GONE)
}

/// Opens "gato" and changes its Meaning to "feline" without saving.
fn edit_a_field(root: &std::path::Path) -> Result<Headless, String> {
    let mut app = open_gato(root)?;
    change_meaning(&mut app, "cat", "feline")?;
    Ok(app)
}

fn change_meaning(app: &mut Headless, from: &str, to: &str) -> Result<(), String> {
    app.wait_for("Fields")?;
    app.clear(&format!("text:{from} >> nth=0"))?;
    app.type_text("text:Value", to)?;
    app.wait_for("Unsaved")
}

fn jump(app: &mut Headless, to: &str) -> Result<(), String> {
    app.press_key("cmd+k")?;
    app.wait_for(JUMP)?;
    app.type_text(JUMP, to)?;
    app.press_key("enter")?;
    app.wait_for_gone(JUMP, FIVE)
}

fn answer(app: &mut Headless, button: &str) -> Result<(), String> {
    app.wait_for(LEAVE_ASK)?;
    app.press(&format!("role:button[{button}]"))?;
    app.wait_for_gone(LEAVE_ASK, FIVE)
}

fn editor_closes(app: &mut Headless) -> Result<(), String> {
    app.wait_for_gone("role:button[Card info]", FIVE)
}

#[test]
fn jumping_to_a_deck_with_unsaved_fields_asks_first() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut app = edit_a_field(&fields_on_disk("jump-asks"))?;
    jump(&mut app, "Biology")?;
    app.wait_for(LEAVE_ASK)?;
    app.wait_for("Fields")?;
    Ok(())
}

#[test]
fn discard_continues_to_the_deck_asked_for() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = fields_on_disk("jump-discard");
    let mut app = edit_a_field(&root)?;
    jump(&mut app, "Biology")?;
    answer(&mut app, "Discard")?;
    wait_selected(&mut app, "role:treeitem[Biology]")?;
    editor_closes(&mut app)?;
    drop(app);
    assert_eq!(meaning_on_disk(&root), ("cat".to_owned(), None));
    Ok(())
}

#[test]
fn save_continues_to_the_deck_asked_for() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = fields_on_disk("jump-save");
    let mut app = edit_a_field(&root)?;
    jump(&mut app, "Biology")?;
    answer(&mut app, "Save and leave")?;
    wait_selected(&mut app, "role:treeitem[Biology]")?;
    editor_closes(&mut app)?;
    drop(app);
    assert_eq!(meaning_on_disk(&root), ("feline".to_owned(), None));
    Ok(())
}

#[test]
fn a_command_that_needs_the_library_asks_then_runs() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut app = edit_a_field(&fields_on_disk("jump-command"))?;
    jump(&mut app, "Cram")?;
    answer(&mut app, "Discard")?;
    app.wait_for("role:button[Show answer]")?;
    Ok(())
}

#[test]
fn stay_forgets_the_jump() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = fields_on_disk("jump-stay");
    for escape in [false, true] {
        let mut app = edit_a_field(&root)?;
        jump(&mut app, "Biology")?;
        if escape {
            app.wait_for(LEAVE_ASK)?;
            app.press_key("escape")?;
            app.wait_for_gone(LEAVE_ASK, FIVE)?;
        } else {
            answer(&mut app, "Stay")?;
        }
        app.wait_for("Fields")?;
        app.press("role:button[Close]")?;
        answer(&mut app, "Discard")?;
        editor_closes(&mut app)?;
        wait_selected(&mut app, "role:treeitem[All cards]")?;
        app.wait_for("role:button[gato]")?;
    }
    Ok(())
}

#[test]
fn the_sidebar_asks_before_leaving_a_dirty_editor() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut app = edit_a_field(&fields_on_disk("sidebar-asks"))?;
    app.press("role:button[Expand]")?;
    app.wait_for("role:button[Shrink]")?;
    app.press("role:treeitem[Biology]")?;
    app.wait_for(LEAVE_ASK)?;
    assert!(
        app.screen().selected("role:treeitem[All cards]")?,
        "the row in force moves only once the editor is left"
    );
    answer(&mut app, "Discard")?;
    wait_selected(&mut app, "role:treeitem[Biology]")?;
    editor_closes(&mut app)
}

/// Keeps the store waiting until the answer is dropped, so a test says when the replies come. SQLite
/// waits up to five seconds for the lock, and only where a command writes before it reads: a pin or
/// a draft does, a save does not, so one of those goes first.
fn hold_the_store(root: &std::path::Path) -> rusqlite::Connection {
    let lock = rusqlite::Connection::open(root.join("typr.sqlite3")).unwrap();
    lock.execute_batch("BEGIN IMMEDIATE").unwrap();
    lock
}

#[test]
fn a_jump_during_a_save_goes_ahead_once_it_is_stored() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = fields_on_disk("jump-in-save");
    let mut app = open_gato(&root)?;
    let held = hold_the_store(&root);
    change_meaning(&mut app, "cat", "feline")?;
    app.press("role:button[Save]")?;
    jump(&mut app, "Biology")?;
    app.wait_for(LEAVE_ASK)?;
    drop(held);
    app.wait_for_gone(LEAVE_ASK, FIVE * 4)?;
    wait_selected(&mut app, "role:treeitem[Biology]")?;
    editor_closes(&mut app)?;
    drop(app);
    assert_eq!(meaning_on_disk(&root), ("feline".to_owned(), None));
    Ok(())
}

#[test]
fn a_close_during_a_save_goes_ahead_once_it_is_stored() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = fields_on_disk("close-in-save");
    let mut app = open_gato(&root)?;
    let held = hold_the_store(&root);
    change_meaning(&mut app, "cat", "feline")?;
    app.press("role:button[Save]")?;
    app.press("role:button[Close]")?;
    app.wait_for(LEAVE_ASK)?;
    drop(held);
    editor_closes(&mut app)?;
    assert!(!app.screen().shows(LEAVE_ASK));
    drop(app);
    assert_eq!(meaning_on_disk(&root), ("feline".to_owned(), None));
    Ok(())
}

#[test]
fn discarding_after_a_refused_save_goes_where_asked() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = fields_on_disk("discard-refused");
    refuse(&root, "UPDATE OF markdown ON card");
    let mut app = edit_a_field(&root)?;
    app.press("role:button[Save]")?;
    app.wait_for("text:/^Not saved: .*nope/")?;
    jump(&mut app, "Biology")?;
    answer(&mut app, "Discard")?;
    editor_closes(&mut app)?;
    wait_selected(&mut app, "role:treeitem[Biology]")
}

#[test]
fn a_refresh_keeps_the_question_and_the_jump() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = fields_on_disk("jump-refresh");
    let mut app = edit_a_field(&root)?;
    let held = hold_the_store(&root);
    pin_the_open_card(&mut app)?;
    jump(&mut app, "Biology")?;
    app.wait_for(LEAVE_ASK)?;
    drop(held);
    app.wait_for("Pinned")?;
    answer(&mut app, "Discard")?;
    editor_closes(&mut app)?;
    wait_selected(&mut app, "role:treeitem[Biology]")
}

#[test]
fn an_editor_built_again_forgets_the_jump() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = fields_on_disk("jump-rebuilt");
    let mut app = edit_a_field(&root)?;
    let held = hold_the_store(&root);
    pin_the_open_card(&mut app)?;
    // Biology has no template, so the card's fields go, and the question with them.
    app.press("role:combobox[Deck]")?;
    app.press("role:option[Biology]")?;
    jump(&mut app, "Biology")?;
    app.wait_for(LEAVE_ASK)?;
    drop(held);
    app.wait_for_gone(LEAVE_ASK, FIVE)?;
    app.wait_for_gone("Fields", FIVE)?;
    app.press("role:button[Close]")?;
    editor_closes(&mut app)?;
    wait_selected(&mut app, "role:treeitem[All cards]")
}

fn pin_the_open_card(app: &mut Headless) -> Result<(), String> {
    app.press("role:button[More]")?;
    app.wait_for("Pin card")?;
    app.press("Pin card")?;
    app.wait_for_gone("Pin card", FIVE)
}

#[test]
fn a_refused_save_forgets_the_jump_made_while_it_ran() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    for (choice, meaning) in [("Discard", "cat"), ("Save and leave", "feline")] {
        let root = fields_on_disk("jump-in-refused-save");
        refuse(&root, "UPDATE OF markdown ON card");
        let mut app = open_gato(&root)?;
        let held = hold_the_store(&root);
        change_meaning(&mut app, "cat", "feline")?;
        app.press("role:button[Save]")?;
        jump(&mut app, "Biology")?;
        app.wait_for(LEAVE_ASK)?;
        drop(held);
        app.wait_for("text:/^Not saved: .*nope/")?;
        rusqlite::Connection::open(root.join("typr.sqlite3"))
            .unwrap()
            .execute_batch("DROP TRIGGER no")
            .unwrap();
        // The question is still up: its answers now lead back to the grid.
        answer(&mut app, choice)?;
        editor_closes(&mut app)?;
        wait_selected(&mut app, "role:treeitem[All cards]")?;
        drop(app);
        assert_eq!(meaning_on_disk(&root), (meaning.to_owned(), None));
    }
    Ok(())
}

/// "gato" on the grid of Spanish, with "hola" in Trash. The store is held by a pin on its way, and
/// `ask` is pressed behind it.
fn asked_too_late(
    root: &std::path::Path,
    ask: &str,
) -> Result<(Headless, rusqlite::Connection), String> {
    let db = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
    let hola = db.snapshot().unwrap().cards[1].id;
    db.apply(&typr_core::store::Command::TrashCard { id: hola }, 1)
        .unwrap();
    drop(db);
    let mut app = open_spanish(root)?;
    app.wait_for("role:button[Pin gato]")?;
    app.press_key("down")?;
    let held = hold_the_store(root);
    app.press("role:button[Pin gato]")?;
    app.press_key(ask)?;
    Ok((app, held))
}

/// Goes to Trash, lets the store answer, and checks that no answer moved the screen. The restore is
/// asked last, so the empty Trash it leaves is drawn after every answer before it.
fn trash_stays(app: &mut Headless, held: rusqlite::Connection) -> Result<(), String> {
    app.press("Trash")?;
    app.wait_for("role:button[Restore]")?;
    app.press("role:button[Restore]")?;
    drop(held);
    app.wait_for("Trash is empty")?;
    assert_eq!(app.screen().count("role:button[Card info]")?, 0, "editor");
    assert_eq!(app.screen().count("role:button[Show answer]")?, 0);
    Ok(())
}

#[test]
fn a_late_open_does_not_replace_the_screen() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let (mut app, held) = asked_too_late(&two_cards_on_disk("late-open"), "enter")?;
    trash_stays(&mut app, held)
}

#[test]
fn a_late_new_card_stays_in_the_library() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    // New card, and a new card below the selected one.
    for key in ["c", "o"] {
        let root = two_cards_on_disk("late-new");
        let (mut app, held) = asked_too_late(&root, key)?;
        trash_stays(&mut app, held)?;
        assert_eq!(cards_on_disk(&root).len(), 3, "after {key}");
    }
    Ok(())
}

#[test]
fn a_late_session_does_not_replace_the_screen() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    // A review of the new cards, and a cram.
    for key in ["n", "x"] {
        let (mut app, held) = asked_too_late(&two_cards_on_disk("late-session"), key)?;
        trash_stays(&mut app, held)?;
    }
    Ok(())
}

#[test]
fn a_late_deck_or_view_stays_in_the_sidebar() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    for (button, field) in [("New deck", "Deck name"), ("New view", "View name")] {
        // The key moves the selection, which asks for nothing.
        let (mut app, held) = asked_too_late(&two_cards_on_disk("late-row"), "down")?;
        app.press(&format!("role:button[{button}] >> nth=0"))?;
        app.type_text(&format!("text:{field}"), "Nuevo")?;
        app.press_key("enter")?;
        trash_stays(&mut app, held)?;
        app.wait_for("role:treeitem[Nuevo]")?;
        assert!(!app.screen().selected("role:treeitem[Nuevo]")?);
    }
    Ok(())
}

#[test]
fn a_late_deck_delete_does_not_replace_the_screen() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = two_cards_on_disk("late-deck-delete");
    let db = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
    let empty = typr_core::store::Command::CreateDeck {
        parent: None,
        name: "Biology".to_owned(),
    };
    db.apply(&empty, 0).unwrap();
    drop(db);
    let (mut app, held) = asked_too_late(&root, "down")?;
    app.press("role:treeitem[Biology]")?;
    app.press("role:button[Deck menu]")?;
    app.wait_for("role:menuitem[Delete deck]")?;
    app.press("role:menuitem[Delete deck]")?;
    app.wait_for_gone("role:menuitem[Delete deck]", FIVE)?;
    trash_stays(&mut app, held)?;
    assert_eq!(app.screen().count("role:treeitem[Biology]")?, 0);
    Ok(())
}

/// The saved text of "gato" and the draft kept beside it.
fn text_on_disk(root: &std::path::Path) -> (String, Option<String>) {
    let db = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
    let card = db.snapshot().unwrap().cards[0].clone();
    let draft = db.draft(card.id).unwrap();
    (card.markdown, draft)
}

#[test]
fn text_typed_during_a_save_is_kept() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("type-in-save");
    let mut app = open_gato(&root)?;
    let held = hold_the_store(&root);
    app.type_text("label:Card source", "ONE")?;
    app.wait_for("Unsaved")?;
    app.press("role:button[Save]")?;
    app.type_text("label:Card source", "TWO")?;
    drop(held);
    // The grid under the editor names the card by its saved text.
    app.wait_for("role:button[/^Pin .*ONE/]")?;
    // A pin draws the editor again from what the shell kept.
    pin_the_open_card(&mut app)?;
    app.wait_for("role:button[/^Unpin .*ONE/]")?;
    app.wait_for("Unsaved")?;
    let (saved, draft) = text_on_disk(&root);
    let draft = draft.expect("the newer text is stored");
    assert!(saved.contains("ONE") && !saved.contains("TWO"), "{saved}");
    assert!(draft.contains("ONE") && draft.contains("TWO"), "{draft}");
    app.press("role:button[Save]")?;
    app.wait_for("text:/^Saved$/")?;
    app.press("role:button[Close]")?;
    editor_closes(&mut app)?;
    drop(app);
    assert_eq!(text_on_disk(&root), (draft, None));
    Ok(())
}

/// Presses the keys of `text` with no click, so they reach only what has the keyboard.
fn keep_typing(app: &mut Headless, text: &str) -> Result<(), String> {
    for key in text.chars() {
        app.press_key(&key.to_string())?;
    }
    Ok(())
}

/// Opens "gato" for editing: over the grid, full screen, or in its place in the notebook.
fn edit_gato_in(root: &std::path::Path, place: &str) -> Result<Headless, String> {
    if place != "note" {
        let mut app = open_gato(root)?;
        if place == "full screen" {
            app.press("role:button[Expand]")?;
            app.wait_for("role:button[Shrink]")?;
        }
        return Ok(app);
    }
    let mut app = open_spanish(root)?;
    app.press("role:button[Notebook]")?;
    app.wait_for("role:button[Edit] >> nth=0")?;
    app.press("role:button[Edit] >> nth=0")?;
    app.wait_for("role:button[Card info]")?;
    Ok(app)
}

#[test]
fn typing_goes_on_through_a_save() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    for place in ["modal", "full screen", "note"] {
        let root = library_on_disk("type-through");
        let mut app = edit_gato_in(&root, place)?;
        let held = hold_the_store(&root);
        app.type_text("label:Card source", "ab")?;
        app.wait_for("Unsaved")?;
        app.press("role:button[Save]")?;
        // Back in the source as a save from the menu leaves it, with the text that was sent.
        app.type_text("label:Card source", "x")?;
        app.press_key("backspace")?;
        drop(held);
        app.wait_for("text:/^Saved$/")?;
        keep_typing(&mut app, "cd")?;
        app.wait_for("text:/^abcdgato$/")
            .map_err(|why| format!("{place}: {why}"))?;
    }
    Ok(())
}

#[test]
fn typing_in_a_field_goes_on_through_a_save() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = fields_on_disk("field-through");
    let mut app = open_gato(&root)?;
    let held = hold_the_store(&root);
    change_meaning(&mut app, "cat", "feline")?;
    app.press("role:button[Save]")?;
    app.type_text("text:feline >> nth=0", "s")?;
    drop(held);
    // The source under the fields is the saved text.
    app.wait_for("text:/^feline$/")?;
    keep_typing(&mut app, "ab")?;
    app.wait_for("text:/^felinesab$/")?;
    Ok(())
}

#[test]
fn another_write_leaves_the_keyboard_in_the_source() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("write-while-typing");
    let mut app = open_gato(&root)?;
    let held = hold_the_store(&root);
    pin_the_open_card(&mut app)?;
    app.type_text("label:Card source", "ab")?;
    drop(held);
    app.wait_for("role:button[Unpin gato]")?;
    keep_typing(&mut app, "cd")?;
    app.wait_for("text:/^abcdgato$/")
}

#[test]
fn fields_typed_during_a_save_are_kept() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = fields_on_disk("fields-in-save");
    let mut app = open_gato(&root)?;
    let held = hold_the_store(&root);
    change_meaning(&mut app, "cat", "feline")?;
    app.press("role:button[Save]")?;
    change_meaning(&mut app, "feline", "tomcat")?;
    drop(held);
    // The source under the fields is the saved text.
    app.wait_for("text:/^feline$/")?;
    pin_the_open_card(&mut app)?;
    app.wait_for("role:button[Unpin gato]")?;
    app.wait_for("Unsaved")?;
    app.wait_for("text:/^tomcat$/")?;
    drop(app);
    let kept = ("feline".to_owned(), Some("tomcat".to_owned()));
    assert_eq!(meaning_on_disk(&root), kept);
    Ok(())
}

#[test]
fn typing_back_to_what_was_sent_leaves_no_draft() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = fields_on_disk("back-in-save");
    let mut app = open_gato(&root)?;
    let held = hold_the_store(&root);
    change_meaning(&mut app, "cat", "feline")?;
    app.press("role:button[Save]")?;
    change_meaning(&mut app, "feline", "tomcat")?;
    change_meaning(&mut app, "tomcat", "feline")?;
    drop(held);
    app.wait_for("text:/^Saved$/")?;
    app.press("role:button[Close]")?;
    editor_closes(&mut app)?;
    drop(app);
    assert_eq!(meaning_on_disk(&root), ("feline".to_owned(), None));
    Ok(())
}

#[test]
fn save_and_leave_asks_again_about_newer_text() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = fields_on_disk("leave-in-save");
    let mut app = open_gato(&root)?;
    let held = hold_the_store(&root);
    change_meaning(&mut app, "cat", "feline")?;
    jump(&mut app, "Biology")?;
    answer(&mut app, "Save and leave")?;
    change_meaning(&mut app, "feline", "tomcat")?;
    drop(held);
    app.wait_for(LEAVE_ASK)?;
    assert!(app.screen().selected("role:treeitem[All cards]")?);
    // The second answer still leads to the place asked for.
    answer(&mut app, "Save and leave")?;
    editor_closes(&mut app)?;
    wait_selected(&mut app, "role:treeitem[Biology]")?;
    drop(app);
    assert_eq!(meaning_on_disk(&root), ("tomcat".to_owned(), None));
    Ok(())
}

#[test]
fn a_late_refusal_does_not_trap_another_card() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = two_cards_on_disk("late-refusal");
    refuse(&root, "UPDATE OF markdown ON card");
    let mut app = open_gato(&root)?;
    let held = hold_the_store(&root);
    app.type_text("label:Card source", "ONE")?;
    app.wait_for("Unsaved")?;
    app.press("role:button[Save]")?;
    app.press("role:button[Close]")?;
    answer(&mut app, "Discard")?;
    editor_closes(&mut app)?;
    app.press("role:button[hola]")?;
    drop(held);
    app.wait_for("role:button[Card info]")?;
    told_once(&mut app, "Not saved")?;
    app.press("role:button[Close]")?;
    editor_closes(&mut app)
}

#[test]
fn a_save_refused_after_another_card_was_asked_for_does_not_trap_it() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("late-refusal-link");
    let mut app = open_linked(&root)?;
    refuse(&root, "UPDATE OF markdown ON card");
    let held = hold_the_store(&root);
    pin_the_open_card(&mut app)?;
    app.press(LINK)?;
    app.type_text("label:Card source", "ONE")?;
    app.wait_for("Unsaved")?;
    app.press("role:button[Save]")?;
    drop(held);
    app.wait_for("text:/^see /")?;
    // The refusal is told once; if it were this card's own, Close would stay.
    told_once(&mut app, "Not saved")?;
    app.press("role:button[Close]")?;
    editor_closes(&mut app)
}

#[test]
fn the_last_of_two_saves_decides_about_leaving() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = fields_on_disk("two-saves");
    let mut app = open_gato(&root)?;
    let held = hold_the_store(&root);
    change_meaning(&mut app, "cat", "feline")?;
    app.press("role:button[Save]")?;
    change_meaning(&mut app, "feline", "tomcat")?;
    app.press("role:button[Close]")?;
    answer(&mut app, "Save and leave")?;
    drop(held);
    editor_closes(&mut app)?;
    assert!(!app.screen().shows(LEAVE_ASK));
    drop(app);
    assert_eq!(meaning_on_disk(&root), ("tomcat".to_owned(), None));
    Ok(())
}

#[test]
fn a_clean_editor_is_left_at_once() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut app = open_gato(&fields_on_disk("jump-clean"))?;
    jump(&mut app, "Biology")?;
    editor_closes(&mut app)?;
    assert!(!app.screen().shows(LEAVE_ASK));
    wait_selected(&mut app, "role:treeitem[Biology]")
}

#[test]
fn unsaved_fields_come_back_after_a_restart() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = fields_on_disk("fields-restart");
    drop(edit_a_field(&root)?);
    let mut app = open_gato(&root)?;
    app.wait_for("Unsaved")?;
    app.wait_for("text:/^feline$/")?;
    Ok(())
}

#[test]
fn expanding_a_notebook_card_keeps_its_unsaved_fields() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut app = open_library(&fields_on_disk("notebook-fields"));
    app.wait_for("role:treeitem[Spanish]")?;
    app.press("role:treeitem[Spanish]")?;
    app.wait_for("role:button[Notebook]")?;
    app.press("role:button[Notebook]")?;
    app.wait_for("role:button[Edit] >> nth=0")?;
    app.press("role:button[Edit] >> nth=0")?;
    app.wait_for("Fields")?;
    app.clear("text:cat >> nth=0")?;
    app.type_text("text:Value", "feline")?;
    app.wait_for("Unsaved")?;
    app.press("role:button[Expand]")?;
    app.wait_for("role:button[Shrink]")?;
    app.wait_for("Unsaved")?;
    app.wait_for("text:/^feline$/")?;
    Ok(())
}

/// The deck select of an open "gato" picks `deck`.
fn move_to(app: &mut Headless, deck: &str) -> Result<(), String> {
    app.press("role:combobox[Deck]")?;
    app.press(&format!("role:option[{deck}]"))
}

#[test]
fn unsaved_text_is_not_moved_under_a_template() -> Result<(), String> {
    use typr_core::store::{Command, Db, Outcome};
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = two_decks_on_disk("move-unsaved");
    let db = Db::open(&root.join("typr.sqlite3")).unwrap();
    let deck = db.snapshot().unwrap().cards[1].deck;
    let template = Some("<<Word>>".to_owned());
    db.apply(&Command::SetDeckTemplate { deck, template }, 0)
        .unwrap();
    for (parent, name) in [(Some(deck), "Cells"), (None, "Plain")] {
        let name = name.to_owned();
        let made = db.apply(&Command::CreateDeck { parent, name }, 0).unwrap();
        assert!(matches!(made, Outcome::Deck(_)));
    }
    drop(db);
    let mut app = open_gato(&root)?;
    app.type_text("label:Card source", "TYPED")?;
    app.wait_for("Unsaved")?;
    let refusal = "text:/^Not moved: save or discard your changes first\\.$/";
    // Its own template, and the one a deck gets from its parent.
    for (told, deck) in [(1, "Biology"), (2, "Cells")] {
        move_to(&mut app, deck)?;
        app.wait_for(&format!("{refusal} >> nth={}", told - 1))?;
        app.wait_for("role:combobox[Deck] >> text:Spanish")?;
        app.wait_for("Unsaved")?;
    }
    let (saved, draft) = text_on_disk(&root);
    assert_eq!(saved, "gato\n---\ncat");
    assert!(draft.is_some_and(|text| text.contains("TYPED")));

    // A deck with no template takes the card and what is typed.
    move_to(&mut app, "Plain")?;
    app.wait_for("role:combobox[Deck] >> text:Plain")?;
    app.wait_for("Unsaved")?;
    app.press("role:button[Save]")?;
    app.wait_for("text:/^Saved$/")?;
    // Saved, it can go under the template and keeps its text.
    move_to(&mut app, "Biology")?;
    app.wait_for("role:combobox[Deck] >> text:Biology")?;
    app.wait_for("label:Word")?;
    assert_eq!(app.screen().count(refusal)?, 2);
    drop(app);
    let (saved, draft) = text_on_disk(&root);
    assert!(saved.contains("TYPED"), "{saved}");
    assert_eq!(draft, None);
    Ok(())
}

#[test]
fn a_refused_move_does_not_trap_the_editor() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = two_decks_on_disk("no-move");
    refuse(&root, "UPDATE OF deck_id ON card");
    let mut app = open_gato(&root)?;
    app.press("role:combobox[Deck]")?;
    app.press("role:option[Biology]")?;
    told_once(&mut app, "Not moved")?;
    app.press_key("escape")?;
    editor_closes(&mut app)
}

#[test]
fn a_refused_archive_does_not_trap_the_editor() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("no-archive");
    refuse(&root, "UPDATE OF archived ON card");
    let mut app = open_gato(&root)?;
    app.press("role:button[More]")?;
    app.press("role:menuitem[Archive card]")?;
    told_once(&mut app, "Not archived")?;
    app.press("role:button[Close]")?;
    editor_closes(&mut app)
}

#[test]
fn a_refused_delete_keeps_the_unsaved_fields() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = fields_on_disk("no-editor-delete");
    refuse(&root, "UPDATE OF trashed_at ON card");
    let mut app = edit_a_field(&root)?;
    app.press("role:button[More]")?;
    app.press("role:menuitem[Delete card]")?;
    told_once(&mut app, "Not deleted")?;
    jump(&mut app, "Biology")?;
    app.wait_for(LEAVE_ASK)?;
    drop(app);
    assert_eq!(meaning_on_disk(&root).1.as_deref(), Some("feline"));
    Ok(())
}

/// "gato", open with its info shown, beside "hola", which links to it.
fn open_linked(root: &std::path::Path) -> Result<Headless, String> {
    use typr_core::store::{Command, Db};
    let db = Db::open(&root.join("typr.sqlite3")).unwrap();
    let hola = Command::CreateCard {
        deck: db.snapshot().unwrap().decks[0].id,
        markdown: "hola\n---\nsee [[gato]]".to_owned(),
    };
    db.apply(&hola, 0).unwrap();
    drop(db);
    let mut app = open_gato(root)?;
    app.press("role:button[Card info]")?;
    app.wait_for(LINK)?;
    Ok(app)
}

/// [`open_linked`] with unsaved text, asked to open the linked card.
fn linked_and_dirty(root: &std::path::Path) -> Result<Headless, String> {
    let mut app = open_linked(root)?;
    app.type_text("label:Card source", "!")?;
    app.wait_for("Unsaved")?;
    app.press(LINK)?;
    app.wait_for(LEAVE_ASK)?;
    Ok(app)
}

/// The grid under the modal has a "hola" too; the drawer's link is drawn after it.
const LINK: &str = "id:inspector >> role:button[hola]";

#[test]
fn a_linked_card_opens_once_the_question_is_answered() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut app = linked_and_dirty(&library_on_disk("link-asks"))?;
    answer(&mut app, "Stay")?;
    app.wait_for("Unsaved")?;
    app.press(LINK)?;
    answer(&mut app, "Discard")?;
    app.wait_for_gone("Unsaved", FIVE)?;
    app.wait_for("text:/^see /")?;
    Ok(())
}

#[test]
fn a_refused_save_does_not_open_the_linked_card() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("link-refused");
    refuse(&root, "UPDATE OF markdown ON card");
    let mut app = linked_and_dirty(&root)?;
    answer(&mut app, "Save and leave")?;
    std::thread::sleep(std::time::Duration::from_millis(500));
    app.settle();
    app.wait_for("text:/^Not saved: .*nope/")?;
    app.wait_for("Unsaved")?;
    assert_eq!(app.screen().count("text:/^see /")?, 0, "hola opened");
    // The link is forgotten with the refusal: leaving by hand goes back to the grid.
    app.press("role:button[Close]")?;
    answer(&mut app, "Discard")?;
    editor_closes(&mut app)
}

#[test]
fn a_late_archive_does_not_close_another_card() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("late-archive");
    let mut app = open_linked(&root)?;
    let held = hold_the_store(&root);
    pin_the_open_card(&mut app)?;
    app.press(LINK)?;
    app.press("role:button[More]")?;
    app.press("role:menuitem[Archive card]")?;
    drop(held);
    // The grid under the editor loses the card once the archive is answered.
    app.wait_for_gone("role:button[/^(Pin|Unpin) gato$/]", FIVE)?;
    app.wait_for("text:/^see /")?;
    app.wait_for("role:button[Card info]")
}

#[test]
fn removing_a_note_from_its_editor_keeps_the_notebook() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    for removal in ["Archive card", "Delete card"] {
        let mut app = open_spanish(&two_cards_on_disk("notebook-removal"))?;
        app.press("role:button[Notebook]")?;
        app.wait_for("role:button[Edit] >> nth=0")?;
        app.press("role:button[Edit] >> nth=0")?;
        app.wait_for("label:Card source")?;
        app.press("role:button[More]")?;
        app.press(&format!("role:menuitem[{removal}]"))?;
        app.wait_for_gone("label:Card source", FIVE)?;
        app.wait_for("text:hello")?;
        assert!(app.screen().selected("role:treeitem[Spanish]")?);
    }
    Ok(())
}

/// Two new cards in two decks, at most `cap` new a day, and one of them learned today.
fn learned_one_today(name: &str, cap: u32) -> std::path::PathBuf {
    use typr_core::model::{Grade, SettingKey, SettingValue};
    use typr_core::store::Command;
    use typr_core::time::{Clock, SystemClock};
    let root = two_decks_on_disk(name);
    let db = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
    db.apply(
        &Command::SetSetting {
            key: SettingKey::NewPerDay,
            value: SettingValue::Number(cap),
        },
        0,
    )
    .unwrap();
    let card = db.snapshot().unwrap().cards[0].id;
    db.apply(
        &Command::Grade {
            card,
            key: "fwd".to_owned(),
            grade: Grade::Remembered,
            duration_ms: None,
        },
        SystemClock.now_ms(),
    )
    .unwrap();
    root
}

#[test]
fn the_new_count_is_what_is_left_today() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    // Two cards are still new, and two a day less the one learned leaves one of them.
    let root = learned_one_today("left-today", 2);
    {
        let db = typr_core::store::Db::open(&root.join("typr.sqlite3")).unwrap();
        let deck = db.snapshot().unwrap().decks[0].id;
        db.apply(
            &typr_core::store::Command::CreateCard {
                deck,
                markdown: "pez\n---\nfish".to_owned(),
            },
            0,
        )
        .unwrap();
    }
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    in_the_real_window(&mut app)?;
    open_all_cards(&mut app)?;
    app.wait_for("role:button[Review new 1]")?;
    Ok(())
}

#[test]
fn a_spent_allowance_offers_no_new_session() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = learned_one_today("spent", 1);
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    in_the_real_window(&mut app)?;
    open_all_cards(&mut app)?;
    app.wait_for("role:button[Cram]")?;
    assert_eq!(app.screen().count("text:/^Review new/")?, 0);
    app.press("role:treeitem[Due today]")?;
    app.wait_for("Nothing is due. You're done for today")?;
    assert_eq!(app.screen().count("text:/^Review new/")?, 0);
    Ok(())
}

#[test]
fn an_empty_session_says_so() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = learned_one_today("empty-session", 1);
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    in_the_real_window(&mut app)?;
    open_all_cards(&mut app)?;
    app.wait_for("role:button[Cram]")?;
    app.press_key("s")?;
    app.wait_for("Nothing is due right now.")?;
    app.press_key("n")?;
    app.wait_for("No new cards left today.")?;
    assert_eq!(app.screen().count("role:button[Show answer]")?, 0);
    Ok(())
}

fn manual_clock<C: nsh_core::element::Component>() -> EngineConfig
where
    C::Props: Default,
{
    let mut config = EngineConfig::new(Root::of::<C>());
    config.clock = nsh_engine::Clock::manual(std::time::SystemTime::UNIX_EPOCH);
    config
}

/// Starts an app on a card due shortly and returns it while the card is still not due. A start that
/// overran the margin is thrown away and tried again with a longer one, so no machine is too slow.
fn before_due(
    mut start: impl FnMut(i64) -> Result<Headless, String>,
) -> Result<(Headless, i64), String> {
    for margin in [3_000, 15_000, 60_000] {
        let due = now() + margin;
        let app = start(due)?;
        let counted = app.screen().count("text:/^1$/")?;
        if now() < due {
            assert_eq!(counted, 0, "not due yet");
            return Ok((app, due));
        }
    }
    Err("the app took over a minute to start".to_owned())
}

fn sleep_past(due: i64) {
    let left = u64::try_from(due - now()).unwrap_or(0);
    std::thread::sleep(std::time::Duration::from_millis(left + 100));
}

#[test]
fn a_card_coming_due_updates_the_count() -> Result<(), String> {
    static DUE: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);
    #[component]
    fn Soon() -> impl IntoElement {
        typr::ui::tokens::install();
        let mut snapshot = fixture();
        snapshot.cards[0].due_at = Some(DUE.load(std::sync::atomic::Ordering::Relaxed));
        typr::shell::shell(snapshot, true)
    }
    let (mut app, due) = before_due(|due| {
        DUE.store(due, std::sync::atomic::Ordering::Relaxed);
        let mut app = Headless::start(manual_clock::<Soon>()).unwrap();
        in_the_real_window(&mut app)?;
        open_all_cards(&mut app)?;
        app.wait_for("role:treeitem[Verbs]")?;
        Ok(app)
    })?;
    app.type_text("text:/^Search cards/", "ab")?;
    // The card's due time is the wall clock's; the minute tick is the app clock's.
    sleep_past(due);
    app.fast_forward(std::time::Duration::from_secs(61))?;
    assert_eq!(
        app.screen().count("text:/^1$/")?,
        3,
        "Due today, Spanish and Verbs"
    );
    app.press_key("c")?;
    assert_eq!(
        app.screen().input_text("text:abc")?,
        Some("abc"),
        "the search field kept the focus"
    );
    Ok(())
}

#[test]
fn typing_in_the_editor_across_a_tick_keeps_the_focus() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("tick-editor");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(manual_clock::<typr::shell::App>()).unwrap();
    in_the_real_window(&mut app)?;
    open_all_cards(&mut app)?;
    app.wait_for("role:button[gato]")?;
    app.press("role:button[gato]")?;
    app.wait_for("Card source")?;
    app.type_text("label:Card source", "a")?;
    app.fast_forward(std::time::Duration::from_secs(61))?;
    app.press_key("b")?;
    let source = app.screen().input_text("label:Card source")?;
    assert!(
        source.is_some_and(|text| text.contains("ab")),
        "the source kept the focus and the text: {source:?}"
    );
    Ok(())
}

#[test]
fn a_write_counts_the_cards_that_came_due_before_it() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let (mut app, due) = before_due(|due| {
        let root = learned_one_today("due-at-write", 0);
        rusqlite::Connection::open(root.join("typr.sqlite3"))
            .unwrap()
            .execute(
                "UPDATE prompt SET due_at = ?1 WHERE due_at IS NOT NULL",
                [due],
            )
            .unwrap();
        unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
        // The app clock never moves, so no tick can do the counting.
        let mut app = Headless::start(manual_clock::<typr::shell::App>()).unwrap();
        in_the_real_window(&mut app)?;
        open_all_cards(&mut app)?;
        app.wait_for("role:button[New deck]")?;
        Ok(app)
    })?;
    sleep_past(due);
    app.press("role:button[New deck]")?;
    app.type_text("text:Deck name", "Maths")?;
    app.press_key("enter")?;
    app.wait_for("role:treeitem[Maths]")?;
    assert_eq!(
        app.screen().count("text:/^1$/")?,
        2,
        "Due today and the card's deck"
    );
    Ok(())
}

#[test]
fn an_empty_cram_says_so() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = empty_library_on_disk("empty-cram");
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    let mut app = Headless::start(EngineConfig::new(Root::of::<typr::shell::App>())).unwrap();
    in_the_real_window(&mut app)?;
    app.wait_for("role:treeitem[Spanish]")?;
    app.press("role:treeitem[Spanish]")?;
    app.wait_for("role:button[Cram]")?;
    app.press("role:button[Cram]")?;
    app.wait_for("There are no cards to cram here.")?;
    Ok(())
}

fn now() -> i64 {
    use typr_core::time::{Clock, SystemClock};
    SystemClock.now_ms()
}

#[component]
fn WideTagsProbe() -> impl IntoElement {
    use typr::scope::filter::Filter;
    typr::ui::tokens::install();
    let filter = signal(Filter::for_scope(&Snapshot::default(), None));
    let chosen = signal(None::<i64>);
    let cards = computed(|| {
        let mut card = CardSummary::default();
        card.id = 1;
        card.markdown = "gato".to_owned();
        card.sides = 2;
        card.tags = vec!["core".to_owned(), "verbs".to_owned()];
        card.due_at = Some(now() + 100 * typr_core::time::DAY_MS);
        vec![card]
    });
    view()
        .flex_1()
        .child(typr::pages::table::table(
            cards,
            filter,
            chosen,
            signal(Default::default()),
            |_| {},
        ))
        .child(view().flex_row().child(text("core, verbz").text_sm()))
        .child(
            view()
                .flex_row()
                .child(text("100 days · 2099-01-01").text_sm()),
        )
        .child(view().flex_row().child(text("Reviewz").text_xs()))
}

/// At 1100 wide two short tags and a due date show in full, and the columns still fit the width
/// they did, so a narrow window overflows no more than before.
#[test]
fn the_table_shows_short_tags_and_a_due_date_in_full() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(
        nsh_testing::windowed_root::<WideTagsProbe>(),
    ))
    .unwrap();
    app.first_render()?;
    app.set_viewport(Size {
        width: px(1100.0 - 240.0),
        height: px(600.0),
    })?;
    app.wait_for("text:gato")?;
    app.settle();
    let width = |selector: &str| -> Result<f32, String> {
        Ok(app
            .screen()
            .layout(selector)?
            .ok_or("missing")?
            .bounds
            .size
            .width
            .0)
    };
    for (cell, natural) in [
        ("text:core, verbs", "text:core, verbz"),
        ("text:/days · /", "text:100 days · 2099-01-01"),
        ("text:Reviews", "text:Reviewz"),
    ] {
        let (shown, needed) = (width(&format!("{cell} >> nth=0"))?, width(natural)?);
        assert!(
            shown >= needed,
            "{cell} has {shown}pt of the {needed}pt it needs"
        );
    }
    Ok(())
}

/// Opens "gato" in the dialog the editor shows in, or full screen.
fn open_gato_on_desktop(root: &std::path::Path, expanded: bool) -> Result<Headless, String> {
    let mut app = open_desktop_library(root);
    open_all_cards(&mut app)?;
    app.wait_for("role:button[gato]")?;
    app.press("role:button[gato]")?;
    app.wait_for("label:Card source")?;
    if expanded {
        app.press("role:button[Expand]")?;
        app.wait_for("role:button[Shrink]")?;
    }
    Ok(app)
}

#[test]
fn the_save_shortcut_saves_a_text_card_from_its_source() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    for expanded in [false, true] {
        let root = library_on_disk("save-shortcut-text");
        let mut app = open_gato_on_desktop(&root, expanded)?;
        // Nothing to save: nothing happens.
        app.press_key("cmd+s")?;
        app.wait_for("text:/^Saved$/")?;
        app.clear("label:Card source")?;
        app.type_text("label:Card source", "sapo\n---\ntoad")?;
        app.wait_for("Unsaved")?;
        app.press_key("cmd+s")?;
        app.wait_for("text:/^Saved$/")?;
        drop(app);
        assert_eq!(text_on_disk(&root), ("sapo\n---\ntoad".to_owned(), None));
    }
    Ok(())
}

#[test]
fn the_save_shortcut_saves_a_templated_card() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    for expanded in [false, true] {
        let root = fields_on_disk("save-shortcut-fields");
        let mut app = open_gato_on_desktop(&root, expanded)?;
        app.type_text("label:Meaning", "s")?;
        app.wait_for("Unsaved")?;
        app.press_key("cmd+s")?;
        app.wait_for("text:/^Saved$/")?;
        drop(app);
        assert_eq!(meaning_on_disk(&root), ("cats".to_owned(), None));
    }
    Ok(())
}

#[test]
fn a_question_mark_closes_the_shortcut_panel_only_while_its_filter_is_empty() -> Result<(), String>
{
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("shortcut-panel-question-mark");
    let mut app = open_desktop_library(&root);
    open_all_cards(&mut app)?;
    let filter = "text:Find a shortcut";
    app.press_key("shift+/")?;
    app.wait_for(filter)?;
    app.type_text(filter, "s?")?;
    // Typed: the filter now matches nothing.
    app.wait_for("No matching command")?;
    app.press_key("escape")?;
    app.press_key("escape")?;
    app.wait_for_gone("Review cards that are due", FIVE)?;

    app.press_key("shift+/")?;
    app.wait_for(filter)?;
    app.type_text(filter, "?")?;
    // The panel's heading and its own row both go: it is shut, not filtered.
    app.wait_for_gone("Keyboard shortcuts", FIVE)?;
    Ok(())
}

/// Opens Spanish in the notebook and edits its "gato" in place.
fn edit_gato_in_the_notebook(root: &std::path::Path) -> Result<Headless, String> {
    let mut app = open_desktop_library(root);
    app.wait_for("role:treeitem[Spanish]")?;
    app.press("role:treeitem[Spanish]")?;
    app.wait_for("role:button[Notebook]")?;
    app.press("role:button[Notebook]")?;
    app.wait_for("role:button[Edit] >> nth=0")?;
    app.press("role:button[Edit] >> nth=0")?;
    app.wait_for("label:Card source")?;
    Ok(app)
}

#[test]
fn the_save_shortcut_saves_the_notebooks_open_card() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("save-shortcut-inline");
    let mut app = edit_gato_in_the_notebook(&root)?;
    app.clear("label:Card source")?;
    app.type_text("label:Card source", "sapo\n---\ntoad")?;
    app.wait_for("Unsaved")?;
    app.press_key("cmd+s")?;
    app.wait_for("text:/^Saved$/")?;
    drop(app);
    assert_eq!(text_on_disk(&root), ("sapo\n---\ntoad".to_owned(), None));

    let root = fields_on_disk("save-shortcut-inline-fields");
    let mut app = edit_gato_in_the_notebook(&root)?;
    app.type_text("label:Meaning", "s")?;
    app.wait_for("Unsaved")?;
    app.press_key("cmd+s")?;
    app.wait_for("text:/^Saved$/")?;
    drop(app);
    assert_eq!(meaning_on_disk(&root), ("cats".to_owned(), None));
    Ok(())
}

#[test]
fn the_save_shortcut_follows_the_inline_editor_to_another_card() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = column_on_disk("save-shortcut-moved");
    let mut app = edit_gato_in_the_notebook(&root)?;
    // Gato's editor is open: the first "Edit" is its mode toggle, the second opens alfa's note.
    app.press("role:button[Edit] >> nth=1")?;
    app.settle();
    app.wait_for("label:Card source")?;
    app.clear("label:Card source")?;
    app.type_text("label:Card source", "delta\n---\ncuatro")?;
    app.wait_for("Unsaved")?;
    app.press_key("cmd+s")?;
    app.wait_for("text:/^Saved$/")?;
    drop(app);
    assert_eq!(
        deck_order_on_disk(&root),
        ["gato\n---\ncat", "delta\n---\ncuatro", "beta\n---\ndos"]
    );
    Ok(())
}

#[test]
fn a_refused_save_does_not_follow_the_inline_editor_to_another_card() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = column_on_disk("refused-save-moved");
    refuse(&root, "UPDATE OF markdown ON card");
    let mut app = edit_gato_in_the_notebook(&root)?;
    app.type_text("label:Card source", "!")?;
    app.wait_for("Unsaved")?;
    app.press("role:button[Save]")?;
    app.wait_for("text:/^Not saved: .*nope/")?;
    app.press("role:button[Edit] >> nth=1")?;
    app.settle();
    app.wait_for("label:Card source")?;
    assert_eq!(app.screen().count("text:/^Not saved/")?, 0);
    Ok(())
}

#[test]
fn a_late_refusal_is_told_by_toast_after_the_inline_editor_moved() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = column_on_disk("late-refusal-inline");
    refuse(&root, "UPDATE OF markdown ON card");
    let mut app = edit_gato_in_the_notebook(&root)?;
    let held = hold_the_store(&root);
    app.type_text("label:Card source", "!")?;
    app.wait_for("Unsaved")?;
    app.press("role:button[Save]")?;
    app.press("role:button[Edit] >> nth=1")?;
    drop(held);
    app.wait_for("label:Card source")?;
    told_once(&mut app, "Not saved")?;
    // Typing clears the editor's own line, so what stays is the toast.
    app.type_text("label:Card source", "?")?;
    app.wait_for("Unsaved")?;
    assert_eq!(app.screen().count("text:/^Not saved: .*nope/")?, 1);
    Ok(())
}

/// Text left in an editor that is no longer on screen is not saved behind the user's back.
#[test]
fn the_save_shortcut_saves_nothing_once_the_notebook_is_gone() -> Result<(), String> {
    let _turn = ENV.lock().unwrap_or_else(|poison| poison.into_inner());
    let root = library_on_disk("save-shortcut-inline-gone");
    let mut app = edit_gato_in_the_notebook(&root)?;
    app.type_text("label:Card source", "!")?;
    app.wait_for("Unsaved")?;
    app.press("role:button[Grid]")?;
    app.wait_for_gone("label:Card source", FIVE)?;
    app.press_key("cmd+s")?;
    app.settle();
    drop(app);
    assert_eq!(text_on_disk(&root).0, "gato\n---\ncat");
    Ok(())
}
