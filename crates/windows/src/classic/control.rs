//! A window that is one of the older controls: which kind it is, and the
//! messages that change it and tell its app (see `classic`).

use std::time::Duration;

use windows::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_INVALID_WINDOW_HANDLE, GetLastError, HWND, LPARAM, WPARAM,
};
use windows::Win32::UI::Accessibility::{
    UIA_E_ELEMENTNOTAVAILABLE, UIA_E_INVALIDOPERATION, UIA_E_TIMEOUT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CB_ERR, CB_FINDSTRINGEXACT, CB_GETCURSEL, CB_SETCURSEL, CB_SHOWDROPDOWN, CBN_SELCHANGE,
    CBN_SELENDOK, CBS_DROPDOWNLIST, CBS_HASSTRINGS, CBS_OWNERDRAWFIXED, CBS_OWNERDRAWVARIABLE,
    GA_PARENT, GWL_STYLE, GetAncestor, GetDlgCtrlID, GetWindowLongW, LB_ERR, LB_GETCURSEL,
    LB_GETSEL, LB_GETSELCOUNT, LB_SETCURSEL, LB_SETSEL, LBN_SELCHANGE, LBS_EXTENDEDSEL,
    LBS_MULTIPLESEL, LBS_NOTIFY, OBJID_QUERYCLASSNAMEIDX, RealGetWindowClassW, SMTO_ABORTIFHUNG,
    SendMessageTimeoutW, WM_COMMAND, WM_GETOBJECT,
};
use windows::core::{Error, HRESULT, HSTRING, Result};

/// `TCM_GETCURSEL`, `TCM_SETCURFOCUS` and `TCS_BUTTONS` of commctrl.h.
const TCM_GETCURSEL: u32 = 0x130B;
const TCM_SETCURFOCUS: u32 = 0x1330;
const TCS_BUTTONS: i32 = 0x100;
/// The bits of a combo box's style that say which of the three kinds it is.
const COMBO_KIND: i32 = 0b11;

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

/// A window of the app, and how long the app may take over one message.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Control {
    // A number, since a handle may not go to another thread.
    window: isize,
    millis: u32,
}

impl Control {
    pub(super) fn new(window: HWND, wait: Duration) -> Self {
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

    fn style(self) -> i32 {
        // SAFETY: a handle that names no window makes the call return 0.
        unsafe { GetWindowLongW(self.window(), GWL_STYLE) }
    }

    /// Sends a message and waits for its answer. `l` is a number, or a
    /// string for a message below `WM_USER`, which Windows copies over.
    fn send(self, message: u32, w: usize, l: isize) -> Result<isize> {
        let mut answer = 0_usize;
        let (w, l) = (WPARAM(w), LPARAM(l));
        // SAFETY: `answer` outlives the call, and so does a string `l`
        // points to; a handle that names no window makes the call fail.
        let (sent, why) = unsafe {
            let (to, flags) = (self.window(), SMTO_ABORTIFHUNG);
            let answer = Some(&raw mut answer);
            let sent = SendMessageTimeoutW(to, message, w, l, flags, self.millis, answer);
            (sent.0 != 0, GetLastError())
        };
        if sent {
            Ok(signed(answer))
        } else if why == ERROR_ACCESS_DENIED {
            Err(why.to_hresult().into())
        } else if why == ERROR_INVALID_WINDOW_HANDLE {
            Err(HRESULT(UIA_E_ELEMENTNOTAVAILABLE as i32).into())
        } else {
            Err(HRESULT(UIA_E_TIMEOUT as i32).into())
        }
    }

    /// Sends the parent the `WM_COMMAND` the control sends after a click.
    pub(super) fn tell(self, code: u32) -> Result<()> {
        // SAFETY: a handle that names no window makes the call return 0.
        let id = unsafe { GetDlgCtrlID(self.window()) };
        let told = self.parent();
        told.send(WM_COMMAND, command(id, code), self.window)?;
        Ok(())
    }

    /// None for a window of any other kind, and for one that does not say.
    pub(super) fn kind(self) -> Option<Kind> {
        if self.window == 0 {
            return None;
        }
        let index = self.send(WM_GETOBJECT, 0, OBJID_QUERYCLASSNAMEIDX.0 as isize);
        let mut class = [0_u16; 32];
        // SAFETY: the call writes only inside the slice it is given.
        let length = unsafe { RealGetWindowClassW(self.window(), &mut class) } as usize;
        let class = String::from_utf16_lossy(&class[..length.min(class.len())]);
        kind(index.ok()?, &class)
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

    /// Selects the item at `index` of a list box, and no other.
    pub(super) fn pick(self, index: usize) -> Result<()> {
        let (style, at) = (self.style(), index as isize);
        let several = style & (LBS_MULTIPLESEL | LBS_EXTENDEDSEL) != 0;
        let is_picked = if several {
            self.send(LB_GETSELCOUNT, 0, 0)? == 1 && self.send(LB_GETSEL, index, 0)? > 0
        } else {
            self.send(LB_GETCURSEL, 0, 0)? == at
        };
        if is_picked {
            return Ok(());
        }
        let picked = if several {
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

    /// Chooses the option at `index` of a combo box, and closes its list
    /// when `closes`.
    pub(super) fn choose(self, index: usize, closes: bool) -> Result<()> {
        // The text of one that can be typed in may be another than its choice.
        let is_chosen = self.fixed() && self.send(CB_GETCURSEL, 0, 0)? == index as isize;
        if !is_chosen {
            accepted(self.send(CB_SETCURSEL, index, 0)?, CB_ERR)?;
        }
        if closes {
            // Before the app is told: an open list that is closed this way
            // says the choice was given up (`CBN_SELENDCANCEL`).
            self.send(CB_SHOWDROPDOWN, 0, 0)?;
        }
        if !is_chosen {
            self.tell(CBN_SELENDOK)?;
            self.tell(CBN_SELCHANGE)?;
        }
        Ok(())
    }

    /// True for a combo box that takes its options and no other text.
    pub(super) fn fixed(self) -> bool {
        self.style() & COMBO_KIND == CBS_DROPDOWNLIST
    }

    /// True for a combo box that knows its options by name.
    pub(super) fn names(self) -> bool {
        let drawn = self.style() & (CBS_OWNERDRAWFIXED | CBS_OWNERDRAWVARIABLE) != 0;
        !drawn || self.style() & CBS_HASSTRINGS != 0
    }

    /// The first option of a combo box called `name`, in any case.
    pub(super) fn option(self, name: &str) -> Result<Option<usize>> {
        if name.is_empty() {
            return Ok(None);
        }
        let name = HSTRING::from(name);
        // From the first option on.
        let at = self.send(CB_FINDSTRINGEXACT, usize::MAX, name.as_ptr() as isize)?;
        Ok(usize::try_from(at).ok())
    }
}

/// Fails when a control answered a message with its `error`.
fn accepted(answer: isize, error: i32) -> Result<()> {
    if answer == error as isize {
        return Err(Error::from_hresult(HRESULT(UIA_E_INVALIDOPERATION as i32)));
    }
    Ok(())
}
