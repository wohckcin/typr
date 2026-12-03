# UI crates: behaviours in `typr-ui-core`, styled parts in `typr-ui`

Date: 2026-12-03 · Status: draft, awaiting approval

## Why

`crates/typr/src/ui` (21 modules, ~7.9k lines) already copies ui-sdk's names (`ToggleApi`,
`TreeCollection`, `*ChangeReason`), but each file still mixes behaviour (state, change reasons,
keyboard, focus, selection) with drawing (tokens, motion, layout). `tree.rs` alone is 3.4k lines, and
its 20-odd `on_key_with` handlers live inside the styled component. This change splits the layer
into two crates the way ui-sdk splits `@ui-sdk/core` from `@ui-sdk/react`. It follows the rules in
ui-sdk's agent skill (`packages/core/skills/ui-sdk`: `SKILL.md`, `create-component.md`,
`patterns.md`, `testing.md`).

## Shape

```
crates/typr-core      domain (unchanged)
crates/typr-ui-core   primitives + behaviours; no nsh-* in its normal dependency graph
crates/typr-ui        NSH parts, tokens, motion, theme.json; depends on typr-ui-core (feature "nsh")
crates/typr           screens + shell; depends on typr-ui; `pub use typr_ui as ui;`
```

`typr` re-exports `typr_ui` as `ui`, so the ~170 `crate::ui::…` / `typr::ui::…` paths keep compiling
and no screen changes in the move step.

## typr-ui-core: what a primitive is

ui-sdk's `definePrimitive`, written as plain Rust with no macro:

- **Options:** each controllable value has three forms, `value` (controlled), `default_value`, and a
  change callback. Core gives you `Controllable<T>`, which holds the value or defers to the owner's.
- **Changes:** every change a user sees goes through one `change(next, reason) -> Option<Change<T, R>>`.
  It returns `None` when disabled, refused, or the value is the same. `Change` carries `value` and
  `reason`. Each primitive keeps its own reason enum (`TreeValueChangeReason`, …), which is how ui-sdk's
  per-component reason unions look in Rust. Variant names come from ui-sdk's shared vocabulary.
- **Keys:** a primitive exposes `fn keymap(&self) -> &[(Keystroke, Intent)]` and
  `fn key(&mut self, Intent) -> Outcome`. `Keystroke` is the NSH keystroke string (`"shift+down"`)
  kept as `&'static str`, so core needs no NSH type. `Outcome` = changes to emit + an optional
  focus target key.
- **Slots:** `fn <part>_attrs(&self, key) -> Attrs` returns role, `selected`/`pressed`/`expanded`/
  `checked`, `disabled`, `focusable` (roving tab stop), and `data` state flags. `Role` is core's
  own enum; typr-ui maps it 1:1 onto `nsh_core::AccessibilityRole`.
- **Keyed by value**, never by index (ui-sdk rule). Composite keys are joined with `\u{1f}`. Core's key
  type is `Key = Rc<str>`: `SharedString` belongs to `nsh-core`, so core can't name it.

### Behaviours (ui-sdk "blocks"), only the ones typr uses

| Behaviour | ui-sdk source | Used by |
|---|---|---|
| `change`: `Controllable`, `Change`, `Reason` | kernel/change, controller | all |
| `roving_focus`: one tab stop, arrows/Home/End, orientation, RTL-free | focus/roving-focus | tree (tabs and toggle group get it from `nsh_base`) |
| `typeahead`: prefix search with timeout, Space continues a query | text/typeahead | tree, select |
| `selection`: single/multiple, choose/toggle/extend, select-all | selection/selection-model | tree, toggle group |
| `tree_collection`: `TreeCollection`, visible rows, checked strategy | lists/tree-collection, tree-checked | tree |
| `text_match`: contains / starts-with / fuzzy-ranked filtering | text/text-match, text/fuzzy | command, select (`nsh_base` owns their highlight) |

Not built, because nothing in typr uses them: popups and dismissal (`nsh_base` overlay/select already handle
these), drag-and-drop, the agent bridge/WebMCP, and RTL.

### Primitives

`Toggle`, `ToggleGroup`, `Tabs`, `Tree`, `Command`, `Select`, `Switch`, `Checkbox`, `Input`
(value + clear). Segmented, button, badge, surface, table, rows, prose and source have no
behaviour of their own beyond `nsh_base`'s, so they stay as styled parts only.

### The `nsh` feature

Plain enums (reasons, modes, orientations, check strategy, checked state) move into core with
`#[cfg_attr(feature = "nsh", derive(PropEnum))]`, and `nsh-core` becomes an optional dependency
(the derive emits `::nsh_core::` paths). typr-ui turns the feature on and re-exports those enums at
their current paths. Types that carry strings or `Prop`s (events, `*State`, `*Props`, `*Api`) stay in
typr-ui and convert from core's `Rc<str>` values. Without the feature, `cargo tree -p typr-ui-core -e normal`
shows no `nsh-*`.

## typr-ui: the renderer only renders

- Each component builds its primitive and calls one adapter,
  `bind_keys(primitive)`, which turns `keymap()` into `on_key_with` handlers and applies each
  `Outcome` (emit events, move focus). It also sets role/state from `*_attrs`.
- Components choose tokens, motion and layout from the attrs (ui-sdk's "style from state"). No key
  handler, focus move or role is written in a component file.
- `tokens.rs`, `motion.rs`, `size.rs` and `theme.json` move here (`nsh.json` `"theme"` path
  updated). `theme.json` plays the part of ui-sdk's `web.css`.
- App-specific helpers stay in `typr`: `tree::label_with_due` moves to `screens/sidebar.rs`.

## Guardrails

- **Core is toolkit-free:** a test runs `cargo tree -p typr-ui-core -e normal` and fails on any
  `nsh-` line (same as the typr-core rule in `project-structure/spec.md`, which gains a requirement
  for it).
- **Renderer only renders:** `scripts/check-tokens.sh` gains a check that `on_key_with(` and
  `.role(` appear in `crates/typr-ui/src` only inside `adapter.rs`.
- **Screens unchanged:** the existing screen checks keep their paths.

## Tests

- Each behaviour and primitive gets plain `#[test]`s in typr-ui-core (no engine): keys → outcome,
  controlled vs default, refused changes, reasons.
- The existing headless engine suites (`crates/typr/tests/{tree,toggle,tabs,select,command,input,
  button,switch,segmented,rows,size,theme}.rs`, about 50 tests) move to `crates/typr-ui/tests`
  unchanged except for imports. They are the regression gate for each extraction.
- **Break it on purpose** (ui-sdk testing.md): for each primitive, the plan names one mutation, for
  example dropping a reason or making the roving stop skip disabled items, and checks that a core test
  fails on it before the mutation is reverted.

## Order (each step lands green on the workspace gate)

1. Lift-and-shift `ui/` → `crates/typr-ui` (+ re-export, tests, theme path). No behaviour change.
2. Create `typr-ui-core` with `change` and the `nsh` feature + toolkit-free test.
3. Extract `tree_collection` (already pure) and then `Tree`, the largest win and the proof of the shape.
4. `roving_focus` + `selection` → `ToggleGroup`, `Toggle`, `Tabs`, `Segmented`.
5. `typeahead` + `listbox` → `Command`, `Select`.
6. `Switch`, `Checkbox`, `Input`; then turn on the adapter-only guardrail.

## Out of scope

Visual changes, new components, the agent bridge, RTL, and replacing `nsh_base` controls that already
do the job.
