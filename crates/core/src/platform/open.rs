//! What an `open` line names, and which app a name picks.

use crate::error::{Error, ErrorCode};
use crate::text::{is_invisible, is_unprintable, printable, quote, visible};

/// The one thing an `open` line names. Which of the three it is shows in
/// how the text is written, so telling them apart reads nothing on the
/// machine: whether the thing is there is the platform's to find out. The
/// text is never run as a command and no shell reads it: an app's name is only
/// matched, and a path or an address goes to its app as itself, no option.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenTarget {
    /// An address: a scheme of two characters or more, a colon and the
    /// rest, the whole of it in a shape `shape` knows, as in
    /// `https://example.com`. Its scheme is neither `file` nor `shell`.
    Address(String),
    /// A folder, by its path: text that starts with a drive letter and a
    /// colon, or holds a `/` or a `\`.
    Folder(String),
    /// An app, by its name: any other text, without the spaces around it. It
    /// is the one `pick` chooses among those installed, running or not.
    App(String),
}

/// What an `open` started on the agent's own desktop, as far as it says
/// whose window that brings (see `Platform::started`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Started {
    /// The name `windows` lists its app under, which is often not the one
    /// `open` was given.
    pub app: String,
    /// Nothing else was started there: every window there is its.
    pub alone: bool,
    /// What was started has ended by now, as a second start does that hands
    /// over to the copy that runs.
    pub ended: bool,
}

impl OpenTarget {
    /// The kind of thing `what` names. It expands nothing: `~`, `%NAME%`
    /// and `$NAME` stay the characters they are.
    ///
    /// This is the one reading of an `open` line's text. The gate asks it
    /// what may open unasked, the session hands the platform what it
    /// returned, and an address or a path it returns is `what` itself,
    /// character for character.
    ///
    /// Text that starts with a scheme and a colon is an address or nothing:
    /// when it is not in the shape of one it is refused, and never read as
    /// a path or a name, so no yes of a person can open it.
    ///
    /// It fails with `invalid_command` for text that names nothing or is
    /// written as an address and is not one, and with `unsupported` for a
    /// `file:` address, which names a document or a program by its path,
    /// and for a `shell:` address, which on Windows names a thing on this
    /// computer, a program among them, and names nothing anywhere else.
    pub fn of(what: &str) -> Result<Self, Error> {
        let invalid = |why: &str| {
            Err(Error::new(
                ErrorCode::InvalidCommand,
                format!("`open` cannot take `{}`: {why}", visible(what)),
            ))
        };
        match what.split_once(':') {
            // One letter before a colon is a drive, never a scheme.
            Some((drive, _)) if drive.len() == 1 && is_scheme(drive) => {
                Ok(Self::Folder(what.to_owned()))
            }
            Some((scheme, rest)) if is_scheme(scheme) => {
                if let Some(local) = Self::never_opened(scheme) {
                    return Err(local);
                }
                match shape(scheme, rest) {
                    Err(why) => invalid(&format!(
                        "it starts as an address does, and {why}. An address is written as \
                         https://example.com/page or as mailto:sam@example.com"
                    )),
                    Ok(Shape::Plain | Shape::Opaque) => Ok(Self::Address(what.to_owned())),
                }
            }
            Some(_) | None if what.contains(['/', '\\']) => Ok(Self::Folder(what.to_owned())),
            Some(_) | None if what.trim().is_empty() => invalid("it names nothing"),
            Some(_) | None => Ok(Self::App(what.trim().to_owned())),
        }
    }

    /// The scheme of an address that says by its shape whom it is for, as
    /// that scheme is written: `scheme://host` and what follows, or
    /// `mailto:` and one mailbox. Nothing for any other address, whose rest
    /// only the scheme's app can read, and nothing for a folder or an app.
    ///
    /// Only an address with such a scheme may open unasked, and the gate
    /// asks this which one it is: the shape is read here, by what `of`
    /// reads it with, and nowhere else.
    pub fn plain_scheme(&self) -> Option<&str> {
        match self {
            Self::Address(address) => {
                let (scheme, rest) = address.split_once(':')?;
                (shape(scheme, rest) == Ok(Shape::Plain)).then_some(scheme)
            }
            Self::Folder(_) | Self::App(_) => None,
        }
    }

    /// True for an app's name that holds none of the characters a file's
    /// name, a path or text a shell expands is written with: the one kind
    /// of name the gate lets open unasked. The gate asks this, and so does
    /// a platform that reaches an app another way than by its name, so
    /// that it reaches unasked no app whose own name is asked about.
    pub fn plain_name(&self) -> bool {
        matches!(self, Self::App(name) if !name.contains(['.', '~', '%', '$', ':']))
    }

    /// True for an address a browser shows itself: one that names a host
    /// in `BROWSER_SCHEMES`. An address of any other scheme a browser hands
    /// to the app the system has for it, which is the person's own.
    pub fn shown_by_a_browser(&self) -> bool {
        self.plain_scheme().is_some_and(|scheme| {
            let shown = |shows: &&str| scheme.eq_ignore_ascii_case(shows);
            BROWSER_SCHEMES.iter().any(shown)
        })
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

/// The schemes whose pages a browser shows in its own window. Not a
/// setting: an address of another scheme leaves the browser for an app on
/// the person's desktop, which a session on the agent's own must not open.
const BROWSER_SCHEMES: [&str; 2] = ["http", "https"];

/// True for text that can stand before the colon of an address: a letter,
/// then letters, digits, `+`, `-` and `.`.
fn is_scheme(text: &str) -> bool {
    let rest = |c: char| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.');
    text.starts_with(|c: char| c.is_ascii_alphabetic()) && text.chars().all(rest)
}

/// The schemes whose addresses name a host: the URL Standard's special
/// schemes, without `file`, which is never opened. Not a setting: a file
/// that took a scheme off the list would let a path pass for its address.
const HOST_SCHEMES: [&str; 5] = ["ftp", "http", "https", "ws", "wss"];

/// What the shape of an address says of whom it is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    /// It names a host, as `scheme://host/page` does, or one mailbox, as
    /// `mailto:sam@example.com` does.
    Plain,
    /// It names neither: what the rest is, only the scheme's app can say.
    /// To a shell it may be a path, a stream of a file, a device or the
    /// options of a program, and no list of such shapes is ever whole, so
    /// such an address is never opened unasked.
    Opaque,
}

/// The shape of the address that `rest`, the text after the colon of
/// `scheme`, makes, or why it makes none. The shape is that of the URL
/// Standard's absolute URL string (url.spec.whatwg.org, "URL writing"), and
/// narrower where a looser shape could be read as a path:
///
/// - Every character is one a URL holds as itself, `[`, `]`, `#`, or a `%`
///   before two hex digits. So none is a `\`, a quote, a space, a control
///   character, or a character that shows as nothing or reorders the line.
/// - A scheme that names a host, in any letter case, is followed by `//`
///   and that host: without them the rest is a path and no address.
/// - Any other scheme is followed by `//` and a host too, or by text that
///   starts with neither a `/` nor a drive: a letter and a colon, then a
///   `/`, a `?`, a `#` or nothing. Each of the two starts a path.
/// - A host is names of letters, digits, `-` and `_` with one dot between
///   two of them, or an IPv6 address in `[` and `]`, then at most a colon
///   and a port number. It holds no `@`: the Standard's URL string has no
///   place for a person's name and password, which would stand where the
///   reader looks for the host.
fn shape(scheme: &str, rest: &str) -> Result<Shape, &'static str> {
    let itself = |c: char| {
        if c.is_ascii() {
            c.is_ascii_alphanumeric() || "!$&'()*+,-./:;=?@_~%#[]".contains(c)
        } else {
            !(c.is_whitespace() || is_unprintable(c) || is_invisible(c))
        }
    };
    let bytes = rest.as_bytes();
    let hex = |at: usize| {
        let two = bytes.get(at + 1..at + 3);
        two.is_some_and(|two| two.iter().all(u8::is_ascii_hexdigit))
    };
    let names_host = HOST_SCHEMES
        .iter()
        .any(|host| scheme.eq_ignore_ascii_case(host));
    // What the Standard calls starting with a Windows drive letter, less
    // the `\` no address holds: in `urn:a:b` the `a:` is part of a name.
    let mut start = rest.chars();
    let drive = start.next().is_some_and(|c| c.is_ascii_alphabetic())
        && start.next() == Some(':')
        && start.next().is_none_or(|c| matches!(c, '/' | '?' | '#'));
    if rest.is_empty() {
        Err("nothing follows the scheme")
    } else if !rest.chars().all(itself) {
        Err(
            "an address holds no space, no `\\`, no quote and no character that hides or that a \
             URL leaves out; such a character is written as `%` and two hex digits",
        )
    } else if (bytes.iter().enumerate()).any(|(at, byte)| *byte == b'%' && !hex(at)) {
        Err("a `%` in an address is followed by two hex digits")
    } else if let Some(after) = rest.strip_prefix("//") {
        let end = after.find(['/', '?', '#']).unwrap_or(after.len());
        no_host(&after[..end]).map_or(Ok(Shape::Plain), Err)
    } else if names_host {
        Err("this scheme is followed by `//` and a host")
    } else if rest.starts_with('/') || drive {
        Err("what follows the scheme starts as a path does")
    } else if scheme.eq_ignore_ascii_case("mailto") && is_mailbox(rest) {
        Ok(Shape::Plain)
    } else {
        Ok(Shape::Opaque)
    }
}

/// True when `rest`, the text after `mailto:`, is one mailbox and at most a
/// `?` and fields after it: a name of letters, digits, `.`, `_`, `+` and
/// `-` that starts with a letter or a digit, an `@`, and a host.
fn is_mailbox(rest: &str) -> bool {
    let (mailbox, fields) = rest.split_once('?').unwrap_or((rest, ""));
    let in_name = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '+' | '-');
    let one = mailbox.split_once('@').is_some_and(|(name, host)| {
        name.starts_with(|c: char| c.is_ascii_alphanumeric())
            && name.chars().all(in_name)
            && names_a_host(host)
    });
    one && !fields.contains(['#', '[', ']'])
}

/// Why `text`, which stands between `//` and the next `/`, `?` or `#`, is
/// not a host and at most a colon and a port number, or nothing when it is.
fn no_host(text: &str) -> Option<&'static str> {
    let (host, port) = match text.rsplit_once(':') {
        // A colon before a `]` is one of an IPv6 address's own.
        Some((host, port)) if !port.contains(']') => (host, Some(port)),
        Some(_) | None => (text, None),
    };
    let digits = |port: &str| port.bytes().all(|byte| byte.is_ascii_digit());
    if text.contains('@') || !names_a_host(host) {
        Some(
            "`//` is followed by a host, as in example.com or example.com:8080, with no `@` \
             in it",
        )
    } else if port.is_some_and(|port| !(digits(port) && port.parse::<u16>().is_ok())) {
        Some(
            "the colon after the host is followed by a port, a number from 0 to 65535, as in \
             example.com:8080",
        )
    } else {
        None
    }
}

/// True when `host` is written as a host is: names with one dot between
/// two of them, or an IPv6 address in `[` and `]`.
fn names_a_host(host: &str) -> bool {
    let in_name = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_') || !c.is_ascii();
    let name = |name: &str| !name.is_empty() && name.chars().all(in_name);
    match host.strip_prefix('[').and_then(|v6| v6.strip_suffix(']')) {
        Some(v6) => is_v6(v6),
        // One dot may end the host: `example.com.` is `example.com`.
        None => host.strip_suffix('.').unwrap_or(host).split('.').all(name),
    }
}

/// True when `text`, from between `[` and `]`, is written as an IPv6
/// address is: eight groups of one to four hex digits with a colon between
/// two of them, where one `::` may stand for one group or more, and the
/// last two may be an IPv4 address, four numbers up to 255 with dots.
/// Whether a group or a number is in its shortest form is not looked at,
/// and a zone after a `%` is no part of one, as in the URL Standard.
fn is_v6(text: &str) -> bool {
    let hex = |group: &str| group.bytes().all(|byte| byte.is_ascii_hexdigit());
    let group = |group: &str| (1..=4).contains(&group.len()) && hex(group);
    let digits = |number: &str| number.bytes().all(|byte| byte.is_ascii_digit());
    let number = |number: &str| digits(number) && number.parse::<u8>().is_ok();
    let v4 = |tail: &str| tail.split('.').count() == 4 && tail.split('.').all(number);
    let sides: Vec<&str> = text.split("::").collect();
    let mut groups = 0;
    for (place, side) in sides.iter().enumerate() {
        // A side with nothing in it is where the `::` stands at an end.
        let parts: Vec<&str> = side.split(':').filter(|_| !side.is_empty()).collect();
        for (at, part) in parts.iter().enumerate() {
            let last = place + 1 == sides.len() && at + 1 == parts.len();
            if group(part) {
                groups += 1;
            } else if last && v4(part) {
                groups += 2;
            } else {
                return false;
            }
        }
    }
    match sides.len() {
        1 => groups == 8,
        2 => groups <= 7,
        _ => false,
    }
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
    pick_told(names, wanted, listed, "an app's whole name")
}

/// As `pick`, for a platform on which `open` takes more than an app's
/// whole name: `takes` is what the message for a name no app is called
/// says `open` takes, in place of `an app's whole name`.
pub fn pick_told<S: AsRef<str>>(
    names: &[S],
    wanted: &str,
    listed: usize,
    takes: &str,
) -> Result<usize, Error> {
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
            "no app is called `{wanted}`, so nothing was opened; `open` takes {takes}. That \
             text is in {whose}{}",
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
