//! The picture `observe` adds to its snapshot: of the session's window and
//! nothing else, made in memory, sent once and kept nowhere.

use offhand_core::platform::Platform;
use serde_json::{Value, json};

use super::holder::Holder;
use super::protocol::MESSAGE_BYTES;
use super::tools::coded;
use crate::screenshot::print;

/// What a reply holds around the snapshot's text and the picture's: the
/// JSON-RPC wrapping with the caller's id, the line about the picture, and
/// the names of the fields.
// shortcut: a fixed allowance; an id longer than about 3000 bytes can still
// push a reply past `MESSAGE_BYTES`. Pass the id's length down if a client
// ever sends such ids.
const AROUND_BYTES: usize = 4096;

/// The content that follows the snapshot's `text` in the result of an
/// `observe` that worked. Nothing when no picture is due: the caller did
/// not ask for one and the snapshot says enough. Otherwise one line of
/// text, and after it the picture when one could be taken.
///
/// The line gives the picture's size, the place on screen it shows and the
/// scale between the two, in the words of `offhand screenshot`. With no
/// picture it says why there is none, which is not a failure of `observe`.
/// The whole reply stays within the size a message may have: a picture
/// too long for that is made smaller, and is left out when that fails.
pub fn content(
    holder: &Holder,
    platform: &mut dyn Platform,
    asked: bool,
    text: &str,
) -> Vec<Value> {
    // As the reply will hold it: quoted, with its escapes. Base64 has no
    // character that JSON escapes.
    let quoted = Value::from(text).to_string().len();
    let room = MESSAGE_BYTES.saturating_sub(AROUND_BYTES + quoted);
    let line = |text: String| json!({ "type": "text", "text": text });
    match holder.picture(platform, asked, room) {
        None => Vec::new(),
        Some(Ok(picture)) => vec![
            line(print(&picture.shot).0.trim_end().replace('\n', "; ")),
            json!({ "type": "image", "data": picture.base64, "mimeType": "image/png" }),
        ],
        Some(Err(error)) => vec![line(format!("no picture: {}", coded(&error)))],
    }
}
