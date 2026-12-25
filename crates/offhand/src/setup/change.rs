//! Adds one entry to the text of a settings file and leaves every other
//! character of it as it is.
//!
//! The file is another program's. So the entry goes in as text at one place,
//! and the result is parsed and compared: it must hold what the file held
//! and the entry, and nothing else, or there is no change.

use serde_json::{Deserializer, Value, json};
use toml::Table;

/// The change of one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// The file has an entry of that name.
    Has,
    /// `text` goes in at the byte `at`.
    Add { at: usize, text: String },
}

impl Change {
    /// The file `before` once the change is made.
    pub fn made(&self, before: &str) -> String {
        match self {
            Self::Has => before.to_owned(),
            Self::Add { at, text } => format!("{}{text}{}", &before[..*at], &before[*at..]),
        }
    }
}

/// Adds the member `name` with the value `entry` to the object that `within`
/// leads to in the JSON `before`, the first of that object. An object of
/// `within` that is not there is made. The error says why it cannot be done.
pub fn json(before: &str, within: &[&str], name: &str, entry: &Value) -> Result<Change, String> {
    let held: Value = serde_json::from_str(before).map_err(|error| {
        format!("it is not plain JSON ({error}); a file with comments is one offhand leaves alone")
    })?;
    // The object the entry goes in, as deep as the file has them.
    let (mut object, mut open, mut left) = (&held, start(before, 0), within);
    while let [next, rest @ ..] = left {
        let Some(inner) = object.get(next) else {
            break;
        };
        let place = members(before, open)
            .into_iter()
            .find(|(member, _)| member == next);
        open = place
            .ok_or("the place for the entry was not found in it")?
            .1;
        (object, left) = (inner, rest);
    }
    if !object.is_object() {
        return Err("it is not laid out as the harness documents it".to_owned());
    }
    if left.is_empty() && object.get(name).is_some() {
        return Ok(Change::Has);
    }
    let path: Vec<&str> = left.iter().copied().chain([name]).collect();
    let (first, inner) = path.split_first().ok_or("no name was given")?;
    let value = inner
        .iter()
        .rev()
        .fold(entry.clone(), |value, name| json!({ *name: value }));
    let at = open + 1;
    let text = member(before, open, first, &value);
    let change = Change::Add { at, text };

    let mut wanted = held.clone();
    let mut object = &mut wanted;
    for name in within {
        object = &mut object[*name];
        if object.is_null() {
            *object = json!({});
        }
    }
    object[name] = entry.clone();
    match serde_json::from_str::<Value>(&change.made(before)) {
        Ok(after) if after == wanted => Ok(change),
        Ok(_) | Err(_) => Err("the entry does not fit in it without another change".to_owned()),
    }
}

/// The text of the member `name` for the start of the object whose `{` is at
/// `open`, laid out as that object is.
fn member(file: &str, open: usize, name: &str, value: &Value) -> String {
    let inside = &file[open + 1..];
    let first = inside.trim_start();
    let space = &inside[..inside.len() - first.len()];
    let empty = first.starts_with('}');
    let line = &file[..open];
    let line = &line[line.rfind('\n').map_or(0, |at| at + 1)..];
    let outer = &line[..line.len() - line.trim_start().len()];
    let name = Value::from(name);
    if !empty && !space.contains('\n') {
        // The file is on one line, or this object is.
        return format!("{space}{name}: {value},");
    }
    let indent = if empty {
        format!("{outer}  ")
    } else {
        space[space.rfind('\n').map_or(0, |at| at + 1)..].to_owned()
    };
    let laid = format!("{value:#}").replace('\n', &format!("\n{indent}"));
    let mut text = format!("\n{indent}{name}: {laid}");
    if !empty {
        text.push(',');
    } else if !space.contains('\n') {
        text += &format!("\n{outer}");
    }
    in_lines_of(file, &text)
}

/// The members of the object whose `{` is at `open`: the name of each, and
/// where its value starts. `file` is valid JSON.
fn members(file: &str, open: usize) -> Vec<(String, usize)> {
    let mut found = Vec::new();
    let mut at = open + 1;
    loop {
        at = start(file, at);
        if file[at..].starts_with(',') {
            at = start(file, at + 1);
        }
        let Some((Value::String(name), end)) = value(file, at) else {
            return found;
        };
        let colon = start(file, end);
        let begins = start(file, colon + 1);
        let Some((_, end)) = value(file, begins) else {
            return found;
        };
        found.push((name, begins));
        at = end;
    }
}

/// The JSON value that starts at `at`, and where it ends.
fn value(file: &str, at: usize) -> Option<(Value, usize)> {
    let mut values = Deserializer::from_str(file.get(at..)?).into_iter();
    let value = values.next()?.ok()?;
    Some((value, at + values.byte_offset()))
}

/// The first character from `at` on that is no space.
fn start(file: &str, at: usize) -> usize {
    let rest = file.get(at..).unwrap_or_default();
    at + rest.len() - rest.trim_start().len()
}

/// Adds the table `block`, which is `[<within>.<name>]` and its lines, to the
/// end of the TOML `before`.
pub fn toml(before: &str, within: &str, name: &str, block: &str) -> Result<Change, String> {
    let held: Table = before
        .parse()
        // Only its message: the whole error quotes a line of the file, which
        // may hold a key.
        .map_err(|error: toml::de::Error| format!("it is not valid TOML: {}", error.message()))?;
    let has = held.get(within).and_then(|servers| servers.get(name));
    if has.is_some() {
        return Ok(Change::Has);
    }
    let gap = match before {
        "" => "",
        text if text.ends_with('\n') => "\n",
        _ => "\n\n",
    };
    let change = Change::Add {
        at: before.len(),
        text: in_lines_of(before, &format!("{gap}{block}\n")),
    };
    let after: Result<Table, _> = change.made(before).parse();
    let mut after = after.map_err(|_| "its tables leave no place for the entry".to_owned())?;
    // Without the entry it must be what it was.
    if let Some(servers) = after.get_mut(within).and_then(toml::Value::as_table_mut) {
        servers.remove(name);
        if servers.is_empty() && !held.contains_key(within) {
            after.remove(within);
        }
    }
    if after == held {
        Ok(change)
    } else {
        Err("its tables leave no place for the entry".to_owned())
    }
}

/// `text` with the line ends of `file`.
fn in_lines_of(file: &str, text: &str) -> String {
    if file.contains("\r\n") {
        text.replace('\n', "\r\n")
    } else {
        text.to_owned()
    }
}
