# Nex Visual Design — Design Spec

## Intent

Adopt the visual design system of [huacnlee/nex](https://github.com/huacnlee/nex) (Merino Dark and Light palettes, vivid accent blue, capsule geometry, `8pt`-inset rounded work pane, frosted floating panels, macOS inset-grouped Settings with gradient category icons, and an opt-in `Classic | Glass` interface style defaulting to `Classic`) across `typr` while preserving all flashcard, study, editor, keyboard, and accessibility behavior.

## Goals

- Replace Mochi's warm charcoal/monochrome palette and `2pt` bottom-lip geometry with Nex's Merino Dark (`#0c0e11` chrome, `#131519` sidebar, `#0d1117` pane, `#1e2023` cards/popovers, `#2e3135` borders) and Merino Light (`#f6f7f9` chrome/sidebar, `#ffffff` pane, `#fafbfc` popovers, `#e2e5e9` borders) themes, tuned to pass WCAG 2.1 AA (`>= 4.5:1` text, `>= 3.0:1` indicators, `<= 2.0` light/dark muted spread).
- Use Nex's vivid accent blue (`#1c6be0` dark / `#0969da` light) for primary CTAs (`Variant::Inverted` and `Variant::Primary`), active switches, focus rings, and highlighted list rows.
- Adopt capsule buttons, pill segmented controls, pill search fields, pill active sidebar rows with specular rim, `10pt` cards without bottom lips, `12pt` frosted popovers/dialogs, `36×20` switches, and borderless `value + ⌃⌄` select triggers.
- Frame the main workspace as an `8pt`-inset rounded pane over the window chrome, with the sidebar sitting directly on the chrome.
- Restyle the Settings modal into Nex's inset-grouped cards (`10pt` radius, `1pt` inset row hairlines) with `20×20` gradient category icons in the left rail and an `Interface style: Classic | Glass` toggle in General → Appearance.
- Support `Classic` (opaque Merino chrome, default) and `Glass` (macOS 26+ Liquid Glass via `nsh-core` `glass_effect` / `glass_tint_color` and translucent frosted fallback elsewhere).

## Non-Goals

- Changing flashcard scheduling, study queue logic, markdown/diagram editing features, or store schema semantics beyond adding `SettingKey::InterfaceStyle`.
- Modifying `nsh-core` or `nsh-base` (`0.9.0` pinned) or adding external dependencies.
- Removing existing `test_id`s, accessibility labels, or keyboard shortcuts.

## Approaches Considered

1. **Full Nex look with Classic default and opt-in Glass toggle (chosen).** Full Merino palette, blue accents, capsule controls, `8pt`-inset rounded work pane, frosted panels, inset-grouped Settings with gradient category icons, and a persisted `Classic | Glass` setting in `typr-core`.
2. **Classic Nex look without Glass.** Same palette and geometry, omitting `InterfaceStyle` and Liquid Glass materials. Rejected because the user requested opt-in Glass.
3. **Palette/control reskin only.** Swap colors and radii inside existing flush layout and Settings rows. Rejected because it misses Nex's signature inset pane and inset-grouped Settings hierarchy.

## Decisions

- **Color & Contrast:** `inverted` tokens map to Nex accent blue so every screen's `Variant::Inverted` primary CTA becomes Nex blue while keeping `tests/tokens.rs`'s single-CTA rule intact. Added `Variant::Danger` (solid red capsule) for irreversible confirmation actions (`Destroy`, `Reset`, `Clear`).
- **Radii:** `radius` `8pt`, `radius-card` `10pt`, `radius-panel` `12pt`, `radius-field` `6pt`, `radius-kbd` `6pt`, `pane-inset` `8pt`, plus `rounded_full()` for capsule buttons, switches, segmented pills, search pills, and active sidebar rows.
- **Settings:** `InterfaceStyle` (`Classic` default, `Glass` opt-in) persisted via `SettingKey::InterfaceStyle` (`interface_style`) in `typr-core` and propagated reactively via `ui::foundation::glass::InterfaceStyleContext`.
- **Token Hygiene:** All colors, gradients, shadows, glass helpers, and inset-grouped Settings rows live in `crates/typr/src/ui/` and `theme.json`; `scripts/check-tokens.sh` remains `0`.

## Verification

- `bash scripts/check-tokens.sh`
- `cargo clippy --all-targets -- -D warnings`
- `cargo test` (including `ui_theme` WCAG contrast gate, `ui_size`, `appearance`, `a11y`, `settings`, `shell`, `tokens`, `ui_button`, `ui_gallery`)
- `nsh test tests/desktop.test.tsx --target macos` and macOS host screenshot review in Light & Dark, Classic & Glass.
