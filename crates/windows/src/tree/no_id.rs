//! What an element holds that has no runtime id, by which the answers of the
//! two requests of a read are joined (`TreeReader::read`).
//!
//! The cells of a table are such elements in an app on a .NET Framework
//! before 4.8, and so is all else inside that table (read from Windows
//! PowerShell on Windows Server 2025). One in a region that is the second
//! answer's has what that answer says (`joined`). Each other is asked for
//! alone, one request after another, of which the last starts before
//! `timeout` is over.

use std::time::Instant;

use windows::Win32::UI::Accessibility::{
    IUIAutomationElement, UIA_CONTROLTYPE_ID, UIA_ControlTypePropertyId,
};

use super::held::{self, Held};
use super::{TreeReader, cache};
use crate::mapping::Properties;

/// What an element without an id holds: what its own answer said that it
/// holds, where it is the second answer's (`joined::own`), and else what it
/// says when it is asked. None for one that it did not come to in time, or
/// that is gone by now.
pub(super) type Ask<'a> =
    dyn Fn(&IUIAutomationElement, &Properties, Option<&Held>) -> Option<Option<Held>> + 'a;

impl TreeReader {
    /// The properties given are those of the element after its reader
    /// decided whether it counts as a password field. One that does, as all
    /// inside a password field do, holds nothing, whatever was joined to it.
    pub(super) fn without_id(
        &self,
    ) -> impl Fn(&IUIAutomationElement, &Properties, Option<&Held>) -> Option<Option<Held>> + '_
    {
        let end = Instant::now() + self.timeout;
        move |node, properties, joined| {
            let control_type = cache::number(node, UIA_ControlTypePropertyId).ok()?;
            if !held::asked(UIA_CONTROLTYPE_ID(control_type), properties) {
                return Some(None);
            }
            if joined.is_some() {
                return Some(joined.cloned());
            }
            (Instant::now() < end).then(|| self.held(node).ok())?
        }
    }
}
