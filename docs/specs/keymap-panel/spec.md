# keymap-panel Specification

## Purpose

How typr decides which key does what, and how it tells the user: one table declares every binding once, so a chord cannot mean two things on a screen, the shortcut panel can only list what is really bound, and a control can show the key that runs it.

## Requirements

### Requirement: One table declares every binding

The system SHALL declare each command's key chord and surface in one table, SHALL dispatch keys through that
table, and SHALL draw keycap hints from it, so that no chord is handled anywhere else. A chord SHALL reach the
toolkit as the toolkit's own keystroke text, written by `nsh_core::keymap::Keystroke`.

#### Scenario: A chord in the table works everywhere it applies

- **WHEN** the table binds a chord on the library surface and the library is open
- **THEN** pressing the chord runs that command

#### Scenario: A chord absent from the table does nothing

- **WHEN** a key that the table does not bind is pressed on a surface
- **THEN** nothing happens and no error is shown

#### Scenario: Every chord is a keystroke the toolkit parses

- **WHEN** any chord of the table is turned into its keystroke text
- **THEN** `Keystroke::parse_with` accepts that text


### Requirement: A chord cannot mean two things on one surface

The system SHALL reject, in a test, any table that binds one chord to two commands on the same surface, and
SHALL allow the same chord to differ between surfaces.

#### Scenario: A duplicate is refused

- **WHEN** a chord is bound twice on the library surface
- **THEN** the test fails and names both commands

#### Scenario: The same chord may differ per surface

- **WHEN** one chord is bound to reveal in the session and to something else in the editor
- **THEN** the table is accepted and each surface dispatches its own command


### Requirement: The shortcut panel lists the bindings it can run

The system SHALL open a panel on the shortcut key that lists every binding for the current surface and the
surfaces reachable from it, grouped by surface, SHALL offer a text filter over the labels, and SHALL NOT list a
binding the current surface cannot run.

#### Scenario: The panel opens and closes on the same key

- **WHEN** the shortcut key is pressed and then pressed again
- **THEN** the panel opens and then closes

#### Scenario: The shortcut key is typed into a filter that has text

- **WHEN** the filter has text and the shortcut key is pressed, or replaces that text
- **THEN** the key is typed and the panel stays open

#### Scenario: Filtering narrows the list

- **WHEN** the user types a word into the panel's filter
- **THEN** only bindings whose label matches are listed


### Requirement: An action shows its keycap

The system SHALL draw the binding's keycap beside any action that has one, in the session's binding row and on
the controls that trigger it, so the keyboard model is visible without opening the panel.

#### Scenario: The reveal action carries its key

- **WHEN** the session screen is drawn before the first reveal
- **THEN** the reveal action shows the key that reveals


### Requirement: Jump to opens decks, commands and cards

The system SHALL open Jump to on the palette chord, SHALL list the live decks, then the library's commands that
can run, then every live card, SHALL narrow that list as the user types, matching a card on all of its text,
and SHALL run or open the chosen row on Enter.

#### Scenario: Typing narrows and Enter runs

- **WHEN** Jump to is open and the user types enough of a command's name to select it and presses Enter
- **THEN** that command runs and Jump to closes

#### Scenario: A command is not buried under cards

- **WHEN** the typed words are in a command's name and in a card's text
- **THEN** the command is listed before the card

#### Scenario: A card is found by a later side

- **WHEN** the user types words that only a card's second side holds
- **THEN** the card is listed

#### Scenario: An unavailable command is not offered

- **WHEN** Jump to is opened
- **THEN** session-only commands are not listed
