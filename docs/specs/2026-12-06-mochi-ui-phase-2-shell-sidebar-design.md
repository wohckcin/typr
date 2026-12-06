# Mochi UI — Phase 2: Shell, Collapsible Sidebar & Jump-to Palette

Date: 2026-12-06 · Status: accepted

## Intent and Context

Transform `typr`'s current static `220pt` sidebar and bare command palette into Mochi's full desktop shell: a resizable, collapsible left navigation rail on `tokens::sidebar` (`rgb(247,247,247)` / `rgb(36,36,38)`), grouped navigation (`Home`, `Due today`, `Inbox` / `All cards`, collapsible `Decks`, `Tags`, `Views`), a sticky local-library account placeholder & utility footer, and Mochi's centered `Jump-to` modal (`⌘K`) searching decks, cards, and commands.

Built directly on Phase 1's foundations ([2026-12-06-mochi-ui-phase-1-foundations-design.md](file:///Users/nick/Developer/personal/typr/docs/specs/2026-12-06-mochi-ui-phase-1-foundations-design.md)) using Lucide icons via `ui::icons` and local placeholders for cloud/account chrome.

## Goals, Non-Goals, and Anti-Goals

### Goals
- Add `crates/typr/src/ui/components/resizable.rs` wrapping `nsh_base::resizable` (`h_resizable`, `resizable_panel`) so the sidebar resizes smoothly by pointer/keyboard and collapses cleanly.
- Support sidebar collapse/expand (toolbar/header toggle + keyboard shortcut + faux unhide button in the top-left of the work area when collapsed).
- Restructure `crates/typr/src/components/sidebar.rs` (and update `docs/specs/sidebar/spec.md` to match Mochi's sidebar) with these sections:
  1. Quick-search trigger pill (`Search…` + `⌘K` `Keycap`) opening the Jump-to modal.
  2. Top navigation rows: `Home` (Dashboard; lands on `All cards` in Phases 2–5 until Phase 6 wires `Screen::Dashboard`), `Due today` (due cards with right-aligned count pill), `All cards` (every live card in the library, including notes and future-scheduled cards).
  3. Collapsible **Decks** tree (`ui::tree` using Phase 1's `badge` slot for subtree due counts), inline `New Deck` field, and per-deck overflow `Menu` (Rename, New sub-deck, Archive, Delete).
  4. Collapsible **Tags** tree (`snapshot.tag_tree()`), clicking opens a library-wide `Tag: <path>` view.
  5. Collapsible **Views** section (`snapshot.views`, always displaying the `Views` heading with count `0` and `+ New view` action when empty, matching `docs/specs/visual-language/spec.md`).
  6. Sticky bottom utility strip separated by `sidebar-border`: local **Account / Sync placeholder** row (Lucide `User` + `"Local Library"` + `"Local only"` status badge), `Archived`, `Settings`, `Trash`, and closed-library danger indicator if the store failed to open.
- **Startup & Navigation Fallbacks**: Startup lands on `Home` (once Phase 6 ships; `All cards` in Phases 2–5). `Escape` from overlays, study, or editor returns to the active sidebar selection; deleting a deck selects its parent or falls back to `All cards`.
- Replace the current full-width `pages/keymap.rs` palette view with Mochi's centered `Jump-to` modal (`memo_views_modal_jump-to_*`): `max_w 600pt`, `50pt` top search input, `max_h 480pt` scrollable results mixing Decks, Cards (title + muted one-line preview), and Commands, plus a `sidebar`-tinted bottom hint strip (`↑↓` navigate, `↵` open, `Esc` close). Preserve `Mode::Panel` (`?`) shortcut viewer.

### Non-Goals
- Rewriting the deck workspace/card grid (`pages/grid.rs`, `pages/library.rs` — Phase 3), study screen (Phase 4), or dashboard (Phase 6).
- Real cloud authentication or sync in the account placeholder.

### Anti-Goals
- Rebuilding split-pane drag handling from raw `view()`s instead of wrapping `nsh_base::h_resizable`.
- Encoding due counts into tree label strings when `TreeItemData.badge` exists.
- Breaking `scripts/check-tokens.sh`, `tests/tokens.rs`, `tests/appearance.rs`, or `tests/startup.rs`.

## Constraints

- Pure Rust NSH (`nsh_base::h_resizable`, `nsh_base::command`, `nsh_base::menu`, `nsh_base::tree`).
- Window drag strip (`32pt` hidden title bar) remains uninterrupted across both the sidebar top edge (`side-bar-drag-region`) and work-area top edge so macOS traffic lights sit cleanly above the sidebar content.
- Existing `shell.rs`, `sidebar.rs`, and `keymap.rs` tests keep passing (updating selectors only where row layout/text intentionally changes, e.g., separated count badges).
- Any new `ui` or `pages` / `components` files are registered in `scripts/check-tokens.sh` and `tests/appearance.rs`.

## Approaches Considered

1. **Approach A — `ui::resizable` over `nsh_base::h_resizable` + Unified Sidebar & Jump-to State *(chosen)***
   - Wrap `nsh_base::h_resizable` in `src/ui/components/resizable.rs` with Mochi's `8pt` invisible-until-hover splitter bar (`memo_views_app_splitter`). Keep sidebar width, collapse state, and section-collapsed flags in shell/sidebar signals.
   - *Trade-off*: Clean desktop split behavior, keyboard-accessible resize handle, and reusable in Phase 3's Column view.
2. **Approach B — Fixed-width toggleable sidebar**
   - Skip `h_resizable` and only toggle `240pt` <-> `0pt`.
   - *Trade-off*: Misses Mochi's draggable sidebar edge (`memo_views_app_splitter`).
3. **Approach C — `nsh_base::SplitView` *(rejected)***
   - Built around mobile `NavStack` columns and sheet transitions rather than Mochi's desktop splitter and persistent modal overlays.

## Design Details

### 1. Resizable Shell & Collapsible Sidebar (`ui/components/resizable.rs`, `shell/mod.rs`)
- **Geometry**: Default sidebar width `240pt`, min `180pt`, max `360pt`, stored in `tokens.rs` (`sidebar_width()`, `sidebar_min_width()`, `sidebar_max_width()`).
- **Splitter handle**: `8pt` hit area overlapping the `1pt` `sidebar-border` divider (`memo_views_app_splitter`), subtle `primary` 20% wash on hover/active drag.
- **Collapse / Unhide**:
  - Top-right of the sidebar header holds a quiet `IconButton` (`PanelLeftClose`, `Size::Sm`) beside the traffic-light safe area (`pt` = `title_bar_height()`).
  - When collapsed, the sidebar panel hides (`visible(false)` / omitted) and a floating `IconButton` (`PanelLeftOpen`) sits at the top-left of the work area (`faux-unhide-sidebar`), respecting the `32pt` title-bar drag margin.
  - Bind a `Library` / global toggle command (`Command::ToggleSidebar`, `⌘\` or `⌘.`) in `keymap.rs` with conflict check passing.

### 2. Sidebar Layout (`components/sidebar.rs`)
- **Canvas**: `tokens::sidebar()`, padding `12pt` (`p_3`), `1pt` right border (`tokens::sidebar_border()`).
- **Search Trigger**: Full-width subtle button (`input` fill, `1pt` `border`, `6pt` radius) showing `Search` icon + `"Jump to…"` in `muted_foreground` and a trailing `Keycap` (`⌘K`). Pressing opens the Jump-to modal.
- **Navigation Section** (`Home`, `Due today`, `All cards`):
  - Uses `ui::rows::list_row` / `ui::tree::tree` with Mochi `sidebar_hover` and `sidebar_selected` fills, `16pt` Lucide icons (`Home`, `Clock`, `Layers`), and right-aligned pill counts.
- **Collapsible Sections (`Decks`, `Tags`, `Views`)**:
  - Section headers (`text_xs`, `font_medium`, `muted_foreground`) toggle section collapse on click with a small chevron (`ChevronDown` / `ChevronRight`) and an inline `+` `IconButton` on hover (`New Deck`, `New View`).
  - **Decks**: Uses `ui::tree` with nested hierarchy, folder chevron, `Book` / `Archive` icon, right-aligned due count via `TreeItemData.badge`, and a trailing `MoreHorizontal` `Menu` on hover/selection (`Rename`, `New sub-deck`, `Archive`, `Delete` -> `Command::{RenameDeck, CreateDeck, ArchiveDeck, DeleteDeck}`).
  - **Tags**: Renders `snapshot.tag_tree()` via `ui::tree` (`Tag` icon + segment label + `badge` card count). Clicking a tag opens a library-wide `Tag: <path>` scope (`ViewSpec { tags: vec![path], .. }`, *our call* so sidebar tag clicks behave consistently with Phase 3's `Tag: foo` breadcrumb).
  - **Views**: Lists `snapshot.views` (`Bookmark` / `Layers` icon + view name + `Rename` / `Delete` actions). Even when empty, renders the `Views` header (`0`) and `"New view"` action; pressing `"New view"` opens an inline name field (matching `New Deck`) that saves the active `ViewSpec` via `Command::CreateView` (*our call*). Virtual scopes (`Tag`, `View`, `Due today`, `All cards`) default to `Grid` and keep an in-memory per-session `ViewMode` signal since `SavedView` stores filter/sort only (*our call*).
  - **Archived entry point** *(added per `card-library/spec.md`)*: Utilities includes an `Archived` row beside `Trash` (or opens `CardMode::Archived` in the workspace) so archived cards and archived decks are always reachable and restorable.
- **Sticky Bottom Footer**:
  - Separated by `ui::separator()`, holds:
    - **Account / Sync Placeholder Row**: `User` avatar circle (`muted` fill) + `"Local Library"` + muted `"Local"` tag/status (clicking opens Settings -> Account placeholder or shows `"Local-only mode"` tooltip).
    - **Utility Rows**: `Settings` (`Settings` icon, `,`) and `Trash` (`Trash2` icon, showing trashed count if > 0).
    - **Closed-Library Notice**: Red status dot + `"Library closed: {why}"` when `!library_open`.

### 3. Jump-to Modal (`pages/keymap.rs` + `shell/mod.rs`)
- Centered `ui::dialog` (`max_w 600pt`, `modal` bg, `radius_card`, `elevation::popup()`):
  - **Top Input (`50pt` tall)**: Recessed/borderless search bar with `Search` icon, `"Jump to a deck, card, or command…"` placeholder, auto-focused on open.
  - **Divider**: `1pt` `tokens::border()`.
  - **Results List (`max_h 480pt` scrollable)**: Live-filtered across three sections using folded matching:
    - *Commands* (`Key::ALL` runnable on the active surface, showing trailing `Keycap` chord).
    - *Decks* (matching `snapshot.decks` with parent breadcrumb + due count).
    - *Cards* (top matching `snapshot.cards`, showing first-line title + muted single-line preview).
    - Keyboard navigation (`↑` / `↓` moves active row highlight, `↵` executes/opens and closes modal, `Esc` closes).
  - **Bottom Hint Strip**: `sidebar` canvas background, `rounded_b`, muted text + `Keycap` hints (`↑↓ Navigate`, `↵ Open`, `Esc Close`).
- Keep `Mode::Panel` (`?`) as a centered Mochi modal listing surface-grouped shortcuts with `Keycap` badges.

## Verification & Motion Inventory

- **Motion Inventory (`DESIGN.md`)**:
  - Sidebar collapse/expand & hover controls: `INSTANT` (`120ms`) opacity/color wash on hover controls; panel collapse/expand snaps cleanly without layout thrash (or `BASE` if `nsh_base::resizable` animates, otherwise documented `no motion`).
  - Splitter hover highlight: `INSTANT` color fade to `primary` 20%.
  - Jump-to modal: `Dialog` backdrop/card entrance via `motion::FAST` / `ENTER_SCALE` (instant under reduced motion).
- **Tests**:
  - Unit + headless tests for sidebar collapse/unhide, section folding, tag/view selection, deck rename/archive/sub-deck actions, and Jump-to filtering across decks, cards, and commands.
  - `tests/appearance.rs` updated for any renamed/new components (`resizable`, `jump_to`).
  - `cargo test --workspace`, `nsh check`, `nsh test`.

## What's Left to the Builder

- Verify exact `nsh_base::h_resizable` / `resizable_panel` / `ResizeHandle` builder API in `nsh-base 0.8.0`.
- Wire inline deck rename (`Command::RenameDeck`) and sub-deck creation (`Command::CreateDeck { parent: Some(id), .. }`) cleanly in `Sidebar` without disposing focus mid-edit.
- Choose clean initial section-collapse defaults (all open on first launch) and minimum sidebar width before collapsing.
