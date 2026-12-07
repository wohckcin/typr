# Mochi UI — Phase 4: Review / Study Experience Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the top-left study screen with Mochi's review surface: a dimmed canvas, a session header with progress and an overflow menu, a top-anchored `708pt` card that never moves on reveal, a grade bar with keycap hints beneath it, diagram faces drawn with their masks, and a "You're done!" summary that handles cram runs.

**Architecture:** `pages/study.rs` keeps `study` and `study_async` and their existing parameters; everything new the page needs from the shell arrives in one `Review` struct passed to `study_async`, and `study` fills it with defaults so the headless tests keep compiling. The page draws; `shell/study.rs` (`StudyController`) decides what a grade does (store write, or `Session::answer_here` for a cram), owns the sidebar collapse around a session, and answers the overflow menu's requests.

**Tech Stack:** Rust 1.100.1, `nsh-core 0.8.0`, `nsh-base 0.8.0`, `nsh-icon-lucide 0.2.3`, `nsh-testing 0.8.0` (`screen().layout(selector)` for bounds).

**Spec:** [2026-12-06-mochi-ui-phase-4-review-study-design.md](../specs/2026-12-06-mochi-ui-phase-4-review-study-design.md). Capability specs: [study-session/spec.md](../specs/study-session/spec.md), [visual-language/spec.md](../specs/visual-language/spec.md) ("The review surface holds one thing").

## Global Constraints

- **No typr-core changes.** Everything needed is already public on `Session`: `mode`, `grades`, `remaining`, `lines`, `asking`, `answer_here`, `next_wake`, `current`.
- **Banned in `pages/`, `components/` and `shell/`:** `px(`, `rgb(`, `rgba(`, `hsl(`, `hsla(` and `nsh_base::`. New sizes go in `ui/foundation/tokens.rs`. `scripts/check-tokens.sh` enforces it.
- **Geometry:**
  - Card column `max_w(tokens::reading_max_width())` (`708pt`), `w_full`, centred by `items_center` on a `flex_1` parent, top-anchored (no `justify_center`).
  - New token `tokens::review_card_min_height() -> Points` = `320pt`; new token `tokens::review_top_buffer() -> Points` = `48pt` (the space above the card).
  - Card padding `32pt` (`p_8`), gap between prompt and revealed side `24pt` (`gap_6`) around a `1pt` `Separator`.
  - Progress: the existing `ui::progress::Progress` (`6pt`).
- **Copy, exact:**
  - Header: `Reviewing {deck name}` from a deck, otherwise the scope title (`Due today`, `All cards`, `Tag: {path}`, `View: {name}`); `Cram` for a cram run. Counter `{reviewed} / {total}`.
  - Overflow menu: `Edit card`, `Reset history`, `Shuffle queue`, `Settings`, `Leave session`.
  - Buttons: `Show answer`, `Forgot`, `Remembered`.
  - Hints: `Show answer` before reveal; `Forgot` · `Remembered` · `Shuffle` · `Leave` after.
  - Refused grade: the existing `REFUSED` constant, unchanged.
  - Summary: `You're done!`, `Remembered {r} · Forgot {f} · {due} due now`, `Back to library`, `Cram`.
  - Cram summary: `{n} answers · nothing was scheduled` (`1 answer` when one), `Save as view…`, `Save`.
- **Keycaps read the keymap:** every hint label comes from `keymap::chord_of(Surface::Session, …)` and is drawn by `ui::status::Keycap`, formatted the way `ui::tooltip` formats its chord. A command with no binding draws no hint.
- **Motion:** progress fill `FAST` (already in `Progress`); reveal and grade buttons through `ui::button` (`PRESS_SCALE`, `FAST`); reveal, next card and summary have no motion. All honour `reduce_motion()`.
- **Commits:** conventional commits per task (`fix(study): …`, `feat(study): …`, `docs: …`), no push. Work on branch `feat/mochi-ui-phase-4`, created in place.

## Rulings made in this plan (the spec left them open)

- **R1. A cram grade is answered in the session.** `StudyController::render` sends `Command::Grade` today whatever the mode, so a cram run writes schedules, which `study-session/spec.md` forbids. (Found by reading `shell/study.rs:166-215`; `answer_here` has no caller outside typr-core tests. Not yet shown by a failing test — Task 1 does that first.) In `Mode::Cram` the grade calls `answer_here()` and bumps `version`; nothing reaches the bridge.
- **R2. Sidebar around a session.** Entering `Screen::Study` stores `sidebar_open` in `sidebar_before_study: Signal<Option<bool>>` and sets it `false`; leaving (Esc, `Back to library`, `Leave session`, Settings) restores it and clears the store. The shell's existing `faux-unhide-sidebar` button (`shell/mod.rs:603`) is the unhide control; the page draws no second one.
- **R3. Edit card ends the session.** `Edit card` leaves the session (R2 restore) and calls `EditorController::open(card)`. Coming back to the same review after saving waits for Phase 5's editor.
- **R4. Reset history asks first.** `Reset history` opens a `ui::dialog` confirm ("Reset this card's history?", `Reset` destructive, `Cancel`). Confirmed, it submits `Command::ResetHistory { card, key }` for the prompt on screen; a refusal sets the `REFUSED`-style banner text `The history was not reset.`. Hidden in a cram run, which writes nothing.
- **R5. Danger tone.** The progress bar is `ProgressTone::Danger` while `session.next_wake(now).is_some()` (a forgotten card is waiting to come back), otherwise `Strong`. Total is `grades().len() + remaining()`, so a relearned card grows the total.
- **R6. Forgot/Remembered keys.** The spec's `←`/`→` hints are not shown: in the keymap `←`/`→` are Back/Forward. Hints show the bound `F` and `J`.
- **R7. Deferred, recorded as known limits:** the cloze pill styling (`text_view` has no inline span hook, so a cloze shows its masked text as today), the optional "Show context" strip, and the summary's recently-viewed deck pills (no recent-decks state exists).

## Review Focus

1. **A cram answer changes nothing on disk.** Remembered and forgot in a cram leave every due date and the review log as they were. Pinned in Task 1 (`a_cram_answer_writes_no_review`).
2. **Revealing does not move the card.** The card's top y and width are identical before and after Show answer, for a short answer and for a three-sided card. Pinned in Task 2 (`the_card_stays_put_on_reveal`, `a_third_side_grows_the_card_downward`).
3. **A refused grade stays visible and answerable in the new layout.** Pinned in Task 4 (existing `a_refused_grade_leaves_the_card_answerable`, kept green).
4. **A diagram whose picture is missing still reviews.** It shows the caption and a muted frame with the masks, and Show answer still works. Pinned in Task 5 (`a_diagram_without_its_picture_still_reviews`).
5. **Leaving puts the sidebar back as it was.** Closed before the session stays closed after; open stays open. Pinned in Task 7 (`leaving_restores_the_sidebar`).

---

### Task 1: A cram answer writes nothing (R1)

**Files:**
- Modify: `crates/typr/src/shell/study.rs` (`render`)
- Test: `crates/typr/tests/shell.rs`

**Interfaces:**
- Produces: no new API. In `Mode::Cram`, `study_view`'s grade closure calls `Session::answer_here()` and never calls `dispatch_grade`, so neither `study` nor `study_async` reaches the store.

- [ ] **Step 1: Write the failing test** `a_cram_answer_writes_no_review` next to `x_crams_the_filtered_cards`, on the same on-disk fixture: press `x`, `Space`, `j`, `Space`, `f`, then Esc. Reopen the store at `root` the way the persistence tests do and assert the cram card's review-log count is `0` and its `due_at` equals the value read before the cram.
- [ ] **Step 2:** `cargo test -p typr --test shell a_cram_answer_writes_no_review` → FAIL (a review row exists).
- [ ] **Step 3: Implement.** `study_async`'s `on_grade` returns `Option<u64>`; returning `None` currently means "worker closed" and sets `refused`. Add a cram branch in `study_view`'s `grade` closure instead: when the mode is `Cram`, call `answer_here()`, bump `version`, and do not call `dispatch_grade`. This keeps the rule in the page, where both `study` and `study_async` share it.
- [ ] **Step 4:** the test passes, and `cargo test -p typr --test study a_cram_session_asks_its_cards` still passes.
- [ ] **Step 5:** `git commit -m "fix(study): answer cram grades in the session, not the store"`

### Task 2: Canvas and a card that stays put

**Files:**
- Modify: `crates/typr/src/ui/foundation/tokens.rs` (two tokens), `crates/typr/src/pages/study.rs`
- Test: `crates/typr/tests/study.rs`, `crates/typr/tests/tokens.rs`

**Interfaces:**
- Produces: `tokens::review_card_min_height() -> Points` (`320pt`), `tokens::review_top_buffer() -> Points` (`48pt`). Test ids `review-canvas` (the backdrop, `bg(tokens::review_backdrop)`) and `review-card` (the `Surface`).

- [ ] **Step 1: Write the failing tests** in `tests/study.rs`:
  - `the_card_stays_put_on_reveal`: viewport `960×640`; read `layout("id:review-card")` bounds, press `Space`, read again; assert `origin.y` and `size.width` equal, `size.height >= 320.0`, and `size.width <= 708.0`.
  - `a_third_side_grows_the_card_downward`: `Entry::sides(1, ["One", "Two", "Three"], 0)`, two reveals; `origin.y` unchanged after each.
  - `the_card_is_centred`: card centre x is within `1pt` of `review-canvas` centre x.
  - In `tests/tokens.rs`, assert the two new token values.
- [ ] **Step 2:** `cargo test -p typr --test study the_card` → FAIL (no `review-card` id).
- [ ] **Step 3: Implement** in `study_view`: a `review-canvas` `flex_1` column, `items_center`, `pt(tokens::review_top_buffer())`, `px_4`; inside it a `w_full` `max_w(reading_max_width())` column holding the card `Surface` (`p_8`, `min_h(review_card_min_height())`, `test_id("review-card")`). The card body is `Session::lines()`: the first line in `foreground`, each later line after a `Separator` with `gap_6`. Wrap the canvas in `scroll()` so a tall card scrolls the page, not the card.
- [ ] **Step 4:** the three tests pass; `cargo test -p typr --test study` all pass.
- [ ] **Step 5:** `git commit -m "feat(study): centre a top-anchored review card on the dimmed canvas"`

### Task 3: Session header — title, progress, counter, overflow menu

**Files:**
- Modify: `crates/typr/src/pages/study.rs`, `crates/typr/src/shell/study.rs`
- Test: `crates/typr/tests/study.rs`

**Interfaces:**
- Produces in `pages::study`:
  - `pub struct Review { pub title: SharedString, pub attachments: std::path::PathBuf, pub on_action: Rc<dyn Fn(ReviewAction)> }` with `impl Default` (title `"Review"`, empty path, no-op action).
  - `pub enum ReviewAction { Edit(Id), ResetHistory(Id, String), Cram, SaveView(String) }` (`Cram` and `SaveView` are used by Task 6).
  - `study_async(session, version, refused, review: Review, on_grade, on_leave, on_settings)`; `study` keeps its four parameters and passes `Review::default()`.
  - Test ids `review-progress`, `review-counter`, `review-menu`.
- Consumes: `StudyController` gains `title_of(&self, key: Option<&str>) -> SharedString` built from the sidebar's selected key and the snapshot (deck name, scope titles from Global Constraints), and remembers the title when a session starts.

- [ ] **Step 1: Write the failing tests:**
  - `the_header_counts_what_is_reviewed`: two-card session; `text:0 / 2` shown; reveal + remember; `text:1 / 2`.
  - `the_menu_offers_the_session_commands`: press `review-menu`; each of the five menu labels is shown.
  - `shuffle_queue_in_the_menu_keeps_the_session`: three cards, menu → `Shuffle queue`; the menu closes, the counter still reads `0 / 3` and `role:button[Show answer]` is shown. (The order itself is typr-core's, already tested there.)
- [ ] **Step 2:** run → FAIL.
- [ ] **Step 3: Implement** a header row above the canvas: title (`text_sm`, `muted_foreground`), `Progress` (`flex_1`, value `reviewed / total * 100`, tone per R5), counter (`tabular_nums` if the text API has it, `text_xs`), and `ui::menu::menu_of` behind an `IconButton` with `Lucide::Ellipsis` (use the name 0.2.3 exports). `Edit card` and `Reset history` call `on_action`; `Shuffle queue`, `Settings`, `Leave session` reuse the closures the key handlers already use. Update the shell call site to pass `Review`.
- [ ] **Step 4:** pass; `cargo test -p typr --test study --test shell` green.
- [ ] **Step 5:** `git commit -m "feat(study): add the review header with progress and the session menu"`

### Task 4: Grade bar and keycap hints under the card

**Files:**
- Modify: `crates/typr/src/pages/study.rs`
- Test: `crates/typr/tests/study.rs`, `crates/typr/tests/keymap.rs`

**Interfaces:**
- Produces: test ids `review-actions` (button row) and `review-hints` (keycap row).

- [ ] **Step 1: Write the failing tests:**
  - `the_hints_sit_under_the_card`: `layout("id:review-hints")` `origin.y` ≥ card bottom; before reveal the hints contain `Space` and `Show answer`; after reveal `F`, `J`, `R`, `Esc`.
  - `the_grade_buttons_sit_under_the_card`: `review-actions` `origin.y` ≥ card bottom, horizontally centred on the card (±1pt).
  - In `tests/keymap.rs`, `a_rebound_reveal_moves_its_hint`: rebind Reveal the way the existing rebinding test does; the hint shows the new chord.
- [ ] **Step 2:** run → FAIL.
- [ ] **Step 3: Implement** a `gap_3` `items_center` column under the card: the action row (`Show answer` as `Variant::Primary`; after reveal `Forgot` `Variant::Destructive` and `Remembered` `Variant::Default`, both `Size::Lg`), then the hint row in `muted_foreground` `text_xs`, pairs separated by `·`, one `Keycap` per bound chord (R6). Keep the `REFUSED` line under the hints. Remove the old `{n} left` line; the header counter replaces it.
- [ ] **Step 4:** pass; `a_refused_grade_leaves_the_card_answerable` and `the_keyboard_reveals_and_grades_as_the_keymap_says` still pass.
- [ ] **Step 5:** `git commit -m "feat(study): put the grade bar and keycap hints beneath the card"`

### Task 5: Diagram faces in review

**Files:**
- Modify: `crates/typr/src/pages/study.rs`
- Test: `crates/typr/tests/study.rs`

**Interfaces:**
- Consumes: `Session::asking() -> Option<&Face>`, `Face::picture() -> Option<(&str, Option<&str>, &[MaskRect])>`, `Face::unmasks()`, `pages::editor::cover_box(size, rect)`, `Review.attachments`.
- Produces: test ids `review-diagram`, `review-mask` (hidden) and `review-mask-shown` (revealed).

- [ ] **Step 1: Write the failing tests** using `Entry::mask_group` with two masks in the active group and one in another:
  - `a_diagram_masks_its_group_until_revealed`: `count("id:review-mask") == 2` before reveal; after reveal `0`, and `count("id:review-mask-shown") == 2`.
  - `a_diagram_without_its_picture_still_reviews`: `attachments` points at an empty temp dir; caption text shows, `review-diagram` has non-zero bounds, Show answer then Remembered completes the session.
- [ ] **Step 2:** run → FAIL (pictures are skipped today; `lines()` ignores them).
- [ ] **Step 3: Implement** inside the card: when `asking()` (or the last revealed face) is a picture, draw the image from `attachments.join(path)` scaled to the card width, with each active-group rect placed by `cover_box`: before reveal opaque `bg(tokens::muted)`; after reveal `border_1` `border_color(tokens::success)` with no fill. A missing file draws a `muted` frame at a 4:3 ratio. Caption below in `muted_foreground`. Pass `attachments_root(root)` from the shell in `Review`.
- [ ] **Step 4:** pass.
- [ ] **Step 5:** `git commit -m "feat(study): draw diagram faces with their masks in review"`

### Task 6: "You're done!" summary and the cram summary

**Files:**
- Modify: `crates/typr/src/pages/study.rs`, `crates/typr/src/shell/study.rs`
- Test: `crates/typr/tests/study.rs`, `crates/typr/tests/shell.rs`

**Interfaces:**
- Consumes: `ReviewAction::Cram`, `ReviewAction::SaveView(name)`.
- Produces: `StudyController` keeps `last_cram: Signal<Option<ViewSpec>>`, set in `cram(spec)`. `Cram` re-runs `cram` on the current workspace spec (the shell's existing `cram` closure); `SaveView(name)` submits `Command::CreateView` with `last_cram` unchanged, then confirms with the shell's toasts.

- [ ] **Step 1: Write the failing tests:**
  - Update `the_summary_reports_both_grades_and_the_way_back` to the new copy: `You're done!`, `Remembered 1 · Forgot 0 · {due} due now`, `role:button[Back to library]`, `role:button[Cram]`.
  - `a_cram_summary_says_nothing_was_scheduled` (`Cramming` probe, one card remembered): `text:1 answer · nothing was scheduled` (singular for one) and `role:button[Save as view…]`.
  - In `tests/shell.rs`, `saving_a_cram_as_a_view`: cram the fixture, finish, `Save as view…`, type `Exam drill`, `Save`; the sidebar shows `Exam drill` and selecting it lists the same cards. A cram finished without saving creates no view.
- [ ] **Step 2:** run → FAIL.
- [ ] **Step 3: Implement** the summary as a centred `Surface` in the same column as the card: `Lucide::CircleCheck` (0.2.3's name for `CheckCircle2`) in `success`, heading `text_xl` bold, the stats line, then buttons (`Back to library` `Primary`, `Cram` `Default`). In cram mode the stats line is the cram copy and `Save as view…` reveals an inline `ui::input` plus `Save`; an empty name keeps `Save` disabled.
- [ ] **Step 4:** pass.
- [ ] **Step 5:** `git commit -m "feat(study): show the done summary and save a cram as a view"`

### Task 7: Shell wiring — sidebar, Edit card, Reset history (R2–R4)

**Files:**
- Modify: `crates/typr/src/shell/mod.rs`, `crates/typr/src/shell/study.rs`
- Test: `crates/typr/tests/shell.rs`

**Interfaces:**
- Consumes: `sidebar_open: Signal<bool>` (`shell/mod.rs:189`), `EditorController::open(Id)`, `ui::dialog`.
- Produces: `StudyController::new` takes `sidebar_open: Signal<bool>`; private `enter()` / `leave()` implement R2 and every exit path calls `leave()`.

- [ ] **Step 1: Write the failing tests:**
  - `a_session_hides_the_sidebar`: start Review due; `id:faux-unhide-sidebar` is shown.
  - `leaving_restores_the_sidebar`: open → session → Esc → sidebar open; closed (⌘\\ or the collapse action) → session → Esc → still closed.
  - `edit_card_opens_the_editor_on_that_card`: menu → `Edit card`; the editor shows that card's text.
  - `reset_history_asks_then_resets`: grade a card once outside the session, start a session on it, menu → `Reset history` → `Cancel` leaves the log; again → `Reset` empties it. Not offered in a cram.
- [ ] **Step 2:** run → FAIL.
- [ ] **Step 3: Implement** per R2–R4.
- [ ] **Step 4:** pass; `cargo test -p typr --test shell` green.
- [ ] **Step 5:** `git commit -m "feat(study): collapse the sidebar for a session and wire the session menu"`

### Task 8: Appearance, docs and the full check

**Files:**
- Modify: `crates/typr/tests/appearance.rs`, `DESIGN.md`, `docs/specs/study-session/spec.md`, `docs/specs/visual-language/spec.md`

- [ ] **Step 1:** Extend the `appearance_study` probe to check `review_backdrop` on `id:review-canvas`, `card` on `id:review-card`, `foreground` on the prompt and `muted_foreground` on the hints, in Light and Dark.
- [ ] **Step 2: `DESIGN.md`.**
  - "Study session and review" motion table: add the progress fill (`FAST`, instant under reduced motion) and the reveal button press (`PRESS_SCALE`, `FAST`); keep reveal/next/summary as no motion.
  - Replace "study sits in the top-left of an empty window" in the review table with the fixed state once screenshots confirm it.
- [ ] **Step 3: Known limits** in `study-session/spec.md` (same style as `sidebar/spec.md`): R3 (edit ends the session), R7 (cloze pill, context strip, recent decks). In `visual-language/spec.md` note R6.
- [ ] **Step 4: Full set:** `cargo test --workspace`, `cargo clippy -p typr --all-targets -- -D warnings`, `bash scripts/check-tokens.sh`, `mise exec -- nsh check`, `mise exec -- nsh test` — all pass.
- [ ] **Step 5: Screenshots** with the run-typr skill, light and dark, `960×640` and `1920×1080`: prompt, revealed, a diagram card, the done summary, the cram summary. A blank frame or a card in the top-left is a failure.
- [ ] **Step 6:** `git commit -m "docs: record phase 4 review motion and limits"`
