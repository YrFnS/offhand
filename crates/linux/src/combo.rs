//! Drop-down lists: which option one has, and the choice of another. A
//! GTK 3 combo box lists a menu below it, open or not, whose items are its
//! options, and its Selection interface names the one it has. A list whose
//! popup is no menu (GTK's `appears-as-list` style, whose Selection names
//! the wrong row), or has no items before it is opened (LibreOffice), has
//! no options here: it is read without a value and cannot be set.
//!
//! An option is chosen by its own `click`, which the closed list takes
//! with no menu opened and so with no grab. The list's `SelectChild` does
//! it too, but by a number, which counts the lines between options.

use offhand_core::error::{Error, ErrorCode};

use crate::action_names::Trip;
use crate::atspi::{self, Fact, Node, held, nodes, object};
use crate::bus::{Bus, read};
use crate::gone::alone;
use crate::mapping::{COMBO_BOX, Facts, MENU_ITEM};

/// The most children of one drop-down list that are looked at: a menu,
/// and the field of one that can be typed into.
const CHILDREN: usize = 8;

fn unsupported(why: &str) -> Error {
    Error::new(ErrorCode::Unsupported, why)
}

/// Whether an element is a list `fill` asks about.
fn drops_down(facts: &Facts) -> bool {
    facts.role == COMBO_BOX && facts.selection && !facts.password()
}

/// Whether an item of this role in a list's menu is an option: not a line
/// between two, nor a menu of further options.
fn is_option(role: u32) -> bool {
    role == MENU_ITEM
}

/// Sets `options` and `option` of each drop-down list among `things`, in
/// three trips, however many lists; none when there is no list.
pub(crate) fn fill(
    bus: &mut Bus,
    things: &mut [(&Node, &mut Facts)],
    trip: Trip,
) -> Result<(), Error> {
    let lists = things.iter_mut().filter(|(_, facts)| drops_down(facts));
    let mut lists: Vec<_> = lists.collect();
    let mut asked = Vec::new();
    for (node, _) in &lists {
        asked.push(atspi::ask(bus, node, Fact::Children)?);
        asked.push(atspi::selected_child(bus, node)?);
    }
    // Each list's children, and after them the option it has.
    let (mut asked_of, mut whose) = (Vec::new(), Vec::new());
    for (place, said) in trip(bus, &asked)?.chunks(2).enumerate() {
        let below = nodes(&said[0]).into_iter().take(CHILDREN);
        whose.extend(below.map(|child| (place, child, false)));
        whose.extend(object(&said[1], false).map(|child| (place, child, true)));
    }
    for (_, child, _) in &whose {
        for fact in [Fact::Role, Fact::ChildCount, Fact::Name] {
            asked_of.push(atspi::ask(bus, child, fact)?);
        }
    }
    let said = trip(bus, &asked_of)?;
    for ((place, _, chosen), said) in whose.into_iter().zip(said.chunks(3)) {
        let role = read::<u32>(&said[0]).unwrap_or(0);
        let facts = &mut lists[place].1;
        if chosen && is_option(role) {
            facts.option = held(&said[2]);
        } else if !chosen && Facts::is_menu(role) {
            facts.options |= held::<i32>(&said[1]).is_some_and(|count| count > 0);
        }
    }
    Ok(())
}

/// The options of `list` called `name`, letter for letter.
pub(crate) fn called(bus: &mut Bus, list: &Node, name: &str) -> Result<Vec<Node>, Error> {
    let below = atspi::ask(bus, list, Fact::Children)?;
    let below: Vec<Node> = alone(bus, &[below])?.iter().flat_map(nodes).collect();
    let mut asked = Vec::new();
    for child in below.iter().take(CHILDREN) {
        asked.push(atspi::ask(bus, child, Fact::Role)?);
        asked.push(atspi::ask(bus, child, Fact::Children)?);
    }
    let said = alone(bus, &asked)?;
    let menus = said
        .chunks(2)
        .filter(|said| read::<u32>(&said[0]).is_some_and(Facts::is_menu));
    let options: Vec<Node> = menus.flat_map(|said| nodes(&said[1])).collect();
    let mut asked = Vec::new();
    for option in &options {
        asked.push(atspi::ask(bus, option, Fact::Role)?);
        asked.push(atspi::ask(bus, option, Fact::Name)?);
    }
    let said = alone(bus, &asked)?;
    let named = options.into_iter().zip(said.chunks(2)).filter(|(_, said)| {
        read::<u32>(&said[0]).is_some_and(is_option)
            && held::<String>(&said[1]).is_some_and(|its| its == name)
    });
    Ok(named.map(|(option, _)| option).collect())
}

/// The one option of `list` called `name`.
pub(crate) fn option(bus: &mut Bus, list: &Node, name: &str) -> Result<Node, Error> {
    let mut called = called(bus, list, name)?;
    match (called.pop(), called.is_empty()) {
        (Some(option), true) => Ok(option),
        (Some(_), false) => Err(unsupported(
            "the list has several options of exactly this name, and nothing was chosen; click \
             the one that is meant",
        )),
        (None, _) => Err(unsupported(
            "the list has no option of exactly this name, and nothing was chosen; its options \
             are the menu items below it",
        )),
    }
}
