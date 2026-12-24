# Visual Design Polish — Design Spec

**Date:** 2026-12-24
**Scope:** Small visual polish pass across 5 screens based on the macOS host screenshot audit (`Light`/`Dark` × `Classic`/`Glass`, `1440×900` and `720×520`).

## Intent & Why

Bring the five remaining visual rough edges spotted in live macOS captures up to the same precision and restraint as Settings, Study, Table, and Notebook — tightening hierarchy, row alignment, surface consistency, and action affordances without altering behavior, keyboard bindings, or test contracts.

## Goals, Non-Goals, Anti-Goals

- **Goals:** Uniform grid card rows with scaled tile headings and an untitled placeholder; single-row editor source toolbar, rounded editor frame, subtle split seam, and empty preview hint; cohesive Dashboard deck badges and empty-deck progress alignment; clear Jump-to group separation; clean card titles and capsule `Restore` buttons in Trash.
- **Non-goals:** Changing the Merino palette, Liquid Glass architecture, Settings modal, Study flow, or data/store schema.
- **Anti-goals:** Breaking `scripts/check-tokens.sh`, `tests/tokens.rs`, WCAG 2.1 AA contrast (`>= 4.5:1`), or existing accessibility/button labels (`+ Add side`, `Hide text`, `Make it a diagram…`, `Attach image…`).

## Constraints

- Zero color/size/radius literals or `nsh_base::` imports in screen modules (`shell/`, `components/`, `pages/`).
- Preserve all 3 direct children of `source-pane` (`fields`, `editor`, `toolbar`) and exact accessible button labels.
- Keep all motion respecting `reduce_motion()` (no new motion added; existing `DESIGN.md` motion inventory unchanged).

## Approaches Considered

- **A. Full polish pass (Selected):** Address all 5 audit findings (Grid, Editor, Dashboard, Jump-to, Trash) in one cohesive pass.
- **B. High-impact only:** Fix only Grid and Editor, leaving Dashboard, Jump-to, and Trash uneven. Dropped because the remaining 3 fixes are small, self-contained, and eliminate visible inconsistencies across daily-use views.

## Design Decisions

1. **Grid cards (`pages/grid.rs`, `ui/components/text_view/mod.rs`, `ui/foundation/tokens.rs`):**
   - Give every grid tile and the trailing `+ New card` dashed tile a fixed uniform height (`tokens::tile_height()`, `204pt`) with `tokens::tile_preview_max_height()` tuned (`104pt`) so cards in every row share identical top/bottom edges and pin footers to one baseline.
   - Add a `compact` mode on `ui::text_view` that clamps markdown heading levels `H1–H2` down to `H3` (`level = 3`) in grid tiles so card titles stay subordinate to the `28pt` page title.
   - Show a muted `"Untitled card"` placeholder when a card's preview text is empty.

2. **Card Editor modal (`pages/editor/mod.rs`, `ui/components/editor.rs`, `ui/components/resizable.rs`, `ui/foundation/tokens.rs`):**
   - Widen `editor_modal_max_width()` to `880pt` and tighten the source toolbar gap to `gap_1` so all 4 buttons (`+ Add side`, `Hide text`, `Make it a diagram…`, `Attach image…`) stay on one row in Split mode at `1440×900` without renaming labels.
   - Give `ui::editor` rounded corners (`tokens::radius_field()`), `overflow_hidden()`, and a softer `tokens::card_border` (with `tokens::input_border_active` on `focus_within`).
   - Draw a subtle `1pt` `tokens::border` hairline at rest on `editor_split` (leaving `sidebar_split` transparent) and show a quiet `"Start typing to preview…"` hint in the Preview pane when the draft is empty.

3. **Dashboard deck cards (`pages/dashboard.rs`, `ui/components/status.rs`, `theme.json`, `ui/foundation/tokens.rs`):**
   - Add `BadgeTone::Accent` (backed by a semantic `accent-badge-surface` token in `theme.json` + `tokens::link()` foreground, verified `>= 4.5:1` WCAG AA in Light and Dark) and render `N due` with it beside the neutral `N new` badge.
   - Render a `0%` progress track above `"Empty"` / `"N notes"` on non-studyable deck cards so every deck card in a row shares the same horizontal progress-bar spine.

4. **Jump-to (`⌘K`) (`ui/components/jump_to.rs`):**
   - Give `render_group` headings extra top breathing room (`pt_3().pb_1()`) and medium weight so `Decks`, `Commands`, and `Cards` separate cleanly.

5. **Trash (`pages/trash.rs`):**
   - Populate `TrashRow::preview` from `card.name` when non-empty (falling back to `card.preview`) so raw `# ` markdown prefixes no longer appear.
   - Change `Restore` from `Variant::Ghost` to `Variant::Default` (`Size::Sm`) so it reads as a clear secondary capsule action.

## Verification

- `bash scripts/check-tokens.sh` (exit `0`)
- `cargo clippy --all-targets -- -D warnings` (exit `0`)
- `cargo test` (all unit, token, WCAG contrast, appearance, and a11y suites pass)
- Re-capture and visually inspect macOS screenshots across Light/Dark × Classic/Glass and `1440×900` / `720×520` for all 5 updated screens.
