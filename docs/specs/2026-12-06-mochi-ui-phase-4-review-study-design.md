# Mochi UI — Phase 4: Review / Study Experience

Date: 2026-12-06 · Status: accepted

## Intent and Context

Replace `typr`'s current top-left-aligned `pages/study.rs` screen (explicitly flagged as broken layout in `DESIGN.md`) with Mochi's centered, distraction-free review surface (`memo_views_pages_review_*`): a dimmed `review-backdrop` canvas, slim top progress bar with counter, centered `708pt` elevated flashcard that never shifts its outer frame on reveal, bottom floating grade bar with `Keycap` hints outside the card, and Mochi's celebratory Review Done summary.

## Goals, Non-Goals, and Anti-Goals

### Goals
- **Dimmed Review Canvas**: Work area fills with `tokens::review_backdrop()` (`rgb(247,247,247)` light / `rgb(36,36,38)` dark) and centers the card horizontally (`max_w 708pt`) with Mochi's proportional top buffer (`top-buffer`).
- **Top Session Chrome**:
  - Left: Faux unhide-sidebar `IconButton` when sidebar is collapsed + deck/scope breadcrumb (`"Reviewing Biology"` or `"Due today"`).
  - Center/Top: Mochi `ui::progress::progress` (`6pt` tall pill track) showing `reviewed / total` completion, switching to `ProgressTone::Danger` when relearning lapsed cards, paired with `"3 / 12"` tabular counter.
  - Right: Overflow `Menu` (`MoreHorizontal`) offering `Edit card` (opens Phase 5 editor on current card), `Reset history` (`Command::ResetHistory`), `Shuffle queue` (`r`), `Settings` (`,`), and `Leave session` (`Esc`).
- **Centered Flashcard (`Surface`)**:
  - Uses Phase 1's `Surface` (`card-box`, `8pt` radius, `2px` bottom lip, `elevation::card()`) with generous `32pt` padding (`memo_views_pages_review_card_card-md-class`).
  - **Top-anchored stable reveal** *(updated in `docs/specs/visual-language/spec.md` to match Mochi)*: Card sits in a top-anchored centered container (`min_h 320pt`) so revealing the answer never shifts the card's top edge or width; short/medium answers fit within `min_h`, while tall answers expand downward naturally.
  - **Side cards (`---`)**: Prompt side stays on top; revealed side(s) appear below separated by `24pt` spacing and a subtle `1pt` `Separator` (`review_card_divider`).
  - **Cloze (`{{...}}`)**: Unrevealed target group shows a clickable/highlighted `cloze-surface` pill (`[…]` or group hint); revealing swaps the pill inline to the answer in `cloze-hover` / subtle highlight without shifting surrounding lines.
  - **Diagram cards**: Renders the diagram image with group mask rectangles overlaid; active group masks are opaque until reveal, then become translucent/dashed to show the underlying label.
  - **Optional "Show context" bar**: Subtle top strip inside/above the card when the card belongs to a sub-deck or has parent notes (`memo_views_pages_review_card_show-context-container`).
- **Bottom Floating Action & Shortcut Bar** (outside the card, centered beneath it):
  - *Before reveal*: Centered `Variant::Inverted` (or `Default`) `"Show answer"` button + `Space` `Keycap` hint below.
  - *After reveal*: Side-by-side `Forgot` (`Variant::Destructive`, `←` / `F` `Keycap`) and `Remembered` (`Variant::Default` or `Primary`, `→` / `J` `Keycap`) buttons + subtle `Back` (`←`) / `Shuffle` (`R`) hint strip in `muted_foreground`.
  - Preserves `REFUSED` error banner (`"The grade was not saved. Grade again to retry."`) if store persistence fails.
- **Deck Scoping & Cram Sessions** *(per `docs/specs/study-session/spec.md`)*:
  - `StudyController::start` passes `Some(deck_id)` to `DuePrompts` / `NewPrompts` when launched from a deck (and descendants), or `None` from library-wide views (`Home`, `Due today`, `All cards`).
  - `Command::CramSession` (`x` / `"Cram"` button) launches `Session::cram` (`Mode::Cram`) over all `prompt_keys()` of the cards matching the active `ViewSpec` / filter, ignores the daily new-card cap, calls `Session::answer_here()` instead of `Command::Grade` so no schedules/logs are written, and repeats forgotten cards until remembered.
- **Review Done Screen** (`memo_views_pages_review_done_*`):
  - Centered summary card showing completion icon (Lucide `CheckCircle2` in `success`), `"You're done!"` heading, reviewed / remembered / forgot stats, `"Back to library"` (`Primary`) + `"Cram"` (`Default`) buttons, and clickable recently-viewed deck pills.
  - When `session.mode() == Mode::Cram`, displays the cram-specific summary per `study-session/spec.md` (states how many answers were given and that nothing was scheduled, plus offers `"Save as view…"` to store the cram `ViewSpec` via `Command::CreateView`).

### Non-Goals
- Changing FSRS-5 or fixed scheduling math in `typr-core::session::Session`.
- Adding audio/TTS playback controls (not in `typr-core` yet).

### Anti-Goals
- Putting keyboard shortcut hints inside the flashcard box (must sit beneath the card per `visual-language/spec.md`).
- Shifting card bounds or scrolling the prompt away when `"Show answer"` is pressed.
- Breaking existing `Surface::Session` / `Surface::Summary` bindings in `keymap.rs`.

## Constraints

- Pure Rust NSH; must keep `study` and `study_async` signatures (or clean wrappers) compatible with `tests/study.rs`, `tests/shell.rs`, and `tests/appearance.rs`.
- Cloze and diagram reveals read directly from `typr_core::session::Session` state.

## Approaches Considered

1. **Approach A — Centered Floating Canvas Inside Shell Work Area *(chosen)***
   - Renders inside `Screen::Study` using `review_backdrop`, `max_w 708pt` card, top progress header, and bottom floating action bar, optionally collapsing the sidebar automatically when entering review (with the unhide button in the top-left).
   - *Trade-off*: Matches Mochi's desktop review window seamlessly while keeping single-window NSH navigation.
2. **Approach B — Modal Overlay Over Library *(rejected)***
   - Makes long study sessions feel cramped and obscures top-bar progress.
3. **Approach C — Separate OS Study Window *(rejected)***
   - Multi-window state sync adds complexity with no user request for it.

## Design Details

### 1. Card Frame & Stability (`pages/study.rs`)
- Wrap the card in a top-anchored centered column (`w_full`, `max_w(tokens::reading_max_width())`, `708pt`) inside `flex_1().items_center()` with Mochi's proportional top buffer (`top-buffer` spacing, **not** `justify_center`) so the card's top y-coordinate never jumps when height changes.
- Give the card `min_h(tokens::review_card_min_height())` (`320pt`) so standard answers appear inside the frame without resizing it, while very tall answers expand downward smoothly.
- For `Session::lines()`, style prompt sides vs newly revealed sides cleanly (prompt in `foreground`, newly revealed sides below a subtle `1pt` `Separator`, with `scroll()` if a card exceeds the viewport).

### 2. Grading Bar & Keycaps
- Two-tier bottom area beneath the card (`gap_3`, `items_center`):
  1. Primary action row (`Show answer` before reveal; `Forgot` + `Remembered` after reveal, matching `Size::Lg` / comfortable click targets).
  2. Secondary muted hint row: `Keycap("Space") "Show answer"` or `Keycap("F") "Forgot"  ·  Keycap("J") "Remembered"  ·  Keycap("R") "Shuffle"  ·  Keycap("Esc") "Leave"` (dynamically read from `keymap::chord_of(Surface::Session, ...)` so rebindings stay accurate).

### 3. Diagram & Cloze Rendering in Study
- **Cloze**: Render masked spans using `cloze-surface` pill styling before reveal and highlighted answer text after reveal.
- **Diagram**: Render attached diagram image centered inside the card with `MaskRect` overlays matching `Session`'s active mask group (opaque `inverted` / `muted` mask pre-reveal; subtle `success` outline post-reveal).

## Verification & Motion Inventory

- **Motion Inventory (`DESIGN.md`)**:
  - Top `Progress` bar fill: `FAST` (`180ms`) width transition (instant under reduced motion).
  - Grade & reveal button press: `PRESS_SCALE` (`0.97`), `FAST` (no scale under reduced motion).
  - Answer reveal: `no motion` — appears in place inside the stable card frame so reading starts immediately.
- **Tests**:
  - `tests/study.rs` & `tests/shell.rs`: verify reveal, Forgot/Remembered grading, `REFUSED` retry banner, Back, Shuffle, Leave, and Review Done summary.
  - `tests/appearance.rs`: verify `study` in Light and Dark (`review_backdrop`, `card`, `foreground`, `muted_foreground`).
  - Layout test verifying the review card's top y-coordinate and width remain identical before and after reveal.

## What's Left to the Builder

- Wire `Edit card` from the review overflow menu to open Phase 5's editor (or existing `EditorController`) and refresh the active card on save.
- Decide whether auto-collapsing the sidebar on `Screen::Study` entry should restore the user's prior collapse state on leave (recommended: yes, save and restore `sidebar_collapsed_before_study`).
