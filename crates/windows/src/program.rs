//! A second way to name an app the Start menu lists: by the file name of
//! its program, as in `open "charmap"` for Character Map.
//!
//! A model reaches for that name, as a person does in the Run box. It names
//! nothing the Start menu does not list: no folder, no `PATH` and no key of
//! the registry is looked in, and no file is read but the manifest of a
//! listed app's package. The entries are the ones `open` picks among by
//! their names, and the entry that is found is opened by the code that opens
//! it by its name, with that code's refusals.
//!
//! The rules, so that nothing opens this way that its Start menu name does
//! not open, and nothing unasked that its name is asked about:
//! - An entry of that whole name wins, and so do two of them, which open
//!   nothing: a file name is looked for only when no entry is called that.
//!   Two that start the same program file with the same arguments are one
//!   app, listed for the person and for the whole computer, and open it.
//! - The text is one file name of letters, digits, `-` and `_`, with or
//!   without `.exe`. Anything else is no file name and finds nothing.
//! - The entry is the one whose program has that file name. A Store app and
//!   an entry with no program file have none, so neither is found; a
//!   packaged app that is an ordinary desktop program has the one its
//!   package names (`mspaint` for Paint).
//! - More than one entry with that program opens nothing, and the answer
//!   lists their names, as for a name two apps share.
//! - The one entry is opened only if its own name would open it unasked:
//!   a name the gate asks about (`Node.js`), a name `open` reads as an
//!   address or a path, and a name two entries share open nothing this way,
//!   and the answer gives the name to write instead.

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{OpenTarget, pick, pick_told};
use offhand_core::text::quote;

use crate::open::Installed;
use crate::own_open::{self, Program};

/// What `open` takes on Windows, as the answer for text that opens nothing
/// says it.
const TAKES: &str = "an app's whole name as the Start menu lists it, or the file name of a \
                     listed app's program (`charmap` for Character Map); this text is neither, \
                     and no program the Start menu does not list is started";

/// The file name `name` is of, without its `.exe` and in lower case, when
/// `name` is written as one program's file name and nothing more: letters,
/// digits, `-` and `_`, then at most `.exe`. A device's name is none.
pub(crate) fn stem(name: &str) -> Option<String> {
    let lower = name.to_ascii_lowercase();
    let stem = lower.strip_suffix(".exe").unwrap_or(&lower);
    let in_name = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_');
    let port = |kind: &str| {
        let number = stem.strip_prefix(kind).unwrap_or_default();
        number.len() == 1 && number.bytes().all(|byte| byte.is_ascii_digit())
    };
    let device = matches!(stem, "con" | "prn" | "aux" | "nul") || port("com") || port("lpt");
    (!stem.is_empty() && stem.bytes().all(in_name) && !device).then(|| stem.to_owned())
}

/// What `app` starts, or nothing for an entry that names no program file.
pub(crate) fn starts(app: &Installed) -> Option<Program> {
    own_open::started("", own_open::read(app).ok()?).ok()
}

/// Whether both start the same file in the same way.
fn same(one: &Program, other: &Program) -> bool {
    one.path.eq_ignore_ascii_case(&other.path) && one.arguments == other.arguments
}

/// The place among the Start menu's names `shown` of the entry `name`
/// opens: the entry of that whole name, as `pick` chooses it, or else the
/// one entry whose program has the file name `name` is. `program` gives the
/// file name of the program an entry starts, in lower case, and nothing for
/// a Store app or an entry with no program file; it is asked only when
/// no entry is called `name` and `name` is written as a file name.
/// `starts` gives what an entry starts, and is asked only of entries that
/// share the name.
///
/// It fails with `invalid_command`, as `pick` does, and an error lists
/// `names` of the Start menu's names at most.
pub(crate) fn choose<S: AsRef<str>>(
    shown: &[S],
    name: &str,
    names: usize,
    program: impl Fn(usize) -> Option<String>,
    starts: impl Fn(usize) -> Option<Program>,
) -> Result<usize, Error> {
    let none = match pick_told(shown, name, names, TAKES) {
        Ok(place) => return Ok(place),
        Err(none) => none,
    };
    // As `pick` compares names.
    let fold = |text: &str| text.trim().to_lowercase();
    let places = 0..shown.len();
    let mut named = places.filter(|&place| fold(shown[place].as_ref()) == fold(name));
    let first = named.next();
    if let Some(first) = first
        && let Some(one) = starts(first)
        && named.all(|other| starts(other).is_some_and(|other| same(&one, &other)))
    {
        return Ok(first);
    }
    let called = first.is_some();
    let Some(stem) = stem(name).filter(|_| !called) else {
        return Err(none);
    };
    let file = format!("{stem}.exe");
    let found: Vec<usize> = (0..shown.len())
        .filter(|&place| program(place).as_deref() == Some(file.as_str()))
        .collect();
    // What its own name does: opens this entry, and with no question.
    let by_name = |place: usize| {
        let own = shown[place].as_ref();
        let unasked = OpenTarget::of(own).is_ok_and(|target| target.plain_name());
        unasked && pick(shown, own, 0) == Ok(place)
    };
    let why = match found[..] {
        [] => return Err(none),
        [one] if by_name(one) => return Ok(one),
        [_] => format!("the app whose program is `{file}` is opened by its whole name only"),
        [..] => format!(
            "{} apps have the program `{file}`, and one of them is opened by its whole name",
            found.len()
        ),
    };
    let mut list: Vec<String> = (found.iter().take(names))
        .map(|&place| quote(shown[place].as_ref().trim(), usize::MAX))
        .collect();
    if found.len() > names && !list.is_empty() {
        list.push(format!("and {} more", found.len() - names));
    }
    let list = if list.is_empty() {
        String::new()
    } else {
        format!(": {}", list.join(", "))
    };
    Err(Error::new(
        ErrorCode::InvalidCommand,
        format!("{why}, so nothing was opened{list}"),
    ))
}
