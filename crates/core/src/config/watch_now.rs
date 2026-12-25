//! The `[watch]` settings while a watch window is there. The window lets every
//! click through, so the person cannot drag it: they move it and size it in
//! the config file, and need not end the run for that.

use std::fs;
use std::path::Path;
use std::time::SystemTime;

use super::{Config, Watch};

/// What the config file says of a watch window that is there.
#[derive(Debug)]
pub struct WatchNow {
    now: Watch,
    /// When the file was written that was read last, and how long it was.
    seen: Option<(Option<SystemTime>, u64)>,
}

impl WatchNow {
    /// `watch` is what the window was made with.
    pub const fn new(watch: Watch) -> Self {
        Self {
            now: watch,
            seen: None,
        }
    }

    /// The settings the window goes by.
    pub const fn now(&self) -> &Watch {
        &self.now
    }

    /// Looks at the file, and reads it when it was written since the last
    /// look. True when `corner` or `side_pixels` is another now. The other
    /// settings stay as they were when the window was made. The agent can
    /// edit the file, and with `show` or `on_top` it could take the person's
    /// view of what it does from them in the middle of a run. A file that is
    /// gone, or that offhand would refuse, changes nothing.
    pub fn look(&mut self) -> bool {
        let Some(read) = self.now.file.as_deref().and_then(stamp) else {
            return false;
        };
        if self.seen == Some(read) {
            return false;
        }
        self.seen = Some(read);
        let text = self.now.file.as_deref().map(fs::read_to_string);
        let Some(Ok(text)) = text else {
            // It may be half written: the next look tries again.
            self.seen = None;
            return false;
        };
        let Ok(config) = Config::from_toml(&text) else {
            return false;
        };
        let Watch {
            side_pixels,
            corner,
            ..
        } = config.watch;
        let was = (self.now.side_pixels, self.now.corner);
        (self.now.side_pixels, self.now.corner) = (side_pixels, corner);
        was != (side_pixels, corner)
    }
}

/// When `file` was last written and how long it is. None when it is not there.
fn stamp(file: &Path) -> Option<(Option<SystemTime>, u64)> {
    let about = fs::metadata(file).ok()?;
    Some((about.modified().ok(), about.len()))
}
