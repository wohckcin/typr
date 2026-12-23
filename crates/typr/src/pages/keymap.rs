//! The keymap panel: every binding of one surface, with its command's label and its chord.
//!
//! NSH takes a key as a keystroke string (`"cmd+k"`, `"escape"`). [`keystroke`] turns a [`Chord`] of
//! the bindings table into NSH's own [`Keystroke`], so `on_key` is registered from the one table.
//! The panel opens and closes on the shortcut chord the table declares, filters as
//! the user types, and the palette runs the first command a typed query narrows to.

use crate::keymap::{Chord, Command, Key, Mods, Surface, bindings_of, chord_of};
use crate::pages::editor::image_references;
use crate::ui::command::{CommandAction, command};
use crate::ui::jump_to::jump_to;
use crate::ui::tokens;
use nsh_core::keymap::{Key as NshKey, Keystroke, Modifiers};
use nsh_core::prelude::*;
use std::borrow::Cow;
use std::rc::Rc;
use typr_core::content::{embed, hidden, sides};
use typr_core::model::{CardKind, CardSummary, Id, Snapshot, ViewSpec, folded};

pub use crate::ui::command::CommandItem;

/// What the list is for: the palette runs the highlighted command, the shortcut panel only shows
/// the bindings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// A command palette: Return runs the highlighted item.
    Palette,
    /// The shortcut panel: the rows are the bindings, and nothing runs from here.
    Panel,
}

/// The key a shifted character is typed on: NSH names `?` as `shift+/`, so a table chord that
/// holds `?` must be written that way or `on_key` refuses it.
const SHIFTED: &[(char, char)] = &[
    ('!', '1'),
    ('@', '2'),
    ('#', '3'),
    ('$', '4'),
    ('%', '5'),
    ('^', '6'),
    ('&', '7'),
    ('*', '8'),
    ('(', '9'),
    (')', '0'),
    ('_', '-'),
    ('+', '='),
    ('{', '['),
    ('}', ']'),
    ('|', '\\'),
    (':', ';'),
    ('"', '\''),
    ('<', ','),
    ('>', '.'),
    ('?', '/'),
    ('~', '`'),
];

/// The base key of a character that needs Shift (`?` is `/`, `A` is `a`).
fn shift_base(c: char) -> Option<char> {
    if c.is_ascii_uppercase() {
        return Some(c.to_ascii_lowercase());
    }
    SHIFTED.iter().find(|(s, _)| *s == c).map(|&(_, base)| base)
}

/// Maps one keymap [`Key`] to NSH's [`NshKey`], reporting whether Shift must be added.
fn map_key(key: Key) -> (NshKey, bool) {
    match key {
        Key::Char(c) => match shift_base(c) {
            Some(base) => (NshKey::Char(base), true),
            None => (NshKey::Char(c), false),
        },
        Key::Space => (NshKey::Char(' '), false),
        Key::Enter => (NshKey::Enter, false),
        Key::Escape => (NshKey::Escape, false),
        Key::Left => (NshKey::Left, false),
        Key::Right => (NshKey::Right, false),
        Key::Up => (NshKey::Up, false),
        Key::Down => (NshKey::Down, false),
        Key::Home => (NshKey::Home, false),
        Key::End => (NshKey::End, false),
        Key::Backspace => (NshKey::Backspace, false),
    }
}

/// One table chord as NSH's keystroke, with Shift added for a character that needs it.
pub fn keystroke(chord: Chord) -> Keystroke {
    let (key, mods) = match chord {
        Chord::Key(key) => (key, Mods::NONE),
        Chord::Modified { key, mods } => (key, mods),
    };
    let (key, shifted) = map_key(key);
    let modifiers = Modifiers {
        ctrl: mods.ctrl,
        alt: mods.alt,
        shift: mods.shift || shifted,
        cmd: mods.cmd,
        ..Modifiers::default()
    };
    Keystroke { modifiers, key }
}

/// The keystroke string NSH's `on_key` takes for a command on `surface`, from the table.
pub fn keystroke_of(surface: Surface, command: Command) -> Option<String> {
    chord_of(surface, command).map(keystroke_of_chord)
}

/// One chord as the keystroke string `on_key` takes.
pub fn keystroke_of_chord(chord: Chord) -> String {
    keystroke(chord).to_string()
}

/// The items a command list shows for `surface`: one per binding, named by the command, labelled
/// by its noun, with its chord among the words the query matches and its keystroke for the row to
/// draw.
pub fn items(surface: Surface) -> Vec<CommandItem> {
    // One item per command, not per chord: a command may hold several chords (the arrows and the
    // letters both walk the library), and the list is chosen by the item's id.
    let mut listed = Vec::new();
    for binding in bindings_of(surface) {
        if let Some(item) = listed
            .iter_mut()
            .find(|item: &&mut CommandItem| item.id == binding.command.name())
        {
            let mut words: Vec<SharedString> = item.keywords.clone();
            words.push(binding.chord.to_string().into());
            *item = item.clone().keywords(words);
            continue;
        }
        let item = CommandItem::new(binding.command.name(), binding.command.label())
            .keywords([binding.chord.to_string()])
            .disabled(!binding.command.runnable())
            .shortcut(keystroke_of_chord(binding.chord));
        listed.push(item);
    }
    listed
}

/// The command list for `surface`: the palette runs the chosen command, the shortcut panel lists
/// the same bindings without running any.
pub fn panel(
    surface: Surface,
    mode: Mode,
    on_run: impl Fn(&SharedString) + Clone + 'static,
    on_cancel: impl Fn() + Clone + 'static,
) -> impl IntoElement {
    let runnable = mode == Mode::Palette;
    let label = match mode {
        Mode::Palette => "Commands",
        Mode::Panel => "Keyboard shortcuts",
    };
    panel_with_options(
        surface,
        runnable,
        mode == Mode::Panel,
        "Run a command",
        label,
        on_run,
        on_cancel,
    )
}

/// Embedded read-only shortcuts list for Settings -> Shortcuts without a duplicate section heading.
pub fn shortcuts_panel(
    surface: Surface,
    on_cancel: impl Fn() + Clone + 'static,
) -> impl IntoElement {
    panel_with_options(
        surface,
        false,
        false,
        "Filter shortcuts",
        "Keyboard shortcuts",
        |_| {},
        on_cancel,
    )
}

fn panel_with_options(
    surface: Surface,
    runnable: bool,
    show_header: bool,
    placeholder: &'static str,
    label: &'static str,
    on_run: impl Fn(&SharedString) + Clone + 'static,
    on_cancel: impl Fn() + Clone + 'static,
) -> impl IntoElement {
    // The shortcut panel, the one with its own heading, also closes on the `?` that opened it. The
    // field has the keyboard, so that `?` arrives as its text.
    let close_on_question_mark = show_header;
    let close = on_cancel.clone();
    let mut palette = command()
        .items(items(surface))
        .auto_focus(true)
        .placeholder(placeholder)
        .accessibility_label(label)
        .on_action(move |action: &CommandAction| {
            if runnable {
                on_run(&action.value);
            }
        })
        .on_cancel(on_cancel)
        .on_query(move |query: &SharedString| {
            if close_on_question_mark && query == "?" {
                close();
            }
        });
    // The standalone panel needs its own heading because it opens without a modal section header;
    // embedded inside Settings -> Shortcuts, the pane header already reads "Shortcuts".
    if show_header {
        palette = palette.header(
            view().child(
                text("Keyboard shortcuts")
                    .text_sm()
                    .text_color(tokens::muted_foreground),
            ),
        );
    }
    palette
}
/// What a Jump-to row stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Jump {
    /// Run a command.
    Command(Command),
    /// Select a deck.
    Deck(Id),
    /// Open a card.
    Card(Id),
}

/// The `Jump` an item id names: `cmd:<name>`, `deck:<id>` or `card:<id>`.
pub fn jump_of(id: &str) -> Option<Jump> {
    let (kind, rest) = id.split_once(':')?;
    match kind {
        "cmd" => Command::from_name(rest).map(Jump::Command),
        "deck" => rest.parse().ok().map(Jump::Deck),
        "card" => rest.parse().ok().map(Jump::Card),
        _ => None,
    }
}

/// The deck's name under its parents': `Spanish / Verbs`.
fn breadcrumb(snapshot: &Snapshot, deck: &typr_core::model::Deck) -> String {
    let mut names = vec![deck.name.as_str()];
    let mut parent = deck.parent;
    // A parent chain is a tree; the bound only keeps a corrupt cycle from looping.
    while let Some(id) = parent.filter(|_| names.len() <= snapshot.decks.len()) {
        let Some(up) = snapshot.decks.iter().find(|own| own.id == id) else {
            break;
        };
        names.push(up.name.as_str());
        parent = up.parent;
    }
    names.reverse();
    names.join(" / ")
}

/// The first line of `side` that says anything as the user reads it, or its picture's file name
/// when it shows nothing else.
fn line_of(side: &str) -> Option<String> {
    side.lines()
        .map(str::trim)
        .filter(|line| !line.starts_with("```") && !line.starts_with("~~~"))
        .map(embed::plain)
        .find(|line| !line.is_empty())
        .or_else(|| {
            image_references(side)
                .first()
                .and_then(|src| file_name(src))
        })
}

fn file_name(path: &str) -> Option<String> {
    let name = path.rsplit('/').next().filter(|name| !name.is_empty());
    name.map(str::to_owned)
}

/// A card's two lines in Jump to: its first side's, then its second's, empty when it has none.
fn card_lines(card: &CardSummary) -> (String, String) {
    let (first, second) = if card.kind == CardKind::Diagram {
        let caption = card.caption.as_deref().unwrap_or_default();
        let label = caption.lines().map(str::trim).find(|line| !line.is_empty());
        let picture = || card.image.as_deref().and_then(file_name);
        (label.map(str::to_owned).or_else(picture), None)
    } else {
        let mut text = Cow::from(card.markdown.as_str());
        if text.contains("{{") {
            text = hidden::shown(&text, &hidden::shape(&text)).into();
        }
        let mut sides = sides::split(&text).into_iter();
        (
            sides.next().and_then(line_of),
            sides.next().and_then(line_of),
        )
    };
    (
        first.unwrap_or_else(|| "Untitled card".to_owned()),
        second.unwrap_or_default(),
    )
}

/// What Jump to lists: the live decks, the commands that run, then every live card. The commands
/// come before the cards so that a command's name is not buried under the cards holding its words.
pub fn jump_items(snapshot: &Snapshot, surface: Surface) -> Vec<CommandItem> {
    let decks = snapshot
        .decks
        .iter()
        .filter(|deck| !deck.archived)
        .map(|deck| {
            CommandItem::new(format!("deck:{}", deck.id), deck.name.clone())
                .keywords([breadcrumb(snapshot, deck)])
                .group("Decks")
        });
    // shortcut: every live card is an item; cap or index when libraries reach ~10k cards
    let cards = ViewSpec::default().cards(snapshot).into_iter().map(|card| {
        let (label, second) = card_lines(card);
        // The row draws the first keyword as its second line; the whole card only feeds the search.
        // A diagram has no search text: its caption is what is read on it.
        let whole = match card.kind {
            CardKind::Diagram => card.caption.clone().unwrap_or_default(),
            CardKind::Text => card.search_text.clone(),
        };
        CommandItem::new(format!("card:{}", card.id), label)
            .keywords([second, whole])
            .group("Cards")
    });
    let commands = items(surface)
        .into_iter()
        .filter(|item| !item.disabled && item.id != Command::ShowPalette.name())
        .map(|item| {
            let id = format!("cmd:{}", item.id);
            let mut item = item.group("Commands");
            item.id = id.into();
            item
        });
    decks.chain(commands).chain(cards).collect()
}

/// What a query can match of `item`: its words folded as search folds them, and, where they hold
/// markdown, again as they are read.
fn haystack(item: &CommandItem) -> String {
    let mut out = String::new();
    for word in std::iter::once(&item.label).chain(&item.keywords) {
        let word = folded(word);
        out.push_str(&word);
        out.push('\n');
        if word.contains(['*', '`', '#']) || word.contains("{{") || word.contains("[[") {
            let shown = hidden::shown(&word, &hidden::shape(&word));
            out.push_str(&embed::plain(&shown).replace("[[", "").replace("]]", ""));
            out.push('\n');
        }
    }
    out
}

/// The items that hold `needle`, a folded query, or all of them until the `haystacks` are built.
fn matching(
    items: &[CommandItem],
    haystacks: Option<&Vec<String>>,
    needle: &str,
) -> Vec<CommandItem> {
    let mut listed = items
        .iter()
        .enumerate()
        .filter(|(at, _)| haystacks.is_none_or(|h| h[*at].contains(needle)))
        .map(|(_, item)| {
            // A row draws the first keyword alone; the rest only feed the search.
            let mut item = item.clone();
            item.keywords.truncate(1);
            item
        })
        .collect::<Vec<_>>();
    // Return takes the first row: "new card" means New card, not Review new cards.
    for group in listed.chunk_by_mut(|a, b| a.group == b.group) {
        if group[0].group.as_deref() == Some("Commands") {
            group.sort_by_key(|item| !folded(&item.label).starts_with(needle));
        }
    }
    listed
}

/// The Jump-to list over `items`: `on_run` gets the chosen item's id.
pub fn jump_to_page(
    items: Vec<CommandItem>,
    on_run: impl Fn(&SharedString) + Clone + 'static,
    on_cancel: impl Fn() + Clone + 'static,
) -> impl IntoElement {
    let items = Rc::new(items);
    // The base list lower-cases a query and nothing more, so the filtering is done here.
    let query = signal(SharedString::default());
    // Built once, at the first character typed, so opening does not pay for it.
    let searching = signal(false);
    let haystacks = {
        let items = Rc::clone(&items);
        computed(move || {
            searching
                .get()
                .then(|| Rc::new(items.iter().map(haystack).collect::<Vec<_>>()))
        })
    };
    let found = computed(move || {
        let needle = folded(query.get().trim());
        matching(&items, haystacks.get().as_deref(), &needle)
    });
    jump_to()
        .items(found)
        .query(query)
        .placeholder("Jump to a deck, card, or command…")
        .on_action(move |action: &CommandAction| on_run(&action.value))
        .on_query(move |typed: &SharedString| {
            if !typed.trim().is_empty() {
                searching.set(true);
            }
            query.set(typed.clone());
        })
        .on_cancel(on_cancel)
}
