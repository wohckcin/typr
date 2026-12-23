# sidebar Specification

## Purpose

Give the library screen a resizable, collapsible Mochi-style navigation rail that shows where the user is and what is waiting: the Jump-to search trigger, top navigation (`Home`, `Due today`, `All cards`), collapsible `Decks`, `Tags`, and `Views` trees, and a sticky footer bar of `Settings`, `Archived` and `Trash`, with a closed-library notice under it when the store fails to open.

## Requirements

### Requirement: The sidebar is resizable and collapsible

The sidebar SHALL default to `240` points wide, SHALL allow pointer resizing between `180` and `360` points via a vertical splitter handle, and SHALL collapse and restore via a toggle button and keyboard shortcut. When collapsed, a compact unhide control SHALL sit in the top-left of the work area.

#### Scenario: Dragging the splitter resizes the sidebar
- **WHEN** the user drags the splitter between the sidebar and the work area
- **THEN** the sidebar width updates within `180..=360` points and the work area adjusts beside it

#### Scenario: Collapsing hides the column and offers unhide
- **WHEN** the user activates the collapse toggle
- **THEN** the sidebar hides and an unhide button appears in the top-left of the work area

Known limits: keyboard resizing is not available (`nsh_base` 0.8.0 handles take pointer and screen-reader increment/decrement only; keys reach inputs and surface bindings only), and sidebar width and collapsed state are not persisted yet.

### Requirement: The sidebar groups navigation, decks, tags, views, and utilities

The sidebar SHALL hold, top to bottom:
1. The quick-search trigger (`Search…` / `Jump to…` with its chord from the keymap table).
2. The top navigation rows: `Home`, `Due today`, and `All cards`.
3. A collapsible `Decks` section with nested decks and a `New Deck` row.
4. A collapsible `Tags` section listing nested tag paths with card counts.
5. A collapsible `Views` section listing saved views, showing the `Views` heading with count `0` and a `New view` action even when no saved view exists.
6. A sticky bottom footer: one horizontal bar of icon buttons, `Settings` on the left and `Archived` and `Trash` on the right. Only when the library could not be opened, a closed-library state row under a hairline follows the bar.

#### Scenario: Groups appear in order
- **WHEN** the library screen is drawn
- **THEN** the quick-search trigger sits at the top, followed by `Home`, `Due today`, `All cards`, `Decks`, `Tags`, `Views`, and the sticky bottom footer

#### Scenario: Empty Views still shows its heading and action
- **WHEN** no saved view exists
- **THEN** the `Views` heading is drawn with count `0` and a `New view` action

### Requirement: A row is one target

Every sidebar row SHALL be a single press target at least 24 points tall, spanning the column's width minus the inset, with a rounded fill on hover and on selection. A row's label SHALL start at the same horizontal offset as every other row at the same depth in the same group, so a column of labels reads straight.

#### Scenario: Pressing anywhere in a row acts
- **WHEN** the pointer presses a row 2 points from its left edge
- **THEN** the row's action runs, exactly as it does when the label is pressed

#### Scenario: Labels line up
- **WHEN** the sidebar draws the `Home`, `Due today` and `All cards` rows
- **THEN** all three labels begin at the same horizontal offset

### Requirement: Rows state how much work they hold

`Due today` and every deck row SHALL show the number of prompts due (in that deck's subtree for decks) right-aligned as a badge, and SHALL show no count when zero. `Tags` rows SHALL show their card counts right-aligned.

#### Scenario: A deck with work shows its count
- **WHEN** one card under `Spanish` is due and another is not
- **THEN** the `Spanish` row shows `1`

#### Scenario: A quiet deck shows nothing
- **WHEN** no card under a deck is due
- **THEN** that deck's row draws no count

### Requirement: Nested decks and tags can be folded away

A deck or tag row with children SHALL offer a fold control that hides every descendant row. Collapsed state SHALL survive a refresh of the library and SHALL NOT be written to the database.

#### Scenario: A collapsed deck hides its children
- **WHEN** a deck with one child is collapsed
- **THEN** the child row is not drawn, and the parent row still shows its own count

#### Scenario: Collapse survives a reload of the snapshot
- **WHEN** the library refreshes while a deck is collapsed
- **THEN** the deck is still collapsed

### Requirement: The active row is marked by its fill

The selected sidebar row SHALL carry a filled selection background and full-contrast foreground. Colour alone SHALL NOT be the only difference.

#### Scenario: The selected deck and its siblings differ
- **WHEN** deck `A` is selected and deck `B` is not
- **THEN** the `A` row carries a background fill while the `B` row does not

### Requirement: The search trigger opens Jump-to and shows its chord

The top search trigger SHALL read its chord from the keymap table (`⌘K`) and display it as a keycap. Pressing it SHALL open the centered Jump-to modal, which lists decks, then commands, then cards, and searches the whole of each card.

#### Scenario: The trigger shows what to press
- **WHEN** the sidebar is drawn and the keymap binds the palette to `⌘K`
- **THEN** the search trigger draws that chord as a keycap

### Requirement: The footer reports a closed library

When the store could not be opened, the sticky footer SHALL display a danger-toned dot and text beginning `Library closed` naming the failure reason. An open library SHALL show no state row.

#### Scenario: A closed library reads as a problem
- **WHEN** the store could not be opened
- **THEN** the footer draws the danger dot and names the reason beside `Library closed`

### Requirement: A row carries a leading icon

Every navigation, deck, tag, and view row, and every footer button, SHALL draw a decorative Lucide icon before its label, hidden from screen readers so the row's label and count are announced once.

#### Scenario: The icon is not announced
- **WHEN** a screen reader reads the `Due today` row
- **THEN** it hears `Due today` and its count, and no name for the icon

### Requirement: Home, Due today, and All cards filter the workspace

- `Home` SHALL open the Dashboard screen (landing on `All cards` until the Dashboard is wired).
- `Due today` SHALL list every studyable card with a prompt due now.
- `All cards` SHALL list every active non-trashed card across studyable decks, including notes and future-scheduled cards.

#### Scenario: Due today excludes future cards
- **WHEN** one card is due now and another is scheduled next week
- **THEN** `Due today` shows only the first card while `All cards` shows both

#### Scenario: Trashed and archived cards stay out
- **WHEN** a due card is trashed and another sits in an archived deck
- **THEN** neither appears in `Due today` or `All cards`

### Requirement: Decks and views can be created from the sidebar

Pressing `New Deck` SHALL turn the row into an inline name input creating a top-level deck on Enter (trimmed) or cancelling on Escape/blank. Pressing `New view` SHALL capture the current workspace filter under a chosen name.

#### Scenario: Naming a deck creates it
- **WHEN** the user presses `New Deck`, types ` Spanish ` and presses Enter
- **THEN** a top-level deck named `Spanish` exists, is in the deck tree and is selected

#### Scenario: A closed library cannot make decks
- **WHEN** the library is closed
- **THEN** `New Deck` is disabled

### Requirement: The utility buttons open their surfaces

`Archived` SHALL filter the workspace to archived cards and archived decks; `Settings` SHALL open the Settings modal; `Trash` SHALL open the Trash view.

#### Scenario: Trash opens its screen
- **WHEN** the `Trash` button is pressed
- **THEN** the trash screen is shown and the `Trash` button is selected
