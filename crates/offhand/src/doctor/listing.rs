//! The report of `offhand doctor` on an OS where offhand lists the windows,
//! apps and displays and reads a window's elements, and does not act yet,
//! which is Linux: the platform line says what display server was found,
//! the screen reading line says whether the accessibility bus answers, and
//! the checks of acting are not made. Like `Report::of`, it asks nothing of
//! the OS.

use super::{
    ADMIN, BEHIND, Check, ConfigFact, PLATFORM, Report, SCREEN, STOP_KEY, config_check, ok,
    problem, unknown,
};

/// An accessibility bus that gave no answer.
pub struct Unread {
    /// False when no session bus answered to say where the bus is.
    pub session_bus: bool,
    /// False when nothing on the session bus starts the accessibility bus.
    pub installed: bool,
    /// The words of the failure. Empty where nothing is installed.
    pub error: String,
}

/// What was found of the display server and of the accessibility bus,
/// which windows are read through.
pub struct DisplayServer {
    /// The display `DISPLAY` names, with whether an X server answers there
    /// and, if not, the words of the failure. None when it names none.
    pub x11: Option<(String, Result<(), String>)>,
    /// Whether the session names a Wayland display. It is looked at only
    /// when `x11` is None.
    pub wayland: bool,
    /// Where the accessibility bus answers, whether the session's switch
    /// for accessibility is on. None when the bus was not asked, which it
    /// is only where an X server answers.
    pub reading: Option<Result<bool, Unread>>,
}

/// A check that has no probe on this operating system yet (offhand does act on
/// an element on Linux; these three checks are only not made there).
fn cannot_act(name: &'static str) -> Check {
    unknown(
        name,
        "not checked, because offhand has no check for it on this operating system yet",
        "Nothing to do here: this line says what is not checked, not what is wrong.",
    )
}

fn screen(reading: Option<&Result<bool, Unread>>) -> Check {
    let unread = match reading {
        None => {
            return unknown(
                SCREEN,
                "not checked, because no X11 display answered",
                "Fix the platform line first, then run `offhand doctor` again.",
            );
        }
        Some(Ok(true)) => {
            let says = "the accessibility bus of this session answers, so offhand can read \
                        what windows show";
            return ok(SCREEN, says);
        }
        Some(Ok(false)) => {
            return problem(
                SCREEN,
                "the accessibility bus of this session answers, and accessibility is switched \
                 off in it, so an app that looks at that switch gives offhand no elements",
                "Switch it on with `gsettings set org.gnome.desktop.interface \
                 toolkit-accessibility true`, then start the app again.",
            );
        }
        Some(Err(unread)) => unread,
    };
    let error = &unread.error;
    if !unread.session_bus {
        problem(
            SCREEN,
            format!("no session bus says where the accessibility bus is: {error}"),
            "Run offhand inside your desktop session, as the user who is logged in to it: there \
             DBUS_SESSION_BUS_ADDRESS or XDG_RUNTIME_DIR names the session bus.",
        )
    } else if !unread.installed {
        problem(
            SCREEN,
            "this session has no accessibility bus: nothing on the session bus provides \
             org.a11y.Bus",
            "Install at-spi2-core (on Debian and Ubuntu: `sudo apt install at-spi2-core`), then \
             log in again.",
        )
    } else {
        problem(
            SCREEN,
            format!("offhand got no answer from the accessibility bus: {error}"),
            "Log out and in again, which starts the accessibility bus anew. Where \
             AT_SPI_BUS_ADDRESS or DBUS_SESSION_BUS_ADDRESS is set, each must name a Unix socket \
             of this computer.",
        )
    }
}

impl Report {
    pub fn not_acting(config: &ConfigFact, display: &DisplayServer) -> Self {
        let platform = match (&display.x11, display.wayland) {
            (Some((named, Ok(()))), _) => problem(
                PLATFORM,
                format!(
                    "an X11 display answers at DISPLAY={named}, and on Linux this build of \
                     offhand lists windows, apps and displays, reads a window and acts on its \
                     elements, and `offhand doctor` does not yet check what acting needs there"
                ),
                "Use `offhand windows`, `offhand apps`, `offhand displays`, `offhand observe` and \
                 `offhand act`, which work here. Nothing on this computer needs fixing for this \
                 line.",
            ),
            (Some((named, Err(error))), _) => problem(
                PLATFORM,
                format!("no X server took a connection at DISPLAY={named}: {error}"),
                "Check that DISPLAY names the X server of your desktop session and that this \
                 user may connect to it. On Linux offhand needs an X11 display to list, read and \
                 act on windows.",
            ),
            (None, true) => problem(
                PLATFORM,
                "this is a Wayland session with no X11 display (DISPLAY is not set), and offhand \
                 needs X11",
                "Log in to an X11 session, which a login screen often calls Xorg. On Linux \
                 offhand needs an X11 display to list, read and act on windows.",
            ),
            (None, false) => problem(
                PLATFORM,
                "no display server was found: neither DISPLAY nor WAYLAND_DISPLAY is set",
                "Run offhand inside an X11 desktop session. On Linux offhand needs an \
                 X11 display to list, read and act on windows.",
            ),
        };
        let screen = screen(display.reading.as_ref());
        let unchecked = [BEHIND, STOP_KEY, ADMIN].map(cannot_act);
        let checks = [config_check(config), platform, screen].into_iter();
        Self(checks.chain(unchecked).collect())
    }
}
