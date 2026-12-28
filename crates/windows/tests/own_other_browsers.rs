//! Chrome and Firefox on a desktop of offhand's own, through a background
//! session: what of a page is read, `set`, `click`, `type` and `key`, and the
//! same with the window minimized. Edge has tests of its own (`own_browser`,
//! `own_page_keys`, `own_web_controls`). Ignored by default; run by hand with
//! `cargo test -p offhand-windows --test own_other_browsers -- --ignored --nocapture`.
//!
//! Each browser is started on a new profile in a temporary folder and shows
//! a page that this test serves to this computer alone (`own_page_site`). A
//! browser that is not installed is skipped, and the test says so. Nothing
//! comes onto the person's screen but the watch window. The element names are
//! the English ones.

#![cfg(windows)]

#[allow(dead_code)]
mod own_browser_edge;
#[allow(dead_code)]
mod own_desk;
#[allow(dead_code)]
mod own_page_site;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use offhand_core::actions::parse_batch;
use offhand_core::config::{Actions, Browser, Limits, Watch};
use offhand_core::desktop::Desktop;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::modes::Mode;
use offhand_core::perception::{Element, Role};
use offhand_core::platform::{Platform, Window, WindowHandle};
use offhand_core::safety::RiskRules;
use offhand_core::session::Session;
use offhand_windows::WindowsPlatform;
use own_browser_edge::{Job, start};
use own_desk::{all, in_front, same_front, wait_for};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Accessibility::{
    CUIAutomation8, IUIAutomation, TreeScope_Descendants, UIA_DocumentControlTypeId,
};

const TITLE: &str = "offhand page keys";
/// Firefox's first start on a new profile without a page about itself.
const PREFERENCES: &str = r#"
user_pref("browser.aboutwelcome.enabled", false);
user_pref("browser.startup.homepage_override.mstone", "ignore");
user_pref("browser.shell.checkDefaultBrowser", false);
user_pref("datareporting.policy.dataSubmissionEnabled", false);
user_pref("termsofuse.bypassNotification", true);
"#;

/// The browser at `place` in a folder of programs, or None with a line that
/// says it is not there.
fn installed(place: &str) -> Option<PathBuf> {
    let folders = ["ProgramFiles", "ProgramFiles(x86)", "LocalAppData"];
    let folders = folders.iter().filter_map(std::env::var_os);
    let mut places = folders.map(|folder| PathBuf::from(folder).join(place));
    let found = places.find(|place| place.exists());
    match &found {
        Some(program) => println!("RAN: {}, version {}", program.display(), version(program)),
        None => println!("SKIPPED: {place} is not installed, so nothing ran on it"),
    }
    found
}

/// What the program says its version is.
fn version(program: &Path) -> String {
    let ask = format!(
        "(Get-Item '{}').VersionInfo.ProductVersion",
        program.display()
    );
    let asked = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-Command", &ask])
        .output()
        .expect("Windows ships PowerShell");
    String::from_utf8_lossy(&asked.stdout).trim().to_owned()
}

/// A temporary folder, removed with what is in it.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let name = format!("offhand-{name}-{}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&folder).expect("the folder is made");
        Self(folder)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        // The browser's processes have just been ended, and let go of its
        // files a moment later.
        _ = wait_for(|| std::fs::remove_dir_all(&self.0).ok());
    }
}

/// A platform on a desktop of its own that the person is shown.
fn platform() -> (WindowsPlatform, String) {
    let platform = WindowsPlatform::on_own_desktop(Duration::from_secs(5));
    let mut platform = platform.expect("Windows makes a desktop and UI Automation starts");
    let shown = platform.show_own_desktop(&Watch::default());
    shown.expect("the watch window is made");
    let desktop = platform.own_desktop().expect("it has a desktop").to_owned();
    (platform, desktop)
}

fn window(platform: &mut WindowsPlatform, is: impl Fn(&Window) -> bool) -> WindowHandle {
    let mut listed = || {
        let windows = platform
            .windows()
            .expect("the desktop's windows are listed");
        windows.into_iter().find(&is).map(|window| window.handle)
    };
    let found = (0..4).find_map(|_| wait_for(&mut listed));
    found.expect("the browser shows its window")
}

/// A session on the window of a browser that shows the page. Its fields are
/// dropped in this order, so the browser is gone before its folder.
struct Desk {
    session: Session,
    platform: WindowsPlatform,
    window: WindowHandle,
    front: (usize, u32),
    _job: Job,
    _folder: Folder,
}

impl Desk {
    /// Starts `program` with `arguments`, which are given its profile folder
    /// and the page's address, and waits for the page.
    fn new(program: &Path, folder: Folder, arguments: impl Fn(&Path, &str) -> String) -> Self {
        let (front, job) = (in_front(), Job::new());
        let (mut platform, desktop) = platform();
        let arguments = arguments(&folder.0, &own_page_site::serve());
        start(&job, &desktop, program, &arguments).expect("the browser starts");
        let window = window(&mut platform, |window| window.title.starts_with(TITLE));
        let rules = RiskRules::new(&[], &[], &["http".to_owned()]).expect("the rules are valid");
        let (limits, actions) = (Limits::default(), Actions::default());
        let session = Session::unbound(Mode::Background, rules, limits, actions);
        let mut session = session
            .on_desktop(Desktop::Own)
            .expect("it takes the desktop");
        session.bind(window).expect("the session had none");
        let mut desk = Self {
            session,
            platform,
            window,
            front,
            _job: job,
            _folder: folder,
        };
        desk.until("the page is read", |page| {
            page.iter().any(|e| e.name == "Inner")
        });
        desk
    }

    /// A read that the browser does not answer in time is asked for again, and
    /// the test says so. Firefox answers nothing for some seconds soon after it
    /// starts, in every run, and in some for longer than the platform waits.
    fn read(&mut self) -> (u64, Vec<Element>) {
        let read = wait_for(|| match self.session.observe(&mut self.platform) {
            Ok((number, snapshot)) => Some((number, snapshot.elements().to_vec())),
            Err(error) => {
                println!("NOT ANSWERED: {error}");
                None
            }
        });
        read.expect("the window is read")
    }

    /// Waits until what is read `is` as said.
    fn until(&mut self, what: &str, is: impl Fn(&[Element]) -> bool) {
        let mut last = Vec::new();
        let held = wait_for(|| {
            last = self.read().1;
            is(&last).then_some(())
        });
        let page = last.iter().map(|e| (e.role, &e.name, &e.value));
        assert!(held.is_some(), "{what}: {:?}", page.collect::<Vec<_>>());
    }

    /// Waits until the control `name` holds `value`.
    fn holds(&mut self, name: &str, value: &str) {
        self.until(&format!("{name} holds {value:?}"), |page| {
            let mut named = page.iter().filter(|e| e.name == name);
            named.any(|e| e.value.as_deref() == Some(value))
        });
    }

    /// Waits until the page's note of what it was told is `keys`.
    fn told(&mut self, keys: &str) {
        self.until(&format!("the page says {keys:?}"), |page| {
            page.iter().any(|e| e.name == keys)
        });
    }

    fn runs(&mut self, lines: &str) -> Option<Error> {
        let (number, _) = self.read();
        let batch = parse_batch(lines, 10).expect("the lines parse");
        let started = Instant::now();
        let ran = self.session.run(&mut self.platform, number, &batch);
        let stopped = ran.expect("the batch runs").stopped.map(|stop| stop.error);
        println!(
            "TIMING: {lines:?}: {:.0?}, stopped {stopped:?}",
            started.elapsed()
        );
        same_front(self.front);
        stopped
    }

    fn does(&mut self, lines: &str) {
        assert_eq!(self.runs(lines), None, "{lines}");
    }

    fn refuses(&mut self, lines: &str, code: ErrorCode, why: &str) {
        let stopped = self.runs(lines);
        let error = stopped.unwrap_or_else(|| panic!("{lines} ran"));
        assert_eq!(error.code, code, "{lines}: {error}");
        assert!(error.message.contains(why), "{lines}: {error}");
    }

    /// The framework each document of the window is of.
    fn frameworks(&self) -> Vec<String> {
        // SAFETY: COM runs on this thread, which made the platform; each call
        // is on a live COM object, and the handle names a window or fails.
        let documents = || unsafe {
            let automation: IUIAutomation =
                CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
            let window = automation.ElementFromHandle(HWND(self.window.0 as usize as *mut _))?;
            let found =
                window.FindAll(TreeScope_Descendants, &automation.ControlViewCondition()?)?;
            let elements = (0..found.Length()?).map(|at| found.GetElement(at));
            let elements = elements.collect::<windows::core::Result<Vec<_>>>()?;
            let documents = elements.iter().filter(|element| {
                element
                    .CurrentControlType()
                    .is_ok_and(|kind| kind == UIA_DocumentControlTypeId)
            });
            let framework = documents.map(|document| document.CurrentFrameworkId());
            let named = framework.map(|name| name.map(|name| String::from_utf16_lossy(&name)));
            named.collect::<windows::core::Result<Vec<_>>>()
        };
        documents().expect("the documents are read")
    }

    /// What both browsers do with a page, in front of nobody.
    fn works(&mut self, framework: &str) {
        let of = self.frameworks();
        assert!(
            !of.is_empty() && of.iter().all(|of| of == framework),
            "{of:?}"
        );
        self.does("set \"Field\" \"by set\"");
        self.holds("Field", "by set");
        self.does("click \"Press me\"");
        self.told("keys: [pressed]");
        self.does("set \"Choice\" \"salt\"");
        self.holds("Choice", "salt");
        self.refuses(
            "set \"Choice\" \"pepper\"",
            ErrorCode::Unsupported,
            "no option",
        );
        self.until("the list is closed again, as it was", |page| {
            let mut lists = page.iter().filter(|e| e.name == "Choice");
            lists.any(|e| e.value.as_deref() == Some("salt") && e.state.expanded == Some(false))
        });
        self.does("set \"Inner\" \"in a frame\"");
        self.holds("Inner", "in a frame");
        println!("RAN: a field, a button, a list and a field of a frame, of {framework}");
    }
}

#[test]
#[ignore = "makes a desktop of its own and starts Chrome on it, where it is installed"]
fn chrome_is_worked_like_edge() {
    let Some(program) = installed("Google/Chrome/Application/chrome.exe") else {
        return;
    };
    let mut desk = Desk::new(&program, Folder::new("chrome"), |folder, page| {
        let settings = Browser::default();
        let flags: Vec<&str> = settings.flags().collect();
        let (folder, flags) = (folder.display(), flags.join(" "));
        format!("--user-data-dir=\"{folder}\" {flags} \"{page}\"")
    });
    desk.works("Chrome");
    desk.does("set \"Field\" \"\"\nfocus \"Field\"\ntype \"typed é 😀\"");
    desk.holds("Field", "typed é 😀");
    desk.does("focus \"Field\"\nkey backspace");
    desk.holds("Field", "typed é ");
    desk.told("keys: [pressed] Backspace@Field");
    println!("RAN: a text and a key posted to Chrome's window reached the field");

    // Chrome puts the page of a minimized window into its tree only when the
    // next thing is asked of it, so what a line did is looked for after the
    // window is back.
    desk.does("window minimize");
    desk.does("set \"Field\" \"while small\"");
    desk.does("click \"Press me\"");
    for line in ["type \"lost\"", "key backspace", "type \"lost\""] {
        let lines = format!("focus \"Field\"\n{line}");
        desk.refuses(&lines, ErrorCode::Refused, "`window restore` first");
    }
    desk.does("window restore");
    desk.told("keys: [pressed] Backspace@Field [pressed]");
    desk.holds("Field", "while small");
    println!("RAN: minimized, `set` and a press did their work, and no key was posted");
}

#[test]
#[ignore = "makes a desktop of its own and starts Firefox on it, where it is installed"]
fn firefox_is_read_set_and_pressed_and_takes_no_keys() {
    let Some(program) = installed("Mozilla Firefox/firefox.exe") else {
        return;
    };
    let folder = Folder::new("firefox");
    std::fs::write(folder.0.join("user.js"), PREFERENCES).expect("the preferences are written");
    let mut desk = Desk::new(&program, folder, |folder, page| {
        format!("-no-remote -profile \"{}\" \"{page}\"", folder.display())
    });
    desk.works("Gecko");
    let link = |e: &Element| e.role == Role::Link && e.name == "Other tab";
    let (_, page) = desk.read();
    let link = page
        .iter()
        .find(|e| link(e))
        .expect("the page has its link");
    assert!(!link.capabilities.set_value, "nothing sets a link");
    for line in ["type \"x\"", "key backspace"] {
        let lines = format!("focus \"Field\"\n{line}");
        desk.refuses(&lines, ErrorCode::Unsupported, "`set #N \"text\"`");
    }
    desk.does("window minimize");
    desk.does("set \"Field\" \"while small\"");
    desk.does("click \"Press me\"");
    desk.holds("Field", "while small");
    desk.told("keys: [pressed] [pressed]");
    desk.does("window restore");
    println!("RAN: minimized, `set` and a press did their work");

    // The first page stays in Firefox's tree, at the place of the second.
    desk.does("click \"Other tab\"");
    desk.until("the page in front is read", |page| {
        page.iter().any(|e| e.name == "Front")
    });
    desk.until("the page behind is not", |page| {
        !page
            .iter()
            .any(|e| ["Field", "Press me"].contains(&e.name.as_str()))
    });
    assert!(desk.frameworks().len() > 1, "Firefox lists it all the same");
    desk.does("set \"Front\" \"in front\"");
    desk.holds("Front", "in front");
    println!("RAN: a page of a tab behind was left out");
}

/// How much longer a snapshot takes for a window that a browser engine draws
/// and that has no page, as Firefox's to choose a profile.
#[test]
#[ignore = "makes a desktop of its own and starts Firefox on it, where it is installed"]
fn a_browser_window_with_no_page_is_read_six_times() {
    let Some(program) = installed("Mozilla Firefox/firefox.exe") else {
        return;
    };
    let job = Job::new();
    let (mut platform, desktop) = platform();
    let started = start(&job, &desktop, &program, "-no-remote -ProfileManager");
    started.expect("the browser starts");
    let window = window(&mut platform, |window| !window.title.is_empty());
    let mut took = |reads| {
        platform.set_page_reads(reads, Duration::from_millis(50));
        // The first makes the browser build what it lists.
        _ = platform.snapshot(window);
        let started = Instant::now();
        let root = platform.snapshot(window).expect("the window is read");
        assert!(root.state.page_unread, "it has no page");
        assert!(all(&root).iter().any(|e| e.role == Role::Button));
        started.elapsed()
    };
    let (once, six) = (took(1), took(6));
    println!("RAN: read once in {once:.0?}, and with the default six reads in {six:.0?}");
}
