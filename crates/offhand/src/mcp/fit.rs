//! A reply is never longer than a message may be, whatever a window holds
//! and whatever the caller's id is. Only the longest text of a tool's result
//! gives way; a picture was fitted to the room before it was taken
//! (`picture`).

use serde_json::Value;

use super::protocol::{INTERNAL_ERROR, MESSAGE_BYTES, failure, refuse};

/// What a text ends with when its end did not fit.
const CUT: &str = "\n(cut here: the rest does not fit in a message of 1048576 bytes; observe a part \
                   of the window with `within`, `role` or `text`)";

/// What stands in place of a snapshot as JSON, of which no part is JSON.
const NO_JSON: &str = "io: the window as JSON does not fit in a message of 1048576 bytes; observe a \
                       part of it with `within`, `role` or `text`, or observe it as text";

/// `message` as the one line that is written, without its line break. JSON
/// escapes a new line in a string.
pub fn line(message: &Value) -> String {
    let fits = |line: &String| line.len() < MESSAGE_BYTES;
    let whole = message.to_string();
    if fits(&whole) {
        return whole;
    }
    let over = whole.len() + 1 - MESSAGE_BYTES;
    let less = shortened(message.clone(), over).map(|less| less.to_string());
    if let Some(less) = less.filter(fits) {
        return less;
    }
    // The id fills the message: it is as long as the caller made it.
    let refused = |id: Option<Value>| {
        let said = "the reply does not fit in a message beside an `id` this long; what was asked \
                    may have been done";
        failure(id, refuse(INTERNAL_ERROR, said)).to_string()
    };
    let with_id = refused(message.get("id").cloned());
    if fits(&with_id) {
        with_id
    } else {
        refused(None)
    }
}

/// `reply` with `over` bytes less in the longest text of its result. None
/// when it has no text that long.
fn shortened(mut reply: Value, over: usize) -> Option<Value> {
    let result = reply.get_mut("result")?;
    let content = result.get_mut("content")?.as_array_mut()?;
    let texts = content.iter_mut().filter_map(|item| match item {
        Value::Object(item) => match item.get_mut("text") {
            Some(Value::String(text)) => Some(text),
            Some(_) | None => None,
        },
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_) => {
            None
        }
    });
    let text = texts.max_by_key(|text| text.len())?;
    if text.starts_with('{') {
        NO_JSON.clone_into(text);
        result["isError"] = true.into();
        return Some(reply);
    }
    let written = |text: &str| text.chars().map(escaped).sum::<usize>();
    let room = written(text).checked_sub(over + written(CUT))?;
    let mut used = 0;
    let end = text.char_indices().find(|(_, c)| {
        used += escaped(*c);
        used > room
    });
    let end = end.map_or(text.len(), |(at, _)| at);
    // An element is a line, and half of one says something else.
    let end = text[..end].rfind('\n').unwrap_or(end);
    text.truncate(end);
    text.push_str(CUT);
    Some(reply)
}

/// How many bytes `c` takes in a string of JSON as `serde_json` writes it.
const fn escaped(c: char) -> usize {
    match c {
        '"' | '\\' | '\n' | '\r' | '\t' | '\u{8}' | '\u{c}' => 2,
        '\0'..='\u{1f}' => 6,
        _ => c.len_utf8(),
    }
}
