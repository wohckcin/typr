# Mochi UI — Phase 1: Visual Foundations and `ui` Kit Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Establish Mochi's exact light/dark color tokens, multi-layer `BoxShadow` elevation, desktop control geometry, Lucide icon helper, and complete styled `src/ui/` component kit so `typr` runs locally with Mochi's visual foundations before Phases 2–7 rebuild each screen.

**Architecture:** Replace shadcn's neutral palette in `crates/typr/theme.json` and `crates/typr/src/ui/foundation/tokens.rs` with Mochi's `colors.css` tokens, add `elevation.rs` and `icons.rs` in `ui/foundation/`, and restyle/add every `nsh_base` wrapper in `ui/components/` (`button`, `surface`, `input`, `switch`, `checkbox`, `toggle`, `tabs`, `status`, `separator`, `rows`, `tree`, `dialog`, `menu`, `popover`, `select`, `progress`, `tooltip`). Existing feature screens in `pages/` and `components/` are left untouched structurally and inherit the updated tokens and `ui` kit automatically.

**Tech Stack:** Rust (`1.100.1`), `nsh-core 0.8.0`, `nsh-base 0.8.0`, `nsh-icon 0.2.3`, `nsh-icon-lucide`, `nsh-engine`, `nsh-testing`.

**Spec:** [2026-12-06-mochi-ui-phase-1-foundations-design.md](file:///Users/nick/Developer/personal/typr/docs/specs/2026-12-06-mochi-ui-phase-1-foundations-design.md)

## Global Constraints

- Pure Rust NSH (`nsh-core 0.8.0`, `nsh-base 0.8.0`, `nsh-icon 0.2.3`, `nsh-icon-lucide`); no changes to `crates/typr-core`.
- `crates/typr/theme.json` must parse cleanly through `nsh_base::Theme::from_json_lenient` with **zero** ignored entries.
- `scripts/check-tokens.sh` and `crates/typr/tests/tokens.rs` rules hold at every commit: no `px(...)`, `rgb(...)`, `rgba(...)`, `hsl(...)`, `hsla(...)`, or direct `nsh_base::*` controls in `pages/` or `components/`; no `on_key_with(` or `.role(` inside `crates/typr/src/ui/`.
- `crates/typr/tests/appearance.rs` holds: every screen resolves identical font size and weight across Light and Dark, and Light vs. Dark colors resolve to distinct theme colors.
- Every motion-bearing control honors `reduce_motion()` by snapping immediately while preserving distinct state colors.
- Icons use `nsh-icon-lucide` (`Lucide::*`) through `ui::icons` — never text characters (`▾ › ✕`) or ported Eva SVGs.
- Follow conventional commits (`feat(ui): ...`, `refactor(ui): ...`, `test(ui): ...`, `docs: ...`) after each task passes.

## Review Focus

1. **Silent CSS token fallback in `theme.json`**: An unparseable color or length string in `theme.json` is silently skipped by `tokens_of`; pinned by asserting `Theme::from_json_lenient(THEME)` yields `ignored.is_empty()` in Task 1 (`tests/ui_theme.rs`).
2. **Selected vs. unselected row fill contrast**: `tokens::row_fill(true)` returning transparent or matching `row_fill(false)` in Light or Dark breaks sidebar/list legibility; pinned by `tests/ui_row_fill.rs` in Task 1.
3. **`IconButton` accessibility and blocked state**: An icon-only button without an `accessible` label or that still fires `on_press` while `disabled` or `pending` fails a11y/interaction rules; pinned in Task 3 (`tests/ui_button.rs`).
4. **`Progress` out-of-range / `NaN` values and reduced motion**: Passing `NaN`, `-5.0`, or `150.0` to `progress()` must clamp cleanly (`0..=100`) without panicking, and `reduce_motion()` must skip transition durations; pinned in Task 6 (`tests/ui_gallery.rs`).
5. **Centered `Dialog` dismissal & shell compatibility**: Replacing the full-screen opaque dialog with Mochi's centered modal card over `modal_backdrop` must keep Escape and backdrop click closing working for both `ui_gallery` and `shell` (`ShowPalette` / `ShowShortcuts`); pinned in Task 6 (`tests/ui_gallery.rs`) and Task 7 (`cargo test -p typr shell`).

---

### Task 1: Mochi Theme Palette, Radii & Token Accessors

**Files:**
- Modify: `crates/typr/theme.json`
- Modify: `crates/typr/src/ui/foundation/tokens.rs`
- Modify: `crates/typr/tests/ui_theme.rs`
- Verify: `crates/typr/tests/ui_row_fill.rs`, `crates/typr/tests/appearance.rs`

**Interfaces:**
- Consumes: `nsh_base::{theme, tokens_of, Theme}`, `nsh_core::prelude::{AdaptiveColor, Points, Styled, px}`
- Produces:
  - `tokens::radius_card() -> Points` (`8.0` from `"radius-card"`), `tokens::radius_kbd() -> Points` (`4.0` from `"radius-kbd"`), `tokens::modal_max_width() -> Points` (`540.0`), `tokens::reading_max_width() -> Points` (`708.0`), `tokens::sidebar_min_width() -> Points` (`180.0`), `tokens::sidebar_max_width() -> Points` (`360.0`)
  - `tokens::{canvas, modal, modal_backdrop, card_hover, card_border, card_dashed_border, card_dashed_foreground, card_dashed_hover, button_surface, button_hover, button_active, button_border, primary_hover, primary_active, primary_border, inverted, inverted_hover, inverted_active, inverted_foreground, tooltip_surface, tooltip_foreground, destructive_surface, destructive_hover, destructive_active, destructive_border, success_surface, link, tag_surface, tag_hover, tag_foreground, kbd_surface, kbd_border, kbd_foreground, cloze_surface, cloze_hover, progress_track, progress_fill, progress_fill_strong, progress_fill_red, switch_off, switch_on, sidebar_bg, sidebar_foreground, sidebar_hover, sidebar_selected, sidebar_border, input_border_active, input_placeholder, muted} -> AdaptiveColor`
  - Updated `tokens::row_fill(selected: bool) -> AdaptiveColor` returning `sidebar_selected()` when selected and `background()` when unselected.

- [ ] **Step 1: Write failing assertions in `crates/typr/tests/ui_theme.rs`**

Add a `from_json_lenient_has_no_ignored_tokens` test and update `Probe` + `the_radius_is_the_themes` to check `radius=6`, `radius_card=8`, `radius_kbd=4`, zero ignored tokens from `nsh_base::Theme::from_json_lenient(typr::ui::tokens::THEME)`, and resolution of Mochi custom roles (`canvas`, `modal`, `modal-backdrop`, `inverted`, `tag-surface`, `kbd-surface`, `progress-track`, `switch-on`).

- [ ] **Step 2: Run `cargo test -p typr --test ui_theme` to verify failure**

Run: `cargo test -p typr --test ui_theme`
Expected: FAIL (`radius=10` instead of `6`, missing Mochi custom tokens).

- [ ] **Step 3: Populate `crates/typr/theme.json` with Mochi's exact light/dark tokens**

Copy every `cssVars.theme`, `cssVars.light`, and `cssVars.dark` entry from the Phase 1 spec (`radius: "6px"`, `radius-card: "8px"`, `radius-kbd: "4px"`, standard NSH roles, and all custom Mochi roles with exact `rgb(...)`/`rgba(...)`/`#hex` values from `colors.css`).

- [ ] **Step 4: Update `crates/typr/src/ui/foundation/tokens.rs`**

Add typed `AdaptiveColor` accessors for every Mochi role (reading `theme().color("<key>").unwrap_or(...)` with sensible theme fallbacks), add `radius_card()`, `radius_kbd()`, `modal_max_width()`, `reading_max_width()`, `sidebar_min_width()`, `sidebar_max_width()`, and update `row_fill(selected: bool)` to use `sidebar_selected()`.

- [ ] **Step 5: Run `cargo test -p typr --test ui_theme --test ui_row_fill --test appearance` to verify pass**

Run: `cargo test -p typr --test ui_theme --test ui_row_fill --test appearance`
Expected: PASS (all light/dark and token checks pass).

- [ ] **Step 6: Commit**

```bash
git add crates/typr/theme.json crates/typr/src/ui/foundation/tokens.rs crates/typr/tests/ui_theme.rs
git commit -m "feat(ui): adopt mochi light/dark theme tokens and radii"
```

---

### Task 2: Elevation (`BoxShadow`), Mochi Desktop Sizes & Lucide Icon Wrapper

**Files:**
- Create: `crates/typr/src/ui/foundation/elevation.rs`
- Create: `crates/typr/src/ui/foundation/icons.rs`
- Modify: `crates/typr/src/ui/foundation/size.rs`
- Modify: `crates/typr/src/ui/foundation/mod.rs`
- Modify: `crates/typr/tests/ui_size.rs`

**Interfaces:**
- Consumes: `tokens::{radius, radius_kbd}`, `nsh_core::effects::BoxShadow`, `nsh_core::prelude::*`, `nsh_icon::{icon, labeled_icon, Icon}`, `nsh_icon_lucide::Lucide`
- Produces:
  - `elevation::{card, button, inverted_button, popup, tooltip}<S: Styled>(style: S) -> S` (applying light shadow layers + `.dark(|s| s.shadow(dark_layers))`)
  - `size::Size::{Sm, Md, Lg}` with Mochi geometry (`Sm: 24pt, px 8, py 2, radius_kbd()`; `Md: 28pt, px 10, py 4, radius()`; `Lg: 36pt, px 14, py 6, radius()`)
  - `icons::{IconSize::{Sm, Md, Lg}, icon, labeled_icon}` (`Sm = 14.0`, `Md = 16.0`, `Lg = 18.0`, wrapping `nsh_icon::icon` / `nsh_icon::labeled_icon` sized with `.size(px(size.pts()))`).

- [ ] **Step 1: Add elevation and icon size unit/headless tests in `crates/typr/tests/ui_size.rs`**

Keep existing `a_size_sets_the_frame_and_the_text_size_lifts_it` (`Sm < Md < Lg` and `font_scale = 2.0` growth) and add assertions verifying `Size::Sm.min_height().0 == 24.0`, `Size::Md.min_height().0 == 28.0`, `Size::Lg.min_height().0 == 36.0`, `Size::Sm.radius() == tokens::radius_kbd()`, `Size::Md.radius() == tokens::radius()`, and `IconSize::{Sm, Md, Lg}` sizes (`14.0 < 16.0 < 18.0`).

- [ ] **Step 2: Run `cargo test -p typr --test ui_size` to verify failure**

Run: `cargo test -p typr --test ui_size`
Expected: FAIL (`elevation` / `icons` missing and old heights `32.0`/`40.0`).

- [ ] **Step 3: Implement `crates/typr/src/ui/foundation/elevation.rs` and `icons.rs`, update `size.rs` and `mod.rs`**

Implement the 5 Mochi `BoxShadow` helpers in `elevation.rs` using `nsh_core::effects::BoxShadow` with `.shadow(...)` and `.dark(|s| s.shadow(...))`, implement `icons.rs` over `nsh_icon`, update `size.rs` to Mochi's `24 / 28 / 36` tiers and `radius_kbd` / `radius`, and export `pub mod elevation; pub mod icons;` in `foundation/mod.rs`.

- [ ] **Step 4: Run `cargo test -p typr --test ui_size --test tokens` to verify pass**

Run: `cargo test -p typr --test ui_size --test tokens`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/typr/src/ui/foundation/elevation.rs crates/typr/src/ui/foundation/icons.rs crates/typr/src/ui/foundation/size.rs crates/typr/src/ui/foundation/mod.rs crates/typr/tests/ui_size.rs
git commit -m "feat(ui): add mochi elevation shadows, desktop sizes, and icon helper"
```

---

### Task 3: Buttons (`Variant::Inverted`, `IconButton`) & Card Surfaces (`Surface`, `DashedCard`)

**Files:**
- Modify: `crates/typr/src/ui/components/button.rs`
- Modify: `crates/typr/src/ui/components/surface.rs`
- Modify: `crates/typr/tests/ui_button.rs`

**Interfaces:**
- Consumes: `tokens`, `elevation::{button as button_shadow, inverted_button, card as card_shadow}`, `icons::{icon, IconSize}`, `motion::{INSTANT, FAST, PRESS_SCALE, PRESS_SCALE_ICON}`, `size::Size`
- Produces:
  - `button::Variant::{Primary, Default, Inverted, Ghost, Destructive}`
  - `button::{IconButton, IconButtonProps, icon_button}` (`icon: Prop<SharedString>`, `accessible: Prop<SharedString>`, `variant: Prop<Variant>`, `size: Prop<Size>`, `disabled: Prop<bool>`, `pending: Prop<bool>`, `on_press`)
  - `surface::{Surface, surface}` (Mochi `card-box`: `tokens::card`, `tokens::radius_card`, `border_1` + `border_b(px(2.0))` in `tokens::card_border`, `elevation::card`)
  - `surface::{DashedCard, DashedCardProps, DashedCardEvent, dashed_card}` (`label: Prop<SharedString>`, `icon: Prop<Option<SharedString>>`, `disabled: Prop<bool>`, `on_press`; `border_2().border_dashed().border_color(tokens::card_dashed_border)` + `tokens::card_dashed_hover` hover wash).

- [ ] **Step 1: Add failing tests for `Variant::Inverted`, `IconButton`, and `DashedCard` in `crates/typr/tests/ui_button.rs`**

Add headless tests verifying:
1. `Variant::Inverted` renders, fires `on_press`, and has distinct rest/hover/press fills in unit tests (`every_variant_paints_a_different_fill_in_each_state`).
2. `icon_button().icon(Lucide::Plus).accessible("Add card")` exposes `role:button[Add card]`, fires `on_press` when enabled, and refuses `on_press` when `disabled(true)` or `pending(true)`.
3. `dashed_card().label("New card")` exposes `role:button[New card]` and fires `on_press`.

- [ ] **Step 2: Run `cargo test -p typr --test ui_button` to verify failure**

Run: `cargo test -p typr --test ui_button`
Expected: FAIL (`Variant::Inverted`, `icon_button`, `dashed_card` do not exist).

- [ ] **Step 3: Implement `button.rs` and `surface.rs`**

Update `button.rs` with Mochi's exact `Variant` colors/borders/2px bottom lip on `Default`/shadows (`Primary`, `Default`, `Inverted`, `Destructive` soft red tint, `Ghost` borderless), add `IconButton`, and update `surface.rs` with Mochi's `Surface` (`card-box`) + `DashedCard` (`new-card`). Keep `Tile` working for `pages/grid.rs`.

- [ ] **Step 4: Run `cargo test -p typr --lib ui::components::button` and `cargo test -p typr --test ui_button --test tokens`**

Run: `cargo test -p typr --lib ui::components::button && cargo test -p typr --test ui_button --test tokens`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/typr/src/ui/components/button.rs crates/typr/src/ui/components/surface.rs crates/typr/tests/ui_button.rs
git commit -m "feat(ui): style mochi buttons, icon button, card box, and dashed card"
```

---

### Task 4: Form & Selection Controls (`Input`, `Switch`, `Checkbox`, `Toggle`, `Tabs`)

**Files:**
- Modify: `crates/typr/src/ui/components/input.rs`
- Modify: `crates/typr/src/ui/components/switch.rs`
- Modify: `crates/typr/src/ui/components/checkbox.rs`
- Modify: `crates/typr/src/ui/components/toggle.rs`
- Modify: `crates/typr/src/ui/components/tabs.rs`
- Verify: `crates/typr/tests/ui_input.rs`, `crates/typr/tests/ui_switch.rs`, `crates/typr/tests/ui_toggle.rs`, `crates/typr/tests/ui_tabs.rs`

**Interfaces:**
- Consumes: `tokens::{input, border, input_border_active, input_placeholder, switch_off, switch_on, button_surface, button_border, primary, primary_border, primary_foreground, muted, card, foreground, muted_foreground, radius, radius_kbd}`, `elevation::button as button_shadow`, `icons::{icon, IconSize}`, `motion::{INSTANT, BASE, PRESS_SCALE}`
- Produces: Same public component signatures (`input`, `switch`, `checkbox`, `toggle`, `toggle_group`, `tabs`, `tab`) restyled to Mochi's exact dimensions and colors:
  - `Input`: `tokens::input` recessed fill, `tokens::input_placeholder`, focus border `tokens::input_border_active`.
  - `Switch`: `28×16pt` track (`p 2pt`, `tokens::switch_off` -> `tokens::switch_on`), `12pt` white thumb (`tokens::primary_foreground`), `translate_x(px(12.0))` on `motion::BASE` (instant when `reduce_motion()`).
  - `Checkbox`: `16×16` box, `tokens::radius_kbd`, `tokens::button_surface` + `tokens::button_border`, `tokens::primary` + `tokens::primary_border` + `Lucide::Check` (`IconSize::Sm`, `tokens::primary_foreground`) visible when checked.
  - `Toggle` / `ToggleGroup` & `Tabs` / `Tab`: `tokens::muted` track, `tokens::card` + `tokens::button_border` + `elevation::button` active segment/pill.

- [ ] **Step 1: Add a checked-indicator visibility check in `crates/typr/tests/ui_switch.rs`**

Verify `checkbox` toggles cleanly and `switch` / `checkbox` preserve accessibility roles and reduced-motion behavior.

- [ ] **Step 2: Restyle `input.rs`, `switch.rs`, `checkbox.rs`, `toggle.rs`, and `tabs.rs`**

Apply Mochi's styles cleanly without changing public props/events or `nsh_base` behavior bindings.

- [ ] **Step 3: Run all form control tests**

Run: `cargo test -p typr --test ui_input --test ui_switch --test ui_toggle --test ui_tabs --test tokens`
Expected: PASS.

- [ ] **Step 4: Commit**

```bash
git add crates/typr/src/ui/components/input.rs crates/typr/src/ui/components/switch.rs crates/typr/src/ui/components/checkbox.rs crates/typr/src/ui/components/toggle.rs crates/typr/src/ui/components/tabs.rs crates/typr/tests/ui_switch.rs
git commit -m "feat(ui): restyle input, switch, checkbox, toggle, and tabs to match mochi"
```

---

### Task 5: Status, Separator & Navigation Rows (`Badge`, `Keycap`, `Separator`, `ListRow`, `Tree` Badge Slot)

**Files:**
- Modify: `crates/typr/src/ui/components/status.rs`
- Create: `crates/typr/src/ui/components/separator.rs`
- Modify: `crates/typr/src/ui/components/rows.rs`
- Modify: `crates/typr/src/ui/components/tree.rs`
- Modify: `crates/typr/src/ui/components/mod.rs`
- Modify: `crates/typr/tests/ui_tree.rs`

**Interfaces:**
- Consumes: `tokens::{tag_surface, tag_foreground, kbd_surface, kbd_border, kbd_foreground, sidebar_hover, sidebar_selected, border, sidebar_border, radius, radius_kbd, muted_foreground, foreground}`, `icons::{icon, IconSize}`
- Produces:
  - `status::Badge`: borderless pill (`rounded_full`, `px_2`, `py(px(1.0))`, `tokens::tag_surface`, `tokens::tag_foreground`)
  - `status::Keycap`: tactile cap (`tokens::radius_kbd`, `tokens::kbd_surface`, `border_1` + `border_b(px(2.0))` in `tokens::kbd_border`, `tokens::kbd_foreground`)
  - `separator::{Separator, SeparatorProps, Orientation::{Horizontal, Vertical}, separator}` (`1pt` hairline using `tokens::border`, optional `subtle` / `sidebar` border)
  - `rows::ListRow`: Mochi `sidebar_hover` / `sidebar_selected` washes (`tokens::radius`)
  - `tree::TreeItemData::badge(mut self, badge: impl Into<SharedString>) -> Self` (`pub badge: Option<SharedString>`) rendering right-aligned muted count text in `tree::row(...)`.

- [ ] **Step 1: Add a failing test in `crates/typr/tests/ui_tree.rs` for `TreeItemData::badge`**

Add `a_tree_row_renders_its_optional_badge` rendering a `TreeItemData::new("due", "Due today").badge("4")` and asserting `"4"` appears on screen without altering existing items that omit `.badge(...)`.

- [ ] **Step 2: Run `cargo test -p typr --test ui_tree` to verify failure**

Run: `cargo test -p typr --test ui_tree`
Expected: FAIL (`no method named badge on TreeItemData`).

- [ ] **Step 3: Implement `status.rs`, `separator.rs`, `rows.rs`, `tree.rs`, and export `separator` in `components/mod.rs`**

Implement Mochi pill `Badge`, tactile `Keycap`, `Separator`, updated `ListRow`, and `TreeItemData.badge` + right-aligned rendering inside `tree::row`.

- [ ] **Step 4: Run `cargo test -p typr --test ui_tree --test ui_rows --test ui_row_fill --test tokens`**

Run: `cargo test -p typr --test ui_tree --test ui_rows --test ui_row_fill --test tokens`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/typr/src/ui/components/status.rs crates/typr/src/ui/components/separator.rs crates/typr/src/ui/components/rows.rs crates/typr/src/ui/components/tree.rs crates/typr/src/ui/components/mod.rs crates/typr/tests/ui_tree.rs
git commit -m "feat(ui): style badge, keycap, rows, tree badge slot, and add separator"
```

---

### Task 6: Overlays & New Mochi Primitives (`Dialog`, `Menu`, `Popover`, `Select`, `Progress`, `Tooltip`)

**Files:**
- Modify: `crates/typr/src/ui/components/dialog.rs`
- Modify: `crates/typr/src/ui/components/menu.rs`
- Modify: `crates/typr/src/ui/components/popover.rs`
- Modify: `crates/typr/src/ui/components/select.rs`
- Create: `crates/typr/src/ui/components/progress.rs`
- Create: `crates/typr/src/ui/components/tooltip.rs`
- Modify: `crates/typr/src/ui/components/mod.rs`
- Verify: `crates/typr/tests/ui_select.rs`, `crates/typr/tests/shell.rs`

**Interfaces:**
- Consumes: `nsh_base::{dialog, menu, popover, select, progress, tooltip}`, `tokens::{modal, modal_backdrop, modal_max_width, card_border, popover, tooltip_surface, tooltip_foreground, progress_track, progress_fill, progress_fill_strong, progress_fill_red, radius, radius_card, radius_kbd}`, `elevation::{popup, tooltip}`, `status::keycap`, `motion::{FAST, INSTANT, ENTER_SCALE}`
- Produces:
  - `dialog::dialog(open: Signal<bool>, content: impl Fn() -> V + 'static) -> impl IntoElement` and `dialog::dialog_sized(open: Signal<bool>, max_width: Points, content: impl Fn() -> V + 'static) -> impl IntoElement` (centered modal card over `tokens::modal_backdrop` with `tokens::modal`, `tokens::radius_card`, `tokens::card_border`, `elevation::popup`, and `pt_12()` title-bar clearance)
  - `progress::{Progress, ProgressProps, ProgressTone::{Muted, Strong, Danger}, progress}` wrapping `nsh_base::progress` (`h(px(6.0))`, `rounded_full`, `track_style`, `indicator_style`, `FAST` transition skipped when `reduce_motion()`)
  - `tooltip::{Tooltip, TooltipProps, tooltip}` wrapping `nsh_base::tooltip` (`tokens::tooltip_surface`, `tokens::tooltip_foreground`, `tokens::radius_kbd`, `elevation::tooltip`, optional `chord: Prop<Option<SharedString>>` rendered as `Keycap`).

- [ ] **Step 1: Add `Progress` and `Tooltip` unit/headless assertions to `crates/typr/tests/ui_gallery.rs` (or `ui_select.rs` / `ui_gallery.rs`)**

Verify `Progress` clamps `NaN`, `-5.0`, and `150.0` (`AccessibilityValue.now` is `0.0`..`100.0`), renders all three `ProgressTone`s, `Tooltip` compiles with `.tooltip(tooltip().label("Hint").chord("⌘K"))`, and centered `Dialog` opens/closes via both button and `Escape`.

- [ ] **Step 2: Run `cargo test -p typr --test ui_gallery` to verify failure**

Run: `cargo test -p typr --test ui_gallery`
Expected: FAIL (`progress` / `tooltip` / `dialog_sized` missing).

- [ ] **Step 3: Implement `dialog.rs`, `menu.rs`, `popover.rs`, `select.rs`, `progress.rs`, `tooltip.rs`, and update `components/mod.rs`**

Style `dialog.rs` as Mochi's centered modal over `modal_backdrop` while preserving `base_dialog().on_cancel(move || open.set(false))`, share `elevation::popup` + `tokens::card_border` across `menu.rs`, `popover.rs`, `select.rs`, and implement `progress.rs` and `tooltip.rs` over their `nsh_base` primitives.

- [ ] **Step 4: Run `cargo test -p typr --test ui_gallery --test ui_select --test shell --test tokens`**

Run: `cargo test -p typr --test ui_gallery --test ui_select --test shell --test tokens`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/typr/src/ui/components/dialog.rs crates/typr/src/ui/components/menu.rs crates/typr/src/ui/components/popover.rs crates/typr/src/ui/components/select.rs crates/typr/src/ui/components/progress.rs crates/typr/src/ui/components/tooltip.rs crates/typr/src/ui/components/mod.rs crates/typr/tests/ui_gallery.rs
git commit -m "feat(ui): center mochi dialogs, style popups, and add progress and tooltip"
```

---

### Task 7: UI Gallery Expansion, Motion Inventory & Full Verification

**Files:**
- Modify: `crates/typr/tests/ui_gallery.rs`
- Modify: `DESIGN.md`

**Interfaces:**
- Consumes: All Phase 1 `ui/foundation/*` and `ui/components/*` primitives.
- Produces: Complete `ui_gallery` interactive coverage + updated `DESIGN.md` motion inventory + verified Light/Dark macOS visual pass.

- [ ] **Step 1: Ensure `crates/typr/tests/ui_gallery.rs` renders and exercises every Phase 1 control**

Verify `Gallery` includes `Variant::Inverted`, `IconButton`, `DashedCard`, `Keycap`, `Badge`, `Separator`, `Progress` (determinate + `NaN` + clamped `>100` + `Danger`/`Strong`), `Tooltip` trigger, `Tree` with badge, and centered `Dialog` (Escape + button close).

- [ ] **Step 2: Update `DESIGN.md` Motion Inventory**

Document `Progress` indicator width transition (`FAST`, instant under reduced motion), `Tooltip` entrance/exit (`INSTANT`, instant under reduced motion), and `Dialog` centered entrance (`FAST` / `ENTER_SCALE`, instant under reduced motion).

- [ ] **Step 3: Run full verification suite**

Run:
1. `cargo test --workspace`
2. `bash scripts/check-tokens.sh`
3. `nsh check`
4. `nsh test`
5. `nsh test --target macos desktop.test.tsx` (and launch `nsh run` briefly or inspect Light/Dark rendering on macOS host to check Phase 1 components visually)
Expected: All 483+ workspace tests, `nsh check`, `nsh test`, and `scripts/check-tokens.sh` pass with 0 failures or warnings.

- [ ] **Step 4: Commit**

```bash
git add crates/typr/tests/ui_gallery.rs DESIGN.md
git commit -m "test(ui): expand gallery coverage and update phase 1 motion inventory"
```

---

## Self-Review

1. **Spec coverage**: Every requirement in `docs/specs/2026-12-06-mochi-ui-phase-1-foundations-design.md` maps directly to a task:
   - `theme.json` + `tokens.rs` -> Task 1
   - `elevation.rs`, `size.rs`, `icons.rs` -> Task 2
   - `button.rs` (`Inverted`, `IconButton`, `Tile`), `surface.rs` (`Surface`, `DashedCard`) -> Task 3
   - `input.rs`, `switch.rs`, `checkbox.rs`, `toggle.rs`, `tabs.rs` -> Task 4
   - `status.rs` (`Badge`, `Keycap`, `Empty`), `separator.rs`, `rows.rs`, `tree.rs` (`badge` slot) -> Task 5
   - `dialog.rs` (centered modal over backdrop), `menu.rs`, `popover.rs`, `select.rs`, `progress.rs`, `tooltip.rs` -> Task 6
   - `ui_gallery.rs`, `DESIGN.md`, full workspace + NSH verification -> Task 7
2. **Step scan**: Each step names exact files, symbols, values, and runnable checks.
3. **Type consistency**: `tokens::*`, `elevation::*`, `icons::IconSize`, `Variant::Inverted`, `IconButton`, `DashedCard`, `Separator`, `TreeItemData::badge`, `ProgressTone`, `Tooltip` signatures match across Tasks 1–7.
4. **Review Focus**: All 5 failure modes (`theme.json` parse check, `row_fill`, `IconButton` a11y/disabled, `Progress` clamping + reduced motion, centered `Dialog` Escape/shell) have explicit tests in Tasks 1, 3, and 6.
5. **Proportion**: Concise task specs (~240 lines total) without transcripted implementation bodies.
