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
    let starts = shown(body, keyed, ". Its answer starts: ");
    match status {
        200..=299 => {}
        300..=399 => {
            return Err(ModelError::Final(format!(
                "the endpoint answered {status}, which sends the request on to another address, \
                 and offhand follows none: the window's text goes only to the host \
                 harness.base_url names"
            )));
        }
        // The service was busy, or broke: asking again may work.
        408 | 429 | 500..=599 => {
            return Err(ModelError::Transient(format!(
                "the endpoint answered {status}{starts}"
            )));
        }
        _ => {
            return Err(ModelError::Final(format!(
                "the endpoint answered {status}{starts}"
            )));
        }
    }
    let read: Option<Value> = serde_json::from_slice(body).ok();
    let Some(message) = read
        .as_ref()
        .and_then(|read| read.pointer("/choices/0/message"))
    else {
        return Err(ModelError::Final(format!(
            "the endpoint answered {status} with what is no chat completion (is \
             harness.base_url the address of its API?){starts}"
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
