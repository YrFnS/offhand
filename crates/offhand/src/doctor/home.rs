//! The person's home folder, written as `~` however a path spells it.

/// `text` with the folder `home` written as `~`, in every path that leads
/// there. Slashes may be doubled or at the end, and `.` may stand between
/// them. With `windows` a `\\` is a slash too, and the case of a letter does
/// not count.
pub fn tilde(text: &str, home: &str, windows: bool) -> String {
    let parts: Vec<&str> = home
        .split(|c| slash(c, windows))
        .filter(|part| !part.is_empty() && *part != ".")
        .collect();
    // A home of `/` would turn every slash into `~`.
    if parts.is_empty() {
        return text.to_owned();
    }
    let rooted = home.starts_with(|c| slash(c, windows));
    let (mut shown, mut rest) = (String::new(), text);
    while let Some(c) = rest.chars().next() {
        let after = after_home(rest, &parts, rooted, windows).filter(|after| ends(after));
        rest = if let Some(after) = after {
            shown.push('~');
            after
        } else {
            shown.push(c);
            &rest[c.len_utf8()..]
        };
    }
    shown
}

const fn slash(c: char, windows: bool) -> bool {
    c == '/' || (windows && c == '\\')
}

/// Whether a path that goes on with `after` is done with the name before it:
/// `/home/al` is not the start of `/home/alice`.
fn ends(after: &str) -> bool {
    let mut next = after.chars();
    match next.next() {
        // A full stop ends a sentence, or goes on with a name.
        Some('.') => !next.next().is_some_and(char::is_alphanumeric),
        Some(c) => !(c.is_alphanumeric() || matches!(c, '-' | '_')),
        None => true,
    }
}

/// What follows the folder of `parts` at the start of `text`, when `text`
/// starts with it.
fn after_home<'t>(text: &'t str, parts: &[&str], rooted: bool, windows: bool) -> Option<&'t str> {
    let mut rest = text;
    for (at, part) in parts.iter().enumerate() {
        if at > 0 || rooted {
            rest = after_slashes(rest, windows)?;
        }
        rest = after_name(rest, part, windows)?;
    }
    Some(rest)
}

/// What follows the slashes at the start of `text`, of which there must be
/// one, with any `.` between two of them.
fn after_slashes(text: &str, windows: bool) -> Option<&str> {
    let mut rest = text.strip_prefix(|c| slash(c, windows))?;
    loop {
        let dot = rest.strip_prefix('.').unwrap_or(rest);
        let Some(after) = dot.strip_prefix(|c| slash(c, windows)) else {
            return Some(rest);
        };
        rest = after;
    }
}

fn after_name<'t>(text: &'t str, name: &str, windows: bool) -> Option<&'t str> {
    let mut rest = text.chars();
    for wanted in name.chars() {
        let found = rest.next()?;
        let same = found == wanted || (windows && found.to_lowercase().eq(wanted.to_lowercase()));
        if !same {
            return None;
        }
    }
    Some(rest.as_str())
}
