//! The text of one element in pieces, one to a call. Between two calls the
//! app goes on, so the number a caller names can be another element's by
//! then, and the text before the place it goes on from another text. Neither
//! is passed over in silence: the first is `stale_ref`, and with the second
//! the piece says that the text changed.
//!
//! The window is not read again for a piece. So the snapshot stays the
//! current one with all its numbers, and its handle is the element itself,
//! which the platform reads as it is at that moment.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

use super::{Session, fresh};
use crate::error::{Error, ErrorCode};
use crate::perception::{Element, Piece, grew, secret, text_of};
use crate::platform::Platform;
use crate::safety::secret_field;

/// What the last pieces of each text left known, by the number asked for.
#[derive(Debug, Default)]
pub(super) struct Pieces(HashMap<u32, Last>);

/// What the pieces read under one number left known of its element.
#[derive(Debug, Clone)]
struct Last {
    /// The element as it was at the last one, without its value.
    element: Element,
    /// How many characters the text had up to the end of the furthest
    /// piece, and what they hash to. None of the text itself is kept.
    end: usize,
    start: u64,
}

impl Session {
    /// The text of `#id` of the current snapshot from its character `from`
    /// on, as `Snapshot::text` gives it, but of the element as it is now.
    ///
    /// `stale_ref` when the number has another element than the last piece
    /// under it, when the element is gone or is no longer what the snapshot
    /// listed, and when no snapshot is current. When the text up to the end
    /// of the last piece is no longer what it was, the piece says so
    /// (`Piece::changed`). What was added at the end is no change, and a
    /// `from` of 0 starts anew. `refused` for a password and for the details
    /// of a payment card, and once the person at the machine has stopped the
    /// session.
    pub fn text(
        &mut self,
        platform: &mut dyn Platform,
        id: u32,
        from: usize,
    ) -> Result<Piece, Error> {
        // As `observe` does: this too acts on nothing.
        if let Err(stop) = self.may_act(platform)
            && self.stop_key.stopped()
        {
            return Err(stop);
        }
        let Some(snapshot) = self.live() else {
            return Err(Error::new(
                ErrorCode::StaleRef,
                "no snapshot is current, so the number names nothing; observe first",
            ));
        };
        snapshot.readable(id)?;
        if !self.holds(id) {
            return Err(fresh::stale(id, "may be another element by now"));
        }
        let limits = &self.limits;
        let spot = fresh::read_as(platform, Some(snapshot), id, |seen, now| {
            if grew(seen, now.role, &now.name, limits) {
                return Ok(());
            }
            fresh::still(seen, now)
        })?;
        let now = &spot.element;
        if secret_field(now).is_some() {
            return Err(secret(id));
        }
        let last = self.pieces.0.get(&id).filter(|_| from > 0);
        if let Some(Last { element: was, .. }) = last
            && (was.role, &was.name) != (now.role, &now.name)
            && !grew(was, now.role, &now.name, limits)
        {
            return Err(fresh::stale(
                id,
                "is another element than the one the last piece was read from, and can be read \
                 from 0",
            ));
        }
        let most = limits.text_piece_chars;
        let to = from.saturating_add(most).max(last.map_or(0, |l| l.end));
        let whole = text_of(now, limits, to, |most| platform.text(spot.handle, most))?;
        let changed = last.is_some_and(|last| start(&whole, last.end) != Some(last.start));
        let mut piece = Piece::of(now, &whole, from, most).map_err(|error| {
            if changed {
                let why = "it changed since the last piece, so read it again from 0";
                return Error::new(error.code, format!("{}: {why}", error.message));
            }
            error
        })?;
        piece.changed = changed;
        // A piece from further up leaves known what is known below it.
        let known = last.filter(|_| !changed).map_or(0, |last| last.end);
        let end = known.max(from + piece.text.chars().count());
        if let Some(start) = start(&whole, end) {
            let element = Element {
                value: None,
                ..spot.element
            };
            let last = Last {
                element,
                end,
                start,
            };
            self.pieces.0.insert(id, last);
        }
        Ok(piece)
    }
}

/// What the first `end` characters of `text` hash to. None when it has
/// fewer.
fn start(text: &str, end: usize) -> Option<u64> {
    let mut places = text.char_indices().map(|(at, _)| at).chain([text.len()]);
    let mut hasher = DefaultHasher::new();
    text[..places.nth(end)?].hash(&mut hasher);
    Some(hasher.finish())
}
