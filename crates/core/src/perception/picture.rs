//! The picture that goes with a snapshot when a window's tree says too
//! little: when one is due, and a PNG of it short enough to send.

use super::element::Bounds;
use super::numbers::Numbered;
use super::screenshot::Screenshot;
use super::snapshot::Snapshot;
use crate::error::{Error, ErrorCode};
use crate::platform::Captured;
use crate::safety::secret_field;

/// How many times a picture too long to send is made smaller before it is
/// given up. Each time keeps three quarters of each side, so after all of
/// them a tenth of each side is left.
// Fixed: how large a picture may be is `screenshot.side_pixels`. This one is
// tried only for a picture that no message has room for.
const SHRINKS: u32 = 8;

impl Snapshot {
    /// How many elements inside the window a caller could act on or read:
    /// those that accept a command, or have a name or a value. The window
    /// itself is not one of them: its title is printed with it.
    ///
    /// A title bar and its buttons are counted. Core knows an element by
    /// its role and what it accepts, and a title bar's button is a button
    /// like any other. A window frame alone holds six on Windows: the
    /// title bar, the system menu and its item, and three buttons. So the
    /// default of `screenshot.few_elements`, 10, is a frame with fewer
    /// than four things inside it.
    pub fn usable(&self) -> usize {
        let said = |text: &str| !text.trim().is_empty();
        self.elements()
            .iter()
            .filter(|element| element.depth > 0)
            .filter(|element| {
                element.capabilities.any()
                    || said(&element.name)
                    || element.value.as_deref().is_some_and(said)
            })
            .count()
    }

    /// Whether a picture of the window could show what this snapshot leaves
    /// out: it has a field for a password or for a payment card, whose text
    /// is dropped here (see `Element::read`), or some of the window is known
    /// not to have been read, so that such a field may be there. A window it
    /// owns counts as well.
    pub fn keeps_back(&self) -> bool {
        self.elements().iter().any(|element| {
            let state = element.state;
            let not_all = state.page_unread || state.page_withheld || state.elements_unread;
            not_all || secret_field(element).is_some()
        })
    }

    /// True when the snapshot holds fewer than `few_elements` elements a
    /// caller could act on or read, so that a picture says more. Never
    /// true when `few_elements` is 0.
    pub fn says_too_little(&self, few_elements: usize) -> bool {
        self.usable() < few_elements
    }
}

/// A screenshot as a message carries it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub shot: Screenshot,
    /// The screenshot's PNG file, in base64.
    pub base64: String,
    /// How many of the elements asked for have their number on it.
    pub numbers: usize,
}

impl Picture {
    /// The picture of `captured` whose longer side holds at most
    /// `side_pixels` pixels and whose base64 text holds at most `room`
    /// bytes. One that is longer is made smaller, `SHRINKS` times at most.
    /// When the last is still too long, or a capture's pixels do not fit
    /// its size, it is `io`.
    ///
    /// Each of `numbered` that has a place in it has its number drawn there.
    pub fn fitting(
        captured: &Captured,
        side_pixels: u32,
        room: usize,
        numbered: &[Numbered],
    ) -> Result<Self, Error> {
        let mut side = side_pixels;
        let mut shrinks = 0;
        loop {
            let shot = Screenshot::new(captured.clone(), side)?;
            let (shot, numbers) = shot.with_numbers(numbered);
            let png = shot.to_png();
            let length = text_bytes(png.len());
            if length <= room {
                return Ok(Self {
                    shot,
                    base64: base64(&png),
                    numbers,
                });
            }
            let longer = shot.width.max(shot.height);
            side = longer - longer.div_ceil(4);
            if shrinks == SHRINKS || side == 0 {
                return Err(Error::new(
                    ErrorCode::Io,
                    format!(
                        "a picture of {}x{} pixels is {length} bytes as text, and a message \
                         has room for {room}",
                        shot.width, shot.height
                    ),
                ));
            }
            shrinks += 1;
        }
    }

    /// The fewest bytes the base64 text of a picture holds: that of one
    /// black pixel, which no other picture packs smaller than. `fitting`
    /// gives no picture when the room is less.
    pub fn least() -> usize {
        let pixel = Captured {
            bounds: Bounds {
                x: 0,
                y: 0,
                width: 1,
                height: 1,
            },
            width: 1,
            height: 1,
            rgb: vec![0; 3],
        };
        let shot = Screenshot::new(pixel, 1).expect("one pixel of three bytes fits its size");
        text_bytes(shot.to_png().len())
    }
}

/// How many bytes `bytes` bytes are in base64: four characters for every
/// three bytes, the last ones padded.
const fn text_bytes(bytes: usize) -> usize {
    bytes.div_ceil(3) * 4
}

/// `bytes` in base64 as RFC 4648 writes it: letters, digits, `+` and `/`,
/// padded with `=` to a multiple of four characters.
pub fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::with_capacity(text_bytes(bytes.len()));
    for group in bytes.chunks(3) {
        // The bytes of the group from the top of 24 bits, zeros after them.
        let bits = group
            .iter()
            .fold(0_u32, |bits, byte| bits << 8 | u32::from(*byte))
            << (8 * (3 - group.len()));
        for place in 0..4 {
            text.push(if place <= group.len() {
                char::from(ALPHABET[(bits >> (18 - 6 * place)) as usize & 63])
            } else {
                '='
            });
        }
    }
    text
}
