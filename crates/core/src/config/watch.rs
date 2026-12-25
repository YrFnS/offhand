//! The `[watch]` settings.

use std::path::PathBuf;

use serde::Deserialize;

use crate::error::{Error, ErrorCode};

/// The least `refresh_millis` may be: twenty looks a second. A look finds
/// what is open on the agent's own desktop and where; what each of those
/// shows is drawn between two looks without one, so a shorter time buys
/// nothing a person sees.
const REFRESH_MILLIS_LEAST: u32 = 50;

/// The most `refresh_millis` may be. What opens, closes or moves on the
/// agent's own desktop reaches the person that much later, and the watch
/// window ends that long after it was told to, at the latest: a platform
/// waits twice this for that end.
const REFRESH_MILLIS_MOST: u32 = 1000;

/// The least `side_pixels` may be: narrower, the line that says what the
/// watch window is does not fit in it.
const SIDE_PIXELS_LEAST: u32 = 200;

/// The most `side_pixels` may be. The watch window is held to the display
/// it is on whatever this says, so the bound only keeps a typo from asking
/// for a size no display has.
const SIDE_PIXELS_MOST: u32 = 4000;

/// A corner of the person's main display.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    #[default]
    BottomRight,
}

/// How the person is shown the agent's own desktop while a session works
/// there: in a small watch window on their own desktop, which is never
/// given the keyboard and never comes to the front as the active one.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Watch {
    /// Whether a session on the agent's own desktop shows that desktop to
    /// the person. False leaves what happens there unseen.
    pub show: bool,
    /// How long the watch window waits between two looks at what is open
    /// on the agent's own desktop and where, in milliseconds. At least
    /// `REFRESH_MILLIS_LEAST`, at most `REFRESH_MILLIS_MOST`.
    pub refresh_millis: u32,
    /// The most pixels the longer side of the watch window holds, on a
    /// display at a scale of 100 percent; a display that draws larger gets
    /// a watch window larger by as much. A smaller display holds it to its
    /// own size. At least `SIDE_PIXELS_LEAST`, at most `SIDE_PIXELS_MOST`.
    pub side_pixels: u32,
    /// The corner of the person's main display the watch window sits in.
    /// The windows of further servers are placed from there on.
    pub corner: Corner,
    /// Whether the watch window stays above the person's other ones.
    pub on_top: bool,
    /// The config file, no key in it: the watch window reads it again while
    /// it is there (see `WatchNow`). None where no file was to be read.
    #[serde(skip)]
    pub file: Option<PathBuf>,
}

impl Default for Watch {
    fn default() -> Self {
        Self {
            show: true,
            refresh_millis: 250,
            side_pixels: 360,
            corner: Corner::default(),
            on_top: true,
            file: None,
        }
    }
}

impl Watch {
    /// Fails when a value is out of bounds. An error names the setting.
    pub(super) fn check(&self) -> Result<(), Error> {
        for (key, value, least, most) in [
            (
                "refresh_millis",
                self.refresh_millis,
                REFRESH_MILLIS_LEAST,
                REFRESH_MILLIS_MOST,
            ),
            (
                "side_pixels",
                self.side_pixels,
                SIDE_PIXELS_LEAST,
                SIDE_PIXELS_MOST,
            ),
        ] {
            if value < least || value > most {
                return Err(Error::new(
                    ErrorCode::InvalidConfig,
                    format!("watch.{key} must be at least {least} and at most {most}"),
                ));
            }
        }
        Ok(())
    }
}
