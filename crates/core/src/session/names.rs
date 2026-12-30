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
//!    cut and marked. When no such control takes the line's command, case,
//!    an access-key mark (`&`), a trailing `…`, `...` or `:` and the kind of
//!    space are let go of on both sides. A role in front of the name must be
//!    the element's.
//! 2. It takes the command, as its line in a snapshot lists it. A click and
//!    a scroll also reach an element that lists some other command, when
//!    none of the name lists this one. An item of a menu takes a click and a
//!    drop-down list a `set`, listed or not, as they do by number. A label
//!    that takes nothing never counts.
//! 3. It is no title. A window, a page, a list and the like are there for
//!    what is inside them (`Role::holds_others`), and the pointer in the
//!    middle of one is on something else, which the line does not name and
//!    the gate would not judge. So a click takes one only when it lists
//!    `click`, no drag starts at one, and none ends at a window, a dialog or
//!    a document; a number still does all of that. And one never hides a
//!    control: when a control of the name takes the command too, however its
//!    name is spelled, it is the control, or both when this one takes the
//!    command as well as that.
//! 4. It is the only one. With two the line is refused, whatever else tells
//!    them apart, one of them disabled for one: the caller says which. That
//!    holds for a dialog's button and one of its name in the window behind,
//!    which is disabled: a caller that did not know the dialog would come
//!    means the one it was shown.
//!
//! An app can still be drawing what the line names, so with none the window
//! is read again for `limits.name_millis`. After a line that acted it is
//! looked up once the window rests (see `later_at_rest`), since that line
//! may bring another of the name. A dry run looks once: it did nothing that
//! could bring the element.

use std::borrow::Cow;
use std::time::Duration;

use super::batch::Session;
use super::own_desktop::no_window;
use super::state;
use crate::actions::{Command, Hold, Name, NamedLine, Place, Shape, Target};
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::{Element, Role, Snapshot, Unsearched};
use crate::platform::Platform;
use crate::text::{fold, quote, shorten, unmarked};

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
        Command::Click { target, .. }
        | Command::Move { target, .. }
        | Command::Hold {
            what: Hold::Mouse { target, .. },
        } => vec![*target],
        Command::Drag { from, to } => vec![*from, *to],
        Command::Scroll { target, .. } => target.iter().copied().collect(),
        Command::Set { element, .. }
        | Command::Focus { element }
        | Command::Shape(Shape {
            at: Place::Element(element),
            ..
        })
        | Command::State { element, .. } => vec![Target::Element(*element)],
        Command::Type { .. }
        | Command::Key { .. }
        | Command::Hold { .. }
        | Command::Release { .. }
        | Command::Window { .. }
        | Command::Open { .. }
        | Command::Close { .. }
        | Command::Upload { .. }
        | Command::Clipboard { .. }
        | Command::Clear
        | Command::Shape(_)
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
            Mode::Guide | Mode::Background | Mode::Auto | Mode::Drive => {
                self.limits.name_millis.min(self.limits.wait_millis)
            }
        };
        let chars = self.limits.snapshot_text_chars;
        let mut absent = None;
        let mut seen = |now: &Snapshot| match named
            .numbered(|name, ends| the_one(now, named.line(), (name, ends), chars))
        {
            Ok(line) => Some(Ok(line)),
            Err(Miss::Several(error)) => Some(Err(error)),
            Err(Miss::Absent(error)) => {
                absent = Some(error);
                None
            }
        };
        let mut found = None;
        if self.stirred {
            // The rest takes of the time the look has.
            let until = self.now() + Duration::from_millis(most.into());
            self.opening.until.get_or_insert(until);
            match self.later_at_rest(platform) {
                Ok(()) => found = self.live().and_then(&mut seen),
                Err(stopped) if stopped.code == ErrorCode::Refused => return Err(stopped),
                // The look below tries again, or says that it is gone.
                Err(_) => {}
            }
        } else {
            // None of the name, or several: a read says it as it is now, and
            // no look is spent on it.
            let held = self.live().and_then(&mut seen).and_then(Result::ok);
            let held = held.filter(|line| self.looked_at(line));
            found = held.filter(|_| self.reads_still(platform)).map(Ok);
        }
        if found.is_none() {
            found = self.look_until(platform, most, seen)?;
        }
        self.opening.until = None;
        let looked = match self.mode {
            Mode::DryRun => "a dry run looks once, and brings up nothing itself".to_owned(),
            Mode::Guide | Mode::Background | Mode::Auto | Mode::Drive => {
                format!("looked for {most} ms")
            }
        };
        match (found, absent) {
            (Some(found), _) => found,
            (None, Some(error)) => Err(error.context(looked)),
            (None, None) => Err(no_window()),
        }
    }
}

/// The number of the one element of `snapshot` that `name` is, for `line`,
/// which `ends` there when it is a drag and the name its second one.
/// `chars` is how much of a name a snapshot prints.
fn the_one(
    snapshot: &Snapshot,
    line: &Command,
    (name, ends): (&Name, bool),
    chars: usize,
) -> Result<u32, Miss> {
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
    let fit = |element: &Element| takes(line, element, ends);
    // What scrolls is a holder as a rule, so there it is one that lists it.
    let scrolls = matches!(line, Command::Scroll { .. });
    let control = |element: &Element| {
        let holds = element.role.holds_others();
        fit(element).filter(|fit| if scrolls { *fit == Fit::Listed } else { !holds })
    };
    let mut called: Vec<_> = all().filter(exact).collect();
    if !called.iter().any(|element| control(element).is_some()) {
        called = all().filter(|one| exact(one) || loose(one)).collect();
    }
    let best = (called.iter().filter_map(|element| control(element)))
        .filter(|fit| *fit != Fit::Place)
        .min()
        .or_else(|| called.iter().filter_map(|element| fit(element)).min());
    if let Some(best) = best {
        let able = |element: &Element| fit(element).is_some_and(|fit| fit <= best);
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
            [first, others @ ..] => {
                let advice = if others.iter().all(|other| other.role == first.role) {
                    "they have one role, so use the number of the one you mean"
                } else {
                    "put the role in front of the name, or use the number"
                };
                Err(Miss::Several(refused(
                    &format!(
                        "{said} is the name of {} elements that take `{verb}`, so the line did \
                         nothing; {advice}",
                        able.len()
                    ),
                    &able,
                )))
            }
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
    let mut why = format!("no element named {said} takes `{verb}`");
    // It may be the name of a row there is no element for.
    for note in Unsearched::of(snapshot.elements()).rows_alone().notes() {
        why += &format!(" ({note})");
    }
    Err(Miss::Absent(refused(&why, &near)))
}

/// How well an element takes a line, the best first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Fit {
    /// Its line in a snapshot lists the command, or its role is enough.
    Listed,
    /// Only the pointer does it, on an element that lists some other.
    Pointed,
    /// It is a place the pointer can go to.
    Place,
}

/// How `element` takes `line`, None when it does in no way. `ends` is true
/// for the element a drag is let go on.
fn takes(line: &Command, element: &Element, ends: bool) -> Option<Fit> {
    let can = element.capabilities;
    let listed = |listed: bool| listed.then_some(Fit::Listed);
    let pointed = || can.any().then_some(Fit::Pointed);
    let holds = element.role.holds_others();
    let titled = matches!(element.role, Role::Window | Role::Dialog | Role::Document);
    match line {
        Command::Click { .. } if holds => listed(can.press),
        Command::Click { .. } => {
            listed(can.press || element.role == Role::MenuItem).or_else(pointed)
        }
        Command::Scroll { .. } => listed(can.scroll).or_else(pointed),
        // Things are dropped into a list or a group, and into no title.
        Command::Drag { .. } if titled || holds && !ends => None,
        // A button is held down where a drag starts.
        Command::Hold { .. } if titled || holds => None,
        Command::Move { .. } | Command::Drag { .. } | Command::Hold { .. } => {
            pointed().or(element.bounds.map(|_| Fit::Place))
        }
        Command::Set { .. } => listed(can.set_value || can.typed || element.lists_when_open()),
        Command::Focus { .. } => listed(can.focus),
        // Anything that shows, and a control before a text of that name.
        Command::Shape(_) => listed(can.any()).or(element.bounds.map(|_| Fit::Place)),
        Command::State { verb, .. } => listed(state::offered(element, *verb).is_ok()),
        Command::Named(named) => takes(named.line(), element, ends),
        Command::Type { .. }
        | Command::Key { .. }
        | Command::Release { .. }
        | Command::Window { .. }
        | Command::Open { .. }
        | Command::Close { .. }
        | Command::Upload { .. }
        | Command::Clipboard { .. }
        | Command::Clear
        | Command::Wait { .. }
        | Command::WaitFor { .. }
        | Command::Confirm { .. } => None,
    }
}

/// `name` without what two spellings of one label differ in: case, the mark
/// of an access key, what an app puts after a label, and which space it is.
fn plain(name: &str) -> String {
    let text = unmarked(name).replace(char::is_whitespace, " ");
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
