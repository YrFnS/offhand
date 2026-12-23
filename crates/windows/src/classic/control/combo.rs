//! What a combo box holds and shows, and the choice of one of its options.

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::UIA_E_ELEMENTNOTAVAILABLE;
use windows::Win32::UI::Controls::COMBOBOXINFO;
use windows::Win32::UI::WindowsAndMessaging::{
    CB_ERR, CB_FINDSTRINGEXACT, CB_GETCOMBOBOXINFO, CB_GETCURSEL, CB_GETDROPPEDSTATE, CB_SETCURSEL,
    CB_SHOWDROPDOWN, CBN_SELCHANGE, CBN_SELENDOK, CBS_DROPDOWNLIST, CBS_HASSTRINGS,
    CBS_OWNERDRAWFIXED, CBS_OWNERDRAWVARIABLE,
};
use windows::core::{HRESULT, HSTRING, Result};

use super::{Control, Turn, accepted};
use crate::until_modal::timed_out;

/// The bits of a combo box's style that say which of the three kinds it is.
const COMBO_KIND: i32 = 0b11;

impl Control {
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

    /// Chooses the option at `index` of a combo box, called `name`, and
    /// closes its list when `closes`, and tells its app unless that was its
    /// choice. Fails when another option is at that place by now.
    pub(in crate::classic) fn choose(
        self,
        index: usize,
        name: &HSTRING,
        closes: bool,
    ) -> Result<()> {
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
    pub(in crate::classic) fn choose_named(self, name: &HSTRING, turn: &Turn) -> Result<bool> {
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
    pub(in crate::classic) fn is_open(self) -> Result<bool> {
        Ok(self.send(CB_GETDROPPEDSTATE, 0, 0)? != 0)
    }

    /// Turns a combo box to its first option called `name`, letter for
    /// letter, with no word to its app, and says at which place that is.
    /// None when it has none: one that differs in case may be left chosen.
    pub(super) fn seek(self, name: &HSTRING) -> Result<Option<usize>> {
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
    pub(super) fn reads(self, name: &HSTRING) -> Result<bool> {
        // Room for one character more than the name has, and the zero after
        // it, so that a longer text is seen to be longer.
        let text = self.units(name.len() + 2)?;
        Ok(String::from_utf16_lossy(&text) == name.to_string_lossy())
    }

    /// True for a combo box that takes its options and no other text.
    pub(in crate::classic) fn fixed(self) -> bool {
        self.style() & COMBO_KIND == CBS_DROPDOWNLIST
    }

    /// True for a combo box that knows its options by name.
    pub(in crate::classic) fn names(self) -> bool {
        let drawn = self.style() & (CBS_OWNERDRAWFIXED | CBS_OWNERDRAWVARIABLE) != 0;
        !drawn || self.style() & CBS_HASSTRINGS != 0
    }
}
