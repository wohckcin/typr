//! What both of Mochi's encodings decode to, and the readings the two share.

use crate::time::DAY_MS;

/// How deep one value may sit inside others, so a hostile file cannot exhaust the stack.
pub(super) const DEPTH: usize = 128;

/// One decoded value. A set or a list reads as a list; a symbol, character, UUID or URI as a string.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Value {
    Nil,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    Keyword(String),
    List(Vec<Value>),
    Map(Vec<(Value, Value)>),
    /// Milliseconds since the Unix epoch.
    Instant(i64),
}

impl Value {
    /// What this map holds under the keyword `key`. A nil value reads as an absent one.
    pub(super) fn get(&self, key: &str) -> Option<&Value> {
        let Value::Map(pairs) = self else {
            return None;
        };
        pairs
            .iter()
            .find(|(own, _)| own.text() == Some(key))
            .map(|(_, value)| value)
            .filter(|value| **value != Value::Nil)
    }

    /// The text of a string or a keyword: Mochi writes ids as either.
    pub(super) fn text(&self) -> Option<&str> {
        match self {
            Value::Str(text) | Value::Keyword(text) => Some(text),
            _ => None,
        }
    }

    /// The map whose keys and values alternate in `items`.
    pub(super) fn map(items: Vec<Value>) -> Result<Value, String> {
        let mut pairs = Vec::with_capacity(items.len() / 2);
        let mut items = items.into_iter();
        while let Some(key) = items.next() {
            let value = items.next().ok_or("a map has a key without a value")?;
            pairs.push((key, value));
        }
        Ok(Value::Map(pairs))
    }
}

/// A number as both encodings write it. One past `i64` reads as a float rather than wrapping.
pub(super) fn number(text: &str) -> Option<Value> {
    let digits = text.strip_suffix(['N', 'M']).unwrap_or(text);
    if !digits
        .trim_start_matches(['+', '-'])
        .starts_with(|c: char| c.is_ascii_digit())
    {
        return None;
    }
    digits
        .parse()
        .map(Value::Int)
        .or_else(|_| digits.parse().map(Value::Float))
        .ok()
}

/// An RFC 3339 timestamp as epoch milliseconds. EDN also lets one stop after the date, or leave the
/// offset out, which both mean UTC.
pub(super) fn instant(text: &str) -> Option<i64> {
    let (date, time) = text.split_once(['T', 't']).unwrap_or((text, "00:00:00"));
    let [year, month, day] = numbers(date, '-', [4, 2, 2])?;
    if !(1..=12).contains(&month) {
        return None;
    }
    let first = days(year, month, 1);
    let next = if month == 12 {
        days(year + 1, 1, 1)
    } else {
        days(year, month + 1, 1)
    };
    if !(1..=next - first).contains(&day) {
        return None;
    }

    let (clock, zone) = time.split_at(time.find(['Z', 'z', '+', '-']).unwrap_or(time.len()));
    let (clock, fraction) = clock.split_once('.').unwrap_or((clock, "0"));
    let [hour, minute, second] = numbers(clock, ':', [2, 2, 2])?;
    if hour > 23 || minute > 59 || second > 60 {
        return None;
    }
    if fraction.is_empty() || !fraction.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let millis: i64 = format!("{fraction:0<3}").get(..3)?.parse().ok()?;
    let offset = match zone {
        "" | "Z" | "z" => 0,
        zone => {
            let [hours, minutes] = numbers(&zone[1..], ':', [2, 2])?;
            let minutes = hours * 60 + minutes;
            if zone.starts_with('-') {
                -minutes
            } else {
                minutes
            }
        }
    };
    let seconds = hour * 3600 + (minute - offset) * 60 + second;
    Some((first + day - 1) * DAY_MS + seconds * 1000 + millis)
}

/// Exactly `N` unsigned numbers of the given `widths`, separated by `by`.
fn numbers<const N: usize>(text: &str, by: char, widths: [usize; N]) -> Option<[i64; N]> {
    let mut parts = text.split(by);
    let mut found = [0; N];
    for (slot, width) in found.iter_mut().zip(widths) {
        let part = parts.next()?;
        if part.len() != width || !part.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        *slot = part.parse().ok()?;
    }
    parts.next().is_none().then_some(found)
}

/// Days from 1970-01-01 to a date in the Gregorian calendar, by counting from 1 March.
fn days(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let leaps = year.div_euclid(4) - year.div_euclid(100) + year.div_euclid(400);
    year * 365 + leaps + of_year - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_timestamp_reads_as_epoch_milliseconds() {
        for (text, ms) in [
            ("1970-01-01T00:00:00Z", 0),
            ("1970-01-01", 0),
            ("1969-12-31T23:59:59.999Z", -1),
            ("1985-04-12T23:20:50.52Z", 482_196_050_520),
            ("2000-02-29T00:00:00.000-00:00", 951_782_400_000),
            ("2026-01-11T01:30:00.1239+01:30", 1_768_089_600_123),
        ] {
            assert_eq!(instant(text), Some(ms), "{text}");
        }
    }

    #[test]
    fn a_timestamp_that_names_no_moment_is_refused() {
        for text in [
            "",
            "yesterday",
            "2026-13-01",
            "2026-02-29",
            "2026-01-00",
            "2026-1-1",
            "2026-01-01T25:00:00Z",
            "2026-01-01T00:00:00.Z",
            "2026-01-01T00:00:00+0100",
            "2026-01-01T00:00:00Zé",
        ] {
            assert_eq!(instant(text), None, "{text}");
        }
    }

    #[test]
    fn a_number_past_the_integer_range_reads_as_a_float() {
        let past = 9_223_372_036_854_775_808.0;
        assert_eq!(number("9223372036854775807"), Some(Value::Int(i64::MAX)));
        assert_eq!(number("9223372036854775808"), Some(Value::Float(past)));
        assert_eq!(number("-3N"), Some(Value::Int(-3)));
        assert_eq!(number("1.5M"), Some(Value::Float(1.5)));
        assert_eq!(number("inf"), None);
    }
}
