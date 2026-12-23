# Mochi UI — Phase 5: Card Editor (Modal & Inline)

Date: 2026-12-06 · Status: accepted

## Intent and Context

Fix `DESIGN.md`'s recorded editor layout defects (unlabelled preview strip beside a wide source column, stretched full-width Save/Attach buttons) and match Mochi's floating card-editor modal (`memo_views_pages_layout_modal-editor-class` + `memo_views_pages_layout_full-screen-editor-class`): a focused centered modal (`max_w 780pt`) with an Expand-to-fullscreen toggle, deck picker, Edit/Split/Preview mode toggle, compact formatting & attachment toolbar, template field table, diagram occlusion editor, and a collapsible Card Info & Review History inspector drawer.

## Goals, Non-Goals, and Anti-Goals

### Goals
- **Reusable `CardEditorBody`** (`pages/editor/mod.rs`) shared between:
  1. **Floating Modal Editor** (`max_w 780pt`, `max_h 85vh`, `modal` surface over `modal-backdrop`) — default when opening/creating a card from Grid, List, Table, or Jump-to.
  2. **Full-Screen Mode** (`max_w 708pt` centered reading column inside the work area) — toggled by the top-right Expand `IconButton` (`Maximize2` / `Minimize2`).
  3. **Inline Mode** — embedded in Phase 3's Column right pane and Notebook cards.
- **Mochi Editor Header Bar**:
  - Left: Deck picker (`ui::select::select` -> `Command::MoveCard`), prompt-count pill (`note` / `1 prompt` / `N prompts`), `Saved` / `Unsaved` status badge.
  - Right: Mode `ToggleGroup` (`Edit` | `Split` | `Preview`, **defaulting to `Split`** per `docs/specs/card-editor/spec.md` *"shows source and preview together"* — *our call*), Info inspector toggle (`Info` `IconButton`), Expand-to-fullscreen (`Maximize2` `IconButton`), Overflow `Menu` (`MoreHorizontal`: `Pin card`, `Reverse sides` toggle, `Archive card`, `Delete card`), `Save` (`Variant::Primary`, disabled when clean or empty), and `Close` (`×` `IconButton`, triggering the dirty leave guard).
- **Source, Preview & Template Body**:
  - *Edit mode*: Full-width clean markdown `ui::editor` with `32pt` horizontal padding and generous line-height (`1.8` reading rhythm).
  - *Split mode*: Side-by-side `ui::resizable` source + labelled `"Preview"` pane showing `---` sides as separated card surfaces, `{{...}}` masked clozes, resolved images, and live `settings.preview_font_size`.
  - *Preview mode*: Pure rendered card preview.
  - *Templated cards*: Clean `field_table` above/beside rendered template output (`template_preview`).
  - *Diagram cards*: Full `diagram_pane` with mask rectangle add/resize/group controls + `"Clear diagram…"` confirmation.
- **Compact Bottom Formatting & Media Bar**:
  - Compact `Size::Sm` buttons (never stretched across the column!): `+ Add side (---)`, `Hide text ({{}})`, `Attach image…`, `Make it a diagram…` (when card is empty). Shows `attach_error` / `save_error` cleanly beside the bar.
- **Collapsible Card Info & History Inspector Drawer** (`right_panel`, ~`280pt` when open):
  - **Tags**: Tag chip list with inline add/remove (`Command::SetTags`).
  - **Card Options**: `Pin to top` `Switch` (`Command::SetPinned`), `Reverse review` 3-way `Select` (`Inherit deck` / `On` / `Off` -> `Command::SetCardReverse`).
  - **Links**: Clickable `References` and `Backlinks` (`card.references`, `card.backlinks`) jumping straight to linked cards.
  - **Review History** (`pages/history.rs`): Embedded compact timeline fetched via `Command::History { card }` with `Reset history…` action (`Command::ResetHistory`).
- **Leave Guard**: Unchanged semantics — closing via `×`, `Esc`, or backdrop click while `dirty()` opens `dialogs::leave_decision` (`Save`, `Discard`, `Stay`).

### Non-Goals
- Replacing `nsh_base::editor` with a custom rich WYSIWYG Slate/ProseMirror clone — `typr` keeps markdown-first editing in `ui::editor` while matching Mochi's card-editor layout, chrome, and preview.

### Anti-Goals
- Stretching toolbar buttons (`Save`, `Attach image…`) to full column width.
- Duplicating diagram mask math or template rendering already implemented in `pages/editor/diagram.rs` and `pages/editor/fields.rs`.

## Constraints

- Pure Rust NSH; preserves `EditorProps` / `EditorEvent` clean boundary with `shell/editor.rs`.
- All `Surface::Editor` keybindings (`Esc`, `Save`, `ToggleHistory`, `AddRectangle`, arrow rectangle sizing) remain intact.

## Approaches Considered

1. **Approach A — Modal-First Editor + Expand Toggle + Shared `CardEditorBody` *(chosen)***
   - Mirrors Mochi's floating editor modal by default, expands smoothly to full-screen reading width, and reuses `CardEditorBody` inside Column/Notebook views.
   - *Trade-off*: Slightly richer shell state (`EditorPresentation::{Modal, FullScreen}`), zero duplicated editor logic.
2. **Approach B — Full-Screen Page Only**
   - Keeps `Screen::Editor` only as a full work-area replacement.
   - *Trade-off*: Loses Mochi's signature floating card-editor modal over the deck grid.
3. **Approach C — Modal-Only Without Expand *(rejected)***
   - Feels cramped when editing long multi-side markdown notes.

## Design Details

### 1. Modal & Full-Screen Presentation (`shell/editor.rs`, `pages/editor/mod.rs`)
- Track `editor_mode: Signal<Option<(Id, EditorPresentation)>>` (or `Screen::Editor(id)` for full-screen + overlay `Dialog` for modal) so `shell` renders either the modal over the active deck workspace or the full-screen editor inside the work area without losing unsaved `draft` / `fields` state when toggling Expand.
- When `EditorPresentation::Modal`, `Dialog` wraps `CardEditorBody` with `max_w(tokens::editor_modal_width())` (`780pt`) and `max_h` constrained to viewport minus vertical margin.

### 2. Inspector Drawer & Embedded History (`pages/history.rs`)
- Style `pages/history.rs` rows after `memo_views_molecules_review-history_*`: compact date/time, prompt key pill, grade badge (`Remembered` in `success_surface` / `Forgot` in `destructive_surface`), interval, and `Reset` action.
- Toggled via the header `Info` button or `Command::ToggleHistory` (`⌘I`; a bare `h` was removed so that no letter is taken from the text). Save is `⌘S` (`Ctrl+S` elsewhere).

## Verification & Motion Inventory

- **Motion Inventory (`DESIGN.md`)**:
  - Modal editor open/close: `Dialog` `ENTER_SCALE` (`0.97`), `FAST` (`180ms`) (instant under reduced motion).
  - Inspector drawer toggle & mode switch (`Edit`/`Split`/`Preview`): `no motion` — swaps cleanly in place so editing starts immediately.
  - Toolbar & icon button press: `PRESS_SCALE` / `PRESS_SCALE_ICON`, `FAST`.
- **Tests**:
  - `tests/editor.rs`: verify Save, Draft persistence, Attach image, Template fields, Diagram masks, Tag edit, Pin/Reverse, Leave guard (`Save`/`Discard`/`Stay`), and Modal <-> FullScreen toggle preserving draft.
  - `tests/appearance.rs`: verify `editor` and `history` in Light and Dark.

## What's Left to the Builder

- Decide clean tag-chip add/remove UX in the inspector drawer (inline tag input with Enter to add + `×` chip button to remove).
- Ensure `CardEditorBody` retains its reactive `draft` signal across Modal <-> Full-Screen presentation switches (hoist `draft` state into `EditorController` or keep one `CardEditorBody` owner).
