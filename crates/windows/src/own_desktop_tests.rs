//! The agent's own desktop: what may run there, where the question to the
//! person opens, and which desktop the watch on the stop key is on.
//!
//! The two tests that make a desktop are ignored by default; run them by
//! hand with
//! `cargo test -p offhand-windows --lib own_desktop -- --ignored --nocapture`.
//! They start no app. One shows offhand's question on the real desktop for
//! two seconds and lets it time out; nobody needs to answer it. Neither
//! posts a key: the key states are made up, through the seam of
//! `watch_tests`.

use std::sync::{Mutex, PoisonError, mpsc};
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::actions::{Direction, parse_batch};
use offhand_core::config::{Actions, Limits, Safety};
use offhand_core::desktop::Desktop;
use offhand_core::error::ErrorCode;
use offhand_core::modes::Mode;
use offhand_core::platform::{Answer, ElementAction, Platform};
use offhand_core::safety::RiskRules;
use offhand_core::session::Session;
use windows::Win32::Foundation::{HANDLE, HWND};
use windows::Win32::System::StationsAndDesktops::{
    DESKTOP_HOOKCONTROL, GetThreadDesktop, GetUserObjectInformationW, UOI_NAME,
};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowThreadProcessId};
use windows::core::w;

use crate::WindowsPlatform;
use crate::act::{Failed, alone};
use crate::dialog::CLASS;
use crate::own_desktop::start::let_go;
use crate::own_desktop::{RIGHTS, posts};
use crate::watch::Watch;

/// Held by each test that makes a desktop. One at a time: with a platform
/// on one desktop of its own, UI Automation did not start for a second
/// thread of this program on another ("Unspecified error").
pub(crate) static ALONE: Mutex<()> = Mutex::new(());

/// The name of the desktop the thread `thread` is on.
pub(crate) fn desktop_of(thread: u32) -> String {
    let mut name = [0_u16; 256];
    // SAFETY: the handle is the thread's own, which nothing here closes;
    // the pointer and the size in bytes are those of `name`, which the
    // call fills with a string that ends in a zero.
    unsafe {
        let desktop = GetThreadDesktop(thread).expect("the thread is on a desktop");
        let bytes = size_of_val(&name) as u32;
        let filled = Some(name.as_mut_ptr().cast());
        GetUserObjectInformationW(HANDLE(desktop.0), UOI_NAME, filled, bytes, None)
            .expect("a desktop has a name");
    }
    let end = name.iter().position(|&unit| unit == 0).unwrap_or(0);
    String::from_utf16_lossy(&name[..end])
}

pub(crate) fn this_thread() -> u32 {
    // SAFETY: the call takes no argument.
    unsafe { GetCurrentThreadId() }
}

#[test]
fn every_action_but_focus_may_run_there_once_auto_set_focus_is_off() {
    let refused = |action: &ElementAction, setting_off| match alone(action, setting_off) {
        Ok(()) => None,
        Err(Failed::Element(code, why)) => Some((code, why)),
        Err(other @ Failed::Os(_)) => panic!("{action:?}: {other:?}"),
    };
    let scroll = ElementAction::Scroll {
        direction: Direction::Down,
        amount: 1,
    };
    for action in [
        ElementAction::Press,
        ElementAction::SetValue("x".to_owned()),
        scroll,
        ElementAction::Toggle,
        ElementAction::Expand,
        ElementAction::Collapse,
        ElementAction::Select,
    ] {
        assert_eq!(refused(&action, true), None, "{action:?}");
        let (code, why) = refused(&action, false).expect("refused with the setting on");
        assert_eq!(code, ErrorCode::Unsupported, "{action:?}");
        assert!(why.contains("AutoSetFocus"), "{action:?}: {why}");
    }
    for setting_off in [true, false] {
        let (code, why) = refused(&ElementAction::Focus, setting_off).expect("focus is refused");
        assert_eq!(code, ErrorCode::Unsupported);
        assert!(why.contains("the agent's own desktop"), "{why}");
    }
}

/// Without the right to hook, UI Automation reads a tree through MSAA, and
/// no row of it can be expanded. The live test is `tests/own_tree.rs`.
#[test]
fn the_desktop_may_be_hooked_and_no_more_is_asked_for_than_is_used() {
    assert_ne!(RIGHTS & DESKTOP_HOOKCONTROL.0, 0);
    // To read its windows, to make one, to hook one and to list them.
    assert_eq!(RIGHTS, 0x0001 | 0x0002 | 0x0008 | 0x0040);
}

/// Input posted from a platform on the agent's own desktop would land on
/// the person's, so none is posted there.
#[test]
fn no_input_is_posted_from_the_agents_own_desktop() {
    assert_eq!(posts(false, || Ok(())), Ok(()));
    let refused = posts(true, || panic!("input was posted to the person's desktop"));
    let refused = refused.expect_err("nothing is posted");
    assert_eq!(refused.code, ErrorCode::Unsupported);
    assert!(refused.message.contains("the agent's own"), "{refused}");
}

/// A process that was made suspended runs only in the job and only when
/// its thread was let go: either failure is an error, on which `start` ends
/// the process.
#[test]
fn an_app_runs_only_once_it_is_in_the_job_and_its_thread_was_let_go() {
    assert_eq!(let_go(Ok(()), || 1), Ok(()));
    // What `ResumeThread` gives when it fails.
    let stuck = let_go(Ok(()), || u32::MAX).expect_err("the thread was not let go");
    assert_eq!(stuck.code, ErrorCode::Io);
    assert!(stuck.message.contains("so it was ended"), "{stuck}");
    // In no job: the thread is not let go at all.
    let denied = windows::core::Error::from_hresult(windows::core::HRESULT(-2_147_024_891));
    let outside = let_go(Err(denied), || panic!("a process in no job must not run"));
    let outside = outside.expect_err("the process is in no job");
    assert!(
        outside.message.contains("so it was not started"),
        "{outside}"
    );
}

#[test]
#[ignore = "makes a desktop of its own and shows offhand's question on the real desktop for two seconds"]
fn the_question_opens_on_the_persons_desktop() {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let persons = desktop_of(this_thread());
    let mut platform = WindowsPlatform::on_own_desktop(Duration::from_secs(5))
        .expect("Windows makes a desktop and UI Automation starts");
    let own = platform.own_desktop().expect("it has a desktop").to_owned();
    assert_eq!(desktop_of(this_thread()), own, "the platform's thread");
    assert_ne!(persons, own);

    // A thread started here is on the person's desktop: it looks for the
    // box there, and says which desktop the thread that owns it is on.
    let (found, look) = mpsc::channel();
    let looking = std::thread::spawn(move || {
        let on = desktop_of(this_thread());
        let deadline = Instant::now() + Duration::from_secs(5);
        let the_box = loop {
            // SAFETY: both strings are constants that end in a zero.
            let the_box = unsafe { FindWindowW(CLASS, w!("offhand")) };
            match the_box {
                Ok(the_box) => break Some(the_box),
                Err(_) if Instant::now() > deadline => break None,
                Err(_) => sleep(Duration::from_millis(20)),
            }
        };
        let owner = the_box.map(|the_box: HWND| {
            let mut process = 0_u32;
            // SAFETY: the pointer is to `process`, which the call fills.
            let thread = unsafe { GetWindowThreadProcessId(the_box, Some(&raw mut process)) };
            (process, desktop_of(thread))
        });
        _ = found.send((on, owner));
    });

    let started = Instant::now();
    let answer = platform.confirm(
        "A test of offhand. It closes itself.",
        Duration::from_secs(2),
    );
    assert_eq!(answer, Ok(Answer::TimedOut), "nobody answers");
    looking.join().expect("the looking thread ends");
    let (looker, owner) = look.recv().expect("the looking thread answers");
    assert_eq!(looker, persons, "a thread started here is on the person's");
    let (process, shown_on) = owner.expect("the box is found from the person's desktop");
    assert_eq!(process, std::process::id(), "the box is this program's");
    assert_eq!(shown_on, persons, "the thread that shows the box");
    println!(
        "RAN: the platform's thread is on {own:?}; the question's box was found from \
         {looker:?}, its thread is on {shown_on:?}; it closed itself after {} ms",
        started.elapsed().as_millis()
    );
    drop(platform);
    assert_eq!(desktop_of(this_thread()), persons, "the thread is back");
}

#[test]
#[ignore = "makes a desktop of its own"]
fn the_stop_key_is_watched_from_the_persons_desktop_and_stops_a_session_there() {
    const UP: i16 = 0;
    const DOWN: i16 = i16::MIN;
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let persons = desktop_of(this_thread());
    let mut platform = WindowsPlatform::on_own_desktop(Duration::from_secs(5))
        .expect("Windows makes a desktop and UI Automation starts");
    let own = platform.own_desktop().expect("it has a desktop").to_owned();
    assert_eq!(desktop_of(this_thread()), own, "the platform's thread");

    // The watch's thread, as the platform starts it, with made-up key
    // states: up, then two presses. Its first look says where it runs.
    let safety = Safety::default();
    let (ran_on, said) = mpsc::channel();
    let mut states = vec![UP, DOWN, UP, DOWN, UP].into_iter();
    let state = move || {
        _ = ran_on.send(desktop_of(this_thread()));
        states.next().unwrap_or(UP)
    };
    let key = safety.watched_key().expect("the default stop key is a key");
    let watch = Watch::scripted(key, Duration::from_millis(5), state);
    platform.watch = Some(watch.expect("a thread starts"));
    let watched_on = said.recv().expect("the watch looks");
    assert_eq!(watched_on, persons, "the watch's thread");
    assert_ne!(watched_on, own);

    // A background session on the agent's own desktop, with no window yet.
    let rules = RiskRules::new(&[], &[], &[]).expect("no rules are valid rules");
    let session = Session::unbound(
        Mode::Background,
        rules,
        Limits::default(),
        Actions::default(),
    );
    let mut session = session
        .with_confirmation(&safety)
        .on_desktop(Desktop::Own)
        .expect("background mode takes the desktop");
    let deadline = Instant::now() + Duration::from_secs(5);
    while !session.stopped() && Instant::now() < deadline {
        sleep(Duration::from_millis(10));
        _ = session.may_act(&mut platform);
    }
    assert!(session.stopped(), "two presses stop the session");
    let open = parse_batch("open \"Character Map\"", 10).expect("the line parses");
    let refused = session
        .run(&mut platform, 0, &open)
        .expect_err("it runs nothing more");
    assert_eq!(refused.code, ErrorCode::Refused);
    assert!(refused.message.contains("stop key"), "{refused}");
    let listed = platform
        .windows()
        .expect("the desktop's windows are listed");
    assert!(listed.is_empty(), "nothing was opened: {listed:?}");
    println!(
        "RAN: the platform's thread is on {own:?}, the watch's thread on {watched_on:?}; two \
         presses stopped the session: {refused}"
    );
}
