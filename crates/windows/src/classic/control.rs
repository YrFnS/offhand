//! A window that is one of the older controls: which kind it is, and the
//! messages that change it and tell its app (see `classic`).

use std::time::Duration;

use windows::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_INVALID_WINDOW_HANDLE, GetLastError, HWND, LPARAM, WPARAM,
};
use windows::Win32::UI::Accessibility::{
    UIA_E_ELEMENTNOTAVAILABLE, UIA_E_INVALIDOPERATION, UIA_E_TIMEOUT,
};
use windows::Win32::UI::Controls::COMBOBOXINFO;
use windows::Win32::UI::WindowsAndMessaging::{
    CB_ERR, CB_FINDSTRINGEXACT, CB_GETCOMBOBOXINFO, CB_GETCURSEL, CB_GETDROPPEDSTATE, CB_SETCURSEL,
    CB_SHOWDROPDOWN, CBN_SELCHANGE, CBN_SELENDOK, CBS_DROPDOWNLIST, CBS_HASSTRINGS,
    CBS_OWNERDRAWFIXED, CBS_OWNERDRAWVARIABLE, GA_PARENT, GWL_STYLE, GetAncestor, GetDlgCtrlID,
    GetWindowLongW, LB_ERR, LB_GETCURSEL, LB_GETSEL, LB_GETSELCOUNT, LB_SETCURSEL, LB_SETSEL,
    LBN_SELCHANGE, LBS_EXTENDEDSEL, LBS_MULTIPLESEL, LBS_NOTIFY, OBJID_QUERYCLASSNAMEIDX,
    RealGetWindowClassW, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_COMMAND, WM_GETOBJECT,
    WM_GETTEXT,
};
use windows::core::{Error, HRESULT, HSTRING, Result};

use crate::combo_list;
use crate::until_modal::timed_out;

mod opening;

pub(crate) use opening::Turn;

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

    fn style(self) -> i32 {
        // SAFETY: a handle that names no window makes the call return 0.
        unsafe { GetWindowLongW(self.window(), GWL_STYLE) }
    }

    /// Sends a message and waits for its answer. `l` is a number, or for a
    /// message below `WM_USER`, whose text Windows copies over, a string,
    /// the room for one of `w` characters, or a structure that says its own
    /// size.
    fn send(self, message: u32, w: usize, l: isize) -> Result<isize> {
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

    /// The list of a combo box. None for a window of any other kind, and
    /// for one that cannot be asked. Fails for an app too slow to say.
    pub(crate) fn list(self) -> Result<Option<HWND>> {
        let mut info = COMBOBOXINFO {
            cbSize: size_of::<COMBOBOXINFO>() as u32,
            ..Default::default()
        };
        match self.send(CB_GETCOMBOBOXINFO, 0, &raw mut info as isize) {
            Ok(told) => Ok((told != 0).then_some(info.hwndList)),
            Err(error) if timed_out(&error) => Err(error),
            Err(_) => Ok(None),
        }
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

    /// Chooses the option at `index` of a combo box, called `name`, and
    /// closes its list when `closes`, and tells its app unless that was its
    /// choice. Fails when another option is at that place by now.
    pub(super) fn choose(self, index: usize, name: &HSTRING, closes: bool) -> Result<()> {
        let before = self.send(CB_GETCURSEL, 0, 0)?;
        self.turn_to(index, name, before)?;
        let mut left = before;
        if closes {
            // Before the app is told: an open list that is closed this way
            // says the choice was given up (`CBN_SELENDCANCEL`), and one of
            // version 5 goes back to the choice it was opened with.
            self.send(CB_SHOWDROPDOWN, 0, 0)?;
            left = self.send(CB_GETCURSEL, 0, 0)?;
            // The app may put other options in its list when that closes.
            self.turn_to(index, name, left)?;
        }
        // The text of one that can be typed in may be another than its choice.
        if self.fixed() && [before, left] == [index as isize; 2] {
            return Ok(());
        }
        self.tell(CBN_SELENDOK)?;
        self.tell(CBN_SELCHANGE)
    }

    /// Turns a combo box to its option at `index`, with no word to its app,
    /// or back to the one at `back` when that is not called `name`.
    fn turn_to(self, index: usize, name: &HSTRING, back: isize) -> Result<()> {
        let is_there = self.send(CB_SETCURSEL, index, 0)? != CB_ERR as isize;
        if is_there && (!self.names() || self.reads(name)?) {
            return Ok(());
        }
        self.send(CB_SETCURSEL, back as usize, 0)?;
        Err(HRESULT(UIA_E_ELEMENTNOTAVAILABLE as i32).into())
    }

    /// Chooses the first option of a combo box called `name`, letter for
    /// letter, and closes its list, unless `turn` was given up. False when
    /// it has none: its choice is then the one it was, and its app was told
    /// nothing.
    pub(super) fn choose_named(self, name: &HSTRING, turn: &Turn) -> Result<bool> {
        let before = self.send(CB_GETCURSEL, 0, 0)?;
        let found = self.seek(name);
        // Not when nothing was tried: this puts typed text away.
        if self.send(CB_GETCURSEL, 0, 0)? != before {
            self.send(CB_SETCURSEL, before as usize, 0)?;
        }
        let Some(index) = found? else {
            return Ok(false);
        };
        turn.begin()?;
        self.choose(index, name, true).map(|()| true)
    }

    /// Whether the list of a combo box is open.
    pub(super) fn is_open(self) -> Result<bool> {
        Ok(self.send(CB_GETDROPPEDSTATE, 0, 0)? != 0)
    }

    /// Turns a combo box to its first option called `name`, letter for
    /// letter, with no word to its app, and says at which place that is.
    /// None when it has none: one that differs in case may be left chosen.
    fn seek(self, name: &HSTRING) -> Result<Option<usize>> {
        if name.is_empty() {
            return Ok(None);
        }
        let mut last = None;
        loop {
            // The search begins after the place it is given, or at the
            // first, looks at no case, and goes round at the end.
            let (from, l) = (last.unwrap_or(usize::MAX), name.as_ptr() as isize);
            let at = usize::try_from(self.send(CB_FINDSTRINGEXACT, from, l)?).ok();
            let Some(index) = at.filter(|at| last.is_none_or(|last| *at > last)) else {
                return Ok(None);
            };
            accepted(self.send(CB_SETCURSEL, index, 0)?, CB_ERR)?;
            // The text of an option can be asked for by its place too, but
            // into room whose size the message does not say.
            if self.reads(name)? {
                return Ok(Some(index));
            }
            last = Some(index);
        }
    }

    /// Whether the text a combo box shows is `name`, letter for letter. Half
    /// an emoji is as good as any other: UI Automation's name has a mark of
    /// the same length in its place.
    fn reads(self, name: &HSTRING) -> Result<bool> {
        // Room for one character more than the name has, and the zero after
        // it, so that a longer text is seen to be longer.
        let text = self.text(name.len() + 2)?;
        Ok(String::from_utf16_lossy(&text) == name.to_string_lossy())
    }

    /// The text a combo box shows, as much of it as `room` characters hold
    /// with the zero after it.
    fn text(self, room: usize) -> Result<Vec<u16>> {
        let mut text = vec![0_u16; room];
        let length = self.send(WM_GETTEXT, room, text.as_mut_ptr() as isize)?;
        text.truncate(usize::try_from(length).unwrap_or(0));
        Ok(text)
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
}

/// Fails when a control answered a message with its `error`.
fn accepted(answer: isize, error: i32) -> Result<()> {
    if answer == error as isize {
        return Err(Error::from_hresult(HRESULT(UIA_E_INVALIDOPERATION as i32)));
    }
    Ok(())
}
