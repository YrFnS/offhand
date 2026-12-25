//! What the scripted desktop says of a screen point: whether a window
//! shows there, which element of a window is there, and where the
//! pointer is.

use super::{FakePlatform, Received};
use crate::error::{Error, ErrorCode};
use crate::perception::{Bounds, Role};
use crate::platform::{InputEvent, RawElement, Window, WindowHandle};

/// The first element at or below `node`, in tree order, that `wanted` says
/// yes to.
pub(super) fn find<'a>(
    node: &'a RawElement,
    wanted: &dyn Fn(&RawElement) -> bool,
) -> Option<&'a RawElement> {
    if wanted(node) {
        return Some(node);
    }
    node.children.iter().find_map(|child| find(child, wanted))
}

pub(super) fn without_children(node: &RawElement) -> RawElement {
    RawElement {
        children: Vec::new(),
        ..node.clone()
    }
}

impl FakePlatform {
    pub(super) fn tree(&self, window: WindowHandle) -> Result<&RawElement, Error> {
        self.scripted
            .iter()
            .find(|(scripted, _)| scripted.handle == window)
            .map(|(_, tree)| tree)
            .ok_or_else(|| {
                Error::new(
                    ErrorCode::StaleRef,
                    format!("no window has the handle {}", window.0),
                )
            })
    }

    /// Makes this a desktop that can say which window shows at a point, as
    /// a new fake cannot: a scripted window shows at each point of its
    /// rectangle that none of `covers` holds. Each of them is a window that
    /// is not listed and stays on top.
    pub fn set_covers(&mut self, covers: &[Bounds]) {
        self.covers = Some(covers.to_vec());
    }

    /// Scripts whether the person is shown the agent's own desktop from
    /// now on, which is what `shown_to_person` answers. It is not one of
    /// the calls `fail_next` and `fail_after` count.
    pub const fn set_shown(&mut self, shown: bool) {
        self.shown = shown;
        self.shown_left = None;
    }

    /// Scripts a watch window that is lost: the person is shown the
    /// desktop for the next `asks` answers of `shown_to_person`, and not
    /// after them.
    pub const fn lose_shown_after(&mut self, asks: usize) {
        self.shown = true;
        self.shown_left = Some(asks);
    }

    /// How often `shown_to_person` was asked.
    pub const fn shown_asked(&self) -> usize {
        self.shown_asked
    }

    /// What `Platform::shown_to_person` answers.
    pub(super) const fn shown_now(&mut self) -> bool {
        self.shown_asked += 1;
        match self.shown_left {
            Some(0) => self.shown = false,
            Some(left) => self.shown_left = Some(left - 1),
            None => {}
        }
        self.shown
    }

    /// True when one of the windows `set_covers` scripted holds the point.
    fn covered(&self, x: i32, y: i32) -> bool {
        let covers = self.covers.iter().flatten();
        covers.into_iter().any(|cover| cover.holds(x, y))
    }

    fn listed(&self, window: WindowHandle) -> Result<&Window, Error> {
        let listed = self.scripted.iter().find(|(w, _)| w.handle == window);
        listed.map(|(listed, _)| listed).ok_or_else(|| {
            Error::new(
                ErrorCode::StaleRef,
                format!("no window has the handle {}", window.0),
            )
        })
    }

    /// What `Platform::shows_at` answers.
    pub(super) fn shows(&mut self, window: WindowHandle, x: i32, y: i32) -> Result<bool, Error> {
        self.injected_failure()?;
        if self.covers.is_none() {
            return Err(Error::new(
                ErrorCode::Unsupported,
                "this desktop cannot say which window shows at a point",
            ));
        }
        Ok(self.listed(window)?.bounds.holds(x, y) && !self.covered(x, y))
    }

    /// What `Platform::pointer` answers: where the last pointer move this
    /// desktop took left the pointer. Before any, it cannot say, as a
    /// platform that reads no pointer cannot.
    pub(super) fn pointer_at(&mut self) -> Result<(i32, i32), Error> {
        self.injected_failure()?;
        let moved = self
            .received
            .iter()
            .rev()
            .find_map(|received| match received {
                Received::Input(InputEvent::PointerMove { x, y }) => Some((*x, *y)),
                Received::Input(_) | Received::Action(..) => None,
            });
        moved.ok_or_else(|| {
            Error::new(
                ErrorCode::Unsupported,
                "this desktop has taken no pointer move, so it cannot say where the pointer is",
            )
        })
    }

    /// What `Platform::element_at` answers: the last element of the
    /// window's scripted tree, in tree order, whose place on screen holds
    /// the point, so an element comes before the window it is inside.
    /// None where a window scripted with `set_covers` is on top.
    pub(super) fn under(
        &self,
        window: WindowHandle,
        x: i32,
        y: i32,
    ) -> Result<Option<RawElement>, Error> {
        let tree = self.tree(window)?;
        if self.covered(x, y) {
            return Ok(None);
        }
        Ok(last_at(tree, x, y).map(without_children))
    }
}

/// The last element at or below `node`, in tree order, whose place on
/// screen holds the point. A text field stands for its text.
fn last_at(node: &RawElement, x: i32, y: i32) -> Option<&RawElement> {
    let held = |node: &&RawElement| node.bounds.is_some_and(|bounds| bounds.holds(x, y));
    let below = node.children.iter().rev();
    let own = |found: &RawElement| node.children.iter().any(|child| std::ptr::eq(child, found));
    let in_a_field =
        |found: &RawElement| node.role == Role::TextField && found.role == Role::Text && own(found);
    below
        .into_iter()
        .find_map(|child| last_at(child, x, y))
        .filter(|found| !in_a_field(found))
        .or_else(|| Some(node).filter(held))
}
