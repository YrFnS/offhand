//! Measurements, not checks: kinds of window on the person's desktop that had
//! never been read or acted on (issues 210 and 214). Ignored by default; run
//! by hand with
//! `cargo test -p offhand-windows --test person_kinds -- --ignored --nocapture`.
//!
//! 1. The Save As dialog of Windows and a message box, each opened by a
//!    window of the test's own that Windows PowerShell makes
//!    (`person_kinds/window.ps1`). A background session at the default risk
//!    rules that may put no question to anybody reads them, sets the file
//!    name and reads it back, and presses Cancel on each. The dialog opens
//!    in an empty folder that the test makes and removes.
//! 2. A window of a program run as administrator, with offhand not
//!    (`person_kinds/above.rs`).
//!
//! Each prints lines that begin with `RAN`, `MEASURED`, `REFUSED` or `NOT
//! VERIFIED`, which say what was asked and what was seen. None is held to an
//! answer: a test fails only where it cannot be set up. The windows show on
//! the person's screen for some seconds, and the dialogs may take the front.
//! The element names are the English ones.

#![cfg(windows)]

#[path = "person_kinds/above.rs"]
mod above;
#[path = "person_kinds/below.rs"]
mod below;
#[allow(dead_code)]
mod common;

use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

use common::{desktop, wait_for, windows};
use offhand_core::actions::parse_batch;
use offhand_core::config::{Actions, Config, Limits};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::modes::Mode;
use offhand_core::perception::{Element, Filter, Role};
use offhand_core::platform::{Platform, WindowHandle};
use offhand_core::session::Session;
use offhand_windows::WindowsPlatform;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

/// Set for the PowerShell that shows the window: the folder its dialog
/// opens in.
const FOLDER: &str = "OFFHAND_TEST_FOLDER";
/// What the line before a window that its window owns ends with.
const IN_FRONT: &str = "in front of the window:";

/// The process that shows the window, and the folder its dialog opens in:
/// the one is stopped and the other removed when the test ends, however it
/// ends.
struct Fixture(Child, PathBuf);

impl Drop for Fixture {
    fn drop(&mut self) {
        _ = self.0.kill();
        _ = self.0.wait();
        _ = std::fs::remove_dir_all(&self.1);
    }
}

/// A session on the window, and the snapshot it last read.
struct Desk {
    platform: WindowsPlatform,
    session: Session,
    window: WindowHandle,
    number: u64,
    elements: Vec<Element>,
    text: String,
}

impl Desk {
    fn observe(&mut self) -> Result<(), Error> {
        let (number, snapshot) = self.session.observe(&mut self.platform)?;
        let view = snapshot.view(&Filter::default(), &Limits::default())?;
        self.text = view.to_text();
        (self.number, self.elements) = (number, snapshot.elements().to_vec());
        Ok(())
    }

    /// Observes until `is` holds, for ten seconds at most. Whether it did.
    fn until(&mut self, is: impl Fn(&Self) -> bool) -> bool {
        wait_for(|| (self.observe().is_ok() && is(self)).then_some(())).is_some()
    }

    /// Whether the snapshot begins with a window that the window owns.
    fn has_in_front(&self) -> bool {
        let first = self.text.lines().next();
        first.is_some_and(|line| line.ends_with(IN_FRONT))
    }

    /// What the snapshot lists before the window's own elements.
    fn in_front(&self) -> &str {
        let front = self.text.split("the window behind it:").next();
        front.unwrap_or_default().trim_end()
    }

    /// The first element with `role` whose name starts with `name`.
    fn find(&self, role: Role, name: &str) -> Option<Element> {
        let named = |element: &&Element| element.role == role && element.name.starts_with(name);
        self.elements.iter().find(named).cloned()
    }

    /// What the window's own line says after "told:".
    fn told(&self) -> &str {
        let mut names = self.elements.iter().map(|element| element.name.as_str());
        let told = names.find_map(|name| name.strip_prefix("told:"));
        told.unwrap_or("nothing, for its line is not listed").trim()
    }

    /// Runs `lines` against the snapshot last read. What stopped them, or
    /// None when every one ran.
    fn run(&mut self, lines: &str) -> Option<Error> {
        let batch = parse_batch(lines, 10).expect("the lines parse");
        match self.session.run(&mut self.platform, self.number, &batch) {
            Ok(ran) => ran.stopped.map(|stop| stop.error),
            Err(error) => Some(error),
        }
    }

    /// `run`, with a line that says how `what` went: `REFUSED` for what a
    /// session refuses or would ask a person about, which is by design.
    /// True when every line ran.
    fn does(&mut self, what: &str, lines: &str) -> bool {
        let Some(error) = self.run(lines) else {
            println!("RAN: {what} ran");
            return true;
        };
        let by_design = [ErrorCode::Refused, ErrorCode::NeedsConfirm].contains(&error.code);
        let said = if by_design { "REFUSED" } else { "NOT VERIFIED" };
        println!(
            "{said}: {what} stopped with {}: {error}",
            error.code.as_str()
        );
        false
    }

    /// Presses the window's button called `button`, which opens `what`. A
    /// press that was stopped may have opened it all the same, so both are
    /// told. False, with a line that says so, when none came.
    fn opens(&mut self, button: &str, what: &str) -> bool {
        let found = self
            .observe()
            .ok()
            .and_then(|()| self.find(Role::Button, button));
        let Some(found) = found else {
            println!(
                "NOT VERIFIED: the window lists no button {button:?}, so {what} was not opened"
            );
            return false;
        };
        let press = format!("the press that opens {what}");
        self.does(&press, &format!("click #{}", found.id));
        let came = self.until(Self::has_in_front);
        if !came {
            println!("NOT VERIFIED: {what} was not listed in front of the window in ten seconds");
        }
        came
    }
}

/// An element for a line a test prints.
fn said(element: Option<&Element>) -> String {
    element.map_or_else(
        || "not listed".to_owned(),
        |element| {
            let can = element.capabilities;
            format!(
                "#{} {:?} {:?} holding {:?}, press: {}, set: {}",
                element.id, element.role, element.name, element.value, can.press, can.set_value
            )
        },
    )
}

/// The field of the dialog that takes the file's name: the field itself,
/// or the box with a list that it is in.
fn name_field(desk: &Desk) -> Option<Element> {
    let field = desk.find(Role::TextField, "File name");
    field.or_else(|| desk.find(Role::ComboBox, "File name"))
}

/// Sets the dialog's field to `name` and reads it back.
fn names(desk: &mut Desk, name: &str) {
    let what = "`set` of a file name in the dialog's field";
    let Some(field) = desk.observe().ok().and_then(|()| name_field(desk)) else {
        println!(
            "NOT VERIFIED: the dialog lists no field for the file's name, so {what} was not run"
        );
        return;
    };
    if !desk.does(what, &format!("set #{} \"{name}\"", field.id)) {
        return;
    }
    let holds =
        desk.until(|desk| name_field(desk).is_some_and(|now| now.value.as_deref() == Some(name)));
    println!("MEASURED: read back after {what}, the field holds what was set: {holds}");
}

/// Presses the dialog's Cancel and says what came of it.
fn cancels(desk: &mut Desk, what: &str) {
    let cancel = desk
        .observe()
        .ok()
        .and_then(|()| desk.find(Role::Button, "Cancel"));
    let Some(cancel) = cancel else {
        println!("NOT VERIFIED: {what} lists no button \"Cancel\"");
        return;
    };
    if desk.does(
        &format!("a press on \"Cancel\" of {what}"),
        &format!("click #{}", cancel.id),
    ) {
        let gone = desk.until(|desk| !desk.has_in_front());
        println!(
            "MEASURED: after it {what} is gone: {gone}; the app says {:?}",
            desk.told()
        );
    }
}

fn save_as(desk: &mut Desk) {
    let what = "the Save As dialog";
    if !desk.opens("Keep a copy", what) {
        return;
    }
    let (save, cancel) = (
        desk.find(Role::Button, "Save"),
        desk.find(Role::Button, "Cancel"),
    );
    println!(
        "MEASURED: {what} is read as {:?} with {} lines; its field for the name: {}; its \
         button that saves: {}; its button that cancels: {}",
        desk.text.lines().next().unwrap_or_default(),
        desk.in_front().lines().count(),
        said(name_field(desk).as_ref()),
        said(save.as_ref()),
        said(cancel.as_ref())
    );
    let asked = desk.platform.file_dialog(desk.window, None);
    println!(
        "MEASURED: asked for a dialog of the window that takes a file to read, the platform says \
         {asked:?}"
    );
    names(desk, "second.txt");
    cancels(desk, what);
}

#[test]
#[ignore = "shows a window of its own on the real desktop, and in front of it the Save As dialog of Windows and a message box"]
fn a_save_as_dialog_and_a_message_box_are_read_and_their_buttons_pressed() {
    let (_alone, mut platform) = desktop();
    let folder = std::env::temp_dir().join(format!("offhand-person-kinds-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("the test's folder is made");
    let shown = Command::new("powershell.exe")
        .args(["-NoProfile", "-Sta", "-Command"])
        .arg(include_str!("person_kinds/window.ps1"))
        .env(FOLDER, &folder)
        .creation_flags(CREATE_NO_WINDOW.0)
        .stdin(Stdio::null())
        .spawn();
    let _fixture = Fixture(shown.expect("Windows ships PowerShell"), folder);
    // On GitHub's runner PowerShell twice showed no window within 30 s.
    let window = (0..6).find_map(|_| {
        let mut listed = || windows(&mut platform).into_iter();
        wait_for(|| listed().find(|window| window.title == "offhand dialogs"))
    });
    let window = window.expect("the window is shown").handle;
    let rules = Config::default().risk_rules();
    let rules = rules.expect("the default rules are valid");
    let session = Session::unbound(
        Mode::Background,
        rules,
        Limits::default(),
        Actions::default(),
    );
    // Nobody is at a runner to answer a question, so none is put.
    let mut session = session.with_questions(0);
    session.bind(window).expect("the session had none");
    let mut desk = Desk {
        platform,
        session,
        window,
        number: 0,
        elements: Vec::new(),
        text: String::new(),
    };
    save_as(&mut desk);

    let what = "the message box";
    if desk.opens("Ask", what) {
        println!("MEASURED: {what} is read as:\n{}", desk.in_front());
        cancels(&mut desk, what);
    }
}
