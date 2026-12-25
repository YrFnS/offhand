//! `resolve` reads `.desktop` and `mimeapps.list` files of a test's own
//! folders, and `launch` starts harmless programs from them, which leave a
//! file behind to show that they ran and with which arguments. None of it
//! needs a display.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use offhand_core::error::ErrorCode;
use offhand_core::platform::OpenTarget;

use crate::open::{Launch, launch, open_in, resolve};
use crate::xdg::Places;

/// Folders of this test's own, removed at the end.
pub(crate) struct Scratch {
    pub(crate) root: PathBuf,
    pub(crate) places: Places,
}

impl Scratch {
    pub(crate) fn new(test: &str) -> Self {
        let name = format!("offhand-open-{}-{test}", std::process::id());
        let root = std::env::temp_dir().join(name);
        _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("data/applications")).unwrap();
        fs::create_dir_all(root.join("config")).unwrap();
        let places = Places {
            data: vec![root.join("data"), root.join("system")],
            config: vec![root.join("config")],
            desktops: Vec::new(),
            path: vec![root.join("bin")],
            apps: Default::default(),
        };
        Self { root, places }
    }

    pub(crate) fn at(&self, name: &str) -> String {
        self.root.join(name).to_str().unwrap().to_owned()
    }

    /// Makes an empty executable file `name` in the one folder of this
    /// test's `PATH`, and gives its whole path. Nothing here runs it.
    pub(crate) fn program(&self, name: &str) -> PathBuf {
        let file = self.root.join("bin").join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, "").unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
        file
    }

    /// Writes an entry as `id` in the most preferred `applications` folder.
    pub(crate) fn entry(&self, id: &str, keys: &str) {
        self.entry_in("data", id, keys);
    }

    pub(crate) fn entry_in(&self, data: &str, id: &str, keys: &str) {
        let file = self.root.join(data).join("applications").join(id);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        let text = format!("[Desktop Entry]\nType=Application\n{keys}\n");
        fs::write(file, text).unwrap();
    }

    fn defaults(&self, lines: &str) {
        let text = format!("[Default Applications]\n{lines}\n");
        fs::write(self.root.join("config/mimeapps.list"), text).unwrap();
    }

    fn resolve(&self, target: OpenTarget) -> Result<Launch, (ErrorCode, String)> {
        resolve(&target, 3, &self.places).map_err(|error| (error.code, error.message))
    }

    pub(crate) fn app(&self, name: &str) -> Result<Launch, (ErrorCode, String)> {
        self.resolve(OpenTarget::App(name.to_owned()))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        _ = fs::remove_dir_all(&self.root);
    }
}

pub(crate) fn launched(program: impl Into<PathBuf>, args: &[&str]) -> Launch {
    Launch {
        program: program.into(),
        args: args.iter().map(|arg| (*arg).to_owned()).collect(),
        folder: None,
    }
}

/// Waits up to five seconds for `path` to be there.
pub(crate) fn appears(path: &Path) -> bool {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(5) {
        if path.exists() {
            return true;
        }
        thread::sleep(Duration::from_millis(20));
    }
    false
}

#[test]
fn an_app_is_picked_by_its_whole_name_among_the_listed_entries() {
    let scratch = Scratch::new("pick");
    let editor = scratch.program("editor");
    scratch.entry("editor.desktop", "Name=Text Editor\nExec=editor --new %U");
    scratch.entry("viewer.desktop", "Name=Text Viewer\nExec=viewer");
    scratch.entry(
        "secret.desktop",
        "Name=Text Secret\nExec=secret\nNoDisplay=true",
    );
    assert_eq!(
        scratch.app("  text editor "),
        Ok(launched(editor, &["--new"]))
    );
    let (code, message) = scratch.app("Text").unwrap_err();
    assert_eq!(code, ErrorCode::InvalidCommand);
    assert!(message.contains("the names of 2 apps"), "{message}");
    assert!(!message.contains("Secret"), "{message}");
    assert_eq!(
        scratch.app("Text Secret").unwrap_err().0,
        ErrorCode::InvalidCommand
    );
}

#[test]
fn an_ambiguous_name_opens_nothing_and_lists_the_names() {
    let scratch = Scratch::new("ambiguous");
    for at in 1..=5 {
        scratch.entry(
            &format!("files-{at}.desktop"),
            &format!("Name=Files\nExec=files{at}"),
        );
    }
    let (code, message) = scratch.app("Files").unwrap_err();
    assert_eq!(code, ErrorCode::InvalidCommand);
    assert!(
        message.starts_with("5 apps are called `Files`"),
        "{message}"
    );
    assert!(message.ends_with("and 2 more"), "{message}");
}

#[test]
fn the_more_preferred_folder_decides_an_id_a_hidden_copy_included() {
    let scratch = Scratch::new("precedence");
    let (editor, tool) = (scratch.program("home-editor"), scratch.program("home-tool"));
    scratch.program("system-editor");
    scratch.entry_in(
        "system",
        "editor.desktop",
        "Name=Editor\nExec=system-editor",
    );
    scratch.entry_in("system", "gone.desktop", "Name=Gone\nExec=gone");
    scratch.entry_in("system", "sub/tool.desktop", "Name=Tool\nExec=tool");
    scratch.entry("editor.desktop", "Name=Editor\nExec=home-editor");
    scratch.entry("gone.desktop", "Name=Gone\nHidden=true");
    scratch.entry("sub-tool.desktop", "Name=Tool\nExec=home-tool");
    assert_eq!(scratch.app("Editor"), Ok(launched(editor, &[])));
    assert_eq!(
        scratch.app("Gone").unwrap_err().0,
        ErrorCode::InvalidCommand
    );
    // `sub/tool.desktop` has the id `sub-tool.desktop`.
    assert_eq!(scratch.app("Tool"), Ok(launched(tool, &[])));
}

#[test]
fn an_entry_offhand_cannot_start_is_refused_by_name() {
    let scratch = Scratch::new("refused");
    let both = scratch.program("both");
    scratch.entry("term.desktop", "Name=Term App\nExec=top\nTerminal=true");
    scratch.entry("bus.desktop", "Name=Bus App\nDBusActivatable=true");
    scratch.entry("both.desktop", "Name=Both\nDBusActivatable=true\nExec=both");
    scratch.entry("shell.desktop", "Name=Shell App\nExec=app; rm -rf ~");
    scratch.entry("none.desktop", "Name=No Exec");
    for name in ["Term App", "Bus App", "Shell App", "No Exec"] {
        let (code, message) = scratch.app(name).unwrap_err();
        assert_eq!(code, ErrorCode::Unsupported, "{name}: {message}");
        assert!(message.contains(name), "{message}");
    }
    assert_eq!(scratch.app("Both"), Ok(launched(both, &[])));
}

#[test]
fn an_entry_runs_in_the_folder_its_path_names() {
    let scratch = Scratch::new("path");
    scratch.entry(
        "tool.desktop",
        "Name=Tool\nExec=tool %i\nPath=/srv/work\nIcon=tool",
    );
    let mut wanted = launched(scratch.program("tool"), &["--icon", "tool"]);
    wanted.folder = Some(PathBuf::from("/srv/work"));
    assert_eq!(scratch.app("Tool"), Ok(wanted));
}

#[test]
fn a_program_is_run_by_its_whole_path_and_never_from_where_offhand_runs() {
    let mut scratch = Scratch::new("program");
    let tool = scratch.program("tool");
    let plain = scratch.root.join("bin/plain");
    fs::write(&plain, "").unwrap();
    scratch.entry("named.desktop", "Name=Named\nExec=tool --flag");
    scratch.entry(
        "whole.desktop",
        &format!("Name=Whole\nExec={}", tool.display()),
    );
    scratch.entry("plain.desktop", "Name=Plain\nExec=plain");
    scratch.entry("absent.desktop", "Name=Absent\nExec=/nowhere/offhand-tool");
    // `sh` is in the `PATH` of this test, which is not where offhand looks.
    scratch.entry("shell.desktop", "Name=Shell\nExec=sh");
    scratch.entry("sub.desktop", "Name=Sub\nExec=sub/prog");
    scratch.entry("here.desktop", "Name=Here\nExec=./tool");
    scratch.entry("up.desktop", "Name=Up\nExec=../../prog");
    assert_eq!(
        scratch.app("Named"),
        Ok(launched(tool.clone(), &["--flag"]))
    );
    assert_eq!(scratch.app("Whole"), Ok(launched(tool, &[])));
    for name in ["Plain", "Absent", "Shell"] {
        let (code, message) = scratch.app(name).unwrap_err();
        assert_eq!(code, ErrorCode::Io, "{name}: {message}");
        assert!(message.contains("no file that can be run"), "{message}");
    }
    for name in ["Sub", "Here", "Up"] {
        let (code, message) = scratch.app(name).unwrap_err();
        assert_eq!(code, ErrorCode::Unsupported, "{name}: {message}");
        assert!(message.contains("a path that is not whole"), "{message}");
        // `open` ends there too, before anything is started.
        let target = OpenTarget::App(name.to_owned());
        let failed = open_in(scratch.places.clone(), &target, 3, Duration::from_secs(5));
        assert_eq!(failed.unwrap_err().code, ErrorCode::Unsupported, "{name}");
    }
    // With no folder of `PATH` left, a name alone finds nothing.
    scratch.places.path.clear();
    assert_eq!(scratch.app("Named").unwrap_err().0, ErrorCode::Io);
}

#[test]
fn a_folder_goes_to_the_default_app_for_folders_as_one_argument() {
    let scratch = Scratch::new("folder");
    let files = scratch.program("files");
    let folder = scratch.at("a folder; $(x)");
    fs::create_dir_all(&folder).unwrap();
    fs::write(scratch.root.join("file.txt"), "").unwrap();
    let open = |path: &str| scratch.resolve(OpenTarget::Folder(path.to_owned()));
    let (code, message) = open(&folder).unwrap_err();
    assert_eq!(code, ErrorCode::Unsupported);
    assert!(message.contains("inode/directory"), "{message}");
    scratch.entry(
        "files.desktop",
        "Name=Files\nExec=files --open %F\nMimeType=inode/directory;",
    );
    scratch.entry(
        "viewer.desktop",
        "Name=Viewer\nExec=viewer\nMimeType=inode/directory;",
    );
    assert_eq!(open(&folder), Ok(launched(files, &["--open", &folder])));
    // With an app that opens folders set, each of these is refused for
    // what it is. `.` is a folder that is there, and is not a whole path.
    let (missing, file) = (scratch.at("missing/"), scratch.at("file.txt"));
    let whole = "is not a whole path";
    let refused = [
        (".", ErrorCode::InvalidCommand, whole),
        ("relative/folder", ErrorCode::InvalidCommand, whole),
        (
            missing.as_str(),
            ErrorCode::InvalidCommand,
            "no folder is at",
        ),
        (file.as_str(), ErrorCode::Unsupported, "is a file"),
    ];
    for (path, wanted, words) in refused {
        let (code, message) = open(path).unwrap_err();
        assert_eq!(code, wanted, "{path}: {message}");
        assert!(message.contains(words), "{path}: {message}");
    }
    scratch.defaults("inode/directory=viewer.desktop");
    let (code, message) = open(&folder).unwrap_err();
    assert_eq!(code, ErrorCode::Unsupported);
    assert!(message.contains("takes no folder"), "{message}");
}

#[test]
fn an_address_goes_to_the_app_for_its_scheme() {
    let scratch = Scratch::new("address");
    let browser = scratch.program("browser");
    let address = "HTTPS://Example.com/a?b=c&d";
    let open = |address: &str| scratch.resolve(OpenTarget::Address(address.to_owned()));
    scratch.entry("browser.desktop", "Name=Browser\nExec=browser %u");
    scratch.entry("files.desktop", "Name=Files\nExec=files %F");
    scratch.defaults("x-scheme-handler/https=browser.desktop\nx-scheme-handler/ftp=files.desktop");
    assert_eq!(open(address).unwrap_err().0, ErrorCode::Unsupported);
    scratch.entry(
        "browser.desktop",
        "Name=Browser\nExec=browser %u\nMimeType=x-scheme-handler/https;",
    );
    scratch.entry(
        "files.desktop",
        "Name=Files\nExec=files %F\nMimeType=x-scheme-handler/ftp;",
    );
    assert_eq!(open(address), Ok(launched(browser, &[address])));
    // An app that takes the paths of files gets no address.
    assert_eq!(
        open("ftp://example.com/").unwrap_err().0,
        ErrorCode::Unsupported
    );
    assert_eq!(open("file:///etc").unwrap_err().0, ErrorCode::Unsupported);
    assert_eq!(open("https:-rf").unwrap_err().0, ErrorCode::InvalidCommand);
}

#[test]
fn a_launch_runs_the_program_with_its_arguments_and_no_shell() {
    let scratch = Scratch::new("launch");
    let marker = scratch.at("made by $HOME; `x`");
    // In the file `\\$` and `\\`` are `$` and a backtick once both escapes
    // are undone, and a shell would have read them.
    let quoted = marker.replace('$', "\\\\$").replace('`', "\\\\`");
    scratch.entry(
        "touch.desktop",
        &format!("Name=Toucher\nExec=/usr/bin/touch \"{quoted}\""),
    );
    launch(&scratch.app("Toucher").unwrap(), &[]).unwrap();
    assert!(appears(Path::new(&marker)), "{marker}");
}

#[test]
fn a_launched_handler_gets_the_folder_and_the_address() {
    let scratch = Scratch::new("handlers");
    let folder = scratch.at("opened folder");
    fs::create_dir_all(&folder).unwrap();
    fs::write(scratch.root.join("source"), "").unwrap();
    let source = scratch.at("source");
    let made = scratch.at("made");
    scratch.entry(
        "files.desktop",
        &format!("Name=Files\nExec=/usr/bin/cp {source} %f\nMimeType=inode/directory;"),
    );
    scratch.entry(
        "browser.desktop",
        &format!(
            "Name=Browser\nExec=/usr/bin/mkdir -p {made}/%u\nMimeType=x-scheme-handler/https;"
        ),
    );
    let places = scratch.places.clone();
    let open = |target: OpenTarget| open_in(places.clone(), &target, 3, Duration::from_secs(5));
    open(OpenTarget::Folder(folder.clone())).unwrap();
    open(OpenTarget::Address("https://example.com/page".to_owned())).unwrap();
    assert!(appears(&Path::new(&folder).join("source")));
    assert!(appears(&Path::new(&made).join("https:/example.com/page")));
}

#[test]
fn a_program_that_is_not_there_is_an_io_error() {
    let missing = launched("/nowhere/offhand-no-such-program", &[]);
    assert_eq!(launch(&missing, &[]).unwrap_err().code, ErrorCode::Io);
}

#[test]
fn a_file_that_never_answers_ends_the_wait_at_the_limit() {
    let scratch = Scratch::new("stuck");
    let fifo = scratch.root.join("data/applications/stuck.desktop");
    let made = Command::new("/usr/bin/mkfifo").arg(&fifo).status().unwrap();
    assert!(made.success());
    let start = Instant::now();
    let target = OpenTarget::App("Anything".to_owned());
    let failed = open_in(
        scratch.places.clone(),
        &target,
        3,
        Duration::from_millis(300),
    );
    assert_eq!(failed.unwrap_err().code, ErrorCode::Io);
    assert!(start.elapsed() < Duration::from_secs(3));
    // Opening the pipe for writing lets the stuck read end.
    _ = fs::write(&fifo, "");
}
