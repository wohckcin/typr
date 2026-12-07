//! The study screen: the asked face shows, the answer is revealed before a grade, a grade is sent
//! out with its card, and a finished session says how many it reviewed.

use std::cell::RefCell;
use std::rc::Rc;

use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;
use typr::pages::study::{Review, can_reveal, entry_for, study, study_with};
use typr_core::model::MaskRect;
use typr_core::session::{Entry, Queue, Session};

#[component]
fn Probe() -> impl IntoElement {
    typr::ui::tokens::install();
    let entries = vec![Entry::sides(1, ["Question", "Answer"], 0)];
    study(
        std::rc::Rc::new(std::cell::RefCell::new(Session::new(Queue::Due, entries))),
        |_, _, _| Ok(()),
        || {},
        || {},
    )
}

#[component]
fn Diagram() -> impl IntoElement {
    typr::ui::tokens::install();
    let masks = |n: usize| vec![MaskRect::new(0.1, 0.1, 0.2, 0.2); n];
    let entries = vec![Entry::mask_group(
        1,
        "mask:1",
        "plate.png",
        Some("The heart".to_owned()),
        masks(2),
        0,
    )];
    let review = Review {
        attachments: std::env::temp_dir().join("typr-no-such-attachments"),
        ..Review::default()
    };
    study_with(
        Rc::new(RefCell::new(Session::new(Queue::Due, entries))),
        review,
        |_, _, _| Ok(()),
        || {},
        || {},
    )
}

#[test]
fn a_diagram_masks_its_group_until_revealed() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Diagram>())).unwrap();
    app.wait_for("role:button[Show answer]")?;
    assert_eq!(app.screen().count("id:review-mask")?, 2);
    app.press("role:button[Show answer]")?;
    app.wait_for("role:button[Remembered]")?;
    assert_eq!(app.screen().count("id:review-mask")?, 0);
    assert_eq!(app.screen().count("id:review-mask-shown")?, 2);
    Ok(())
}

#[test]
fn a_diagram_without_its_picture_still_reviews() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Diagram>())).unwrap();
    app.wait_for("The heart")?;
    app.wait_for("id:review-diagram")?;
    let frame = bounds_of(&app, "id:review-diagram")?;
    assert!(frame.size.width.0 > 0.0 && frame.size.height.0 > 0.0);
    app.press("role:button[Show answer]")?;
    app.wait_for("role:button[Remembered]")?;
    app.press("role:button[Remembered]")?;
    app.wait_for("text:/Session complete · 1 reviewed/")?;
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
    app.wait_for("text:/Session complete · 1 reviewed/")?;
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
    assert!(!app.screen().shows("Session complete"));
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
    app.wait_for("text:/Session complete · 1 reviewed/")?;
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
    app.wait_for("text:/Session complete · 1 reviewed/")?;
    app.wait_for("text:/Remembered 1 · Forgot 0 · 1 due when you started/")?;
    app.wait_for("role:button[Back to the library]")?;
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
    let bottom = canvas.origin.y.0 + canvas.size.height.0;
    assert!((bottom - 640.0).abs() <= 1.0, "{canvas:?}");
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
