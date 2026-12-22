# transfer Specification

## Purpose
Owns moving material in and out of a library: the library itself as one file that reopens exactly, a Mochi export to bring in, and the text formats people read and edit outside the app. An import either lands whole or writes nothing, and an export never disturbs the library it came from.

## Requirements

### Requirement: A library exports as one file that reopens

The system SHALL export the whole library as one file that opens as a library on another machine,
including decks, cards, fields, masks, tags and every review record, SHALL name the pictures its cards
use without carrying their bytes, and SHALL NOT alter the exporting library.

#### Scenario: The round trip is lossless

- **WHEN** a library holding two decks, twenty cards, three images and fifty review records is exported
  and the export is opened
- **THEN** every card, prompt, due date, field, mask and record is present and equal, and each picture a
  card names still shows if the attachments folder travelled beside the file

#### Scenario: A picture doesn't travel inside the file

- **WHEN** an export is opened on a machine without the attachments folder
- **THEN** its cards and their pictures' names are there, the pictures themselves are not, and the
  screen says so rather than drawing an empty picture

#### Scenario: Exporting does not write to the library

- **WHEN** a library is exported
- **THEN** its own file's modification time and schema version are unchanged

### Requirement: A Mochi export can be imported

The system SHALL import a Mochi export (a zip of `data.json` in Transit or `data.edn`, format version 2,
and its media) into the current library, SHALL create its decks with their nesting and names, SHALL
create its cards with their text, templates and fields in the order of their positions, SHALL copy each
file its cards name into the attachments folder once and point every reference at the copy, and SHALL
import each card's review history as records of its `fwd` prompt or, for a card that hides text, of every
group. It SHALL read `data.json` when both files are present, and SHALL ignore keys it does not know.

#### Scenario: Decks and cards arrive whole

- **WHEN** a Mochi export of three nested decks and forty cards is imported
- **THEN** the three decks exist with their nesting, each card sits in its deck, and the library holds
  forty more cards

#### Scenario: A sub-deck exported alone

- **WHEN** a deck names a parent the archive does not hold
- **THEN** it is imported at the top level with its cards, while decks that nest in a loop refuse the archive

#### Scenario: History arrives with its grades

- **WHEN** an imported card has ten Mochi reviews, mixed remembered and forgot
- **THEN** the card holds ten records with the matching grades and times, and its due date follows from
  its most recent record

#### Scenario: A review of hidden text grades every group

- **WHEN** an imported card with two hidden-text groups was reviewed once in Mochi
- **THEN** each group's prompt holds one record with that grade and time

#### Scenario: A review from the future does not freeze its card

- **WHEN** an imported review is dated after the import
- **THEN** it is recorded at the time of the import, and a review dated before 1970 refuses the archive

#### Scenario: A shared picture is copied once

- **WHEN** a hundred cards of an export name one picture
- **THEN** the attachments folder gains one file and every card names it

### Requirement: An unrecognised archive is refused whole

The system SHALL read an import file's shape before writing anything, SHALL refuse a file it cannot
recognise with a message naming what it found, and SHALL leave the library unchanged when it refuses.

#### Scenario: A truncated archive imports nothing

- **WHEN** a Mochi export is truncated mid-file and imported
- **THEN** the library holds exactly the cards it held before, and the failure names the unreadable part

#### Scenario: A newer export version is refused

- **WHEN** the archive declares a format version this build does not know
- **THEN** the import is refused with that version in the message

#### Scenario: A missing picture is refused

- **WHEN** a card names a file the archive does not hold, as an image's destination or with `@media/`, in its
  own text or in what its template and fields spell together
- **THEN** the import is refused with that file in the message, and no deck, card or picture is left behind

#### Scenario: A blank picture field keeps the template

- **WHEN** a template reads `![](@media/<<Picture>>)` and a card leaves `Picture` empty or does not have it
- **THEN** the card is imported with its template and shows no picture

#### Scenario: Ordinary text refuses nothing

- **WHEN** a card links to `notes.txt`, or its text reads `see @media/cat.png.` and the archive holds `cat.png`
- **THEN** the card is imported: a name is looked up as written, then percent-decoded, then without the
  punctuation after it, and an ordinary link is no reference

#### Scenario: A card listed twice

- **WHEN** the archive lists one card in its deck and again beside the decks
- **THEN** it is imported once, while two different cards with one id refuse the archive

#### Scenario: An archive Mochi did not write is refused

- **WHEN** the file holds neither `data.json` nor `data.edn`
- **THEN** the refusal says to export the deck from Mochi

#### Scenario: A hostile archive is bounded

- **WHEN** an archive entry inflates past 64 MiB, its pictures pass 2 GiB together, or its data nests past
  128 levels in `data.edn` or 127 in `data.json`
- **THEN** the import is refused and leaves no picture behind

### Requirement: Text formats import and export

The system SHALL export a deck's cards as CSV with a documented header and as Markdown that holds each
card after a `<!-- typr:card -->` line with its separator and hidden-text syntax preserved, SHALL import
that Markdown with every card whole, SHALL split a Markdown file without that line on blank lines, and
SHALL import a CSV whose header names the columns into a
chosen deck, mapping sides, tags and fields.

#### Scenario: A CSV round trip keeps the sides

- **WHEN** a two-sided card with two tags is exported to CSV and imported into the same deck
- **THEN** the imported card has the same sides and tags

#### Scenario: Markdown keeps the syntax

- **WHEN** a card with a separator and a hidden-text group is exported to Markdown
- **THEN** the file holds `---` and `{{1::…}}` verbatim, and importing it reproduces the same prompts

#### Scenario: A Markdown round trip keeps cards whole

- **WHEN** cards holding blank lines, or a line reading `<!-- typr:card -->`, are exported to Markdown and
  the file is imported, with LF or CRLF endings
- **THEN** each card arrives once with the same text, its line endings as LF

#### Scenario: A Markdown file without card lines

- **WHEN** a Markdown file holding no `<!-- typr:card -->` line is imported
- **THEN** each block between blank lines becomes a card, and a first `# ` line followed by a blank line is
  not one

#### Scenario: Text above the first card line

- **WHEN** a Markdown file holding `<!-- typr:card -->` lines has text above the first of them besides the
  deck heading
- **THEN** that text is imported as one card, without the blank lines around it

#### Scenario: Imported text is kept under a template

- **WHEN** a Markdown or CSV file is imported into a deck with a template in force
- **THEN** each card keeps its text, and a CSV row's field values are stored beside it

#### Scenario: An exported templated deck follows its template again

- **WHEN** a CSV row's text is what the template in force renders from the row's field values, or is blank
- **THEN** the card's text comes from the template and those values, and follows a later change of either

#### Scenario: Imported text is kept when its deck gains a template

- **WHEN** a card is imported with text and field values into a deck with no template, and the deck gains
  one later
- **THEN** the card keeps its text and its values until a field is saved

#### Scenario: A CSV without a header is refused

- **WHEN** the chosen file's first line is not the expected header
- **THEN** nothing is imported and the failure names the missing columns
