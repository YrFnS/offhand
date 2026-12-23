//! The core font a question is drawn in, and what it can draw.
//!
//! The server lists its fonts. The first of `fixed` that has the encoding
//! ISO 10646 (Unicode), preferring a height of 13 pixels, is used for the
//! Basic Multilingual Plane; with none, the built-in `fixed`, which covers
//! Latin-1. Which characters the font has is read from its own metrics:
//! a character the font lacks has all-zero metrics. Arabic is drawn from
//! letters of our own instead (`dialog_arabic`), and is measured here too.

use offhand_core::error::{Error, ErrorCode};
use x11rb::protocol::xproto::{ConnectionExt as _, Font, QueryFontReply};

use crate::dialog_arabic::{self as arabic, ours};
use crate::x11::{Desktop, lost};

pub(crate) struct Face {
    font: QueryFontReply,
    /// Whether the lines are tall enough for Arabic.
    arabic: bool,
}

impl Face {
    /// Opens the font under the id `font` and reads its metrics.
    pub(crate) fn open(own: &Desktop, font: Font) -> Result<Self, Error> {
        let conn = own.conn();
        let listed = conn
            .list_fonts(200, b"-*-fixed-medium-r-*-*-*-*-*-*-c-*-iso10646-1")
            .map_err(lost)?
            .reply()
            .map_err(lost)?;
        let names: Vec<&[u8]> = listed.names.iter().map(|one| one.name.as_slice()).collect();
        let chosen = names
            .iter()
            .find(|name| String::from_utf8_lossy(name).contains("-13-"))
            .or_else(|| names.first())
            .map_or(b"fixed".as_slice(), |name| *name);
        let asked = conn.open_font(font, chosen).map_err(lost)?;
        let opened = asked.check().map_err(lost);
        if opened.is_err() {
            conn.open_font(font, b"fixed")
                .map_err(lost)?
                .check()
                .map_err(|error| {
                    Error::new(
                        ErrorCode::Unsupported,
                        format!("the X server has no core font to draw the question in: {error}"),
                    )
                })?;
        }
        let metrics = conn.query_font(font).map_err(lost)?.reply().map_err(lost)?;
        Ok(Self {
            font: metrics,
            arabic: false,
        })
    }

    /// Makes every line tall enough for Arabic if one of `lines` holds any.
    pub(crate) fn make_room(&mut self, lines: &[Vec<u16>]) {
        self.arabic = lines.iter().flatten().any(|unit| ours(*unit));
    }

    /// The glyph of `ch`, as the font's table: None where the font has
    /// none.
    fn glyph(&self, ch: u16) -> Option<Option<&x11rb::protocol::xproto::Charinfo>> {
        let font = &self.font;
        let (high, low) = ((ch >> 8) as u8, ch as u8);
        let single = font.min_byte1 == 0 && font.max_byte1 == 0;
        let (high, low) = if single {
            (0, ch)
        } else {
            (u16::from(high), u16::from(low))
        };
        let rows = (font.min_byte1, font.max_byte1);
        if !single && !(u16::from(rows.0)..=u16::from(rows.1)).contains(&high) {
            return None;
        }
        let first = font.min_char_or_byte2;
        if !(first..=font.max_char_or_byte2).contains(&low) {
            return None;
        }
        if font.char_infos.is_empty() {
            // Every glyph has the one set of metrics.
            return Some(None);
        }
        let columns = usize::from(font.max_char_or_byte2 - first) + 1;
        let row = if single {
            0
        } else {
            usize::from(high - u16::from(rows.0))
        };
        let at = row * columns + usize::from(low - first);
        font.char_infos.get(at).map(Some)
    }

    /// Whether the font has a glyph for `ch`.
    pub(crate) fn covers(&self, ch: char) -> bool {
        let Ok(code) = u16::try_from(u32::from(ch)) else {
            return false;
        };
        match self.glyph(code) {
            None => false,
            Some(None) => true,
            Some(Some(info)) => {
                info.character_width != 0
                    || info.ascent != 0
                    || info.descent != 0
                    || info.left_side_bearing != 0
                    || info.right_side_bearing != 0
            }
        }
    }

    /// How far the pen moves after the glyph of `unit`.
    pub(crate) fn width(&self, unit: u16) -> i32 {
        if ours(unit) {
            return arabic::width(unit);
        }
        let width = match self.glyph(unit) {
            Some(Some(info)) => info.character_width,
            Some(None) | None => self.font.max_bounds.character_width,
        };
        i32::from(width)
    }

    /// The widest a glyph is.
    pub(crate) fn cell(&self) -> i32 {
        i32::from(self.font.max_bounds.character_width).max(1)
    }

    pub(crate) fn ascent(&self) -> i32 {
        let least = if self.arabic { arabic::ASCENT } else { 0 };
        i32::from(self.font.font_ascent).max(least)
    }

    pub(crate) fn descent(&self) -> i32 {
        let least = if self.arabic { arabic::DESCENT } else { 0 };
        i32::from(self.font.font_descent).max(least)
    }

    /// The distance between two lines.
    pub(crate) fn height(&self) -> i32 {
        self.ascent() + self.descent() + 3
    }
}
