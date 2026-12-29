//! How the program ends, and what the icon in the notification area asks of
//! the window. The icon is made on Windows only, and never in a test: all it
//! does goes through what is here. Nothing here starts a task.

use std::sync::Arc;

use slint::{CloseRequestResponse, ComponentHandle};

use super::Panel;
use crate::ui::PanelWindow;

impl Panel {
    /// Brings the window in sight: from the icon, and for what went wrong,
    /// which is never told in a window nobody sees.
    pub(super) fn show(&self) {
        if let Some(window) = self.window.upgrade() {
            // One that was out of sight gives its keys to no button: the
            // next key may have been meant for the program that was in front.
            if !window.window().is_visible() || window.window().is_minimized() {
                window.invoke_rest();
            }
            window.window().set_minimized(false);
            _ = window.show();
        }
    }

    /// Stop all of the icon: that of the window. It does not reach a task of
    /// this window that is not in the list, so with a task the window comes
    /// in sight, where the task says how it is and has its own Stop.
    #[cfg(any(windows, test))]
    pub(super) fn stop_all_unseen(self: &Arc<Self>) {
        if self.calls().task.is_some() {
            self.show();
        }
        self.stop_all();
    }

    /// The person asks the program to end. A task of the window is stopped
    /// first, in sight: nobody would see it run, or stop it here. The
    /// program ends when the task has, and not with a Stop that failed.
    pub(super) fn quit(self: &Arc<Self>) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        let mut calls = self.calls();
        if calls.task.is_none() {
            drop(calls);
            return self.leave(&window);
        }
        calls.leaving = true;
        drop(calls);
        self.show();
        self.stop_task();
    }

    /// Ends the program: nothing of it stays in sight.
    pub(super) fn leave(&self, window: &PanelWindow) {
        _ = window.hide();
        if let Some(quit) = &self.calls().tray {
            quit();
        }
    }

    /// The window is asked to close. Behind an icon the program stays, and
    /// a task with it, which the icon's menu still stops. With no icon the
    /// program ends, as the person asked.
    pub(super) fn closing(self: &Arc<Self>) -> CloseRequestResponse {
        let calls = self.calls();
        if calls.tray.is_some() || calls.task.is_none() {
            return CloseRequestResponse::HideWindow;
        }
        drop(calls);
        self.quit();
        CloseRequestResponse::KeepWindowShown
    }
}

/// Makes the icon, which the program then stays behind when its window is
/// closed. It shows once the event loop runs.
#[cfg(windows)]
pub(super) fn make(panel: &Arc<Panel>) -> Result<crate::ui::Tray, slint::PlatformError> {
    let tray = crate::ui::Tray::new()?;
    tray.set_picture(picture());
    let shown = panel.clone();
    tray.on_show_window(move || shown.show());
    let stopping = panel.clone();
    tray.on_stop_all(move || stopping.stop_all_unseen());
    let quitting = panel.clone();
    tray.on_quit(move || quitting.quit());
    // A window that is hidden ends no program whose icon is there.
    panel.calls().tray = Some(Box::new(|| _ = slint::quit_event_loop()));
    Ok(tray)
}

/// The picture of the icon: a blue disc with a white square, the sign of
/// Stop. Drawn here, so that the program needs no picture file and no code
/// that reads one.
#[cfg(windows)]
pub(super) fn picture() -> slint::Image {
    const SIDE: usize = 32;
    const BLUE: [u8; 4] = [0x1f, 0x6f, 0xeb, 0xff];
    const WHITE: [u8; 4] = [0xff; 4];
    let mut pixels = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(SIDE as u32, SIDE as u32);
    let (rows, _) = pixels.make_mut_slice().as_chunks_mut::<SIDE>();
    for (y, row) in rows.iter_mut().enumerate() {
        for (x, pixel) in row.iter_mut().enumerate() {
            // Twice the distance from the middle, which is between pixels.
            let (across, down) = ((2 * x).abs_diff(SIDE - 1), (2 * y).abs_diff(SIDE - 1));
            let [r, g, b, a] = if across.max(down) <= 11 {
                WHITE
            } else if across * across + down * down <= 30 * 30 {
                BLUE
            } else {
                [0; 4]
            };
            *pixel = slint::Rgba8Pixel { r, g, b, a };
        }
    }
    slint::Image::from_rgba8(pixels)
}
