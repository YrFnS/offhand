//! Keys on the agent's own desktop for a page whose address is not one
//! `open` goes to unasked.

use std::time::{Duration, Instant};

use super::fixtures::{batch, fake_with, handle, tree};
use super::own_input_tests::{key, observed, posted, run, text, untouched};
use crate::actions::{Key, NamedKey};
use crate::desktop::Desktop;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::platform::fake::FakePlatform;
use crate::platform::{
    Answer, ElementAction, ElementHandle, InputEvent, Platform, Posted, RawElement, Window,
    WindowHandle,
};

/// A fake that `then` changes once, after the first post it takes.
struct Turns {
    fake: FakePlatform,
    then: Option<fn(&mut FakePlatform)>,
}

impl Platform for Turns {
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
    let mut turns = Turns { fake, then };
    let ran = session.run(&mut turns, number, &batch(lines)).unwrap();
    (turns.fake, ran.stopped.map(|stop| stop.error))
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
