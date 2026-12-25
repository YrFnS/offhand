//! The parts of a field of a web page for a date or a time: the year, the
//! hours and so on, each a spinner right below the field.
//!
//! The value of such a field is read from them. Edge 159 went on giving the
//! one that the field had when it was first read, whatever was put into it
//! after that, while each part gave the number it had.

use offhand_core::platform::RawElement;
use windows::Win32::UI::Accessibility::{
    AutomationElementMode_Full, IUIAutomationElement, TreeScope_Children,
    UIA_ControlTypePropertyId, UIA_HelpTextPropertyId, UIA_IsEnabledPropertyId,
    UIA_RangeValueMaximumPropertyId, UIA_RangeValueMinimumPropertyId,
    UIA_RangeValueValuePropertyId, UIA_SpinnerControlTypeId, UIA_ValueValuePropertyId,
};
use windows::core::Result;

use super::{TreeReader, properties};
use crate::cache::{self, request};
use crate::mapping::Setting;
use crate::page_dates::{self, Part};

/// Whether one of `below`, what is right below an element, is such a part.
pub(super) fn any(below: &[IUIAutomationElement]) -> bool {
    let kind = |node| cache::number(node, UIA_ControlTypePropertyId);
    let is = |node| kind(node).is_ok_and(|kind| kind == UIA_SpinnerControlTypeId.0);
    below.iter().any(is)
}

/// `number` as what a part has: none has one below 0.
const fn whole(number: f64) -> u32 {
    number.round() as u32
}

/// What `part` holds, from its cache.
fn now(part: &IUIAutomationElement) -> Result<Option<u32>> {
    let number = whole(cache::real(part, UIA_RangeValueValuePropertyId)?);
    let text = cache::text(part, UIA_ValueValuePropertyId)?;
    Ok(held(number, &text.unwrap_or_default()))
}

/// What a part holds that says it has `number` and shows `text`. An empty
/// one says 0 and `0`, and one that holds a 0 shows two of them or more.
fn held(number: u32, text: &str) -> Option<u32> {
    (number != 0 || text.chars().count() > 1).then_some(number)
}

impl TreeReader {
    /// `root`, whose elements are kept under their handles, with what each
    /// field for a date holds now: one request for each such field.
    pub(super) fn with_dates(&self, mut root: RawElement) -> RawElement {
        self.date(&mut root);
        root
    }

    fn date(&self, node: &mut RawElement) {
        if node.capabilities.set_value
            && !node.state.password
            && !node.children.is_empty()
            && let Some((_, field)) = self.live(node.handle)
            && properties(field).is_ok_and(|read| read.setting == Setting::PageDate)
        {
            node.value = self.parts_value(field).or(node.value.take());
        }
        for child in &mut node.children {
            self.date(child);
        }
    }

    /// What the parts of `field` hold together. None where they do not say.
    pub(crate) fn parts_value(&self, field: &IUIAutomationElement) -> Option<String> {
        let parts = self.parts(field).ok()?;
        let parts: Vec<Part> = parts.into_iter().map(|(_, part)| part).collect();
        page_dates::value(&parts)
    }

    /// What `part` holds right now: one request.
    pub(crate) fn part_now(&self, part: &IUIAutomationElement) -> Result<Option<u32>> {
        let asked = [UIA_RangeValueValuePropertyId, UIA_ValueValuePropertyId];
        let asked = request(&self.automation, &asked, AutomationElementMode_Full)?;
        // SAFETY: both are live COM objects, which is all the call needs.
        let read = unsafe { part.BuildUpdatedCache(&asked) }?;
        now(&read)
    }

    /// The parts of `field` in their order, with what each says of itself
    /// now: one request.
    pub(crate) fn parts(
        &self,
        field: &IUIAutomationElement,
    ) -> Result<Vec<(IUIAutomationElement, Part)>> {
        let asked = [
            UIA_RangeValueMinimumPropertyId,
            UIA_RangeValueMaximumPropertyId,
            UIA_RangeValueValuePropertyId,
            UIA_ValueValuePropertyId,
            UIA_HelpTextPropertyId,
            UIA_IsEnabledPropertyId,
        ];
        let asked = request(&self.automation, &asked, AutomationElementMode_Full)?;
        let kind = UIA_SpinnerControlTypeId.0.into();
        // SAFETY: `automation` is a live COM object and the variant outlives
        // the call.
        let spinner = unsafe {
            self.automation
                .CreatePropertyCondition(UIA_ControlTypePropertyId, &kind)
        }?;
        // SAFETY: all three are live COM objects, which is all the call needs.
        let parts = unsafe { field.FindAllBuildCache(TreeScope_Children, &spinner, &asked) };
        let read = |part: IUIAutomationElement| {
            let number = |property| cache::real(&part, property).map(whole);
            let hint = cache::text(&part, UIA_HelpTextPropertyId)?.unwrap_or_default();
            let read = Part {
                least: number(UIA_RangeValueMinimumPropertyId)?,
                most: number(UIA_RangeValueMaximumPropertyId)?,
                now: now(&part)?,
                dashes: !hint.is_empty() && hint.chars().all(|c| c == '-'),
                enabled: cache::flag(&part, UIA_IsEnabledPropertyId)?,
            };
            Ok((part, read))
        };
        cache::elements(parts)?.into_iter().map(read).collect()
    }
}
