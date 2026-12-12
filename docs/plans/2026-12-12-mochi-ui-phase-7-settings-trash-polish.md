# Mochi UI — Phase 7: Settings Modal, Trash & Final Pixel Audit Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Complete the Mochi pixel-copy with Mochi's two-pane Settings Modal exposing all 9 `typr-core` `SettingKey`s plus Shortcuts, Import/Export, and Library & Diagnostics, restyle the Trash screen with `record-row` items and a `ui::dialog` confirmation, enforce the `720×520` minimum window size and responsive layout guards, and complete the full Light/Dark visual, layout, motion, and accessibility audit across every screen.

**Architecture:** Settings becomes a floating two-pane modal overlay (`dialog_modal`) owned by `shell/mod.rs` (`settings_open: Signal<bool>`) rather than a destructive work-area route swap, so opening Settings from Dashboard, Library, Trash, Editor, or an active Study session (via `,`) overlays the current screen and returns to it intact on Escape, Close (`×`), or backdrop click. `pages/settings.rs` exposes all 9 `SettingKey`s validated through `SettingKey::validate`, embeds `pages/keymap.rs` (`Mode::Panel`) for Shortcuts, wires Archive/CSV/Markdown transfer through `StoreBridge`, and embeds `pages/diagnostics.rs` health/slow-command state alongside full wrapping storage paths. `pages/trash.rs` moves to a centered `708pt` `record-row` list with a `ui::dialog::dialog_dismissed` confirmation coordinated with shell Escape handling.

**Tech Stack:** Rust 1.100.1, `nsh-core 0.9.0`, `nsh-base 0.9.0`, `nsh-icon-lucide 0.2.4`, `nsh-testing 0.9.0`, `typr-core` (no core schema or API changes required).

**Spec:** [2026-12-06-mochi-ui-phase-7-settings-trash-polish-design.md](../specs/2026-12-06-mochi-ui-phase-7-settings-trash-polish-design.md). Related specs: [preferences/spec.md](../specs/preferences/spec.md), [transfer/spec.md](../specs/transfer/spec.md), [diagnostics/spec.md](../specs/diagnostics/spec.md), [keymap-panel/spec.md](../specs/keymap-panel/spec.md).

## Global Constraints

- **No `typr-core` changes required.** All 9 `SettingKey`s, `SettingKey::validate`, `SettingValue::text`, `DEFAULT_WEIGHTS`, `SchedulerKind`, and `Command::{ImportArchive, ExportLibrary, ImportCsv, ExportCsv, ImportMarkdown, ExportMarkdown}` already exist in `typr-core`.
- **Banned in `pages/`, `components/`, `shell/`: `px(`, `rgb(`, `rgba(`, `hsl(`, `hsla(`, `nsh_base::`.** Every color comes from `theme.json` via `tokens.rs`, and every pixel dimension comes from `ui/foundation/tokens.rs`. `bash scripts/check-tokens.sh` and `cargo test -p typr --test tokens` must pass at every commit.
- **Settings modal geometry:**
  - Floating modal `max_w(tokens::settings_modal_width())` (`820pt`), `min_h(tokens::settings_modal_min_height())` (`540pt`, clamped to available `85vh` height on short viewports), `max_h(relative(0.85))` over `tokens::modal_backdrop()` with `elevation::popup()`.
  - Left rail: `tokens::settings_rail_width()` (`200pt`), `tokens::sidebar_bg()`, `rounded_l(tokens::radius_card)` / clipped by flush modal card, `1pt` trailing `tokens::sidebar_border()`, 6 `ui::rows::list_row` items in order: `Account`, `General`, `Review & FSRS`, `Shortcuts`, `Import & Export`, `Library & Diagnostics`.
  - Right content pane: `flex_1().min_w_0()`, scrollable `max_w(tokens::settings_content_max_width())` (`550pt`), `p_8`, `gap_6` — never stretches across `1740pt` wide windows.
- **Trash geometry:**
  - Centered `max_w(tokens::reading_max_width())` (`708pt`) column on `tokens::background()`, header with `"Trash"` title + `"Empty trash"` `Variant::Destructive` button opening a `ui::dialog` confirmation, and `1pt` bottom-bordered `record-row` items (`test_id("record-row")`) showing card preview, origin deck `Badge`, deleted timestamp, and `Restore` ghost button.
- **Storage paths:** Full wrapping paths in `Library & Diagnostics` — never truncated to unreadable stubs.
- **Window minimum size:** `720 × 520` (`tokens::min_window_size()`) set on `WindowAttributes.min_size` in `App()`.
- **Non-goals:** No cloud sync, billing, or login network actions behind the Account placeholder (`"Local SQLite library — cloud sync not enabled yet"`).
- **Exact validation & copy:**
  - Account sync status: `"Local SQLite library — cloud sync not enabled yet"`.
  - Review & Scheduling labels: `New cards a day`, `Scheduler` (`Fixed` / `FSRS-5`), `Learning step (minutes)`, `Max interval (days)`, `Reverse cards by default`, `Target retention (%)`, `FSRS weights`, `Reset to defaults`.
  - General & Appearance labels: `Theme` (`System` / `Light` / `Dark`), `Preview font size`.
  - Library & Diagnostics reveal button label: `Show in Finder` (with unique accessible names `Show Database in Finder`, `Show Attachments in Finder`, `Show Logs in Finder`).
  - Trash copy preserved: `Trash`, `Empty trash`, `Destroy {n} card? This cannot be undone.` / `Destroy {n} cards? This cannot be undone.`, `Cancel`, `Destroy`, `Restore`, `Trash is empty`, `Deleted cards stay here until you empty the trash`.
- **Keymap & shortcuts intact:** `Surface::Settings` (`Esc` to close) and `,` shortcut from Library/Dashboard/Session remain intact.
- **Motion:**
  - Settings modal & Empty Trash confirmation dialog open/close: `ui::dialog` (`ModalAnimation::Fade`, instant `ModalAnimation::None` under `reduce_motion()`).
  - Left-rail section switch: `no motion` — swaps section content immediately.
  - Switches & segmented toggles: `Switch` thumb slides `BASE` (`240ms`), instant under `reduce_motion()`.
- **Commits:** One conventional commit per task (`feat(ui): …`, `feat(settings): …`, `feat(trash): …`, `feat(shell): …`, `docs: …`), no push.

## Rulings made in this plan (the spec left them open)

- **R1. Default Settings section is `General`.** The left rail lists `Account` first per the spec, while `SettingsSection::default()` is `General` so opening Settings immediately surfaces `Theme` and `Preview font size` instead of a placeholder card.
- **R2. Settings is a modal overlay (`settings_open: Signal<bool>`), not a work-area screen.** Opening Settings from the sidebar `"Settings"` row, `,` in Library/Dashboard/Session, or Jump-to `"Settings"` sets `settings_open.set(true)` without altering `screen` or `state.selected_key()`. `Screen::Settings` and `Screen::Diagnostics` are removed from the work-area swap (while `pages/diagnostics.rs` stays public and tested because `pages/settings.rs` reuses its `SlowCommand` and `stoppage_message`). Closing Settings restores the exact underlying screen, including mid-review cards in Study.
- **R3. Responsive `min_h` clamping on `dialog_modal`.** In Taffy/NSH, a fixed `min_h(540pt)` overrides `max_h(85%)` on short windows (`960×640` and `720×520`). `dialog_modal` computes `min_h(move || px(min_height.0.min((window().height.0 * 0.85 - 64.0).max(0.0))))` so desktop viewports (`>= 720pt` height) hold the exact `540pt` height while shorter viewports stay within `85vh` with zero clipping.
- **R4. Distinct accessible names for `"Apply"` buttons.** Each numeric/text setting row displays `"Apply"` visibly and sets a distinct `accessible` name (`"Apply preview font size"`, `"Apply new cards a day"`, `"Apply learning step"`, `"Apply max interval"`, `"Apply target retention"`, `"Apply FSRS weights"`) so screen readers and tests can target each control unambiguously.
- **R5. Overlay keyboard & Escape isolation.** While any modal overlay (`settings_open`, `palette_open`, `panel_open`, `reset_open`, `trash_confirm_open`) is open — or within `ESCAPE_ONCE` (`100ms`) of its dismissal — `bind_library_keys`, `LibraryNav::bind_escape`, and `pages/study.rs` single-key handlers are suppressed so typing in Settings never leaks into Library or Study, and pressing `Escape` closes only the top modal without leaving the underlying screen or session.
- **R6. `Preview font size` applies live in both Editor and Study.** `pages/study.rs::Review` gains `preview_font_size: Rc<dyn Fn() -> u32>` wired in `shell/study.rs` to `snapshot_signal.with(|s| s.settings.preview_font_size)`, matching `pages/editor/mod.rs`.
- **R7. Existing `ui::rows::{rows, setting_row}` remain intact.** `tests/ui_rows.rs` pins their contract; `pages/settings.rs` uses Mochi editorial border-bottom rows locally inside its `550pt` content pane without breaking `ui::rows`.

## Review Focus

1. **Opening Settings from an active Study session via `,` keeps the session mounted, blocks Study single-key bindings (`j`, `f`, `Space`, `Esc`) while open, and returns to the exact same card on close.** Pinned by Task 4 `settings_modal_from_study_session_blocks_session_keys_and_returns_to_same_card`.
2. **Pressing `Escape` while the Empty Trash confirmation dialog is open closes only the dialog and stays on the Trash screen.** Pinned by Task 4 `escape_cancels_empty_trash_dialog_without_leaving_trash`.
3. **Invalid input on every validated setting (Preview font size, New cards a day, Learning step, Max interval, Target retention, FSRS weights) shows an inline destructive error and leaves the stored value untouched.** Pinned by Task 2 `every_validated_setting_refuses_out_of_range_values_without_mutating_state` and Task 4 `newly_exposed_settings_persist_across_restart`.
4. **On short viewports (`720×520`, `960×640`), `dialog_modal` clamps `min_h` inside `85vh` so the modal never clips, and long storage paths remain complete and untruncated.** Pinned by Task 1 `settings_modal_clamps_min_height_on_short_viewports` and Task 2 `long_library_paths_remain_complete_and_untruncated`.
5. **With zero live decks, Import & Export disables CSV/Markdown import & export cleanly while Archive import and Library export remain enabled.** Pinned by Task 2 `import_export_disables_deck_transfers_when_no_live_decks_exist`.

---

### Task 1: Foundation Geometry Tokens, Modal/Input/Switch Props & Deck Import Bridge

**Files:**
- Modify: `crates/typr/src/ui/foundation/tokens.rs` (append settings modal & min-window geometry tokens after `deck_card_min_width`)
- Modify: `crates/typr/src/ui/components/dialog.rs` (add `dialog_modal` helper)
- Modify: `crates/typr/src/ui/components/input.rs` (add `invalid: Prop<bool>`)
- Modify: `crates/typr/src/ui/components/switch.rs` (add `disabled: Prop<bool>`, `accessibility_label: Prop<Option<SharedString>>`, omit empty trailing label text)
- Modify: `crates/typr/src/shell/store_bridge.rs` (add `spawn_deck_import` alongside `spawn_deck_export`)
- Test: `crates/typr/tests/ui_size.rs`, `crates/typr/tests/ui_input.rs`, `crates/typr/tests/ui_switch.rs`

**Interfaces:**
- Produces, in `crates/typr/src/ui/foundation/tokens.rs`:
  - `pub fn settings_modal_width() -> Points` (`820.0`)
  - `pub fn settings_modal_min_height() -> Points` (`540.0`)
  - `pub fn settings_rail_width() -> Points` (`200.0`)
  - `pub fn settings_content_max_width() -> Points` (`550.0`)
  - `pub fn min_window_size() -> nsh_core::prelude::Size<Points>` (`size(px(720.0), px(520.0))`)
- Produces, in `crates/typr/src/ui/components/dialog.rs`:
  ```rust
  pub fn dialog_modal<V: IntoElement + 'static>(
      open: Signal<bool>,
      max_width: Points,
      min_height: Points,
      on_dismiss: impl Fn() + Clone + 'static,
      content: impl Fn() -> V + 'static,
  ) -> impl IntoElement
  ```
- Produces, in `crates/typr/src/ui/components/input.rs`:
  - `InputProps::invalid: Prop<bool>` (`#[prop(default)]`; draws `tokens::destructive()` border when true)
- Produces, in `crates/typr/src/ui/components/switch.rs`:
  - `SwitchProps::disabled: Prop<bool>` (`#[prop(default)]`)
  - `SwitchProps::accessibility_label: Prop<Option<SharedString>>` (`#[prop(default)]`)
- Produces, in `crates/typr/src/shell/store_bridge.rs`:
  - `pub(super) fn spawn_deck_import(&self, deck: Id, markdown: bool, results: Toasts)`

- [ ] **Step 1: Write the failing tests.**
  - In `crates/typr/tests/ui_size.rs`:
    - `settings_and_min_window_geometry_tokens_hold_their_values`: assert `settings_modal_width() == points(820.0)`, `settings_modal_min_height() == points(540.0)`, `settings_rail_width() == points(200.0)`, `settings_content_max_width() == points(550.0)`, `min_window_size() == size(points(720.0), points(520.0))`.
    - `settings_modal_clamps_min_height_on_short_viewports`: render `dialog_modal(signal(true), tokens::settings_modal_width(), tokens::settings_modal_min_height(), || {}, || view().test_id("modal-body").flex_1().child(text("Settings")))` at `size(points(720.0), points(520.0))` and at `size(points(1200.0), points(900.0))`. Assert the modal card's laid-out height is `<= 520.0` at `720×520` (no bottom clip) and `>= 539.0` at `1200×900`.
  - In `crates/typr/tests/ui_switch.rs`:
    - `disabled_switch_refuses_presses_and_uses_accessibility_label`: mount `switch().checked(false).disabled(true).accessibility_label(Some("Cloud sync".into()))`; assert `role:switch[Cloud sync]` exists and pressing it leaves `checked == false`.
  - In `crates/typr/tests/ui_input.rs`:
    - `invalid_input_sets_accessibility_invalid_state`: mount `input().invalid(true).accessibility_label(Some("Cap".into()))`; assert it renders cleanly without panicking and accepts typing.
- [ ] **Step 2: Run tests to verify they fail.**
  Run: `cargo test -p typr --test ui_size --test ui_switch --test ui_input`
  Expected: FAIL to compile (`settings_modal_width`, `dialog_modal`, `disabled`, `invalid` not found).
- [ ] **Step 3: Implement tokens, `dialog_modal`, `Input.invalid`, `Switch.{disabled, accessibility_label}`, and `StoreBridge::spawn_deck_import`.**
  - In `dialog.rs`: extend `dialog_card` to accept `min_height: Option<Points>` (existing helpers pass `None`; `dialog_modal` passes `Some(min_height)` and `padded: false`, `max_height: 0.85`). When `Some(min_h)` is set, apply `.min_h(move || px(min_h.0.min((window().height.0 * 0.85 - 64.0).max(0.0))))` and `.test_id("dialog-card")` on the modal container.
  - In `input.rs`: border color returns `tokens::destructive()` when `props.invalid.get()`, else `tokens::input_border_active()` when focused, else `tokens::border()`. Forward `invalid` on `AccessibilityState`.
  - In `switch.rs`: forward `.disabled(props.disabled)` and `.accessibility_label(props.accessibility_label)` to `base_switch()`, dim `.opacity(move || if props.disabled.get() { 0.5_f32 } else { 1.0_f32 })`, and wrap the trailing label child in `dynamic` so an empty `label` adds no blank text node.
  - In `store_bridge.rs`: `spawn_deck_import` opens `pick_paths(OpenDialog::files())`, takes the first path, submits `Command::ImportMarkdown { deck, source }` or `Command::ImportCsv { deck, source }` with `republish: true`, and pushes `import_line(result, &shown).into()` to `results`.
- [ ] **Step 4: Run tests and token check to verify they pass.**
  Run: `cargo test -p typr --test ui_size --test ui_switch --test ui_input && bash scripts/check-tokens.sh`
  Expected: PASS.
- [ ] **Step 5: Commit.**
  `git add crates/typr/src/ui crates/typr/src/shell/store_bridge.rs crates/typr/tests/ui_size.rs crates/typr/tests/ui_switch.rs crates/typr/tests/ui_input.rs && git commit -m "feat(ui): add settings modal tokens, dialog_modal, input/switch props and deck import bridge"`

---

### Task 2: Two-Pane Mochi Settings Modal & Full `SettingKey` Validation (`pages/settings.rs`)

**Files:**
- Modify: `crates/typr/src/pages/settings.rs`
- Test: `crates/typr/tests/settings.rs`

**Interfaces:**
- Consumes: Task 1 tokens & primitives (`tokens::settings_*`, `ui::input::Input.invalid`, `ui::switch::Switch.{disabled, accessibility_label}`), `crate::ui::{button::{Variant, button, icon_button}, icons::Lucide, rows::list_row, select::{SelectItem, select}, separator::{Orientation, separator}, size::Size, status::{BadgeTone, badge}, surface::surface, toggle::{ToggleVariant, toggle, toggle_group}}`, `crate::pages::diagnostics::{SlowCommand, stoppage_message}`, `crate::pages::keymap::{Mode, panel}`, `typr_core::model::{DEFAULT_WEIGHTS, Id, MAX_LEARNING_STEP_MINUTES, MAX_MAX_INTERVAL_DAYS, MAX_NEW_PER_DAY, MAX_PREVIEW_FONT_SIZE, MAX_RETENTION, MIN_LEARNING_STEP_MINUTES, MIN_MAX_INTERVAL_DAYS, MIN_NEW_PER_DAY, MIN_PREVIEW_FONT_SIZE, MIN_RETENTION, SchedulerKind, SettingKey, SettingValue, Settings, Theme, WEIGHT_COUNT}`.
- Produces, in `typr::pages::settings`:
  ```rust
  #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
  pub enum SettingsSection {
      Account,
      #[default]
      General,
      Review,
      Shortcuts,
      ImportExport,
      Library,
  }

  #[derive(Clone, Copy, Debug, PartialEq, Eq)]
  pub enum TransferAction {
      ImportArchive,
      ExportLibrary,
      ImportCsv(Id),
      ExportCsv(Id),
      ImportMarkdown(Id),
      ExportMarkdown(Id),
  }

  #[derive(Clone)]
  pub struct SettingsContext {
      pub library: LibraryInfo,
      pub decks: Signal<Vec<(Id, String)>>,
      pub stopped: Signal<bool>,
      pub slow: Signal<Vec<SlowCommand>>,
      pub initial_section: SettingsSection,
  }
  impl SettingsContext {
      pub fn new(library: LibraryInfo) -> Self;
  }

  #[derive(Clone, Copy)]
  #[non_exhaustive]
  pub struct Values {
      pub theme: Signal<Theme>,
      pub preview_font_size: Signal<u32>,
      pub preview_font_size_text: Signal<String>,
      pub preview_font_size_error: Signal<Option<SharedString>>,
      pub cap: Signal<u32>,
      pub cap_text: Signal<String>,
      pub refusal: Signal<Option<SharedString>>,
      pub scheduler: Signal<SchedulerKind>,
      pub learning_step: Signal<u32>,
      pub learning_step_text: Signal<String>,
      pub learning_step_error: Signal<Option<SharedString>>,
      pub max_interval: Signal<u32>,
      pub max_interval_text: Signal<String>,
      pub max_interval_error: Signal<Option<SharedString>>,
      pub reverse_default: Signal<bool>,
      pub retention: Signal<u32>,
      pub retention_text: Signal<String>,
      pub retention_error: Signal<Option<SharedString>>,
      pub weights: Signal<Vec<f64>>,
      pub weights_text: Signal<String>,
      pub weights_error: Signal<Option<SharedString>>,
  }
  impl Values {
      pub fn new(cap: u32) -> Self;
      pub fn from_settings(settings: &Settings) -> Self;
      pub fn accept(&self, key: SettingKey) -> Option<SettingValue>;
      pub fn accept_cap(&self);
      pub fn reset_weights(&self) -> SettingValue;
  }

  pub fn check_setting(key: SettingKey, text: &str) -> Result<SettingValue, String>;
  pub fn check_new_card_cap(text: &str) -> Result<u32, String>;
  pub fn human_size(bytes: u64) -> String;
  pub fn settings(
      values: Values,
      ctx: SettingsContext,
      on_setting: impl Fn(SettingKey, SettingValue) + Clone + 'static,
      on_transfer: impl Fn(TransferAction) + Clone + 'static,
      on_close: impl Fn() + Clone + 'static,
  ) -> impl IntoElement;
  ```

- [ ] **Step 1: Write the failing unit and headless tests** in `crates/typr/tests/settings.rs`:
  - Keep pure tests `an_out_of_range_cap_is_refused_and_the_old_value_stays`, `an_accepted_cap_persists_across_a_restart`, `the_screen_accepts_exactly_the_caps_the_store_keeps`, `a_library_size_reads_in_units`.
  - Add pure test `check_setting_matches_store_validation_for_every_editable_key`: verify `SettingKey::{PreviewFontSize, NewPerDay, LearningStepMinutes, MaxIntervalDays, Retention, Weights}` against boundary values (`9/10/28/29`, `0/1000/1001`, `0/1/1440/1441`, `0/1/3650/3651`, `69/70/97/98`, 18 weights / 19 valid weights / negative weight / NaN), asserting `check_setting(key, raw).is_ok() == key.parse_value(raw.trim()).is_ok()`.
  - Update `Probe` to mount `settings(...)` at `tokens::window_size()` (or `size(points(960.0), points(640.0))`) and record `(SettingKey, SettingValue)`, `TransferAction`, and `closed` into signals.
  - Headless tests covering all 6 sections:
    - `left_rail_switches_all_six_sections_and_close_button_fires`: verifies all 6 left-rail items (`Account`, `General`, `Review & FSRS`, `Shortcuts`, `Import & Export`, `Library & Diagnostics`), starts on `General` (`Theme`, `Preview font size`, live preview `id:font-size-preview`), clicks each rail item and verifies its section content, then presses `role:button[Close settings]` and verifies `closed=true`.
    - `account_section_shows_local_profile_and_disabled_sync_status`: switches to `Account`, verifies `"Local library"`, `"Local SQLite library — cloud sync not enabled yet"`, and `role:switch[Cloud sync]` is disabled (pressing it does nothing).
    - `general_section_updates_theme_and_preview_font_size_with_live_preview`: switches theme to `Dark`, verifies `Theme::Dark` emitted; changes `label:Preview font size` to `20`, presses `role:button[Apply preview font size]`, verifies `SettingKey::PreviewFontSize => 20` and `"20 pt"` in `id:font-size-preview`; enters `50`, verifies inline error naming `10` and `28` and value stays `20`.
    - `every_validated_setting_refuses_out_of_range_values_without_mutating_state`: switches to `Review & FSRS`, tests valid + invalid edits on `New cards a day`, `Learning step (minutes)`, `Max interval (days)`, toggles `role:switch[Reverse cards by default]`, switches `Scheduler` from `Fixed` to `FSRS-5` (verifying FSRS-5 fields appear only when `FSRS-5` is selected), tests valid + invalid `Target retention (%)` and `FSRS weights`, and presses `role:button[Reset to defaults]` verifying `DEFAULT_WEIGHTS` is emitted.
    - `shortcuts_section_embeds_filterable_keymap_with_keycaps`: switches to `Shortcuts`, verifies `"Review cards that are due"` and typing filters rows without running actions.
    - `import_export_section_picks_deck_and_dispatches_all_six_transfer_actions`: switches to `Import & Export`, selects deck `"Spanish"` in `label:Target deck`, presses `Import archive`, `Export library`, `Import CSV`, `Export CSV`, `Import Markdown`, `Export Markdown` and asserts all 6 `TransferAction`s fire with deck id `1`.
    - `import_export_disables_deck_transfers_when_no_live_decks_exist`: mounts with empty `decks`, switches to `Import & Export`, asserts `Import CSV`, `Export CSV`, `Import Markdown`, `Export Markdown` are disabled while `Import archive` and `Export library` still fire.
    - `long_library_paths_remain_complete_and_untruncated`: switches to `Library & Diagnostics` with a 120-character database path, asserts full path text is present (no `…` truncation), `role:button[Show Database in Finder]`, `role:button[Show Attachments in Finder]`, `role:button[Show Logs in Finder]`, `Schema 12`, `128 KB`, `Healthy`, and `Slow commands` / `SaveCard · 240 ms`.
    - Update `the_theme_control_writes_the_stored_theme` (still works on default `General` tab!).
- [ ] **Step 2: Run tests to verify they fail.**
  Run: `cargo test -p typr --test settings`
  Expected: FAIL to compile (`SettingsSection`, `SettingsContext`, `TransferAction`, `check_setting` not found).
- [ ] **Step 3: Implement `pages/settings.rs`.**
  - Root container: `view().flex_1().w_full().flex_row().bg(tokens::modal()).test_id("settings-modal")`.
  - Left rail: `view().w(tokens::settings_rail_width()).flex_shrink_0().bg(tokens::sidebar_bg).border_r_1().border_color(tokens::sidebar_border).p_3().gap_1().test_id("settings-rail")` with `"Settings"` title and 6 `list_row()` buttons (`Account` / `Lucide::User`, `General` / `Lucide::SlidersHorizontal`, `Review & FSRS` / `Lucide::Clock`, `Shortcuts` / `Lucide::Keyboard`, `Import & Export` / `Lucide::ArrowLeftRight`, `Library & Diagnostics` / `Lucide::Database`).
  - Right pane: `view().flex_1().min_w_0().bg(tokens::modal)` with:
    - Fixed top header bar (`px_6().py_4().border_b_1().border_color(tokens::border).flex_row().items_center().justify_between()`) showing the active section heading and `icon_button().icon(Lucide::X).accessible("Close settings").variant(Variant::Ghost).size(Size::Sm).on_press(on_close)`.
    - Scrollable body (`scroll().flex_1().min_w_0()`) wrapping `view().w_full().max_w(tokens::settings_content_max_width()).p_8().gap_6().test_id("settings-content")`.
  - Editorial setting rows: helper `editorial_row(title, description, control)` (`flex_row().flex_wrap().items_center().justify_between().gap_4().pb_5().border_b_1().border_color(tokens::border)`) and `stacked_row(title, description, control)` for wider controls (`FSRS weights`, storage paths, live preview).
  - For `Shortcuts`: render `panel(Surface::Library, Mode::Panel, |_| {}, close_shortcuts)` inside a flex container (with `min_h` inside the content pane so the command list renders cleanly).
  - Update the `Screen::Settings` call site in `crates/typr/src/shell/mod.rs` and the call sites in `crates/typr/tests/appearance.rs` and `crates/typr/tests/a11y.rs` to match the new `settings(...)` signature so `cargo check --workspace` stays green at this commit before Task 4 converts Settings to a shell modal overlay.
- [ ] **Step 4: Run tests and token check to verify they pass.**
  Run: `cargo test -p typr --test settings && bash scripts/check-tokens.sh`
  Expected: PASS.
- [ ] **Step 5: Commit.**
  `git add crates/typr/src/pages/settings.rs crates/typr/src/shell/mod.rs crates/typr/tests/settings.rs crates/typr/tests/appearance.rs crates/typr/tests/a11y.rs && git commit -m "feat(settings): implement two-pane Mochi settings modal with all SettingKeys"`

---

### Task 3: Mochi-Styled Trash Screen with Dialog Confirmation (`pages/trash.rs`)

**Files:**
- Modify: `crates/typr/src/pages/trash.rs`
- Test: `crates/typr/tests/trash.rs`

**Interfaces:**
- Consumes: `crate::pages::history::when`, `crate::ui::{button::{Variant, action, button}, dialog::dialog_dismissed, size::Size, status::{badge, empty}, tokens}`.
- Produces, in `typr::pages::trash`:
  - `pub fn format_trashed_at(trashed_at: i64) -> String` (returns `"Deleted {YYYY-MM-DD HH:MM}"` via `crate::pages::history::when`, or `"Deleted"` if timestamp is unparseable)
  - `pub fn trash_with_dialog(snapshot: Signal<Snapshot>, confirming: Signal<bool>, on_cancel_dialog: impl Fn() + Clone + 'static, on_restore: impl Fn(Id) + Clone + 'static, on_empty: impl Fn() + Clone + 'static) -> impl IntoElement`
  - `pub fn trash(snapshot: Signal<Snapshot>, on_restore: impl Fn(Id) + Clone + 'static, on_empty: impl Fn() + Clone + 'static) -> impl IntoElement` (delegates to `trash_with_dialog` with local `signal(false)` and `|| {}`)

- [ ] **Step 1: Write the failing tests** in `crates/typr/tests/trash.rs`:
  - Keep existing tests (`rows_are_newest_first_and_name_their_deck`, `restore_takes_a_card_out_of_the_list`, `emptying_asks_first_and_cancel_keeps_the_cards`, `confirming_empties_the_trash_and_says_so`).
  - Add:
    - `trash_renders_mochi_header_record_rows_deck_badge_and_deleted_timestamp`: asserts `"Trash"` heading, `id:trash-content` max-width container, `id:record-row` rows, `"Flashcards"` deck badge, `"Deleted "` timestamp text, and `role:button[Empty trash]`.
    - `empty_trash_opens_modal_dialog_and_escape_cancels_without_emptying`: presses `role:button[Empty trash]`, waits for `id:dialog-backdrop` and `"Destroy 2 cards? This cannot be undone."`, calls `app.back()?`, waits for `"Destroy 2 cards?"` to disappear, asserts `"A"` and `"B"` remain and `"emptied;"` was not logged.
- [ ] **Step 2: Run tests to verify they fail.**
  Run: `cargo test -p typr --test trash`
  Expected: FAIL (`id:trash-content`, `id:record-row`, `id:dialog-backdrop`, `"Trash"`, `"Deleted "` not found).
- [ ] **Step 3: Implement the Mochi-styled Trash screen** in `crates/typr/src/pages/trash.rs`:
  - Outer layout: `view().flex_1().bg(tokens::background)` containing:
    - `scroll().flex_1().child(view().w_full().items_center().child(view().w_full().max_w(tokens::reading_max_width()).p_6().gap_4().test_id("trash-content").child(dynamic(...))))`
    - Header row (`flex_row().items_center().justify_between().gap_3()`): `"Trash"` (`text_size(tokens::deck_title_size()).font_weight(FontWeight::BOLD).text_color(tokens::foreground)`) on the left, and when `!rows.is_empty()`, `button().variant(Variant::Destructive).size(Size::Sm).label("Empty trash").on_press(move || confirming.set(true))` on the right.
    - Empty state: `empty().message("Trash is empty").child(text("Deleted cards stay here until you empty the trash").text_xs().text_color(tokens::muted_foreground))`.
    - Populated rows: `1pt` bottom-bordered `record-row` items (`test_id("record-row")`, `flex_row().items_center().justify_between().gap_3().min_h(tokens::list_row_min_height()).py_3().border_b_1().border_color(tokens::border)`):
      - Leading column (`flex_1().min_w_0().gap_1()`): `text(preview).text_sm().text_color(tokens::foreground).truncate()` + metadata row (`flex_row().flex_wrap().items_center().gap_2()`) holding optional `badge().label(row.deck)` (when `!row.deck.is_empty()`) and `text(format_trashed_at(row.trashed_at)).text_xs().text_color(tokens::muted_foreground)`.
      - Trailing control: `button().variant(Variant::Ghost).size(Size::Sm).label("Restore").on_press(move || restore(id))`.
    - Confirmation dialog: mounted alongside the scroll view as `dialog_dismissed(confirming, move || { confirming.set(false); on_cancel_dialog(); }, move || ...)` showing the count prompt (`"Destroy {count} card(s)? This cannot be undone."`), `"Cancel"` (`Variant::Ghost`), and `"Destroy"` (`Variant::Destructive`).
- [ ] **Step 4: Run tests and token check to verify they pass.**
  Run: `cargo test -p typr --test trash && bash scripts/check-tokens.sh`
  Expected: PASS.
- [ ] **Step 5: Commit.**
  `git add crates/typr/src/pages/trash.rs crates/typr/tests/trash.rs && git commit -m "feat(trash): restyle Trash with 708pt record rows and dialog confirmation"`

---

### Task 4: Shell Settings Modal Wiring, Study Font Size, Overlay Keyboard Guards & `720×520` Min Window

**Files:**
- Modify: `crates/typr/src/pages/study.rs` (add `Review.preview_font_size` and `Review.blocked` gate for session keybindings)
- Modify: `crates/typr/src/shell/screen.rs` (remove `Screen::Settings` and `Screen::Diagnostics` work-area screens; `"settings"` never swaps `screen`)
- Modify: `crates/typr/src/shell/navigation.rs` (accept `overlay_open: Memo<bool>` and `overlay_dismissed_at: Rc<Cell<Option<Instant>>>` so `bind_escape` does not navigate away when a modal overlay is open or just dismissed within `ESCAPE_ONCE`)
- Modify: `crates/typr/src/shell/study.rs` (pass `preview_font_size`, `overlay_open` / `overlay_dismissed_at`, and wire `on_settings` to open Settings modal)
- Modify: `crates/typr/src/shell/mod.rs` (wire `settings_open`, `trash_confirm_open`, `overlay_open`, `overlay_dismissed_at`, `dialog_modal` for Settings, all 9 `SettingKey`s + all 6 `TransferAction`s, `toast_stack` painted above modals, `bind_library_keys` gated by `!overlay_open`, and `attributes.min_size = Some(Some(tokens::min_window_size()))` in `App()`)
- Test: `crates/typr/tests/shell.rs`, `crates/typr/tests/persistence.rs`, `crates/typr/tests/startup.rs`

**Interfaces:**
- Produces, in `crates/typr/src/pages/study.rs`:
  - `Review::preview_font_size: std::rc::Rc<dyn Fn() -> u32>` (default `|| Settings::DEFAULT_PREVIEW_FONT_SIZE`)
  - `Review::blocked: std::rc::Rc<dyn Fn() -> bool>` (default `|| false`; when true, study `on_key` handlers return immediately without acting)
- Produces, in `crates/typr/src/shell/mod.rs`:
  - Settings modal mounted at shell root via `dialog::dialog_modal(settings_open, tokens::settings_modal_width(), tokens::settings_modal_min_height(), dismiss_settings, ...)`
  - `App()` sets `attributes.min_size = Some(Some(tokens::min_window_size()))`

- [ ] **Step 1: Write the failing end-to-end tests.**
  - In `crates/typr/tests/shell.rs`:
    - `settings_modal_overlays_previous_screen_and_returns_on_escape_close_and_backdrop`: open deck `Biology`, press `Settings` -> modal opens (`id:settings-modal`), press `Escape` -> returns to `Biology` (`perro`, NOT Home); open Settings via `,`, press `role:button[Close settings]` -> returns to `Biology`; open Settings again, press `id:dialog-backdrop` -> returns to `Biology`.
    - `settings_modal_from_study_session_blocks_session_keys_and_returns_to_same_card`: seed a due card `"gato\n---\ncat"`, start session (`Show answer` visible), press `,` -> Settings modal opens (`id:settings-modal`); switch to `Review & FSRS`, type into `New cards a day` (and press `space` / `j` / `f`), press `Escape` -> modal closes and `"Show answer"` + `"gato"` are STILL on screen (card was neither revealed nor graded, and session was not left).
    - `escape_cancels_empty_trash_dialog_without_leaving_trash`: seed a trashed card `"gato"`, open `Trash`, press `Empty trash` -> `"Destroy 1 card?"` dialog opens, press `Escape` -> dialog closes AND screen is STILL `Trash` (`"gato"` still shown, NOT Dashboard).
    - Update existing `shell.rs` tests whose selectors changed because Settings is now a two-pane modal with integrated Diagnostics:
      - `the_settings_row_opens_settings_and_escape_returns` (asserts `"Theme"` / `id:settings-modal` opens and Escape returns to Dashboard).
      - `the_library_opens_on_home_and_escape_returns_to_it` (Escape from Settings returns to `Biology`, then second Escape from `Biology` returns to `Home`).
      - `the_home_row_shows_the_library_from_another_screen` (navigate to `Trash`, then press `Home`).
      - `the_diagnostics_row_opens_the_screen_with_both_transfer_entry_points`, `a_refused_command_does_not_stop_the_library`, `a_snapshot_that_cannot_be_re_read_is_toasted_and_does_not_stop_the_library`, and the slow-command test (press `Settings` -> press `Library & Diagnostics` in the left rail to assert `Slow commands`, `No slow commands recorded` / `Grade · \d+ ms`, store status, and toast visibility).
  - In `crates/typr/tests/persistence.rs`:
    - Update `an_applied_new_card_cap_is_stored` (open Settings -> `Review & FSRS` -> clear/type `label:New cards a day` -> press `role:button[Apply new cards a day]`) and `an_imported_archive_shows_in_the_sidebar_without_a_restart` (open Settings -> `Import & Export` -> press `role:button[Import archive]`).
    - Add `newly_exposed_settings_persist_across_restart`: open Settings, set `Preview font size` to `18` (`General`), switch to `Review & FSRS`, set `Scheduler` to `FSRS-5`, `Learning step (minutes)` to `15`, `Max interval (days)` to `730`, toggle `Reverse cards by default` on, set `Target retention (%)` to `85`, apply valid custom `FSRS weights`, drop `App`, reopen SQLite DB and assert all 7 values persisted cleanly.
    - Add `csv_import_and_export_work_from_settings_import_export`: seed a deck `"Spanish"`, open Settings -> `Import & Export`, mock save/open paths, run `Export CSV` then `Import CSV` and verify the exported CSV file exists and cards import into `"Spanish"`.
  - In `crates/typr/tests/startup.rs`:
    - Update `the_app_renders_twice_without_panicking` to open `Trash` -> `Escape` -> `Reviewed today` (and open `Settings` -> `Escape` -> `Reviewed today`).
- [ ] **Step 2: Run the new tests to verify they fail.**
  Run: `cargo test -p typr --test shell settings_modal && cargo test -p typr --test persistence newly_exposed`
  Expected: FAIL (Settings is still a full-screen route swap, not a modal overlay).
- [ ] **Step 3: Implement shell modal wiring, Study font size + key gating, Trash Escape guard, and `min_size`.**
  - `pages/study.rs`: add `preview_font_size` and `blocked` to `Review`; apply `.text_size(tokens::points(size as f32))` on `text_view()` in card faces; check `if (review.blocked)() { return; }` at the top of every `on_key` closure (`Reveal`, `GradeForgot`, `GradeRemembered`, `Back`, `Shuffle`, `Leave`, `Settings`).
  - `shell/mod.rs`:
    - Add `settings_open = signal(false)`, `trash_confirm_open = signal(false)`, `overlay_dismissed_at: Rc<Cell<Option<std::time::Instant>>> = Rc::new(Cell::new(None))`.
    - `overlay_open = computed(move || settings_open.get() || palette_open.get() || panel_open.get() || reset_open.get() || trash_confirm_open.get())`.
    - Helper `dismiss_overlay`: sets the target modal signal `false` and records `overlay_dismissed_at.set(Some(std::time::Instant::now()))`.
    - `is_overlay_active`: returns `overlay_open.get_untracked() || overlay_dismissed_at.get().is_some_and(|at| at.elapsed() < crate::pages::editor::dialogs::ESCAPE_ONCE)`.
    - Sidebar `Action::Select("settings")`, `Key::Settings`, and `StudyController`'s `on_settings` all call `settings_open.set(true)` without mutating `state.selected_key()` or `screen`.
    - Mount Settings modal with `dialog::dialog_modal(settings_open, tokens::settings_modal_width(), tokens::settings_modal_min_height(), dismiss_settings, ...)` rendering `pages::settings::settings(...)` with live `decks` (`live_decks` signal/memo), `stopped`, `slow`, `on_setting`, `on_transfer`, and `on_close`.
    - Move `toast_stack(&results)` to be the last child of the root view so transfer/error toasts appear above open modals.
    - Pass `trash_confirm_open` and `dismiss_trash` to `pages::trash::trash_with_dialog`.
    - Gate `bind_library_keys` on `!is_overlay_active()`.
    - In `App()`, set `attributes.min_size = Some(Some(tokens::min_window_size()))`.
  - `shell/navigation.rs`: in `bind_escape`, return immediately if `is_overlay_active()` (or if `settings_open` / `palette_open` / `panel_open` / `reset_open` / `trash_confirm_open` is open, close it and record `overlay_dismissed_at` so Escape works identically whether `dialog.on_cancel` or `bind_escape` fires first).
  - `shell/screen.rs`: remove `Screen::Settings` and `Screen::Diagnostics` (and `"settings"` from `screen_for`).
- [ ] **Step 4: Run the full Rust workspace test suite and token check.**
  Run: `cargo test --workspace && bash scripts/check-tokens.sh`
  Expected: PASS (every unit and integration test green).
- [ ] **Step 5: Commit.**
  `git add crates/typr/src crates/typr/tests && git commit -m "feat(shell): wire Settings modal overlay, study font size, overlay guards and 720x520 min window"`

---

### Task 5: Appearance, Accessibility, TS Host Tests, `DESIGN.md` & Final macOS Pixel Audit

**Files:**
- Modify: `crates/typr/tests/appearance.rs` (update `SettingsScreen` & `TrashScreen`, verify Light & Dark for Settings rail/content and Trash `record-row`s)
- Modify: `crates/typr/tests/a11y.rs` (update `SettingsScreen` check across sections + add `TrashScreen` a11y & keyboard pass)
- Modify: `tests/desktop.test.tsx`, `tests/library.test.tsx`, `tests/command.test.tsx` (align with Phase 6 Home Dashboard startup and Phase 7 Settings modal)
- Modify: `DESIGN.md` (update Settings, Trash, and Shared controls motion inventories, Elements table, and final macOS visual + accessibility audit results across all screens in Light and Dark at `1728×1080`, `960×640`, and `720×520`)

- [ ] **Step 1: Update `tests/appearance.rs` and `tests/a11y.rs`.**
  - `crates/typr/tests/appearance.rs`:
    - Verify `appearance_settings` resolves `text:Theme` to `Token::Foreground` in Light and Dark, and add `appearance_settings_rail` verifying `id:settings-rail` resolves to `tokens::sidebar_bg()` and differs between Light and Dark.
    - Verify `appearance_trash` resolves `text:Front` to `Token::Foreground`, and add `appearance_trash_header` verifying `text:Trash` resolves to `Token::Foreground` in Light and Dark.
  - `crates/typr/tests/a11y.rs`:
    - Update `the_settings_screen_names_its_controls_and_survives_the_keyboard` to verify rail buttons (`Account`, `General`, `Review & FSRS`, `Shortcuts`, `Import & Export`, `Library & Diagnostics`), `Close settings`, `System`/`Light`/`Dark`, `label:Preview font size`, `Apply preview font size`, switch into `Review & FSRS` and verify `role:switch[Reverse cards by default]` + `Fixed`/`FSRS-5`, switch into `Library & Diagnostics` and verify `Show Database in Finder` / `Show Attachments in Finder` / `Show Logs in Finder`, and run `keyboard_pass`.
    - Add `the_trash_screen_names_its_controls_and_survives_the_keyboard` verifying `role:button[Empty trash]`, `role:button[Restore]`, opening the confirmation dialog, dismissing via `app.back()?`, and running `keyboard_pass(&mut app, "Trash")`.
- [ ] **Step 2: Update TypeScript host tests** (`tests/desktop.test.tsx`, `tests/library.test.tsx`, `tests/command.test.tsx`):
  - `tests/desktop.test.tsx`:
    - Navigate to `All cards` (`await app.press("role:treeitem[All cards]")`) before testing `Search cards` and `New card` hover screenshot (since startup lands on `Home` Dashboard after Phase 6).
    - Update `"Settings opens and Escape returns to the library"` to press `Settings`, wait for `text:Theme` and `Preview font size`, press `escape`, and assert `text:Preview font size` is gone while `Home` remains visible.
  - `tests/library.test.tsx`:
    - Navigate to `All cards` (or assert Dashboard `"No decks yet"` on Home, then navigate to `All cards` and assert `"No cards yet"` and `"New card"`).
  - `tests/command.test.tsx`:
    - Update Jump-to placeholder selector from `"text:Run a command"` to `"text:Jump to a deck, card, or command…"` and assert choosing `Settings` opens the Settings modal (`text:Theme`).
- [ ] **Step 3: Run headless Rust + NSH checks.**
  Run: `cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && bash scripts/check-tokens.sh && nsh check && nsh test`
  Expected: All checks and tests pass with zero warnings.
- [ ] **Step 4: Run the live macOS host audit (`nsh-design-guides` Finishing & Accessibility checklists).**
  - Run `nsh test --target macos tests/desktop.test.tsx` (must pass).
  - Use the `run-typr` skill (`TYPR_DATA_DIR=<seeded> nsh test nsh.json --target macos < steps.js`) to capture every screen in both **Light** and **Dark** modes at **`1728×1080`**, **`960×640`**, and **`720×520`**:
    - `Dashboard` (Home)
    - `Deck Workspace` (Grid, List, Column, Notebook, Table)
    - `Review` + `Review Done`
    - `Card Editor` (Modal & Full-screen)
    - `Jump-to` (`⌘K`)
    - `Settings Modal` (all 6 sections, including FSRS-5 expanded and long paths)
    - `Trash` (populated `record-row` list + Empty Trash confirmation dialog)
  - Open and visually inspect EVERY captured PNG against `nsh-design-guides` Finishing checklist (radius, typography, spacing, alignment, color, hover/pressed, states, motion) and Accessibility checklist (roles, labels, focus rings, contrast, keyboard escape/tab flow).
  - Fix any visual, layout, clipping, wrapping, or contrast defect discovered during inspection and re-capture to prove the fix.
- [ ] **Step 5: Update `DESIGN.md`.**
  - Update `## Settings` motion inventory: Settings modal open/close (`ui::dialog`, `ModalAnimation::Fade`, instant under reduced motion), left-rail section switch (`no motion`), switches (`ui::switch`, `BASE` `240ms`, instant under reduced motion), segmented toggles (`ui::toggle`, `INSTANT` color / `PRESS_SCALE`).
  - Add `## Trash` motion inventory: Empty trash confirmation dialog (`ui::dialog`, `ModalAnimation::Fade`, instant under reduced motion), restore row removal (`no motion`).
  - Update `## Shared controls and overlays` and `## Elements` table (Settings two-pane modal, Trash `record-row` + confirmation dialog).
  - Resolve the historical settings-row-stretch and minimum-window-size findings in `DESIGN.md` with the final Phase 7 macOS audit table covering Light and Dark at `1728×1080`, `960×640`, and `720×520` across all screens.
- [ ] **Step 6: Run the final full gate.**
  Run: `cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && bash scripts/check-tokens.sh && nsh check && nsh test && nsh test --target macos tests/desktop.test.tsx`
  Expected: Every single test and check passes with zero failures, zero skips, and zero warnings.
- [ ] **Step 7: Commit.**
  `git add crates/typr/tests/appearance.rs crates/typr/tests/a11y.rs tests/ DESIGN.md && git commit -m "docs: complete phase 7 appearance, a11y, host tests and final macOS pixel audit"`
