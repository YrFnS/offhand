//! The program of a packaged app, when it is an ordinary desktop program.
//!
//! Packages come in two kinds, and a package's manifest says which each of
//! its applications is. A Store app is started by Windows itself, on the
//! person's desktop and in front, whatever desktop is named: Calculator was
//! seen to do so. The other kind is a desktop program that is delivered as
//! a package. Its entry point is `Windows.FullTrustApplication`, and it is
//! started from its program file as a classic app is: Paint's window came on
//! the desktop its start named, and its process had the package's identity.
//! 38 packaged entries were read on one Windows 11 machine, 21 of this kind.
//!
//! The application is the one whose id is the entry's own, since a package
//! can hold several. Whatever its manifest does not say plainly is refused.
//! A trust level is not enough: Windows Back up has that of a desktop
//! program and is a Store app, and Copilot has no entry point and no program
//! in its package's folder.
//!
//! The manifest is read by Windows' XML reader, `IXmlReader`. Windows' reader
//! of manifests, `IAppxManifestReader`, does not give an application's
//! parameters (`E_INVALIDARG`), and one package here has two applications
//! that differ in nothing else that `open` reads.

use std::path::{Component, Path};
use std::ptr;

use offhand_core::config::OwnDesktop;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::text::printable;
use windows::Win32::Data::Xml::XmlLite::{CreateXmlReader, IXmlReader, XmlNodeType_Element};
use windows::Win32::Foundation::{MAX_PATH, S_FALSE, S_OK};
use windows::Win32::Storage::Packaging::Appx::GetPackagePathByFullName;
use windows::Win32::System::Com::{STGM_READ, STGM_SHARE_DENY_WRITE};
use windows::Win32::UI::Shell::SHCreateStreamOnFileEx;
use windows::core::{self, HSTRING, Interface, PCWSTR, PWSTR, w};

use super::{Entry, Program, program, unsupported};
use crate::platform::WindowsPlatform;

/// The entry point of a packaged app that is an ordinary desktop program.
const DESKTOP: &str = "Windows.FullTrustApplication";

/// The names a manifest's elements are in, and those of its attribute that
/// holds an application's parameters.
const MANIFEST: PCWSTR = w!("http://schemas.microsoft.com/appx/manifest/foundation/windows10");
const PARAMETERS: PCWSTR = w!("http://schemas.microsoft.com/appx/manifest/uap/windows10/10");

/// What a manifest says of one application, as far as `open` reads it.
struct Application {
    /// Its program file, from the package's folder.
    program: Option<String>,
    entry_point: Option<String>,
    parameters: Option<String>,
}

/// `unsupported` for a packaged app of which it is not known, for the
/// reason `why`, that it is an ordinary desktop program.
fn unclear(name: &str, why: &str) -> Error {
    unsupported(format!(
        "`{}` is a packaged app, and {why}, so it may be a Store app, which Windows starts \
         itself, on the person's desktop and in front, whatever desktop is asked for; nothing \
         was started",
        printable(name.trim())
    ))
}

/// `refused` unless `named`, the setting `own_desktop.packaged_apps`, holds
/// the name of the package whose full name is `package`, which the Start
/// menu entry called `name` is of.
pub(super) fn named(name: &str, package: &str, named: &[String]) -> Result<(), Error> {
    // `<name>_<version>_<architecture>_<resources>_<publisher>`: no name
    // holds a `_`.
    let called = package.split('_').next().unwrap_or(package);
    if named.iter().any(|one| one.eq_ignore_ascii_case(called)) {
        return Ok(());
    }
    Err(Error::new(
        ErrorCode::Refused,
        format!(
            "`{}` is an app of the package `{}`, which the setting own_desktop.packaged_apps \
             does not name, so nothing was started: of the packaged apps only those of a \
             package named there open on the agent's own desktop",
            printable(name.trim()),
            printable(called)
        ),
    ))
}

/// Whether `file`, a program of a manifest, names a file inside the folder
/// it is read from: no `..`, no drive, no share and no path from a root.
fn inside(file: &str) -> bool {
    let mut parts = Path::new(file).components();
    parts.all(|part| matches!(part, Component::Normal(_)))
}

/// The program that `entry`, the Start menu entry called `name` of an app
/// of `package`, starts, when it is an ordinary desktop program.
pub(super) fn packaged(name: &str, package: &str, entry: &Entry) -> Result<Program, Error> {
    // `<family of the package>!<id of the application>`.
    let id = entry.id.as_deref().and_then(|id| id.split_once('!'));
    let (_, id) = id.ok_or_else(|| unclear(name, "its entry does not say which app it is"))?;
    let folder = folder(package);
    let folder = folder.ok_or_else(|| unclear(name, "Windows names no folder of its package"))?;
    in_folder(name, &folder, id)
}

/// `packaged`, for the application `id` of the package in `folder`.
pub(super) fn in_folder(name: &str, folder: &str, id: &str) -> Result<Program, Error> {
    let read = application(&Path::new(folder).join("AppxManifest.xml"), id);
    let read = read.map_err(|error| {
        let why = printable(&error.message());
        unclear(
            name,
            &format!("the manifest of its package was not read ({why})"),
        )
    })?;
    let lacks = |what| unclear(name, &format!("the manifest of its package {what}"));
    let found = read.ok_or_else(|| lacks("does not have it"))?;
    match (found.entry_point.as_deref(), found.program) {
        (Some(DESKTOP), Some(file)) if !inside(&file) => {
            Err(lacks("names a program outside its own folder"))
        }
        (Some(DESKTOP), Some(file)) => {
            let started = Entry {
                target: Some(format!(r"{folder}\{}", file.replace('/', r"\"))),
                arguments: found.parameters,
                ..Entry::default()
            };
            program(name, started)
        }
        (Some(DESKTOP), None) => Err(lacks("names no program")),
        (None, _) => Err(lacks("names no entry point")),
        (Some(_), _) => Err(unclear(
            name,
            "its entry point is not that of an ordinary desktop program",
        )),
    }
}

/// The folder Windows has the package of this full name in.
fn folder(package: &str) -> Option<String> {
    let mut path = [0_u16; MAX_PATH as usize];
    let mut units = path.len() as u32;
    // SAFETY: the name ends in a zero and outlives the call, which writes at
    // most `units` units into `path`, which holds that many, and how many
    // it wrote, with the zero at the end, into `units`.
    let said = unsafe {
        GetPackagePathByFullName(
            &HSTRING::from(package),
            &raw mut units,
            Some(PWSTR(path.as_mut_ptr())),
        )
    };
    said.ok().ok()?;
    let end = path.iter().position(|&unit| unit == 0)?;
    Some(String::from_utf16_lossy(&path[..end]))
}

/// What the manifest at `manifest` says of its application `id`, or nothing
/// when it has none. It needs no COM on the calling thread.
fn application(manifest: &Path, id: &str) -> core::Result<Option<Application>> {
    let mode = STGM_READ | STGM_SHARE_DENY_WRITE;
    let mut made = ptr::null_mut();
    // SAFETY: the path ends in a zero and outlives the call. The second call
    // gives a reader of the interface whose id it is given, which `from_raw`
    // takes over, once.
    let reader = unsafe {
        let text = SHCreateStreamOnFileEx(&HSTRING::from(manifest), mode.0, 0, false, None)?;
        CreateXmlReader(&IXmlReader::IID, &raw mut made, None)?;
        let reader = IXmlReader::from_raw(made);
        reader.SetInput(&text)?;
        reader
    };
    // The value of an attribute of the element the reader is at.
    let value = |name: PCWSTR, of: PCWSTR| {
        let mut text = PCWSTR::null();
        // SAFETY: both names are literals that end in a zero. The reader
        // gives a value that ends in a zero and that it keeps until it is
        // moved, which is after the value was copied here.
        unsafe {
            (reader.MoveToAttributeByName(name, of) == S_OK).then_some(())?;
            reader.GetValue(&raw mut text, None).ok()?;
            text.to_string().ok()
        }
    };
    let mut kind = XmlNodeType_Element;
    loop {
        // SAFETY: the pointer is to `kind`, which the call fills.
        match unsafe { reader.Read(Some(&raw mut kind)) } {
            // The end of the file.
            S_FALSE => return Ok(None),
            read => read.ok()?,
        }
        if kind != XmlNodeType_Element || !is_application(&reader)? {
            continue;
        }
        if value(w!("Id"), PCWSTR::null()).as_deref() == Some(id) {
            return Ok(Some(Application {
                program: value(w!("Executable"), PCWSTR::null()),
                entry_point: value(w!("EntryPoint"), PCWSTR::null()),
                parameters: value(w!("Parameters"), PARAMETERS),
            }));
        }
    }
}

/// Whether the element `reader` is at is an application of a manifest.
fn is_application(reader: &IXmlReader) -> core::Result<bool> {
    let (mut name, mut of) = (PCWSTR::null(), PCWSTR::null());
    // SAFETY: the pointers are to `name` and `of`, which the calls fill with
    // text that ends in a zero and that the reader keeps until it is moved,
    // which is after both were compared; the others are literals.
    unsafe {
        reader.GetLocalName(&raw mut name, None)?;
        reader.GetNamespaceUri(&raw mut of, None)?;
        Ok(name.as_wide() == w!("Application").as_wide() && of.as_wide() == MANIFEST.as_wide())
    }
}

impl WindowsPlatform {
    /// Gives a platform on a desktop of its own the `[own_desktop]`
    /// settings. Without them `open` starts no packaged app there. A
    /// platform on the person's desktop keeps nothing.
    pub fn set_own_packaged(&mut self, settings: &OwnDesktop) {
        if let Some(own) = &mut self.own {
            own.packaged.clone_from(&settings.packaged_apps);
        }
    }
}
