//! What may be done to an element of a window that is not in front, so
//! that the window in front stays the one it is. Nothing here calls the OS.
//!
//! `may_act` is the one place that decides, and `act` says why most actions
//! may. A press is the exception. One through Invoke, on an item of
//! Character Map's open list of fonts, closed the list and brought the
//! window to the front, 5 times of 5. That item offers SelectionItem too,
//! so a press that would go through Invoke on such an element is refused.
//! Let through is one that all of this is read of:
//!
//! - Its `FrameworkId` and control type are a pair of `PRESSED_BEHIND`.
//! - Its control answers UI Automation itself (`Above::own_provider`). For
//!   one that does not, UI Automation stands in, and its Invoke is a double
//!   click with the real mouse (`classic`). A pair does not tell the two
//!   apart: a list view item of Windows Forms names `WinForm` on .NET and on
//!   .NET Framework, where UI Automation stands in for the list view. Its
//!   Invoke there was measured in two runs. In one it put a mouse button
//!   down on the list and brought its window forward with the keyboard, 1
//!   time of 1. In the other the call failed (`0x80004005`) 10 times of 10,
//!   and the window in front, the keyboard, the pointer and the item
//!   stayed as they were. It is refused either way.
//! - It is in no drop-down list, which is what Character Map's item is in:
//!   no combo box is above it, and the nearest window above it is the
//!   window acted on or inside it, since the open list of a combo box is a
//!   window of its own.
//! - The window acted on has no owner, as Windows says of it
//!   (`platform::owned::above`): a control that is no combo box can drop
//!   its list down in a window it owns. That refuses the items of a dialog
//!   as well. None in an owned window was measured.
//!
//! What cannot be read is refused too, in words of its own: nothing is
//! known of that press. What is let through covers more than was measured:
//!
//! - every tree item and every list item of a control of Windows Forms that
//!   answers UI Automation itself, as those of .NET do;
//! - every list item of a window of Chromium that does: of a page and of
//!   the browser itself in Edge and Chrome, and of an app built on Electron
//!   or WebView2.
//!
//! `tests/foreground/items` presses, behind another window on GitHub's
//! runner of Windows Server 2025, an item of one tree, one list box and one
//! list view of Windows Forms on .NET and of one list of a page in Edge,
//! and fails unless each Invoke leaves the window in front, the keyboard
//! and the pointer as they were and takes effect, 10 times of 10. The rest
//! is taken to do as those do. What a press runs is the app's or the page's
//! own handler, as with any press: what that does is not held here.
//!
//! What names no framework is refused as well, since Character Map's item
//! names none: the list items of a list box of Windows Forms on .NET
//! Framework and of a Win32 one. So is every other framework and control
//! type.

use offhand_core::platform::ElementAction;
use windows::Win32::UI::Accessibility::{
    UIA_CONTROLTYPE_ID, UIA_ListItemControlTypeId, UIA_TreeItemControlTypeId,
};

use crate::act::{Failed, Press, press, unsupported};
use crate::mapping::{CHROMIUM, Properties};

/// The `FrameworkId` that the items of Windows Forms name: all on .NET, and
/// on .NET Framework those of a list view and of a tree.
pub(crate) const FORMS: &str = "WinForm";

/// The elements that offer SelectionItem too and whose Invoke may all the
/// same be called in a window that is not in front, where `as_measured`
/// says so of what is above them. A pair alone lets nothing through: a list
/// view item of Windows Forms is of one on .NET Framework too, where its
/// Invoke brought its window forward in one run and failed in another. One
/// line adds a pair, and `tests/foreground/items` then fails until it
/// measures an item of it.
pub const PRESSED_BEHIND: [(&str, UIA_CONTROLTYPE_ID); 3] = [
    (FORMS, UIA_TreeItemControlTypeId),
    (FORMS, UIA_ListItemControlTypeId),
    (CHROMIUM, UIA_ListItemControlTypeId),
];

/// Whether an element is of a pair of `PRESSED_BEHIND`: what
/// `Properties::pressed_behind` holds. One that names no framework, or
/// another one, is not.
pub(crate) fn listed(framework: &str, control_type: UIA_CONTROLTYPE_ID) -> bool {
    PRESSED_BEHIND.contains(&(framework, control_type))
}

/// What is above an element (`TreeReader::above`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Above {
    /// An element above it is a combo box.
    pub combo_box: bool,
    /// The nearest window above it is the window acted on, or inside it.
    pub in_window: bool,
    /// The window acted on has an owner, as a dialog has and a list that
    /// dropped down in a window of its own (`platform::owned::above`).
    pub owned: bool,
    /// That window answers UI Automation itself: nothing stands in for it.
    pub own_provider: bool,
}

/// What a press is refused with when what is above its element could not
/// be read: a request failed, the app did not answer in time, or no window
/// was found above the element.
const UNREAD: &str = "what is around this element could not be read, so it is not pressed \
                      behind the front window; `select` chooses it where it is, and it can \
                      be pressed once its window is in front";

/// Whether what is above an element is as it was above the items whose
/// press was measured: it is in no drop-down list and in no window that
/// has an owner, and its control answers UI Automation itself.
pub(crate) fn as_measured(above: Above) -> bool {
    let measured = Above {
        combo_box: false,
        in_window: true,
        owned: false,
        own_provider: true,
    };
    above == measured
}

/// Whether `action` may run now on an element with `properties`, in a
/// window that is in front (`in_front`) or not, so that the window in front
/// stays the one it is. In front, anything may: bringing that window
/// forward changes nothing. Behind, taking focus never may, and the other
/// actions may only when UI Automation's `AutoSetFocus` setting is off
/// (`auto_set_focus_off`). Even then a press that would go through Invoke
/// on an element that offers SelectionItem as well may only for a pair of
/// `PRESSED_BEHIND` with above it what `as_measured` asks. `above` is asked
/// for such a pair alone: it costs requests to the element's app. Where it
/// gives nothing, the press is refused as one that nothing is known of.
pub(crate) fn may_act(
    action: &ElementAction,
    properties: &Properties,
    in_front: bool,
    auto_set_focus_off: bool,
    above: impl FnOnce() -> Option<Above>,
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
            Some(Press::Invoke) if properties.selected.is_some() => {
                if properties.pressed_behind {
                    let Some(above) = above() else {
                        return Err(unsupported(UNREAD));
                    };
                    if as_measured(above) {
                        return Ok(());
                    }
                }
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
