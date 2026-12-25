//! `offhand act` and a line that names a point: it takes none.

use offhand_core::actions::Command;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::session::names_a_point;

/// `invalid_command` for a batch that names a point, before the screen is
/// read. Core would ask for a picture, which this command has no way to
/// send.
pub fn no_point(batch: &[Command]) -> Result<(), Error> {
    if !batch.iter().any(names_a_point) {
        return Ok(());
    }
    Err(Error::new(
        ErrorCode::InvalidCommand,
        "a point is a pixel of a picture of the window, and `offhand act` sends none, so it takes \
         no point and no line was run; name an element, as in `click #3`, or use the MCP server, \
         `offhand mcp`, whose observe sends a picture",
    ))
}
