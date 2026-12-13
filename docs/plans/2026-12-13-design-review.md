# Design Review Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Bring `typr` into full measured compliance with `docs/specs/design-review/spec.md`: WCAG 2.1 contrast across all text roles in both appearances, unified neutral `Variant::Inverted` primary actions, distinct non-opacity disabled states, titlebar-less full-height chrome, aligned sidebar/tree/editor spines, centered icon-only segments, two-band review layout, designed empty states, `720×520` narrow framing, and a native macOS application menu.

**Architecture:** Changes flow bottom-up from the theme and `ui` component layer (`crates/typr/theme.json`, `crates/typr/src/ui/`) through layout containers (`shell/`, `components/sidebar.rs`, `components/deck_header.rs`, `components/selection_bar.rs`) into feature screens (`pages/dashboard.rs`, `pages/study.rs`, `pages/editor/`, `pages/trash.rs`). Every screen consumes semantic tokens and `ui` controls only (enforced by `scripts/check-tokens.sh`), and every requirement is gated by automated Rust tests (`cargo test`) plus real macOS host frame captures (`nsh test nsh.json --target macos`).

**Tech Stack:** Rust (Edition 2024), `nsh-core` 0.9.0, `nsh-base` 0.9.0, `nsh-testing::Headless`, `nsh-icon-lucide`, `typr-core`.

**Spec:** `docs/specs/design-review/spec.md`

## Global Constraints

- **Token hygiene:** No `px(...)`, `rgb(...)`, `rgba(...)`, `hsl(...)`, `hsla(...)`, or direct `nsh_base::` control imports in any screen (`crates/typr/src/shell/`, `components/`, `pages/`); `scripts/check-tokens.sh` must exit 0.
- **No `Variant::Primary` in screens:** Every screen's single strongest enabled action uses `Variant::Inverted`; blue `primary` (`tokens::selection()`) is reserved strictly for selection affordances.
- **Contrast floors (WCAG 2.1, alpha composited over drawn surface):** `≥ 4.5:1` for every drawn text role (`foreground`, `muted-foreground`, `sidebar-foreground`, `destructive`, `tag-foreground`, `kbd-foreground`, `card-dashed-foreground`, `input-placeholder`, `inverted-foreground`, `disabled-foreground`) in both Light and Dark; `|light_muted_fg - dark_muted_fg| <= 2.0`; `≥ 3:1` for active/selected control indicators, switch tracks (`switch-off`/`switch-on`), focus rings, and icon-only control glyphs/states.
- **No opacity-only disabled states:** `Button`, `Toggle`, and `Switch` never use `.opacity(0.5)` for disabled; disabled controls use `disabled_surface` + `disabled_foreground` (`≥ 4.5:1`), zero elevation/bottom lip, and no hover/press/scale.
- **Titlebar-less full-height chrome:** `TitleBarStyle::Hidden`, no outer `.pt(bar)` strip above the shell; `sidebar_bg` and its divider reach `y = 0`; `work_area` surface (`background` or `review-backdrop`) reaches `y = 0`; insets use `nsh_core::element::desktop::title_bar()` (`top`/`left`), never hardcoded point literals.
- **Icons and keycaps:** Every chevron/chevron-separator/close mark uses `ui::icons::icon` (never typographic `›`); every in-control shortcut uses `ui::status::keycap` (never concatenated into placeholder text).
- **Minimum window size:** All screens remain legible and unclipped at `720 × 520` (Light) and `1440 × 900` (Light and Dark).

## Rulings made in this plan (the spec left them open)

- **R1. `Variant::QuietDestructive` for reversible/non-permanent negative actions (`Forgot`).** Added alongside `Variant::OnInverted` in Task 2 (`button.rs`): `Rest` uses `button_surface` + `button_border` + `elevation::button` + `destructive()` text; `Hover` uses `destructive_surface`; `Press` uses `destructive_hover`. `Variant::Destructive` remains for irreversible destructive actions (`Empty trash`, `Destroy`).
- **R2. `Variant::OnInverted` for actions inside the floating inverted selection bar.** `selection_bar.rs` switches its 6 buttons from `Variant::Inverted` to `Variant::OnInverted` (`TRANSPARENT` rest, `on_inverted_hover`/`on_inverted_active`, `inverted_foreground` text, no elevation) so `Variant::Inverted` stays singular per surface.
- **R3. `28pt` unified toolbar height tier via `ToggleGroup` `2pt` track padding.** `Size::Sm` segments (`24pt`) inside `p(px(2.0))` resolve to `28pt`, matching `Size::Md` `Select`, `Button`, and `IconButton` in the card editor header.
- **R4. Conditional `Tree` disclosure lane.** A `Tree` whose items contain any folder reserves a `16pt` leading spacer on leaf rows so sibling folder and leaf icons/labels align on one vertical spine; flat `Tree`s (`Group::Navigation`) keep zero extra leading indent so `Home`/`Due today`/`All cards` match `Local Library`/`Archived`/`Settings`/`Trash`.
- **R5. Bare-key macOS menu shortcuts use `When::NotEditing`.** Single-character unmodified shortcuts (`s`, `n`, `c`, `f`, `j`, `/`, etc.) in `shell/menu.rs` pass `.shortcut_when(When::NotEditing)` so typing inside `Input`/`Editor` is never hijacked.
- **R6. Whole-column width snapping on narrow Dashboard heatmap.** Keep `weekday_gutter` fixed outside the horizontal `heatmap-scroll`, measure available width via `on_layout`, and when `available < full_width`, snap the scroll viewport width down to whole week-column boundaries (`n * 14 - 2`, pulling back to a month boundary if the next `MonthMarker` starts within `28pt` of the right edge) so neither heatmap cells nor month labels (`Jul`) clip mid-glyph at `720×520` while keeping all 53 weeks horizontally scrollable.

## Review Focus

1. **Live Light↔Dark toggle under full-height chrome:** Switching Theme in Settings must repaint `sidebar_bg`, `review-backdrop`, and the `title_bar().top` band in the same frame without leaving a stale strip (pinned in Task 4).
2. **Non-zero `Trash` badge inside footer spine:** When cards are in Trash, `Trash`'s badge must sit inside the full-width `list_row` press target and selection fill without shifting `Trash`'s label relative to `Local Library`, `Archived`, and `Settings` (pinned in Task 5).
3. **Tall multi-paragraph / diagram review cards in two-band layout:** Cards taller than `320pt` (`220pt` at `720×520`) must expand downward without clipping, overlapping the divider, or moving the prompt's y-coordinate on reveal (pinned in Task 6).
4. **Single-key macOS menu accelerators while typing:** Bare-letter shortcuts (`s`, `n`, `c`, `f`, `j`, `/`) exposed in the application menu must use `When::NotEditing` so typing in `Input` / `Editor` is never hijacked (pinned in Task 9).
5. **Empty `Due today` with 0 due and 0 new vs 0 due and N new:** Empty `Due today` offers `Review new N` only when new cards exist and shows a quiet empty state with no enabled review CTA when both queues are zero (pinned in Task 7).

---

## File Structure

| File | Responsibility |
|---|---|
| `crates/typr/theme.json` | WCAG-passing Light/Dark color tokens + `disabled-*`, `segment-*`, `on-inverted-*` semantic roles |
| `crates/typr/src/ui/foundation/tokens.rs` | Typed accessors for new semantic tokens and `search_min_width()` adjustment |
| `crates/typr/src/ui/components/button.rs` | Non-opacity disabled styling, `Variant::OnInverted` for floating inverted bars, and `Variant::QuietDestructive` for `Forgot` |
| `crates/typr/src/ui/components/toggle.rs` | Non-opacity disabled styling, neutral standalone pressed state, visible `ToggleGroup` track (`2pt` pad), centered icon-only segments |
| `crates/typr/src/ui/components/switch.rs` | Non-opacity disabled styling with accessible `switch-off`/`switch-on` tracks |
| `crates/typr/src/ui/components/input.rs` | Optional `trailing_keycap` slot rendered when empty |
| `crates/typr/src/ui/components/rows.rs` | Optional `trailing_badge` slot inside `ListRow` full-width press target |
| `crates/typr/src/ui/components/tree.rs` | Consistent disclosure lane across sibling folder/leaf rows |
| `crates/typr/src/components/selection_bar.rs` | Replace 6 `Variant::Inverted` buttons with `Variant::OnInverted` |
| `crates/typr/src/components/sidebar.rs` | Full-height top inset + drag strip, unified `ListRow` footer (`Local Library`..`Trash`), remove `Views 0` count |
| `crates/typr/src/components/deck_header.rs` | `Lucide::ChevronRight` breadcrumb, `trailing_keycap` search field, single primary action |
| `crates/typr/src/shell/mod.rs` | Remove outer `.pt(bar)`, `title_bar().left` unhide button, window title metadata, empty-queue next action, register macOS menu |
| `crates/typr/src/shell/menu.rs` | New focused module: macOS application menu builder + inspectable descriptor model |
| `crates/typr/src/pages/dashboard.rs` | Dynamic single enabled primary CTA (`Review` vs `Study new`), clean `720×520` heatmap scroll clipping |
| `crates/typr/src/pages/study.rs` | `Variant::Inverted` CTAs, quiet `Forgot`, two-band review card, reading-column progress bar, full-height `review-backdrop` |
| `crates/typr/src/pages/editor/mod.rs` & `dialogs.rs` | `Variant::Inverted` Save actions, symmetric `editor_split` inner padding, unified `28pt` header height |
| `crates/typr/src/pages/trash.rs` | Shared content inset and alignment spine for empty trash |

---

### Task 1: Theme contrast tokens & WCAG 2.1 contrast gate

**Files:**
- Modify: `crates/typr/theme.json`
- Modify: `crates/typr/src/ui/foundation/tokens.rs`
- Test: `crates/typr/tests/ui_theme.rs`

**Interfaces:**
- Produces in `crates/typr/src/ui/foundation/tokens.rs`:
  - `pub fn disabled_surface() -> AdaptiveColor`
  - `pub fn disabled_foreground() -> AdaptiveColor`
  - `pub fn segment_track() -> AdaptiveColor`
  - `pub fn segment_selected() -> AdaptiveColor`
  - `pub fn on_inverted_hover() -> AdaptiveColor`
  - `pub fn on_inverted_active() -> AdaptiveColor`

- [ ] **Step 1: Write failing WCAG 2.1 contrast tests in `crates/typr/tests/ui_theme.rs`**

Add a pure helper `check_theme_contrast(json: &str) -> Result<(), String>` using `nsh_base::Theme::from_json_lenient` and `Hsla::blend` / `Hsla::contrast_ratio` (matching `TooltipKeycapContrastProbe` in the same file), plus three tests:
- `all_drawn_text_and_control_roles_meet_wcag_contrast_floors`: asserts `check_theme_contrast(typr::ui::tokens::THEME).is_ok()`, checking every role in both Light and Dark:
  - `≥ 4.5:1`: `foreground` on `background`; `muted-foreground` on `background` and `sidebar`; `sidebar-foreground` on `sidebar`; `destructive` on `background` and `destructive-surface`; `tag-foreground` on `tag-surface` (over `background` and `sidebar`); `kbd-foreground` on `kbd-surface` (over `background` and `sidebar`); `card-dashed-foreground` on `background`; `input-placeholder` on `input`; `inverted-foreground` on `inverted`; `disabled-foreground` on `disabled-surface`.
  - `≥ 3.0:1`: `switch-off` on `background`; `switch-on` on `background`.
  - Balance: `(light_muted_fg_ratio - dark_muted_fg_ratio).abs() <= 2.0`.
- `bad_token_fails_contrast_check_with_role_surface_appearance_and_ratio`: mutates `light.muted-foreground` in a copy of `THEME` to `rgba(51, 51, 51, 0.3)` and asserts `check_theme_contrast` returns `Err(msg)` containing `"muted-foreground"`, `"background"`, `"light"`, and a formatted ratio.
- Extend `MochiAccessorsProbe` in `crates/typr/tests/ui_theme.rs` to assert `disabled-surface`, `disabled-foreground`, `segment-track`, `segment-selected`, `on-inverted-hover`, and `on-inverted-active` resolve from `theme.json`.

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test -p typr --test ui_theme`
Expected: FAIL (compile error for missing accessors and contrast failures on `muted-foreground`, dark `destructive`, `tag-foreground`, light `kbd-foreground`, `card-dashed-foreground`, `input-placeholder`, `switch-off`).

- [ ] **Step 3: Update `crates/typr/theme.json` and add accessors in `crates/typr/src/ui/foundation/tokens.rs`**

Update `crates/typr/theme.json` with verified WCAG-passing values:
- **Light:**
  - `"muted-foreground": "rgba(51, 51, 51, 0.72)"` (`5.24:1` bg / `5.06:1` sidebar)
  - `"tag-foreground": "rgba(51, 51, 51, 0.74)"` (`5.25:1` / `5.06:1`)
  - `"kbd-foreground": "rgba(51, 51, 51, 0.72)"` (`5.01:1` / `4.83:1`)
  - `"card-dashed-foreground": "rgba(51, 51, 51, 0.72)"` (`5.24:1`)
  - `"input-placeholder": "rgba(51, 51, 51, 0.72)"` (`5.05:1`)
  - `"switch-off": "rgb(118, 118, 118)"` (`4.54:1`)
  - `"switch-on": "rgb(38, 115, 178)"` (`5.03:1`)
  - `"disabled-surface": "rgba(51, 51, 51, 0.06)"`
  - `"disabled-foreground": "rgba(51, 51, 51, 0.74)"` (`5.25:1`)
  - `"segment-track": "rgb(235, 236, 239)"`
  - `"segment-selected": "rgb(255, 255, 255)"`
  - `"on-inverted-hover": "rgba(255, 255, 255, 0.14)"`
  - `"on-inverted-active": "rgba(255, 255, 255, 0.22)"`
- **Dark:**
  - `"muted-foreground": "rgba(255, 255, 255, 0.62)"` (`6.17:1` bg / `6.81:1` sidebar; spread vs light = `0.93 <= 2.0`)
  - `"sidebar-foreground": "rgba(255, 255, 255, 0.62)"`
  - `"destructive": "rgb(255, 122, 112)"` (`5.28:1` bg / `4.52:1` on `destructive-surface`)
  - `"destructive-surface": "rgba(255, 122, 112, 0.10)"`
  - `"destructive-hover": "rgba(255, 122, 112, 0.16)"`
  - `"destructive-active": "rgba(255, 122, 112, 0.22)"`
  - `"destructive-border": "rgba(255, 122, 112, 0.45)"`
  - `"tag-foreground": "rgba(255, 255, 255, 0.65)"` (`5.50:1` / `6.16:1`)
  - `"kbd-foreground": "rgba(255, 255, 255, 0.72)"` (`8.94:1` / `9.50:1`)
  - `"card-dashed-foreground": "rgba(255, 255, 255, 0.62)"` (`6.17:1`)
  - `"input-placeholder": "rgba(255, 255, 255, 0.60)"` (`6.41:1`)
  - `"switch-off": "rgb(154, 154, 158)"` (`4.78:1`)
  - `"switch-on": "rgb(84, 187, 236)"` (`6.19:1`)
  - `"disabled-surface": "rgba(255, 255, 255, 0.08)"`
  - `"disabled-foreground": "rgba(255, 255, 255, 0.65)"` (`5.50:1`)
  - `"segment-track": "rgb(28, 29, 31)"`
  - `"segment-selected": "rgb(60, 61, 63)"`
  - `"on-inverted-hover": "rgba(46, 47, 49, 0.12)"`
  - `"on-inverted-active": "rgba(46, 47, 49, 0.20)"`

Add the 6 `custom_color` accessors in `crates/typr/src/ui/foundation/tokens.rs`.

- [ ] **Step 4: Run tests to verify pass**

Run: `cargo test -p typr --test ui_theme`
Expected: PASS (all tests including `from_json_lenient_has_no_ignored_tokens` and WCAG contrast checks).

- [ ] **Step 5: Commit**

```bash
git add crates/typr/theme.json crates/typr/src/ui/foundation/tokens.rs crates/typr/tests/ui_theme.rs
git commit -m "feat(theme): enforce WCAG 2.1 contrast tokens across light and dark roles"
```

---

### Task 2: Accessible disabled controls, unified `Toggle` segments, and `Variant::OnInverted`

**Files:**
- Modify: `crates/typr/src/ui/components/button.rs`
- Modify: `crates/typr/src/ui/components/toggle.rs`
- Modify: `crates/typr/src/ui/components/switch.rs`
- Modify: `crates/typr/src/components/selection_bar.rs`
- Test: `crates/typr/tests/ui_button.rs`
- Test: `crates/typr/tests/ui_toggle.rs`
- Test: `crates/typr/tests/ui_switch.rs`
- Test: `crates/typr/tests/ui_gallery.rs`

**Interfaces:**
- Consumes from Task 1: `tokens::disabled_surface`, `tokens::disabled_foreground`, `tokens::segment_track`, `tokens::segment_selected`, `tokens::on_inverted_hover`, `tokens::on_inverted_active`.
- Produces:
  - `typr::ui::button::Variant::OnInverted` (transparent rest, `on_inverted_hover`, `on_inverted_active`, `inverted_foreground` text, no elevation)
  - `typr::ui::button::Variant::QuietDestructive` (`button_surface` + `button_border` + `elevation::button` + `destructive()` text on rest; `destructive_surface` on hover; `destructive_hover` on press)
  - `Toggle` renders only icon (no `gap_2` / empty `Text`) when `props.label` is empty; `ToggleGroup` uses `segment_track` + `border_1().border_color(tokens::border)` + `p(px(2.0))` (`28pt` total height for `Size::Sm` segments).

- [ ] **Step 1: Write failing tests in `ui_button.rs`, `ui_toggle.rs`, `ui_switch.rs`, and `ui_gallery.rs`**

- `ui_button.rs`:
  - `disabled_inverted_button_uses_disabled_tokens_without_half_opacity`: mounts enabled + disabled `Variant::Inverted` buttons side by side and asserts the disabled label resolves to `tokens::disabled_foreground()` (not `inverted_foreground` at `0.5` opacity) and pressing it does not fire.
  - `on_inverted_variant_has_distinct_rest_hover_press_states`: asserts `Variant::OnInverted` has distinct light/dark state colors.
  - `quiet_destructive_variant_has_distinct_states_and_red_text`: asserts `Variant::QuietDestructive` resolves its text color to `tokens::destructive()` and has distinct light/dark state fills.
- `ui_toggle.rs`:
  - `icon_only_segment_renders_no_empty_label_text_node`: mounts a `Toggle` with `icon(Some(Lucide::LayoutGrid))` and default empty `label`, asserting its tree has no empty text child beside the icon.
  - `standalone_pressed_toggle_uses_inverted_foreground`: asserts standalone pressed `Toggle` text resolves to `tokens::inverted_foreground()`.
  - `disabled_toggle_uses_disabled_foreground_without_half_opacity`: asserts disabled `Toggle` resolves to `tokens::disabled_foreground()`.
- `ui_switch.rs`:
  - `disabled_switch_uses_disabled_tokens_without_half_opacity`: asserts disabled `Switch` label resolves to `tokens::disabled_foreground()` and rejects presses.
- `ui_gallery.rs`: add a gallery assertion exercising `Variant::Inverted`, `Variant::OnInverted`, disabled `Button`/`Toggle`/`Switch`, and `ToggleGroup` segments.

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test -p typr --test ui_button --test ui_toggle --test ui_switch --test ui_gallery`
Expected: FAIL (`Variant::OnInverted` missing, disabled buttons still use `opacity(0.5)`, icon-only `Toggle` still renders empty `Text`).

- [ ] **Step 3: Implement changes in `button.rs`, `toggle.rs`, `switch.rs`, and `selection_bar.rs`**

- `crates/typr/src/ui/components/button.rs`:
  - Add `Variant::OnInverted` (`Rest => TRANSPARENT`, `Hover => tokens::on_inverted_hover()`, `Press => tokens::on_inverted_active()`, `text_color => tokens::inverted_foreground()`, no elevation/border) and `Variant::QuietDestructive` (`Rest => tokens::button_surface()` with `border_1().border_color(tokens::button_border())` + `elevation::button`, `Hover => tokens::destructive_surface()`, `Press => tokens::destructive_hover()`, `text_color => tokens::destructive()`). Include both in `button.rs`'s existing `every_variant_*` unit tests.
  - Remove `.opacity(0.5)` and `.disabled_style(|s| s.opacity(0.5))` in `styled_button`. When `blocked.get()` is true: fill resolves to `tokens::disabled_surface()` (or transparent for `Ghost`/`OnInverted`), text resolves to `tokens::disabled_foreground()`, borders/bottom-lip/elevation are omitted via `.style_when(move || !blocked.get(), ...)` (keeping `Variant::Default`'s `border_1` muted or absent per spec: *"no fill of the variant's colour, no elevation and no bottom border"*), and hover/active keep `disabled_surface()` with scale `1.0`.
  - Update `Button`'s inner text `.text_color(move || if disabled_or_pending { tokens::disabled_foreground() } else { variant.text_color() })` and `IconButton`'s icon color identically.
- `crates/typr/src/ui/components/toggle.rs`:
  - Replace `.opacity(0.5)` with `disabled_surface()` / `disabled_foreground()` when `disabled.get()`.
  - Change standalone (`!segment`) pressed `Toggle` fill/border/text from `selection` / `primary_border` / `selection_foreground` to `inverted` / `inverted_hover` / `inverted_active` / `inverted_foreground` (elevation via `elevation::inverted_button` when enabled and pressed).
  - Change `ToggleVariant::Segment` pressed fill to `tokens::segment_selected()` with `tokens::button_border()` + `elevation::button`.
  - In `ToggleGroup`: `.bg(tokens::segment_track).border_1().border_color(tokens::border).p(px(2.0)).gap_1().rounded(tokens::radius)`.
  - In `Toggle` child rendering: omit the `text` child (and `gap_2()`) when `props.label` is empty so icon-only segments center strictly on the icon.
- `crates/typr/src/ui/components/switch.rs`:
  - Remove `.opacity(0.5)` on disabled; use `tokens::disabled_surface()` for track when disabled and `tokens::disabled_foreground()` for the label when disabled.
- `crates/typr/src/components/selection_bar.rs`:
  - Change all 6 buttons on the floating inverted pill (lines 107, 125, 142, 203) from `Variant::Inverted` to `Variant::OnInverted`.

- [ ] **Step 4: Run tests to verify pass**

Run: `cargo test -p typr --test ui_button --test ui_toggle --test ui_switch --test ui_gallery --lib ui::components::button`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/typr/src/ui/components/button.rs crates/typr/src/ui/components/toggle.rs crates/typr/src/ui/components/switch.rs crates/typr/src/components/selection_bar.rs crates/typr/tests/ui_button.rs crates/typr/tests/ui_toggle.rs crates/typr/tests/ui_switch.rs crates/typr/tests/ui_gallery.rs
git commit -m "feat(ui): replace opacity disabled states, center icon toggles, add OnInverted"
```

---

### Task 3: Single primary action per surface & eliminate `Variant::Primary` from screens

**Files:**
- Modify: `crates/typr/src/pages/dashboard.rs`
- Modify: `crates/typr/src/pages/study.rs`
- Modify: `crates/typr/src/pages/editor/mod.rs`
- Modify: `crates/typr/src/pages/editor/dialogs.rs`
- Test: `crates/typr/tests/tokens.rs`
- Test: `crates/typr/tests/dashboard.rs`
- Test: `crates/typr/tests/study.rs`

**Interfaces:**
- Consumes from Task 2: `Variant::Inverted` as the single primary action style, `Variant::QuietDestructive` for quiet red text on `Forgot`, and non-opacity disabled `Button`.

- [ ] **Step 1: Write failing tests in `tokens.rs`, `dashboard.rs`, and `study.rs`**

- `crates/typr/tests/tokens.rs`: `no_screen_module_uses_variant_primary` scans every `.rs` file under `crates/typr/src/pages/`, `crates/typr/src/components/`, and `crates/typr/src/shell/` and asserts none contains `"Variant::Primary"`.
- `crates/typr/tests/dashboard.rs`: `dashboard_promotes_study_new_when_nothing_due` renders Dashboard with `0` due and `3` new cards and asserts `Study new`'s resolved text color equals `tokens::inverted_foreground()` while disabled `Review` equals `tokens::disabled_foreground()`.
- `crates/typr/tests/study.rs`: `study_grading_leads_with_inverted_remembered_and_quiet_forgot` reveals a card and asserts `Remembered` resolves to `tokens::inverted_foreground()` while `Forgot` resolves to `tokens::destructive()` without a heavy fill.

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test -p typr --test tokens --test dashboard --test study`
Expected: FAIL (`Variant::Primary` found in `study.rs`, `editor/mod.rs`, `editor/dialogs.rs`; `Study new` and `Remembered` still `Variant::Default`).

- [ ] **Step 3: Migrate screen call sites to `Variant::Inverted` and quiet `Forgot`**

- `crates/typr/src/pages/study.rs`:
  - `save_as_view` (`Save`, line 129) → `Variant::Inverted`
  - Review completion summary (`Back to library`, line 531) → `Variant::Inverted`
  - `Show answer` (line 625) → `Variant::Inverted`
  - Grading row (lines 635–649): `Remembered` → `Variant::Inverted`; `Forgot` → `Variant::QuietDestructive` (produced by Task 2; no `button.rs` edit in this task).
- `crates/typr/src/pages/dashboard.rs` (lines 483–506):
  - `let review_enabled = !closed && stats.due_today > 0;`
  - `let new_enabled = !closed && stats.new_available > 0;`
  - `Review`: `.variant(if review_enabled { Variant::Inverted } else { Variant::Default }).disabled(!review_enabled)`
  - `Study new`: `.variant(if !review_enabled && new_enabled { Variant::Inverted } else { Variant::Default }).disabled(!new_enabled)`
- `crates/typr/src/pages/editor/mod.rs` (`Save`, line 678) → `Variant::Inverted`.
- `crates/typr/src/pages/editor/dialogs.rs` (`Save and leave`, line 141) → `Variant::Inverted`.

- [ ] **Step 4: Run tests to verify pass**

Run: `cargo test -p typr --test tokens --test dashboard --test study --test editor`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/typr/src/pages/dashboard.rs crates/typr/src/pages/study.rs crates/typr/src/pages/editor/mod.rs crates/typr/src/pages/editor/dialogs.rs crates/typr/tests/tokens.rs crates/typr/tests/dashboard.rs crates/typr/tests/study.rs
git commit -m "feat(screens): enforce single Variant::Inverted primary CTA per surface"
```

---

### Task 4: Titlebar-less full-height chrome (`shell/mod.rs`, `sidebar.rs`, `study.rs`)

**Files:**
- Modify: `crates/typr/src/shell/mod.rs`
- Modify: `crates/typr/src/components/sidebar.rs`
- Modify: `crates/typr/src/pages/study.rs`
- Modify: `crates/typr/src/ui/foundation/tokens.rs`
- Test: `crates/typr/tests/shell.rs`
- Test: `crates/typr/tests/appearance.rs`
- Test: `crates/typr/tests/tokens.rs`

**Interfaces:**
- `shell_over` renders root `view().flex_1().flex_row().bg(tokens::background)` with **no** outer `.pt(bar)`.
- `sidebar` fills `y = 0..bottom` with `tokens::sidebar_bg`, contains a top drag strip `.h(bar).window_drag(true)` above `top_row`, and puts `.window_drag(false)` on interactive controls if overlaid.
- `work_area` fills `y = 0..bottom` with its active screen's background (`background` or `review-backdrop`), includes a transparent top `.window_drag(true)` strip (`h(bar)`) and reserves `pt(bar)` inside screen chrome where content would otherwise collide with window buttons.
- Collapsed unhide button (`test_id("faux-unhide-sidebar")`) uses `move || nsh_core::element::desktop::title_bar().left` (no hardcoded `traffic_light_inset()`).
- Reactive `effect` in `shell_over` updates `current_window().set(WindowAttributes { title: Some(...), .. })` for Mission Control / Window menu without painting a title strip.

- [ ] **Step 1: Write failing tests in `crates/typr/tests/shell.rs`, `crates/typr/tests/appearance.rs`, and `crates/typr/tests/tokens.rs`**

- `crates/typr/tests/shell.rs`:
  - `shell_has_no_outer_titlebar_padding_and_sidebar_starts_at_top`: configures `EngineConfig` with `config.environment.os = nsh_core::platform::Os::MacOs`, `config.environment.title_bar = nsh_core::geometry::Edges { top: px(32.0), left: px(78.0), ..Default::default() }`, and `config.viewport = size(px(1200.0), px(900.0))`; asserts via `app.screen().layout("id:sidebar-column")` that `bounds.origin.y.0 == 0.0`, via `app.screen().layout("text:Jump to…")` that `bounds.origin.y.0 >= 32.0`, and after collapsing the sidebar asserts via `app.screen().layout("id:faux-unhide-sidebar")` that `bounds.origin.x.0 == 78.0` (proving `title_bar().left` replaced `76pt` `traffic_light_inset()`).
  - `theme_switch_repaints_full_height_sidebar_and_study_backdrop` *(Review Focus #1)*: opens Settings, switches Theme Light↔Dark, and verifies `sidebar-column` and `review-canvas` resolve to the active appearance's `sidebar_bg` and `review_backdrop` with no stale outer strip.
- `crates/typr/tests/tokens.rs`: `shell_uses_title_bar_left_instead_of_hardcoded_inset` asserts `crates/typr/src/shell/mod.rs` does not reference `traffic_light_inset`.

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test -p typr --test shell -- shell_has_no_outer_titlebar_padding`
Expected: FAIL (`sidebar-column` test id missing / sidebar pushed down by `pt(bar)`).

- [ ] **Step 3: Implement full-height chrome in `shell/mod.rs`, `sidebar.rs`, and `study.rs`**

- `crates/typr/src/components/sidebar.rs`:
  - Add `.test_id("sidebar-column")` to `sidebar`'s root `view()`.
  - Replace `.p_3()` with `.px_3().pb_3().pt(move || nsh_core::element::desktop::title_bar().top)` plus an absolute top `.top_0().left_0().right_0().h(move || nsh_core::element::desktop::title_bar().top).window_drag(true)` child inside `sidebar` so `sidebar_bg` and `border_r_1` extend continuously to `y = 0` behind macOS traffic lights while `Jump to…` sits cleanly beneath them.
- `crates/typr/src/shell/mod.rs`:
  - Remove `.pt(bar)` from the root shell `view()` (line 744) so `sidebar_split` fills `top: 0..bottom: 0`.
  - Keep a top `.window_drag(true)` strip inside `work_area` (`absolute().top_0().left_0().right_0().h(bar).window_drag(true)`), and add `pt(bar)` on `library_view` / `dashboard` / `trash` scroll/header containers (or on `work_area`'s non-Study screens) so content starts below the drag strip while the surface background reaches `y = 0`.
  - On the collapsed-sidebar unhide container (line 768): replace `.left(tokens::traffic_light_inset())` with `.left(move || nsh_core::element::desktop::title_bar().left)` and mark the button container `.window_drag(false)`.
  - Add an `effect` calling `nsh_core::element::desktop::current_window().set(attrs)` to keep the OS window `title` synced to the current object (`Home`, `Due today`, `All cards`, `Trash`, deck name, or `Reviewing <name>`).
- `crates/typr/src/pages/study.rs`:
  - Paint `bg(tokens::review_backdrop)` on the Study screen root `view().flex_1()` (lines 705–717) and reserve `pt(move || nsh_core::element::desktop::title_bar().top)` above the Study header so there is no contrasting white strip above the gray review canvas.

- [ ] **Step 4: Run tests to verify pass**

Run: `cargo test -p typr --test shell --test appearance --test tokens`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/typr/src/shell/mod.rs crates/typr/src/components/sidebar.rs crates/typr/src/pages/study.rs crates/typr/src/ui/foundation/tokens.rs crates/typr/tests/shell.rs crates/typr/tests/appearance.rs crates/typr/tests/tokens.rs
git commit -m "feat(shell): make chrome titlebar-less with full-height sidebar and backdrop"
```

---

### Task 5: Sidebar alignment spine, section counts, and `Tree` disclosure lane

**Files:**
- Modify: `crates/typr/src/ui/components/rows.rs`
- Modify: `crates/typr/src/ui/components/tree.rs`
- Modify: `crates/typr/src/components/sidebar.rs`
- Test: `crates/typr/tests/sidebar.rs`
- Test: `crates/typr/tests/ui_tree.rs`
- Test: `crates/typr/tests/ui_rows.rs`

**Interfaces:**
- Produces in `crates/typr/src/ui/components/rows.rs`:
  - `ListRowProps::trailing_badge: Prop<Option<SharedString>>` — renders `ui::status::badge` inside the full-width `base_button()` row so hover/selection fill and press hit-test include the badge.
- Produces in `crates/typr/src/components/sidebar.rs`:
  - `footer` renders `Local Library`, `Archived`, `Settings`, and `Trash` all through `list_row()` with `IconSize::Md` (`16pt`) icons, `Lucide::User` for `Local Library`, and `trailing_badge` for `"Local"` and non-zero `Trash` counts.
  - `sections_view` passes `count = None` for both `Group::Decks` and `Group::Views` (no `Views 0`).
- Produces in `crates/typr/src/ui/components/tree.rs`:
  - When any item in a `Tree` has children (`has_any_folder`), leaf rows reserve the same `16pt` leading disclosure slot (`view().w(px(16.0)).h(px(16.0)).flex_shrink_0()`) before their icon so sibling folder and leaf icons/labels align on one vertical spine.

- [ ] **Step 1: Write failing tests in `sidebar.rs`, `ui_tree.rs`, and `ui_rows.rs`**

- `crates/typr/tests/sidebar.rs`:
  - `footer_rows_share_one_alignment_spine_and_include_badges_inside_target` *(Review Focus #2)*: renders sidebar at `config.viewport = size(px(960.0), px(640.0))` with 2 trashed cards, reads `app.screen().layout("text:Local Library")`, `app.screen().layout("text:Archived")`, `app.screen().layout("text:Settings")`, and `app.screen().layout("text:Trash")` to assert all four label `bounds.origin.x.0` values match within `0.5pt` and all four rows share matching heights, and asserts pressing the `Trash` row's `"2"` badge (`app.press("text:2")`) triggers `Action::Select("trash")`.
  - `empty_views_section_shows_heading_and_action_without_zero`: updates `crates/typr/tests/sidebar.rs:155` (previously `assert!(app.screen().shows("Views") && app.screen().shows("0"))`, amended by `Supersedes` in `spec.md`) to assert `"Views"` and `"New view"` appear and `"0"` does not.
- `crates/typr/tests/ui_tree.rs`:
  - `sibling_folder_and_leaf_nodes_align_icons_on_one_spine`: renders a `Tree` at `size(px(400.0), px(400.0))` with one parent folder (with child) and one sibling leaf at depth `0`, asserting via `app.screen().layout(...)` that their label text elements start at the same `bounds.origin.x.0` (`< 0.5pt`).

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test -p typr --test sidebar --test ui_tree --test ui_rows`
Expected: FAIL (`Local Library` offset by 6pt / `tile()`, `Views 0` still shown, folder shifted 24pt from leaf).

- [ ] **Step 3: Implement alignment fixes in `rows.rs`, `tree.rs`, and `sidebar.rs`**

- `crates/typr/src/ui/components/rows.rs`:
  - Add `#[prop(default)] pub trailing_badge: Prop<Option<SharedString>>` to `ListRowProps`.
  - Render `badge().label(label)` inside `ListRow`'s `base_button()` when `trailing_badge` is `Some` (before or in place of `trailing` text).
- `crates/typr/src/components/sidebar.rs`:
  - Replace `Local Library`'s `tile()` + `22pt` circle avatar with `list_row().title("Local Library").icon(Lucide::User).outlined(false).selected(|| false).trailing_badge(|| Some(SharedString::from("Local"))).on_press(move || account(&Action::Select("settings".into())))`.
  - In `row_view`: pass `.trailing_badge(move || (item.due > 0).then(|| SharedString::from(item.due.to_string())))` into `list_row()` and remove the external sibling `badge()` wrapper so the row is a single full-width press target.
  - In `sections_view` (line 642): change `Group::Views => (Some(rows), ...)` to `Group::Views => (None, ...)` so `Decks` and `Views` agree and never draw `0`.
  - Update any existing `sidebar.rs` test that previously asserted `Views` showed `0` (per `Supersedes` in `spec.md`).
- `crates/typr/src/ui/components/tree.rs`:
  - Compute `has_folders = computed(move || props.items.with(|items| items.iter().any(|i| !i.children.is_empty())))`.
  - In `row(...)`: when `entry.folder`, draw the `16×16` chevron box as today; when `!entry.folder && has_folders`, draw an empty `16×16` `.flex_shrink_0()` spacer box so sibling leaf and folder icons share the exact same x-coordinate.

- [ ] **Step 4: Run tests to verify pass**

Run: `cargo test -p typr --test sidebar --test ui_tree --test ui_rows`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/typr/src/ui/components/rows.rs crates/typr/src/ui/components/tree.rs crates/typr/src/components/sidebar.rs crates/typr/tests/sidebar.rs crates/typr/tests/ui_tree.rs crates/typr/tests/ui_rows.rs
git commit -m "fix(sidebar): align footer rows and tree spines, remove Views 0 count"
```

---

### Task 6: Two-band review card & reading-column progress indicator

**Files:**
- Modify: `crates/typr/src/pages/study.rs`
- Test: `crates/typr/tests/study.rs`
- Test: `crates/typr/tests/appearance.rs`

**Interfaces:**
- `study_view` header wraps `review-progress` + `review-counter` inside a centered `max_w(tokens::reading_max_width)` container aligned with `review-card`, keeping `{done} / {total}` directly adjacent to the rounded progress track.
- `review-card` reserves two equal vertical bands (`prompt-band` and `answer-band`, each `flex_1().justify_center().items_center()` inside `min_h(review_card_min_height_for(window().height))`): before reveal, `answer-band` stays reserved and empty; on reveal, `separator()` + answer content appear centered in `answer-band` without shifting `prompt-band`'s y-coordinate; tall content expands both bands downward without clipping.

- [ ] **Step 1: Write failing tests in `crates/typr/tests/study.rs`**

- `review_card_keeps_prompt_band_and_width_fixed_on_reveal`: mounts a 2-line card (`gato` / `cat`) at `1440×900` and `720×520`, reads `app.screen().layout("id:review-card")` and `app.screen().layout("id:prompt-band")` before reveal, presses `Show answer`, and asserts `review-card` `bounds.origin.y`/`bounds.size.width` and `prompt-band` `bounds.origin.y` are unchanged while `app.screen().layout("id:answer-band")` renders `cat` centered below the prompt.
- `tall_review_card_expands_downward_without_clipping` *(Review Focus #3)*: mounts a 20-paragraph prompt + 20-paragraph answer card at `config.viewport = size(px(720.0), px(520.0))`, reveals it, and asserts via `app.screen().layout("id:review-card")` that `bounds.size.height.0 > 220.0` and `!clipped`, and both prompt and answer text remain visible without overlap.
- `review_progress_matches_reading_column_width`: at `1440×900`, reads `app.screen().layout("id:review-progress")`, `app.screen().layout("id:review-counter")`, and `app.screen().layout("id:review-card")`, asserting `review-progress` + `review-counter` span `<= 708pt` aligned with `review-card`'s horizontal edges and `review-counter` sits directly adjacent to `review-progress`.

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test -p typr --test study`
Expected: FAIL (`prompt-band` / `answer-band` missing; progress bar spans full window width).

- [ ] **Step 3: Implement two-band card and reading-column progress bar in `crates/typr/src/pages/study.rs`**

- Header (lines 445–499): place `review.title` on the leading side, a centered `view().flex_1().items_center()` holding `view().w_full().max_w(tokens::reading_max_width).flex_row().items_center().gap_3().child(progress).child(counter)`, and `menu` on the trailing side (or place `review.title` + `menu` on the top row and the `reading_max_width`-aligned progress bar + `{done} / {total}` directly above the card so its leading/trailing edges align exactly with `review-card`'s `708pt` edges at every viewport width).
- Card body (lines 584–610): split `review-card` into:
  - `view().test_id("prompt-band").flex_1().w_full().items_center().justify_center().py_4()` holding the prompt (and optional diagram)
  - separator hairline (visible when revealed, transparent/invisible placeholder of same `1pt` height before reveal so `prompt-band` height never shifts by even `1pt`)
  - `view().test_id("answer-band").flex_1().w_full().items_center().justify_center().py_4()` holding revealed sides (empty before reveal so the band is pre-reserved).

- [ ] **Step 4: Run tests to verify pass**

Run: `cargo test -p typr --test study --test appearance`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/typr/src/pages/study.rs crates/typr/tests/study.rs crates/typr/tests/appearance.rs
git commit -m "feat(study): add two-band review card and reading-column progress bar"
```

---

### Task 7: Keycap search input, icon breadcrumb, and designed empty states

**Files:**
- Modify: `crates/typr/src/ui/components/input.rs`
- Modify: `crates/typr/src/ui/components/status.rs`
- Modify: `crates/typr/src/components/deck_header.rs`
- Modify: `crates/typr/src/shell/mod.rs`
- Modify: `crates/typr/src/pages/trash.rs`
- Test: `crates/typr/tests/ui_input.rs`
- Test: `crates/typr/tests/shell.rs`
- Test: `crates/typr/tests/trash.rs`

**Interfaces:**
- Produces in `crates/typr/src/ui/components/input.rs`:
  - `InputProps::trailing_keycap: Prop<Option<SharedString>>` — draws `ui::status::keycap` inside the input's trailing edge while the input value is empty (hidden once text is typed).
- `deck_header.rs`:
  - Passes `.placeholder("Search cards")` and `.trailing_keycap(Some(SharedString::from(chord)))` when `search_chord()` is non-empty.
  - Replaces `text("›")` with `icons::icon(Lucide::ChevronRight, IconSize::Sm)`.
- `workspace_empty` (`shell/mod.rs`) and `trash.rs`:
  - Empty `Due today` when `new > 0`: says nothing is due and offers `button().variant(Variant::Inverted).label(format!("Review new {new}"))` (matching the header). When `new == 0`: says nothing is due with no broken action.
  - Empty `All cards` / library with 0 cards: offers `New card` button.
  - Empty `Trash` (`trash.rs`): shares the `reading_max_width` left spine (or consistent centered card/inset) with its `Trash` heading and is vertically settled (`py_12`) instead of cramped under the header.

- [ ] **Step 1: Write failing tests in `ui_input.rs`, `shell.rs`, and `trash.rs`**

- `crates/typr/tests/ui_input.rs`: `input_renders_trailing_keycap_when_empty_and_hides_when_typed`.
- `crates/typr/tests/shell.rs`:
  - `deck_header_uses_icon_breadcrumb_and_keycap_search`: asserts no text node contains `"›"` or `"Search cards  /"`, and `"/"` is rendered as a keycap beside `"Search cards"`.
  - `empty_due_today_offers_review_new_when_new_cards_exist_and_omits_when_zero` *(Review Focus #5)*: tests both `(0 due, 3 new)` (offers `Review new 3` inside the empty state) and `(0 due, 0 new)` (no `Review new` CTA in empty state).
  - `empty_library_offers_new_card_action`: renders `All cards` on an empty snapshot and asserts `New card` is present in the empty state.
- `crates/typr/tests/trash.rs`: `empty_trash_shares_content_spine_with_heading` asserts `Trash` heading and `Trash is empty` live under the same aligned inset spine.

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test -p typr --test ui_input --test shell --test trash`
Expected: FAIL (`trailing_keycap` missing, `›` text present, empty `Due today` offers no button).

- [ ] **Step 3: Implement changes in `input.rs`, `status.rs`, `deck_header.rs`, `shell/mod.rs`, and `trash.rs`**

- `crates/typr/src/ui/components/input.rs`: add `trailing_keycap` prop, track non-empty text (from controlled `value` or local `has_text` signal updated in `on_change`), and render `keycap().chord(chord)` at the trailing edge of the outer `flex_row` when empty.
- `crates/typr/src/components/deck_header.rs`: swap `text("›")` for `icons::icon(Lucide::ChevronRight, IconSize::Sm).text_color(tokens::muted_foreground)` and pass `.placeholder("Search cards")` + `.trailing_keycap(...)` to `search_field`.
- `crates/typr/src/shell/mod.rs`: pass `review_new` callback + `new_count` into `workspace_empty`; offer `Review new {n}` for empty `inbox:due` when `n > 0` and `New card` for empty `all` when snapshot has no active cards.
- `crates/typr/src/ui/components/status.rs` & `crates/typr/src/pages/trash.rs`: settle `Empty` vertically (`py_12`) and allow left/spine alignment (`items_start` on spine-aligned pages such as `Trash` and `Due today`, matching the heading inset).

- [ ] **Step 4: Run tests to verify pass**

Run: `cargo test -p typr --test ui_input --test shell --test trash --test tokens`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/typr/src/ui/components/input.rs crates/typr/src/ui/components/status.rs crates/typr/src/components/deck_header.rs crates/typr/src/shell/mod.rs crates/typr/src/pages/trash.rs crates/typr/tests/ui_input.rs crates/typr/tests/shell.rs crates/typr/tests/trash.rs
git commit -m "feat(workspace): add input keycap slot, chevron breadcrumb, and aligned empty states"
```

---

### Task 8: Card editor split gutter, unified header heights, and `720 × 520` narrow framing

**Files:**
- Modify: `crates/typr/src/pages/editor/mod.rs`
- Modify: `crates/typr/src/pages/dashboard.rs`
- Modify: `crates/typr/src/ui/foundation/tokens.rs`
- Test: `crates/typr/tests/editor.rs`
- Test: `crates/typr/tests/dashboard.rs`
- Test: `crates/typr/tests/tokens.rs`

**Interfaces:**
- `tokens::search_min_width()` bumped from `72pt` to `140pt` so the wrapped Deck header search field never truncates `"Search cards"` to `"Search car"` at `720×520`.
- `editor/mod.rs`: `source_pane` gets `.test_id("source-pane")` and `.pr_3()` when non-stacked in Split mode, `preview_pane` gets `.pl_3()` when non-stacked; `deck_select` uses `Size::Md` (`28pt`) matching `modes` (`ToggleGroup`: `24pt` segments + `2pt` padding = `28pt`), `Save` (`Size::Md`, `28pt`), and `IconButton`s (`Size::Md`, `28pt`).
- `dashboard.rs`: produces `pub fn snapped_heatmap_width(available_width: f32, week_count: usize, months: &[MonthMarker]) -> Option<f32>` returning `None` when all `week_count * 14 - 2` points fit, and `Some(snapped)` snapped down to whole `14pt` week-column boundaries (`n * 14 - 2`, pulling back before any `MonthMarker` whose `col * 14` sits within `28pt` of the right edge) when narrower so neither cells nor `Jul` clip mid-glyph at `720×520`.

- [ ] **Step 1: Write failing tests in `editor.rs`, `dashboard.rs`, and `tokens.rs`**

- `crates/typr/tests/editor.rs`:
  - `editor_split_keeps_horizontal_gutter_between_splitter_and_preview`: renders editor in Split mode at `config.viewport = size(px(1200.0), px(900.0))`, reads `app.screen().layout("id:source-pane")` and `app.screen().layout("id:preview-pane")`, and asserts `preview.bounds.origin.x.0 - (source.bounds.origin.x.0 + source.bounds.size.width.0) >= 12.0`.
  - `editor_header_controls_share_one_height_tier`: reads `layout` bounds of `Deck` select, `Split` group, `Save`, and `Close`, asserting matching vertical centers (`< 1.0pt` delta) and `28pt` height tier.
- `crates/typr/tests/tokens.rs`: assert `tokens::search_min_width().0 >= 140.0`.
- `crates/typr/tests/dashboard.rs`: `snapped_heatmap_width_avoids_partial_cells_and_clipped_month_labels` tests `snapped_heatmap_width` against a 53-week `YearHeatmap` at narrow `400pt` (`720×520` pane width) and wide `900pt` (`1440×900`), asserting no month marker starts within `28pt` of the snapped right edge and full width returns `None`.

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test -p typr --test editor --test dashboard --test tokens`
Expected: FAIL (`search_min_width` is `72.0`, `source-pane` test id / `preview-pane` gutter missing, `deck_select` is `Size::Sm`, `snapped_heatmap_width` undefined).

- [ ] **Step 3: Implement changes in `editor/mod.rs`, `dashboard.rs`, and `tokens.rs`**

- `crates/typr/src/pages/editor/mod.rs`:
  - In `source_pane`: add `.test_id("source-pane")` and `.pr_3()` when `!stacked` in `Split` mode.
  - In `preview_pane`: add `.pl_3()` when `!stacked`.
  - In `header`: change `deck_select` from `.size(Size::Sm)` to `.size(Size::Md)`.
- `crates/typr/src/ui/foundation/tokens.rs`: change `search_min_width()` to `px(140.0)` and update its doc comment.
- `crates/typr/src/pages/dashboard.rs`: keep `weekday_gutter` fixed outside `heatmap_scroll`, measure the scroll container's available width with `on_layout`, and apply `snapped_heatmap_width` to the inner clipped scroll viewport (`w(px(w)).overflow_hidden()`) when `Some(w)` is returned so `720×520` snaps cleanly to whole columns and whole month labels without mid-glyph clipping.

- [ ] **Step 4: Run tests to verify pass**

Run: `cargo test -p typr --test editor --test dashboard --test tokens`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/typr/src/pages/editor/mod.rs crates/typr/src/pages/dashboard.rs crates/typr/src/ui/foundation/tokens.rs crates/typr/tests/editor.rs crates/typr/tests/dashboard.rs crates/typr/tests/tokens.rs
git commit -m "fix(layout): add editor split gutter, align header controls, fix 720x520 clipping"
```

---

### Task 9: macOS application menu (`set_application_menu`)

**Files:**
- Create: `crates/typr/src/shell/menu.rs`
- Modify: `crates/typr/src/shell/mod.rs`
- Modify: `scripts/check-tokens.sh` (add `crates/typr/src/shell/menu.rs` to `screens`)
- Test: `crates/typr/tests/shell.rs`

**Interfaces:**
- Produces in `crates/typr/src/shell/menu.rs`:
  - `pub struct MenuState { pub screen_is_study: bool, pub screen_is_editor: bool, pub has_selection: bool, pub has_due: bool, pub has_new: bool, pub can_cram: bool, pub library_open: bool, pub sidebar_open: bool }`
  - `pub struct MenuDescriptor { pub menu: &'static str, pub command: Option<crate::keymap::Command>, pub role: Option<nsh_core::desktop::MenuRole>, pub label: String, pub shortcut: Option<String>, pub enabled: bool, pub when: nsh_core::keymap::When }`
  - `pub fn describe_application_menu(state: &MenuState) -> Vec<MenuDescriptor>`
  - `pub fn build_application_menu(state: &MenuState, dispatch: std::rc::Rc<dyn Fn(crate::keymap::Command)>) -> Vec<nsh_core::element::desktop::MenuItem>`
- Top-level submenus:
  - `typr`: `About`, separator, `Settings…` (`mod+,`), separator, `Hide`, `Hide Others`, `Show All`, separator, `Quit`
  - `Edit`: `Undo`, `Redo`, separator, `Cut`, `Copy`, `Paste`, `Select All` (using `MenuRole`)
  - `View`: `Toggle Sidebar` (`mod+\`), `Command palette` (`mod+k`), separator, `Toggle Full Screen`
  - `Study`: `Review cards that are due`, `Review new cards`, `Cram the cards the filter selects`, separator, session commands (`Reveal`, `Remembered`, `Forgot`, `Forward`, `Back`, `Shuffle`, `Leave`)
  - `Cards`: `New card`, `Edit the selected card`, `Preview the selected card`, `Save the card`, `Move the selected card to the trash`, `Add a card below`, `Add a card above`, `Move the card up its deck`, `Move the card down its deck`, `Focus the search field`, selection navigation (`SelectionNext`/`Previous`/`First`/`Last`), `Show this card's history`, diagram rectangle commands (`AddRectangle`..`ShorterRectangle`)
  - `Window`: `Minimize`, `Zoom`, separator, `Close`
  - `Help`: `Keyboard shortcuts`
- Every single-key / unmodified shortcut uses `When::NotEditing` *(Review Focus #4)*; `mod+...` shortcuts use `When::Auto` / `When::Always`.

- [ ] **Step 1: Write failing unit tests in `crates/typr/tests/shell.rs`**

- `application_menu_covers_every_keymap_command_and_standard_roles`:
  - Calls `describe_application_menu(&state)` and asserts:
    - Every command in `typr::keymap::ALL` appears in the menu descriptors with its keymap shortcut string.
    - Standard items exist: `Settings…` and `MenuRole::Quit` in `typr`; `Undo`, `Redo`, `Cut`, `Copy`, `Paste`, `SelectAll` in `Edit`; `Minimize`, `Zoom`, `Close` in `Window`; `Keyboard shortcuts` in `Help`.
    - Enabled state follows `MenuState`: e.g., `StartNewSession` (`Review new cards`) is enabled when `has_new && library_open` and disabled when `!has_new`; `EditCard` is enabled only when `has_selection`.
    - Every unmodified single-key menu shortcut uses `When::NotEditing` *(Review Focus #4)*.

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test -p typr --test shell -- application_menu_covers_every_keymap_command`
Expected: FAIL (`shell::menu` module does not exist).

- [ ] **Step 3: Implement `crates/typr/src/shell/menu.rs` and wire `set_application_menu` in `crates/typr/src/shell/mod.rs`**

- Create `crates/typr/src/shell/menu.rs` implementing `MenuState`, `MenuDescriptor`, `chord_to_shortcut_str(Chord) -> String`, `describe_application_menu`, and `build_application_menu` (converting descriptors into `MenuItem::submenu` / `MenuItem::new` / `MenuItem::role` / `MenuItem::separator` with `.shortcut(...)`, `.shortcut_when(...)`, `.disabled(!enabled)`, and `.on_select(...)`).
- Add `mod menu;` in `crates/typr/src/shell/mod.rs` and an `effect` inside `shell_over` that computes `MenuState` from `screen`, `selection`, `snapshot_signal`, `stopped`, and `sidebar_open`, and calls `nsh_core::element::desktop::set_application_menu(build_application_menu(&menu_state, run.clone()))`.
- Register `crates/typr/src/shell/menu.rs` in `scripts/check-tokens.sh`.

- [ ] **Step 4: Run tests to verify pass**

Run: `cargo test -p typr --test shell --test tokens`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/typr/src/shell/menu.rs crates/typr/src/shell/mod.rs scripts/check-tokens.sh crates/typr/tests/shell.rs
git commit -m "feat(desktop): declare reactive macOS application menu from keymap"
```

---

### Task 10: Full verification suite & macOS host capture audit

**Files:**
- Modify: `DESIGN.md` (record updated motion/chrome/menu notes and new host capture table)

- [ ] **Step 1: Run full automated checks**

Run:
```bash
bash scripts/check-tokens.sh
cargo check --all-targets
cargo test
```
Expected: All commands exit 0 with zero warnings/failures.

- [ ] **Step 2: Capture updated frames on the macOS host**

Run `nsh test nsh.json --target macos` against a seeded throwaway `TYPR_DATA_DIR` capturing Dashboard, Deck workspace (Grid), Card editor (modal), Study (prompt & revealed), Settings (General & Review & FSRS), Trash, Due today, and Jump-to at `1440 × 900` (Light & Dark) and `720 × 520` (Light) into `/tmp/typr-review-after/`.

- [ ] **Step 3: Inspect every captured frame & verify live macOS menu bar**

Open every PNG in `/tmp/typr-review-after/` via `read_file` and verify:
- Sidebar `sidebar_bg` and right divider reach `y = 0` in Light & Dark with no top strip; Study `review-backdrop` reaches `y = 0`.
- `Local Library`, `Archived`, `Settings`, `Trash` icons and labels align vertically on one spine.
- View-switcher icons are centered inside their segments; track and selected segment are distinct in Light & Dark.
- Disabled `Review` is muted/readable without opacity fading; `Study new` and `Remembered` wear `Variant::Inverted`; `Forgot` is quiet red text.
- Review card centers prompt and revealed answer in reserved bands; progress bar aligns to card edges.
- `Search cards` shows `/` as a keycap; breadcrumb uses Lucide chevron; `Views` shows no `0`.
- Card editor `Preview` has symmetric gutter from splitter and header controls align at `28pt`.
- At `720 × 520`, heatmap has no mid-glyph `Jul` clipping and `Search cards` does not clip to `Search car`.
- On the focused macOS host window, verify the application menu bar shows `typr` (`Settings…`, `Quit`), `Edit`, `View`, `Study`, `Cards`, `Window`, `Help` and typing in an input is not hijacked by bare-key menu shortcuts.

- [ ] **Step 4: Update `DESIGN.md` audit table and commit**

```bash
git add DESIGN.md
git commit -m "docs(design): record post-design-review verification and host captures"
```
