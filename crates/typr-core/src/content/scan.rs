//! Shared markdown scanning helpers: code-block exclusion and `[[…]]` / `![[…]]` spans.

use std::ops::Range;

/// One bracketed span (`[[name]]` or `![[name]]`) outside fenced blocks and inline code.
pub(crate) struct BracketSpan<'a> {
    pub start: usize,
    pub end: usize,
    pub name: &'a str,
}

/// Every single-line, non-empty `open..close` span in `text` outside fenced blocks and inline code,
/// rejecting spans whose inner text contains `[` or `]`.
pub(crate) fn bracket_spans<'a>(text: &'a str, open: &str, close: &str) -> Vec<BracketSpan<'a>> {
    let code = code_ranges(text);
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(open_at) = text[at..].find(open).map(|offset| at + offset) {
        let after = open_at + open.len();
        if inside(&code, open_at) {
            at = after;
            continue;
        }
        let Some(close_at) = text[after..].find(close).map(|offset| after + offset) else {
            break;
        };
        let inner = &text[after..close_at];
        let usable = !inner.trim().is_empty()
            && !inner.contains('\n')
            && !inner.contains(['[', ']'])
            && !inside(&code, close_at);
        if !usable {
            at = after;
            continue;
        }
        let end = close_at + close.len();
        found.push(BracketSpan {
            start: open_at,
            end,
            name: inner.trim(),
        });
        at = end;
    }
    found
}

/// The code regions of `markdown`: whole fenced blocks and inline backtick spans.
pub(crate) fn code_ranges(markdown: &str) -> Vec<Range<usize>> {
    let mut ranges = Vec::new();
    let mut offset = 0;
    let mut fence: Option<Fence> = None;
    for line in markdown.split_inclusive('\n') {
        let content = line.trim_end_matches(['\n', '\r']);
        let trimmed = content.trim();
        let marker = marker_of(trimmed);
        match (&fence, marker) {
            (None, Some(marker)) => {
                fence = Some(Fence {
                    marker,
                    start: offset,
                })
            }
            (Some(open), Some(marker)) if open.marker == marker => {
                ranges.push(open.start..offset + line.len());
                fence = None;
            }
            _ => {}
        }
        if fence.is_none() && marker.is_none() {
            ranges.extend(inline_code(content, offset));
        }
        offset += line.len();
    }
    if let Some(open) = fence {
        ranges.push(open.start..markdown.len());
    }
    ranges
}

struct Fence {
    marker: &'static str,
    start: usize,
}

fn marker_of(trimmed: &str) -> Option<&'static str> {
    if trimmed.starts_with("```") {
        Some("```")
    } else if trimmed.starts_with("~~~") {
        Some("~~~")
    } else {
        None
    }
}

/// The backticks in `line` that open code and never close it.
pub(crate) fn open_code(line: &str) -> Option<&str> {
    let closed = inline_code(line, 0).last().map_or(0, |range| range.end);
    let open = closed + line[closed..].find('`')?;
    let after = line[open..].trim_start_matches('`');
    Some(&line[open..line.len() - after.len()])
}

/// The spans inside one line that backticks made code.
fn inline_code(line: &str, offset: usize) -> Vec<Range<usize>> {
    let mut ranges = Vec::new();
    let mut at = 0;
    while let Some(open) = line[at..].find('`').map(|found| at + found) {
        let ticks = line[open..].chars().take_while(|c| *c == '`').count();
        let Some(close) = find_run(line, open + ticks, ticks) else {
            break;
        };
        ranges.push(offset + open..offset + close + ticks);
        at = close + ticks;
    }
    ranges
}

/// The start of the next run of exactly `ticks` backticks at or after `from`.
fn find_run(line: &str, from: usize, ticks: usize) -> Option<usize> {
    let mut at = from;
    while let Some(found) = line[at..].find('`').map(|offset| at + offset) {
        let run = line[found..].chars().take_while(|c| *c == '`').count();
        if run == ticks {
            return Some(found);
        }
        at = found + run;
    }
    None
}

pub(crate) fn inside(ranges: &[Range<usize>], at: usize) -> bool {
    ranges
        .iter()
        .any(|range| range.start <= at && at < range.end)
}
