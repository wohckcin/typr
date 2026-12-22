//! Mochi's templates in typr's syntax.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::content::template;

use super::value::Value;
use super::{entries, text};

pub(super) struct Template<'v> {
    /// `None` when the template has no text, which leaves a card its own.
    pub(super) text: Option<Rc<str>>,
    /// The name each field id goes by in typr.
    pub(super) names: HashMap<&'v str, String>,
    /// The ids of the image fields. One holds what to search for, not a file's name.
    pub(super) searches: HashSet<&'v str>,
}

impl<'v> Template<'v> {
    pub(super) fn read(record: &'v Value) -> Result<Self, String> {
        let mut names = HashMap::new();
        let mut searches = HashSet::new();
        // What a placeholder writes, to what the field goes by here.
        let mut renamed = HashMap::new();
        let mut taken = HashSet::new();
        for (key, field) in entries(record, "fields", "a template")? {
            let id = key.text().ok_or("a template has a field without an id")?;
            let written = text(field, "name", "a template field")?
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .unwrap_or(id);
            // typr computes a card's name and deck itself and ignores a field called either, and
            // `Name` is what Mochi calls every template's first field.
            let mut name = if template::is_dynamic(written) {
                format!("{written} field")
            } else {
                written.to_string()
            };
            while !taken.insert(name.clone()) {
                name.push_str(" 2");
            }
            renamed.entry(written).or_insert_with(|| name.clone());
            names.insert(id, name);
            if field.get("type").and_then(Value::text) == Some("image") {
                searches.insert(id);
            }
        }
        let text = text(record, "content", "a template")?
            .filter(|content| !content.trim().is_empty())
            .map(|content| convert_template(content, &renamed).into());
        Ok(Self {
            text,
            names,
            searches,
        })
    }
}

/// A Mochi template in typr's syntax, with its fields `renamed`.
///
/// `<<#Field>>…<</Field>>` becomes `{{#Field}}…{{/Field}}`. A block shown while a field is empty,
/// `<<^Field>>…<</Field>>`, has no counterpart: its markers are escaped, so they stay readable text
/// instead of being taken for fields.
fn convert_template(content: &str, renamed: &HashMap<&str, String>) -> String {
    let own = |name: &str| {
        let name = name.trim();
        renamed.get(name).map_or(name, String::as_str).to_string()
    };
    let mut out = String::with_capacity(content.len());
    let mut open: Vec<(String, bool)> = Vec::new();
    let mut rest = content;
    while let Some((before, after)) = rest.split_once("<<") {
        let Some((marker, tail)) = after.split_once(">>") else {
            break;
        };
        out.push_str(before);
        rest = tail;
        let marker = marker.trim();
        if let Some(name) = marker.strip_prefix('#') {
            let name = own(name);
            out.push_str(&format!("{{{{#{name}}}}}"));
            open.push((name, true));
            continue;
        }
        let converted = if let Some(name) = marker.strip_prefix('/') {
            let name = own(name);
            let opened = open.iter().rposition(|(own, _)| *own == name);
            opened
                .is_some_and(|at| open.remove(at).1)
                .then(|| format!("{{{{/{name}}}}}"))
        } else if let Some(name) = marker.strip_prefix('^') {
            open.push((own(name), false));
            None
        } else {
            Some(format!("<<{}>>", own(marker)))
        };
        out.push_str(&converted.unwrap_or_else(|| format!("<\\<{marker}>>")));
    }
    out.push_str(rest);
    out
}
