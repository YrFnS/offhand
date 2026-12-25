//! What core asks of the agent's own desktop before each post there: whether
//! a menu is open, which takes the keys and the pointer of all of it, and
//! which page an element is of.

use offhand_core::error::Error;
use offhand_core::platform::{ElementHandle, Menu};
use x11rb::protocol::xproto::{ConnectionExt as _, GetPropertyReply, Window as Id};

use crate::atspi::{self, Node};
use crate::bus::{Bus, read};
use crate::mapping::WEB_PAGE;
use crate::platform::LinuxPlatform;
use crate::point_shows;
use crate::x11::lost;

/// How many parents of an element are gone through for the page it is of.
const DEEP: usize = 100;

/// The kinds of window (EWMH) that no window manager manages and that take no
/// key and no click: any other such window is taken for an open menu.
const NO_MENU: [&[u8]; 4] = [
    b"_NET_WM_WINDOW_TYPE_TOOLTIP",
    b"_NET_WM_WINDOW_TYPE_NOTIFICATION",
    b"_NET_WM_WINDOW_TYPE_DND",
    b"_NET_WM_WINDOW_TYPE_SPLASH",
];

impl LinuxPlatform {
    /// The open menus and lists of the agent's own desktop, front first:
    /// each takes the keys and the pointer of all of it.
    pub(super) fn menus(&self) -> Result<Vec<Id>, Error> {
        let desktop = &self.desktop;
        let mut none = Vec::new();
        for name in NO_MENU {
            let asked = desktop.conn().intern_atom(true, name).map_err(lost)?;
            none.push(asked.reply().map_err(lost)?.atom);
        }
        let mut menus = Vec::new();
        for id in point_shows::popups(desktop)? {
            let kind = desktop.property(id, desktop.atoms._NET_WM_WINDOW_TYPE, 8)?;
            let kinds = kind.as_ref().and_then(GetPropertyReply::value32);
            let mut kinds = kinds.into_iter().flatten();
            // One that closed meanwhile is none.
            if kind.is_some() && !kinds.any(|kind| none.contains(&kind)) {
                menus.push(id);
            }
        }
        Ok(menus)
    }

    /// What `Platform::menu` answers. The elements of a menu are in the tree
    /// of its window on Linux, so a click on an item goes where it is meant;
    /// the keys go to the menu.
    pub(crate) fn menu_own(&self) -> Result<Menu, Error> {
        if self.own.is_none() {
            return Ok(Menu::Closed);
        }
        let open = !self.menus()?.is_empty();
        Ok(if open { Menu::Keys } else { Menu::Closed })
    }

    /// What `Platform::page` answers: the address of the innermost page
    /// around the element, by its document's own word.
    pub(crate) fn page_of(&mut self, element: ElementHandle) -> Result<Option<String>, Error> {
        let node = self.kept(element)?.1.node.clone();
        page(&mut self.bus()?, node)
    }
}

/// The address of the page that `node` is of, or is. None where it is of no
/// page, and empty where the page says none.
fn page(bus: &mut Bus, node: Node) -> Result<Option<String>, Error> {
    let mut at = node;
    for _ in 0..DEEP {
        let asked = [
            atspi::ask(bus, &at, atspi::Fact::Role)?,
            atspi::parent(bus, &at)?,
        ];
        let answers = bus.answers(&asked)?;
        if answers.first().and_then(read::<u32>) == Some(WEB_PAGE) {
            let asked = atspi::page_address(bus, &at)?;
            let said = bus.answers(&[asked])?;
            return Ok(Some(
                said.first().and_then(read::<String>).unwrap_or_default(),
            ));
        }
        let Some(parent) = answers.get(1).and_then(|said| atspi::object(said, true)) else {
            return Ok(None);
        };
        at = parent;
    }
    // Deeper than any page seen: it may be of one.
    Ok(Some(String::new()))
}
