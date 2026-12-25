//! What an element holds that has no runtime id, by which the answers of the
//! two requests of a read are joined (`TreeReader::read`).
//!
//! The cells of a table are such elements in an app on a .NET Framework
//! before 4.8, and so is all else inside that table (read from Windows
//! PowerShell on Windows Server 2025). Each is asked for alone, one request
//! after another, of which the last starts before `timeout` is over.

use std::time::Instant;

use windows::Win32::UI::Accessibility::{
    IUIAutomationElement, UIA_CONTROLTYPE_ID, UIA_ControlTypePropertyId,
};

use super::held::{self, Held};
use super::{TreeReader, cache};
use crate::mapping::Properties;

/// Asks for what an element without an id holds. None for one that it did
/// not come to in time, or that is gone by now.
pub(super) type Ask<'a> = dyn Fn(&IUIAutomationElement, &Properties) -> Option<Option<Held>> + 'a;

impl TreeReader {
    pub(super) fn without_id(
        &self,
    ) -> impl Fn(&IUIAutomationElement, &Properties) -> Option<Option<Held>> + '_ {
        let end = Instant::now() + self.timeout;
        move |node, properties| {
            let control_type = cache::number(node, UIA_ControlTypePropertyId).ok()?;
            if !held::asked(UIA_CONTROLTYPE_ID(control_type), properties) {
                return Some(None);
            }
            (Instant::now() < end).then(|| self.held(node).ok())?
        }
    }
}
