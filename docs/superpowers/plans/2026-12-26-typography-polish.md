# Typography Polish Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Establish a semantic `ui::typography` foundation inside `typr`'s native-font visual world and migrate every UI component and screen onto consistent type roles, tabular numerals, tuned tracking/leading, monospace keycaps/paths, and `1.8×` markdown editor line-height.

**Architecture:** Add `crates/typr/src/ui/foundation/typography.rs` (re-exported via `ui::typography`) exposing a `TypographyExt: Styled` extension trait plus editor/tracking/mono token functions. Wire `ui/components/` first so shared primitives inherit the new roles automatically, then migrate `pages/`, `components/`, and `shell/` without introducing any raw `px(...)` literals outside `crates/typr/src/ui/`.

**Tech Stack:** Rust, `nsh-core 0.11.0` (`Styled`, `LineHeight::Multiple`, `FontVariant::TABULAR_NUMS`, `letter_spacing`, `text_pretty`), `nsh-base 0.11.0` (`editor` `font_size`/`line_height`, `text_view`, `data_table`, `tree`), `nsh-testing 0.11.0` (`Headless`, `SpanStyle`).

**Spec:** [2026-12-25-typography-polish-design.md](file:///Users/nick/Developer/personal/typr/docs/superpowers/specs/2026-12-25-typography-polish-design.md)

## Global Constraints

- Preserve the native platform UI font everywhere; do not bundle or switch to custom fonts.
- All pixel literals (`px(...)`) and typography constants live strictly in `crates/typr/src/ui/foundation/`; `scripts/check-tokens.sh` and `tests/tokens.rs` must pass with zero violations.
- Preserve reactive `PreviewFontSize` in Study, Editor preview, and Settings live preview, and preserve Dynamic Type / `font_scale` scaling.
- Preserve Light and Dark theme token colors (`tests/appearance.rs` must continue to pass).
- No clipped or broken text at `1728×1080`, `960×640`, and `720×520`.

## Review Focus

- **Reactive `PreviewFontSize` override**: Setting `role_prose()` on Study or Settings live preview must use `LineHeight::Multiple(1.6)` (never a fixed `px(...)` line-height) so changing `PreviewFontSize` from `14` to `28` scales leading proportionally without overlapping lines.
- **Dynamic Type / `font_scale` scaling**: `role_page_title()` and `role_big_number()` must scale cleanly when `environment.font_scale` increases (e.g. `1.25×`) while preserving `line_height_multiple` and `TABULAR_NUMS`.
- **Theme monospace fallback**: `typography::mono_family()` must resolve `theme().font_mono` when present and fall back to `"monospace"` without panicking when `theme.json` omits `font-mono`.
- **Token hygiene across screens**: No screen in `pages/`, `components/`, or `shell/` may call `px(...)` for tracking or line-height; all call sites use `ui::typography` trait methods or functions.
- **Appearance invariance**: Applying `ui::typography` roles must not hardcode light/dark foreground colors or cause `tests/appearance.rs` to drift between Light and Dark schemes.

---

### Task 1: Create `ui::typography` foundation module and role tests

**Files:**
- Create: `crates/typr/src/ui/foundation/typography.rs`
- Modify: `crates/typr/src/ui/foundation/mod.rs`
- Test: `crates/typr/tests/ui_typography.rs`

**Interfaces:**
- Consumes: `crate::ui::tokens::{deck_title_size, big_number_size}`, `nsh_base::theme`, `nsh_core::prelude::*` (`Styled`, `LineHeight`, `FontWeight`, `SharedString`, `Points`, `px`).
- Produces:
  - `typr::ui::typography::TypographyExt` (trait implemented for all `S: Styled + Sized`) with methods:
    - `role_page_title(self) -> Self` (`28pt`, `FontWeight::BOLD`, `-0.6pt` tracking, `LineHeight::Multiple(1.2)`)
    - `role_big_number(self) -> Self` (`28pt`, `FontWeight::BOLD`, `-0.6pt` tracking, `LineHeight::Multiple(1.15)`, `tabular_nums()`)
    - `role_hero_title(self) -> Self` (`text_xl()`, `FontWeight::BOLD`, `-0.4pt` tracking, `LineHeight::Multiple(1.25)`)
    - `role_section_title(self) -> Self` (`text_base()`, `FontWeight::SEMIBOLD`, `-0.2pt` tracking, `LineHeight::Multiple(1.35)`)
    - `role_subsection_title(self) -> Self` (`text_sm()`, `FontWeight::SEMIBOLD`, `LineHeight::Multiple(1.4)`)
    - `role_body(self) -> Self` (`text_sm()`, `LineHeight::Multiple(1.5)`)
    - `role_body_pretty(self) -> Self` (`text_sm()`, `LineHeight::Multiple(1.5)`, `text_pretty()`)
    - `role_prose(self) -> Self` (`LineHeight::Multiple(1.6)`)
    - `role_meta(self) -> Self` (`text_xs()`, `LineHeight::Multiple(1.4)`)
    - `role_eyebrow(self) -> Self` (`text_xs()`, `FontWeight::MEDIUM`, `+0.2pt` tracking, `LineHeight::Multiple(1.35)`)
    - `role_mono(self) -> Self` (`font_family(mono_family())`, `LineHeight::Multiple(1.45)`, `tabular_nums()`)
    - `role_numeric(self) -> Self` (`tabular_nums()`)
  - Functions:
    - `typr::ui::typography::mono_family() -> SharedString`
    - `typr::ui::typography::editor_font_size() -> Points` (`14.0pt`)
    - `typr::ui::typography::editor_line_height() -> Points` (`25.0pt`, `~1.8×`)

- [ ] **Step 1: Write the failing test in `crates/typr/tests/ui_typography.rs`**

```rust
use nsh_core::platform::ColorScheme;
use nsh_core::prelude::*;
use nsh_core::text::FontVariant;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;
use typr::ui::typography::{self, TypographyExt};

#[component]
fn RolesShowcase() -> impl IntoElement {
    typr::ui::tokens::install();
    view()
        .child(text("Page Title").role_page_title())
        .child(text("42").role_big_number())
        .child(text("Done!").role_hero_title())
        .child(text("Section").role_section_title())
        .child(text("Subsection").role_subsection_title())
        .child(text("Body copy").role_body_pretty())
        .child(text("Prose").text_size(typr::ui::tokens::points(22.0)).role_prose())
        .child(text("Meta").role_meta())
        .child(text("Eyebrow").role_eyebrow())
        .child(text("/tmp/lib").text_xs().role_mono())
}

#[test]
fn typography_roles_resolve_spec_metrics() {
    let mut config = EngineConfig::new(Root::of::<RolesShowcase>());
    config.environment.color_scheme = ColorScheme::Light;
    let mut app = Headless::start(config).expect("starts");
    app.first_render().expect("renders");

    let page = app.screen().span_style("text:Page Title").unwrap();
    assert_eq!(page.font_size.0, 28.0);
    assert_eq!(page.font_weight, FontWeight::BOLD.0);
    assert!((page.letter_spacing.0 - (-0.6)).abs() < 1e-3);
    assert!((page.line_height_multiple - 1.2).abs() < 1e-3);

    let big = app.screen().span_style("text:42").unwrap();
    assert_eq!(big.font_size.0, 28.0);
    assert!((big.letter_spacing.0 - (-0.6)).abs() < 1e-3);
    assert!((big.line_height_multiple - 1.15).abs() < 1e-3);
    assert!(big.font_variant.contains(FontVariant::TABULAR_NUMS));

    let section = app.screen().span_style("text:Section").unwrap();
    assert_eq!(section.font_weight, FontWeight::SEMIBOLD.0);
    assert!((section.letter_spacing.0 - (-0.2)).abs() < 1e-3);
    assert!((section.line_height_multiple - 1.35).abs() < 1e-3);

    let eyebrow = app.screen().span_style("text:Eyebrow").unwrap();
    assert_eq!(eyebrow.font_weight, FontWeight::MEDIUM.0);
    assert!((eyebrow.letter_spacing.0 - 0.2).abs() < 1e-3);

    let prose = app.screen().span_style("text:Prose").unwrap();
    assert_eq!(prose.font_size.0, 22.0);
    assert!((prose.line_height_multiple - 1.6).abs() < 1e-3);

    let mono = app.screen().span_style("text:/tmp/lib").unwrap();
    assert!(mono.font_family.is_some());
    assert!(mono.font_variant.contains(FontVariant::TABULAR_NUMS));
    assert!((mono.line_height_multiple - 1.45).abs() < 1e-3);
}

#[test]
fn typography_roles_scale_with_font_scale_and_editor_tokens_hold() {
    let mut config = EngineConfig::new(Root::of::<RolesShowcase>());
    config.environment.font_scale = 1.25;
    let mut app = Headless::start(config).expect("starts");
    app.first_render().expect("renders");

    let big = app.screen().span_style("text:42").unwrap();
    assert!((big.font_size.0 - 35.0).abs() < 0.1);
    assert!(big.font_variant.contains(FontVariant::TABULAR_NUMS));
    assert_eq!(typography::editor_font_size().0, 14.0);
    assert_eq!(typography::editor_line_height().0, 25.0);
    assert!(!typography::mono_family().is_empty());
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test -p typr --test ui_typography`
Expected: FAIL with unresolved import `typr::ui::typography`

- [ ] **Step 3: Implement `crates/typr/src/ui/foundation/typography.rs` and export in `crates/typr/src/ui/foundation/mod.rs`**

Implement `TypographyExt` for `S: Styled + Sized` and the three helper functions (`mono_family`, `editor_font_size`, `editor_line_height`) matching the exact values in the Interfaces block. `mono_family()` reads `theme().font_mono.clone().unwrap_or_else(|| SharedString::from("monospace"))`. Export `pub mod typography;` in `crates/typr/src/ui/foundation/mod.rs`.

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test -p typr --test ui_typography`
Expected: PASS (2 tests)

- [ ] **Step 5: Commit**

```bash
git add crates/typr/src/ui/foundation/typography.rs crates/typr/src/ui/foundation/mod.rs crates/typr/tests/ui_typography.rs
git commit -m "feat(typr): add ui::typography semantic role foundation"
```

---

### Task 2: Apply `ui::typography` across `ui/components`

**Files:**
- Modify: `crates/typr/src/ui/components/editor.rs`
- Modify: `crates/typr/src/ui/components/text_view/mod.rs`
- Modify: `crates/typr/src/ui/components/status.rs`
- Modify: `crates/typr/src/ui/components/rows.rs`
- Modify: `crates/typr/src/ui/components/data_table.rs`
- Modify: `crates/typr/src/ui/components/tree.rs`
- Modify: `crates/typr/src/ui/components/jump_to.rs`
- Test: `crates/typr/tests/ui_typography.rs`

**Interfaces:**
- Consumes: `crate::ui::typography::{TypographyExt, editor_font_size, editor_line_height}` from Task 1.
- Produces: Styled `ui` components (`editor`, `TextView`, `Keycap`, `Badge`, `Empty`, `inline_heading_button`, `DataTable`, `Tree`, `JumpTo`) carrying their spec roles by default.

- [ ] **Step 1: Add failing component typography tests to `crates/typr/tests/ui_typography.rs`**

Add `ui_components_carry_spec_typography` rendering `Keycap`, `Badge`, `Empty`, and `inline_heading_button`, asserting:
- `Keycap` text has `font_family.is_some()` and `TABULAR_NUMS`
- `Badge` text has `TABULAR_NUMS`
- `inline_heading_button` title has `font_size == 28.0`, `BOLD`, `letter_spacing == -0.6`
- `DataTable` header cell resolves `FontWeight::MEDIUM` and `letter_spacing == 0.2`, and body cell has `TABULAR_NUMS`

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test -p typr --test ui_typography ui_components_carry_spec_typography`
Expected: FAIL (missing `font_family` on `Keycap`, missing `TABULAR_NUMS` on `Badge`, missing `-0.6` tracking on `inline_heading_button`)

- [ ] **Step 3: Wire `ui::typography` into the seven `ui/components` files**

- `editor.rs`: chain `.font_size(typography::editor_font_size()).line_height(typography::editor_line_height())` on `base_editor()`.
- `text_view/mod.rs`: chain `.role_prose()` on `TextView` and `text_view_with_blocks` (keep `.text_sm()` as default prose size).
- `status.rs`: `Badge` text gets `.role_numeric()`; `Empty` message gets `.role_body_pretty()`; `keycap_box` text gets `.text_xs().role_mono()`.
- `rows.rs`: `inline_heading_button` uses `.role_page_title()`; section/group labels use `.role_eyebrow()` or `.role_subsection_title()`; row counts use `.role_numeric()`.
- `data_table.rs`: `styles.header_cell` uses `.role_eyebrow()`; `styles.cell` uses `.role_body().role_numeric()`.
- `tree.rs`: trailing badge text uses `.role_meta().role_numeric()`.
- `jump_to.rs`: group heading uses `.role_eyebrow()`; empty message uses `.role_body_pretty()`.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test -p typr --test ui_typography --test ui_gallery --test ui_data_table --test ui_tree --test ui_command`
Expected: PASS

- [ ] **Step 5: Commit**

```bash
git add crates/typr/src/ui/components/ crates/typr/tests/ui_typography.rs
git commit -m "style(typr): apply ui::typography roles to shared UI components"
```

---

### Task 3: Migrate Dashboard, Deck Workspace, Sidebar & Trash screens

**Files:**
- Modify: `crates/typr/src/pages/dashboard.rs`
- Modify: `crates/typr/src/components/deck_header.rs`
- Modify: `crates/typr/src/components/child_decks.rs`
- Modify: `crates/typr/src/components/sidebar.rs`
- Modify: `crates/typr/src/pages/trash.rs`
- Modify: `crates/typr/src/pages/grid.rs`
- Modify: `crates/typr/src/pages/notebook.rs`
- Modify: `crates/typr/src/pages/table.rs`
- Test: `crates/typr/tests/ui_typography.rs`

**Interfaces:**
- Consumes: `crate::ui::typography::TypographyExt` from Task 1 and updated `ui` components from Task 2.
- Produces: Consistent `role_page_title`, `role_big_number`, `role_section_title`, `role_eyebrow`, `role_body_pretty`, `role_meta`, and `role_numeric` across Dashboard, Deck Workspace, Sidebar, and Trash.

- [ ] **Step 1: Add failing screen typography test to `crates/typr/tests/ui_typography.rs`**

Add `dashboard_and_trash_use_spec_typography` rendering `dashboard(...)` (with a seeded snapshot) and `trash(...)`, asserting:
- Dashboard `"Home"` title has `font_size == 28.0`, `BOLD`, `letter_spacing == -0.6`
- Dashboard stat card value has `font_size == 28.0`, `BOLD`, `letter_spacing == -0.6`, `TABULAR_NUMS`
- Dashboard `"Activity"` heading has `SEMIBOLD`, `letter_spacing == -0.2`
- Trash `"Trash"` title has `font_size == 28.0`, `BOLD`, `letter_spacing == -0.6`

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test -p typr --test ui_typography dashboard_and_trash_use_spec_typography`
Expected: FAIL (missing tracking and `TABULAR_NUMS`)

- [ ] **Step 3: Migrate Dashboard, Deck Header, Child Decks, Sidebar, Trash, Grid, Notebook, and Table**

- `dashboard.rs`: `"Home"` → `.role_page_title()`; `stat_card` value → `.role_big_number()`; `"Activity"` & `"Decks"` → `.role_section_title()`; review counts, heatmap summary, weekday/month/legend labels, deck learned/due captions → `.role_meta().role_numeric()` (or `.role_numeric()` on inline counts).
- `deck_header.rs`: non-editable title → `.role_page_title()`; card counts → `.role_numeric()`.
- `child_decks.rs`: card & due counts → `.role_numeric()`.
- `sidebar.rs`: section headers → `.role_eyebrow()`; counts → `.role_numeric()`.
- `trash.rs`: `"Trash"` title → `.role_page_title()`; description/empty copy → `.role_body_pretty()`; timestamps/counts → `.role_numeric()`.
- `grid.rs`, `notebook.rs`, `table.rs`: numeric counts/metadata → `.role_numeric()`; empty/secondary descriptions → `.role_body_pretty()` / `.role_meta()`.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test -p typr --test ui_typography --test dashboard --test grid --test sidebar --test trash --test tokens`
Expected: PASS

- [ ] **Step 5: Commit**

```bash
git add crates/typr/src/pages/dashboard.rs crates/typr/src/pages/trash.rs crates/typr/src/pages/grid.rs crates/typr/src/pages/notebook.rs crates/typr/src/pages/table.rs crates/typr/src/components/deck_header.rs crates/typr/src/components/child_decks.rs crates/typr/src/components/sidebar.rs crates/typr/tests/ui_typography.rs
git commit -m "style(typr): migrate dashboard, workspace, sidebar, and trash to ui::typography"
```

---

### Task 4: Migrate Study, Card Editor, Settings, History & Shell Dialogs

**Files:**
- Modify: `crates/typr/src/pages/study.rs`
- Modify: `crates/typr/src/pages/editor/mod.rs`
- Modify: `crates/typr/src/pages/editor/inspector.rs`
- Modify: `crates/typr/src/pages/editor/fields.rs`
- Modify: `crates/typr/src/pages/editor/dialogs.rs`
- Modify: `crates/typr/src/pages/settings.rs`
- Modify: `crates/typr/src/pages/history.rs`
- Modify: `crates/typr/src/shell/dialogs.rs`
- Test: `crates/typr/tests/ui_typography.rs`

**Interfaces:**
- Consumes: `crate::ui::typography::TypographyExt` from Task 1 and `ui::editor` / `ui::text_view` from Task 2.
- Produces: Unified heading hierarchy in Settings/Editor/Dialogs, reactive `role_prose()` in Study and Settings preview, tabular numerals on review/history/diagnostics stats, and monospace file paths in Library & Diagnostics.

- [ ] **Step 1: Add failing test to `crates/typr/tests/ui_typography.rs`**

Add `settings_and_study_use_spec_typography` rendering Settings (`General` and `Library & Diagnostics` sections) and Study (with a custom `PreviewFontSize` of `24`), asserting:
- Settings section title resolves `SEMIBOLD` and `letter_spacing == -0.2`
- Settings live preview text resolves `line_height_multiple == 1.6` and matches the reactive `PreviewFontSize`
- Library & Diagnostics path text resolves `font_family.is_some()` and `TABULAR_NUMS`
- Study prompt text resolves `font_size == 24.0` and `line_height_multiple == 1.6`

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test -p typr --test ui_typography settings_and_study_use_spec_typography`
Expected: FAIL (Settings section title is `BOLD` with `0.0` tracking, path has no `font_family`, live preview lacks `1.6×` leading)

- [ ] **Step 3: Migrate Study, Editor, Settings, History, and Shell Dialogs**

- `study.rs`: prompt & answer `card_text` → `.role_prose()` (keeping reactive `.text_size(...)`); progress/counts → `.role_numeric()`; completion summary heading → `.role_hero_title()`; summary stats → `.role_body_pretty().role_numeric()`.
- `editor/{mod,inspector,fields,dialogs}.rs`: dialog and inspector section headings → `.role_subsection_title()`; field labels → `.role_eyebrow()`; preview text → `.role_prose()`; numeric metadata → `.role_numeric()`.
- `settings.rs`: section titles (`settings_section`) → `.role_section_title()` (replaces `.text_base().font_weight(FontWeight::BOLD)`); subsection/row headings → `.role_subsection_title()`; helper descriptions → `.role_meta()` / `.role_body_pretty()`; live font preview → `.role_prose()`; Library & Diagnostics paths and slow-command durations → `.role_mono()`.
- `history.rs`: timestamps, intervals, and review stats → `.role_meta().role_numeric()`.
- `shell/dialogs.rs`: dialog titles → `.role_subsection_title()`; body text → `.role_body_pretty()`.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test -p typr --test ui_typography --test study --test editor --test settings --test history --test appearance --test tokens`
Expected: PASS

- [ ] **Step 5: Commit**

```bash
git add crates/typr/src/pages/study.rs crates/typr/src/pages/editor/ crates/typr/src/pages/settings.rs crates/typr/src/pages/history.rs crates/typr/src/shell/dialogs.rs crates/typr/tests/ui_typography.rs
git commit -m "style(typr): migrate study, editor, settings, and history to ui::typography"
```

---

### Task 5: Update `DESIGN.md` and run full verification

**Files:**
- Modify: `DESIGN.md`

**Interfaces:**
- Consumes: Completed `ui::typography` foundation and screen migrations from Tasks 1–4.
- Produces: Updated `DESIGN.md` (removing the resolved `1.8` editor line-height limitation and recording typography verification) and a green workspace test + token check.

- [ ] **Step 1: Update `DESIGN.md`**

Remove the outdated note `the 1.8 line-height is not applied (ui::editor has no line-height prop)` in the Editor (Phase 5) known limits row and add a concise note that `ui::typography` governs type roles, tabular numerals, tracking, monospace paths/keycaps, and `25pt` (`~1.8×`) editor line-height.

- [ ] **Step 2: Run token hygiene check and full Rust test suite**

Run: `bash scripts/check-tokens.sh && cargo test`
Expected: Exit 0, all tests PASS (including `tests/tokens.rs`, `tests/appearance.rs`, `tests/a11y.rs`, `tests/ui_typography.rs`, `tests/ui_gallery.rs`).

- [ ] **Step 3: Run visual/host check if `nsh` host testing is available**

Run: `nsh test nsh.json --target macos` (if available in the environment; otherwise record that headless `appearance` + `ui_typography` + `a11y` verified resolved styles and note host visual verification status per `nsh-design-guides`).

- [ ] **Step 4: Commit**

```bash
git add DESIGN.md
git commit -m "docs(typr): record ui::typography polish and resolved editor line-height"
```
