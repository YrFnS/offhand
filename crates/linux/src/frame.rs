//! Which accessible frame a listed window is. X11 knows a window by its id
//! and AT-SPI knows none: it has apps, by their connection to the bus, and
//! under each the frames the app shows. So the frame is looked for by what
//! both sides say of the window, and the rule is this:
//!
//! 1. The apps are the registered ones whose connection is of the process
//!    the window names in `_NET_WM_PID`. The bus itself says which process
//!    holds a connection, so no other app is asked anything, and one that
//!    hangs cannot stall the read of another's window.
//! 2. Of the frames of those apps, the ones whose name is the window's
//!    title, the whole of it and to the letter, are kept. One: it is the
//!    frame when its place on the screen is the window's. The window's
//!    place is either what the app draws in or that with the window
//!    manager's frame around it (`_NET_FRAME_EXTENTS`), since toolkits
//!    report one or the other. One at another place is refused: a title is
//!    no proof, since a program gives its windows any title, two of them the
//!    same one as two documents `Untitled` have, and a frame that is
//!    somewhere else is the frame of another window.
//! 3. One with that name and no place on the screen is the frame only when
//!    the window manager lists the window, and lists no other window of
//!    its process under that title. The title is then all that both sides
//!    say, and beside two such windows the one frame could be either's. A
//!    window the window manager does not list, as a drop-down list, is
//!    refused here: nothing lists the others of its kind. The window
//!    manager is asked only here, and after the frames were read: a window
//!    that opened or took the title while they were is then seen.
//!
//!    A frame has no place when its app gives it a size that covers no
//!    pixel, and when its app gives none to anything (`placeless`): GTK 4
//!    from 4.12 on answers where on the screen an element is with 0, 0 and
//!    the element's size, for the frame and for all below it. So a frame
//!    that is said to be at the corner of the screen is asked what is in
//!    it, also when the window is at that corner. Two elements at two
//!    places in their window, both said to be at the corner of the screen,
//!    are the proof, and the frame then has no place. Without them the
//!    frame is where its app says, so it is the window only where the
//!    window is at that corner and of the frame's size, and a frame at any
//!    other place than the window's stays refused. What is in it keeps the
//!    places its app gives only where one element is said to be anywhere
//!    else on the screen than that corner, as an app that gives places
//!    says of the first thing in its window that is not at the window's
//!    own corner. Where none is, with one element that is said to be at
//!    the corner of the screen and is not at that of its window or with
//!    none that decides, what is in the frame is read with no place:
//!    nothing shows that the places are true.
//! 4. Several, or none (an app may name its frame otherwise than its
//!    window, or not at all): of those, or of all, the ones at the
//!    window's place are kept. One: it is the frame.
//! 5. Anything else is refused with `unsupported`, and nothing is read:
//!    no app of that process on the bus, or no single frame that the
//!    title and the place pick out. So two windows of GTK 4 with one title
//!    are refused, and so is one whose frame has another name.
//!
//! A guess is never made: a wrong frame would be read, and later acted
//! on, as if it were the window the caller named. That a process has one
//! window and one frame does not make them the same thing, so that alone
//! picks nothing.
//!
//! The elements of a frame whose app gives no place are read with none
//! (`Bus::placeless`): each would else come as lying at the corner of the
//! screen, and a click meant for it would land on whatever is there.

use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Bounds;

use crate::atspi::{self, Fact, Node};
use crate::bus::{Bus, DAEMON, read};
use crate::mapping;
use crate::pane::Place;

/// How many levels below a frame are asked where they are (`placeless`),
/// and how many elements of each.
const LEVELS: usize = 8;
const LEVEL_MOST: usize = 64;

/// A window as X11 shows it right now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Shown {
    pub(crate) title: String,
    /// The place of what the app draws in.
    pub(crate) inner: Bounds,
    /// That place with the window manager's frame around it.
    pub(crate) outer: Bounds,
    /// The window manager lists it, and no other window of its process
    /// under its title. Where this is false and it matters, `find` asks.
    pub(crate) alone: bool,
}

/// A frame as its app describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Frame {
    pub(crate) name: String,
    /// None when the app gives it no place on the screen.
    pub(crate) place: Option<Bounds>,
}

/// Why no frame is the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unmatched {
    /// None of the app's frames, this many, has the window's title, and
    /// no single one is at the window's place.
    NoneNamed(usize),
    /// This many have it, and their places do not tell them apart.
    Several(usize),
    /// One has it, and is at another place than the window.
    Elsewhere,
    /// One has it and no place, and the window manager does not list the
    /// window as the only one of its process with that title.
    Alike,
}

/// What the elements below a frame that is said to be at the corner of the
/// screen show of the places their app gives (`placeless`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Proof {
    /// One of them is said to be somewhere else on the screen: the app
    /// gives places.
    Places,
    /// None of them decides.
    Nothing,
    /// Some are said to be at the corner of the screen, all of them at one
    /// place in their window, and none is said to be anywhere else.
    One,
    /// Two at two places in their window are both said to be at the corner
    /// of the screen: the app gives no place.
    NoPlace,
}

/// Which of `frames` is `window`, by steps 2 to 4 of the rule.
pub(crate) fn pick(window: &Shown, frames: &[Frame]) -> Result<usize, Unmatched> {
    let all = || frames.iter().enumerate();
    let named: Vec<(usize, &Frame)> = all()
        .filter(|(_, frame)| frame.name == window.title)
        .collect();
    let placed = |(_, frame): &(usize, &Frame)| {
        frame.place == Some(window.inner) || frame.place == Some(window.outer)
    };
    if let [only] = named.as_slice() {
        let (found, frame) = *only;
        return match frame.place {
            Some(_) if placed(only) => Ok(found),
            Some(_) => Err(Unmatched::Elsewhere),
            None if window.alone => Ok(found),
            None => Err(Unmatched::Alike),
        };
    }
    let placed: Vec<(usize, &Frame)> = if named.is_empty() {
        all().filter(placed).collect()
    } else {
        named.iter().copied().filter(placed).collect()
    };
    match (placed.as_slice(), named.len()) {
        ([(only, _)], _) => Ok(*only),
        (_, 0) => Err(Unmatched::NoneNamed(frames.len())),
        (_, several) => Err(Unmatched::Several(several)),
    }
}

/// What the app of `frame`, a frame it says is at the corner of the screen,
/// shows of the places it gives to what is in the frame. The elements that
/// decide are those of the first levels below the frame that are away from
/// the corner of their window, with one size in both answers, which covers
/// pixels; an element that does not answer both decides nothing. The app
/// gives no place when it says of two of them, at two places in their
/// window, that both are at the corner of the screen: in a frame at that
/// corner neither can be there, and no app that is off by one distance in
/// all its places says it of two. One that is anywhere else on the screen
/// ends it: the app gives places.
pub(crate) fn placeless(bus: &mut Bus, frame: &Node) -> Result<Proof, Error> {
    let mut level = vec![frame.clone()];
    // Where in its window each element that decides is.
    let mut away: Vec<(i32, i32)> = Vec::new();
    for _ in 0..LEVELS {
        let below = level
            .iter()
            .map(|node| atspi::ask(bus, node, Fact::Children));
        let below = below.collect::<Result<Vec<_>, _>>()?;
        let below = bus.answers(&below)?;
        let below = below.iter().flat_map(atspi::nodes);
        level = below.take(LEVEL_MOST).collect();
        let mut asked = Vec::new();
        for node in &level {
            asked.push(atspi::ask(bus, node, Fact::Extents)?);
            // 1: counted from the corner of the element's window.
            let (app, path, component) = (&node.app, &node.path, "org.a11y.atspi.Component");
            asked.push(bus.method(app, path, component, "GetExtents", &1_u32)?);
        }
        let said = bus.answers(&asked)?;
        for [on_screen, in_window] in said.as_chunks::<2>().0 {
            let both = read::<Place>(on_screen).zip(read::<Place>(in_window));
            let Some((on_screen, in_window)) = both else {
                continue;
            };
            let size = (in_window.2, in_window.3);
            let one_size = size == (on_screen.2, on_screen.3) && size.0 > 0 && size.1 > 0;
            let in_window = (in_window.0, in_window.1);
            if !one_size || in_window == (0, 0) {
                continue;
            }
            if (on_screen.0, on_screen.1) != (0, 0) {
                return Ok(Proof::Places);
            }
            away.push(in_window);
        }
        if away.iter().any(|one| Some(one) != away.first()) {
            return Ok(Proof::NoPlace);
        }
    }
    Ok(if away.is_empty() {
        Proof::Nothing
    } else {
        Proof::One
    })
}

fn refused(message: String) -> Error {
    Error::new(ErrorCode::Unsupported, message)
}

/// The frame that is `window`, a window of the process `process`. `bus` is
/// told when the frame's elements are to be read with no place
/// (`Bus::placeless`). `alone` asks the window manager what `Shown::alone`
/// says, and is called only where a frame with no place is met and
/// `window` does not say it.
pub(crate) fn find(
    bus: &mut Bus,
    process: u32,
    window: &Shown,
    alone: impl FnOnce() -> Result<bool, Error>,
) -> Result<Node, Error> {
    let apps = atspi::ask(bus, &atspi::registry(), Fact::Children)?;
    let apps = bus.answers(&[apps])?;
    let apps: Vec<Node> = apps.iter().flat_map(atspi::nodes).collect();
    // The bus answers this from what it knows itself: no app is asked.
    let holder = |app: &Node| {
        let object = "/org/freedesktop/DBus";
        let member = "GetConnectionUnixProcessID";
        bus.method(DAEMON, object, DAEMON, member, &app.app.as_str())
    };
    let holders = apps.iter().map(holder).collect::<Result<Vec<_>, _>>()?;
    let holders = bus.answers(&holders)?;
    let own = apps.iter().zip(&holders);
    // An app that left the bus since has no process, and is passed over.
    let own = own.filter(|(_, holder)| read::<u32>(holder) == Some(process));
    let own: Vec<&Node> = own.map(|(app, _)| app).collect();
    if own.is_empty() {
        return Err(refused(format!(
            "the app of this window (process {process}) shows no elements on the accessibility \
             bus, so the window cannot be read; `offhand doctor` says whether accessibility is \
             switched on, and a program built on Chromium, as many browsers and apps are, has to \
             be started with --force-renderer-accessibility besides"
        )));
    }

    let children = own.iter().map(|app| atspi::ask(bus, app, Fact::Children));
    let children = children.collect::<Result<Vec<_>, _>>()?;
    let children = bus.answers(&children)?;
    let mut nodes: Vec<Node> = children.iter().flat_map(atspi::nodes).collect();
    let mut facts = Vec::new();
    for node in &nodes {
        facts.push(atspi::ask(bus, node, Fact::Name)?);
        facts.push(atspi::ask(bus, node, Fact::Extents)?);
    }
    let facts = bus.answers(&facts)?;
    let (facts, _) = facts.as_chunks::<2>();
    let frames = facts.iter().map(|[name, place]| Frame {
        name: atspi::held(name).unwrap_or_default(),
        place: read(place).and_then(mapping::rectangle),
    });
    let mut frames: Vec<Frame> = frames.collect();
    let title = &window.title;
    let mut picked = pick(window, &frames);
    // Step 3 of the rule: the frame that was picked, or the one with the
    // title that is not where the window is, when it is said to be at the
    // corner of the screen.
    let asked = match picked {
        Ok(found) => Some(found),
        Err(Unmatched::Elsewhere) => frames.iter().position(|frame| frame.name == *title),
        Err(Unmatched::NoneNamed(_) | Unmatched::Several(_) | Unmatched::Alike) => None,
    };
    let at_corner = |place: Bounds| (place.x, place.y) == (0, 0);
    // What is in the frame is read with no place.
    let mut bare = false;
    if let Some(at) = asked.filter(|at| frames[*at].place.is_some_and(at_corner)) {
        match placeless(bus, &nodes[at])? {
            Proof::NoPlace => {
                frames[at].place = None;
                picked = pick(window, &frames);
                bare = true;
            }
            // Nothing shows that its app gives places.
            Proof::One | Proof::Nothing => bare = true,
            Proof::Places => {}
        }
    }
    // After the frames were read: what opened or was named meanwhile counts.
    if picked == Err(Unmatched::Alike) && alone()? {
        let sole = Shown {
            alone: true,
            ..window.clone()
        };
        picked = pick(&sole, &frames);
    }
    bus.placeless = bare && picked.is_ok();
    match picked {
        Ok(found) => Ok(nodes.swap_remove(found)),
        Err(Unmatched::NoneNamed(frames)) => Err(refused(format!(
            "none of the {frames} accessible frames of the window's app (process {process}) has \
             the window's title `{title}`, and no single one is at the window's place on the \
             screen, so nothing says which of them the window is"
        ))),
        Err(Unmatched::Several(named)) => Err(refused(format!(
            "{named} accessible frames of the window's app (process {process}) have the \
             window's title `{title}`, and their places on the screen do not tell which of them \
             the window is"
        ))),
        Err(Unmatched::Elsewhere) => Err(refused(format!(
            "the one accessible frame of the window's app (process {process}) that has the \
             window's title `{title}` is at another place on the screen than the window, so \
             nothing shows that it is the window"
        ))),
        Err(Unmatched::Alike) => Err(refused(format!(
            "the app of the window (process {process}) gives its one accessible frame with the \
             window's title `{title}` no place on the screen, and the window manager does not \
             list the window as the only one of that process with this title, so nothing shows \
             that the frame is this window's"
        ))),
    }
}
