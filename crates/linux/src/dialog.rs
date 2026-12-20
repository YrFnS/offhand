//! The question only the person at the machine can answer: a small window
//! of our own, drawn with core requests of the X server, with the buttons
//! No and Yes and a deadline.
//!
//! **Who may answer.** The window acts only on events of XInput 2 whose
//! source device is not an XTEST one: a program that posts input with
//! XTEST (as `xdotool` does, and as offhand itself does) is not the person
//! at the machine. It selects no core button event, so an event another
//! client sent with `SendEvent` is never an answer either, and the server
//! refuses to send an XInput 2 event that way. A press and its release must
//! both be inside the same button. An event that does not qualify is
//! ignored, not counted as a no: the question stays up until its deadline.
//! A server with no XInput 2.1 cannot tell the two apart, so no window
//! opens and the answer is `unsupported`.
//!
//! **Not a window anyone reads or acts on.** The window carries `MARK`;
//! `window_list` leaves out a window of offhand's own program that has it,
//! so no caller lists it, reads it or aims a click at it.
//!
//! **The keyboard stays where it was.** The window says it takes no input
//! (`WM_HINTS`) and offers no focus protocol, so a window manager gives it
//! no focus; it is a dialog and asks to stay above (EWMH), and it is
//! raised when it opens. It reads no key.
//!
//! It needs no window manager and no compositing manager. The connection,
//! font, graphics context and window are the dialog's own and are given
//! back on every path, a panic included.

use std::process;
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::error::Error;
use offhand_core::perception::Bounds;
use offhand_core::platform::Answer;
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xinput::{self, ConnectionExt as _, DeviceId, XIEventMask};
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ConnectionExt as _, CreateGCAux, CreateWindowAux, EventMask, Font, Gcontext,
    PropMode, Window, WindowClass,
};
use x11rb::wrapper::ConnectionExt as _;

use crate::dialog_font::Face;
use crate::dialog_paint::{BUTTON_HEIGHT, Button, PAD, button_at, paint, px, size};
use crate::dialog_text::{units, wrap};
use crate::x11::{Desktop, lost};
use crate::xinput::{need_xi2, xtest_devices};

/// The property that says a window is a question of offhand's.
pub(crate) const MARK: &str = "_OFFHAND_CONFIRM";

/// How often the dialog looks at what the server sent.
const TICK: Duration = Duration::from_millis(10);
/// The widest the text is, in characters of the font's widest glyph.
const COLUMNS: i32 = 76;
const CUT: &str = "[the question is cut here: answer No]";

/// What the dialog gives back to the server when it ends.
pub(crate) struct Shown {
    pub(crate) own: Desktop,
    pub(crate) window: Window,
    pub(crate) gc: Gcontext,
    font: Font,
    /// `WM_DELETE_WINDOW`: the window manager's message to close it.
    delete: Atom,
}

impl Drop for Shown {
    fn drop(&mut self) {
        let conn = self.own.conn();
        // Errors are ignored: the window may not exist yet, and the
        // server frees what a client made when its connection ends.
        _ = conn.destroy_window(self.window);
        _ = conn.free_gc(self.gc);
        _ = conn.close_font(self.font);
        // Wait for the server to have done it before the caller goes on.
        _ = conn.get_input_focus().map(|cookie| cookie.reply());
    }
}

/// The display the session's window is on: the one holding the corner of
/// the active window, else the first, else the whole screen.
fn monitor(own: &Desktop) -> Bounds {
    let screen = &own.conn().setup().roots[0];
    let whole = Bounds {
        x: 0,
        y: 0,
        width: screen.width_in_pixels.into(),
        height: screen.height_in_pixels.into(),
    };
    let Ok(displays) = crate::display_list::list(own) else {
        return whole;
    };
    let corner = own
        .property(own.root, own.atoms._NET_ACTIVE_WINDOW, 1)
        .ok()
        .flatten()
        .and_then(|read| read.value32()?.next())
        .filter(|&id| id != 0)
        .and_then(|id| {
            let asked = own.conn().translate_coordinates(id, own.root, 0, 0);
            let at = asked.ok()?.reply().ok()?;
            Some((i32::from(at.dst_x), i32::from(at.dst_y)))
        });
    let holds = |one: &Bounds, (x, y): (i32, i32)| {
        let (width, height) = (
            i32::try_from(one.width).unwrap_or(i32::MAX),
            i32::try_from(one.height).unwrap_or(i32::MAX),
        );
        (one.x..one.x.saturating_add(width)).contains(&x)
            && (one.y..one.y.saturating_add(height)).contains(&y)
    };
    let found = corner.and_then(|at| displays.iter().find(|one| holds(&one.bounds, at)));
    found
        .or_else(|| displays.first())
        .map_or(whole, |one| one.bounds)
}

/// Shows `question` and waits for a person's answer, or for `wait`.
pub(crate) fn ask(question: &str, wait: Duration, request: Duration) -> Result<Answer, Error> {
    let deadline = Instant::now() + wait;
    let own = Desktop::open(request)?;
    need_xi2(&own)?;
    let xtest = xtest_devices(&own)?;
    let conn = own.conn();
    let (window, gc, font) = (
        conn.generate_id().map_err(lost)?,
        conn.generate_id().map_err(lost)?,
        conn.generate_id().map_err(lost)?,
    );
    let asked = conn.intern_atom(false, b"WM_DELETE_WINDOW").map_err(lost)?;
    let delete = asked.reply().map_err(lost)?.atom;
    let shown = Shown {
        own,
        window,
        gc,
        font,
        delete,
    };
    let (face, lines) = {
        let face = Face::open(&shown.own, font)?;
        let lines = wrap(
            units(question, &|ch| face.covers(ch)),
            &|unit| face.width(unit),
            face.cell() * COLUMNS,
        );
        (face, lines)
    };
    let place = monitor(&shown.own);
    let line_height = face.height();
    let (screen_w, screen_h) = (
        i32::try_from(place.width).unwrap_or(i32::MAX),
        i32::try_from(place.height).unwrap_or(i32::MAX),
    );
    let room = (screen_h - 100 - BUTTON_HEIGHT - 3 * PAD) / line_height;
    let mut lines = lines;
    let room = usize::try_from(room.max(2)).unwrap_or(2);
    if lines.len() > room {
        lines.truncate(room - 1);
        lines.push(units(CUT, &|_| true).remove(0));
    }
    let text_width = lines
        .iter()
        .map(|line| line.iter().map(|unit| face.width(*unit)).sum::<i32>())
        .max()
        .unwrap_or(0);
    let width = (text_width + 2 * PAD).clamp(240, (screen_w - 40).max(240));
    let rows = i32::try_from(lines.len()).unwrap_or(1);
    let height = 3 * PAD + rows * line_height + BUTTON_HEIGHT;
    let at = (
        place.x + (screen_w - width) / 2,
        place.y + (screen_h - height) / 3,
    );
    open_window(&shown, (at, (width, height)))?;
    let draw = |pressed: Option<Button>| {
        paint(&shown, &face, &lines, (width, height), pressed);
    };
    draw(None);

    let mut pressed = None;
    loop {
        if Instant::now() >= deadline {
            return Ok(Answer::TimedOut);
        }
        // A round trip lets the connection read what the server sent.
        let conn = shown.own.conn();
        conn.get_input_focus()
            .map_err(lost)?
            .reply()
            .map_err(lost)?;
        while let Some(event) = conn.poll_for_event().map_err(lost)? {
            match judge(&event, &shown, &xtest, (width, height), &mut pressed) {
                Verdict::Answer(answer) => return Ok(answer),
                Verdict::Redraw => draw(pressed),
                Verdict::Nothing => {}
            }
        }
        sleep(TICK.min(deadline.saturating_duration_since(Instant::now())));
    }
}

enum Verdict {
    Answer(Answer),
    Redraw,
    Nothing,
}

/// What one event of the server means to the question.
fn judge(
    event: &Event,
    shown: &Shown,
    xtest: &[DeviceId],
    (width, height): (i32, i32),
    pressed: &mut Option<Button>,
) -> Verdict {
    let fp = |value: i32| value >> 16;
    if let Event::Expose(expose) = event {
        let ours = expose.window == shown.window && expose.count == 0;
        return if ours {
            Verdict::Redraw
        } else {
            Verdict::Nothing
        };
    }
    if let Event::DestroyNotify(gone) = event {
        return if gone.window == shown.window {
            Verdict::Answer(Answer::No)
        } else {
            Verdict::Nothing
        };
    }
    if let Event::ClientMessage(message) = event {
        // The only protocol the window offers is WM_DELETE_WINDOW.
        let closes = message.window == shown.window
            && message.format == 32
            && message.data.as_data32()[0] == shown.delete;
        return if closes {
            Verdict::Answer(Answer::No)
        } else {
            Verdict::Nothing
        };
    }
    if let Event::XinputButtonPress(press) = event {
        if press.event == shown.window && press.detail == 1 && !xtest.contains(&press.sourceid) {
            *pressed = button_at(width, height, fp(press.event_x), fp(press.event_y));
        }
        return Verdict::Nothing;
    }
    if let Event::XinputButtonRelease(release) = event {
        if release.event != shown.window || release.detail != 1 || xtest.contains(&release.sourceid)
        {
            return Verdict::Nothing;
        }
        let at = button_at(width, height, fp(release.event_x), fp(release.event_y));
        return match (pressed.take(), at) {
            (Some(Button::Yes), Some(Button::Yes)) => Verdict::Answer(Answer::Yes),
            (Some(Button::No), Some(Button::No)) => Verdict::Answer(Answer::No),
            _ => Verdict::Nothing,
        };
    }
    Verdict::Nothing
}

/// Creates the window with its hints, selects the events and maps it.
fn open_window(
    shown: &Shown,
    ((x, y), (width, height)): ((i32, i32), (i32, i32)),
) -> Result<(), Error> {
    let own = &shown.own;
    let conn = own.conn();
    let screen = &conn.setup().roots[0];
    let aux = CreateWindowAux::new()
        .background_pixel(screen.white_pixel)
        .event_mask(EventMask::EXPOSURE | EventMask::STRUCTURE_NOTIFY);
    let class = WindowClass::INPUT_OUTPUT;
    conn.create_window(
        0,
        shown.window,
        own.root,
        px(x),
        px(y),
        size(width),
        size(height),
        0,
        class,
        0,
        &aux,
    )
    .map_err(lost)?
    .check()
    .map_err(lost)?;
    let gc = CreateGCAux::new()
        .foreground(screen.black_pixel)
        .background(screen.white_pixel)
        .font(shown.font);
    conn.create_gc(shown.gc, shown.window, &gc)
        .map_err(lost)?
        .check()
        .map_err(lost)?;
    let atom = |name: &str| -> Result<u32, Error> {
        let asked = conn.intern_atom(false, name.as_bytes()).map_err(lost)?;
        Ok(asked.reply().map_err(lost)?.atom)
    };
    let (window, text) = (shown.window, AtomEnum::STRING);
    let utf8 = own.atoms.UTF8_STRING;
    let title = "offhand: a question for you";
    let set = |property: u32, kind: u32, value: &[u32]| {
        conn.change_property32(PropMode::REPLACE, window, property, kind, value)
            .map_err(lost)
            .map(drop)
    };
    conn.change_property8(
        PropMode::REPLACE,
        window,
        AtomEnum::WM_NAME,
        text,
        title.as_bytes(),
    )
    .map_err(lost)?;
    conn.change_property8(
        PropMode::REPLACE,
        window,
        own.atoms._NET_WM_NAME,
        utf8,
        title.as_bytes(),
    )
    .map_err(lost)?;
    conn.change_property8(
        PropMode::REPLACE,
        window,
        AtomEnum::WM_CLASS,
        text,
        b"offhand-confirm\0offhand\0",
    )
    .map_err(lost)?;
    let (delete, protocols) = (shown.delete, atom("WM_PROTOCOLS")?);
    set(protocols, AtomEnum::ATOM.into(), &[delete])?;
    let kind = atom("_NET_WM_WINDOW_TYPE")?;
    set(
        kind,
        AtomEnum::ATOM.into(),
        &[atom("_NET_WM_WINDOW_TYPE_DIALOG")?],
    )?;
    let above = [
        atom("_NET_WM_STATE_ABOVE")?,
        atom("_NET_WM_STATE_SKIP_TASKBAR")?,
        atom("_NET_WM_STATE_SKIP_PAGER")?,
    ];
    set(atom("_NET_WM_STATE")?, AtomEnum::ATOM.into(), &above)?;
    let id = process::id();
    set(own.atoms._NET_WM_PID, AtomEnum::CARDINAL.into(), &[id])?;
    set(atom(MARK)?, AtomEnum::CARDINAL.into(), &[id])?;
    // WM_HINTS: InputHint set, input false: no focus is given to the window.
    let hints = [1, 0, 1, 0, 0, 0, 0, 0, 0];
    set(AtomEnum::WM_HINTS.into(), AtomEnum::WM_HINTS.into(), &hints)?;
    // WM_NORMAL_HINTS: the place is ours (USPosition) and the size is fixed.
    let fixed = u32::from(size(width));
    let tall = u32::from(size(height));
    let mut normal = vec![
        1 | (1 << 4) | (1 << 5),
        0,
        0,
        0,
        0,
        fixed,
        tall,
        fixed,
        tall,
    ];
    normal.resize(18, 0);
    set(
        AtomEnum::WM_NORMAL_HINTS.into(),
        AtomEnum::WM_SIZE_HINTS.into(),
        &normal,
    )?;
    let mask = xinput::EventMask {
        deviceid: xinput::Device::ALL_MASTER.into(),
        mask: vec![XIEventMask::BUTTON_PRESS | XIEventMask::BUTTON_RELEASE],
    };
    conn.xinput_xi_select_events(window, &[mask])
        .map_err(lost)?
        .check()
        .map_err(lost)?;
    conn.map_window(window).map_err(lost)?;
    conn.configure_window(
        window,
        &x11rb::protocol::xproto::ConfigureWindowAux::new()
            .stack_mode(x11rb::protocol::xproto::StackMode::ABOVE),
    )
    .map_err(lost)?;
    conn.flush().map_err(lost)
}
