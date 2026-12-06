# Mochi UI — Phase 3: Deck Workspace & View Modes Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the library's bare grid with Mochi's deck workspace: breadcrumbs, an editable deck title, an action toolbar with a Filter & Sort popover, child-deck tiles, five card views (Grid, List, Column, Notebook, Table) and a multi-select action bar.

**Architecture:** One pure function, `pages::library::workspace_cards`, turns the sidebar key plus a `Filter` (query, tags, mode, pinned-only, sort, direction) into the ordered card list through typr-core's `ViewSpec::cards`. Every view draws that list, and `LibraryNav` walks it, so keyboard order is the drawn order. The shell keeps the workspace state (`Filter`, the scope view for non-deck keys, a multi-selection set) as signals and hands them to new components: `deck_header`, `filter_popover`, `child_decks` and `selection_bar`. Each view lives in its own `pages/` module behind one `view_switch` in the shell.

**Tech Stack:** Rust 1.100.1, `nsh-core 0.8.0`, `nsh-base 0.8.0` (`virtual_list`, `data_table`, `h_resizable`, `popover`, `menu`), `nsh-icon-lucide 0.2.3`, `nsh-testing`.

**Spec:** [2026-12-06-mochi-ui-phase-3-deck-workspace-design.md](../specs/2026-12-06-mochi-ui-phase-3-deck-workspace-design.md). Capability specs: [deck-views/spec.md](../specs/deck-views/spec.md) and [card-library/spec.md](../specs/card-library/spec.md).

## Global Constraints

- **typr-core changes, all additive and migration-free:** `ViewMode::Table` (`"table"`), `Sort::Position` (`"position"`, label `Deck order`, natural ascending), `ViewSpec.pinned_first` (not persisted), and `session::cram_entries`. Nothing else in typr-core changes.
- **Banned in `pages/`, `components/` and `shell/`:** `px(`, `rgb(`, `rgba(`, `hsl(`, `hsla(` and `nsh_base::`.
- **Banned in `crates/typr/src/ui/`:** `on_key_with(` and `.role(`. `scripts/check-tokens.sh` enforces both bans.
- **Registering new modules:** add each new file to the `screens` list in `check-tokens.sh`, to `pages::NAMES` or the components list, and as a Light/Dark probe in `crates/typr/tests/appearance.rs`.
- **Icons:** `Lucide::*` through `ui::icons`. Use the variant names that 0.2.3 actually exports.
- **Geometry:**
  - Deck title `28pt` bold.
  - Child-deck tile `min_w 180pt` with a `2pt` stacked rim.
  - Grid tile minimum width `240pt`, gap `12pt`, preview clipped at `140pt`.
  - List row `min_h 44pt`.
  - Column left pane: min `220pt`, default `280pt`, max `420pt`.
  - Notebook and Column reading width `max_w 708pt`.
- **Copy, exact:**
  - Breadcrumbs: `Home` plus `›` separators. Scope titles: `Due today`, `All cards`, `Tag: {path}`, `View: {name}`, `Archived`.
  - Toolbar: `Review due {n}`, `Review new {n}`, `Cram`, `New card`, `Filter & Sort`, `Save as view…`, `Deck order`.
  - View labels: `Grid`, `List`, `Column`, `Notebook`, `Table`.
  - Empty states: `No cards match this filter`, `Reset filter`, `This deck is empty`.
  - Selection bar: `{n} selected`, `Move to…`, `Tag…`, `Pin`, `Unpin`, `Archive`, `Trash`, `Clear`.
  - Archived view: `Restore`.
  - Column find: `Find in card`, `{i} of {n}`, `No match`.
- **Unbounded lists use `virtual_list` or `data_table`:** Grid, List, Table and the Column list. Notebook is the one exception: it is a `scroll` of full cards, which the spec calls for.
- **Motion:**
  - Hover washes use `motion::INSTANT`.
  - Tile press uses `PRESS_SCALE` with `FAST`.
  - The selection bar fades and slides `8pt` with `FAST`.
  - A view switch has no motion.
  - All of it honours `reduce_motion()`.
- **Commits:** conventional commits per task (`feat(core): …`, `feat(library): …`, `docs: …`), no push. Work happens on branch `feat/mochi-ui-phase-3`, created in place.

## Rulings made in this plan (the spec left them open)

- **R1. Pinned-first ordering.** `ViewSpec` gains `pinned_first: bool`, which defaults to `false` so saved views keep their current order and the SQL is unchanged. The workspace sets it `true` in every view except Notebook, so the grid's current "pinned, then deck order" survives.
- **R2. Default sort.** A deck, `inbox:*` and `archived` open in `Sort::Position` ascending. `home`, `all` and `tag:*` open in `LastEdited` descending. A saved view opens with its own spec.
- **R3. Filter reset.** Changing the sidebar selection resets the `Filter` to that scope's default, and the search text goes with it.
- **R4. Views of non-deck scopes.** `home`, `all`, `tag:*`, `view:*`, `inbox:*` and `archived` share one in-memory `scope_view` signal. Only decks persist their view, through `SetDeckView`.
- **R5. Move keys.** ⌥↑, ⌥↓, `o` and `a` act only while the active sort is `Deck order`, and only within the selected card's own deck. Otherwise they do nothing, because no visible order would change.
- **R6. Deferred: "Set deck template".** It needs the template editor, which arrives in Phase 5, so it is left out of the deck menu.
- **R7. Column find.** The Column view states the current match (`{i} of {n}`) and scrolls to it, but does not paint highlights: `text_view` has no range-highlight hook. The deck-views scenario asks only that the view state which match is current.
- **R8. Batch actions.** The selection bar submits one store command per card. `shortcut: N writes and N snapshot refreshes; add a batch Command if 100+ card selections feel slow.`

## Review Focus

1. **A stale filter must not empty a deck.** With a search typed in deck A, choosing deck B shows all of B's cards and an empty search field (R3). Pinned in Task 2 (`a_new_scope_starts_unfiltered`) and Task 4 (`switching_decks_clears_the_search`).
2. **The keyboard walks what is drawn.** In every view, ↓ moves to the card drawn next, pinned cards included. Pinned in Task 2 (`keyboard_order_is_drawn_order`) and in each view task's `arrow_keys_follow_<view>_order` test.
3. **Search keeps the library's rules in a deck.** Searching `cancion` inside a deck finds `Canción`, and a tag name matches too. The old `tiles_for` lowercased only the preview. Pinned in Task 2 (`deck_search_folds_accents_and_reads_tags`).
4. **Renaming the title can fail safely.** An empty name or a sibling's name is refused and the old title stays. Escape cancels. A snapshot refresh while editing keeps the field and its text. Pinned in Task 3.
5. **The multi-selection never holds a card that isn't drawn.** Switching view keeps it. Trashing, filtering or changing scope removes the cards that are gone, and the bar hides at zero. Pinned in Task 11.

---

### Task 1: typr-core — Table view, Deck order sort, pinned-first, cram entries

**Files:**
- Modify: `crates/typr-core/src/model/view.rs`
- Modify: `crates/typr-core/src/session/mod.rs`
- Modify: whatever `match` on `ViewMode` or `Sort` stops compiling in `crates/typr`. Give it a placeholder arm; later tasks replace it.
- Test: `view.rs` unit tests, `crates/typr-core/src/session/tests.rs`

**Interfaces:**
- **Produces `ViewMode::Table`:**
  - `as_str` `"table"`, label `"Table"`.
  - `ALL` order: `[Grid, List, Column, Notebook, Table]`, the order of the switcher.
  - `parse("table") == Table`; unknown strings still give `Grid`.
- **Produces `Sort::Position`:**
  - `as_str` `"position"`, label `"Deck order"`, `natural()` Ascending.
  - Key: `(card.deck, card.position)`, ties broken by `id`.
  - `ALL` becomes `[Position, LastEdited, Created, FirstSide, DueDate, Reviews]`.
- **Produces `ViewSpec.pinned_first: bool`:**
  - Defaults to `false`.
  - When `true`, `cards()` stable-partitions the ordered list so pinned cards come first.
  - `create_view`, `update_view` and `snapshot.rs` ignore it.
- **Produces `pub fn cram_entries(cards: &[CardSummary]) -> Vec<Entry>` in `session/mod.rs`:**
  - One entry per prompt of every card with `prompts > 0`, built with the same prompt keys `entry_for` accepts. Find the key enumerator in `content::key` (`for_card`).
  - Overdue `0`, in input order.

- [ ] **Step 1: Write the failing tests.**
  - Rename `the_switcher_lists_four_views_each_once` to `the_switcher_lists_five_views_each_once`, asserting `ALL.len() == 5` and `ALL[4] == Table`.
  - `deck_order_reads_position_within_each_deck`: positions 2, 0, 1 come out as ids in position order under Ascending, and in reverse under Descending.
  - `pinned_first_lifts_pins_without_reordering_the_rest`: cards 1..=4, card 3 pinned, `Sort::Position`. Expect `[3,1,2,4]` with `pinned_first`, and `[1,2,3,4]` without it.
  - `every_order_survives_a_round_trip` already covers the new sort.
  - In `session/tests.rs`, `cram_entries_ask_every_prompt_and_skip_notes`: a two-sided card with reverse gives 2 entries, a one-sided note gives 0, and the result passes to `Session::cram`.
- [ ] **Step 2:** `cargo test -p typr-core` → FAIL (missing variants, field and fn).
- [ ] **Step 3:** Implement. `ViewSpec` is `#[non_exhaustive]`, so existing struct-update call sites compile unchanged.
- [ ] **Step 4:** `cargo test --workspace` → PASS. That includes `store/tests/views.rs`: saved views still round-trip, with `pinned_first` read back as `false`.
- [ ] **Step 5:** `git commit -m "feat(core): add table view, deck order sort, pinned-first and cram entries"`

---

### Task 2: Workspace model and geometry tokens

**Files:**
- Modify: `crates/typr/src/pages/library.rs`. `tiles_for` and `cards_in` are replaced by the functions below; `spec_of` and `spec_for_new_view` stay.
- Modify: `crates/typr/src/shell/navigation.rs`. `visible()` reads `workspace_cards`.
- Modify: `crates/typr/src/ui/foundation/tokens.rs`
- Test: `crates/typr/tests/library.rs`, `crates/typr/tests/ui_size.rs`

**Interfaces:**
- **`Filter`:**
  - `#[derive(Clone, Debug, PartialEq)] pub struct Filter { pub query: String, pub tags: Vec<String>, pub mode: CardMode, pub pinned_only: bool, pub sort: Sort, pub dir: SortDir }`
  - `pub fn Filter::for_scope(snapshot: &Snapshot, key: Option<&str>) -> Filter` applies R2. A saved view copies its spec.
  - `pub fn Filter::is_default_for(&self, snapshot, key) -> bool` drives the `Reset filter` button.
- **`pub fn workspace_cards(snapshot: &Snapshot, key: Option<&str>, filter: &Filter, view: ViewMode, now_ms: i64) -> Vec<CardSummary>`:**
  - Builds a `ViewSpec`: the deck scope comes from `deck_of_key`, the rest from `filter`, and `pinned_first = view != Notebook`.
  - For `inbox:due` and `inbox:new`, it keeps only ids from `typr_core::library::cards_in(snapshot, selection_of_key(key), now_ms)`.
  - A `view:` key whose view is gone gives an empty list, as today.
- **`pub fn view_of(snapshot: &Snapshot, key: Option<&str>, scope_view: ViewMode) -> ViewMode`:** the deck's `view` for `deck:` keys, otherwise `scope_view`.
- **`pub struct Crumb { pub key: SharedString, pub label: String }` and `pub fn crumbs(snapshot: &Snapshot, key: Option<&str>) -> Vec<Crumb>`:**
  - Always starts with `Home` (key `home`).
  - A deck adds its live ancestors top-down, then the deck itself.
  - Other keys add one crumb with the scope title from Global Constraints.
- **`pub fn title_of(snapshot, key) -> String`:** the last crumb's label.
- **`pub struct ChildDeck { pub id: Id, pub name: String, pub cards: usize, pub due: u32 }` and `pub fn child_decks(snapshot, key, now_ms) -> Vec<ChildDeck>`:**
  - Returns the direct live (unarchived) children of a `deck:` key, sorted by name.
  - `cards` counts live cards in the child's subtree. `due` comes from `library::due_counts`.
  - Any other key gives an empty list.
- **`pub fn review_counts(snapshot, key, now_ms) -> (usize, usize)`:** due and new card counts for the deck's subtree, or for the whole library on any other key.
- **Tokens:** `deck_title_size() -> Points` = 28, `child_deck_min_width()` = 180, `tile_preview_max_height()` = 140, `list_row_min_height()` = 44, `column_list_width()` = 280, `column_list_min_width()` = 220, `column_list_max_width()` = 420, `reading_width()` = 708.

- [ ] **Step 1: Write the failing tests in `tests/library.rs`.**
  - `a_new_scope_starts_unfiltered`: `Filter::for_scope` for a deck has an empty query, `Sort::Position` and Ascending; for `all` it has `LastEdited` and Descending.
  - `deck_search_folds_accents_and_reads_tags`: a deck holds "Canción" and a card tagged `grammar`; the query `cancion` finds the first and `gram` finds the second.
  - `keyboard_order_is_drawn_order`:
    - Pinned card 3 comes first in Grid.
    - In Notebook the order is pure position.
    - `LibraryNav::visible()` equals `workspace_cards(..)` ids; drive this through the headless shell.
  - `crumbs_walk_the_deck_path`: `Spanish › Verbs` gives `["Home","Spanish","Verbs"]`, and `tag:exam` gives `["Home","Tag: exam"]`.
  - `child_decks_list_live_children_with_counts`: an archived child is excluded.
  - `review_counts_follow_the_deck`.
  - `view_of_reads_the_deck_then_the_scope`.
  - Add the eight token values to `tests/ui_size.rs` as `the_workspace_geometry_is_mochis`.
- [ ] **Step 2:** `cargo test -p typr --test library --test ui_size` → FAIL.
- [ ] **Step 3:** Implement, then point `LibraryNav::visible()` and the shell's `tiles` computed at `workspace_cards`.
  - Add a `filter: Signal<Filter>` and `scope_view: Signal<ViewMode>` to the shell. `LibraryNav` reads both.
  - Add an effect that applies R3 on `state.selected_key()` change.
  - Delete `tiles_for` and its tests; the grid maps cards to tiles with `tile_of`.
- [ ] **Step 4:** `cargo test -p typr` → PASS.
- [ ] **Step 5:** `git commit -m "feat(library): drive the workspace from one filtered card list"`

---

### Task 3: Deck header — breadcrumbs, editable title, toolbar, deck menu, cram

**Files:**
- Create: `crates/typr/src/components/deck_header.rs`
- Modify: `crates/typr/src/components/mod.rs`
- Modify: `crates/typr/src/shell/mod.rs`. Its `review`, `deck_delete` and search `input` block moves into the header.
- Modify: `crates/typr/src/shell/study.rs`
- Modify: `crates/typr/src/keymap.rs`
- Modify: `scripts/check-tokens.sh`, `crates/typr/tests/appearance.rs`
- Test: `crates/typr/tests/shell.rs`, `keymap.rs` unit tests

**Interfaces:**
- **Consumes:** Task 2's `crumbs`, `title_of`, `review_counts`, `Filter` and `view_of`.
- **Produces `pub enum HeaderAction`:**
  `Navigate(SharedString)`, `Rename { id: Id, name: String }`, `Review(Queue)`, `Cram`, `NewCard`, `SetView(ViewMode)`, `Query(String)`, `NewSubDeck(Id)`, `SetReverse { id: Id, reverse: Option<bool> }`, `Export { id: Id, markdown: bool }`, `Archive(Id)`, `Delete(Id)`.
- **Produces `pub fn deck_header(...) -> impl IntoElement`:** takes the snapshot signal, the key memo, `filter: Signal<Filter>`, `view: Memo<ViewMode>`, `closed: Memo<bool>`, the search `ComponentRef` and `on_action: impl Fn(HeaderAction) + Clone + 'static`. It renders four rows:
  1. Breadcrumbs: `Button` ghost per crumb, `›` between them, the last crumb not a button.
  2. Title:
     - On a deck, the title is a `Tile` button labelled `Rename {name}` with an `INSTANT` hover wash. Pressing it swaps in an `Input`: Enter submits `Rename`, Escape cancels, blur submits.
     - Other scopes show plain text.
  3. Toolbar:
     - Primary `Variant::Inverted`: `Review due {n}` → `Review(Due)`. With 0 due, `Review new {n}` → `Review(New)`. With both 0, `Cram`.
     - `Variant::Default` `New card`, shown only where `offers_new_card`.
     - `ToggleGroup` with the five views, each with a Lucide icon and an accessible label of the view's name.
     - Search `Input`, which writes `filter.query`.
     - Task 4's popover trigger slot.
     - On a deck only, a `MoreHorizontal` `menu`:
       - `New sub-deck`.
       - `Reverse cards: On / Off / Inherit`, three commands of which the current one is checked.
       - `Export CSV…` and `Export Markdown…`.
       - `Archive deck`.
       - `Delete deck`, disabled with the label `Delete deck (has {reason})` when `deck_contents(..).blocker_reason()` is `Some`.
- **Shell wiring:**
  - `Rename` and `Archive` reuse the sidebar's existing `Action::RenameDeck` and `Action::ArchiveDeck` handlers.
  - `Delete` reuses `delete_deck`. `NewSubDeck` starts the sidebar's `Naming::Deck { parent }`.
  - `Export` reuses the save-dialog path of `shell::export_to` with `Command::ExportCsv` or `Command::ExportMarkdown`.
  - `SetView` sends `Command::SetDeckView` for a deck and sets `scope_view` otherwise.
- **Produces `StudyController::start(&self, queue: Queue, deck: Option<Id>)`:** the deck goes into `DuePrompts` and `NewPrompts`. All callers are updated.
- **Produces `StudyController::cram(&self, spec: ViewSpec)`:** sends `Command::CardsForView { spec }`, turns `Outcome::Cards` into `cram_entries`, then opens `Screen::Study(Session::cram(entries))`. It does nothing on an empty list.
- **Keymap:**
  - `CramSession` becomes `runnable: true` and is bound `Surface::Library` to `Chord::key(Key::Char('x'))`.
  - `FocusSearch` gets `/` if it is not bound yet. `no_chord_is_bound_twice_on_one_surface` must still pass.

- [ ] **Step 1: Write the failing tests in `tests/shell.rs`.**
  - `the_header_shows_the_deck_path`: buttons `Home` and `Spanish` exist, and pressing `Home` selects `home`.
  - `renaming_the_title_saves_on_enter`.
  - `an_empty_or_taken_title_is_refused`: the old title stays and the sidebar's refusal text shows.
  - `escape_cancels_the_title_edit`.
  - `a_refresh_keeps_the_title_field`: start an edit, type, run an unrelated store write, and the field and its text remain.
  - `review_offers_new_then_cram`.
  - `x_crams_the_filtered_cards`: with search `hola` the session holds only the matching card's prompts.
  - `the_view_switch_persists_on_a_deck`: choose `List`, and after reopening the library the deck reads `ViewMode::List`.
  - `a_scope_view_is_not_stored`.
  - `the_deck_menu_blocks_delete_with_cards`.
  - In keymap tests, `x_crams_and_slash_searches`.
- [ ] **Step 2:** `cargo test -p typr --test shell` → FAIL.
- [ ] **Step 3:** Implement and register `components/deck_header.rs`.
- [ ] **Step 4:** `cargo test -p typr && bash scripts/check-tokens.sh` → PASS.
- [ ] **Step 5:** `git commit -m "feat(library): add the deck header with breadcrumbs, title, toolbar and cram"`

---

### Task 4: Filter & Sort popover and Save as view

**Files:**
- Create: `crates/typr/src/components/filter_popover.rs`
- Modify: `components/deck_header.rs` (fill the trigger slot), `shell/mod.rs`
- Modify: `check-tokens.sh`, `appearance.rs`
- Test: `crates/typr/tests/shell.rs`

**Interfaces:**
- **Consumes:** `Filter`, `spec_for_new_view` and the sidebar's `Action::CreateView(String)` handler.
- **Produces `pub fn filter_popover(snapshot: Signal<Snapshot>, filter: Signal<Filter>, on_save: impl Fn(String) + Clone + 'static) -> impl IntoElement`:**
  - A `popover` whose trigger is a ghost `Filter & Sort` button showing a dot when the filter is not the scope default.
  - **Sort:** a `Select` over `Sort::ALL` using labels. Choosing a sort sets `dir = sort.natural()`.
  - **Direction:** a direction `Toggle` (`Ascending` / `Descending`).
  - **Mode:** an `Active` / `Archived` `ToggleGroup`.
  - **Pinned:** a `Pinned only` `Switch`.
  - **Tags:** chips from `snapshot.tag_tree()` roots that toggle `filter.tags`.
  - **Save:** `Save as view…` swaps in a name `Input`. Enter calls `on_save(name)`; the shell builds the spec from the current `Filter` and scope, not only the query.
  - **Reset:** `Reset filter` restores `Filter::for_scope`.

- [ ] **Step 1: Write the failing tests.**
  - `sorting_by_due_reorders_the_grid`.
  - `the_direction_toggle_flips_the_order`.
  - `pinned_only_hides_unpinned`.
  - `a_tag_chip_filters_and_unfilters`.
  - `save_as_view_stores_the_whole_filter`: the stored `SavedView.spec` has the sort, tags and pinned flag, and its `deck` is the current deck.
  - `reset_filter_restores_the_scope_default`.
  - `switching_decks_clears_the_search` (Review Focus 1).
- [ ] **Step 2:** FAIL.
- [ ] **Step 3:** Implement. `spec_for_new_view` gains a `filter: &Filter` parameter in place of `query: &str`; update its callers and tests.
- [ ] **Step 4:** `cargo test -p typr && bash scripts/check-tokens.sh` → PASS.
- [ ] **Step 5:** `git commit -m "feat(library): add the filter and sort popover with save as view"`

---

### Task 5: Child decks, empty states and the Archived view

**Files:**
- Create: `crates/typr/src/components/child_decks.rs`
- Modify: `shell/mod.rs`. The `archived` block moves into the workspace body.
- Modify: `check-tokens.sh`, `appearance.rs`
- Test: `tests/shell.rs`, `tests/library.rs`

**Interfaces:**
- **Consumes:** `child_decks` and `Filter::is_default_for`.
- **Produces `pub fn child_decks_strip(decks: Memo<Vec<ChildDeck>>, on_open: impl Fn(Id) + Clone + 'static) -> impl IntoElement`:**
  - A `flex_row().flex_wrap().gap_3()` of `Tile` buttons labelled `Open {name}`, each `min_w child_deck_min_width()`.
  - Each tile shows a `Lucide` folder icon, the name, `{cards} cards` and `{due} due`; the due count shows only when above 0.
  - A layered `2pt` rim sits under the tile surface, drawn from `tokens::border`.
  - It renders nothing for an empty list.
- **Empty state, via `ui::status::Empty`:**
  - With a non-default filter: `No cards match this filter` plus a `Reset filter` button.
  - With a default filter on a deck: `This deck is empty` plus `New card` when `offers_new_card`.
  - Other scopes keep `empty_message`.
- **Archived view:** when `key == "archived"` or `filter.mode == Archived`:
  - It lists archived decks, then the archived cards in the active view.
  - Every deck row and card row has `Restore`, which sends `ArchiveDeck { archived: false }` or `ArchiveCard { archived: false }`.
  - This replaces the bare Phase 2 list. The ~12pt gap from Phase 2 goes away because nothing is drawn for an empty deck list.

- [ ] **Step 1: Write the failing tests.**
  - `child_decks_open_on_press`: the selection becomes `deck:<child>`.
  - `an_archived_child_is_not_shown`.
  - `a_filtered_empty_deck_offers_reset`.
  - `an_empty_deck_offers_new_card`.
  - `archived_cards_and_decks_restore`: both return to the active view with `due_at` unchanged.
- [ ] **Step 2:** FAIL.
- [ ] **Step 3:** Implement and register.
- [ ] **Step 4:** PASS, and `check-tokens.sh` exits 0.
- [ ] **Step 5:** `git commit -m "feat(library): add child deck tiles, filter empty states and archived restore"`

---

### Task 6: Grid view — Mochi card tiles

**Files:**
- Modify: `crates/typr/src/pages/grid.rs`
- Modify: `shell/mod.rs`
- Test: `tests/grid.rs` (or wherever `grid` is tested today), `tests/shell.rs`

**Interfaces:**
- **`grid(...)` changes:**
  - It gains `content_width: impl Fn() -> f32 + Clone + 'static`. The shell passes the window width less the live sidebar width (0 when collapsed) less padding, which replaces the fixed `tokens::sidebar_width()` in `content_width()`.
  - It gains `on_pin: impl Fn(Id, bool)` and `on_reverse: impl Fn(Id, Option<bool>)`.
- **`Tile` gains `reverse: Option<bool>` and `both_ways: bool`.** `both_ways` is the card's effective reverse. Resolve it with the same inheritance the store uses; look for the existing resolver under `typr_core::library` or `model`, and do not re-derive it.
- **Tile look:**
  - A `surface` with `radius`, a `2pt` bottom lip and `elevation::card()`.
  - The preview is clipped at `tile_preview_max_height()` and fades out at the bottom.
  - The `N hidden sides` badge is muted. Tags are pills.
  - The footer reads the due or interval.
  - Quick actions show on hover or focus: `Edit`, `Pin`/`Unpin`, `Trash`, and a reverse `Toggle` labelled `Ask both ways` with an `⇄` indicator when `both_ways`.
  - Press scale is `PRESS_SCALE`.
- **A trailing `DashedCard` `New card` slot** is the last virtual item when `offers_new_card`, so the list length is `tiles + 1`.

- [ ] **Step 1: Write the failing tests.**
  - `grid_columns_follow_the_sidebar`: collapsing the sidebar at a fixed window width raises `grid_columns`.
  - `a_two_way_card_says_so_and_toggles`: pressing `Ask both ways` sends `SetCardReverse`, and the deck's `reverse` is unchanged.
  - `pin_from_the_tile`.
  - `the_dashed_tile_creates_a_card`.
  - `arrow_keys_follow_grid_order`.
- [ ] **Step 2:** FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** `cargo test -p typr` → PASS.
- [ ] **Step 5:** `git commit -m "feat(library): restyle grid tiles with quick actions and a new card tile"`

---

### Task 7: List view

**Files:**
- Create: `crates/typr/src/pages/list.rs`
- Modify: `pages/mod.rs` (`NAMES`), `shell/mod.rs`. Add the `view_switch` there: a `dynamic` matching `view.get()`. Views without a module yet fall back to the grid until their task lands.
- Modify: `check-tokens.sh`, `appearance.rs`
- Test: `tests/shell.rs`

**Interfaces:**
- **Produces `pub fn list(tiles: Memo<Vec<Tile>>, chosen: Signal<Option<Id>>, on_open, on_delete) -> impl IntoElement`:**
  - A `virtual_list` with one row per tile, each `min_h list_row_min_height()` with a `border_b_1` in `tokens::border`.
  - Left side: the name or preview as one truncated line.
  - Right side: tag pills, the due badge, and `Edit` and `Trash` ghost buttons that show on hover or focus.
  - The chosen row gets `tokens::selection()`.
  - It reuses `Tile` and the grid's `Schedule` text, and the empty state is the grid's.
- **Produces `pub(crate) fn view_switch(view: Memo<ViewMode>, ...) -> impl IntoElement`** in `shell/mod.rs`, so later tasks add one arm each.

- [ ] **Step 1: Write the failing tests.**
  - `the_list_shows_one_row_per_card`.
  - `switching_views_keeps_the_selected_card` (from the deck-views scenario).
  - `enter_edits_from_the_list`.
  - `arrow_keys_follow_list_order`.
- [ ] **Step 2:** FAIL.
- [ ] **Step 3:** Implement and register.
- [ ] **Step 4:** PASS, and `check-tokens.sh` exits 0.
- [ ] **Step 5:** `git commit -m "feat(library): add the list view"`

---

### Task 8: Column view with find in card

**Files:**
- Create: `crates/typr/src/pages/column.rs`
- Modify: `ui/components/resizable.rs`: add `column_split`, or generalise `sidebar_split` with min/default/max parameters, whichever is the smaller diff.
- Modify: `pages/mod.rs`, `shell/mod.rs`, `check-tokens.sh`, `appearance.rs`
- Test: `tests/library.rs` (pure find), `tests/shell.rs`

**Interfaces:**
- **Produces `pub fn find_matches(text: &str, needle: &str) -> Vec<std::ops::Range<usize>>`:**
  - It works on `folded` text and returns byte ranges into the original, so `cancion` matches `Canción`.
  - Matches do not overlap. An empty needle gives no matches.
- **Produces `pub fn column(tiles: Memo<Vec<Tile>>, cards: Memo<Vec<CardSummary>>, chosen: Signal<Option<Id>>, on_edit: impl Fn(Id) + Clone + 'static) -> impl IntoElement`:**
  - **Left pane:** a `virtual_list` of compact rows with a selected wash and a due dot. It sits in a resizable pane: min `column_list_min_width()`, default `column_list_width()`, max `column_list_max_width()`.
  - **Right pane:** `max_w reading_width()`, `mx_auto`. It holds the chosen card's sides read-only through `text_view`, separated by `Separator`, and an `Edit` button that calls `on_edit`.
  - **Find row in the right pane:**
    - An `Input` labelled `Find in card`, previous and next icon buttons, and the text `{i} of {n}` or `No match`.
    - Next and previous wrap around and scroll the side holding the match into view (R7).
  - **Sticky bottom info bar:** tags, the due date, the schedule, backlinks (`references` of the other cards that point at this one), and the same `Ask both ways` reverse toggle as the grid tile.
  - With no card chosen, the column selects the first card.

- [ ] **Step 1: Write the failing tests.**
  - `find_matches_folds_and_counts`: `"Canción y canción"` with `cancion` gives 2 ranges, and an empty needle gives none.
  - `column_find_reports_the_current_match`: `1 of 2`, then next gives `2 of 2`, then next wraps to `1 of 2`.
  - `column_find_says_no_match`.
  - `column_edit_opens_the_editor`.
  - `arrow_keys_follow_column_order`: the right pane shows the newly chosen card.
- [ ] **Step 2:** FAIL.
- [ ] **Step 3:** Implement and register.
- [ ] **Step 4:** PASS.
- [ ] **Step 5:** `git commit -m "feat(library): add the column view with find in card"`

---

### Task 9: Notebook view and the reorder and insert keys

**Files:**
- Create: `crates/typr/src/pages/notebook.rs`
- Modify: `pages/library.rs` (the pure position helpers), `shell/mod.rs`, `shell/editor.rs`, `keymap.rs`
- Modify: `check-tokens.sh`, `appearance.rs`
- Test: `tests/library.rs`, `tests/shell.rs`, `tests/persistence.rs`

**Interfaces:**
- **Produces `pub fn deck_rank(snapshot: &Snapshot, card: Id) -> Option<u32>`:** the card's index among *every* card of its deck, ordered by `(position, id)`. That is the index `Command::MoveCardTo` expects, because the store's order includes trashed and archived cards.
- **Produces `pub fn move_target(snapshot: &Snapshot, visible: &[Id], card: Id, up: bool) -> Option<u32>`:**
  - Returns the `deck_rank` of the nearest visible neighbour in the same deck, above or below.
  - Returns `None` at the ends, when that neighbour is in another deck, or when the sort is not `Deck order` (R5; the caller passes `visible` only under that sort).
- **Produces `EditorController::new_card_at(&self, sidebar: Sidebar, anchor: Id, below: bool)`:**
  - Sends `CreateCard` in the anchor's deck. On `Outcome::Card(id)` it sends `MoveCardTo { card: id, position: deck_rank(anchor) + below as u32 }`, then opens the editor.
  - If the move is refused, it still opens the card and reports the refusal through `sidebar.refuse`.
- **Produces `pub fn notebook(cards: Memo<Vec<CardSummary>>, chosen: Signal<Option<Id>>, on_open: impl Fn(Id), on_insert: impl Fn(Id, bool), on_move: impl Fn(Id, bool)) -> impl IntoElement`:**
  - A `scroll` of `surface` note cards, each `max_w reading_width()` and `mx_auto`, with `gap_4` between them.
  - Each card shows every side rendered through `text_view`, separated by `Separator`.
  - Each card has `Move up`, `Move down` and `Edit` ghost buttons that show on hover or focus.
  - Between cards there is a `+ Add card` divider that shows on hover and calls `on_insert(anchor, true)`.
- **Keymap:** `AddCardBelow`, `AddCardAbove`, `MoveCardUp` and `MoveCardDown` become `runnable: true` and are dispatched in `run` on `Screen::Library`, in every view (R5).

- [ ] **Step 1: Write the failing tests.**
  - `deck_rank_counts_trashed_cards`.
  - `move_target_stays_in_the_deck`: a neighbour in a child deck gives `None`, and the first card moving up gives `None`.
  - `notebook_reads_in_deck_order_pins_included` (R1).
  - `o_adds_a_card_below_the_selection`: the new card sits between the selected card and the next, and the editor is open.
  - `a_adds_a_card_above`.
  - In `persistence.rs`, `moving_up_persists_and_keeps_the_due_date`, from the deck-views scenario.
  - `move_keys_do_nothing_under_another_sort`.
- [ ] **Step 2:** FAIL.
- [ ] **Step 3:** Implement and register.
- [ ] **Step 4:** `cargo test -p typr` → PASS.
- [ ] **Step 5:** `git commit -m "feat(library): add the notebook view with insert and reorder keys"`

---

### Task 10: Table view over `data_table`

**Files:**
- Create: `crates/typr/src/ui/components/data_table.rs`. Register it in `ui/components/mod.rs`. It is the only new file allowed `nsh_base::`.
- Create: `crates/typr/src/pages/table.rs`
- Modify: `pages/mod.rs`, `shell/mod.rs`, `check-tokens.sh`, `appearance.rs`
- Test: `tests/shell.rs`, `tests/ui_*.rs` (the component)

**Interfaces:**
- **Before writing:** read `nsh-base-0.8.0/src/data_table/{mod.rs,data.rs}` and the nsh skill's data_table recipe. `DataTableProps`, `DataTableColumn`, `DataTableRows`, `DataTableSort` and `DataTablePress` are the adapter surface.
- **Produces `ui::data_table::DataTable`:** a `#[component]` whose props are:
  - `columns: Prop<Vec<Column>>`, where `Column { key: SharedString, title: SharedString, width: Points, sortable: bool }`.
  - `rows: Prop<Vec<Vec<SharedString>>>` and `row_ids: Prop<Vec<Id>>`.
  - `sorted: Prop<Option<(SharedString, SortDir)>>`.
  - `selected: Prop<Option<Id>>`.
  - `accessibility_label`.
  - Events: `RowPressed(Id)` and `HeaderPressed(SharedString)`.
  - Header, cell and selected-row styles come from tokens: header `canvas` plus muted `text_xs`, rows with a `border` hairline, and the selected row `selection()`.
  - Column widths live in a local signal and resize through the base table.
- **Produces `pub fn table(cards: Memo<Vec<CardSummary>>, filter: Signal<Filter>, chosen: Signal<Option<Id>>, on_open: impl Fn(Id)) -> impl IntoElement`:**
  - Columns: `Card`, `Sides`, `Tags`, `Status / Due`, `Reviews`, `Updated`.
  - Header-to-sort map: `Card` → `FirstSide`, `Status / Due` → `DueDate`, `Reviews` → `Reviews`, `Updated` → `LastEdited`. `Sides` and `Tags` are not sortable.
  - Pressing the active column's header flips `dir`. Pressing another sets that sort with `natural()`.
  - A single press selects a row; a second press on the selected row opens it.

- [ ] **Step 1: Write the failing tests.**
  - `the_table_lists_six_columns`.
  - `a_header_press_sorts_then_flips`: the `filter` signal reads `DueDate` ascending, then descending.
  - `an_unsortable_header_does_nothing`.
  - `pressing_a_selected_row_opens_it`.
  - `arrow_keys_follow_table_order`.
  - In the component's `ui_*` test: `data_table_draws_its_rows` across light and dark.
- [ ] **Step 2:** FAIL.
- [ ] **Step 3:** Implement and register both files.
- [ ] **Step 4:** `cargo test -p typr && bash scripts/check-tokens.sh` → PASS.
- [ ] **Step 5:** `git commit -m "feat(library): add the table view over a styled data table"`

---

### Task 11: Multi-select and the floating action bar

**Files:**
- Create: `crates/typr/src/components/selection_bar.rs`
- Modify: `pages/grid.rs`, `pages/list.rs`, `pages/table.rs`: a hover `Checkbox` labelled `Select {name}` on each tile or row, shown while hovered or while the selection is not empty.
- Modify: `shell/mod.rs`, `shell/navigation.rs`, `check-tokens.sh`, `appearance.rs`
- Test: `tests/shell.rs`

**Interfaces:**
- **Produces `picked: Signal<BTreeSet<Id>>`** in the shell, passed to the grid, list and table views:
  - Shift-press on a tile or row toggles membership.
  - `LibraryNav` prunes ids not in `visible()` with the same effect that prunes `selection`, and clears `picked` on a scope change.
- **Produces `pub enum BarAction`:** `MoveTo(Id)`, `Tag(String)`, `Pin(bool)`, `Archive`, `Trash`, `Clear`.
- **Produces `pub fn selection_bar(picked: Memo<usize>, all_pinned: Memo<bool>, decks: Memo<Vec<(Id, String)>>, on_action: impl Fn(BarAction) + Clone + 'static) -> impl IntoElement`:**
  - A bottom-centred `Variant::Inverted` pill holding `{n} selected`.
  - `Move to…` is a `menu` of live decks.
  - `Tag…` is a `popover` with an `Input`; Enter adds the tag.
  - `Pin` shows, or `Unpin` when every picked card is pinned.
  - Then `Archive`, `Trash` and `Clear`.
  - The bar enters and leaves with `FAST` opacity plus an `8pt` upward slide, and appears instantly under `reduce_motion()`.
- **Shell:** each action sends one command per picked id (R8):
  - `MoveCard`.
  - `SetTags` with the card's tags plus the new one, deduplicated case-insensitively.
  - `SetPinned`.
  - `ArchiveCard { archived: true }`.
  - `TrashCard`.
  - Then it clears `picked`.

- [ ] **Step 1: Write the failing tests.**
  - `checking_two_cards_shows_the_bar`: `2 selected`.
  - `the_selection_survives_a_view_switch`.
  - `a_trashed_or_filtered_card_leaves_the_selection`: the bar hides at 0 (Review Focus 5).
  - `changing_scope_clears_the_selection`.
  - `batch_trash_moves_every_picked_card`.
  - `batch_move_and_tag`: the tag is added once, and an existing tag in another case is not duplicated.
  - `pin_turns_to_unpin_when_all_are_pinned`.
- [ ] **Step 2:** FAIL.
- [ ] **Step 3:** Implement and register.
- [ ] **Step 4:** `cargo test -p typr && bash scripts/check-tokens.sh` → PASS.
- [ ] **Step 5:** `git commit -m "feat(library): add multi-select with a floating action bar"`

---

### Task 12: Docs, motion inventory and the full check

**Files:**
- Modify: `DESIGN.md`, `docs/specs/deck-views/spec.md` (known limits), `docs/specs/card-library/spec.md` (the order list gains deck order)

- [ ] **Step 1: Update `DESIGN.md`.**
  - Motion rows: tile hover `INSTANT`, tile press `PRESS_SCALE` with `FAST`, selection bar `FAST` with an `8pt` slide, view switch with no motion, each with its reduced-motion behaviour.
  - Component rows: deck header, filter popover, child decks, selection bar, data table.
- [ ] **Step 2: Record the known limits** in `deck-views/spec.md`, using the same "Known limits" style as `sidebar/spec.md`:
  - R4: scope views are kept in memory only.
  - R5: the move keys work only under deck order.
  - R7: find in card has no painted highlight.
  - R6: deck template editing is deferred to Phase 5.
  - R8: batch actions write once per card.
- [ ] **Step 3: Run the full set:**
  - `cargo test --workspace`
  - `cargo clippy -p typr --all-targets -- -D warnings`
  - `bash scripts/check-tokens.sh`
  - `mise exec -- nsh check`
  - `mise exec -- nsh test`
  - Expected: all pass.
- [ ] **Step 4: Screenshots.** Use the run-typr skill to take light and dark screenshots of each of the five views, the popover and the selection bar. A blank frame is a failure.
- [ ] **Step 5:** `git commit -m "docs: record phase 3 deck workspace motion and limits"`
