//! Posted text on the agent's own desktop after a tab or a line break,
//! which can move the keyboard, and keys for a page whose address is not
//! one `open` goes to unasked.

use std::time::{Duration, Instant};

use super::fixtures::{batch, fake, fake_with, handle, show, tree, tree_with};
use super::own_input_tests::{asks, key, observed, posted, run, text, untouched};
use super::own_page_tests::{asked, page};
use crate::actions::{Key, NamedKey};
use crate::desktop::Desktop;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::platform::fake::FakePlatform;
use crate::platform::{
    Answer, ElementAction, ElementHandle, InputEvent, Platform, Posted, RawElement, Window,
    WindowHandle,
};

/// A fake that `then` changes once, after the first post it takes, and
/// whose person presses the stop key while a question is open (`stops`).
struct Turns {
    fake: FakePlatform,
    then: Option<fn(&mut FakePlatform)>,
    stops: bool,
}

impl Platform for Turns {
    crate::lacks!(capture, apps, displays, open, person_input);

    fn windows(&mut self) -> Result<Vec<Window>, Error> {
        self.fake.windows()
    }

    fn snapshot(&mut self, window: WindowHandle) -> Result<RawElement, Error> {
        self.fake.snapshot(window)
    }

    fn focused(&mut self, window: WindowHandle) -> Result<Option<RawElement>, Error> {
        self.fake.focused(window)
    }

    fn element(&mut self, element: ElementHandle) -> Result<RawElement, Error> {
        self.fake.element(element)
    }

    fn act(&mut self, element: ElementHandle, action: &ElementAction) -> Result<(), Error> {
        self.fake.act(element, action)
    }

    fn input(&mut self, event: &InputEvent) -> Result<(), Error> {
        self.fake.input(event)
    }

    fn confirm(&mut self, question: &str, wait: Duration) -> Result<Answer, Error> {
        if self.stops {
            let now = Instant::now();
            self.fake.press(&[now, now + Duration::from_millis(300)]);
        }
        self.fake.confirm(question, wait)
    }

    fn presses(&mut self, key: Key) -> Result<Vec<Instant>, Error> {
        self.fake.presses(key)
    }

    fn shown_to_person(&mut self) -> bool {
        self.fake.shown_to_person()
    }

    fn post(&mut self, window: WindowHandle, what: &Posted) -> Result<(), Error> {
        self.fake.post(window, what)?;
        if let Some(then) = self.then.take() {
            then(&mut self.fake);
        }
        Ok(())
    }

    fn page(&mut self, window: WindowHandle, of: ElementHandle) -> Result<Option<String>, Error> {
        self.fake.page(window, of)
    }
}

/// Runs `lines` on `fake`, which `then` changes after its first post, in a
/// session on the agent's own desktop. Gives the fake and what stopped the
/// batch.
fn turned(
    mut fake: FakePlatform,
    then: fn(&mut FakePlatform),
    lines: &str,
) -> (FakePlatform, Option<Error>) {
    let (mut session, number) = observed(Mode::Background, Desktop::Own, &mut fake);
    let then = Some(then);
    let stops = false;
    let mut turns = Turns { fake, then, stops };
    let ran = session.run(&mut turns, number, &batch(lines)).unwrap();
    (turns.fake, ran.stopped.map(|stop| stop.error))
}

#[test]
fn a_stop_while_the_rest_is_asked_about_lets_none_of_it_out() {
    // The person says yes to the rest and has pressed the stop key twice
    // while the question was open: the stop wins.
    let mut fake = page(tree(), true);
    fake.answer(Answer::Yes);
    let (mut session, number) = observed(Mode::Background, Desktop::Own, &mut fake);
    let (then, stops) = (Some(secret as fn(&mut FakePlatform)), true);
    let mut turns = Turns { fake, then, stops };
    let ran = session.run(&mut turns, number, &batch(BROKEN)).unwrap();
    let stop = ran.stopped.expect("the person stopped the session").error;
    assert_eq!(stop.code, ErrorCode::Refused, "{stop}");
    assert_eq!(turns.fake.asked().len(), 1);
    assert_eq!(posted(&turns.fake), [text(4, "ab\n")]);
}

const BROKEN: &str = "focus #4\ntype \"ab\\ncd\"";

#[test]
fn text_after_a_line_break_or_a_tab_is_a_part_with_an_ask_of_its_own() {
    let mut on_page = page(tree(), true);
    assert_eq!(run(&mut on_page, BROKEN), None);
    assert_eq!(posted(&on_page), [text(4, "ab\n"), text(4, "cd")]);
    assert_eq!(on_page.asked_to_hold(), asked(4, 2));
    // So it is for an element that is a window, and after a tab.
    let mut native = fake();
    assert_eq!(run(&mut native, "focus #4\ntype \"a\\tb\\n\\nc\""), None);
    let wanted = [text(4, "a\t"), text(4, "b\n"), text(4, "\n"), text(4, "c")];
    assert_eq!(posted(&native), wanted);
}

#[test]
fn an_element_that_lost_the_keyboard_with_the_line_break_gets_none_of_the_rest() {
    // Enter moved the keyboard on, and the page does not give it back.
    let mut fake = fake_with(tree());
    fake.draw_in_a_page_at(handle(4), 1, "https://example.com/form");
    let (mut session, number) = observed(Mode::Background, Desktop::Own, &mut fake);
    let ran = session.run(&mut fake, number, &batch(BROKEN)).unwrap();
    let stop = ran.stopped.expect("the second part was refused").error;
    assert_eq!(stop.code, ErrorCode::Refused);
    let told = "the first 3 of the 5 characters were posted, and then: ";
    assert!(stop.message.starts_with(told), "{stop}");
    assert_eq!(posted(&fake), [text(4, "ab\n")]);
    assert_eq!(fake.asked_to_hold(), asked(4, 2));
}

/// The line break turned the field into one for a password.
fn secret(fake: &mut FakePlatform) {
    show(fake, tree_with("To", |to| to.state.password = true));
}

/// The line break put another element where the field was.
fn gone(fake: &mut FakePlatform) {
    show(fake, tree_with("To", |to| to.name = "Cc".to_owned()));
}

#[test]
fn what_follows_a_line_break_is_judged_again_on_the_target_as_it_then_is() {
    let (fake, stop) = turned(page(tree(), true), secret, BROKEN);
    let stop = stop.expect("nobody said yes");
    assert_eq!(stop.code, ErrorCode::NeedsConfirm, "{stop}");
    let told = "the first 3 of the 5 characters";
    assert!(stop.message.contains(told), "{stop}");
    assert_eq!(fake.asked().len(), 1);
    assert_eq!(posted(&fake), [text(4, "ab\n")]);
    // With a yes the rest is posted, to the element that was judged.
    let mut said_yes = page(tree(), true);
    said_yes.answer(Answer::Yes);
    let (fake, stop) = turned(said_yes, secret, BROKEN);
    assert_eq!(stop, None);
    assert_eq!(posted(&fake), [text(4, "ab\n"), text(4, "cd")]);
    assert_eq!(fake.asked_to_hold(), asked(4, 2));

    // A target that is gone by then gets nothing more.
    let (fake, stop) = turned(page(tree(), true), gone, BROKEN);
    assert_eq!(stop.map(|stop| stop.code), Some(ErrorCode::StaleRef));
    assert_eq!(posted(&fake), [text(4, "ab\n")]);

    // One question for the whole line where the rest holds nothing risky.
    let field = tree_with("To", |to| to.name = "Send to".to_owned());
    let parts = [text(4, "a\n"), text(4, "b")];
    asks(&field, "focus #4\ntype \"a\\nb\"", &parts);
}

/// The fixture screen as the page at `address` draws it.
fn page_at(address: &str) -> FakePlatform {
    let mut fake = fake_with(tree());
    for id in [3, 4, 8] {
        fake.draw_in_a_page_at(handle(id), usize::MAX, address);
    }
    fake
}

#[test]
fn keys_go_to_a_page_only_at_an_address_open_goes_to_unasked() {
    for (address, told) in [
        (
            "devtools://devtools/bundled/app.html?x=1",
            "starts `devtools:`",
        ),
        ("edge://settings/", "starts `edge:`"),
        ("chrome://newtab/", "starts `chrome:`"),
        ("file:///C:/Users/sam/page.html", "starts `file:`"),
        ("about:blank", "starts `about:`"),
        // The fixtures' rules name `https` alone, as a file's may.
        ("http://example.com/", "starts `http:`"),
        ("https:example.com", "starts `https:`"),
        ("DevTools", "it gives no address"),
        ("", "it gives no address"),
    ] {
        // The password field among them: nobody is asked about a line
        // that cannot run.
        for line in [
            "focus #4\ntype \"a\"",
            "focus #4\nkey enter",
            "focus #8\ntype \"a\"",
        ] {
            let mut fake = page_at(address);
            fake.answer(Answer::Yes);
            let (mut session, number) = observed(Mode::Background, Desktop::Own, &mut fake);
            let ran = session.run(&mut fake, number, &batch(line)).unwrap();
            let stop = ran
                .stopped
                .unwrap_or_else(|| panic!("{address}: {line} ran"));
            let stop = stop.error;
            assert_eq!(stop.code, ErrorCode::Unsupported, "{address}: {line}");
            assert!(stop.message.contains(told), "{address}: {stop}");
            assert!(!stop.message.contains("x=1"), "{stop}");
            assert!(untouched(&fake), "{address}: {line}");
            assert!(fake.asked().is_empty() && fake.asked_to_hold().is_empty());
        }
    }
    let mut web = page_at("https://example.com/search?q=1");
    assert_eq!(run(&mut web, "focus #4\ntype \"a\"\nkey enter"), None);
    assert_eq!(web.posted().len(), 2);
}

/// The page of the field went to the browser's developer tools.
fn tools(fake: &mut FakePlatform) {
    fake.draw_in_a_page_at(handle(4), usize::MAX, "devtools://devtools/x");
}

#[test]
fn a_page_that_went_to_another_address_gets_no_more_of_a_line() {
    let long = "a".repeat(150);
    let tab = key(4, NamedKey::Tab);
    for (lines, posts, told) in [
        (
            format!("focus #4\ntype \"{long}\""),
            text(4, &long[..100]),
            "the first 100 of the 150",
        ),
        (BROKEN.to_owned(), text(4, "ab\n"), "the first 3 of the 5"),
        (
            "focus #4\nkey tab*3".to_owned(),
            tab,
            "the first 1 of the 3",
        ),
    ] {
        let (fake, stop) = turned(page_at("https://example.com/"), tools, &lines);
        let stop = stop.unwrap_or_else(|| panic!("{lines} ran"));
        assert_eq!(stop.code, ErrorCode::Unsupported, "{lines}: {stop}");
        assert!(stop.message.contains(told), "{lines}: {stop}");
        assert_eq!(posted(&fake), [posts], "{lines}");
    }
}
