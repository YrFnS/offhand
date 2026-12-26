//! A yes given before anything asked: what it covers, and what ends it.

use std::time::{Duration, Instant};

use super::fixtures::{
    WINDOW, batch, fake, fake_with, handle, node, rules, tree, tree_with, window,
};
use super::{BatchResult, Over, Session, ask_ahead, hold_ahead};
use crate::agents::fixtures::Folder;
use crate::config::Safety;
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::perception::Role;
use crate::platform::fake::FakePlatform;
use crate::platform::{Ahead, Answer, Holds, MadeBy, RawElement, WindowHandle};

const MAKER: MadeBy = MadeBy::Process { id: 4, started: 9 };
const REFUSED: Option<ErrorCode> = Some(ErrorCode::NeedsConfirm);

fn yes(site: Option<&str>) -> Ahead {
    Ahead {
        window: WINDOW,
        by: MAKER,
        site: site.map(str::to_owned),
    }
}

/// `fake` in which the person allowed Send ahead, on `site` or on no page.
fn allowed(mut fake: FakePlatform, site: Option<&str>) -> FakePlatform {
    fake.set_made_by(WINDOW, MAKER);
    fake.set_ahead(Some(yes(site)));
    fake
}

fn run(session: &mut Session, fake: &mut FakePlatform, line: &str) -> BatchResult {
    let (number, _) = session.observe(fake).unwrap();
    session.run(fake, number, &batch(line)).unwrap()
}

/// How a click on Send ends in a session that just started.
fn send(fake: &mut FakePlatform) -> Option<ErrorCode> {
    let mut session = super::fixtures::session(Mode::Background);
    super::fixtures::stop_code(&run(&mut session, fake, "click \"Send\""))
}

/// `tree` with all that is in its window in a page.
fn paged() -> RawElement {
    let mut tree = tree();
    let mut page = node(50, Role::Document, "Chat", None);
    page.children = std::mem::take(&mut tree.children);
    tree.children = vec![page];
    tree
}

#[test]
fn every_session_presses_it_unasked_until_the_yes_is_over() {
    let mut fake = allowed(fake(), None);
    for _ in 0..3 {
        assert_eq!(send(&mut fake), None);
    }
    assert!(fake.asked().is_empty(), "nobody was asked");
    assert_eq!(fake.received().len(), 3);
    fake.set_ahead(None);
    assert_eq!(send(&mut fake), REFUSED);
}

#[test]
fn it_covers_no_other_button() {
    for name in ["Send payment", "Send and delete", "Delete", "Publish"] {
        let tree = tree_with("Send", |send| send.name = name.to_owned());
        let mut fake = allowed(fake_with(tree), None);
        let mut session = Session::new(
            WINDOW,
            Mode::Background,
            crate::config::Config::default().risk_rules().unwrap(),
            crate::config::Limits::default(),
            crate::config::Actions::default(),
        );
        let ran = run(&mut session, &mut fake, "click #3");
        assert_eq!(super::fixtures::stop_code(&ran), REFUSED, "{name}");
    }
}

#[test]
fn it_covers_no_later_window_with_the_same_handle() {
    let later = MadeBy::Process { id: 4, started: 10 };
    for by in [later, MadeBy::Unknown] {
        let mut fake = allowed(fake(), None);
        fake.set_made_by(WINDOW, by);
        assert_eq!(send(&mut fake), REFUSED, "{by:?}");
        // Two that nobody can tell apart are not the same.
        fake.set_ahead(Some(Ahead {
            by: MadeBy::Unknown,
            ..yes(None)
        }));
        assert_eq!(send(&mut fake), REFUSED, "{by:?}");
    }
}

#[test]
fn it_covers_no_other_site() {
    let mut fake = allowed(fake(), Some("https://chat.example"));
    assert_eq!(send(&mut fake), REFUSED, "a button of no page");
    fake.draw_in_a_page_at(handle(3), 1, "https://chat.example/b");
    assert_eq!(send(&mut fake), None);
    fake.draw_in_a_page_at(handle(3), 1, "https://bank.example/b");
    assert_eq!(send(&mut fake), REFUSED);
}

#[test]
fn a_config_in_which_no_yes_lasts_has_this_one_neither() {
    let safety = Safety {
        send_minutes: 0,
        ..Safety::default()
    };
    let mut fake = allowed(fake(), None);
    let mut session = super::fixtures::session(Mode::Background).with_confirmation(&safety);
    let ran = run(&mut session, &mut fake, "click #3");
    assert_eq!(super::fixtures::stop_code(&ran), REFUSED);
    fake.set_ahead(None);
    fake.answer(Answer::Yes);
    let asked = ask_ahead(&mut fake, &window(), 5, (&safety, &rules()));
    assert_eq!(asked.unwrap_err().code, ErrorCode::Refused);
    assert_eq!(fake.asked().len(), 1, "only the line's own question");
}

fn ask(fake: &mut FakePlatform) -> Result<Ahead, ErrorCode> {
    let safety = Safety::default();
    ask_ahead(fake, &window(), 120, (&safety, &rules())).map_err(|error| error.code)
}

#[test]
fn only_a_yes_of_the_person_gives_one_and_the_question_says_what_it_covers() {
    for (answer, wanted) in [
        (Some(Answer::Yes), Ok(yes(Some("https://chat.example")))),
        (Some(Answer::No), Err(ErrorCode::NeedsConfirm)),
        (None, Err(ErrorCode::NeedsConfirm)),
    ] {
        let mut fake = fake_with(paged());
        fake.set_made_by(WINDOW, MAKER);
        fake.draw_in_a_page_at(handle(3), 1, "https://chat.example/a?b");
        if let Some(answer) = answer {
            fake.answer(answer);
        }
        assert_eq!(ask(&mut fake), wanted);
        let words = &fake.asked()[0].0;
        assert!(
            words.starts_with(
                "May AI agents press Send in the window below for the next 120 minutes without \
                 asking you?\nNo answer within 30 s means no.\n"
            ),
            "{words}"
        );
        assert!(words.ends_with("\nPage: https://chat.example"), "{words}");
    }
}

/// An app may show its Send only once there is something to send.
#[test]
fn a_page_that_shows_no_send_yet_is_known_by_what_it_shows() {
    let mut tree = paged();
    tree.children[0].children.retain(|one| one.name != "Send");
    let first = tree.children[0].children[0].handle;
    let mut fake = fake_with(tree);
    fake.set_made_by(WINDOW, MAKER);
    fake.draw_in_a_page_at(first, 1, "https://chat.example/a");
    fake.answer(Answer::Yes);
    assert_eq!(ask(&mut fake), Ok(yes(Some("https://chat.example"))));
}

#[test]
fn nobody_is_asked_where_the_yes_could_not_be_held_to_one_window_and_site() {
    // No process, a page with no address, and a yes that is there already.
    let mut unknown = fake();
    let mut page = fake_with(paged());
    page.set_made_by(WINDOW, MAKER);
    let mut held = allowed(fake(), None);
    for (fake, wanted) in [
        (&mut unknown, ErrorCode::Unsupported),
        (&mut page, ErrorCode::Unsupported),
        (&mut held, ErrorCode::Refused),
    ] {
        fake.answer(Answer::Yes);
        assert_eq!(ask(fake), Err(wanted));
        assert!(fake.asked().is_empty());
    }
}

const SHORT: Duration = Duration::from_millis(120);
const LONG: Duration = Duration::from_secs(600);

#[test]
fn it_ends_with_its_time_and_with_its_window() {
    let (safety, holds) = (Safety::default(), Holds::default());
    let mut fake = allowed(fake(), None);
    let began = Instant::now();
    let over = hold_ahead(&mut fake, None, (&yes(None), &holds, SHORT), &safety);
    assert_eq!(over, Ok(Over::Time));
    assert!(!holds.now());
    assert!(began.elapsed() >= SHORT);
    let other = Ahead {
        window: WindowHandle(99),
        ..yes(None)
    };
    let over = hold_ahead(&mut fake, None, (&other, &holds, LONG), &safety);
    assert_eq!(over, Ok(Over::Closed));
    assert!(!holds.now());
}

#[test]
fn the_person_ends_it_with_the_stop_key_and_from_outside() {
    let (safety, holds) = (Safety::default(), Holds::default());
    let mut fake = allowed(fake(), None);
    let now = Instant::now();
    fake.press(&[now, now + Duration::from_millis(100)]);
    let over = hold_ahead(&mut fake, None, (&yes(None), &holds, LONG), &safety);
    assert_eq!(over.unwrap_err().code, ErrorCode::Refused);
    assert!(!holds.now());

    let folder = Folder::new("ahead");
    let seat = folder.agent("allow");
    crate::agents::stop(&folder.files(), None).unwrap();
    let mut fake = allowed(super::fixtures::fake(), None);
    let over = hold_ahead(&mut fake, Some(seat), (&yes(None), &holds, LONG), &safety);
    assert!(over.unwrap_err().message.contains("offhand stop"));
}

/// The yes is over when nobody looks for its end any more, whatever holds the
/// looking up.
#[test]
fn it_holds_while_somebody_looks_for_its_end_and_not_after() {
    let holds = Holds::default();
    assert!(!holds.now());
    let theirs = holds.clone();
    let waits = std::thread::spawn(move || {
        let mut fake = allowed(fake(), None);
        let time = Duration::from_millis(600);
        hold_ahead(
            &mut fake,
            None,
            (&yes(None), &theirs, time),
            &Safety::default(),
        )
    });
    std::thread::sleep(Duration::from_millis(200));
    assert!(holds.now());
    assert_eq!(waits.join().unwrap(), Ok(Over::Time));
    assert!(!holds.now());
    holds.renew(Duration::from_millis(30));
    assert!(holds.now());
    std::thread::sleep(Duration::from_millis(60));
    assert!(!holds.now(), "nobody renewed it");
}
