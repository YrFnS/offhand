//! The report of `offhand doctor` on Linux: the platform line says what
//! display server was found, the screen reading line whether the
//! accessibility bus answers, and the lines after it what acting needs of
//! the X server (background acting goes through the bus; drive mode needs
//! XTEST, XInput and the stop-key watch, and refuses XWayland) and of the
//! window manager. Like `Report::of`, it asks nothing of the OS.

use super::{
    BEHIND, Check, ConfigFact, PLATFORM, Report, SCREEN, STOP_KEY, config_check, ok, problem,
    unknown,
};

const XWAYLAND: &str = "xwayland";
const DRIVE: &str = "drive input";
const PERSON: &str = "the person's own input";
const WINDOWS: &str = "window list";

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
    /// What acting needs of the X server. None where no X server answers.
    pub acting: Option<Acting>,
}

/// What was found of what acting needs of the X server. Each `Err` holds
/// the words of the failure.
pub struct Acting {
    /// Whether the server is XWayland.
    pub xwayland: bool,
    /// XTEST answers.
    pub xtest: Result<(), String>,
    /// XInput 2.1 or later answers. None where it was not asked (XWayland).
    pub xinput: Option<Result<(), String>>,
    /// The watch on the stop key starts. None where it was not tried
    /// (XWayland).
    pub stop_key: Option<Result<(), String>>,
    /// The window manager publishes a window list.
    pub windows: Result<(), String>,
}

/// A check not made, because no X11 display answered.
fn no_x11(name: &'static str) -> Check {
    unknown(
        name,
        "not checked, because no X11 display answered",
        "Fix the platform line first, then run `offhand doctor` again.",
    )
}

/// A check not made, because the server is XWayland, which the line above
/// it already reports.
fn on_xwayland(name: &'static str) -> Check {
    unknown(
        name,
        "not checked, because this X server is XWayland, where drive mode is refused",
        "Nothing to do here: the xwayland line says why drive mode is refused.",
    )
}

fn screen(reading: Option<&Result<bool, Unread>>) -> Check {
    let unread = match reading {
        None => {
            return no_x11(SCREEN);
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
    pub fn of_linux(config: &ConfigFact, display: &DisplayServer, stop_key: &str) -> Self {
        let platform = match (&display.x11, display.wayland) {
            (Some((named, Ok(()))), _) => ok(
                PLATFORM,
                format!(
                    "an X11 display answers at DISPLAY={named}, and on Linux this build of \
                     offhand lists windows, apps and displays, reads a window and acts on it"
                ),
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
        let behind = behind(display);
        let rest = match &display.acting {
            Some(acting) => acting_checks(acting, stop_key),
            None => [XWAYLAND, DRIVE, PERSON, STOP_KEY, WINDOWS]
                .map(no_x11)
                .into(),
        };
        let checks = [config_check(config), platform, screen, behind].into_iter();
        Self(checks.chain(rest).collect())
    }
}

/// Background acting goes through the accessibility bus that screen
/// reading uses, so it is ok where that answers and is on.
fn behind(display: &DisplayServer) -> Check {
    match display.reading {
        Some(Ok(true)) => ok(
            BEHIND,
            "offhand acts on a window that is behind others through the accessibility bus, \
             which answers, and leaves the window where it is",
        ),
        _ => unknown(
            BEHIND,
            "not checked, because acting behind goes through the accessibility bus and it is \
             not answering or not switched on",
            "Fix the screen reading line first, then run `offhand doctor` again.",
        ),
    }
}

fn acting_checks(acting: &Acting, key: &str) -> Vec<Check> {
    let xwayland = if acting.xwayland {
        problem(
            XWAYLAND,
            "this X server is XWayland, so drive mode is refused: an X client sees the \
             keyboard and the pointer only while an X11 window has them, and offhand could miss \
             the stop key or your own input while a Wayland window has the keyboard. Reading \
             windows and acting in the background are not affected",
            "To use drive mode, log in to a pure X11 session (a login screen often calls it \
             Xorg). Nothing on this computer is broken.",
        )
    } else {
        ok(
            XWAYLAND,
            "this X server is not XWayland, so drive mode is not refused",
        )
    };
    let drive = match &acting.xtest {
        Ok(()) => ok(
            DRIVE,
            "the XTEST extension answers, so drive mode can post input",
        ),
        Err(error) => problem(
            DRIVE,
            format!("drive mode cannot post input: {error}"),
            "Use an X server that has the XTEST extension, which Xorg has by default. \
             Background mode needs no input and still works.",
        ),
    };
    let person = match &acting.xinput {
        None => on_xwayland(PERSON),
        Some(Ok(())) => ok(
            PERSON,
            "XInput 2.1 or later answers, so offhand can tell when you use your mouse or \
             keyboard and pause",
        ),
        Some(Err(error)) => problem(
            PERSON,
            format!("offhand cannot watch your own input: {error}"),
            "Use an X server with XInput 2.1 or later (Xorg since 2012). Without it drive mode \
             is refused.",
        ),
    };
    let stop = match &acting.stop_key {
        None => on_xwayland(STOP_KEY),
        Some(Ok(())) => ok(
            STOP_KEY,
            format!("offhand can watch for `{key}`, the key that stops it"),
        ),
        Some(Err(error)) => problem(
            STOP_KEY,
            format!("offhand cannot watch for `{key}`, the key that stops it: {error}"),
            "Set safety.stop_key in the settings file to a named key such as esc or f12, a \
             letter from a to z or a digit that your keyboard layout has.",
        ),
    };
    let windows = match &acting.windows {
        Ok(()) => ok(
            WINDOWS,
            "the window manager publishes a window list, so `offhand windows` and window lines \
             work",
        ),
        Err(error) => problem(
            WINDOWS,
            format!("`offhand windows` and window lines are unsupported here: {error}"),
            if acting.xwayland {
                "A Wayland desktop gives X11 programs no list of its windows. Log in to a pure \
                 X11 session to get one."
            } else {
                "Run a window manager that follows the EWMH standard (GNOME, KDE, Xfce, \
                 openbox, i3 and most others do), then run `offhand doctor` again."
            },
        ),
    };
    vec![xwayland, drive, person, stop, windows]
}
