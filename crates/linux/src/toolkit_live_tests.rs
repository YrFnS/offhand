//! A first read of a window of three toolkits that were never read: Qt 5,
//! Java Swing and Electron. A run to write the result down by, which holds
//! nothing of what a toolkit gives: a read that answers and one that is
//! refused in words both pass. Ignored by default; `platform_tests` says
//! how to run them and what they need. Each needs one program more, and
//! prints `NOT VERIFIED` where it is not there:
//! - Qt: `python3` with PyQt5 (Debian: `python3-pyqt5`). The app is started
//!   with `QT_LINUX_ACCESSIBILITY_ALWAYS_ON` set: Qt 5.15 puts its elements
//!   on the bus with that or with the session's switch on, by its source.
//! - Swing: a `java` of 11 or later, which runs a source file, and the Java
//!   ATK wrapper (Debian: `libatk-wrapper-java`, `libatk-wrapper-java-jni`).
//!   The command line names the wrapper, since only Debian's own Java loads
//!   it by itself.
//! - Electron: a program named `electron`, which Ubuntu has no package of.
//!
//! Each app is one window with the same four controls: a button, a greyed
//! button, a checked box and a field that holds a text.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::{env, fs, process};

use offhand_core::platform::{Platform, RawElement};

use crate::platform_tests::{
    PATIENCE, Started, platform, required, settled, turn, wait_for, window_manager,
};
use crate::tree_tests::flat;

const QT: &str = r#"import sys
from PyQt5.QtWidgets import QApplication, QCheckBox, QLineEdit, QPushButton, QVBoxLayout, QWidget

app = QApplication(sys.argv)
window = QWidget()
window.setWindowTitle("Offhand Qt Sample")
column = QVBoxLayout(window)
greyed = QPushButton("Greyed")
greyed.setEnabled(False)
agree = QCheckBox("Agree")
agree.setChecked(True)
for one in (QPushButton("Press"), greyed, agree, QLineEdit("hello")):
    column.addWidget(one)
window.show()
sys.exit(app.exec_())
"#;

const SWING: &str = r#"import javax.swing.*;

public class Sample {
    public static void main(String[] args) {
        SwingUtilities.invokeLater(() -> {
            JFrame frame = new JFrame("Offhand Swing Sample");
            JPanel panel = new JPanel();
            JButton greyed = new JButton("Greyed");
            greyed.setEnabled(false);
            panel.add(new JButton("Press"));
            panel.add(greyed);
            panel.add(new JCheckBox("Agree", true));
            panel.add(new JTextField("hello", 10));
            frame.add(panel);
            frame.pack();
            frame.setVisible(true);
        });
    }
}
"#;
/// Where Debian puts the two halves of the Java ATK wrapper.
const WRAPPER: &str = "/usr/share/java/java-atk-wrapper.jar";
const WRAPPER_NATIVE: &str = "/usr/lib/x86_64-linux-gnu/jni:/usr/lib/aarch64-linux-gnu/jni";

const ELECTRON: &str = r#"const { app, BrowserWindow } = require("electron");
app.whenReady().then(() => {
  new BrowserWindow({ width: 400, height: 300 }).loadFile(__dirname + "/page.html");
});
app.on("window-all-closed", () => app.quit());
"#;
const PAGE: &str = r#"<!doctype html>
<title>Offhand Electron Sample</title>
<button>Press</button>
<button disabled>Greyed</button>
<label><input type="checkbox" checked>Agree</label>
<input aria-label="Note" value="hello">
"#;

/// A sample app that runs, and the folder of the test's own its files are
/// in, which goes when the test ends.
struct Sample {
    _app: Started,
    home: PathBuf,
}

impl Drop for Sample {
    fn drop(&mut self) {
        _ = fs::remove_dir_all(&self.home);
    }
}

/// Whether `program` runs with `args` and ends well.
fn runs(program: &str, args: &[&str]) -> bool {
    let mut run = Command::new(program);
    let run = run.args(args).stdout(Stdio::null()).stderr(Stdio::null());
    run.status().is_ok_and(|ended| ended.success())
}

/// Says that `toolkit` was not read, for want of `what`. Where the display
/// is CI's and CI installs it, as `must` says, that fails the test.
fn missing(toolkit: &str, what: &str, must: bool) {
    assert!(!(must && required()), "{toolkit}: {what} is not there");
    println!("NOT VERIFIED: {toolkit}: {what} is not there");
}

/// What a read of a sample gave: how many elements, of which roles, how
/// many with a name and with a place, and what its four controls say.
fn told(tree: &RawElement) -> String {
    let all = flat(tree);
    let mut roles = BTreeMap::new();
    for one in &all {
        *roles.entry(format!("{:?}", one.role)).or_insert(0) += 1;
    }
    let named = all.iter().filter(|one| !one.name.is_empty()).count();
    let placed = all.iter().filter(|one| one.bounds.is_some()).count();
    let by_name = |name: &str| all.iter().find(|one| one.name == name);
    let press = by_name("Press").map(|one| (one.role, one.state.enabled, one.capabilities.press));
    let greyed = by_name("Greyed").map(|one| (one.role, one.state.enabled));
    let agree = by_name("Agree").map(|one| (one.role, one.state.checked));
    let holds = all.iter().find(|one| one.value.as_deref() == Some("hello"));
    let field = holds.map(|one| (one.role, one.capabilities.set_value, one.capabilities.typed));
    format!(
        "{} elements, by role {roles:?}; {named} have a name and {placed} a place; the button \
         Press (role, enabled, can be pressed): {press:?}; the button Greyed (role, enabled): \
         {greyed:?}; the checked box Agree (role, checked): {agree:?}; the field that holds \
         hello (role, can be set, can be typed in): {field:?}",
        all.len()
    )
}

/// Starts the sample of `toolkit` with `command`, in a folder that holds
/// `files`, and prints what a read of its window, the one titled `title`,
/// came to.
fn read(toolkit: &str, title: &str, files: &[(&str, &str)], command: &mut Command) {
    let _turn = turn();
    let mut platform = platform();
    let _window_manager = window_manager(&mut platform);
    let home = env::temp_dir().join(format!("offhand-{toolkit}-{}", process::id()));
    fs::create_dir_all(&home).expect("a folder for the sample");
    for (name, text) in files {
        fs::write(home.join(name), text).expect("a file of the sample");
    }
    // What the app says of itself is kept, for when no window comes.
    let said = fs::File::create(home.join("said")).expect("a file for what the app says");
    let started = command
        .current_dir(&home)
        .env_remove("WAYLAND_DISPLAY")
        .stdout(Stdio::null())
        .stderr(said)
        .spawn();
    let sample = Sample {
        _app: Started(started.expect("the app starts")),
        home,
    };
    let Some(window) = settled(&mut platform, |window| window.title == title) else {
        let said = fs::read_to_string(sample.home.join("said")).unwrap_or_default();
        let last: Vec<&str> = said.lines().rev().take(3).collect();
        println!(
            "NOT VERIFIED: {toolkit}: no window titled {title:?} was listed in {PATIENCE:?}; \
             the last the app said, newest first: {last:?}"
        );
        return;
    };
    // An app puts its elements on the bus a moment after its window shows:
    // the read is taken again until the button is in it, and the last one
    // is the one told.
    let mut last = None;
    wait_for(|| {
        let read = platform.snapshot(window.handle);
        let whole = |tree: &RawElement| flat(tree).iter().any(|one| one.name == "Press");
        let whole = read.as_ref().is_ok_and(whole);
        last = Some(read);
        whole.then_some(())
    });
    match last.expect("the window was read once at least") {
        Ok(tree) => println!("RAN: {toolkit}: the window is read: {}", told(&tree)),
        Err(refused) => {
            assert!(!refused.message.is_empty(), "{refused:?}");
            println!("RAN: {toolkit}: the read is refused: {refused}");
        }
    }
}

#[test]
#[ignore = "starts a window manager and a Qt app on the X display"]
fn a_qt_window_is_read_and_what_came_is_printed() {
    if !runs("python3", &["-c", "import PyQt5.QtWidgets"]) {
        return missing("qt", "python3 with PyQt5", true);
    }
    let mut app = Command::new("python3");
    app.arg("sample.py")
        .env("QT_QPA_PLATFORM", "xcb")
        .env("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "1");
    read("qt", "Offhand Qt Sample", &[("sample.py", QT)], &mut app);
}

#[test]
#[ignore = "starts a window manager and a Java Swing app on the X display"]
fn a_swing_window_is_read_and_what_came_is_printed() {
    if !runs("java", &["-version"]) || !Path::new(WRAPPER).exists() {
        return missing("swing", "java, or the Java ATK wrapper", true);
    }
    let mut app = Command::new("java");
    app.args(["-cp", WRAPPER])
        .arg(format!("-Djava.library.path={WRAPPER_NATIVE}"))
        .arg("-Djavax.accessibility.assistive_technologies=org.GNOME.Accessibility.AtkWrapper")
        .arg("Sample.java");
    let title = "Offhand Swing Sample";
    read("swing", title, &[("Sample.java", SWING)], &mut app);
}

#[test]
#[ignore = "starts a window manager and an Electron app on the X display"]
fn an_electron_window_is_read_and_what_came_is_printed() {
    if !runs("sh", &["-c", "command -v electron"]) {
        let what = "a program named electron, which Ubuntu has no package of,";
        return missing("electron", what, false);
    }
    let mut app = Command::new("electron");
    // Chromium lists a page only with the second switch, and runs as root
    // only with the first.
    app.args(["--no-sandbox", "--force-renderer-accessibility", "main.js"]);
    let files = [("main.js", ELECTRON), ("page.html", PAGE)];
    read("electron", "Offhand Electron Sample", &files, &mut app);
}
