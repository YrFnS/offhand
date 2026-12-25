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
//!    frame when its place on the screen is the window's, or when its app
//!    gives it no place. The window's place is either what the app draws
//!    in or that with the window manager's frame around it
//!    (`_NET_FRAME_EXTENTS`), since toolkits report one or the other. One
//!    at another place is refused: a title is no proof, since any program
//!    can give its window any title, and a frame that is somewhere else
//!    is the frame of another window.
//! 3. Several, or none (an app may name its frame otherwise than its
//!    window, or not at all): of those, or of all, the ones at the
//!    window's place are kept. One: it is the frame.
//! 4. Anything else is refused with `unsupported`, and nothing is read:
//!    no app of that process on the bus, or no single frame that the
//!    title and the place pick out. A toolkit that gives no place on the
//!    screen, as GTK 4 gives none, is matched by its title alone: two of
//!    its windows with one title are refused, and so is one whose frame
//!    has another name.
//!
//! A guess is never made: a wrong frame would be read, and later acted
//! on, as if it were the window the caller named. That a process has one
//! window and one frame does not make them the same thing, so that alone
//! picks nothing.

use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Bounds;

use crate::atspi::{self, Fact, Node};
use crate::bus::{Bus, DAEMON, read};
use crate::mapping;

/// A window as X11 shows it right now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Shown {
    pub(crate) title: String,
    /// The place of what the app draws in.
    pub(crate) inner: Bounds,
    /// That place with the window manager's frame around it.
    pub(crate) outer: Bounds,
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
}

/// Which of `frames` is `window`, by steps 2 and 3 of the rule.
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
        if frame.place.is_none() || placed(only) {
            return Ok(found);
        }
        return Err(Unmatched::Elsewhere);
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

fn refused(message: String) -> Error {
    Error::new(ErrorCode::Unsupported, message)
}

/// The frame that is `window`, a window of the process `process`.
pub(crate) fn find(bus: &mut Bus, process: u32, window: &Shown) -> Result<Node, Error> {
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
    let frames: Vec<Frame> = frames.collect();
    let title = &window.title;
    match pick(window, &frames) {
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
    }
}
