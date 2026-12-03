# UI crates: `nsh_base` owns behaviour, `typr-ui` owns the look

Date: 2026-12-03 · Status: accepted. Replaces the `typr-ui-core` design of the same day. The crate
layout is superseded by [2026-12-04-ui-module-design.md](2026-12-04-ui-module-design.md): the layer
is now `crates/typr/src/ui`; the rules below still hold.

## Why

The first design split the UI the way ui-sdk splits `@ui-sdk/core` (behaviour) from its framework
packages (rendering), and put the behaviour into a new crate, `typr-ui-core`. `nsh_base` already does
that job. Its controls own state, keys, focus and roles, and leave the look to the app (`nsh-base`
`src/lib.rs` 1-17). `typr-ui-core` ran a second copy of that behaviour over the same controls, and the
app read none of what it added: change reasons, multi-select and checkable trees, fuzzy filtering,
clear on Escape, pending announcements.

## Shape

```
nsh_base             behaviour: state, keys, focus, roles (ui-sdk's core)
crates/typr-ui       the app's look: wraps one nsh_base control per component and styles it
crates/typr          screens + shell; `pub use typr_ui as ui;`
```

## Rules for a component in `typr-ui`

- Wrap the `nsh_base` control and pass its props and events through. The app controls the value.
- Add tokens, motion and layout only. No state machine, no keymap, no `on_key_with(`, no `.role(`.
  `scripts/check-tokens.sh` fails on the last two.
- Keep only the props the app or the gallery uses. Add a prop when a screen first needs it.
- Test what the app can see through the component's public API, with the headless engine.

## What changed in behaviour

- The keymap panel's command filter is `nsh_base`'s case-insensitive substring match over label and
  keywords. It was a ranked fuzzy match.
- A tree row folds and selects on any press. The chevron no longer folds without selecting.
- Select drops search, clear and group-header styling. Toggles in a disabled group are not dimmed.
  Neither has a caller in the app.
