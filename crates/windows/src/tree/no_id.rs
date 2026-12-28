//! What an element holds that has no runtime id, by which the answers of the
//! two requests of a read are joined (`TreeReader::read`).
//!
//! The cells of a table are such elements in an app on a .NET Framework
//! before 4.8, and so is all else inside that table (read from Windows
//! PowerShell on Windows Server 2025). One has what was joined to it by its
//! place, and is kept as the element that said so (`joined`). Each that
//! nothing was joined to is asked for alone, one request after another, of
//! which the last starts before `timeout` is over.

use std::time::Instant;

use windows::Win32::UI::Accessibility::{
    IUIAutomationElement, UIA_CONTROLTYPE_ID, UIA_ControlTypePropertyId,
};

use super::held::{self, Held};
use super::{TreeReader, cache, joined};
use crate::mapping::Properties;

/// What an element without an id holds and the element to keep under its
/// handle: those that were joined to it, or else itself and what it says
/// when it is asked (`joined::kept`). It holds None when it was not come to
/// in time, or is gone by now.
pub(super) type Ask<'a> = dyn Fn(&IUIAutomationElement, &Properties, Option<&Joined>) -> Kept + 'a;

/// What was joined to an element: what it holds, and the element.
type Joined = (Held, IUIAutomationElement);

/// What an element holds, and the element to keep under its handle.
type Kept = (Option<Option<Held>>, IUIAutomationElement);

impl TreeReader {
    /// The properties given are those of the element after its reader
    /// decided whether it counts as a password field. One that does, as all
    /// inside a password field do, holds nothing and is kept as itself,
    /// whatever was joined to it.
    pub(super) fn without_id(
        &self,
    ) -> impl Fn(&IUIAutomationElement, &Properties, Option<&Joined>) -> Kept + '_ {
        let end = Instant::now() + self.timeout;
        move |node, properties, joined| {
            let Ok(control_type) = cache::number(node, UIA_ControlTypePropertyId) else {
                return (None, node.clone());
            };
            if !held::asked(UIA_CONTROLTYPE_ID(control_type), properties) {
                return (Some(None), node.clone());
            }
            let ask = || (Instant::now() < end).then(|| self.held(node).ok())?;
            joined::kept(node, joined, ask)
        }
    }
}
