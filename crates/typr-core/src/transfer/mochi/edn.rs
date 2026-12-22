//! EDN, the notation of `data.edn`: <https://github.com/edn-format/edn>

use super::value::{DEPTH, Value, instant, number};

/// Read the one value `text` holds.
pub(crate) fn parse(text: &str) -> Result<Value, String> {
    let mut reader = Reader {
        text,
        at: 0,
        depth: 0,
    };
    let value = reader.value()?;
    reader.skip()?;
    if reader.peek().is_some() {
        return Err(reader.wrong("something follows the first value"));
    }
    Ok(value)
}

struct Reader<'t> {
    text: &'t str,
    at: usize,
    depth: usize,
}

impl<'t> Reader<'t> {
    fn rest(&self) -> &'t str {
        &self.text[self.at..]
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn next(&mut self) -> Result<char, String> {
        let found = self
            .peek()
            .ok_or_else(|| self.wrong("the data ends early"))?;
        self.at += found.len_utf8();
        Ok(found)
    }

    fn wrong(&self, what: &str) -> String {
        format!("{what}, at byte {}", self.at)
    }

    /// Step over whitespace, commas, comments and discarded forms.
    fn skip(&mut self) -> Result<(), String> {
        loop {
            match self.peek() {
                Some(c) if c.is_whitespace() || c == ',' => self.at += c.len_utf8(),
                Some(';') => self.at += self.rest().find('\n').unwrap_or(self.rest().len()),
                Some('#') if self.rest().starts_with("#_") => {
                    self.at += 2;
                    self.nested(Self::value)?;
                }
                _ => return Ok(()),
            }
        }
    }

    /// Run `read` one level deeper, refusing to pass [`DEPTH`].
    fn nested<T>(
        &mut self,
        read: impl FnOnce(&mut Self) -> Result<T, String>,
    ) -> Result<T, String> {
        if self.depth == DEPTH {
            return Err(self.wrong(&format!("the data nests deeper than {DEPTH} levels")));
        }
        self.depth += 1;
        let found = read(self);
        self.depth -= 1;
        found
    }

    fn value(&mut self) -> Result<Value, String> {
        self.skip()?;
        match self.peek() {
            None => Err(self.wrong("the data ends early")),
            Some('(') => self.items(')').map(Value::List),
            Some('[') => self.items(']').map(Value::List),
            Some('{') => Value::map(self.items('}')?).map_err(|what| self.wrong(&what)),
            Some('"') => self.string().map(Value::Str),
            Some('\\') => self.character().map(|c| Value::Str(c.to_string())),
            Some('#') => self.tagged(),
            Some(c @ (')' | ']' | '}')) => Err(self.wrong(&format!("{c:?} closes nothing"))),
            Some(_) => self.atom(),
        }
    }

    /// The values between the bracket here and its `close`.
    fn items(&mut self, close: char) -> Result<Vec<Value>, String> {
        self.next()?;
        self.nested(|reader| {
            let mut items = Vec::new();
            loop {
                reader.skip()?;
                if reader.peek() == Some(close) {
                    reader.at += 1;
                    return Ok(items);
                }
                items.push(reader.value()?);
            }
        })
    }

    fn string(&mut self) -> Result<String, String> {
        self.next()?;
        let mut out = String::new();
        loop {
            let rest = self.rest();
            let stop = rest
                .find(['"', '\\'])
                .ok_or_else(|| self.wrong("the data ends inside a string"))?;
            out.push_str(&rest[..stop]);
            self.at += stop;
            if self.next()? == '"' {
                return Ok(out);
            }
            out.push(match self.next()? {
                't' => '\t',
                'r' => '\r',
                'n' => '\n',
                'b' => '\x08',
                'f' => '\x0c',
                c @ ('"' | '\\') => c,
                'u' => self.unicode()?,
                _ => return Err(self.wrong("a string holds an unknown escape")),
            });
        }
    }

    /// The character of a unicode escape. One that takes two UTF-16 units is written as two escapes.
    fn unicode(&mut self) -> Result<char, String> {
        let mut units = vec![self.unit()?];
        if (0xD800..0xDC00).contains(&units[0]) && self.rest().starts_with("\\u") {
            self.at += 2;
            units.push(self.unit()?);
        }
        char::decode_utf16(units)
            .next()
            .and_then(Result::ok)
            .ok_or_else(|| self.wrong("a unicode escape names no character"))
    }

    fn unit(&mut self) -> Result<u16, String> {
        let digits = self
            .rest()
            .get(..4)
            .filter(|digits| digits.bytes().all(|byte| byte.is_ascii_hexdigit()))
            .ok_or_else(|| self.wrong("a unicode escape needs four digits"))?;
        self.at += 4;
        u16::from_str_radix(digits, 16).map_err(|error| self.wrong(&error.to_string()))
    }

    fn character(&mut self) -> Result<char, String> {
        self.next()?;
        let start = self.at;
        let first = self.next()?;
        self.token();
        match &self.text[start..self.at] {
            "newline" => Ok('\n'),
            "space" => Ok(' '),
            "tab" => Ok('\t'),
            "return" => Ok('\r'),
            "formfeed" => Ok('\x0c'),
            "backspace" => Ok('\x08'),
            one if one.len() == first.len_utf8() => Ok(first),
            code if code.len() == 5 && first == 'u' => {
                self.at = start + 1;
                self.unicode()
            }
            _ => Err(self.wrong("a character has an unknown name")),
        }
    }

    /// A set, or a tag and the value it marks. An unknown tag reads as that value, so data this app
    /// does not use cannot refuse a file.
    fn tagged(&mut self) -> Result<Value, String> {
        self.next()?;
        if self.peek() == Some('{') {
            return self.items('}').map(Value::List);
        }
        let tag = self.token();
        if tag.is_empty() {
            return Err(self.wrong("a tag has no name"));
        }
        let value = self.nested(Self::value)?;
        if tag != "inst" {
            return Ok(value);
        }
        value
            .text()
            .and_then(instant)
            .map(Value::Instant)
            .ok_or_else(|| self.wrong("an #inst is not a timestamp"))
    }

    fn atom(&mut self) -> Result<Value, String> {
        Ok(match self.token() {
            "nil" => Value::Nil,
            "true" => Value::Bool(true),
            "false" => Value::Bool(false),
            token => match token.strip_prefix(':') {
                Some("") => return Err(self.wrong("a keyword has no name")),
                Some(name) => Value::Keyword(name.to_string()),
                None => number(token).unwrap_or_else(|| Value::Str(token.to_string())),
            },
        })
    }

    /// Everything up to the next delimiter.
    fn token(&mut self) -> &'t str {
        let rest = self.rest();
        let end = rest
            .find(|c: char| c.is_whitespace() || ",;\"()[]{}".contains(c))
            .unwrap_or(rest.len());
        self.at += end;
        &rest[..end]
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

    #[test]
    fn every_value_kind_reads() {
        let one = || Value::Map(vec![(key("a"), Value::Int(1))]);
        for (source, value) in [
            ("nil", Value::Nil),
            ("true", Value::Bool(true)),
            ("false", Value::Bool(false)),
            ("-12", Value::Int(-12)),
            ("+7N", Value::Int(7)),
            ("2.5e1", Value::Float(25.0)),
            (":remembered?", key("remembered?")),
            (":mochi/deck", key("mochi/deck")),
            ("symbol", text("symbol")),
            (r"\a", text("a")),
            (r"\u", text("u")),
            (r"\newline", text("\n")),
            (r"\u00e9", text("é")),
            ("(1 2)", Value::List(vec![Value::Int(1), Value::Int(2)])),
            (
                "[1, [:a]]",
                Value::List(vec![Value::Int(1), Value::List(vec![key("a")])]),
            ),
            ("#{:a}", Value::List(vec![key("a")])),
            ("{:a 1}", one()),
            (r#"{"b" nil}"#, Value::Map(vec![(text("b"), Value::Nil)])),
            (
                r##"#inst "1970-01-01T00:00:01.500-00:00""##,
                Value::Instant(1500),
            ),
            (r##"#uuid "531a379e""##, text("531a379e")),
            ("#mochi/thing {:a 1}", one()),
        ] {
            assert_eq!(parse(source), Ok(value), "{source}");
        }
    }

    #[test]
    fn string_escapes_read() {
        assert_eq!(
            parse(r#""a\"b\\c\nd\te\u00e9\uD83D\uDE00 — é""#),
            Ok(text("a\"b\\c\nd\teé😀 — é"))
        );
        for source in [r#""\q""#, r#""\uD83D""#, r#""\u12""#, r#""\u+123""#] {
            assert!(parse(source).is_err(), "{source}");
        }
    }

    #[test]
    fn comments_and_discarded_forms_are_stepped_over() {
        assert_eq!(
            parse("; a file\n[1 #_[2 {:a 3}] ; two\n #_ #_ 4 5 6 #_7] ; end"),
            Ok(Value::List(vec![Value::Int(1), Value::Int(6)]))
        );
    }

    #[test]
    fn nesting_past_the_limit_is_refused() {
        let nest = |depth: usize| format!("{}{}", "[".repeat(depth), "]".repeat(depth));
        assert!(parse(&nest(128)).is_ok());
        assert!(parse(&nest(129)).expect_err("too deep").contains("128"));
        for opener in ["[", "{", "(", "#{", "#a ", "#_"] {
            assert!(parse(&opener.repeat(1_000_000)).is_err(), "{opener}");
        }
    }

    #[test]
    fn broken_input_is_refused() {
        let whole = r##"{:version 2 :decks [{:name "A" :at #inst "2026-01-01"}]}"##;
        assert!(parse(whole).is_ok());
        for end in 0..whole.len() {
            assert!(parse(&whole[..end]).is_err(), "{}", &whole[..end]);
        }
        for source in [
            "",
            "]",
            "[1 2}",
            "{:a}",
            "1 2",
            ":",
            "# 1",
            "#inst 5",
            r##"#inst "soon""##,
            r"\nope",
        ] {
            assert!(parse(source).is_err(), "{source}");
        }
    }
}
