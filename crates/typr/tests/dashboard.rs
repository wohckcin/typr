//! Dashboard pure data model, summary stats, active streak, deck mastery progress, and
//! 53/54-week calendar heatmap math.

use typr::pages::dashboard::{
    DashboardAction, DashboardStats, DeckProgress, HeatmapCell, MonthMarker, YearHeatmap,
    available_years, build_year_heatmap, compute_deck_progress, compute_stats, current_study_year,
    intensity_level,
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
                learned: 0,
                total_prompts: 0,
                mastery_pct: 0.0,
            },
            DeckProgress {
                id: 1,
                name: "Parent".to_owned(),
                due: 1,
                new_cards: 1,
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
        DashboardAction::ReviewDeck {
            id: 1,
            queue: Queue::Due,
        },
        DashboardAction::OpenDeck(1),
        DashboardAction::SelectYear(2026),
    ];
}
