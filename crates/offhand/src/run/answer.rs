//! What an endpoint answered, read as a model's reply (see `own_key`, which
//! asks it), and how much of an answer an error shows.

use offhand_core::brain::ModelError;
use offhand_core::text::printable;
use serde_json::Value;

/// The most characters an error shows of what the endpoint answered.
const SHOWN_CHARS_MOST: usize = 200;

/// What an error says in place of what the endpoint wrote, when the
/// request held the key.
pub(super) const NOT_SHOWN: &str = ". The rest is not shown while a key is sent (harness.key_env), since an \
                         answer may say the key back";

/// The reply in `body`, which the endpoint answered with `status`, or why it
/// holds none: an error that asking again may mend is `Transient`, and one
/// that a setting or the endpoint must mend is `Final`. With `keyed`, the
/// request held the key, and the error shows nothing the endpoint wrote.
pub(super) fn judge(status: u16, body: &[u8], keyed: bool) -> Result<String, ModelError> {
    let read = json(status, body, keyed)?;
    let Some(message) = read
        .as_ref()
        .and_then(|read| read.pointer("/choices/0/message"))
    else {
        return Err(ModelError::Final(format!(
            "the endpoint answered {status} with what is no chat completion (is \
             harness.base_url the address of its API?){}",
            starts(body, keyed)
        )));
    };
    let reply = message["content"].as_str().unwrap_or_default().trim();
    if reply.is_empty() {
        return Err(ModelError::Transient(format!(
            "the endpoint answered {status} with a message that holds no text"
        )));
    }
    Ok(reply.to_owned())
}

/// The names in the list of models in `body`, answered with `status`.
/// Errors are those of `judge`.
pub(super) fn models(status: u16, body: &[u8], keyed: bool) -> Result<Vec<String>, ModelError> {
    let read = json(status, body, keyed)?;
    let Some(list) = read.as_ref().and_then(|read| read["data"].as_array()) else {
        return Err(ModelError::Final(format!(
            "the endpoint answered {status} with what is no list of models{}",
            starts(body, keyed)
        )));
    };
    let names = list.iter().filter_map(|model| model["id"].as_str());
    Ok(names.map(str::to_owned).collect())
}

/// Whether `line` of a reply that is sent piece by piece holds some text of
/// it, and not only that it begins or that the model thinks.
pub(super) fn holds_text(line: &[u8]) -> bool {
    let read = line.strip_prefix(b"data:");
    let read = read.and_then(|data| serde_json::from_slice::<Value>(data).ok());
    let text = read
        .as_ref()
        .and_then(|read| read.pointer("/choices/0/delta/content"));
    text.and_then(Value::as_str)
        .is_some_and(|text| !text.is_empty())
}

/// The JSON in `body`, none when it is not JSON, or why the `status` it was
/// answered with is no success.
fn json(status: u16, body: &[u8], keyed: bool) -> Result<Option<Value>, ModelError> {
    let starts = starts(body, keyed);
    match status {
        200..=299 => Ok(serde_json::from_slice(body).ok()),
        300..=399 => Err(ModelError::Final(format!(
            "the endpoint answered {status}, which sends the request on to another address, \
             and offhand follows none: the window's text goes only to the host \
             harness.base_url names"
        ))),
        // The service was busy, or broke: asking again may work.
        408 | 429 | 500..=599 => Err(ModelError::Transient(format!(
            "the endpoint answered {status}{starts}"
        ))),
        _ => Err(ModelError::Final(format!(
            "the endpoint answered {status}{starts}"
        ))),
    }
}

/// What an error says of how an answer starts.
fn starts(body: &[u8], keyed: bool) -> String {
    shown(body, keyed, ". Its answer starts: ")
}

/// `intro` and the first `SHOWN_CHARS_MOST` characters of `text`, each
/// that could end or reorder a line as its escape. Nothing for no text,
/// and with `keyed` no character of it: the endpoint wrote `text`, and may
/// have written the key into it in any form.
pub(super) fn shown(text: &[u8], keyed: bool, intro: &str) -> String {
    let text = String::from_utf8_lossy(text);
    let text = text.trim();
    if text.is_empty() {
        String::new()
    } else if keyed {
        NOT_SHOWN.to_owned()
    } else {
        let cut: String = text.chars().take(SHOWN_CHARS_MOST).collect();
        format!("{intro}{}", printable(&cut))
    }
}
