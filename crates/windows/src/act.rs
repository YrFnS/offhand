//! One accessibility action on one element, through UI Automation patterns
//! only, but for the controls that `classic` sends messages to. Nothing here
//! posts input, moves the pointer or touches the clipboard.
//!
//! `Platform::act` must leave the window in front as it was. Invoke, Toggle,
//! Select, SetValue and Scroll do, on a window that is not in front too,
//! once UI Automation's `AutoSetFocus` setting is off, which `TreeReader`
//! asks for: while it is on, UI Automation itself sets the focus to an
//! element before it calls one of the element's patterns, and that brings
//! the element's window to the front (measured in `tests/foreground` on
//! Win32, Windows Forms, WPF and Chromium controls). Expand and Collapse
//! are held to the same rule on less: with the setting off they left a
//! Character Map behind another window where it was, on its combo box of
//! fonts, a Win32 control (`tests/act_behind`); no other framework was
//! measured. `SetFocus` brings the window to the front with either setting.
//! So `Focus` is refused for a window that is not in front, and so is every
//! action where the setting could not be turned off. `may_act` is the one
//! place that decides.
//!
//! One Invoke breaks this with the setting off: on an item of Character
//! Map's open list of fonts, a Win32 list item that names no framework, it
//! closed the list and brought the window to the front, 5 times of 5. So
//! for a window that is not in front, a press that would go through Invoke
//! on an element that also offers SelectionItem is refused, unless its
//! framework and control type are a pair of `mapping::PRESSED_BEHIND`: see
//! there what was measured. In front, and on the agent's own desktop, a
//! press of such a Win32 item selects it, since its Invoke is a double
//! click with the real mouse (`classic`).
//!
//! On the agent's own desktop no window is ever in front, and `alone`
//! decides in place of `may_act`: see there what was measured.

use std::iter::{RepeatN, repeat_n};
use std::time::Duration;

use offhand_core::actions::Direction;
use offhand_core::error::ErrorCode;
use offhand_core::platform::ElementAction;
use windows::Win32::Foundation::{HWND, SysAllocStringLen};
use windows::Win32::UI::Accessibility::{
    IUIAutomationElement, IUIAutomationExpandCollapsePattern, IUIAutomationInvokePattern,
    IUIAutomationScrollPattern, IUIAutomationSelectionItemPattern, IUIAutomationTogglePattern,
    IUIAutomationValuePattern, ScrollAmount, ScrollAmount_NoAmount, ScrollAmount_SmallDecrement,
    ScrollAmount_SmallIncrement, UIA_E_ELEMENTNOTAVAILABLE, UIA_E_ELEMENTNOTENABLED,
    UIA_E_INVALIDOPERATION, UIA_E_NOTSUPPORTED, UIA_ExpandCollapsePatternId, UIA_InvokePatternId,
    UIA_IsScrollPatternAvailablePropertyId, UIA_PATTERN_ID,
    UIA_ScrollHorizontallyScrollablePropertyId, UIA_ScrollPatternId,
    UIA_ScrollVerticallyScrollablePropertyId, UIA_SelectionItemPatternId, UIA_TogglePatternId,
    UIA_ValuePatternId,
};
use windows::core::{BSTR, Interface};

use crate::cache;
use crate::classic::{self, Classic};
use crate::mapping::{self, Properties, Setting};
use crate::range;
use crate::tree;
use crate::until_modal;
use crate::window_list;

/// What to tell a person when the element behind a handle is gone.
pub(crate) const GONE: &str = "the element no longer exists; take a new snapshot";

/// Why an action was not performed.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Failed {
    /// The element is why: the error code and what to tell a person.
    Element(ErrorCode, &'static str),
    /// Any other UI Automation failure.
    Os(windows::core::Error),
}

pub(crate) const fn unsupported(why: &'static str) -> Failed {
    Failed::Element(ErrorCode::Unsupported, why)
}

impl From<windows::core::Error> for Failed {
    fn from(error: windows::core::Error) -> Self {
        // A wildcard is right here: the codes are the OS's, not our enum.
        match error.code().0 as u32 {
            UIA_E_ELEMENTNOTAVAILABLE => Self::Element(ErrorCode::StaleRef, GONE),
            UIA_E_ELEMENTNOTENABLED => unsupported("the element is disabled"),
            classic::NO_SUCH_OPTION => unsupported(classic::NO_OPTION),
            classic::NOT_OPENED => unsupported(classic::CLOSED),
            classic::CHOICE_LOST => unsupported(classic::LOST),
            UIA_E_INVALIDOPERATION | UIA_E_NOTSUPPORTED => {
                unsupported("the element does not accept this action as it is now")
            }
            // Success with nothing returned: the pattern asked for is absent.
            0 => unsupported("the element no longer offers this action; take a new snapshot"),
            _ => Self::Os(error),
        }
    }
}

/// The pattern a press goes through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Press {
    Invoke,
    Toggle,
    Select,
}

/// Invoke when the element has it, otherwise Toggle, otherwise SelectionItem:
/// the patterns `mapping::capabilities` derives `press` from.
pub(crate) fn press(properties: &Properties) -> Option<Press> {
    if properties.invoke {
        Some(Press::Invoke)
    } else if properties.toggle.is_some() {
        Some(Press::Toggle)
    } else if properties.selected.is_some() {
        Some(Press::Select)
    } else {
        None
    }
}

/// The `Scroll` calls, each a horizontal and a vertical amount, that move
/// the content `amount` small steps in `direction`. None when the element
/// cannot scroll along that axis.
pub(crate) fn scroll_calls(
    direction: Direction,
    amount: u32,
    horizontally: bool,
    vertically: bool,
) -> Option<RepeatN<(ScrollAmount, ScrollAmount)>> {
    let (call, possible) = match direction {
        Direction::Up => (
            (ScrollAmount_NoAmount, ScrollAmount_SmallDecrement),
            vertically,
        ),
        Direction::Down => (
            (ScrollAmount_NoAmount, ScrollAmount_SmallIncrement),
            vertically,
        ),
        Direction::Left => (
            (ScrollAmount_SmallDecrement, ScrollAmount_NoAmount),
            horizontally,
        ),
        Direction::Right => (
            (ScrollAmount_SmallIncrement, ScrollAmount_NoAmount),
            horizontally,
        ),
    };
    possible.then(|| repeat_n(call, amount as usize))
}

/// Whether `action` may run now on an element with `properties`, in a
/// window that is in front (`in_front`) or not, so that the window in front
/// stays the one it is. In front, anything may: bringing that window
/// forward changes nothing. Behind, taking focus never may, and the other
/// actions may only when UI Automation's `AutoSetFocus` setting is off
/// (`auto_set_focus_off`). Even then a press may not when it would go
/// through Invoke on an element that offers SelectionItem as well and was
/// not measured to stay behind (`Properties::pressed_behind`).
pub(crate) fn may_act(
    action: &ElementAction,
    properties: &Properties,
    in_front: bool,
    auto_set_focus_off: bool,
) -> Result<(), Failed> {
    if in_front {
        return Ok(());
    }
    match action {
        ElementAction::Focus => Err(unsupported(
            "the element's window is not in front, and taking focus would bring it to the \
             front; it can be done once that window is the one in front",
        )),
        ElementAction::Press
        | ElementAction::SetValue(_)
        | ElementAction::Scroll { .. }
        | ElementAction::Toggle
        | ElementAction::Expand
        | ElementAction::Collapse
        | ElementAction::Select
            if !auto_set_focus_off =>
        {
            Err(unsupported(
                "the element's window is not in front, and UI Automation's AutoSetFocus \
                 setting could not be turned off on this system, so doing this would bring \
                 the window to the front; it can be done once that window is the one in front",
            ))
        }
        ElementAction::Press => match press(properties) {
            Some(Press::Invoke) if properties.selected.is_some() && !properties.pressed_behind => {
                Err(unsupported(
                    "pressing this element behind the front window would bring its window \
                     forward; `select` chooses it where it is, and it can be pressed once \
                     its window is in front",
                ))
            }
            // None is refused by `perform`, for what the element lacks.
            Some(Press::Invoke | Press::Toggle | Press::Select) | None => Ok(()),
        },
        ElementAction::SetValue(_)
        | ElementAction::Scroll { .. }
        | ElementAction::Toggle
        | ElementAction::Expand
        | ElementAction::Collapse
        | ElementAction::Select => Ok(()),
    }
}

/// Whether `action` may run on an element of the agent's own desktop
/// (`own_desktop`). No window is in front there, and none of the person's
/// can be pushed back from there, so `may_act` has nothing to hold: on a
/// Character Map there, with `AutoSetFocus` off, Invoke, Toggle, Select,
/// SetValue, Scroll, Expand and Collapse each did their work and left the
/// person's window in front where it was, Invoke on an item of the open
/// list of fonts too, which changed nothing there. `SetFocus` returned
/// after two seconds having given no element the focus: the keyboard is
/// the person's desktop's, so `Focus` is refused. With the setting on,
/// UI Automation would make that call before each of the others, which
/// no system here could show, so they are refused as behind a window.
pub(crate) fn alone(action: &ElementAction, auto_set_focus_off: bool) -> Result<(), Failed> {
    match action {
        ElementAction::Focus => Err(unsupported(
            "no element takes the keyboard on the agent's own desktop: the keyboard is the \
             person's desktop's",
        )),
        ElementAction::Press
        | ElementAction::SetValue(_)
        | ElementAction::Scroll { .. }
        | ElementAction::Toggle
        | ElementAction::Expand
        | ElementAction::Collapse
        | ElementAction::Select
            if !auto_set_focus_off =>
        {
            Err(unsupported(
                "UI Automation's AutoSetFocus setting could not be turned off on this system, \
                 and with it on an action first asks for the keyboard, which the agent's own \
                 desktop does not have",
            ))
        }
        ElementAction::Press
        | ElementAction::SetValue(_)
        | ElementAction::Scroll { .. }
        | ElementAction::Toggle
        | ElementAction::Expand
        | ElementAction::Collapse
        | ElementAction::Select => Ok(()),
    }
}

/// Performs `action` on `element`, which `TreeReader::refresh` has just
/// read and which sits in the window `window`, of the agent's own desktop
/// when `own`. `auto_set_focus_off` is the reader's. The wait for a call of
/// UI Automation's to the element's app ends after the reader's timeout,
/// `most`, or at a modal box that the call brought up (`until_modal`); a
/// scroll makes one per step. `classic` is what is done in place of that call.
pub(crate) fn perform(
    element: &IUIAutomationElement,
    window: HWND,
    own: bool,
    action: &ElementAction,
    auto_set_focus_off: bool,
    most: Duration,
    classic: Option<Classic>,
) -> Result<(), Failed> {
    let app = (window, Some(most));
    // Read from what the refresh fetched: no call to the element's app.
    let properties = tree::properties(element)?;
    if own {
        alone(action, auto_set_focus_off)?;
    } else {
        let in_front = window_list::in_front(window);
        may_act(action, &properties, in_front, auto_set_focus_off)?;
    }
    if !properties.enabled {
        return Err(unsupported("the element is disabled"));
    }
    if let Some(click @ Classic::Click(_)) = classic {
        return Ok(until_modal::apart(window, None, || click.act(|| Ok(())))?);
    }
    // An item of such a control is chosen, whatever else it offers.
    let press = (classic.as_ref()).map_or_else(|| press(&properties), |_| Some(Press::Select));
    match action {
        ElementAction::Press => match press {
            Some(Press::Invoke) => {
                let invoke: IUIAutomationInvokePattern = pattern(element, UIA_InvokePatternId)?;
                // SAFETY: `invoke` is a live COM object, which is all the call needs.
                until_modal::run(app, invoke, |invoke| unsafe { invoke.Invoke() })?;
            }
            Some(Press::Toggle) => toggle(element, app)?,
            Some(Press::Select) => select(element, app, classic)?,
            None => {
                return Err(unsupported(
                    "the element cannot be pressed through accessibility: it offers no \
                     invoke, toggle or select action",
                ));
            }
        },
        ElementAction::Focus => {
            if !properties.keyboard_focusable {
                return Err(unsupported("the element cannot take keyboard focus"));
            }
            // SAFETY: `element` is a live COM object, which is all the call needs.
            let focus = |element: &IUIAutomationElement| unsafe { element.SetFocus() };
            until_modal::run(app, element.clone(), focus)?;
        }
        ElementAction::SetValue(text) => match (properties.setting, properties.value_read_only) {
            (Setting::Text | Setting::OptionOrText | Setting::Slider, _) => {
                let value: IUIAutomationValuePattern = pattern(element, UIA_ValuePatternId)?;
                let text = text.clone();
                classic::run(classic, app, value, move |value| {
                    // SAFETY: `value` is a live COM object and the string
                    // outlives the call.
                    unsafe { value.SetValue(&string(&text)) }
                })?;
            }
            // `WindowsPlatform::set_number` has asked for its range.
            (Setting::Range, _) => range::set(element, app, text)?,
            (_, Some(true)) => return Err(unsupported("the element's value is read-only")),
            // Nothing, or what the platform sets another way: an option, a
            // row, a date.
            _ => {
                return Err(unsupported("the element holds no value that can be set"));
            }
        },
        ElementAction::Scroll { direction, amount } => {
            let flag = |property| cache::flag(element, property);
            let scrolls = flag(UIA_IsScrollPatternAvailablePropertyId)?;
            let horizontally = scrolls && flag(UIA_ScrollHorizontallyScrollablePropertyId)?;
            let vertically = scrolls && flag(UIA_ScrollVerticallyScrollablePropertyId)?;
            let Some(calls) = scroll_calls(*direction, *amount, horizontally, vertically) else {
                return Err(unsupported("the element cannot scroll in that direction"));
            };
            let scroll: IUIAutomationScrollPattern = pattern(element, UIA_ScrollPatternId)?;
            for (x, y) in calls {
                // SAFETY: `by` is a live COM object, which is all the call needs.
                let step = move |by: &IUIAutomationScrollPattern| unsafe { by.Scroll(x, y) };
                until_modal::run(app, scroll.clone(), step)?;
            }
        }
        ElementAction::Toggle if properties.toggle.is_some() => toggle(element, app)?,
        ElementAction::Toggle => return Err(unsupported("the element cannot be toggled")),
        ElementAction::Select if properties.selected.is_some() => {
            select(element, app, classic)?;
        }
        ElementAction::Select => return Err(unsupported("the element cannot be selected")),
        ElementAction::Expand => fold(element, app, &properties, true)?,
        ElementAction::Collapse => fold(element, app, &properties, false)?,
    }
    Ok(())
}

fn toggle(element: &IUIAutomationElement, app: until_modal::App) -> Result<(), Failed> {
    let toggle: IUIAutomationTogglePattern = pattern(element, UIA_TogglePatternId)?;
    // SAFETY: `toggle` is a live COM object, which is all the call needs.
    let done = until_modal::run(app, toggle, |toggle| unsafe { toggle.Toggle() });
    Ok(done?)
}

fn select(
    element: &IUIAutomationElement,
    app: until_modal::App,
    classic: Option<Classic>,
) -> Result<(), Failed> {
    let item: IUIAutomationSelectionItemPattern = pattern(element, UIA_SelectionItemPatternId)?;
    // SAFETY: `item` is a live COM object, which is all the call needs.
    classic::run(classic, app, item, |item| unsafe { item.Select() })
}

/// `text` for a provider. `BSTR::from("")` is a null pointer, which a field
/// of Windows Forms refuses, so an empty text is a string with nothing in it.
pub(crate) fn string(text: &str) -> BSTR {
    if text.is_empty() {
        // SAFETY: the call copies the no characters it is given.
        return unsafe { SysAllocStringLen(Some(&[])) };
    }
    BSTR::from(text)
}

/// The pattern `id` of `element`, which the refresh fetched with it.
fn pattern<T: Interface>(element: &IUIAutomationElement, id: UIA_PATTERN_ID) -> Result<T, Failed> {
    // SAFETY: `element` is a live COM object. The call itself asks the
    // pattern for the interface `T` and fails when it has none.
    Ok(unsafe { element.GetCachedPatternAs(id) }?)
}

/// Expands the element when `open`, and collapses it otherwise.
fn fold(
    element: &IUIAutomationElement,
    app: until_modal::App,
    properties: &Properties,
    open: bool,
) -> Result<(), Failed> {
    if !mapping::capabilities(properties).expand {
        return Err(unsupported("the element cannot be expanded or collapsed"));
    }
    let folds: IUIAutomationExpandCollapsePattern = pattern(element, UIA_ExpandCollapsePatternId)?;
    let done = until_modal::run(app, folds, move |folds| {
        if open {
            // SAFETY: `folds` is a live COM object, which is all the call needs.
            unsafe { folds.Expand() }
        } else {
            // SAFETY: `folds` is a live COM object, which is all the call needs.
            unsafe { folds.Collapse() }
        }
    });
    Ok(done?)
}
