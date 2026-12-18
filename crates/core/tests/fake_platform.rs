//! The fake platform, used the way another crate's tests would use it.

use std::time::{Duration, Instant};

use offhand_core::actions::{Button, Direction, Key, NamedKey};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::{Bounds, Role, Snapshot};
use offhand_core::platform::fake::{FakePlatform, Received};
use offhand_core::platform::{
    Answer, ElementAction, ElementHandle, InputEvent, InputKey, Modifier, PersonWatch, Platform,
    RawElement, Window, WindowHandle,
};

fn window(handle: u64, title: &str) -> Window {
    Window {
        handle: WindowHandle(handle),
        app: "Editor".to_owned(),
        title: title.to_owned(),
        // On a monitor left of the main one.
        bounds: Bounds {
            x: -1280,
            y: 0,
            width: 800,
            height: 600,
        },
        focused: true,
    }
}

fn root(handle: u64, name: &str) -> RawElement {
    RawElement::new(ElementHandle(handle), Role::Window, name)
}

#[test]
fn it_answers_from_its_script_through_the_trait() {
    let mut fake = FakePlatform::new();
    fake.set_window(window(7, "notes.txt"), root(70, "notes.txt"));
    fake.set_window(window(8, "todo.txt"), root(80, "todo.txt"));
    let platform: &mut dyn Platform = &mut fake;

    assert_eq!(
        platform.windows().unwrap(),
        [window(7, "notes.txt"), window(8, "todo.txt")]
    );
    let snapshot = Snapshot::from_tree(platform.snapshot(WindowHandle(8)).unwrap());
    assert_eq!(snapshot.handle(1), Some(ElementHandle(80)));
}

#[test]
fn scripting_a_window_again_replaces_it() {
    let mut fake = FakePlatform::new();
    fake.set_window(window(7, "notes.txt"), root(70, "old"));
    fake.set_window(window(7, "notes.txt *"), root(71, "new"));

    assert_eq!(fake.windows().unwrap(), [window(7, "notes.txt *")]);
    assert_eq!(fake.snapshot(WindowHandle(7)).unwrap(), root(71, "new"));
}

#[test]
fn a_window_it_was_never_given_is_a_stale_ref() {
    let error = FakePlatform::new().snapshot(WindowHandle(9)).unwrap_err();
    assert_eq!(error.code, ErrorCode::StaleRef);
}

#[test]
fn it_says_which_window_shows_at_a_point_once_a_test_scripts_what_covers() {
    // The window holds the points from -1280,0 to -481,599.
    let mut fake = FakePlatform::new();
    fake.set_window(window(7, "notes.txt"), root(70, "notes.txt"));
    let cannot_say = fake.shows_at(WindowHandle(7), -1000, 100).unwrap_err();
    assert_eq!(cannot_say.code, ErrorCode::Unsupported);

    fake.set_covers(&[Bounds {
        x: -1100,
        y: 0,
        width: 100,
        height: 50,
    }]);
    let mut shows = |x, y| fake.shows_at(WindowHandle(7), x, y).unwrap();
    assert!(shows(-1280, 0) && shows(-481, 599));
    assert!(!shows(-480, 599), "the right edge is outside the window");
    assert!(!shows(-1100, 0) && !shows(-1001, 49), "covered");
    assert!(shows(-1000, 49) && shows(-1001, 50), "beside the cover");
    let gone = fake.shows_at(WindowHandle(9), 0, 0).unwrap_err();
    assert_eq!(gone.code, ErrorCode::StaleRef);
}

/// A window's tree: a root holding a list, which holds a focused field.
fn nested() -> RawElement {
    let mut field = RawElement::new(ElementHandle(72), Role::TextField, "Title");
    field.state.focused = true;
    let mut list = RawElement::new(ElementHandle(71), Role::List, "Notes");
    list.children = vec![field];
    let mut tree = root(70, "notes.txt");
    tree.children = vec![list];
    tree
}

#[test]
fn it_says_which_element_holds_focus_in_a_window() {
    let mut fake = FakePlatform::new();
    fake.set_window(window(7, "notes.txt"), nested());
    fake.set_window(window(8, "todo.txt"), root(80, "todo.txt"));

    let focused = fake.focused(WindowHandle(7)).unwrap().unwrap();
    assert_eq!(
        (focused.handle, focused.name.as_str()),
        (ElementHandle(72), "Title")
    );
    assert!(focused.state.focused);
    assert_eq!(
        fake.focused(WindowHandle(8)).unwrap(),
        None,
        "focus is in the other window"
    );
    let error = fake.focused(WindowHandle(9)).unwrap_err();
    assert_eq!(error.code, ErrorCode::StaleRef);
}

#[test]
fn it_reads_one_element_as_its_tree_has_it_now() {
    let mut fake = FakePlatform::new();
    fake.set_window(window(7, "notes.txt"), nested());
    fake.set_window(window(8, "todo.txt"), root(80, "todo.txt"));

    let list = fake.element(ElementHandle(71)).unwrap();
    assert_eq!(list.name, "Notes");
    assert!(
        list.children.is_empty(),
        "one element, without its children"
    );
    assert_eq!(
        fake.element(ElementHandle(80)).unwrap(),
        root(80, "todo.txt")
    );

    // The window is scripted again: the screen changed.
    let mut renamed = nested();
    renamed.children[0].name = "Tasks".to_owned();
    renamed.children[0].children.clear();
    fake.set_window(window(7, "notes.txt"), renamed);
    assert_eq!(fake.element(ElementHandle(71)).unwrap().name, "Tasks");
    let gone = fake.element(ElementHandle(72)).unwrap_err();
    assert_eq!(gone.code, ErrorCode::StaleRef);
    assert_eq!(fake.focused(WindowHandle(7)).unwrap(), None);
}

#[test]
fn reads_are_not_recorded() {
    let mut fake = FakePlatform::new();
    fake.set_window(window(7, "notes.txt"), nested());

    fake.focused(WindowHandle(7)).unwrap();
    fake.element(ElementHandle(71)).unwrap();
    assert!(fake.received().is_empty());
}

#[test]
fn it_records_actions_and_input_events_in_order() {
    let mut fake = FakePlatform::new();
    let shift = InputKey::Modifier(Modifier::Shift);

    fake.act(ElementHandle(70), &ElementAction::Press).unwrap();
    fake.input(&InputEvent::KeyDown(shift)).unwrap();
    fake.input(&InputEvent::ButtonDown(Button::Left)).unwrap();
    fake.input(&InputEvent::ButtonUp(Button::Left)).unwrap();
    fake.input(&InputEvent::KeyUp(shift)).unwrap();

    assert_eq!(
        fake.received(),
        [
            Received::Action(ElementHandle(70), ElementAction::Press),
            Received::Input(InputEvent::KeyDown(shift)),
            Received::Input(InputEvent::ButtonDown(Button::Left)),
            Received::Input(InputEvent::ButtonUp(Button::Left)),
            Received::Input(InputEvent::KeyUp(shift)),
        ]
    );
}

#[test]
fn every_kind_of_action_and_event_is_recorded_as_sent() {
    let mut fake = FakePlatform::new();
    let actions = [
        ElementAction::Press,
        ElementAction::Focus,
        ElementAction::SetValue("Sam".to_owned()),
        ElementAction::Scroll {
            direction: Direction::Down,
            amount: 5,
        },
    ];
    let mut events = vec![
        InputEvent::PointerMove { x: -40, y: 300 },
        InputEvent::Wheel {
            direction: Direction::Up,
            amount: 2,
        },
        InputEvent::Text("héllo\n".to_owned()),
    ];
    // Every key and each modifier goes down and comes up on its own.
    for key in [
        InputKey::Key(Key::Char('t')),
        InputKey::Key(Key::Named(NamedKey::Enter)),
        InputKey::Key(Key::Named(NamedKey::F(24))),
        InputKey::Modifier(Modifier::Ctrl),
        InputKey::Modifier(Modifier::Shift),
        InputKey::Modifier(Modifier::Alt),
        InputKey::Modifier(Modifier::Meta),
    ] {
        events.extend([InputEvent::KeyDown(key), InputEvent::KeyUp(key)]);
    }

    let mut expected = Vec::new();
    for action in &actions {
        fake.act(ElementHandle(3), action).unwrap();
        expected.push(Received::Action(ElementHandle(3), action.clone()));
    }
    for event in &events {
        fake.input(event).unwrap();
        expected.push(Received::Input(event.clone()));
    }
    assert_eq!(fake.received(), expected);
}

#[test]
fn it_answers_each_question_as_scripted_and_records_what_it_was_asked() {
    let mut fake = FakePlatform::new();
    fake.answer(Answer::Yes);
    fake.answer(Answer::No);
    let (short, long) = (Duration::from_millis(5), Duration::from_secs(30));

    assert_eq!(fake.confirm("Send it?", short), Ok(Answer::Yes));
    assert_eq!(fake.confirm("Delete it?", long), Ok(Answer::No));
    // Nobody is left to answer: the question times out.
    assert_eq!(fake.confirm("Still there?", long), Ok(Answer::TimedOut));

    let asked = |question: &str, wait| (question.to_owned(), wait);
    assert_eq!(
        fake.asked(),
        [
            asked("Send it?", short),
            asked("Delete it?", long),
            asked("Still there?", long),
        ]
    );
    assert!(fake.received().is_empty(), "a question is no act");
}

#[test]
fn an_injected_failure_fails_the_next_call_only() {
    let mut fake = FakePlatform::new();
    let down = InputEvent::KeyDown(InputKey::Key(Key::Char('a')));

    fake.fail_next(Error::new(ErrorCode::PermissionMissing, "input is blocked"));
    let error = fake.input(&down).unwrap_err();
    assert_eq!(error.code, ErrorCode::PermissionMissing);
    assert_eq!(error.message, "input is blocked");
    assert!(fake.received().is_empty(), "a failed call posts nothing");

    fake.input(&down).unwrap();
    assert_eq!(fake.received(), [Received::Input(down)]);
}

#[test]
fn an_injected_failure_reaches_every_method() {
    let mut fake = FakePlatform::new();
    fake.set_window(window(7, "notes.txt"), root(70, "notes.txt"));
    let fail =
        |fake: &mut FakePlatform| fake.fail_next(Error::new(ErrorCode::Io, "the OS said no"));

    fail(&mut fake);
    assert_eq!(fake.windows().unwrap_err().code, ErrorCode::Io);
    fail(&mut fake);
    assert_eq!(
        fake.snapshot(WindowHandle(7)).unwrap_err().code,
        ErrorCode::Io
    );
    fail(&mut fake);
    assert_eq!(
        fake.focused(WindowHandle(7)).unwrap_err().code,
        ErrorCode::Io
    );
    fail(&mut fake);
    assert_eq!(
        fake.element(ElementHandle(70)).unwrap_err().code,
        ErrorCode::Io
    );
    fail(&mut fake);
    let acted = fake.act(ElementHandle(70), &ElementAction::Focus);
    assert_eq!(acted.unwrap_err().code, ErrorCode::Io);
    assert!(fake.received().is_empty());

    // A question that fails is not shown, and uses up no scripted answer.
    fake.answer(Answer::Yes);
    fail(&mut fake);
    let asked = fake.confirm("Send it?", Duration::from_secs(1));
    assert_eq!(asked.unwrap_err().code, ErrorCode::Io);
    assert!(fake.asked().is_empty());
    assert_eq!(
        fake.confirm("Send it?", Duration::from_secs(1)),
        Ok(Answer::Yes)
    );

    // A watch that fails to start has not started.
    let esc = Key::Named(NamedKey::Escape);
    fail(&mut fake);
    assert_eq!(fake.presses(esc).unwrap_err().code, ErrorCode::Io);
    assert!(fake.watched().is_empty());
}

#[test]
fn a_failure_can_be_put_after_calls_that_go_through() {
    let mut fake = FakePlatform::new();
    fake.fail_after(2, Error::new(ErrorCode::Io, "the OS said no"));
    assert_eq!(fake.windows(), Ok(Vec::new()));
    assert_eq!(fake.windows(), Ok(Vec::new()));
    assert_eq!(fake.windows().unwrap_err().code, ErrorCode::Io);
    assert_eq!(fake.windows(), Ok(Vec::new()));
}

#[test]
fn a_watched_key_reports_the_presses_scripted_for_each_call() {
    let mut fake = FakePlatform::new();
    let (esc, f9) = (Key::Named(NamedKey::Escape), Key::Named(NamedKey::F(9)));
    let first = Instant::now();
    let second = first + Duration::from_millis(300);
    fake.press(&[first, second]);
    fake.press(&[]);
    fake.press(&[second]);

    // The call that starts the watch has seen nothing yet.
    assert_eq!(fake.presses(esc), Ok(Vec::new()));
    assert_eq!(fake.presses(esc), Ok(vec![first, second]));
    assert_eq!(fake.presses(esc), Ok(Vec::new()));
    // Another key is another watch, which starts with nothing too.
    assert_eq!(fake.presses(f9), Ok(Vec::new()));
    assert_eq!(fake.presses(f9), Ok(vec![second]));
    assert_eq!(
        fake.presses(f9),
        Ok(Vec::new()),
        "nobody presses unscripted"
    );
    assert_eq!(fake.watched(), [esc, f9]);
    assert!(fake.received().is_empty(), "a watch is no act");
}

#[test]
fn the_watch_for_the_person_sees_what_is_scripted_and_forgets_it_at_an_answer() {
    let mut fake = FakePlatform::new();
    let look = |fake: &mut FakePlatform| fake.person_input(PersonWatch::Look).unwrap();
    assert_eq!(look(&mut fake), None, "no watch runs yet");

    let start = PersonWatch::Start { moves: true };
    let began = fake.person_input(start).unwrap().expect("a watch");
    assert_eq!(began.latest, None);
    fake.person().acts_after(1, Duration::from_millis(40));
    assert_eq!(look(&mut fake), Some(began), "one look sees nothing");
    let seen = look(&mut fake).expect("the watch runs");
    assert_eq!(seen.latest, Some(began.since + Duration::from_millis(40)));

    // What they did while a question was open was their answer to it.
    fake.confirm("May it?", Duration::ZERO).unwrap();
    let after = look(&mut fake).expect("the watch runs");
    assert!(after.latest.is_none() && after.since >= began.since);

    assert_eq!(fake.person_input(PersonWatch::End).unwrap(), None);
    assert_eq!(look(&mut fake), None);
    assert_eq!(fake.person().asked(), [start, PersonWatch::End]);
}
