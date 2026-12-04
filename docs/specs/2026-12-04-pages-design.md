# Screens become pages; shared pieces become app components

Date: 2026-12-04 · Status: accepted.

## Why

The NSH coding guide splits an app into the app shell, pages (one per `NavPage`), app components
(domain-aware pieces several pages share), a component library and `nsh_base`, each depending only
on the layers below. typr had the shell and the `ui` library under those roles already, but called its
pages "screens" and kept two shared pieces among them.

## Shape

```
crates/typr/src/
  shell/        the app shell and root: sidebar beside the work area, palette, toasts, store bridge
  pages/        one file (or folder) per page: diagnostics, editor/, grid, history, keymap, library,
                settings, study, trash
  components/   the app's own components, shared by pages and the shell: embed, sidebar
  ui/           the component library: components/ and foundation/
```

`pages::NAMES` and `components::NAMES` list the modules; the appearance test fails when either gains
one without a light/dark check. `scripts/check-tokens.sh` checks both folders.

## Kept

- The shell's `Screen` type: it names what fills the work area, which is still the shell's word.
- "Screen" in user-facing specs (the diagnostics screen): that is what the reader sees.
- Pages do not use `NavPage` yet; the shell swaps one page into the work area. Moving onto NSH
  navigation is separate work.
