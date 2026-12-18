//! What an `open` line names, and which app a name picks.

use crate::error::{Error, ErrorCode};
use crate::text::{printable, quote};

/// The one thing an `open` line names. Which of the three it is shows in
/// how the text is written, so telling them apart reads nothing on the
/// machine: whether the thing is there is the platform's to find out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenTarget {
    /// An address: a scheme of two letters or more, a colon and the rest,
    /// as in `https://example.com`. It holds no space, no double quote and
    /// no control character, and its scheme is neither `file` nor `shell`.
    Address(String),
    /// A folder, by its path: text that starts with a drive letter and a
    /// colon, or holds a `/` or a `\`.
    Folder(String),
    /// An app, by its name: any other text, without the spaces around it.
    App(String),
}

impl OpenTarget {
    /// The kind of thing `what` names. It expands nothing: `~`, `%NAME%`
    /// and `$NAME` stay the characters they are.
    ///
    /// It fails with `invalid_command` for text that names nothing or is
    /// an address no app could take, and with `unsupported` for a `file:`
    /// address, which names a document or a program by its path, and for a
    /// `shell:` address, which on Windows names a thing on this computer,
    /// a program among them, and names nothing anywhere else.
    pub fn of(what: &str) -> Result<Self, Error> {
        let invalid = |why: &str| {
            Err(Error::new(
                ErrorCode::InvalidCommand,
                format!("`open` cannot take `{}`: {why}", printable(what)),
            ))
        };
        match what.split_once(':') {
            Some((drive, _)) if drive.len() == 1 && is_scheme(drive) => {
                Ok(Self::Folder(what.to_owned()))
            }
            Some((scheme, rest)) if is_scheme(scheme) => {
                if let Some(local) = Self::never_opened(scheme) {
                    return Err(local);
                }
                if rest.is_empty() {
                    return invalid("nothing follows the scheme");
                }
                let unfit = |c: char| c.is_whitespace() || c.is_control() || c == '"';
                if what.contains(unfit) {
                    return invalid(
                        "it is written as an address, and an address holds no space, no double \
                         quote and no control character",
                    );
                }
                Ok(Self::Address(what.to_owned()))
            }
            Some(_) | None if what.contains(['/', '\\']) => Ok(Self::Folder(what.to_owned())),
            Some(_) | None if what.trim().is_empty() => invalid("it names nothing"),
            Some(_) | None => Ok(Self::App(what.trim().to_owned())),
        }
    }

    /// The `unsupported` error for an address whose scheme is `scheme`,
    /// when that scheme names a thing on this computer, in any letter case;
    /// nothing for every other scheme. `of` asks it, and so does a platform
    /// for an `Address` that `of` did not make, so both refuse the same.
    pub fn never_opened(scheme: &str) -> Option<Error> {
        let named = |(local, _): &&(&str, &str)| scheme.eq_ignore_ascii_case(local);
        let (_, instead) = LOCAL_SCHEMES.iter().find(named)?;
        Some(Error::new(ErrorCode::Unsupported, *instead))
    }
}

/// The schemes that name a thing on this computer, a program among them,
/// each with what the error for its addresses says.
const LOCAL_SCHEMES: [(&str, &str); 2] = [
    (
        "file",
        "`open` opens a folder by its path, and no document or program: write the folder's path, \
         without `file:`",
    ),
    (
        "shell",
        "`open` opens an app by its name, and nothing by a `shell:` address, which names a thing \
         on this computer: write the app's name",
    ),
];

/// True for text that can stand before the colon of an address: a letter,
/// then letters, digits, `+`, `-` and `.`.
fn is_scheme(text: &str) -> bool {
    let rest = |c: char| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.');
    text.starts_with(|c: char| c.is_ascii_alphabetic()) && text.chars().all(rest)
}

/// The place in `names` of the one app that `wanted` names: the app whose
/// whole name is `wanted`, whatever the case of its letters and the spaces
/// around it. A part of a name picks nothing, and neither does a name that
/// two apps share: an ambiguous name opens nothing.
///
/// It fails with `invalid_command`. The message says how many names hold
/// `wanted` when no app is called that, or how many are `wanted` when more
/// than one is, and lists `listed` of those names at most, each in quotes:
/// the setting `limits.open_names`. With 0 it lists none.
pub fn pick<S: AsRef<str>>(names: &[S], wanted: &str, listed: usize) -> Result<usize, Error> {
    let fold = |name: &str| name.trim().to_lowercase();
    let sought = fold(wanted);
    let places = |fits: &dyn Fn(&str) -> bool| -> Vec<usize> {
        let all = names.iter().enumerate();
        all.filter(|(_, name)| fits(&fold(name.as_ref())))
            .map(|(place, _)| place)
            .collect()
    };
    let called = places(&|name| name == sought);
    if let [one] = called[..] {
        return Ok(one);
    }
    // What follows the count of `places`: nothing, or a colon and names,
    // each in quotes, so a name with a comma in it cannot read as two.
    let list = |places: &[usize]| {
        let shown = places.iter().take(listed);
        let mut list: Vec<String> = shown
            .map(|place| quote(names[*place].as_ref().trim(), usize::MAX))
            .collect();
        if list.is_empty() {
            return String::new();
        }
        if places.len() > listed {
            list.push(format!("and {} more", places.len() - listed));
        }
        format!(": {}", list.join(", "))
    };
    let wanted = printable(wanted.trim());
    let message = if called.is_empty() {
        let holding = places(&|name| name.contains(&sought));
        let whose = match holding.len() {
            0 => "no app's name".to_owned(),
            1 => "the name of 1 app".to_owned(),
            many => format!("the names of {many} apps"),
        };
        format!(
            "no app is called `{wanted}`, so nothing was opened; `open` takes an app's whole \
             name. That text is in {whose}{}",
            list(&holding)
        )
    } else {
        format!(
            "{} apps are called `{wanted}`, so nothing was opened{}",
            called.len(),
            list(&called)
        )
    };
    Err(Error::new(ErrorCode::InvalidCommand, message))
}
