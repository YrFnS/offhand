//! A whole read of a window that leaves the last one as it was.

use std::mem::{replace, take};

use offhand_core::platform::RawElement;
use windows::Win32::Foundation::HWND;
use windows::core::Result;

use super::TreeReader;
use crate::handles::Handles;

impl TreeReader {
    /// `window`, asked for once when a page is missing. The handles of every
    /// snapshot live on, and what `moved` compares with stays what it was. The
    /// handles in the answer name nothing.
    pub(crate) fn glance(&mut self, hwnd: HWND, skip: &[HWND], page: bool) -> Result<RawElement> {
        let handles = replace(&mut self.handles, Handles::new());
        let (shown, reads) = (
            take(&mut self.shown),
            replace(&mut self.page_reads.reads, 1),
        );
        let read = self.window(hwnd, &mut 1, skip, page);
        (self.handles, self.shown, self.page_reads.reads) = (handles, shown, reads);
        read
    }
}
