//! What the scripted desktop was handed to post to a window.

use super::FakePlatform;
use crate::error::{Error, ErrorCode};
use crate::platform::{ElementHandle, Posted, WindowHandle};

/// What `post` took, and the elements it takes no keys for.
#[derive(Debug, Default)]
pub(super) struct Posts {
    taken: Vec<(WindowHandle, Posted)>,
    drawn_by_parent: Vec<ElementHandle>,
    room: Option<usize>,
}

impl Posts {
    /// What `Platform::post` answers.
    pub(super) fn take(&mut self, window: WindowHandle, what: &Posted) -> Result<(), Error> {
        let to = match what {
            Posted::Click { .. } => None,
            Posted::Text { to, .. } | Posted::Key { to, .. } => Some(to),
        };
        if to.is_some_and(|to| self.drawn_by_parent.contains(to)) {
            return Err(Error::new(
                ErrorCode::Unsupported,
                "the element has no window of its own to post keys to",
            ));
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

    /// Scripts `element` as one its parent window draws: it has no window
    /// of its own, so `post` takes no text and no key for it.
    pub fn draw_by_parent(&mut self, element: ElementHandle) {
        self.posts.drawn_by_parent.push(element);
    }

    /// Scripts `post` to take `posts` things in all and fail with `io`
    /// from then on.
    pub fn post_only(&mut self, posts: usize) {
        self.posts.room = Some(posts);
    }
}
