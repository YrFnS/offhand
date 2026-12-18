//! The report of `offhand doctor` on an OS where offhand only lists the
//! windows, apps and displays so far, which is Linux: the platform line
//! says what display server was found, and the checks after it are not
//! made. Like `Report::of`, it asks nothing of the OS.

use super::{
    ADMIN, BEHIND, Check, ConfigFact, PLATFORM, Report, SCREEN, STOP_KEY, config_check, problem,
    unknown,
};

/// What was found of the display server.
pub struct DisplayServer {
    /// The display `DISPLAY` names, with whether an X server answers there
    /// and, if not, the words of the failure. None when it names none.
    pub x11: Option<(String, Result<(), String>)>,
    /// Whether the session names a Wayland display. It is looked at only
    /// when `x11` is None.
    pub wayland: bool,
}

/// A check that waits for offhand to do more than list.
fn only_lists(name: &'static str) -> Check {
    unknown(
        name,
        "not checked, because offhand only lists windows, apps and displays on this operating \
         system so far",
        "Nothing to do here until the platform line says ok.",
    )
}

impl Report {
    pub fn listing_only(config: &ConfigFact, display: &DisplayServer) -> Self {
        let platform = match (&display.x11, display.wayland) {
            (Some((named, Ok(()))), _) => problem(
                PLATFORM,
                format!(
                    "an X11 display answers at DISPLAY={named}, and on Linux this build of \
                     offhand only lists windows, apps and displays so far: it cannot read a \
                     window or act on one yet"
                ),
                "Use `offhand windows`, `offhand apps` and `offhand displays`, which work here. \
                 Nothing on this computer needs fixing.",
            ),
            (Some((named, Err(error))), _) => problem(
                PLATFORM,
                format!("no X server took a connection at DISPLAY={named}: {error}"),
                "Check that DISPLAY names the X server of your desktop session and that this \
                 user may connect to it. On Linux offhand only lists windows, apps and displays \
                 so far.",
            ),
            (None, true) => problem(
                PLATFORM,
                "this is a Wayland session with no X11 display (DISPLAY is not set), and offhand \
                 needs X11",
                "Log in to an X11 session, which a login screen often calls Xorg. On Linux \
                 offhand only lists windows, apps and displays so far.",
            ),
            (None, false) => problem(
                PLATFORM,
                "no display server was found: neither DISPLAY nor WAYLAND_DISPLAY is set",
                "Run offhand inside an X11 desktop session. On Linux offhand only lists \
                 windows, apps and displays so far.",
            ),
        };
        let unchecked = [SCREEN, BEHIND, STOP_KEY, ADMIN].map(only_lists);
        let checks = [config_check(config), platform].into_iter();
        Self(checks.chain(unchecked).collect())
    }
}
