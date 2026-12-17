# Nex Visual Design Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Adopt `huacnlee/nex`'s visual design system (Merino Dark/Light palette, vivid accent blue, capsule controls, `8pt`-inset rounded work pane, frosted floating panels/command palette, macOS inset-grouped Settings with gradient category icons, and an opt-in `Classic | Glass` interface style defaulting to `Classic`) across `typr` while preserving all existing flashcard/study features, keyboard/accessibility semantics, WCAG 2.1 AA contrast gates, and strict `src/ui/` token hygiene.

**Architecture:** Persist `InterfaceStyle` (`Classic` | `Glass`) in `typr-core` settings, overhaul `crates/typr/theme.json` and `crates/typr/src/ui/foundation/` (tokens, elevation, size, glass) for Merino + Liquid Glass, update `crates/typr/src/ui/components/` to Nex capsule/frosted/inset-grouped primitives, then wire the inset work pane, sidebar, dialogs, and Settings UI.

**Tech Stack:** Rust NSH `0.9.0` (`nsh-core`, `nsh-base`, `nsh-icon-lucide`), `typr-core`, `typr`.

**Spec:** [2026-12-18-nex-visual-design.md](../specs/2026-12-18-nex-visual-design.md)

## Global Constraints

- Stay on Rust NSH `0.9.0` (`nsh-core = "=0.9.0"`, `nsh-base = "=0.9.0"`). Do not modify NSH crates or add external dependencies.
- `bash scripts/check-tokens.sh` MUST exit `0`: zero `px(...)`, `rgb(...)`, `rgba(...)`, `hsl(...)`, `hsla(...)`, or `nsh_base::` imports in screen modules (`shell/`, `components/`, `pages/`), and zero `.on_key_with(` or `.role(` in `crates/typr/src/ui/`.
- `tests/tokens.rs` enforces that screen modules use `Variant::Inverted` (never `Variant::Primary`) as the unified primary CTA.
- Every drawn text role MUST pass WCAG 2.1 AA (`>= 4.5:1`), interactive indicators `>= 3.0:1`, `muted-foreground` light/dark spread `<= 2.0`, and every screen text role checked by `tests/appearance.rs` must resolve to distinct colors in Light vs Dark.
- Every `Button` `Variant` MUST resolve to 3 strictly distinct state colors (`rest != hover != press`) in both Light and Dark.
- All motion MUST honor `reduce_motion()`. Update `DESIGN.md` to reflect changed surfaces and elements.

---

## Tasks

- [x] **Task 1: Write Design Spec and Implementation Plan Docs**
- [ ] **Task 2: Add `InterfaceStyle` setting to `typr-core`** (`crates/typr-core/src/model/mod.rs`, `crates/typr-core/src/model/settings.rs`, store tests)
- [ ] **Task 3: Overhaul Theme Palette, Tokens, Elevation, Sizes, and Glass Foundation** (`theme.json`, `tokens.rs`, `elevation.rs`, `size.rs`, `glass.rs`)
- [ ] **Task 4: Restyle Core `src/ui/components/` to Nex Language** (`button.rs`, `surface.rs`, `switch.rs`, `toggle.rs`, `select.rs`, `input.rs`, `rows.rs`, `tree.rs`, `status.rs`, `popover.rs`, `menu.rs`, `dialog.rs`, `command.rs`, `jump_to.rs`, `tooltip.rs`, `resizable.rs`)
- [ ] **Task 5: Restyle Shell, Inset Work Pane, Sidebar, Deck Header, Selection Bar, and Confirmation Dialogs**
- [ ] **Task 6: Restyle Settings Modal to Nex Inset-Grouped Layout + `Interface style` Toggle**
- [ ] **Task 7: Update `DESIGN.md` and Tests** (`ui_theme.rs`, `ui_size.rs`, `settings.rs`, `ui_button.rs`, `ui_gallery.rs`)
- [ ] **Task 8: Verification & Visual Audit** (`check-tokens.sh`, `clippy`, `cargo test`, `nsh test --target macos`, Light/Dark Classic/Glass screenshot review)
