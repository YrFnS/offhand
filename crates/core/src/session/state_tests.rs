use std::time::{Duration, Instant};

use super::Screen;
use super::fixtures::{
    self, MODES, batch, fake, fake_with, handle, run, run_after_change, session_with, show,
    stop_code, tree_with, window,
};
use crate::actions::Key;
use crate::config::Limits;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::platform::fake::{FakePlatform, Received};
use crate::platform::{
    Answer, ElementAction, ElementHandle, InputEvent, Platform, RawElement, Window, WindowHandle,
};

/// "Save draft", #2, as a box that can be toggled, expanded and selected.
/// None is a state the element does not say.
fn tree(checked: Option<bool>, expanded: Option<bool>) -> RawElement {
    tree_with("Save draft", |element| {
        element.capabilities.toggle = true;
        element.capabilities.expand = true;
        element.capabilities.select = true;
        element.state.checked = checked;
        element.state.expanded = expanded;
    })
}

/// The actions the platform was asked for by `line`, each of which must be
/// on #2, and the code the line stopped with.
fn acts(mode: Mode, tree: RawElement, line: &str) -> (Vec<ElementAction>, Option<ErrorCode>) {
    let mut fake = fake_with(tree);
    let result = run(mode, &mut fake, line);
    let asked: Vec<ElementAction> = [
        ElementAction::Toggle,
        ElementAction::Expand,
        ElementAction::Collapse,
        ElementAction::Select,
    ]
    .into_iter()
    .filter(|action| {
        fake.received()
            .contains(&Received::Action(handle(2), action.clone()))
    })
    .collect();
    assert_eq!(
        asked.len(),
        fake.received().len(),
        "{line}: {:?}",
        fake.received()
    );
    (asked, stop_code(&result))
}

/// `check` and `uncheck` toggle too, and then read the box back: see
/// `state_check_tests`.
#[test]
fn toggle_expand_collapse_and_select_are_one_accessibility_action_each() {
    let lines = [
        ("toggle #2", ElementAction::Toggle),
        ("expand #2", ElementAction::Expand),
        ("select #2", ElementAction::Select),
    ];
    for mode in [Mode::Background, Mode::Auto, Mode::Drive] {
        for (line, action) in &lines {
            let (asked, stopped) = acts(mode, tree(Some(false), Some(false)), line);
            assert_eq!((asked, stopped), (vec![action.clone()], None), "{line}");
        }
        let (asked, stopped) = acts(mode, tree(Some(true), Some(true)), "collapse #2");
        assert_eq!((asked, stopped), (vec![ElementAction::Collapse], None));
    }
}

#[test]
fn a_dry_run_passes_the_line_and_posts_nothing() {
    for verb in ["toggle", "check", "uncheck", "expand", "collapse", "select"] {
        for state in [false, true] {
            let tree = tree(Some(state), Some(state));
            let (asked, stopped) = acts(Mode::DryRun, tree, &format!("{verb} #2"));
            assert_eq!((asked, stopped), (Vec::new(), None), "{verb}");
        }
    }
}

#[test]
fn an_element_that_already_is_as_asked_is_left_alone_and_the_line_is_done() {
    let cases = [
        ("check #2", true),
        ("uncheck #2", false),
        ("expand #2", true),
        ("collapse #2", false),
    ];
    for mode in MODES {
        for (line, state) in cases {
            let mut fake = fake_with(tree(Some(state), Some(state)));
            let result = run(mode, &mut fake, line);
            assert_eq!((result.done, result.stopped), (1, None), "{line}");
            assert!(fake.received().is_empty(), "{line}");
        }
    }
}

#[test]
fn a_line_that_had_nothing_to_do_looks_for_no_change_and_the_result_says_so() {
    let looked = Screen::Unchanged { looks: 3 };
    for (mode, lines, screen) in [
        (Mode::Background, "check #2", Screen::Already),
        (Mode::Drive, "check #2\nexpand #2\nwait 1", Screen::Already),
        // A line that acts is looked after, as in any batch.
        (Mode::Background, "check #2\nfocus #4", looked.clone()),
        (Mode::Drive, "select #2\ncheck #2", looked),
        // A dry run does nothing, whatever the box says.
        (Mode::DryRun, "check #2", Screen::NotLooked),
        // A stop after such a line takes nothing from it.
        (Mode::Background, "check #2\nclick #99", Screen::Already),
    ] {
        let mut fake = fake_with(tree(Some(true), Some(true)));
        let mut session = session_with(mode, Limits::default()).with_pause(fake.sleeper());
        let number = session.observe(&mut fake).unwrap().0;
        let result = session.run(&mut fake, number, &batch(lines)).unwrap();
        assert_eq!(result.screen, screen, "{mode:?}: {lines}");
        if result.screen == Screen::Already {
            // It did not wait for a change that no line asked for.
            let waited = Duration::from_millis(u64::from(lines.ends_with("wait 1")));
            assert_eq!(fake.slept(), waited, "{mode:?}: {lines}");
        }
    }
}

#[test]
fn toggle_and_select_act_whatever_the_element_says() {
    for state in [None, Some(false), Some(true)] {
        for (line, action) in [
            ("toggle #2", ElementAction::Toggle),
            ("select #2", ElementAction::Select),
        ] {
            let tree = tree_with("Save draft", |element| {
                element.capabilities.toggle = true;
                element.capabilities.select = true;
                element.state.checked = state;
                element.state.selected = state;
            });
            let (asked, stopped) = acts(Mode::Background, tree, line);
            assert_eq!((asked, stopped), (vec![action], None), "{line}, {state:?}");
        }
    }
}

#[test]
fn expand_and_collapse_act_on_an_element_that_is_partly_expanded() {
    // It offers the action and reads as neither expanded nor collapsed.
    for mode in [Mode::Background, Mode::Auto, Mode::Drive] {
        for (line, action) in [
            ("expand #2", ElementAction::Expand),
            ("collapse #2", ElementAction::Collapse),
        ] {
            let (asked, stopped) = acts(mode, tree(None, None), line);
            assert_eq!((asked, stopped), (vec![action], None), "{line}");
        }
    }
}

#[test]
fn an_element_without_the_capability_is_unsupported_in_every_mode() {
    // #2 can be pressed and says how it is, and offers none of the three.
    let tree = || {
        tree_with("Save draft", |element| {
            element.state.checked = Some(false);
            element.state.expanded = Some(false);
            element.state.selected = Some(false);
        })
    };
    for mode in MODES {
        for verb in ["toggle", "check", "uncheck", "expand", "collapse", "select"] {
            let mut fake = fake_with(tree());
            let result = run(mode, &mut fake, &format!("{verb} #2"));
            let stop = result.stopped.expect("the line is refused");
            assert_eq!(stop.error.code, ErrorCode::Unsupported, "{verb}");
            assert!(stop.error.message.contains("#2 offers no"), "{stop:?}");
            assert!(fake.received().is_empty(), "{verb}");
        }
    }
}

#[test]
fn a_disabled_element_is_refused_as_for_a_click() {
    let disabled = || {
        let mut tree = tree(Some(false), Some(false));
        tree.children[0].state.enabled = false;
        tree
    };
    for mode in MODES {
        for verb in ["toggle", "check", "expand", "select"] {
            let mut fake = fake_with(disabled());
            let result = run(mode, &mut fake, &format!("{verb} #2"));
            let stop = result.stopped.expect("the line is refused");
            assert_eq!(stop.error.code, ErrorCode::Refused, "{verb}");
            assert_eq!(stop.error.message, "#2 is disabled", "{verb}");
            assert!(fake.received().is_empty(), "{verb}");
        }
    }
}

/// "Send", #3, whose name holds a risk word, as a box that can be toggled,
/// expanded and selected.
fn risky() -> RawElement {
    tree_with("Send", |element| {
        element.capabilities.toggle = true;
        element.capabilities.expand = true;
        element.capabilities.select = true;
        element.state.checked = Some(false);
        element.state.expanded = Some(false);
    })
}

#[test]
fn the_gate_judges_the_element_as_it_does_for_a_press() {
    for verb in ["toggle", "check", "uncheck", "expand", "collapse", "select"] {
        let line = format!("{verb} #3");
        // A dry run asks nobody.
        let mut fake = fake_with(risky());
        let result = run(Mode::DryRun, &mut fake, &line);
        assert_eq!(stop_code(&result), Some(ErrorCode::NeedsConfirm), "{verb}");
        assert!(fake.asked().is_empty(), "{verb}");

        for mode in [Mode::Background, Mode::Auto, Mode::Drive] {
            // Nobody answers, which is a no.
            let mut fake = fake_with(risky());
            let result = run(mode, &mut fake, &line);
            let stop = result.stopped.expect("the line waits for a yes");
            assert_eq!(stop.error.code, ErrorCode::NeedsConfirm, "{verb}");
            assert!(stop.error.message.contains("risk word `send`"), "{stop:?}");
            assert_eq!(fake.asked().len(), 1, "{verb}");
            assert!(fake.asked()[0].0.contains(&line), "{:?}", fake.asked());
            assert!(fake.received().is_empty(), "{verb}");
        }
    }
}

#[test]
fn nobody_is_asked_about_a_line_the_element_cannot_perform() {
    // "Send", #3, holds a risk word and offers none of the three actions.
    for mode in MODES {
        for verb in ["toggle", "check", "uncheck", "expand", "collapse", "select"] {
            let mut fake = fake();
            fake.answer(Answer::Yes);
            let result = run(mode, &mut fake, &format!("{verb} #3"));
            let stop = result.stopped.expect("the line is refused");
            assert_eq!(stop.error.code, ErrorCode::Unsupported, "{mode:?} {verb}");
            assert!(stop.error.message.contains("#3 offers no"), "{stop:?}");
            assert!(fake.asked().is_empty(), "{mode:?} {verb}");
            assert!(fake.received().is_empty(), "{mode:?} {verb}");
        }
    }
}

#[test]
fn a_yes_lets_the_line_act() {
    let mut fake = fake_with(risky());
    fake.answer(Answer::Yes);
    let result = run(Mode::Background, &mut fake, "toggle #3");
    assert_eq!(result.stopped, None);
    let toggle = Received::Action(handle(3), ElementAction::Toggle);
    assert_eq!(fake.received(), [toggle]);
}

#[test]
fn a_yes_lets_check_toggle_the_box_and_read_it_back() {
    let pause = Duration::from_millis(150);
    for mode in [Mode::Background, Mode::Auto, Mode::Drive] {
        // The box shows what the toggle did one pause after it was sent,
        // or never: the line is done when the box reads checked, and not
        // at the toggle.
        for (shows, done) in [(true, 1), (false, 0)] {
            let mut fake = fake_with(risky());
            fake.answer(Answer::Yes);
            let mut session = session_with(mode, Limits::default()).with_pause(fake.sleeper());
            let number = session.observe(&mut fake).unwrap().0;
            let checked = tree_with("Send", |element| {
                element.capabilities.toggle = true;
                element.state.checked = Some(shows);
            });
            fake.set_window_after(pause, window(), checked);
            let result = session.run(&mut fake, number, &batch("check #3")).unwrap();
            let code = [Some(ErrorCode::Unsupported), None][done];
            assert_eq!((result.done, stop_code(&result)), (done, code), "{mode:?}");
            assert_eq!(fake.asked().len(), 1, "{mode:?}");
            let toggle = Received::Action(handle(3), ElementAction::Toggle);
            assert_eq!(fake.received(), [toggle], "{mode:?}");
        }
    }
}

/// A desktop whose person says yes, and whose screen is `next` from the
/// moment they have answered.
struct Answered {
    fake: FakePlatform,
    next: Option<RawElement>,
}

impl Platform for Answered {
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
        let answer = self.fake.confirm(question, wait)?;
        if let Some(next) = self.next.take() {
            show(&mut self.fake, next);
        }
        Ok(answer)
    }

    fn presses(&mut self, key: Key) -> Result<Vec<Instant>, Error> {
        self.fake.presses(key)
    }
}

#[test]
fn an_element_that_lost_the_action_while_the_person_decided_is_unsupported() {
    // "Send", #3, reads as neither state, so each of the six would act. By
    // the person's yes it is the same button and offers none of the three.
    let offering = || {
        tree_with("Send", |element| {
            element.capabilities.toggle = true;
            element.capabilities.expand = true;
            element.capabilities.select = true;
        })
    };
    for mode in [Mode::Background, Mode::Auto, Mode::Drive] {
        for verb in ["toggle", "check", "uncheck", "expand", "collapse", "select"] {
            let mut fake = fake_with(offering());
            fake.answer(Answer::Yes);
            let next = Some(fixtures::tree());
            let mut screen = Answered { fake, next };
            let result = run(mode, &mut screen, &format!("{verb} #3"));
            let stop = result.stopped.expect("the line is refused");
            assert_eq!(stop.error.code, ErrorCode::Unsupported, "{mode:?} {verb}");
            assert!(stop.error.message.contains("#3 offers no"), "{stop:?}");
            assert_eq!(screen.fake.asked().len(), 1, "{mode:?} {verb}");
            assert!(screen.fake.received().is_empty(), "{mode:?} {verb}");
        }
    }
}

#[test]
fn an_element_that_changed_since_the_snapshot_is_stale() {
    let renamed = tree_with("Save draft", |element| {
        element.name = "Send".to_owned();
        element.capabilities.toggle = true;
    });
    for mode in MODES {
        let (result, fake) = run_after_change(mode, renamed.clone(), "toggle #2");
        assert_eq!(stop_code(&result), Some(ErrorCode::StaleRef));
        assert!(fake.received().is_empty());
    }
}
