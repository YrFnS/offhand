//! A numbered list of one window's elements, built from a platform's tree.

use std::collections::HashSet;

use super::element::Element;
use super::owned::Layer;
use super::role::Role;
use crate::platform::{ElementHandle, RawElement};
use crate::safety::{called_password, only_a_number, takes_card_details};

/// One window's elements in tree order, with the handle behind each id.
/// The elements of the windows it owns come before its own (see `owned`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub(super) elements: Vec<Element>,
    /// `handles[i]` belongs to `elements[i]`.
    pub(super) handles: Vec<ElementHandle>,
    /// `identities[i]` too, see `RawElement::identity`.
    pub(super) identities: Vec<Option<u64>>,
    /// The windows it owns that were read with it, in the order of their
    /// elements. Empty for a window that owns none.
    pub(super) layers: Vec<Layer>,
}

impl Element {
    /// `node` as a snapshot lists it, under `id` at `depth`. A platform
    /// crate cannot leak a password or the details of a payment card: they
    /// are dropped here. That a card's field is empty is kept, so a caller
    /// can tell that it is still to be filled. A field that is called a
    /// password is one, whatever its app marks it as.
    pub(crate) fn read(id: u32, depth: u32, mut node: RawElement) -> Self {
        node.state.password |= called_password(node.role, &node.name, node.capabilities);
        let card = takes_card_details(node.role, &node.name, node.capabilities);
        let shown = |value: &String| !node.state.password && (!card || value.is_empty());
        Self {
            id,
            depth,
            role: node.role,
            name: node.name,
            value: node.value.filter(shown),
            state: node.state,
            bounds: node.bounds,
            capabilities: node.capabilities,
        }
    }
}

impl Snapshot {
    /// Numbers `root` and everything below it from 1, parents before
    /// children, without the values `Element::read` drops, and without what
    /// some toolkits list inside a field for a password or a payment card:
    /// its text as an element, or a field of its own with the value.
    pub fn from_tree(root: RawElement) -> Self {
        let mut snapshot = Self {
            elements: Vec::new(),
            handles: Vec::new(),
            identities: Vec::new(),
            layers: Vec::new(),
        };
        snapshot.number(root);
        snapshot
    }

    /// Numbers `root` and everything below it, on from the last element
    /// numbered. Its root is at depth 0, whatever came before it.
    pub(super) fn number(&mut self, root: RawElement) {
        // With each element, the role of the secret field it is inside.
        let mut pending = vec![(root, 0, None)];
        while let Some((mut node, depth, within)) = pending.pop() {
            let id = u32::try_from(self.elements.len() + 1)
                .expect("a tree held in memory has fewer than four billion elements");
            let children = std::mem::take(&mut node.children);
            if within.is_some() {
                node.value = node.value.filter(String::is_empty);
                if only_a_number(&node.name) {
                    node.name.clear();
                }
            }
            let card = takes_card_details(node.role, &node.name, node.capabilities);
            self.handles.push(node.handle);
            self.identities.push(node.identity);
            let element = Element::read(id, depth, node);
            let within = within.or((card || element.state.password).then_some(element.role));
            self.elements.push(element);
            // What is no field by its role may hold a message as well.
            let field = within.is_some_and(|role| !matches!(role, Role::Other | Role::Table));
            let listed = |child: &RawElement| !field || !child.role.is_read();
            // Reversed, so the first child is popped first.
            let children = children.into_iter().rev().filter(listed);
            pending.extend(children.map(|child| (child, depth + 1, within)));
        }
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

    /// What the OS tells `#id` from another element by, if it does.
    pub(crate) fn identity(&self, id: u32) -> Option<u64> {
        *self.identities.get(index(id)?)?
    }

    /// Whether `other` lists elements of the same roles, names and values, in
    /// the same order.
    pub(crate) fn says_as(&self, other: &Self) -> bool {
        let says = |element: &Element| (element.role, element.name.clone(), element.value.clone());
        (self.elements.iter().map(says)).eq(other.elements.iter().map(says))
    }

    /// Whether the OS says of every element that it is the one `other` has in
    /// its place, so that a handle of `other` still names it.
    pub(crate) fn same_elements(&self, other: &Self) -> bool {
        self.identities == other.identities && self.identities.iter().all(Option::is_some)
    }

    /// Whether the OS says that an element with others of its role and name
    /// is another one than `before`, which lists the same, has in its place.
    /// Two of them may have changed places, and nothing they list shows it.
    /// An only one that is another is the same to a caller: an app builds
    /// its controls anew.
    pub(crate) fn changed_places(&self, before: &Self) -> bool {
        let ids = self.identities.iter().zip(&before.identities);
        let told_apart: HashSet<_> = (self.elements.iter().zip(ids))
            .filter(|(_, ids)| matches!(ids, (Some(now), Some(was)) if now != was))
            .map(|(element, _)| named(element))
            .collect();
        let mut seen = HashSet::new();
        (self.elements.iter().map(named))
            .filter(|name| told_apart.contains(name))
            .any(|name| !seen.insert(name))
    }
}

/// What tells an element from another to a caller, without its number.
fn named(element: &Element) -> (&str, &str) {
    (element.role.word(), &element.name)
}

fn index(id: u32) -> Option<usize> {
    usize::try_from(id).ok()?.checked_sub(1)
}
