//! How the rich text boxes of offhand's own desktop are read.
//!
//! UI Automation reads one of the system's by a proxy inside its app, and
//! that takes long to say what is in a long text: with 176,427 characters
//! the step from the scroll bar to what comes after it took 1.5 s (Windows
//! 11, class `RichEdit20W`), in each of the two requests a snapshot makes,
//! whatever they ask for. Read through MSAA, as every control there was
//! before that desktop could be hooked, the box gives the same elements in
//! 20 ms. It then has no Text pattern, and `platform::whole` reads a long
//! text from its window.
//!
//! The table of proxies belongs to the reader's own UI Automation object: no
//! other program and no other reader sees the change.

use windows::core::Result;

use super::TreeReader;

/// What the window classes of rich text boxes have in common, in any case.
const CLASSES: &str = "richedit";

impl TreeReader {
    /// Takes the proxies of rich text boxes out of the reader's table. When
    /// it fails they are only read more slowly.
    pub(crate) fn read_rich_text_through_msaa(&self) -> Result<()> {
        // SAFETY: `automation` is a live COM object, which is all the call needs.
        let table = unsafe { self.automation.ProxyFactoryMapping() }?;
        // SAFETY: `table` is a live COM object, which is all the call needs.
        let entries = unsafe { table.Count() }?;
        // From the end: an entry's number changes when one before it goes.
        for at in (0..entries).rev() {
            // SAFETY: both are live COM objects, and `at` is inside the table.
            let class = unsafe { table.GetEntry(at)?.ClassName() }?;
            let class = String::from_utf16_lossy(&class).to_lowercase();
            if class.contains(CLASSES) {
                // SAFETY: `table` is a live COM object, and `at` is inside it.
                unsafe { table.RemoveEntry(at) }?;
            }
        }
        Ok(())
    }
}
