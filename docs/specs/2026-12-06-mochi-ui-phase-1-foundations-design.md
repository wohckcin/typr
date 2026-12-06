# Mochi UI — Phase 1: Visual Foundations and `ui` Kit

Date: 2026-12-06 · Status: accepted

## Intent and Roadmap Context

Pixel-copy `/Applications/Mochi.app` (v26.11.6) across `typr` while preserving `typr`'s pure-Rust Native Shell (NSH) architecture, local-first SQLite backend (`crates/typr-core`), and token/appearance guardrails (`tests/tokens.rs`, `tests/appearance.rs`).

Because replicating Mochi's entire interface spans several independent areas, the overhaul is split into seven phases designed and delivered one at a time:

1. **Visual Foundations & `ui` Kit** *(this document)* — Mochi's light/dark token palette, multi-layer shadows, desktop control geometry, and styled `src/ui/` component kit.
2. **Shell, Collapsible Sidebar & Jump-to Palette** — Resizable/collapsible sidebar, search trigger, nested Decks with due counts, Tags & Views sections, utility/account placeholder footer, and Mochi's Jump-to modal.
3. **Deck Workspace & View Modes** — Breadcrumbs, editable deck header, toolbar, stacked child-deck tiles, dashed "+ New card" tile, and deck views (`Grid`, `List`, `Column`, `Notebook`, `Table`).
4. **Review / Study Experience** — Dimmed review canvas, centered floating card, top progress bar & counter, side/cloze/diagram reveals without layout shift, bottom grade bar with keycaps, and Review Done screen.
5. **Card Editor (Modal & Inline)** — Floating card-editor modal with expand-to-fullscreen, `---` side layout, template fields, diagram editor, and card info/backlinks.
6. **Dashboard & Activity Heatmap** — Today's stats, year review heatmap, and deck progress overview driven by `review_log`.
7. **Settings Modal, Trash & Final Pixel Audit** — Two-pane Mochi settings modal exposing all `typr-core` settings, Mochi-styled Trash, and a full light/dark pixel pass.

Two cross-phase decisions agreed with the user:
- **Cloud / account chrome**: keep cloud/account/sync UI as visual placeholders for now so `typr` runs locally with Mochi's full visual layout.
- **Icons**: use `nsh-icon-lucide` (`Lucide::*`) icons rather than porting Mochi's Eva SVG assets, so the app builds and runs locally right away.

## Goals, Non-Goals, and Anti-Goals

### Goals
- Replace shadcn's neutral palette in [theme.json](file:///Users/nick/Developer/personal/typr/crates/typr/theme.json) and [tokens.rs](file:///Users/nick/Developer/personal/typr/crates/typr/src/ui/foundation/tokens.rs) with Mochi's exact light and dark colors extracted from `Mochi.app/Contents/Resources/app.asar` (`target/styles/colors.css`).
- Add Mochi's multi-layer `BoxShadow` presets in `crates/typr/src/ui/foundation/elevation.rs` (elevated card box, tactile button, inverted CTA, modal/menu popup).
- Align control sizes in [size.rs](file:///Users/nick/Developer/personal/typr/crates/typr/src/ui/foundation/size.rs) to Mochi's desktop geometry (`24pt` / `28pt` / `36pt` heights, `4pt` / `6pt` radii, `12pt` / `14pt` / `16pt` type).
- Restyle every existing control in `crates/typr/src/ui/components/` (`button`, `surface`, `input`, `status`, `switch`, `checkbox`, `dialog`, `menu`, `popover`, `select`, `tabs`, `toggle`, `rows`, `tree`, `table`, `toast`) to match Mochi's appearance.
- Add the missing `ui` primitives needed across Phases 2–7: `progress` (over `nsh_base::progress`), `tooltip` (over `nsh_base::tooltip`), `separator`, `icon_button`, `dashed_card`, and `ui::icon` (over `nsh_icon` + `Lucide`).
- Expand `ui_gallery.rs` and `ui_theme.rs` to verify every primitive, token, and motion line, and update `DESIGN.md` with the new motion inventory.

### Non-Goals
- Re-laying out feature pages (`sidebar.rs`, `grid.rs`, `study.rs`, `editor/`, `settings.rs`, `trash.rs`) — those are Phases 2–7. Existing screens will inherit the updated `ui` controls and tokens automatically without structural page rewrites here.
- Porting Mochi's Eva-style `.svg` files or custom fonts.
- Modifying `crates/typr-core`.

### Anti-Goals
- Breaking [check-tokens.sh](file:///Users/nick/Developer/personal/typr/scripts/check-tokens.sh) or `tests/tokens.rs`: no `px(...)`, `rgb(...)`, `hsla(...)`, or direct `nsh_base::*` controls in `pages/` or `components/`; no `on_key_with` or `.role(...)` inside `src/ui/`.
- Re-implementing `nsh_base` behavior (focus, roving selection, dismissal, ARIA roles) from raw `view()`s.
- Regressing `tests/appearance.rs` (light and dark colors must remain distinct where tested, and font sizes/weights must stay identical across appearances) or reduced-motion behavior.

## Constraints

- Pure Rust NSH (`nsh-core 0.8.0`, `nsh-base 0.8.0`, `nsh-icon 0.2.3`, `nsh-icon-lucide`).
- `crates/typr/theme.json` must parse cleanly through `nsh_base::Theme::from_json_lenient` with **zero** ignored entries.
- All workspace tests (`cargo test --workspace`), `nsh check`, and `nsh test` must pass (updating existing `ui_*` assertions only where they intentionally asserted old shadcn defaults, such as `radius=10` in `tests/ui_theme.rs` or old `Variant` fill mappings in `ui/components/button.rs` unit tests).

## Approaches Considered

1. **Approach A — Full Mochi Token System + Complete `ui` Kit + Mochi SVG Icons**
   - Port Mochi's Eva SVG set alongside tokens, shadows, and `ui` controls.
   - *Trade-off*: slows down getting the app running locally in Phase 1 due to extracting and normalizing dozens of SVGs.
2. **Approach B — Full Mochi Token System + Complete `ui` Kit + Lucide Icons *(chosen by user)***
   - Establish Mochi's exact light/dark color tokens, shadows, radii, geometry, and full `ui` component kit in Phase 1, using `nsh-icon-lucide` (`Lucide::*`) via a central `ui::icon` helper.
   - *Trade-off*: icons follow Lucide's stroke style instead of Mochi's Eva style for now, while every surface, button, border, shadow, radius, and overlay matches Mochi pixel-for-pixel and builds cleanly right away.
3. **Approach C — Theme Tokens Only, Restyle Controls Per Phase *(rejected)***
   - Only update `theme.json` and `tokens.rs` now; defer shadows, button variants, modal backdrops, keycaps, and new primitives to Phases 2–7.
   - *Trade-off*: leaves `typr` looking half-shadcn / half-Mochi across phases and forces repeated churn through `src/ui/`.

## Design Details

### 1. Theme Tokens (`crates/typr/theme.json` & `src/ui/foundation/tokens.rs`)

Mochi's `colors.css` uses crisp neutral grays (`#ffffff` / `#f7f7f7` in light; `#2e2f31` / `#242426` in dark), `#2c7ff6` blue primary actions, subtle translucent borders, and distinct surface vs. canvas contrast.

#### Radius & Geometry Tokens (`cssVars.theme`)
| Token | Value | Purpose |
|---|---|---|
| `radius` | `6px` | Standard control, button, input, menu, popover, and sidebar row radius |
| `radius-card` | `8px` | Flashcard tile and review card box radius (`card-box`, `new-card`) |
| `radius-kbd` | `4px` | Keycap and tooltip badge radius (`kbd2`) |

#### Standard NSH Theme Roles (`cssVars.light` / `cssVars.dark`)
| Token | Light | Dark | Mochi Source |
|---|---|---|---|
| `background` | `rgb(255, 255, 255)` | `rgb(46, 47, 49)` | `--mochi----background-color` |
| `foreground` | `rgba(51, 51, 51, 1)` | `rgba(255, 255, 255, 0.9)` | `--mochi----text-color` |
| `card` | `rgb(255, 255, 255)` | `rgb(46, 47, 49)` | `--mochi--card-box--background` |
| `card-foreground` | `rgba(51, 51, 51, 1)` | `rgba(255, 255, 255, 0.9)` | `--mochi--card-box--color` |
| `popover` | `rgb(255, 255, 255)` | `rgb(46, 47, 49)` | `--mochi--menu--background` |
| `popover-foreground` | `rgba(51, 51, 51, 1)` | `rgba(255, 255, 255, 0.85)` | `--mochi--menu-item--foreground` |
| `primary` | `rgb(44, 127, 246)` | `rgb(44, 127, 246)` | `--mochi--blue-button--background` |
| `primary-foreground` | `rgb(255, 255, 255)` | `rgba(255, 255, 255, 0.9)` | `--mochi--blue-button--color` |
| `secondary` | `rgb(247, 247, 247)` | `rgb(36, 36, 38)` | `--mochi--box-select--background` |
| `secondary-foreground` | `rgba(51, 51, 51, 1)` | `rgba(255, 255, 255, 0.9)` | `--mochi--button--color` |
| `muted` | `rgba(51, 51, 51, 0.06)` | `rgba(255, 255, 255, 0.06)` | Track / chip fill |
| `muted-foreground` | `rgba(51, 51, 51, 0.6)` | `rgba(255, 255, 255, 0.6)` | `--mochi----hint-text` |
| `accent` | `rgba(51, 51, 51, 0.06)` | `rgba(83, 83, 84, 0.25)` | Hover / selection wash |
| `accent-foreground` | `rgba(51, 51, 51, 1)` | `rgba(255, 255, 255, 0.9)` | `--mochi--side-bar-item-selected--foreground` |
| `destructive` | `rgba(205, 39, 2, 1)` | `rgb(229, 80, 68)` | `--mochi--red-button--color` |
| `border` | `rgb(222, 226, 228)` | `rgba(255, 255, 255, 0.08)` | `--mochi--card--border-color` / subtle divider |
| `input` | `rgba(242, 241, 238, 0.6)` | `rgba(15, 15, 15, 0.3)` | `--mochi--input--background` |
| `ring` | `rgba(58, 151, 212, 0.5)` | `rgba(58, 151, 212, 0.5)` | `--mochi----focus-box-shadow` |
| `sidebar` | `rgb(247, 247, 247)` | `rgb(36, 36, 38)` | `--mochi--side-bar--background` |
| `sidebar-foreground` | `rgba(51, 51, 51, 1)` | `rgba(255, 255, 255, 0.6)` | `--mochi--side-bar--foreground` |
| `sidebar-accent` | `rgba(51, 51, 51, 0.06)` | `rgba(83, 83, 84, 0.2)` | `--mochi--side-bar-item-selected--background` |
| `sidebar-accent-foreground` | `rgba(51, 51, 51, 1)` | `rgba(255, 255, 255, 0.9)` | `--mochi--side-bar-item-selected--foreground` |
| `sidebar-border` | `rgba(51, 51, 51, 0.1)` | `rgba(202, 204, 206, 0.2)` | `--mochi--side-bar-line--color` |

#### Custom Mochi Tokens (`cssVars.light` / `cssVars.dark` + `tokens.rs` accessors)
| Token | Light | Dark | Purpose |
|---|---|---|---|
| `canvas` | `rgb(247, 247, 247)` | `rgb(36, 36, 38)` | Recessed workspace / sidebar canvas |
| `modal` | `rgb(255, 255, 255)` | `rgb(42, 43, 45)` | Modal dialog surface |
| `modal-backdrop` | `rgba(0, 0, 0, 0.25)` | `rgba(0, 0, 0, 0.4)` | Translucent modal backdrop mask |
| `review-backdrop` | `rgb(247, 247, 247)` | `rgb(36, 36, 38)` | Dimmed study canvas |
| `card-hover` | `rgb(250, 250, 250)` | `rgb(48, 49, 51)` | Hovered card surface |
| `card-border` | `rgb(222, 226, 228)` | `rgba(255, 255, 255, 0.04)` | Card border & 2px bottom lip |
| `card-dashed-border` | `rgba(51, 51, 51, 0.15)` | `rgba(255, 255, 255, 0.1)` | Dashed `+ New card` border |
| `card-dashed-foreground` | `rgba(51, 51, 51, 0.35)` | `rgba(255, 255, 255, 0.3)` | Dashed `+ New card` label/icon |
| `card-dashed-hover` | `rgba(51, 51, 51, 0.02)` | `rgba(255, 255, 255, 0.02)` | Dashed `+ New card` hover wash |
| `button-surface` | `rgb(255, 255, 255)` | `rgb(60, 61, 63)` | Elevated `Default` button fill |
| `button-hover` | `rgb(239, 239, 239)` | `rgb(68, 69, 71)` | `Default` button hover fill |
| `button-active` | `rgb(223, 223, 223)` | `rgb(120, 123, 123)` | `Default` button pressed fill |
| `button-border` | `rgb(222, 226, 228)` | `rgb(80, 80, 80)` | `Default` button border & bottom lip |
| `primary-hover` | `rgb(74, 145, 246)` | `rgb(74, 145, 246)` | Blue CTA hover |
| `primary-active` | `rgb(24, 107, 246)` | `rgb(24, 67, 186)` | Blue CTA pressed |
| `primary-border` | `rgb(24, 107, 226)` | `rgb(79, 142, 255)` | Blue CTA border |
| `inverted` | `rgba(51, 51, 51, 0.9)` | `rgba(255, 255, 255, 0.9)` | Inverted CTA & tooltip fill |
| `inverted-hover` | `rgba(51, 51, 51, 0.85)` | `rgba(255, 255, 255, 0.85)` | Inverted hover |
| `inverted-active` | `rgba(51, 51, 51, 1)` | `rgba(255, 255, 255, 1)` | Inverted pressed |
| `inverted-foreground` | `rgb(255, 255, 255)` | `rgb(46, 47, 49)` | Text/icons on inverted CTA |
| `tooltip-surface` | `rgb(15, 15, 15)` | `rgb(46, 47, 49)` | Tooltip bubble fill |
| `tooltip-foreground` | `rgba(255, 255, 255, 0.9)` | `rgba(255, 255, 255, 0.9)` | Tooltip bubble text |
| `destructive-surface` | `rgba(205, 39, 2, 0.1)` | `rgba(229, 80, 68, 0.05)` | Soft red button fill |
| `destructive-hover` | `rgba(205, 39, 2, 0.15)` | `rgba(229, 80, 68, 0.1)` | Soft red button hover |
| `destructive-active` | `rgba(205, 39, 2, 0.2)` | `rgba(229, 80, 68, 0.15)` | Soft red button pressed |
| `destructive-border` | `rgba(205, 39, 2, 0.5)` | `rgba(229, 80, 68, 0.4)` | Soft red button border |
| `success` | `#1a7f37` | `#57ab5a` | Open status dot / success text |
| `success-surface` | `rgba(161, 204, 101, 0.2)` | `rgba(161, 204, 101, 0.2)` | Soft green highlight |
| `link` | `#3182bd` | `#54bbec` | Inline & tag links |
| `tag-surface` | `rgba(51, 51, 51, 0.06)` | `rgba(255, 255, 255, 0.08)` | Tag pill background |
| `tag-hover` | `rgba(51, 51, 51, 0.1)` | `rgba(255, 255, 255, 0.1)` | Tag pill hover |
| `tag-foreground` | `rgba(51, 51, 51, 0.5)` | `rgba(255, 255, 255, 0.5)` | Tag pill text (`--mochi--tag--foreground-bright`) |
| `kbd-surface` | `rgba(0, 0, 0, 0.04)` | `rgba(0, 0, 0, 0.3)` | Keycap fill (`--mochi--kbd2--background-color`) |
| `kbd-border` | `rgba(0, 0, 0, 0.08)` | `rgba(0, 0, 0, 0.5)` | Keycap border & bottom lip |
| `kbd-foreground` | `rgba(51, 51, 51, 0.65)` | `rgba(255, 255, 255, 0.7)` | Keycap label |
| `cloze-surface` | `rgba(51, 51, 51, 0.09)` | `rgba(255, 255, 255, 0.1)` | Cloze mask pill |
| `cloze-hover` | `rgba(51, 51, 51, 0.14)` | `rgba(255, 255, 255, 0.14)` | Cloze mask hover |
| `progress-track` | `rgba(51, 51, 51, 0.1)` | `rgba(255, 255, 255, 0.05)` | Progress bar track |
| `progress-fill` | `rgb(200, 200, 200)` | `rgb(87, 87, 89)` | Muted progress fill |
| `progress-fill-strong` | `rgba(51, 51, 51, 0.8)` | `rgba(255, 255, 255, 0.8)` | Strong progress fill |
| `progress-fill-red` | `rgb(209, 179, 173)` | `rgb(85, 58, 58)` | Danger / overdue progress fill |
| `switch-off` | `rgba(135, 131, 120, 0.3)` | `rgba(202, 204, 206, 0.25)` | Switch track off |
| `switch-on` | `rgb(58, 151, 212)` | `rgb(58, 151, 212)` | Switch track on |
| `sidebar-hover` | `rgba(51, 51, 51, 0.03)` | `rgba(83, 83, 84, 0.12)` | Sidebar item hover (dark lowered from Mochi's 0.2, which equals `sidebar-selected` and hid the hover/selected difference) |
| `sidebar-selected` | `rgba(51, 51, 51, 0.06)` | `rgba(83, 83, 84, 0.2)` | Sidebar item selected |
| `input-border-active` | `rgba(51, 51, 51, 0.2)` | `rgba(255, 255, 255, 0.3)` | Active input border |
| `input-placeholder` | `rgba(51, 51, 51, 0.35)` | `rgba(255, 255, 255, 0.35)` | Input placeholder text |

*(Every role exposes a typed accessor in `tokens.rs`, e.g., `tokens::canvas()`, `tokens::modal()`, `tokens::radius_card()`, `tokens::radius_kbd()`, falling back cleanly if a token were ever absent.)*

### 2. Elevation (`crates/typr/src/ui/foundation/elevation.rs`)

Because `nsh_core::effects::BoxShadow` takes concrete `Color` layers (not `AdaptiveColor`), `elevation.rs` provides helper functions that read `color_scheme()` (or resolve an `AdaptiveColor` via `color(...)`) inside `.shadow(move || ...)` closures so shadows repaint automatically across Light and Dark:
- `card()` — `0 7px 14px rgba(60,66,87,0.06), 0 3px 6px rgba(0,0,0,0.06)` (Light) / `0 7px 14px rgba(0,0,0,0.12), 0 3px 6px rgba(0,0,0,0.12)` (Dark).
- `button()` — subtle inset hairline + `0 1px 2px rgba(15,15,15,0.1)` (Light) / `0 1px 1px rgba(0,0,0,0.12), 0 2px 5px rgba(0,0,0,0.2)` (Dark).
- `inverted_button()` — crisp `0 1px 1px rgba(0,0,0,0.12), 0 2px 5px rgba(60,66,87,0.12)` (Light) / deeper shadow (Dark).
- `popup()` — `0 5px 10px rgba(15,15,15,0.1), 0 15px 40px rgba(15,15,15,0.2)` (Light) / `0 5px 10px rgba(15,15,15,0.2), 0 15px 40px rgba(15,15,15,0.4)` (Dark).
- `tooltip()` — `0 1px 4px rgba(0,0,0,0.3)` (Light) / `0 4px 12px -2px rgba(0,0,0,0.08)` + subtle inset rim (Dark).

### 3. Sizes & Icons (`size.rs` & `icons.rs`)

- **`size.rs`**: Keep `Size::{Sm, Md, Lg}` with Mochi's desktop metrics:
  - `Sm`: min height `24pt`, `pad_x 8pt`, `pad_y 2pt`, radius `tokens::radius_kbd()` (`4pt`), `text_xs`
  - `Md` (default): min height `28pt`, `pad_x 10pt`, `pad_y 4pt`, radius `tokens::radius()` (`6pt`), `text_sm`
  - `Lg`: min height `36pt`, `pad_x 14pt`, `pad_y 6pt`, radius `tokens::radius()` (`6pt`), `text_base`
  *(Strictly `Sm < Md < Lg` and `min_h` grows when `font_scale` increases, preserving `tests/ui_size.rs`.)*
- **`icons.rs`**: Thin wrapper over `nsh_icon` and `nsh_icon_lucide::Lucide` with `IconSize::{Sm (14pt), Md (16pt), Lg (18pt)}` and `ui::icons::icon(glyph, size)` so screens never write raw `px(...)` on SVGs.

### 4. Styled Components (`crates/typr/src/ui/components/`)

- **`button.rs`**:
  - Add `Variant::Inverted` alongside `Primary`, `Default`, `Ghost`, `Destructive`.
  - Style per Mochi:
    - `Primary`: `primary` -> `primary_hover` -> `primary_active`, `primary_border`, `primary_foreground`, `elevation::button()`.
    - `Default`: `button_surface` -> `button_hover` -> `button_active`, `border_1` + `border_b(px(2.0))` in `button_border`, `foreground`, `elevation::button()`.
    - `Inverted`: `inverted` -> `inverted_hover` -> `inverted_active`, `inverted_foreground`, `elevation::inverted_button()`.
    - `Destructive`: Mochi soft-red treatment (`destructive_surface` -> `destructive_hover` -> `destructive_active`, `destructive_border`, `destructive` text).
    - `Ghost`: transparent -> `sidebar_hover` -> `sidebar_selected`, borderless.
  - Add `IconButton` (square compact target, required `accessible` label, `PRESS_SCALE_ICON`).
  - Keep `Tile` for card grid presses.
- **`surface.rs`**:
  - `Surface`: Mochi's `card-box` — `card` bg, `radius_card` (`8pt`), `border_1` + `border_b(px(2.0))` in `card_border`, `elevation::card()`.
  - `DashedCard`: Mochi's `new-card` — transparent -> `card_dashed_hover`, `border_2` + `border_dashed` in `card_dashed_border`, `radius_card`, `card_dashed_foreground` text/icon.
- **`input.rs`**:
  - Recessed `input` fill, `1pt` `border` shifting to `input_border_active` when focused + `focus_ring` on focus-visible, `input_placeholder` placeholder text, `radius` (`6pt`).
- **`status.rs`**:
  - `Badge`: pill (`rounded_full`), `tag_surface` bg, `tag_foreground` text, borderless (Mochi tag pill).
  - `Keycap`: tactile `radius_kbd` (`4pt`), `kbd_surface` bg, `border_1` + `border_b(px(2.0))` in `kbd_border`, `kbd_foreground` text (`text_xs`).
  - `Empty`: clean centered empty state using `muted_foreground` and caller's action slot.
- **`switch.rs`**:
  - Compact Mochi track (`w 28pt`, `h 16pt`, `p 2pt`, `rounded_full`), `switch_off` -> `switch_on`, `12pt` white thumb (`card` / `primary_foreground` in light), sliding `12pt` on `motion::BASE` (instant when `reduce_motion()`).
- **`checkbox.rs`**:
  - `16×16` box, `radius_kbd` (`4pt`), `button_surface` + `button_border` when unchecked, `primary` + `primary_border` + `Lucide::Check` icon when checked.
- **`dialog.rs`**:
  - Centered modal dialog over translucent `modal_backdrop` (replacing the current full-screen opaque `background`!), containing a centered card with `modal` bg, `radius_card` (8pt, as Mochi's cards), `border_1` `card_border`, `elevation::popup()`, and `max_w` sensible modal constraint (via token in `tokens.rs`). Preserves `nsh_base::dialog` `on_cancel` (Escape & backdrop click) and existing callers (`shell/mod.rs`, `ui_gallery.rs`).
- **`menu.rs`, `popover.rs`, `select.rs`**:
  - Share Mochi's floating popup surface: `popover` bg, `radius`, `border_1` `card_border`, `elevation::popup()`.
- **`toggle.rs`, `tabs.rs`**:
  - Track in `muted`, active segment/pill in `card` with `button_border` and `elevation::button()`.
- **`rows.rs`, `tree.rs`**:
  - Sidebar/list washes using `sidebar_hover` and `sidebar_selected`, `radius` (`6pt`).
  - `TreeItemData`: add optional `badge: Option<SharedString>` (default `None`) rendered right-aligned in muted text so Phase 2 can display due counts cleanly without encoding them into the label string; existing callers stay unchanged.
- **`progress.rs` *(new)***:
  - Wraps `nsh_base::progress`. `6pt` tall rounded track (`progress_track`), animated indicator bar (`ProgressTone::{Muted, Strong, Danger}` -> `progress_fill`, `progress_fill_strong`, `progress_fill_red`), `motion::FAST` fill colour transition (skipped when `reduce_motion()`). The determinate width follows `nsh_base::progress` layout directly, with no width motion.
- **`tooltip.rs` *(new)***:
  - Wraps `nsh_base::tooltip`. Floating dark pill (`tooltip_surface` bg, `tooltip_foreground` text, `radius_kbd`, `elevation::tooltip()`, optional `Keycap` hint). The bubble is dark in both appearances, so its keycap takes the dark keycap colours in both (`tokens::tooltip_kbd_*`); the light keycap's label measures 1.28:1 on it.
- **`separator.rs` *(new)***:
  - `1pt` horizontal or vertical hairline using `tokens::border` (or `sidebar_border`).

### 5. Verification & Motion Inventory

- **`tests/ui_theme.rs`**: Verify `Theme::from_json_lenient(THEME)` produces zero ignored tokens, `tokens::radius().0 == 6.0`, `tokens::radius_card().0 == 8.0`, `tokens::radius_kbd().0 == 4.0`, and every new Light/Dark custom token resolves cleanly.
- **`tests/ui_gallery.rs`**: Extend the gallery and its headless tests to render and exercise `Variant::Inverted`, `IconButton`, `DashedCard`, `Keycap`, `Badge`, `Progress`, `Tooltip`, `Separator`, and centered `Dialog` dismissal.
- **`DESIGN.md`**: Add `Progress` fill colour transition and `Tooltip` entrance/exit to the Motion Inventory, and record the macOS host visual verification of the gallery and app in Light and Dark modes.
- **Full suite**: `cargo test --workspace`, `nsh check`, `nsh test`, and `nsh test --target macos` (including visual inspection on macOS host).

## What's Left to the Builder

- Verify exact `nsh_core::effects::BoxShadow` struct construction and `color(...)` resolution inside `elevation.rs`.
- Verify exact `nsh_base::tooltip` and `nsh_base::progress` prop names against `nsh-base 0.8.0` source before writing `tooltip.rs` and `progress.rs`.
- Update existing `ui_button.rs` unit tests, `ui_theme.rs`, and `ui_row_fill.rs` where they assert pre-Mochi colors or radii (`radius=10`).
- Choose a clean default max-width token (e.g., `modal_max_width()` in `tokens.rs`, ~`540pt`) and optional `max_width` builder prop on `Dialog` so existing callers (`dialog(open, content)`) work unchanged while Phase 2/5 modals can specify wider frames.
