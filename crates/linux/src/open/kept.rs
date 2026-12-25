//! The apps that the `[apps]` settings keep `open` from starting.
//!
//! An entry goes by its name, by its id and by the file name of each word of
//! its command line, since the program is often not the first of them
//! (`env LANG=C signal-desktop`, `flatpak run org.signal.Signal`). A window is
//! listed under the name of its program, so whichever of the two a file
//! names, the app is found.

use std::path::Path;

use offhand_core::error::Error;
use offhand_core::text::fold;

use crate::exec;
use crate::installed::Found;
use crate::xdg::Places;

fn names(id: &str, found: &Found) -> Vec<String> {
    let entry = &found.entry;
    let id = id.strip_suffix(".desktop").unwrap_or(id);
    let mut names = vec![entry.name.trim().to_owned(), id.to_owned()];
    let line = entry.exec.as_deref().map(exec::split);
    if let Some(Ok(words)) = line {
        let files = exec::plain(&words).filter_map(|word| Path::new(word).file_name());
        names.extend(files.map(|name| name.to_string_lossy().into_owned()));
    }
    names
}

fn opens(places: &Places, id: &str, found: &Found) -> bool {
    let names = names(id, found);
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    places.apps.opens(&names)
}

/// Fails when the app that would be given `what`, a folder or an address, is
/// one that is kept out.
pub(super) fn given(places: &Places, id: &str, found: &Found, what: &str) -> Result<(), Error> {
    if opens(places, id, found) {
        return Ok(());
    }
    Err(places.apps.kept_out(what))
}

/// `listed` without the entries that are kept out, whose names no error then
/// lists. It fails when `name` is the name of such an entry and of no other.
pub(super) fn among<'a>(
    places: &Places,
    listed: Vec<(&'a String, &'a Found)>,
    name: &str,
) -> Result<Vec<(&'a String, &'a Found)>, Error> {
    let opens = |(id, found): &(&String, &Found)| opens(places, id, found);
    let (shown, away): (Vec<_>, Vec<_>) = listed.into_iter().partition(opens);
    let called = |of: &[(&String, &Found)]| {
        let mut of = of.iter();
        of.any(|(_, found)| fold(found.entry.name.trim()) == fold(name.trim()))
    };
    if called(&away) && !called(&shown) {
        return Err(places.apps.kept_out(name));
    }
    Ok(shown)
}
