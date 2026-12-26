//! Dashboard domain model and NSH view: today's stats, active streak, 53/54-week activity
//! heatmap grid, and per-deck subtree mastery progress.

use std::collections::{BTreeSet, HashMap, HashSet};

use nsh_core::prelude::*;
use time::{Date, Duration, Month, OffsetDateTime};
use typr_core::library::{Inbox, inbox_cards};
use typr_core::model::{DayActivity, Id, Snapshot};
use typr_core::session::Queue;
use typr_core::time::{DAY_MS, study_day};

use crate::keymap::{Command, Surface};
use crate::pages::study::hint_label;
use crate::ui::{
    button::{Variant, button, tile},
    motion,
    progress::{ProgressTone, empty_progress_track, progress},
    select::{SelectItem, select},
    size::Size,
    status::{BadgeTone, badge, empty},
    surface::{interactive_card, surface},
    tokens,
    tooltip::tooltip,
    typography::TypographyExt,
};

/// Summary metrics shown in Today's stats strip.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DashboardStats {
    pub reviewed_today: u32,
    pub recall_pct: Option<u8>,
    pub due_today: usize,
    pub new_available: usize,
    pub streak_days: u32,
    pub reviews_30d: u32,
}

/// Subtree progress and study queue counts for a top-level live deck.
#[derive(Clone, Debug, PartialEq)]
pub struct DeckProgress {
    pub id: Id,
    pub name: String,
    pub due: usize,
    pub new_cards: usize,
    pub total_cards: usize,
    pub learned: u32,
    pub total_prompts: u32,
    pub mastery_pct: f32,
}

/// One cell of the Sunday-aligned activity heatmap grid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeatmapCell {
    pub date: Option<String>,
    pub reviews: u32,
    pub level: u8,
    pub tooltip: Option<String>,
}

impl HeatmapCell {
    fn empty() -> Self {
        Self {
            date: None,
            reviews: 0,
            level: 0,
            tooltip: None,
        }
    }
}

/// Column index and 3-letter label for the start of a calendar month.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MonthMarker {
    pub col: usize,
    pub label: &'static str,
}

/// One calendar year of Sunday-aligned activity weeks and month markers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct YearHeatmap {
    pub year: i32,
    pub total_reviews: u32,
    pub weeks: Vec<[HeatmapCell; 7]>,
    pub months: Vec<MonthMarker>,
}

/// User actions emitted by the Dashboard view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DashboardAction {
    ReviewDue,
    StudyNew,
    NewCard,
    ReviewDeck { id: Id, queue: Queue },
    OpenDeck(Id),
    SelectYear(i32),
}

/// Maps a day's review count into the 5-level Mochi activity intensity scale (`0..=4`).
pub fn intensity_level(reviews: u32) -> u8 {
    match reviews {
        0 => 0,
        1..=5 => 1,
        6..=15 => 2,
        16..=30 => 3,
        _ => 4,
    }
}

/// Computes `(cell_size, cell_gap)` for a `week_count`-column heatmap inside `available_width`.
/// Returns the compact `(12.0, 2.0)` pitch when narrow so [`snapped_heatmap_width`] continues to
/// snap cleanly; expands evenly up to `15pt` cells with a `3pt` gap once the full year fits.
pub fn heatmap_cell_metrics(available_width: f32, week_count: usize) -> (f32, f32) {
    let min_full_width = (week_count as f32) * 14.0 - 2.0;
    if week_count == 0 || !available_width.is_finite() || available_width < min_full_width {
        return (12.0, 2.0);
    }
    let gap = 3.0_f32;
    let total_gaps = week_count.saturating_sub(1) as f32 * gap;
    let cell = ((available_width - total_gaps) / week_count as f32).clamp(12.0, 15.0);
    (cell, gap)
}

/// Snaps a narrow heatmap scroll viewport down to whole `14pt` week-column boundaries
/// (`n * 14 - 2`), pulling back before any [`MonthMarker`] whose `col * 14` starts within
/// `28pt` of the right edge so neither cells nor month labels clip mid-glyph. Returns `None` when
/// all `week_count` columns fit inside `available_width`.
pub fn snapped_heatmap_width(
    available_width: f32,
    week_count: usize,
    months: &[MonthMarker],
) -> Option<f32> {
    if week_count == 0 || !available_width.is_finite() || available_width < 12.0 {
        return None;
    }
    let full_width = (week_count as f32) * 14.0 - 2.0;
    if available_width >= full_width {
        return None;
    }
    // `available_width` is finite, >= 12.0, and < full_width, so the floored column count fits in `1..=week_count`.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let mut cols = (((available_width + 2.0) / 14.0).floor() as usize).clamp(1, week_count);
    loop {
        let right_edge = (cols as f32) * 14.0 - 2.0;
        if let Some(clipping) = months
            .iter()
            .filter(|marker| marker.col > 0 && marker.col < cols)
            .find(|marker| right_edge - (marker.col as f32) * 14.0 < 28.0)
        {
            cols = clipping.col;
        } else {
            return Some(right_edge);
        }
    }
}

/// Calendar year of the active study day at `(now_ms, offset_ms)`.
pub fn current_study_year(now_ms: i64, offset_ms: i64) -> i32 {
    let today_epoch_ms = study_day(now_ms, offset_ms) * DAY_MS;
    day_to_date(today_epoch_ms).map_or(1970, Date::year)
}

/// Distinct years present in `activity` plus `current_year`, sorted newest first.
pub fn available_years(activity: &[DayActivity], current_year: i32) -> Vec<i32> {
    let mut years = BTreeSet::from([current_year]);
    for entry in activity {
        if let Some(date) = day_to_date(entry.day_epoch_ms) {
            years.insert(date.year());
        }
    }
    years.into_iter().rev().collect()
}

/// Computes Today's stats, recall percentage, active streak, and 30-day review count.
pub fn compute_stats(
    snapshot: &Snapshot,
    activity: &[DayActivity],
    new_available: usize,
    now_ms: i64,
    offset_ms: i64,
) -> DashboardStats {
    let today_idx = study_day(now_ms, offset_ms);
    let window_start = today_idx - 29;

    let mut reviewed_today: u32 = 0;
    let mut lapses_today: u32 = 0;
    let mut reviews_30d: u32 = 0;
    let mut active_days = HashSet::new();

    for entry in activity {
        let day_idx = entry.day_epoch_ms.div_euclid(DAY_MS);
        if day_idx == today_idx {
            reviewed_today = reviewed_today.saturating_add(entry.reviews);
            lapses_today = lapses_today.saturating_add(entry.lapses);
        }
        if (window_start..=today_idx).contains(&day_idx) {
            reviews_30d = reviews_30d.saturating_add(entry.reviews);
        }
        if entry.reviews > 0 {
            active_days.insert(day_idx);
        }
    }

    let recall_pct = (reviewed_today > 0).then(|| {
        let remembered = u64::from(reviewed_today.saturating_sub(lapses_today));
        let reviewed = u64::from(reviewed_today);
        let rounded = (remembered * 100 + reviewed / 2) / reviewed;
        u8::try_from(rounded).unwrap_or(100)
    });

    // Keep an unbroken streak alive today before the user finishes their first review.
    let mut streak_days = 0;
    let anchor = if active_days.contains(&today_idx) {
        Some(today_idx)
    } else if active_days.contains(&(today_idx - 1)) {
        Some(today_idx - 1)
    } else {
        None
    };
    if let Some(mut cursor) = anchor {
        while active_days.contains(&cursor) {
            streak_days += 1;
            cursor -= 1;
        }
    }

    let due_today = inbox_cards(snapshot, now_ms, Inbox::Due).len();

    DashboardStats {
        reviewed_today,
        recall_pct,
        due_today,
        new_available,
        streak_days,
        reviews_30d,
    }
}

/// Aggregates due/new queues and prompt mastery across each top-level live deck's live subtree.
pub fn compute_deck_progress(snapshot: &Snapshot, now_ms: i64) -> Vec<DeckProgress> {
    let shut = archived_deck_ids(snapshot);
    let mut progress: Vec<DeckProgress> = snapshot
        .decks
        .iter()
        .filter(|deck| deck.parent.is_none() && !deck.archived)
        .map(|deck| {
            let live_subtree: HashSet<Id> = snapshot
                .subtree(Some(deck.id))
                .into_iter()
                .filter(|id| !shut.contains(id))
                .collect();

            let mut due = 0usize;
            let mut new_cards = 0usize;
            let mut total_cards = 0usize;
            let mut learned = 0u32;
            let mut total_prompts = 0u32;

            for card in &snapshot.cards {
                if card.archived || card.trashed_at.is_some() || !live_subtree.contains(&card.deck)
                {
                    continue;
                }
                total_cards += 1;
                if card.prompts == 0 {
                    continue;
                }
                total_prompts = total_prompts.saturating_add(card.prompts);
                learned = learned.saturating_add(card.prompts.saturating_sub(card.unscheduled));
                if card.due_at.is_some_and(|at| at <= now_ms) {
                    due += 1;
                }
                if card.unscheduled > 0 {
                    new_cards += 1;
                }
            }

            let mastery_pct = if total_prompts == 0 {
                0.0
            } else {
                (learned as f32 / total_prompts as f32) * 100.0
            };

            DeckProgress {
                id: deck.id,
                name: deck.name.clone(),
                due,
                new_cards,
                total_cards,
                learned,
                total_prompts,
                mastery_pct,
            }
        })
        .collect();

    progress.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
    progress
}

/// Builds a Sunday-aligned 53- or 54-column calendar heatmap for `year`.
pub fn build_year_heatmap(year: i32, activity: &[DayActivity]) -> YearHeatmap {
    let Ok(jan1) = Date::from_calendar_date(year, Month::January, 1) else {
        return YearHeatmap {
            year,
            total_reviews: 0,
            weeks: Vec::new(),
            months: Vec::new(),
        };
    };

    let mut by_date: HashMap<Date, u32> = HashMap::new();
    let mut total_reviews: u32 = 0;
    for entry in activity {
        let Some(date) = day_to_date(entry.day_epoch_ms) else {
            continue;
        };
        if date.year() == year {
            let count = by_date.entry(date).or_insert(0);
            *count = count.saturating_add(entry.reviews);
            total_reviews = total_reviews.saturating_add(entry.reviews);
        }
    }

    let days_in_year = usize::from(time::util::days_in_year(year));
    let start_offset = usize::from(jan1.weekday().number_days_from_sunday());
    let week_count = ((start_offset + days_in_year - 1) / 7) + 1;

    let mut weeks: Vec<[HeatmapCell; 7]> = (0..week_count)
        .map(|_| std::array::from_fn(|_| HeatmapCell::empty()))
        .collect();
    let mut months = Vec::with_capacity(12);

    for day_offset in 0..days_in_year {
        let Some(date) = jan1.checked_add(Duration::days(day_offset as i64)) else {
            break;
        };
        let slot = start_offset + day_offset;
        let col = slot / 7;
        let row = slot % 7;
        let month = month_label(date.month());

        if date.day() == 1 {
            months.push(MonthMarker { col, label: month });
        }

        let reviews = by_date.get(&date).copied().unwrap_or(0);
        let level = intensity_level(reviews);
        let unit = if reviews == 1 { "review" } else { "reviews" };
        let tooltip = format!(
            "{reviews} {unit} on {month} {}, {}",
            date.day(),
            date.year()
        );
        let date_str = format!(
            "{:04}-{:02}-{:02}",
            date.year(),
            u8::from(date.month()),
            date.day()
        );

        weeks[col][row] = HeatmapCell {
            date: Some(date_str),
            reviews,
            level,
            tooltip: Some(tooltip),
        };
    }

    YearHeatmap {
        year,
        total_reviews,
        weeks,
        months,
    }
}

/// Converts a study-day anchor (`day_idx * DAY_MS`, UTC midnight) to its calendar `Date`.
fn day_to_date(day_epoch_ms: i64) -> Option<Date> {
    OffsetDateTime::from_unix_timestamp(day_epoch_ms.div_euclid(1000))
        .ok()
        .map(OffsetDateTime::date)
}

fn weekday_label(weekday: time::Weekday) -> &'static str {
    match weekday {
        time::Weekday::Monday => "Mon",
        time::Weekday::Tuesday => "Tue",
        time::Weekday::Wednesday => "Wed",
        time::Weekday::Thursday => "Thu",
        time::Weekday::Friday => "Fri",
        time::Weekday::Saturday => "Sat",
        time::Weekday::Sunday => "Sun",
    }
}

fn format_iso_date(date: Date) -> String {
    format!(
        "{:04}-{:02}-{:02}",
        date.year(),
        u8::from(date.month()),
        date.day()
    )
}

fn format_header_date(date: Date) -> String {
    format!(
        "{}, {} {}",
        weekday_label(date.weekday()),
        month_label(date.month()),
        date.day()
    )
}

fn month_label(month: Month) -> &'static str {
    match month {
        Month::January => "Jan",
        Month::February => "Feb",
        Month::March => "Mar",
        Month::April => "Apr",
        Month::May => "May",
        Month::June => "Jun",
        Month::July => "Jul",
        Month::August => "Aug",
        Month::September => "Sep",
        Month::October => "Oct",
        Month::November => "Nov",
        Month::December => "Dec",
    }
}

fn archived_deck_ids(snapshot: &Snapshot) -> HashSet<Id> {
    let parents: HashMap<Id, Option<Id>> =
        snapshot.decks.iter().map(|d| (d.id, d.parent)).collect();
    let archived: HashSet<Id> = snapshot
        .decks
        .iter()
        .filter(|d| d.archived)
        .map(|d| d.id)
        .collect();
    snapshot
        .decks
        .iter()
        .filter(|deck| {
            let mut current = Some(deck.id);
            let mut seen = HashSet::new();
            while let Some(id) = current {
                if archived.contains(&id) {
                    return true;
                }
                if !seen.insert(id) {
                    return false;
                }
                current = parents.get(&id).copied().flatten();
            }
            false
        })
        .map(|d| d.id)
        .collect()
}

/// Renders the Home Dashboard: page header, Today's stats strip, year activity heatmap, and
/// equal-column deck progress grid.
#[allow(clippy::too_many_arguments)]
pub fn dashboard(
    snapshot: Signal<Snapshot>,
    activity: Signal<Vec<DayActivity>>,
    new_available: Signal<Option<usize>>,
    year: Signal<i32>,
    closed: Memo<bool>,
    now_ms: impl Fn() -> i64 + Clone + 'static,
    offset_ms: i64,
    on_action: impl Fn(DashboardAction) + Clone + 'static,
) -> impl IntoElement {
    let heatmap_avail_width = signal(None::<f32>);
    let deck_grid_width = signal(None::<f32>);

    // What the page draws from the library and the clock, one memo per section: a number that moves
    // rebuilds only the sections that show it, so the heatmap keeps its scroll and its year menu.
    let today = computed({
        let now_ms = now_ms.clone();
        move || {
            let now = now_ms();
            (
                study_day(now, offset_ms),
                current_study_year(now, offset_ms),
            )
        }
    });
    let stats = computed({
        let now_ms = now_ms.clone();
        move || {
            let now = now_ms();
            activity.with(|act| {
                snapshot.with(|snap| {
                    let avail = new_available.get().unwrap_or_else(|| {
                        inbox_cards(snap, now, Inbox::New)
                            .len()
                            .min(snap.settings.new_per_day as usize)
                    });
                    compute_stats(snap, act, avail, now, offset_ms)
                })
            })
        }
    });
    let decks = computed(move || {
        let now = now_ms();
        snapshot.with(|snap| compute_deck_progress(snap, now))
    });
    let new_left = computed(move || stats.with(|s| s.new_available));
    let empty_first_run = computed(move || {
        !closed.get()
            && stats.with(|s| s.due_today == 0 && s.new_available == 0 && s.reviewed_today == 0)
    });

    let on_header = on_action.clone();
    let page_header = dynamic(move || {
        let header_date = day_to_date(today.get().0 * DAY_MS)
            .map(format_header_date)
            .unwrap_or_default();
        let is_closed = closed.get();
        let on_new_card = on_header.clone();
        let new_card_chord = hint_label(Surface::Library, Command::NewCard).map(SharedString::from);
        view()
            .w_full()
            .flex_row()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                text("Home")
                    .role_page_title()
                    .text_color(tokens::foreground),
            )
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .child(
                        text(header_date)
                            .role_body()
                            .role_numeric()
                            .text_color(tokens::muted_foreground),
                    )
                    .child(
                        button()
                            .variant(if empty_first_run.get() {
                                Variant::Inverted
                            } else {
                                Variant::Default
                            })
                            .size(Size::Sm)
                            .label("New card")
                            .tooltip(tooltip().label("New card").chord(new_card_chord))
                            .disabled(is_closed)
                            .on_press(move || on_new_card(DashboardAction::NewCard)),
                    ),
            )
            .into_element()
    });

    let on_stats = on_action.clone();
    let todays_stats = dynamic(move || {
        stats.with(|s| stats_strip(s, closed.get(), on_stats.clone()).into_element())
    });

    let on_year = on_action.clone();
    let activity_section = dynamic(move || {
        let (day, current_year) = today.get();
        let act = activity.get();
        let selected_year = year.get();
        let years = available_years(&act, current_year);
        let heatmap = build_year_heatmap(selected_year, &act);
        heatmap_section(
            &heatmap,
            &years,
            selected_year,
            day_to_date(day * DAY_MS).map(format_iso_date),
            heatmap_avail_width,
            on_year.clone(),
        )
        .into_element()
    });

    let deck_section = dynamic(move || {
        decks.with(|decks| {
            deck_progress_section(
                decks,
                new_left.get(),
                closed.get(),
                deck_grid_width,
                on_action.clone(),
            )
            .into_element()
        })
    });

    scroll().flex_1().bg(tokens::background()).child(
        view().w_full().items_center().child(
            view()
                .w_full()
                .max_w(tokens::dashboard_max_width())
                .p_6()
                .gap_6()
                .test_id("dashboard-content")
                .child(page_header)
                .child(todays_stats)
                .child(activity_section)
                .child(deck_section),
        ),
    )
}

fn plural<'a>(count: usize, singular: &'a str, plural: &'a str) -> &'a str {
    if count == 1 { singular } else { plural }
}

fn heatmap_cell_box(level: u8) -> View {
    let cell = view()
        .w(tokens::heatmap_cell_size())
        .h(tokens::heatmap_cell_size())
        .rounded(tokens::heatmap_cell_radius())
        .bg(move || tokens::heatmap_level(level));
    if level == 0 {
        cell.border_1()
            .border_color(move || tokens::card_border().opacity(0.45))
    } else {
        cell
    }
}

fn stats_strip(
    stats: &DashboardStats,
    closed: bool,
    on_action: impl Fn(DashboardAction) + Clone + 'static,
) -> impl IntoElement {
    let recall_label = match stats.recall_pct {
        Some(pct) => format!("{pct}% recall"),
        None => "No reviews yet".to_owned(),
    };
    let streak_value = format!(
        "{} {}",
        stats.streak_days,
        plural(stats.streak_days as usize, "day", "days")
    );
    let reviews_30d = format!(
        "{} {} in 30 days",
        stats.reviews_30d,
        plural(stats.reviews_30d as usize, "review", "reviews")
    );

    let on_due = on_action.clone();
    let on_new = on_action;

    let review_enabled = !closed && stats.due_today > 0;
    let new_enabled = !closed && stats.new_available > 0;
    let due_chord = hint_label(Surface::Library, Command::StartDueSession).map(SharedString::from);
    let new_chord = hint_label(Surface::Library, Command::StartNewSession).map(SharedString::from);

    view()
        .flex_row()
        .flex_wrap()
        .gap_3()
        .test_id("todays-stats")
        .child(stat_card(
            "Reviewed today",
            stats.reviewed_today.to_string(),
            text(recall_label)
                .role_meta()
                .role_numeric()
                .text_color(tokens::muted_foreground),
        ))
        .child(stat_card(
            "Due today",
            stats.due_today.to_string(),
            view().flex_row().items_center().child(
                button()
                    .variant(if review_enabled {
                        Variant::Inverted
                    } else {
                        Variant::Default
                    })
                    .size(Size::Sm)
                    .label("Review")
                    .tooltip(tooltip().label("Review due").chord(due_chord))
                    .disabled(!review_enabled)
                    .on_press(move || on_due(DashboardAction::ReviewDue)),
            ),
        ))
        .child(stat_card(
            "New available",
            stats.new_available.to_string(),
            view().flex_row().items_center().child(
                button()
                    .variant(if !review_enabled && new_enabled {
                        Variant::Inverted
                    } else {
                        Variant::Default
                    })
                    .size(Size::Sm)
                    .label("Study new")
                    .tooltip(tooltip().label("Study new").chord(new_chord))
                    .disabled(!new_enabled)
                    .on_press(move || on_new(DashboardAction::StudyNew)),
            ),
        ))
        .child(stat_card(
            "Current streak",
            streak_value,
            text(reviews_30d)
                .role_meta()
                .role_numeric()
                .text_color(tokens::muted_foreground),
        ))
}

fn stat_card(header: &'static str, value: String, footer: impl IntoElement) -> impl IntoElement {
    view().flex_1().min_w(tokens::stat_card_min_width()).child(
        surface()
            .w_full()
            .h_full()
            .justify_between()
            .child(
                view()
                    .gap_1()
                    .child(
                        text(header)
                            .role_body()
                            .text_color(tokens::muted_foreground),
                    )
                    .child(text(value).role_big_number().text_color(tokens::foreground)),
            )
            .child(
                view()
                    .min_h(Size::Sm.min_height())
                    .flex_row()
                    .items_center()
                    .child(footer),
            ),
    )
}

fn heatmap_section(
    heatmap: &YearHeatmap,
    years: &[i32],
    selected_year: i32,
    today_date: Option<String>,
    avail_width: Signal<Option<f32>>,
    on_action: impl Fn(DashboardAction) + Clone + 'static,
) -> impl IntoElement {
    let summary = format!(
        "{} {} in {}",
        heatmap.total_reviews,
        plural(heatmap.total_reviews as usize, "review", "reviews"),
        heatmap.year
    );
    let active_days = heatmap
        .weeks
        .iter()
        .flatten()
        .filter(|cell| cell.date.is_some() && cell.reviews > 0)
        .count();
    let items: Vec<SelectItem> = years
        .iter()
        .map(|y| SelectItem::new(y.to_string(), y.to_string()))
        .collect();

    let week_count = heatmap.weeks.len();
    let months = heatmap.months.clone();
    let metrics =
        computed(move || heatmap_cell_metrics(avail_width.get().unwrap_or(0.0), week_count));
    let snapped_width = computed(move || {
        avail_width
            .get()
            .and_then(|width| snapped_heatmap_width(width, week_count, &months))
    });

    // The column a narrow view ends on: today's, or the last of a year without it.
    let last_column = heatmap
        .weeks
        .iter()
        .position(|week| {
            week.iter()
                .any(|c| c.date.is_some() && c.date == today_date)
        })
        .unwrap_or(week_count.saturating_sub(1));

    let header = view()
        .flex_row()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_2()
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_baseline()
                .gap_2()
                .min_w_0()
                .child(
                    text("Activity")
                        .role_section_title()
                        .text_color(tokens::foreground),
                )
                .child(
                    text(summary)
                        .role_body()
                        .role_numeric()
                        .text_color(tokens::muted_foreground),
                ),
        )
        .child(
            select()
                .size(Size::Sm)
                .items(items)
                .value(move || Some(SharedString::from(selected_year.to_string())))
                .accessibility_label(Some(SharedString::from("Activity year")))
                .on_change(move |next: &Option<SharedString>| {
                    if let Some(y) = next.as_ref().and_then(|s| s.parse::<i32>().ok()) {
                        on_action(DashboardAction::SelectYear(y));
                    }
                }),
        );

    let mut weekday_rows = view().gap(move || tokens::points(metrics.get().1));
    for row in 0..7 {
        let label = match row {
            1 => Some("Mon"),
            3 => Some("Wed"),
            5 => Some("Fri"),
            _ => None,
        };
        let mut slot = view()
            .h(move || tokens::points(metrics.get().0))
            .justify_center();
        if let Some(day) = label {
            slot = slot.child(text(day).role_meta().text_color(tokens::muted_foreground));
        }
        weekday_rows = weekday_rows.child(slot);
    }
    let weekday_gutter = view()
        .w(tokens::heatmap_weekday_width())
        .flex_shrink_0()
        .gap_1()
        .child(view().h(tokens::heatmap_month_height()))
        .child(weekday_rows);

    let mut month_strip = view()
        .relative()
        .h(tokens::heatmap_month_height())
        .style_with(move |s| {
            let (cell, gap) = metrics.get();
            let width = (week_count as f32) * (cell + gap) - gap;
            s.w(tokens::points(width.max(0.0)))
        });
    let narrow_edge = move || snapped_width.get().is_some();
    // Where the view's left edge is when it opens, along the strip.
    let opens_at = signal(0.0_f32);
    for (at, marker) in heatmap.months.iter().enumerate() {
        let col = marker.col;
        let next = heatmap.months.get(at + 1).map(|m| m.col);
        month_strip = month_strip.child(
            view()
                .absolute()
                .top(tokens::flush())
                .style_with(move |s| {
                    let (cell, gap) = metrics.get();
                    let left = col as f32 * (cell + gap);
                    let strip = week_count as f32 * (cell + gap) - gap;
                    let edge = opens_at.get();
                    // Two columns hold any month's name.
                    let room = 2.0 * (cell + gap);
                    // A label the left edge would cut starts at the edge, or, where the next one is
                    // too close, ends there.
                    if left < edge && edge - left < room {
                        if next.is_none_or(|n| n as f32 * (cell + gap) >= edge + room) {
                            s.left(tokens::points(edge))
                        } else {
                            s.right(tokens::points(strip - edge))
                        }
                    // A narrow view ends on this week: its label ends with it instead of past it.
                    } else if col == last_column && narrow_edge() {
                        s.right(tokens::points(strip - left - cell))
                    } else {
                        s.left(tokens::points(left))
                    }
                })
                .child(
                    text(marker.label)
                        .role_meta()
                        .text_color(tokens::muted_foreground),
                ),
        );
    }

    let mut grid = view()
        .flex_row()
        .gap(move || tokens::points(metrics.get().1))
        .test_id("heatmap-grid");
    for week in &heatmap.weeks {
        let mut col = view().gap(move || tokens::points(metrics.get().1));
        for cell in week {
            let cell_view = match (&cell.date, &cell.tooltip) {
                (Some(date), Some(tip)) => {
                    let tip = tip.clone();
                    let is_today = today_date.as_deref() == Some(date.as_str());
                    let is_future = today_date
                        .as_deref()
                        .is_some_and(|today| date.as_str() > today);
                    let level = cell.level;
                    let mut box_view = view()
                        .w(move || tokens::points(metrics.get().0))
                        .h(move || tokens::points(metrics.get().0))
                        .rounded(tokens::heatmap_cell_radius())
                        .bg(move || tokens::heatmap_level(level))
                        .border_1();
                    box_view = if is_today {
                        box_view.border_color(tokens::ring)
                    } else if level == 0 {
                        box_view.border_color(move || tokens::card_border().opacity(0.45))
                    } else {
                        box_view.border_color(move || tokens::heatmap_level(level))
                    };
                    if is_future {
                        box_view = box_view.opacity(0.45_f32);
                    }
                    let box_view = box_view
                        .hover(|s| {
                            s.border_1()
                                .border_color(move || tokens::foreground().opacity(0.55))
                        })
                        .test_id(&format!("heatmap-{date}"))
                        .accessible(true)
                        .label(tip.clone())
                        .tooltip(tooltip().label(tip).delay(120.0));
                    if reduce_motion() {
                        box_view
                    } else {
                        box_view.transition_colors().duration(motion::INSTANT)
                    }
                }
                _ => view()
                    .w(move || tokens::points(metrics.get().0))
                    .h(move || tokens::points(metrics.get().0)),
            };
            col = col.child(cell_view);
        }
        grid = grid.child(col);
    }

    let handle = element_ref();
    let heatmap_scroll = scroll()
        .horizontal()
        .w_full()
        .test_id("heatmap-scroll")
        .element_ref(&handle)
        // Runs on mount and resize only, so it leaves a user's own scrolling alone.
        .on_layout(move |bounds: &Bounds<Points>| {
            // Negative when every week fits: nothing to scroll.
            let past = tokens::heatmap_column_offset(last_column + 1).0
                - tokens::heatmap_cell_gap().0
                - bounds.size.width.0;
            opens_at.set(past.max(0.0));
            handle.scroll_to(
                Point::new(tokens::points(past.max(0.0)), tokens::flush()),
                false,
            );
        })
        .child(view().gap_1().child(month_strip).child(grid));

    let heatmap_row = view()
        .flex_row()
        .w_full()
        .gap_2()
        .child(weekday_gutter)
        .child(
            view()
                .flex_1()
                .min_w_0()
                .on_layout(move |bounds: &Bounds<Points>| {
                    let width = bounds.size.width.0;
                    if width > 0.0
                        && avail_width
                            .get_untracked()
                            .is_none_or(|prev| (prev - width).abs() > 0.5)
                    {
                        avail_width.set(Some(width));
                    }
                })
                .child(
                    view()
                        .style_with(move |s| match snapped_width.get() {
                            Some(w) => s.w(tokens::points(w)).overflow_hidden(),
                            None => s.w_full(),
                        })
                        .child(heatmap_scroll),
                ),
        );

    let mut swatches = view().flex_row().items_center().gap_1();
    for level in 0..=4 {
        swatches = swatches.child(heatmap_cell_box(level));
    }
    let active_summary = if active_days > 0 {
        text(format!(
            "{active_days} active {}",
            plural(active_days, "day", "days")
        ))
        .role_meta()
        .role_numeric()
        .text_color(tokens::muted_foreground)
    } else {
        text("").role_meta().text_color(tokens::muted_foreground)
    };
    let footer = view()
        .flex_row()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_2()
        .child(active_summary)
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    text("Less")
                        .role_meta()
                        .text_color(tokens::muted_foreground),
                )
                .child(swatches)
                .child(
                    text("More")
                        .role_meta()
                        .text_color(tokens::muted_foreground),
                ),
        );

    surface()
        .w_full()
        .gap_4()
        .test_id("activity-heatmap")
        .child(header)
        .child(heatmap_row)
        .child(footer)
}

fn deck_progress_section(
    decks: &[DeckProgress],
    new_available: usize,
    closed: bool,
    grid_width: Signal<Option<f32>>,
    on_action: impl Fn(DashboardAction) + Clone + 'static,
) -> impl IntoElement {
    let section = view().w_full().gap_3().test_id("deck-progress-grid").child(
        text("Decks")
            .role_section_title()
            .text_color(tokens::foreground),
    );
    if decks.is_empty() {
        return section.child(empty().message("No decks yet"));
    }

    let decks_owned = decks.to_vec();
    let grid = view()
        .w_full()
        .on_layout(move |bounds: &Bounds<Points>| {
            let width = bounds.size.width.0;
            if width > 0.0
                && grid_width
                    .get_untracked()
                    .is_none_or(|prev| (prev - width).abs() > 0.5)
            {
                grid_width.set(Some(width));
            }
        })
        .child(dynamic(move || {
            let cols = tokens::deck_grid_columns(grid_width.get().unwrap_or(900.0)).max(1);
            let mut rows = view().w_full().gap_3();
            for chunk in decks_owned.chunks(cols) {
                let mut row = view().w_full().flex_row().gap_3();
                for deck in chunk {
                    row = row.child(view().flex_1().min_w_0().child(deck_card(
                        deck,
                        new_available,
                        closed,
                        on_action.clone(),
                    )));
                }
                for _ in chunk.len()..cols {
                    row = row.child(view().flex_1().min_w_0());
                }
                rows = rows.child(row);
            }
            rows.into_element()
        }));

    section.child(grid)
}

fn deck_card(
    deck: &DeckProgress,
    new_available: usize,
    closed: bool,
    on_action: impl Fn(DashboardAction) + Clone + 'static,
) -> impl IntoElement {
    let deck_id = deck.id;
    let hovered = signal(false);
    let on_open = on_action.clone();
    let on_review = on_action;
    let is_studyable = deck.total_prompts > 0;
    let new_cards = deck.new_cards.min(new_available);
    let review_disabled = !is_studyable || closed || (deck.due == 0 && new_cards == 0);
    let review_queue = if deck.due > 0 { Queue::Due } else { Queue::New };
    let mastery_complete = is_studyable && deck.learned == deck.total_prompts && deck.due == 0;
    let progress_tone = if mastery_complete {
        ProgressTone::Success
    } else {
        ProgressTone::Strong
    };

    let title = text(deck.name.clone())
        .role_body()
        .font_weight(FontWeight::MEDIUM)
        .text_color(tokens::foreground)
        .truncate();
    let title_row = if review_disabled {
        view().w_full().min_w_0().child(title)
    } else {
        view().w_full().min_w_0().pr_16().child(title)
    };

    let mut top = view().w_full().gap_2().child(title_row);
    if is_studyable && (deck.due > 0 || new_cards > 0) {
        let mut badges = view().flex_row().flex_wrap().items_center().gap_2();
        if deck.due > 0 {
            badges = badges.child(
                badge()
                    .tone(BadgeTone::Accent)
                    .label(format!("{} due", deck.due)),
            );
        }
        if new_cards > 0 {
            badges = badges.child(badge().label(format!("{new_cards} new")));
        }
        top = top.child(badges);
    }

    let bottom = if is_studyable {
        view()
            .w_full()
            .gap_2()
            .child(
                progress()
                    .value(deck.mastery_pct)
                    .tone(progress_tone)
                    .accessibility_label(Some(SharedString::from(format!(
                        "{} progress",
                        deck.name
                    )))),
            )
            .child(
                text(format!("{}/{} learned", deck.learned, deck.total_prompts))
                    .role_meta()
                    .role_numeric()
                    .text_color(tokens::muted_foreground),
            )
    } else {
        let caption = if deck.total_cards == 0 {
            "Empty".to_owned()
        } else {
            format!(
                "{} {}",
                deck.total_cards,
                plural(deck.total_cards, "note", "notes")
            )
        };
        view().w_full().gap_2().child(empty_progress_track()).child(
            text(caption)
                .role_meta()
                .role_numeric()
                .text_color(tokens::muted_foreground),
        )
    };

    let mut card = interactive_card(|| false, move || hovered.get())
        .relative()
        .w_full()
        .h_full()
        .on_mouse_enter(move |_: &MouseEvent| hovered.set(true))
        .on_mouse_leave(move |_: &MouseEvent| hovered.set(false))
        .child(
            tile()
                .hover_fill(false)
                .label(format!("Open {}", deck.name))
                .on_press(move || on_open(DashboardAction::OpenDeck(deck_id)))
                .w_full()
                .h_full()
                .p_4()
                .justify_between()
                .gap_3()
                .child(top)
                .child(bottom),
        );

    if is_studyable {
        let review_btn = button()
            .variant(Variant::Ghost)
            .size(Size::Sm)
            .label("Review")
            .accessible(Some(SharedString::from(format!("Review {}", deck.name))))
            .disabled(review_disabled)
            .on_press(move || {
                on_review(DashboardAction::ReviewDeck {
                    id: deck_id,
                    queue: review_queue,
                });
            });
        let review_wrap = if review_disabled {
            view()
                .absolute()
                .top_0()
                .right_0()
                .p_3()
                .opacity(0.0_f32)
                .child(review_btn)
        } else {
            let wrap = view()
                .absolute()
                .top_0()
                .right_0()
                .p_3()
                .opacity(move || if hovered.get() { 1.0_f32 } else { 0.0_f32 })
                .focus_within(|s| s.opacity(1.0_f32))
                .child(review_btn);
            if reduce_motion() {
                wrap
            } else {
                wrap.transition_opacity().duration(motion::INSTANT)
            }
        };
        card = card.child(review_wrap);
    }

    card
}
