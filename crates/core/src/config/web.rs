//! The `[web]` settings.

use serde::Deserialize;

use crate::error::{Error, ErrorCode};

/// How a snapshot waits for a web page. A browser builds the elements of
/// a page only once something asks for them, so the first read of its
/// window asks and finds the browser's own frame without the page.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Web {
    /// The most times one snapshot reads a browser's window while no page
    /// is in what it read. 1 reads once and never again. At least 1, at
    /// most `PAGE_READS_MOST`.
    pub page_reads: u32,
    /// How long a snapshot waits before each of those further reads, in
    /// milliseconds. 0 reads again at once. The pauses of one snapshot, one
    /// fewer than its reads, may together take no longer than
    /// `limits.request_millis`.
    pub page_pause_millis: u32,
}

/// The most reads `web.page_reads` may ask for. Each read is a request for
/// a window's whole tree, which may itself take `limits.request_millis`,
/// and nothing looks at the stop key between two of them. More reads buy no
/// longer wait for a page, which the bound on the pauses caps, only shorter
/// pauses: 20 is over three times the default, and what
/// `limits.change_looks` may ask for.
const PAGE_READS_MOST: u32 = 20;

impl Default for Web {
    fn default() -> Self {
        Self {
            page_reads: 6,
            page_pause_millis: 50,
        }
    }
}

impl Web {
    /// Fails when a value is out of bounds, given `limits.request_millis`.
    /// An error names the setting. That `page_reads` is at least 1 is
    /// checked with the other settings that must be.
    pub(super) fn check(&self, request_millis: u32) -> Result<(), Error> {
        if self.page_reads > PAGE_READS_MOST {
            return Err(Error::new(
                ErrorCode::InvalidConfig,
                format!("web.page_reads must be at most {PAGE_READS_MOST}"),
            ));
        }
        // What one snapshot may pause in all while it waits for a page, with
        // no look at the stop key: no longer than one request may take.
        let pauses =
            u64::from(self.page_reads.saturating_sub(1)) * u64::from(self.page_pause_millis);
        if pauses > u64::from(request_millis) {
            return Err(Error::new(
                ErrorCode::InvalidConfig,
                format!(
                    "web.page_reads and web.page_pause_millis make a snapshot pause {pauses} ms \
                     between its reads, longer than the {request_millis} ms of \
                     limits.request_millis; lower one of the two, or raise limits.request_millis"
                ),
            ));
        }
        Ok(())
    }
}
