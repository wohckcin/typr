//! Dashboard pure data model, summary stats, active streak, deck mastery progress, and
//! 53/54-week calendar heatmap math.

use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;
use typr::pages::dashboard::{
    DashboardAction, DashboardStats, DeckProgress, HeatmapCell, MonthMarker, YearHeatmap,
    available_years, build_year_heatmap, compute_deck_progress, compute_stats, current_study_year,
    dashboard, heatmap_cell_metrics, intensity_level, snapped_heatmap_width,
};
use typr_core::model::{CardSummary, DayActivity, Deck, Id, Snapshot};
use typr_core::session::Queue;
use typr_core::time::{DAY_MS, ROLLOVER_MS};

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = year - i64::from(month <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m_adj = month + if month > 2 { -3 } else { 9 };
    let doy = (153 * m_adj + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn day_epoch_ms(year: i64, month: i64, day: i64) -> i64 {
    days_from_civil(year, month, day) * DAY_MS
}

fn utc_noon_ms(year: i64, month: i64, day: i64) -> i64 {
    day_epoch_ms(year, month, day) + 12 * 60 * 60 * 1000
}

fn deck(id: Id, parent: Option<Id>, name: &str, archived: bool) -> Deck {
    let mut deck = Deck::new(id, name);
    deck.parent = parent;
    deck.archived = archived;
    deck
}

fn card(
    id: Id,
    deck: Id,
    prompts: u32,
    unscheduled: u32,
    due_at: Option<i64>,
    archived: bool,
    trashed_at: Option<i64>,
) -> CardSummary {
    let mut card = CardSummary::default();
    card.id = id;
    card.deck = deck;
    card.prompts = prompts;
    card.unscheduled = unscheduled;
    card.due_at = due_at;
    card.archived = archived;
    card.trashed_at = trashed_at;
    card
}

#[test]
fn intensity_level_maps_mochi_buckets() {
    assert_eq!(intensity_level(0), 0);
    assert_eq!(intensity_level(1), 1);
    assert_eq!(intensity_level(5), 1);
    assert_eq!(intensity_level(6), 2);
    assert_eq!(intensity_level(15), 2);
    assert_eq!(intensity_level(16), 3);
    assert_eq!(intensity_level(30), 3);
    assert_eq!(intensity_level(31), 4);
    assert_eq!(intensity_level(100), 4);
}

#[test]
fn empty_activity_produces_zero_stats_and_no_recall() {
    let snapshot = Snapshot::default();
    let now_ms = utc_noon_ms(2026, 6, 15);
    let stats = compute_stats(&snapshot, &[], 5, now_ms, 0);

    assert_eq!(
        stats,
        DashboardStats {
            reviewed_today: 0,
            recall_pct: None,
            due_today: 0,
            new_available: 5,
            streak_days: 0,
            reviews_30d: 0,
        }
    );
}

#[test]
fn compute_stats_calculates_recall_percentage_and_30_day_window() {
    let now_ms = utc_noon_ms(2026, 6, 15);
    let today_epoch = day_epoch_ms(2026, 6, 15);
    let mut snapshot = Snapshot::default();
    snapshot.decks = vec![deck(1, None, "Default", false)];
    snapshot.cards = vec![card(10, 1, 1, 0, Some(now_ms - 1_000), false, None)];
    let activity = vec![
        DayActivity::new(today_epoch - 30 * DAY_MS, 50, 0),
        DayActivity::new(today_epoch - 29 * DAY_MS, 7, 1),
        DayActivity::new(today_epoch, 14, 2),
    ];

    let stats = compute_stats(&snapshot, &activity, 3, now_ms, 0);
    assert_eq!(stats.reviewed_today, 14);
    assert_eq!(stats.recall_pct, Some(86));
    assert_eq!(stats.due_today, 1);
    assert_eq!(stats.new_available, 3);
    assert_eq!(stats.reviews_30d, 21);
}

#[test]
fn streak_stays_alive_before_todays_first_review_and_crosses_year_boundary() {
    let snapshot = Snapshot::default();
    let now_ms = utc_noon_ms(2026, 1, 2);

    let unbroken_yesterday = vec![
        DayActivity::new(day_epoch_ms(2025, 12, 30), 4, 0),
        DayActivity::new(day_epoch_ms(2025, 12, 31), 6, 1),
        DayActivity::new(day_epoch_ms(2026, 1, 1), 2, 0),
    ];
    assert_eq!(
        compute_stats(&snapshot, &unbroken_yesterday, 0, now_ms, 0).streak_days,
        3
    );

    let broken_yesterday = vec![DayActivity::new(day_epoch_ms(2025, 12, 31), 6, 0)];
    assert_eq!(
        compute_stats(&snapshot, &broken_yesterday, 0, now_ms, 0).streak_days,
        0
    );

    let with_today = vec![
        DayActivity::new(day_epoch_ms(2025, 12, 30), 4, 0),
        DayActivity::new(day_epoch_ms(2025, 12, 31), 6, 1),
        DayActivity::new(day_epoch_ms(2026, 1, 1), 2, 0),
        DayActivity::new(day_epoch_ms(2026, 1, 2), 1, 0),
    ];
    assert_eq!(
        compute_stats(&snapshot, &with_today, 0, now_ms, 0).streak_days,
        4
    );
}

#[test]
fn current_study_year_respects_rollover_and_offset() {
    let jan_1_03_00_utc = day_epoch_ms(2026, 1, 1) + ROLLOVER_MS - 60 * 60 * 1000;
    assert_eq!(current_study_year(jan_1_03_00_utc, 0), 2025);
    assert_eq!(
        current_study_year(jan_1_03_00_utc, 2 * 60 * 60 * 1000),
        2026
    );
}

#[test]
fn available_years_includes_current_year_and_sorts_descending() {
    let activity = vec![
        DayActivity::new(day_epoch_ms(2024, 5, 10), 3, 0),
        DayActivity::new(day_epoch_ms(2026, 2, 1), 8, 1),
        DayActivity::new(day_epoch_ms(2024, 11, 20), 2, 0),
    ];
    assert_eq!(available_years(&activity, 2026), vec![2026, 2024]);
    assert_eq!(available_years(&[], 2026), vec![2026]);
}

#[test]
fn build_year_heatmap_for_2026_has_53_weeks_12_months_and_formatted_tooltips() {
    let activity = vec![
        DayActivity::new(day_epoch_ms(2025, 12, 31), 99, 0),
        DayActivity::new(day_epoch_ms(2026, 1, 2), 1, 0),
        DayActivity::new(day_epoch_ms(2026, 11, 12), 14, 2),
        DayActivity::new(day_epoch_ms(2027, 1, 1), 50, 0),
    ];

    let heatmap: YearHeatmap = build_year_heatmap(2026, &activity);
    assert_eq!(heatmap.year, 2026);
    assert_eq!(heatmap.weeks.len(), 53);
    assert_eq!(heatmap.total_reviews, 15);

    let dated_cells: Vec<&HeatmapCell> = heatmap
        .weeks
        .iter()
        .flatten()
        .filter(|cell| cell.date.is_some())
        .collect();
    assert_eq!(dated_cells.len(), 365);

    let month_labels: Vec<&str> = heatmap.months.iter().map(|m| m.label).collect();
    assert_eq!(
        month_labels,
        vec![
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"
        ]
    );
    assert_eq!(
        heatmap.months[0],
        MonthMarker {
            col: 0,
            label: "Jan"
        }
    );

    let jan_1 = dated_cells
        .iter()
        .find(|c| c.date.as_deref() == Some("2026-01-01"))
        .expect("Jan 1 cell");
    assert_eq!(jan_1.reviews, 0);
    assert_eq!(jan_1.level, 0);
    assert_eq!(jan_1.tooltip.as_deref(), Some("0 reviews on Jan 1, 2026"));

    let jan_2 = dated_cells
        .iter()
        .find(|c| c.date.as_deref() == Some("2026-01-02"))
        .expect("Jan 2 cell");
    assert_eq!(jan_2.reviews, 1);
    assert_eq!(jan_2.level, 1);
    assert_eq!(jan_2.tooltip.as_deref(), Some("1 review on Jan 2, 2026"));

    let nov_12 = dated_cells
        .iter()
        .find(|c| c.date.as_deref() == Some("2026-11-12"))
        .expect("Nov 12 cell");
    assert_eq!(nov_12.reviews, 14);
    assert_eq!(nov_12.level, 2);
    assert_eq!(
        nov_12.tooltip.as_deref(),
        Some("14 reviews on Nov 12, 2026")
    );
}

#[test]
fn leap_year_starting_on_saturday_keeps_dec_31_in_54th_column() {
    let heatmap = build_year_heatmap(2028, &[]);
    assert_eq!(heatmap.weeks.len(), 54);

    let dated_count = heatmap
        .weeks
        .iter()
        .flatten()
        .filter(|cell| cell.date.is_some())
        .count();
    assert_eq!(dated_count, 366);
    assert_eq!(heatmap.weeks[0][6].date.as_deref(), Some("2028-01-01"));
    assert_eq!(heatmap.weeks[53][0].date.as_deref(), Some("2028-12-31"));
    assert!(heatmap.weeks[0][5].date.is_none());
    assert!(heatmap.weeks[53][1].date.is_none());
}

#[test]
fn deck_progress_aggregates_live_subtrees_and_excludes_archived_trashed_and_notes() {
    let now_ms = utc_noon_ms(2026, 6, 15);
    let mut snapshot = Snapshot::default();
    snapshot.decks = vec![
        deck(1, None, "Parent", false),
        deck(2, Some(1), "Live child", false),
        deck(3, Some(1), "Archived child", true),
        deck(4, Some(3), "Grandchild under archived", false),
        deck(5, None, "Empty deck", false),
        deck(6, None, "Archived top", true),
    ];
    snapshot.cards = vec![
        // Live child: 2 prompts, 1 unscheduled, 1 due -> learned = 1, total = 2, due = 1, new = 1
        card(101, 2, 2, 1, Some(now_ms - 1_000), false, None),
        // Archived card in live child (excluded)
        card(102, 2, 2, 2, Some(now_ms - 1_000), true, None),
        // Trashed card in parent (excluded)
        card(
            103,
            1,
            2,
            0,
            Some(now_ms - 1_000),
            false,
            Some(now_ms - 500),
        ),
        // 0-prompt note in parent (excluded)
        card(104, 1, 0, 0, None, false, None),
        // Card in archived child deck (excluded)
        card(105, 3, 4, 2, Some(now_ms - 1_000), false, None),
        // Card in grandchild under archived child deck (excluded)
        card(106, 4, 4, 2, Some(now_ms - 1_000), false, None),
    ];

    let progress = compute_deck_progress(&snapshot, now_ms);
    assert_eq!(
        progress,
        vec![
            DeckProgress {
                id: 5,
                name: "Empty deck".to_owned(),
                due: 0,
                new_cards: 0,
                total_cards: 0,
                learned: 0,
                total_prompts: 0,
                mastery_pct: 0.0,
            },
            DeckProgress {
                id: 1,
                name: "Parent".to_owned(),
                due: 1,
                new_cards: 1,
                total_cards: 2,
                learned: 1,
                total_prompts: 2,
                mastery_pct: 50.0,
            },
        ]
    );

    // Ensure DashboardAction variants are public and constructible.
    let _ = [
        DashboardAction::ReviewDue,
        DashboardAction::StudyNew,
        DashboardAction::NewCard,
        DashboardAction::ReviewDeck {
            id: 1,
            queue: Queue::Due,
        },
        DashboardAction::OpenDeck(1),
        DashboardAction::SelectYear(2026),
    ];
}

fn render_probe(
    snapshot: Snapshot,
    activity: Vec<DayActivity>,
    new_available: Option<usize>,
    initial_year: i32,
    now_ms: i64,
) -> impl IntoElement {
    typr::ui::tokens::install();
    let snapshot = signal(snapshot);
    let activity = signal(activity);
    let new_available = signal(new_available);
    let year = signal(initial_year);
    let closed = computed(|| false);
    let log = signal(String::new());

    view()
        .flex_1()
        .child(text(move || format!("actions={}", log.get())))
        .child(dashboard(
            snapshot,
            activity,
            new_available,
            year,
            closed,
            move || now_ms,
            0,
            move |action| {
                if let DashboardAction::SelectYear(next_year) = action {
                    year.set(next_year);
                }
                log.update(|s| {
                    if !s.is_empty() {
                        s.push(';');
                    }
                    s.push_str(&format!("{action:?}"));
                });
            },
        ))
}

#[component]
fn EmptyProbe() -> impl IntoElement {
    render_probe(
        Snapshot::default(),
        Vec::new(),
        None,
        2026,
        utc_noon_ms(2026, 11, 12),
    )
}

#[component]
fn PopulatedProbe() -> impl IntoElement {
    let now_ms = utc_noon_ms(2026, 11, 12);
    let mut snapshot = Snapshot::default();
    snapshot.decks = vec![deck(1, None, "Spanish", false)];
    snapshot.cards = vec![
        card(10, 1, 1, 0, Some(now_ms - 1_000), false, None),
        card(11, 1, 1, 1, None, false, None),
    ];
    let activity = vec![
        DayActivity::new(day_epoch_ms(2025, 5, 1), 7, 0),
        DayActivity::new(day_epoch_ms(2026, 11, 12), 14, 2),
    ];
    render_probe(snapshot, activity, Some(1), 2026, now_ms)
}

fn start_probe<C: nsh_core::element::Component>(width: f32, height: f32) -> Headless
where
    C::Props: Default,
{
    let mut config = EngineConfig::new(Root::of::<C>());
    config.viewport = Size::new(px(width), px(height));
    Headless::start(config).unwrap()
}

#[test]
fn empty_dashboard_renders_zero_stats_heatmap_and_empty_decks() -> Result<(), String> {
    let mut app = start_probe::<EmptyProbe>(1280.0, 800.0);
    app.wait_for("Reviewed today")?;

    for expected in [
        "Reviewed today",
        "No reviews yet",
        "Due today",
        "New available",
        "Current streak",
        "0 days",
        "0 reviews in 2026",
        "Activity",
        "Less",
        "More",
        "No decks yet",
    ] {
        assert!(
            app.screen().shows(expected),
            "missing {expected:?}; texts: {:?}",
            app.screen().texts()
        );
    }

    assert!(!app.screen().enabled("role:button[Review]")?);
    assert!(!app.screen().enabled("role:button[Study new]")?);
    assert!(app.screen().enabled("role:button[New card]")?);
    assert!(app.press("role:button[Review]").is_err());
    assert!(app.press("role:button[Study new]").is_err());
    assert!(app.screen().shows("actions="));
    app.press("role:button[New card]")?;
    app.wait_for("actions=NewCard")?;
    Ok(())
}

#[test]
fn populated_dashboard_shows_stats_fires_review_and_study_new_and_deck_actions()
-> Result<(), String> {
    let mut app = start_probe::<PopulatedProbe>(1280.0, 800.0);
    app.wait_for("Spanish")?;

    for expected in [
        "14",
        "86% recall",
        "1 day",
        "14 reviews in 30 days",
        "14 reviews in 2026",
        "1 due",
        "1 new",
        "Spanish",
    ] {
        assert!(
            app.screen().shows(expected),
            "missing {expected:?}; texts: {:?}",
            app.screen().texts()
        );
    }
    assert!(app.screen().matches("id:heatmap-2026-11-12")?);

    app.press("role:button[Review]")?;
    app.wait_for("actions=ReviewDue")?;

    app.press("role:button[Study new]")?;
    app.wait_for("actions=ReviewDue;StudyNew")?;

    app.press("role:button[Open Spanish]")?;
    app.wait_for("actions=ReviewDue;StudyNew;OpenDeck(1)")?;

    app.press("role:button[Review Spanish]")?;
    app.wait_for("actions=ReviewDue;StudyNew;OpenDeck(1);ReviewDeck { id: 1, queue: Due }")?;
    Ok(())
}

#[test]
fn year_select_switches_heatmap_year_and_summary() -> Result<(), String> {
    let mut app = start_probe::<PopulatedProbe>(1280.0, 800.0);
    app.wait_for("14 reviews in 2026")?;

    app.press("label:Activity year")?;
    app.wait_for("role:option[2025]")?;
    app.press("role:option[2025]")?;

    app.wait_for("actions=SelectYear(2025)")?;
    app.wait_for("7 reviews in 2025")?;
    Ok(())
}

#[test]
fn narrow_viewport_keeps_stats_and_deck_cards_within_window() -> Result<(), String> {
    let mut app = start_probe::<PopulatedProbe>(390.0, 844.0);
    app.wait_for("Spanish")?;
    app.wait_for("id:heatmap-2026-11-12")?;

    let content = app
        .screen()
        .layout("id:dashboard-content")?
        .ok_or("missing dashboard-content")?;
    assert!(
        content.bounds.size.width.0 <= 390.0,
        "dashboard-content overflowed 390pt: {:?}",
        content.bounds
    );

    let stats = app
        .screen()
        .layout("id:todays-stats")?
        .ok_or("missing todays-stats")?;
    assert!(
        stats.bounds.size.width.0 <= 390.0,
        "todays-stats overflowed 390pt: {:?}",
        stats.bounds
    );

    let reviewed = app
        .screen()
        .layout("text:Reviewed today")?
        .ok_or("missing Reviewed today")?;
    let streak = app
        .screen()
        .layout("text:Current streak")?
        .ok_or("missing Current streak")?;
    assert!(
        streak.bounds.origin.y.0 > reviewed.bounds.origin.y.0,
        "expected stat cards to wrap at 390pt: reviewed={:?}, streak={:?}",
        reviewed.bounds,
        streak.bounds
    );
    for label in [
        "text:Reviewed today",
        "text:Due today",
        "text:New available",
        "text:Current streak",
    ] {
        let layout = app
            .screen()
            .layout(label)?
            .ok_or_else(|| format!("missing {label}"))?;
        assert!(
            layout.bounds.origin.x.0 >= 0.0
                && layout.bounds.origin.x.0 + layout.bounds.size.width.0 <= 390.0,
            "{label} exceeded 390pt viewport: {:?}",
            layout.bounds
        );
    }

    let scroll_wrap = app
        .screen()
        .layout("id:heatmap-scroll")?
        .ok_or("missing heatmap-scroll")?;
    assert!(
        scroll_wrap.bounds.size.width.0 <= 390.0 && scroll_wrap.bounds.size.height.0 > 0.0,
        "heatmap-scroll unexpected bounds at 390pt: {:?}",
        scroll_wrap.bounds
    );
    let heatmap_grid = app
        .screen()
        .layout("id:heatmap-grid")?
        .ok_or("missing heatmap-grid")?;
    assert!(
        heatmap_grid.bounds.size.width.0 > 390.0,
        "expected heatmap-grid to keep full width inside horizontal scroll: {:?}",
        heatmap_grid.bounds
    );

    let deck_grid = app
        .screen()
        .layout("id:deck-progress-grid")?
        .ok_or("missing deck-progress-grid")?;
    assert!(
        deck_grid.bounds.size.width.0 <= 390.0,
        "deck-progress-grid overflowed 390pt: {:?}",
        deck_grid.bounds
    );
    Ok(())
}

#[component]
fn NewAndEmptyDecksProbe() -> impl IntoElement {
    let now_ms = utc_noon_ms(2026, 11, 12);
    let mut snapshot = Snapshot::default();
    snapshot.decks = vec![
        deck(1, None, "French", false),
        deck(2, None, "Empty", false),
        deck(3, None, "Notes", false),
    ];
    snapshot.cards = vec![
        card(10, 1, 2, 1, None, false, None),
        card(11, 3, 0, 0, None, false, None),
    ];
    render_probe(snapshot, Vec::new(), None, 2026, now_ms)
}

#[test]
fn deck_review_launches_new_queue_when_only_new_cards_exist_and_disables_empty_deck()
-> Result<(), String> {
    let mut app = start_probe::<NewAndEmptyDecksProbe>(1280.0, 800.0);
    app.wait_for("French")?;
    assert!(app.screen().shows("1/2 learned"));
    assert!(app.screen().shows("Empty"));
    assert!(app.screen().shows("1 note"));
    assert!(!app.screen().matches("role:button[Review Empty]")?);
    assert!(!app.screen().matches("role:button[Review Notes]")?);
    assert!(!app.screen().matches("label:Empty progress")?);
    assert!(!app.screen().matches("label:Notes progress")?);
    assert!(app.screen().enabled("role:button[Review French]")?);
    app.press("role:button[Review French]")?;
    app.wait_for("actions=ReviewDeck { id: 1, queue: New }")?;
    Ok(())
}

#[component]
fn NewCappedDeckProbe() -> impl IntoElement {
    let now_ms = utc_noon_ms(2026, 11, 12);
    let mut snapshot = Snapshot::default();
    snapshot.decks = vec![deck(1, None, "French", false)];
    snapshot.cards = vec![card(10, 1, 2, 1, None, false, None)];
    render_probe(snapshot, Vec::new(), Some(0), 2026, now_ms)
}

#[test]
fn deck_review_button_is_disabled_when_due_is_zero_and_new_available_is_zero() -> Result<(), String>
{
    let mut app = start_probe::<NewCappedDeckProbe>(1280.0, 800.0);
    app.wait_for("French")?;
    assert!(!app.screen().shows("1 new"), "none are left today");
    assert!(!app.screen().enabled("role:button[Review French]")?);
    assert!(app.press("role:button[Review French]").is_err());
    assert!(app.screen().matches("text:/^actions=$/")?);
    Ok(())
}

#[component]
fn ZeroDueThreeNewProbe() -> impl IntoElement {
    let now_ms = utc_noon_ms(2026, 11, 12);
    let mut snapshot = Snapshot::default();
    snapshot.decks = vec![deck(1, None, "French", false)];
    snapshot.cards = vec![card(10, 1, 3, 3, None, false, None)];
    view()
        .flex_1()
        .child(render_probe(snapshot, Vec::new(), Some(3), 2026, now_ms))
        .child(text("ref-inverted-fg").text_color(typr::ui::tokens::inverted_foreground))
        .child(text("ref-disabled-fg").text_color(typr::ui::tokens::disabled_foreground))
}

#[test]
fn dashboard_promotes_study_new_when_nothing_due() -> Result<(), String> {
    let mut app = start_probe::<ZeroDueThreeNewProbe>(1280.0, 800.0);
    app.wait_for("role:button[Study new]")?;
    app.wait_for("text:ref-inverted-fg")?;
    app.wait_for("text:ref-disabled-fg")?;

    assert!(!app.screen().enabled("role:button[Review]")?);
    assert!(app.screen().enabled("role:button[Study new]")?);

    let ref_inverted_fg = app.screen().span_style("text:ref-inverted-fg")?.color.0;
    let ref_disabled_fg = app.screen().span_style("text:ref-disabled-fg")?.color.0;
    let study_new_fg = app
        .screen()
        .span_style("role:button[Study new] >> text:Study new")?
        .color
        .0;
    let review_fg = app
        .screen()
        .span_style("role:button[Review] >> text:Review")?
        .color
        .0;

    assert_eq!(
        study_new_fg, ref_inverted_fg,
        "Study new should resolve to inverted_foreground when due_today == 0 and new_available > 0"
    );
    assert_eq!(
        review_fg, ref_disabled_fg,
        "disabled Review should resolve to disabled_foreground"
    );
    Ok(())
}

#[test]
fn snapped_heatmap_width_avoids_partial_cells_and_clipped_month_labels() {
    let heatmap = build_year_heatmap(2026, &[]);
    assert_eq!(heatmap.weeks.len(), 53);

    // Wide viewport (e.g. 1440x900) fits all 53 weeks (740pt) -> None.
    assert_eq!(
        snapped_heatmap_width(900.0, heatmap.weeks.len(), &heatmap.months),
        None
    );
    assert_eq!(
        snapped_heatmap_width(f32::NAN, heatmap.weeks.len(), &heatmap.months),
        None
    );
    assert_eq!(
        snapped_heatmap_width(f32::INFINITY, heatmap.weeks.len(), &heatmap.months),
        None
    );
    assert_eq!(
        snapped_heatmap_width(-1.0, heatmap.weeks.len(), &heatmap.months),
        None
    );

    // Narrow 400pt pane width (e.g. 720x520 with sidebar):
    // 28 * 14 - 2 = 390pt puts Jul (col 26 -> 364pt) within 28pt of right edge (26pt),
    // so it snaps back before Jul to 26 * 14 - 2 = 362pt.
    let snapped = snapped_heatmap_width(400.0, heatmap.weeks.len(), &heatmap.months)
        .expect("narrow width should snap");
    assert!(snapped <= 400.0, "snapped width {snapped} exceeded 400pt");
    assert!(
        ((snapped + 2.0) % 14.0).abs() < 0.01,
        "snapped width {snapped} does not end on a whole column boundary (n * 14 - 2)"
    );
    assert_eq!(snapped, 362.0);
    for marker in &heatmap.months {
        let start_x = marker.col as f32 * 14.0;
        if start_x < snapped {
            assert!(
                snapped - start_x >= 28.0,
                "month {:?} at x={start_x} would clip within 28pt of snapped edge {snapped}",
                marker.label
            );
        }
    }
}

#[test]
fn narrow_720x520_heatmap_keeps_weekday_gutter_fixed_and_snaps_scroll_viewport()
-> Result<(), String> {
    for (vp_w, vp_h) in [(720.0_f32, 520.0_f32), (470.0, 520.0)] {
        let mut app = start_probe::<PopulatedProbe>(vp_w, vp_h);
        app.wait_for("Spanish")?;
        app.wait_for("id:heatmap-2026-11-12")?;
        app.wait_for("text:Mon")?;

        let scroll_wrap = app
            .screen()
            .layout("id:heatmap-scroll")?
            .ok_or("missing heatmap-scroll")?;
        let heatmap_grid = app
            .screen()
            .layout("id:heatmap-grid")?
            .ok_or("missing heatmap-grid")?;
        let mon = app
            .screen()
            .layout("text:Mon")?
            .ok_or("missing Mon label")?;
        let wed = app
            .screen()
            .layout("text:Wed")?
            .ok_or("missing Wed label")?;
        let fri = app
            .screen()
            .layout("text:Fri")?
            .ok_or("missing Fri label")?;

        // Weekday gutter sits outside and strictly to the left of heatmap-scroll.
        for (name, day) in [("Mon", mon), ("Wed", wed), ("Fri", fri)] {
            assert!(
                day.bounds.origin.x.0 + day.bounds.size.width.0 <= scroll_wrap.bounds.origin.x.0,
                "{name} ({:?}) overlapped or sat inside heatmap-scroll ({:?}) at {vp_w}x{vp_h}",
                day.bounds,
                scroll_wrap.bounds
            );
        }

        // Scroll viewport snaps to whole column boundary (n * 14 - 2), keeping all 53 weeks scrollable.
        let scroll_w = scroll_wrap.bounds.size.width.0;
        assert!(
            scroll_w < 740.0,
            "expected snapped scroll width < 740pt at {vp_w}x{vp_h}, got {scroll_w}"
        );
        assert!(
            ((scroll_w + 2.0) % 14.0).abs() < 0.5,
            "heatmap-scroll width {scroll_w} at {vp_w}x{vp_h} is not snapped to n * 14 - 2"
        );
        let heatmap = build_year_heatmap(2026, &[]);
        for marker in &heatmap.months {
            let start_x = marker.col as f32 * 14.0;
            if start_x < scroll_w {
                assert!(
                    scroll_w - start_x >= 28.0,
                    "month {:?} at x={start_x} clipped within 28pt of scroll_w={scroll_w} at {vp_w}x{vp_h}",
                    marker.label
                );
            }
        }
        assert!(
            heatmap_grid.bounds.size.width.0 >= 738.0,
            "heatmap-grid lost full 53-week scrollable width: {:?}",
            heatmap_grid.bounds
        );

        // Zero clipping/overflow for stats and deck grid.
        for id in [
            "id:dashboard-content",
            "id:todays-stats",
            "id:deck-progress-grid",
        ] {
            let layout = app
                .screen()
                .layout(id)?
                .ok_or_else(|| format!("missing {id}"))?;
            assert!(
                layout.bounds.origin.x.0 >= 0.0
                    && layout.bounds.origin.x.0 + layout.bounds.size.width.0 <= vp_w,
                "{id} overflowed {vp_w}x{vp_h}: {:?}",
                layout.bounds
            );
        }
    }
    Ok(())
}

#[test]
fn heatmap_cell_metrics_keeps_compact_pitch_when_narrow_and_expands_to_fill_wide() {
    assert_eq!(heatmap_cell_metrics(0.0, 53), (12.0, 2.0));
    assert_eq!(heatmap_cell_metrics(400.0, 53), (12.0, 2.0));
    assert_eq!(heatmap_cell_metrics(f32::NAN, 53), (12.0, 2.0));
    assert_eq!(heatmap_cell_metrics(800.0, 0), (12.0, 2.0));

    let (cell, gap) = heatmap_cell_metrics(844.0, 53);
    assert_eq!(gap, 3.0);
    assert!((12.0..=15.0).contains(&cell), "unexpected cell={cell}");
    let total = 53.0 * cell + 52.0 * gap;
    assert!(
        (840.0..=844.5).contains(&total),
        "expected expanded 53-week grid to fill ~844pt cleanly, got {total}"
    );
}

#[component]
fn FourDecksProbe() -> impl IntoElement {
    let now_ms = utc_noon_ms(2026, 11, 12);
    let mut snapshot = Snapshot::default();
    snapshot.decks = vec![
        deck(1, None, "Alpha", false),
        deck(2, None, "Beta", false),
        deck(3, None, "Gamma", false),
        deck(4, None, "Delta", false),
    ];
    snapshot.cards = vec![
        card(10, 1, 2, 1, Some(now_ms - 1000), false, None),
        card(11, 4, 2, 0, None, false, None),
    ];
    render_probe(snapshot, Vec::new(), Some(2), 2026, now_ms)
}

#[test]
fn four_deck_grid_keeps_orphan_card_same_width_as_first_row() -> Result<(), String> {
    let mut app = start_probe::<FourDecksProbe>(1280.0, 800.0);
    app.wait_for("role:button[Open Gamma]")?;
    let alpha = app
        .screen()
        .layout("role:button[Open Alpha]")?
        .ok_or("missing Open Alpha")?
        .bounds;
    let gamma = app
        .screen()
        .layout("role:button[Open Gamma]")?
        .ok_or("missing Open Gamma")?
        .bounds;
    assert!(
        (alpha.size.width.0 - gamma.size.width.0).abs() <= 1.0,
        "expected 4th deck card ({gamma:?}) to match first row width ({alpha:?})"
    );
    assert!(
        (alpha.origin.x.0 - gamma.origin.x.0).abs() <= 1.0,
        "expected 4th deck card ({gamma:?}) to align with column 1 ({alpha:?})"
    );
    assert!(
        gamma.origin.y.0 > alpha.origin.y.0,
        "expected 4th deck card ({gamma:?}) on second row below ({alpha:?})"
    );
    Ok(())
}

/// Left and right edges of `id`, in window points.
fn edges(app: &Headless, id: &str) -> Result<(f32, f32), String> {
    let bounds = app
        .screen()
        .layout(id)?
        .ok_or_else(|| format!("missing {id}"))?
        .bounds;
    Ok((bounds.origin.x.0, bounds.origin.x.0 + bounds.size.width.0))
}

fn assert_last_column(app: &Headless, date: &str) -> Result<(), String> {
    let (_, view_right) = edges(app, "id:heatmap-scroll")?;
    let (_, cell_right) = edges(app, &format!("id:heatmap-{date}"))?;
    assert!(
        (view_right - cell_right).abs() < 0.5,
        "{date} ends at {cell_right}, the viewport at {view_right}"
    );
    Ok(())
}

#[test]
fn a_narrow_heatmap_shows_the_current_week() -> Result<(), String> {
    let mut app = start_probe::<PopulatedProbe>(720.0, 520.0);
    app.wait_for("id:heatmap-2026-11-12")?;
    assert_last_column(&app, "2026-11-12")?;

    // A past year opens at its end.
    app.press("label:Activity year")?;
    app.wait_for("role:option[2025]")?;
    app.press("role:option[2025]")?;
    app.wait_for("id:heatmap-2025-12-31")?;
    assert_last_column(&app, "2025-12-31")
}

#[test]
fn earlier_weeks_can_be_scrolled_to() -> Result<(), String> {
    let mut app = start_probe::<PopulatedProbe>(720.0, 520.0);
    app.wait_for("id:heatmap-2026-11-12")?;
    app.scroll("id:heatmap-scroll", px(-1000.0))?;
    let (view_left, _) = edges(&app, "id:heatmap-scroll")?;
    let (cell_left, _) = edges(&app, "id:heatmap-2026-01-01")?;
    assert!(
        (cell_left - view_left).abs() < 0.5,
        "January starts at {cell_left}, the viewport at {view_left}"
    );

    // Where every week fits there is nothing to scroll.
    let mut wide = start_probe::<PopulatedProbe>(1280.0, 800.0);
    wide.wait_for("id:heatmap-2026-11-12")?;
    assert!(wide.scroll("id:heatmap-scroll", px(-1000.0)).is_err());
    assert!(wide.scroll("id:heatmap-scroll", px(1000.0)).is_err());
    Ok(())
}

#[test]
fn a_deck_card_shows_no_more_new_than_is_left_today() -> Result<(), String> {
    #[component]
    fn OneLeft() -> impl IntoElement {
        let now_ms = utc_noon_ms(2026, 11, 12);
        let mut snapshot = Snapshot::default();
        snapshot.decks = vec![deck(1, None, "Spanish", false)];
        snapshot.cards = vec![
            card(10, 1, 1, 1, None, false, None),
            card(11, 1, 1, 1, None, false, None),
        ];
        render_probe(snapshot, Vec::new(), Some(1), 2026, now_ms)
    }
    let mut app = start_probe::<OneLeft>(1100.0, 900.0);
    app.wait_for("text:1 new")?;
    assert!(!app.screen().shows("2 new"));
    Ok(())
}

/// A dashboard whose clock moves a minute with each minute of the app's, and whose one card comes
/// due at the first.
#[component]
fn DueAtTheNextMinute() -> impl IntoElement {
    let start = utc_noon_ms(2026, 11, 12);
    let mut snapshot = Snapshot::default();
    snapshot.decks = vec![deck(1, None, "Spanish", false)];
    snapshot.cards = vec![card(10, 1, 1, 0, Some(start + 30_000), false, None)];
    typr::ui::tokens::install();
    let now = signal(start);
    set_interval(std::time::Duration::from_secs(60), move || {
        now.update(|ms| *ms += 60_000);
    });
    view().flex_1().child(dashboard(
        signal(snapshot),
        signal(Vec::new()),
        signal(Some(0)),
        signal(2026),
        computed(|| false),
        move || now.get(),
        0,
        |_| {},
    ))
}

fn start_ticking() -> Result<Headless, String> {
    let mut config = EngineConfig::new(Root::of::<DueAtTheNextMinute>());
    config.viewport = Size::new(px(720.0), px(700.0));
    config.clock = nsh_engine::Clock::manual(std::time::SystemTime::UNIX_EPOCH);
    let mut app = Headless::start(config).map_err(|e| e.to_string())?;
    app.wait_for("id:heatmap-2026-11-12")?;
    Ok(app)
}

#[test]
fn a_card_coming_due_keeps_the_heatmap_where_it_was_scrolled() -> Result<(), String> {
    let mut app = start_ticking()?;
    app.scroll("id:heatmap-scroll", px(-1000.0))?;
    let gap = |app: &Headless| -> Result<f32, String> {
        Ok(edges(app, "id:heatmap-2026-01-01")?.0 - edges(app, "id:heatmap-scroll")?.0)
    };
    let before = gap(&app)?;
    app.fast_forward(std::time::Duration::from_secs(61))?;
    app.wait_for("1 due")?;
    assert_eq!(gap(&app)?, before);
    Ok(())
}

#[test]
fn a_card_coming_due_leaves_the_year_menu_open() -> Result<(), String> {
    let mut app = start_ticking()?;
    app.press("label:Activity year")?;
    app.wait_for("role:option[2026]")?;
    app.fast_forward(std::time::Duration::from_secs(61))?;
    app.wait_for("1 due")?;
    assert!(app.screen().matches("role:option[2026]")?);
    Ok(())
}

/// Today is in the week that starts December, so its label sits in the narrow view's last column.
#[component]
fn DecemberProbe() -> impl IntoElement {
    let snapshot = Snapshot::default();
    render_probe(snapshot, Vec::new(), None, 2026, utc_noon_ms(2026, 12, 2))
}

#[test]
fn a_month_label_in_the_last_visible_week_is_not_cut_off() -> Result<(), String> {
    let mut app = start_probe::<DecemberProbe>(720.0, 520.0);
    app.wait_for("id:heatmap-2026-12-02")?;
    app.settle();
    let at = |selector: &str| -> Result<_, String> {
        Ok(app.screen().layout(selector)?.ok_or("missing")?.bounds)
    };
    let (view, label) = (at("id:heatmap-scroll")?, at("text:Dec")?);
    assert!(
        label.origin.x.0 + label.size.width.0 <= view.origin.x.0 + view.size.width.0 + 0.5,
        "Dec at {label:?} runs past the view {view:?}"
    );
    Ok(())
}

/// The view opens at today, so the week before its first one can hold a month label that would
/// reach in from the left edge.
#[test]
fn no_month_label_is_cut_at_the_left_edge_of_a_narrow_view() -> Result<(), String> {
    for step in 0..12 {
        let width = 640.0 + 14.0 * step as f32;
        let mut app = start_probe::<DecemberProbe>(width, 520.0);
        app.wait_for("id:heatmap-2026-12-02")?;
        app.settle();
        let view = app
            .screen()
            .layout("id:heatmap-scroll")?
            .ok_or("missing heatmap-scroll")?
            .bounds;
        let heatmap = build_year_heatmap(2026, &[]);
        for marker in &heatmap.months {
            let Some(label) = app.screen().layout(&format!("text:{}", marker.label))? else {
                continue;
            };
            let (from, to) = (
                label.bounds.origin.x.0,
                label.bounds.origin.x.0 + label.bounds.size.width.0,
            );
            assert!(
                from >= view.origin.x.0 - 0.5 || to <= view.origin.x.0 + 0.5,
                "{} at {from}..{to} is cut by the left edge {} at width {width}",
                marker.label,
                view.origin.x.0
            );
        }
    }
    Ok(())
}
