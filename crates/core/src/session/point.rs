//! A point a line names is a pixel of the picture the session last sent
//! of its window.
//!
//! `640,400` counts pixels from the top left of that picture. The session
//! keeps none of its pixels, only what `Shown` holds: the picture's size
//! and the rectangle of the screen it showed, which is the window's, or the
//! part of it that the platform puts in a picture (`Platform::pictured`). `Session::pictured` is told that, and the
//! next `observe` forgets it: a caller then has a newer look at the
//! window. `settle` does not, since no caller asked for that read. A
//! `window` line of the session's own that moves or resizes the window
//! forgets it as well (see `window`).
//!
//! A pixel is a place in the window, not on the screen: it is mapped onto
//! the part of the window a picture would show when the line runs, so
//! a window that moved takes its points with it, and no pixel maps to a
//! point outside the window. A window that is no longer the size the
//! picture showed makes the picture stale. Where the platform can say,
//! the window must also be the one that shows at the point. All of it is
//! checked when the line is admitted, in every mode, so a dry run reports
//! it, and again before each event drive mode posts.

use super::Session;
use super::covered;
use super::fresh::Spot;
use crate::actions::{Command, Hold, Target};
use crate::desktop::Desktop;
use crate::error::{Error, ErrorCode};
use crate::modes::Mode;
use crate::perception::{Bounds, Element, Filter, Numbered, Role, Shown, Snapshot};
use crate::platform::{Platform, RawElement, WindowHandle};
use crate::safety::{RiskRules, only_a_number};

/// The session's window, what the picture it last sent of it showed, and
/// the mode and the desktop the session acts on it in.
#[derive(Debug, Clone, Copy)]
pub(super) struct Frame {
    /// None while the session has no window yet (see `own_desktop`).
    pub window: Option<WindowHandle>,
    /// None when the current snapshot came with no picture, and once a
    /// `window` line made the session forget it, which `reshaped` says.
    pub picture: Option<Shown>,
    pub reshaped: bool,
    /// Of a line of an auto session, the mode chosen for it (see `auto`).
    pub mode: Mode,
    pub desktop: Desktop,
    /// The element `type` and `key` go to on the agent's own desktop, by
    /// its number in the current snapshot (see `own_input`).
    pub typing: Option<u32>,
}

impl super::Session {
    pub(super) fn frame(&self) -> Frame {
        Frame {
            window: self.window,
            picture: self.picture,
            reshaped: self.reshaped,
            mode: self.mode,
            desktop: self.desktop,
            typing: self.typing,
        }
    }
}

/// Where a line acts: an element as it was read just now, or a point, with
/// the name of the element that the gate judged there, if there was one, and
/// whether the snapshot lists another with a risk word there (`covered`).
#[derive(Debug, Clone)]
pub(super) enum Place {
    Element(Spot),
    Point(At, Option<String>, bool),
}

/// A pixel a line names, and the screen point it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct At {
    /// The screen point in the middle of the pixel, with the window where
    /// it was when the line was admitted.
    pub x: i32,
    pub y: i32,
    /// The pixel as the line wrote it, and the picture it is a pixel of:
    /// what maps it again before each event.
    pixel: (u32, u32),
    picture: Shown,
}

impl Session {
    /// The elements that `filter` lists of the current snapshot whose numbers
    /// can stand on a picture of the session's window.
    pub fn numbered(&self, filter: &Filter) -> Vec<Numbered> {
        let numbered = |snapshot: &Snapshot| snapshot.numbered(filter, &self.limits).ok();
        let snapshot = self.snapshot.as_ref();
        snapshot.and_then(numbered).unwrap_or_default()
    }

    /// Tells the session what the picture just sent of its window showed:
    /// its size in pixels and the rectangle of the screen. A point a line
    /// names is a pixel of that picture from here on. The next `observe`
    /// forgets it, so call this after the `observe` the picture goes with.
    ///
    /// It does nothing while no snapshot is current: a picture is of the
    /// window a snapshot read.
    pub const fn pictured(&mut self, shown: Shown) {
        if self.snapshot.is_some() {
            self.picture = Some(shown);
        }
    }
}

/// The pixels a line names, as it wrote them and in its order: both ends
/// of a drag count.
fn named(command: &Command) -> Vec<(u32, u32)> {
    let targets = match command {
        // A drag can go from an element with a name to a point.
        Command::Named(by_name) => return named(by_name.line()),
        Command::Click { target, .. }
        | Command::Move { target, .. }
        | Command::Hold {
            what: Hold::Mouse { target, .. },
        } => vec![*target],
        Command::Drag { from, to } => vec![*from, *to],
        Command::Scroll { target, .. } => target.iter().copied().collect(),
        // These name an element, the focused one, or no place at all.
        Command::Set { .. }
        | Command::Focus { .. }
        | Command::State { .. }
        | Command::Type { .. }
        | Command::Key { .. }
        | Command::Hold { .. }
        | Command::Release { .. }
        | Command::Window { .. }
        | Command::Open { .. }
        | Command::Close { .. }
        | Command::Upload { .. }
        | Command::Clipboard { .. }
        | Command::Shape(_)
        | Command::Clear
        | Command::Wait { .. }
        | Command::WaitFor { .. }
        | Command::Confirm { .. } => Vec::new(),
    };
    targets
        .into_iter()
        .filter_map(|target| match target {
            Target::Element(_) => None,
            Target::Point { x, y } => Some((x, y)),
        })
        .collect()
}

/// Whether a line names a point.
pub fn names_one(command: &Command) -> bool {
    !named(command).is_empty()
}

/// What a point is answered with when the session has no picture: none
/// came with the snapshot, or a `window` line made it forget the one that
/// did, which `reshaped` says.
pub(super) fn no_picture(reshaped: bool) -> Error {
    if reshaped {
        return super::window::picture_is_old();
    }
    Error::new(
        ErrorCode::StaleRef,
        "a point is a pixel of a picture of the window, and the session sent none with its \
         current snapshot; call observe with `screenshot: true` and name a pixel of that picture",
    )
}

/// `stale_ref`, before any line of `batch` runs, when one of them names a
/// point and the session's current snapshot came with no picture: a pixel
/// of no picture names no place, as an element of no snapshot does.
pub(super) fn need_a_picture(
    picture: Option<&Shown>,
    reshaped: bool,
    batch: &[Command],
) -> Result<(), Error> {
    if picture.is_some() || batch.iter().all(|command| named(command).is_empty()) {
        return Ok(());
    }
    Err(no_picture(reshaped))
}

/// The points of one line, as the screen has them when the line runs.
#[derive(Debug, Default)]
pub(super) struct Points {
    at: Vec<At>,
    /// The element at each of `at`. None where the platform names none of
    /// the window's.
    under: Vec<Option<Element>>,
    /// Whether the snapshot lists another control with a risk word there.
    risky: Vec<bool>,
}

impl Points {
    /// Maps every pixel `command` names into the window as it is now, and
    /// reads what is there.
    ///
    /// `stale_ref` with no picture, or with one of a window that has
    /// another size now; `invalid_command` for a pixel the picture lacks;
    /// `refused` where another window shows. What is at a point is never
    /// an error: where the platform cannot say, or names no element of
    /// the window, the safety gate is told that nothing is known.
    pub fn read(
        platform: &mut dyn Platform,
        frame: Frame,
        command: &Command,
        (snapshot, rules): (Option<&Snapshot>, &RiskRules),
    ) -> Result<Self, Error> {
        let pixels = named(command);
        if pixels.is_empty() {
            return Ok(Self::default());
        }
        let picture = frame.picture.ok_or_else(|| no_picture(frame.reshaped))?;
        if let Some((x, y)) = pixels.iter().find(|(x, y)| picture.point(*x, *y).is_none()) {
            return Err(Error::new(
                ErrorCode::InvalidCommand,
                format!(
                    "the picture has no pixel {x},{y}: it is {} by {} pixels, counted from 0,0 \
                     at its top left",
                    picture.width, picture.height
                ),
            ));
        }
        let window = frame.window.ok_or_else(super::own_desktop::no_window)?;
        let at = locate(platform, window, picture, &pixels)?;
        let (mut under, mut risky) = (Vec::new(), Vec::new());
        // The wheel and the pointer alone press nothing, whatever is there.
        let presses = !matches!(
            command,
            Command::Scroll { .. } | Command::Move { drops: false, .. }
        );
        let harmless = |there: &RawElement| rules.risky_word(&there.name).is_none();
        for at in &at {
            // An error is no answer: a press is asked about, and a line
            // that presses nothing runs.
            let point = (at.x, at.y);
            let listed = presses && covered::risky_at(snapshot, rules, point, None);
            let mut read = covered::element_at(platform, window, point, listed, harmless);
            let judged = read.as_ref().map(|raw| raw.name.as_str());
            risky.push(listed && covered::risky_at(snapshot, rules, point, judged));
            // It may be the text of a card's field, which the reason for a
            // stop would repeat, and nothing here says so.
            if let Some(raw) = &mut read
                && raw.role == Role::Text
                && only_a_number(&raw.name)
            {
                raw.name.clear();
            }
            under.push(read.map(|raw| Element::read(0, 0, raw)));
        }
        Ok(Self { at, under, risky })
    }

    /// Where the pixel `x,y` of the line is on screen, and what is there.
    pub fn place(&self, x: u32, y: u32) -> Place {
        let place = self.at.iter().position(|at| at.pixel == (x, y));
        let place = place.expect("`read` placed every point the line names");
        let judged = self.under(x, y).map(|under| under.name.clone());
        Place::Point(self.at[place], judged, self.risky[place])
    }

    /// The element at the pixel `x,y`, when the platform named one.
    pub fn under(&self, x: u32, y: u32) -> Option<&Element> {
        let place = self.at.iter().position(|at| at.pixel == (x, y))?;
        self.under.get(place)?.as_ref()
    }

    /// Where on screen the element at each point is, in the line's order.
    /// None where none is named, and for one with no place.
    pub fn places(&self) -> Vec<Option<Bounds>> {
        let place = |under: &Option<Element>| under.as_ref()?.bounds;
        self.under.iter().map(place).collect()
    }

    /// `refused` when the element at a point is disabled, whatever the line
    /// does there, as it is for a numbered one.
    pub fn none_disabled(&self) -> Result<(), Error> {
        let disabled = |under: &Option<Element>| {
            let under = under.as_ref();
            under.is_some_and(|element| !element.state.enabled)
        };
        match self.under.iter().position(disabled) {
            Some(place) => {
                let (x, y) = self.at[place].pixel;
                Err(Error::new(
                    ErrorCode::Refused,
                    format!("the element at the point {x},{y} is disabled"),
                ))
            }
            None => Ok(()),
        }
    }
}

/// Before an event of a line that names `points` is posted: the window is
/// read again, and each point must still be where the line was laid out
/// for, and still show. `stale_ref` when the window moved meanwhile.
pub(super) fn check(
    platform: &mut dyn Platform,
    window: WindowHandle,
    points: &[At],
) -> Result<(), Error> {
    let Some(first) = points.first() else {
        return Ok(());
    };
    let pixels: Vec<_> = points.iter().map(|at| at.pixel).collect();
    // One line's points are all pixels of one picture.
    if locate(platform, window, first.picture, &pixels)?.as_slice() == points {
        return Ok(());
    }
    Err(Error::new(
        ErrorCode::StaleRef,
        "the session's window moved while the line ran, so the rest of the line was not posted; \
         observe again",
    ))
}

/// Reads `window` as it is right now and maps each of `pixels`, which
/// `picture` has, onto the part of it that a picture shows. `stale_ref` when the window is no
/// longer listed, or is not the size `picture` showed; `refused` when the
/// platform says another window shows at a point. A platform that cannot
/// say which window shows leaves the rectangle to decide alone.
pub(super) fn locate(
    platform: &mut dyn Platform,
    window: WindowHandle,
    picture: Shown,
    pixels: &[(u32, u32)],
) -> Result<Vec<At>, Error> {
    let listed = platform.windows()?;
    let now = listed
        .iter()
        .find(|listed| listed.handle == window)
        .map(|now| now.bounds)
        .ok_or_else(|| {
            Error::new(
                ErrorCode::StaleRef,
                "the session's window is gone; observe again",
            )
        })?;
    let now = platform.pictured(window, now);
    let then = picture.bounds;
    if (now.width, now.height) != (then.width, then.height) {
        return Err(Error::new(
            ErrorCode::StaleRef,
            format!(
                "the session's window is {} by {} now and was {} by {} in the picture, so a \
                 pixel of that picture is no longer a place in it; observe again with \
                 `screenshot: true`",
                now.width, now.height, then.width, then.height
            ),
        ));
    }
    // The picture, where the window is now.
    let moved = Shown {
        bounds: Bounds {
            x: now.x,
            y: now.y,
            ..then
        },
        ..picture
    };
    let mut at = Vec::new();
    for &(x, y) in pixels {
        // A pixel the picture has is inside the window: the part it shows
        // is as large now. Only a window at the far edge of what a screen point can
        // say has a pixel with no point.
        let (to_x, to_y) = moved.point(x, y).ok_or_else(|| {
            Error::new(
                ErrorCode::Refused,
                format!("the pixel {x},{y} of the picture is on no screen"),
            )
        })?;
        let shows = match platform.shows_at(window, to_x, to_y) {
            Ok(shows) => shows,
            Err(cannot_say) if cannot_say.code == ErrorCode::Unsupported => true,
            Err(error) => return Err(error),
        };
        if !shows {
            return Err(Error::new(
                ErrorCode::Refused,
                format!(
                    "another window shows at the point {x},{y}, over the session's window; a \
                     point is taken only where the observed window shows"
                ),
            ));
        }
        at.push(At {
            x: to_x,
            y: to_y,
            pixel: (x, y),
            picture,
        });
    }
    Ok(at)
}
