//! The report of `offhand doctor` on Linux: the platform line says what
//! display server was found, the screen reading line whether the
//! accessibility bus answers, and the lines after it what acting needs of
//! the X server (background acting goes through the bus; drive mode needs
//! XTEST, XInput and the stop-key watch, and refuses XWayland) and of the
//! window manager, and whether pictures can be taken. Like `Report::of`, it asks nothing of the OS.

use super::{
    BEHIND, Check, ConfigFact, PLATFORM, Report, SCREEN, STOP_KEY, config_check, ok, problem,
    unknown,
};

const XWAYLAND: &str = "xwayland";
pub(super) const DRIVE: &str = "drive input";
pub(super) const PERSON: &str = "the person's own input";
pub(super) const WINDOWS: &str = "window list";
pub(super) const PICTURES: &str = "screenshots";
const OWN_DESKTOP: &str = "the agent's own desktop";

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
    /// The value of `NO_AT_BRIDGE` in the environment offhand runs in. None
    /// when it is not set.
    pub no_bridge: Option<String>,
    /// What acting needs of the X server. None where no X server answers;
    /// `Err` holds the words of the failure where one answered and could not
    /// be asked.
    pub acting: Option<Result<Acting, String>>,
    /// Whether what a desktop of the agent's own needs is installed, or what
    /// is not and what to do.
    pub own_desktop: Result<(), String>,
}

/// What was found of what acting needs of the X server. Each `Err` holds
/// the words of the failure. A probe that was not made, because the server
/// is XWayland or could not be told from it, is None.
pub struct Acting {
    /// Whether the server is XWayland.
    pub xwayland: Result<bool, String>,
    /// XTEST answers.
    pub xtest: Option<Result<(), String>>,
    /// XInput 2.1 or later answers.
    pub xinput: Option<Result<(), String>>,
    /// The stop key is in the layout and the server answers a look at the
    /// keyboard.
    pub stop_key: Option<Result<(), String>>,
    /// The window manager publishes a window list.
    pub windows: Result<(), String>,
    /// Pictures can be taken, and whether a compositing manager runs.
    pub pictures: Result<bool, String>,
}

/// A check not made, because no X11 display answered.
fn no_x11(name: &'static str) -> Check {
    unknown(
        name,
        "not checked, because no X11 display answered",
        "Fix the platform line first, then run `offhand doctor` again.",
    )
}

/// A check not made, because the X server could not be asked.
fn not_asked(name: &'static str, error: &str) -> Check {
    unknown(
        name,
        &format!("not checked, because the X server could not be asked: {error}"),
        "Run `offhand doctor` again. If it says this again, log out and in again, which \
         restarts the X server.",
    )
}

/// A check of drive mode that is not made where the server is XWayland, or
/// could not be told from it. The xwayland line says which, and what to do.
fn held_back(name: &'static str, xwayland: &Result<bool, String>) -> Check {
    let (says, fix) = match xwayland {
        Ok(_) => (
            "not checked, because this X server is XWayland, where drive mode is refused",
            "Nothing to do here: the xwayland line says why drive mode is refused.",
        ),
        Err(_) => (
            "not checked, because it could not be told whether this X server is XWayland",
            "Nothing to do here: the xwayland line says what went wrong.",
        ),
    };
    unknown(name, says, fix)
}

/// Whether GTK's accessibility bridge stays off for an app started with
/// `NO_AT_BRIDGE` set to `value`: at-spi2-core reads it with C's `atoi` and
/// switches the bridge off for a 1 (`check_envvar` in `atk-adaptor/bridge.c`),
/// so `1`, ` 1`, `+1`, `01` and `1x` do, and `0`, `2`, `true` and `` do not.
fn bridge_off(value: &str) -> bool {
    let value = value.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let value = value.strip_prefix('+').unwrap_or(value);
    let digits: String = value.chars().take_while(char::is_ascii_digit).collect();
    digits.parse::<u64>() == Ok(1)
}

fn screen(reading: Option<&Result<bool, Unread>>, no_bridge: Option<&str>) -> Check {
    let unread = match reading {
        None => {
            return no_x11(SCREEN);
        }
        Some(Ok(true)) if no_bridge.is_some_and(bridge_off) => {
            return problem(
                SCREEN,
                "the accessibility bus of this session answers, and NO_AT_BRIDGE is set in the \
                 environment offhand runs in: GTK apps started from it do not register on the \
                 bus, so offhand reads no elements from them",
                "Unset NO_AT_BRIDGE where your session sets it (a login script or the \
                 compositor's environment), log in again or start the apps again, and run \
                 `offhand doctor` again.",
            );
        }
        Some(Ok(true)) => {
            let says = "the accessibility bus of this session answers, so offhand can read \
                        what windows show";
            return ok(SCREEN, says);
        }
        // No problem, the owner's choice of 2026-12-28: the switch is off on any
        // desktop without a screen reader, and offhand writes no desktop setting.
        Some(Ok(false)) => {
            return unknown(
                SCREEN,
                "the accessibility bus of this session answers, and accessibility is switched \
                 off in it: some apps let offhand read them with the switch off and some do not, \
                 and offhand does not switch it on itself",
                // Not the GSettings key: at-spi2-core 2.62 no longer follows it.
                "Nothing to do unless offhand reads no elements from an app. Then switch it on \
                 yourself with `busctl --user set-property org.a11y.Bus /org/a11y/bus \
                 org.a11y.Status IsEnabled b true`, and start the app again.",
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
                    "an X11 display answers at DISPLAY={named}; the lines below say what \
                     offhand can do on it"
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
        let screen = screen(display.reading.as_ref(), display.no_bridge.as_deref());
        let behind = behind(display);
        let rest = match &display.acting {
            Some(Ok(acting)) => acting_checks(acting, stop_key),
            Some(Err(error)) => [XWAYLAND, DRIVE, PERSON, STOP_KEY, WINDOWS, PICTURES]
                .map(|name| not_asked(name, error))
                .into(),
            None => [XWAYLAND, DRIVE, PERSON, STOP_KEY, WINDOWS, PICTURES]
                .map(no_x11)
                .into(),
        };
        let checks = [config_check(config), platform, screen, behind].into_iter();
        let own = own_desktop(&display.own_desktop);
        Self(checks.chain(rest).chain([own]).collect())
    }
}

/// A desktop of the agent's own is a choice, so one that cannot be made is no
/// problem of this computer.
fn own_desktop(installed: &Result<(), String>) -> Check {
    match installed {
        Ok(()) => ok(
            OWN_DESKTOP,
            "what a desktop of the agent's own needs is installed (`--desktop own`)",
        ),
        Err(missing) => unknown(
            OWN_DESKTOP,
            missing,
            "Nothing to do here unless an agent is to work on a desktop of its own.",
        ),
    }
}

/// Background acting goes through the accessibility bus that screen
/// reading uses, so it is ok where that answers and is on.
fn behind(display: &DisplayServer) -> Check {
    match display.reading {
        Some(Ok(true)) => ok(
            BEHIND,
            "background acting goes through the accessibility bus of this session, and it \
             answers",
        ),
        Some(Ok(false)) => unknown(
            BEHIND,
            "background acting goes through the accessibility bus of this session, which \
             answers with accessibility switched off: it acts only in an app that offhand can \
             read",
            "Nothing to do here: the screen reading line says what the switch does.",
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
    let wayland = acting.xwayland == Ok(true);
    let xwayland = match &acting.xwayland {
        Ok(true) => problem(
            XWAYLAND,
            "this X server is XWayland, so drive mode, which posts real mouse and keyboard \
             input, is refused here: an X client sees the keyboard and the pointer only while an \
             X11 window has them, so offhand could miss the stop key or your own input while a \
             Wayland window has the keyboard",
            "To use drive mode, log in to a pure X11 session (a login screen often calls it \
             Xorg). Nothing on this computer is broken. XWayland changes nothing else: reading \
             and background acting go through the accessibility bus, which the lines above \
             report.",
        ),
        Ok(false) => ok(
            XWAYLAND,
            "this X server is not XWayland, so drive mode is not refused",
        ),
        Err(error) => unknown(
            XWAYLAND,
            &format!("it could not be told whether this X server is XWayland: {error}"),
            "Run `offhand doctor` again. Drive mode is refused on XWayland, so its checks are \
             not made until this one is.",
        ),
    };
    let drive = match &acting.xtest {
        None => held_back(DRIVE, &acting.xwayland),
        Some(Ok(())) => ok(
            DRIVE,
            "the XTEST extension answers, so drive mode can post input",
        ),
        Some(Err(error)) => problem(
            DRIVE,
            format!("drive mode cannot post input: {error}"),
            "Use an X server that has the XTEST extension, which Xorg has by default. \
             Background mode needs no input and still works.",
        ),
    };
    let person = match &acting.xinput {
        None => held_back(PERSON, &acting.xwayland),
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
        None => held_back(STOP_KEY, &acting.xwayland),
        Some(Ok(())) => ok(
            STOP_KEY,
            format!(
                "`{key}`, the key that stops offhand, is on your keyboard and the X server \
                 answers a look at it"
            ),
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
            if wayland {
                "A Wayland desktop gives X11 programs no list of its windows. Log in to a pure \
                 X11 session to get one."
            } else {
                "Run a window manager that follows the EWMH standard (GNOME, KDE, Xfce, \
                 openbox, i3 and most others do), then run `offhand doctor` again."
            },
        ),
    };
    vec![xwayland, drive, person, stop, windows, pictures(acting)]
}

/// Whether pictures of windows and displays work here, and of which windows.
fn pictures(acting: &Acting) -> Check {
    match &acting.pictures {
        Err(error) => problem(
            PICTURES,
            format!("offhand cannot take pictures of windows or displays here: {error}"),
            "Use an X server whose screen has 16, 24 or 30 bits of colour (`DefaultDepth 24` in \
             the X server's settings). Reading and acting on windows need no picture.",
        ),
        Ok(_) if acting.xwayland == Ok(true) => unknown(
            PICTURES,
            "this X server is XWayland, where offhand's pictures were never tried: the Wayland \
             desktop draws the screen, so a picture of a display may not show it",
            "Look at a picture before you go by it, or log in to a pure X11 session.",
        ),
        Ok(true) => ok(
            PICTURES,
            "pictures of windows and displays work, and a compositing manager runs, so a window \
             that another one covers has a picture too",
        ),
        Ok(false) => ok(
            PICTURES,
            "pictures of windows and displays work; no compositing manager runs, so a window has \
             a picture only while no other window is in front of it",
        ),
    }
}
