//! The names of the actions of elements, which a read of a tree or of one
//! element asks for after the rest (two trips, however many elements): the
//! first asks each element that offers the Action interface how many
//! actions it has, the second asks for each one's name. The names are what
//! the toolkit calls its actions, not what `GetActions` gives, which is
//! translated into the language of the session; what is asked is the
//! element's `GetName`, and the answer is kept in lower case. What a
//! button opens (`popup`) is asked after the names, in two trips more, and
//! what a drop-down list has and offers (`combo`) in two more.

use offhand_core::error::Error;
use zbus::message::Message;

use crate::atspi::{self, Fact, Node};
use crate::bus::{Answer, Bus, read};
use crate::mapping::Facts;

/// The most actions of one element that are named. GTK 3 gives a button
/// one and a tree row three; an element that offers more is read as if it
/// offered these only, and the later ones are never done.
const MOST: i32 = 16;

/// How one trip's calls are sent and their answers read: the reader of a
/// tree and the reader of one element take an app that left differently.
pub(crate) type Trip = fn(&mut Bus, &[Message]) -> Result<Vec<Answer>, Error>;

/// Puts the names of its actions in the `actions` of each of `things`
/// that offers the Action interface.
pub(crate) fn fill(
    bus: &mut Bus,
    mut things: Vec<(&Node, &mut Facts)>,
    trip: Trip,
) -> Result<(), Error> {
    things.retain(|(_, facts)| facts.action);
    let mut counts = Vec::new();
    for (node, _) in &things {
        counts.push(atspi::ask(bus, node, Fact::ActionCount)?);
    }
    let (mut asked, mut whose) = (Vec::new(), Vec::new());
    for (place, answer) in trip(bus, &counts)?.iter().enumerate() {
        let count = atspi::held::<i32>(answer).unwrap_or(0).clamp(0, MOST);
        for index in 0..count {
            asked.push(atspi::action_name(bus, things[place].0, index)?);
            whose.push(place);
        }
    }
    for (place, answer) in whose.into_iter().zip(trip(bus, &asked)?) {
        // An unnamed action keeps its place, so that the numbers hold.
        let name: String = read(&answer).unwrap_or_default();
        things[place].1.actions.push(name.to_lowercase());
    }
    crate::combo::fill(bus, &mut things, trip)?;
    crate::popup::fill(bus, things, trip)
}
