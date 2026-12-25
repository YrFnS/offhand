//! `close "App"`: unasked for what the session opened itself, after a yes
//! for the rest, and never by force.

use super::fixtures::{MODES, WINDOW, batch, fake, rules, session, stop_code, tree, window};
use super::names_tests::millis;
use super::opening_tests::{only, run, unbound};
use super::{BatchResult, Session, Way};
use crate::agents::fixtures::Folder;
use crate::config::{Actions, Limits};
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::platform::fake::FakePlatform;
use crate::platform::{Answer, MadeBy, Window, WindowHandle};

const OTHER: WindowHandle = WindowHandle(8);
const THIRD: WindowHandle = WindowHandle(9);

fn process(id: u32) -> MadeBy {
    MadeBy::Process { id, started: 1 }
}

/// A window of "Mail" beside the fixture's own.
fn mail(handle: WindowHandle, title: &str) -> Window {
    Window {
        handle,
        title: title.to_owned(),
        focused: false,
        ..window()
    }
}

/// A machine where opening "Mail" brings the fixture window, of process 20.
fn machine() -> FakePlatform {
    let mut fake = FakePlatform::new();
    fake.set_installed(&["Mail"]);
    fake.brings("Mail", millis(0), window(), tree());
    fake.set_made_by(WINDOW, process(20));
    fake
}

/// A session on the person's desktop with no window yet.
fn drives(mode: Mode, fake: &FakePlatform) -> Session {
    let actions = Actions { scroll_amount: 3 };
    let session = Session::unbound(mode, rules(), Limits::default(), actions);
    session.with_pause(fake.sleeper()).with_clock(fake.clock())
}

fn why(ran: BatchResult) -> Error {
    ran.stopped.expect("the batch stopped").error
}

/// Opens "Mail" in a drive session, works in it, does `then` to the desktop
/// and closes it.
fn opens_and_closes(fake: &mut FakePlatform, then: impl FnOnce(&mut FakePlatform)) -> BatchResult {
    let mut session = drives(Mode::Drive, fake);
    let ran = run(&mut session, fake, "open \"Mail\"\nwait \"unread\"").unwrap();
    assert_eq!(ran.stopped, None);
    then(fake);
    let (number, _) = session.observe(fake).unwrap();
    let batch = batch("close \"mail\"");
    session
        .run_opening(fake, number, &batch, &mut only)
        .unwrap()
}

#[test]
fn an_app_the_session_opened_closes_unasked() {
    let mut fake = machine();
    let ran = opens_and_closes(&mut fake, |_| {});
    assert_eq!((ran.done, ran.stopped), (1, None));
    assert_eq!(fake.closed(), [WINDOW]);
    assert!(fake.asked().is_empty());
}

#[test]
fn every_app_of_the_agents_own_desktop_closes_unasked() {
    let mut fake = machine();
    fake.set_program("Mail", "Mail Client");
    let named = Window {
        app: "Mail Client".to_owned(),
        ..window()
    };
    fake.brings("Mail", millis(0), named, tree());
    let mut session = unbound(&fake);
    let ran = run(
        &mut session,
        &mut fake,
        "open \"Mail\"\nwait 1\nclose \"Mail\"",
    )
    .unwrap();
    assert_eq!((ran.done, ran.stopped), (3, None));
    assert_eq!(fake.closed(), [WINDOW]);
    assert!(fake.asked().is_empty());
}

#[test]
fn a_copy_that_ran_before_stays() {
    let mut fake = machine();
    fake.set_window(mail(OTHER, "Theirs"), tree());
    fake.set_made_by(OTHER, process(10));
    let ran = opens_and_closes(&mut fake, |_| {});
    assert_eq!(ran.stopped, None);
    assert_eq!(fake.closed(), [WINDOW]);
    assert!(fake.asked().is_empty());
}

#[test]
fn what_the_session_may_not_have_opened_alone_is_asked_about() {
    // The app opened its window in the process that ran.
    let mut handed_over = machine();
    handed_over.set_window(mail(OTHER, "Theirs"), tree());
    handed_over.set_made_by(OTHER, process(20));
    // No process is known.
    let mut unknown = machine();
    unknown.set_made_by(WINDOW, MadeBy::Unknown);
    for mut fake in [handed_over, unknown] {
        let ran = opens_and_closes(&mut fake, |_| {});
        assert_eq!(why(ran).code, ErrorCode::NeedsConfirm);
        assert_eq!((fake.asked().len(), fake.closed().len()), (1, 0));
    }
    // The person started one too before the session read a window.
    let mut fake = machine();
    let mut session = drives(Mode::Drive, &fake);
    run(&mut session, &mut fake, "open \"Mail\"").unwrap();
    fake.set_window(mail(THIRD, "Theirs"), tree());
    fake.set_made_by(THIRD, process(30));
    session.bind_to(&window()).unwrap();
    let (number, _) = session.observe(&mut fake).unwrap();
    let ran = session
        .run(&mut fake, number, &batch("close \"Mail\""))
        .unwrap();
    assert_eq!(why(ran).code, ErrorCode::NeedsConfirm);
    assert!(fake.closed().is_empty());
}

#[test]
fn a_window_read_later_is_not_taken_for_the_one_that_was_opened() {
    let mut fake = machine();
    fake.set_window(
        Window {
            app: "Notes".to_owned(),
            ..mail(OTHER, "Notes")
        },
        tree(),
    );
    fake.set_made_by(OTHER, process(10));
    let mut session = drives(Mode::Drive, &fake);
    run(&mut session, &mut fake, "open \"Mail\"").unwrap();
    session.bind(OTHER).unwrap();
    session.observe(&mut fake).unwrap();
    // From here on the person may have started it as well as the session.
    session.unbind();
    session.bind_to(&window()).unwrap();
    let (number, _) = session.observe(&mut fake).unwrap();
    let ran = session
        .run(&mut fake, number, &batch("close \"Mail\""))
        .unwrap();
    assert_eq!(why(ran).code, ErrorCode::NeedsConfirm);
}

#[test]
fn any_other_app_waits_for_the_person_and_their_yes_closes_all_its_windows() {
    for (answer, closed) in [(Answer::No, 0), (Answer::TimedOut, 0), (Answer::Yes, 2)] {
        let mut fake = fake();
        fake.set_window(mail(OTHER, "Draft"), tree());
        fake.answer(answer);
        let mut session = session(Mode::Drive);
        let (number, _) = session.observe(&mut fake).unwrap();
        let ran = session
            .run(&mut fake, number, &batch("close \"Mail\""))
            .unwrap();
        assert_eq!(ran.stopped.is_none(), answer == Answer::Yes);
        assert_eq!(fake.closed().len(), closed);
        let (question, _) = &fake.asked()[0];
        assert!(
            question.contains(
                "closes every window of \"Mail\", an app this session is not known to have \
                 opened (2 windows: \"Inbox\", \"Draft\")"
            ),
            "{question}"
        );
    }
}

#[test]
fn an_app_that_stays_is_said_and_not_ended() {
    let mut fake = machine();
    fake.stays(WINDOW);
    let slept = fake.slept();
    let ran = opens_and_closes(&mut fake, |_| {});
    let error = why(ran);
    assert_eq!(error.code, ErrorCode::Refused);
    assert!(
        (error.message)
            .starts_with("1 window of \"mail\" asked to close and still there: \"Inbox\""),
        "{}",
        error.message
    );
    assert!(fake.slept() - slept >= millis(1500));
}

#[test]
fn the_modes_answer_it_as_they_answer_open() {
    for mode in MODES {
        let mut fake = fake();
        let mut session = session(mode);
        let (number, _) = session.observe(&mut fake).unwrap();
        let ran = session
            .run(&mut fake, number, &batch("close \"Mail\""))
            .unwrap();
        let (code, asked) = match mode {
            Mode::DryRun | Mode::Guide => (ErrorCode::NeedsConfirm, 0),
            Mode::Background => (ErrorCode::NeedsDrive, 0),
            Mode::Auto | Mode::Drive => (ErrorCode::NeedsConfirm, 1),
        };
        assert_eq!((stop_code(&ran), fake.asked().len()), (Some(code), asked));
        assert!(fake.closed().is_empty());
        let ran = session
            .run(&mut fake, number, &batch("close \"Post\""))
            .unwrap();
        assert_eq!(stop_code(&ran), Some(ErrorCode::InvalidCommand));
        assert_eq!(fake.asked().len(), asked, "nobody is asked about no app");
    }
}

#[test]
fn auto_mode_says_that_it_was_on_the_persons_screen() {
    let mut fake = fake();
    fake.answer(Answer::Yes);
    let mut session = session(Mode::Auto);
    let (number, _) = session.observe(&mut fake).unwrap();
    let ran = session
        .run(&mut fake, number, &batch("close \"Mail\""))
        .unwrap();
    assert_eq!((ran.stopped, ran.ways), (None, vec![(1, Way::Screen)]));
}

#[test]
fn a_window_another_agent_works_closes_for_nobody() {
    let folder = Folder::new("session-close");
    let (mut first, mut second) = (fake(), fake());
    let mut works = session(Mode::Background).with_seat(Some(folder.agent("a")));
    let (number, _) = works.observe(&mut first).unwrap();
    works.run(&mut first, number, &batch("click #2")).unwrap();
    let mut closes = session(Mode::Drive).with_seat(Some(folder.agent("b")));
    let (number, _) = closes.observe(&mut second).unwrap();
    let ran = closes
        .run(&mut second, number, &batch("close \"Mail\""))
        .unwrap();
    assert_eq!(why(ran).code, ErrorCode::Refused);
    assert!(second.asked().is_empty() && second.closed().is_empty());
}

/// A browser puts a window the person opens in the process that runs, the
/// session's own here.
#[test]
fn a_window_that_came_later_in_the_sessions_own_app_is_asked_about() {
    let mut fake = machine();
    let ran = opens_and_closes(&mut fake, |fake| {
        fake.set_window(mail(OTHER, "Theirs"), tree());
        fake.set_made_by(OTHER, process(20));
    });
    assert_eq!(why(ran).code, ErrorCode::NeedsConfirm);
    assert!(fake.closed().is_empty());
    let question = &fake.asked()[0].0;
    let said =
        "\"mail\", which this session opened, and not all of them were there then (2 windows: ";
    assert!(question.contains(said), "{question}");
}

#[test]
fn a_window_another_agent_took_while_the_person_was_asked_stays() {
    let folder = Folder::new("session-close-asked");
    let (mut first, mut second) = (fake(), fake());
    let closes = session(Mode::Drive).with_seat(Some(folder.agent("b")));
    let command = &batch("close \"Mail\"")[0];
    let closing = closes.closing(&mut second, command).unwrap().unwrap();
    closes.unworked(&mut second, &closing).unwrap();
    let mut works = session(Mode::Background).with_seat(Some(folder.agent("a")));
    let (number, _) = works.observe(&mut first).unwrap();
    works.run(&mut first, number, &batch("click #2")).unwrap();
    let refused = closes.unworked(&mut second, &closing).unwrap_err();
    assert_eq!(refused.code, ErrorCode::Refused);
}
