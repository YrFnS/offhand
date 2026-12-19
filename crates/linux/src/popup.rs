//! Which buttons open a menu. GTK 3 lists a menu button's menu as a child
//! of the button, and a plain button, a toggle button, an expander and a
//! menu button with a popover have none, so the children's roles say it
//! (what `Facts::opens_menu` holds). Two trips, however many buttons: the
//! children of each, then the role of each child (at most `CHILDREN` of
//! each button).

use offhand_core::error::Error;

use crate::action_names::Trip;
use crate::atspi::{self, Fact, Node, nodes};
use crate::bus::read;
use crate::mapping::Facts;

/// The most children of one button that are looked at.
const CHILDREN: usize = 8;

/// Sets `menu_child` of each of `things` that may hold a menu.
pub(crate) fn fill(
    bus: &mut crate::bus::Bus,
    mut things: Vec<(&Node, &mut Facts)>,
    trip: Trip,
) -> Result<(), Error> {
    things.retain(|(_, facts)| facts.may_hold_menu());
    let mut asked = Vec::new();
    for (node, _) in &things {
        asked.push(atspi::ask(bus, node, Fact::Children)?);
    }
    let (mut roles, mut whose) = (Vec::new(), Vec::new());
    for (place, answer) in trip(bus, &asked)?.iter().enumerate() {
        for child in nodes(answer).iter().take(CHILDREN) {
            roles.push(atspi::ask(bus, child, Fact::Role)?);
            whose.push(place);
        }
    }
    for (place, answer) in whose.into_iter().zip(trip(bus, &roles)?) {
        let menu = read::<u32>(&answer).is_some_and(Facts::is_menu);
        things[place].1.menu_child |= menu;
    }
    Ok(())
}
