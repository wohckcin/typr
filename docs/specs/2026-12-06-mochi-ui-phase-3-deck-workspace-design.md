# Mochi UI — Phase 3: Deck Workspace & View Modes

Date: 2026-12-06 · Status: accepted

## Intent and Context

Replace `typr`'s minimal `library` + `grid` page with Mochi's full Deck Workspace (`memo_views_pages_deck_*`): breadcrumbs, inline-editable deck title, action toolbar, stacked child-deck tiles, dashed `+ New card` tile, multi-select floating action bar, and all five Mochi card view modes (`Grid`, `List`, `Column`, `Notebook`, `Table`), backed by `typr-core`'s existing `ViewSpec`, `Sort`, `SortDir`, `SavedView`, and `Deck.view`.

## Goals, Non-Goals, and Anti-Goals

### Goals
- Add `ViewMode::Table` (`"table"`) and `Sort::Position` (`"position"`, natural ascending by `card.position`) to `crates/typr-core/src/model/view.rs` (`ViewMode::ALL` becomes 5 items; `Sort::ALL` becomes 6 items; `ViewMode::parse` remains backward-compatible and falls back to `Grid` on unknown strings). Add optional `pinned_first: bool` (default `true` for Grid/List/Column/Table, `false` for Notebook manual position) or preserve pinned-first ordering in `ViewSpec::cards` (*our call* so `tiles_for`'s pinned-first behavior isn't lost).
- Build Mochi's Deck Workspace header (`pages/library.rs`):
  - **Breadcrumbs**: `Home › Parent Deck › Current Deck` (or `Due today` / `All cards` / `Tag: foo` / `View: bar` / `Archived` when viewing virtual scopes). Note: `docs/specs/deck-views/spec.md` is updated alongside this phase to document all five views (`Grid`, `List`, `Column`, `Notebook`, `Table`).
  - **Editable Deck Title**: Large `h1` title (`2em` / `28pt` bold) that hovers with a subtle edit wash and switches to an inline `Input` on click (`Command::RenameDeck`).
- **Action Toolbar**:
  - `Variant::Inverted` `"Review due N"` (and `"Review new N"` / `"Cram"` when 0 due; `Command::CramSession` `x` starts `Session::cram` over the active `ViewSpec` cards).
  - `Variant::Default` `"+ New card"` button.
  - View mode `ToggleGroup` / `Select` switching `Grid` | `List` | `Column` | `Notebook` | `Table`, persisted via `Command::SetDeckView` on decks (and session-scoped for virtual scopes).
  - Inline search filter input (`/` shortcut) + **Filter & Sort `Popover`** (`Sort` options including `Manual / Deck order` + `SortDir` toggle, `Active` / `Archived` mode toggle, pinned-only switch, tag filter chips, and `"Save as view…"` -> `Command::CreateView`).
  - **Archived View**: When `CardMode::Archived` is active (or via sidebar `Archived`), lists both archived cards (`Command::ArchiveCard { archived: false }`) and archived decks (`Command::ArchiveDeck { archived: false }`) with `"Restore"` actions per `docs/specs/card-library/spec.md`.
  - **Card Tile / Row Reverse Toggle**: Card tiles and Column inspector keep a quick reverse toggle (`Command::SetCardReverse`) and direction indicator per `docs/specs/card-library/spec.md`.
    - Deck options `Menu` (`MoreHorizontal`): New sub-deck, Set deck template, Reverse cards toggle (`Command::SetDeckReverse`), Export CSV/Markdown, Archive deck, Delete deck (disabled with blocker tooltip/label if deck has cards/sub-decks).
- **Child Decks Strip**: When a deck has live child decks, render Mochi's stacked-card tiles (`child-deck-tile` + `child-deck-stack-effect` layered bottom edge) above the card area, showing child deck name and due count; clicking navigates into that child deck.
- **Implement all 5 View Modes**:
  1. **Grid** (`pages/grid.rs`): Multi-column virtualized Mochi `card_box` tiles (`Surface`, `8pt` radius, `2px` bottom lip, `elevation::card()`, subtle bottom text truncation/fade, `N hidden sides` muted badge, pill tags, due/interval footer, hover quick-actions for Edit/Pin/Trash) + trailing `DashedCard` `"+ New card"` tile.
  2. **List**: Compact full-width virtualized rows (`1pt` bottom border or spaced cards, single-line card title/first side, tags, due badge, hover actions).
- **Column**: Master-detail split using Phase 2's `ui::resizable`:
  - Left pane (`280pt` default): compact scrollable card list with selected highlight wash and due indicator.
  - Right pane: centered (`max_w 708pt`) read-only full multi-side card view + in-card text search (`deck-views/spec.md` *"find text inside the selected card"*) + `"Edit"` button opening Phase 5's editor + sticky bottom `card-info` bar (tags, due date, schedule, backlinks). *(Our call: read-only preview + explicit Edit button keeps `EditorController`'s single-draft SQLite lifecycle conflict-free.)*
- **Notebook**: Centered reading-width (`max_w 708pt`) stacked `note-card` surfaces showing full markdown content of every card in `Sort::Position` (`card.position`) order, with subtle hover `+ Add card` dividers between cards (`Command::CreateCard` followed by `Command::MoveCardTo` at target index; same composition powers `Command::AddCardBelow` / `AddCardAbove`) and `MoveCardUp` / `MoveCardDown` (`Alt+Up` / `Alt+Down`). Clicking a card or `"Edit"` opens the Card Editor.
  5. **Table**: Wrapped around `nsh_base::data_table` (`ui/components/data_table.rs`) showing sortable/resizable columns: `Card`, `Sides`, `Tags`, `Status / Due`, `Reviews`, `Updated`.
- **Multi-Select Floating Action Bar**: Selecting multiple tiles/rows (via Shift-click / checkbox on hover) reveals Mochi's bottom centered `Inverted` pill bar (`N selected`, `Move to…`, `Tag…`, `Pin`, `Archive`, `Trash`, `Clear`).

### Non-Goals
- Full floating Card Editor modal (Phase 5) or full Review canvas (Phase 4) — opening a card in Phase 3 calls existing `EditorController::open(id)` and starting review calls `StudyController::start(...)`.

### Anti-Goals
- Duplicating filter/sort logic in UI when `ViewSpec::cards(&snapshot)` in `typr-core` already implements folded search, tag prefix matching, pinned filter, archived/active modes, and all 5 `Sort` orders.
- Creating non-virtualized `Each` loops for unbounded card grids/lists (must use `virtual_list` or `nsh_base::data_table` for `Grid`, `List`, and `Table`).

## Constraints

- Pure Rust NSH; `ui::data_table` wraps `nsh_base::data_table` with Mochi table cell/header tokens.
- `typr-core` change (`ViewMode::Table`) must update `crates/typr-core/src/model/view.rs` unit tests (`the_switcher_lists_five_views_each_once`) and keep schema/persistence migration-free (SQLite stores text `"table"` in `deck.view`).
- All existing `grid.rs`, `shell.rs`, and `appearance.rs` checks pass (`pages::NAMES` updated if new view modules are added).

## Approaches Considered

1. **Approach A — Unified `DeckWorkspace` over `ViewSpec` + 5 View Modes adding `ViewMode::Table` *(chosen)***
   - One workspace shell owns `ViewSpec` state, header, child decks, and multi-select bar; delegates card rendering to 5 view sub-modules (`grid`, `list`, `column`, `notebook`, `table`).
   - *Trade-off*: One tiny additive enum variant in `typr-core` (`ViewMode::Table`), delivering 100% parity with Mochi's 5 deck views.
2. **Approach B — 4 View Modes Only (`Grid`, `List`, `Column`, `Notebook`)**
   - Avoids touching `typr-core`, leaving out Mochi's Table view.
   - *Trade-off*: Leaves an obvious visual/functional gap against Mochi's view switcher.
3. **Approach C — Separate `Screen` Variants Per View Mode *(rejected)***
   - Duplicates header, breadcrumbs, toolbar, and filter state across 5 screens.

## Design Details

### 1. Workspace Layout (`pages/library.rs`)
- **Canvas**: `tokens::canvas()` (or `tokens::background()` inside work area — Mochi uses `#ffffff`/`#2e2f31` main deck canvas beside `#f7f7f7`/`#242426` sidebar, giving cards subtle border/shadow separation).
- **Content Column**: `p_6` horizontal padding, `gap_4`, centered or full-width depending on mode (`Grid` / `List` / `Table` fill available width; `Notebook` constrains content column to `max_w 708pt` centered).
- **Child Decks**: `flex_row().flex_wrap().gap_3()`, each tile `min_w 180pt` showing `Folder` / `Book` icon, deck name, card/due count, and a subtle `2pt` offset stacked-card bottom edge (`border_b` / layered card rim) matching `memo_views_pages_deck_child-decks_*`.
- **Empty State**: If a deck has no cards matching the active filter, render `ui::status::Empty` ("No cards match this filter" + `Reset filter`, or "This deck is empty" + `DashedCard` / `"New card"`).

### 2. View Switcher & View Modes
- **Grid**: Uses `virtual_list` with responsive `tokens::grid_columns(width)` (`TILE_MIN_WIDTH = 240pt`, `GRID_GAP = 12pt`). Appends one trailing virtual slot for `DashedCard` (`"+ New card"`) when in a writable deck without an active search blocking creation.
- **List**: `virtual_list` single-column rows (`min_h 44pt`), `border_b_1` `tokens::border()`, title/preview on left, tags + due badge + hover quick-actions (`Edit`, `Trash`) on right.
- **Column**: `ui::resizable::h_resizable` with left list (`min 220pt`, `default 280pt`, `max 420pt`) and right card detail panel showing full markdown sides, tags, template fields, and quick-edit button.
- **Notebook**: Vertical `scroll` of full `Surface` cards (`max_w 708pt`, `mx_auto`, `gap_4`), each displaying rendered sides separated by `Separator`, plus hover controls to move up/down (`Command::MoveCardTo`) or insert a card below.
- **Table**: `ui/components/data_table.rs` over `nsh_base::data_table`, column widths persisted in local signal, clicking a row selects/opens the card, clicking column header cycles `Sort` / `SortDir`.

### 3. Keyboard Commands (`keymap.rs`)
- Light up `Command::AddCardBelow` (`o`), `Command::AddCardAbove` (`a`), `Command::MoveCardUp` (`Alt+Up`), `Command::MoveCardDown` (`Alt+Down`), and `Command::CramSession` (`x`) in `Surface::Library` (`runnable: true`).

## Verification & Motion Inventory

- **Motion Inventory (`DESIGN.md`)**:
  - Card tile hover wash: `INSTANT` (`120ms`); tile press scale: `PRESS_SCALE` (`0.97`), `FAST` (`180ms`) (skipped under reduced motion).
  - Multi-select floating bar enter/exit: `FAST` fade + `SLIDE` (`8pt`) upward (instant under reduced motion).
  - View mode switch: immediate swap in place (`no motion`: replacing hundreds of virtualized rows does not animate).
- **Tests**:
  - `typr-core`: `ViewMode::Table` round-trip test.
  - Headless integration tests for all 5 view modes, inline deck rename, filter/sort popover, Save as view, child deck navigation, and multi-select batch trash/move.
  - Light/dark `tests/appearance.rs` checks for all new view modules.

## What's Left to the Builder

- Verify exact `nsh_base::data_table` column/row adapter traits in `nsh-base 0.8.0`.
- Decide clean inline markdown truncation height for Grid tiles (`~140pt` max preview height before fade/clip indicator).
- Wire `Command::CreateView` name prompt inside the Filter & Sort popover cleanly.
