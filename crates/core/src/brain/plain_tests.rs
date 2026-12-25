//! A task that is one plain command runs with no model, through the checks
//! every line passes; any other task is the model's.

use super::fixtures::{Ran, Told, fake, handle, tree, unbound, window};
use super::is_plain;
use super::plain::Plain;
use super::step::{End, Took};
use super::task::{Task, run};
use crate::config::{Limits, Run};
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::{Bounds, Role};
use crate::platform::fake::{FakePlatform, Received};
use crate::platform::{ElementAction, OpenTarget, Platform, RawElement, Window};

/// Works on `task` in background mode with `model`.
fn work(task: &str, mode: Mode, fake: &mut FakePlatform, model: &mut Told) -> Ran {
    model.one_task = false;
    let limits = Limits::default();
    let mut session = unbound(mode, limits.clone(), fake);
    let task = Task {
        words: task,
        run: &Run::default(),
        limits: &limits,
        app: None,
        pictures: None,
        plain: true,
        typed: &|| None,
    };
    let mut steps = Vec::new();
    let mut given = |_: &dyn Platform, _: Vec<Window>| -> Result<_, Error> { Ok(window()) };
    let ended = run(&task, &mut session, fake, model, &mut given, &mut |step| {
        steps.push(step);
    });
    Ran {
        end: ended.end,
        last_look: ended.last_look,
        steps,
    }
}

fn line(task: &str) -> Option<String> {
    match Plain::of(task)? {
        Plain::Line(line) | Plain::Open(line, _) => Some(line),
        other @ (Plain::Scroll(_) | Plain::Click(_)) => panic!("{other:?} needs the window"),
    }
}

#[test]
fn the_list_is_fixed_and_a_task_with_more_to_it_is_not_on_it() {
    for (task, wanted) in [
        ("open Notepad", r#"open "Notepad""#),
        ("  Open \"Character Map\" ", r#"open "Character Map""#),
        (r"launch C:\Users\Sam", r#"open "C:\\Users\\Sam""#),
        (
            "open https://example.com/a",
            r#"open "https://example.com/a""#,
        ),
        ("open \"Salt and Pepper\"", r#"open "Salt and Pepper""#),
        ("press Ctrl+S", "key Ctrl+S"),
        ("minimize the window", "window minimize"),
        ("Restore window", "window restore"),
    ] {
        assert_eq!(line(task).as_deref(), Some(wanted), "{task}");
    }
    for task in ["scroll down", "Scroll UP", "click Save", "click \"OK\""] {
        assert!(is_plain(task), "{task}");
    }
    for task in [
        "scroll",
        "scroll down to the total",
        "open",
        "open Notepad and type hello",
        "open Mail, then reply to Sam",
        "open \"a\" \"b\"",
        "open the menu",
        "open Ana's message",
        "open today's report from Sam",
        "press Save",
        "press ctrl+s twice",
        "minimize everything",
        "close the window",
        "delete the draft",
        "",
    ] {
        assert!(!is_plain(task), "{task}");
    }
}

#[test]
fn a_plain_click_runs_at_once_and_ends_the_task() {
    let (mut fake, mut model) = (fake(), Told::new(&[]));
    let ran = work("click save draft", Mode::Background, &mut fake, &mut model);
    assert_eq!(model.asked(), 0);
    let End::Done(reason) = &ran.end else {
        panic!("{:?}", ran.end);
    };
    assert_eq!(
        reason,
        "the task is a plain command: `click #2` ran; no model was asked"
    );
    let pressed = Received::Action(handle(2), ElementAction::Press);
    assert_eq!(fake.received(), [pressed]);
    assert!(ran.steps[0].plain && !ran.steps[0].pictured);
}

#[test]
fn a_scroll_is_of_what_scrolls_most_of_the_window() {
    let list = |id: u64, height: u32| {
        let mut list = RawElement::new(handle(id), Role::List, "");
        list.capabilities.scroll = true;
        list.bounds = Some(Bounds {
            x: 0,
            y: 0,
            width: 100,
            height,
        });
        list
    };
    let mut fake = fake();
    let mut root = tree("");
    root.children = vec![list(2, 50), list(3, 400), list(4, 70)];
    fake.set_window(window(), root);
    let mut model = Told::new(&[]);
    let ran = work("scroll down", Mode::Background, &mut fake, &mut model);
    assert!(matches!(ran.end, End::Done(_)), "{:?}", ran.end);
    assert_eq!(ran.steps[0].said, "scroll #3 down");
    assert_eq!(fake.received().len(), 1);
}

#[test]
fn a_dry_run_judges_the_line_and_does_nothing() {
    let (mut fake, mut model) = (fake(), Told::new(&[]));
    fake.set_installed(&["Notepad"]);
    let ran = work("open Notepad", Mode::DryRun, &mut fake, &mut model);
    let End::Done(reason) = &ran.end else {
        panic!("{:?}", ran.end);
    };
    assert!(reason.contains("nothing was done"), "{reason}");
    assert_eq!(fake.opened(), &[] as &[OpenTarget]);
}

#[test]
fn a_plain_command_passes_the_same_gate_as_a_reply() {
    // `send` is a risk word of these rules, and nobody answers the question.
    let (mut fake, mut model) = (fake(), Told::new(&[]));
    let ran = work("click Send", Mode::Background, &mut fake, &mut model);
    assert!(matches!(ran.end, End::NeedsConfirm(_)), "{:?}", ran.end);
    assert_eq!(ran.codes(), [Some(ErrorCode::NeedsConfirm)]);
    assert_eq!(model.asked(), 0);
    assert!(fake.received().is_empty());
}

#[test]
fn the_model_goes_on_where_the_command_did_not_run_or_named_nothing() {
    // No app of that name: the model is told what became of the line.
    let (mut one, mut model) = (fake(), Told::new(&["fail \"no such app\""]));
    let ran = work("open Nowhere", Mode::Background, &mut one, &mut model);
    assert_eq!(ran.end, End::Failed("no such app".to_owned()));
    assert!(model.shown[0].0.contains("0 of your 1 lines ran"));
    assert_eq!(ran.steps.len(), 2);
    assert!(ran.steps[0].plain && !ran.steps[1].plain);
    // The window has something so called: it may be what is meant.
    let (mut one, mut model) = (fake(), Told::new(&["fail \"which one\""]));
    one.set_installed(&["Send"]);
    let ran = work("open Send", Mode::Background, &mut one, &mut model);
    assert_eq!((ran.steps.len(), one.opened().len()), (1, 0));
    // No element of that name: nothing is tried first.
    let (mut one, mut model) = (fake(), Told::new(&["fail \"no such button\""]));
    let ran = work("click Print", Mode::Background, &mut one, &mut model);
    assert_eq!(ran.steps.len(), 1);
    assert!(matches!(ran.steps[0].took, Took::Fail(_)));
    assert_eq!(model.shown[0].0, "");
}
