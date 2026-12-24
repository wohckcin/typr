# typr

A local-first flashcard app in the shape of Mochi: write markdown cards, review them on a spaced
schedule, keep every byte on your own disk. Built on [Native Shell](https://nsh.dev).

Status: the port from Rune to Native Shell is merged; what the app promises lives in
`docs/specs/`, and plans in flight in `docs/plans/`.

## Layout

Two crates in one workspace, so the backend can be tested and reused without a graphics stack:

| Crate | What it is | Normal dependencies |
|---|---|---|
| `crates/typr-core` | scheduling, sessions, sides, templates, the SQLite library | `rusqlite`, `thiserror`, `unicode-normalization`, `serde`, `serde_json`, `zip` |
| `crates/typr` | the app shell and root (`src/shell/`), its pages (`src/pages/`), its own components (`src/components/`: sidebar, embeds), the scope a sidebar key names (`src/scope/`) and its `ui` layer (`src/ui/components/`: styled components over `nsh_base` controls; `src/ui/foundation/`: tokens, motion, sizes; `theme.json`) | `typr-core`, `nsh-core`, `nsh-base`, `nsh-icon`, `nsh-icon-lucide`, `nsh-platform-macos` or `nsh-platform-linux`, `tracing`, `thiserror`, `time` |

The backend resolves no directories and reads no time zone: `Db::open` takes a path and every
study-day query takes an offset, both supplied by the app in `crates/typr/src/paths.rs`.

Pages and components are drawn only from `crates/typr/src/ui`, and only with the theme's tokens: `tests/tokens.rs`
fails on a spacing, type, radius or colour literal, or on a `nsh_base` control used directly.

## Development workflow

**Where intent lives**

- `docs/specs/` — what the app promises; hand-curated, not generated.
- `docs/specs/<filename>.md` — design documents (brainstorming output), flat files at the root of `docs/specs/`.
- `docs/plans/` — implementation plans (writing-plans output).

These are the superpowers skill defaults. The 18 capability specs live in named subdirectories of `docs/specs/`; design documents are flat files at its root, not inside a subdirectory.

**The basic workflow**

1. **brainstorming** — Activates before building anything. Draws out what you actually want, and why, through questions that get you describing it, then plays its understanding back for correction. Small changes get agreed in chat; projects get a written design document a builder could plan from.
2. **using-git-worktrees** — Activates after design approval. Creates isolated workspace on new branch, runs project setup, verifies clean test baseline.
3. **writing-plans** — Activates with approved design. Breaks work into bite-sized tasks (2-5 minutes each). Every task has exact file paths, complete code, verification steps.
4. **subagent-driven-development** or **executing-plans** — Activates with plan. Either dispatches a fresh subagent per task with a review after each (most thorough), or implements every task inline in the current session with one fresh review of the whole branch at the end (cheapest).
5. **test-driven-development** — Activates during implementation. Enforces RED-GREEN-REFACTOR: write failing test, watch it fail, write minimal code, watch it pass, commit. Deletes code written before tests.
6. **requesting-code-review** — Activates between tasks. Reviews against plan, reports issues by severity. Critical issues block progress.
7. **finishing-a-development-branch** — Activates when tasks complete. Verifies tests, presents options (merge/PR/keep/discard), cleans up worktree.

The agent checks for relevant skills before any task. Mandatory workflows, not suggestions.

**Other flows**

| Work | Flow |
|---|---|
| Bug | systematic-debugging → test-driven-development → verification-before-completion |
| Review | requesting-code-review → receiving-code-review |
| Isolation/parallel | using-git-worktrees → dispatching-parallel-agents |

## Prerequisites

- [mise](https://mise.jdx.dev), which installs the pinned tools: Rust `1.100.1` with `rustfmt` and
  `clippy`, and the `nsh` CLI `0.11.0`, all from `mise.toml`.

  ```sh
  mise install     # Rust and nsh, at the versions mise.toml pins
  mise exec -- nsh test tests/desktop.test.tsx   # or activate mise in the shell and drop `mise exec --`
  ```

  `rust-toolchain.toml` carries the same Rust pin for a machine without mise.
- **Linux only:** `libgtk-4-dev` (GTK 4.14 or newer), GStreamer's dev packages and their runtime
  libraries, to build and run; CI installs them and the screens run headless.

## Build and run

```sh
nsh run                  # the app in this system's native host
```

`TYPR_DATA_DIR` overrides the data folder; the folder and the log are resolved inside the app, after
the engine has mounted, so neither is read before there is a runtime to read it with.
`crates/typr/src/bin/typr_nsh.rs` is a harness binary for poking at the app from this crate; it is not
the run path, and it still panics on a library with no cards.

## Tests

Behaviour is tested headlessly: each test opens the app on the real engine, presses, types and reads
what is on screen. No test compares a picture with a stored one, and there are no scene files.

```sh
cargo test --workspace                  # the whole workspace, headless
cargo test -p typr appearance           # one test binary
nsh test tests/desktop.test.tsx         # the app driven through its own screens, headless
nsh test                                # the app crate's Rust tests, then the TSX files
nsh test --target macos tests/desktop.test.tsx # the same steps in an AppKit window
nsh check                               # type checks plus `cargo check --all-targets`
```

`tests/desktop.test.tsx` reads the app rather than writing to it: the real host opens the library in your
data folder, so its tests only press keys and assert what is on screen. A headless run has no data
folder, and the shell states that ("Library closed") while still showing the app. The
field's contents cannot be read back on the macOS host, so the test proves the search field is
reachable and the chord works, not what the field then holds.

`nsh test` runs the app crate's Rust tests and then the TSX files, but not `typr-core`'s. Those need
`cargo test --workspace`, and `nsh test --target` runs the TSX files only, so neither replaces it.

CI runs on Linux only: the workspace tests, and the TSX files headless. Code that builds only on macOS is
checked by building and testing on a Mac.

Appearance is checked by the styles a screen resolves to, not by pictures: `tests/appearance.rs`
renders every screen in light and dark and asserts that the same text keeps its size and weight and
resolves to the theme's colour for that appearance.

## Writing cards

A card is markdown. Two things give it structure:

- A line that is exactly `---` splits the card into sides. A study session reveals the sides in order
  and grades once, after the last one. A card with no `---` is a note: it never enters a queue.
- `{{hidden text}}` hides text until you reveal it. One unnumbered span is one prompt; numbered
  spans `{{1::this}}` and `{{2::that}}` are separate prompts, each with its own schedule.
- Hidden text wins over the separator: a card that hides text is asked as hidden text, however many
  lines of `---` it holds.
- Spans inside fenced code blocks and inside `backticks` are literal text, not hidden text.

### The three syntactic forms

| Form | What it does |
|---|---|
| A line of `---` | Starts the next side. One separator splits every card in a deck, so the renderer splits the rendered text, not the template. |
| `{{hidden text}}` | Hides text until you reveal it; `{{1::this}}` numbered groups are separate prompts. |
| `<<Field>>` | A template field, filled per card from the field table. `{{#Field}}…{{/Field}}` shows the block only while the field has a value. |

A card whose deck (or its own settings) carries a template is rendered from it: its text is the
template with the fields filled in, stored as it renders, so a review never re-derives it.

## Scheduling

Two schedulers answer a grade. The fixed one is the default and the one every earlier library was
scheduled with: a first success waits ten minutes, a repeated one stretches by two and a half, a miss
falls back to ten minutes. The other is FSRS-5, which keeps a stability and a difficulty per prompt
and schedules from them against a target recall.

Both are set in the `settings` table. Every key, its range and its default:

| Key | Values | Default | What it does |
| --- | --- | --- | --- |
| `new_per_day` | 0 to 1000 | `20` | new cards a new-card session offers |
| `learning_step_minutes` | 1 to 1440 | `10` | how long a missed card waits before it comes back |
| `max_interval_days` | 1 to 3650 | `365` | the longest interval either scheduler will set |
| `scheduler` | `fixed`, `fsrs` | `fixed` | which scheduler answers a grade |
| `retention` | 70 to 97 | `90` | the recall FSRS aims at; higher means sooner |
| `fsrs_weights` | nineteen positive numbers | the FSRS-5 defaults | what the optimiser produced |
| `reverse_default` | `0`, `1` | `0` | whether a new card is reviewed both ways |
| `theme` | `system`, `light`, `dark` | `system` | the window's appearance; the app follows this, not `nsh.json`'s `appearance`, and `system` follows the desktop |
| `preview_font_size` | 10 to 28 | `14` | body text size in the editor's preview |

A value is validated before it is written: a number outside its range, a theme or scheduler the
reader does not know, or a weight list that is not nineteen positive numbers is refused, the screen says which setting and which value, and the old setting stays.
A value edited into the file by hand is read through the same validators, so a library with a bad row
reports the key and text instead of silently replacing it.

The history can be exported for tuning — `Db::export_reviews` returns CSV, one row per record, in the
schema the FSRS optimiser reads.

## Views and decks

A view is a list you keep: a deck's subtree, a search, a tag, a card mode and an order, saved under a
name. Decks nest, and every card belongs to exactly one deck. Tags are paths: `spanish/verbs` is one
tag with two segments, listed under `spanish`, and filtering by `spanish` includes the cards tagged
with any of its children.

`[[Name]]` refers to another card; the store resolves it when the card is saved, preferring the card's
own deck, then the decks above it, then the whole library.

## Importing from Mochi

Settings → Import & Export → Import archive reads a `.mochi` file that Mochi exported: a zip holding
`data.json` (Transit) or `data.edn`, [format version 2](https://mochi.cards/docs/import-and-export/mochi-format-reference/),
and the media its cards name. `data.json` is read when both are there. An import lands whole or writes
nothing, and a refusal names the record or file that caused it.

| In the archive | In typr |
|---|---|
| decks | decks with their nesting; a sub-deck exported without its parent lands at the top level; two decks of one name under one parent are refused |
| cards | cards in the order of their `:pos`, then of the archive |
| a template and its fields | the card's own template and fields, or the filled text without the template when the template cannot spell the name of a picture's copy, as when the copy had to be renamed; a field called `Name` or `Deck` becomes `Name field` or `Deck field`, because typr computes those two |
| `<<#Field>>…<</Field>>` | `{{#Field}}…{{/Field}}`; `<<^Field>>` has no counterpart and stays as text |
| reviews | records of the card's `fwd` prompt, or of every hidden-text group; a date after now is recorded as now, one before 1970 is refused, and typr computes the due date |
| `@media/file`, `![](file)` | one copy in `attachments/` for each file, however many cards use it; a file the archive lacks refuses the import |

A file inside the archive may be 64 MiB, and the pictures 2 GiB together. Mochi's tags, card names and
links by card id are not imported.

## Where the app keeps its data

The app's data folder comes from Native Shell; `TYPR_DATA_DIR` overrides it. Inside it:

| Path | What it holds |
|---|---|
| `typr.sqlite3` | the library: decks, cards, tags, settings and review history |
| `attachments/` | the pictures a card's markdown references |
| `logs/` | the app's log, one file a day, the last seven kept; `TYPR_LOG` sets what is logged |
