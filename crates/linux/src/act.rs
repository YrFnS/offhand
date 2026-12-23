//! One accessibility action on one element, through AT-SPI. Nothing here
//! posts input, moves the pointer or touches the clipboard: each action is
//! one call of an interface of the element's own, and which call is
//! decided by `plan`, from what the element says it is and offers right now.
//!
//! | action | call | GTK 3 elements it was seen to work on |
//! | --- | --- | --- |
//! | `Press` | `Action.DoAction` of `click` or `press`; else the toggle's; else the selection's | button, link button, menu item, check box, radio button, toggle button, switch, list row, tab |
//! | `Focus` | `Component.GrabFocus` | entry, password entry, radio button |
//! | `SetValue` | `EditableText.SetTextContents`; else `Value.CurrentValue`; on a drop-down list `Action.DoAction` of the option of that name (`combo`) | entry, password entry, spin button, scale; combo box with a menu |
//! | `Toggle` | `Action.DoAction` of `toggle`, or of `click`, `press` or `activate` where the role makes that a toggle | check box, toggle button, switch, expander (a radio button is only chosen: `Press`) |
//! | `Expand`, `Collapse` | `Action.DoAction` of `expand or contract`, or of `activate` on a toggle button, unless the element already is as asked | expander, tree row |
//! | `Select` | `Selection.ClearSelection` then `SelectChild` of the parent, with the element's index | list row, tab, tree row |
//! | `Scroll` | none: AT-SPI has no call that scrolls content | |
//!
//! Never done: a combo box, a menu bar's item and a menu button with a menu
//! open their menu with a grab of the pointer and the keyboard that nothing
//! on the bus avoids or ends, so `Press`, `Toggle`, `Expand`, `Collapse` and
//! `Select` on one are `unsupported` (`Facts::opens_menu` tells them; drive
//! mode clicks them). A `Focus` on a text field makes GTK select its text,
//! which takes the X PRIMARY selection, never CLIPBOARD; that is kept.
//! A text with a NUL is `unsupported`: a D-Bus string cannot carry one.
//!
//! GTK 3 reports a greyed element's action as done, and writes a text
//! into a greyed entry, so a disabled element is refused here, before any
//! call. `GrabFocus` makes the window active, which takes the keyboard
//! from the window that had it (seen under openbox), so `Focus` is
//! `unsupported` unless the element's window is the active one already.
//! `SetTextContents` answers done on an entry that is read-only and
//! leaves it as it was, so a read-only one is refused here too. A scale
//! or spin button keeps a number inside its range and ignores one that is
//! not a number; the next read shows what it holds. No call here reads a
//! value, a password field's or any other: `SetValue` is not checked by
//! a read of the field.
//!
//! Every call waits for its answer as long as the bus's limit and no
//! longer. An app that does not answer a call ends it with `io`, and the
//! action may or may not have happened: nothing says which.

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::ElementAction;

use crate::atspi::{ACTION, Node};
use crate::bus::{Answer, Bus, read};
use crate::combo;
use crate::gone::{APP_GONE, vanished};
use crate::mapping::Facts;
use crate::tree::{Kept, read_facts};

const ACCESSIBLE: &str = "org.a11y.atspi.Accessible";
const COMPONENT: &str = "org.a11y.atspi.Component";
const EDITABLE_TEXT: &str = "org.a11y.atspi.EditableText";
const SELECTION: &str = "org.a11y.atspi.Selection";
const VALUE: &str = "org.a11y.atspi.Value";
const PROPERTIES: &str = crate::bus::PROPERTIES;

/// The path an app gives for the parent of an element that has none.
const NO_PARENT: &str = "/org/a11y/atspi/null";

/// The names of the errors an app answers an unknown object with.
const NOT_THERE: [&str; 1] = ["org.freedesktop.DBus.Error.UnknownObject"];

/// What an action comes to on an element.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Plan {
    /// The element is as the action asks, and nothing is called.
    Already,
    /// `Action.DoAction` of the action with this number.
    Do(i32),
    /// `Component.GrabFocus`.
    Focus,
    /// `EditableText.SetTextContents`.
    Text(String),
    /// The property `Value.CurrentValue`.
    Number(f64),
    /// The option of this name: its own `Action.DoAction` of `click`.
    Option(String),
    /// The parent's `Selection`: clear it, then `SelectChild` with the
    /// element's index. The flag is whether the element reads as selected.
    Select(bool),
}

fn unsupported(why: impl Into<String>) -> Error {
    Error::new(ErrorCode::Unsupported, why)
}

/// What `action` comes to on an element that has `facts` now, in a window
/// that is the active one or not (`active`, read for `Focus` only), or
/// `unsupported` with what the element lacks.
pub(crate) fn plan(facts: &Facts, action: &ElementAction, active: bool) -> Result<Plan, Error> {
    let state = facts.state();
    if !state.enabled {
        return Err(unsupported("the element is disabled"));
    }
    let menu = matches!(
        action,
        ElementAction::Press
            | ElementAction::Toggle
            | ElementAction::Expand
            | ElementAction::Collapse
            | ElementAction::Select
    );
    if menu && facts.opens_menu() {
        return Err(unsupported(
            "the element opens a menu, and GTK 3 opens it with a grab of the mouse and the \
             keyboard that accessibility cannot avoid, so it is not pressed here; drive mode \
             clicks it",
        ));
    }
    let number = |index: usize| i32::try_from(index).expect("an action number fits 16 actions");
    match action {
        ElementAction::Press => match facts.press_action().or_else(|| facts.toggle_action()) {
            Some(index) => Ok(Plan::Do(number(index))),
            None if facts.selectable() => Ok(Plan::Select(state.selected == Some(true))),
            None => Err(unsupported(
                "the element offers no click or press action, and cannot be toggled or \
                 selected",
            )),
        },
        ElementAction::Focus if !facts.takes_focus() => Err(unsupported(
            "the element cannot take keyboard focus: it is not focusable, or offers no \
             Component interface",
        )),
        ElementAction::Focus if !active => Err(unsupported(
            "the element's window is not the active one, and taking focus would make it the \
             active window and take the keyboard; it can be done once that window is active",
        )),
        ElementAction::Focus if state.focused => Ok(Plan::Already),
        ElementAction::Focus => Ok(Plan::Focus),
        // `Message::build` writes a NUL into a string, and the receiver
        // drops the message as invalid and never answers.
        ElementAction::SetValue(text) if text.contains('\0') => Err(unsupported(
            "the text holds a NUL character, which a D-Bus string cannot carry, so it cannot \
             be set through accessibility",
        )),
        ElementAction::SetValue(name) if facts.options => Ok(Plan::Option(name.clone())),
        ElementAction::SetValue(text) if facts.writes_text() => Ok(Plan::Text(text.clone())),
        ElementAction::SetValue(text) if facts.writes_number() => {
            let number = text
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|number| number.is_finite());
            number
                .map(Plan::Number)
                .ok_or_else(|| unsupported("the element holds a number, and the text is not one"))
        }
        ElementAction::SetValue(_) => Err(unsupported(
            "the element holds no value that can be set: it is read-only, or offers no \
             EditableText or Value interface",
        )),
        ElementAction::Scroll { .. } => Err(unsupported(
            "AT-SPI has no call that scrolls an element's content, so the element cannot be \
             scrolled through accessibility",
        )),
        ElementAction::Toggle => facts.toggle_action().map_or_else(
            || {
                Err(unsupported(
                    "the element cannot be toggled: it is no check box, switch or toggle \
                     button, or offers no toggle action",
                ))
            },
            |index| Ok(Plan::Do(number(index))),
        ),
        ElementAction::Expand | ElementAction::Collapse => {
            let open = *action == ElementAction::Expand;
            let Some(index) = facts.fold_action() else {
                return Err(unsupported(
                    "the element cannot be expanded or collapsed: it is not expandable, or \
                     offers no action that does it",
                ));
            };
            // The action flips, so it is done only for the other state.
            if state.expanded == Some(open) {
                return Ok(Plan::Already);
            }
            Ok(Plan::Do(number(index)))
        }
        ElementAction::Select if !facts.selectable() => Err(unsupported(
            "the element cannot be selected: it is not selectable, or its parent offers no \
             Selection interface",
        )),
        ElementAction::Select => Ok(Plan::Select(state.selected == Some(true))),
    }
}

/// The error for what an app answered a call with, for a refusal: the
/// element or its app gone is `stale_ref`, an interface or a method it
/// lacks is `unsupported`, anything else `io`.
fn refused(answer: &Answer) -> Option<Error> {
    let refusal = answer.as_ref().err()?;
    let name = refusal.name.as_str();
    let words = &refusal.words;
    Some(if APP_GONE.contains(&name) || NOT_THERE.contains(&name) {
        vanished()
    } else if name.ends_with("UnknownMethod") || name.ends_with("UnknownInterface") {
        unsupported(format!("the element's app has no such call ({name})"))
    } else {
        Error::new(
            ErrorCode::Io,
            format!("the app refused the call: {name}: {words}"),
        )
    })
}

/// Sends `call` alone, and gives its answer. A bus that does not answer
/// within the limit is `io`, and says that the call may have been done.
fn send(bus: &mut Bus, call: zbus::message::Message) -> Result<Answer, Error> {
    let said = bus.answers(&[call]).map_err(|error| {
        error.context("the app did not answer in time, so the action may or may not have happened")
    });
    said?
        .pop()
        .ok_or_else(|| Error::new(ErrorCode::Io, "the bus gave no answer"))
}

/// The call of an interface of `node`.
fn call<B: serde::Serialize + zbus::wire::DynamicType>(
    bus: &mut Bus,
    node: &Node,
    (interface, member): (&str, &str),
    body: &B,
) -> Result<Answer, Error> {
    let message = bus.method(&node.app, &node.path, interface, member, body)?;
    send(bus, message)
}

/// Whether an answer says the app did what was asked: it answers a call
/// of these interfaces with whether it did. A refusal is its own error.
fn done(answer: &Answer) -> Result<(), Error> {
    if let Some(error) = refused(answer) {
        return Err(error);
    }
    match read::<bool>(answer) {
        Some(true) => Ok(()),
        Some(false) => Err(unsupported("the app answered that it did not do it")),
        None => Err(Error::new(
            ErrorCode::Io,
            "the app answered in a form offhand cannot read",
        )),
    }
}

/// How many children the `Selection` interface of `parent` says are selected.
fn selected_in(bus: &mut Bus, parent: &Node) -> Result<i32, Error> {
    let property = (SELECTION, "NSelectedChildren");
    let said = call(bus, parent, (PROPERTIES, "Get"), &property)?;
    if let Some(error) = refused(&said) {
        return Err(error);
    }
    crate::atspi::held(&said).ok_or_else(|| unsupported("the parent does not say what is selected"))
}

/// Makes the element `node` the only selected child of its parent, which
/// is asked of the app now, with the element's number among its children.
/// `SelectChild` adds to the selection in a list of multiple mode, so the
/// selection is cleared first; a group that is never empty, as a
/// notebook's tabs are, answers false to that and replaces on select. An
/// element that reads as `selected` and is the only one costs no call.
///
/// Two calls can half do it: when the clear is done and the select is not,
/// the group is left with nothing selected, and the error says so; and a
/// group that keeps others selected after both is `unsupported`, naming
/// that the element was selected and the others stay.
fn select(bus: &mut Bus, node: &Node, selected: bool) -> Result<(), Error> {
    let property = (ACCESSIBLE, "Parent");
    let parent = call(bus, node, (PROPERTIES, "Get"), &property)?;
    if let Some(error) = refused(&parent) {
        return Err(error);
    }
    let parent: Option<(String, zbus::wire::OwnedObjectPath)> = crate::atspi::held(&parent);
    let Some((app, path)) = parent.filter(|(_, path)| path.as_str() != NO_PARENT) else {
        return Err(unsupported(
            "the element has no parent that could select it",
        ));
    };
    let index = call(bus, node, (ACCESSIBLE, "GetIndexInParent"), &())?;
    if let Some(error) = refused(&index) {
        return Err(error);
    }
    let Some(index) = read::<i32>(&index).filter(|index| *index >= 0) else {
        return Err(unsupported(
            "the element is no child of its parent, as the app tells it",
        ));
    };
    let parent = Node {
        app,
        path: path.as_str().to_owned(),
    };
    let before = selected_in(bus, &parent)?;
    if selected && before == 1 {
        return Ok(());
    }
    let cleared = call(bus, &parent, (SELECTION, "ClearSelection"), &())?;
    if let Some(error) = refused(&cleared) {
        return Err(error);
    }
    let emptied = read::<bool>(&cleared) == Some(true) && before > 0;
    done(&call(bus, &parent, (SELECTION, "SelectChild"), &index)?).map_err(|error| {
        if emptied {
            error.context(
                "the other selected children were deselected, and this one was not selected",
            )
        } else {
            error
        }
    })?;
    match selected_in(bus, &parent)? {
        1 => Ok(()),
        now => Err(unsupported(format!(
            "the element was selected, but {} others stay selected: the group keeps more than one",
            now - 1
        ))),
    }
}

/// Chooses the option of the drop-down list `list` called `name`, and is
/// done only when the list then has it.
fn choose(bus: &mut Bus, list: &Kept, name: &str) -> Result<(), Error> {
    let option = Kept {
        node: combo::option(bus, &list.node, name)?,
        password: false,
        parent_selects: false,
    };
    let facts = read_facts(bus, &option)?;
    let Plan::Do(index) = plan(&facts, &ElementAction::Press, false)? else {
        return Err(unsupported("the option of this name takes no click"));
    };
    // A GTK list of 3000 options gave no answer for 3 s after the click.
    let unsure = |error: Error| {
        error.context("the option was sent a click, and may be chosen: observe the window again")
    };
    done(&call(bus, &option.node, (ACTION, "DoAction"), &index).map_err(unsure)?)?;
    if read_facts(bus, list).map_err(unsure)?.option.as_deref() == Some(name) {
        return Ok(());
    }
    Err(unsupported(
        "the option was clicked, and the list does not have it now; observe the window again",
    ))
}

/// Performs `action` on the element `kept` stands for, as the app says it
/// is now. `active` is whether its window is the active one, and is read
/// for `Focus` only. `stale_ref` when the element is gone (the app has
/// left the bus, knows no such object, or answers with no state at all).
pub(crate) fn perform(
    bus: &mut Bus,
    kept: &Kept,
    action: &ElementAction,
    active: bool,
) -> Result<(), Error> {
    let facts = read_facts(bus, kept)?;
    let node = &kept.node;
    match plan(&facts, action, active)? {
        Plan::Already => Ok(()),
        Plan::Do(index) => done(&call(bus, node, (ACTION, "DoAction"), &index)?),
        Plan::Option(name) => choose(bus, kept, &name),
        Plan::Focus => done(&call(bus, node, (COMPONENT, "GrabFocus"), &())?),
        Plan::Text(text) => done(&call(bus, node, (EDITABLE_TEXT, "SetTextContents"), &text)?),
        Plan::Number(number) => {
            let value = zbus::Variant::from(number);
            let said = call(
                bus,
                node,
                (PROPERTIES, "Set"),
                &(VALUE, "CurrentValue", value),
            )?;
            refused(&said).map_or(Ok(()), Err)
        }
        Plan::Select(selected) => select(bus, node, selected),
    }
}
