//! What a reply cost in tokens, where its endpoint says so: the `usage` of
//! a reply, which each form of API (see `api`) names in its own words and,
//! for a reply that came piece by piece (see `parts`), in its own places.
//!
//! - A chat completion names `prompt_tokens` and `completion_tokens`. Sent
//!   piece by piece it names them in a piece near the end, and only where
//!   its service sends that piece: OpenAI's own does when the request asks
//!   for it with `stream_options`, which offhand does not send.
//! - A message names `input_tokens` and `output_tokens`, and apart from the
//!   first what it wrote to its cache and read from it
//!   (`cache_creation_input_tokens`, `cache_read_input_tokens`): the three
//!   together are what the model was sent. Sent piece by piece, its
//!   `message_start` names what it was sent and each `message_delta` what
//!   it has written by then.
//!
//! Only these numbers are read, and nothing else of the reply is kept. What
//! is no whole number a reply can cost is no count: a text, a number below
//! 0 or with a fraction, one too large. With one of its counts unreadable a
//! reply has none, and so has a reply that names none: absent, never zero.

use offhand_core::brain::Tokens;
use serde_json::{Map, Value};

use super::api::Api;
use super::parts::event;

/// The count `usage` names as `key`: a `u32`, as the most tokens a reply
/// may hold is one (`harness.reply_tokens`). No reply costs more.
fn count(usage: &Map<String, Value>, key: &str) -> Option<u64> {
    let count = usage.get(key)?.as_u64()?;
    u32::try_from(count).ok().map(u64::from)
}

/// The same, for a count that a reply may leave out, or name as null, which
/// `usage` holds no more than one left out.
fn count_or_none(usage: &Map<String, Value>, key: &str) -> Option<u64> {
    if usage.contains_key(key) {
        count(usage, key)
    } else {
        Some(0)
    }
}

impl Api {
    /// What the reply in `body` cost, which came whole or piece by piece.
    pub fn tokens(self, body: &[u8]) -> Option<Tokens> {
        let mut usage = Map::new();
        // Each count is the last a reply names: one sent piece by piece
        // counts up.
        let mut names = |named: Option<&Value>, but: &str| {
            let named = named.and_then(Value::as_object).into_iter().flatten();
            let named = named.filter(|(key, count)| *key != but && !count.is_null());
            usage.extend(named.map(|(key, count)| (key.clone(), count.clone())));
        };
        let mut pieces = body.split(|byte| *byte == b'\n').filter_map(event);
        match pieces.next() {
            None => names(serde_json::from_slice::<Value>(body).ok()?.get("usage"), ""),
            Some(first) => {
                for piece in [first].into_iter().chain(pieces) {
                    // A message that starts has written nothing to count yet.
                    names(piece.pointer("/message/usage"), "output_tokens");
                    names(piece.get("usage"), "");
                }
            }
        }
        match self {
            Self::Chat => Some(Tokens {
                input: count(&usage, "prompt_tokens")?,
                output: count(&usage, "completion_tokens")?,
            }),
            Self::Messages { .. } => Some(Tokens {
                input: count(&usage, "input_tokens")?
                    + count_or_none(&usage, "cache_creation_input_tokens")?
                    + count_or_none(&usage, "cache_read_input_tokens")?,
                output: count(&usage, "output_tokens")?,
            }),
        }
    }
}
