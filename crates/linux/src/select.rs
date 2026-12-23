//! Making an element the one selected child of its group, through the
//! group's `Selection` interface.

use std::thread::sleep;

use offhand_core::error::{Error, ErrorCode};

use crate::act::{LOOKS, PAUSE, call, done, refused, unsupported};
use crate::atspi::{ACTION, Node};
use crate::bus::{Bus, PROPERTIES, read};
use crate::tree::{Kept, read_facts};

const ACCESSIBLE: &str = "org.a11y.atspi.Accessible";
const SELECTION: &str = "org.a11y.atspi.Selection";

/// The path an app gives for the parent of an element that has none.
const NO_PARENT: &str = "/org/a11y/atspi/null";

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
///
/// Chromium does it for the lists of a page and answers false for its tabs
/// and the options of a drop-down list: there the element's `own` click
/// selects it. It answers before the page has done either, and does so for
/// a page that takes no notice, so the element is asked until it reads as
/// selected. One that is gone by then was in a list that closed on it.
pub(crate) fn select(
    bus: &mut Bus,
    kept: &Kept,
    selected: bool,
    own: Option<i32>,
) -> Result<(), Error> {
    let node = &kept.node;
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
    let mut said = call(bus, &parent, (SELECTION, "SelectChild"), &index)?;
    if let (Some(false), Some(own)) = (read::<bool>(&said), own) {
        said = call(bus, node, (ACTION, "DoAction"), &own)?;
    }
    done(&said).map_err(|error| {
        if emptied {
            error.context(
                "the other selected children were deselected, and this one was not selected",
            )
        } else {
            error
        }
    })?;
    let (mut has, mut now) = (false, 0);
    for look in 0..LOOKS {
        if look > 0 {
            sleep(PAUSE);
        }
        has = match read_facts(bus, kept) {
            Err(error) if error.code == ErrorCode::StaleRef => return Ok(()),
            facts => facts?.state().selected == Some(true),
        };
        now = selected_in(bus, &parent)?;
        if has && now == 1 {
            return Ok(());
        }
    }
    if !has {
        return Err(unsupported(
            "the app answered that it selected the element, and the element does not read as \
             selected; observe the window again",
        ));
    }
    Err(unsupported(format!(
        "the element was selected, but {} others stay selected: the group keeps more than one",
        now - 1
    )))
}
