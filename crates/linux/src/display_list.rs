//! The displays of the desktop, as the RandR extension lists its monitors.
//! Nothing here changes a display setting.

use std::ops::RangeInclusive;

use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Bounds;
use offhand_core::platform::Display;
use x11rb::errors::ReplyError;
use x11rb::protocol::randr::ConnectionExt;
use x11rb::protocol::xproto::AtomEnum;

use crate::window_list::text;
use crate::x11::{Desktop, lost};

/// Every display that is on, numbered from 1 in the order the server lists
/// them, which has the primary one first when one is set. The bounds are in
/// the pixels window bounds are in.
///
/// X11 keeps no scale for a display. What stands in for it is `Xft.dpi`
/// in the server's resources, the one size for the whole desktop that
/// toolkits scale by, so every display here has the same scale.
pub(crate) fn list(desktop: &Desktop) -> Result<Vec<Display>, Error> {
    let none = |why: String| {
        Error::new(
            ErrorCode::Unsupported,
            format!("this X server does not list its displays (RandR 1.5 monitors): {why}"),
        )
    };
    let asked = desktop.conn().randr_get_monitors(desktop.root, true);
    let monitors = match asked.map_err(|error| none(error.to_string()))?.reply() {
        Ok(reply) => reply.monitors,
        Err(ReplyError::X11Error(error)) => return Err(none(format!("{:?}", error.error_kind))),
        Err(ReplyError::ConnectionError(error)) => return Err(lost(error)),
    };
    let resources = desktop.property(desktop.root, AtomEnum::RESOURCE_MANAGER.into(), u32::MAX)?;
    let resources = resources.and_then(|read| text(&read, false));
    let scale_percent = resources.map_or(100, |resources| scale_percent(&resources));
    let numbered = (1..).zip(monitors).map(|(number, monitor)| Display {
        number,
        bounds: Bounds {
            x: monitor.x.into(),
            y: monitor.y.into(),
            width: monitor.width.into(),
            height: monitor.height.into(),
        },
        scale_percent,
        primary: monitor.primary,
    });
    Ok(numbered.collect())
}

/// The `Xft.dpi` that is believed, in dots to the inch: half the plain
/// size, 96, to five times it. X11 sets no bounds, and anyone may write the
/// resource, so these rest on what a desktop is set to, not on a standard:
/// a scale setting goes from 100% up to a few times that, and text a little
/// under 96 is set by hand. They keep out a slip such as 0.4 or 1e300,
/// which would be a scale of 0% or of billions.
const BELIEVED_DPI: RangeInclusive<f64> = 48.0..=480.0;

/// The scale the X resources `resources` set, in percent: their `Xft.dpi`
/// line holds the dots to the inch, and 96 of them is 100 percent. 100 when
/// no line sets a number that is believed (`BELIEVED_DPI`).
pub(crate) fn scale_percent(resources: &str) -> u32 {
    let dpi = resources
        .lines()
        .filter_map(|line| line.strip_prefix("Xft.dpi:")?.trim().parse::<f64>().ok())
        .find(|dpi| BELIEVED_DPI.contains(dpi));
    // 50 to 500, so the number fits.
    dpi.map_or(100, |dpi| (dpi * 100.0 / 96.0).round() as u32)
}
