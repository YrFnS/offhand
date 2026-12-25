//! `set` on a field of a web page for a date or a time (`mapping::Setting`).
//!
//! Chromium answers a call that sets the value of such a field with success
//! and does nothing, and so it does for each of its parts: the year, the
//! hours and so on. What a part takes is keys. Edge 159 on the agent's own
//! desktop gave a part the keyboard when asked (`post::drawn`) and put digits
//! posted to its window into it, and the page was told of each. So the parts
//! are given their numbers in turn, which of them takes which is in
//! `page_dates`, and at the end they have to read as what was asked for. A field
//! that can only be read says nothing of it, and its parts keep what they had.
//!
//! These are posted keys, so they go only to a window of the agent's own
//! desktop, only while the person is shown that desktop and with no menu
//! open, as those of `type` do (core's `session::own_input`). On the person's
//! desktop a page takes keys only as real input.

use std::time::Duration;

use offhand_core::actions::{Key, NamedKey};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::Menu;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::IUIAutomationElement;

use super::super::WindowsPlatform;
use super::within;
use crate::page_dates::{self, Part, Unfit};
use crate::post;
use crate::tree;

/// How long a part may take to show its number, and the field to show all.
const TAKES: Duration = Duration::from_millis(500);

const ONLY_KEYS: &str = "a date or a time of a web page takes only keys, and on the person's \
                         desktop only real ones, so nothing was changed. In auto or drive mode, \
                         `focus` each part listed below the field in turn and `type` what goes \
                         into it";

const UNSEEN: &str = "a date or a time of a web page is set by posted keys, which on the agent's \
                      own desktop run only while the watch window shows that desktop to the \
                      person, and it is not there now. The setting `watch.show` turns it on, and \
                      it stays off for a run started with `--no-watch`";

fn unsupported(why: impl Into<String>) -> Error {
    Error::new(ErrorCode::Unsupported, why)
}

/// What is told of a field that does not take what was asked for.
fn unfit(why: Unfit) -> String {
    match why {
        Unfit::Kind => {
            "the field is for another kind of date or time than this, or has parts that offhand \
             does not know, and nothing was changed; its parts are listed below it"
                .to_owned()
        }
        Unfit::Seconds => {
            "the field takes no seconds, or no thousandths of one, and nothing was changed"
                .to_owned()
        }
        Unfit::Range {
            number,
            least,
            most,
        } => format!(
            "a part of the field takes only {least} to {most}, and this needs {number} there, so \
             nothing was changed"
        ),
    }
}

impl WindowsPlatform {
    /// Gives `field` of `window` the date or the time that `text` names, and
    /// fails when it does not read as that afterwards.
    pub(in crate::platform) fn set_date(
        &self,
        window: HWND,
        field: &IUIAutomationElement,
        text: &str,
    ) -> Result<(), Error> {
        if self.own.is_none() {
            return Err(unsupported(ONLY_KEYS));
        }
        let wanted = page_dates::moment(text).ok_or_else(|| {
            unsupported(format!(
                "this is no date or time: {}. Nothing was changed",
                page_dates::WRITTEN
            ))
        })?;
        let unread = |error| self.read_error(&error);
        if !tree::properties(field).map_err(unread)?.enabled {
            return Err(unsupported("the element is disabled"));
        }
        let parts = self.reader.parts(field).map_err(unread)?;
        let read: Vec<Part> = parts.iter().map(|(_, part)| *part).collect();
        let entries = page_dates::entries(wanted, &read).map_err(|why| unsupported(unfit(why)))?;
        // A part that has the keyboard already may wait for a second digit
        // to one it was given a moment ago. Leaving it ends that.
        let other = entries.first().and_then(|first| {
            let mut others = parts.iter().enumerate();
            others.find(|(at, (_, part))| *at != first.part && part.enabled)
        });
        if let Some((_, (other, _))) = other {
            self.keys_to_part(window, other, &[])?;
        }
        for entry in &entries {
            let (element, part) = &parts[entry.part];
            let given = if entry.steps {
                self.step_to(window, element, *part, entry.number)
            } else {
                post::typed(&entry.number.to_string())
                    .and_then(|digits| self.keys_to_part(window, element, &digits))
                    .and_then(|()| self.took(element, entry.number))
            };
            given.map_err(|error| self.left(field, &error))?;
        }
        let holds = || {
            let now = self.reader.parts_value(field);
            now.as_deref().and_then(page_dates::moment) == Some(wanted)
        };
        if within(TAKES, holds) {
            return Ok(());
        }
        let error = unsupported("every part took its number, and the field reads otherwise");
        Err(self.left(field, &error))
    }

    /// Posts `messages` to a part of a field, once nothing is in their way.
    fn keys_to_part(
        &self,
        window: HWND,
        part: &IUIAutomationElement,
        messages: &[post::Message],
    ) -> Result<(), Error> {
        if !self.person_is_shown() {
            return Err(Error::new(ErrorCode::Refused, UNSEEN));
        }
        match self.menu_of(window)? {
            Menu::Closed => {}
            Menu::Itself | Menu::Over | Menu::Keys => {
                return Err(Error::new(
                    ErrorCode::Refused,
                    "a menu is open in the window and would take the keys that set a date or a \
                     time: close it first",
                ));
            }
        }
        post::post_to(window, part, messages, self.reader.auto_set_focus_off())
    }

    /// Goes through what `part` has with the arrow key until it is at
    /// `number`. It begins again at the first after the last.
    fn step_to(
        &self,
        window: HWND,
        element: &IUIAutomationElement,
        part: Part,
        number: u32,
    ) -> Result<(), Error> {
        let up = post::pressed(Key::Named(NamedKey::Up))?;
        for _ in part.least..=part.most {
            let before = self.reader.part_now(element).ok().flatten();
            if before == Some(number) {
                return Ok(());
            }
            self.keys_to_part(window, element, &up)?;
            let moved = || self.reader.part_now(element).is_ok_and(|now| now != before);
            if !within(TAKES, moved) {
                break;
            }
        }
        self.took(element, number)
    }

    /// `error` for a field that may have been changed in part, with what it
    /// holds now.
    fn left(&self, field: &IUIAutomationElement, error: &Error) -> Error {
        let held = match self.reader.parts_value(field) {
            Some(held) if held.is_empty() => {
                "the field holds no date or time now: a part of it is missing, or no calendar has \
                 what they make"
                    .to_owned()
            }
            Some(held) => format!("the field holds `{held}` now"),
            None => "nothing says what the field holds now".to_owned(),
        };
        Error::new(
            error.code,
            format!("{}; {held}. Observe again", error.message),
        )
    }

    /// Fails unless `part` holds `number` now or after a moment.
    fn took(&self, part: &IUIAutomationElement, number: u32) -> Result<(), Error> {
        let holds = || {
            self.reader
                .part_now(part)
                .is_ok_and(|now| now == Some(number))
        };
        if within(TAKES, holds) {
            return Ok(());
        }
        Err(unsupported(format!(
            "a part of the field was given {number} and does not show it; a \
             field that can only be read does not say so"
        )))
    }
}
