# Mochi UI — Phase 7: Settings Modal, Trash & Final Pixel Audit

Date: 2026-12-06 · Status: accepted

## Intent and Context

Complete the Mochi pixel-copy with Mochi's two-pane Settings Modal (`memo_views_molecules_modal-left-panel_*` + `memo_views_atoms_settings_*`), Mochi-styled Trash screen (`memo_views_pages_trash_*`), and a full Light/Dark visual, accessibility, and motion audit across every screen — resolving the remaining `DESIGN.md` layout findings (settings row stretch and minimum window behavior) and finishing all 7 phases cleanly.

## Goals, Non-Goals, and Anti-Goals

### Goals
- **Two-Pane Mochi Settings Modal** (`pages/settings.rs` + `shell/mod.rs`):
  - Opens as a centered modal (`max_w 820pt`, `min_h 540pt`, `max_h 85vh`) over `modal-backdrop` (`elevation::popup()`), returning to the previous screen on Escape, Close (`×`), or backdrop click.
  - **Left Rail (`200pt`, `sidebar` background, `rounded_l`)**: Section list (`Account`, `General`, `Review & FSRS`, `Shortcuts`, `Import & Export`, `Library & Diagnostics`) using `ui::rows::list_row`.
  - **Right Content Pane (`flex_1`, scrollable `max_w 550pt`, `p_8`)**:
    1. **Account (Placeholder)**: Local profile card + disabled Sync status row (`"Local SQLite library — cloud sync not enabled yet"`), cleanly matching Mochi's account section without fake network actions.
    2. **General & Appearance**: `Theme` (`System` / `Light` / `Dark` segmented `ToggleGroup`), `Preview font size` (`10–28pt`, `SettingKey::PreviewFontSize`) with live preview snippet.
    3. **Review & Scheduling**: Exposes all remaining `typr-core` `SettingKey`s with inline validation via `SettingKey::validate`:
       - `New cards a day` (`0–1000`, `SettingKey::NewPerDay`)
       - `Scheduler` (`Fixed` / `FSRS-5`, `SettingKey::Scheduler`)
       - `Learning step (minutes)` (`1–1440`, `SettingKey::LearningStepMinutes`)
       - `Max interval (days)` (`1–3650`, `SettingKey::MaxIntervalDays`)
       - `Reverse cards by default` (`Switch`, `SettingKey::ReverseDefault`)
       - *FSRS-5 Settings* (shown/enabled when FSRS selected): `Target retention (%)` (`70–97`, `SettingKey::Retention`), `FSRS weights` (19 comma-separated floats, `SettingKey::Weights` + `"Reset to defaults"` button).
    4. **Shortcuts**: Embedded filterable keymap list (`pages/keymap.rs` `Mode::Panel` list) with Mochi `Keycap` badges.
    5. **Import & Export**: Import `.mochi`/archive, CSV, or Markdown into a chosen deck; Export library, CSV, or Markdown (wired to existing `typr-core` commands + `Toasts` feedback).
    6. **Library & Diagnostics**: Database / Attachments / Logs full paths with `"Show in Finder"` buttons (wrapped cleanly so long paths never clip), Schema & size `Badge`s, and Diagnostics summary (`SlowCommand`s + store health).
- **Mochi-Styled Trash Screen** (`pages/trash.rs`):
  - Centered `max_w 708pt` column on `tokens::background()`, header with `"Trash"` title + `"Empty trash"` `Variant::Destructive` button (opening a clean `ui::dialog` confirmation rather than inline text swap), and `1pt` bottom-bordered rows (`record-row`) showing card preview, origin deck badge, deleted timestamp, and `Restore` ghost button.
- **Final Pixel, Layout, and Accessibility Audit**:
  - Run `nsh-design-guides`'s **Finishing checklist** and **Accessibility checklist** on the running macOS app across all screens (`Dashboard`, `Deck Workspace` in all 5 views, `Review` + `Review Done`, `Card Editor` modal & full-screen, `Jump-to`, `Settings Modal`, `Trash`) in both **Light** and **Dark** modes at `960×640`, `1728×1080`, and minimum window size (`720×520`).
  - Update `DESIGN.md` with complete motion inventory and final macOS visual audit results.

### Non-Goals
- Implementing cloud sync, billing, or account login behind the Settings Account placeholder.

### Anti-Goals
- Letting settings rows stretch across `1740pt` wide windows (must stay capped at `max_w 550pt` inside the two-pane modal).
- Truncating database/log paths to unreadable stubs (`Settings` keeps full wrapping paths).
- Calling work done with any failed or skipped check in `tests/tokens.rs`, `tests/appearance.rs`, `tests/a11y.rs`, `nsh check`, `nsh test`, or `cargo test --workspace`.

## Constraints

- `tests/settings.rs` and `tests/persistence.rs` must continue passing (updating selectors for the new modal/section layout and adding coverage for the newly exposed `SettingKey`s).
- `Surface::Settings` (`Esc` to close) and `,` shortcut from Library/Session remain intact.

## Approaches Considered

1. **Approach A — Two-Pane Settings Modal + Mochi-Styled Trash *(chosen)***
   - Matches Mochi's exact floating Settings dialog (`200pt` left rail + `550pt` content area) and clean `record-row` Trash view.
   - *Trade-off*: Cleanly organizes all 9 `SettingKey`s plus Import/Export/Shortcuts/Diagnostics without overwhelming one long scrolling card.
2. **Approach B — Full-Page Settings Screen With Left Rail**
   - Renders two panes directly in the work area instead of a modal.
   - *Trade-off*: Diverges visually from Mochi's modal settings experience.

## Design Details

### 1. Settings Row Layout (`memo_views_atoms_settings_*`)
- Each setting row uses Mochi's clean editorial pattern: bold `15–16pt` title + `13–14pt` `muted_foreground` description on the left, compact control (`Switch`, `ToggleGroup`, `Select`, or numeric `Input` + `Apply`) aligned right or stacked cleanly underneath when wider (like `FSRS weights` or file paths), separated by `1pt` `tokens::border()` dividers.
- Validation failures from `SettingKey::validate` display inline below the control in `tokens::destructive()` without mutating the stored value.

### 2. Window Minimum Size & Responsive Guards
- Verify `nsh.json` / `App` window behavior and layout wrapping down to `720×520` (collapsing sidebar or wrapping toolbars gracefully so no control clips off-screen).

## Verification & Motion Inventory

- **Motion Inventory (`DESIGN.md`)**:
  - Settings modal open/close & Empty Trash confirmation dialog: `Dialog` `ENTER_SCALE` (`0.97`), `FAST` (`180ms`) (instant under reduced motion).
  - Section switch in left rail: `no motion` — swaps section content immediately.
  - Switches & segmented toggles: `Switch` thumb slides `BASE` (`240ms`), instant under reduced motion.
- **Full Audit Suite**:
  - `cargo test --workspace`
  - `nsh check`
  - `nsh test`
  - `nsh test --target macos desktop.test.tsx` + live macOS `nsh run` inspection in Light and Dark modes.

## What's Left to the Builder

- Wire CSV/Markdown import & export deck picker inside Import & Export section using existing `Command::{ImportCsv, ExportCsv, ImportMarkdown, ExportMarkdown}`.
- Choose whether `Screen::Settings` remains as a thin alias/redirect opening the modal so deep links or `keymap` triggers work identically from any screen.
