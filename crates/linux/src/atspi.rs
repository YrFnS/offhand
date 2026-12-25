//! The questions AT-SPI answers about one accessible object, as calls for
//! the bus. Nothing here waits: `Bus::answers` sends what these build.

use offhand_core::error::Error;
use zbus::message::Message;
use zbus::wire::OwnedObjectPath;

use crate::bus::{Answer, Bus, PROPERTIES, read};
use crate::mapping::{Facts, Held};
use crate::said::plain;

const ACCESSIBLE: &str = "org.a11y.atspi.Accessible";
pub(crate) const ACTION: &str = "org.a11y.atspi.Action";

/// The path an app gives in place of an object that is not there.
const NO_OBJECT: &str = "/org/a11y/atspi/null";

/// One accessible object: the connection of its app, and its path there.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct Node {
    pub(crate) app: String,
    pub(crate) path: String,
}

/// The object whose children are the apps that registered themselves.
pub(crate) fn registry() -> Node {
    Node {
        app: "org.a11y.atspi.Registry".to_owned(),
        path: "/org/a11y/atspi/accessible/root".to_owned(),
    }
}

/// One fact about an object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fact {
    /// Its role, a number of AT-SPI's own.
    Role,
    Name,
    /// Its states, one bit for each.
    States,
    /// The interfaces it offers, by name.
    Interfaces,
    Children,
    /// How many children it has.
    ChildCount,
    /// Its place on the screen.
    Extents,
    /// All of the text it holds.
    Text,
    /// The number it stands at.
    Value,
    /// How many actions it offers.
    ActionCount,
}

/// The call that asks `node` for `fact`.
pub(crate) fn ask(bus: &mut Bus, node: &Node, fact: Fact) -> Result<Message, Error> {
    let (app, path) = (node.app.as_str(), node.path.as_str());
    let mut accessible = |member| bus.method(app, path, ACCESSIBLE, member, &());
    match fact {
        Fact::Role => accessible("GetRole"),
        Fact::States => accessible("GetState"),
        Fact::Interfaces => accessible("GetInterfaces"),
        Fact::Children => accessible("GetChildren"),
        Fact::Name => bus.method(app, path, PROPERTIES, "Get", &(ACCESSIBLE, "Name")),
        Fact::ChildCount => bus.method(app, path, PROPERTIES, "Get", &(ACCESSIBLE, "ChildCount")),
        // 0: counted from the corner of the screen.
        Fact::Extents => bus.method(app, path, "org.a11y.atspi.Component", "GetExtents", &0_u32),
        // From the first character to the last, which -1 stands for.
        Fact::Text => {
            let whole = (0_i32, -1_i32);
            bus.method(app, path, "org.a11y.atspi.Text", "GetText", &whole)
        }
        Fact::Value => {
            let property = ("org.a11y.atspi.Value", "CurrentValue");
            bus.method(app, path, PROPERTIES, "Get", &property)
        }
        Fact::ActionCount => {
            let property = (ACTION, "NActions");
            bus.method(app, path, PROPERTIES, "Get", &property)
        }
    }
}

/// The call that asks `node` for the name of its action number `index`:
/// the toolkit's own word, such as `click`. `GetActions` gives the same
/// names translated, which differ with the language of the session.
pub(crate) fn action_name(bus: &mut Bus, node: &Node, index: i32) -> Result<Message, Error> {
    bus.method(&node.app, &node.path, ACTION, "GetName", &index)
}

/// The call that asks `node`, which offers the Component interface, for
/// the object at the screen point (`x`, `y`) among its own children.
pub(crate) fn at_point(bus: &mut Bus, node: &Node, x: i32, y: i32) -> Result<Message, Error> {
    // 0: counted from the corner of the screen.
    let body = (x, y, 0_u32);
    let component = "org.a11y.atspi.Component";
    bus.method(
        &node.app,
        &node.path,
        component,
        "GetAccessibleAtPoint",
        &body,
    )
}

/// The call that asks `node`, which offers the Selection interface, for
/// the first of its children that is selected.
pub(crate) fn selected_child(bus: &mut Bus, node: &Node) -> Result<Message, Error> {
    let selection = "org.a11y.atspi.Selection";
    bus.method(&node.app, &node.path, selection, "GetSelectedChild", &0_i32)
}

/// The call that asks `node` for its parent.
pub(crate) fn parent(bus: &mut Bus, node: &Node) -> Result<Message, Error> {
    let property = (ACCESSIBLE, "Parent");
    bus.method(&node.app, &node.path, PROPERTIES, "Get", &property)
}

/// The call that asks `page`, a web page, for its address.
pub(crate) fn page_address(bus: &mut Bus, page: &Node) -> Result<Message, Error> {
    let document = "org.a11y.atspi.Document";
    let (app, path) = (&page.app, &page.path);
    bus.method(app, path, document, "GetAttributeValue", &"DocURL")
}

/// The one object an answer names, whether it is the body of a call
/// (`at_point`, `selected_child`) or a property (`parent`). None for a refusal and for the
/// object an app gives in place of none.
pub(crate) fn object(answer: &Answer, property: bool) -> Option<Node> {
    let named: Option<(String, OwnedObjectPath)> =
        if property { held(answer) } else { read(answer) };
    let (app, path) = named?;
    (path.as_str() != NO_OBJECT).then(|| Node {
        app,
        path: path.as_str().to_owned(),
    })
}

/// The objects an answer lists, without the ones that are not there.
pub(crate) fn nodes(answer: &Answer) -> Vec<Node> {
    let listed: Vec<(String, OwnedObjectPath)> = read(answer).unwrap_or_default();
    let named = listed.into_iter().map(|(app, path)| Node {
        app,
        path: path.as_str().to_owned(),
    });
    named.filter(|node| node.path != NO_OBJECT).collect()
}

/// What a property holds, when that is a `T`.
pub(crate) fn held<T: TryFrom<zbus::OwnedVariant>>(answer: &Answer) -> Option<T> {
    T::try_from(read::<zbus::OwnedVariant>(answer)?).ok()
}

/// An object's states as one number, the state `n` in its bit `n`: AT-SPI
/// sends them as two halves, the low one first.
pub(crate) fn states(answer: &Answer) -> u64 {
    let halves: Vec<u32> = read(answer).unwrap_or_default();
    let half = |at: usize| u64::from(halves.get(at).copied().unwrap_or(0));
    half(0) | half(1) << 32
}

/// What is asked for the value of an element, when it has one that may be
/// read: never a password field's.
pub(crate) fn value_fact(facts: &Facts) -> Option<Fact> {
    match facts.held() {
        Held::Text => Some(Fact::Text),
        Held::Number => Some(Fact::Value),
        Held::Nothing => None,
    }
}

/// The value an answer to `fact` holds.
pub(crate) fn value_of(fact: Fact, answer: &Answer) -> Option<String> {
    match fact {
        Fact::Text => read(answer).map(plain),
        Fact::Value => held::<f64>(answer).map(|held| held.to_string()),
        Fact::Role
        | Fact::Name
        | Fact::States
        | Fact::Interfaces
        | Fact::Children
        | Fact::ChildCount
        | Fact::Extents
        | Fact::ActionCount => None,
    }
}
