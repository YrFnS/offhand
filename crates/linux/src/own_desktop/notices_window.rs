//! The notifications of the agent's own desktop as a window: a group for
//! each, with its text, a button for each action and one that dismisses it.
//!
//! It is listed while an app shows one, behind every other window. No X server
//! has it, so it has no place, no picture and no menu, and nothing is posted
//! to it: a press is all it takes. The number of its handle is over all that
//! an X server gives out.

use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::{Bounds, Role};
use offhand_core::platform::{ElementAction, ElementHandle, RawElement, Window, WindowHandle};

use super::notices::{Notice, Order};
use crate::platform::{LinuxPlatform, gone};

pub(crate) const WINDOW: WindowHandle = WindowHandle(1 << 32);
const TITLE: &str = "Notifications";
const DISMISS: &str = "Dismiss";

/// What the buttons of the latest snapshot do: each handle, with the
/// notification and what is done with it.
pub(crate) type Buttons = Vec<(u64, u32, Order)>;

/// The tree of `notices`, whose elements have the handles from `next` on, and
/// what its buttons do.
pub(super) fn tree(notices: &[Notice], next: &mut u64) -> (RawElement, Buttons) {
    let mut buttons = Buttons::new();
    // Each is known again by the number of its notification and its place there.
    let mut made = |role, name: &str, of: (u32, usize)| {
        let handle = ElementHandle(*next);
        *next += 1;
        let mut element = RawElement::new(handle, role, name);
        element.identity = Some(RawElement::identity_of(&of));
        element
    };
    let mut root = made(Role::Window, TITLE, (0, 0));
    for notice in notices {
        let title = match (notice.app.as_str(), notice.title.as_str()) {
            ("", title) => title.to_owned(),
            (app, title) => format!("{app}: {title}"),
        };
        let mut group = made(Role::Group, &title, (notice.id, 0));
        if !notice.body.is_empty() {
            let text = made(Role::Text, &notice.body, (notice.id, 1));
            group.children.push(text);
        }
        let actions = notice.actions.iter();
        let orders = actions.map(|(key, label)| (label.as_str(), Order::Press(key.clone())));
        for (at, (label, order)) in orders.chain([(DISMISS, Order::Dismiss)]).enumerate() {
            let mut button = made(Role::Button, label, (notice.id, at + 2));
            button.capabilities.press = true;
            buttons.push((button.handle.0, notice.id, order));
            group.children.push(button);
        }
        root.children.push(group);
    }
    (root, buttons)
}

impl LinuxPlatform {
    /// What the agent sees of what is shown, the newest first. The `[apps]`
    /// settings keep an app out here as well as its windows, and with the one
    /// app of `apps.only` this window is out as a whole.
    fn notices_seen(&self) -> Vec<Notice> {
        let own = self.own.as_ref().filter(|_| self.apps.shows(TITLE));
        let mut shown = own.map_or_else(Vec::new, |own| own.notices.shown());
        shown.retain(|notice| notice.seen(&self.apps));
        shown
    }

    /// The window, while an app of the agent's own desktop shows a
    /// notification.
    pub(crate) fn notices_listed(&self) -> Option<Window> {
        (!self.notices_seen().is_empty()).then(|| Window {
            handle: WINDOW,
            app: TITLE.to_lowercase(),
            title: TITLE.to_owned(),
            bounds: Bounds {
                x: 0,
                y: 0,
                width: 0,
                height: 0,
            },
            focused: false,
        })
    }

    /// What `Platform::notes` answers: once for what came since it was asked
    /// last, that there is something to read.
    pub(crate) fn notices_told(&mut self) -> Vec<String> {
        let newest = self.notices_seen().first().map(|notice| notice.id);
        let Some(own) = self.own.as_mut() else {
            return Vec::new();
        };
        // The number only grows, and none is less than any.
        if newest <= own.notices_told {
            return Vec::new();
        }
        own.notices_told = newest;
        vec![format!(
            "an app on the agent's own desktop shows a notification: observe the app `{}` to \
             read it, and press its buttons or `{DISMISS}` there",
            TITLE.to_lowercase()
        )]
    }

    /// The elements of the window. `keeps` says whether their handles are
    /// good from here on, and those of the last reading no more.
    pub(crate) fn read_notices(&mut self, keeps: bool) -> Result<RawElement, Error> {
        let shown = self.notices_seen();
        if shown.is_empty() {
            return Err(gone(WINDOW.0));
        }
        let (tree, buttons) = tree(&shown, &mut self.next_element);
        if let Some(own) = self.own.as_mut().filter(|_| keeps) {
            own.notice_buttons = buttons;
        }
        Ok(tree)
    }

    /// The button behind `element`, as it is now. None for an element of any
    /// other window.
    pub(crate) fn notice_button(&self, element: ElementHandle) -> Option<RawElement> {
        let own = self.own.as_ref()?;
        let (_, id, order) = own.notice_buttons.iter().find(|one| one.0 == element.0)?;
        let mut next = 0;
        let (now, buttons) = tree(&self.notices_seen(), &mut next);
        let at = buttons
            .iter()
            .find(|one| (&one.1, &one.2) == (id, order))?
            .0;
        let mut groups = now.children.into_iter().flat_map(|group| group.children);
        let mut button = groups.find(|one| one.handle.0 == at)?;
        button.handle = element;
        Some(button)
    }

    /// Does what the button behind `element` says. None for an element of any
    /// other window.
    pub(crate) fn press_notice(
        &self,
        element: ElementHandle,
        action: &ElementAction,
    ) -> Option<Result<(), Error>> {
        let own = self.own.as_ref()?;
        let (_, id, order) = own.notice_buttons.iter().find(|one| one.0 == element.0)?;
        if *action != ElementAction::Press {
            let why = "a button of a notification can only be pressed";
            return Some(Err(Error::new(ErrorCode::Unsupported, why)));
        }
        // Another app may have put its own in that one's place.
        let seen = self.notices_seen().iter().any(|one| one.id == *id);
        Some(if seen && own.notices.order(*id, order.clone()) {
            Ok(())
        } else {
            let why = "no app shows this notification any more; observe again";
            Err(Error::new(ErrorCode::StaleRef, why))
        })
    }
}
