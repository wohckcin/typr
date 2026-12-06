# Mochi UI — Phase 6: Dashboard & Activity Heatmap

Date: 2026-12-06 · Status: accepted

## Intent and Context

Implement Mochi's `Home` Dashboard (`memo_views_pages_dashboard_*`) as a first-class screen (`Screen::Dashboard`) wired to the sidebar's `Home` row: Today's stats strip, Mochi's 53-week GitHub-style Activity Heatmap with year selector and hover tooltips, and a responsive Deck Progress grid showing due/new queues and mastery bars — backed by real SQLite `review_log` data from `typr-core`.

## Goals, Non-Goals, and Anti-Goals

### Goals
- **Small `typr-core` Read-Only Addition**:
  - Add `DayActivity { pub day_epoch_ms: i64, pub reviews: u32, pub lapses: u32 }` and `Command::DailyActivity { from_ms: i64, to_ms: i64, offset_ms: i64 }` -> `Outcome::DailyActivity(Vec<DayActivity>)` to `crates/typr-core`, querying `review_log` grouped by local study day (`(at + offset_ms) / DAY_MS`) for accurate heatmap buckets and streak calculation.
- **Dashboard Page (`crates/typr/src/pages/dashboard.rs`)**:
  - Centered `max_w 960pt` scrollable container on `tokens::background()` with `p_6`, `gap_6`.
  - **Today's Stats Strip** (`todays-stats`): 4 balanced `Surface` cards (`big-number` `28pt` bold + muted header):
    1. *Reviewed today* (with today's recall % subtitle).
    2. *Due today* (with quick `Variant::Inverted` `"Review"` button launching `Queue::Due`).
    3. *New available* (remaining under `settings.new_per_day`, with `"Study new"` button).
    4. *Current streak* (consecutive local study days + 30-day review count).
  - **Activity Heatmap** (`memo_views_pages_dashboard_heatmap_*`):
    - Header row: `"Activity"` title + Year `Select` (listing years present in activity or current year) + summary count (`"N reviews in YYYY"`).
    - 7-row (Sun–Sat, labelled Mon/Wed/Fri) × 53-column grid of rounded `3pt` cells (`11–12pt` square, `2pt` gap) with month labels (`Jan`..`Dec`) aligned along the top.
    - 5 intensity levels (`0`, `1–5`, `6–15`, `16–30`, `31+`) mapped to `theme.json` `chart-1`..`chart-5` (empty cell `muted` -> light-to-deep Mochi green in Light and Dark).
    - Hovering any day cell shows a `ui::tooltip` (`"14 reviews on Nov 12, 2026"`).
    - Bottom `Less [5 cells] More` legend.
  - **Deck Progress Grid** (`stats-grid-container`):
    - Responsive grid (`min 280pt` columns) of top-level live decks: deck name, `due` / `new` count badges, `ui::progress::progress` bar showing `(learned / total_prompts)` mastery, and hover `"Review"` action.

### Non-Goals
- Multi-device sync stats or cloud leaderboards (local `review_log` only).
- Complex multi-series line/bar charts beyond Today's stats, the year heatmap, and per-deck progress bars.

### Anti-Goals
- N+1 per-card `Command::History` loops from the UI thread to build the heatmap.
- Hardcoding hex green shades in `dashboard.rs` (all 5 heatmap shades live in `theme.json` `chart-1`..`chart-5` and `tokens.rs`).

## Constraints

- Pure Rust NSH; `dashboard.rs` must pass `scripts/check-tokens.sh`, `tests/tokens.rs`, and `tests/appearance.rs` (add `"dashboard"` to `pages::NAMES` and `tests/appearance.rs`).
- Respects `crate::day_offset::local_offset_ms()` so day boundaries match `typr-core`'s study-day rollover.

## Approaches Considered

1. **Approach A — Dedicated `Command::DailyActivity` in `typr-core` + Token-Styled 7×53 Grid *(chosen)***
   - One indexed SQL query returns 365 day buckets in <1ms; UI renders exact 7×53 grid cells with `ui::tooltip` per cell.
   - *Trade-off*: Adds one small read-only command to `typr-core`, giving exact Mochi heatmap geometry and tooltips.
2. **Approach B — Aggregate `Command::History` Per Card in UI *(rejected)***
   - Too slow and chatty on large libraries.
3. **Approach C — `nsh_base::plot` Heatmap**
   - Possible alternative, but custom `view()` grid gives exact Mochi cell sizing, `2pt` gaps, month/weekday label alignment, and per-cell `Tooltip` triggers cleanly.

## Design Details

### 1. `theme.json` Heatmap Tokens
- Update `chart-1`..`chart-5` in `theme.json` from shadcn grayscale to Mochi's activity green scale (Light: `#ebedf0` / `rgba(51,51,51,0.06)` -> `#9be9a8` -> `#40c463` -> `#30a14e` -> `#216e39`; Dark: `rgba(255,255,255,0.05)` -> `#0e4429` -> `#006d32` -> `#26a641` -> `#39d353`) and expose `tokens::heatmap_level(0..=4)` in `tokens.rs`.

### 2. Refresh Lifecycle
- `shell` triggers `Command::DailyActivity` when entering `Screen::Dashboard`, when switching the heatmap year, and whenever `snapshot.revision` increments after a study grade.

## Verification & Motion Inventory

- **Motion Inventory (`DESIGN.md`)**:
  - Heatmap cell hover: `Tooltip` entrance/exit (`delay 300ms`, `INSTANT` opacity).
  - Deck progress bars: `FAST` (`180ms`) fill width (instant under reduced motion).
  - Stats and grid cells: `no motion` — draw immediately from the snapshot/query result.
- **Tests**:
  - `typr-core`: unit tests for `Command::DailyActivity` grouping across `offset_ms` boundaries and date ranges.
  - `typr`: headless dashboard tests verifying empty-log state, populated stats/streak, year switch, and Review CTA launch.
  - `tests/appearance.rs`: `"dashboard"` checked in Light and Dark.

## What's Left to the Builder

- Verify SQLite date-bucketing index usage on `review_log(at)` and exact epoch-day arithmetic with `offset_ms`.
- Choose clean cell size token (`12pt` desktop, shrinking gracefully or horizontal-scrolling at narrow viewports so 53 columns never clip).
