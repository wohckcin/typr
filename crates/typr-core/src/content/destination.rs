//! The destination of a markdown link or image: the part between `](` and `)`.

/// A destination as markdown reads it: a name with spaces or parentheses goes in `<...>`.
// shortcut: a name holding `<` or `>` is not escaped, when such names turn up.
pub fn write(path: &str) -> String {
    if path.contains(|c: char| c.is_whitespace() || "()<>".contains(c)) {
        format!("<{path}>")
    } else {
        path.to_owned()
    }
}

/// The destination that opens `text` (what follows `](`) and how many bytes it takes through its
/// closing `)`: `<...>` as written, or bare with balanced parentheses, as CommonMark reads it.
pub fn read(text: &str) -> Option<(&str, usize)> {
    if let Some(inner) = text.strip_prefix('<') {
        let end = inner.find('>')?;
        return inner[end + 1..]
            .starts_with(')')
            .then(|| (&inner[..end], end + 3));
    }
    let mut depth = 0;
    for (at, c) in text.char_indices() {
        match c {
            '(' => depth += 1,
            ')' if depth == 0 => return Some((&text[..at], at + 1)),
            ')' => depth -= 1,
            _ => {}
        }
    }
    None
}
