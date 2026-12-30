//! The session's window on a platform that says less, or knows more, than
//! the fake one does.

use std::time::{Duration, Instant};

use offhand_core::actions::{Key, WindowChange};
use offhand_core::config::Config;
use offhand_core::desktop::Desktop;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Filter;
use offhand_core::platform::fake::FakePlatform;
use offhand_core::platform::{
    Answer, ElementAction, ElementHandle, InputEvent, Placed, Platform, RawElement, Window,
    WindowHandle,
};

use super::holder::Holder;
use super::test_client::{BACKGROUND, one_window};
use crate::agents::seat;
use crate::agents_tests::Scratch;
use crate::args::Pick;
use crate::test_desktop::{bare, desktop, window};

/// A fake that keeps a real platform's word on window handles: a handle
/// names the window that was listed under it, and reading it fails with
/// `stale_ref` once another window has it, until a new listing gives it
/// out again. The app stands in for the process that made the window.
struct Relisting {
    fake: FakePlatform,
    listed: Vec<Window>,
}

impl Relisting {
    fn still_listed(&mut self, window: WindowHandle) -> Result<(), Error> {
        let app = |windows: &[Window]| {
            let found = windows.iter().find(|listed| listed.handle == window);
            found.map(|listed| listed.app.clone())
        };
        let (listed, now) = (app(&self.listed), app(&self.fake.windows()?));
        if listed.is_some() && listed == now {
            return Ok(());
        }
        let gone = format!("no window has the handle {}", window.0);
        Err(Error::new(ErrorCode::StaleRef, gone))
    }
}

impl Platform for Relisting {
    offhand_core::lacks!(capture, apps, displays, open, person_input);

    fn windows(&mut self) -> Result<Vec<Window>, Error> {
        self.listed = self.fake.windows()?;
        Ok(self.listed.clone())
    }

    fn snapshot(&mut self, window: WindowHandle) -> Result<RawElement, Error> {
        self.still_listed(window)?;
        self.fake.snapshot(window)
    }

    /// What is on its screen never moves.
    fn moved(&mut self, window: WindowHandle) -> Result<Option<bool>, Error> {
        self.still_listed(window).map(|()| Some(false))
    }

    fn focused(&mut self, window: WindowHandle) -> Result<Option<RawElement>, Error> {
        self.still_listed(window)?;
        self.fake.focused(window)
    }

    fn window(&mut self, window: WindowHandle, to: Option<WindowChange>) -> Result<Placed, Error> {
        self.still_listed(window)?;
        self.fake.window(window, to)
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
}

#[test]
fn a_new_window_with_the_bound_windows_handle_is_not_the_sessions_window() {
    let mut platform = Relisting {
        fake: desktop(),
        listed: Vec::new(),
    };
    let mut holder = Holder::new(BACKGROUND, &one_window()).unwrap();
    let all = Filter::default();
    let notes = Pick::Handle(WindowHandle(101));
    holder.observe(&mut platform, &notes, &all).unwrap();
    // The session's window is read again while it is the same window.
    let (number, ..) = holder
        .observe(&mut platform, &Pick::Keyboard, &all)
        .unwrap();
    assert_eq!(number, 2);

    // It closes, and the OS gives its handle to a window of another app.
    let bank = window(101, "bank", "Transfer");
    platform.fake.set_window(bank, bare("Transfer"));
    for pick in [Pick::Keyboard, notes, Pick::App("bank".to_owned())] {
        let error = holder.observe(&mut platform, &pick, &all).unwrap_err();
        assert_eq!(error.code, ErrorCode::StaleRef, "{pick:?}");
        assert_eq!(error.message, "no window has the handle 101");
    }
    let still = "mode background on the person's desktop\nwindow 101 \"notepad\" \"notes.txt - \
                 Notepad\"\nsnapshot 2\nrunning";
    assert_eq!(holder.status(), still);
}

#[test]
fn a_new_window_with_the_handle_of_a_closed_one_is_a_new_one_of_the_session() {
    let mut platform = Relisting {
        fake: desktop(),
        listed: Vec::new(),
    };
    let mut holder = Holder::new(BACKGROUND, &Config::default()).unwrap();
    let all = Filter::default();
    let notes = Pick::Handle(WindowHandle(101));
    holder.observe(&mut platform, &notes, &all).unwrap();
    let bank = window(101, "bank", "Transfer");
    platform.fake.set_window(bank, bare("Transfer"));
    // Whoever names the old one is told, and so is whoever names none.
    for pick in [notes, Pick::Keyboard, Pick::Keyboard] {
        let error = holder.observe(&mut platform, &pick, &all).unwrap_err();
        assert_eq!(error.code, ErrorCode::StaleRef, "{pick:?}");
        assert!(error.message.contains("`status` lists"), "{error}");
        assert!(!error.message.contains("bank"), "{error}");
    }
    let none = "mode background on the person's desktop\nwindow none\nsnapshot 1\nrunning";
    assert_eq!(holder.status(), none);
    // No line runs meanwhile, and the new one is read by its own names.
    let refused = holder.act(&mut platform, 1, "focus #1").unwrap_err();
    assert_eq!(refused.code, ErrorCode::StaleRef);
    let bank = Pick::App("bank".to_owned());
    let (number, text, _) = holder.observe(&mut platform, &bank, &all).unwrap();
    assert!(
        number == 2 && text.starts_with("window 101 \"bank\""),
        "{text}"
    );
}

#[test]
fn no_window_in_front_takes_the_place_of_one_that_was_refused_and_closed() {
    let scratch = Scratch::new("refused-and-closed");
    let config = scratch.config();
    let agent = || {
        let holder = Holder::new(BACKGROUND, &config).unwrap();
        holder.placed(seat(&config, "mcp", BACKGROUND, Desktop::Person))
    };
    let ((mut one, mut two), all) = ((desktop(), desktop()), Filter::default());
    let [notes, mail] = [101, 103].map(|handle| Pick::Handle(WindowHandle(handle)));
    let mut other = agent();
    other.observe(&mut one, &mail, &all).unwrap();
    other.act(&mut one, 1, "click #7").unwrap();
    let mut holder = agent();
    holder.observe(&mut two, &notes, &all).unwrap();
    holder.observe(&mut two, &mail, &all).unwrap();
    let refused = holder.act(&mut two, 2, "click #7").unwrap_err();
    assert_eq!(refused.code, ErrorCode::Refused);
    two.close(WindowHandle(103));
    let error = holder.observe(&mut two, &Pick::Keyboard, &all).unwrap_err();
    assert_eq!(error.code, ErrorCode::StaleRef);
    assert!(error.message.contains("`status` lists"), "{error}");
    // It goes on in the one it has.
    assert_eq!(holder.observe(&mut two, &notes, &all).unwrap().0, 3);
}

#[test]
fn an_answer_says_so_when_only_what_is_on_screen_was_looked_at() {
    let mut platform = Relisting {
        fake: desktop(),
        listed: Vec::new(),
    };
    for (most, what) in [
        (500, "the window reads as before"),
        // One that prints #7 and not all there is.
        (
            7,
            "what is on screen, password fields aside, reads as before; observe reads the rest",
        ),
    ] {
        let mut config = Config::default();
        config.limits.snapshot_elements = most;
        let mut holder = Holder::new(BACKGROUND, &config).unwrap();
        let pick = Pick::Handle(WindowHandle(103));
        let read = holder.observe(&mut platform, &pick, &Filter::default());
        read.unwrap();
        // By its name as by its number, and the number is good after both.
        for line in ["click #7", r#"click "Hello from Ana""#, "click #7"] {
            let result = holder.act(&mut platform, 1, line).unwrap();
            assert_eq!((result.done, result.stopped.is_none()), (1, true));
            let holds = format!("snapshot 1 still holds: {what}");
            let after = holder.after(&mut platform, &result, None);
            assert_eq!(after, Some(holds), "{line}");
        }
    }
}

#[test]
fn an_element_found_by_name_in_the_snapshot_is_read_again_before_it_is_pressed() {
    // #7 is the second row of the list. Since the snapshot it became
    // another message, or was disabled.
    let renamed: fn(&mut RawElement) = |row| "Hello from Eve".clone_into(&mut row.name);
    let renamed = (renamed, ErrorCode::StaleRef, "#7 is no longer what");
    let disabled: fn(&mut RawElement) = |row| row.state.enabled = false;
    let disabled = (disabled, ErrorCode::Refused, "#7 is disabled");
    for (change, code, said) in [renamed, disabled] {
        // Its look says that nothing moved, whatever the app does meanwhile.
        let mut platform = Relisting {
            fake: desktop(),
            listed: Vec::new(),
        };
        let mut config = Config::default();
        config.limits.snapshot_elements = 7;
        let mut holder = Holder::new(BACKGROUND, &config).unwrap();
        let pick = Pick::Handle(WindowHandle(103));
        let read = holder.observe(&mut platform, &pick, &Filter::default());
        read.unwrap();
        let is_mail = |window: &Window| window.handle == WindowHandle(103);
        let mail = platform.fake.windows().unwrap().into_iter().find(is_mail);
        let mut tree = platform.fake.snapshot(WindowHandle(103)).unwrap();
        change(&mut tree.children[3].children[1]);
        platform.fake.set_window(mail.unwrap(), tree);
        let result = holder.act(&mut platform, 1, r#"click "Hello from Ana""#);
        let stop = result.unwrap().stopped.expect("the line is stopped");
        assert_eq!(stop.error.code, code, "{}", stop.error);
        assert!(stop.error.message.contains(said), "{}", stop.error);
        assert!(platform.fake.received().is_empty(), "{said}");
    }
}
