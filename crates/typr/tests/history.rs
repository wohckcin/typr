//! The review history in the editor's drawer: every record is listed newest first, a grade reads as
//! Remembered or Forgot, and an empty card says so.

use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;
use typr::pages::history::{Record, compact_history};

#[component]
fn Empty() -> impl IntoElement {
    typr::ui::tokens::install();
    compact_history(Vec::new())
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
fn every_record_is_listed_newest_first() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Compact>())).unwrap();
    app.wait_for("text:/^2026-12-07 10:00$/")?;
    let texts: Vec<String> = app.screen().texts().iter().map(|t| t.to_string()).collect();
    let at = |needle: &str| texts.iter().position(|t| t == needle);
    assert!(at("2026-12-07 10:00").is_some(), "{texts:?}");
    assert!(at("2026-12-07 10:00") < at("2026-12-06 10:00"), "{texts:?}");
    Ok(())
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

#[test]
fn no_reviews_yet_is_the_whole_history() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Empty>())).unwrap();
    app.wait_for("text:/^No reviews yet$/")?;
    let texts: Vec<String> = app.screen().texts().iter().map(|t| t.to_string()).collect();
    assert_eq!(texts, vec!["No reviews yet"], "{texts:?}");
    Ok(())
}
