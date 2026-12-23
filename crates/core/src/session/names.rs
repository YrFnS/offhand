//! A line that calls its element by name: it is looked up in the window as
//! that is when the line runs, menus and dialogs in front included, so it
//! can be what the lines before it brought (see `look`).
//!
//! A name becomes a number here, before anything is checked, and the line
//! goes on as one that gave that number: `admit` reads the element again
//! through its handle and judges that reading, and after the person's yes
//! it must still be that element. A name is never looked up twice.
//!
//! Which element a name is:
//!
//! 1. Its name is the line's letter for letter, or as a snapshot prints it,
//!    cut and marked. When no such element takes the line's command, case,
//!    an access-key mark (`&`) and a trailing `…`, `...` or `:` are let go
//!    of on both sides. A role in front of the name must be the element's.
//! 2. It takes the command, as its line in a snapshot lists it. A click and
//!    a scroll also reach an element that lists some other command, when
//!    none of the name lists this one. An item of a menu takes a click and a
//!    drop-down list a `set`, listed or not, as they do by number. A label
//!    that takes nothing never counts.
//! 3. It is the only one. With two the line is refused, whatever else tells
//!    them apart, one of them disabled for one: the caller says which.
//!
//! An app can still be drawing what the line names, so with none the window
//! is read again for `limits.name_millis`. A dry run looks once: it did
//! nothing that could bring the element.

use std::borrow::Cow;

use super::batch::Session;
use super::own_desktop::no_window;
use super::state;
use crate::actions::{Command, Name, NamedLine, Target};
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::{Element, Role, Snapshot};
use crate::platform::Platform;
use crate::text::{fold, quote, shorten};

/// The most elements a refused name lists, and the most characters of the
/// name and of the value of each: an error is cut at 500.
const LISTED: usize = 5;
const LISTED_CHARS: usize = 40;

/// The ids of the elements a line acts on, in its order. One it calls by a
/// name has the number 0, which no snapshot has: a name that was not looked
/// up reaches nothing.
pub(super) fn named_elements(command: &Command) -> Vec<u32> {
    let targets = match command {
        Command::Named(named) => return named_elements(named.line()),
        Command::Click { target, .. } | Command::Move { target } => vec![*target],
        Command::Drag { from, to } => vec![*from, *to],
        Command::Scroll { target, .. } => target.iter().copied().collect(),
        Command::Set { element, .. }
        | Command::Focus { element }
        | Command::State { element, .. } => vec![Target::Element(*element)],
        Command::Type { .. }
        | Command::Key { .. }
        | Command::Window { .. }
        | Command::Open { .. }
        | Command::Wait { .. }
        | Command::WaitFor { .. }
        | Command::Confirm { .. } => Vec::new(),
    };
    targets
        .into_iter()
        .filter_map(|target| match target {
            Target::Element(id) => Some(id),
            Target::Point { .. } => None,
        })
        .collect()
}

/// The elements a line gives by number, which must be of the snapshot its
/// caller was shown.
pub(super) fn numbers(command: &Command) -> Vec<u32> {
    if let Command::Named(named) = command {
        return named.numbers();
    }
    named_elements(command)
}

/// Why a name is no element's yet.
enum Miss {
    /// None of that name takes the command: another look may find it.
    Absent(Error),
    /// More than one does.
    Several(Error),
}

impl Session {
    /// `command`, with the number of the element it calls by a name. None
    /// for a `wait "text"`, which is over with that: nothing of it is left.
    pub(super) fn looked_up<'a>(
        &mut self,
        platform: &mut dyn Platform,
        command: &'a Command,
    ) -> Result<Option<Cow<'a, Command>>, Error> {
        if let Command::WaitFor { text, gone, millis } = command {
            self.wait_for(platform, text, *gone, *millis)?;
            return Ok(None);
        }
        let found = if let Command::Named(named) = command {
            Cow::Owned(self.find(platform, named)?)
        } else {
            Cow::Borrowed(command)
        };
        if let Some(id) = numbers(command).iter().find(|id| !self.holds(**id)) {
            return Err(Error::new(
                ErrorCode::StaleRef,
                format!(
                    "a line before this one read the window again, and it reads otherwise than \
                     the snapshot #{id} is of, or another element can have its place now; call \
                     the element by its name, or observe again"
                ),
            ));
        }
        Ok(Some(found))
    }

    /// The line `named` with the number of each element it calls by a name.
    fn find(&mut self, platform: &mut dyn Platform, named: &NamedLine) -> Result<Command, Error> {
        let most = match self.mode {
            Mode::DryRun => 0,
            Mode::Background | Mode::Drive => self.limits.name_millis.min(self.limits.wait_millis),
        };
        let chars = self.limits.snapshot_text_chars;
        let mut absent = None;
        let found = self.look_until(platform, most, |now| {
            match named.numbered(|name| the_one(now, named.line(), name, chars)) {
                Ok(line) => Some(Ok(line)),
                Err(Miss::Several(error)) => Some(Err(error)),
                Err(Miss::Absent(error)) => {
                    absent = Some(error);
                    None
                }
            }
        })?;
        let looked = match self.mode {
            Mode::DryRun => "a dry run looks once, and brings up nothing itself".to_owned(),
            Mode::Background | Mode::Drive => format!("looked for {most} ms"),
        };
        match (found, absent) {
            (Some(found), _) => found,
            (None, Some(error)) => Err(error.context(looked)),
            (None, None) => Err(no_window()),
        }
    }
}

/// The number of the one element of `snapshot` that `name` is, for `line`.
/// `chars` is how much of a name a snapshot prints.
fn the_one(snapshot: &Snapshot, line: &Command, name: &Name, chars: usize) -> Result<u32, Miss> {
    let of_role = |element: &&Element| name.role.is_none_or(|role| element.role == role);
    let wanted = plain(&name.text);
    let cut = name.text.ends_with('…');
    let exact = |element: &&Element| {
        element.name == name.text || cut && shorten(&element.name, chars) == name.text
    };
    let loose = |element: &&Element| !wanted.is_empty() && plain(&element.name) == wanted;
    let all = || snapshot.elements().iter().filter(of_role);
    // The line and the name as an error repeats them: its first word, and a
    // name that leaves room for what follows.
    let verb = line.to_string();
    let verb = verb.split(' ').next().unwrap_or_default();
    let role = name.role.map(|role| format!("{} ", role.word()));
    let said = role.unwrap_or_default() + &quote(&name.text, LISTED_CHARS);
    for called in [
        all().filter(exact).collect::<Vec<_>>(),
        all().filter(loose).collect(),
    ] {
        let best = called
            .iter()
            .filter_map(|element| takes(line, element))
            .min();
        if best.is_none() {
            continue;
        }
        let able = |element: &Element| takes(line, element) == best;
        // An app may take the command from a control while it is disabled,
        // as a field then takes no text: one is known by its role.
        let twin = |element: &Element| {
            let role = |other: &&Element| other.role == element.role && able(other);
            !element.state.enabled && called.iter().any(role)
        };
        let able: Vec<_> = (called.iter().copied())
            .filter(|element| able(element) || twin(element))
            .collect();
        return match able.as_slice() {
            [one] if one.state.enabled => Ok(one.id),
            // It may be enabled a moment later.
            [_] | [] => Err(Miss::Absent(refused(
                &format!("{said} is disabled, so it takes no `{verb}`"),
                &able,
            ))),
            [_, _, ..] => Err(Miss::Several(refused(
                &format!(
                    "{said} is the name of {} elements that take `{verb}`, so the line did \
                     nothing; put the role in front of the name, or use the number",
                    able.len()
                ),
                &able,
            ))),
        };
    }
    // What the caller may have meant: a longer or a shorter name, or one
    // that takes another command.
    let near = |element: &&Element| {
        let has = plain(&element.name);
        let part = has.contains(&wanted) || has.len() > 2 && wanted.contains(&has);
        element.depth > 0 && !wanted.is_empty() && part
    };
    let near: Vec<_> = snapshot.elements().iter().filter(near).collect();
    Err(Miss::Absent(refused(
        &format!("no element named {said} takes `{verb}`"),
        &near,
    )))
}

/// How well `element` takes `line`: 0 when its line in a snapshot lists the
/// command or its role is enough, 1 when only the pointer does it, on an
/// element that lists some other, and 2 for a place the pointer can go to.
/// None when it takes it in no way.
fn takes(line: &Command, element: &Element) -> Option<u8> {
    let can = element.capabilities;
    let pointed = |listed: bool| {
        if listed {
            Some(0)
        } else {
            can.any().then_some(1)
        }
    };
    match line {
        Command::Click { .. } => pointed(can.press || element.role == Role::MenuItem),
        Command::Scroll { .. } => pointed(can.scroll),
        Command::Move { .. } | Command::Drag { .. } => pointed(false).or(element.bounds.map(|_| 2)),
        Command::Set { .. } => (can.set_value || element.lists_when_open()).then_some(0),
        Command::Focus { .. } => can.focus.then_some(0),
        Command::State { verb, .. } => state::offered(element, *verb).ok().map(|()| 0),
        Command::Named(named) => takes(named.line(), element),
        Command::Type { .. }
        | Command::Key { .. }
        | Command::Window { .. }
        | Command::Open { .. }
        | Command::Wait { .. }
        | Command::WaitFor { .. }
        | Command::Confirm { .. } => None,
    }
}

/// `name` without what two spellings of one label differ in: case, the mark
/// of an access key, and what an app puts after a label.
fn plain(name: &str) -> String {
    let mut text = String::with_capacity(name.len());
    let mut chars = name.chars().peekable();
    while let Some(c) = chars.next() {
        match chars.peek() {
            // `&&` is how a label writes one `&`.
            Some(&next) if c == '&' && !next.is_whitespace() => {
                text.push(next);
                chars.next();
            }
            Some(_) | None => text.push(c),
        }
    }
    let mut rest = text.trim();
    while let Some(shorter) = ["…", "...", ":"]
        .iter()
        .find_map(|end| rest.strip_suffix(end))
    {
        rest = shorter.trim_end();
    }
    fold(rest)
}

/// `stale_ref` for a name, with the elements to choose from as a snapshot
/// prints them.
fn refused(why: &str, elements: &[&Element]) -> Error {
    let mut message = why.to_owned();
    for (at, element) in elements.iter().take(LISTED).enumerate() {
        message.push_str(if at == 0 { ": " } else { "; " });
        message.push_str(&element.printed(LISTED_CHARS));
    }
    Error::new(ErrorCode::StaleRef, message)
}
