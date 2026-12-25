//! The apps that the `[apps]` settings keep `open` from starting.
//!
//! An entry of the Start menu goes by its name and by the file name of its
//! program, which is the name its windows are listed under. So whichever of
//! the two a file names, the app is found.

use offhand_core::config::Apps;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::OpenTarget;
use offhand_core::text::fold;
use windows::Win32::UI::Shell::{ASSOCF_IS_PROTOCOL, ASSOCSTR_EXECUTABLE, AssocQueryStringW};
use windows::core::{HSTRING, PCWSTR, PWSTR};

use crate::mapping::app_name;
use crate::open::{self, Installed};
use crate::own_open;
use crate::platform::WindowsPlatform;

/// The program that shows a folder the shell is asked to explore.
const FOLDERS: &str = "explorer";

/// The longest path of a program that is read, in UTF-16 units.
const PATH_UNITS: usize = 32_768;

/// The names `entry` goes by.
fn names(entry: &Installed) -> Vec<String> {
    let mut names = vec![entry.name.trim().to_owned()];
    if let Ok(read) = own_open::read(entry) {
        // That of a packaged app is in its package's manifest.
        names.extend(own_open::file_name(&read));
        names.extend(read.target.as_deref().map(app_name));
    }
    names
}

/// The entries of the Start menu but for those that are kept out, whose names
/// no error then lists. It fails when `name` is the name of such an entry and
/// of no other. It needs COM, so call it inside `on_shell_thread`.
pub(crate) fn installed(kept: &Apps, name: &str) -> Result<Vec<Installed>, Error> {
    let all = open::apps().map_err(|error| open::failed("list its apps", &error))?;
    if !kept.any() {
        return Ok(all);
    }
    among(all, kept, name, |entry| (entry.name.clone(), names(entry)))
}

/// `all` without the entries that `kept` keeps out. `read` gives the name of
/// an entry in the Start menu, and all the names it goes by.
pub(crate) fn among<E>(
    all: Vec<E>,
    kept: &Apps,
    name: &str,
    read: impl Fn(&E) -> (String, Vec<String>),
) -> Result<Vec<E>, Error> {
    let (mut shown, mut called, mut away) = (Vec::new(), false, false);
    for entry in all {
        let (own, names) = read(&entry);
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let is_it = fold(own.trim()) == fold(name.trim());
        if kept.opens(&names) {
            called |= is_it;
            shown.push(entry);
        } else {
            away |= is_it;
        }
    }
    if away && !called {
        return Err(kept.kept_out(name));
    }
    Ok(shown)
}

/// Fails when the app that would show `target`, a folder or an address, is
/// one that is kept out, or when Windows does not say which it is. Of an
/// app's name it says nothing: `installed` does.
pub(crate) fn shows(target: &OpenTarget, kept: &Apps) -> Result<(), Error> {
    if !kept.any() {
        return Ok(());
    }
    let (what, app) = match target {
        OpenTarget::App(_) => return Ok(()),
        OpenTarget::Folder(path) => (path, Some(FOLDERS.to_owned())),
        OpenTarget::Address(address) => {
            let scheme = address.split_once(':').map_or("", |(scheme, _)| scheme);
            (address, handler(scheme))
        }
    };
    match app {
        Some(app) if kept.opens(&[&app]) => Ok(()),
        Some(_) => Err(kept.kept_out(what)),
        None => Err(Error::new(
            ErrorCode::Refused,
            "Windows does not say which app opens that address, and the [apps] settings keep \
             apps from the agent, so nothing was opened",
        )),
    }
}

/// The name that the program Windows has for the addresses of `scheme` is
/// listed under. None where it names no program, as for a Store app.
fn handler(scheme: &str) -> Option<String> {
    let mut path = vec![0_u16; PATH_UNITS];
    let mut length = PATH_UNITS as u32;
    // SAFETY: the scheme is a string that ends in a zero and outlives the
    // call, no verb is given, which that argument allows, and the call writes
    // at most `length` units into `path`, which holds that many.
    let read = unsafe {
        AssocQueryStringW(
            ASSOCF_IS_PROTOCOL,
            ASSOCSTR_EXECUTABLE,
            &HSTRING::from(scheme),
            PCWSTR::null(),
            Some(PWSTR(path.as_mut_ptr())),
            &raw mut length,
        )
    };
    read.ok().ok()?;
    let end = path.iter().position(|unit| *unit == 0)?;
    let app = app_name(&String::from_utf16_lossy(&path[..end]));
    (!app.is_empty()).then_some(app)
}

impl WindowsPlatform {
    /// Sets which apps `open` does not start. A new platform starts any.
    pub fn set_apps(&mut self, apps: &Apps) {
        self.apps.clone_from(apps);
        if let Some(own) = &mut self.own {
            own.apps.clone_from(apps);
        }
    }
}
