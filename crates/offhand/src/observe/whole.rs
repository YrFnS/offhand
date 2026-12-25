//! `observe` with `from`: the whole text of one element in place of the list
//! of elements. The MCP server gives it in pieces, which its session holds
//! to one text (`Session::text`). A run of the command line remembers
//! nothing of the run before, so it gives all the rest at once.

use offhand_core::config::Limits;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::{Filter, Piece, Snapshot};
use offhand_core::platform::{Platform, Window};
use serde_json::{Value, json};

use crate::window_form;

/// The element whose text `filter` asks for and the place to start at, None
/// when it asks for the elements. `from` says where in the text of the
/// element `within` names to start, so without that element, and with a
/// filter of elements beside it, it is `invalid_args`.
pub fn asked(filter: &Filter) -> Result<Option<(u32, usize)>, Error> {
    let Filter {
        interactive,
        surfaces,
        subtree,
        text,
        role,
        from,
    } = filter;
    let Some(from) = *from else {
        return Ok(None);
    };
    match (*subtree, *interactive || *surfaces, text, role) {
        (Some(id), false, None, None) => Ok(Some((id, from))),
        _ => Err(Error::new(
            ErrorCode::InvalidArgs,
            "`from` reads the text of one element: give it with `within` and no other filter",
        )),
    }
}

/// All the text of `#id` of `snapshot` from its character `from` on, in one
/// read of its app.
pub(super) fn rest(
    platform: &mut dyn Platform,
    snapshot: &Snapshot,
    (id, from): (u32, usize),
    limits: &Limits,
) -> Result<Piece, Error> {
    let all = Limits {
        text_piece_chars: usize::MAX,
        ..limits.clone()
    };
    snapshot.text(id, from, &all, |element, most| platform.text(element, most))
}

/// The text form of `piece`, under a line naming its window, and the JSON
/// form.
pub fn print(window: &Window, piece: &Piece, limits: &Limits) -> (String, Value) {
    let chars = limits.snapshot_text_chars;
    let named = window_form::text(window, chars);
    let text = format!("window {named}\n{}", piece.to_text(chars));
    let data = json!({
        "window": window_form::json(window, chars),
        "text": piece.to_json(chars),
    });
    (text, data)
}
