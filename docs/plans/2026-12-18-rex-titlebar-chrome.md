# Rex-Style Titlebar Chrome Plan

1. Add `traffic-{close,minimize,enlarge}{,-border,-glyph}` tokens to `crates/typr/theme.json` and `crates/typr/src/ui/foundation/tokens.rs`, set `work_area_top_inset` to `pane_inset()` (`8pt`), and keep `sidebar_top_inset` clearing `title_bar_height()` (`32pt`).
2. Implement `window_controls()` and `collapsed_chrome_overlay(...)` in `crates/typr/src/ui/components/window_controls.rs` and export from `ui::components` and `ui`.
3. Enable `TitleBarControls::App` in `crates/typr/src/shell/mod.rs`, mount `window_controls()` in `crates/typr/src/components/sidebar.rs`, shrink `work-area` drag strip to `pane_inset`, and mount `collapsed_chrome_overlay` when collapsed.
4. Update `tokens.rs`, `ui_theme.rs`, `shell.rs` tests (plus `window_controls_dispatch_close_minimize_and_enlarge`), update `DESIGN.md`, run full CI checks + `nsh test --target macos`, and visually audit Light/Dark open, collapsed-rest, and collapsed-hover screenshots.
