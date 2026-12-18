//! The one place that chooses the platform: no other module names a
//! platform crate.

use std::time::Duration;

use offhand_core::actions::Key;
use offhand_core::config::Config;
use offhand_core::desktop::Desktop;
use offhand_core::error::Error;
use offhand_core::platform::Platform;

use crate::doctor::{DisplayServer, OsFacts};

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
/// until it is dropped, the calling thread with it.
pub fn platform(config: &Config, desktop: Desktop) -> Result<Box<dyn Platform>, Error> {
    #[cfg(windows)]
    {
        let millis = |millis: u32| Duration::from_millis(u64::from(millis));
        let request = millis(config.limits.request_millis);
        let mut platform = maker(desktop)(request)?;
        platform.set_typing_pause(millis(config.drive.type_pause_millis));
        platform.set_page_reads(config.web.page_reads, millis(config.web.page_pause_millis));
        Ok(Box::new(platform))
    }
    #[cfg(target_os = "linux")]
    {
        // The Linux platform only lists so far, and of the settings only
        // the longest wait for one answer reaches that.
        let request = Duration::from_millis(u64::from(config.limits.request_millis));
        match desktop {
            Desktop::Person => Ok(Box::new(offhand_linux::LinuxPlatform::new(request)?)),
            Desktop::Own => Err(Error::new(
                offhand_core::error::ErrorCode::Unsupported,
                "offhand makes a desktop of its own on Windows only so far; choose --desktop \
                 person",
            )),
        }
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

/// What display server this computer runs, on an OS where offhand only
/// lists windows, apps and displays so far, which is Linux. None on any
/// other OS. It asks the server for a connection and for nothing else, and
/// waits for it no longer than `request` at a time.
pub fn display_server(request: Duration) -> Option<DisplayServer> {
    #[cfg(target_os = "linux")]
    {
        use offhand_linux::NoDisplay;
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
        Some(DisplayServer { x11, wayland })
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = request;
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
