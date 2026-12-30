//! The stand-in app of `electron.rs` and a background session on its window,
//! for both desktops: the start, the first read, and the lines that are the
//! same on both.

use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Instant;

use offhand_core::actions::parse_batch;
use offhand_core::config::{Actions, Config, Limits};
use offhand_core::desktop::Desktop;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::modes::Mode;
use offhand_core::perception::{Element, Role};
use offhand_core::platform::{Platform, WindowHandle};
use offhand_core::session::Session;
use offhand_windows::WindowsPlatform;

use crate::own_browser_edge::{Job, start};
use crate::own_desk::wait_for;
use crate::own_input_person::Watched;

/// Names the program file of Electron. GitHub's workflow sets it.
const ELECTRON: &str = "OFFHAND_TEST_ELECTRON";
/// What has Chromium make the elements of its pages whoever asks.
const SWITCH: &str = "--force-renderer-accessibility";
/// The title of the app's window, before and after its page is there.
const TITLE: &str = "offhand electron";

pub const FIELD: (Role, &str) = (Role::TextField, "Field");
const BUTTON: (Role, &str) = (Role::Button, "Press");
const BOX: (Role, &str) = (Role::CheckBox, "Box");
const LIST: (Role, &str) = (Role::List, "Trees");
const OPTION: (Role, &str) = (Role::ListItem, "Elm");
/// The last text of the app's page.
const END: &str = "the end";

/// The program file of Electron. None, with a line that says so, where no
/// file is named: nothing is started then.
pub fn electron() -> Option<PathBuf> {
    let named = std::env::var_os(ELECTRON).map(PathBuf::from);
    let named = named.filter(|file| file.is_file());
    if named.is_none() {
        println!("NOT VERIFIED: {ELECTRON} names no file, so no Electron app was started");
    }
    named
}

/// The app, in a job of the test's. It is ended when this is dropped, and
/// the folder of what it stored is removed.
pub struct App {
    job: Job,
    data: PathBuf,
}

impl App {
    /// Starts it on `desktop`, with `web` as the address its page can go to.
    fn start(electron: &Path, desktop: &str, web: &str, switch: bool) -> Self {
        static STARTS: AtomicU32 = AtomicU32::new(0);
        let count = STARTS.fetch_add(1, Ordering::Relaxed);
        let name = format!("offhand-electron-{}-{count}", std::process::id());
        let data = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&data).expect("the app's folder is made");
        let app = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/electron/app");
        let switch = if switch { SWITCH } else { "" };
        let arguments = format!("{switch} \"{app}\" {web} \"{}\"", data.display());
        let job = Job::new();
        start(&job, desktop, electron, &arguments).expect("Electron starts");
        Self { job, data }
    }
}

impl Drop for App {
    fn drop(&mut self) {
        self.job.end();
        // Its processes hold the folder for a moment after they are ended.
        _ = wait_for(|| std::fs::remove_dir_all(&self.data).ok());
    }
}

/// A background session on the app's window, and the snapshot last read.
pub struct Desk {
    pub platform: WindowsPlatform,
    session: Session,
    number: u64,
    elements: Vec<Element>,
}

impl Desk {
    pub fn observe(&mut self) -> Result<(), Error> {
        let (number, snapshot) = self.session.observe(&mut self.platform)?;
        (self.number, self.elements) = (number, snapshot.elements().to_vec());
        Ok(())
    }

    /// Observes until `is` holds, for ten seconds at most. Whether it did.
    pub fn until(&mut self, is: impl Fn(&Self) -> bool) -> bool {
        wait_for(|| (self.observe().is_ok() && is(self)).then_some(())).is_some()
    }

    pub fn find(&self, (role, name): (Role, &str)) -> Option<&Element> {
        let named = |element: &&Element| element.role == role && element.name == name;
        self.elements.iter().find(named)
    }

    /// What `of` holds, and nothing where it is not listed.
    pub fn value(&self, of: (Role, &str)) -> String {
        let value = self.find(of).and_then(|element| element.value.clone());
        value.unwrap_or_default()
    }

    /// The page's own line that starts with `start`, after that start.
    pub fn line(&self, start: &str) -> &str {
        let mut names = self.elements.iter().map(|element| element.name.as_str());
        let line = names.find_map(|name| name.strip_prefix(start));
        line.unwrap_or("nothing, for that line is not listed")
            .trim()
    }

    /// How many elements of each role the snapshot has.
    fn by_role(&self) -> String {
        let mut count = BTreeMap::new();
        for element in &self.elements {
            *count.entry(format!("{:?}", element.role)).or_insert(0_u32) += 1;
        }
        format!("{} elements, {count:?}", self.elements.len())
    }

    /// Observes and runs `lines`, in which `{}` stands for the element `on`,
    /// with a line that says how `what` went: `REFUSED` for what a session
    /// refuses or would ask a person about. True when every line ran.
    pub fn does(&mut self, what: &str, lines: &str, on: (Role, &str)) -> bool {
        let listed = self.observe().ok().and_then(|()| self.find(on));
        let Some(id) = listed.map(|element| element.id) else {
            let named = self.elements.iter().filter(|element| element.name == on.1);
            let roles: Vec<Role> = named.map(|element| element.role).collect();
            println!(
                "NOT VERIFIED: no {:?} named {:?} is listed, so {what} was not run; what has \
                 that name is listed as {roles:?}",
                on.0, on.1
            );
            return false;
        };
        let batch = parse_batch(&lines.replace("{}", &format!("#{id}")), 10);
        let batch = batch.expect("the lines parse");
        let began = Instant::now();
        let stopped = match self.session.run(&mut self.platform, self.number, &batch) {
            Ok(ran) => ran.stopped.map(|stop| stop.error),
            Err(error) => Some(error),
        };
        let took = began.elapsed();
        let Some(error) = stopped else {
            println!("RAN: {what} ran in {took:.0?}");
            return true;
        };
        let by_design = [ErrorCode::Refused, ErrorCode::NeedsConfirm].contains(&error.code);
        let said = if by_design { "REFUSED" } else { "NOT VERIFIED" };
        println!(
            "{said}: {what} stopped after {took:.0?} with {}: {error}",
            error.code.as_str()
        );
        false
    }
}

/// A background session at the default rules, bound to `window`, that may
/// put no question to anybody: nobody is at a runner to answer one.
fn session(window: WindowHandle, own: bool) -> Session {
    let rules = Config::default().risk_rules();
    let rules = rules.expect("the default rules are valid");
    let session = Session::unbound(
        Mode::Background,
        rules,
        Limits::default(),
        Actions::default(),
    );
    let mut session = session.with_questions(0);
    if own {
        let there = session.on_desktop(Desktop::Own);
        session = there.expect("background mode takes the desktop");
    }
    session.bind(window).expect("the session had none");
    session
}

/// Says what the first `observe` of the window read and how long the page
/// took to be read whole. Whether it was.
fn first_read(desk: &mut Desk, how: &str) -> bool {
    let began = Instant::now();
    let first = desk.observe();
    let took = began.elapsed();
    match first {
        Ok(()) => {
            let root = desk.elements.first().map(|root| root.state);
            println!(
                "MEASURED: {how}, the first `observe` took {took:.0?} and read {}; the field is \
                 among them: {}; of the page its root says unread: {:?}, withheld: {:?}",
                desk.by_role(),
                desk.find(FIELD).is_some(),
                root.map(|state| state.page_unread),
                root.map(|state| state.page_withheld)
            );
        }
        Err(error) => {
            let code = error.code.as_str();
            println!(
                "MEASURED: {how}, the first `observe` ended after {took:.0?} with {code}: {error}"
            );
        }
    }
    let whole = desk.until(|desk| desk.elements.iter().any(|element| element.name == END));
    println!(
        "MEASURED: {how}, the whole page was read within ten seconds: {whole}, {:.1?} after the \
         first `observe` began; that read has {}",
        began.elapsed(),
        desk.by_role()
    );
    whole
}

/// Starts the app on `desktop`, as any Electron app is started and, where
/// its page is not read then, once more with the switch. Says under which
/// app's name its window is listed and what was read. None, with a line
/// that says so, when the page was read after neither start.
pub fn opened(
    electron: &Path,
    desktop: &str,
    web: &str,
    mut platform: WindowsPlatform,
    own: bool,
) -> Option<(App, Desk)> {
    let mut before = None;
    for (switch, how) in [
        (false, "started as any Electron app is"),
        (true, "started with --force-renderer-accessibility"),
    ] {
        let began = Instant::now();
        let app = App::start(electron, desktop, web, switch);
        // A first start can take longer than one wait.
        let window = (0..3).find_map(|_| {
            wait_for(|| {
                let mut listed = platform.windows().ok()?.into_iter();
                listed.find(|one| one.title == TITLE && Some(one.handle) != before)
            })
        });
        let window = window.expect("Electron shows its window");
        println!(
            "MEASURED: {how}, its window is listed {:.1?} after the start, as a window of the \
             app {:?}",
            began.elapsed(),
            window.app
        );
        let mut desk = Desk {
            platform,
            session: session(window.handle, own),
            number: 0,
            elements: Vec::new(),
        };
        if first_read(&mut desk, how) {
            return Some((app, desk));
        }
        drop(app);
        (before, platform) = (Some(window.handle), desk.platform);
    }
    println!("NOT VERIFIED: the page was read after neither start, so no line was run");
    None
}

/// An element for a line a test prints.
fn said(desk: &Desk, of: (Role, &str)) -> String {
    desk.find(of).map_or_else(
        || "not listed".to_owned(),
        |element| {
            let (can, state) = (element.capabilities, element.state);
            format!(
                "#{} holding {:?}, checked {:?}, selected {:?}, can press: {}, set: {}, toggle: \
                 {}, select: {}, focus: {}",
                element.id,
                element.value,
                state.checked,
                state.selected,
                can.press,
                can.set_value,
                can.toggle,
                can.select,
                can.focus
            )
        },
    )
}

/// The lines that need no keyboard, each with what was read back after it.
pub fn acts(desk: &mut Desk) {
    println!(
        "MEASURED: the field: {}; the button: {}; the box: {}; the list: {}; its second option: {}",
        said(desk, FIELD),
        said(desk, BUTTON),
        said(desk, BOX),
        said(desk, LIST),
        said(desk, OPTION)
    );
    if desk.does("`set` on the field", "set {} \"moved\"", FIELD) {
        let holds = desk.until(|desk| desk.value(FIELD) == "moved");
        let told = desk.line("told:");
        println!(
            "MEASURED: read back, the field holds what was set: {holds}; the page says {told:?}"
        );
    }
    if desk.does("`click` on the button", "click {}", BUTTON) {
        let pressed = desk.until(|desk| desk.line("told:").contains("pressed"));
        println!("MEASURED: the page says that its button was pressed: {pressed}");
    }
    if desk.does("`toggle` on the box", "toggle {}", BOX) {
        let checked = |desk: &Desk| desk.find(BOX).and_then(|found| found.state.checked);
        let is = desk.until(|desk| checked(desk) == Some(true));
        let told = desk.line("told:");
        println!("MEASURED: read back, the box is checked: {is}; the page says {told:?}");
    }
    if desk.does(
        "`select` on the second option of the list",
        "select {}",
        OPTION,
    ) {
        let selected = |desk: &Desk| desk.find(OPTION).and_then(|found| found.state.selected);
        let is = desk.until(|desk| selected(desk) == Some(true));
        let told = desk.line("told:");
        println!("MEASURED: read back, that option is selected: {is}; the page says {told:?}");
    }
}

/// Ends `watch` and says whether the person's window in front, the window
/// with their keyboard and their pointer were theirs all the time it looked.
/// The watch itself says what changed, as it does where a test is held to it.
pub fn stayed(when: &str, watch: Watched) {
    match catch_unwind(AssertUnwindSafe(|| watch.same_throughout())) {
        Ok(looks) => println!(
            "MEASURED: {when}, the person's window in front, their keyboard and their pointer \
             stayed theirs: true, in {looks} looks"
        ),
        Err(_) => println!(
            "MEASURED: {when}, the person's window in front, their keyboard and their pointer \
             stayed theirs: false; the lines before this one say which changed"
        ),
    }
}
