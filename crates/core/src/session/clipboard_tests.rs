//! `clipboard` lines: what they may read, and that the person's own comes
//! back.

use super::fixtures::{MODES, batch, fake, session, stop_code, tree_focused_on, window};
use super::opening_tests::only;
use super::{BatchResult, Session, Way};
use crate::agents::fixtures::Folder;
use crate::config::Drive;
use crate::desktop::Desktop;
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::platform::Answer;
use crate::platform::fake::FakePlatform;
use crate::platform::fake::clipboard::Changed;

/// The fixture window on a machine where the person copied "theirs".
fn machine() -> FakePlatform {
    let mut fake = fake();
    fake.clipboard_of().copies("theirs");
    fake
}

fn timed(mode: Mode, fake: &FakePlatform) -> Session {
    let session = session(mode).with_pause(fake.sleeper());
    session.with_clock(fake.clock())
}

fn run(mode: Mode, fake: &mut FakePlatform, lines: &str) -> BatchResult {
    let mut session = timed(mode, fake);
    let (number, _) = session.observe(fake).unwrap();
    session.run(fake, number, &batch(lines)).unwrap()
}

fn read(ran: &BatchResult) -> Vec<(usize, &str)> {
    let read = ran.clips.read.iter();
    read.map(|(line, text)| (*line, text.as_str())).collect()
}

#[test]
fn a_text_is_pasted_and_what_the_person_had_there_comes_back_once_it_was() {
    let mut fake = machine();
    let ran = run(Mode::Drive, &mut fake, "clipboard set \"long\"\nkey ctrl+v");
    assert_eq!((ran.done, ran.stopped), (2, None));
    let clipboard = fake.clipboard_of();
    assert_eq!(clipboard.pasted(), ["long"]);
    assert_eq!(clipboard.now(), Some("theirs"));
    let (kept, put) = (Changed::Kept, Changed::Put("long".to_owned()));
    assert_eq!(clipboard.changed(), [kept, put, Changed::GaveBack(false)]);
    assert!(fake.asked().is_empty());
    // The app has as long as the setting says to take it.
    let least = u64::from(Drive::default().clipboard_millis);
    assert!(fake.slept() >= super::names_tests::millis(least));
}

#[test]
fn it_comes_back_however_the_batch_ends() {
    for lines in [
        "clipboard set \"long\"\nclick #99",
        "clipboard clear\nclick \"Send\"",
        "clipboard set \"a\"\nclipboard set \"b\"",
    ] {
        let mut fake = machine();
        run(Mode::Drive, &mut fake, lines);
        assert_eq!(fake.clipboard_of().now(), Some("theirs"), "{lines}");
        let kept = |change: &&Changed| **change == Changed::Kept;
        assert_eq!(fake.clipboard_of().changed().iter().filter(kept).count(), 1);
    }
    // The person stops the session before the second line.
    let mut fake = machine();
    let now = std::time::Instant::now();
    for _ in 0..3 {
        fake.press(&[]);
    }
    fake.press(&[now, now]);
    let ran = run(Mode::Drive, &mut fake, "clipboard set \"a\"\nclipboard get");
    assert!(ran.stopped.is_some(), "{ran:?}");
    assert_eq!(fake.clipboard_of().now(), Some("theirs"));
}

#[test]
fn what_a_line_of_the_batch_copied_is_read_unasked() {
    let mut fake = machine();
    fake.clipboard_of().app_copies("from the app");
    let ran = run(Mode::Drive, &mut fake, "key ctrl+c\nclipboard get");
    assert_eq!(ran.stopped, None);
    assert_eq!(read(&ran), [(2, "from the app")]);
    assert_eq!(fake.clipboard_of().now(), Some("theirs"));

    let ran = run(
        Mode::Drive,
        &mut fake,
        "clipboard set \"mine\"\nclipboard get",
    );
    assert_eq!(read(&ran), [(2, "mine")]);
    assert!(fake.asked().is_empty());
}

#[test]
fn a_copy_that_copied_nothing_does_not_read_the_persons_own() {
    let mut fake = machine();
    let ran = run(Mode::Drive, &mut fake, "key ctrl+c\nclipboard get");
    assert_eq!(stop_code(&ran), Some(ErrorCode::Refused));
    assert!(read(&ran).is_empty() && fake.asked().is_empty());
    assert_eq!(fake.clipboard_of().now(), Some("theirs"));
}

#[test]
fn a_copy_in_a_batch_with_no_clipboard_line_stays_there() {
    let mut fake = machine();
    fake.clipboard_of().app_copies("from the app");
    run(Mode::Drive, &mut fake, "key ctrl+c");
    assert_eq!(fake.clipboard_of().now(), Some("from the app"));
    assert!(fake.clipboard_of().changed().is_empty());
    // And is read by nobody without a question: it may be theirs by now.
    let ran = run(Mode::Drive, &mut fake, "clipboard get");
    assert_eq!(stop_code(&ran), Some(ErrorCode::NeedsConfirm));
}

#[test]
fn what_the_person_has_there_waits_for_their_yes_in_every_mode() {
    for mode in MODES {
        let mut fake = machine();
        let ran = run(mode, &mut fake, "clipboard get");
        assert_eq!(stop_code(&ran), Some(ErrorCode::NeedsConfirm), "{mode:?}");
        assert!(read(&ran).is_empty());
        if mode == Mode::DryRun {
            assert!(fake.asked().is_empty());
            continue;
        }
        let (question, _) = &fake.asked()[0];
        assert!(!question.contains("theirs"), "{question}");
        fake.answer(Answer::Yes);
        let ran = run(mode, &mut fake, "clipboard get");
        assert_eq!(read(&ran), [(1, "theirs")]);
        assert!(fake.clipboard_of().changed().is_empty(), "nothing changed");
    }
}

#[test]
fn a_secret_is_refused_and_nobody_is_asked() {
    let mut fake = machine();
    fake.clipboard_of().is_secret();
    let ran = run(Mode::Drive, &mut fake, "clipboard get");
    assert_eq!(stop_code(&ran), Some(ErrorCode::Refused));
    assert!(fake.asked().is_empty());
}

#[test]
fn what_cannot_be_put_back_is_not_touched() {
    let mut fake = machine();
    fake.clipboard_of().cannot_keep();
    for line in ["clipboard set \"a\"", "clipboard clear"] {
        let ran = run(Mode::Drive, &mut fake, line);
        assert_eq!(stop_code(&ran), Some(ErrorCode::Refused));
        assert_eq!(fake.clipboard_of().now(), Some("theirs"));
    }
    // A copy would lose it too, and the key is not pressed.
    fake.clipboard_of().app_copies("from the app");
    let ran = run(Mode::Drive, &mut fake, "key ctrl+c\nclipboard get");
    assert_eq!((ran.done, stop_code(&ran)), (0, Some(ErrorCode::Refused)));
    assert_eq!(fake.clipboard_of().now(), Some("theirs"));
}

#[test]
fn background_mode_leaves_it_alone_on_both_desktops() {
    for desktop in [Desktop::Person, Desktop::Own] {
        let mut fake = machine();
        let mut session = session(Mode::Background).on_desktop(desktop).unwrap();
        let (number, _) = session.observe(&mut fake).unwrap();
        for line in ["clipboard set \"a\"", "clipboard clear"] {
            let ran = session.run(&mut fake, number, &batch(line)).unwrap();
            assert_eq!(stop_code(&ran), Some(ErrorCode::NeedsDrive));
        }
        assert!(fake.clipboard_of().changed().is_empty());
    }
    let mut fake = machine();
    let ran = run(Mode::Auto, &mut fake, "clipboard set \"a\"\nkey ctrl+v");
    assert_eq!(ran.ways, [(1, Way::Screen), (2, Way::Real)]);
    assert_eq!(fake.clipboard_of().now(), Some("theirs"));
}

#[test]
fn a_paste_into_a_password_field_waits_for_the_person() {
    for keys in ["ctrl+v", "shift+insert"] {
        let mut fake = machine();
        fake.set_window(window(), tree_focused_on("Password"));
        let lines = format!("clipboard set \"hunter2\"\nkey {keys}");
        let ran = run(Mode::Drive, &mut fake, &lines);
        assert_eq!(
            (ran.done, stop_code(&ran)),
            (1, Some(ErrorCode::NeedsConfirm))
        );
        assert!(fake.clipboard_of().pasted().is_empty());
        assert_eq!(fake.clipboard_of().now(), Some("theirs"));
        // The same key anywhere else asks nobody.
        assert_eq!(run(Mode::Drive, &mut machine(), &lines).stopped, None);
    }
}

#[test]
fn a_batch_that_opens_an_app_has_it_to_its_end() {
    let mut fake = machine();
    fake.set_installed(&["Notes"]);
    let notes = crate::platform::Window {
        handle: crate::platform::WindowHandle(9),
        app: "Notes".to_owned(),
        ..window()
    };
    fake.brings(
        "Notes",
        super::names_tests::millis(0),
        notes,
        tree_focused_on("To"),
    );
    fake.clipboard_of().app_copies("from the mail");
    let mut session = timed(Mode::Drive, &fake);
    let (number, _) = session.observe(&mut fake).unwrap();
    let lines = "key ctrl+c\nopen \"Notes\"\nwait \"unread\"\nkey ctrl+v\nclipboard get";
    let ran = session.run_opening(&mut fake, number, &batch(lines), &mut only);
    let ran = ran.unwrap();
    assert_eq!(ran.stopped, None);
    assert_eq!(read(&ran), [(5, "from the mail")]);
    assert_eq!(fake.clipboard_of().pasted(), ["from the mail"]);
    assert_eq!(fake.clipboard_of().now(), Some("theirs"));
}

#[test]
fn a_machine_that_has_none_says_so() {
    let ran = run(Mode::Drive, &mut fake(), "clipboard set \"a\"");
    assert_eq!(stop_code(&ran), Some(ErrorCode::Unsupported));
}

/// Runs `lines` while the person uses their mouse at the look `looks` of the
/// session for that.
fn taken_over(looks: usize, lines: &str) -> (BatchResult, FakePlatform) {
    let mut fake = machine();
    fake.clipboard_of().app_copies("from the app");
    fake.person().acts_after(looks, std::time::Duration::ZERO);
    let drive = Drive {
        pause_grace_millis: 0,
        ..Drive::default()
    };
    let mut session = timed(Mode::Drive, &fake).with_person(&drive);
    let (number, _) = session.observe(&mut fake).unwrap();
    let ran = session.run(&mut fake, number, &batch(lines)).unwrap();
    (ran, fake)
}

#[test]
fn what_a_key_copied_does_not_stay_when_the_person_takes_over() {
    let mut met = false;
    for looks in 0..12 {
        let (ran, mut fake) = taken_over(looks, "key ctrl+c\nclick #2\nclipboard get");
        let copied = fake.clipboard_of().changed().contains(&Changed::Kept);
        met |= ran.stopped.is_some() && ran.done > 0 && copied;
        assert_eq!(
            fake.clipboard_of().now(),
            Some("theirs"),
            "{looks}: {ran:?}"
        );
    }
    assert!(
        met,
        "the person took over between the copy and the look at it"
    );
}

#[test]
fn nothing_is_put_there_once_the_person_took_over() {
    let (ran, mut fake) = taken_over(0, "clipboard set \"a\"");
    assert_eq!((ran.done, stop_code(&ran)), (0, Some(ErrorCode::Refused)));
    assert!(fake.clipboard_of().changed().is_empty());
}

#[test]
fn one_agent_at_a_time_has_it() {
    let folder = Folder::new("session-clipboard");
    let other = folder.agent("a");
    let lent = other.has_the_clipboard().unwrap();
    let mut fake = machine();
    let mut session = timed(Mode::Drive, &fake).with_seat(Some(folder.agent("b")));
    let (number, _) = session.observe(&mut fake).unwrap();
    let set = batch("clipboard set \"a\"");
    let ran = session.run(&mut fake, number, &set).unwrap();
    assert_eq!(stop_code(&ran), Some(ErrorCode::Refused));
    assert!(fake.clipboard_of().changed().is_empty());
    drop(lent);
    let ran = session.run(&mut fake, number, &set).unwrap();
    assert_eq!(ran.stopped, None);
    // The end of the batch lets go of it.
    other.has_the_clipboard().unwrap();
}

#[test]
fn a_copy_and_a_paste_by_keys_that_are_held_count_as_those() {
    for lines in [
        "hold ctrl\nkey c\nrelease\nclipboard get",
        "hold ctrl\nhold c\nrelease\nclipboard get",
    ] {
        let mut fake = machine();
        fake.clipboard_of().app_copies("from the app");
        let ran = run(Mode::Drive, &mut fake, lines);
        assert_eq!(read(&ran), [(4, "from the app")], "{ran:?}");
        assert!(fake.asked().is_empty());
        assert_eq!(fake.clipboard_of().now(), Some("theirs"));
    }
    let mut fake = machine();
    fake.set_window(window(), tree_focused_on("Password"));
    for line in ["key v", "hold v"] {
        let ran = run(Mode::Drive, &mut fake, &format!("hold ctrl\n{line}"));
        assert_eq!((ran.done, stop_code(&ran)), (1, Some(ErrorCode::Refused)));
        assert!(fake.clipboard_of().pasted().is_empty());
    }
}

/// The batch waits for its paste to be taken, after its last line looked for
/// their input. What they copy in that time stays.
#[test]
fn what_the_person_copies_after_the_last_line_stays() {
    let mut fake = machine();
    let drive = Drive {
        pause_grace_millis: 0,
        ..Drive::default()
    };
    let least = super::names_tests::millis(u64::from(drive.clipboard_millis));
    fake.clipboard_of().person_copies("newer", least);
    let mut session = timed(Mode::Drive, &fake).with_person(&drive);
    let (number, _) = session.observe(&mut fake).unwrap();
    let lines = batch("clipboard set \"a\"\nkey ctrl+v");
    let ran = session.run(&mut fake, number, &lines).unwrap();
    assert_eq!((ran.done, ran.stopped), (2, None));
    assert_eq!(fake.clipboard_of().now(), Some("newer"));
    let last = fake.clipboard_of().changed().last();
    assert_eq!(last, Some(&Changed::GaveBack(true)));
    assert!(session.paused() && ran.paused.is_some());
}
