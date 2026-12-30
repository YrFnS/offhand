//! The stand-in app of `electron.rs` and a background session on its window,
//! for both desktops: the start, the first read, and the lines that are the
//! same on both.

use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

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
use crate::own_desk::{on_the_persons_desktop, runs, wait_for};
use crate::own_input_person::Watched;

/// Names the program file of Electron. GitHub's workflow sets it.
const ELECTRON: &str = "OFFHAND_TEST_ELECTRON";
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
    /// The process that was started.
    process: u32,
}

impl App {
    /// Starts it on `desktop` with `switches`, and with `web` as the address
    /// its page can go to. The address is its last argument: Electron ends
    /// at once, having shown nothing, when any argument follows one that
    /// reads as an address (`CheckCommandLineArguments` in its
    /// `shell/app/command_line_args.cc`).
    fn start(electron: &Path, desktop: &str, web: &str, switches: &str) -> Self {
        static STARTS: AtomicU32 = AtomicU32::new(0);
        let count = STARTS.fetch_add(1, Ordering::Relaxed);
        let name = format!("offhand-electron-{}-{count}", std::process::id());
        let data = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&data).expect("the app's folder is made");
        let app = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/electron/app");
        let arguments = format!("{switches} \"{app}\" \"{}\" {web}", data.display());
        let job = Job::new();
        let process = start(&job, desktop, electron, &arguments).expect("Electron starts");
        Self { job, data, process }
    }

    /// Says what is seen of a start that listed no window in the wait for
    /// one: whether its process still runs, and what each desktop lists.
    fn unseen(&self, platform: &mut WindowsPlatform, how: &str, own: bool) {
        // By the name of its app alone: a title may be a person's.
        let there = platform.windows().map(|windows| {
            let named = windows.into_iter().map(|one| one.app);
            named.collect::<Vec<_>>()
        });
        println!(
            "MEASURED: {how}, no window of it is listed within ten seconds; its process still \
             runs: {}; the desktop it was started on lists windows of the apps {there:?}",
            runs(self.process)
        );
        if !own {
            return;
        }
        let theirs = on_the_persons_desktop(|| {
            let mut person = WindowsPlatform::new(Duration::from_secs(5)).ok()?;
            let apps = person.apps().ok()?.into_iter();
            let ours = apps.filter(|app| app.name.eq_ignore_ascii_case("electron"));
            Some(ours.map(|app| app.windows).sum::<usize>())
        });
        println!(
            "MEASURED: {how}, windows of an app called electron on the person's desktop: {theirs:?}"
        );
        if theirs.is_some_and(|windows| windows > 0) {
            println!(
                "NOT VERIFIED: A WINDOW OF ELECTRON IS ON THE PERSON'S DESKTOP after a start that \
                 named the agent's own; the app is ended now, and its window with it"
            );
        }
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

/// Starts the app on `desktop` with each of `variants` in turn, which are
/// switches for it, until one start lists its window: the first is none, as
/// any Electron app is started. Each start has ten seconds for its window,
/// which on the person's desktop of GitHub's runner took a third of one.
/// Says under which app's name the window is listed and what was read. None,
/// with lines that say so, when no start listed a window, and when the page
/// of the one that did was not read.
pub fn opened(
    electron: &Path,
    desktop: &str,
    web: &str,
    mut platform: WindowsPlatform,
    own: bool,
    variants: &[&str],
) -> Option<(App, Desk)> {
    for switches in variants {
        let how = match *switches {
            "" => "started as any Electron app is".to_owned(),
            switches => format!("started with {switches}"),
        };
        let began = Instant::now();
        let app = App::start(electron, desktop, web, switches);
        let window = wait_for(|| {
            let mut listed = platform.windows().ok()?.into_iter();
            listed.find(|one| one.title == TITLE)
        });
        let Some(window) = window else {
            app.unseen(&mut platform, &how, own);
            continue;
        };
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
        if first_read(&mut desk, &how) {
            return Some((app, desk));
        }
        println!("NOT VERIFIED: {how}, its page was not read, so no line was run");
        return None;
    }
    println!(
        "MEASURED: no start of the app listed a window on that desktop, of those with the \
         switches {variants:?}, so no line was run"
    );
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
/// Whether every one ran and took effect.
pub fn acts(desk: &mut Desk) -> bool {
    println!(
        "MEASURED: the field: {}; the button: {}; the box: {}; the list: {}; its second option: {}",
        said(desk, FIELD),
        said(desk, BUTTON),
        said(desk, BOX),
        said(desk, LIST),
        said(desk, OPTION)
    );
    let set = desk.does("`set` on the field", "set {} \"moved\"", FIELD) && {
        let holds = desk.until(|desk| desk.value(FIELD) == "moved");
        let told = desk.line("told:");
        println!(
            "MEASURED: read back, the field holds what was set: {holds}; the page says {told:?}"
        );
        holds
    };
    let pressed = desk.does("`click` on the button", "click {}", BUTTON) && {
        let pressed = desk.until(|desk| desk.line("told:").contains("pressed"));
        println!("MEASURED: the page says that its button was pressed: {pressed}");
        pressed
    };
    let checked = desk.does("`toggle` on the box", "toggle {}", BOX) && {
        let checked = |desk: &Desk| desk.find(BOX).and_then(|found| found.state.checked);
        let is = desk.until(|desk| checked(desk) == Some(true));
        let told = desk.line("told:");
        println!("MEASURED: read back, the box is checked: {is}; the page says {told:?}");
        is
    };
    let what = "`select` on the second option of the list";
    let selected = desk.does(what, "select {}", OPTION) && {
        let selected = |desk: &Desk| desk.find(OPTION).and_then(|found| found.state.selected);
        let is = desk.until(|desk| selected(desk) == Some(true));
        let told = desk.line("told:");
        println!("MEASURED: read back, that option is selected: {is}; the page says {told:?}");
        is
    };
    set && pressed && checked && selected
}

/// Ends `watch` and says whether the person's window in front, the window
/// with their keyboard and their pointer were theirs all the time it looked,
/// which it gives too. The watch itself says what changed, as it does where
/// a test is held to it.
pub fn stayed(when: &str, watch: Watched) -> bool {
    let looked = catch_unwind(AssertUnwindSafe(|| watch.same_throughout()));
    match &looked {
        Ok(looks) => println!(
            "MEASURED: {when}, the person's window in front, their keyboard and their pointer \
             stayed theirs: true, in {looks} looks"
        ),
        Err(_) => println!(
            "MEASURED: {when}, the person's window in front, their keyboard and their pointer \
             stayed theirs: false; the lines before this one say which changed"
        ),
    }
    looked.is_ok()
}
