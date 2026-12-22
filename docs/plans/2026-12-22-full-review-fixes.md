# Full Review Fixes Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Fix all 20 findings of the 2026-12-22 full review, in the order the review recommended.

**Architecture:** Fix each cause where it lives: the store bridge for silent refusals, one navigator for leaving the editor, the store for drafts, names and views. Structural work (17, 18) comes last so it moves finished code.

**Tech Stack:** Rust 1.100.1 (edition 2024), Native Shell 0.10.1, rusqlite 0.44, TSX tests run by `nsh test`.

**Spec:** `docs/specs/2026-12-22-full-review-fixes-design.md`. Finding numbers below refer to it.

## Global Constraints

- `typr-core` has no toolkit or logging dependency. No new crate dependency anywhere without saying so in the report.
- Dependencies point down: `shell` to `pages` to `components` to `ui`. Tests are split by subject. Public structs are `#[non_exhaustive]`.
- Screens hold no `px(`, `rgb(`, `hsl(` or direct `nsh_base::` control. `ui` files declare no `on_key_with(` or `.role(`. `scripts/check-tokens.sh` enforces this from an explicit file list: a new screen file is added to it.
- A screen's strongest action uses `Variant::Inverted`. Text contrast is at least 4.5:1 and controls at least 3:1, in light and dark. A disabled state does not use opacity. The minimum window is 720×520.
- The backend never reads directories or time zones.
- Released migrations are never edited. A schema change is a new entry in `MIGRATIONS`.
- A refusal shown to the user reads "<What did not happen>: <reason>", with the reason from `crate::logging::describe`.
- Test first: write the test, watch it fail for the expected reason, then implement. Keep the red output for the report.
- Before each commit: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings -W clippy::cast_possible_truncation`, `scripts/check-tokens.sh`, `cargo test --workspace --locked --no-fail-fast`. The suite takes about five minutes: run it once, at the end.
- Commits are Conventional Commits: `type(scope): summary`, lowercase, at most 72 characters, body says why. No attribution lines. Never push.

## Review Focus

1. The app quits with unsaved template fields: reopening the card shows them (Task 2).
2. The user jumps to a second place while the leave question is open: the last place asked for wins, and Stay forgets it (Task 2).
3. A Mochi export names media the zip does not hold, or has keys this build does not know: a missing picture is refused by name, and unknown keys are ignored (Task 5).
4. A card's own text contains the Markdown card separator: it still round trips (Task 6).
5. An existing library with duplicate and non-ASCII names is upgraded: no name changes and references still resolve (Task 7).

---

### Task 1: Refused writes are told (finding 2)

**Files:**
- Modify: `crates/typr/src/shell/store_bridge.rs`, `crates/typr/src/shell/navigation.rs` (`trash_card`), `crates/typr/src/pages/editor/mod.rs` (about 777)
- Test: `crates/typr/tests/shell.rs`, `crates/typr/tests/editor.rs`

**Interfaces:**
- Produces: `StoreBridge` holds the `Toasts` it is given in `new`. A command submitted with `on_done: None` that is refused pushes one toast, "Not done: <reason>", from the synchronous path and the drained path alike. Callers with a handler are unchanged.

**Decisions:** An error that sets `stopped` already has a permanent notice, so it gets no toast. `SetDraft` refusals keep today's behaviour if they already have a place to show, and otherwise toast once per open editor, not once per keystroke. In `trash_card`, `Err` toasts "Not deleted: <reason>".

- [ ] **Step 1: Write failing tests.** Force refusals with a SQL trigger that runs `RAISE(ABORT,'nope')`. `a_refused_restore_is_told`, `a_refused_setting_is_told` and `a_refused_delete_from_the_grid_is_told` each assert the toast is on screen exactly once. `save_and_leave_on_a_blank_card_stays_and_says_why` asserts the editor is still open and shows the same reason an empty save shows.
- [ ] **Step 2: Run them and see each fail because nothing is shown.**
- [ ] **Step 3: Implement.** Check every `quiet_apply` and `apply` caller for one that now reports twice.
- [ ] **Step 4: Run the new tests, then the gate in Global Constraints.**
- [ ] **Step 5: Commit** `fix(shell): tell the user when a write is refused`.

### Task 2: One way out of the editor, and field drafts that last (findings 1, 8)

**Files:**
- Create: `crates/typr/src/shell/navigator.rs`
- Modify: `crates/typr-core/src/store/schema.rs` (V13), `store/command.rs`, the store file that owns drafts, `crates/typr/src/shell/{mod,editor,navigation}.rs`, `crates/typr/src/pages/editor/{mod,dialogs}.rs`
- Test: `crates/typr-core/tests/` (drafts subject), `crates/typr/tests/shell.rs`

**Interfaces:**
- Produces, core: `Command::SetFieldDraft { card: Id, fields: Option<Vec<(String, String)>> }`, `Command::FieldDraft { card: Id }` answered by `Outcome::FieldDraft(Vec<(String, String)>)`. V13 adds `field_draft(card_id, name, value, position)`, keyed by `(card_id, name)`, cascading from `card`.
- Produces, shell: `Navigator`, cheap to clone, owning `screen: Signal<Screen>` and the pending destination.
  - `fn leave_then(&self, go: impl FnOnce() + 'static)` runs `go` now if no editor is dirty. Otherwise it keeps `go`, replacing any earlier one, and raises the leave question.
  - `fn left(&self) -> bool` runs the kept `go` and says whether there was one. `fn stayed(&self)` forgets it.

**Decisions:** The editor stays the owner of the question. Its Stay answer, Escape included, reports through a new `on_stay`. Save, Discard and a save already in flight finish by calling `left()`, and go to `return_screen()` when it is false. The palette's deck, card and command jumps, the sidebar handler (selecting the row included) and every other `screen.set` that can leave the editor go through `leave_then`. `save_error` holds only save refusals; failures to move, delete, archive, load a draft or reset history become toasts. Saving, discarding or deleting a card clears its field draft where it clears its text draft.

- [ ] **Step 1: Write failing core tests.** `a_field_draft_survives_reopening_the_library` (set, drop the `Db`, reopen, read the same pairs in order), `clearing_a_field_draft_leaves_none`, `deleting_a_card_for_good_drops_its_field_draft`.
- [ ] **Step 2: Write failing shell tests.** `jumping_to_a_deck_with_unsaved_fields_asks_first`, `discard_continues_to_the_deck_asked_for`, `save_continues_to_the_deck_asked_for`, `stay_forgets_the_jump` (Stay, then leave normally, lands on the return screen), `the_last_jump_wins`, `the_sidebar_asks_before_leaving_a_dirty_editor`, `a_clean_editor_is_left_at_once`, `unsaved_fields_come_back_after_a_restart`, `a_refused_move_does_not_trap_the_editor` (refuse the move, press Escape, the editor closes).
- [ ] **Step 3: Run both sets and see them fail for the expected reasons.**
- [ ] **Step 4: Implement core, then the navigator, then the callers.** List every `screen.set(` in the report with how it is covered.
- [ ] **Step 5: Run the gate.**
- [ ] **Step 6: Commit** core and shell separately: `feat(core): keep unsaved template fields`, `fix(shell): ask before every way out of the editor`.

### Task 3: Table rows show selected and picked (finding 6)

**Files:**
- Modify: `crates/typr/src/ui/components/data_table.rs`, `crates/typr/src/pages/table.rs`, `crates/typr/src/ui/foundation/tokens.rs` if a token is missing
- Test: `crates/typr/tests/` (table subject), the token contrast tests

**Decisions:** Selected uses the fill the sidebar and list already use for selection, provided it differs from the table background in both themes. Picked rows draw the same check mark the grid draws for a picked card, and expose it to assistive technology. A row can be both.

- [ ] **Step 1: Write failing tests.** `a_selected_row_differs_from_the_table_background` compares the resolved colors in light and dark. `a_shift_picked_row_is_marked` Shift-presses a row and asserts the mark and the accessible checked state on that row only.
- [ ] **Step 2: See them fail. Step 3: Implement. Step 4: Run the gate.**
- [ ] **Step 5: Commit** `fix(table): show which rows are selected and picked`.

### Task 4: The heatmap opens at today (finding 7)

**Files:**
- Modify: `crates/typr/src/pages/dashboard.rs` (about 127 and 880)
- Test: `crates/typr/tests/` (dashboard subject)

**Decisions:** Scroll so the current week is the last visible column. A past year opens at its end. All weeks stay scrollable, and choosing another year repositions. When every week fits, nothing scrolls.

- [ ] **Step 1: Write failing tests** at 720 wide: `a_narrow_heatmap_shows_the_current_week` and `earlier_weeks_can_be_scrolled_to`.
- [ ] **Step 2: See them fail. Step 3: Implement with the toolkit's own scroll position API. Step 4: Run the gate.**
- [ ] **Step 5: Commit** `fix(dashboard): open a narrow heatmap at today`.

### Task 5: Import real Mochi exports (finding 3)

**Files:**
- Replace: `crates/typr-core/src/transfer/mochi.rs` with `transfer/mochi/{mod,value,edn,transit}.rs`
- Replace: `crates/typr/tests/data/mochi-import.mochi` with a version 2 archive
- Modify: `README.md` (import section), `docs/specs/transfer/spec.md`, callers of `Manifest`, `Counts` and `manifest`
- Test: `crates/typr-core/tests/transfer.rs`, split out `tests/mochi.rs`

**Interfaces:**
- Produces: `enum Value` with nil, bool, integer, float, string, keyword, list, map and instant (epoch milliseconds); `edn::parse(&str)` and `transit::parse(&[u8])`, both answering `Result<Value, String>`. `Command::ImportArchive` keeps its shape.

**Format (vendor reference, https://mochi.cards/docs/import-and-export/mochi-format-reference/):** `:version 2`, `:decks`, `:cards`, `:templates`. Deck: `:name`, `:id`, `:parent-id`, `:cards`. Card: `:content`, `:id`, `:name`, `:deck-id`, `:template-id`, `:pos`, `:fields`, `:reviews`. Template: `:id`, `:name`, `:content`, `:fields`. Review: `:date`, `:due`, `:interval`, `:remembered?`, `:duration` in seconds. Read the Transit JSON format from https://github.com/cognitect/transit-format before writing the decoder, cache codes included.

**Decisions:**
- `data.json` wins when both files are present. A missing file, another version or malformed data refuses the whole import and names the cause. The old invented format is dropped, because nothing in typr writes it, and is refused with a message that says to export from Mochi.
- Ids are strings or keywords. Decks may arrive in any order. Cards sit inside a deck's `:cards` or at the top with `:deck-id`. `:pos` orders cards when present.
- A card with `:template-id` gets that template's `:content` and its field values by field name. Unknown keys are ignored.
- `@media/<file>` and bare media references resolve to entries in the zip. Each distinct entry is attached once and every reference is rewritten to it. A named entry the zip lacks refuses the import.
- A review lands on `fwd` when the card asks it, otherwise on every cloze group, since Mochi grades a card whole. A date after now is recorded as now. A date before 1970 refuses the import. All arithmetic on archive numbers is checked.
- Limits: 64 MiB an entry (as today), 2 GiB of pictures an archive, nesting depth 128 in both parsers.
- Pictures copied before a refusal are removed, as today.

- [ ] **Step 1: Write failing parser tests** beside each parser: every value kind, escapes, tagged instants, discarded forms and comments in EDN; Transit cache codes, `["^ ", …]` maps, `~:`, `~m`, `~t`, `~u`, sets and lists; depth 129 refused without a stack overflow; truncated input refused.
- [ ] **Step 2: Write failing import tests,** each run for both encodings where it applies: nested decks out of order, template with fields, cloze reviews, one picture used by 100 cards leaves one file, missing picture refused whole with nothing left behind, unknown keys ignored, future review recorded as now, `i64::MAX` date does not panic, version 3 refused.
- [ ] **Step 3: See them fail. Step 4: Implement. Step 5: Run the gate.**
- [ ] **Step 6: State in the report that no archive exported by the Mochi app was available.**
- [ ] **Step 7: Commit** `feat(transfer): import the format mochi exports`.

### Task 6: Markdown round trips (finding 4)

**Files:**
- Modify: `crates/typr-core/src/transfer/markdown.rs`, `docs/specs/transfer/spec.md`, README if it describes the file
- Test: `crates/typr-core/tests/transfer.rs`

**Decisions:** Every card, the first included, is preceded by the line `<!-- typr:card -->` and followed by one newline. With at least one separator line in the file, text before the first is the heading and each card is what lies between separators less that one newline. A card line that is the separator, or the separator behind backslashes, is written with one more backslash and loses one on import. A file with no separator splits on blank lines as today.

- [ ] **Step 1: Write failing tests.** `a_card_with_blank_lines_round_trips`, `one_card_with_a_blank_line_round_trips`, `a_card_holding_the_separator_round_trips`, `leading_and_trailing_blank_lines_round_trip`. Each compares the imported cards' `markdown` with the original. `a_file_without_separators_splits_on_blank_lines` guards the old path.
- [ ] **Step 2: See them fail. Step 3: Implement. Step 4: Run the gate.**
- [ ] **Step 5: Commit** `fix(transfer): keep cards whole in a markdown round trip`.

### Task 7: Naming scales (finding 5)

**Files:**
- Modify: `crates/typr-core/src/store/schema.rs` (V14 and its Rust backfill), `store/db/cards.rs`, `store/db/decks.rs` (`rename_deck`)
- Test: `crates/typr-core/tests/` (names and migration subjects), one `#[ignore]` timing test

**Interfaces:**
- Produces: `card.folded_name TEXT NOT NULL DEFAULT ''`, written wherever `card.name` is, with indexes on `(deck_id, folded_name)` and `(folded_name)`. Table `reference_name(from_card, folded_name)`, indexed on `folded_name`: every name a card's text links to, resolved or not, written by `rebuild_references`.

**Decisions:** `name::unique` keeps its rule (lowest free ` (n)` suffix, folded comparison) and is given only the names that can collide, from an index range. `oldest_named` looks up `folded_name`. `rebuild_named` reads `reference_name` instead of scanning cards. `rename_deck` re-renders only cards with a template in force. The V9 backfill is left as released.

- [ ] **Step 1: Write failing tests.** `renaming_a_deck_leaves_untemplated_cards_untouched` (`updated_at` unchanged). `a_deck_name_reaches_templated_cards` still passes. `an_upgraded_library_keeps_every_name`: build a V12 database with duplicate, accented and non-Latin names and a reference, migrate, and compare names and backlinks. `a_link_written_before_its_card_resolves_when_it_arrives`. An `EXPLAIN QUERY PLAN` assertion that the three lookups use an index.
- [ ] **Step 2: Measure before changing anything,** release build, same machine: 10,000 distinct cards, 1,000 cards with one first line, renaming an untemplated deck of 10,000. Record the numbers.
- [ ] **Step 3: See the tests fail. Step 4: Implement. Step 5: Measure again** and report both. The target is about 2 s for each import and under 0.5 s for the rename. If one misses, profile it and report what limits it.
- [ ] **Step 6: Run the gate. Step 7: Commit** `perf(core): look names up by index`.

### Task 8: Late replies and typing during a save (finding 9)

**Files:**
- Modify: `crates/typr/src/shell/{navigator,editor,study}.rs`
- Test: `crates/typr/tests/shell.rs`

**Interfaces:**
- Consumes: `Navigator` from Task 2.
- Produces: `Navigator::ticket(&self) -> Ticket` and `Navigator::is_current(&self, &Ticket) -> bool`. Any screen change or newer request makes a ticket stale.

**Decisions:** Editor open, new card, new card beside another, and session start and cram take a ticket when they ask and do nothing if it is stale when the answer comes. A card created by a stale request stays in the library. A finished save clears the stored and in-memory draft only when they still equal what was sent; otherwise the newer text stays as the draft and the editor stays dirty. "Save and leave" with newer text asks again.

- [ ] **Step 1: Write failing tests,** slowing the store with a recursive query in a trigger: `a_late_open_does_not_replace_the_screen`, `a_late_session_does_not_replace_the_screen`, `text_typed_during_a_save_is_kept`, `fields_typed_during_a_save_are_kept`.
- [ ] **Step 2: See them fail. Step 3: Implement. Step 4: Run the gate.**
- [ ] **Step 5: Commit** `fix(shell): ignore answers the user has moved on from`.

### Task 9: Session order and speed (findings 10 and 12, session half)

**Files:**
- Modify: `crates/typr-core/src/session/mod.rs`
- Test: `crates/typr-core/tests/` (session subject)

**Decisions:** `forward()` seeks past answered entries. `reshuffle` identifies prompts by `Entry::key()` and leaves alone any entry whose card has already been revealed in the current position. `entries_for` looks cards up in a `HashMap`.

- [ ] **Step 1: Write failing tests.** `back_then_forward_cannot_grade_a_prompt_twice`, `shuffle_never_shows_a_revealed_sibling_next` over 200 seeds, and `entries_for_keeps_prompt_order` as a guard.
- [ ] **Step 2: See the first two fail. Step 3: Implement.** Time `entries_for` with 50,000 prompts before and after in release and report both.
- [ ] **Step 4: Run the gate. Step 5: Commit** `fix(session): grade each prompt once`.

### Task 10: Drafts, views and templates in the store (findings 12, 13, 14)

**Files:**
- Modify: `crates/typr-core/src/store/{command,schema}.rs`, `store/db/{cards,decks}.rs`
- Test: `crates/typr-core/tests/` (drafts, views and templates subjects)

**Decisions:**
- `SetDraft` and `SetFieldDraft` answer `Outcome::Drafted`, and `Outcome::writes()` is false for it. First confirm nothing in the snapshot depends on drafts.
- `delete_deck` sets `view.deck = 0` for views on that deck, in its transaction. No deck has id 0, so `scope_missing` stays true and the view still says why it shows everything. V15 does the same for views already pointing at a missing deck.
- `rerender` keeps the text of a card that has no field rows and has non-blank text. Creating a card under a template writes an empty row for each of the template's fields, so a card made there always follows its template and today's pinned results hold.

- [ ] **Step 1: Write failing tests.** `a_draft_write_publishes_no_snapshot` (the revision is unchanged), `a_view_never_moves_to_a_reused_deck_id`, `an_upgrade_detaches_views_from_missing_decks`, `moving_a_plain_card_into_a_templated_deck_keeps_its_text`, `setting_a_deck_template_keeps_plain_text`, `renaming_a_templated_deck_keeps_plain_text`, `a_card_made_under_a_template_follows_a_template_change`.
- [ ] **Step 2: See them fail. Step 3: Implement. Step 4: Run the gate.**
- [ ] **Step 5: Commit** one commit a finding: `perf(store): …`, `fix(views): …`, `fix(templates): …`.

### Task 11: Counts that match the day and the clock (finding 11)

**Files:**
- Modify: `crates/typr/src/shell/{mod,dashboard,study}.rs`, `crates/typr/src/components/deck_header.rs`, `crates/typr/src/pages/{library,dashboard}.rs`
- Test: `crates/typr/tests/` (library and shell subjects)

**Interfaces:**
- Produces: one `now: Signal<i64>` in the shell, set every minute and when the window gains focus, read by every due or new count. One `new_available: Signal<Option<usize>>`, the day's remaining allowance, refreshed when the snapshot or the study day changes. `review_counts` takes the allowance and caps its new count with it.

**Decisions:** Header, menu, empty library, dashboard and deck cards show `min(new cards in scope, new_available)`. A session with nothing in it does not open and shows a toast: "Nothing is due right now." or "No new cards left today." The timer stops with the shell.

- [ ] **Step 1: Write failing tests.** `the_new_count_is_what_is_left_today`, `a_spent_allowance_offers_no_new_session`, `a_card_coming_due_updates_the_count` (advance the clock; if the shell cannot take a test clock, test the function the timer calls), `an_empty_session_says_so`.
- [ ] **Step 2: See them fail. Step 3: Implement. Step 4: Run the gate.**
- [ ] **Step 5: Commit** `fix(shell): keep due and new counts true`.

### Task 12: Focus, names and contrast in shared controls (finding 15, first half)

**Files:**
- Modify: `crates/typr/src/ui/components/{menu,button,rows}.rs`, `crates/typr/src/ui/foundation/tokens.rs`, `crates/typr/src/pages/editor/fields.rs`
- Test: the token contrast tests, `crates/typr/tests/` (editor and library subjects)

**Decisions:** Filter rows use the focus style menu items already use. Each template input's accessible name is its field name. Checkbox and input borders and the dark switch track reach 3:1 against every surface they sit on: page, card and popover. A pressed Ghost button is at least as strong as hover in both themes.

- [ ] **Step 1: Write failing tests.** Contrast ratios for each pair in both themes, `a_template_input_is_named_by_its_field`, `a_focused_filter_row_is_marked`, `a_pressed_ghost_button_differs_from_rest`.
- [ ] **Step 2: See them fail. Step 3: Implement. Step 4: Run the gate.**
- [ ] **Step 5: Commit** `fix(ui): make focus, names and borders perceivable`.

### Task 13: Diagrams without a mouse (finding 15, second half)

**Files:**
- Modify: `crates/typr/src/pages/editor/diagram.rs` and its caller
- Test: `crates/typr/tests/` (diagram subject)

**Decisions:** An "Add mask" button places a mask of a fifth of the picture each way at its centre, in a new group, and focuses it. Arrow keys move the focused mask by 1% of the picture and Shift with arrows resizes it, both clamped to the picture. Delete removes it. Each change is stored as today's pointer edits are; add a store command only if none can express a move. "Merge group" and "Remove group" are disabled with nothing picked. Each group button's name says its group and its place in it, such as "Group 1, mask 2 of 3".

- [ ] **Step 1: Write failing tests** for adding, moving, resizing, clamping at the edge and removing by keyboard, for the disabled buttons, and for unique names.
- [ ] **Step 2: See them fail. Step 3: Implement. Step 4: Run the gate.**
- [ ] **Step 5: Commit** `feat(editor): draw diagram masks from the keyboard`.

### Task 14: Polish (finding 19)

**Files:**
- Modify: `crates/typr/src/pages/{table,settings,study}.rs`, `crates/typr/src/pages/editor/mod.rs`, `crates/typr/src/ui/components/dialog.rs`, `crates/typr/src/ui/foundation/tokens.rs`, the default study text size where it is defined
- Test: matching subjects

**Decisions:** Find why the editor's own padding does not show in the dialog, and fix that cause. The default study text size becomes 18; a stored choice is untouched. The table gives tags and due the room the Card column wastes: at 1100 wide two short tags and a due date show in full, and at 720 nothing overflows that did not before. The progress track and tag fill reach 1.3:1 against a card in dark, and tag text keeps 4.5:1. The "Cloud sync" row is removed with its tests.

- [ ] **Step 1: Write failing tests** for each decision, on layout bounds and resolved colors.
- [ ] **Step 2: See them fail. Step 3: Implement. Step 4: Run the gate.**
- [ ] **Step 5: Commit** `fix(ui): polish the editor, study, table and settings`.

### Task 15: Jump-to finds any side (finding 20)

**Files:**
- Modify: `crates/typr/src/pages/keymap.rs` (`jump_items`), the jump-to component if its second line needs it
- Test: `crates/typr/tests/` (palette subject)

**Decisions:** The label is the first non-empty line of the first side as plain text, through `typr_core::content`'s plain rendering. The second line is the same for the second side. Matching uses the card's existing `search_text`. `preview()` is unchanged for its other callers.

- [ ] **Step 1: Write failing tests.** `jump_to_finds_a_card_by_its_back`, `jump_to_shows_plain_text` (a `# Title` card reads "Title"), `jump_to_shows_the_back_as_the_second_line`.
- [ ] **Step 2: See them fail. Step 3: Implement. Step 4: Run the gate.**
- [ ] **Step 5: Commit** `fix(palette): search and show whole cards`.

### Task 16: Tests that can fail, and CI that runs them (finding 16)

**Files:**
- Modify: `crates/typr/tests/shell.rs`, `tests/library.rs`, `tests/editor.rs`, `crates/typr/tests/ui_tree.rs` if its `shows("act:a")` is the same mistake, `.github/workflows/ci.yml`

**Decisions:** Assertions that something is absent use a query that understands selectors. Each is proved by breaking the behaviour once and watching it fail. CI runs `tests/command.test.tsx` and `tests/library.test.tsx` with a throwaway `TYPR_DATA_DIR`, except the "a library that cannot open" test, which runs without it. A `macos-latest` job builds and runs `cargo test --workspace --locked`, installing tools the way the Linux job does.

- [ ] **Step 1: Find every `shows(` call given a selector,** not only the five listed.
- [ ] **Step 2: Fix each and record the failure seen when the behaviour is broken.**
- [ ] **Step 3: Run the two TSX suites locally with the exact commands CI will use, then edit CI.** Say in the report that the workflow itself has not run.
- [ ] **Step 4: Run the gate. Step 5: Commit** `test(typr): make absence checks able to fail` and `ci: run the tsx suites and a macos job`.

### Task 17: Split the shell and untangle the layers (finding 17)

**Files:**
- Create: `crates/typr/src/shell/palette.rs`, `crates/typr/src/shell/dialogs.rs`, `crates/typr/src/shell/screens.rs`, `crates/typr/src/scope/{mod,filter,counts,key}.rs`
- Modify: `crates/typr/src/shell/mod.rs`, `crates/typr/src/pages/library.rs`, `crates/typr/src/components/{child_decks,deck_header,filter_popover,sidebar}.rs`, `scripts/check-tokens.sh`, `docs/specs/project-structure/spec.md`

**Decisions:** `scope` sits below `pages` and `components` and holds `Filter`, `ChildDeck`, `Crumb`, `crumbs`, `title_of`, `offers_new_card`, `review_counts`, and the sidebar key parsing. Code moves without behaviour changes. No re-exports are left behind. `shell_over` ends at 450 lines or fewer, and `command_runner` takes one struct instead of 14 arguments. `scripts/check-tokens.sh` fails when `components` imports `pages`, or `scope` imports either.

- [ ] **Step 1: Add the layer check and see it fail on today's imports.**
- [ ] **Step 2: Move `scope`. Step 3: Move the palette, dialogs and screens. Step 4: Run the gate** with no test changed except import paths.
- [ ] **Step 5: Commit** `refactor(typr): put library scope below pages` and `refactor(shell): split the palette, dialogs and screens`.

### Task 18: Delete dead code and correct the docs (finding 18)

**Files:**
- Modify: `crates/typr/src/pages/{diagnostics,trash,history,study}.rs`, `crates/typr/src/ui/components/{tabs,rows,resizable,button}.rs`, `crates/typr/src/ui/foundation/tokens.rs`, `DESIGN.md`, `README.md`, tests that call the removed functions

**Decisions:** Candidates are `diagnostics::diagnostics`, `trash()`, `history()`, `study()`, `study_with()`, `tabs`, `rows`, `setting_row`, `list_row`, `Variant::Primary`, `column_split`, the `column_*` tokens, `heatmap_column_offset` and `deck_card_min_width`. Confirm each has no production caller before deleting it. First point its tests at what ships: `trash_with_dialog`, `compact_history`, `study_async` and Settings. A behaviour covered only by a deleted function's test keeps a test. Check DESIGN.md at lines 59, 83, 141, 209, 219, 238, 249, 250, 254, 301 and 302 and README at 61, 82, 87, 89, 99, 100 and 177 against the code (line numbers as of `f2a088a`). README stops quoting test counts.

- [ ] **Step 1: Repoint the tests and run them green. Step 2: Delete. Step 3: Correct the docs.**
- [ ] **Step 4: Run the gate. Step 5: Commit** `refactor(typr): remove code nothing ships` and `docs: match the code`.
