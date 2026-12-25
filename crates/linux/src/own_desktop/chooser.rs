//! The dialog in which GTK asks for a file, and how it is named one on the
//! agent's own desktop.
//!
//! The dialog is told by the role GTK writes on its window
//! (`WM_WINDOW_ROLE`), which is the same in every language. The same dialog
//! also saves, and says so nowhere. What tells the two apart is `ctrl+l`: in
//! one that opens a file it shows the field for a path or hides it, and in
//! one that saves the field for the name stays. So the key is pressed first,
//! and where the field stays nothing is written: this hands a file over, and
//! never writes over one.
//!
//! A chooser of another program, as a desktop portal shows one, is not the
//! app's window, and one of GTK 4 or Qt writes no such role: neither is told.

use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::actions::{Key, Modifiers, NamedKey};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Role;
use offhand_core::platform::{
    ElementAction, ElementHandle, Platform, Posted, RawElement, WindowHandle,
};
use x11rb::protocol::xproto::ConnectionExt as _;

use crate::platform::LinuxPlatform;
use crate::x11::lost;

/// What GTK 2 and GTK 3 write as the role of the dialog's window.
const ROLE: &[u8] = b"GtkFileChooserDialog";
/// The wait between two looks at the dialog.
const LOOK: Duration = Duration::from_millis(20);
/// How long GTK gets to look a path up before Enter is pressed: 300 ms was
/// enough in every run on Xvfb, 100 ms in none.
const LOOKS_UP: Duration = Duration::from_millis(400);

/// The first field of `tree` that shows and takes a text: the popovers of the
/// dialog have fields too, of no place while they are closed.
fn field(tree: &RawElement) -> Option<ElementHandle> {
    if tree.role == Role::TextField && tree.capabilities.set_value && tree.bounds.is_some() {
        return Some(tree.handle);
    }
    tree.children.iter().find_map(field)
}

fn refused(why: &str) -> Error {
    Error::new(ErrorCode::Refused, why)
}

impl LinuxPlatform {
    /// What `Platform::file_dialog` does.
    pub(crate) fn chooser(
        &mut self,
        window: WindowHandle,
        named: Option<&str>,
    ) -> Result<Option<WindowHandle>, Error> {
        let mut all = vec![window];
        all.extend(self.owned_by(window)?);
        let mut found = None;
        for at in all {
            if self.asks_for_a_file(at)? {
                found = Some(at);
                break;
            }
        }
        let (Some(dialog), Some(path)) = (found, named) else {
            return Ok(found);
        };
        if self.own.is_none() {
            return Err(Error::new(
                ErrorCode::Unsupported,
                "on Linux a dialog is named a file on the agent's own desktop only, since that \
                 takes the keyboard",
            ));
        }
        self.name_a_file(dialog, path)?;
        Ok(Some(dialog))
    }

    fn asks_for_a_file(&self, window: WindowHandle) -> Result<bool, Error> {
        // A window that is no X server's asks for none.
        let Ok(id) = u32::try_from(window.0) else {
            return Ok(false);
        };
        let asked = self.desktop.conn().intern_atom(true, b"WM_WINDOW_ROLE");
        let kind = asked.map_err(lost)?.reply().map_err(lost)?.atom;
        // 0 where no window on this server ever had a role.
        if kind == x11rb::NONE {
            return Ok(false);
        }
        let role = self.desktop.property(id, kind, 16)?;
        Ok(role.is_some_and(|role| role.value == ROLE))
    }

    fn name_a_file(&mut self, dialog: WindowHandle, path: &str) -> Result<(), Error> {
        self.comes_front(dialog)?;
        let shown = self.path_field(dialog)?.is_some();
        self.press_place_key(dialog)?;
        let turned = self.path_field_until(dialog, !shown)?;
        if turned.is_some() == shown {
            return Err(refused(
                "the dialog keeps its field for a name, as one that saves a file does, so no file \
                 was named in it",
            ));
        }
        let into = match turned {
            Some(into) => Some(into),
            // It was there before, and is asked back.
            None => {
                self.press_place_key(dialog)?;
                self.path_field_until(dialog, true)?
            }
        };
        let into = into.ok_or_else(|| {
            refused("the dialog shows no field for a path, so no file was named in it")
        })?;
        self.act(into, &ElementAction::SetValue(path.to_owned()))?;
        let until = Instant::now() + self.request;
        // GTK looks the path up first, and an Enter that comes before it has
        // found it does nothing. So it is pressed until the dialog closes.
        while Instant::now() < until {
            sleep(LOOKS_UP);
            let pressed = self.confirms(dialog, into, path);
            if !self.asks_for_a_file(dialog)? {
                return Ok(());
            }
            pressed?;
        }
        Ok(())
    }

    /// Presses Enter in the field, where it still holds the path.
    fn confirms(
        &mut self,
        dialog: WindowHandle,
        into: ElementHandle,
        path: &str,
    ) -> Result<(), Error> {
        if self.element(into)?.value.as_deref() != Some(path) {
            return Err(refused(
                "the field of the dialog does not hold the path it was given, so the file was \
                 not handed over",
            ));
        }
        let key = Key::Named(NamedKey::Enter);
        self.post_own(dialog, &Posted::Key { to: into, key })
    }

    /// Presses `ctrl+l` in the dialog, which is in front there and so has the
    /// keys, whichever part of it holds the keyboard.
    fn press_place_key(&mut self, dialog: WindowHandle) -> Result<(), Error> {
        if !self.menus()?.is_empty() {
            return Err(refused("a menu is open there and would take the keys"));
        }
        self.comes_front(dialog)?;
        let ctrl = Modifiers {
            ctrl: true,
            ..Modifiers::default()
        };
        let (to, key) = (ElementHandle(0), Key::Char('l'));
        self.held_down(ctrl, &Posted::Key { to, key })
    }

    fn path_field(&mut self, dialog: WindowHandle) -> Result<Option<ElementHandle>, Error> {
        Ok(field(&self.read_window(dialog)?))
    }

    /// The field, once the dialog shows one or, for `shown` false, no more;
    /// and what it is when the time of a request is over.
    fn path_field_until(
        &mut self,
        dialog: WindowHandle,
        shown: bool,
    ) -> Result<Option<ElementHandle>, Error> {
        let until = Instant::now() + self.request;
        loop {
            let now = self.path_field(dialog)?;
            if now.is_some() == shown || Instant::now() >= until {
                return Ok(now);
            }
            sleep(LOOK);
        }
    }
}
