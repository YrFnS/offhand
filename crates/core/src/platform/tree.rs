//! The element tree a platform reports, before core numbers it.

use crate::perception::{Bounds, Capabilities, Role, State};

/// A platform's own name for one element. Core never looks inside it. It
/// stays valid until the next snapshot of the element's window, and no two
/// live elements share one, across every window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElementHandle(pub u64);

/// One element as the OS describes it, with the elements inside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawElement {
    pub handle: ElementHandle,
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
    /// An enabled element with no value, bounds, capabilities or children.
    pub fn new(handle: ElementHandle, role: Role, name: impl Into<String>) -> Self {
        Self {
            handle,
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
