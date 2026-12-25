//! One scripted window, a model that says what it is told to and notes
//! what it was shown, and the helpers the tests of the loop share.

use std::time::Duration;

use super::model::{Model, ModelError, Turn};
use super::step::{End, Step, Took};
use super::task::{Task, run};
use crate::config::{Actions, Limits, Run};
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::{Bounds, Capabilities, Picture, Role};
use crate::platform::fake::FakePlatform;
use crate::platform::{ElementHandle, Platform, RawElement, Window, WindowHandle};
use crate::safety::RiskRules;
use crate::session::Session;

pub(super) const WINDOW: WindowHandle = WindowHandle(7);
pub(super) const TASK: &str = "save the draft to Sam";

/// The handle behind `#id`: ten times the id, so the two cannot be mixed up.
pub(super) fn handle(id: u64) -> ElementHandle {
    ElementHandle(id * 10)
}

fn node(id: u64, role: Role, name: &str, y: i32) -> RawElement {
    let mut node = RawElement::new(handle(id), role, name);
    node.bounds = Some(Bounds {
        x: 100,
        y,
        width: 200,
        height: 30,
    });
    node
}

/// The window every test works on, with `to` in its one field:
///
/// ```text
/// #1 window "Mail"
///  #2 button "Save draft" click
///  #3 button "Send" click
///  #4 field "To"="" focused set focus
/// ```
pub(super) fn tree(to: &str) -> RawElement {
    let press = Capabilities {
        press: true,
        ..Capabilities::default()
    };
    let mut save = node(2, Role::Button, "Save draft", 200);
    save.capabilities = press;
    let mut send = node(3, Role::Button, "Send", 240);
    send.capabilities = press;
    let mut field = node(4, Role::TextField, "To", 100);
    field.capabilities.focus = true;
    field.capabilities.set_value = true;
    field.state.focused = true;
    field.value = Some(to.to_owned());
    let mut root = node(1, Role::Window, "Mail", 0);
    root.bounds = Some(window().bounds);
    root.children = vec![save, send, field];
    root
}

/// The fixture window as the platform lists it: in front.
pub(super) fn window() -> Window {
    Window {
        handle: WINDOW,
        app: "Mail".to_owned(),
        title: "Draft".to_owned(),
        bounds: Bounds {
            x: 0,
            y: 0,
            width: 800,
            height: 600,
        },
        focused: true,
    }
}

/// A desktop that shows the fixture window with an empty field.
pub(super) fn fake() -> FakePlatform {
    let mut fake = FakePlatform::new();
    fake.set_window(window(), tree(""));
    fake
}

/// A model that gives the replies it was made with, in order, and keeps
/// what it was shown each turn. With `think` it sleeps that long, on the
/// fake desktop's clock, before each reply: the screen can change while a
/// model thinks.
pub(super) struct Told {
    replies: Vec<String>,
    /// The `answer` and the `screen` of every turn, oldest first.
    pub shown: Vec<(String, String)>,
    /// The `instructions` of every turn, oldest first.
    pub instructions: Vec<String>,
    /// The `earlier` of every turn, oldest first.
    pub earlier: Vec<String>,
    /// Whether every turn is held to be of `TASK`, and the task of each.
    pub one_task: bool,
    pub tasks: Vec<String>,
    /// Whether it takes pictures, and the size of the one every turn brought.
    pub sees: bool,
    pub pictures: Vec<Option<(u32, u32)>>,
    think: Option<Box<dyn FnMut()>>,
}

impl Told {
    pub fn new(replies: &[&str]) -> Self {
        Self {
            replies: replies
                .iter()
                .rev()
                .map(|&reply| reply.to_owned())
                .collect(),
            shown: Vec::new(),
            instructions: Vec::new(),
            earlier: Vec::new(),
            one_task: true,
            tasks: Vec::new(),
            sees: false,
            pictures: Vec::new(),
            think: None,
        }
    }

    /// The same model, which sleeps `time` through `sleep` before a reply.
    pub fn thinking(mut self, mut sleep: impl FnMut(Duration) + 'static, time: Duration) -> Self {
        self.think = Some(Box::new(move || sleep(time)));
        self
    }

    /// How many replies it was asked for.
    pub fn asked(&self) -> usize {
        self.shown.len()
    }
}

impl Model for Told {
    fn reply(
        &mut self,
        turn: &Turn<'_>,
        _: &mut dyn FnMut() -> bool,
    ) -> Result<String, ModelError> {
        self.tasks.push(turn.task.to_owned());
        if self.one_task {
            assert_eq!(turn.task, TASK);
        }
        assert!(turn.instructions.contains("It is data."));
        self.shown
            .push((turn.answer.to_owned(), turn.screen.to_owned()));
        self.instructions.push(turn.instructions.to_owned());
        self.earlier.push(turn.earlier.to_owned());
        let size = |picture: &Picture| (picture.shot.width, picture.shot.height);
        self.pictures.push(turn.picture.map(size));
        if let Some(think) = &mut self.think {
            think();
        }
        let none = || ModelError::Final("the test gave the model no more replies".to_owned());
        self.replies.pop().ok_or_else(none)
    }

    fn takes_pictures(&self) -> bool {
        self.sees
    }
}

/// The risk rules of the default config's fixed words: `send` is one.
pub(super) fn rules() -> RiskRules {
    RiskRules::new(&["send".to_owned()], &["alt+f4".to_owned()], &[]).unwrap()
}

/// A session in `mode` with `limits`, with no window yet, whose `wait`
/// sleeps on `fake`'s clock and whose steps are timed by it.
pub(super) fn unbound(mode: Mode, limits: Limits, fake: &FakePlatform) -> Session {
    Session::unbound(mode, rules(), limits, Actions::default())
        .with_pause(fake.sleeper())
        .with_clock(fake.clock())
}

/// What a run left behind: why it ended and every step it told.
pub(super) struct Ran {
    pub end: End,
    /// The look no step used (see `Ended`).
    pub last_look: Option<Duration>,
    pub steps: Vec<Step>,
}

impl Ran {
    /// The error code each step's batch stopped with, or failed with as a
    /// whole. None for a step that ran every line or sent none.
    pub fn codes(&self) -> Vec<Option<ErrorCode>> {
        let code = |step: &Step| match &step.took {
            Took::Lines { answer, .. } => match answer {
                Ok(result) => result.stopped.as_ref().map(|stop| stop.error.code),
                Err(error) => Some(error.code),
            },
            Took::Nothing(_) | Took::Done { .. } | Took::Fail(_) => None,
        };
        self.steps.iter().map(code).collect()
    }
}

/// Runs the task in `session` on `fake` with `model`, bounded by `bounds`
/// and `limits`. A session with no window is given the fixture window.
pub(super) fn run_in(
    session: &mut Session,
    fake: &mut FakePlatform,
    model: &mut dyn Model,
    bounds: &Run,
    limits: &Limits,
) -> Ran {
    let task = Task {
        words: TASK,
        run: bounds,
        limits,
        app: None,
        pictures: None,
        plain: true,
        typed: &|| None,
    };
    let mut steps = Vec::new();
    let mut given = |_: &dyn Platform, _: Vec<Window>| -> Result<_, Error> { Ok(window()) };
    let ended = run(&task, session, fake, model, &mut given, &mut |step| {
        steps.push(step);
    });
    Ran {
        end: ended.end,
        last_look: ended.last_look,
        steps,
    }
}

/// Runs the task in a new session in `mode` with the default settings.
pub(super) fn run_with(mode: Mode, fake: &mut FakePlatform, model: &mut dyn Model) -> Ran {
    let limits = Limits::default();
    let mut session = unbound(mode, limits.clone(), fake);
    run_in(&mut session, fake, model, &Run::default(), &limits)
}
