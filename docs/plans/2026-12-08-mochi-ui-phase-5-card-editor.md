# Mochi UI — Phase 5: Card Editor (Modal & Inline) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the full-work-area editor (unlabelled preview strip, stretched Save/Attach) with Mochi's card editor. It opens as a `780pt` modal over the library, expands to a `708pt` full-screen column, and is embedded inline in Column and Notebook. It gets a header with a deck picker, Edit/Split/Preview, an overflow menu and Close, a compact bottom toolbar, and a collapsible inspector with tags, pin, reverse, links and review history.

**Architecture:** `pages/editor::Editor` stays the one editor component (it is the spec's `CardEditorBody`; it is not renamed, so no test import breaks). It gains props for presentation, mode, deck and inspector data, plus events for each new control. `shell/editor.rs` (`EditorController`) owns every piece of state that has to survive a remount: draft text, unsaved field values, mode, inspector open, presentation and history rows. That is how Modal ↔ FullScreen keeps the draft: the component remounts and reads it back. `Screen::Editor(id)` stays the route. The presentation signal decides whether the shell draws the library with the editor in a `dialog_flush` above it, or the editor in place of the library.

**Tech Stack:** Rust 1.100.1, `nsh-core 0.8.0`, `nsh-base 0.8.0`, `nsh-icon-lucide 0.2.3`, `nsh-testing 0.8.0`.

**Spec:** [2026-12-06-mochi-ui-phase-5-card-editor-design.md](../specs/2026-12-06-mochi-ui-phase-5-card-editor-design.md). Capability spec: [card-editor/spec.md](../specs/card-editor/spec.md).

## Global Constraints

- **No typr-core changes.** Every command needed exists: `MoveCard{id,deck}`, `SetTags{card,tags}`, `SetPinned{card,pinned}`, `SetCardReverse{card,reverse: Option<bool>}`, `ArchiveCard{id,archived}`, `TrashCard{id}`, `History{card}` → `Outcome::History{rows: Vec<ReviewRow>, reviews}`, `ResetHistory{card,key}`. Card data comes from `CardSummary` (`tags, pinned, reverse, deck, references, backlinks: Vec<CardRef>`). The preview size is `Settings::preview_font_size`.
- **Banned in `pages/`, `components/`, `shell/`: `px(`, `rgb(`, `rgba(`, `hsl(`, `hsla(`, `nsh_base::`.** New sizes go in `ui/foundation/tokens.rs`. Every new `pages/editor/*.rs` file is added to the `screens` array in `scripts/check-tokens.sh`.
- **Geometry:**
  - New token `tokens::editor_modal_width() -> Points` = `780pt`. The modal's `max_h` is 85% of the overlay, using nsh's percentage length; the body scrolls inside it.
  - Full screen uses `max_w(tokens::reading_max_width())` (`708pt`), centred, top-anchored.
  - New token `tokens::inspector_width() -> Points` = `280pt`.
  - Edit-mode source padding is `32pt` horizontal (`px_8`).
- **Copy, exact:**
  - Header: `note` / `1 prompt` / `N prompts`, `Saved` / `Unsaved`, `Edit` `Split` `Preview`, `Save`. Icon labels: `Card info`, `Expand`/`Shrink`, `More`, `Close`.
  - Overflow menu: `Pin card`, `Reverse sides`, `Archive card`, `Delete card`.
  - Toolbar: `+ Add side`, `Hide text`, `Attach image…`, `Make it a diagram…`.
  - Preview pane label: `Preview`.
  - Inspector headings: `Tags`, `Card options`, `Links`, `Review history`. Controls: `Pin to top`; Reverse `Inherit deck` / `On` / `Off`; `References`, `Backlinks`, `Reset history…`.
  - Leave dialog text stays as it is now.
- **Motion:**
  - The modal open/close uses the dialog's existing `ModalAnimation`, which is `None` under reduced motion. The spec's `ENTER_SCALE` is not added to `ui::dialog` (R8).
  - Drawer toggle, mode switch and expand have no motion.
  - Buttons press through `ui::button`.
- **Keys:** every existing `Surface::Editor` binding stays. Add `⌘I` → `ToggleHistory` alongside `h`.
- **Commits:** one conventional commit per task (`feat(editor): …`, `fix(editor): …`, `test(editor): …`, `docs: …`), no push. Work on branch `feat/mochi-ui-phase-5`.
- **Review:** after each task, open its diff in a Hunk pane beside the session: `rex split -- hunk diff HEAD~1`, or `hunk diff --watch` while working. The user reviews there before the next task starts.

## Rulings made in this plan (the spec left them open)

- **R1. One editor, state in the controller.** `EditorController` gains these fields:
  - `presentation: Signal<EditorPresentation>`, which resets to `Modal` on every `open`.
  - `mode: Signal<EditorMode>`, which defaults to `Split` and persists for the session.
  - `info_open: Signal<bool>`.
  - `fields: Rc<RefCell<Option<Vec<(String, String)>>>>`, the unsaved template values.
  - `history: Signal<Vec<ReviewRow>>`.

  The `Editor` component seeds its local signals from props and reports changes through events. A remount therefore loses nothing.
- **R2. Leaving the modal goes through the guard.** `dialog_flush` sets its `open` signal false on Escape or a backdrop press. The shell turns that into a leave request:
  - An effect sees `open == false` while `Screen::Editor` is shown.
  - It sets `open` back to `true` and bumps `leave_request: Signal<u32>`.
  - `Editor` takes that as a prop and runs the same path as `Close`: it asks when dirty and leaves when clean.
- **R3. Close replaces Back.** The header's left Ghost `Back` becomes a right-hand `Close` icon button. `Delete` moves into the overflow menu. Tests asserting the `Back` order are updated.
- **R4. Overflow actions.**
  - `Pin card` is checked when `pinned` and toggles it.
  - `Reverse sides` is checked when the effective reverse is on, and sends `Some(!checked)`.
  - `Archive card` sends `ArchiveCard{archived:true}` and leaves without asking. The draft stays stored, as it does for Delete today.
  - `Delete card` is the existing `EditorEvent::Delete`.
- **R5. Toolbar inserts at the caret** through the existing `insert_at_caret`:
  - `+ Add side` inserts `\n---\n`.
  - `Hide text` inserts `{{}}`.

  Wrapping a selection is out of scope. `ui::editor` exposes no selection; this is recorded as a limit.
- **R6. Inspector history.**
  - The controller submits `History{card}` on `open`, and again after every successful `ResetHistory`.
  - `history::Record` gains `key` and a `remembered: bool`. The grade cell becomes a badge: `Remembered` on the success surface and `Forgot` on the destructive surface.
  - `Reset history…` opens a `ui::dialog` confirm, reusing the Phase 4 copy ("Reset this card's history?", destructive `Reset`, `Cancel`). It sends one `ResetHistory` per distinct key.
- **R7. Inline means no Close, Expand or leave guard.** The draft is stored on every keystroke through `SetDraft`, so moving to another card loses nothing. It reopens marked `Unsaved`.
  - Column's right pane shows the inline editor for the chosen card.
  - Notebook swaps the pressed card's text for the inline editor, one card at a time, through `editing: Signal<Option<Id>>`.
- **R8. Deferred, recorded in DESIGN.md as known limits:**
  - The `1.8` line-height: `ui::editor` has no line-height prop.
  - The modal's `ENTER_SCALE` entrance.
  - Selection-wrapping for `Hide text`.
  - Wiring the dead `s` Save and rectangle bindings. They stay as they are.

## Review Focus

1. **Expanding with an unsaved template field edit keeps it.** Today `fields` live only in the component. Pinned by Task 3 `expanding_keeps_an_unsaved_field_value`.
2. **A backdrop click on a dirty modal asks instead of closing.** Pinned by Task 3 `a_backdrop_press_on_a_dirty_modal_asks`.
3. **Typing in the source does not trigger `h`.** `ToggleHistory` must not fire while the source holds the keyboard. Pinned by Task 4 `typing_h_in_the_source_does_not_open_the_inspector`.
4. **Moving a card to another deck while the editor is open keeps it open.** The library's "card gone" effect (`shell/editor.rs:52`) must not close it. Pinned by Task 3 `moving_the_card_to_another_deck_keeps_the_editor_open`.
5. **At `390pt` wide the modal fits.** The toolbar wraps and nothing clips (DESIGN.md's minimum-window row). Pinned by Task 2 `the_toolbar_wraps_in_a_narrow_window`.

---

### Task 1: Header bar

**Files:**
- Modify: `crates/typr/src/pages/editor/mod.rs` (header, L290-327; props, L164-186)
- Modify: `crates/typr/src/pages/editor/events.rs` (`EditorEvent`, L140-163)
- Test: `crates/typr/tests/editor.rs`

**Interfaces:**
- Produces, in `events.rs`:
  - `#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)] pub enum EditorPresentation { #[default] Modal, FullScreen, Inline }`
  - `#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)] pub enum EditorMode { Edit, #[default] Split, Preview }`
  - `#[derive(Clone, PartialEq, Debug)] pub struct DeckChoice { pub id: Id, pub name: SharedString }`
- New `EditorProps`, each `#[prop(default)]`:
  - `presentation: Prop<EditorPresentation>`
  - `mode: Prop<EditorMode>`
  - `decks: Prop<Vec<DeckChoice>>`
  - `deck: Prop<Option<Id>>`
  - `pinned: Prop<bool>`
  - `reversed: Prop<bool>`
  - `info_open: Prop<bool>`
- New `EditorEvent` variants:
  - `Mode(EditorMode)`
  - `Move(Id)`
  - `ToggleInfo`
  - `ToggleExpand`
  - `SetPinned(bool)`
  - `SetReverse(Option<bool>)`
  - `Archive`

- [ ] **Step 1: Write the failing tests** in `tests/editor.rs`. Use the existing `Probe` style, recording events into a `Signal<String>`.
  - `the_header_reads_deck_count_status_then_modes_and_actions`: `screen().layout` x order is `role:combobox` (deck) < `text:note` < `text:Saved` < `role:button[Edit]` < `role:button[Split]` < `role:button[Preview]` < `role:button[Card info]` < `role:button[Expand]` < `role:button[More]` < `role:button[Save]` < `role:button[Close]`.
  - `split_is_pressed_by_default_and_a_press_reports_the_mode`: Split is pressed. Pressing `Preview` records `mode=Preview`.
  - `choosing_a_deck_reports_a_move`: with decks `[(1,"Spanish"),(2,"French")]` and `deck=1`, picking `French` records `move=2`.
  - `the_overflow_menu_pins_reverses_archives_and_deletes`: each entry records `pinned=true`, `reverse=Some(true)`, `archive`, `delete`. `Pin card` shows checked when `pinned(true)`.
  - `close_on_a_dirty_card_asks`: type, press `Close`, and `Stay` is shown.
  - `inline_shows_no_close_or_expand`: with `presentation(Inline)`, the count of `role:button[Close]` and of `role:button[Expand]` is 0.
  - Update `the_header_puts_back_first` and every test pressing `role:button[Back]` to use `Close`. Diagram cards keep the same header (R3).
- [ ] **Step 2: Run them and see them fail.** Run `cargo test -p typr --test editor`. Expected: the new tests FAIL to compile: no method `presentation`/`decks`.
- [ ] **Step 3: Implement the header.**
  - Left: deck `ui::select::Select`, prompt badge, status badge.
  - Right: a `ToggleGroup` of three `ToggleVariant::Segment` toggles, then `IconButton`s:
    - `Lucide::Info` `Card info`
    - `Maximize2`/`Minimize2` `Expand`/`Shrink` (by presentation)
    - `menu_of(Lucide::Ellipsis "More", entries)` with `Entry::checked`
  - Then Primary `Save` and `Lucide::X` `Close`.
  - Close runs the same code as today's Back.
  - The mode is a local signal seeded from the prop. Changes emit `Mode`.
  - `Inline` hides Close and Expand.
- [ ] **Step 4: Run them and see them pass.** Run `cargo test -p typr --test editor`. Expected: all PASS.
- [ ] **Step 5: Commit.** `feat(editor): add the Mochi header with deck, modes, info, expand, overflow and close`. Review in Hunk.

### Task 2: Body modes and compact toolbar

**Files:**
- Modify: `crates/typr/src/pages/editor/mod.rs` (body, L338-~490)
- Modify: `crates/typr/src/ui/foundation/tokens.rs`
- Test: `crates/typr/tests/editor.rs`

**Interfaces:**
- Consumes: `EditorMode` (Task 1).
- New `EditorProps`: `#[prop(default)] preview_font_size: Prop<u32>`. `0` means `Settings::DEFAULT_PREVIEW_FONT_SIZE`.

- [ ] **Step 1: Write the failing tests.**
  - `edit_mode_shows_only_the_source`: `label:Card source` is shown and `text:Preview` is not.
  - `preview_mode_shows_only_the_card`: the source count is 0 and both sides render.
  - `split_mode_labels_the_preview_and_separates_sides`: `text:Preview` is shown, and `text:Question`'s layout y is above `text:Answer`'s, in separate surfaces.
  - `the_toolbar_buttons_are_small_and_not_stretched`: the width of `role:button[Attach image…]` is less than half the editor width, and its height is under 32.
  - `add_side_and_hide_text_insert_at_the_caret`: on an empty card press `+ Add side`, then save. The result is `saved=\n---\n`. The same for `Hide text` → `{{}}`.
  - `the_toolbar_wraps_in_a_narrow_window`: at a window width of `390`, every toolbar button's right edge is ≤ 390.
  - Keep the existing preview tests (`each_side_of_the_card_is_previewed`, masked cloze, template, diagram) green. They run in the default `Split`.
- [ ] **Step 2: Run them and see them fail.** Run `cargo test -p typr --test editor`. Expected: the new tests FAIL.
- [ ] **Step 3: Implement the modes.**
  - Edit: the source at full width with `px_8`.
  - Split: `column_split(width, source, preview)`, where `width` is a local `Signal<Points>`.
  - Preview: the preview only.

  The preview pane has a `Preview` caption, and each side is a card surface at `preview_font_size`.

  Templated cards keep `field_table` above `template_preview` output. Diagram cards keep `diagram_pane` (no mode toggle).

  The toolbar is a wrapping `flex_row` of `Size::Sm` buttons with no `flex_1`/`w_full`. `attach_error`/`save_error` text sits beside it.

  Add `editor_modal_width()` (780) and `inspector_width()` (280) tokens now, each with a doc line.
- [ ] **Step 4: Run them and see them pass.** Run `cargo test -p typr --test editor && scripts/check-tokens.sh`. Expected: PASS.
- [ ] **Step 5: Commit.** `feat(editor): add edit, split and preview modes and a compact toolbar`. Review in Hunk.

### Task 3: Modal and full-screen presentation in the shell

**Files:**
- Modify: `crates/typr/src/shell/editor.rs`, `crates/typr/src/shell/mod.rs` (route, L634-637)
- Modify: `crates/typr/src/pages/editor/mod.rs`, `crates/typr/src/pages/editor/fields.rs`
- Test: `crates/typr/tests/shell.rs` (uses `library_on_disk` and `two_decks_on_disk`), `crates/typr/tests/editor.rs`

**Interfaces:**
- Consumes: every Task 1 prop and event.
- New `EditorProps`:
  - `#[prop(default)] fields_draft: Prop<Option<Vec<(String, String)>>>`
  - `#[prop(default)] leave_request: Prop<u32>`
- New event `EditorEvent::Fields(FieldValues)`, emitted on every field edit.
- Controller (R1) fields as named. `render` passes them in and handles `Mode`, `ToggleExpand`, `ToggleInfo`, `Move` → `MoveCard`, `SetPinned`, `SetReverse` → `SetCardReverse`, `Archive` → `ArchiveCard` + Library, `Fields`.

- [ ] **Step 1: Write the failing tests.**
  - `shell.rs::a_tile_opens_the_card_in_a_modal_over_the_grid`: after pressing a tile, the grid's tile text and `role:button[Close]` both show. `Close`'s width is ≤ 780.
  - `shell.rs::expanding_keeps_the_draft_and_replaces_the_grid`: type `xyz` and press `Expand`. The grid tile is gone, `text:/xyz/` is shown, `Unsaved` is shown, and `Shrink` is shown.
  - `editor.rs::expanding_keeps_an_unsaved_field_value`: a `Templated` probe with `fields_draft(Some(vec![("Word","gato")]))` opens with `gato` and `Unsaved`. Typing in a field records `fields=…`.
  - `shell.rs::a_backdrop_press_on_a_dirty_modal_asks`: type, then `press_key("Escape")`. `role:button[Stay]` shows. Pressing `Stay` leaves the text still shown.
  - `shell.rs::a_clean_modal_closes_on_escape`: Escape returns to the grid.
  - `shell.rs::moving_the_card_to_another_deck_keeps_the_editor_open` (`two_decks_on_disk`): pick the other deck in the header. `Close` is still shown, and on disk the card's deck changed.
  - `shell.rs::pinning_from_the_menu_writes_the_library`: `More` → `Pin card` makes the reopened snapshot `pinned`.
  - Update `a_tile_opens_the_card_and_escape_returns_to_the_grid` and `a_draft_survives_a_restart_until_it_is_discarded` if their selectors assumed the grid is gone.
- [ ] **Step 2: Run them and see them fail.** Run `cargo test -p typr --test shell --test editor`. Expected: the new tests FAIL. The grid is not shown under the editor.
- [ ] **Step 3: Implement.**
  - `Screen::Editor(id)` with `Modal` draws `library_view` with `dialog_flush(modal_open, tokens::editor_modal_width(), …)` around `editor_ctl.render(id)` (85% `max_h`, scrolling body).
  - `FullScreen` draws the editor in the work area at `reading_max_width`.
  - R2's effect turns `modal_open == false` into `leave_request += 1`.
  - The `Editor` seeds `fields` from `fields_draft`, counts it into `dirty`, and on a `leave_request` change runs the Close path.
  - The controller clears `fields` on save, on discard and on `open`.
  - Check the `L52` "card gone" effect: it must only close on missing or trashed, not when the deck filter changes.
- [ ] **Step 4: Run them and see them pass.** Run `cargo test -p typr`. Expected: the whole crate PASSES.
- [ ] **Step 5: Commit.** `feat(editor): open cards in a modal over the library with an expand toggle`. Review in Hunk.

### Task 4: Inspector drawer and review history

**Files:**
- Create: `crates/typr/src/pages/editor/inspector.rs` (and add it to `scripts/check-tokens.sh`)
- Modify: `crates/typr/src/pages/history.rs`, `crates/typr/src/pages/editor/mod.rs`, `crates/typr/src/shell/editor.rs`, `crates/typr/src/keymap.rs` (add `⌘I` beside L560)
- Test: `crates/typr/tests/editor.rs`, `crates/typr/tests/history.rs`, `crates/typr/tests/keymap.rs`, `crates/typr/tests/shell.rs`

**Interfaces:**
- Consumes: `info_open`, `ToggleInfo` (Task 1), `tokens::inspector_width()` (Task 2).
- Produces, in `inspector.rs`: `#[derive(Clone, PartialEq, Debug, Default)] pub struct Inspector { pub tags: Vec<String>, pub pinned: bool, pub reverse: Option<bool>, pub references: Vec<CardRef>, pub backlinks: Vec<CardRef>, pub history: Vec<Record> }`.
- New `EditorProps`: `#[prop(default)] inspector: Prop<Option<Inspector>>`. It is drawn as a right panel when `info_open` is set and the inspector is `Some`.
- New events: `SetTags(Vec<String>)`, `OpenCard(Id)`, `ResetHistory(Vec<String>)` (the distinct keys).
- `history.rs`:
  - `Record::new(phase, grade, at, due)` is kept.
  - Add `pub fn keyed(self, key: impl Into<SharedString>, remembered: bool) -> Self`.
  - Add `pub fn compact_history(records: Vec<Record>) -> impl IntoElement` for the drawer. Each row shows the date/time, a key pill, the grade badge, the interval/due, and (R6) the badge tone.

- [ ] **Step 1: Write the failing tests.**
  - `editor.rs::the_info_button_opens_the_drawer_with_its_sections`: `Tags`, `Card options`, `Links`, `Review history` are shown, and the drawer width is 280 ± 1.
  - `editor.rs::a_tag_is_added_with_enter_and_removed_with_its_chip`: type `verbs` and press Enter, which records `tags=[es, verbs]`. Pressing `role:button[Remove es]` records `tags=[]` (from `[es]`).
  - `editor.rs::pin_switch_and_reverse_select_report`: these record `pinned=true` and `reverse=Some(false)` for `Off`, and `None` for `Inherit deck`.
  - `editor.rs::a_backlink_opens_its_card`: pressing `role:button[Other card]` records `open=7`.
  - `editor.rs::reset_history_asks_then_reports_each_key`: with records for keys `a`, `a`, `b`, press `Reset history…` then `Reset`. This records `reset=[a, b]`. `Cancel` records nothing.
  - `editor.rs::typing_h_in_the_source_does_not_open_the_inspector`.
  - `history.rs::a_grade_reads_as_remembered_or_forgot`.
  - `keymap.rs::command_i_toggles_history_in_the_editor`: `chord_of(Surface::Editor, Command::ToggleHistory)` includes `⌘I`, and `h` is still bound.
  - `shell.rs::the_drawer_shows_the_cards_review_history`: grade a card in a session, open it, press `Card info`. `text:Remembered` is shown.
- [ ] **Step 2: Run them and see them fail.** Run `cargo test -p typr --test editor --test history --test keymap --test shell`. Expected: FAIL.
- [ ] **Step 3: Implement.**
  - The drawer is a `w(tokens::inspector_width())` column on the right, with `Separator`s between sections.
  - The tag input is `ui::input` and adds on Enter. Chips are `Badge` plus a `Lucide::X` `Remove {tag}` icon button.
  - The `Switch` is `Pin to top`. The `Select` is the 3-way reverse.
  - Links are Ghost buttons per `CardRef`.
  - History is `compact_history` plus `Reset history…`.
  - Bind `ToggleHistory` in the editor's `on_key` next to `Leave` (L279). Do not handle it while `source_handle` has focus.
  - Controller: build `Inspector` from `CardSummary` and `history` rows. Format `at` with `local_offset_ms` the way `pages/study.rs` does.
  - Wire `SetTags`, `OpenCard` → `self.open(id)`, and `ResetHistory` (one command per key, then re-fetch).
- [ ] **Step 4: Run them and see them pass.** Run `cargo test -p typr && scripts/check-tokens.sh`. Expected: PASS.
- [ ] **Step 5: Commit.** `feat(editor): add the card info drawer with tags, options, links and history`. Review in Hunk.

### Task 5: Inline editor in Column and Notebook

**Files:**
- Modify: `crates/typr/src/pages/column.rs` (right pane, ~L213-287), `crates/typr/src/pages/notebook.rs` (`note`, L50-106)
- Modify: `crates/typr/src/shell/editor.rs`, `crates/typr/src/shell/mod.rs` (L479, L496)
- Test: `crates/typr/tests/shell.rs`

**Interfaces:**
- Produces: `EditorController::render_inline(&self, id: Id) -> AnyElement`. It loads the stored draft through `Command::Draft` once per id, then renders `Editor` with `presentation(Inline)` and the same handlers as `render`, except that `Leave` is a no-op.
- `column(...)` and `notebook(...)` each gain the parameter `inline: impl Fn(Id) -> AnyElement + Clone + 'static`. Their `on_edit`/`on_open` (opening the modal) is kept for the `Expand` path and the keyboard.

- [ ] **Step 1: Write the failing tests.**
  - `shell.rs::the_column_pane_edits_the_chosen_card_in_place`: switch to Column, choose a card, and type into `label:Card source`. `Save` writes it to disk. `role:button[Close]` has count 0.
  - `shell.rs::choosing_another_card_keeps_the_inline_draft`: type, choose card 2, then choose card 1 again. The text is there and `Unsaved` shows.
  - `shell.rs::a_notebook_card_edits_in_place`: press `Edit` on a note and the source editor appears inside the notebook. The other notes still render.
- [ ] **Step 2: Run them and see them fail.** Run `cargo test -p typr --test shell`. Expected: FAIL.
- [ ] **Step 3: Implement** `render_inline`. Column's right pane calls `inline(id)` instead of the read-only `text_view`. Notebook keeps `editing: Signal<Option<Id>>`, and the pressed note renders `inline(id)`.
- [ ] **Step 4: Run them and see them pass.** Run `cargo test -p typr`. Expected: PASS.
- [ ] **Step 5: Commit.** `feat(editor): edit cards inline in the column pane and notebook`. Review in Hunk.

### Task 6: Appearance, DESIGN.md and real-app check

**Files:**
- Modify: `crates/typr/tests/appearance.rs` (`EditorScreen` L240, `HistoryScreen` L260), `DESIGN.md`

- [ ] **Step 1: Add the checks** `appearance_editor_header_and_drawer` and `appearance_history_grade_badges` with `check!`/`fill` in light and dark. `EditorScreen` opens with `info_open(true)` and an `Inspector`. `pages::NAMES` is unchanged (no new page).
- [ ] **Step 2: Run them.** Run `cargo test -p typr --test appearance`. Expected: PASS.
- [ ] **Step 3: Update DESIGN.md.**
  - `## Card editor` motion rows:
    - Modal open/close: dialog `ModalAnimation`, `FAST`; none under reduced motion; plays.
    - Expand: no motion.
    - Mode switch: no motion (editing starts immediately).
    - Drawer toggle: no motion.
    - Toolbar/icon press: `PRESS_SCALE`/`PRESS_SCALE_ICON`, `FAST`; plays.
  - Mark the 1920×1080 editor row "**fixed in Phase 5**" and add an "Editor (Phase 5)" row.
  - Re-check the 390pt row.
  - List R8's known limits.
- [ ] **Step 4: Check the real app.** Use the `run-typr` skill to screenshot the modal, full screen, the drawer and Column inline, in light and dark, at 1920×1080 and 960×640. Fix whatever the screenshots show before recording a verdict.
- [ ] **Step 5: Run the full gate.** Run `cargo test -p typr && cargo clippy -p typr --all-targets -- -D warnings && scripts/check-tokens.sh`. Expected: all clean.
- [ ] **Step 6: Commit.** `docs: record phase 5 editor motion and limits`. Review in Hunk.
