# The `ui` layer moves back into `typr`

Date: 2026-12-04 · Status: accepted.

## Why

`typr-ui` was its own crate so behaviour and look could be tested apart. Since `nsh_base` owns the
behaviour, the crate holds only the app's look, and the NSH design guides put that layer in the app
itself: "a `ui` module beside the features (`src/ui/` in Rust)". A second crate bought nothing but a
workspace member and a re-export.

## Shape

```
nsh_base             behaviour: state, keys, focus, roles
crates/typr/src/ui
  components/        the app's look: one styled wrapper per nsh_base control, named after it
    text_view/extensions/markdown.rs   the markdown constructs the app supports
  foundation/        tokens, motion, size: the values every component draws with
crates/typr/theme.json
```

`ui` re-exports `components` and `foundation`, so screens import `ui::button` and `ui::tokens`. The UI tests
moved to `crates/typr/tests/ui_*.rs` and reach the layer as `typr::ui`.

## Review of the primitives

Every component wraps its `nsh_base` counterpart and adds only tokens, motion and layout; none
repeats behaviour `nsh_base` covers. Toasts run on `nsh_base`'s `ToastManager` and `toast_stack`.

- **Changed:** `segmented` was a row of plain buttons with a selected flag, the pattern the guides name
  as wrong. It is gone: the Theme choice is `ui::toggle::toggle_group` of `toggle`s (one Tab stop,
  arrow keys between them, each exposed as pressed), drawn in the toggle's look.
- **Kept though no screen uses them yet:** checkbox, switch, toggle and toggle group, tabs, select,
  `menu`, `popover`. The guides ask for this core set before screens need it; the gallery
  test covers them. Decided by the user.

## Names follow `nsh_base`

Each wrapper and its module carry the name of the `nsh_base` element it wraps, so a reader finds the
behaviour by the same name:

| Was | Now |
|---|---|
| `segmented::segmented` | `toggle::toggle_group` with `toggle` |
| `checkbox::Check` | `checkbox::Checkbox` |
| `overlay::command_menu`, `Commands` | `menu::menu`, `menu::Commands` |
| `overlay::anchored` | `popover::popover` |
| `overlay::decision` | `dialog::dialog` |
| `overlay::{Toasts, toasts}` | `toast::{Toasts, toast_stack}` |
| `prose::{Prose, prose_with_blocks}` | `text_view::{TextView, text_view_with_blocks}` |
| `source::{source_with, source_handle}` | `editor::{editor, editor_handle}` |

`status`, `surface`, `rows`, `size`, `motion` and `tokens` have no `nsh_base` counterpart and keep their
names; `button`, `input`, `command`, `select`, `switch`, `tabs`, `toggle`, `tree` and `table` already match.

## Approaches

1. Move the crate into `crates/typr/src/ui` (chosen): what the guides prescribe, and screen imports
   (`crate::ui::...`) do not change.
2. Keep the crate: a boundary with no behaviour behind it.
