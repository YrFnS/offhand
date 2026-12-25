//! A reply that an endpoint sends piece by piece, as server-sent events: each
//! is a line `data: {...}` in either form of API (see `api`). What a piece
//! holds of the reply's text, and whether the pieces were the whole reply: an
//! endpoint says at the end why it stopped writing, and a reply that was cut
//! can end in the middle of a line.

use offhand_core::brain::ModelError;
use serde_json::Value;

use super::api::{Api, whole};

/// The JSON of the event in `line`. None for a line that is none, as a blank
/// one, a comment and `data: [DONE]`.
fn event(line: &[u8]) -> Option<Value> {
    serde_json::from_slice(line.strip_prefix(b"data:")?).ok()
}

impl Api {
    /// The text of the reply that `line` holds, and not that it begins or
    /// that the model thinks.
    pub fn text_of(self, line: &[u8]) -> Option<String> {
        self.text_in(&event(line)?)
    }

    fn text_in(self, event: &Value) -> Option<String> {
        let at = match self {
            Self::Chat => "/choices/0/delta/content",
            Self::Messages { .. } => "/delta/text",
        };
        let text = event.pointer(at)?.as_str()?;
        (!text.is_empty()).then(|| text.to_owned())
    }

    /// The reply in `body`, when that was sent piece by piece, or why it is
    /// none. None for a body that was not: an endpoint may send its reply
    /// whole though it was asked for pieces. Nothing the endpoint wrote is in
    /// an error.
    pub fn joined(self, body: &[u8]) -> Option<Result<String, ModelError>> {
        let mut events = body.split(|byte| *byte == b'\n').filter_map(event);
        let mut next = events.next();
        next.as_ref()?;
        let (mut text, mut stop) = (String::new(), None);
        while let Some(event) = next {
            // Its service broke while it wrote.
            if !event["error"].is_null() {
                return Some(Err(ModelError::Transient(
                    "the endpoint sent an error in place of the rest of its reply".to_owned(),
                )));
            }
            text.extend(self.text_in(&event));
            let at = match self {
                Self::Chat => "/choices/0/finish_reason",
                Self::Messages { .. } => "/delta/stop_reason",
            };
            let why = event.pointer(at).and_then(Value::as_str);
            stop = why.map(str::to_owned).or(stop);
            next = events.next();
        }
        let ended = match self {
            Self::Chat => match stop.as_deref() {
                Some("stop") => Ok(()),
                Some("length") => Err(ModelError::Final(
                    "the reply was cut off at the most its endpoint lets it hold".to_owned(),
                )),
                Some("content_filter") => Err(ModelError::Final(
                    "the model's service cut the reply off".to_owned(),
                )),
                Some(_) | None => Err(ModelError::Transient(
                    "the endpoint did not say that its reply was whole (its `finish_reason` is \
                     not `stop`)"
                        .to_owned(),
                )),
            },
            Self::Messages { reply_tokens } => whole(stop.as_deref(), reply_tokens),
        };
        Some(ended.and_then(|()| {
            let none = || {
                ModelError::Transient("the endpoint answered with no text in its reply".to_owned())
            };
            Some(text)
                .filter(|text| !text.trim().is_empty())
                .ok_or_else(none)
        }))
    }
}
