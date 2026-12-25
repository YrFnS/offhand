//! `open`: an app, a folder or an address, handed to the shell.
//!
//! It takes two steps, so that the first is tested with nothing opened:
//! `resolve` finds what the shell is to be given, and `launch` gives it.
//! The caller's text is the thing the shell is asked to open and nothing
//! else: offhand builds no command line from it and passes no parameters,
//! and which app shows a folder or an address is the shell's to say.
//!
//! An app is an entry of the shell's Applications folder, which holds what
//! the Start menu lists: the shortcuts of its Programs folders and the
//! packaged apps, each under the name Start shows. Microsoft's "Find the
//! Application User Model ID of an installed app" reads "any application
//! currently listed in the Start menu" from that folder. The entry whose
//! name was picked is the entry that is opened: the shell is given that
//! entry's own id list, and no text made from any of its names. An entry may
//! also be named by the file name of its program (`program`).
//!
//! `ShellExecuteExW` is called as its documentation asks: on a thread whose
//! COM is `COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE`, and with
//! `SEE_MASK_NOASYNC`, because that thread has no message loop and ends
//! once the call returns. `SEE_MASK_FLAG_NO_UI` keeps a failure from
//! putting an error box on the person's screen.

use std::fs;
use std::io::ErrorKind;
use std::marker::PhantomData;
use std::path::Path;
use std::time::Duration;

use offhand_core::config::Apps;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{Aside, Missed, OpenTarget};
use offhand_core::text::printable;
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoTaskMemFree,
    CoUninitialize, IBindCtx,
};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{
    BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, KF_FLAG_DEFAULT,
    SEE_MASK_FLAG_NO_UI, SEE_MASK_INVOKEIDLIST, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW,
    SHGetIDListFromObject, SHGetKnownFolderItem, SIGDN_NORMALDISPLAY, ShellExecuteExW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PCWSTR, w};

use crate::{apps_kept, own_open, program};

/// Where the shell is asked. A call that it never answers leaves its thread
/// behind.
static SHELL: Aside = Aside::new();

/// What the shell is to be given: found, and not opened yet.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Launch {
    /// An address, for the app Windows has for its scheme.
    Address(String),
    /// A folder that was there when it was looked at: its whole path, with
    /// `\` between its parts and none at its end, unless it is a drive. The
    /// app that shows folders may get the path between quotes, where a `\`
    /// at the end would take the closing quote for part of the path.
    Folder(String),
    /// The one entry of the Applications folder whose name was picked.
    App(IdList),
}

/// Opens what `target` names, or fails. `names` is how many app names an
/// error may list. All of it is given `timeout`: looking at a folder on a
/// computer that does not answer, reading the list of apps, and the shell's
/// own call can each wait on something else.
///
/// Nothing takes back what the shell was asked for. After an `io` error that
/// says so, `target` can still open, seconds later or once what the shell
/// waits on answers, and a second `open` then opens it twice: whoever tries
/// again looks for the window first.
pub(crate) fn open(
    target: &OpenTarget,
    names: usize,
    apps: &Apps,
    timeout: Duration,
) -> Result<(), Error> {
    let (target, apps) = (target.clone(), apps.clone());
    on_shell_thread(timeout, move || launch(&resolve(&target, names, &apps)?))
}

/// What `work` returns, when it returns within `timeout`, and otherwise an
/// `io` error that says what was asked for may still open. `work` runs on a
/// thread of its own, with COM as the shell asks for it, whatever mode the
/// calling thread has COM in. Work that never returns leaves its thread
/// behind until offhand ends, and while too many are (see `Aside`) no more
/// is begun.
pub(crate) fn on_shell_thread<T: Send + 'static>(
    timeout: Duration,
    work: impl FnOnce() -> Result<T, Error> + Send + 'static,
) -> Result<T, Error> {
    let with_com = move || {
        // Dropped after everything `work` made, on every way out of it.
        let _com = ShellCom::start()?;
        work()
    };
    let answer = SHELL.run(timeout, with_com);
    answer.unwrap_or_else(|missed| Err(unanswered(missed, timeout)))
}

/// The `io` error for work on a shell thread that gave no answer.
pub(crate) fn unanswered(missed: Missed, timeout: Duration) -> Error {
    let why = match missed {
        Missed::Late => format!(
            "Windows gave no answer within {} ms, so offhand stopped waiting; what was asked \
             for may still open",
            timeout.as_millis()
        ),
        Missed::Panicked => "a fault in offhand ended its call to Windows before there was an \
                             answer; what was asked for may still open"
            .to_owned(),
        Missed::Full(left) => format!(
            "Windows has still not answered {left} calls that offhand stopped waiting for, so it \
             was asked for nothing more and nothing was opened; start offhand again"
        ),
    };
    Error::new(ErrorCode::Io, why)
}

/// COM on the thread that made it, as the shell asks for it, until it is
/// dropped. The pointer keeps it on that thread.
pub(crate) struct ShellCom(PhantomData<*const ()>);

impl ShellCom {
    pub(crate) fn start() -> Result<Self, Error> {
        // SAFETY: the call takes no pointer and is valid on any thread.
        let started =
            unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
        started.ok().map_err(|error| failed("start COM", &error))?;
        Ok(Self(PhantomData))
    }
}

impl Drop for ShellCom {
    fn drop(&mut self) {
        // SAFETY: this balances the successful `CoInitializeEx` in `start`,
        // on the same thread: a `ShellCom` cannot be sent to another.
        unsafe { CoUninitialize() };
    }
}

/// The id list of one shell item, whole from the desktop down, which names
/// that item and no other. It is freed when it is dropped. Two are equal
/// when they are the same list in memory.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct IdList(*mut ITEMIDLIST);

impl IdList {
    fn of(item: &IShellItem) -> windows::core::Result<Self> {
        // SAFETY: `item` is a live shell item, which is an object the call
        // can ask for its id list.
        unsafe { SHGetIDListFromObject(item) }.map(Self)
    }
}

impl Drop for IdList {
    fn drop(&mut self) {
        // SAFETY: the shell allocated the list in `of` for its caller to
        // free with this call, which happens once, and nothing reads the
        // list afterwards.
        unsafe { CoTaskMemFree(Some(self.0.cast_const().cast())) };
    }
}

pub(crate) fn failed(to: &str, error: &windows::core::Error) -> Error {
    Error::new(
        ErrorCode::Io,
        format!("Windows could not {to}: {}", error.message()),
    )
}

/// Finds what the shell is to be given for `target`. It opens nothing: it
/// looks at the one path a folder names, or reads the list of apps, of
/// whose names an error lists `names` at most. For an app it needs COM, so
/// call it inside `on_shell_thread`. What `kept` keeps out is `refused`.
pub(crate) fn resolve(target: &OpenTarget, names: usize, kept: &Apps) -> Result<Launch, Error> {
    apps_kept::shows(target, kept)?;
    match target {
        OpenTarget::Address(address) => {
            // `OpenTarget::of` makes no such address. To the shell, `file:`
            // and `shell:` name a document, a folder, an app or a program
            // of this computer, so one that was made another way gets no
            // further than here. Core says which schemes those are.
            let scheme = address.split_once(':').map_or("", |(scheme, _)| scheme);
            if let Some(refused) = OpenTarget::never_opened(scheme.trim()) {
                return Err(refused);
            }
            // The shell is given as an address only what core reads as one,
            // character for character, so an address made another way than
            // by `OpenTarget::of` gets no further either.
            match OpenTarget::of(address)? {
                OpenTarget::Address(read) => Ok(Launch::Address(read)),
                OpenTarget::Folder(_) | OpenTarget::App(_) => Err(Error::new(
                    ErrorCode::InvalidCommand,
                    format!("`{}` is not written as an address", printable(address)),
                )),
            }
        }
        OpenTarget::Folder(path) => folder(path),
        OpenTarget::App(name) => {
            let apps = apps_kept::installed(kept, name)?;
            let shown: Vec<&str> = apps.iter().map(|app| app.name.as_str()).collect();
            // The entry found by its program's file name is opened as the
            // one found by its name is: by its own id list, just below.
            let file = |place: usize| {
                let entry = own_open::read(&apps[place]).ok()?;
                own_open::file_name(&entry)
            };
            let starts = |place: usize| program::starts(&apps[place]);
            let picked = &apps[program::choose(&shown, name, names, file, starts)?];
            let entry = IdList::of(&picked.entry);
            entry
                .map(Launch::App)
                .map_err(|error| failed("say which app that is", &error))
        }
    }
}

fn folder(text: &str) -> Result<Launch, Error> {
    let shown = printable(text);
    let path = Path::new(text);
    // Any other path would be read from wherever offhand happens to run.
    if !path.is_absolute() {
        return Err(Error::new(
            ErrorCode::InvalidCommand,
            format!(
                "`{shown}` is not a whole path; name the folder from its drive, as in C:\\Users"
            ),
        ));
    }
    match fs::metadata(path) {
        Ok(found) if found.is_dir() => {
            let parts = text.replace('/', "\\");
            let bare = parts.trim_end_matches('\\');
            // `C:` alone is wherever the process stands on that drive.
            let drive = if bare.ends_with(':') { "\\" } else { "" };
            Ok(Launch::Folder(format!("{bare}{drive}")))
        }
        Ok(_) => Err(Error::new(
            ErrorCode::Unsupported,
            format!(
                "`{shown}` is a file; `open` opens a folder by its path, and no document or \
                 program"
            ),
        )),
        Err(error) if error.kind() == ErrorKind::NotFound => Err(Error::new(
            ErrorCode::InvalidCommand,
            format!("no folder is at `{shown}`"),
        )),
        Err(error) => Err(Error::new(
            ErrorCode::Io,
            format!("Windows could not look at `{shown}`: {error}"),
        )),
    }
}

/// One entry of the Applications folder.
pub(crate) struct Installed {
    /// The name the Start menu shows.
    pub(crate) name: String,
    /// The entry itself, as the folder listed it.
    pub(crate) entry: IShellItem,
}

/// Every entry of the Applications folder. An entry that will not say its
/// name is left out.
pub(crate) fn apps() -> windows::core::Result<Vec<Installed>> {
    // SAFETY: the folder's id is a constant that outlives the call, and no
    // token asks for the folder of the user this process runs as.
    let folder: IShellItem =
        unsafe { SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None) }?;
    // SAFETY: `folder` is a live shell item, the handler's id is a constant
    // that outlives the call, and this handler takes no bind context.
    let entries: IEnumShellItems =
        unsafe { folder.BindToHandler(None::<&IBindCtx>, &BHID_EnumItems) }?;
    let mut apps = Vec::new();
    loop {
        let mut next = [None];
        // SAFETY: `next` has room for the one item asked for, which is when
        // the count of items fetched may be left out.
        unsafe { entries.Next(&mut next, None) }?;
        let [Some(entry)] = next else {
            return Ok(apps);
        };
        if let Some(name) = name(&entry) {
            apps.push(Installed { name, entry });
        }
    }
}

/// The name the Start menu shows for `entry`.
fn name(entry: &IShellItem) -> Option<String> {
    // SAFETY: `entry` is a live shell item.
    let name = unsafe { entry.GetDisplayName(SIGDN_NORMALDISPLAY) }.ok()?;
    // SAFETY: the call succeeded, so `name` points at text that ends in a
    // zero, and it stays allocated until the next line.
    let text = unsafe { name.to_string() };
    // SAFETY: the shell allocated `name` for its caller to free with this
    // call, and nothing reads it afterwards.
    unsafe { CoTaskMemFree(Some(name.as_ptr().cast())) };
    text.ok()
}

/// Gives `launch` to the shell, which opens it as it would for the person.
fn launch(launch: &Launch) -> Result<(), Error> {
    let (verb, file, entry) = match launch {
        Launch::Address(address) => (PCWSTR::null(), Some(address), None),
        // Windows registers `explore` for folders and for no kind of
        // program (looked up under HKEY_CLASSES_ROOT on Windows 11), so
        // a path the shell took for a program's would run nothing.
        Launch::Folder(path) => (w!("explore"), Some(path), None),
        Launch::App(entry) => (PCWSTR::null(), None, Some(entry)),
    };
    let file = file.map(|file| HSTRING::from(file.as_str()));
    let mut request = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        // An entry of the Applications folder has no verb in the registry:
        // its folder's own menu opens it, which is what this flag asks for.
        // "You can use either lpFile or lpIDList to identify the item", and
        // the flag "overrides and implies SEE_MASK_IDLIST".
        fMask: SEE_MASK_FLAG_NO_UI | SEE_MASK_NOASYNC | entry.map_or(0, |_| SEE_MASK_INVOKEIDLIST),
        lpVerb: verb,
        lpFile: file
            .as_ref()
            .map_or(PCWSTR::null(), |file| PCWSTR(file.as_ptr())),
        lpIDList: entry.map_or(std::ptr::null_mut(), |entry| entry.0.cast()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    // SAFETY: `request` says its own size. Its verb and its file are null or
    // strings that end in a zero and outlive the call, and its id list is
    // null or the whole list of a shell item, alive until `launch`'s caller
    // drops it. Every other field is zero, which each of them allows: no
    // window, no parameters, no folder to start in.
    let opened = unsafe { ShellExecuteExW(&mut request) };
    opened.map_err(|error| failed("open it", &error))
}
