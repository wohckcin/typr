# Mochi UI — Phase 2: Shell, Collapsible Sidebar & Jump-to Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace typr's static 220pt sidebar and full-width command palette with Mochi's resizable, collapsible navigation rail (Home / Due today / All cards, Decks, Tags, Views, sticky footer) and a centered ⌘K Jump-to modal over decks, cards and commands.

**Architecture:** A new `ui::resizable` wrapper over `nsh_base::h_resizable` splits the shell into sidebar and work area; the shell owns `sidebar_open` / `sidebar_width` signals (in memory). The sidebar keeps its data/state split (`Item` list + `Sidebar` signals) and gains Tags/Views groups, section folding and a typed `Action` callback replacing the `new-deck:` string protocol. New sidebar scopes (`home`, `all`, `tag:<path>`, `view:<id>`, `archived`) resolve through typr-core's existing `ViewSpec::cards`, so typr-core is untouched. Jump-to is a new `ui::jump_to` component over `nsh_base::command` (groups, footer, search prefix) fed by `pages::keymap::jump_items`.

**Tech Stack:** Rust 1.100.1, `nsh-core 0.8.0`, `nsh-base 0.8.0` (`h_resizable`, `resizable_panel`, `command`, `menu`, `tree`), `nsh-icon-lucide 0.2.3`, `nsh-testing`.

**Spec:** [2026-12-06-mochi-ui-phase-2-shell-sidebar-design.md](../specs/2026-12-06-mochi-ui-phase-2-shell-sidebar-design.md), capability spec [sidebar/spec.md](../specs/sidebar/spec.md).

## Global Constraints

- `crates/typr-core` is not modified.
- No `px(`, `rgb(`, `rgba(`, `hsl(`, `hsla(` or `nsh_base::` in `pages/`, `components/`, `shell/`; no `on_key_with(` or `.role(` in `crates/typr/src/ui/` (`scripts/check-tokens.sh`).
- Any new file under `pages/`, `components/` or `shell/` is added to the `screens` list in `scripts/check-tokens.sh`; any new screen-level component gets a Light/Dark probe in `crates/typr/tests/appearance.rs`.
- Icons are `Lucide::*` through `ui::icons` (use the variant names `nsh-icon-lucide 0.2.3` actually exports, e.g. `House` if `Home` is absent).
- Geometry: sidebar default `240pt`, min `180pt`, max `360pt`; Jump-to `max_w 600pt`, input `50pt` tall, results `max_h 480pt`; title bar `32pt` drag strip stays uninterrupted.
- Copy (exact): `Jump to…`, `Jump to a deck, card, or command…`, `Home`, `Due today`, `All cards`, `Decks`, `Tags`, `Views`, `New Deck`, `New view`, `Local Library`, `Local`, `Archived`, `Settings`, `Trash`, `Library closed: {why}`, hints `Navigate`, `Open`, `Close`.
- Cloud/account chrome is a local placeholder only. Sidebar width and collapse are in-memory (persisting needs a typr-core setting: out of scope).
- Motion honours `reduce_motion()`; hover washes use `motion::INSTANT`.
- Conventional commits per task (`feat(ui): …`, `feat(sidebar): …`, `feat(shell): …`, `docs: …`); no push.

## Review Focus

1. **Inline naming survives a refresh**: a snapshot refresh (any store write) while the rename / sub-deck / view-name field is open must keep the field, its text and focus. Pinned in Task 4 (`a_refresh_keeps_the_rename_field`).
2. **Selection never points at a row that is gone**: deleting or archiving the selected deck selects its live parent or `all`; deleting the selected view selects `all`. Pinned in Task 5.
3. **The sidebar always comes back**: after collapsing, ⌘\ restores it on every screen (Settings, Trash, editor), and the `Show sidebar` button exists while collapsed. Pinned in Task 5.
4. **The row menu is its own target**: pressing a deck's `Deck actions` trigger must not fold the parent deck or change the selection. Pinned in Task 4.
5. **Jump-to on awkward data**: a card whose preview is empty (a diagram with no caption) lists as `Untitled card`; trashed cards and archived decks are not offered; an empty query shows every group. Pinned in Task 6.

---

### Task 1: Keymap toggle command and shell geometry tokens

**Files:**
- Modify: `crates/typr/src/keymap.rs`
- Modify: `crates/typr/src/ui/foundation/tokens.rs`
- Test: `crates/typr/src/keymap.rs` (unit tests), `crates/typr/tests/ui_size.rs`

**Interfaces:**
- Produces: `keymap::Command::ToggleSidebar` (appended **last** in the enum, `COMMANDS` and `ALL` so `COMMANDS[self as usize]` stays aligned; name `toggle-sidebar`, label `Show or hide the sidebar`, runnable), bound `Surface::Library`, `Chord::command(Key::Char('\\'))` (prints `⌘\`).
- Produces: `tokens::sidebar_width() -> Points` = 240; `tokens::jump_to_max_width()` = 600; `tokens::jump_to_input_height()` = 50; `tokens::jump_to_list_max_height()` = 480.

- [ ] **Step 1: Failing tests.** In `keymap.rs` tests add `the_sidebar_toggles_on_command_backslash`: `dispatch(Surface::Library, Chord::command(Key::Char('\\'))) == Some(Command::ToggleSidebar)`, `Command::from_name("toggle-sidebar") == Some(Command::ToggleSidebar)`, `Command::ToggleSidebar.label() == "Show or hide the sidebar"`, `ALL.len() == COMMANDS.len()` and every `ALL[i] as usize == i`. In `tests/ui_size.rs` add `the_shell_geometry_is_mochis` asserting the four token values above plus `sidebar_min_width() == 180`, `sidebar_max_width() == 360`.
- [ ] **Step 2:** `cargo test -p typr --lib keymap && cargo test -p typr --test ui_size` → FAIL (missing variant / 220 ≠ 240).
- [ ] **Step 3:** Implement. Also add a headless check is not needed here; `no_chord_is_bound_twice_on_one_surface` must still pass.
- [ ] **Step 4:** Same command → PASS; `cargo test -p typr --test keymap` still PASS.
- [ ] **Step 5:** `git commit -m "feat(keymap): add sidebar toggle command and shell geometry tokens"`

---

### Task 2: `ui::resizable`, tree row trailing slot, flush dialog

**Files:**
- Create: `crates/typr/src/ui/components/resizable.rs`
- Modify: `crates/typr/src/ui/components/mod.rs` (and `ui/mod.rs` re-export, matching how other components are exported)
- Modify: `crates/typr/src/ui/components/tree.rs`
- Modify: `crates/typr/src/ui/components/dialog.rs`
- Test: Create `crates/typr/tests/ui_resizable.rs`; modify `crates/typr/tests/ui_tree.rs`, `crates/typr/tests/ui_gallery.rs`

**Interfaces:**
- Produces: `ui::resizable::sidebar_split(open: Signal<bool>, width: Signal<Points>, side: impl IntoElement + 'static, main: impl IntoElement + 'static) -> impl IntoElement` — `h_resizable()` with two panels: side panel `size(width)`, `size_range(sidebar_min_width()..sidebar_max_width())`, `fixed(true)`, `visible(open)`, writing `width` from its `Resize` event; main panel has no size. Handle: `handle_accessibility_label("Resize sidebar")`, indicator a 1pt `tokens::sidebar_border` line that washes to `tokens::primary` at 20% alpha on `group-hover`/`group-active` (via `handle_style`/`handle_class`; `transition` `INSTANT`, none under `reduce_motion()`). The base band is 9pt; keep it (spec's 8pt is the base's 9pt — note in DESIGN.md, Task 7).
- Produces: `TreeProps.trailing: Prop<Option<Renderer<TreeValueChange>>>` — called per row with `TreeValueChange { value: Some(row id) }`; its element is drawn after the badge, `flex_shrink_0`. `None` (default) draws nothing.
- Produces: `dialog::dialog_flush<V>(open: Signal<bool>, max_width: Points, content: impl Fn() -> V + 'static) -> impl IntoElement` — same as `dialog_sized` but the card has no padding and clips (`overflow_hidden`); share one private builder with `dialog_sized` rather than copying it.

- [ ] **Step 1: Failing tests.**
  - `ui_resizable.rs::the_split_shows_both_panels_and_an_adjustable_handle`: probe with `open = true` draws `text:Side` and `text:Main`, and `role:adjustable[Resize sidebar]` exists.
  - `ui_resizable.rs::closing_hides_the_side_panel_and_its_handle`: a button sets `open = false`; `Side` gone, `Main` stays, no `role:adjustable`; pressing again brings `Side` back.
  - `ui_tree.rs::a_trailing_renderer_draws_after_the_row`: renderer returns `text(format!("act:{id}"))` only for `id == "b"`; `act:b` shows, `act:a` does not.
  - `ui_gallery.rs::a_flush_dialog_closes_on_escape`: opens, shows content, Escape closes.
- [ ] **Step 2:** `cargo test -p typr --test ui_resizable --test ui_tree --test ui_gallery` → FAIL (missing items).
- [ ] **Step 3:** Implement the three interfaces.
- [ ] **Step 4:** Same command → PASS; `bash scripts/check-tokens.sh` exit 0.
- [ ] **Step 5:** `git commit -m "feat(ui): add resizable sidebar split, tree trailing slot, and flush dialog"`

---

### Task 3: Sidebar rows and scopes (data only)

**Files:**
- Modify: `crates/typr/src/components/sidebar.rs` (`Group`, `items_from`, `Sidebar::new`, `key_of_selection`)
- Modify: `crates/typr/src/pages/library.rs`
- Test: `crates/typr/tests/sidebar.rs` (pure tests), `crates/typr/tests/library.rs`

**Interfaces:**
- Produces: `Group::{Navigation, Decks, Tags, Views, Utilities}`, `Group::ALL` in that order; `label()`: `"Decks"`, `"Tags"`, `"Views"`, empty for the other two.
- Produces row keys from `items_from`, in order: `home` (Home, house icon), `inbox:due` (Due today, Clock, `due` = `inbox_cards(.., Inbox::Due).len()`), `all` (All cards, Layers); decks as today (`deck:<id>`); tags from `snapshot.tag_tree()` as `tag:<path>` (label = last segment, parent = `tag:<parent path>`, `due` = `branch.cards`, `has_children`, Tag icon, group `Tags`); views as `view:<id>` (name, Bookmark icon, group `Views`); utilities `archived` (Archived, Archive icon), `settings`, `trash` (Trash2 icon, `due` = trashed card count). The `inbox` and `inbox:new` rows are gone (the keys still resolve in `cards_in`: the shell's "Review new" count uses `inbox:new`). `Item.due` doc becomes "the count the row states".
- Produces: `Sidebar::new` selects `home` when present, else the first row.
- Produces: `pages::library::spec_of(snapshot: &Snapshot, key: Option<&str>) -> Option<ViewSpec>` — `None`/`home`/`all` → `ViewSpec::default()`; `tag:<path>` → `tags = vec![path]`; `view:<id>` → that saved view's spec (missing id → `None`); `archived` → `mode = CardMode::Archived`; anything else `None`. `ViewSpec` is `#[non_exhaustive]`: build from `ViewSpec::default()` and assign fields.
- Produces: `cards_in` uses `spec_of` first (`spec.cards(snapshot)` cloned), else today's `selection_of_key` path.
- Produces: `pages::library::spec_for_new_view(snapshot: &Snapshot, key: Option<&str>, query: &str) -> ViewSpec` — `spec_of`, or `deck = Some(id)` for `deck:<id>`, else default; `query` set from the search field.
- Produces: `empty_message` adds `home`/`all` → `"No cards yet"`, `tag:` → `"No cards have this tag"`, `view:` → `"No cards match this view"`, `archived` → `"Nothing is archived"`; `offers_new_card` is false for `tag:`, `view:`, `archived`.
- Produces: `key_of_selection(Selection::Inbox(Inbox::All) | Selection::All) == "all"`.

- [ ] **Step 1: Failing tests.**
  - `sidebar.rs::a_new_library_reads_as_the_reference_layout` → labels `["Home", "Due today", "All cards", <starter decks…>, "Archived", "Settings", "Trash"]`.
  - `sidebar.rs::tags_nest_by_path_and_count_their_cards`: cards tagged `lang/es` (2) and `lang/fr` (1) → `tag:lang` due 3 with children `tag:lang/es` (2, label `es`) and `tag:lang/fr` (1).
  - `sidebar.rs::saved_views_are_rows`: one view named `Verbs` id 7 → `view:7` in group `Views`.
  - `sidebar.rs::the_due_today_row_counts_due_cards` (replaces `the_inbox_rows_count_their_cards`).
  - `library.rs::due_today_excludes_future_cards_and_all_cards_holds_both` (spec scenario) and `library.rs::trashed_and_archived_deck_cards_stay_out`: a trashed due card and a card in an archived deck appear in neither `inbox:due` nor `all`; a note (0 prompts) appears in `all` only.
  - `library.rs::a_tag_scope_includes_child_tags`, `library.rs::a_view_scope_uses_its_saved_spec`, `library.rs::archived_lists_archived_cards`, `library.rs::a_deleted_decks_fallback_is_all_cards` (`key_of_selection(Selection::Inbox(Inbox::All)) == "all"`).
- [ ] **Step 2:** `cargo test -p typr --test sidebar --test library` → FAIL.
- [ ] **Step 3:** Implement. Keep `label_with_due` for now (Task 4 removes it).
- [ ] **Step 4:** Same command → PASS. Headless sidebar/shell tests that depended on the Inbox row may now fail; they are updated in Tasks 4–5 — list them in the commit body.
- [ ] **Step 5:** `git commit -m "feat(sidebar): add home, all cards, tag, view and archived scopes"`

---

### Task 4: Sidebar column view

**Files:**
- Modify: `crates/typr/src/components/sidebar.rs`
- Modify: `crates/typr/tests/sidebar.rs`, `crates/typr/tests/appearance.rs` (new `sidebar` signature), `crates/typr/tests/a11y.rs` if it builds the sidebar directly
- Modify (compile only): `crates/typr/src/shell/mod.rs` — adapt `sidebar_picker` to the new callback with today's behaviour for `Select` and `CreateDeck { parent: None }`; other actions are wired in Task 5.

**Interfaces:**
- Consumes: `ui::tree` `trailing` (Task 2), `ui::menu::{menu, Commands}`, `ui::button::icon_button`, `ui::status::{badge, keycap}`, `ui::separator`, `keymap::chord_of(Surface::Library, Command::ShowPalette)`.
- Produces: `pub enum Action { Select(SharedString), OpenJumpTo, Collapse, CreateDeck { parent: Option<Id>, name: String }, RenameDeck { id: Id, name: String }, ArchiveDeck(Id), DeleteDeck(Id), CreateView(String), RenameView { id: Id, name: String }, DeleteView(Id) }` (`Clone, Debug, PartialEq`). Names are passed trimmed and only when `deck_name(..)` is `Some`.
- Produces: `pub fn sidebar(state: Sidebar, act: impl Fn(&Action) + Clone + 'static) -> impl IntoElement`. `NEW_DECK_PREFIX` is removed.
- Produces: `pub enum Naming { Deck { parent: Option<Id> }, RenameDeck(Id), View, RenameView(Id) }`; `Sidebar::start_naming(&self, Naming)` (no-op when closed), `stop_naming`, `is_naming() -> bool`, `naming() -> Option<Naming>`.
- Produces: `Sidebar::toggle_section(&self, Group)`, `Sidebar::section_open(&self, Group) -> bool` (all open at start; survives `refresh`; not persisted).
- Layout (top → bottom), canvas `tokens::sidebar_bg`, `p_3`, right border `tokens::sidebar_border`, column fills its panel (no fixed width):
  1. Top row: search trigger (one press target, accessible label `Jump to…`: `input` fill, 1pt `border`, `radius`, Search icon, `Jump to…` in `muted_foreground`, trailing `keycap` of the ShowPalette chord) → `Action::OpenJumpTo`; then `icon_button` PanelLeftClose, `Size::Sm`, `Variant::Ghost`, accessible `Hide sidebar` → `Action::Collapse`.
  2. Scrolling middle (`scroll()` as in `pages/settings.rs`): Navigation tree; then Decks, Tags, Views sections. Section header = one press target toggling the section (Chevron Down/Right, label `text_xs font_medium muted_foreground`), Views header also shows its count (`0` when empty); Decks and Views headers carry a `+` `icon_button` (`New deck` / `New view`). Tags section is omitted when there are no tags; Decks and Views always draw.
  3. Tree rows show counts via `TreeItemData.badge` (non-zero only) — delete `label_with_due`.
  4. Deck and view rows: `trailing` renders, for the **selected** row only, `menu(icon_button(MoreHorizontal/Ellipsis, accessible "Deck actions" | "View actions"), commands)`; deck commands `Rename` → `start_naming(RenameDeck(id))`, `New sub-deck` → `start_naming(Deck { parent: Some(id) })`, `Archive` → `ArchiveDeck(id)`, `Delete` → `DeleteDeck(id)`; view commands `Rename`, `Delete`.
  5. Naming field (one `input`, `auto_focus`) drawn below the Decks tree (deck namings, replacing the `New Deck` row) or below the Views list (view namings); placeholders `Deck name`, `Sub-deck name`, `New name` (renames, `default_value` = current name), `View name`. Submit emits the matching `Action` then `stop_naming`; blank just stops. The `New Deck` row (`list_row`, Plus icon, disabled while closed) stays; empty Views draws a `New view` row.
  6. Footer (not scrolling), `ui::separator` above: account row (User icon in a `muted` circle, `Local Library`, `badge("Local")`) → `Select("settings")`; `Archived`, `Settings`, `Trash` rows (`row_view`, Trash shows its count badge when > 0); refusal text; closed-library state row (unchanged).
- Keep the existing "one dynamic owner for every group" structure (see comment on `groups_view`) so the naming field is not rebuilt under a disposed owner.

- [ ] **Step 1: Failing headless tests in `tests/sidebar.rs`** (update the probes to `Action`, recording the last action in a signal shown as text):
  - `the_column_reads_top_to_bottom`: texts in order `Jump to…`, `Home`, `Due today`, `All cards`, `Decks`, `Tags`, `Views`, `Local Library`, `Archived`, `Settings`, `Trash`.
  - `empty_views_show_their_heading_zero_and_new_view`.
  - `the_trigger_shows_the_palette_chord_and_opens_jump_to`: `⌘K` drawn; pressing `Jump to…` records `OpenJumpTo`.
  - `folding_the_decks_section_hides_its_rows_and_survives_a_refresh`.
  - `a_deck_count_is_a_badge_not_part_of_its_name`: `role:treeitem[Spanish]` exists and `1` is drawn.
  - `the_selected_deck_offers_rename_sub_deck_archive_and_delete`: select Spanish, open `Deck actions`, `Rename` → field with `Spanish`; type `Español` + Enter → `RenameDeck { id, name: "Español" }`; `New sub-deck` + `Verbs` → `CreateDeck { parent: Some(id), .. }`; `Archive` → `ArchiveDeck(id)`; `Delete` → `DeleteDeck(id)`.
  - `opening_deck_actions_does_not_fold_or_reselect` (Review Focus 4): a selected parent with a child; pressing `Deck actions` leaves the child row visible and the selection unchanged.
  - `a_refresh_keeps_the_rename_field` (Review Focus 1): start Rename, type `Esp`, `state.refresh(..)` via the probe button; the field still holds `Esp`.
  - `hide_sidebar_reports_collapse`.
  - Update the existing tests (`pressing_a_row_selects_it`, fold tests, closed-library tests → state row below `Trash`, `pressing_inbox_opens_it…` → `pressing_home_selects_it`).
- [ ] **Step 2:** `cargo test -p typr --test sidebar` → FAIL.
- [ ] **Step 3:** Implement; update `appearance.rs`'s sidebar probe to the new signature (its `Inbox` item may stay; it is a hand-built `Item`).
- [ ] **Step 4:** `cargo test -p typr --test sidebar --test appearance --test a11y && bash scripts/check-tokens.sh` → PASS.
- [ ] **Step 5:** `git commit -m "feat(sidebar): draw mochi sections, row menus, and sticky footer"`

---

### Task 5: Shell — split, collapse, sidebar actions, fallbacks

**Files:**
- Modify: `crates/typr/src/shell/mod.rs`, `crates/typr/src/shell/navigation.rs`
- Test: `crates/typr/tests/shell.rs`, `crates/typr/tests/a11y.rs`, `crates/typr/tests/startup.rs`

**Interfaces:**
- Consumes: `ui::resizable::sidebar_split`, `sidebar::Action`, `pages::library::spec_for_new_view`, `Key::ToggleSidebar`.
- Produces (private to shell): `sidebar_open: Signal<bool>` (true), `sidebar_width: Signal<Points>` (`tokens::sidebar_width()`); `fn sidebar_actions(..) -> impl Fn(&Action) + Clone` replacing `sidebar_picker`; `fn delete_deck(bridge, state, screen, snapshot: &Snapshot, id: Id)` shared by the library view's `Delete deck` button (kept until Phase 3) and the menu.
- Behaviour:
  - Root: drag strip unchanged; body is `sidebar_split(sidebar_open, sidebar_width, sidebar(state, act), work_area)`. While collapsed the work area draws, top-left, `icon_button` PanelLeftOpen accessible `Show sidebar`, `test_id("faux-unhide-sidebar")` → open.
  - `Key::ToggleSidebar` flips `sidebar_open` and runs on **every** screen (`bind_library_keys` skips the `Screen::Library` gate for it only).
  - Actions: `Select` as today; `OpenJumpTo` → `palette_open.set(true)`; `Collapse` → closed; `CreateDeck` → submit, on `Outcome::Deck(id)` select `deck:<id>`, ensure its parent row is expanded, screen Library; `RenameDeck` → submit; `ArchiveDeck(id)` → submit `archived: true`, and if `deck:<id>` (or a deck under it) was selected, select `key_of_selection(selection_after_deck_delete(..))`; `DeleteDeck(id)` → `delete_deck` (blocked → `state.refuse(format!("Has {reason}"))`); `CreateView(name)` → `Command::CreateView { spec: spec_for_new_view(snapshot, selected key, query), name }`, on `Outcome::View(id)` select `view:<id>`; `RenameView`/`DeleteView` → submit, deleting the selected view selects `all`. Every `Err` → `state.refuse(describe(&error))`.
  - `navigation.rs` Escape: `"inbox"` → `"home"` (Library narrows to Home; Settings/Diagnostics/Trash return to Home).

- [ ] **Step 1: Failing tests in `tests/shell.rs`** (rename/replace the Inbox ones):
  - `the_library_opens_on_home_and_escape_returns_to_it` (was `…on_the_inbox…`); `the_home_row_shows_the_library_from_another_screen`.
  - `hiding_the_sidebar_offers_show_sidebar`: press `Hide sidebar` → `Jump to…` gone, `role:button[Show sidebar]` present; press it → back.
  - `command_backslash_toggles_the_sidebar_on_any_screen` (Review Focus 3): on Settings press `cmd+\\` twice → hidden then shown.
  - `renaming_a_deck_from_its_menu_renames_it`, `a_sub_deck_from_the_menu_nests_under_its_parent` (child `role:treeitem` appears and is selected).
  - `archiving_the_selected_deck_moves_to_its_parent_or_all_cards` and `deleting_an_empty_deck_from_its_menu_selects_its_parent` (Review Focus 2); `a_blocked_delete_from_the_menu_says_why` (`Has 1 card`).
  - `new_view_saves_the_current_scope`: select a deck, `New view`, type `Mine` + Enter → `role:treeitem[Mine]` selected; `deleting_the_selected_view_selects_all_cards`.
  - `a11y.rs`: `role:treeitem[Inbox]` → `role:treeitem[Home]`.
- [ ] **Step 2:** `cargo test -p typr --test shell --test a11y --test startup` → FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** `cargo test --workspace && bash scripts/check-tokens.sh` → PASS.
- [ ] **Step 5:** `git commit -m "feat(shell): resizable collapsible sidebar with deck and view actions"`

---

### Task 6: Jump-to modal

**Files:**
- Create: `crates/typr/src/ui/components/jump_to.rs` (+ export in `ui/components/mod.rs`)
- Modify: `crates/typr/src/pages/keymap.rs`, `crates/typr/src/shell/mod.rs`
- Test: `crates/typr/tests/keymap.rs`, `crates/typr/tests/shell.rs`, `crates/typr/tests/appearance.rs`

**Interfaces:**
- Produces: `ui::jump_to::{JumpTo, jump_to}` component, props `items: Prop<Vec<CommandItem>>`, `placeholder: Prop<Option<SharedString>>`, events `Action(CommandAction)`, `Cancel` (reuse `ui::command::{CommandAction, CommandEvent}`). Over `nsh_base::command` with `auto_focus`, accessibility label `Jump to`: `search_prefix` Search icon; borderless search bar `h(jump_to_input_height())` with a 1pt `border` bottom rule; `list_style` `max_h(jump_to_list_max_height())`; group headers `text_xs muted_foreground`; a row draws its label, and for group `Cards` its first keyword below as one truncated muted line, and its shortcut as a `keycap`; `footer` strip on `tokens::sidebar_bg` with keycaps `↑↓` Navigate, `↵` Open, `Esc` Close; empty text `No matches`.
- Produces: `pages::keymap::jump_items(snapshot: &Snapshot, surface: Surface) -> Vec<CommandItem>`, groups in order `Decks`, `Cards`, `Commands`:
  - Decks: live (non-archived) decks, id `deck:<id>`, label = name, keyword = `Parent / Child` breadcrumb.
  - Cards: `ViewSpec::default().cards(snapshot)`, id `card:<id>`, label = first non-empty line of `preview` trimmed, else `Untitled card`; keyword = the rest of the preview joined into one line.
  - Commands: `items(surface)` minus disabled ones and minus `show-palette`, ids prefixed `cmd:`.
  - shortcut: cards are not capped (the base list only builds rows in view). Add `// shortcut: every live card is an item; cap or index when libraries reach ~10k cards`.
- Produces: `pub enum Jump { Command(Command), Deck(Id), Card(Id) }` and `pub fn jump_of(id: &str) -> Option<Jump>`.
- Produces: `pub fn jump_to_page(items: Vec<CommandItem>, on_run: impl Fn(&SharedString) + Clone + 'static, on_cancel: impl Fn() + Clone + 'static) -> impl IntoElement` in `pages/keymap.rs` (placeholder `Jump to a deck, card, or command…`). `panel(.., Mode::Panel, ..)` is unchanged and still drives `?`; `Mode::Palette` stays for its existing tests.
- Shell: the ⌘K dialog becomes `dialog::dialog_flush(palette_open, tokens::jump_to_max_width(), ..)` over `jump_to_page(jump_items(&snapshot_signal.get_untracked(), Surface::Library), ..)`; on run `jump_of`: Command → `run`, Deck → select `deck:<id>` + Library screen, Card → `editor_ctl.open(id)`; then close.

- [ ] **Step 1: Failing tests.**
  - `keymap.rs::jump_items_list_decks_cards_and_commands`: fixture with decks Biology, Spanish (child `Verbs`), an archived deck `Old`, cards `"Mitosis\nCell division"`, a trashed card `"Gone"`, an empty-preview card → ids include `deck:<Verbs>` with keyword `Spanish / Verbs`, label `Mitosis` with keyword `Cell division`, label `Untitled card`, `cmd:new-card`; exclude `Old`, `Gone`, `cmd:show-palette` and every non-runnable command.
  - `keymap.rs::jump_of_reads_each_kind`: `cmd:new-card`, `deck:3`, `card:9` parse; `deck:x` and `zzz` are `None`.
  - `keymap.rs::jump_to_filters_across_groups` (headless probe): empty query shows `Decks`, `Cards`, `Commands` headers and the hints `Navigate`, `Open`, `Close`; typing `spa` shows `Spanish` and not `Biology`; typing `division` shows `Mitosis`.
  - `shell.rs::command_k_jumps_to_a_deck`: press `cmd+k`, placeholder visible, type the deck name, Enter → modal gone and the deck's `role:treeitem` selected; `shell.rs::jump_to_opens_a_card_in_the_editor`; `shell.rs::escape_closes_jump_to`.
  - `appearance.rs`: add a Jump-to probe to the Light/Dark screen list.
- [ ] **Step 2:** `cargo test -p typr --test keymap --test shell --test appearance` → FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** `cargo test --workspace && bash scripts/check-tokens.sh` → PASS.
- [ ] **Step 5:** `git commit -m "feat(shell): replace the command palette with the jump-to modal"`

---

### Task 7: Motion inventory, spec notes, full verification

**Files:**
- Modify: `DESIGN.md` (motion inventory rows), `docs/specs/sidebar/spec.md` (one note)

- [ ] **Step 1:** `DESIGN.md` rows: sidebar collapse/expand — no motion (panel `visible` snaps; `nsh_base::resizable` does not animate); sidebar hover controls and row fills — `INSTANT` colour; splitter indicator — `INSTANT` colour to `primary` 20%, 9pt band (base's); Jump-to — dialog `Fade`, none under reduced motion.
- [ ] **Step 2:** `docs/specs/sidebar/spec.md`: note that keyboard resizing is not available (`nsh_base` 0.8.0 handles take pointer and screen-reader increment/decrement only; keys reach inputs and surface bindings only) and that width/collapse are not persisted yet.
- [ ] **Step 3: Verify:** `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `bash scripts/check-tokens.sh`, `mise exec -- nsh check`, `mise exec -- nsh test` — all exit 0. Launch with the `run-typr` skill; screenshot the library in Light and Dark with the sidebar open, collapsed, and Jump-to open.
- [ ] **Step 4:** `git commit -m "docs: record phase 2 shell and sidebar motion and limits"`

## Decisions this plan makes (our call)

- Collapse button sits at the right of the sidebar's search row, below the title-bar strip, so the drag strip stays whole.
- Rename / sub-deck / view-name fields appear below their section rather than inside the tree row.
- The row menu shows on the selected row only (no hover state).
- Per-scope `ViewMode` for virtual scopes is deferred to Phase 3, which brings the view switcher.
- The library view's `Delete deck` button stays until Phase 3 rewrites the workspace header; both paths share `delete_deck`.
