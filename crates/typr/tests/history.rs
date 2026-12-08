//! The history screen: the count leaves out learning records, every record is listed newest first,
//! and an empty card says so.

use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;
use typr::pages::history::{Record, compact_history, history, review_count};

fn record(phase: &'static str, grade: &'static str, at: &'static str) -> Record {
    Record::new(phase, grade, at, "tomorrow")
}

#[component]
fn Probe() -> impl IntoElement {
    typr::ui::tokens::install();
    history(vec![
        record("learn", "good", "09:00"),
        record("learn", "good", "09:05"),
        record("learn", "again", "09:10"),
        record("review", "good", "10:00"),
        record("review", "easy", "11:00"),
    ])
}

#[component]
fn Empty() -> impl IntoElement {
    typr::ui::tokens::install();
    history(Vec::new())
}

#[test]
fn the_count_leaves_out_learning_records() {
    let records = vec![
        record("learn", "good", "a"),
        record("learn", "good", "b"),
        record("learn", "again", "c"),
        record("review", "good", "d"),
        record("review", "easy", "e"),
    ];
    assert_eq!(review_count(&records), 2);
}

#[test]
fn every_record_is_listed_newest_first() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap();
    app.wait_for("text:/^11:00$/")?;
    app.wait_for("text:/^2 reviews$/")?;
    let texts: Vec<String> = app.screen().texts().iter().map(|t| t.to_string()).collect();
    let at = |needle: &str| texts.iter().position(|t| t == needle);
    assert!(at("11:00").unwrap() < at("10:00").unwrap(), "{texts:?}");
    assert!(at("09:00").is_some(), "{texts:?}");
    Ok(())
}

#[test]
fn a_record_reads_across_its_columns() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap();
    app.wait_for("text:/^Phase$/")?;
    let texts: Vec<String> = app.screen().texts().iter().map(|t| t.to_string()).collect();
    for cell in [
        "Phase", "Grade", "When", "Due", "review", "easy", "11:00", "tomorrow",
    ] {
        assert!(
            texts.iter().any(|t| t == cell),
            "no cell reads {cell:?}: {texts:?}"
        );
    }
    assert!(
        !texts.iter().any(|t| t.contains("review · easy")),
        "a record is still one run of text: {texts:?}"
    );
    Ok(())
}

#[test]
fn no_reviews_yet_is_the_whole_screen() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Empty>())).unwrap();
    app.wait_for("text:/^No reviews yet$/")?;
    let texts: Vec<String> = app.screen().texts().iter().map(|t| t.to_string()).collect();
    assert_eq!(texts, vec!["0 reviews", "No reviews yet"], "{texts:?}");
    Ok(())
}

#[component]
fn Compact() -> impl IntoElement {
    typr::ui::tokens::install();
    compact_history(vec![
        Record::new("review", "remembered", "2026-12-06 10:00", "2026-12-08").keyed("fwd", true),
        Record::new("review", "forgot", "2026-12-07 10:00", "2026-12-08").keyed("rev", false),
    ])
}

#[test]
fn a_grade_reads_as_remembered_or_forgot() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Compact>())).unwrap();
    app.wait_for("text:/^Remembered$/")?;
    app.wait_for("text:/^Forgot$/")?;
    app.wait_for("text:/^fwd$/")?;
    app.wait_for("text:/^2026-12-06 10:00$/")?;
    Ok(())
}
