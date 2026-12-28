//! The question's window: how it is made, shown above the other windows
//! and kept there. Where its parts go is `place`, what the pointer did in
//! it `pointer`, and what it does with a message `serve`.
//!
//! The text and the two buttons are text controls of Windows, which draw
//! themselves, wrap a long line and let a screen reader read them. They
//! take no click: one on them goes to the window they are in, whose
//! procedure answers nothing either (see `dialog` for who may answer).

use std::ffi::c_void;

use windows::Win32::Foundation::{
    ERROR_CLASS_ALREADY_EXISTS, HINSTANCE, HWND, LPARAM, RECT, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    COLOR_3DFACE, CreateFontIndirectW, DT_CALCRECT, DT_EDITCONTROL, DT_EXPANDTABS, DT_NOPREFIX,
    DT_SINGLELINE, DT_WORDBREAK, DeleteObject, DrawTextW, GetDC, GetMonitorInfoW, GetSysColorBrush,
    HFONT, MONITOR_DEFAULTTONULL, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromWindow,
    ReleaseDC, SelectObject,
};
use windows::Win32::System::Diagnostics::Debug::MessageBeep;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForWindow, SystemParametersInfoForDpi};
use windows::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRectEx, CreateWindowExW, DestroyWindow, GWL_EXSTYLE, GetForegroundWindow,
    GetWindowLongW, GetWindowRect, HMENU, HWND_TOPMOST, IDCANCEL, IDOK, IsIconic, MB_ICONWARNING,
    NONCLIENTMETRICSW, RegisterClassExW, SPI_GETNONCLIENTMETRICS, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SWP_SHOWWINDOW, SendMessageW, SetWindowPos, WINDOW_EX_STYLE, WINDOW_STYLE,
    WM_SETFONT, WNDCLASSEXW, WS_BORDER, WS_CHILD, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE,
};
use windows::core::{HSTRING, PCWSTR, w};

use super::TITLE;
use super::place::{laid, widest};
use super::serve::{guard, serve};
use crate::window_list;

/// The class of the question's window, registered once for the process.
/// `window_list::asks` knows a question by it.
pub(crate) const CLASS: PCWSTR = w!("offhand question");

/// What the buttons say. Neither has an access key, and no key answers.
const YES: PCWSTR = w!("OK");
const NO: PCWSTR = w!("Cancel");

/// Styles of a text control (winuser.h), whose bindings sit behind a
/// feature this crate does not turn on: text in the middle, across and
/// down; `&` shown as it is; and lines broken as an edit control breaks
/// them, inside a word that is longer than a line.
const SS_CENTER: u32 = 0x1;
const SS_NOPREFIX: u32 = 0x80;
const SS_CENTERIMAGE: u32 = 0x200;
const SS_EDITCONTROL: u32 = 0x2000;

/// A thin frame and no title bar: nothing to drag, and nothing that takes
/// a click for itself.
const STYLE: WINDOW_STYLE = WINDOW_STYLE(WS_POPUP.0 | WS_BORDER.0);

/// Above every window that is not; never activated, so never the window in
/// front or the one with the keyboard; and in no task switcher.
pub(crate) const EX_STYLE: WINDOW_EX_STYLE =
    WINDOW_EX_STYLE(WS_EX_TOPMOST.0 | WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0);

/// Registers the window's class, unless this process has.
pub(crate) fn class() -> windows::core::Result<HINSTANCE> {
    // SAFETY: no name asks for the module this process was started from,
    // which is loaded for as long as the process runs.
    let instance: HINSTANCE = unsafe { GetModuleHandleW(None) }?.into();
    let class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(serve),
        hInstance: instance,
        // SAFETY: the brush is the system's own, which nothing frees.
        hbrBackground: unsafe { GetSysColorBrush(COLOR_3DFACE) },
        lpszClassName: CLASS,
        ..WNDCLASSEXW::default()
    };
    // SAFETY: the pointer is to `class`, whose strings are constants.
    if unsafe { RegisterClassExW(&raw const class) } == 0 {
        // An earlier question of this process registered it.
        let error = windows::core::Error::from_thread();
        if error.code() != ERROR_CLASS_ALREADY_EXISTS.to_hresult() {
            return Err(error);
        }
    }
    Ok(instance)
}

/// A question on the screen. Dropping it takes it away.
pub(super) struct Shown {
    pub(super) window: HWND,
    /// The two buttons, which are text and take no click themselves.
    pub(super) yes: HWND,
    pub(super) no: HWND,
    font: HFONT,
    /// Where on the screen it was shown, and how large.
    place: RECT,
}

impl Drop for Shown {
    fn drop(&mut self) {
        // SAFETY: the window was made by this thread and goes once, here,
        // with its controls; the call fails, and does nothing, for one that
        // is gone already. The font is this question's own.
        unsafe {
            _ = DestroyWindow(self.window);
            _ = DeleteObject(self.font.into());
        }
    }
}

fn os(error: &windows::core::Error) -> String {
    format!("Windows could not show the question: {}", error.message())
}

impl Shown {
    /// Makes the window for `text` and shows it above every other, on the
    /// display of the window in front and without taking its place. It
    /// says why when the question is not on the screen.
    pub(super) fn show(text: &str) -> Result<Self, String> {
        let instance = class().map_err(|error| os(&error))?;
        // SAFETY: the first call takes no argument and the second a handle
        // by value; with no window in front it is the main display.
        let display = unsafe { MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY) };
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..MONITORINFO::default()
        };
        // SAFETY: the pointer is to `info`, whose first field holds its size.
        if !unsafe { GetMonitorInfoW(display, &raw mut info) }.as_bool() {
            return Err("Windows did not say where the display is, so nobody was asked".to_owned());
        }
        let work = info.rcWork;
        // SAFETY: the class is registered and both strings end in a zero
        // and outlive the call; the window has no parent and no menu. It
        // is made hidden and of no size, on that display.
        let made = unsafe {
            CreateWindowExW(
                EX_STYLE,
                CLASS,
                &HSTRING::from(TITLE),
                STYLE,
                work.left,
                work.top,
                0,
                0,
                None,
                None,
                Some(instance),
                None,
            )
        };
        let window = made.map_err(|error| os(&error))?;
        // From here on dropping `shown` destroys the window.
        let mut shown = Self {
            window,
            yes: HWND::default(),
            no: HWND::default(),
            font: HFONT::default(),
            place: RECT::default(),
        };
        // The font Windows writes its own messages in, as large as the
        // person set it, for the scale of that display.
        let mut metrics = NONCLIENTMETRICSW {
            cbSize: size_of::<NONCLIENTMETRICSW>() as u32,
            ..NONCLIENTMETRICSW::default()
        };
        // SAFETY: the pointer and the size are those of `metrics`, which
        // the second call fills and the third reads.
        shown.font = unsafe {
            let (dpi, size) = (GetDpiForWindow(window), metrics.cbSize);
            let filled = Some((&raw mut metrics).cast::<c_void>());
            SystemParametersInfoForDpi(SPI_GETNONCLIENTMETRICS.0, size, filled, 0, dpi)
                .map_err(|error| os(&error))?;
            CreateFontIndirectW(&raw const metrics.lfMessageFont)
        };
        if shown.font.is_invalid() {
            return Err("Windows gave no font to write the question in".to_owned());
        }

        // What the window's frame takes, around what it draws in.
        let mut frame = RECT::default();
        // SAFETY: the pointer is to `frame`, which the call changes.
        unsafe { AdjustWindowRectEx(&raw mut frame, STYLE, false, EX_STYLE) }
            .map_err(|error| os(&error))?;
        let frame = (frame.right - frame.left, frame.bottom - frame.top);
        let room = (
            work.right - work.left - frame.0,
            work.bottom - work.top - frame.1,
        );
        let Some((line, text_size)) = measure(window, shown.font, text, room.0) else {
            return Err(
                "Windows did not say how large the question is, so nobody was asked".to_owned(),
            );
        };
        let Some(laid) = laid(text_size, line, room) else {
            return Err(
                "the question does not fit this display whole, and one that is cut is not asked"
                    .to_owned(),
            );
        };
        let child = |text: PCWSTR, style: u32, id: i32, [x, y, across, down]: [i32; 4]| {
            let style = WS_CHILD | WS_VISIBLE | WINDOW_STYLE(style);
            let id = (id != 0).then_some(HMENU(id as isize as *mut c_void));
            // SAFETY: the class is Windows' own, the text ends in a zero and
            // outlives the call, and the parent is this thread's window.
            // The second call gives the control the font above, which
            // outlives it. After that it is handed no message that could
            // change it (`serve`).
            unsafe {
                let made = CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    w!("STATIC"),
                    text,
                    style,
                    x,
                    y,
                    across,
                    down,
                    Some(window),
                    id,
                    Some(instance),
                    None,
                )?;
                let font = WPARAM(shown.font.0 as usize);
                SendMessageW(made, WM_SETFONT, Some(font), Some(LPARAM(0)));
                if !guard(made) {
                    return Err(windows::core::Error::from_thread());
                }
                windows::core::Result::Ok(made)
            }
        };
        let button = SS_CENTER | SS_CENTERIMAGE | SS_NOPREFIX | WS_BORDER.0;
        let whole = HSTRING::from(text);
        let made = child(
            PCWSTR(whole.as_ptr()),
            SS_NOPREFIX | SS_EDITCONTROL,
            0,
            laid.text,
        )
        .and_then(|_| {
            Ok((
                child(YES, button, IDOK.0, laid.yes)?,
                child(NO, button, IDCANCEL.0, laid.no)?,
            ))
        });
        (shown.yes, shown.no) = made.map_err(|error| os(&error))?;

        let (across, down) = (laid.size.0 + frame.0, laid.size.1 + frame.1);
        let x = work.left + (work.right - work.left - across) / 2;
        let y = work.top + (work.bottom - work.top - down) / 3;
        let flags = SWP_NOACTIVATE | SWP_SHOWWINDOW;
        // SAFETY: the window is this thread's own. The call moves and shows
        // it above the others and, by its flag, does not activate it.
        unsafe { SetWindowPos(window, Some(HWND_TOPMOST), x, y, across, down, flags) }
            .map_err(|error| os(&error))?;
        shown.place = RECT {
            left: x,
            top: y,
            right: x + across,
            bottom: y + down,
        };
        if !shown.stays() {
            return Err(
                "Windows did not show the question above the other windows, so nobody was asked"
                    .to_owned(),
            );
        }
        // The sound of a warning, since nothing else says a question came.
        // SAFETY: the call takes a number and no pointer.
        _ = unsafe { MessageBeep(MB_ICONWARNING) };
        Ok(shown)
    }

    /// Whether the question is on the screen for the person to see: not
    /// hidden, not minimised, on a display, and marked as above the others.
    fn seen(&self) -> bool {
        // SAFETY: each call takes the handle by value and only looks.
        let (minimised, style, on) = unsafe {
            (
                IsIconic(self.window).as_bool(),
                GetWindowLongW(self.window, GWL_EXSTYLE) as u32,
                MonitorFromWindow(self.window, MONITOR_DEFAULTTONULL),
            )
        };
        let above = style & WS_EX_TOPMOST.0 != 0;
        window_list::shown(self.window) && !minimised && above && !on.is_invalid()
    }

    /// Whether the window is gone: something closed it.
    pub(super) fn gone(&self) -> bool {
        !window_list::exists(self.window)
    }

    /// Puts the window back above every other, without activating it, and
    /// says whether it is still on the screen as it was shown: to be seen,
    /// with both buttons, and where and as large as it was put.
    pub(super) fn stays(&self) -> bool {
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW;
        let mut now = RECT::default();
        // SAFETY: the window is this thread's own; the first call fails,
        // and does nothing, for one that is gone. The pointer is to `now`,
        // which the second call fills.
        let placed = unsafe {
            _ = SetWindowPos(self.window, Some(HWND_TOPMOST), 0, 0, 0, 0, flags);
            GetWindowRect(self.window, &raw mut now).is_ok()
        };
        let buttons = window_list::shown(self.yes) && window_list::shown(self.no);
        placed && now == self.place && buttons && self.seen()
    }
}

/// The height of one line in `font`, and the size `text` takes when no
/// line is wider than `widest` allows or than `room`. None when Windows
/// does not say: a size made up would show a question nobody can read.
pub(super) fn measure(
    window: HWND,
    font: HFONT,
    text: &str,
    room: i32,
) -> Option<(i32, (i32, i32))> {
    let mut letters: Vec<u16> = text.encode_utf16().collect();
    if letters.is_empty() {
        // The call that measures crashed on a text of no letters.
        letters.push(u16::from(b' '));
    }
    let (mut one, mut all) = (RECT::default(), RECT::default());
    // SAFETY: the context is the window's own and given back below; each
    // pointer is to a local the call fills, and each text is a slice the
    // call only reads.
    unsafe {
        let dc = GetDC(Some(window));
        if dc.is_invalid() {
            return None;
        }
        let before = SelectObject(dc, font.into());
        let format = DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX;
        let mut said = DrawTextW(dc, &mut [u16::from(b'X')], &raw mut one, format) != 0;
        let line = one.bottom;
        all.right = widest(line).min(room - 2 * line).max(line);
        let across = all.right;
        // As the text control draws it.
        let format = DT_CALCRECT | DT_WORDBREAK | DT_EDITCONTROL | DT_EXPANDTABS | DT_NOPREFIX;
        said &= DrawTextW(dc, &mut letters, &raw mut all, format) != 0;
        SelectObject(dc, before);
        ReleaseDC(Some(window), dc);
        // Half a line more: a control that lacks a pixel leaves its last
        // line out.
        let size = (across.max(all.right), all.bottom.max(line) + line / 2);
        (said && !before.is_invalid() && line > 0).then_some((line, size))
    }
}
