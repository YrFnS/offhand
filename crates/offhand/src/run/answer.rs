//! What an endpoint answered, whichever form of API it speaks (see `api`):
//! what its status means, its list of models, and how much of an answer an
//! error shows.

use offhand_core::brain::ModelError;
use offhand_core::text::printable;
use serde_json::Value;

/// The most characters an error shows of what the endpoint answered.
const SHOWN_CHARS_MOST: usize = 200;

/// What an error says in place of what the endpoint wrote, when the
/// request held the key.
pub(super) const NOT_SHOWN: &str = ". The rest is not shown while a key is sent (harness.key_env), since an \
                         answer may say the key back";

/// The names in the list of models in `body`, answered with `status`.
/// Errors are those of `Api::reply`.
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

/// The JSON in `body`, none when it is not JSON, or why the `status` it was
/// answered with is no success.
pub(super) fn json(status: u16, body: &[u8], keyed: bool) -> Result<Option<Value>, ModelError> {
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
pub(super) fn starts(body: &[u8], keyed: bool) -> String {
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
