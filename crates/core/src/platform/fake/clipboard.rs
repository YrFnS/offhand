//! The scripted clipboard: what the person has there, what an app copies when
//! it is asked to by key, and every change a session made.

use std::time::Duration;

use super::FakePlatform;
use crate::actions::Key;
use crate::error::{Error, ErrorCode};
use crate::platform::{Clipboard, Held, InputEvent, InputKey, PersonInput, PersonWatch};

/// What the fake clipboard was told to do, but for looks and reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Changed {
    Kept,
    Put(String),
    /// Whether what was there since was left.
    GaveBack(bool),
}

#[derive(Debug, Default)]
pub struct FakeClipboard {
    /// None where this machine has no clipboard.
    text: Option<String>,
    stamp: u64,
    secret: bool,
    kept: Option<String>,
    cannot_keep: bool,
    /// What the app copies when the key goes down.
    copy: Option<String>,
    changed: Vec<Changed>,
    /// What was there each time a paste went by.
    pasted: Vec<String>,
    /// What the person copies, and how long the session has slept by then.
    theirs: Option<(String, Duration)>,
}

impl FakeClipboard {
    /// The person copies `text`, or offhand's app does.
    pub fn copies(&mut self, text: &str) {
        self.text = Some(text.to_owned());
        self.stamp += 1;
    }

    /// Scripts that its app marks what is there as nothing to be read.
    pub const fn is_secret(&mut self) {
        self.secret = true;
    }

    /// Scripts what the app in front copies on `ctrl+c`. Nothing otherwise.
    pub fn app_copies(&mut self, text: &str) {
        self.copy = Some(text.to_owned());
    }

    /// Scripts that the person copies `text` once the session has slept for
    /// `slept`. The next look of a watch sees their input.
    pub fn person_copies(&mut self, text: &str, slept: Duration) {
        self.theirs = Some((text.to_owned(), slept));
    }

    /// Scripts that what is there cannot be put back whole.
    pub const fn cannot_keep(&mut self) {
        self.cannot_keep = true;
    }

    pub fn now(&self) -> Option<&str> {
        self.text.as_deref()
    }

    pub fn changed(&self) -> &[Changed] {
        &self.changed
    }

    pub fn pasted(&self) -> &[String] {
        &self.pasted
    }
}

impl Clipboard for FakeClipboard {
    fn held(&mut self) -> Result<Held, Error> {
        Ok(Held {
            stamp: self.stamp,
            text: self.text.as_ref().is_some_and(|text| !text.is_empty()),
            secret: self.secret,
        })
    }

    fn text(&mut self, most: usize) -> Result<String, Error> {
        let text = self.text.as_deref().unwrap_or_default();
        Ok(text.chars().take(most).collect())
    }

    fn keep(&mut self) -> Result<(), Error> {
        if self.cannot_keep {
            let why = "what is there cannot be put back";
            return Err(Error::new(ErrorCode::Refused, why));
        }
        self.kept.clone_from(&self.text);
        self.changed.push(Changed::Kept);
        Ok(())
    }

    fn put(&mut self, text: &str) -> Result<(), Error> {
        self.copies(text);
        self.changed.push(Changed::Put(text.to_owned()));
        Ok(())
    }

    fn give_back(&mut self, leave: bool) -> Result<(), Error> {
        let kept = self.kept.take();
        if !leave {
            self.text = kept;
            self.stamp += 1;
        }
        self.changed.push(Changed::GaveBack(leave));
        Ok(())
    }
}

impl FakePlatform {
    /// The clipboard of this machine, for a test to script. A fake has none
    /// until a test asked for it here.
    pub fn clipboard_of(&mut self) -> &mut FakeClipboard {
        self.starts.clipboard.get_or_insert_default()
    }

    /// What a key that goes down does to it.
    pub(super) fn copies_or_pastes(&mut self, event: &InputEvent) {
        let Some(clipboard) = &mut self.starts.clipboard else {
            return;
        };
        let InputEvent::KeyDown(InputKey::Key(key)) = event else {
            return;
        };
        if *key == Key::Char('c')
            && let Some(text) = clipboard.copy.clone()
        {
            clipboard.copies(&text);
        }
        if *key == Key::Char('v') {
            let text = clipboard.text.clone().unwrap_or_default();
            clipboard.pasted.push(text);
        }
    }

    /// One call of the watch on the person's input.
    pub(super) fn person_looked_for(
        &mut self,
        watch: PersonWatch,
    ) -> Result<Option<PersonInput>, Error> {
        let slept = self.slept();
        if watch == PersonWatch::Look
            && let Some(clipboard) = &mut self.starts.clipboard
            && let Some((text, _)) = clipboard.theirs.take_if(|(_, at)| slept >= *at)
        {
            clipboard.copies(&text);
            self.person.acts_after(0, Duration::ZERO);
        }
        self.person.input(watch)
    }

    pub(super) fn has_clipboard(&mut self) -> Result<&mut dyn Clipboard, Error> {
        match &mut self.starts.clipboard {
            Some(clipboard) => Ok(clipboard),
            None => crate::platform::cannot("read or change the clipboard"),
        }
    }
}
