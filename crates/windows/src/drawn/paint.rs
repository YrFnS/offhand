//! How the window of a drawing paints itself.

use std::cell::RefCell;

use offhand_core::perception::Bounds;
use offhand_core::platform::WIDEST;
use offhand_core::text::visible;
use windows::Win32::Foundation::{COLORREF, HWND, RECT, SIZE};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateFontW, CreateSolidBrush,
    DEFAULT_CHARSET, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DeleteObject, DrawTextW, EndPaint,
    FW_NORMAL, FillRect, GetDC, GetTextExtentPoint32W, HDC, HFONT, OUT_DEFAULT_PRECIS, PAINTSTRUCT,
    ReleaseDC, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::core::w;

use super::shape::{Laid, Line};

/// The height of a label and of its letters, and the space beside its text, on
/// a display at 100 percent.
const HEIGHT: u32 = 24;
const LETTERS: u32 = 15;
const PAD: u32 = 8;

thread_local! {
    /// What the window of this thread paints, each layer over those before
    /// it, and the point of the screen its upper left corner is at.
    static NOW: RefCell<(Vec<Laid>, (i32, i32))> = const { RefCell::new((Vec::new(), (0, 0))) };
}

/// Sets what is painted from now on.
pub(super) fn next(layers: Vec<Laid>, from: (i32, i32)) {
    NOW.set((layers, from));
}

/// A line of text as it is written, and how large.
pub(super) struct Text {
    pub(super) units: Vec<u16>,
    percent: u32,
}

impl Text {
    /// `text` as one line: what could end the line, reorder it or hide in it
    /// is written as its escape, whoever wrote the text.
    pub(super) fn new(text: &str, percent: u32) -> Self {
        Self {
            units: visible(text).encode_utf16().collect(),
            percent,
        }
    }

    /// How wide its label is when its letters measure `across` pixels: what
    /// is wider than `WIDEST` is cut there.
    pub(super) const fn wide(&self, across: u32) -> u32 {
        let most = self.scaled(WIDEST);
        let across = if across < most { across } else { most };
        across + 2 * self.scaled(PAD)
    }

    const fn scaled(&self, pixels: u32) -> u32 {
        pixels * self.percent / 100
    }

    /// The font it is written in, for the caller to delete.
    fn font(&self) -> HFONT {
        let height = -(self.scaled(LETTERS) as i32);
        // SAFETY: the call takes numbers and a string that is a constant.
        unsafe {
            CreateFontW(
                height,
                0,
                0,
                0,
                FW_NORMAL.0 as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                0,
                w!("Segoe UI"),
            )
        }
    }
}

/// How large the label of `text` is, in pixels.
pub(super) fn size(window: HWND, text: &Text) -> (u32, u32) {
    let (mut size, font) = (SIZE::default(), text.font());
    // SAFETY: the context is released and the font deleted here, once each,
    // after the context has its own font back; `size` outlives the calls.
    unsafe {
        let dc = GetDC(Some(window));
        let before = SelectObject(dc, font.into());
        _ = GetTextExtentPoint32W(dc, &text.units, &raw mut size);
        SelectObject(dc, before);
        ReleaseDC(Some(window), dc);
        _ = DeleteObject(font.into());
    }
    let across = u32::try_from(size.cx).unwrap_or(0);
    (text.wide(across), text.scaled(HEIGHT))
}

fn fill(dc: HDC, place: &RECT, [red, green, blue]: [u8; 3]) {
    let colour = u32::from_le_bytes([red, green, blue, 0]);
    // SAFETY: the brush is made here and deleted here, once.
    unsafe {
        let brush = CreateSolidBrush(COLORREF(colour));
        FillRect(dc, place, brush);
        _ = DeleteObject(brush.into());
    }
}

/// Paints what `next` was given last.
pub(super) fn paint(window: HWND) {
    let mut paint = PAINTSTRUCT::default();
    // SAFETY: the window is the one Windows asked this thread to paint, and
    // `paint` outlives the call.
    let dc = unsafe { BeginPaint(window, &raw mut paint) };
    NOW.with_borrow(|(layers, (x, y))| {
        let inside = |place: Bounds| RECT {
            left: place.x - x,
            top: place.y - y,
            right: place.x.saturating_add_unsigned(place.width) - x,
            bottom: place.y.saturating_add_unsigned(place.height) - y,
        };
        // A layer at a time, so no text of one lies over a part of the next.
        for laid in layers {
            for (part, colour) in &laid.parts {
                fill(dc, &inside(*part), *colour);
            }
            for line in &laid.lines {
                write(dc, line, inside(line.place));
            }
        }
    });
    // SAFETY: it ends the painting that began above.
    _ = unsafe { EndPaint(window, &raw const paint) };
}

/// Paints the label `line` at `place` of the window.
fn write(dc: HDC, line: &Line, mut place: RECT) {
    fill(dc, &place, line.ground);
    // The text ends where the label does, less the space beside it.
    let pad = line.text.scaled(PAD) as i32;
    (place.left, place.right) = (place.left + pad, place.right - pad);
    let (mut units, font) = (line.text.units.clone(), line.text.font());
    // SAFETY: the context is the one being painted in, the pointers are to
    // locals, and the font is deleted once, after the context has its own back.
    unsafe {
        let before = SelectObject(dc, font.into());
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, COLORREF(0x00FF_FFFF));
        let format = DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX;
        DrawTextW(dc, &mut units, &raw mut place, format);
        SelectObject(dc, before);
        _ = DeleteObject(font.into());
    }
}
