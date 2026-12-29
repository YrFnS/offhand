//! `set` on the two controls of a web page whose value Chromium says it
//! sets when it does not (`mapping::setting`). Firefox refuses the value of
//! the first, and is the same otherwise.
//!
//! A closed list, a `select`: the option of that name is chosen. It lists
//! its options only while it is open. So it is opened, the option is looked
//! for until it is listed and selected, which tells the page, and it is
//! closed again.
//!
//! A slider: whether it took the value is read from it afterwards.

use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::ElementAction;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{
    ExpandCollapseState_Expanded, IUIAutomationElement, UIA_E_ELEMENTNOTAVAILABLE,
    UIA_FrameworkIdPropertyId,
};
use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
use windows::core::HRESULT;

use super::WindowsPlatform;
use crate::act::{self, Failed};
use crate::cache;
use crate::classic::{self, Classic, forms};
use crate::mapping::{GECKO, Setting};
use crate::own_desktop::OwnDesktop;
use crate::range::{self, number};
use crate::tree;

mod date;

/// How long a list may take to show its options once it is open, how long a
/// page to close one itself once an option is chosen, how long a list that
/// was told to close to read as closed (71 to 94 ms in Edge), how long a
/// slider to show its new value, how long an app to choose what was clicked,
/// and the wait between two looks.
const OPENS: Duration = Duration::from_secs(2);
const CLOSES: Duration = Duration::from_millis(100);
const CLOSED: Duration = Duration::from_millis(500);
const SLIDES: Duration = Duration::from_millis(500);
const TAKES: Duration = Duration::from_millis(500);
const LOOK: Duration = Duration::from_millis(20);
/// How long a list that shows options may take to add the one named, and the
/// wait between two looks then: each reads them all.
const LATE: Duration = Duration::from_secs(1);
const LATE_LOOK: Duration = Duration::from_millis(100);

/// What setting the value of `element` does, as it was just read.
pub(super) fn setting(element: &IUIAutomationElement) -> Setting {
    tree::properties(element).map_or(Setting::Nothing, |read| read.setting)
}

/// Whether Firefox draws `element`, as it was just read.
fn of_firefox(element: &IUIAutomationElement) -> windows::core::Result<bool> {
    let framework = cache::text(element, UIA_FrameworkIdPropertyId)?;
    Ok(framework.as_deref() == Some(GECKO))
}

/// Whether the list of a combo box may be opened: on the agent's own
/// desktop, and by a line that `drives`, which may take the mouse and the
/// keyboard, as an open list can. That a watch for the person's input runs
/// is no leave: in auto mode it goes on while a line acts behind.
pub(super) const fn may_open(own: Option<&OwnDesktop>, drives: bool) -> bool {
    own.is_some() || drives
}

/// Closes a list by `collapse` when it is not `closed` by itself after
/// `wait`, and lets it show that, so that the next read has it closed.
pub(super) fn close(closed: impl Fn() -> bool, wait: Duration, collapse: impl FnOnce()) {
    if !within(wait, &closed) {
        collapse();
        within(CLOSED, closed);
    }
}

/// Whether `is` holds now or within `wait`.
pub(super) fn within(wait: Duration, is: impl Fn() -> bool) -> bool {
    let until = Instant::now() + wait;
    while !is() {
        if Instant::now() >= until {
            return false;
        }
        sleep(LOOK);
    }
    true
}

/// Whether an open list shows options, and the one wanted, by `look`, which
/// is repeated until it has that one. A list has `opens` to show any, or to
/// be drawn again, and then `late` more: a page can add some to those it
/// showed first.
pub(super) fn looked_for<T, E>(
    look: impl Fn() -> Result<(bool, Option<T>), E>,
    opens: Duration,
    late: Duration,
) -> Result<(bool, Option<T>), E> {
    let until = Instant::now() + opens;
    let mut shown: Option<Instant> = None;
    loop {
        let looked = look();
        let now = Instant::now();
        match looked {
            Ok((true, None)) if now < *shown.get_or_insert(now) + late => sleep(LATE_LOOK),
            Ok((false, None)) | Err(_) if now < until => sleep(LOOK),
            looked => return looked,
        }
    }
}

impl WindowsPlatform {
    /// `act::perform` as this platform stands.
    pub(super) fn perform(
        &self,
        element: &IUIAutomationElement,
        window: HWND,
        action: &ElementAction,
    ) -> Result<(), Failed> {
        let setting_off = self.reader.auto_set_focus_off();
        let own = self.own.is_some();
        let opens = may_open(self.own.as_ref(), self.drives);
        let classic = match classic::of(&self.reader, element, action, self.timeout, opens)? {
            None => {
                let popups = || self.popups(window).unwrap_or_default();
                let click = forms::of(&self.reader, element, window, action, self.timeout, popups)?;
                click.map(Classic::Click)
            }
            classic => classic,
        };
        let clicked = matches!(classic, Some(Classic::Click(_)));
        let above = || self.reader.above(element, window);
        let app = (window, Some(self.timeout));
        act::perform(element, app, own, action, setting_off, classic, above)?;
        if clicked && matches!(action, ElementAction::Select) {
            return self.taken(element, window);
        }
        Ok(())
    }

    /// Fails when `element` of `window`, which was clicked to be chosen, still
    /// says that it is not after a moment: a radio button can leave that to its
    /// app (`AutoCheck`). A window that takes no input shows a dialog that the
    /// click opened, and one that will not say may have gone on it.
    fn taken(&self, element: &IUIAutomationElement, window: HWND) -> Result<(), Failed> {
        // SAFETY: the call takes the handle by value, whatever it names.
        let busy = || !unsafe { IsWindowEnabled(window) }.as_bool();
        let read = || tree::properties(&self.reader.refresh(element)?);
        let chosen = || busy() || !read().is_ok_and(|now| now.selected == Some(false));
        if within(TAKES, chosen) {
            return Ok(());
        }
        Err(act::unsupported(
            "the app was clicked and did not choose this: look at what it shows now",
        ))
    }

    /// Chooses the option of `list` called `name`, letter for letter, and
    /// closes the list, whatever became of that.
    pub(super) fn choose(
        &self,
        window: HWND,
        list: &IUIAutomationElement,
        name: &str,
    ) -> Result<(), Failed> {
        // Chromium refuses to open a list that is open.
        let open = Some(ExpandCollapseState_Expanded);
        let opened = if tree::properties(list)?.expand_collapse == open {
            Ok(())
        } else {
            self.perform(list, window, &ElementAction::Expand)
        };
        let chosen = opened.and_then(|()| self.choose_listed(window, list, name));
        // To Chromium closing is a click, which opens a list the page has
        // closed itself or taken away at the choice: it is given a moment.
        let closed = || {
            let now = self.reader.refresh(list);
            match now.and_then(|list| tree::properties(&list)) {
                Ok(list) => list.expand_collapse != open,
                // One that the page took away is closed too.
                Err(error) => error.code() == HRESULT(UIA_E_ELEMENTNOTAVAILABLE as i32),
            }
        };
        let wait = if chosen.is_ok() { CLOSES } else { LOOK };
        close(closed, wait, || {
            // One that stays open is seen by the next read.
            _ = self.shut(window, list);
        });
        chosen
    }

    /// Closes the open `list` and chooses nothing. Firefox answers a collapse
    /// with success and leaves the list open. The choice of the option that
    /// is chosen already closes it, and the page hears of no change.
    fn shut(&self, window: HWND, list: &IUIAutomationElement) -> Result<(), Failed> {
        if of_firefox(list)? {
            let chosen = |option: &IUIAutomationElement| {
                tree::properties(option).is_ok_and(|read| read.selected == Some(true))
            };
            let options = self.options_of(window, list)?.into_iter();
            if let Some(option) = options.map(|(_, option)| option).find(chosen) {
                let option = self.reader.refresh(&option)?;
                return self.perform(&option, window, &ElementAction::Select);
            }
        }
        self.perform(list, window, &ElementAction::Collapse)
    }

    /// The options that the open `list` shows. Firefox puts them into a window
    /// of their own, which `window` owns, and lists none below the list: the
    /// frontmost with any is the one that was just opened.
    fn options_of(
        &self,
        window: HWND,
        list: &IUIAutomationElement,
    ) -> windows::core::Result<Vec<(String, IUIAutomationElement)>> {
        let below = self.reader.options(window, list)?;
        if !below.is_empty() || !of_firefox(list)? {
            return Ok(below);
        }
        let popups = self.popups(window).unwrap_or_default().into_iter();
        let mut held = popups.filter_map(|popup| self.reader.options_in(popup).ok());
        Ok(held.find(|options| !options.is_empty()).unwrap_or_default())
    }

    /// Selects the option of the open `list` called `name`.
    fn choose_listed(
        &self,
        window: HWND,
        list: &IUIAutomationElement,
        name: &str,
    ) -> Result<(), Failed> {
        let look = || {
            let options = self.options_of(window, list)?;
            let option = options.iter().find(|(option, _)| option == name);
            let option = option.map(|(_, option)| self.reader.refresh(option));
            windows::core::Result::Ok((!options.is_empty(), option.transpose()?))
        };
        let (listed, option) = looked_for(look, OPENS, LATE)?;
        let Some(option) = option else {
            return Err(act::unsupported(if listed {
                "the list has no option of exactly this name, and nothing was chosen; `expand` \
                 it to see its options"
            } else {
                "the list shows no options of its own, and nothing was chosen; `expand` it and \
                 look for them elsewhere in the window"
            }));
        };
        if !tree::properties(&option)?.enabled {
            return Err(act::unsupported(
                "the option of this name is disabled, and nothing was chosen",
            ));
        }
        self.perform(&option, window, &ElementAction::Select)
    }

    /// Sets the value of a slider of a web page, and fails when the slider
    /// does not show that value after it.
    pub(super) fn slide(
        &self,
        window: HWND,
        slider: &IUIAutomationElement,
        value: &str,
    ) -> Result<(), Failed> {
        // A browser's own slider goes to its middle at anything else.
        let Some(wanted) = number(value) else {
            return Err(act::unsupported(range::NO_NUMBER));
        };
        // Written as a page reads a number: "+7" is none there.
        let plain = ElementAction::SetValue(wanted.to_string());
        self.perform(slider, window, &plain)?;
        self.shows(slider, wanted)
    }

    /// Sets the value of `slider`, which says what range it has (`range`),
    /// and fails when the slider does not show that value after it.
    pub(super) fn set_number(
        &self,
        window: HWND,
        slider: &IUIAutomationElement,
        value: &str,
    ) -> Result<(), Error> {
        let refused = range::refuses(slider, value).map_err(|error| self.read_error(&error))?;
        if let Some(why) = refused {
            return Err(Error::new(ErrorCode::Unsupported, why));
        }
        let to = ElementAction::SetValue(value.to_owned());
        let set = self.perform(slider, window, &to);
        let shown = set.and_then(|()| self.shows(slider, number(value).unwrap_or_default()));
        shown.map_err(|failed| self.failed(failed))
    }

    /// Fails when `slider` does not show the value `wanted` after a moment.
    fn shows(&self, slider: &IUIAutomationElement, wanted: f64) -> Result<(), Failed> {
        let until = Instant::now() + SLIDES;
        loop {
            // A read can fail while the page draws the slider again.
            let shown = self.reader.value(slider).ok().flatten();
            if shown.as_deref().and_then(number) == Some(wanted) {
                return Ok(());
            }
            if Instant::now() >= until {
                return Err(act::unsupported(
                    "the slider does not show that value: it may have rounded it, end before \
                     it, show words instead, or take only keys and the mouse",
                ));
            }
            sleep(LOOK);
        }
    }
}
