//! Foundational domain types shared across scheduling, sessions, views, transfer, and storage.
//!
//! Keeping these pure value types in a leaf layer with no `error` or `store` imports allows
//! `error`, `schedule`, `session`, `library`, `transfer`, and `store` to depend downward without
//! cycling.

mod settings;
mod view;

pub use settings::*;
pub use view::*;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use unicode_normalization::UnicodeNormalization;

use crate::content::hidden;

/// A deck, card, prompt or log row.
pub type Id = i64;

/// FSRS-5's published defaults, one per weight the optimiser trains.
pub const DEFAULT_WEIGHTS: [f64; 19] = [
    0.40255, 1.18385, 3.173, 15.69105, 7.1949, 0.5345, 1.4604, 0.0046, 1.54575, 0.1192, 1.01925,
    1.9395, 0.11, 0.29605, 2.2698, 0.2315, 2.9898, 0.51655, 0.6621,
];

/// How many numbers a weight list holds.
pub const WEIGHT_COUNT: usize = DEFAULT_WEIGHTS.len();

/// The retention a library gets before anyone sets one.
pub const DEFAULT_RETENTION: f64 = 0.9;

/// The narrowest and widest target FSRS accepts.
pub const MIN_RETENTION: u32 = 70;
pub const MAX_RETENTION: u32 = 97;

/// Whether a list could have come from an optimiser: the right count, every number finite and
/// positive.
pub(crate) fn are_weights(weights: &[f64]) -> bool {
    weights.len() == WEIGHT_COUNT && weights.iter().all(|w| w.is_finite() && *w > 0.0)
}

/// Format a weight list as comma-separated floats.
pub(crate) fn weight_text(weights: &[f64]) -> String {
    weights
        .iter()
        .map(|w| w.to_string())
        .collect::<Vec<_>>()
        .join(",")
}

/// The form search and tag matching compare in: no case, no accents.
pub fn folded(text: &str) -> String {
    // ASCII holds no accent to take apart, and most card text is ASCII.
    if text.is_ascii() {
        return text.to_ascii_lowercase();
    }
    text.nfd()
        .filter(|character| !is_combining_mark(*character))
        .flat_map(char::to_lowercase)
        .collect()
}

fn is_combining_mark(character: char) -> bool {
    matches!(
        character as u32,
        0x0300..=0x036F | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF | 0xFE20..=0xFE2F
    )
}

/// Where a prompt stands in the learning process.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Still in the new-card queue.
    Learn,
    /// Scheduled: this is a real review.
    Review,
    /// In a relearning step after a failure.
    Relearn,
}

impl Phase {
    pub fn as_str(self) -> &'static str {
        match self {
            Phase::Learn => "learn",
            Phase::Review => "review",
            Phase::Relearn => "relearn",
        }
    }

    /// `None` when the text is not one of the three the schema's `CHECK` allows.
    pub fn parse(text: &str) -> Option<Phase> {
        match text {
            "learn" => Some(Phase::Learn),
            "review" => Some(Phase::Review),
            "relearn" => Some(Phase::Relearn),
            _ => None,
        }
    }
}

/// The two answers a review accepts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grade {
    Forgot,
    Remembered,
}

impl Grade {
    pub fn as_str(self) -> &'static str {
        match self {
            Grade::Forgot => "forgot",
            Grade::Remembered => "remembered",
        }
    }

    /// `None` when the text is not one of the two the schema's `CHECK` allows.
    pub fn parse(text: &str) -> Option<Grade> {
        match text {
            "remembered" => Some(Grade::Remembered),
            "forgot" => Some(Grade::Forgot),
            _ => None,
        }
    }
}

/// A prompt's state as `prompt` stores it, and as folding `review_log` rebuilds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Folded {
    pub phase: Phase,
    pub interval_ms: i64,
    pub due_at: Option<i64>,
    pub reps: i64,
    pub lapses: i64,
}

impl Folded {
    /// A folded prompt state built from its stored fields.
    pub fn new(
        phase: Phase,
        interval_ms: i64,
        due_at: Option<i64>,
        reps: i64,
        lapses: i64,
    ) -> Self {
        Self {
            phase,
            interval_ms,
            due_at,
            reps,
            lapses,
        }
    }
}

/// What an import wrote, in the units the archive itself counts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct ImportReport {
    pub decks: usize,
    pub cards: usize,
    pub reviews: usize,
    pub images: usize,
}

/// A deck in the tree.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Deck {
    pub id: Id,
    pub parent: Option<Id>,
    pub name: String,
    pub archived: bool,
    /// `None` inherits the parent's value, which is what makes the nearest setting win.
    pub reverse: Option<bool>,
    /// The markdown its cards are rendered from, or `None` to inherit the parent deck's.
    pub template: Option<String>,
    /// How this deck's cards are laid out. Never `None`: a deck with no stored view is a grid.
    pub view: ViewMode,
}

impl Deck {
    /// A live top-level deck with `id` and `name`.
    pub fn new(id: Id, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            ..Self::default()
        }
    }
}

/// Which of the two things a card asks: text, or a picture with rectangles on it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CardKind {
    /// Text is what a card is until it is made a diagram, which is also what a fixture starts as.
    #[default]
    Text,
    Diagram,
}

impl CardKind {
    /// `None` when the text is not one of the two the schema's `CHECK` allows.
    pub fn parse(value: &str) -> Option<CardKind> {
        match value {
            "text" => Some(CardKind::Text),
            "diagram" => Some(CardKind::Diagram),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            CardKind::Text => "text",
            CardKind::Diagram => "diagram",
        }
    }
}

/// A card as another card's reference names it: enough to show it and open it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct CardRef {
    pub id: Id,
    /// The name the card answered to when the reference was resolved.
    pub name: String,
}

/// A card as the library lists it.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct CardSummary {
    /// Where the card sits in its deck, which is the order the notebook and column views read in.
    pub position: i64,
    pub id: Id,
    pub deck: Id,
    /// Whether the card asks in text or in a picture.
    pub kind: CardKind,
    /// The picture a diagram card asks about, as a name under the attachments folder.
    pub image: Option<String>,
    /// What the picture shows; a diagram card may explain itself.
    pub caption: Option<String>,
    /// Every rectangle the card holds, one row each, ordered by group then top-left first.
    pub masks: Vec<MaskRow>,
    /// How many sides the text splits into; one side is a note and never queues.
    pub sides: u32,
    /// The card's tags, in the casing each was first written across the whole library.
    pub tags: Vec<String>,
    pub archived: bool,
    /// `None` inherits the nearest deck's value, or the library default.
    pub reverse: Option<bool>,
    pub trashed_at: Option<i64>,
    pub updated_at: i64,
    pub created_at: i64,
    /// How many real reviews the card has had, which one of the list's orders ranks by.
    pub reviews: u32,
    /// Whether the card is pinned, which a view can ask to list alone.
    pub pinned: bool,
    /// The first side's first line, cut short: what a list row shows under the name.
    pub preview: String,
    /// What a list shows instead of the preview where space is tight, and what a `[[…]]` resolves
    /// against. `''` for a card with no text (a diagram) and for a card nobody has renamed.
    pub name: String,
    /// The card's text, so a session can split it into sides without another round trip.
    pub markdown: String,
    /// The card's text folded the way `LIKE` compares it, so the library can filter without a
    /// round trip to the store thread.
    pub search_text: String,
    /// How many studyable prompts the card carries. Zero means a note, which never queues.
    pub prompts: u32,
    /// How many of those prompts have never been scheduled.
    pub unscheduled: u32,
    /// The earliest due time among them; what a tile's badge reads.
    pub due_at: Option<i64>,
    /// The values a template fills from, ordered by name.
    pub fields: Vec<(String, String)>,
    /// The template in force, whether the card's own or a deck's.
    pub template: Option<String>,
    /// Whether the user wrote the text: a template in force leaves it alone until a field is saved.
    pub typed: bool,
    /// The deck the template is inherited from; `None` means the card carries its own.
    pub template_from: Option<Id>,
    /// The cards this one's text refers to, as of the last save of either side.
    pub references: Vec<CardRef>,
    /// The cards whose text refers to this one, each with the name it answered to.
    pub backlinks: Vec<CardRef>,
}

impl CardSummary {
    /// The questions this card holds, in the keys the store schedules it under.
    pub fn prompt_keys(&self) -> Vec<String> {
        if self.kind == CardKind::Diagram {
            let mut groups: Vec<u32> = self.masks.iter().map(|mask| mask.group).collect();
            groups.sort_unstable();
            groups.dedup();
            return groups
                .into_iter()
                .map(|group| format!("mask:{group}"))
                .collect();
        }
        let shape = hidden::shape(&self.markdown);
        let mut keys = shape.prompt_keys();
        if shape.claims_reverse() && self.prompts > 1 {
            keys.push("rev".to_string());
        }
        keys
    }

    /// Whether a mode's slice of the library holds this card.
    pub(crate) fn mode_matches(&self, mode: CardMode, visible_decks: &[Id]) -> bool {
        match mode {
            CardMode::Active => {
                !self.archived && self.trashed_at.is_none() && visible_decks.contains(&self.deck)
            }
            CardMode::Archived => {
                self.trashed_at.is_none() && (self.archived || !visible_decks.contains(&self.deck))
            }
            CardMode::Trash => self.trashed_at.is_some(),
        }
    }
}

/// Whether the app draws dark, light, or whichever the desktop is set to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    #[default]
    System,
    Dark,
    Light,
}

impl Theme {
    pub const ALL: [Theme; 3] = [Theme::System, Theme::Light, Theme::Dark];

    pub fn as_str(self) -> &'static str {
        match self {
            Theme::System => "system",
            Theme::Dark => "dark",
            Theme::Light => "light",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "system" => Some(Theme::System),
            "dark" => Some(Theme::Dark),
            "light" => Some(Theme::Light),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Theme::System => "System",
            Theme::Dark => "Dark",
            Theme::Light => "Light",
        }
    }
}

/// How window chrome and floating surfaces render.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InterfaceStyle {
    /// Opaque Merino chrome (default).
    #[default]
    Classic,
    /// Translucent Liquid Glass chrome on macOS 26+, frosted/translucent fallback elsewhere.
    Glass,
}

impl InterfaceStyle {
    pub const ALL: [InterfaceStyle; 2] = [InterfaceStyle::Classic, InterfaceStyle::Glass];

    pub fn as_str(self) -> &'static str {
        match self {
            InterfaceStyle::Classic => "classic",
            InterfaceStyle::Glass => "glass",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "classic" => Some(InterfaceStyle::Classic),
            "glass" => Some(InterfaceStyle::Glass),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            InterfaceStyle::Classic => "Classic",
            InterfaceStyle::Glass => "Glass",
        }
    }
}

/// The two schedulers a library can choose between.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SchedulerKind {
    #[default]
    Fixed,
    Fsrs,
}

impl SchedulerKind {
    pub fn as_str(self) -> &'static str {
        match self {
            SchedulerKind::Fixed => "fixed",
            SchedulerKind::Fsrs => "fsrs",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "fixed" => Some(SchedulerKind::Fixed),
            "fsrs" => Some(SchedulerKind::Fsrs),
            _ => None,
        }
    }
}

/// Everything a view may read without a round trip.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct Snapshot {
    pub decks: Vec<Deck>,
    pub cards: Vec<CardSummary>,
    pub views: Vec<SavedView>,
    pub settings: Settings,
    pub revision: u64,
}

/// One node of the tag tree: a path, the cards under it, and the paths below it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct TagBranch {
    pub path: String,
    pub cards: u32,
    pub children: Vec<TagBranch>,
}

impl Snapshot {
    /// Every tag in the library as a tree of paths, so a screen can list a tag's children under it.
    pub fn tag_tree(&self) -> Vec<TagBranch> {
        let mut cards_under: BTreeMap<String, BTreeSet<Id>> = BTreeMap::new();
        let mut written: HashMap<String, String> = HashMap::new();
        for card in &self.cards {
            for tag in &card.tags {
                let segments = tag
                    .split('/')
                    .filter(|segment| !segment.trim().is_empty())
                    .collect::<Vec<_>>();
                for end in 1..=segments.len() {
                    let path = segments[..end].join("/");
                    let key = folded(&path);
                    written.entry(key.clone()).or_insert(path);
                    cards_under.entry(key).or_default().insert(card.id);
                }
            }
        }
        let mut roots: Vec<TagBranch> = Vec::new();
        for key in cards_under.keys() {
            let path = written.get(key).expect("every counted path is written");
            let mut node = &mut roots;
            let mut walked = String::new();
            for segment in path.split('/') {
                if !walked.is_empty() {
                    walked.push('/');
                }
                walked.push_str(segment);
                let at = match node
                    .iter()
                    .position(|branch| folded(&branch.path) == folded(&walked))
                {
                    Some(at) => at,
                    None => {
                        node.push(TagBranch {
                            path: walked.clone(),
                            cards: 0,
                            children: Vec::new(),
                        });
                        node.len() - 1
                    }
                };
                node = &mut node[at].children;
            }
        }
        count_branches(&mut roots, &cards_under);
        sort_branches(&mut roots);
        roots
    }

    /// The deck and everything under it, or every deck when `deck` is `None`.
    ///
    /// Tracks visited decks so a corrupted or hand-built cyclic parent graph cannot loop forever.
    pub fn subtree(&self, deck: Option<Id>) -> Vec<Id> {
        let Some(deck) = deck else {
            return self.decks.iter().map(|deck| deck.id).collect();
        };
        let mut ids = vec![deck];
        let mut seen = HashSet::from([deck]);
        let mut index = 0;
        while index < ids.len() {
            let parent = ids[index];
            for child in self.decks.iter().filter(|d| d.parent == Some(parent)) {
                if seen.insert(child.id) {
                    ids.push(child.id);
                }
            }
            index += 1;
        }
        ids
    }

    /// Deck ids that are archived themselves or sit beneath an archived ancestor.
    ///
    /// Tracks visited decks on each parent walk so a cyclic parent chain terminates.
    pub(crate) fn archived_deck_ids(&self) -> HashSet<Id> {
        let parents: HashMap<Id, Option<Id>> =
            self.decks.iter().map(|d| (d.id, d.parent)).collect();
        let archived: HashSet<Id> = self
            .decks
            .iter()
            .filter(|d| d.archived)
            .map(|d| d.id)
            .collect();
        self.decks
            .iter()
            .filter(|deck| {
                let mut current = Some(deck.id);
                let mut seen = HashSet::new();
                while let Some(id) = current {
                    if archived.contains(&id) {
                        return true;
                    }
                    if !seen.insert(id) {
                        return false;
                    }
                    current = parents.get(&id).copied().flatten();
                }
                false
            })
            .map(|d| d.id)
            .collect()
    }

    /// Decks whose cards the study queues may touch: no archived deck in the chain.
    pub(crate) fn studyable_decks(&self) -> Vec<Id> {
        let shut = self.archived_deck_ids();
        self.decks
            .iter()
            .filter(|deck| !shut.contains(&deck.id))
            .map(|deck| deck.id)
            .collect()
    }
}

fn count_branches(branches: &mut [TagBranch], counts: &BTreeMap<String, BTreeSet<Id>>) {
    for branch in branches {
        let key = folded(&branch.path);
        branch.cards = counts
            .get(&key)
            .map_or(0, |ids| u32::try_from(ids.len()).unwrap_or(u32::MAX));
        count_branches(&mut branch.children, counts);
    }
}

fn sort_branches(branches: &mut Vec<TagBranch>) {
    branches.sort_by(|left, right| {
        folded(&left.path)
            .cmp(&folded(&right.path))
            .then_with(|| left.path.cmp(&right.path))
    });
    for branch in branches {
        sort_branches(&mut branch.children);
    }
}

/// One prompt that is due now, with the card it belongs to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct DuePrompt {
    pub card: Id,
    pub key: String,
    pub due_at: i64,
}

/// A card still waiting for its first lesson.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct NewPrompt {
    pub card: Id,
    pub key: String,
}

/// Grades recorded in a window, counting real reviews only.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Stats {
    pub reviews: u32,
    pub lapses: u32,
}

/// Real reviews and lapses bucketed into one study day.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct DayActivity {
    pub day_epoch_ms: i64,
    pub reviews: u32,
    pub lapses: u32,
}

impl DayActivity {
    /// One study day's activity counts anchored at `day_epoch_ms`.
    pub fn new(day_epoch_ms: i64, reviews: u32, lapses: u32) -> Self {
        Self {
            day_epoch_ms,
            reviews,
            lapses,
        }
    }
}

/// One row of a card's history, learning cycles included.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ReviewRow {
    pub card: Id,
    pub key: String,
    pub phase: Phase,
    pub at: i64,
    pub grade: Grade,
    pub interval_ms: i64,
    pub due_at: Option<i64>,
    pub duration_ms: Option<i64>,
}

impl ReviewRow {
    /// One review history record built from its stored columns.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        card: Id,
        key: impl Into<String>,
        phase: Phase,
        at: i64,
        grade: Grade,
        interval_ms: i64,
        due_at: Option<i64>,
        duration_ms: Option<i64>,
    ) -> Self {
        Self {
            card,
            key: key.into(),
            phase,
            at,
            grade,
            interval_ms,
            due_at,
            duration_ms,
        }
    }
}

/// A rectangle over a diagram, as fractions of the image's width and height.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct MaskRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl MaskRect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> MaskRect {
        MaskRect { x, y, w, h }
    }

    /// Whether the rectangle sits inside the image's own square of fractions.
    pub fn inside_the_image(&self) -> bool {
        self.w > 0.0
            && self.h > 0.0
            && self.x >= 0.0
            && self.y >= 0.0
            && self.x + self.w <= 1.0
            && self.y + self.h <= 1.0
    }
}

/// One rectangle of one group, as the library holds it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct MaskRow {
    pub group: u32,
    pub rect: MaskRect,
}

impl MaskRow {
    /// A mask row placing `rect` in `group`.
    pub fn new(group: u32, rect: MaskRect) -> Self {
        Self { group, rect }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interface_style_parses_known_values_and_defaults_to_classic() {
        assert_eq!(InterfaceStyle::default(), InterfaceStyle::Classic);
        assert_eq!(
            InterfaceStyle::parse("classic"),
            Some(InterfaceStyle::Classic)
        );
        assert_eq!(InterfaceStyle::parse("glass"), Some(InterfaceStyle::Glass));
        assert_eq!(InterfaceStyle::parse("metal"), None);
        assert_eq!(InterfaceStyle::Classic.as_str(), "classic");
        assert_eq!(InterfaceStyle::Glass.as_str(), "glass");
        assert_eq!(InterfaceStyle::Classic.label(), "Classic");
        assert_eq!(InterfaceStyle::Glass.label(), "Glass");
    }

    #[test]
    fn card_kind_parses_known_values_and_refuses_others() {
        assert_eq!(CardKind::parse("text"), Some(CardKind::Text));
        assert_eq!(CardKind::parse("diagram"), Some(CardKind::Diagram));
        assert_eq!(CardKind::parse("video"), None);
    }

    #[test]
    fn cyclic_deck_parents_do_not_hang_subtree_or_studyable_decks() {
        let mut a = Deck::new(1, "A");
        a.parent = Some(2);
        let mut b = Deck::new(2, "B");
        b.parent = Some(1);
        let mut archived_child = Deck::new(3, "C");
        archived_child.parent = Some(4);
        let mut archived = Deck::new(4, "D");
        archived.archived = true;

        let snapshot = Snapshot {
            decks: vec![a, b, archived_child, archived],
            ..Snapshot::default()
        };

        assert_eq!(snapshot.subtree(Some(1)), vec![1, 2]);
        assert_eq!(snapshot.studyable_decks(), vec![1, 2]);
    }
}
