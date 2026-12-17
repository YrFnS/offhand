//! A numbered list of one window's elements, built from a platform's tree.

use super::element::Element;
use crate::platform::{ElementHandle, RawElement};

/// One window's elements in tree order, with the handle behind each id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    elements: Vec<Element>,
    /// `handles[i]` belongs to `elements[i]`.
    handles: Vec<ElementHandle>,
}

impl Snapshot {
    /// Numbers `root` and everything below it from 1, parents before
    /// children, and drops the value of every password field.
    pub fn from_tree(root: RawElement) -> Self {
        let mut elements = Vec::new();
        let mut handles = Vec::new();
        let mut pending = vec![(root, 0)];
        while let Some((node, depth)) = pending.pop() {
            let id = u32::try_from(elements.len() + 1)
                .expect("a tree held in memory has fewer than four billion elements");
            handles.push(node.handle);
            elements.push(Element {
                id,
                depth,
                role: node.role,
                name: node.name,
                // A platform crate cannot leak a password: it is dropped here.
                value: node.value.filter(|_| !node.state.password),
                state: node.state,
                bounds: node.bounds,
                capabilities: node.capabilities,
            });
            // Reversed, so the first child is popped first.
            pending.extend(
                node.children
                    .into_iter()
                    .rev()
                    .map(|child| (child, depth + 1)),
            );
        }
        Self { elements, handles }
    }

    /// Every element, in id order.
    pub fn elements(&self) -> &[Element] {
        &self.elements
    }

    /// The element a command names as `#id`.
    pub fn element(&self, id: u32) -> Option<&Element> {
        self.elements.get(index(id)?)
    }

    /// The handle the platform acts on for `#id`.
    pub fn handle(&self, id: u32) -> Option<ElementHandle> {
        self.handles.get(index(id)?).copied()
    }
}

fn index(id: u32) -> Option<usize> {
    usize::try_from(id).ok()?.checked_sub(1)
}
