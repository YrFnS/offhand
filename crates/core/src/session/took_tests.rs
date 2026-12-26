//! `set` on a field that says it took the text and did not.

use super::fixtures::{WINDOW, fake_with, handle, run, show, stop_code, tree};
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::platform::RawElement;
use crate::platform::fake::FakePlatform;

/// The window, with `value` in its field "To".
fn holding(value: &str) -> RawElement {
    let mut tree = tree();
    let to = tree.children.iter_mut().find(|one| one.handle == handle(4));
    to.expect("the field").value = Some(value.to_owned());
    tree
}

fn set(mode: Mode, fake: &mut FakePlatform) -> Option<ErrorCode> {
    stop_code(&run(mode, fake, "set #4 \"hello\""))
}

#[test]
fn a_field_that_keeps_what_it_held_fails_the_line() {
    for mode in [Mode::Background, Mode::Auto, Mode::Drive] {
        let mut fake = fake_with(holding("\n"));
        fake.keep_text();
        let ran = run(mode, &mut fake, "set #4 \"hello\"\nclick #2");
        assert_eq!(stop_code(&ran), Some(ErrorCode::Unsupported), "{mode:?}");
        assert_eq!(ran.done, 0, "{mode:?}: the next line does not run");
        let said = ran.stopped.expect("it stopped").error.message;
        assert!(said.contains("still holds what it did"), "{said}");
    }
}

#[test]
fn a_field_that_holds_the_text_already_is_not_doubted() {
    assert_eq!(
        set(Mode::Background, &mut fake_with(holding("hello"))),
        None
    );
}

#[test]
fn a_field_that_says_nothing_of_what_it_holds_is_not_doubted() {
    assert_eq!(set(Mode::Background, &mut fake_with(tree())), None);
}

#[test]
fn a_field_that_shows_the_text_late_or_in_its_own_way_took_it() {
    for shown in ["hello", "Hello."] {
        let mut fake = fake_with(holding(""));
        fake.keep_text();
        let window = crate::platform::Platform::windows(&mut fake).unwrap();
        let window = window.into_iter().find(|one| one.handle == WINDOW);
        fake.set_window_after(
            std::time::Duration::from_millis(200),
            window.expect("the window"),
            holding(shown),
        );
        let mut session = super::fixtures::session(Mode::Background).with_pause(fake.sleeper());
        let (number, _) = session.observe(&mut fake).unwrap();
        let ran = session.run(
            &mut fake,
            number,
            &super::fixtures::batch("set #4 \"hello\""),
        );
        assert_eq!(stop_code(&ran.unwrap()), None, "{shown}");
        show(&mut fake, tree());
    }
}

/// Of a long text the platform reads the beginning only, and that can be the
/// same before and after.
#[test]
fn a_text_that_is_read_in_part_proves_nothing() {
    let cut = |to: &mut crate::platform::RawElement| {
        to.value = Some("the beginning".to_owned());
        to.state.text_unread = true;
    };
    let mut fake = super::fixtures::fake_with(super::fixtures::tree_with("To", cut));
    fake.keep_text();
    let ran = super::fixtures::run(
        crate::modes::Mode::Background,
        &mut fake,
        "set \"To\" \"the beginning and more\"",
    );
    assert_eq!(super::fixtures::stop_code(&ran), None);
}

/// A browser tells what is in a minimized window only once it is back.
#[test]
fn a_field_in_a_minimized_window_is_not_doubted() {
    let mut fake = fake_with(holding("old"));
    fake.keep_text();
    let small = crate::actions::WindowChange::Minimize;
    crate::platform::Platform::window(&mut fake, WINDOW, Some(small)).unwrap();
    assert_eq!(set(Mode::Background, &mut fake), None);
}
