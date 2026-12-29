//! The older Windows controls (a tab control, a list box, a combo box, a
//! list view, a tree), where UI Automation changes the control and the app
//! never hears of it.
//!
//! Such a control tells its app of a change by a message to its parent
//! window, and does so for a person's click and key, not for the message
//! that sets the same thing from outside. The pages of Microsoft say so of
//! `TCM_SETCURSEL`, `LB_SETCURSEL`, `LB_SETSEL` and `CB_SETCURSEL`, and
//! UI Automation, which stands in for a control that has no provider of
//! its own, goes that way: a tab was marked and the page shown stayed the
//! old one, a list item was selected and its app did not know. Seen on
//! Windows 11 on plain Win32 windows, with version 5 and version 6 of the
//! controls, and on Windows Forms of .NET Framework 4.8.
//!
//! So here each is done by the control's own message, and the app is told
//! once:
//! - a tab by `TCM_SETCURFOCUS`, with which the control itself asks its
//!   parent (`TCN_SELCHANGING`), stays where it is when that says no, and
//!   tells it (`TCN_SELCHANGE`): learn.microsoft.com, "TCM_SETCURFOCUS
//!   message". With the style `TCS_BUTTONS` it moves the focus alone, and
//!   the notice cannot be sent for the control ("the WM_NOTIFY message
//!   cannot be sent between processes"), so such a tab is refused.
//! - an item of a list box by `LB_SETCURSEL` or `LB_SETSEL`, and then the
//!   `WM_COMMAND` its parent gets for a click: "LBN_SELCHANGE notification
//!   code", which only a list with the style `LBS_NOTIFY` sends.
//! - an option of a combo box by `CB_SETCURSEL`, and then `CBN_SELENDOK`
//!   and `CBN_SELCHANGE`, in the order an arrow key gives them. The one
//!   `set` names is the one of that name letter for letter, though Windows
//!   finds it in any case ("CB_FINDSTRINGEXACT message"). An app can put
//!   the options in as the list opens (`CBN_DROPDOWN`), so for one that is
//!   not there the list is opened and closed and looked through again. Text
//!   of its own, which UI Automation sets, is followed by `CBN_EDITUPDATE`
//!   and `CBN_EDITCHANGE`.
//!
//! None of these moved the pointer, took the focus or brought a window to
//! the front: the calls that do were counted inside the app and not made.
//!
//! The Invoke of a list item is a double click with the real mouse: UI
//! Automation called `SendInput` with six events, in the app or, where it
//! could not get into it, in offhand's own process. So a press selects the
//! item instead, as one click does. That of a column's header is a click
//! with it, and is refused. The Toggle of the check box beside a
//! tree's item answered and changed nothing, and it is refused. So is that
//! of a list view's when UI Automation could not get into the app; when it
//! could, the row itself has the Toggle, which works and tells the app.
//!
//! A control with a provider of its own (`UiaHasServerSideProvider`), as
//! Windows Forms of .NET 11 has, told its app once for each of these and is
//! left to it. Only its combo box did not: not when its value was set, and
//! the Invoke of an option of its open list did nothing.

use std::result;
use std::time::Duration;

use offhand_core::platform::ElementAction;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{
    IUIAutomationElement, UIA_CONTROLTYPE_ID, UIA_CheckBoxControlTypeId, UIA_ComboBoxControlTypeId,
    UIA_ControlTypePropertyId, UIA_EditControlTypeId, UIA_HeaderItemControlTypeId,
    UIA_LegacyIAccessibleChildIdPropertyId, UIA_ListItemControlTypeId, UIA_NamePropertyId,
    UIA_NativeWindowHandlePropertyId, UIA_TabItemControlTypeId, UiaHasServerSideProvider,
};
use windows::Win32::UI::WindowsAndMessaging::{CBN_EDITCHANGE, CBN_EDITUPDATE};
use windows::core::{Error, HRESULT, HSTRING, Result};

use crate::act::{Failed, unsupported};
use crate::cache;
use crate::combo_list;
use crate::tree::TreeReader;
use crate::until_modal;

mod control;
#[cfg(test)]
mod control_tests;
pub(crate) mod forms;
#[cfg(test)]
mod forms_tests;

use control::Turn;
pub(crate) use control::{Column, Control, Kind};

const HAND: &str = "this is drawn by the control it is in, which takes a click on it only from the \
                    mouse, and nothing was done; click it at its point";
const BUTTON_TAB: &str = "this tab is drawn as a button, and its app hears only of a click on it, \
                          so nothing was done; click it at its point";
/// What choosing an option by a name that none has fails with: a code of
/// offhand's own, which has the bit that Windows sets in none of its codes.
pub(crate) const NO_SUCH_OPTION: u32 = 0xA004_0001;
pub(crate) const NO_OPTION: &str = "the list has no option of exactly this name, and nothing was \
                                    chosen; `click` the button in it to see its options";
/// The same of a list that may not be opened here.
pub(crate) const NOT_OPENED: u32 = 0xA004_0002;
pub(crate) const CLOSED: &str = "the closed list has no option of exactly this name, and nothing \
                                 was chosen. One that gets its options only as it opens is not \
                                 opened in background mode on the person's desktop, where it can \
                                 take their mouse and keyboard: check the name, or do this line in \
                                 drive mode or on the agent's own desktop";
/// The same of a list that shows another choice, or none, since it opened.
pub(crate) const CHOICE_LOST: u32 = 0xA004_0003;
pub(crate) const LOST: &str = "the list has no option of exactly this name, and offhand chose \
                               none. But its app changed the list as it opened, and it no longer \
                               shows what it showed before: look at what it shows now";
const BOXED: &str = "a box of its app came up before an option was chosen, and nothing was chosen: \
                     look at the window and answer the box first";
const KEPT: &str = "the app did not leave the tab it shows, as when something on it is to be \
                    finished first; look at the window";

/// What is done in place of UI Automation's own call.
#[derive(Debug, Clone)]
pub(crate) enum Classic {
    /// Turn the tab control to the tab at this place.
    Tab(Control, usize),
    /// Select the item at this place of the list box, by a click or not.
    Item(Control, usize, bool),
    /// Choose the option at this place of the combo box, which has this
    /// name, and close its list or not.
    Option(Control, usize, HSTRING, bool),
    /// Choose the option of this name of the combo box, whose list may be
    /// opened to look for it there or not. In one that can be typed in, a
    /// name that no option has is `Text`.
    Named(Control, HSTRING, bool, Turn),
    /// UI Automation sets the text, and the combo box's app is told.
    Text(Control),
    /// UI Automation selects the item, and its control tells the app.
    Row,
    /// Press what Windows Forms draws by the messages of a click.
    Click(forms::Click),
}

impl Classic {
    /// Does it. `uia` is the call UI Automation has for it.
    pub(crate) fn act(self, uia: impl FnOnce() -> Result<()>) -> Result<()> {
        match self {
            Self::Tab(tabs, index) => tabs.turn(index),
            Self::Item(list, index, click) => list.pick(index, click),
            Self::Option(combo, index, name, closes) => combo.choose(index, &name, closes),
            Self::Named(combo, name, opens, turn) => {
                let none = |code: u32| Err(Error::from_hresult(HRESULT(code as i32)));
                if combo.choose_named(&name, &turn)? {
                    Ok(())
                } else if !combo.fixed() {
                    turn.begin()?;
                    Self::Text(combo).act(uia)
                } else if name.is_empty() || combo.is_open()? {
                    // No option is looked for by an empty name (`seek`).
                    none(NO_SUCH_OPTION)
                } else if !opens {
                    none(NOT_OPENED)
                } else if combo.choose_opened(&name, &turn)? {
                    Ok(())
                } else {
                    none(NO_SUCH_OPTION)
                }
            }
            Self::Text(combo) => {
                uia()?;
                combo.tell(CBN_EDITUPDATE)?;
                combo.tell(CBN_EDITCHANGE)
            }
            Self::Row => uia(),
            Self::Click(click) => click.run(),
        }
    }

    /// Fails when the app kept the tab it showed. One that shows a box in
    /// front of `window` has yet to say, and one whose tabs are gone took it.
    /// Fails too when a box ended the wait before an option was chosen, and
    /// none is chosen then.
    fn taken(&self, window: HWND) -> result::Result<(), Failed> {
        match self {
            Self::Tab(tabs, index)
                if !tabs.shows(*index).unwrap_or(true) && !until_modal::modal(window) =>
            {
                Err(unsupported(KEPT))
            }
            Self::Named(.., turn) if turn.give_up() => Err(unsupported(BOXED)),
            Self::Tab(..)
            | Self::Item(..)
            | Self::Option(..)
            | Self::Named(..)
            | Self::Text(_)
            | Self::Row
            | Self::Click(_) => Ok(()),
        }
    }
}

/// Does what `classic` is, or `uia` on `pattern` without one, and waits for
/// it as `until_modal::run` does: for `most` when the call is UI Automation's
/// alone, and for three times that when two messages follow it (`Text`).
/// Each message of a control has its own time, and where their number is not
/// known beforehand that is the only limit: `uia` in `Named` then has the
/// time UI Automation gives it, after messages that its app answered.
pub(crate) fn run<T: until_modal::Pattern + 'static>(
    classic: Option<Classic>,
    (window, most): until_modal::App,
    pattern: T,
    uia: impl FnOnce(&T) -> Result<()> + Send + 'static,
) -> result::Result<(), Failed> {
    let done = classic.clone();
    let most = most.and_then(|most| match &classic {
        None | Some(Classic::Row) => Some(most),
        Some(Classic::Text(_)) => Some(3 * most),
        Some(
            Classic::Tab(..)
            | Classic::Item(..)
            | Classic::Option(..)
            | Classic::Named(..)
            | Classic::Click(_),
        ) => None,
    });
    until_modal::run((window, most), pattern, move |pattern| match classic {
        Some(classic) => classic.act(|| uia(pattern)),
        None => uia(pattern),
    })?;
    done.map_or(Ok(()), |classic| classic.taken(window))
}

/// Who does an action on an item of a control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum By {
    /// UI Automation, as for any element.
    Uia,
    /// UI Automation, by its Select and never by its Invoke.
    Select,
    /// The tab control.
    Tabs,
    /// The list box.
    List,
    /// The combo box whose list it is.
    Combo,
    /// The mouse or the keyboard alone.
    Hand,
}

/// Who does it for an item with the control type `role`, in a control of
/// the kind `kind`, which has a UI Automation provider of its own or not.
pub(crate) fn by(role: UIA_CONTROLTYPE_ID, kind: Kind, own_provider: bool) -> By {
    let check = role == UIA_CheckBoxControlTypeId;
    match kind {
        // Its Select tells the app, and its Invoke answers and does nothing.
        Kind::Options if own_provider => By::Select,
        _ if own_provider => By::Uia,
        Kind::View | Kind::Tree if check => By::Hand,
        Kind::Header if role == UIA_HeaderItemControlTypeId => By::Hand,
        Kind::View if role == UIA_ListItemControlTypeId => By::Select,
        Kind::Tab if role == UIA_TabItemControlTypeId => By::Tabs,
        Kind::List if role == UIA_ListItemControlTypeId => By::List,
        Kind::Options => By::Combo,
        Kind::View | Kind::Tree | Kind::Tab | Kind::List | Kind::Combo | Kind::Header => By::Uia,
    }
}

/// What `action` on `element`, as it was just read, does in place of UI
/// Automation's call; None for one that is UI Automation's to do. Fails
/// for one that nothing but the mouse or the keyboard does. `opens` is
/// whether the list of a combo box may be opened: an open one can take the
/// mouse and the keyboard.
pub(crate) fn of(
    reader: &TreeReader,
    element: &IUIAutomationElement,
    action: &ElementAction,
    wait: Duration,
    opens: bool,
) -> result::Result<Option<Classic>, Failed> {
    let role = UIA_CONTROLTYPE_ID(cache::number(element, UIA_ControlTypePropertyId)?);
    let own = cache::number(element, UIA_NativeWindowHandlePropertyId).unwrap_or(0);
    let own = HWND(own as isize as *mut _);
    let items = [
        UIA_TabItemControlTypeId,
        UIA_ListItemControlTypeId,
        UIA_CheckBoxControlTypeId,
        UIA_HeaderItemControlTypeId,
    ];
    match action {
        ElementAction::SetValue(text) => Ok(field(Control::new(own, wait), role, text, opens)?),
        ElementAction::Press | ElementAction::Select | ElementAction::Toggle
            if own.is_invalid() && items.contains(&role) =>
        {
            item(reader, element, role, wait, action)
        }
        ElementAction::Press
        | ElementAction::Focus
        | ElementAction::Scroll { .. }
        | ElementAction::Toggle
        | ElementAction::Expand
        | ElementAction::Collapse
        | ElementAction::Select => Ok(None),
    }
}

/// `of` for an element with no window of its own.
fn item(
    reader: &TreeReader,
    element: &IUIAutomationElement,
    role: UIA_CONTROLTYPE_ID,
    wait: Duration,
    action: &ElementAction,
) -> result::Result<Option<Classic>, Failed> {
    let (_, window) = match reader.window_above(element) {
        Ok(Some(found)) => found,
        Err(error) if until_modal::timed_out(&error) => return Err(error.into()),
        Ok(None) | Err(_) => return Ok(None),
    };
    let control = Control::new(window, wait);
    let Some(kind) = control.kind()? else {
        return Ok(None);
    };
    // It waits for the window's thread, 5.7 s for one that was busy so long,
    // so it has the usual time: no answer by then is no provider of its own.
    // SAFETY: the call takes the handle by value, whatever it names.
    let ask = |window: &HWND| Ok(unsafe { UiaHasServerSideProvider(*window) }.as_bool());
    let own_provider = until_modal::asked(wait, window, ask).unwrap_or(false);
    // UI Automation numbers the items of a control it stands in for from 1.
    let place = || {
        // SAFETY: `element` is a live COM object, which is all the call needs.
        let id = unsafe { element.GetCurrentPropertyValue(UIA_LegacyIAccessibleChildIdPropertyId) };
        let id = i32::try_from(&id?).ok();
        Result::Ok(id.and_then(|id| usize::try_from(id - 1).ok()))
    };
    // As a click does, a press closes an open list of options.
    let click = matches!(action, ElementAction::Press);
    Ok(match by(role, kind, own_provider) {
        By::Uia => None,
        By::Select => Some(Classic::Row),
        // The item beside the box can still be selected.
        By::Hand if matches!(action, ElementAction::Select) => None,
        By::Hand => return Err(unsupported(HAND)),
        By::Tabs => match place()? {
            Some(index) if control.buttons() && !control.shows(index)? => {
                return Err(unsupported(BUTTON_TAB));
            }
            index => index.map(|index| Classic::Tab(control, index)),
        },
        By::List => place()?.map(|index| Classic::Item(control, index, click)),
        By::Combo => match combo_list::of(window, wait)? {
            Some(combo) => {
                let combo = Control::new(combo, wait);
                let name = cache::text(element, UIA_NamePropertyId)?.unwrap_or_default();
                place()?.map(|index| Classic::Option(combo, index, name.into(), click))
            }
            None => None,
        },
    })
}

/// `of` for a value set on the control `own`: a combo box, or the field
/// inside one.
fn field(
    own: Control,
    role: UIA_CONTROLTYPE_ID,
    text: &str,
    opens: bool,
) -> Result<Option<Classic>> {
    if role == UIA_EditControlTypeId {
        let combo = own.parent();
        return Ok((combo.kind()? == Some(Kind::Combo)).then_some(Classic::Text(combo)));
    }
    // One that its app draws, and that keeps no names, cannot be searched.
    let searched =
        role == UIA_ComboBoxControlTypeId && own.kind()? == Some(Kind::Combo) && own.names();
    Ok(searched.then(|| Classic::Named(own, HSTRING::from(text), opens, Turn::default())))
}
