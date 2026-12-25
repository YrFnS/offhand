//! `[screenshot]`: the pictures of the screen.

use serde::Deserialize;

/// How a picture of the screen is taken.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ScreenshotSettings {
    /// The most pixels the longer side of a screenshot holds. A larger
    /// capture is scaled down to it. At least 1.
    pub side_pixels: u32,
    /// The `observe` of `offhand mcp` adds a picture of a window that holds
    /// fewer elements to act on or read than this, and so does `offhand run`
    /// with `harness.pictures`. 0: only when asked, which `offhand run` never is.
    pub few_elements: usize,
}

impl Default for ScreenshotSettings {
    fn default() -> Self {
        Self {
            side_pixels: 1568,
            few_elements: 10,
        }
    }
}
