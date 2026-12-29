//! `set` on a list that has more rows than it shows (`mapping::Setting`).
//!
//! Many lists make an element only for the rows on screen, so no snapshot
//! holds the others and no number or name of a line reaches one. Such a
//! list finds a row by its name all the same (the ItemContainer pattern)
//! and brings it on screen when asked (the VirtualizedItem pattern). So the
//! row is found, brought on screen and chosen, as `select` on it does, and
//! the next snapshot lists it. Which list can do this is told from its
//! patterns alone.
//!
//! The rules are those of a line that names its element (core's
//! `session::names`), but that a row's name is taken letter for letter: a
//! name of no row or of two is `stale_ref`, and nothing is chosen.

use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::error::ErrorCode;
use offhand_core::platform::ElementAction;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{
    IUIAutomationElement, IUIAutomationItemContainerPattern, IUIAutomationScrollItemPattern,
    IUIAutomationVirtualizedItemPattern, UIA_ItemContainerPatternId, UIA_NamePropertyId,
    UIA_ScrollItemPatternId, UIA_VirtualizedItemPatternId,
};

use super::WindowsPlatform;
use crate::act::{Failed, alone, unsupported};
use crate::behind::may_act;
use crate::{cache, tree, window_list};

/// How long a row may take to be there once its list was asked to bring it
/// on screen, and the wait between two looks.
const COMES: Duration = Duration::from_secs(2);
const LOOK: Duration = Duration::from_millis(20);

const RENAMED: &str =
    "the row had another name once it was on screen, and nothing was chosen; observe again";

const TWINS: &str = "the list has more than one row of this name, and nothing was chosen; \
                     `scroll` it and `select` the one you mean by its number";

const fn stale(why: &'static str) -> Failed {
    Failed::Element(ErrorCode::StaleRef, why)
}

impl WindowsPlatform {
    /// Chooses the row of `list` called `name`, letter for letter, wherever
    /// in the list it is. Of two rows with that name neither is chosen:
    /// the caller could not tell which it got. The app says whether there
    /// are two: WPF takes two rows that are equal strings for one.
    ///
    /// The safety gate judged `name` as the name of the row a click lands
    /// on, so it is read from the row once more when nothing is left to do
    /// but to choose it.
    pub(super) fn reach(
        &self,
        window: HWND,
        list: &IUIAutomationElement,
        name: &str,
    ) -> Result<(), Failed> {
        // Bringing a row on screen calls a pattern as `perform` does.
        let (choose, off) = (ElementAction::Select, self.reader.auto_set_focus_off());
        let properties = tree::properties(list)?;
        if self.own.is_some() {
            alone(&choose, off)?;
        } else {
            // A select asks nothing of what is above the list.
            let in_front = window_list::in_front(window);
            may_act(&choose, &properties, in_front, off, || None)?;
        }
        if !properties.enabled {
            return Err(unsupported("the list is disabled"));
        }
        // SAFETY: `list` is a live COM object. The call itself asks the
        // pattern for the interface and fails when it has none.
        let rows: IUIAutomationItemContainerPattern =
            unsafe { list.GetCurrentPatternAs(UIA_ItemContainerPatternId) }?;
        let named = VARIANT::from(name);
        let find = |after: Option<&IUIAutomationElement>| {
            // SAFETY: `rows` and `after` are live COM objects, and the
            // variant outlives the call.
            cache::found(unsafe { rows.FindItemByProperty(after, UIA_NamePropertyId, &named) })
        };
        let Some(row) = find(None)? else {
            return Err(stale(
                "the list has no row of exactly this name, and nothing was chosen",
            ));
        };
        if find(Some(&row))?.is_some() {
            return Err(stale(TWINS));
        }
        // SAFETY: `row` is a live COM object. A row that is on screen has
        // no such pattern, and nothing to bring.
        let brings = unsafe {
            row.GetCurrentPatternAs::<IUIAutomationVirtualizedItemPattern>(
                UIA_VirtualizedItemPatternId,
            )
        };
        if let Ok(brings) = brings {
            // SAFETY: `brings` is a live COM object, which is all the call needs.
            unsafe { brings.Realize() }?;
        }
        // The element from before may stand for no row on screen: it is
        // found again, until it is one that can be chosen.
        let there = || -> Result<_, windows::core::Error> {
            let Some(row) = find(None)? else {
                return Ok(None);
            };
            if tree::properties(&self.reader.refresh(&row)?)?
                .selected
                .is_none()
            {
                return Ok(None);
            }
            // A list can keep the element of a row that it scrolled away,
            // which then has nothing to be made. The row is chosen all the
            // same where it cannot be shown.
            // SAFETY: `row` is a live COM object, and so is the pattern it
            // gives.
            _ = unsafe {
                row.GetCurrentPatternAs::<IUIAutomationScrollItemPattern>(UIA_ScrollItemPatternId)
                    .and_then(|row| row.ScrollIntoView())
            };
            self.reader.refresh(&row).map(Some)
        };
        let until = Instant::now() + COMES;
        let row = loop {
            match there() {
                Ok(Some(row)) => break row,
                _ if Instant::now() < until => sleep(LOOK),
                Ok(None) if find(None)?.is_none() => return Err(stale(RENAMED)),
                Ok(None) => {
                    return Err(unsupported(
                        "the row of this name was brought on screen and cannot be selected; \
                         observe, and use what it offers",
                    ));
                }
                Err(error) => return Err(error.into()),
            }
        };
        // Showing a row takes time, in which a second one of the name can
        // come, above it or below.
        if let Some(first) = find(None)?
            && find(Some(&first))?.is_some()
        {
            return Err(stale(TWINS));
        }
        // It can change the row too, and a list can give its element to
        // another one.
        let row = self.reader.refresh(&row)?;
        if cache::text(&row, UIA_NamePropertyId)?.as_deref() != Some(name) {
            return Err(stale(RENAMED));
        }
        self.perform(&row, window, &choose)
    }
}
