//! A window that is one of the older controls: which kind it is, and the
//! messages that change it and tell its app (see `classic`).

use std::time::Duration;

use windows::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_INVALID_WINDOW_HANDLE, GetLastError, HWND, LPARAM, WIN32_ERROR,
    WPARAM,
};
use windows::Win32::UI::Accessibility::{
    UIA_E_ELEMENTNOTAVAILABLE, UIA_E_INVALIDOPERATION, UIA_E_TIMEOUT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GA_PARENT, GWL_STYLE, GetAncestor, GetDlgCtrlID, GetWindowLongW, LB_ERR, LB_GETCURSEL,
    LB_GETSEL, LB_GETSELCOUNT, LB_SETCURSEL, LB_SETSEL, LBN_SELCHANGE, LBS_EXTENDEDSEL,
    LBS_MULTIPLESEL, LBS_NOTIFY, OBJID_QUERYCLASSNAMEIDX, RealGetWindowClassW, SMTO_ABORTIFHUNG,
    SendMessageTimeoutW, WM_COMMAND, WM_GETOBJECT, WM_GETTEXT, WM_GETTEXTLENGTH, WM_NULL,
    WM_SETTEXT,
};
use windows::core::{Error, HRESULT, Result};

use crate::combo_list;
use crate::until_modal::timed_out;

mod combo;
mod opening;

pub(crate) use opening::Turn;

/// `TCM_GETCURSEL`, `TCM_SETCURFOCUS` and `TCS_BUTTONS` of commctrl.h.
const TCM_GETCURSEL: u32 = 0x130B;
const TCM_SETCURFOCUS: u32 = 0x1330;
const TCS_BUTTONS: i32 = 0x100;
/// The messages that ask a list view and its header for their columns, also
/// of commctrl.h. Each takes and gives numbers alone.
const LVM_GETCOLUMNWIDTH: u32 = 0x101D;
const LVM_GETHEADER: u32 = 0x101F;
const HDM_GETITEMCOUNT: u32 = 0x1200;
const HDM_ORDERTOINDEX: u32 = 0x120F;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    List,
    /// The list of a combo box, which is in the combo box.
    Options,
    Combo,
    Tab,
    View,
    /// The column headers of a list view, a window of their own in it.
    Header,
    Tree,
}

/// A column of a list view in report mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Column {
    /// The app's first, whose text is the name of the row.
    pub first: bool,
    /// Without width, which is how a person or the app hides one.
    pub hidden: bool,
}

/// The kind of a control, whatever its app calls its window class. `index`
/// is what it answers to `WM_GETOBJECT` with `OBJID_QUERYCLASSNAMEIDX`, and
/// `class` what `RealGetWindowClass` says, which is asked for the controls
/// that answer 0, as a header and the list and combo boxes of user32 do
/// (learn.microsoft.com, "Object Identifier Values for
/// OBJID_QUERYCLASSNAMEIDX"), and tells a combo box's list from others.
pub(crate) fn kind(index: isize, class: &str) -> Option<Kind> {
    match (index, class) {
        (0x1_0000 | 0, "ComboLBox") => Some(Kind::Options),
        (0x1_0000, _) | (0, "ListBox") => Some(Kind::List),
        (0x1_0005, _) | (0, "ComboBox") => Some(Kind::Combo),
        (0x1_000F, _) => Some(Kind::Tab),
        (0x1_0013, _) => Some(Kind::View),
        (0x1_0011, _) | (0, "SysHeader32") => Some(Kind::Header),
        (0x1_0019, _) => Some(Kind::Tree),
        _ => None,
    }
}

/// The `wParam` of the `WM_COMMAND` a control with the id `id` sends.
pub(crate) const fn command(id: i32, code: u32) -> usize {
    ((code as usize) << 16) | (id as usize & 0xFFFF)
}

/// The answer to a message as the number the app gave. Every one asked for
/// here has 32 bits, and the -1 of a 32-bit app that says no can come back
/// with nothing in the upper half, as a large number that says yes.
pub(crate) const fn signed(answer: usize) -> isize {
    answer as i32 as isize
}

/// What a message that Windows did not hand over, for `why`, has failed with.
pub(super) fn unsent(why: WIN32_ERROR) -> Error {
    match why {
        ERROR_ACCESS_DENIED => why.to_hresult(),
        ERROR_INVALID_WINDOW_HANDLE => HRESULT(UIA_E_ELEMENTNOTAVAILABLE as i32),
        _ => HRESULT(UIA_E_TIMEOUT as i32),
    }
    .into()
}

/// A window of the app, and how long the app may take over one message.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Control {
    // A number, since a handle may not go to another thread.
    window: isize,
    millis: u32,
}

impl Control {
    pub(crate) fn new(window: HWND, wait: Duration) -> Self {
        Self {
            window: window.0 as isize,
            millis: u32::try_from(wait.as_millis()).unwrap_or(u32::MAX),
        }
    }

    const fn window(self) -> HWND {
        HWND(self.window as *mut _)
    }

    pub(super) fn parent(self) -> Self {
        // SAFETY: a handle that names no window makes the call return null.
        let parent = unsafe { GetAncestor(self.window(), GA_PARENT) };
        Self {
            window: parent.0 as isize,
            ..self
        }
    }

    pub(crate) fn style(self) -> i32 {
        // SAFETY: a handle that names no window makes the call return 0.
        unsafe { GetWindowLongW(self.window(), GWL_STYLE) }
    }

    /// Sends a message and waits for its answer. `l` is a number, or for a
    /// message below `WM_USER`, whose text Windows copies over, a string,
    /// the room for one of `w` characters, or a structure that says its own
    /// size.
    pub(crate) fn send(self, message: u32, w: usize, l: isize) -> Result<isize> {
        let mut answer = 0_usize;
        let (w, l) = (WPARAM(w), LPARAM(l));
        // SAFETY: `answer` outlives the call, and so does what `l` points
        // to, of which Windows fills `w` characters at most, or the size it
        // says; a handle that names no window makes the call fail.
        let (sent, why) = unsafe {
            let (to, flags) = (self.window(), SMTO_ABORTIFHUNG);
            let answer = Some(&raw mut answer);
            let sent = SendMessageTimeoutW(to, message, w, l, flags, self.millis, answer);
            (sent.0 != 0, GetLastError())
        };
        if sent {
            Ok(signed(answer))
        } else {
            Err(unsent(why))
        }
    }

    /// Asks the app for nothing, to see that it answers at all.
    pub(crate) fn answers(self) -> Result<()> {
        self.send(WM_NULL, 0, 0).map(drop)
    }

    /// Sends the parent the `WM_COMMAND` the control sends after a click.
    pub(super) fn tell(self, code: u32) -> Result<()> {
        // SAFETY: a handle that names no window makes the call return 0.
        let id = unsafe { GetDlgCtrlID(self.window()) };
        let told = self.parent();
        told.send(WM_COMMAND, command(id, code), self.window)?;
        Ok(())
    }

    /// None for a window of any other kind, and for one that cannot be
    /// asked. An app too slow to say is an error: UI Automation's own way,
    /// which is taken for None, can be a double click with the real mouse.
    pub(super) fn kind(self) -> Result<Option<Kind>> {
        if self.window == 0 {
            return Ok(None);
        }
        let index = match self.send(WM_GETOBJECT, 0, OBJID_QUERYCLASSNAMEIDX.0 as isize) {
            Ok(index) => index,
            Err(error) if timed_out(&error) => return Err(error),
            Err(_) => return Ok(None),
        };
        let mut class = [0_u16; 32];
        // SAFETY: the call writes only inside the slice it is given.
        let length = unsafe { RealGetWindowClassW(self.window(), &mut class) } as usize;
        let class = String::from_utf16_lossy(&class[..length.min(class.len())]);
        let kind = kind(index, &class);
        // One of version 5 says that it is a list box as any other.
        let wait = Duration::from_millis(self.millis.into());
        let of_a_combo = || Ok::<_, Error>(combo_list::of(self.window(), wait)?.is_some());
        Ok(if kind == Some(Kind::List) && of_a_combo()? {
            Some(Kind::Options)
        } else {
            kind
        })
    }

    /// Whether a tab control draws its tabs as buttons.
    pub(super) fn buttons(self) -> bool {
        self.style() & TCS_BUTTONS != 0
    }

    /// Whether the tab at `index` is the one a tab control shows.
    pub(super) fn shows(self, index: usize) -> Result<bool> {
        Ok(self.send(TCM_GETCURSEL, 0, 0)? == index as isize)
    }

    /// Turns a tab control to the tab at `index`, if its app lets it.
    pub(super) fn turn(self, index: usize) -> Result<()> {
        if !self.shows(index)? {
            self.send(TCM_SETCURFOCUS, index, 0)?;
        }
        Ok(())
    }

    /// Selects the item at `index` of a list box, and no other. In a list
    /// where each click turns one item on or off, a `click` does that.
    pub(super) fn pick(self, index: usize, click: bool) -> Result<()> {
        let (style, at) = (self.style(), index as isize);
        let several = style & (LBS_MULTIPLESEL | LBS_EXTENDEDSEL);
        let turns = click && several == LBS_MULTIPLESEL;
        let several = several != 0;
        let is_picked = if turns {
            false
        } else if several {
            self.send(LB_GETSELCOUNT, 0, 0)? == 1 && self.send(LB_GETSEL, index, 0)? > 0
        } else {
            self.send(LB_GETCURSEL, 0, 0)? == at
        };
        if is_picked {
            return Ok(());
        }
        let picked = if turns {
            let is_on = self.send(LB_GETSEL, index, 0)? > 0;
            self.send(LB_SETSEL, usize::from(!is_on), at)?
        } else if several {
            self.send(LB_SETSEL, 0, -1)?;
            self.send(LB_SETSEL, 1, at)?
        } else {
            self.send(LB_SETCURSEL, index, 0)?
        };
        accepted(picked, LB_ERR)?;
        if style & LBS_NOTIFY != 0 {
            self.tell(LBN_SELCHANGE)?;
        }
        Ok(())
    }

    /// The text of a window, `units` UTF-16 units of it at most.
    pub(crate) fn text(self, units: usize) -> Result<String> {
        let length = self.send(WM_GETTEXTLENGTH, 0, 0)?;
        let length = usize::try_from(length).unwrap_or(0).min(units);
        // One more for the zero that ends it.
        Ok(String::from_utf16_lossy(&self.units(length + 1)?))
    }

    /// Makes `text` the text of a window, as its app would.
    pub(crate) fn write(self, text: &str) -> Result<()> {
        let text: Vec<u16> = text.encode_utf16().chain([0]).collect();
        let taken = self.send(WM_SETTEXT, 0, text.as_ptr() as isize)?;
        accepted(taken, 0)
    }

    /// The same, as much of it as `room` units hold with the zero after it.
    fn units(self, room: usize) -> Result<Vec<u16>> {
        let mut text = vec![0_u16; room];
        let length = self.send(WM_GETTEXT, room, text.as_mut_ptr() as isize)?;
        text.truncate(usize::try_from(length).unwrap_or(0));
        Ok(text)
    }

    /// The columns of a list view in report mode, from left to right on
    /// screen, which is not the app's order once a person dragged one. None
    /// for a control of another kind, and when it has not `count` of them.
    pub(crate) fn columns(self, count: usize) -> Result<Vec<Column>> {
        if self.kind()? != Some(Kind::View) {
            return Ok(Vec::new());
        }
        let window = self.send(LVM_GETHEADER, 0, 0)?;
        let header = Self { window, ..self };
        if window == 0 || header.send(HDM_GETITEMCOUNT, 0, 0)? != count as isize {
            return Ok(Vec::new());
        }
        let column = |place| {
            let index = header.send(HDM_ORDERTOINDEX, place, 0)? as usize;
            let width = self.send(LVM_GETCOLUMNWIDTH, index, 0)?;
            Ok(Column {
                first: index == 0,
                hidden: width == 0,
            })
        };
        (0..count).map(column).collect()
    }
}

/// Fails when a control answered a message with its `error`.
fn accepted(answer: isize, error: i32) -> Result<()> {
    if answer == error as isize {
        return Err(Error::from_hresult(HRESULT(UIA_E_INVALIDOPERATION as i32)));
    }
    Ok(())
}
