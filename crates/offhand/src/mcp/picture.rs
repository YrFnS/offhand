//! The picture `observe` adds to its snapshot: of the session's window and
//! nothing else, made in memory, sent once and kept nowhere. What stays is
//! its size and the place on screen it showed, so that a later `act` can
//! name one of its pixels.

use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Picture;
use offhand_core::platform::Platform;
use serde_json::{Value, json};

use super::holder::Holder;
use super::protocol::MESSAGE_BYTES;
use super::tools::coded;
use crate::screenshot::print;

/// Room for the text of the line about a picture, and for nothing else:
/// it is set aside before the picture is taken, and what the line says
/// comes from the picture. The longest line has 79 characters of words,
/// eight whole numbers of 32 bits, at most 11 characters each, and two
/// scales, each one such number divided by another and at most 28
/// characters: 223 in all, none of which JSON escapes.
const LINE_BYTES: usize = 256;

/// Adds to `reply`, which is complete, the content that follows the
/// snapshot's text in the result of an `observe` that worked. Nothing when
/// no picture is owed: the caller did not ask for one and the snapshot
/// says enough. Otherwise one line of text, and after it the picture when
/// one could be taken.
///
/// The line gives the picture's size, the place on screen it shows and the
/// scale between the two, in the words of `offhand screenshot`. With no
/// picture it says why there is none, which is not a failure of `observe`.
///
/// A picture gets what `reply` leaves of the size a message may have,
/// whatever fills the rest: the caller's id, the snapshot, the wrapping of
/// either revision. A picture too long for that is made smaller, and is
/// left out when that fails. With room for no picture at all, the window
/// is not captured.
pub fn add(reply: &mut Value, holder: &mut Holder, platform: Result<&mut dyn Platform, &Error>) {
    // An `observe` that worked had a screen to read.
    let (true, Ok(platform)) = (holder.owes_picture(), platform) else {
        return;
    };
    let line = |text: String| json!({ "type": "text", "text": text });
    let image = |data: String| json!({ "type": "image", "data": data, "mimeType": "image/png" });
    // What an item to come adds around its text: itself and a comma.
    let around = |item: Value| item.to_string().len() + 1;
    // The reply as it is with its line break, then the line with all its
    // text and the image with none. What is left is the room for the
    // image's text: base64 has no character that JSON escapes.
    let written = reply.to_string().len() + 1;
    let line_bytes = around(line(String::new())) + LINE_BYTES;
    let taken = written + line_bytes + around(image(String::new()));
    let room = MESSAGE_BYTES.saturating_sub(taken);
    let least = Picture::least();
    let picture = if room < least {
        Err(Error::new(
            ErrorCode::Io,
            format!(
                "the smallest picture is {least} bytes as text, and this reply has room for {room}"
            ),
        ))
    } else {
        holder.picture(platform, room)
    };
    let more = match picture {
        Ok(picture) => vec![
            line(print(&picture.shot).0.trim_end().replace('\n', "; ")),
            image(picture.base64),
        ],
        Err(error) => vec![line(format!("no picture: {}", coded(&error)))],
    };
    if let Some(content) = reply
        .pointer_mut("/result/content")
        .and_then(Value::as_array_mut)
    {
        content.extend(more);
    }
}
