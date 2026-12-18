//! The one place that chooses the platform: no other module names a
//! platform crate.

use std::time::Duration;

use offhand_core::actions::Key;
use offhand_core::config::Config;
use offhand_core::error::Error;
use offhand_core::platform::Platform;

use crate::doctor::OsFacts;

/// The platform for the OS this binary was built for, set up from the
/// settings a platform has: the longest one request to an app may take,
/// the wait after each typed character, and how a snapshot waits for a web
/// page.
pub fn platform(config: &Config) -> Result<Box<dyn Platform>, Error> {
    #[cfg(windows)]
    {
        let millis = |millis: u32| Duration::from_millis(u64::from(millis));
        let mut platform =
            offhand_windows::WindowsPlatform::new(millis(config.limits.request_millis))?;
        platform.set_typing_pause(millis(config.drive.type_pause_millis));
        platform.set_page_reads(config.web.page_reads, millis(config.web.page_pause_millis));
        Ok(Box::new(platform))
    }
    #[cfg(not(windows))]
    {
        // No platform crate takes it on this OS yet.
        let _ = config;
        Err(Error::new(
            offhand_core::error::ErrorCode::Unsupported,
            "offhand cannot read the screen on this OS yet",
        ))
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
