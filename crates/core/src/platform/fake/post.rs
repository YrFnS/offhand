//! What the scripted desktop was handed to post to a window.

use super::FakePlatform;
use crate::error::{Error, ErrorCode};
use crate::platform::{ElementHandle, Posted, WindowHandle};

/// What `post` took, and the elements it takes no keys for.
#[derive(Debug, Default)]
pub(super) struct Posts {
    taken: Vec<(WindowHandle, Posted)>,
    drawn_by_parent: Vec<ElementHandle>,
    /// The elements a page draws, each with whether it takes the keyboard
    /// of its page when it is asked to.
    in_a_page: Vec<(ElementHandle, bool)>,
    /// Each element that was asked to take the keyboard of its page.
    asked_to_hold: Vec<ElementHandle>,
    room: Option<usize>,
}

impl Posts {
    /// What `Platform::post` answers.
    pub(super) fn take(&mut self, window: WindowHandle, what: &Posted) -> Result<(), Error> {
        let to = match what {
            Posted::Click { .. } => None,
            Posted::Text { to, .. } | Posted::Key { to, .. } => Some(*to),
        };
        if to.is_some_and(|to| self.drawn_by_parent.contains(&to)) {
            return Err(Error::new(
                ErrorCode::Unsupported,
                "the element has no window of its own to post keys to",
            ));
        }
        let in_a_page = |to| self.in_a_page.iter().find(|(element, _)| *element == to);
        if let Some(&(element, holds)) = to.and_then(in_a_page) {
            self.asked_to_hold.push(element);
            if !holds {
                return Err(Error::new(
                    ErrorCode::Refused,
                    "the element did not take the keyboard of its page",
                ));
            }
        }
        if self.room.is_some_and(|room| self.taken.len() >= room) {
            return Err(Error::new(ErrorCode::Io, "the window takes no more"));
        }
        self.taken.push((window, what.clone()));
        Ok(())
    }
}

impl FakePlatform {
    /// Everything `post` was handed and took, oldest first, each with the
    /// window it was for. The fake checks no window and no point: any
    /// point takes a click.
    pub fn posted(&self) -> &[(WindowHandle, Posted)] {
        &self.posts.taken
    }

    /// Scripts `element` as one its parent window draws, of a kind for
    /// which nothing shows where a key posted to that window goes: it has
    /// no window of its own, so `post` takes no text and no key for it.
    pub fn draw_by_parent(&mut self, element: ElementHandle) {
        self.posts.drawn_by_parent.push(element);
    }

    /// Scripts `element` as one a web page draws: it has no window of its
    /// own, and before `post` takes a text or a key for it, it is asked to
    /// take the keyboard of its page. `holds` says whether it then reads
    /// as the one that has it; when not, `post` is `refused` and takes
    /// nothing.
    pub fn draw_in_a_page(&mut self, element: ElementHandle, holds: bool) {
        self.posts.in_a_page.push((element, holds));
    }

    /// Each element `post` asked to take the keyboard of its page, oldest
    /// first: once for every text and key it was handed for one, whether
    /// or not it then took it.
    pub fn asked_to_hold(&self) -> &[ElementHandle] {
        &self.posts.asked_to_hold
    }

    /// Scripts `post` to take `posts` things in all and fail with `io`
    /// from then on.
    pub fn post_only(&mut self, posts: usize) {
        self.posts.room = Some(posts);
    }
}
