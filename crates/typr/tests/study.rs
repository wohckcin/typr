//! The study screen: the asked face shows, the answer is revealed before a grade, a grade is sent
//! out with its card, and a finished session says how many it reviewed.

use std::cell::RefCell;
use std::rc::Rc;

use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;
use typr::pages::study::{Review, can_reveal, entry_for};
use typr_core::model::MaskRect;
use typr_core::session::{Entry, Queue, Session};

mod common;
use common::{study, study_with};

#[component]
fn Probe() -> impl IntoElement {
    typr::ui::tokens::install();
    let entries = vec![Entry::sides(1, ["Question", "Answer"], 0)];
    let review = Review {
        due_now: Rc::new(|| 3),
        ..Review::default()
    };
    study_with(
        std::rc::Rc::new(std::cell::RefCell::new(Session::new(Queue::Due, entries))),
        review,
        |_, _, _| Ok(()),
        || {},
        || {},
    )
}

// The probe is a component with no arguments, and the headless app may build it on its own thread.
static ATTACHMENTS: std::sync::Mutex<std::path::PathBuf> =
    std::sync::Mutex::new(std::path::PathBuf::new());
static GROUP: std::sync::Mutex<&str> = std::sync::Mutex::new("mask:1");
// Tests that set the statics above run one at a time.
static DIAGRAM: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// A diagram card with two covers in the asked group and one in another group.
#[component]
fn Diagram() -> impl IntoElement {
    use typr_core::model::{CardKind, CardSummary, MaskRow};
    typr::ui::tokens::install();
    let mut card = CardSummary::default();
    card.id = 1;
    card.kind = CardKind::Diagram;
    card.image = Some("plate.png".to_owned());
    card.caption = Some("The heart".to_owned());
    card.masks = vec![
        MaskRow::new(1, MaskRect::new(0.1, 0.1, 0.2, 0.2)),
        MaskRow::new(1, MaskRect::new(0.5, 0.5, 0.2, 0.2)),
        MaskRow::new(2, MaskRect::new(0.7, 0.1, 0.2, 0.2)),
    ];
    let entry = entry_for(&card, *GROUP.lock().unwrap(), 0).expect("a diagram group");
    let review = Review {
        attachments: ATTACHMENTS.lock().unwrap().clone(),
        ..Review::default()
    };
    study_with(
        Rc::new(RefCell::new(Session::new(Queue::Due, vec![entry]))),
        review,
        |_, _, _| Ok(()),
        || {},
        || {},
    )
}

/// The probe reads the statics when it mounts, which may be after `start` returns, so the guard
/// is handed back and each diagram test holds it for its whole run.
fn start_diagram(
    attachments: std::path::PathBuf,
    group: &'static str,
) -> (nsh_testing::Headless, std::sync::MutexGuard<'static, ()>) {
    let one_at_a_time = DIAGRAM.lock().unwrap_or_else(|e| e.into_inner());
    *ATTACHMENTS.lock().unwrap() = attachments;
    *GROUP.lock().unwrap() = group;
    let app = Headless::start(EngineConfig::new(Root::of::<Diagram>())).unwrap();
    (app, one_at_a_time)
}

#[test]
fn a_diagram_masks_its_group_until_revealed() -> Result<(), String> {
    let (mut app, _one) = start_diagram(
        std::env::temp_dir().join("typr-no-such-attachments"),
        "mask:1",
    );
    app.wait_for("role:button[Show answer]")?;
    assert_eq!(app.screen().count("id:review-mask")?, 2);
    app.press("role:button[Show answer]")?;
    app.wait_for("role:button[Remembered]")?;
    assert_eq!(app.screen().count("id:review-mask")?, 0);
    assert_eq!(app.screen().count("id:review-mask-shown")?, 2);
    Ok(())
}

#[test]
fn a_cover_sits_where_its_rectangle_says() -> Result<(), String> {
    // Group 2 holds the one cover, so it can be found by its id alone.
    let (mut app, _one) = start_diagram(
        std::env::temp_dir().join("typr-no-such-attachments"),
        "mask:2",
    );
    app.wait_for("id:review-mask")?;
    let frame = bounds_of(&app, "id:review-diagram")?;
    let cover = bounds_of(&app, "id:review-mask")?;
    let (w, h) = (frame.size.width.0, frame.size.height.0);
    let close = |a: f32, b: f32| (a - b).abs() <= 1.0;
    assert!(
        close(cover.origin.x.0, frame.origin.x.0 + 0.7 * w),
        "{cover:?} in {frame:?}"
    );
    assert!(
        close(cover.origin.y.0, frame.origin.y.0 + 0.1 * h),
        "{cover:?} in {frame:?}"
    );
    assert!(close(cover.size.width.0, 0.2 * w) && close(cover.size.height.0, 0.2 * h));
    Ok(())
}

#[test]
fn a_diagram_without_its_picture_still_reviews() -> Result<(), String> {
    let (mut app, _one) = start_diagram(
        std::env::temp_dir().join("typr-no-such-attachments"),
        "mask:1",
    );
    app.wait_for("The heart")?;
    app.wait_for("id:review-diagram")?;
    let frame = bounds_of(&app, "id:review-diagram")?;
    assert!(frame.size.width.0 > 0.0 && frame.size.height.0 > 0.0);
    app.press("role:button[Show answer]")?;
    app.wait_for("role:button[Remembered]")?;
    app.press("role:button[Remembered]")?;
    app.wait_for("text:You're done!")?;
    Ok(())
}

#[test]
fn a_picture_in_a_folder_with_spaces_is_drawn() -> Result<(), String> {
    // A 1x1 PNG, in a folder whose name a bare markdown destination would break on.
    const PNG: &[u8] = &[
        0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f,
        0x15, 0xc4, 0x89, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0xf8,
        0xcf, 0xc0, 0xf0, 0x1f, 0x00, 0x05, 0x00, 0x01, 0xff, 0x89, 0x99, 0x3d, 0x1d, 0x00, 0x00,
        0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
    ];
    let dir = std::env::temp_dir().join("typr diagram (1) space");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("plate.png"), PNG).map_err(|e| e.to_string())?;
    let (mut app, _one) = start_diagram(dir, "mask:1");
    app.wait_for("The heart")?;
    let shown = app.screen().texts().join(" ");
    assert!(
        !shown.contains("![") && !shown.contains("plate.png"),
        "{shown}"
    );
    Ok(())
}

#[test]
fn a_prompt_becomes_the_entry_it_names() {
    use typr_core::model::{CardKind, CardSummary, MaskRect, MaskRow};
    let mut sides = CardSummary::default();
    sides.id = 1;
    sides.markdown = "gato\n---\ncat".to_owned();
    sides.sides = 2;
    assert!(
        entry_for(&sides, "fwd", 0).is_some(),
        "a two-sided card asks forwards"
    );
    assert!(entry_for(&sides, "rev", 0).is_some(), "and backwards");
    assert!(
        entry_for(&sides, "cloze:1", 0).is_none(),
        "a prompt it does not hold"
    );

    let mut hidden = CardSummary::default();
    hidden.id = 2;
    hidden.markdown = "The {{1::air}} holds {{2::oxygen}}.".to_owned();
    hidden.sides = 1;
    let entry = entry_for(&hidden, "cloze:2", 0).expect("a hidden group");
    assert_eq!(entry.prompt, "cloze:2");

    let mut diagram = CardSummary::default();
    diagram.id = 3;
    diagram.kind = CardKind::Diagram;
    diagram.image = Some("plate.png".to_owned());
    diagram.caption = Some("The heart".to_owned());
    diagram.masks = vec![
        MaskRow::new(1, MaskRect::new(0.1, 0.1, 0.2, 0.2)),
        MaskRow::new(2, MaskRect::new(0.4, 0.4, 0.2, 0.2)),
    ];
    assert!(
        entry_for(&diagram, "mask:1", 0).is_some(),
        "a diagram group"
    );
    assert!(
        entry_for(&diagram, "mask:3", 0).is_none(),
        "a group it no longer holds"
    );
}

#[test]
fn a_fresh_session_offers_a_reveal_and_no_grade() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap();
    app.wait_for("Question")?;
    app.wait_for("role:button[Show answer]")?;
    assert!(!app.screen().shows("Remembered"));
    Ok(())
}

#[test]
fn a_grade_is_offered_only_after_the_reveal_and_completes_the_session() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap();
    app.wait_for("role:button[Show answer]")?;
    app.press("role:button[Show answer]")?;
    app.wait_for("role:button[Remembered]")?;
    app.press("role:button[Remembered]")?;
    app.wait_for("text:You're done!")?;
    Ok(())
}

#[test]
fn a_grade_is_sent_out_with_its_card() {
    let grades: Rc<RefCell<Vec<i64>>> = Rc::new(RefCell::new(Vec::new()));
    let mut session = Session::new(Queue::Due, vec![Entry::sides(7, ["Q", "A"], 0)]);
    assert!(can_reveal(&session));
    session.reveal();
    let sent = session.grade(typr_core::model::Grade::Remembered);
    assert_eq!(sent.map(|(id, _, _)| id), Some(7));
    grades.borrow_mut().push(7);
    assert_eq!(grades.borrow().len(), 1);
}

#[component]
fn Refusing() -> impl IntoElement {
    typr::ui::tokens::install();
    study(
        std::rc::Rc::new(std::cell::RefCell::new(Session::new(
            Queue::Due,
            vec![Entry::sides(1, ["Question", "Answer"], 0)],
        ))),
        |_, _, _| Err(typr::pages::study::GradeRefused),
        || {},
        || {},
    )
}

#[test]
fn a_refused_grade_leaves_the_card_answerable() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Refusing>())).unwrap();
    app.wait_for("role:button[Show answer]")?;
    app.press("role:button[Show answer]")?;
    app.wait_for("role:button[Remembered]")?;
    app.press("role:button[Remembered]")?;
    app.wait_for("role:button[Remembered]")?;
    assert!(!app.screen().shows("You're done!"));
    app.wait_for("text:/was not saved/")?;
    Ok(())
}

#[test]
fn the_keyboard_reveals_and_grades_as_the_keymap_says() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap();
    app.wait_for("role:button[Show answer]")?;
    app.press_key("space")?;
    app.wait_for("role:button[Remembered]")?;
    app.press_key("j")?;
    app.wait_for("text:You're done!")?;
    Ok(())
}

#[component]
fn Leaving() -> impl IntoElement {
    typr::ui::tokens::install();
    let left = signal(false);
    view()
        .child(study(
            std::rc::Rc::new(std::cell::RefCell::new(Session::new(
                Queue::Due,
                vec![Entry::sides(1, ["Question", "Answer"], 0)],
            ))),
            |_, _, _| Ok(()),
            move || left.set(true),
            || {},
        ))
        .child(text(move || format!("left={}", left.get())))
}

#[test]
fn escape_leaves_through_the_keymap_binding() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Leaving>())).unwrap();
    app.wait_for("text:/left=false/")?;
    app.press_key("escape")?;
    app.wait_for("text:/left=true/")?;
    Ok(())
}

#[component]
fn Reverse() -> impl IntoElement {
    typr::ui::tokens::install();
    study(
        std::rc::Rc::new(std::cell::RefCell::new(Session::new(
            Queue::Due,
            vec![Entry::reverse(1, ["Question", "Answer"], 0)],
        ))),
        |_, _, _| Ok(()),
        || {},
        || {},
    )
}

#[test]
fn a_reverse_review_shows_the_last_side_first() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Reverse>())).unwrap();
    app.wait_for("Answer")?;
    assert!(!app.screen().shows("Question"));
    Ok(())
}

#[component]
fn Cramming() -> impl IntoElement {
    typr::ui::tokens::install();
    study(
        std::rc::Rc::new(std::cell::RefCell::new(Session::cram(vec![Entry::sides(
            1,
            ["Front", "Back"],
            0,
        )]))),
        |_, _, _| Ok(()),
        || {},
        || {},
    )
}

#[test]
fn a_cram_session_asks_its_cards() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Cramming>())).unwrap();
    app.wait_for("Front")?;
    Ok(())
}

#[component]
fn SettingsKey() -> impl IntoElement {
    typr::ui::tokens::install();
    let opened = signal(false);
    let card = signal(String::from("none"));
    view()
        .h_full()
        .child(study(
            std::rc::Rc::new(std::cell::RefCell::new(Session::new(
                Queue::Due,
                vec![Entry::sides(7, ["Question", "Answer"], 0)],
            ))),
            |_, _, _| Ok(()),
            || {},
            move || {
                card.set("card 7".to_owned());
                opened.set(true);
            },
        ))
        .child(text(move || {
            format!("settings={} on {}", opened.get(), card.get())
        }))
}

#[test]
fn the_settings_key_opens_settings_from_a_session_card() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<SettingsKey>())).unwrap();
    app.wait_for("Question")?;
    app.press_key(",")?;
    app.wait_for("settings=true on card 7")?;
    Ok(())
}

#[test]
fn the_summary_reports_both_grades_and_the_way_back() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap();
    app.wait_for("role:button[Show answer]")?;
    app.press("role:button[Show answer]")?;
    app.press("role:button[Remembered]")?;
    app.wait_for("text:You're done!")?;
    app.wait_for("text:/Remembered 1 · Forgot 0 · 3 due now/")?;
    app.wait_for("role:button[Back to library]")?;
    app.wait_for("role:button[Cram]")?;
    // Nothing is left to edit or reset on the summary, so the menu leaves those two out.
    app.press("id:review-menu")?;
    app.wait_for("Shuffle queue")?;
    assert!(!app.screen().shows("Edit card"));
    assert!(!app.screen().shows("Reset history"));
    Ok(())
}

#[test]
fn a_cram_summary_says_nothing_was_scheduled() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Cramming>())).unwrap();
    app.wait_for("role:button[Show answer]")?;
    app.press("role:button[Show answer]")?;
    app.press("role:button[Remembered]")?;
    app.wait_for("text:1 answer · nothing was scheduled")?;
    app.wait_for("role:button[Save as view…]")?;
    Ok(())
}

#[component]
fn Three() -> impl IntoElement {
    typr::ui::tokens::install();
    let entries = vec![Entry::sides(1, ["One", "Two", "Three"], 0)];
    study(
        std::rc::Rc::new(std::cell::RefCell::new(Session::new(Queue::Due, entries))),
        |_, _, _| Ok(()),
        || {},
        || {},
    )
}

fn card_bounds(app: &nsh_testing::Headless) -> Result<nsh_core::prelude::Bounds<Points>, String> {
    Ok(app
        .screen()
        .layout("id:review-card")?
        .ok_or("review-card missing layout")?
        .bounds)
}

#[test]
fn the_card_stays_put_on_reveal() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap();
    app.set_viewport(Size {
        width: px(960.0),
        height: px(640.0),
    })?;
    app.wait_for("role:button[Show answer]")?;
    let before = card_bounds(&app)?;
    app.press_key("space")?;
    app.wait_for("role:button[Remembered]")?;
    let after = card_bounds(&app)?;
    assert_eq!(before.origin.y, after.origin.y);
    assert_eq!(before.size.width, after.size.width);
    assert!(after.size.height.0 >= 320.0, "{:?}", after.size);
    assert!(after.size.width.0 <= 708.0, "{:?}", after.size);
    Ok(())
}

#[test]
fn a_third_side_grows_the_card_downward() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Three>())).unwrap();
    app.set_viewport(Size {
        width: px(960.0),
        height: px(640.0),
    })?;
    app.wait_for("One")?;
    let top = card_bounds(&app)?.origin.y;
    app.press_key("space")?;
    app.wait_for("Two")?;
    assert_eq!(card_bounds(&app)?.origin.y, top);
    app.press_key("space")?;
    app.wait_for("Three")?;
    assert_eq!(card_bounds(&app)?.origin.y, top);
    Ok(())
}

#[test]
fn the_card_is_centred() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap();
    app.set_viewport(Size {
        width: px(960.0),
        height: px(640.0),
    })?;
    app.wait_for("Question")?;
    let card = card_bounds(&app)?;
    let canvas = app
        .screen()
        .layout("id:review-canvas")?
        .ok_or("review-canvas missing layout")?
        .bounds;
    let centre = |b: &nsh_core::prelude::Bounds<Points>| b.origin.x.0 + b.size.width.0 / 2.0;
    assert!(
        (centre(&card) - centre(&canvas)).abs() <= 1.0,
        "{card:?} vs {canvas:?}"
    );
    Ok(())
}
#[component]
fn Pair() -> impl IntoElement {
    typr::ui::tokens::install();
    let entries = vec![
        Entry::sides(1, ["Q1", "A1"], 0),
        Entry::sides(2, ["Q2", "A2"], 0),
    ];
    study(
        std::rc::Rc::new(std::cell::RefCell::new(Session::new(Queue::Due, entries))),
        |_, _, _| Ok(()),
        || {},
        || {},
    )
}

#[test]
fn the_header_counts_what_is_reviewed() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Pair>())).unwrap();
    app.wait_for("text:0 / 2")?;
    app.press_key("space")?;
    app.wait_for("role:button[Remembered]")?;
    app.press("role:button[Remembered]")?;
    app.wait_for("text:1 / 2")?;
    Ok(())
}

#[test]
fn the_menu_offers_the_session_commands() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Pair>())).unwrap();
    app.wait_for("id:review-progress")?;
    app.press("id:review-menu")?;
    for label in [
        "Edit card",
        "Reset history",
        "Shuffle queue",
        "Settings",
        "Leave session",
    ] {
        app.wait_for(label)?;
    }
    Ok(())
}

#[component]
fn Trio() -> impl IntoElement {
    typr::ui::tokens::install();
    let entries = (1..=3)
        .map(|n| Entry::sides(n, ["Q", "A"], 0))
        .collect::<Vec<_>>();
    study(
        std::rc::Rc::new(std::cell::RefCell::new(Session::new(Queue::Due, entries))),
        |_, _, _| Ok(()),
        || {},
        || {},
    )
}

#[test]
fn shuffle_queue_in_the_menu_keeps_the_session() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Trio>())).unwrap();
    app.wait_for("text:0 / 3")?;
    app.press("id:review-menu")?;
    app.press("text:Shuffle queue")?;
    app.wait_for("text:0 / 3")?;
    app.wait_for("role:button[Show answer]")?;
    assert!(!app.screen().shows("Shuffle queue"), "the menu closes");
    Ok(())
}

#[component]
fn Filled() -> impl IntoElement {
    typr::ui::tokens::install();
    view().h_full().child(study(
        std::rc::Rc::new(std::cell::RefCell::new(Session::new(
            Queue::Due,
            vec![Entry::sides(1, ["Q", "A"], 0)],
        ))),
        |_, _, _| Ok(()),
        || {},
        || {},
    ))
}

#[test]
fn the_backdrop_fills_the_window() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Filled>())).unwrap();
    app.set_viewport(Size {
        width: px(960.0),
        height: px(640.0),
    })?;
    app.wait_for("Q")?;
    let canvas = app
        .screen()
        .layout("id:review-canvas")?
        .ok_or("review-canvas missing layout")?
        .bounds;
    let footer = app
        .screen()
        .layout("id:review-footer")?
        .ok_or("review-footer missing layout")?
        .bounds;
    let canvas_bottom = canvas.origin.y.0 + canvas.size.height.0;
    let footer_bottom = footer.origin.y.0 + footer.size.height.0;
    assert!(
        (canvas_bottom - footer.origin.y.0).abs() <= 1.0,
        "canvas should fill down to footer: {canvas:?} vs {footer:?}"
    );
    assert!(
        (footer_bottom - 640.0).abs() <= 1.0,
        "footer should reach the bottom of the window: {footer:?}"
    );
    Ok(())
}

fn bounds_of(
    app: &nsh_testing::Headless,
    id: &str,
) -> Result<nsh_core::prelude::Bounds<Points>, String> {
    Ok(app
        .screen()
        .layout(id)?
        .ok_or(format!("{id} missing layout"))?
        .bounds)
}

#[test]
fn the_hints_sit_under_the_card() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap();
    app.set_viewport(Size {
        width: px(960.0),
        height: px(640.0),
    })?;
    app.wait_for("role:button[Show answer]")?;
    let card = bounds_of(&app, "id:review-card")?;
    let hints = bounds_of(&app, "id:review-hints")?;
    assert!(
        hints.origin.y.0 >= card.origin.y.0 + card.size.height.0,
        "{hints:?} vs {card:?}"
    );
    let bottom_gap = 640.0 - (hints.origin.y.0 + hints.size.height.0);
    assert!(
        (0.0..=24.0).contains(&bottom_gap),
        "hints should sit pinned at the bottom of the display (gap={bottom_gap}pt): {hints:?}"
    );
    let in_hints = |app: &Headless, label: &str| {
        app.screen()
            .matches(&format!("id:review-hints >> text:/^{label}$/"))
    };
    for label in ["Space", "Show answer"] {
        assert!(in_hints(&app, label)?, "{label}");
    }
    for label in ["Esc", "Forgot", "Remembered"] {
        assert!(!in_hints(&app, label)?, "{label} before the reveal");
    }
    app.press_key("space")?;
    app.wait_for("role:button[Remembered]")?;
    for label in [
        "F",
        "J",
        "R",
        "Esc",
        "Forgot",
        "Remembered",
        "Shuffle",
        "Leave",
    ] {
        assert!(in_hints(&app, label)?, "{label}");
    }
    assert!(!in_hints(&app, "Space")?, "Space after the reveal");
    Ok(())
}

#[test]
fn the_grade_buttons_sit_under_the_card() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap();
    app.set_viewport(Size {
        width: px(960.0),
        height: px(640.0),
    })?;
    app.wait_for("role:button[Show answer]")?;
    app.press_key("space")?;
    app.wait_for("role:button[Remembered]")?;
    let card = bounds_of(&app, "id:review-card")?;
    let row = bounds_of(&app, "id:review-actions")?;
    assert!(
        row.origin.y.0 >= card.origin.y.0 + card.size.height.0,
        "{row:?} vs {card:?}"
    );
    let centre = |b: &nsh_core::prelude::Bounds<Points>| b.origin.x.0 + b.size.width.0 / 2.0;
    assert!(
        (centre(&row) - centre(&card)).abs() <= 1.0,
        "{row:?} vs {card:?}"
    );
    Ok(())
}

#[component]
fn Naming() -> impl IntoElement {
    typr::ui::tokens::install();
    let saved = signal(String::from("none"));
    let review = Review {
        on_action: Rc::new(move |action| {
            if let typr::pages::study::ReviewAction::SaveView(name) = action {
                saved.set(name);
            }
        }),
        ..Review::default()
    };
    view()
        .h_full()
        .child(study_with(
            Rc::new(RefCell::new(Session::cram(vec![Entry::sides(
                1,
                ["Front", "Back"],
                0,
            )]))),
            review,
            |_, _, _| Ok(()),
            || {},
            || {},
        ))
        .child(text(move || format!("saved={}", saved.get())))
}

#[test]
fn save_stays_off_until_the_view_has_a_name() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Naming>())).unwrap();
    app.wait_for("role:button[Show answer]")?;
    app.press("role:button[Show answer]")?;
    app.press("role:button[Remembered]")?;
    app.wait_for("role:button[Save as view…]")?;
    app.press("role:button[Save as view…]")?;
    app.wait_for("role:button[Save]")?;
    assert!(!app.screen().enabled("role:button[Save]")?, "empty name");
    app.type_text("View name", "   ")?;
    assert!(!app.screen().enabled("role:button[Save]")?, "blank name");
    app.type_text("text:/^\\s+$/", "Exam")?;
    assert!(app.screen().enabled("role:button[Save]")?, "named");
    app.press("role:button[Save]")?;
    app.wait_for("saved=Exam")?;
    Ok(())
}

#[component]
fn GradingAppearanceProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let entries = vec![Entry::sides(1, ["Question", "Answer"], 0)];
    view()
        .h_full()
        .child(study_with(
            Rc::new(RefCell::new(Session::new(Queue::Due, entries))),
            Review::default(),
            |_, _, _| Ok(()),
            || {},
            || {},
        ))
        .child(text("ref-inverted-fg").text_color(typr::ui::tokens::inverted_foreground))
        .child(text("ref-destructive-fg").text_color(typr::ui::tokens::destructive))
        .child(
            view()
                .test_id("ref-button-surface")
                .size(typr::ui::tokens::points(12.0))
                .bg(typr::ui::tokens::button_surface),
        )
        .child(
            view()
                .test_id("ref-destructive-surface")
                .size(typr::ui::tokens::points(12.0))
                .bg(typr::ui::tokens::destructive_surface),
        )
}

#[test]
fn study_grading_leads_with_inverted_remembered_and_quiet_forgot() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<GradingAppearanceProbe>())).unwrap();
    app.wait_for("role:button[Show answer]")?;
    app.press("role:button[Show answer]")?;
    app.wait_for("role:button[Remembered]")?;
    app.wait_for("role:button[Forgot]")?;

    let ref_inverted_fg = app.screen().span_style("text:ref-inverted-fg")?.color.0;
    let ref_destructive_fg = app.screen().span_style("text:ref-destructive-fg")?.color.0;
    let ref_button_surface = app
        .screen()
        .view_style("id:ref-button-surface")?
        .and_then(|s| s.background_color)
        .ok_or("ref-button-surface missing background")?;
    let ref_destructive_surface = app
        .screen()
        .view_style("id:ref-destructive-surface")?
        .and_then(|s| s.background_color)
        .ok_or("ref-destructive-surface missing background")?;

    let remembered_fg = app
        .screen()
        .span_style("role:button[Remembered] >> text:Remembered")?
        .color
        .0;
    let forgot_fg = app
        .screen()
        .span_style("role:button[Forgot] >> text:Forgot")?
        .color
        .0;
    let forgot_bg = app
        .screen()
        .view_style("role:button[Forgot]")?
        .and_then(|s| s.background_color);

    assert_eq!(
        remembered_fg, ref_inverted_fg,
        "Remembered should resolve to inverted_foreground"
    );
    assert_eq!(
        forgot_fg, ref_destructive_fg,
        "Forgot should resolve to destructive()"
    );
    assert_eq!(
        forgot_bg,
        Some(ref_button_surface),
        "Forgot should use quiet button_surface fill at rest"
    );
    assert_ne!(
        forgot_bg,
        Some(ref_destructive_surface),
        "Forgot must not use heavy destructive_surface fill at rest"
    );
    Ok(())
}

#[component]
fn TwoLineCard() -> impl IntoElement {
    typr::ui::tokens::install();
    let review = Review {
        title: "Reviewing Spanish Vocabulary".into(),
        ..Review::default()
    };
    study_with(
        Rc::new(RefCell::new(Session::new(
            Queue::Due,
            vec![Entry::sides(1, ["gato", "cat"], 0)],
        ))),
        review,
        |_, _, _| Ok(()),
        || {},
        || {},
    )
}

#[component]
fn TallCard() -> impl IntoElement {
    typr::ui::tokens::install();
    let prompt = (1..=20)
        .map(|i| format!("Prompt paragraph {i}"))
        .collect::<Vec<_>>()
        .join("\n\n");
    let answer = (1..=20)
        .map(|i| format!("Answer paragraph {i}"))
        .collect::<Vec<_>>()
        .join("\n\n");
    study(
        Rc::new(RefCell::new(Session::new(
            Queue::Due,
            vec![Entry::sides(1, [prompt, answer], 0)],
        ))),
        |_, _, _| Ok(()),
        || {},
        || {},
    )
}

struct BoxInfo {
    bounds: Bounds<Points>,
    clipped: bool,
}

fn layout_of(app: &nsh_testing::Headless, selector: &str) -> Result<BoxInfo, String> {
    let node = app
        .screen()
        .layout(selector)?
        .ok_or_else(|| format!("{selector} missing layout"))?;
    Ok(BoxInfo {
        bounds: node.bounds,
        clipped: node.clipped,
    })
}

#[component]
fn MediumTallCard() -> impl IntoElement {
    typr::ui::tokens::install();
    let prompt = (1..=5)
        .map(|i| format!("Prompt section {i}"))
        .collect::<Vec<_>>()
        .join("\n\n");
    let answer = (1..=5)
        .map(|i| format!("Answer section {i}"))
        .collect::<Vec<_>>()
        .join("\n\n");
    study(
        Rc::new(RefCell::new(Session::new(
            Queue::Due,
            vec![Entry::sides(1, [prompt, answer], 0)],
        ))),
        |_, _, _| Ok(()),
        || {},
        || {},
    )
}

#[test]
fn review_card_keeps_prompt_band_and_width_fixed_on_reveal() -> Result<(), String> {
    use nsh_core::geometry::Edges;
    use nsh_core::platform::{Idiom, Os};

    struct NoopWindows;
    impl nsh_core::desktop::WindowBackend for NoopWindows {
        fn command(&self, _: nsh_core::NodeId, _: &nsh_core::desktop::DesktopCommand) {}
    }
    let windows: std::sync::Arc<dyn nsh_core::desktop::WindowBackend> =
        std::sync::Arc::new(NoopWindows);

    for (w, h, expected_min_h) in [(1440.0_f32, 900.0_f32, 320.0_f32), (720.0, 520.0, 220.0)] {
        let mut cfg = EngineConfig::new(Root::of::<TwoLineCard>());
        cfg.environment.os = Os::MacOs;
        cfg.environment.idiom = Idiom::Desktop;
        cfg.environment.title_bar = Edges {
            top: px(32.0),
            left: px(78.0),
            ..Default::default()
        };
        cfg.windows = Some(std::sync::Arc::clone(&windows));
        cfg.viewport = size(px(w), px(h));
        let mut app = Headless::start(cfg).unwrap();
        app.wait_for("role:button[Show answer]")?;
        app.wait_for("id:prompt-band")?;
        app.wait_for("id:answer-band")?;

        let card_before = layout_of(&app, "id:review-card")?.bounds;
        let prompt_band_before = layout_of(&app, "id:prompt-band")?.bounds;
        let answer_band_before = layout_of(&app, "id:answer-band")?.bounds;
        let prompt_text_before = layout_of(&app, "id:prompt-band >> text:gato")?.bounds;

        assert!(
            card_before.size.height.0 >= expected_min_h - 0.5,
            "viewport {w}x{h}: expected card min height >= {expected_min_h}, got {:?}",
            card_before.size
        );
        assert!(
            answer_band_before.size.height.0 >= 40.0,
            "viewport {w}x{h}: answer band must be reserved before reveal: {answer_band_before:?}"
        );
        assert!(
            (prompt_band_before.size.height.0 - answer_band_before.size.height.0).abs() <= 1.0,
            "viewport {w}x{h}: bands should divide space equally: {prompt_band_before:?} vs {answer_band_before:?}"
        );
        let cx = |b: &nsh_core::prelude::Bounds<Points>| b.origin.x.0 + b.size.width.0 / 2.0;
        let cy = |b: &nsh_core::prelude::Bounds<Points>| b.origin.y.0 + b.size.height.0 / 2.0;
        assert!(
            (cx(&prompt_text_before) - cx(&prompt_band_before)).abs() <= 2.0
                && (cy(&prompt_text_before) - cy(&prompt_band_before)).abs() <= 2.0,
            "viewport {w}x{h}: prompt must be centered in prompt-band: {prompt_text_before:?} vs {prompt_band_before:?}"
        );

        app.press("role:button[Show answer]")?;
        app.wait_for("role:button[Remembered]")?;
        app.wait_for("id:answer-band >> text:cat")?;

        let card_after = layout_of(&app, "id:review-card")?.bounds;
        let prompt_band_after = layout_of(&app, "id:prompt-band")?.bounds;
        let answer_band_after = layout_of(&app, "id:answer-band")?.bounds;
        let prompt_text_after = layout_of(&app, "id:prompt-band >> text:gato")?.bounds;
        let answer_text_after = layout_of(&app, "id:answer-band >> text:cat")?.bounds;
        let hints_after = layout_of(&app, "id:review-hints")?;

        assert_eq!(
            card_after.origin.y, card_before.origin.y,
            "viewport {w}x{h}: card top edge shifted on reveal"
        );
        assert_eq!(
            card_after.size.width, card_before.size.width,
            "viewport {w}x{h}: card width changed on reveal"
        );
        assert_eq!(
            prompt_band_after.origin.y, prompt_band_before.origin.y,
            "viewport {w}x{h}: prompt-band y shifted on reveal"
        );
        assert_eq!(
            prompt_text_after.origin.y, prompt_text_before.origin.y,
            "viewport {w}x{h}: prompt text y shifted on reveal"
        );
        assert!(
            answer_band_after.origin.y.0
                >= prompt_band_after.origin.y.0 + prompt_band_after.size.height.0,
            "viewport {w}x{h}: answer-band must sit below prompt-band"
        );
        assert!(
            (cx(&answer_text_after) - cx(&answer_band_after)).abs() <= 2.0
                && (cy(&answer_text_after) - cy(&answer_band_after)).abs() <= 2.0,
            "viewport {w}x{h}: answer must be centered in answer-band: {answer_text_after:?} vs {answer_band_after:?}"
        );
        assert!(
            !hints_after.clipped
                && hints_after.bounds.origin.y.0 + hints_after.bounds.size.height.0 <= h,
            "viewport {w}x{h}: hints overflowed below fold: {:?}",
            hints_after.bounds
        );
    }
    Ok(())
}

#[test]
fn tall_review_card_expands_downward_without_clipping() -> Result<(), String> {
    let mut cfg = EngineConfig::new(Root::of::<TallCard>());
    cfg.viewport = size(px(720.0), px(520.0));
    let mut app = Headless::start(cfg).unwrap();
    app.wait_for("role:button[Show answer]")?;
    app.wait_for("id:prompt-band >> text:/^Prompt paragraph 1$/")?;

    let card_before = layout_of(&app, "id:review-card")?;
    let prompt_band_before = layout_of(&app, "id:prompt-band")?;
    let prompt_first_before = layout_of(&app, "id:prompt-band >> text:/^Prompt paragraph 1$/")?;

    app.press("role:button[Show answer]")?;
    app.wait_for("role:button[Remembered]")?;
    app.wait_for("id:answer-band >> text:/^Answer paragraph 20$/")?;

    let card_after = layout_of(&app, "id:review-card")?;
    let prompt_band_after = layout_of(&app, "id:prompt-band")?;
    let divider_after = layout_of(&app, "id:review-divider")?;
    let answer_band_after = layout_of(&app, "id:answer-band")?;
    let prompt_first_after = layout_of(&app, "id:prompt-band >> text:/^Prompt paragraph 1$/")?;
    let prompt_last_after = layout_of(&app, "id:prompt-band >> text:/^Prompt paragraph 20$/")?;
    let answer_first_after = layout_of(&app, "id:answer-band >> text:/^Answer paragraph 1$/")?;
    let answer_last_after = layout_of(&app, "id:answer-band >> text:/^Answer paragraph 20$/")?;

    assert!(
        card_after.bounds.size.height.0 > 320.0,
        "tall card must expand beyond 220pt/320pt min height: {:?}",
        card_after.bounds
    );
    // Card expands to contain both bands plus padding and divider rather than clipping internally.
    assert!(
        card_after.bounds.size.height.0
            >= prompt_band_after.bounds.size.height.0
                + divider_after.bounds.size.height.0
                + answer_band_after.bounds.size.height.0
                - 0.5,
        "card height ({}) smaller than bands + divider ({} + {} + {})",
        card_after.bounds.size.height.0,
        prompt_band_after.bounds.size.height.0,
        divider_after.bounds.size.height.0,
        answer_band_after.bounds.size.height.0
    );
    assert_eq!(
        card_after.bounds.origin.y, card_before.bounds.origin.y,
        "tall card top edge must not move on reveal"
    );
    assert_eq!(
        card_after.bounds.size.width, card_before.bounds.size.width,
        "tall card width must not change on reveal"
    );
    assert_eq!(
        prompt_band_after.bounds.origin.y, prompt_band_before.bounds.origin.y,
        "tall prompt-band y must not move on reveal"
    );
    assert_eq!(
        prompt_first_after.bounds.origin.y, prompt_first_before.bounds.origin.y,
        "tall prompt first paragraph y must not move on reveal"
    );
    assert!(
        prompt_first_after.bounds.origin.y.0 >= prompt_band_after.bounds.origin.y.0 - 0.5,
        "prompt first paragraph overflowed above prompt-band"
    );
    let prompt_last_bottom =
        prompt_last_after.bounds.origin.y.0 + prompt_last_after.bounds.size.height.0;
    let divider_top = divider_after.bounds.origin.y.0;
    let divider_bottom = divider_top + divider_after.bounds.size.height.0;
    assert!(
        prompt_last_bottom <= divider_top + 0.5,
        "prompt text overlapped divider: prompt_last_bottom={prompt_last_bottom}, divider_top={divider_top}"
    );
    assert!(
        prompt_band_after.bounds.origin.y.0 + prompt_band_after.bounds.size.height.0
            <= divider_top + 0.5,
        "prompt-band overlapped divider: {:?} vs {:?}",
        prompt_band_after.bounds,
        divider_after.bounds
    );
    assert!(
        answer_band_after.bounds.origin.y.0 >= divider_bottom - 0.5,
        "answer-band overlapped divider: {:?} vs {:?}",
        answer_band_after.bounds,
        divider_after.bounds
    );
    assert!(
        answer_first_after.bounds.origin.y.0 >= divider_bottom - 0.5,
        "answer first paragraph overlapped divider: {:?} vs {:?}",
        answer_first_after.bounds,
        divider_after.bounds
    );
    let answer_last_bottom =
        answer_last_after.bounds.origin.y.0 + answer_last_after.bounds.size.height.0;
    assert!(
        answer_last_bottom
            <= answer_band_after.bounds.origin.y.0 + answer_band_after.bounds.size.height.0 + 0.5,
        "answer last paragraph overflowed answer-band: answer_last_bottom={answer_last_bottom}, band={:?}",
        answer_band_after.bounds
    );
    assert!(
        prompt_first_after.bounds.size.height.0 > 0.0
            && prompt_last_after.bounds.size.height.0 > 0.0
            && answer_first_after.bounds.size.height.0 > 0.0
            && answer_last_after.bounds.size.height.0 > 0.0
    );

    // Scroll the outer page container down to confirm the expanded answer reaches the viewport unclipped.
    app.scroll("id:review-canvas", px(2000.0))?;
    app.first_render()?;
    let scrolled_answer_last = layout_of(&app, "id:answer-band >> text:/^Answer paragraph 20$/")?;
    assert!(
        !scrolled_answer_last.clipped,
        "Answer paragraph 20 should scroll cleanly into view without clipping: {:?}",
        scrolled_answer_last.bounds
    );
    Ok(())
}

#[test]
fn tall_diagram_card_expands_without_clipping_or_moving_prompt_on_reveal() -> Result<(), String> {
    let one_at_a_time = DIAGRAM.lock().unwrap_or_else(|e| e.into_inner());
    *ATTACHMENTS.lock().unwrap() = std::env::temp_dir().join("typr-no-such-attachments");
    *GROUP.lock().unwrap() = "mask:1";
    let mut cfg = EngineConfig::new(Root::of::<Diagram>());
    cfg.viewport = size(px(1440.0), px(900.0));
    let mut app = Headless::start(cfg).unwrap();
    app.wait_for("id:review-diagram")?;
    app.wait_for("id:prompt-band")?;

    let card_before = layout_of(&app, "id:review-card")?;
    let prompt_band_before = layout_of(&app, "id:prompt-band")?;
    let diagram_before = layout_of(&app, "id:review-diagram")?;
    let divider_before = layout_of(&app, "id:review-divider")?;

    assert!(
        card_before.bounds.size.height.0 > 320.0,
        "diagram card should exceed 320pt: {:?}",
        card_before.bounds
    );
    assert!(!card_before.clipped && !prompt_band_before.clipped && !diagram_before.clipped);
    assert!(
        diagram_before.bounds.origin.y.0 + diagram_before.bounds.size.height.0
            <= divider_before.bounds.origin.y.0 + 0.5,
        "diagram overlapped divider: {:?} vs {:?}",
        diagram_before.bounds,
        divider_before.bounds
    );

    app.press("role:button[Show answer]")?;
    app.wait_for("role:button[Remembered]")?;

    let card_after = layout_of(&app, "id:review-card")?;
    let prompt_band_after = layout_of(&app, "id:prompt-band")?;
    let diagram_after = layout_of(&app, "id:review-diagram")?;
    assert_eq!(card_after.bounds.origin.y, card_before.bounds.origin.y);
    assert_eq!(
        prompt_band_after.bounds.origin.y,
        prompt_band_before.bounds.origin.y
    );
    assert_eq!(
        diagram_after.bounds.origin.y,
        diagram_before.bounds.origin.y
    );
    assert!(!card_after.clipped && !diagram_after.clipped);
    drop(one_at_a_time);
    Ok(())
}

#[test]
fn multiparagraph_card_above_min_height_expands_unclipped_on_desktop() -> Result<(), String> {
    let mut cfg = EngineConfig::new(Root::of::<MediumTallCard>());
    cfg.viewport = size(px(1440.0), px(900.0));
    let mut app = Headless::start(cfg).unwrap();
    app.wait_for("role:button[Show answer]")?;
    app.wait_for("id:prompt-band >> text:/^Prompt section 1$/")?;

    let card_before = layout_of(&app, "id:review-card")?;
    let prompt_band_before = layout_of(&app, "id:prompt-band")?;
    let prompt_first_before = layout_of(&app, "id:prompt-band >> text:/^Prompt section 1$/")?;

    app.press("role:button[Show answer]")?;
    app.wait_for("role:button[Remembered]")?;
    app.wait_for("id:answer-band >> text:/^Answer section 5$/")?;

    let card_after = layout_of(&app, "id:review-card")?;
    let prompt_band_after = layout_of(&app, "id:prompt-band")?;
    let divider_after = layout_of(&app, "id:review-divider")?;
    let answer_band_after = layout_of(&app, "id:answer-band")?;
    let prompt_first_after = layout_of(&app, "id:prompt-band >> text:/^Prompt section 1$/")?;
    let prompt_last_after = layout_of(&app, "id:prompt-band >> text:/^Prompt section 5$/")?;
    let answer_first_after = layout_of(&app, "id:answer-band >> text:/^Answer section 1$/")?;

    assert!(
        card_after.bounds.size.height.0 > 320.0,
        "multi-paragraph card should expand past 320pt: {:?}",
        card_after.bounds
    );
    assert!(
        !card_after.clipped && !prompt_band_after.clipped && !answer_band_after.clipped,
        "desktop multi-paragraph card should not clip: card={} prompt={} answer={}",
        card_after.clipped,
        prompt_band_after.clipped,
        answer_band_after.clipped
    );
    assert_eq!(card_after.bounds.origin.y, card_before.bounds.origin.y);
    assert_eq!(card_after.bounds.size.width, card_before.bounds.size.width);
    assert_eq!(
        prompt_band_after.bounds.origin.y,
        prompt_band_before.bounds.origin.y
    );
    assert_eq!(
        prompt_first_after.bounds.origin.y,
        prompt_first_before.bounds.origin.y
    );
    assert!(
        prompt_last_after.bounds.origin.y.0 + prompt_last_after.bounds.size.height.0
            <= divider_after.bounds.origin.y.0 + 0.5
    );
    assert!(
        answer_first_after.bounds.origin.y.0
            >= divider_after.bounds.origin.y.0 + divider_after.bounds.size.height.0 - 0.5
    );
    Ok(())
}

#[test]
fn review_progress_matches_reading_column_width() -> Result<(), String> {
    for (w, h) in [(1440.0_f32, 900.0_f32), (720.0, 520.0)] {
        let mut cfg = EngineConfig::new(Root::of::<TwoLineCard>());
        cfg.viewport = size(px(w), px(h));
        let mut app = Headless::start(cfg).unwrap();
        app.wait_for("id:review-progress")?;
        app.wait_for("id:review-counter")?;
        app.wait_for("id:review-card")?;

        let progress = layout_of(&app, "id:review-progress")?.bounds;
        let counter = layout_of(&app, "id:review-counter")?.bounds;
        let card = layout_of(&app, "id:review-card")?.bounds;
        let bar = layout_of(&app, "role:progressbar")?.bounds;

        let progress_right = progress.origin.x.0 + progress.size.width.0;
        let counter_right = counter.origin.x.0 + counter.size.width.0;
        let card_right = card.origin.x.0 + card.size.width.0;
        let span = counter_right - progress.origin.x.0;

        assert!(
            span <= 708.5,
            "viewport {w}x{h}: progress + counter span {span} exceeded 708pt"
        );
        assert!(
            (progress.origin.x.0 - card.origin.x.0).abs() <= 1.0,
            "viewport {w}x{h}: progress left ({}) did not align with card left ({})",
            progress.origin.x.0,
            card.origin.x.0
        );
        assert!(
            (counter_right - card_right).abs() <= 1.0,
            "viewport {w}x{h}: counter right ({counter_right}) did not align with card right ({card_right})"
        );
        let gap = counter.origin.x.0 - progress_right;
        assert!(
            gap > 0.0 && gap <= 16.0,
            "viewport {w}x{h}: counter must sit adjacent to progress track (gap={gap})"
        );
        assert!(
            (bar.size.height.0 - 6.0).abs() <= 0.5,
            "viewport {w}x{h}: progress track height was {}",
            bar.size.height.0
        );
    }
    Ok(())
}

#[component]
fn CramSummaryCtaProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let review = Review {
        on_action: Rc::new(|_| {}),
        ..Review::default()
    };
    view()
        .h_full()
        .child(study_with(
            Rc::new(RefCell::new(Session::cram(vec![Entry::sides(
                1,
                ["Front", "Back"],
                0,
            )]))),
            review,
            |_, _, _| Ok(()),
            || {},
            || {},
        ))
        .child(
            view()
                .test_id("ref-inverted")
                .size(typr::ui::tokens::points(12.0))
                .bg(typr::ui::tokens::inverted),
        )
        .child(
            view()
                .test_id("ref-button-surface")
                .size(typr::ui::tokens::points(12.0))
                .bg(typr::ui::tokens::button_surface),
        )
        .child(
            view()
                .test_id("ref-disabled-surface")
                .size(typr::ui::tokens::points(12.0))
                .bg(typr::ui::tokens::disabled_surface),
        )
}

#[test]
fn cram_summary_keeps_at_most_one_inverted_primary_cta() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<CramSummaryCtaProbe>())).unwrap();
    app.wait_for("role:button[Show answer]")?;
    app.press("role:button[Show answer]")?;
    app.press("role:button[Remembered]")?;
    app.wait_for("id:review-summary")?;
    app.wait_for("role:button[Back to library]")?;
    app.wait_for("role:button[Save as view…]")?;

    let inverted_bg = app
        .screen()
        .view_style("id:ref-inverted")?
        .and_then(|s| s.background_color)
        .ok_or("ref-inverted missing background")?;
    let default_bg = app
        .screen()
        .view_style("id:ref-button-surface")?
        .and_then(|s| s.background_color)
        .ok_or("ref-button-surface missing background")?;

    let back_bg_before = app
        .screen()
        .view_style("role:button[Back to library]")?
        .and_then(|s| s.background_color);
    assert_eq!(
        back_bg_before,
        Some(inverted_bg),
        "Back to library should be Variant::Inverted before Save as view… opens"
    );

    // Opening Save as view… reveals the inline Save Variant::Inverted CTA and demotes Back to library.
    app.press("role:button[Save as view…]")?;
    app.wait_for("role:button[Save]")?;

    let back_bg_during = app
        .screen()
        .view_style("role:button[Back to library]")?
        .and_then(|s| s.background_color);
    let cram_bg = app
        .screen()
        .view_style("role:button[Cram]")?
        .and_then(|s| s.background_color);
    let save_bg = app
        .screen()
        .view_style("role:button[Save]")?
        .and_then(|s| s.background_color);
    let disabled_surface_bg = app
        .screen()
        .view_style("id:ref-disabled-surface")?
        .and_then(|s| s.background_color)
        .ok_or("ref-disabled-surface missing background")?;

    assert_eq!(
        back_bg_during,
        Some(default_bg),
        "Back to library must demote to Variant::Default while inline Save is open"
    );
    assert_eq!(cram_bg, Some(default_bg));
    assert!(
        save_bg == Some(inverted_bg) || save_bg == Some(disabled_surface_bg),
        "Save button should use Inverted (or disabled_surface while empty): {save_bg:?}"
    );
    let inverted_count = [back_bg_during, cram_bg, save_bg]
        .into_iter()
        .filter(|bg| *bg == Some(inverted_bg))
        .count();
    assert!(
        inverted_count <= 1,
        "expected at most 1 Variant::Inverted button on review-summary, found {inverted_count}"
    );

    // Submitting a view name closes naming and restores Back to library as Variant::Inverted.
    app.type_text("View name", "Exam")?;
    let save_bg_named = app
        .screen()
        .view_style("role:button[Save]")?
        .and_then(|s| s.background_color);
    assert_eq!(
        save_bg_named,
        Some(inverted_bg),
        "enabled Save must be Variant::Inverted"
    );
    app.press("role:button[Save]")?;
    app.wait_for_gone("role:button[Save]", std::time::Duration::from_secs(5))?;
    let back_bg_after = app
        .screen()
        .view_style("role:button[Back to library]")?
        .and_then(|s| s.background_color);
    assert_eq!(
        back_bg_after,
        Some(inverted_bg),
        "Back to library should restore to Variant::Inverted after saving"
    );
    Ok(())
}

#[test]
fn review_header_back_button_aligns_with_reading_column_and_leaves() -> Result<(), String> {
    let mut cfg = EngineConfig::new(Root::of::<Leaving>());
    cfg.viewport = size(px(1440.0), px(900.0));
    let mut app = Headless::start(cfg).unwrap();
    app.wait_for("id:review-back")?;
    app.wait_for("id:review-card")?;
    let back = layout_of(&app, "id:review-back")?.bounds;
    let card = layout_of(&app, "id:review-card")?.bounds;
    assert!(
        (back.origin.x.0 - card.origin.x.0).abs() <= 1.0,
        "back button left ({}) should align with review card left ({})",
        back.origin.x.0,
        card.origin.x.0
    );
    app.press("id:review-back")?;
    app.wait_for("text:left=true")?;
    Ok(())
}

/// A second frame would take the picture's shape again from 4:3 and the masks would jump. Headless
/// measures nothing, so the file is taken away: a frame built again would find none and name it.
#[test]
fn revealing_a_diagram_keeps_its_frame() -> Result<(), String> {
    let attachments = std::env::temp_dir().join(format!("typr-study-frame-{}", std::process::id()));
    std::fs::create_dir_all(&attachments).unwrap();
    std::fs::write(attachments.join("plate.png"), b"png").unwrap();
    let (mut app, _one) = start_diagram(attachments.clone(), "mask:1");
    app.wait_for("id:review-diagram")?;
    assert!(!app.screen().shows("plate.png"));
    std::fs::remove_file(attachments.join("plate.png")).unwrap();
    app.press("role:button[Show answer]")?;
    app.wait_for("role:button[Remembered]")?;
    assert!(
        !app.screen().shows("plate.png"),
        "the frame was built again"
    );
    Ok(())
}
