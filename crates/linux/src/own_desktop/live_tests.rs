//! The agent's own desktop with a real X server and a real session bus, which
//! each test starts for itself and which leave nothing behind. Nothing here
//! reads an element: `accessible_tests` does, where the accessibility bus is
//! installed.

use std::fs;
use std::path::{Path, PathBuf};

use offhand_core::actions::{Key, NamedKey, WindowChange};
use offhand_core::error::ErrorCode;
use offhand_core::perception::Bounds;
use offhand_core::platform::{
    CaptureTarget, InputEvent, InputKey, OpenTarget, Placed, Platform, Window, WindowState,
};

use super::live_app::{Desk, SIZE, TITLE, soon};
use super::marked;
use crate::capture_tests::{GREEN, colours};
use crate::platform_tests::turn;

fn app(name: &str) -> OpenTarget {
    OpenTarget::App(name.to_owned())
}

/// Opens the app, and gives the one window there is then.
pub(crate) fn opened(desk: &mut Desk) -> Window {
    desk.platform.open(&app("Plain App"), 3).expect("it opens");
    let windows = desk.platform.windows().expect("a list of windows");
    let [window] = &windows[..] else {
        panic!("one window: {windows:?}");
    };
    window.clone()
}

#[test]
#[ignore = "starts virtual X servers of its own"]
fn an_app_opens_there_and_all_of_it_ends_with_the_platform() {
    let _turn = turn();
    let mut desk = Desk::new("own-opens");
    let own = desk.platform.own.as_ref().expect("a desktop of its own");
    let (mark, room) = (own.room.mark.clone(), own.room.folder().to_owned());
    assert_eq!(desk.titles(), Vec::<String>::new(), "it starts empty");
    let window = opened(&mut desk);
    assert_eq!(window.title, TITLE);
    assert!(!window.focused, "nothing is in front there");
    assert_eq!((window.bounds.width, window.bounds.height), (300, 200));
    let number = desk.platform.display_number().expect("its number");
    let given = |name| desk.given(name).expect("the app's report");
    assert_eq!(given("DISPLAY"), format!(":{number}"));
    assert_ne!(Some(given("DISPLAY")), std::env::var("DISPLAY").ok());
    assert_eq!(given("XDG_RUNTIME_DIR"), room.display().to_string());
    assert_eq!(given(marked::NAME), format!("{mark}.1"));
    // The caller finds it by the name it opened, and by the last start.
    for name in [None, Some("plain app"), Some("Plain App")] {
        let started = desk.platform.started(name).expect("what was started");
        assert_eq!(started.app, window.app);
        assert!(started.alone && !started.ended);
    }
    assert!(desk.platform.started(Some("Other")).is_none());
    assert!(!marked::of(&mark, None).is_empty());
    let door = PathBuf::from(format!("/tmp/.X11-unix/X{number}"));
    assert!(door.exists());
    drop(desk);
    assert_eq!(marked::of(&mark, None), [0; 0], "every program has ended");
    assert!(!room.exists(), "the folder is gone");
    assert!(!door.exists(), "the server has ended and took its socket");
}

#[test]
#[ignore = "starts virtual X servers of its own"]
fn a_start_that_leaves_no_window_is_told_as_that() {
    let _turn = turn();
    let mut desk = Desk::new("own-gone");
    let error = desk.platform.open(&app("Gone App"), 3).unwrap_err();
    assert_eq!(error.code, ErrorCode::Refused, "{error:?}");
    assert!(error.message.contains("ended at once with no window there"));
    let folder = OpenTarget::Folder("/tmp".to_owned());
    let error = desk.platform.open(&folder, 3).unwrap_err();
    assert_eq!(error.code, ErrorCode::Unsupported, "{error:?}");
    // The person's own copy, as far as the desktop can tell: it is started
    // from here with no mark.
    let sleeps = std::process::Command::new("/bin/sleep").arg("30").spawn();
    let _theirs = crate::platform_tests::Started(sleeps.expect("it starts"));
    let entry = "Name=Sleeper\nExec=/bin/sleep 5";
    desk.scratch.entry("sleep.desktop", entry);
    let error = desk.platform.open(&app("Sleeper"), 3).unwrap_err();
    assert_eq!(error.code, ErrorCode::Refused, "{error:?}");
    assert!(error.message.contains("runs already outside"), "{error:?}");
}

#[test]
#[ignore = "starts virtual X servers of its own"]
fn its_windows_are_moved_folded_pictured_and_closed() {
    let _turn = turn();
    let mut desk = Desk::new("own-window");
    let window = opened(&mut desk).handle;
    let platform = &mut desk.platform;
    let mut change = |to| platform.window(window, to);
    let was = change(None).expect("the window");
    let (width, height) = (SIZE.0.into(), SIZE.1.into());
    let normal = |bounds| Placed {
        state: WindowState::Normal,
        bounds,
        front: false,
    };
    assert_eq!(was, normal(was.bounds));
    let to = Bounds {
        x: 150,
        y: 120,
        width,
        height,
    };
    let moved = change(Some(WindowChange::Move { x: 150, y: 120 }));
    assert_eq!(moved, Ok(normal(to)));
    let folded = change(Some(WindowChange::Minimize)).expect("it folds");
    assert_eq!(folded.state, WindowState::Minimized);
    let back = change(Some(WindowChange::Restore));
    assert_eq!(back, Ok(normal(to)), "it comes back where it was");
    let full = change(Some(WindowChange::Maximize)).expect("it fills");
    assert_eq!(full.state, WindowState::Maximized);
    assert_eq!((full.bounds.width, full.bounds.height), (800, 600));
    assert_eq!(change(Some(WindowChange::Restore)), Ok(normal(to)));
    let front = change(Some(WindowChange::Front)).unwrap_err();
    assert_eq!(front.code, ErrorCode::Unsupported);
    // A second one over it hides nothing of its picture.
    let other = OpenTarget::App("Plain App".to_owned());
    platform.open(&other, 3).expect("it opens again");
    let windows = platform.windows().expect("a list of windows");
    let over = windows.iter().find(|other| other.handle != window);
    let over = over.expect("the second one").handle;
    let moves = Some(WindowChange::Move { x: 160, y: 130 });
    platform.window(over, moves).expect("it moves");
    let picture = platform.capture(CaptureTarget::Window(window));
    let picture = picture.expect("a picture of the one behind");
    assert_eq!(colours(&picture).get(&GREEN), Some(&60_000));
    platform.close(over).expect("it is asked");
    platform.close(window).expect("it is asked");
    assert!(soon(|| desk.titles().is_empty()), "both have closed");
}

#[test]
#[ignore = "starts virtual X servers of its own"]
fn real_input_does_not_go_there() {
    let _turn = turn();
    let mut desk = Desk::new("own-input");
    opened(&mut desk);
    let key = InputKey::Key(Key::Named(NamedKey::Enter));
    for event in [
        InputEvent::PointerMove { x: 5, y: 5 },
        InputEvent::KeyDown(key),
        InputEvent::Text("a".to_owned()),
    ] {
        let error = desk.platform.input(&event).unwrap_err();
        assert_eq!(error.code, ErrorCode::Unsupported, "{event:?}");
    }
    assert_eq!(desk.titles(), [TITLE], "it was sent nothing");
}

/// The programs a killed offhand leaves: the two servers go with the thread
/// that started them, and here that thread is ended by the platform.
#[test]
#[ignore = "starts virtual X servers of its own"]
fn two_desktops_know_nothing_of_each_other() {
    let _turn = turn();
    let (mut one, mut other) = (Desk::new("own-one"), Desk::new("own-other"));
    let number = one.platform.display_number();
    assert_ne!(number, other.platform.display_number());
    opened(&mut one);
    assert_eq!(other.titles(), Vec::<String>::new());
    // A copy on the desktop of another agent is none of the person's.
    opened(&mut other);
    drop(one);
    assert_eq!(other.titles(), [TITLE]);
    let key = |desk: &Desk| {
        let own = desk.platform.own.as_ref().expect("a desktop of its own");
        own.room.key_file()
    };
    let file = key(&other);
    assert!(private(&file), "nobody else reads its key");
}

fn private(file: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    let kind = fs::metadata(file).expect("the key file");
    kind.permissions().mode() & 0o077 == 0
}
