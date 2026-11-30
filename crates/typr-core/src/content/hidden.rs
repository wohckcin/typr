//! Reading hidden text out of a card.
//!
//! `{{text}}` hides `text`; `{{1::text}}` hides it as part of group 1. Every unnumbered span belongs to
//! one group, keyed `cloze:0`, so the plain form masks a whole sentence at once and numbering is how a
//! card asks for separate reviews.
//!
//! Spans are read outside fenced blocks and outside inline code, and a `{{` with no `}}` after it on the
//! same line stays ordinary text — a card that explains the syntax can show it.
//!
//! Hidden text wins over the `---` separator: the card reports one shape, so a card never mixes sides
//! with groups.

use std::ops::Range;

use super::scan::{code_ranges, inside};
use super::sides;

const OPEN: &str = "{{";
const CLOSE: &str = "}}";
const MASK: &str = "[ … ]";

/// How a card is cut into prompts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shape {
    /// One face per side, revealed in order. A card with fewer than two sides has no prompt.
    Sides(Vec<String>),
    /// One face per hidden-text group, every face read out of one text.
    ///
    /// The text is kept with its delimiters because both the masked and the shown form are read out of
    /// it; copying it once per group would only cost memory.
    Hidden { text: String, groups: Vec<u32> },
}

impl Shape {
    /// The prompt keys this shape asks the store for, in review order.
    pub fn prompt_keys(&self) -> Vec<String> {
        match self {
            Shape::Sides(sides) if sides.len() >= 2 => vec!["fwd".to_string()],
            Shape::Sides(_) => Vec::new(),
            Shape::Hidden { groups, .. } => groups.iter().map(|group| key(*group)).collect(),
        }
    }

    /// The number of prompts a card of this shape carries.
    pub fn prompt_count(&self) -> usize {
        self.prompt_keys().len()
    }

    /// Whether the card is also asked from its last side.
    ///
    /// Two sides can be read in either order, so the reverse prompt is written beside `fwd`. Hidden
    /// text is already the question, so a group never reverses.
    /// Every prompt key this card claims: the shape's own keys plus `rev` for a card with two or
    /// more sides. The store writes exactly these and the app admits exactly these, so the two
    /// cannot drift apart.
    pub fn claimed_keys(&self) -> Vec<String> {
        let mut keys = self.prompt_keys();
        if self.claims_reverse() {
            keys.push("rev".to_string());
        }
        keys
    }

    pub fn claims_reverse(&self) -> bool {
        matches!(self, Shape::Sides(sides) if sides.len() >= 2)
    }

    /// Whether the card holds hidden text rather than sides.
    pub fn hides_text(&self) -> bool {
        matches!(self, Shape::Hidden { .. })
    }
}

/// The prompt key for a group number.
pub fn key(group: u32) -> String {
    format!("cloze:{group}")
}

/// The group a prompt key names, if it names a hidden-text group.
pub fn group_of(key: &str) -> Option<u32> {
    key.strip_prefix("cloze:")?.parse().ok()
}

/// A hidden span: where it sits with its delimiters, where its content sits, and its group.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Span {
    group: u32,
    whole: Range<usize>,
    content: Range<usize>,
}

/// How a card is cut into prompts.
/// The faces a card shows. Hidden text wins over the separator, so such a card has one face
/// however many separators its text carries.
pub fn faces(markdown: &str) -> i64 {
    match shape(markdown) {
        Shape::Sides(sides) => i64::try_from(sides.len()).unwrap_or(i64::MAX),
        Shape::Hidden { .. } => 1,
    }
}

pub fn shape(markdown: &str) -> Shape {
    let spans = spans(markdown);
    if spans.is_empty() {
        return Shape::Sides(
            sides::split(markdown)
                .into_iter()
                .map(str::to_string)
                .collect(),
        );
    }
    let mut groups: Vec<u32> = spans.iter().map(|span| span.group).collect();
    groups.sort_unstable();
    groups.dedup();
    Shape::Hidden {
        text: markdown.to_string(),
        groups,
    }
}

/// The text with every span of `key` replaced by a mask and every other group left visible.
///
/// A card without hidden text is returned unchanged, so a caller never has to ask which shape it has.
pub fn masked(text: &str, shape: &Shape, key: &str) -> String {
    match shape {
        Shape::Sides(_) => text.to_string(),
        Shape::Hidden { .. } => match group_of(key) {
            Some(group) => render(text, &spans(text), &|span| {
                (span.group == group).then(|| MASK.to_string())
            }),
            None => shown(text, shape),
        },
    }
}

/// The text with every hidden span masked and its group named, which is what the editor previews: a
/// writer sees which answers are hidden and which prompt each belongs to, and sees none of them.
pub fn masked_all(text: &str, shape: &Shape) -> String {
    match shape {
        Shape::Sides(_) => text.to_string(),
        Shape::Hidden { .. } => render(text, &spans(text), &|span| Some(label(span.group))),
    }
}

/// The text with its delimiters removed and every span visible.
pub fn shown(text: &str, shape: &Shape) -> String {
    match shape {
        Shape::Sides(_) => text.to_string(),
        Shape::Hidden { .. } => render(text, &spans(text), &|_| None),
    }
}

/// Copy `text` into its rendered form, masking the spans of `hiding` when one is given.
fn render(text: &str, spans: &[Span], hide: &dyn Fn(&Span) -> Option<String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    for span in spans {
        out.push_str(&text[copied..span.whole.start]);
        match hide(span) {
            Some(mask) => out.push_str(&mask),
            None => out.push_str(&text[span.content.clone()]),
        }
        copied = span.whole.end;
    }
    out.push_str(&text[copied..]);
    out
}

/// What a masked span of `group` reads as. Only a numbered group is labelled, because the plain form
/// is one group and has nothing to tell apart.
fn label(group: u32) -> String {
    match group {
        0 => MASK.to_string(),
        n => format!("[{n} … ]"),
    }
}

/// Every hidden span in `markdown`, outside fenced blocks and inline code.
fn spans(markdown: &str) -> Vec<Span> {
    let code = code_ranges(markdown);
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(open) = markdown[at..].find(OPEN).map(|offset| at + offset) {
        let after = open + OPEN.len();
        if inside(&code, open) {
            at = after;
            continue;
        }
        let Some(close) = markdown[after..].find(CLOSE).map(|offset| after + offset) else {
            break;
        };
        let inner = &markdown[after..close];
        // A span reaches the end of its line at the furthest; braces across lines are a typo, not a card.
        if inner.contains('\n') || inside(&code, close) {
            at = after;
            continue;
        }
        let (group, prefix) = group_prefix(inner);
        found.push(Span {
            group,
            whole: open..close + CLOSE.len(),
            content: after + prefix..close,
        });
        at = close + CLOSE.len();
    }
    found
}

/// The group an inner span names, and how many bytes its `n::` prefix takes.
///
/// `1::text` is group 1. Anything else — no prefix, a non-number, a zero — is the unnumbered group.
fn group_prefix(inner: &str) -> (u32, usize) {
    let Some((prefix, rest)) = inner.split_once("::") else {
        return (0, 0);
    };
    let digits = prefix.trim();
    let numbered = !digits.is_empty()
        && digits.bytes().all(|byte| byte.is_ascii_digit())
        && digits.parse::<u32>().is_ok_and(|group| group > 0);
    if numbered {
        (digits.parse().unwrap_or(0), inner.len() - rest.len())
    } else {
        (0, 0)
    }
}

#[cfg(test)]
mod tests {
    use super::{Shape, group_of, masked, masked_all, shape, shown};

    fn keys(markdown: &str) -> Vec<String> {
        shape(markdown).prompt_keys()
    }

    #[test]
    fn one_unnumbered_span_is_one_prompt() {
        assert_eq!(keys("The hormone {{insulin}} matters."), ["cloze:0"]);
    }

    #[test]
    fn two_numbered_groups_are_two_prompts() {
        assert_eq!(
            keys("{{1::Insulin}} and {{2::glucagon}} are hormones."),
            ["cloze:1", "cloze:2"]
        );
    }

    #[test]
    fn numbered_and_unnumbered_spans_keep_their_own_groups() {
        assert_eq!(
            keys("{{1::first}} {{loose}} {{2::second}}"),
            ["cloze:0", "cloze:1", "cloze:2"]
        );
    }

    #[test]
    fn a_span_inside_a_fence_is_text() {
        assert_eq!(keys("```\n{{example}}\n```\nplain"), Vec::<String>::new());
    }

    #[test]
    fn a_span_inside_inline_code_is_text() {
        assert_eq!(keys("Write `{{example}}` to hide."), Vec::<String>::new());
        assert_eq!(keys("Write ``a {{b}} c`` to hide."), Vec::<String>::new());
    }

    #[test]
    fn an_unclosed_brace_is_text() {
        let shape = shape("half {{open");
        assert_eq!(shape.prompt_keys(), Vec::<String>::new());
        assert!(matches!(shape, Shape::Sides(_)));
    }

    #[test]
    fn a_span_across_lines_is_text() {
        assert_eq!(keys("{{one\ntwo}}"), Vec::<String>::new());
    }

    #[test]
    fn a_card_with_a_separator_and_a_span_has_one_face_and_no_sides() {
        let shape = shape("front {{hidden}}\n---\nback");
        assert!(shape.hides_text(), "hidden text wins over the separator");
        assert_eq!(shape.prompt_keys(), ["cloze:0"]);
    }

    #[test]
    fn a_card_without_hidden_text_is_sides() {
        assert_eq!(shape("front\n---\nback").prompt_keys(), ["fwd"]);
        assert_eq!(shape("one line").prompt_keys(), Vec::<String>::new());
        assert_eq!(shape("one line").prompt_count(), 0);
    }

    #[test]
    fn a_group_number_is_read_back_out_of_its_key() {
        assert_eq!(group_of("cloze:0"), Some(0));
        assert_eq!(group_of("cloze:12"), Some(12));
        assert_eq!(group_of("fwd"), None);
        assert_eq!(group_of("cloze:x"), None);
    }

    #[test]
    fn masking_group_one_leaves_group_two_visible() {
        let text = "{{1::Insulin}} and {{2::glucagon}} are hormones.";
        let shape = shape(text);
        assert_eq!(
            masked(text, &shape, "cloze:1"),
            "[ … ] and glucagon are hormones."
        );
    }

    #[test]
    fn masking_the_unnumbered_group_masks_every_loose_span() {
        let text = "The {{hormone}} is made by the {{pancreas}}.";
        let shape = shape(text);
        assert_eq!(
            masked(text, &shape, "cloze:0"),
            "The [ … ] is made by the [ … ]."
        );
    }

    #[test]
    fn masking_leaves_a_card_without_hidden_text_alone() {
        let text = "front\n---\nback";
        let shape = shape(text);
        assert_eq!(masked(text, &shape, "fwd"), text);
        assert_eq!(shown(text, &shape), text);
    }

    #[test]
    fn the_shown_form_reproduces_the_text_without_delimiters() {
        let text = "{{1::Insulin}} and {{2::glucagon}} are hormones.";
        let shape = shape(text);
        assert_eq!(shown(text, &shape), "Insulin and glucagon are hormones.");
    }

    #[test]
    fn the_shown_form_masks_nothing_even_when_it_is_asked_for_another_group() {
        let text = "A {{b}} c {{2::d}} e";
        let shape = shape(text);
        assert_eq!(shown(text, &shape), "A b c d e");
        assert_eq!(masked(text, &shape, "cloze:2"), "A b c [ … ] e");
    }

    #[test]
    fn masking_every_group_names_each_numbered_span() {
        let text = "Our lungs pull {{2::oxygen}} from the {{1::air}}.";
        let shape = shape(text);
        assert_eq!(
            masked_all(text, &shape),
            "Our lungs pull [2 … ] from the [1 … ]."
        );
    }

    #[test]
    fn masking_every_group_leaves_the_plain_form_unlabelled() {
        let text = "The hormone {{insulin}} is made by the {{pancreas}}.";
        let shape = shape(text);
        assert_eq!(
            masked_all(text, &shape),
            "The hormone [ … ] is made by the [ … ]."
        );
    }

    #[test]
    fn masking_every_group_leaves_a_card_without_hidden_text_alone() {
        let text = "front\n---\nback";
        assert_eq!(masked_all(text, &shape(text)), text);
    }

    #[test]
    fn a_card_claims_the_keys_the_store_writes() {
        let two_sided = shape("front\n---\nback");
        assert_eq!(two_sided.prompt_keys(), vec!["fwd".to_string()]);
        assert_eq!(
            two_sided.claimed_keys(),
            vec!["fwd".to_string(), "rev".to_string()],
            "a two-sided card claims the reverse prompt as well"
        );

        let grouped = shape("Our lungs pull {{2::oxygen}} from the {{1::air}}.");
        assert_eq!(
            grouped.claimed_keys(),
            grouped.prompt_keys(),
            "hidden text is its own question, so it never claims a reverse prompt"
        );

        let note = shape("just a note");
        assert!(note.claimed_keys().is_empty(), "a note claims nothing");
    }
}
