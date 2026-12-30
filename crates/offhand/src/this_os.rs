//! The one place that chooses the platform: no other module names a
//! platform crate.

use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use offhand_core::actions::Key;
use offhand_core::config::Config;
use offhand_core::desktop::{Desktop, Shown};
use offhand_core::error::Error;
#[cfg(any(windows, target_os = "linux"))]
use offhand_core::platform::keep;
use offhand_core::platform::{Ahead, Holds, Platform};

use crate::args::Pick;
use crate::doctor::{DisplayServer, OsFacts};
use crate::observe::fits;

pub mod keys;

/// The call that makes the Windows platform of a run on `desktop`, given
/// the longest one request to an app may take. A function, so that a test
/// can hold each desktop to its own call without making a desktop.
#[cfg(windows)]
pub(crate) type Maker = fn(Duration) -> Result<offhand_windows::WindowsPlatform, Error>;

#[cfg(windows)]
pub(crate) fn maker(desktop: Desktop) -> Maker {
    use offhand_windows::WindowsPlatform;
    match desktop {
        Desktop::Person => WindowsPlatform::new,
        Desktop::Own => WindowsPlatform::on_own_desktop,
    }
}

/// The platform for the OS this binary was built for, set up from the
/// settings a platform has: the longest one request to an app may take,
/// the wait after each typed character, and how a snapshot waits for a web
/// page. On `Desktop::Own` it makes a desktop of its own and works there
/// until it is dropped, the calling thread with it. The apps that the
/// `[apps]` settings keep from the agent are left out of what it says.
pub fn platform(config: &Config, desktop: Desktop) -> Result<Box<dyn Platform>, Error> {
    #[cfg(windows)]
    {
        Ok(keep(Box::new(made(config, desktop)?), &config.apps))
    }
    #[cfg(target_os = "linux")]
    {
        use offhand_linux::LinuxPlatform;
        // Of the settings a platform has, the longest wait for one answer,
        // the wait after each typed character, the time a lent key stays
        // lent and the time a pressed button stays down reach the Linux one.
        let millis = |millis: u32| Duration::from_millis(u64::from(millis));
        let request = millis(config.limits.request_millis);
        let mut platform = match desktop {
            Desktop::Person => LinuxPlatform::new(request)?,
            Desktop::Own => LinuxPlatform::on_own_desktop(request, &config.own_desktop)?,
        };
        platform.set_typing_pause(millis(config.drive.type_pause_millis));
        platform.set_typing_settle(millis(config.drive.type_settle_millis));
        platform.set_button_down(millis(config.drive.button_down_millis));
        platform.set_apps(&config.apps);
        Ok(keep(Box::new(platform), &config.apps))
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        // No platform crate takes it on this OS yet.
        let _ = (config, desktop);
        Err(Error::new(
            offhand_core::error::ErrorCode::Unsupported,
            "offhand cannot read the screen on this OS yet",
        ))
    }
}

/// Fails where `hold` would, so that nobody is asked for a yes in vain.
pub fn can_hold() -> Result<(), Error> {
    if cfg!(windows) {
        return Ok(());
    }
    offhand_core::platform::cannot("hold a yes for other processes")
}

/// Tells the other processes of this program of the yes `ahead`, for as long
/// as `holds`.
pub fn hold(ahead: &Ahead, holds: Holds) -> Result<(), Error> {
    #[cfg(windows)]
    {
        offhand_windows::ahead::hold(ahead, holds)
    }
    #[cfg(not(windows))]
    {
        let _ = (ahead, holds);
        offhand_core::platform::cannot("hold a yes for other processes")
    }
}

/// The Windows platform of `platform`, before it is boxed.
#[cfg(windows)]
fn made(config: &Config, desktop: Desktop) -> Result<offhand_windows::WindowsPlatform, Error> {
    let millis = |millis: u32| Duration::from_millis(u64::from(millis));
    let request = millis(config.limits.request_millis);
    let mut platform = maker(desktop)(request)?;
    platform.set_typing_pause(millis(config.drive.type_pause_millis));
    platform.set_seen_millis(config.drive.seen_millis);
    platform.set_page_reads(config.web.page_reads, millis(config.web.page_pause_millis));
    platform.set_own_browser(&config.browser);
    platform.set_own_packaged(&config.own_desktop);
    platform.set_apps(&config.apps);
    Ok(platform)
}

/// Whether a run on `desktop` asks for the watch window, which shows the
/// agent's own desktop to the person: none on the person's, which they see
/// already, and none when the `watch.show` setting or the run's own
/// `--no-watch` turns it off.
#[cfg(any(windows, target_os = "linux"))]
pub(crate) fn asks(config: &Config, desktop: Desktop, no_watch: bool) -> Option<bool> {
    match desktop {
        Desktop::Person => None,
        Desktop::Own => Some(config.watch.show && !no_watch),
    }
}

/// What is said of the watch window of a run, given what `asks` answered:
/// nothing of a run that has none to ask for, and that it is turned off of
/// one that asks for none, for neither of which `show` is called. For one
/// that asks, `show` makes it, and why it could not is said in its place.
#[cfg(any(windows, target_os = "linux"))]
pub(crate) fn shown(asks: Option<bool>, show: impl FnOnce() -> Result<(), Error>) -> Option<Shown> {
    asks.map(|asks| {
        if !asks {
            return Shown::Off;
        }
        Shown::made(show())
    })
}

/// `platform`, and on the agent's own desktop whether the person is shown
/// that desktop (see `asks`): the watch window is there until the platform
/// is dropped. A watch window that cannot be made stops no run; what it
/// returns says why there is none. None on the person's desktop.
pub fn watched(
    config: &Config,
    desktop: Desktop,
    no_watch: bool,
) -> Result<(Box<dyn Platform>, Option<Shown>), Error> {
    #[cfg(windows)]
    {
        let mut platform = made(config, desktop)?;
        let asks = asks(config, desktop, no_watch);
        let shown = shown(asks, || platform.show_own_desktop(&config.watch));
        Ok((keep(Box::new(platform), &config.apps), shown))
    }
    #[cfg(target_os = "linux")]
    {
        let mut platform = platform(config, desktop)?;
        let asks = asks(config, desktop, no_watch);
        let shown = shown(asks, || platform.show_to_person(&config.watch));
        Ok((platform, shown))
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        // No other platform makes a desktop of its own yet.
        let _ = no_watch;
        Ok((platform(config, desktop)?, None))
    }
}

/// As `watched`, for a server: the watch window is not made here and comes
/// with the session's first `open` (`Platform::show_to_person`). A harness
/// starts its servers with each of its sessions, and one that is never used
/// has nothing to show.
pub fn watched_from_first_open(
    config: &Config,
    desktop: Desktop,
    no_watch: bool,
) -> Result<(Box<dyn Platform>, Option<Shown>), Error> {
    #[cfg(any(windows, target_os = "linux"))]
    {
        let platform = platform(config, desktop)?;
        let shown = asks(config, desktop, no_watch)
            .map(|asks| if asks { Shown::AtFirstOpen } else { Shown::Off });
        Ok((platform, shown))
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    watched(config, desktop, no_watch)
}

/// Fills `bytes` with random ones of the system, fit for a secret.
pub fn random(bytes: &mut [u8]) -> Result<(), Error> {
    #[cfg(windows)]
    {
        offhand_windows::random(bytes)
    }
    #[cfg(not(windows))]
    {
        use std::io::Read as _;
        let read = std::fs::File::open("/dev/urandom").and_then(|mut from| from.read_exact(bytes));
        read.map_err(|error| {
            let message = format!("the system gave no random bytes: {error}");
            Error::new(offhand_core::error::ErrorCode::Io, message)
        })
    }
}

/// Whether the person has a window of the app `name` on their desktop. No
/// also when nothing says so soon. It reads the list of windows and nothing
/// in one, on a thread of its own: the one of a session on the agent's own
/// desktop sees that desktop alone.
pub fn person_has(config: &Config, name: &str) -> bool {
    let (answer, answers) = mpsc::channel();
    let (config, pick) = (config.clone(), Pick::App(name.to_owned()));
    let soon = Duration::from_millis(u64::from(config.limits.request_millis));
    let asked = thread::Builder::new().spawn(move || {
        let windows = platform(&config, Desktop::Person).and_then(|mut person| person.windows());
        let has = windows.is_ok_and(|windows| windows.iter().any(|window| fits(&pick, window)));
        _ = answer.send(has);
    });
    asked.is_ok() && answers.recv_timeout(soon).unwrap_or(false)
}

/// What display server this computer runs and whether its accessibility
/// bus answers, and what acting needs of the X server, on Linux; None on any
/// other OS. It asks the server for a connection and for what acting needs
/// (`stop_key` is the key whose watch it tries, and ends), and the bus,
/// where a server answers, which apps registered with it; it posts no input,
/// reads no window and waits no longer than `request` at a time.
pub fn display_server(request: Duration, stop_key: Result<Key, Error>) -> Option<DisplayServer> {
    #[cfg(target_os = "linux")]
    {
        use crate::doctor::listing::Acting;
        use crate::doctor::listing::Unread;
        use offhand_linux::{Accessibility, NoDisplay};
        let (x11, wayland) = match offhand_linux::display_server(request) {
            Ok(display) => (Some((display, Ok(()))), false),
            Err(NoDisplay::Refused { display, error }) => (Some((display, Err(error))), false),
            Err(NoDisplay::NotLocal { display }) => {
                let why = "offhand uses local displays only, and this one names a host";
                (Some((display, Err(why.to_owned()))), false)
            }
            Err(NoDisplay::WaylandOnly) => (None, true),
            Err(NoDisplay::NoSession) => (None, false),
        };
        let answers = matches!(x11, Some((_, Ok(()))));
        let unread = |session_bus, installed, error| {
            Err(Unread {
                session_bus,
                installed,
                error,
            })
        };
        let reading = answers.then(|| match offhand_linux::accessibility(request) {
            Accessibility::Answers => Ok(true),
            Accessibility::Off => Ok(false),
            Accessibility::NoSessionBus(error) => unread(false, true, error),
            Accessibility::NotInstalled => unread(true, false, String::new()),
            Accessibility::Silent(error) => unread(true, true, error),
        });
        let acting = answers.then(|| {
            let asked = offhand_linux::acting(request, stop_key);
            asked
                .map_err(|absent| Error::from(absent).message)
                .map(|found| Acting {
                    xwayland: found.xwayland,
                    xtest: found.xtest,
                    xinput: found.xinput,
                    stop_key: found.stop_key,
                    windows: found.windows,
                    pictures: found.pictures,
                })
        });
        let no_bridge = std::env::var_os("NO_AT_BRIDGE").map(|v| v.to_string_lossy().into_owned());
        Some(DisplayServer {
            no_bridge,
            x11,
            wayland,
            reading,
            acting,
            own_desktop: offhand_linux::own_desktop().map_err(|error| error.message),
        })
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (request, stop_key);
        None
    }
}

/// What `offhand doctor` reports of this OS, or None when this build has
/// no platform for it. `stop_key` is the key whose watch it tries to start.
/// It reads no window and changes nothing.
pub fn facts(request: Duration, stop_key: Result<Key, Error>) -> Option<OsFacts> {
    #[cfg(windows)]
    {
        let words = |error: Error| error.message;
        let elevated = offhand_windows::elevated();
        Some(match offhand_windows::WindowsPlatform::new(request) {
            Ok(mut platform) => OsFacts {
                screen: platform.desktop_answers().map_err(words),
                behind: Some(platform.acts_behind()),
                watch: Some(
                    stop_key
                        .and_then(|key| platform.presses(key))
                        .map(drop)
                        .map_err(words),
                ),
                elevated,
            },
            Err(error) => OsFacts {
                screen: Err(words(error)),
                behind: None,
                watch: None,
                elevated,
            },
        })
    }
    #[cfg(not(windows))]
    {
        let _ = (request, stop_key);
        None
    }
}
