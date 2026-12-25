//! The change of what a key of the layout lists: a lent key gets a keysym
//! and is emptied again.

use offhand_core::error::{Error, ErrorCode};
use x11rb::errors::ReplyError;
use x11rb::protocol::xproto::ConnectionExt as _;

use super::still;
use crate::keysym::NO_SYMBOL;
use crate::typing::Layout;
use crate::x11::{Desktop, lost};

/// Empties each key of `lent` that `layout`, the layout now, still lists
/// as it was lent. A key that lists anything else is another program's
/// now, or was never changed, and is left as it is.
pub(super) fn blank(desktop: &Desktop, layout: &Layout, lent: &[(u8, u32)]) -> Result<(), Error> {
    let nothing = vec![NO_SYMBOL; layout.per];
    let ours = |lent: &&(u8, u32)| lent.1 != NO_SYMBOL && still(layout, **lent);
    let mut ours = lent.iter().filter(ours);
    ours.try_for_each(|(code, _)| remap(desktop, *code, &nothing))
}

/// Gives the key `code` the keysyms `names`, one for each level.
pub(super) fn remap(desktop: &Desktop, code: u8, names: &[u32]) -> Result<(), Error> {
    let per = u8::try_from(names.len()).map_err(|_| {
        Error::new(
            ErrorCode::Io,
            "a key of the layout lists more keysyms than X allows",
        )
    })?;
    let sent = desktop.conn().change_keyboard_mapping(1, code, per, names);
    sent.map_err(lost)?.check().map_err(|error| match error {
        ReplyError::X11Error(error) => Error::new(
            ErrorCode::Io,
            format!(
                "the X server did not change the keyboard layout for a typed character: {error:?}"
            ),
        ),
        ReplyError::ConnectionError(error) => lost(error),
    })
}
