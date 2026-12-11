# Mochi UI — Phase 6: Dashboard & Activity Heatmap Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Implement Mochi's `Home` Dashboard (`Screen::Dashboard`) wired to the sidebar's `Home` row — Today's stats strip (reviewed today + recall %, due today + Review CTA, new available + Study new CTA, current streak + 30-day count), a 53-week GitHub-style Activity Heatmap with year selector, 5-level green scale and hover tooltips, and a responsive Deck Progress grid with mastery bars — backed by real SQLite `review_log` queries in `typr-core`.

**Architecture:** `typr-core` adds one read-only command (`Command::DailyActivity`) that groups real reviews (`phase <> 'learn'`) in `review_log` by study day using the existing `review_log_at` index and `04:00` local rollover. `pages/dashboard.rs` holds pure summary/calendar/deck-progress computation functions alongside the token-styled NSH view built strictly from `crate::ui` primitives (`Surface`, `Button`, `Badge`, `Select`, `Progress`, `Tooltip`). `shell/dashboard.rs` (`DashboardController`) owns the fetched activity, remaining new-card allowance (via existing `Command::NewPrompts`), and selected heatmap year, refreshing whenever `Screen::Dashboard` is entered, the year changes, or `snapshot.revision` advances after a grade.

**Tech Stack:** Rust 1.100.1, `nsh-core 0.9.0`, `nsh-base 0.9.0`, `nsh-icon-lucide 0.2.4`, `nsh-testing 0.9.0`, `rusqlite 0.43.0`, `time 0.3.55`.

**Spec:** [2026-12-06-mochi-ui-phase-6-dashboard-heatmap-design.md](../specs/2026-12-06-mochi-ui-phase-6-dashboard-heatmap-design.md). Related specs: [2026-12-06-mochi-ui-phase-2-shell-sidebar-design.md](../specs/2026-12-06-mochi-ui-phase-2-shell-sidebar-design.md), [sidebar/spec.md](../specs/sidebar/spec.md).

## Global Constraints

- **Small read-only `typr-core` addition only.** Add `DayActivity`, `Command::DailyActivity`, and `Outcome::DailyActivity`; no schema migration (`review_log_at` index already exists in `V1`) and no write-path changes. `Outcome::DailyActivity(_).writes()` must return `false`.
- **Banned in `pages/`, `components/`, `shell/`: `px(`, `rgb(`, `rgba(`, `hsl(`, `hsla(`, `nsh_base::`.** Every color comes from `theme.json` via `tokens.rs`, and every pixel dimension comes from `ui/foundation/tokens.rs`. Add both `crates/typr/src/pages/dashboard.rs` and `crates/typr/src/shell/dashboard.rs` to the `screens` array in `scripts/check-tokens.sh`.
- **Theme tokens (`theme.json`):** `chart-1`..`chart-5` define Mochi's 5-level activity scale:
  - Light: `#ebedf0`, `#9be9a8`, `#40c463`, `#30a14e`, `#216e39`
  - Dark: `rgba(255, 255, 255, 0.05)`, `#0e4429`, `#006d32`, `#26a641`, `#39d353`
  - `Theme::from_json_lenient` must report zero ignored tokens.
- **Geometry:**
  - Centered scrollable container `max_w(tokens::dashboard_max_width())` (`960pt`) on `tokens::background()`, `p_6`, `gap_6`.
  - Stat cards: 4 balanced `Surface` cards (`min_w 180pt`), `big_number_size()` (`28pt` bold) + muted header.
  - Heatmap cells: `12pt` square (`heatmap_cell_size()`), `2pt` gap (`heatmap_cell_gap()`), `3pt` radius (`heatmap_cell_radius()`), weekday gutter `28pt` (`Mon`/`Wed`/`Fri`), month label strip `16pt` tall (`Jan`..`Dec`), wrapped in `scroll().horizontal()` so narrow viewports never clip.
  - Deck progress grid: wrapping responsive grid of `min_w 280pt` (`deck_card_min_width()`) cards.
- **Study-day rollover:** All day bucketing, streak checks, and "today" boundaries use `crate::day_offset::local_offset_ms()` and `typr_core::time::study_day` (`04:00` local rollover).
- **Copy, exact:**
  - Stats headers: `Reviewed today`, `Due today`, `New available`, `Current streak`.
  - Stat subtitles/CTAs: `No reviews yet` / `{pct}% recall`; `Review` (`Variant::Inverted`); `Study new` (`Variant::Default`); `{n} day` / `{n} days` + `{m} review in 30 days` / `{m} reviews in 30 days`.
  - Heatmap header: `Activity`, `{n} review in {year}` / `{n} reviews in {year}`, year `Select` accessible label `Activity year`.
  - Heatmap cell tooltip: `0 reviews on {Mon} {D}, {YYYY}` / `1 review on {Mon} {D}, {YYYY}` / `{n} reviews on {Mon} {D}, {YYYY}`.
  - Heatmap legend: `Less`, 5 cells, `More`. Weekday labels: `Mon`, `Wed`, `Fri`. Month labels: `Jan`..`Dec`.
  - Deck progress section: `Decks`, empty state `No decks yet`, `{due} due`, `{new} new`, `{learned}/{total} learned`, hover action `Review` (accessible `Review {name}`), deck title action accessible `Open {name}`.
- **Motion:**
  - Heatmap cell hover: `ui::tooltip` (`delay(300.0)`, `INSTANT` opacity/scale; instant under `reduce_motion()`).
  - Deck progress bars: `ui::progress` (`FAST` `180ms`; instant under `reduce_motion()`).
  - Stats and grid cells: `no motion` — draw immediately from the snapshot/query result.
- **Appearance & registration:** Add `"dashboard"` to `pages::NAMES` (alphabetical, between `"column"` and `"diagnostics"`) and check it in Light and Dark in `crates/typr/tests/appearance.rs`.
- **Commits:** One conventional commit per task (`feat(core): …`, `feat(ui): …`, `feat(dashboard): …`, `feat(shell): …`, `docs: …`), no push.

## Rulings made in this plan (the spec left them open)

- **R1. Study-day rollover in SQLite `daily_activity`.** `Db::daily_activity` buckets each `review_log` row by `study_day(at, offset_ms)` (`(at + offset_ms - ROLLOVER_MS).div_euclid(DAY_MS)`), excluding `phase = 'learn'` so every day bucket matches `Db::stats_for_day(day, offset_ms)` identically. `DayActivity.day_epoch_ms` is `day_idx * DAY_MS` (UTC midnight of that study day's calendar date), so converting it to `time::Date` via `OffsetDateTime::from_unix_timestamp(day_epoch_ms.div_euclid(1000)).date()` never double-applies the timezone offset.
- **R2. All-time `DailyActivity` fetch on refresh.** `DashboardController` requests `Command::DailyActivity { from_ms: i64::MIN, to_ms: i64::MAX, offset_ms }` whenever entering `Screen::Dashboard`, switching the heatmap year, or seeing `snapshot.revision` change. One indexed query returns every non-empty day across all years (<1ms), giving the Year `Select` its full year list, accurate cross-year streaks and 30-day totals, and today's stats even while viewing a past year.
- **R3. Exact `New available` via existing `Command::NewPrompts`.** `Snapshot` does not store `learned_today`. `DashboardController` calls existing `Command::NewPrompts { now_ms, offset_ms, seed: 0, deck: None }` alongside `DailyActivity` and counts distinct `card` IDs in `Outcome::New`, giving the exact remaining allowance under `settings.new_per_day`. Without a store worker (`shell(snapshot, true)`), it falls back to `inbox_cards(snapshot, now_ms, Inbox::New).len().min(snapshot.settings.new_per_day as usize)`.
- **R4. Active streak before today's first review.** A streak counts consecutive study days with `reviews > 0` ending at `today`, or ending at `today - 1` when `today` has 0 reviews so an unbroken streak stays alive until today rolls over.
- **R5. Leap-year heatmap width.** Calendar years normally span 53 Sunday-aligned week columns, but a 366-day leap year starting on Saturday (e.g. 2028) spans 54 columns. `build_year_heatmap` computes `weeks = ((start_offset + days_in_year - 1) / 7) + 1` so Dec 31 is never dropped.
- **R6. Startup lands on `Home` (`Screen::Dashboard`).** Per Phase 2's spec, `Sidebar::new` already selects `"home"`; wiring `screen_for("home") => Screen::Dashboard` makes startup open on the Dashboard. Leaving a study session or card editor returns to `screen_for(state.selected_key())`, and `Escape` from `Library`, `Settings`, `Diagnostics`, or `Trash` returns to `"home"` (`Screen::Dashboard`). Shell-level keys (`⌘K`, `?`, `,`, `⌘\`, `s`, `n`, `c`) remain active on `Screen::Dashboard`; grid-only keys stay `Screen::Library`-only. Existing tests in `shell.rs`, `startup.rs`, `library.rs`, and `persistence.rs` that assumed startup opened `All cards` are updated to navigate to `All cards` (or updated where they explicitly tested `"Home"`).

## Review Focus

1. **Late-night review before 04:00 local time buckets into the previous study day, not tomorrow.** Pinned by Task 1 `daily_activity_buckets_across_rollover_and_offset`.
2. **Active streak stays alive today before the user's first review of the day, and survives Dec 31 → Jan 1.** Pinned by Task 3 `streak_stays_alive_before_todays_first_review_and_crosses_year_boundary`.
3. **Leap years starting on Saturday (e.g. 2028) need 54 week columns so Dec 31 is never dropped or panics.** Pinned by Task 3 `leap_year_starting_on_saturday_keeps_dec_31_in_54th_column`.
4. **New available card count subtracts cards already graduated today under `settings.new_per_day`.** Pinned by Task 5 `dashboard_new_available_subtracts_cards_learned_today`.
5. **Leaving a study session or card editor opened from Home returns to `Screen::Dashboard` and refreshes today's count and heatmap.** Pinned by Task 5 `grading_from_dashboard_returns_home_and_updates_stats_and_heatmap`.

---

### Task 1: `typr-core` — `DayActivity` & `Command::DailyActivity`

**Files:**
- Modify: `crates/typr-core/src/model/mod.rs` (after `Stats`, L557-564)
- Modify: `crates/typr-core/src/store/command.rs` (`Command` L228-235, `Command::name` L279-293, `Outcome` L319-345, `tests` L375-396)
- Modify: `crates/typr-core/src/store/db/review.rs` (after `Db::stats`, L464-480)
- Modify: `crates/typr-core/src/store/db/mod.rs` (`Db::dispatch`, L140-141)
- Test: `crates/typr-core/src/store/tests/review.rs`, `crates/typr-core/src/store/command.rs`

**Interfaces:**
- Produces, in `typr_core::model`:
  ```rust
  #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
  #[non_exhaustive]
  pub struct DayActivity {
      pub day_epoch_ms: i64,
      pub reviews: u32,
      pub lapses: u32,
  }
  impl DayActivity {
      pub fn new(day_epoch_ms: i64, reviews: u32, lapses: u32) -> Self;
  }
  ```
- Produces, in `typr_core::store`:
  - `Command::DailyActivity { from_ms: i64, to_ms: i64, offset_ms: i64 }` (`name() == "DailyActivity"`)
  - `Outcome::DailyActivity(Vec<DayActivity>)` (`writes() == false`)
  - `Db::daily_activity(&self, from_ms: i64, to_ms: i64, offset_ms: i64) -> Result<Vec<DayActivity>, StoreError>`

- [ ] **Step 1: Write the failing tests** in `crates/typr-core/src/store/tests/review.rs` and `crates/typr-core/src/store/command.rs`:
  - `daily_activity_is_empty_for_a_fresh_library`: `db.daily_activity(i64::MIN, i64::MAX, 0)` returns `vec![]`.
  - `daily_activity_counts_real_reviews_and_lapses_and_skips_learning`: grade `Forgot` (learn, ignored), `Remembered` (review), `Forgot` (relearn, counts as review + lapse) on the same day -> one `DayActivity` with `reviews: 2, lapses: 1`, agreeing with `db.stats_for_day(day, 0)`.
  - `daily_activity_buckets_across_rollover_and_offset`: insert reviews at `03:59` and `04:00` local time with `offset_ms = 2 * HOUR` (and again with `offset_ms = -5 * HOUR`). Assert `03:59` lands on `(day - 1) * DAY_MS` and `04:00` lands on `day * DAY_MS`, ordered ascending, matching `time::study_day(at, offset_ms) * DAY_MS`.
  - `daily_activity_honors_half_open_range_and_uses_review_log_at_index`: reviews at `from_ms - 1`, `from_ms`, `to_ms - 1`, `to_ms` -> only `from_ms` and `to_ms - 1` are included. Run `EXPLAIN QUERY PLAN` on the exact SQL query via `db.connection_for_test()` and assert the plan text contains `"review_log_at"`.
  - `command.rs::command_names_are_non_empty`: include `Command::DailyActivity { from_ms: 0, to_ms: 1, offset_ms: 0 }` and assert `!Outcome::DailyActivity(Vec::new()).writes()`.
- [ ] **Step 2: Run tests to verify they fail.**
  Run: `cargo test -p typr-core daily_activity`
  Expected: FAIL to compile (`DayActivity`, `daily_activity`, `Command::DailyActivity` not found).
- [ ] **Step 3: Implement `DayActivity`, `Command::DailyActivity`, `Outcome::DailyActivity`, and `Db::daily_activity`.**
  - SQL in `Db::daily_activity` (matching `time::study_day`'s Euclidean division for both positive and negative dividends, with `WHERE` directly on `at` so SQLite uses `review_log_at`):
    ```sql
    SELECT
        CASE
            WHEN (at + ?3 - ?4) < 0 AND (at + ?3 - ?4) % ?5 != 0
            THEN ((at + ?3 - ?4) / ?5) - 1
            ELSE (at + ?3 - ?4) / ?5
        END AS day_idx,
        COUNT(*),
        COALESCE(SUM(grade = 'forgot'), 0)
    FROM review_log
    WHERE phase <> 'learn' AND at >= ?1 AND at < ?2
    GROUP BY day_idx
    ORDER BY day_idx ASC
    ```
    Params: `params![from_ms, to_ms, offset_ms, time::ROLLOVER_MS, time::DAY_MS]`. Map each row to `DayActivity::new(day_idx * time::DAY_MS, count_of(reviews), count_of(lapses))`.
  - Wire `Command::DailyActivity { from_ms, to_ms, offset_ms }` in `Db::dispatch` and `Command::name` / `Outcome::writes`.
- [ ] **Step 4: Run tests to verify they pass.**
  Run: `cargo test -p typr-core`
  Expected: PASS (all unit and integration tests green).
- [ ] **Step 5: Commit.**
  `git add crates/typr-core && git commit -m "feat(core): add DayActivity and Command::DailyActivity"`

---

### Task 2: Heatmap Theme Tokens & Dashboard Geometry Tokens

**Files:**
- Modify: `crates/typr/theme.json` (`light` and `dark` objects)
- Modify: `crates/typr/src/ui/foundation/tokens.rs`
- Test: `crates/typr/tests/ui_theme.rs`, `crates/typr/tests/ui_size.rs`

**Interfaces:**
- Produces, in `crates/typr/src/ui/foundation/tokens.rs`:
  - `pub fn heatmap_level(level: u8) -> AdaptiveColor` (`0 => theme().chart_1`, `1 => theme().chart_2`, `2 => theme().chart_3`, `3 => theme().chart_4`, `_ => theme().chart_5`)
  - `pub fn dashboard_max_width() -> Points` (`960.0`)
  - `pub fn big_number_size() -> Points` (`28.0`)
  - `pub fn stat_card_min_width() -> Points` (`180.0`)
  - `pub fn heatmap_cell_size() -> Points` (`12.0`)
  - `pub fn heatmap_cell_gap() -> Points` (`2.0`)
  - `pub fn heatmap_cell_radius() -> Points` (`3.0`)
  - `pub fn heatmap_weekday_width() -> Points` (`28.0`)
  - `pub fn heatmap_month_height() -> Points` (`16.0`)
  - `pub fn heatmap_column_offset(col: usize) -> Points` (`px(col as f32 * 14.0)`)
  - `pub fn deck_card_min_width() -> Points` (`280.0`)

- [ ] **Step 1: Write the failing tests.**
  - In `crates/typr/tests/ui_theme.rs`:
    - `heatmap_levels_resolve_from_theme_and_differ_across_levels_and_appearances`: assert `heatmap_level(0..=4)` equals `theme().chart_1..chart_5`, `heatmap_level(99) == heatmap_level(4)`, every level has `light != dark`, and all 5 levels have 5 distinct light colors and 5 distinct dark colors. Keep `from_json_lenient_has_no_ignored_tokens` asserting `ignored.is_empty()`.
  - In `crates/typr/tests/ui_size.rs`:
    - `dashboard_geometry_tokens_hold_their_values`: assert `dashboard_max_width() == 960`, `big_number_size() == 28`, `stat_card_min_width() == 180`, `heatmap_cell_size() == 12`, `heatmap_cell_gap() == 2`, `heatmap_cell_radius() == 3`, `heatmap_weekday_width() == 28`, `heatmap_month_height() == 16`, `heatmap_column_offset(5) == 70`, `deck_card_min_width() == 280`.
- [ ] **Step 2: Run tests to verify they fail.**
  Run: `cargo test -p typr --test ui_theme --test ui_size`
  Expected: FAIL to compile (`heatmap_level` and geometry token functions not found).
- [ ] **Step 3: Implement.**
  - Add `"chart-1"`..`"chart-5"` to both `"light"` and `"dark"` in `crates/typr/theme.json` using the exact values from Global Constraints.
  - Add `heatmap_level` and the geometry token accessors (each with a doc line) to `crates/typr/src/ui/foundation/tokens.rs`.
- [ ] **Step 4: Run tests to verify they pass.**
  Run: `cargo test -p typr --test ui_theme --test ui_size && bash scripts/check-tokens.sh`
  Expected: PASS.
- [ ] **Step 5: Commit.**
  `git add crates/typr/theme.json crates/typr/src/ui/foundation/tokens.rs crates/typr/tests/ui_theme.rs crates/typr/tests/ui_size.rs && git commit -m "feat(ui): add heatmap chart tokens and dashboard geometry tokens"`

---

### Task 3: Dashboard Pure Data Model & Heatmap Calendar Math

**Files:**
- Create: `crates/typr/src/pages/dashboard.rs` (data types and pure functions; view comes in Task 4)
- Modify: `crates/typr/src/pages/mod.rs` (temporarily expose `pub mod dashboard;` — do NOT add `"dashboard"` to `NAMES` until Task 4 adds the view and Task 6 adds the appearance check, or add `"dashboard"` in Task 4 alongside the appearance stub; keep `cargo test -p typr` green at every commit by adding `pub mod dashboard;` now and adding `"dashboard"` to `NAMES` in Task 6 with `tests/appearance.rs`)
- Test: Create `crates/typr/tests/dashboard.rs`

**Interfaces:**
- Consumes: `typr_core::model::{DayActivity, Id, Snapshot}`, `typr_core::library::{Inbox, inbox_cards}`, `typr_core::session::Queue`, `typr_core::time::{DAY_MS, study_day}`.
- Produces, in `typr::pages::dashboard`:
  ```rust
  #[derive(Clone, Debug, Default, PartialEq, Eq)]
  pub struct DashboardStats {
      pub reviewed_today: u32,
      pub recall_pct: Option<u8>,
      pub due_today: usize,
      pub new_available: usize,
      pub streak_days: u32,
      pub reviews_30d: u32,
  }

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

  #[derive(Clone, Debug, PartialEq, Eq)]
  pub struct HeatmapCell {
      pub date: Option<String>,
      pub reviews: u32,
      pub level: u8,
      pub tooltip: Option<String>,
  }

  #[derive(Clone, Copy, Debug, PartialEq, Eq)]
  pub struct MonthMarker {
      pub col: usize,
      pub label: &'static str,
  }

  #[derive(Clone, Debug, PartialEq, Eq)]
  pub struct YearHeatmap {
      pub year: i32,
      pub total_reviews: u32,
      pub weeks: Vec<[HeatmapCell; 7]>,
      pub months: Vec<MonthMarker>,
  }

  #[derive(Clone, Copy, Debug, PartialEq, Eq)]
  pub enum DashboardAction {
      ReviewDue,
      StudyNew,
      ReviewDeck { id: Id, queue: Queue },
      OpenDeck(Id),
      SelectYear(i32),
  }

  pub fn intensity_level(reviews: u32) -> u8;
  pub fn current_study_year(now_ms: i64, offset_ms: i64) -> i32;
  pub fn available_years(activity: &[DayActivity], current_year: i32) -> Vec<i32>;
  pub fn compute_stats(
      snapshot: &Snapshot,
      activity: &[DayActivity],
      new_available: usize,
      now_ms: i64,
      offset_ms: i64,
  ) -> DashboardStats;
  pub fn compute_deck_progress(snapshot: &Snapshot, now_ms: i64) -> Vec<DeckProgress>;
  pub fn build_year_heatmap(year: i32, activity: &[DayActivity]) -> YearHeatmap;
  ```

- [ ] **Step 1: Write the failing unit tests** in `crates/typr/tests/dashboard.rs`:
  - `intensity_level_maps_mochi_buckets`: assert `(0->0, 1->1, 5->1, 6->2, 15->2, 16->3, 30->3, 31->4, 100->4)`.
  - `empty_activity_produces_zero_stats_and_no_recall`: assert `reviewed_today == 0`, `recall_pct == None`, `streak_days == 0`, `reviews_30d == 0`.
  - `compute_stats_calculates_recall_percentage_and_30_day_window`: 14 reviews + 2 lapses today -> `recall_pct == Some(86)`; review at `today - 29` is included in `reviews_30d`, review at `today - 30` is excluded.
  - `streak_stays_alive_before_todays_first_review_and_crosses_year_boundary`: `now` = 2026-01-02 12:00 UTC (0 reviews today), activity on 2026-01-01, 2025-12-31, 2025-12-30 -> `streak_days == 3`. With a gap on 2026-01-01 (only 2025-12-31 active) -> `streak_days == 0`. With a review today as well -> `streak_days == 4`.
  - `available_years_includes_current_year_and_sorts_descending`: activity in 2024 and 2026 with `current_year == 2026` -> `[2026, 2024]`; empty activity with `current_year == 2026` -> `[2026]`.
  - `build_year_heatmap_for_2026_has_53_weeks_12_months_and_formatted_tooltips`: assert `weeks.len() == 53`, exactly `365` cells with `date.is_some()`, `months` has 12 markers `Jan`..`Dec`, `total_reviews` sums only 2026 entries, and tooltips read `"0 reviews on Jan 1, 2026"`, `"1 review on Jan 2, 2026"`, `"14 reviews on Nov 12, 2026"`.
  - `leap_year_starting_on_saturday_keeps_dec_31_in_54th_column`: `build_year_heatmap(2028, &[])` has `weeks.len() == 54`, `366` dated cells, Jan 1 at `weeks[0][6]`, Dec 31 at `weeks[53][0]`.
  - `deck_progress_aggregates_live_subtrees_and_excludes_archived_trashed_and_notes`: parent deck with a live child deck (2 prompts, 1 unscheduled, 1 due), an archived child deck (excluded), a trashed card (excluded), and a 0-prompt note (excluded) -> `total_prompts == 2`, `learned == 1`, `mastery_pct == 50.0`, `due == 1`, `new_cards == 1`. An empty top-level deck reports `mastery_pct == 0.0`.
- [ ] **Step 2: Run tests to verify they fail.**
  Run: `cargo test -p typr --test dashboard`
  Expected: FAIL to compile (`pages::dashboard` does not exist).
- [ ] **Step 3: Implement the pure data model and calendar math** in `crates/typr/src/pages/dashboard.rs` and declare `pub mod dashboard;` in `crates/typr/src/pages/mod.rs`.
  - Use `time::{Date, Month, OffsetDateTime}` to map `day_epoch_ms` (`study_day * DAY_MS`) to calendar `Date` and format month names (`Jan`..`Dec`).
  - Use `Snapshot::subtree` and filter out archived decks (walk parent chain or exclude decks where `deck.archived` or any ancestor is archived — note `Snapshot::archived_deck_ids` is `pub(crate)` in `typr-core`, so build the archived-id set directly from `snapshot.decks` in `compute_deck_progress`).
- [ ] **Step 4: Run tests to verify they pass.**
  Run: `cargo test -p typr --test dashboard`
  Expected: PASS.
- [ ] **Step 5: Commit.**
  `git add crates/typr/src/pages/dashboard.rs crates/typr/src/pages/mod.rs crates/typr/tests/dashboard.rs && git commit -m "feat(dashboard): add stats, streak, deck progress and heatmap calendar math"`

---

### Task 4: Dashboard Page View

**Files:**
- Modify: `crates/typr/src/pages/dashboard.rs` (add `dashboard(...)` component function and layout helpers)
- Modify: `scripts/check-tokens.sh` (add `crates/typr/src/pages/dashboard.rs` to `screens`)
- Test: `crates/typr/tests/dashboard.rs`

**Interfaces:**
- Consumes: Task 2 tokens (`tokens::heatmap_level`, geometry tokens), Task 3 pure types/functions, `crate::ui::{button::{Variant, button, tile}, progress::{ProgressTone, progress}, select::{SelectItem, select}, size::Size, status::{badge, empty}, surface::surface, tokens, tooltip::tooltip}`.
- Produces, in `typr::pages::dashboard`:
  ```rust
  pub fn dashboard(
      snapshot: Signal<Snapshot>,
      activity: Signal<Vec<DayActivity>>,
      new_available: Signal<Option<usize>>,
      year: Signal<i32>,
      closed: Memo<bool>,
      now_ms: impl Fn() -> i64 + Clone + 'static,
      offset_ms: i64,
      on_action: impl Fn(DashboardAction) + Clone + 'static,
  ) -> impl IntoElement
  ```

- [ ] **Step 1: Write the failing headless UI tests** in `crates/typr/tests/dashboard.rs` using a `Probe` component that records `DashboardAction`s into a `Signal<String>`:
  - `empty_dashboard_renders_zero_stats_heatmap_and_empty_decks`: asserts `"Reviewed today"`, `"No reviews yet"`, `"Due today"`, `"New available"`, `"Current streak"`, `"0 days"`, `"0 reviews in 2026"`, `"Activity"`, `"Less"`, `"More"`, `"No decks yet"`, and `role:button[Review]` + `role:button[Study new]` are disabled (pressing them records nothing).
  - `populated_dashboard_shows_stats_fires_review_and_study_new_and_deck_actions`: with a due card, a new card, activity on `2026-11-12` (14 reviews, 2 lapses) and `2025-05-01` (7 reviews), and deck `"Spanish"`:
    - Asserts `"14"`, `"86% recall"`, `"1 day"`, `"14 reviews in 30 days"`, `"14 reviews in 2026"`, `"1 due"`, `"1 new"`, `"Spanish"`, and `id:heatmap-2026-11-12` exists.
    - Pressing `role:button[Review]` records `ReviewDue`.
    - Pressing `role:button[Study new]` records `StudyNew`.
    - Pressing `role:button[Open Spanish]` records `OpenDeck(1)`.
    - Pressing `role:button[Review Spanish]` records `ReviewDeck(1, Due)`.
  - `year_select_switches_heatmap_year_and_summary`: opens `label:Activity year`, picks `"2025"`, asserts `SelectYear(2025)` recorded and (when the probe updates `year`) summary updates to `"7 reviews in 2025"`.
  - `narrow_viewport_keeps_stats_and_deck_cards_within_window`: at `390pt` viewport, stats cards wrap cleanly and the heatmap sits inside its horizontal scroll without panicking or overflowing its container's `scroll()` wrapper.
- [ ] **Step 2: Run tests to verify they fail.**
  Run: `cargo test -p typr --test dashboard`
  Expected: FAIL to compile (`dashboard` function not found).
- [ ] **Step 3: Implement `dashboard(...)`** in `crates/typr/src/pages/dashboard.rs` and register the file in `scripts/check-tokens.sh`.
  - Root: `scroll().flex_1().bg(tokens::background())` -> centered `view().w_full().items_center()` -> `view().w_full().max_w(tokens::dashboard_max_width()).p_6().gap_6().test_id("dashboard-content")`.
  - Wrap the reactive body in one `dynamic(move || ...)` reading `snapshot.get()`, `activity.get()`, `new_available.get()`, `year.get()`, `closed.get()` (single owner, avoiding nested disposed-prop panics on updates).
  - **Today's stats strip (`test_id("todays-stats")`)**: `flex_row().flex_wrap().gap_3()` of 4 `view().flex_1().min_w(tokens::stat_card_min_width()).child(surface()...)` cards.
  - **Activity Heatmap (`surface().test_id("activity-heatmap")`)**:
    - Header with `"Activity"`, summary `text`, and Year `select().size(Size::Sm).accessibility_label(Some("Activity year".into()))`.
    - `scroll().horizontal()` containing weekday gutter (`Mon`/`Wed`/`Fri` at rows 1/3/5) beside month label strip (`relative().h(tokens::heatmap_month_height())` with labels at `left(tokens::heatmap_column_offset(m.col))`) and 7×53/54 grid of cells (`w/h(tokens::heatmap_cell_size())`, `rounded(tokens::heatmap_cell_radius())`, `bg(move || tokens::heatmap_level(level))`, `.test_id(format!("heatmap-{date}"))`, `.accessibility_label(tip.clone())`, `.tooltip(tooltip().label(tip).delay(300.0))`).
    - Bottom `Less [5 cells] More` legend.
  - **Deck Progress Grid (`test_id("deck-progress-grid")`)**:
    - `"Decks"` heading, `empty().message("No decks yet")` when empty, else `flex_row().flex_wrap().gap_3()` of `view().flex_1().min_w(tokens::deck_card_min_width()).child(surface()...)`.
    - Each deck card uses `hovered = signal(false)` + `on_hover` + `focus_within(|s| s.opacity(1.0))` for its `"Review"` ghost button (same accessible hover pattern as `pages/list.rs`), `badge()` for non-zero due/new counts, `progress().value(deck.mastery_pct).tone(ProgressTone::Strong)` and `"{learned}/{total} learned"` caption.
- [ ] **Step 4: Run tests and token check to verify they pass.**
  Run: `cargo test -p typr --test dashboard && cargo test -p typr --test tokens`
  Expected: PASS (`scripts/check-tokens.sh` clean).
- [ ] **Step 5: Commit.**
  `git add crates/typr/src/pages/dashboard.rs scripts/check-tokens.sh crates/typr/tests/dashboard.rs && git commit -m "feat(dashboard): implement dashboard page with stats, heatmap and deck progress"`

---

### Task 5: Shell Integration (`Screen::Dashboard`, `DashboardController`, Startup & Navigation)

**Files:**
- Create: `crates/typr/src/shell/dashboard.rs`
- Modify: `scripts/check-tokens.sh` (add `crates/typr/src/shell/dashboard.rs` to `screens`)
- Modify: `crates/typr/src/shell/screen.rs` (add `Screen::Dashboard`, `screen_for("home") => Screen::Dashboard`)
- Modify: `crates/typr/src/shell/mod.rs` (wire `DashboardController`, initialize `screen` from `screen_for(state.selected_key())`, render `Screen::Dashboard`, draw dashboard under modal editor when `home` is selected, enable global/study/new-card shortcuts on `Screen::Dashboard`)
- Modify: `crates/typr/src/shell/navigation.rs` (`Escape` from `Library`/`Settings`/`Diagnostics`/`Trash` selects `"home"` and sets `Screen::Dashboard`; `Escape` on `Screen::Dashboard` is a no-op)
- Modify: `crates/typr/src/shell/study.rs` (leaving a study session sets `screen` to `state.selected_key().as_ref().map_or(Screen::Library, screen_for)` instead of hardcoding `Screen::Library`)
- Modify: `crates/typr/src/shell/editor.rs` (pass `Sidebar` into `EditorController::new` so leaving/discarding/archiving/trashing/card-vanishing returns to `screen_for(sidebar.selected_key())`)
- Test: `crates/typr/tests/shell.rs`, `crates/typr/tests/startup.rs`, `crates/typr/tests/library.rs`, `crates/typr/tests/persistence.rs`

**Interfaces:**
- Produces, in `crates/typr/src/shell/dashboard.rs`:
  ```rust
  #[derive(Clone)]
  pub(super) struct DashboardController { /* bridge, snapshot_signal, screen, activity, new_available, year */ }
  impl DashboardController {
      pub(super) fn new(bridge: StoreBridge, snapshot_signal: Signal<Snapshot>, screen: Signal<Screen>) -> Self;
      pub(super) fn render(
          &self,
          closed: Memo<bool>,
          on_action: impl Fn(DashboardAction) + Clone + 'static,
      ) -> impl IntoElement;
  }
  ```
- Refresh effect in `DashboardController::new`: reads `screen.get()`, `snapshot_signal.with(|s| s.revision)`, and `year.get()`. When `matches!(screen.get(), Screen::Dashboard)`, submits `Command::DailyActivity { from_ms: i64::MIN, to_ms: i64::MAX, offset_ms }` and `Command::NewPrompts { now_ms, offset_ms, seed: 0, deck: None }` (both `republish: false`). On `Outcome::DailyActivity(rows)`, sets `activity.set(rows)`. On `Outcome::New(prompts)`, sets `new_available.set(Some(distinct_card_count))`. Does NOT read `activity` or `new_available` inside the effect (no feedback loop).

- [ ] **Step 1: Write the failing end-to-end dashboard tests** in `crates/typr/tests/shell.rs`:
  - `an_empty_library_opens_on_the_dashboard_with_zero_activity`: start `App` on an empty library, wait for `"Reviewed today"`, `"No reviews yet"`, `"Activity"`, `"0 days"`.
  - `populated_dashboard_shows_activity_switches_year_and_opens_decks`: seed a temp DB with a deck `"Spanish"`, two cards, and `review_log` grades on today and in the previous year; start `App` at `window_size()`. Assert today's review count, recall %, streak, and `"Activity"` summary; switch `label:Activity year` to previous year and assert summary updates; press `role:button[Open Spanish]` and assert the card grid opens.
  - `grading_from_dashboard_returns_home_and_updates_stats_and_heatmap`: seed a due card in `"Spanish"`, start `App`, press `role:button[Review]`, grade `Remembered`, press Escape / Done to return -> asserts back on Dashboard (`"Reviewed today"`) with `"1"` reviewed today and `"100% recall"`.
  - `dashboard_new_available_subtracts_cards_learned_today`: set `new_per_day = 2`, create 3 new cards, graduate 1 card today -> start `App` and assert `"New available"` shows `1`, and pressing `"Study new"` launches a 1-card new session.
  - `pressing_review_on_a_dashboard_deck_starts_that_decks_session`: seed two decks (`"Spanish"` with a due card, `"Biology"` with a due card), press `role:button[Review Spanish]`, assert the session shows `"Reviewing Spanish"` and the Spanish card.
- [ ] **Step 2: Run the new tests to verify they fail.**
  Run: `cargo test -p typr --test shell dashboard`
  Expected: FAIL (`"Reviewed today"` never appears because startup is still `Screen::Library`).
- [ ] **Step 3: Implement shell wiring and update existing startup-grid tests.**
  - Implement `shell/dashboard.rs`, `screen.rs`, `shell/mod.rs`, `navigation.rs`, `study.rs`, and `editor.rs` as specified above.
  - In `bind_library_keys` (`shell/mod.rs:945`), allow `ShowPalette`, `ShowShortcuts`, `Settings`, `ToggleSidebar`, `StartDueSession`, `StartNewSession`, and `NewCard` when `matches!(screen.get(), Screen::Dashboard)`.
  - In `shell/mod.rs:638` (`EditorPresentation::Modal`), render `dashboard_view` under the modal when `state.selected_key().as_deref() == Some("home")`, else `library_view`.
  - Update existing tests that relied on startup landing on the card grid:
    - `tests/shell.rs`: add `fn open_all_cards(app: &mut Headless) -> Result<(), String>` pressing `role:treeitem[All cards]` for tests that immediately interact with the card grid or count sidebar badges (`the_decks_of_the_library_are_listed_with_their_due_counts`, `a_parent_deck_counts_the_cards_due_under_it`, etc.); update `the_library_opens_on_home_and_escape_returns_to_it` and `the_home_row_shows_the_library_from_another_screen` to assert `"Home"` opens the Dashboard (`"Reviewed today"` / `"Activity"`).
    - `tests/startup.rs`: `the_app_renders_twice_without_panicking` checks `"Reviewed today"` -> `Settings` -> `Escape` -> `"Reviewed today"`; `the_library_moves_with_the_arrow_keys` presses `"role:treeitem[All cards]"` before stepping with arrow keys.
    - `tests/library.rs`: press `"role:treeitem[All cards]"` in `start()`.
    - `tests/persistence.rs`: press `"role:treeitem[All cards]"` in tests that open `"role:button[gato]"` directly after launch.
- [ ] **Step 4: Run the entire test suite and token check.**
  Run: `cargo test --workspace && bash scripts/check-tokens.sh`
  Expected: PASS (every test across `typr-core` and `typr` passes).
- [ ] **Step 5: Commit.**
  `git add crates/typr/src/shell crates/typr/tests scripts/check-tokens.sh && git commit -m "feat(shell): wire Screen::Dashboard to Home with live activity refresh"`

---

### Task 6: Appearance, Accessibility, `DESIGN.md`, and Real-App Check

**Files:**
- Modify: `crates/typr/src/pages/mod.rs` (add `"dashboard"` to `NAMES`, between `"column"` and `"diagnostics"`)
- Modify: `crates/typr/tests/appearance.rs` (add `DashboardScreen`, `appearance_dashboard`, `appearance_dashboard_heatmap_levels`, and `"dashboard"` in `every_screen_has_a_light_and_dark_check`)
- Modify: `crates/typr/tests/a11y.rs` (add `the_dashboard_names_its_controls_and_survives_the_keyboard`)
- Modify: `DESIGN.md`

- [ ] **Step 1: Add the appearance and accessibility tests.**
  - `crates/typr/tests/appearance.rs`:
    - `DashboardScreen` rendering `dashboard(...)` with a deck `"Spanish"` and 4 activity days hitting levels `1..=4` (plus an empty day at level `0`).
    - `check!(appearance_dashboard, "dashboard", DashboardScreen, "text:Reviewed today", Token::MutedForeground)` (and verify `"text:Activity"` resolves to `Token::Foreground`).
    - `appearance_dashboard_heatmap_levels`: use `fill::<DashboardScreen>(scheme, "id:heatmap-...")` for one cell of each intensity level `0..=4` in both `ColorScheme::Light` and `ColorScheme::Dark`; assert each level resolves to a `Some` color, all 5 fills are distinct within each appearance, and each level's light fill differs from its dark fill.
    - Add `"dashboard"` to `checked` in `every_screen_has_a_light_and_dark_check` and to `typr::pages::NAMES`.
  - `crates/typr/tests/a11y.rs`:
    - `the_dashboard_names_its_controls_and_survives_the_keyboard`: verify `role:button[Review]`, `role:button[Study new]`, `label:Activity year`, `role:button[Open Spanish]`, `role:button[Review Spanish]`, and run `keyboard_pass(&mut app, "Activity")`.
- [ ] **Step 2: Run appearance and accessibility tests.**
  Run: `cargo test -p typr --test appearance --test a11y`
  Expected: PASS.
- [ ] **Step 3: Update `DESIGN.md`.**
  - Add a `## Dashboard` motion inventory table:
    - Heatmap cell hover: `ui::tooltip` fade + scale from `ENTER_SCALE`, `delay 300ms`, `INSTANT`; instant under reduced motion; `plays`.
    - Deck progress bars: `ui::progress` fill tone transition `FAST` (`180ms`), determinate width follows layout; instant under reduced motion; `plays`.
    - Deck card hover `"Review"` action: `opacity` reveal on hover/`focus_within`, no transition; `no motion`.
    - Stats strip and heatmap grid cells: `no motion` — draw immediately from the snapshot and query result.
  - Update `## Shared controls and overlays` prose to note `ui::progress` and `ui::tooltip` are now live in Study (Phase 4) and Dashboard (Phase 6).
  - Add a `Dashboard` entry to `## Elements`.
- [ ] **Step 4: Check the real app.**
  - Use the `run-typr` skill to capture the Dashboard on macOS in Light and Dark at `1920 × 1080` and `960 × 640` (and inspect `390pt`), with both an empty library and a seeded library (multi-day activity spanning multiple intensity levels + multiple decks). Open and inspect every screenshot; fix any clipping, spacing, alignment, or contrast defect found before recording the verdict in `DESIGN.md`.
- [ ] **Step 5: Run the full gate.**
  Run: `cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && bash scripts/check-tokens.sh`
  Expected: all clean, zero warnings.
- [ ] **Step 6: Commit.**
  `git add crates/typr/src/pages/mod.rs crates/typr/tests/appearance.rs crates/typr/tests/a11y.rs DESIGN.md && git commit -m "docs: add dashboard appearance checks, motion inventory and real-app review"`
