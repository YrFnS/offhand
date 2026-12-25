//! Whether a browser keeps its web page from the accessibility bus.
//!
//! A program built on Chromium, a browser as much as an app that draws
//! itself as a page, puts its window on the bus and nothing of the page in
//! it, unless it was started with the switch
//! `--force-renderer-accessibility`: Chromium 159 with the session's own
//! switch on gave its window with no element inside. A program says which
//! toolkit made its elements, so no program's name is asked for.

use offhand_core::error::Error;

use crate::atspi;
use crate::bus::{Bus, PROPERTIES};
use crate::gone::answered;
use crate::mapping::{FRAME, WEB_PAGE};
use crate::one::Read;

/// The toolkit as Chromium names itself.
const CHROMIUM: &str = "Chromium";

/// Whether `all`, what was read of a window, its frame first, is a window
/// of Chromium's without a page. A dialog of a program that has one is no
/// frame, and has no page to show.
pub(crate) fn withheld(bus: &mut Bus, all: &[Read]) -> Result<bool, Error> {
    let Some(frame) = all.first().filter(|frame| frame.facts.role == FRAME) else {
        return Ok(false);
    };
    if all.iter().any(|one| one.cut || one.facts.role == WEB_PAGE) {
        return Ok(false);
    }
    let root = "/org/a11y/atspi/accessible/root";
    let toolkit = ("org.a11y.atspi.Application", "ToolkitName");
    let asked = bus.method(&frame.node.app, root, PROPERTIES, "Get", &toolkit)?;
    let said = answered(bus, &[asked])?;
    let named = said.first().and_then(atspi::held::<String>);
    Ok(named.as_deref() == Some(CHROMIUM))
}
