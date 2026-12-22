//! Finding the files a card's text names.
//!
//! Each line is read once from left to right, and no search looks past what it then steps over, so
//! the work grows with the text's length whatever the text holds.

use std::collections::HashMap;
use std::ops::Range;

use crate::content::scan;

/// How a card names a file the archive carries.
pub(super) const MEDIA: &str = "@media/";

/// What may follow a file's name in a sentence without being part of it.
pub(super) const PUNCTUATION: [char; 6] = ['.', ',', ';', ':', '!', '?'];

/// A file named in a text.
#[derive(Debug, PartialEq)]
pub(super) struct Reference<'t> {
    /// The bytes a new name replaces.
    pub(super) span: Range<usize>,
    pub(super) name: &'t str,
    pub(super) form: Form,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Form {
    /// Between the parentheses of a link or an image, or in `<…>`.
    Destination,
    /// Between quotes, as in an HTML attribute.
    Quoted,
    /// `@media/…` in running text.
    Bare,
}

/// The files `text` names outside code: every image's destination, and `@media/…` anywhere. A
/// destination outside the archive and a name a template has yet to fill are left out.
///
/// `known` answers whether a name is a file of the archive, which settles where a name with spaces
/// ends.
pub(super) fn references<'t>(text: &'t str, known: &impl Fn(&str) -> bool) -> Vec<Reference<'t>> {
    let code = scan::code_ranges(text);
    let mut code = code.iter().peekable();
    let mut found = Vec::new();
    let mut start = 0;
    for line in text.split_inclusive('\n') {
        for mut reference in in_line(line, known) {
            reference.span = start + reference.span.start..start + reference.span.end;
            let at = reference.span.start;
            while code.next_if(|range| range.end <= at).is_some() {}
            if code.peek().is_none_or(|range| at < range.start) {
                found.push(reference);
            }
        }
        start += line.len();
    }
    found
}

fn in_line<'t>(line: &'t str, known: &impl Fn(&str) -> bool) -> Vec<Reference<'t>> {
    let mut found = Vec::new();
    if !line.contains("![") && !line.contains(MEDIA) {
        return found;
    }
    let closes = destination_ends(line);
    let bytes = line.as_bytes();
    // Whether each bracket still open is an image's. `![[…]]` embeds a card.
    let mut images = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        match bytes[at] {
            b'\\' if matches!(bytes.get(at + 1), Some(b'[' | b']')) => at += 2,
            b'[' => {
                images.push(line[..at].ends_with('!') && bytes.get(at + 1) != Some(&b'['));
                at += 1;
            }
            b']' => {
                at += 1;
                let image = images.pop().unwrap_or(false);
                if bytes.get(at) != Some(&b'(') {
                    continue;
                }
                let Some((name, end)) = destination(line, at + 1, closes.get(&at).copied()) else {
                    continue;
                };
                let inside = !name.contains(':') && !name.starts_with(['/', '#']);
                if (name.starts_with(MEDIA) || image && (inside || known(name))) && is_name(name) {
                    found.push(Reference {
                        span: at + 1..end,
                        name,
                        form: Form::Destination,
                    });
                }
                at = end;
            }
            b'@' if line[at..].starts_with(MEDIA) => {
                let (reference, end) = media(line, at, known);
                found.extend(reference);
                at = end;
            }
            _ => at += 1,
        }
    }
    found
}

/// Where the parentheses that open a destination close, counting the ones nested in between.
fn destination_ends(line: &str) -> HashMap<usize, usize> {
    let bytes = line.as_bytes();
    let mut open = Vec::new();
    let mut ends = HashMap::new();
    for (at, byte) in bytes.iter().enumerate() {
        match byte {
            b'(' => open.push(at),
            b')' => {
                if let Some(start) = open.pop()
                    && line[..start].ends_with(']')
                {
                    ends.insert(start, at);
                }
            }
            _ => {}
        }
    }
    ends
}

/// The destination that starts at `start` and where its closing parenthesis is. A title is dropped:
/// typr draws no image that carries one.
fn destination(line: &str, start: usize, close: Option<usize>) -> Option<(&str, usize)> {
    let titled = |text: &str| text.starts_with(" \"") || text.starts_with(" '");
    if let Some(inner) = line[start..].strip_prefix('<') {
        let end = inner.find(['<', '>'])?;
        let after = start + end + 2;
        if !inner[end..].starts_with('>') {
            return None;
        }
        if line[after..].starts_with(')') {
            return Some((&inner[..end], after));
        }
        let close = close?;
        return titled(line.get(after..close)?).then_some((&inner[..end], close));
    }
    let close = close?;
    let written = &line[start..close];
    let name = written
        .split_once(" \"")
        .or_else(|| written.split_once(" '"))
        .map_or(written, |(name, _)| name);
    Some((name.trim(), close))
}

/// The file the `@media/` at `at` names, if it names one, and where to read on. Quotes and angle
/// brackets around it let the name hold spaces.
fn media<'t>(
    line: &'t str,
    at: usize,
    known: &impl Fn(&str) -> bool,
) -> (Option<Reference<'t>>, usize) {
    let before = line[..at].chars().next_back();
    // The middle of an address or a path.
    if before.is_some_and(|c| c.is_ascii_alphanumeric() || "/._-%".contains(c)) {
        return (None, at + MEDIA.len());
    }
    let rest = &line[at..];
    let bare_end = rest
        .find(|c: char| c.is_whitespace() || "\"'()<>[]{}".contains(c))
        .unwrap_or(rest.len());
    let bare = &rest[..bare_end];
    let wrapped = match before {
        Some(quote @ ('"' | '\'')) => rest.find(quote).map(|end| (end, Form::Quoted)),
        Some('<') => rest
            .find(['<', '>'])
            .filter(|end| rest[*end..].starts_with('>'))
            .map(|end| (end, Form::Destination)),
        _ => None,
    };
    if let Some((end, form)) = wrapped {
        let name = &rest[..end];
        if known(name) || !known(bare) {
            // The brackets go with the name, which gets its own when it needs them.
            let edge = usize::from(form == Form::Destination);
            let reference = Reference {
                span: at - edge..at + end + edge,
                name,
                form,
            };
            return (is_name(name).then_some(reference), at + end);
        }
    }
    let reference = Reference {
        span: at..at + bare_end,
        name: bare,
        form: Form::Bare,
    };
    let filled_later = rest[bare_end..].starts_with("<<");
    (
        (is_name(bare) && !filled_later).then_some(reference),
        at + bare_end,
    )
}

/// Whether `name` could be a file's: something, and nothing a template has yet to fill.
fn is_name(name: &str) -> bool {
    let file = name.strip_prefix(MEDIA).unwrap_or(name);
    !file.trim_end_matches(PUNCTUATION).is_empty() && !file.contains("<<") && !file.contains("{{")
}

/// `name` with its `%XX` escapes decoded, when it has any and they spell text.
pub(super) fn percent_decoded(name: &str) -> Option<String> {
    let (first, rest) = name.split_once('%')?;
    let mut bytes = first.as_bytes().to_vec();
    for part in rest.split('%') {
        let code = part
            .get(..2)
            .filter(|code| code.bytes().all(|byte| byte.is_ascii_hexdigit()))
            .and_then(|code| u8::from_str_radix(code, 16).ok());
        match code {
            Some(byte) => {
                bytes.push(byte);
                bytes.extend_from_slice(&part.as_bytes()[2..]);
            }
            None => {
                bytes.push(b'%');
                bytes.extend_from_slice(part.as_bytes());
            }
        }
    }
    String::from_utf8(bytes).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(text: &str) -> Vec<&str> {
        let found = references(text, &|name| name.ends_with("a.png"));
        found.into_iter().map(|reference| reference.name).collect()
    }

    #[test]
    fn an_image_is_read_by_its_own_brackets() {
        for (text, found) in [
            ("![a](b.png)", vec!["b.png"]),
            (
                "![a [b] c](d.png) ![e](f(1).png)",
                vec!["d.png", "f(1).png"],
            ),
            (r"![a\]b](c.png)", vec!["c.png"]),
            ("![![x](b.png)](c.png)", vec!["b.png", "c.png"]),
            (
                "![a](<b c.png> \"d (e)\") ![f](g.png 'h')",
                vec!["b c.png", "g.png"],
            ),
            ("Wow![1] see [docs](notes.txt)", vec![]),
            (
                "![[Card]](b.png) ![](https://nsh.dev/b.png) ![](/b.png)",
                vec![],
            ),
            ("`![](b.png)` ![](c.png) `![](d.png)`", vec!["c.png"]),
            ("```\n![](b.png)\n```\n![](c.png)", vec!["c.png"]),
        ] {
            assert_eq!(names(text), found, "{text}");
        }
    }

    #[test]
    fn a_reference_that_is_not_finished_is_no_reference() {
        for text in [
            "![a](<b.png> é",
            "![a](<b.png> é)",
            "![a](<b.png",
            "![a](b.png",
            "![a](<@media/",
            "![a]() ![](<>) ![](...) ![[b]](",
            "![![![",
            "@media/ @media/... é@media/",
            "@media/<<File>> @media/a<<File>> ![](<<File>>) ![](@media/<<File>>)",
            "<img src='@media/<<File>>'> ![]({{#File}}b.png{{/File}})",
        ] {
            assert_eq!(names(text), Vec::<&str>::new(), "{text}");
        }
    }

    #[test]
    fn a_name_in_quotes_ends_where_the_archive_says() {
        assert_eq!(names("'@media/b c.png'"), ["@media/b c.png"]);
        assert_eq!(names("'@media/a.png c'"), ["@media/a.png"]);
        assert_eq!(names("'@media/x a.png'"), ["@media/x a.png"]);
        assert_eq!(names("{{1::@media/a.png}}"), ["@media/a.png"]);
    }

    #[test]
    fn escapes_that_spell_no_text_are_not_decoded() {
        assert_eq!(
            percent_decoded("my%20c%C3%A9.png").as_deref(),
            Some("my cé.png")
        );
        assert_eq!(
            percent_decoded("100%.png%2"),
            Some("100%.png%2".to_string())
        );
        assert_eq!(percent_decoded("%é%+1"), Some("%é%+1".to_string()));
        assert_eq!(percent_decoded("%FF"), None);
        assert_eq!(percent_decoded("plain.png"), None);
    }

    #[test]
    fn no_line_takes_more_than_its_length_to_read() {
        let (done, finished) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for unit in [
                "![",
                "![](",
                "![](<",
                "![](<a> \"",
                "![](a.png)",
                "![](x)`a`",
                "](",
                "@media/",
                " @media/b",
                "<@media/b",
                "\"@media/b '",
                "[[",
                "\\[",
            ] {
                for text in [
                    unit.repeat(200_000),
                    format!("{}{}", unit.repeat(100_000), ")".repeat(100_000)),
                ] {
                    references(&text, &|_| false);
                }
            }
            done.send(()).expect("the test is waiting");
        });
        // A few seconds when the work is linear, and hours when it is quadratic.
        let limit = std::time::Duration::from_secs(120);
        assert_eq!(finished.recv_timeout(limit), Ok(()));
    }
}
