//! The one place that chooses the platform: no other module names a
//! platform crate.

use std::time::Duration;

use offhand_core::error::Error;
use offhand_core::platform::Platform;

/// The platform for the OS this binary was built for. `request` is the
/// longest one request to an app may take.
pub fn platform(request: Duration) -> Result<Box<dyn Platform>, Error> {
    #[cfg(windows)]
    {
        Ok(Box::new(offhand_windows::WindowsPlatform::new(request)?))
    }
    #[cfg(not(windows))]
    {
        // No platform crate takes it on this OS yet.
        let _ = request;
        Err(Error::new(
            offhand_core::error::ErrorCode::Unsupported,
            "offhand cannot read the screen on this OS yet",
        ))
    }
}
