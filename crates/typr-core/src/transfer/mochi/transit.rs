//! Transit's JSON encoding, the format of `data.json`: <https://github.com/cognitect/transit-format>

use serde_json::Value as Json;

use super::value::{Value, instant, number};

/// What marks an array as a map whose keys and values alternate.
const MAP: &str = "^ ";
/// A cache code's digits are the characters from `0` on, and it has at most two.
const CODE_DIGITS: usize = 44;
const CACHE_SIZE: usize = CODE_DIGITS * CODE_DIGITS;
/// The most text cache codes may stand for. A code is a few bytes and the text it repeats can be
/// megabytes, so the entry limit alone does not bound what a file decodes to.
const EXPANDED_LIMIT: usize = 256 * 1024 * 1024;

/// Read the one value `bytes` holds. `serde_json` refuses an array or object 128 levels down, which
/// bounds the recursion here too.
pub(crate) fn parse(bytes: &[u8]) -> Result<Value, String> {
    let json: Json = serde_json::from_slice(bytes).map_err(|error| error.to_string())?;
    Reader::default().value(json)
}

#[derive(Default)]
struct Reader {
    cache: Vec<String>,
    expanded: usize,
}

impl Reader {
    fn value(&mut self, json: Json) -> Result<Value, String> {
        match json {
            Json::Null => Ok(Value::Nil),
            Json::Bool(value) => Ok(Value::Bool(value)),
            Json::Number(value) => {
                number(&value.to_string()).ok_or_else(|| format!("{value} is not a number"))
            }
            Json::String(text) => scalar(self.cached(text, false)?),
            Json::Array(items) => self.array(items),
            Json::Object(entries) => {
                // The verbose form: a map is an object, and so is a tagged value.
                let mut pairs = Vec::with_capacity(entries.len());
                let only = entries.len() == 1;
                for (key, value) in entries {
                    if only && let Some(tag) = key.strip_prefix("~#") {
                        return tagged(tag, self.value(value)?);
                    }
                    pairs.push((scalar(self.cached(key, true)?)?, self.value(value)?));
                }
                Ok(Value::Map(pairs))
            }
        }
    }

    fn array(&mut self, items: Vec<Json>) -> Result<Value, String> {
        let mut found = Vec::with_capacity(items.len());
        let mut items = items.into_iter();
        match items.next() {
            None => {}
            Some(Json::String(first)) if first == MAP => {
                while let Some(key) = items.next() {
                    found.push(match key {
                        Json::String(key) => scalar(self.cached(key, true)?)?,
                        key => self.value(key)?,
                    });
                    if let Some(value) = items.next() {
                        found.push(self.value(value)?);
                    }
                }
                return Value::map(found);
            }
            Some(Json::String(first)) => {
                let first = self.cached(first, false)?;
                if let Some(tag) = first.strip_prefix("~#") {
                    let (Some(value), None) = (items.next(), items.next()) else {
                        return Err(format!("the tag {tag:?} does not mark one value"));
                    };
                    return tagged(tag, self.value(value)?);
                }
                found.push(scalar(first)?);
            }
            Some(first) => found.push(self.value(first)?),
        }
        for item in items {
            found.push(self.value(item)?);
        }
        Ok(Value::List(found))
    }

    /// `text` with a cache code replaced by the string it stands for. Reader and writer number the
    /// cacheable strings in the order they meet them, and both start over when the codes run out.
    fn cached(&mut self, text: String, map_key: bool) -> Result<String, String> {
        if text.starts_with('^') && text != MAP {
            let found = code_index(&text)
                .and_then(|index| self.cache.get(index))
                .ok_or_else(|| format!("the cache code {text:?} stands for nothing"))?;
            self.expanded += found.len();
            if self.expanded > EXPANDED_LIMIT {
                return Err("the repeated text is larger than this build reads".to_string());
            }
            return Ok(found.clone());
        }
        let named = ["~:", "~$", "~#"].iter().any(|mark| text.starts_with(mark));
        // The length is in UTF-16 units, which is how the JavaScript and Java writers count.
        if (map_key || named) && text.encode_utf16().nth(3).is_some() {
            if self.cache.len() == CACHE_SIZE {
                self.cache.clear();
            }
            self.cache.push(text.clone());
        }
        Ok(text)
    }
}

fn code_index(code: &str) -> Option<usize> {
    let digit = |byte: &u8| {
        byte.checked_sub(b'0')
            .map(usize::from)
            .filter(|digit| *digit < CODE_DIGITS)
    };
    match code.as_bytes() {
        [_, low] => digit(low),
        [_, high, low] => Some(digit(high)? * CODE_DIGITS + digit(low)?),
        _ => None,
    }
}

/// A string as the scalar its first two characters say it is.
fn scalar(text: String) -> Result<Value, String> {
    let Some(rest) = text.strip_prefix('~') else {
        return Ok(Value::Str(text));
    };
    let Some(kind) = rest.chars().next() else {
        return Ok(Value::Str(text));
    };
    let body = &rest[kind.len_utf8()..];
    match kind {
        '~' | '^' | '`' => Some(Value::Str(rest.to_string())),
        ':' => Some(Value::Keyword(body.to_string())),
        '$' | 'u' | 'r' | 'c' | 'b' => Some(Value::Str(body.to_string())),
        '_' => Some(Value::Nil),
        '?' => match body {
            "t" => Some(Value::Bool(true)),
            "f" => Some(Value::Bool(false)),
            _ => None,
        },
        'i' | 'n' | 'f' => number(body),
        'd' | 'z' => body.parse().ok().map(Value::Float),
        'm' => body.parse().ok().map(Value::Instant),
        't' => instant(body).map(Value::Instant),
        _ => Some(Value::Str(text.clone())),
    }
    .ok_or_else(|| format!("a value marked ~{kind} cannot be read"))
}

/// A tagged value. A set, a list, a quoted value and a tag this app does not know read as what they
/// mark.
fn tagged(tag: &str, value: Value) -> Result<Value, String> {
    match (tag, value) {
        ("cmap", Value::List(items)) => Value::map(items),
        ("m", Value::Int(ms)) => Ok(Value::Instant(ms)),
        ("t", Value::Str(text)) => instant(&text)
            .map(Value::Instant)
            .ok_or_else(|| "a value marked ~#t cannot be read".to_string()),
        (_, value) => Ok(value),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(name: &str) -> Value {
        Value::Keyword(name.to_string())
    }

    fn text(text: &str) -> Value {
        Value::Str(text.to_string())
    }

    fn read(source: &str) -> Result<Value, String> {
        parse(source.as_bytes())
    }

    #[test]
    fn every_value_kind_reads() {
        let numbers = || Value::List(vec![Value::Int(1), Value::Int(2)]);
        let one = || Value::Map(vec![(key("a"), Value::Int(1))]);
        for (source, value) in [
            ("null", Value::Nil),
            (r#""~_""#, Value::Nil),
            ("true", Value::Bool(true)),
            (r#""~?f""#, Value::Bool(false)),
            ("-12", Value::Int(-12)),
            (r#""~i9223372036854775807""#, Value::Int(i64::MAX)),
            (r#""~n7""#, Value::Int(7)),
            ("2.5", Value::Float(2.5)),
            (r#""~d2.5""#, Value::Float(2.5)),
            (r#""~f2.5""#, Value::Float(2.5)),
            (r#""~z-INF""#, Value::Float(f64::NEG_INFINITY)),
            (r#""~:remembered?""#, key("remembered?")),
            (r#""~$symbol""#, text("symbol")),
            (r#""~u531a379e-31bb-4ce1""#, text("531a379e-31bb-4ce1")),
            (r#""~rhttps://nsh.dev""#, text("https://nsh.dev")),
            (r#""~cc""#, text("c")),
            (r#""~m1500""#, Value::Instant(1500)),
            (r#""~t1970-01-01T00:00:01.500Z""#, Value::Instant(1500)),
            (r##"["~#m", 1500]"##, Value::Instant(1500)),
            (
                r##"{"~#t": "1970-01-01T00:00:01.500Z"}"##,
                Value::Instant(1500),
            ),
            ("[1, 2]", numbers()),
            ("[]", Value::List(Vec::new())),
            (r##"["~#set", [1, 2]]"##, numbers()),
            (r##"["~#list", [1, 2]]"##, numbers()),
            (r##"["~#'", "quoted"]"##, text("quoted")),
            (r##"["~#unknown", [1, 2]]"##, numbers()),
            (
                r##"["~#cmap", [[1, 2], "~:a"]]"##,
                Value::Map(vec![(numbers(), key("a"))]),
            ),
            (r#"["^ ", "~:a", 1]"#, one()),
            (
                r#"["^ ", "b", null]"#,
                Value::Map(vec![(text("b"), Value::Nil)]),
            ),
            (r#"["^ "]"#, Value::Map(Vec::new())),
            (r#"{"~:a": 1}"#, one()),
        ] {
            assert_eq!(read(source), Ok(value), "{source}");
        }
    }

    #[test]
    fn an_escaped_string_loses_its_mark() {
        for (source, value) in [
            (r#""~~a""#, "~a"),
            (r#""~^a""#, "^a"),
            (r#""~`a""#, "`a"),
            (r#""~""#, "~"),
            (r#""\u00e9\n""#, "é\n"),
        ] {
            assert_eq!(read(source), Ok(text(value)), "{source}");
        }
    }

    #[test]
    fn a_cache_code_stands_for_the_string_it_repeats() {
        // Cached in order: ~:name (0), ~#list (1), "word" as a key (2). A string of three
        // characters and a plain string that is no key are not.
        let source = r##"[["^ ", "~:name", "plain text", "~:a", 1], ["~#list", ["^0"]],
                         ["^1", [["^ ", "word", "~:a"]]], ["^ ", "^2", "^0"]]"##;
        assert_eq!(
            read(source),
            Ok(Value::List(vec![
                Value::Map(vec![
                    (key("name"), text("plain text")),
                    (key("a"), Value::Int(1))
                ]),
                Value::List(vec![key("name")]),
                Value::List(vec![Value::Map(vec![(text("word"), key("a"))])]),
                Value::Map(vec![(text("word"), key("name"))]),
            ]))
        );
    }

    #[test]
    fn the_cache_uses_two_digits_and_starts_over_when_it_is_full() {
        let last = |count: usize, code: &str| {
            let keys: Vec<String> = (0..count).map(|n| format!("\"~:key{n:05}\"")).collect();
            match read(&format!("[{},\"{code}\"]", keys.join(","))) {
                Ok(Value::List(items)) => items.into_iter().next_back(),
                other => panic!("a list of keywords: {other:?}"),
            }
        };
        assert_eq!(last(50, "^["), Some(key("key00043")));
        assert_eq!(last(50, "^10"), Some(key("key00044")));
        assert_eq!(last(1936, "^[["), Some(key("key01935")));
        assert_eq!(last(1937, "^0"), Some(key("key01936")));
    }

    #[test]
    fn repeating_a_long_string_is_bounded() {
        let long = "k".repeat(1024 * 1024);
        let source = format!("[\"~:{long}\"{}]", ",\"^0\"".repeat(300));
        assert!(
            read(&source)
                .expect_err("300 MiB of text")
                .contains("larger")
        );
    }

    #[test]
    fn nesting_past_the_limit_is_refused() {
        let nest = |depth: usize| format!("{}{}", "[".repeat(depth), "]".repeat(depth));
        assert!(read(&nest(127)).is_ok());
        assert!(read(&nest(129)).is_err());
        assert!(read(&"[".repeat(1_000_000)).is_err());
    }

    #[test]
    fn broken_input_is_refused() {
        let whole = r##"["^ ","~:version",2,"~:decks",[["^ ","~:name","A"]]]"##;
        assert!(read(whole).is_ok());
        for end in 0..whole.len() {
            assert!(read(&whole[..end]).is_err(), "{}", &whole[..end]);
        }
        for source in [
            r#""^0""#,
            r#""^""#,
            r#""^~~""#,
            r#"["^ ", "~:a"]"#,
            r##"["~#set"]"##,
            r##"["~#set", [], []]"##,
            r#""~isoon""#,
            r#""~msoon""#,
            r#""~tsoon""#,
            r#""~?x""#,
        ] {
            assert!(read(source).is_err(), "{source}");
        }
    }
}
