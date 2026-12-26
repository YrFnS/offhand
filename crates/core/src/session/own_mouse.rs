//! A click and the wheel on the agent's own desktop, posted at a screen
//! point: where they go, and what is at that point when they do. `own_post`
//! has the text and the keys, `own_drag` the drag, and `own_input` the
//! rules of all of them.

use std::time::Duration;

use super::covered;
use super::drive;
use super::fresh::{self, Spot};
use super::menu::{self, Sends};
use super::own_desktop::no_window;
use super::own_input::posted;
use super::own_post::{after, shown};
use super::point::{Frame, Place};
use super::stop_key::StopKey;
use crate::actions::{Button, Command, Modifiers};
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::platform::{Platform, Posted, RawElement, WindowHandle};
use crate::safety::RiskRules;
use crate::text::quote_shown;

/// The most characters of a name on the screen that a refusal repeats.
const NAME_CHARS: usize = 60;

/// How long an app is given to act on a press before what is at the point
/// is judged again: a posted message is not answered. With the look at the
/// point it stays under the 500 ms Windows gives a double click.
// Fixed: Windows' own double click time bounds it. An app that acts later puts
// what it likes there.
pub(super) const ANSWERS: Duration = Duration::from_millis(100);

/// The screen point the mouse goes to at `on`, and the window it is posted
/// to: the pixel and `window`, the session's, or the middle of the element
/// and the window that holds it, which may be one the session's owns.
pub(super) fn aim(
    platform: &mut dyn Platform,
    window: Option<WindowHandle>,
    on: &Place,
) -> Result<((i32, i32), WindowHandle), Error> {
    let (at, window) = match on {
        Place::Point(at, ..) => ((at.x, at.y), window),
        Place::Element(spot) => {
            let aim = drive::middle(spot)?;
            // An item of a menu, or a control of a dialog: read once more,
            // so the click goes where that very element is right now.
            if spot.window.is_some() {
                fresh::there(platform, spot)?;
            }
            ((aim.x, aim.y), spot.window.or(window))
        }
    };
    Ok((at, window.ok_or_else(no_window)?))
}

/// `refused` when the mouse button at `at`, the screen point of `on`, would
/// act on an element named with a risk word that is not the one the gate
/// judged. The middle of a group can be a button, a message goes to what is
/// there, and a page can put something else there after the first press. The
/// platform is asked for one element, the innermost it names at the point,
/// and only its name is held to `rules`: a harmless one that is no part of
/// what the line names passes, and so does whatever comes there after the
/// answer. Where the platform names none, and named one to the gate, it may
/// be anything.
pub(super) fn lands(
    platform: &mut dyn Platform,
    window: WindowHandle,
    on: &Place,
    at: (i32, i32),
    rules: &RiskRules,
) -> Result<(), Error> {
    let (judged, listed) = match on {
        Place::Element(spot) => (Some(spot.element.name.as_str()), spot.risky_there),
        Place::Point(_, judged, risky) => (judged.as_deref(), *risky),
    };
    let there = covered::element_at(platform, window, at, judged, (listed, rules));
    lands_on(platform, window, on, (at, there.as_ref()), rules)
}

/// `lands`, with `there` the element at the point.
pub(super) fn lands_on(
    platform: &mut dyn Platform,
    window: WindowHandle,
    on: &Place,
    (at, there): ((i32, i32), Option<&RawElement>),
    rules: &RiskRules,
) -> Result<(), Error> {
    let (judged, place, instead) = match on {
        Place::Element(spot) => {
            let id = spot.element.id;
            let instead = format!("the element that is meant, or a pixel of #{id} beside it");
            (
                Some(&spot.element.name),
                format!("the middle of #{id}"),
                instead,
            )
        }
        Place::Point(_, judged, _) => {
            let place = "the point the line names".to_owned();
            (judged.as_ref(), place, "what is meant".to_owned())
        }
    };
    let what = match there {
        None if matches!(platform.shows_at(window, at.0, at.1), Ok(false)) => {
            return Err(Error::new(
                ErrorCode::Refused,
                format!(
                    "another window shows over {place}, so the mouse button would act on that one \
                     and was not posted there. Observe again: a menu, a bubble or a dialog of the \
                     app comes first in the snapshot. Close it, or name a pixel it does not cover"
                ),
            ));
        }
        // The person was told that nothing says what is there.
        None if judged.is_none() => return Ok(()),
        None => "nothing says what is".to_owned(),
        Some(there) if Some(&there.name) == judged => return Ok(()),
        Some(there) => match rules.risky_word(&there.name) {
            None => return Ok(()),
            Some(word) => format!(
                "{} {}, which matches the risk word `{word}`, is",
                there.role.word(),
                quote_shown(&there.name, NAME_CHARS)
            ),
        },
    };
    Err(Error::new(
        ErrorCode::Refused,
        format!(
            "{what} at {place}, so the mouse button would act on that and was not posted there. \
             Name {instead}"
        ),
    ))
}

/// `lands`, for each of `named`, the elements that `command` names, when it
/// posts a press on them. Asked before the person is, who would say yes to
/// a line that cannot run, or to another element than the one pressed.
pub(super) fn would_land(
    platform: &mut dyn Platform,
    frame: Frame,
    command: &Command,
    named: &[Spot],
    rules: &RiskRules,
) -> Result<(), Error> {
    let first = named.first().map(|spot| &spot.element);
    if frame.mode != Mode::Background || !posted(frame.desktop, command, first) {
        return Ok(());
    }
    named.iter().try_for_each(|spot| {
        let on = Place::Element(spot.clone());
        let (at, window) = aim(platform, frame.window, &on)?;
        lands(platform, window, &on, at, rules)
    })
}

/// Posts `what` once the person is shown the desktop and no menu is open.
/// A platform posts it only where `window` shows.
fn post(platform: &mut dyn Platform, window: WindowHandle, what: &Posted) -> Result<(), Error> {
    shown(platform)?;
    menu::clear(platform, window, Sends::Pointer)?;
    platform.post(window, what)
}

/// Posts a click with `button` at the screen point of `on` (`aim`), with
/// `modifiers` held, or two
/// for a `double` one, where the first can change what the second lands on:
/// the app is given `ANSWERS` to do so, and what is there is judged again.
pub(super) fn click(
    platform: &mut dyn Platform,
    window: Option<WindowHandle>,
    on: &Place,
    (button, double, modifiers): (Button, bool, Modifiers),
    rules: &RiskRules,
    stop_key: &mut StopKey,
    sleep: &mut dyn FnMut(Duration),
) -> Result<(), Error> {
    let ((x, y), window) = aim(platform, window, on)?;
    let click = |double| {
        let plain = Posted::Click {
            x,
            y,
            button,
            double,
        };
        plain.held(modifiers)
    };
    // An app can take its time to say what is there, and the watch window
    // can close or a menu open meanwhile, so that is asked first. What is
    // at a pixel was judged a moment ago (`point`), after more than one look
    // unless it has a risk word itself, which the person said yes to.
    let risky = |name: &String| rules.risky_word(name).is_some();
    let ask = match on {
        Place::Element(_) => true,
        Place::Point(_, judged, listed) => *listed && judged.as_ref().is_none_or(risky),
    };
    if ask {
        lands(platform, window, on, (x, y), rules)?;
    }
    post(platform, window, &click(false))?;
    if !double {
        return Ok(());
    }
    let mut again = || {
        stop_key.wait(platform, ANSWERS, sleep)?;
        // Asked once: the answer is known from before the first press, and a
        // second one that comes later makes no double click.
        let there = covered::element_at(platform, window, (x, y), None, (false, rules));
        lands_on(platform, window, on, ((x, y), there.as_ref()), rules)?;
        post(platform, window, &click(true))
    };
    again().map_err(|error| after(1, 2, "clicks", error))
}

/// Posts the turn of the wheel that `what` makes of the screen point of
/// `on`. It presses nothing, and a platform posts none over a closed list,
/// which it would choose from.
pub(super) fn wheel(
    platform: &mut dyn Platform,
    window: Option<WindowHandle>,
    on: &Place,
    what: impl FnOnce(i32, i32) -> Posted,
) -> Result<(), Error> {
    let ((x, y), window) = aim(platform, window, on)?;
    post(platform, window, &what(x, y))
}
