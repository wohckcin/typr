#![expect(
    clippy::let_underscore_must_use,
    reason = "tests clean up temp dirs and drive the UI best-effort"
)]
//! Every screen in both appearances: the same text keeps its size and weight, and its colour is the
//! theme's, so it changes between light and dark. No pixels: the engine resolves the style.

use std::path::PathBuf;

use nsh_core::element::Component;
use nsh_core::platform::ColorScheme;
use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;
use typr::keymap::Surface;
use typr_core::model::Snapshot;
use typr_core::session::{Entry, Queue, Session};

use typr::components::embed::embedded;
use typr::components::sidebar::{Action, Group, Item, Sidebar, sidebar};
use typr::pages::column::column;
use typr::pages::dashboard::dashboard;
use typr::pages::diagnostics::{SlowCommand, diagnostics};
use typr::pages::editor::editor;
use typr::pages::grid::{Tile, grid};
use typr::pages::history::{Record, history};
use typr::pages::keymap::{Mode, jump_items, jump_to_page, panel};
use typr::pages::list::list;
use typr::pages::notebook::notebook;
use typr::pages::settings::{LibraryInfo, SettingsContext, Values, settings};
use typr::pages::study::study;
use typr::pages::table::table;
use typr::ui::toast::Toasts;

/// The resolved style of the first text matching `selector`: font size in bits, weight, colour.
fn resolved<C: Component>(scheme: ColorScheme, selector: &str) -> (u32, u16, u32)
where
    C::Props: Default,
{
    let mut config = EngineConfig::new(Root::of::<C>());
    config.environment.color_scheme = scheme;
    let mut app = Headless::start(config).expect("the screen starts");
    app.first_render().expect("the screen settles");
    app.wait_for(selector).expect("the screen draws its text");
    let style = app
        .screen()
        .span_style(selector)
        .expect("the style resolves");
    (
        style.font_size.0.to_bits(),
        style.font_weight,
        style.color.0,
    )
}

/// The theme colours a screen paints its text with, as a reference the check compares against.
#[derive(Clone, Copy)]
enum Token {
    Foreground,
    InvertedForeground,
    Tag,
    MutedForeground,
}

#[component]
fn ForegroundRef() -> impl IntoElement {
    typr::ui::tokens::install();
    text("ref").text_color(typr::ui::tokens::foreground)
}

#[component]
fn InvertedForegroundRef() -> impl IntoElement {
    typr::ui::tokens::install();
    text("ref").text_color(typr::ui::tokens::inverted_foreground)
}

#[component]
fn MutedForegroundRef() -> impl IntoElement {
    typr::ui::tokens::install();
    text("ref").text_color(typr::ui::tokens::muted_foreground)
}

#[component]
fn TagRef() -> impl IntoElement {
    typr::ui::tokens::install();
    text("ref").text_color(typr::ui::tokens::tag_foreground)
}

/// The packed colour `token` resolves to in `scheme`, read from a text painted with it.
fn expected(scheme: ColorScheme, token: Token) -> u32 {
    match token {
        Token::Foreground => resolved::<ForegroundRef>(scheme, "text:ref").2,
        Token::InvertedForeground => resolved::<InvertedForegroundRef>(scheme, "text:ref").2,
        Token::Tag => resolved::<TagRef>(scheme, "text:ref").2,
        Token::MutedForeground => resolved::<MutedForegroundRef>(scheme, "text:ref").2,
    }
}

/// Checks one screen in both appearances.
macro_rules! check {
    ($test:ident, $screen:expr, $root:ty, $selector:expr, $token:expr) => {
        #[test]
        fn $test() {
            let (size_light, weight_light, colour_light) =
                resolved::<$root>(ColorScheme::Light, $selector);
            let (size_dark, weight_dark, colour_dark) =
                resolved::<$root>(ColorScheme::Dark, $selector);
            assert_eq!(
                size_light, size_dark,
                "{} moved its font size between appearances",
                $screen
            );
            assert_eq!(
                weight_light, weight_dark,
                "{} moved its weight between appearances",
                $screen
            );
            assert_eq!(
                colour_light,
                expected(ColorScheme::Light, $token),
                "{} does not resolve to the theme colour for that role in light",
                $screen
            );
            assert_eq!(
                colour_dark,
                expected(ColorScheme::Dark, $token),
                "{} does not resolve to the theme colour for that role in dark",
                $screen
            );
            assert_ne!(
                colour_light, colour_dark,
                "{} resolved one colour in both appearances",
                $screen
            );
        }
    };
}

#[component]
fn SidebarScreen() -> impl IntoElement {
    typr::ui::tokens::install();
    sidebar(
        Sidebar::new(vec![Item::new("inbox", "Inbox", Group::Navigation)], true),
        |_: &Action| {},
    )
}

#[component]
fn LibraryScreen() -> impl IntoElement {
    typr::ui::tokens::install();
    typr::shell::shell(Snapshot::default(), true)
}

#[component]
fn GridScreen() -> impl IntoElement {
    typr::ui::tokens::install();
    grid(
        computed(|| {
            let mut tile = Tile::new(1, "Front");
            tile.hidden_sides = 1;
            vec![tile]
        }),
        signal(None),
        signal(Default::default()),
        || 300.0,
        || {},
        || true,
        |_| {},
        |_| {},
        |_, _| {},
        |_, _| {},
    )
}

#[component]
fn ColumnScreen() -> impl IntoElement {
    typr::ui::tokens::install();
    column(
        computed(|| vec![Tile::new(1, "Front")]),
        computed(|| {
            let mut card = typr_core::model::CardSummary::default();
            card.id = 1;
            card.markdown = "Front".to_owned();
            vec![card]
        }),
        signal(Some(1)),
        |_| view().into_element(),
        |_, _| {},
    )
}

#[component]
fn ListScreen() -> impl IntoElement {
    typr::ui::tokens::install();
    list(
        computed(|| vec![Tile::new(1, "Front")]),
        signal(None),
        signal(Default::default()),
        |_| {},
        |_| {},
    )
}

#[component]
fn NotebookScreen() -> impl IntoElement {
    typr::ui::tokens::install();
    notebook(
        computed(|| {
            let mut card = typr_core::model::CardSummary::default();
            card.id = 1;
            card.markdown = "Front".to_owned();
            vec![card]
        }),
        signal(None),
        |_| view().into_element(),
        |_, _| {},
        |_, _| {},
    )
}

#[component]
fn TableScreen() -> impl IntoElement {
    typr::ui::tokens::install();
    table(
        computed(|| {
            let mut card = typr_core::model::CardSummary::default();
            card.id = 1;
            card.markdown = "Front".to_owned();
            vec![card]
        }),
        signal(typr::pages::library::Filter::for_scope(
            &Snapshot::default(),
            None,
        )),
        signal(None),
        signal(Default::default()),
        |_| {},
    )
}

#[component]
fn EditorScreen() -> impl IntoElement {
    typr::ui::tokens::install();
    editor().saved("Question")
}

#[component]
fn EditorDrawerScreen() -> impl IntoElement {
    typr::ui::tokens::install();
    editor()
        .saved("Question")
        .info_open(true)
        .inspector(Some(typr::pages::editor::Inspector {
            tags: vec!["biology".to_owned()],
            history: vec![Record::new("review", "good", "09:00", "tomorrow").keyed("Front", true)],
            ..Default::default()
        }))
}

#[component]
fn GradesScreen() -> impl IntoElement {
    typr::ui::tokens::install();
    typr::pages::history::compact_history(vec![
        Record::new("review", "good", "09:00", "tomorrow").keyed("Front", true),
        Record::new("review", "again", "08:00", "today").keyed("Back", false),
    ])
}

#[component]
fn StudyScreen() -> impl IntoElement {
    typr::ui::tokens::install();
    study(
        std::rc::Rc::new(std::cell::RefCell::new(Session::new(
            Queue::Due,
            vec![Entry::sides(1, ["Question", "Answer"], 0)],
        ))),
        |_, _, _| Ok(()),
        || {},
        || {},
    )
}

#[component]
fn HistoryScreen() -> impl IntoElement {
    typr::ui::tokens::install();
    history(vec![Record::new("review", "good", "09:00", "tomorrow")])
}

#[component]
fn SettingsScreen() -> impl IntoElement {
    typr::ui::tokens::install();
    settings(
        Values::new(20),
        SettingsContext::new({
            let mut info = LibraryInfo::default();
            info.database = PathBuf::from("/tmp/typr/typr.sqlite3");
            info.attachments = PathBuf::from("/tmp/typr/attachments");
            info.logs = PathBuf::from("/tmp/typr/logs");
            info
        }),
        |_, _| {},
        |_| {},
        || {},
    )
}

#[component]
fn KeymapScreen() -> impl IntoElement {
    typr::ui::tokens::install();
    panel(
        Surface::Library,
        Mode::Palette,
        |_id: &nsh_core::element::SharedString| {},
        || {},
    )
}

#[component]
fn JumpToScreen() -> impl IntoElement {
    typr::ui::tokens::install();
    let mut card = typr_core::model::CardSummary::default();
    card.id = 1;
    card.deck = 1;
    card.preview = "Mitosis".into();
    let mut snapshot = Snapshot::default();
    snapshot.decks = vec![typr_core::model::Deck::new(1, "Biology")];
    snapshot.cards = vec![card];
    jump_to_page(jump_items(&snapshot, Surface::Library), |_| {}, || {})
}

#[component]
fn DiagnosticsScreen() -> impl IntoElement {
    typr::ui::tokens::install();
    diagnostics(
        signal(false),
        vec![SlowCommand::new("load deck", 740)],
        Toasts::new(),
        || {},
        || {},
    )
}

#[component]
fn EmbedScreen() -> impl IntoElement {
    typr::ui::tokens::install();
    embedded("Body of the note", Vec::new(), "Note".to_owned())
}

#[component]
fn DashboardScreen() -> impl IntoElement {
    use typr_core::model::{CardSummary, DayActivity, Deck};
    use typr_core::time::DAY_MS;

    typr::ui::tokens::install();
    // 2026-01-01 UTC midnight = 20454 * DAY_MS (days_from_civil(2026, 1, 1) = 20454).
    let jan1_2026 = 20_454 * DAY_MS;
    let now_ms = jan1_2026 + 10 * DAY_MS + 12 * 60 * 60 * 1000;

    let mut card = CardSummary::default();
    card.id = 1;
    card.deck = 1;
    card.prompts = 2;
    card.unscheduled = 1;
    card.due_at = Some(now_ms - 1_000);

    let mut snapshot = Snapshot::default();
    snapshot.decks = vec![Deck::new(1, "Spanish")];
    snapshot.cards = vec![card];

    // 2026-01-01 stays empty (level 0); Jan 2..=5 hit levels 1..=4.
    let activity = vec![
        DayActivity::new(jan1_2026 + DAY_MS, 3, 0),
        DayActivity::new(jan1_2026 + 2 * DAY_MS, 10, 0),
        DayActivity::new(jan1_2026 + 3 * DAY_MS, 20, 1),
        DayActivity::new(jan1_2026 + 4 * DAY_MS, 35, 0),
    ];

    dashboard(
        signal(snapshot),
        signal(activity),
        signal(Some(1)),
        signal(2026),
        computed(|| false),
        move || now_ms,
        0,
        |_| {},
    )
}

check!(
    appearance_sidebar,
    "sidebar",
    SidebarScreen,
    "text:Inbox",
    Token::Foreground
);
check!(
    appearance_library,
    "library",
    LibraryScreen,
    "text:Home >> nth=0",
    Token::Foreground
);
check!(
    appearance_grid,
    "grid",
    GridScreen,
    "text:Front",
    Token::Foreground
);
check!(
    appearance_column,
    "column",
    ColumnScreen,
    "text:Front >> nth=0",
    Token::Foreground
);
check!(
    appearance_notebook,
    "notebook",
    NotebookScreen,
    "text:Front",
    Token::Foreground
);
check!(
    appearance_table,
    "table",
    TableScreen,
    "text:Front",
    Token::Foreground
);
check!(
    appearance_list,
    "list",
    ListScreen,
    "text:Front",
    Token::Foreground
);
check!(
    appearance_editor,
    "editor",
    EditorScreen,
    "text:Question >> nth=1",
    Token::Foreground
);
check!(
    appearance_editor_header_and_drawer,
    "editor drawer",
    EditorDrawerScreen,
    "text:Review history",
    Token::Foreground
);

/// The Remembered and Forgot badges keep their size and weight in both appearances and read as
/// two different tones.
#[test]
fn appearance_history_grade_badges() {
    let light = |s| resolved::<GradesScreen>(ColorScheme::Light, s);
    let dark = |s| resolved::<GradesScreen>(ColorScheme::Dark, s);
    for badge in ["text:Remembered", "text:Forgot"] {
        let (l, d) = (light(badge), dark(badge));
        assert_eq!((l.0, l.1), (d.0, d.1), "{badge} moved between appearances");
    }
    assert_ne!(
        light("text:Remembered").2,
        light("text:Forgot").2,
        "the two grades share a tone in light"
    );
    assert_ne!(
        dark("text:Remembered").2,
        dark("text:Forgot").2,
        "the two grades share a tone in dark"
    );
}

check!(
    appearance_study,
    "study",
    StudyScreen,
    "text:Question",
    Token::Foreground
);
check!(
    appearance_study_hints,
    "study hints",
    StudyScreen,
    "id:review-hints >> text:Show answer",
    Token::MutedForeground
);

#[component]
fn CanvasRef() -> impl IntoElement {
    typr::ui::tokens::install();
    view()
        .test_id("ref")
        .bg(typr::ui::tokens::review_backdrop)
        .child(text("ref"))
}

#[component]
fn CardRef() -> impl IntoElement {
    typr::ui::tokens::install();
    view()
        .test_id("ref")
        .bg(typr::ui::tokens::card)
        .child(text("ref"))
}

/// The fill of the first view matching `selector` in `scheme`.
fn fill<C: Component>(scheme: ColorScheme, selector: &str) -> Option<u32>
where
    C::Props: Default,
{
    let mut config = EngineConfig::new(Root::of::<C>());
    config.environment.color_scheme = scheme;
    let mut app = Headless::start(config).expect("the screen starts");
    app.first_render().expect("the screen settles");
    app.wait_for(selector).expect("the screen draws the view");
    app.screen()
        .view_style(selector)
        .expect("the style resolves")
        .and_then(|s| s.background_color)
}

#[test]
fn appearance_study_canvas_and_card() {
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        let canvas = fill::<StudyScreen>(scheme, "id:review-canvas");
        let card = fill::<StudyScreen>(scheme, "id:review-card");
        assert!(canvas.is_some(), "the review canvas has no fill");
        assert_eq!(canvas, fill::<CanvasRef>(scheme, "id:ref"), "canvas colour");
        assert!(card.is_some(), "the review card has no fill");
        assert_eq!(card, fill::<CardRef>(scheme, "id:ref"), "card colour");
    }
}

#[test]
fn appearance_study_prompt_and_answer_tokens() -> Result<(), String> {
    let mut light_prompt = None;
    let mut dark_prompt = None;
    let mut light_answer = None;
    let mut dark_answer = None;

    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        let mut config = EngineConfig::new(Root::of::<StudyScreen>());
        config.environment.color_scheme = scheme;
        let mut app = Headless::start(config).expect("study starts");
        app.wait_for("role:button[Show answer]")?;
        app.wait_for("id:prompt-band >> text:Question")?;

        let divider_before = app
            .screen()
            .view_style("id:review-divider")?
            .ok_or("missing review-divider style before reveal")?;
        assert_eq!(
            divider_before.opacity, 0.0,
            "review-divider must be transparent before reveal in {scheme:?}"
        );

        app.press("role:button[Show answer]")?;
        app.wait_for("role:button[Remembered]")?;
        app.wait_for("id:answer-band >> text:Answer")?;

        let prompt_style = app.screen().span_style("id:prompt-band >> text:Question")?;
        let answer_style = app.screen().span_style("id:answer-band >> text:Answer")?;
        let counter_style = app.screen().span_style("text:/^0 \\/ 1$/")?;
        let divider_after = app
            .screen()
            .view_style("id:review-divider")?
            .ok_or("missing review-divider style after reveal")?;

        let fg = expected(scheme, Token::Foreground);
        let muted = expected(scheme, Token::MutedForeground);

        assert_eq!(
            prompt_style.color.0, fg,
            "prompt-band text must use foreground in {scheme:?}"
        );
        assert_eq!(
            answer_style.color.0, fg,
            "answer-band text must use foreground in {scheme:?}"
        );
        assert_eq!(
            counter_style.color.0, muted,
            "review-counter must use muted_foreground in {scheme:?}"
        );
        assert_eq!(
            divider_after.opacity, 1.0,
            "review-divider must be visible after reveal in {scheme:?}"
        );

        let prompt_sig = (
            prompt_style.font_size.0.to_bits(),
            prompt_style.font_weight,
            prompt_style.color.0,
        );
        let answer_sig = (
            answer_style.font_size.0.to_bits(),
            answer_style.font_weight,
            answer_style.color.0,
        );
        match scheme {
            ColorScheme::Light => {
                light_prompt = Some(prompt_sig);
                light_answer = Some(answer_sig);
            }
            ColorScheme::Dark => {
                dark_prompt = Some(prompt_sig);
                dark_answer = Some(answer_sig);
            }
        }
    }

    let (lp, dp) = (light_prompt.unwrap(), dark_prompt.unwrap());
    let (la, da) = (light_answer.unwrap(), dark_answer.unwrap());
    assert_eq!((lp.0, lp.1), (dp.0, dp.1), "prompt typography shifted");
    assert_eq!((la.0, la.1), (da.0, da.1), "answer typography shifted");
    assert_ne!(lp.2, dp.2, "prompt shared one colour across appearances");
    assert_ne!(la.2, da.2, "answer shared one colour across appearances");
    Ok(())
}

check!(
    appearance_history,
    "history",
    HistoryScreen,
    "text:/^review$/",
    Token::Foreground
);
#[component]
fn SidebarBgRef() -> impl IntoElement {
    typr::ui::tokens::install();
    view()
        .test_id("ref")
        .bg(typr::ui::tokens::sidebar_bg)
        .child(text("ref"))
}

#[component]
fn SettingsDetailBgRef() -> impl IntoElement {
    typr::ui::tokens::install();
    view()
        .test_id("ref")
        .bg(typr::ui::tokens::settings_detail)
        .child(text("ref"))
}

check!(
    appearance_settings,
    "settings",
    SettingsScreen,
    "text:Theme",
    Token::Foreground
);

#[test]
fn appearance_settings_rail() {
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        let rail = fill::<SettingsScreen>(scheme, "id:settings-rail");
        assert!(
            rail.is_some(),
            "the settings rail has no fill in {scheme:?}"
        );
        assert_eq!(
            rail,
            fill::<SidebarBgRef>(scheme, "id:ref"),
            "settings rail fill in {scheme:?}"
        );
    }
    assert_ne!(
        fill::<SettingsScreen>(ColorScheme::Light, "id:settings-rail"),
        fill::<SettingsScreen>(ColorScheme::Dark, "id:settings-rail"),
        "settings rail resolved one colour in both appearances"
    );
}

#[test]
fn appearance_settings_content() {
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        let modal = fill::<SettingsScreen>(scheme, "id:settings-modal");
        assert!(
            modal.is_some(),
            "the settings modal has no fill in {scheme:?}"
        );
        assert_eq!(
            modal,
            fill::<SettingsDetailBgRef>(scheme, "id:ref"),
            "settings modal fill in {scheme:?}"
        );
    }
    assert_ne!(
        fill::<SettingsScreen>(ColorScheme::Light, "id:settings-modal"),
        fill::<SettingsScreen>(ColorScheme::Dark, "id:settings-modal"),
        "settings modal resolved one colour in both appearances"
    );
}
check!(
    appearance_keymap,
    "keymap",
    KeymapScreen,
    "text:Review cards that are due",
    Token::InvertedForeground
);
check!(
    appearance_jump_to,
    "jump to",
    JumpToScreen,
    "text:Mitosis",
    Token::Foreground
);
check!(
    appearance_diagnostics,
    "diagnostics",
    DiagnosticsScreen,
    "text:Slow commands",
    Token::Tag
);
check!(
    appearance_embed,
    "embed",
    EmbedScreen,
    "text:Body of the note",
    Token::Foreground
);
check!(
    appearance_dashboard,
    "dashboard",
    DashboardScreen,
    "text:Reviewed today",
    Token::MutedForeground
);
check!(
    appearance_dashboard_activity,
    "dashboard activity",
    DashboardScreen,
    "text:Activity",
    Token::Foreground
);

#[test]
fn appearance_dashboard_heatmap_levels() {
    use std::collections::HashSet;

    let level_cells = [
        "id:heatmap-2026-01-01",
        "id:heatmap-2026-01-02",
        "id:heatmap-2026-01-03",
        "id:heatmap-2026-01-04",
        "id:heatmap-2026-01-05",
    ];
    let mut light_fills = Vec::with_capacity(5);
    let mut dark_fills = Vec::with_capacity(5);

    for selector in level_cells {
        let light = fill::<DashboardScreen>(ColorScheme::Light, selector)
            .unwrap_or_else(|| panic!("{selector} has no fill in light"));
        let dark = fill::<DashboardScreen>(ColorScheme::Dark, selector)
            .unwrap_or_else(|| panic!("{selector} has no fill in dark"));
        assert_ne!(
            light, dark,
            "{selector} resolved to the same colour in light and dark"
        );
        light_fills.push(light);
        dark_fills.push(dark);
    }

    assert_eq!(
        light_fills.iter().copied().collect::<HashSet<_>>().len(),
        5,
        "heatmap levels 0..=4 should be distinct in light: {light_fills:?}"
    );
    assert_eq!(
        dark_fills.iter().copied().collect::<HashSet<_>>().len(),
        5,
        "heatmap levels 0..=4 should be distinct in dark: {dark_fills:?}"
    );
}

#[component]
fn TrashScreen() -> impl IntoElement {
    typr::ui::tokens::install();
    let mut card = typr_core::model::CardSummary::default();
    card.id = 1;
    card.deck = 1;
    card.preview = "Front".into();
    card.trashed_at = Some(1);
    let mut snapshot = typr_core::model::Snapshot::default();
    snapshot.decks = vec![typr_core::model::Deck::new(1, "Spanish")];
    snapshot.cards = vec![card];
    typr::pages::trash::trash(signal(snapshot), |_| {}, || {})
}

check!(
    appearance_trash,
    "trash",
    TrashScreen,
    "text:Front",
    Token::Foreground
);
check!(
    appearance_trash_header,
    "trash header",
    TrashScreen,
    "text:Trash",
    Token::Foreground
);
check!(
    appearance_trash_row_badge,
    "trash row badge",
    TrashScreen,
    "id:record-row >> text:Spanish",
    Token::Tag
);
check!(
    appearance_trash_row_timestamp,
    "trash row timestamp",
    TrashScreen,
    "id:record-row >> text:/^Deleted/",
    Token::MutedForeground
);

#[component]
fn ChildDecksScreen() -> impl IntoElement {
    typr::ui::tokens::install();
    typr::components::child_decks::child_decks_strip(
        computed(|| {
            vec![typr::pages::library::ChildDeck {
                id: 2,
                name: "Verbs".to_owned(),
                cards: 3,
                due: 1,
            }]
        }),
        |_| {},
    )
}

check!(
    appearance_child_decks,
    "child_decks",
    ChildDecksScreen,
    "text:Verbs",
    Token::Foreground
);

#[component]
fn DeckHeaderScreen() -> impl IntoElement {
    typr::ui::tokens::install();
    let mut snapshot = typr_core::model::Snapshot::default();
    snapshot.decks = vec![typr_core::model::Deck::new(1, "Spanish")];
    typr::components::deck_header::deck_header(
        signal(snapshot),
        computed(|| Some(SharedString::from("deck:1"))),
        signal(typr::pages::library::Filter::for_scope(
            &typr_core::model::Snapshot::default(),
            None,
        )),
        computed(|| typr_core::model::ViewMode::Grid),
        computed(|| false),
        component_ref::<typr::ui::input::Input>(),
        signal(false),
        |_| {},
        |_| {},
    )
}

check!(
    appearance_deck_header,
    "deck_header",
    DeckHeaderScreen,
    "text:Spanish >> nth=1",
    Token::Foreground
);

#[component]
fn FilterPopoverScreen() -> impl IntoElement {
    typr::ui::tokens::install();
    let snapshot = signal(typr_core::model::Snapshot::default());
    typr::components::filter_popover::filter_popover(
        snapshot,
        computed(|| None),
        signal(typr::pages::library::Filter::for_scope(
            &typr_core::model::Snapshot::default(),
            None,
        )),
        |_| {},
    )
}

/// The trigger is an icon, so the words checked are a row of the open menu.
#[test]
fn appearance_filter_popover() {
    let colour = |scheme| {
        let mut config = EngineConfig::new(Root::of::<FilterPopoverScreen>());
        config.environment.color_scheme = scheme;
        let mut app = Headless::start(config).expect("the screen starts");
        app.first_render().expect("the screen settles");
        app.press("role:button[Filter & Sort]")
            .expect("the menu opens");
        app.wait_for("text:Pinned only")
            .expect("the menu draws its rows");
        app.screen()
            .span_style("text:Pinned only")
            .expect("the style resolves")
            .color
            .0
    };
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        assert_eq!(
            colour(scheme),
            expected(scheme, Token::Foreground),
            "filter_popover in {scheme:?}"
        );
    }
}

#[component]
fn SelectionBarScreen() -> impl IntoElement {
    typr::ui::tokens::install();
    view()
        .flex_1()
        .relative()
        .child(typr::components::selection_bar::selection_bar(
            computed(|| 2),
            computed(|| false),
            computed(Vec::new),
            |_| {},
        ))
}

check!(
    appearance_selection_bar,
    "selection_bar",
    SelectionBarScreen,
    "text:2 selected",
    Token::InvertedForeground
);

/// The screens checked here are exactly the ones the crate declares: adding a screen without a
/// light/dark check fails here, by name.
#[test]
fn every_screen_has_a_light_and_dark_check() {
    let checked = [
        "column",
        "dashboard",
        "diagnostics",
        "editor",
        "grid",
        "history",
        "keymap",
        "library",
        "list",
        "notebook",
        "settings",
        "study",
        "table",
        "trash",
    ];
    assert_eq!(
        checked,
        typr::pages::NAMES,
        "a page was added without a light/dark check"
    );
    assert_eq!(
        [
            "child_decks",
            "deck_header",
            "embed",
            "filter_popover",
            "selection_bar",
            "sidebar"
        ],
        typr::components::NAMES,
        "a component was added without a light/dark check"
    );
}

#[test]
fn the_first_frame_is_the_stored_theme() -> Result<(), String> {
    use typr_core::model::{SettingKey, SettingValue, Theme};
    use typr_core::store::{Command, Db};
    let root = std::env::temp_dir().join(format!("typr-first-frame-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    Db::open(&root.join("typr.sqlite3"))
        .unwrap()
        .apply(
            &Command::SetSetting {
                key: SettingKey::Theme,
                value: SettingValue::Theme(Theme::Light),
            },
            0,
        )
        .unwrap();
    unsafe { std::env::set_var("TYPR_DATA_DIR", &root) };
    // The desktop is dark; the library says light, and the library wins.
    let mut config = EngineConfig::new(Root::of::<typr::shell::App>());
    config.environment.color_scheme = ColorScheme::Dark;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    let drawn = app
        .screen()
        .span_style("text:Home >> nth=0")
        .map_err(|e| format!("the first frame has no text to read: {e}"))?
        .color
        .0;
    assert_eq!(
        drawn,
        expected(ColorScheme::Light, Token::Foreground),
        "the first frame is not light"
    );
    assert_ne!(drawn, expected(ColorScheme::Dark, Token::Foreground));
    Ok(())
}

#[test]
fn appearance_full_height_sidebar_and_study_backdrop() -> Result<(), String> {
    use nsh_core::geometry::Edges;
    use nsh_core::platform::{Idiom, Os};

    struct NoopWindows;
    impl nsh_core::desktop::WindowBackend for NoopWindows {
        fn command(&self, _: nsh_core::NodeId, _: &nsh_core::desktop::DesktopCommand) {}
    }

    let windows: std::sync::Arc<dyn nsh_core::desktop::WindowBackend> =
        std::sync::Arc::new(NoopWindows);

    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        let mut sidebar_cfg = EngineConfig::new(Root::of::<SidebarScreen>());
        sidebar_cfg.environment.os = Os::MacOs;
        sidebar_cfg.environment.idiom = Idiom::Desktop;
        sidebar_cfg.environment.color_scheme = scheme;
        sidebar_cfg.environment.title_bar = Edges {
            top: px(32.0),
            left: px(78.0),
            ..Default::default()
        };
        sidebar_cfg.windows = Some(std::sync::Arc::clone(&windows));
        sidebar_cfg.viewport = size(px(1200.0), px(900.0));
        let mut sidebar_app = Headless::start(sidebar_cfg).expect("sidebar starts");
        sidebar_app.wait_for("id:sidebar-column")?;
        let col = sidebar_app
            .screen()
            .layout("id:sidebar-column")?
            .ok_or("missing sidebar-column")?;
        assert_eq!(
            col.bounds.origin.y.0, 0.0,
            "sidebar must start at y = 0 in {scheme:?}"
        );
        assert_eq!(
            col.bounds.size.height.0, 900.0,
            "sidebar must reach bottom in {scheme:?}"
        );
        let jump = sidebar_app
            .screen()
            .layout("text:Jump to…")?
            .ok_or("missing Jump to…")?;
        assert!(
            jump.bounds.origin.y.0 >= 32.0,
            "Jump to… must sit below title_bar().top in {scheme:?}: {:?}",
            jump.bounds
        );
        let sidebar_fill = sidebar_app
            .screen()
            .view_style("id:sidebar-column")?
            .and_then(|s| s.background_color);
        assert_eq!(
            sidebar_fill,
            fill::<SidebarBgRef>(scheme, "id:ref"),
            "sidebar_bg fill in {scheme:?}"
        );

        let mut study_cfg = EngineConfig::new(Root::of::<StudyScreen>());
        study_cfg.environment.os = Os::MacOs;
        study_cfg.environment.idiom = Idiom::Desktop;
        study_cfg.environment.color_scheme = scheme;
        study_cfg.environment.title_bar = Edges {
            top: px(32.0),
            left: px(78.0),
            ..Default::default()
        };
        study_cfg.windows = Some(std::sync::Arc::clone(&windows));
        study_cfg.viewport = size(px(1200.0), px(900.0));
        let mut study_app = Headless::start(study_cfg).expect("study starts");
        study_app.wait_for("id:study-screen")?;
        let root = study_app
            .screen()
            .layout("id:study-screen")?
            .ok_or("missing study-screen")?;
        assert_eq!(
            root.bounds.origin.y.0, 0.0,
            "study-screen must start at y = 0 in {scheme:?}"
        );
        assert_eq!(
            root.bounds.size.height.0, 900.0,
            "study-screen must reach bottom in {scheme:?}"
        );
        let progress = study_app
            .screen()
            .layout("id:review-progress")?
            .ok_or("missing review-progress")?;
        assert!(
            progress.bounds.origin.y.0 >= 32.0,
            "Study header must sit below title_bar().top in {scheme:?}: {:?}",
            progress.bounds
        );
        let study_fill = study_app
            .screen()
            .view_style("id:study-screen")?
            .and_then(|s| s.background_color);
        assert_eq!(
            study_fill,
            fill::<CanvasRef>(scheme, "id:ref"),
            "study-screen review_backdrop fill in {scheme:?}"
        );
    }
    Ok(())
}
