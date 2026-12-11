//! Dashboard domain model: today's stats, active streak, 53/54-week activity heatmap grid,
//! and per-deck subtree mastery progress. Pure computations only; no database or UI toolkit.

use std::collections::{BTreeSet, HashMap, HashSet};

use time::{Date, Duration, Month, OffsetDateTime};
use typr_core::library::{Inbox, inbox_cards};
use typr_core::model::{DayActivity, Id, Snapshot};
use typr_core::session::Queue;
use typr_core::time::{DAY_MS, study_day};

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
        let remembered = reviewed_today.saturating_sub(lapses_today);
        ((f64::from(remembered) / f64::from(reviewed_today)) * 100.0)
            .round()
            .clamp(0.0, 100.0) as u8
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
            let mut learned = 0u32;
            let mut total_prompts = 0u32;

            for card in &snapshot.cards {
                if card.archived
                    || card.trashed_at.is_some()
                    || card.prompts == 0
                    || !live_subtree.contains(&card.deck)
                {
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
            *by_date.entry(date).or_insert(0) += entry.reviews;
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
