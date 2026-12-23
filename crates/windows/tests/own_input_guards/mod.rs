//! What posted input refuses, held on a live Character Map on a desktop of
//! offhand's own, where only a live window can hold it. Part of
//! `own_input`, whose doc says how these tests run and what they never do.

use std::thread::sleep;
use std::time::Duration;

use offhand_core::actions::Button;
use offhand_core::config::{Limits, Watch};
use offhand_core::error::ErrorCode;
use offhand_core::platform::{OpenTarget, Platform, Posted, WindowHandle};
use offhand_windows::WindowsPlatform;
use windows::Win32::Foundation::{ERROR_INVALID_HANDLE, SetLastError};

use super::own_desk::{in_front, on_the_persons_desktop, same_front, wait_for};
use super::{desk, desk_shown};

/// A letter posted to a button is taken by its window as the access key of
/// another control: before the rule, `type "s"` at "Select" pressed it.
#[test]
#[ignore = "makes a desktop of its own and starts Character Map on it"]
fn a_character_is_refused_at_a_button_and_nothing_changes() {
    let mut desk = desk(Limits::default());
    let typed = desk.run("focus {field}\ntype \"abc\"");
    assert_eq!(typed.stopped, None);
    desk.until("the typed text arrives", |desk| desk.text() == "abc");
    let chosen = desk.chosen().to_owned();

    for line in ["type \"s\"", "key s", "type \"a b\""] {
        let ran = desk.run(&format!("focus {{select}}\n{line}"));
        let stop = ran.stopped.unwrap_or_else(|| panic!("{line} ran"));
        assert_eq!(stop.error.code, ErrorCode::Refused, "{line}");
        assert!(stop.error.message.contains("text field"), "{stop:?}");
        // A press of "Select" adds the chosen character well inside this.
        sleep(Duration::from_millis(300));
        desk.observe();
        assert_eq!(desk.text(), "abc", "{line}");
        assert_eq!(desk.chosen(), chosen, "{line}");
    }
    println!("RAN: a character for a button was refused; the field and the choice stayed");
    desk.end();
}

/// Posted input runs only while the person is shown the agent's own
/// desktop. With no watch window, `type`, a key and a posted click are
/// refused and change nothing; once it shows, the same lines run.
#[test]
#[ignore = "makes a desktop of its own, starts Character Map on it and shows the watch window"]
fn nothing_is_posted_until_the_person_is_shown_the_desktop() {
    let mut desk = desk_shown(Limits::default(), false);
    let chosen = desk.chosen().to_owned();
    let typing = "focus {field}\ntype \"abc\"";
    for line in [typing, "focus {field}\nkey backspace", "click {grid}"] {
        let ran = desk.run(line);
        let stop = ran.stopped.unwrap_or_else(|| panic!("{line} ran unseen"));
        assert_eq!(stop.error.code, ErrorCode::Refused, "{line}");
        assert!(stop.error.message.contains("watch window"), "{stop:?}");
        // What these lines do arrives well inside this.
        sleep(Duration::from_millis(300));
        desk.observe();
        assert_eq!(desk.text(), "", "{line}");
        assert_eq!(desk.chosen(), chosen, "{line}");
    }

    let made = desk.platform.show_own_desktop(&Watch::default());
    made.expect("the watch window is made");
    let shown = wait_for(|| desk.platform.shown_to_person().then_some(()));
    assert!(shown.is_some(), "the person is shown the desktop");
    assert_eq!(desk.run(typing).stopped, None);
    desk.until("the typed text arrives", |desk| desk.text() == "abc");
    assert_eq!(desk.run("click {grid}").stopped, None);
    desk.until("the click chooses a character", |desk| {
        desk.chosen() != chosen
    });
    println!("RAN: unseen, type, a key and a click were refused; shown, they ran");
    desk.end();
}

/// The platform's own checks, under the session's: a message goes only
/// from a platform on a desktop of its own, only for a window which that
/// desktop listed, and a click only where that window shows. The click is
/// aimed far outside every display, so nothing takes it if a check fails.
#[test]
#[ignore = "makes a desktop of its own and starts Character Map on it"]
fn the_platform_posts_only_to_a_window_its_own_desktop_listed() {
    let far = Posted::Click {
        x: -30_000,
        y: -30_000,
        button: Button::Left,
        double: false,
    };
    let mut desk = desk(Limits::default());
    let chosen = desk.chosen().to_owned();
    let (theirs, session) = (WindowHandle(desk.front.0 as u64), desk.window.handle);

    // A platform on the person's desktop posts nothing, to any window.
    let click = far.clone();
    let refused = on_the_persons_desktop(move || {
        let persons = WindowsPlatform::new(Duration::from_secs(5));
        let mut persons = persons.expect("UI Automation starts on the person's desktop");
        [theirs, session].map(|window| persons.post(window, &click))
    });
    for refused in refused {
        let refused = refused.expect_err("the person's desktop takes no message");
        assert_eq!(refused.code, ErrorCode::Unsupported, "{refused}");
    }

    // The person's window in front is none the agent's desktop listed.
    let refused = desk.platform.post(theirs, &far);
    let refused = refused.expect_err("it is a window of the person's desktop");
    assert_eq!(refused.code, ErrorCode::StaleRef, "{refused}");
    // And where the session's window does not show, no click is posted.
    let refused = desk.platform.post(session, &far);
    let refused = refused.expect_err("nothing of the window is there");
    assert_eq!(refused.code, ErrorCode::Refused, "{refused}");
    assert!(refused.message.contains("not what shows"), "{refused}");

    desk.observe();
    assert_eq!(desk.chosen(), chosen);
    println!("RAN: no post from the person's desktop, to their window, or off the session's");
    desk.end();
}

/// A call that failed earlier leaves its error behind in the thread, as a
/// refused `open` did, and the listing of a desktop that has no window yet
/// once took that error for its own. Starts nothing.
#[test]
#[ignore = "makes a desktop of its own"]
fn an_empty_desktop_lists_no_window_whatever_error_an_earlier_call_left() {
    let front = in_front();
    let mut platform = WindowsPlatform::on_own_desktop(Duration::from_secs(5))
        .expect("Windows makes a desktop and UI Automation starts");
    let listed = platform.windows().expect("an empty desktop is listed");
    assert!(listed.is_empty(), "{listed:?}");
    let nothing = OpenTarget::of("no app has this name 7f3a").expect("it reads as a name");
    let refused = platform.open(&nothing, 5).expect_err("no app has the name");
    // SAFETY: the call takes a value and changes only this thread's last
    // error, which is what a failed call leaves.
    unsafe { SetLastError(ERROR_INVALID_HANDLE) };
    let listed = platform.windows();
    let listed = listed.expect("an empty desktop is listed after a failed call");
    assert!(listed.is_empty(), "{listed:?}");
    println!(
        "RAN: `open` was {}; the desktop listed no window",
        refused.code.as_str()
    );
    same_front(front);
}
