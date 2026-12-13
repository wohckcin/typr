# design-review Specification

## Purpose

Make the app's visual language hold up under measurement rather than under an audit note: every text role
legible in both appearances, one primary action per surface and one primary fill across the app, states
that differ from each other, a review card that holds its content instead of empty space, empty screens
that are designed, titlebar-less full-height chrome where sidebar and work-area surfaces reach the top
border, and aligned sidebar and control spines. Each requirement here is proven by a computed contrast
ratio, a resolved style, or a captured frame of the running app.

This spec reflects both the initial 2026-12-13 review of 24 frames captured on the macOS host and the
follow-up verification pass. It adds the requirements that were missing and amends the requirements in
`visual-language/spec.md` and `sidebar/spec.md` that produced defects.

## Evidence the requirements are written against

Frames: `/tmp/typr-review/` — Dashboard, Deck workspace (Grid), Card editor (modal), Study (prompt and
revealed), Settings (General, Review & FSRS), Trash, Due today, Jump-to, at `1440 × 900` (Light and Dark)
and `720 × 520` (Light). Captured with `.claude/skills/run-typr/shoot.sh` and `nsh test nsh.json --target
macos`, seeded library, one viewport and appearance per run.

Contrast is WCAG 2.1 relative luminance, computed from `crates/typr/theme.json` with alpha composited over
the surface the text is drawn on. Measured today:

- light `muted-foreground`: **3.71:1** on `background`, **3.62:1** on `sidebar` (dark: **5.89:1** on `background`, **6.47:1** on `sidebar`);
- `primary-foreground` on `primary` `rgb(44,127,246)`: **3.84:1** light / **3.41:1** dark;
- dark `destructive`: **3.39:1** on `destructive-surface`, **3.55:1** on `background`;
- `tag-foreground` on `tag-surface`: light **2.77:1** on `background` / **2.71:1** on `sidebar`; dark **3.96:1** on `background` / **4.33:1** on `sidebar`;
- light `kbd-foreground` on `kbd-surface`: **4.11:1** on `background` / **3.99:1** on `sidebar`;
- `card-dashed-foreground` on `background`: light **1.99:1** / dark **2.60:1**;
- `input-placeholder` on `input`: light **1.97:1** / dark **3.15:1**;
- disabled `Primary` / `Inverted` at `opacity(0.5)`: light **1.39:1** / **1.65:1**, dark **2.80:1** / **1.95:1** (`Toggle` and `Switch` also dim via `opacity(0.5)`);
- `ToggleGroup` track (`muted`) vs `background`: **1.11:1** light / **1.20:1** dark; selected segment (`card`) vs track: **1.11:1** light / **1.20:1** dark (`button-border` **1.30:1** light / **1.66:1** dark).

Layout and chrome defects observed in the captures and source:

- `crates/typr/src/shell/mod.rs` places `.pt(bar)` on the outer root `view().bg(tokens::background)`, painting a `32pt` strip above the sidebar and Study's `review-backdrop`, and hardcodes `tokens::traffic_light_inset()` (`76pt`) instead of `title_bar().left`.
- `crates/typr/src/components/sidebar.rs` renders `Local Library` via `tile()` with a `22pt` circular icon (`p_1` + `IconSize::Sm`, label at `x = 38pt`, height `30pt`) while `Archived`, `Settings`, and `Trash` use `ListRow` with a `16pt` `IconSize::Md` icon (label at `x = 32pt`, height `28pt`) — a `6pt` label shift and `3pt` icon-center shift — and `row_view` places a non-zero `Trash` badge outside `list_row()`.
- `crates/typr/src/ui/components/toggle.rs` renders `gap_2()` + an empty `text(props.label)` even for icon-only toggles, pushing view-switcher icons off-center left (`z-switcher.png`).
- `crates/typr/src/pages/editor/mod.rs` puts `source_pane` and `preview_pane` directly against `editor_split` with no horizontal padding (`|Preview` collision) and mixes control heights in the editor header (`z-editor-toolbar-light.png`).
- `crates/typr/src/ui/components/tree.rs` only reserves the `16pt` chevron lane on folders, shifting parent decks `24pt` right of leaf siblings.
- At `720 × 520`, the Dashboard heatmap clips the `Jul` month label mid-glyph (`z-720-activity-right.png`) and the Deck header search truncates `Search cards /` to `Search car`.

## Requirements

### Requirement: Every text role meets its contrast floor in both appearances

The system SHALL compute the WCAG 2.1 contrast of every text role against the surface it is drawn on, with
alpha composited over that surface, in both the light and the dark appearance, and SHALL fail rather than
report when a role falls below its floor: `4.5:1` for text under `24` points and for a filled action's
label, and `3:1` for text at `24` points or more or bold at `18.66` points or more. The `4.5:1` floor
SHALL apply to every drawn text role: `foreground`, `muted-foreground`, `sidebar-foreground`, `destructive`
(on `background` and `destructive-surface`), `tag-foreground` (on `tag-surface` over `background` and
`sidebar`), `kbd-foreground` (on `kbd-surface` over `background` and `sidebar`), `card-dashed-foreground`,
`input-placeholder` (on `input`), and filled-action labels (`inverted-foreground` on `inverted`). Active or
selected control indicators, switch tracks (`switch-off` and `switch-on`), focus rings, and icon-only
control glyphs/states SHALL meet `3:1` against their surroundings, distinct from Mochi's decorative
structural hairlines (`border`, `card-border`, `sidebar-border`).

#### Scenario: The secondary text is readable in the light appearance

- **WHEN** the contrast of `muted-foreground` over `background` and `sidebar` is computed for the light theme
- **THEN** both are at least `4.5:1`, because it carries labels, descriptions, timestamps, breadcrumbs and empty-state copy at `12`–`14` points

#### Scenario: A filled action's label is readable

- **WHEN** the label on the primary fill (`inverted-foreground` on `inverted`) is composited and measured
- **THEN** it reaches `4.5:1` at every size the app draws it

#### Scenario: Secondary, status, badge, keycap, dashed-tile, and placeholder text stay readable

- **WHEN** dark `destructive` (on `background` and `destructive-surface`), `tag-foreground` (on `tag-surface`), `kbd-foreground` (on `kbd-surface`), `card-dashed-foreground`, and `input-placeholder` (on `input`) are composited and measured in both appearances
- **THEN** each meets `4.5:1`

#### Scenario: The two appearances are balanced

- **WHEN** the same role is measured in the light and the dark theme
- **THEN** every text role meets `4.5:1` in both appearances, and the light and dark `muted-foreground` ratios stay within `2.0` contrast-ratio points of each other

#### Scenario: The check fails a bad token

- **WHEN** a token is changed so that a role falls below its floor
- **THEN** the contrast check fails and names the role, the surface, the appearance and the computed ratio

### Requirement: A disabled control is a distinct, readable state

The system SHALL draw a disabled control (`Button`, `Toggle`, and `Switch`) as a muted surface with a muted
label that still meets `4.5:1`, SHALL NOT produce the state by fading the whole control with `opacity(0.5)`,
SHALL NOT keep a filled or elevated treatment that reads as enabled, and SHALL show neither hover nor press
while disabled.

#### Scenario: The label stays readable

- **WHEN** a `Primary` or `Inverted` control is disabled
- **THEN** its label is drawn at `4.5:1` or better against its own surface, not at half opacity

#### Scenario: Disabled is not mistaken for enabled

- **WHEN** an enabled and a disabled control of the same variant are shown side by side
- **THEN** the disabled one has no fill of the variant's colour, no elevation and no bottom border, and the difference is not carried by opacity alone

### Requirement: One primary action per surface, and it is the enabled one

The system SHALL style at most one enabled action on a surface with the primary fill, SHALL give that fill
to the action the user can take now, and SHALL NOT let an unavailable action be the loudest element on the
surface.

#### Scenario: The dashboard leads with what can be done

- **WHEN** no card is due and three cards are new
- **THEN** `Study new` carries the primary fill and `Review` is disabled in the quiet disabled treatment

#### Scenario: Grading leads with the positive action

- **WHEN** a review answer is revealed
- **THEN** `Remembered` carries the primary weight and `Forgot` is a quiet control whose only strong colour is its own red text

#### Scenario: The deck header keeps its one action

- **WHEN** a deck has cards to review
- **THEN** `Review new N` remains the only primary fill on the header, and `New card` stays secondary

### Requirement: One primary fill across the app

The system SHALL have exactly one variant that means "the strongest enabled action" — `Variant::Inverted`,
whose `inverted` fill holds a white label at the contrast floor without a token change — and every screen
SHALL use it for that meaning. Two fills SHALL NOT compete for it, and a secondary action SHALL NOT wear it.
Blue `primary` SHALL mean selection, not action: selected rows, text selection, input selection, the grid's
selected ring and the diagram's chosen node keep it, and it SHALL NOT be the fill of a button.

#### Scenario: Three screens agree

- **WHEN** the strongest enabled action is found on the dashboard, in a study session and in a dialog
- **THEN** all three are drawn with `Variant::Inverted` and the same fill

#### Scenario: The primary is not decorative

- **WHEN** a surface's secondary actions are inspected
- **THEN** none of them uses the primary fill, and the primary fill appears at most once per surface

#### Scenario: Selection keeps its own colour

- **WHEN** a row, a card, a text range or a diagram node is selected
- **THEN** the selection affordance is still `selection`, and no button wears it

#### Scenario: The floating selection bar uses on-inverted quiet actions

- **WHEN** cards are picked and `components/selection_bar.rs` renders its inverted pill surface
- **THEN** the bar's six actions use a quiet on-inverted action treatment rather than repeating `Variant::Inverted` across every button on the pill

#### Scenario: A label on the selection colour is readable

- **WHEN** a control draws its chosen label on `selection` rather than on `card` — a standalone toggle's pressed state, not a segmented one
- **THEN** that label meets `4.5:1`, by drawing on the neutral primary fill or on a darkened `primary`, whichever the plan settles once

### Requirement: A selected segment is visible without its border

A segmented control SHALL read as one silhouette against the page it sits on, and its selected segment
SHALL be distinguishable from the track by at least `3:1`, by a fill step, or by a border and a shadow
together. A hairline boundary alone SHALL NOT carry the selected state. An icon-only segment SHALL center
its icon inside its pill without reserving space or gap for an empty label.

#### Scenario: The track is a control, not a gap

- **WHEN** the deck workspace's view switcher is drawn on the page background
- **THEN** the track is visibly a control (`≥1.5:1` against the page, or an explicit border), not five loose icons

#### Scenario: The current view is obvious

- **WHEN** one of the five view modes is selected
- **THEN** the selected segment differs from its neighbours by at least `3:1`, a fill step, or a border plus shadow, in both appearances

#### Scenario: Icon-only segments are centered

- **WHEN** the five view-switcher segments draw only icons
- **THEN** `Toggle` omits the empty label node and gap so each icon sits centered within its segment pill

### Requirement: The review card holds its content

The system SHALL keep the card's top edge and width fixed while the answer is revealed, SHALL reserve a
prompt band and an answer band inside the card, SHALL centre each band's content on its own vertical axis,
and SHALL keep the minimum height (`320` points, `220` points below `600` points of window height) so a
short card does not jump between cards. Short content SHALL NOT pile up in the card's top-left corner.

#### Scenario: A two-line card fills its card

- **WHEN** a prompt and a one-word answer are reviewed at `1440 × 900` and at `720 × 520`
- **THEN** the prompt sits centred in the prompt band and the answer centred in the answer band, and neither corner of the card is empty

#### Scenario: Revealing does not move the prompt

- **WHEN** the answer is revealed
- **THEN** the prompt's y-coordinate and the card's top edge and width are unchanged, because the answer's band was already reserved

#### Scenario: Tall content still expands

- **WHEN** a side's content is taller than its band
- **THEN** the card grows downward and the bands grow with it, rather than clipping or scrolling inside the card

### Requirement: The review progress spans the reading column

The review header's progress indicator SHALL be no wider than the reading column the card is drawn in,
SHALL round both ends of the track, and SHALL keep the count beside the track rather than pushed to the
window's trailing edge.

#### Scenario: The bar belongs to the card

- **WHEN** a review session is open
- **THEN** the track's leading and trailing edges sit on the card's edges, and `0 / 3` is adjacent to the track

### Requirement: An empty screen is designed, offers the next action, and shares the page's spine

An empty screen SHALL name what is missing, SHALL offer the action that fills it as a control rather than
leaving the action only in the header, SHALL sit on the page's content spine with its own title, and SHALL
be settled in the pane instead of stranded directly under the header.

#### Scenario: An empty queue offers the next thing to do

- **WHEN** nothing is due and three cards are new
- **THEN** the queue area says nothing is due and offers reviewing the new cards, and the header action and the empty state agree with each other

#### Scenario: An empty trash agrees with its own heading

- **WHEN** the trash holds nothing
- **THEN** the title and the empty state share one content inset and one alignment spine

#### Scenario: An empty library offers the first card

- **WHEN** the library holds no card
- **THEN** the empty state's action creates a card

### Requirement: Titlebar-less full-height chrome

The window SHALL use `TitleBarStyle::Hidden` with no full-width titlebar strip painted above the shell. The
sidebar's `sidebar_bg` surface and its right divider/splitter SHALL reach the window's top border (`y = 0`),
reserving `title_bar().top` inside the sidebar above `Jump to…` with a `.window_drag(true)` top region. The
work area SHALL carry its own surface (`background`, or `review-backdrop` on Study) up to `y = 0` with a
transparent `.window_drag(true)` top drag strip (`h = title_bar().top`, interactive children `.window_drag(false)`)
and SHALL NOT draw a duplicate title strip above the page's own heading. When the sidebar is collapsed, the
unhide-sidebar control SHALL sit at `title_bar().left` (from `nsh_core::element::desktop::title_bar()`, never
a hardcoded point literal) so it clears macOS traffic lights and platform window controls. OS window title
metadata (`WindowAttributes` / `current_window()`) MAY still name the active object without drawing a
visible strip.

#### Scenario: Sidebar reaches the top border

- **WHEN** the library or dashboard is rendered in the light or the dark appearance
- **THEN** `sidebar_bg` and the sidebar's right border extend continuously to `y = 0` behind the traffic lights with no contrasting horizontal strip above them

#### Scenario: Study backdrop reaches the top border

- **WHEN** a review session is open
- **THEN** `review-backdrop` reaches `y = 0` with no stacked `background`-colored strip across the top of the window

#### Scenario: Collapsed sidebar unhide clears traffic lights

- **WHEN** the sidebar is collapsed
- **THEN** the unhide button sits at `title_bar().left` inside the `title_bar().top` band, remains pressable above the drag strip, and never collides with the traffic lights

### Requirement: Sidebar rows and utility actions share one alignment spine

`Local Library`, `Archived`, `Settings`, and `Trash` in the sidebar footer SHALL share one vertical
icon-center lane, one label-start x-coordinate, one row height, and consistent `list_row()` hover and
press behavior (with no press-scale jump on `Local Library`), and trailing badges (`Local` and any non-zero
`Trash` count) SHALL render inside each row's full-width press target and hover/selection fill. Inside
`Tree`, sibling folder and leaf deck rows at the same depth SHALL reserve a consistent disclosure lane so
parent decks do not shift `24pt` right of leaf siblings.

#### Scenario: Footer labels and icons align

- **WHEN** the sidebar footer draws `Local Library`, `Archived`, `Settings`, and `Trash`
- **THEN** all four leading icons share one vertical center line, all four labels begin at the same x-coordinate, and all four rows share one height and hover/press treatment

#### Scenario: Footer badges sit inside the row target

- **WHEN** `Trash` shows a non-zero count badge
- **THEN** the badge renders inside the `list_row` press target and selection/hover fill rather than beside it

#### Scenario: Sibling folder and leaf decks align

- **WHEN** a deck group lists both a parent deck with children and a top-level leaf deck at depth `0`
- **THEN** both deck icons and deck labels start on the same vertical alignment spine

### Requirement: Editor split gutter, toolbar alignment, and narrow-viewport framing

Panes inside `editor_split` SHALL carry symmetric horizontal inner padding so the `Preview` heading and
preview cards never touch the vertical splitter line, and controls across the card editor header (`Select`,
`ToggleGroup`, `Button`, `IconButton`) SHALL align to one consistent row height and vertical center line. At
the `720 × 520` minimum window size, the Dashboard heatmap scroll viewport SHALL NOT clip month labels
mid-glyph and the wrapped Deck header toolbar SHALL keep the search placeholder readable without mid-word
truncation.

#### Scenario: Preview separates from the editor splitter

- **WHEN** the card editor is open in `Split` mode
- **THEN** horizontal padding separates the vertical splitter from the `Preview` label and preview cards

#### Scenario: Editor header controls align on one band

- **WHEN** the card editor header renders `Select`, mode `ToggleGroup`, `Save`, and icon actions
- **THEN** all header controls share one vertical center line and matching control height tier

#### Scenario: Narrow viewport framing stays readable

- **WHEN** the window is rendered at `720 × 520`
- **THEN** the Dashboard heatmap does not clip month labels mid-glyph at the scroll edge and the Deck header search field keeps its placeholder readable without truncating `Search cards` to `Search car`

### Requirement: The app declares its macOS application menu

On macOS the app SHALL declare its own application menu: the app menu with `Settings…` and `Quit`, `Edit`,
`View`, the app's own commands, `Window` and `Help`, with every command in the keymap present and showing
its shortcut and enabled state.

#### Scenario: A keymap command is reachable from the menu bar

- **WHEN** the menu bar is opened while the app is focused
- **THEN** a command such as `Review new cards` appears with its shortcut and is enabled only when its action is available

#### Scenario: Standard items are present

- **WHEN** the app menu and the `Edit` menu are opened
- **THEN** `Settings…` and `Quit` are in the app menu, and cut, copy, paste, select-all and undo are in `Edit`

### Requirement: Shortcuts and icons come from the app's components

A shortcut shown inside a control SHALL be the app's keycap component, never a character concatenated into
a placeholder or a label. A chevron, disclosure indicator, check or close mark SHALL be the `ui` `Icon`
component, never a text character.

#### Scenario: The search field shows its key the way the sidebar does

- **WHEN** the deck workspace's card search field is empty
- **THEN** its shortcut is a keycap beside the placeholder, as `Jump to…` draws `⌘K`, and the placeholder text carries no stray character

#### Scenario: The breadcrumb uses the icon family

- **WHEN** the deck header draws `Home › Spanish`
- **THEN** the separator is the app's chevron icon at the icon size, not a typographic character

### Requirement: Section counts are meaningful and consistent

A sidebar section header SHALL show a count only where the count informs a decision, SHALL treat `Decks`
and `Views` the same way, and SHALL NOT draw a zero. An empty section SHALL still be named and SHALL still
offer its action.

#### Scenario: An empty Views section is named, without a zero

- **WHEN** no view exists
- **THEN** the `Views` heading and `+ New view` are drawn and no `0` is appended

#### Scenario: Decks and Views agree

- **WHEN** the sidebar draws both sections
- **THEN** both either show their count or neither does

## Supersedes

Approving this spec amends two requirements in `visual-language/spec.md` and one in `sidebar/spec.md`:

1. **"The review surface holds one thing"** (`visual-language/spec.md`) — the top-anchored frame with the prompt in the card's upper
   left is replaced by the two-band card above. The guarantee that the card's top edge and width do not
   move on reveal is kept, and the minimum height is kept.
2. **"The sidebar groups what the user has"** (`visual-language/spec.md`), scenario *"An empty group is still named"* — the `Views`
   heading with a count of `0` is replaced by a heading and its action with no count. The empty group is
   still named.
3. **"A row is one target"** (`sidebar/spec.md`), scenario *"Labels line up"* — amended to include `Local Library` alongside
   `Archived`, `Settings`, and `Trash` on one shared icon-center and label-start spine, and to place
   trailing footer badges inside each row's full-width press target and fill.

## Decision: the primary fill is neutral `Inverted`

Decided on 2026-12-13. `Variant::Inverted` is the app's one primary: its `inverted` fill (`rgba(51,51,51,0.9)`
light, `rgba(255,255,255,0.9)` dark) already holds `inverted-foreground` at roughly `9.23:1` and `11.16:1`, so the
contrast requirement is met without touching a token. Blue `primary` stays as the selection colour.

Consequences the plan carries:

- every actual `Variant::Primary` call site moves to `Variant::Inverted`: `pages/study.rs` (`Show answer` at line 625, `Save` in `save_as_view` at line 129, and `Back to library` at line 531), `pages/editor/mod.rs` (`Save` at line 678), and `pages/editor/dialogs.rs` (`Save and leave` at line 141). `Variant::Primary` itself is then either deleted or kept only as an alias the gallery still shows, never used by a screen
- currently `Variant::Default` sites that represent the surface's single enabled primary action are promoted to `Variant::Inverted`: `pages/study.rs` (`Remembered` at line 644) and `pages/dashboard.rs` (`Study new` at line 500 when `due_today == 0 && new_available > 0`; `Review` at line 488 is already `Variant::Inverted`). `pages/settings.rs` (`Apply`) is already `Variant::Default` and stays secondary
- `components/selection_bar.rs` (lines 107, 125, 142, 203) stops repeating `Variant::Inverted` across all six buttons on the inverted floating pill and uses a quiet on-inverted button treatment
- `tokens::selection()` keeps `theme().primary` and keeps its current call sites for selection
- the standalone `Toggle`'s pressed state draws `selection_foreground` on `selection` (`3.84:1`); it takes
  the neutral fill with `inverted-foreground`, so the blue survives only where no label sits on it
- `elevation::button` and `elevation::inverted_button` become the two elevation steps: the neutral primary
  carries the stronger one, the secondary keeps the lighter one

## Verification

Each requirement names its check, and no requirement is done until its check runs:

- contrast floors — a unit test that reads `crates/typr/theme.json`, composites every drawn text role (`foreground`, `muted-foreground`, `sidebar-foreground`, `destructive`, `tag-foreground`, `kbd-foreground`, `card-dashed-foreground`, `input-placeholder`, `inverted-foreground`) over its real surfaces in both appearances, asserts each floor, and asserts light/dark `muted-foreground` ratios stay within `2.0` contrast-ratio points
- disabled, selected segment, primary fill, control size, icon centering — `crates/typr/tests/ui_gallery.rs` renders every variant, size and state (including `Button`, `Toggle`, `Switch`, and icon-only `Toggle` centering) and the assertions read resolved styles
- titlebar-less full-height chrome, sidebar footer spine & tree alignment, editor split gutter & toolbar alignment, review bands, progress column, empty-state spines, search keycap, breadcrumb, and `720 × 520` framing — `crates/typr/tests/appearance.rs` and layout/shell tests for resolved styles (`y = 0` fill, `title_bar().left` inset, shared footer x-offsets) plus captured frames at `1440 × 900` light and dark and `720 × 520` light
- the application menu — wired via `nsh_core::element::desktop::set_application_menu`, read from the macOS host while the app is focused, and asserted so every keymap command has a menu item with its shortcut and enabled state
- one primary fill — a test asserts no screen module names `Variant::Primary`, `components/selection_bar.rs` uses on-inverted quiet actions, and `tests/ui_gallery.rs` shows `Inverted` as the gallery's primary
- token hygiene — `scripts/check-tokens.sh` continues to refuse literals, including in any new `ui` code

## Known limits

Not re-checked in this round and therefore not required by it: hover, pressed and focus-ring appearance in
pictures; the List, Column, Notebook and Table views; History and Diagnostics; reduced motion; a raised
text size; screen-reader order. `nsh_core::element::desktop::set_application_menu` is available in NSH,
and a window capture cannot show the macOS menu bar, so live host menu-bar inspection is deferred to
verification time.

The card-versus-page surface step is deliberately not a requirement: `card` equals `background` in both
themes (`1.0:1`), and the cards are carried by a hairline and one step of elevation, which the review
found readable in both appearances.
