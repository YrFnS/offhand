//! The one place that chooses the platform: no other module names a
//! platform crate.

use offhand_core::error::Error;
use offhand_core::platform::Platform;

/// The longest one request to an app may take, in milliseconds.
// shortcut: fixed here because the app timeout is not a setting yet; it is
// being added to the config, so read it from there once that lands.
#[cfg(windows)]
const APP_TIMEOUT_MS: u64 = 3000;

/// The platform for the OS this binary was built for.
pub fn platform() -> Result<Box<dyn Platform>, Error> {
    #[cfg(windows)]
    {
        let timeout = std::time::Duration::from_millis(APP_TIMEOUT_MS);
        Ok(Box::new(offhand_windows::WindowsPlatform::new(timeout)?))
    }
    #[cfg(not(windows))]
    {
        Err(Error::new(
            offhand_core::error::ErrorCode::Unsupported,
            "offhand cannot read the screen on this OS yet",
        ))
    }
}
