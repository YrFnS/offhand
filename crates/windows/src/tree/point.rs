//! Reads what is at a screen point: the element, and whether the wheel
//! would choose something there. No such read changes anything on screen.
//!
//! Chromium, which draws Chrome, Edge and the apps built on it, answers at
//! once from its last look at the page, and asks the page meanwhile: its
//! first answer can be an element that another covers, or one that has
//! left. On an Edge, at a point where a button covers a picture, the first
//! answer named the picture, and the right one came within 30 ms on a page
//! at rest and later on one whose script holds it for 100 or 200 ms at a
//! time. So such a window is asked until its answer has stayed the same for
//! `SETTLED`: that was right in 480 runs of 480, on five pages from one at
//! rest to one held for 200 ms at a time, where 150 ms was wrong in 14. It
//! takes 280 ms a point. Every other app is asked once.

use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::platform::RawElement;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::Accessibility::{
    IUIAutomationCacheRequest, IUIAutomationElement, UIA_ComboBoxControlTypeId,
    UIA_ControlTypePropertyId, UIA_EditControlTypeId, UIA_FrameworkIdPropertyId,
    UIA_ListControlTypeId, UIA_TextControlTypeId,
};
use windows::core::Result;

use super::single::UNKEPT;
use super::{TreeReader, alone, properties};
use crate::cache;

/// The `FrameworkId` of what Chromium draws.
const CHROMIUM: &str = "Chrome";

/// How long the answer for a point must stay the same (the module's note).
// Fixed: it follows from how Chromium answers, not from what a person wants,
// and a shorter one was wrong. A page that holds its script for longer than
// this at a time can still be read as it was before.
const SETTLED: Duration = Duration::from_millis(200);

/// How long to wait before a point is asked about again.
const ASK_AGAIN: Duration = Duration::from_millis(25);

/// How long to ask about a point whose answer keeps changing.
const ASK_FOR: Duration = Duration::from_secs(2);

/// The answer of `ask` once it has stayed the `same` for `SETTLED`, where
/// `first` is the one just given. None when there is none, and when it
/// still changes after `ASK_FOR`: nothing then says what is there.
pub(super) fn settled<T>(
    first: T,
    mut ask: impl FnMut() -> Result<Option<T>>,
    same: impl Fn(&T, &T) -> Result<bool>,
) -> Result<Option<T>> {
    let started = Instant::now();
    let (mut answer, mut since) = (first, started);
    while started.elapsed() < ASK_FOR {
        sleep(ASK_AGAIN);
        // A slow answer may be as old as its question.
        let asked = Instant::now();
        let Some(next) = ask()? else {
            return Ok(None);
        };
        if !same(&answer, &next)? {
            since = Instant::now();
        } else if asked.saturating_duration_since(since) >= SETTLED {
            return Ok(Some(next));
        }
        answer = next;
    }
    Ok(None)
}

impl TreeReader {
    /// The element at the screen point (`x`, `y`), when it is inside the
    /// window `hwnd`; None when nothing is there, or what is there is of
    /// another window. The point is in the pixels this thread's DPI
    /// awareness makes Windows use.
    ///
    /// Once it is known what is at the point (`found`), one request finds
    /// the element a snapshot would list for it: a part that only the raw
    /// view has, such as the text drawn inside a button, stands for the
    /// control it is part of. So does a text for the field that holds it,
    /// with one request more: what a field says is not what it does. Then,
    /// as for `focused`, one request for each element above it says whether
    /// it is of `hwnd` and inside a password field, and of an element
    /// outside `hwnd` nothing else is asked. Inside it, one more request
    /// reads the element. Its value is never asked for, whatever it is: the
    /// safety gate judges a role, a name and a state.
    pub(crate) fn at(&self, hwnd: HWND, x: i32, y: i32) -> Result<Option<RawElement>> {
        let place = self.place_request()?;
        let Some(found) = self.found(POINT { x, y }, &place)? else {
            return Ok(None);
        };
        // SAFETY: `automation` is a live COM object, which is all the call needs.
        let controls = unsafe { self.automation.ControlViewWalker() }?;
        // SAFETY: all three are live COM objects, which is all the call needs.
        let listed = unsafe { controls.NormalizeElementBuildCache(&found, &place) };
        let Some(mut found) = cache::found(listed)? else {
            return Ok(None);
        };
        let kind = |element| cache::number(element, UIA_ControlTypePropertyId);
        if kind(&found)? == UIA_TextControlTypeId.0 {
            // SAFETY: as for the call above.
            let above = unsafe { controls.GetParentElementBuildCache(&found, &place) };
            if let Some(field) = cache::found(above)?
                && kind(&field)? == UIA_EditControlTypeId.0
            {
                found = field;
            }
        }
        let Some(inside_password) = self.inside(&found, hwnd, &place)? else {
            return Ok(None);
        };
        let node = self.refresh(&found)?;
        let mut properties = properties(&node)?;
        properties.password |= inside_password;
        alone(&node, &properties, UNKEPT, None).map(Some)
    }

    /// Whether the wheel at the screen point (`x`, `y`) would choose
    /// another option of a list that is closed: a combo box is there, or a
    /// part of one, but for the list it has open. Chromium's choose nothing
    /// by the wheel, which an Edge showed.
    pub(crate) fn wheel_chooses(&self, x: i32, y: i32) -> Result<bool> {
        let place = self.place_request()?;
        let mut node = self.asked(POINT { x, y }, &place)?;
        // SAFETY: `automation` is a live COM object, which is all the call needs.
        let walker = unsafe { self.automation.RawViewWalker() }?;
        while let Some(element) = node {
            let kind = cache::number(&element, UIA_ControlTypePropertyId)?;
            if kind == UIA_ListControlTypeId.0 || chromium(&element)? {
                return Ok(false);
            }
            if kind == UIA_ComboBoxControlTypeId.0 {
                return Ok(true);
            }
            // SAFETY: all three are live COM objects, which is all the call needs.
            let above = unsafe { walker.GetParentElementBuildCache(&element, &place) };
            node = cache::found(above)?;
        }
        Ok(false)
    }

    /// What is at `point` right now, as soon as the app's answer can be
    /// relied on (the module's note).
    fn found(
        &self,
        point: POINT,
        place: &IUIAutomationCacheRequest,
    ) -> Result<Option<IUIAutomationElement>> {
        let Some(first) = self.asked(point, place)? else {
            return Ok(None);
        };
        {
            use windows::Win32::UI::Accessibility::*;
            // SAFETY: a probe.
            let all = unsafe {
                [
                    first.CurrentFrameworkId(),
                    first.CurrentClassName(),
                    first.CurrentName(),
                ]
            };
            println!(
                "PROBE at {},{}: {:?}",
                point.x,
                point.y,
                all.map(|one| one.map(|one| format!("{one:?}")).unwrap_or_default())
            );
            let _ = UIA_EditControlTypeId;
        }
        if !chromium(&first)? {
            return Ok(Some(first));
        }
        // SAFETY: all three are live COM objects, which is all the call needs.
        let same = |one: &_, other: &_| unsafe { self.automation.CompareElements(one, other) };
        settled(
            first,
            || self.asked(point, place),
            |one, other| same(one, other).map(|same| same.as_bool()),
        )
    }

    /// What the app says right now is at `point`: one request.
    fn asked(
        &self,
        point: POINT,
        place: &IUIAutomationCacheRequest,
    ) -> Result<Option<IUIAutomationElement>> {
        // SAFETY: both are live COM objects, and the point goes by value.
        cache::found(unsafe { self.automation.ElementFromPointBuildCache(point, place) })
    }
}

/// Whether Chromium draws `element`, read with `place_request`.
fn chromium(element: &IUIAutomationElement) -> Result<bool> {
    let framework = cache::text(element, UIA_FrameworkIdPropertyId)?;
    Ok(framework.as_deref() == Some(CHROMIUM))
}
