//! What the watch window paints itself: black, with the line at its top
//! that says what it is. What it shows of the agent's own desktop the
//! compositor draws over that (see `look`).

use std::cell::RefCell;

use windows::Win32::Foundation::{COLORREF, HWND, RECT, SIZE};
use windows::Win32::Graphics::Gdi::{
    BLACK_BRUSH, BeginPaint, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateFontW, DEFAULT_CHARSET,
    DT_END_ELLIPSIS, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DeleteObject, DrawTextW, EndPaint,
    FW_NORMAL, FillRect, GetStockObject, GetTextExtentPoint32W, HBRUSH, HDC, OUT_DEFAULT_PRECIS,
    PAINTSTRUCT, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::Win32::UI::WindowsAndMessaging::GetClientRect;
use windows::core::w;

use super::place::Lines;

thread_local! {
    /// What the watch window of this thread says at its top, and the
    /// height of that line in pixels.
    static CAPTION: RefCell<(Lines, u32)> =
        const { RefCell::new(([const { String::new() }; 3], 0)) };
}

/// Sets what the watch window of this thread says at its top from now on,
/// and how high that line is.
pub(super) fn say(caption: (Lines, u32)) {
    CAPTION.set(caption);
}

/// Paints the watch window black with its caption at the top.
pub(super) fn paint(window: HWND) {
    let (said, caption) = CAPTION.with_borrow(Clone::clone);
    let (mut paint, mut all) = (PAINTSTRUCT::default(), RECT::default());
    // SAFETY: the window is the one Windows asked this thread to paint,
    // and each pointer is to a local the call fills or reads. The font is
    // made here and deleted here, after the context has its own back; the
    // black brush is the system's, which nothing deletes.
    unsafe {
        let dc = BeginPaint(window, &raw mut paint);
        _ = GetClientRect(window, &raw mut all);
        FillRect(dc, &raw const all, HBRUSH(GetStockObject(BLACK_BRUSH).0));
        // The size Windows writes its own windows' text in: 9 points.
        let height = -(caption as i32 * 11 / 20);
        let font = CreateFontW(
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
        );
        let before = SelectObject(dc, font.into());
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, COLORREF(0x00FF_FFFF));
        let pad = caption as i32 / 3;
        let mut line = RECT {
            left: pad,
            top: 0,
            right: all.right - pad,
            bottom: caption as i32,
        };
        let mut text = fitting(dc, said, line.right - line.left);
        let format = DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX;
        DrawTextW(dc, &mut text, &raw mut line, format);
        SelectObject(dc, before);
        _ = DeleteObject(font.into());
        _ = EndPaint(window, &raw const paint);
    }
}

/// The first of `lines` that is at most `room` pixels wide in the font of
/// `dc`, and the last when none is.
pub(super) fn fitting(dc: HDC, lines: Lines, room: i32) -> Vec<u16> {
    let [fullest, shorter, last] = lines.map(|line| line.encode_utf16().collect::<Vec<u16>>());
    let fits = |line: &Vec<u16>| {
        let mut size = SIZE::default();
        // SAFETY: the context is the one being painted in, and the pointer
        // is to `size`, which the call fills.
        let measured = unsafe { GetTextExtentPoint32W(dc, line, &raw mut size) };
        measured.as_bool() && size.cx <= room
    };
    [fullest, shorter].into_iter().find(fits).unwrap_or(last)
}
