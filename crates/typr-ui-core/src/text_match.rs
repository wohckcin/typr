//! Matching typed text against item labels: contains, prefix and ranked fuzzy subsequence.

/// How typing narrows a list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    /// Keeps every item as supplied.
    None,
    /// Keeps items whose text contains the query, in order.
    #[default]
    Contains,
    /// Keeps items whose text starts with the query, in order.
    StartsWith,
    /// Keeps items whose text holds the query characters in order, best match first.
    Fuzzy,
}

/// Bonus a primary text (a label) gets over its alternates (keywords) when ranking.
const PRIMARY_BONUS: i32 = 20;

fn is_word_boundary(ch: char) -> bool {
    ch.is_whitespace() || matches!(ch, '-' | '_' | '/' | '.')
}

/// Scores how well `candidate` (already lowercased) matches `query` (already lowercased) as an
/// ordered subsequence, returning `None` when not all query characters appear in order.
pub fn fuzzy_score(candidate: &str, query: &str) -> Option<i32> {
    let query_chars: Vec<char> = query.chars().collect();
    if query_chars.is_empty() {
        return Some(0);
    }
    let cand_chars: Vec<char> = candidate.chars().collect();
    let mut qi = 0_usize;
    let mut score = 0_i32;
    let mut prev_match: Option<usize> = None;

    for (ci, &ch) in cand_chars.iter().enumerate() {
        if qi < query_chars.len() && ch == query_chars[qi] {
            score += 4;
            if ci == 0 || is_word_boundary(cand_chars[ci - 1]) {
                score += 10;
            }
            if prev_match == Some(ci.saturating_sub(1)) && prev_match.is_some() {
                score += 8;
            } else if let Some(prev) = prev_match {
                let gap = ci.saturating_sub(prev + 1);
                score -= i32::try_from(gap).unwrap_or(i32::MAX).min(6);
            }
            prev_match = Some(ci);
            qi += 1;
        }
    }

    if qi == query_chars.len() {
        let len_penalty = i32::try_from(cand_chars.len()).unwrap_or(i32::MAX);
        Some(score - len_penalty)
    } else {
        None
    }
}

/// Filters `items` by one text each. The query is trimmed and case-folded; an empty query keeps
/// everything. Fuzzy results are ranked, ties kept in input order.
pub fn filter<'a, T>(
    items: &'a [T],
    text: impl Fn(&T) -> &str,
    query: &str,
    filter: Filter,
) -> Vec<&'a T> {
    filter_any(items, |item| vec![text(item)], query, filter)
}

/// Like [`filter`], but an item matches when any of its texts does; the first text is the primary
/// one and ranks above the others.
pub fn filter_any<'a, T>(
    items: &'a [T],
    texts: impl Fn(&T) -> Vec<&str>,
    query: &str,
    filter: Filter,
) -> Vec<&'a T> {
    let query = query.trim().to_lowercase();
    if query.is_empty() || filter == Filter::None {
        return items.iter().collect();
    }
    let any =
        |item: &T, test: &dyn Fn(&str) -> bool| texts(item).iter().any(|t| test(&t.to_lowercase()));
    match filter {
        Filter::None => items.iter().collect(),
        Filter::Contains => items
            .iter()
            .filter(|item| any(item, &|t| t.contains(&query)))
            .collect(),
        Filter::StartsWith => items
            .iter()
            .filter(|item| any(item, &|t| t.starts_with(&query)))
            .collect(),
        Filter::Fuzzy => {
            let mut scored: Vec<(i32, usize, &T)> = items
                .iter()
                .enumerate()
                .filter_map(|(index, item)| {
                    let best = texts(item)
                        .iter()
                        .enumerate()
                        .filter_map(|(i, t)| {
                            let bonus = if i == 0 { PRIMARY_BONUS } else { 0 };
                            fuzzy_score(&t.to_lowercase(), &query).map(|s| s + bonus)
                        })
                        .max()?;
                    Some((best, index, item))
                })
                .collect();
            scored.sort_by(|(a, i, _), (b, j, _)| b.cmp(a).then_with(|| i.cmp(j)));
            scored.into_iter().map(|(_, _, item)| item).collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Cmd(&'static str, &'static [&'static str]);

    fn commands() -> Vec<Cmd> {
        vec![
            Cmd("Open File", &["browse"]),
            Cmd("Save Card", &["commit"]),
            Cmd("Settings", &["preferences", "config"]),
            Cmd("Set Tag", &[]),
        ]
    }

    fn run(items: &[Cmd], query: &str, mode: Filter) -> Vec<&'static str> {
        fn texts(c: &Cmd) -> Vec<&str> {
            std::iter::once(c.0).chain(c.1.iter().copied()).collect()
        }
        filter_any(items, texts, query, mode)
            .into_iter()
            .map(|c| c.0)
            .collect()
    }

    #[test]
    fn fuzzy_matches_subsequence_ranks_tighter_matches_and_keywords() {
        let items = commands();
        assert_eq!(run(&items, "  ", Filter::Fuzzy).len(), items.len());
        assert_eq!(run(&items, "  ", Filter::Fuzzy)[0], "Open File");
        assert_eq!(run(&items, "set", Filter::Fuzzy), ["Set Tag", "Settings"]);
        assert_eq!(run(&items, "opfl", Filter::Fuzzy), ["Open File"]);
        assert_eq!(run(&items, "pref", Filter::Fuzzy), ["Settings"]);
    }

    #[test]
    fn contains_starts_with_and_none_filter_modes() {
        let items = commands();
        assert_eq!(run(&items, "card", Filter::Contains), ["Save Card"]);
        assert_eq!(
            run(&items, "set", Filter::StartsWith),
            ["Settings", "Set Tag"]
        );
        assert_eq!(run(&items, "nomatch", Filter::None).len(), items.len());
    }

    #[test]
    fn single_text_filter_supports_contains_starts_with_and_empty_queries() {
        let items = ["Apple", "Apricot", "Pineapple"];
        let run = |q, f| filter(&items, |s| s, q, f);
        assert_eq!(run("   ", Filter::StartsWith).len(), 3);
        assert_eq!(run("APPLE", Filter::Contains), [&"Apple", &"Pineapple"]);
        assert_eq!(run("AP", Filter::StartsWith), [&"Apple", &"Apricot"]);
    }

    #[test]
    fn query_is_trimmed_and_case_folded() {
        let items = ["Open File", "Save"];
        for mode in [Filter::Contains, Filter::StartsWith, Filter::Fuzzy] {
            assert_eq!(filter(&items, |s| s, "  OPEN  ", mode), [&"Open File"]);
        }
    }

    #[test]
    fn word_boundary_match_outranks_a_mid_word_match() {
        let items = ["xxcard", "x card"];
        assert_eq!(
            filter(&items, |s| s, "c", Filter::Fuzzy),
            [&"x card", &"xxcard"]
        );
    }
}
