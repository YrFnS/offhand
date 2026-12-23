//! A drop-down list that is a window of its own: LibreOffice shows one
//! below a field of a dialog, and has nothing of it in the dialog's tree.
//!
//! The rule: it is a window the window manager does not manage, of the type
//! `_NET_WM_WINDOW_TYPE_COMBO` (EWMH), that leads through
//! `WM_TRANSIENT_FOR` to the window as a dialog does, and its app has a
//! frame for it on the accessibility bus. The menu a GTK combo box opens
//! has none: it is in the tree of its window, and stays there.
//!
//! It has the keyboard while its app says that it is active. A list of
//! completions under a text field is not: what is typed goes on into the
//! field.

use offhand_core::error::Error;
use offhand_core::platform::WindowHandle;
use x11rb::protocol::xproto::{GetPropertyReply, Window as Id};

use super::LinuxPlatform;
use super::owned::leads;
use crate::listed::Seen;
use crate::tree::{self, Kept};
use crate::{point_shows, window_list};

/// One that is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct DropDown {
    pub(super) list: WindowHandle,
    pub(super) active: bool,
}

impl LinuxPlatform {
    /// The lists open over the window `of` and over its dialogs, front
    /// first. Their handles are good from here on.
    pub(super) fn drop_downs(&mut self, of: Id) -> Result<Vec<DropDown>, Error> {
        let mut open = Vec::new();
        for id in point_shows::popups(&self.desktop)? {
            let Seen::Owned(by) = window_list::seen(&self.desktop, id)? else {
                continue;
            };
            if !self.is_list(id)? || !leads(&self.desktop, id, of)? {
                continue;
            }
            let list = WindowHandle(id.into());
            self.listed.insert(list.0, by);
            let Ok((mut bus, node)) = self.frame_of(list) else {
                self.listed.remove(&list.0);
                continue;
            };
            let frame = Kept {
                node,
                password: false,
                parent_selects: false,
            };
            let active = tree::read_facts(&mut bus, &frame).is_ok_and(|facts| facts.active());
            open.push(DropDown { list, active });
        }
        Ok(open)
    }

    fn is_list(&self, id: Id) -> Result<bool, Error> {
        let atoms = self.desktop.atoms;
        let kind = self.desktop.property(id, atoms._NET_WM_WINDOW_TYPE, 1)?;
        let mut kind = kind
            .as_ref()
            .and_then(GetPropertyReply::value32)
            .into_iter()
            .flatten();
        Ok(kind.next() == Some(atoms._NET_WM_WINDOW_TYPE_COMBO))
    }
}
