# Visual Design Polish Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Resolve the 5 visual rough edges surfaced by the macOS screenshot audit across Grid, Card Editor modal, Dashboard deck cards, Jump-to (`⌘K`), and Trash.

**Architecture:** Extend `theme.json`, `tokens.rs`, and `src/ui/components/` (`text_view`, `editor`, `resizable`, `status`, `jump_to`) first, then wire the polish updates into `pages/grid.rs`, `pages/editor/mod.rs`, `pages/dashboard.rs`, and `pages/trash.rs`.

**Tech Stack:** Rust NSH `0.9.0` (`nsh-core`, `nsh-base`, `nsh-icon-lucide`), `typr`, `typr-core`.

**Spec:** [2026-12-24-visual-design-polish-design.md](../specs/2026-12-24-visual-design-polish-design.md)

## Global Constraints

- `bash scripts/check-tokens.sh` MUST exit `0`: zero `px(...)`, `rgb(...)`, `rgba(...)`, `hsl(...)`, `hsla(...)`, or `nsh_base::` imports in screen modules (`shell/`, `components/`, `pages/`).
- Preserve all 3 direct children of `source-pane` (`fields`, `editor`, `toolbar`) and exact accessible labels (`+ Add side`, `Hide text`, `Make it a diagram…`, `Attach image…`).
- All text roles MUST pass WCAG 2.1 AA (`>= 4.5:1`) in Light and Dark (`tests/ui_theme.rs`).
- All motion MUST respect `reduce_motion()`.

## Review Focus

- Blank/untitled card in Grid must render `"Untitled card"` instead of an empty box while keeping accessible name fallback.
- Clamping `H1`/`H2` headings in `text_view().compact(true)` must not mutate non-compact card previews (Study, Notebook, Editor Preview).
- `BadgeTone::Accent` (`link` on `accent-badge-surface`) must meet `>= 4.5:1` WCAG AA contrast in both Light and Dark.
- `TrashRow` with empty `card.name` (e.g. diagram card) must fall back cleanly to `card.preview` or `"(no text)"`.
- Editor Split modal at `720×520` must still fit cleanly within the viewport without horizontal clipping when `editor_modal_max_width` is `880pt`.

---

### Task 1: Grid Uniform Tile Height, Compact Heading Scale & Untitled Placeholder

**Files:**
- Modify: `crates/typr/src/ui/foundation/tokens.rs`
- Modify: `crates/typr/src/ui/components/text_view/mod.rs`
- Modify: `crates/typr/src/ui/components/text_view/pictures.rs`
- Modify: `crates/typr/src/pages/grid.rs`
- Test: `crates/typr/tests/grid.rs`, `crates/typr/tests/ui_markdown.rs`

- [ ] Add `tile_height()` (`204pt`) and tune `tile_preview_max_height()` (`104pt`) in `tokens.rs`.
- [ ] Add `compact: Prop<bool>` on `TextViewProps` in `ui/components/text_view/mod.rs` and `clamp_headings(blocks, 3)` in `pictures.rs` when `compact` is `true`.
- [ ] Apply fixed `h(tokens::tile_height())` on both `tile_cell` and the `+ New card` dashed slot in `pages/grid.rs`, pass `.compact(true)` to tile `text_view()`, and show `"Untitled card"` when `preview().trim().is_empty()`.
- [ ] Run `cargo test --test grid --test ui_markdown`.

---

### Task 2: Card Editor Single-Row Toolbar, Rounded Source Editor, Split Hairline & Empty Preview Hint

**Files:**
- Modify: `crates/typr/src/ui/foundation/tokens.rs`
- Modify: `crates/typr/src/ui/components/editor.rs`
- Modify: `crates/typr/src/ui/components/resizable.rs`
- Modify: `crates/typr/src/pages/editor/mod.rs`
- Test: `crates/typr/tests/editor.rs`, `crates/typr/tests/shell.rs`

- [ ] Widen `editor_modal_max_width()` in `tokens.rs` from `780pt` to `880pt` and tighten `toolbar` gap in `pages/editor/mod.rs` from `gap_2` to `gap_1`.
- [ ] Update `ui/components/editor.rs` to use `.rounded(tokens::radius_field()).overflow_hidden().border_1().border_color(tokens::card_border).focus_within(|s| s.border_color(tokens::input_border_active()))`.
- [ ] Give `editor_split` in `ui/components/resizable.rs` a subtle `1pt` `tokens::border` hairline at rest (leaving `sidebar_split` transparent).
- [ ] Show muted `"Start typing to preview…"` inside the Preview pane in `pages/editor/mod.rs` when the draft text is empty.
- [ ] Run `cargo test --test editor`.

---

### Task 3: Dashboard Accent Due Badge & Empty-Deck Progress Alignment

**Files:**
- Modify: `crates/typr/theme.json`
- Modify: `crates/typr/src/ui/foundation/tokens.rs`
- Modify: `crates/typr/src/ui/components/status.rs`
- Modify: `crates/typr/src/pages/dashboard.rs`
- Test: `crates/typr/tests/ui_theme.rs`, `crates/typr/tests/dashboard.rs`

- [ ] Add `accent-badge-surface` token to `theme.json` (Light: `rgba(9, 105, 218, 0.10)`, Dark: `rgba(88, 166, 255, 0.14)`) and `tokens::accent_badge_surface()` in `tokens.rs`, plus WCAG 2.1 AA contrast assertion (`link` on `accent-badge-surface` >= 4.5:1) in `tests/ui_theme.rs`.
- [ ] Add `BadgeTone::Accent` in `ui/components/status.rs` (`accent_badge_surface` bg, `link` fg).
- [ ] Render `N due` with `badge().tone(BadgeTone::Accent)` in `pages/dashboard.rs` and include a `0%` progress track above `"Empty"` / `"N notes"` for non-studyable deck cards.
- [ ] Run `cargo test --test ui_theme --test dashboard`.

---

### Task 4: Jump-to Group Separation & Trash Title / Restore Polish

**Files:**
- Modify: `crates/typr/src/ui/components/jump_to.rs`
- Modify: `crates/typr/src/pages/trash.rs`
- Test: `crates/typr/tests/trash.rs`, `crates/typr/tests/ui_command.rs`

- [ ] Update `render_group` in `ui/components/jump_to.rs` to use `pt_3().pb_1()` and `FontWeight::MEDIUM`.
- [ ] Update `trash_rows` in `pages/trash.rs` to use `card.name` when non-empty (falling back to `card.preview`), and change `Restore` button from `Variant::Ghost` to `Variant::Default`.
- [ ] Run `cargo test --test trash --test ui_command`.

---

### Task 5: Full Verification & Visual Re-Capture

- [ ] Run `bash scripts/check-tokens.sh`, `cargo clippy --all-targets -- -D warnings`, and `cargo test`.
- [ ] Re-capture macOS screenshots across Light/Dark × Classic/Glass and `1440×900` / `720×520` and inspect every updated screen via `read_file`.
