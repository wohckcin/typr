# Rex-Style Titlebar Chrome, Auto-Hide Collapsed Sidebar Pill, and Uniform 8pt Pane Gap

## Intent

Match Rex's clean inset window geometry:
1. Replace system traffic lights with app-drawn **Close**, **Minimize**, and **Enlarge** (`Maximized`/`Normal`) window buttons (`TitleBarControls::App`).
2. When the sidebar is open, keep the three window buttons in the `32pt` sidebar top band and raise the main rounded `work-pane` so its top edge matches the `8pt` right and bottom gaps.
3. When the sidebar is closed, frame `work-pane` with uniform `8pt` gaps on all four sides and auto-hide the top-left pill containing the three window buttons + `Show sidebar` control (`opacity: 0` at rest, fading in on hover or keyboard focus).

## Design Summary

- **Window controls (`crates/typr/src/ui/components/window_controls.rs`):** `12×12pt` circular buttons (`Close window`, `Minimize window`, `Enlarge window`) with hover/focus-within Lucide glyphs (`×`, `−`, `⤢`), wired to `current_window().close()`, `.minimize()`, and `.set_mode(Maximized / Normal)`.
- **Uniform `8pt` `work-pane` inset (`tokens::work_area_top_inset`):** Always `pane_inset()` (`8pt`). Top window dragging over `work-area` covers only the `8pt` chrome gutter so clicks near the top of `work-pane` are never intercepted.
- **Auto-hide collapsed pill (`window_controls::collapsed_chrome_overlay`):** Mounted inside a top-left hotspot when `sidebar_open == false`, combining `window_controls()` + divider + `faux-unhide-sidebar` (`Show sidebar`) at `opacity(0.0)` at rest, revealing on `group_hover_named` and `group_focus_within_named` over `INSTANT` (instant under `reduce_motion()`).
