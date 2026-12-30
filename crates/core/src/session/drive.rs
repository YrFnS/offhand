//! Drive mode: real pointer and keyboard input.

use std::time::Duration;
use std::{iter, mem};

use super::admit::{Holds, Step};
use super::covered;
use super::double::Second;
use super::drag;
use super::front::{self, middle};
use super::held::Held;
use super::hold;
use super::menu::{self, Sends};
use super::pause::Pause;
use super::point::{self, Place};
use super::rejudge::Again;
use super::state;
use super::stop_key::StopKey;
use super::travel;
use crate::actions::{Command, Modifiers};
use crate::config::Limits;
use crate::error::{Error, ErrorCode};
use crate::platform::{InputEvent, InputKey, Platform, WindowHandle};
use crate::safety::{self, RiskRules};

/// A place in a line where the keyboard may have moved: what has it by then
/// is judged before the event there is posted.
struct Look {
    /// The event it comes before.
    at: usize,
    /// The rest of the line from there.
    rest: Command,
    /// It comes after a press that acts, which an app needs time to answer.
    pressed: bool,
    /// The press before it is the same one, repeated.
    repeat: bool,
    /// It comes after a typed space, which is only text in a field.
    space: bool,
}

/// How long an app has to answer Enter or Space before what the keyboard
/// reached is judged for the next press. No setting: 0 would let a page that
/// is still busy name the control from before. Nor is it left out where a
/// field kept the keyboard so far: a browser answers for a busy page with
/// what it knew, and the presses would all land where the page goes next.
const ANSWERS: Duration = Duration::from_millis(300);

pub(super) fn perform(
    platform: &mut dyn Platform,
    window: Option<WindowHandle>,
    // The step, and for keys the window that had the keyboard when the
    // element they go to was judged (`Platform::keyboard_in`).
    (step, mut typed_in): (&Step<'_>, Option<WindowHandle>),
    (limits, rules, stop_key, person): (&Limits, &RiskRules, &mut StopKey, &mut Pause),
    sleep: &mut dyn FnMut(Duration),
    again: &mut Again<'_>,
) -> Result<(), Error> {
    let mut before: Vec<Look> = Vec::new();
    // The line's checks may have asked the person and waited for them.
    person.check(platform)?;
    // The whole line is laid out before its first event is posted, so an
    // element with no place on screen stops the line with nothing done.
    let (mut aims, mut points) = (Vec::new(), Vec::new());
    let mut centre = |place: &Place| {
        let (x, y) = match place {
            Place::Element(spot) => {
                let aim = middle(spot)?;
                aims.push(aim);
                (aim.x, aim.y)
            }
            Place::Point(at, ..) => {
                points.push(*at);
                (at.x, at.y)
            }
        };
        Ok::<_, Error>(InputEvent::PointerMove { x, y })
    };
    let events = match step {
        Step::Act { handle, action } => return platform.act_in_drive(*handle, action),
        Step::SetByHand { on, value } => {
            let window = window.ok_or_else(super::own_desktop::no_window)?;
            person.sent.part = true;
            person.sent.goes_to(Some(&on.element));
            // An error of `fill` or of `choose` says itself what became of it.
            let mut cut = false;
            let mut act = |platform: &mut dyn Platform, step: &Step<'_>, of| {
                let person = (limits, rules, &mut *stop_key, &mut *person);
                let done = perform(platform, Some(window), (step, of), person, sleep, again);
                cut |= done.is_err();
                done
            };
            let done = if on.element.capabilities.typed {
                super::fill::perform(platform, window, (on, value), &mut act)
            } else {
                super::choose::perform(platform, window, (on, value), &mut act)
            };
            person.sent.part = !cut;
            return done.map_err(|error| person.sent.cut(step, error));
        }
        // Accessibility actions and reads, as in background mode.
        Step::Check { on, checked } => {
            let mut wait = |platform: &mut dyn Platform, time| {
                person.wait(platform, stop_key, time, &mut *sleep)
            };
            return state::check(platform, on, *checked, limits, &mut wait);
        }
        Step::Wait(time) => {
            return hold::through(platform, window, *time, (stop_key, person, sleep));
        }
        // Neither the window nor the person's input keeps a key down.
        Step::Release(what) => {
            person.posted = true;
            return person.down.release(platform, *what);
        }
        Step::Approved | Step::Already | Step::Clipboard(_) => return Ok(()),
        Step::Window(change) => {
            return super::window::drive(platform, window, *change, stop_key, person);
        }
        // No input is posted, and the session's window need not be in front.
        Step::Open(target) => {
            return super::opened_in::open(platform, target, limits, stop_key, sleep);
        }
        Step::Upload(uploading) => {
            let mut wait = |platform: &mut dyn Platform, time| {
                person.wait(platform, stop_key, time, &mut *sleep)
            };
            return super::upload::perform(platform, uploading, limits, &mut wait);
        }
        Step::Close(closing) => {
            let mut wait = |platform: &mut dyn Platform, time| {
                person.wait(platform, stop_key, time, &mut *sleep)
            };
            return super::close::perform(platform, closing, limits, &mut wait);
        }
        Step::Click {
            on,
            button,
            double,
            modifiers,
        } => {
            let click = [
                InputEvent::ButtonDown(*button),
                InputEvent::ButtonUp(*button),
            ];
            let mut events = vec![centre(on)?];
            events.extend(holding(*modifiers, click, if *double { 2 } else { 1 }));
            events
        }
        Step::Move { to } => vec![centre(to)?],
        Step::Hold(Holds::Mouse { on, button }) => {
            vec![centre(on)?, InputEvent::ButtonDown(*button)]
        }
        Step::Hold(Holds::Keys(modifiers)) => hold::downs(hold::keys_of(*modifiers)),
        Step::Hold(Holds::Key { key, .. }) => hold::downs(vec![InputKey::Key(*key)]),
        Step::Drag { from, to } => drag::events(centre(from)?, centre(to)?, to),
        Step::Scroll { on: None, .. } => return Err(no_place()),
        Step::Scroll {
            on: Some(on),
            direction,
            amount,
        } => vec![
            centre(on)?,
            InputEvent::Wheel {
                direction: *direction,
                amount: *amount,
            },
        ],
        // One event for each character, so a stop is seen between two. A
        // line break written as two characters is still one.
        Step::Type { text, .. } => {
            let chars: Vec<char> = text.replace("\r\n", "\n").chars().collect();
            for at in 1..chars.len() {
                let (typed, space) = (chars[at - 1], chars[at - 1] == ' ');
                if !space && !safety::moves_keyboard(typed) {
                    continue;
                }
                let rest = Command::Type {
                    text: chars[at..].iter().collect(),
                };
                before.push(Look {
                    at,
                    rest,
                    pressed: typed != '\t',
                    repeat: false,
                    space,
                });
            }
            chars
                .iter()
                .map(|typed| InputEvent::Text(typed.to_string()))
                .collect()
        }
        Step::Key { presses, .. } => {
            let mut events = Vec::new();
            // An Enter or a Space went since the last look.
            let mut acted = false;
            for (at, press) in presses.iter().enumerate() {
                let key = InputKey::Key(press.combo.key);
                let tap = [InputEvent::KeyDown(key), InputEvent::KeyUp(key)];
                // Each repeat of one that acts is let go of whole, so that
                // nothing is down while the person is asked about the next.
                let (parts, times) = if safety::activates(press) {
                    (press.repeat, 1)
                } else {
                    (1, usize::from(press.repeat))
                };
                for part in 0..parts {
                    if part > 0 || safety::follows_a_mover(presses, at) {
                        let mut rest = presses[at..].to_vec();
                        rest[0].repeat -= part;
                        before.push(Look {
                            at: events.len(),
                            rest: Command::Key { presses: rest },
                            pressed: mem::take(&mut acted),
                            repeat: part > 0,
                            space: false,
                        });
                    }
                    events.extend(holding(press.combo.modifiers, tap.clone(), times));
                    acted |= safety::activates(press);
                }
            }
            events
        }
    };
    // Every event goes through the guard, so nothing stays held down. The
    // stop key is looked at before each one: the person's stop ends the
    // line there, with the rest of it unposted, and the guard lets go of
    // what is down. One line posts a move after that: a drag whose button
    // is down goes back to where it began first (`drag::back`). The window
    // is read before each one too, last of all, so what it says is as fresh
    // as it can be when the event goes out: a person who brings another
    // window forward while a line types gets none of the rest of it.
    //
    // A pointer move travels in steps when the setting says so, each one
    // an event that waits its turn and is looked at as any is.
    let window = window.ok_or_else(super::own_desktop::no_window)?;
    let keys = matches!(
        step,
        Step::Type { .. } | Step::Key { .. } | Step::Hold(Holds::Key { .. })
    );
    // The way to a dialog's element would leave the window, so that is a jump.
    let owned = aims.iter().any(|aim| aim.owned.is_some());
    let speed = if owned { 0 } else { person.pointer_speed() };
    let mut events = travel::lay_out(platform, window, speed, events);
    drag::laid(step, owned, &mut events);
    let second = match (step, aims.first(), points.first()) {
        (
            Step::Click {
                on, double: true, ..
            },
            aim,
            at,
        ) => {
            let at = aim.map(|aim| (aim.x, aim.y)).or(at.map(|at| (at.x, at.y)));
            at.map(|at| Second::before(platform, window, on, at))
        }
        _ => None,
    };
    let mut downs = 0;
    // What the line was judged on last. A space in a text presses nothing.
    let mut judged = if let Step::Type { judged, .. }
    | Step::Key { judged, .. }
    | Step::Hold(Holds::Key { judged, .. }) = step
    {
        judged.clone()
    } else {
        None
    };
    person.sent.goes_to(judged.as_ref());
    let mut held = Held::new(platform, person.down.clone());
    let ended = events.iter().enumerate().try_for_each(|(index, timed)| {
        let look = before.iter().find(|look| look.at == index);
        let text = judged.as_ref().is_some_and(safety::takes_spaces);
        if let Some(look) = look.filter(|look| !(look.space && text)) {
            if look.pressed {
                person.wait(held.platform(), stop_key, ANSWERS, sleep)?;
            }
            match typed_in {
                // The same press again is not for a dialog the first opened.
                Some(of) if look.repeat => front::same_keyboard(held.platform(), window, of)?,
                _ => typed_in = Some(held.platform().keyboard_in(window)?),
            }
            let known = judged.as_ref().filter(|_| look.space);
            judged = again(held.platform(), &look.rest, known)?;
            person.sent.goes_to(judged.as_ref());
            person.check(held.platform())?;
        }
        downs += u8::from(matches!(timed.event, InputEvent::ButtonDown(_)));
        if let (Some(second), 2, InputEvent::ButtonDown(_)) = (&second, downs, &timed.event) {
            let mut wait = |platform: &mut dyn Platform, time| {
                person.wait(platform, stop_key, time, &mut *sleep)
            };
            second.check(held.platform(), rules, &mut wait)?;
        }
        // A drag rests before its last moves and its release (`drag`).
        let rest = drag::rest(events.len() - index).filter(|_| matches!(step, Step::Drag { .. }));
        if let Some(time) = rest {
            person.wait(held.platform(), stop_key, time, sleep)?;
        }
        while let Some(time) = stop_key.turn(&timed.event)? {
            person.wait(held.platform(), stop_key, time, sleep)?;
        }
        if !timed.wait.is_zero() {
            sleep(timed.wait);
        }
        // What a press acts on is asked about last, with the pointer there. A
        // move takes a button along that is down already.
        let acts = if matches!(step, Step::Move { .. }) {
            index == 0
        } else {
            downs == 1 && matches!(timed.event, InputEvent::ButtonDown(_))
        };
        if acts {
            let holds = person.down.button();
            covered::real_press(held.platform(), window, step, (holds, rules))?;
        }
        // And so is what the end of a drag is by now, before its release.
        drag::lands(held.platform(), window, (step, &timed.event), rules)?;
        stop_key.check(held.platform())?;
        // And so does their own mouse or keyboard.
        person.check(held.platform())?;
        let done = front::done(step, &timed.event, held.presses(), &aims);
        let bounds = front::check(held.platform(), window, (&aims, done))?;
        let sends = keys.then(|| match &timed.event {
            InputEvent::KeyDown(InputKey::Key(key)) | InputEvent::KeyUp(InputKey::Key(key)) => {
                Sends::key(*key)
            }
            InputEvent::KeyDown(InputKey::Modifier(_))
            | InputEvent::KeyUp(InputKey::Modifier(_))
            | InputEvent::Text(_)
            | InputEvent::PointerMove { .. }
            | InputEvent::ButtonDown(_)
            | InputEvent::ButtonUp(_)
            | InputEvent::Wheel { .. } => Sends::Keys,
        });
        let (in_windows, sent) = (
            aims.iter().map(|aim| aim.owned),
            (!points.is_empty(), sends),
        );
        menu::drive(held.platform(), window, in_windows, sent)?;
        // A line that names a point lists the windows twice, above and here:
        // 0.2 to 1.1 ms each, of 10.6 a character (`tests/type_cost.rs`).
        point::check(held.platform(), window, &points)?;
        let event = &timed.event;
        // A key that opens a dialog as it goes down is let go there.
        if let Some(of) = typed_in.filter(|_| !matches!(event, InputEvent::KeyUp(_))) {
            front::same_keyboard(held.platform(), window, of)?;
        }
        if let (true, InputEvent::PointerMove { x, y }) = (timed.on_the_way, event) {
            travel::inside(bounds, *x, *y)?;
            travel::shows(held.platform(), window, *x, *y)?;
        }
        // Before it goes out: one that fails can have reached the app.
        person.posted = true;
        if let Some(second) = &second {
            second.posting(event);
        }
        stop_key.posting(event, || held.post(event), sleep)?;
        person.sent.count(event);
        Ok(())
    });
    if ended.is_ok() && matches!(step, Step::Hold(_)) {
        held.stays();
    }
    // A drag that ends with its button down lets go where it began (`drag`).
    if ended.is_err() {
        let posted = person.sent.events().min(events.len());
        person.sent.back = drag::back(&mut held, &events[..posted], sleep);
    }
    ended.map_err(|error| person.sent.cut(step, error))
}

/// What a `scroll` with no target is refused with, in every mode: the wheel
/// turns under the pointer, and only a place the line names can be held to
/// the session's window. It names no point, because not every caller has a
/// picture to take one from.
pub(super) fn no_place() -> Error {
    Error::new(
        ErrorCode::Refused,
        "a scroll that names no place turns the wheel wherever the pointer is, which may be over \
         another window; name the element to scroll, as in `scroll #20 down`",
    )
}

/// A press and its release, `times` over, with the modifiers pressed before
/// and released after in the reverse order.
fn holding(modifiers: Modifiers, tap: [InputEvent; 2], times: usize) -> Vec<InputEvent> {
    let keys = hold::keys_of(modifiers);
    let down = keys.iter().copied().map(InputEvent::KeyDown);
    let up = keys.iter().rev().copied().map(InputEvent::KeyUp);
    let taps = iter::repeat_n(tap, times).flatten();
    down.chain(taps).chain(up).collect()
}
