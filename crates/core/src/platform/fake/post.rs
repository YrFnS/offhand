//! What the scripted desktop was handed to post to a window.

use super::FakePlatform;
use crate::error::{Error, ErrorCode};
use crate::platform::{ElementHandle, Posted, WindowHandle};

/// What `post` took, and the elements it takes no keys for.
#[derive(Debug, Default)]
pub(super) struct Posts {
    taken: Vec<(WindowHandle, Posted)>,
    drawn_by_parent: Vec<ElementHandle>,
    /// The elements a page draws, each with how many times it takes the
    /// keyboard of its page when it is asked to, and its page's address.
    in_a_page: Vec<(ElementHandle, usize, String)>,
    /// Each element that was asked to take the keyboard of its page.
    asked_to_hold: Vec<ElementHandle>,
    room: Option<usize>,
}

impl Posts {
    /// What `Platform::post` answers.
    pub(super) fn take(&mut self, window: WindowHandle, what: &Posted) -> Result<(), Error> {
        let to = match what {
            Posted::Click { .. } | Posted::Wheel { .. } | Posted::Drag { .. } => None,
            Posted::Text { to, .. } | Posted::Key { to, .. } => Some(*to),
        };
        if to.is_some_and(|to| self.drawn_by_parent.contains(&to)) {
            return Err(Error::new(
                ErrorCode::Unsupported,
                "the element has no window of its own to post keys to",
            ));
        }
        if let Some(element) = to.filter(|to| self.page(*to).is_some()) {
            self.asked_to_hold.push(element);
            let asked = |asked: &&ElementHandle| **asked == element;
            let asked = self.asked_to_hold.iter().filter(asked).count();
            let holds =
                |(of, holds, _): &(ElementHandle, usize, String)| *of == element && asked <= *holds;
            if !self.in_a_page.iter().any(holds) {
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

    /// What `Platform::page` answers.
    pub(super) fn page(&self, of: ElementHandle) -> Option<String> {
        let drawn = |(element, ..): &&(ElementHandle, usize, String)| *element == of;
        let found = self.in_a_page.iter().find(drawn);
        found.map(|(.., address)| address.clone())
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
        let asks = if holds { usize::MAX } else { 0 };
        self.draw_in_a_page_at(element, asks, "https://example.com/form");
    }

    /// As `draw_in_a_page`, for an element of the page at `address`, as
    /// `Platform::page` then says, which takes the keyboard of its page
    /// the first `asks` times it is asked and never after. What was
    /// scripted for the element before is forgotten.
    pub fn draw_in_a_page_at(&mut self, element: ElementHandle, asks: usize, address: &str) {
        self.posts.in_a_page.retain(|(of, ..)| *of != element);
        let page = (element, asks, address.to_owned());
        self.posts.in_a_page.push(page);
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
