//! The picture of the session's window that goes with a turn when the text
//! says too little of it: for a model that takes pictures, and only while the
//! person turned them on (`harness.pictures`).
//!
//! A picture shows what the app drew, and the text of a window leaves some of
//! that out: the text of a password field and of one for a payment card (see
//! `perception`). So no picture is made of a window that holds such a field,
//! filled in or not, nor of one of which offhand knows that it did not read
//! all: what it could not read may be such a field. The window is read before
//! the picture and again after it, and neither reading may find one. The
//! second one is what the model is shown beside the picture.
//!
//! What stays unknown: an app that gives other programs no elements at all
//! draws its fields as it likes, and no reading finds them.

use super::look::Look;
use super::model::Model;
use crate::config::ScreenshotSettings;
use crate::perception::Picture;
use crate::platform::Platform;
use crate::session::Session;

/// The most bytes a picture may be as text. A model service refuses a
/// request above a size of its own: Anthropic's takes 5 MB for one picture.
// Fixed: how large a picture is, is `screenshot.side_pixels`. One that is
// longer than this is made smaller, as for a message of `offhand mcp`.
const ROOM: usize = 4 << 20;

/// The picture that goes with the turn after `screen`, when one is due and
/// one can be taken. `again` reads the window once more, and what it read
/// takes the place of `screen`. With no picture the turn is as it would be:
/// that one could not be taken ends nothing.
pub(super) fn picture(
    session: &mut Session,
    platform: &mut dyn Platform,
    model: &dyn Model,
    settings: Option<&ScreenshotSettings>,
    screen: &mut Look,
    again: &mut dyn FnMut(&mut Session, &mut dyn Platform) -> Look,
) -> Option<Picture> {
    session.picture_is_past();
    let settings = settings.filter(|_| model.takes_pictures())?;
    if matches!(screen, Look::Failed(_)) || !session.little_to_read(settings.few_elements) {
        return None;
    }
    let captured = session.capture(platform).ok()?;
    *screen = again(session, platform);
    // The window may be another one by now, which holds more.
    if matches!(screen, Look::Failed(_)) || !session.little_to_read(settings.few_elements) {
        return None;
    }
    let picture = Picture::fitting(&captured, settings.side_pixels, ROOM, &[]).ok()?;
    session.pictured(picture.shot.shown());
    Some(picture)
}
