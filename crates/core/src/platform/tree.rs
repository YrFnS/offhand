//! The element tree a platform reports, before core numbers it.

use std::hash::{DefaultHasher, Hash, Hasher};

use crate::perception::{Bounds, Capabilities, Role, State};
use crate::safety::takes_card_details;

/// A platform's own name for one element. Core never looks inside it. It
/// stays valid until the next snapshot of the element's window, and no two
/// live elements share one, across every window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElementHandle(pub u64);

/// One element as the OS describes it, with the elements inside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawElement {
    pub handle: ElementHandle,
    /// What the OS tells this element from another by, the same in every
    /// snapshot. Equal ones may still be two elements, as when an app
    /// numbers its rows by their places. None where the OS gives none.
    pub identity: Option<u64>,
    pub role: Role,
    pub name: String,
    pub value: Option<String>,
    pub state: State,
    pub bounds: Option<Bounds>,
    pub capabilities: Capabilities,
    /// In the order the OS lists them.
    pub children: Vec<Self>,
}

impl RawElement {
    /// The `identity` of the element that the OS names by `id`.
    pub fn identity_of(id: &impl Hash) -> u64 {
        let mut hasher = DefaultHasher::new();
        id.hash(&mut hasher);
        hasher.finish()
    }

    /// Whether the text in this element is never read: it is a password field
    /// or one for the details of a payment card.
    pub fn hides_its_text(&self) -> bool {
        self.state.password || takes_card_details(self.role, &self.name, self.capabilities)
    }

    /// An enabled element with no identity, value, bounds, capabilities or
    /// children.
    pub fn new(handle: ElementHandle, role: Role, name: impl Into<String>) -> Self {
        Self {
            handle,
            identity: None,
            role,
            name: name.into(),
            value: None,
            state: State::default(),
            bounds: None,
            capabilities: Capabilities::default(),
            children: Vec::new(),
        }
    }
}
