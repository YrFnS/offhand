//! Which window takes the text and the keys of an element, and their posts.

use std::time::Duration;

use offhand_core::actions::Modifiers;
use offhand_core::error::Error;
use offhand_core::platform::ElementHandle;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::IUIAutomationElement;
use windows::Win32::UI::WindowsAndMessaging::{GA_ROOT, GetAncestor, IsWindowVisible};

use super::to_page::unfolded;
use super::{Message, drawn, held, is_wpf, of_window, queued, receiver, uia, winui, wpf};
use crate::keys_taken;
use crate::tree::TreeReader;

/// How long an app is given to take a text or a key before the next line runs.
const TAKES: Duration = Duration::from_secs(5);

/// How the keys of an element get to it.
enum Way<'a> {
    /// To the window that is the element itself.
    Own(HWND),
    /// To the session's window, which shows the page the element is of, once
    /// the element has the keyboard of that page (`drawn`).
    Page(&'a IUIAutomationElement),
    /// To the session's window, in which WPF draws the element, in parts,
    /// each once the element has the keyboard of that window (`wpf`).
    Wpf(&'a IUIAutomationElement),
    /// To the window inside the session's that takes the keys of what WinUI
    /// draws there, in parts, each once the element has the keyboard (`winui`).
    WinUi(&'a IUIAutomationElement, winui::Taken),
}

/// Posts `messages`, those of a text or of a key, for the element `to` of
/// `window`'s latest snapshot, with `modifiers` held down.
pub(super) fn post(
    reader: &TreeReader,
    window: HWND,
    to: ElementHandle,
    (messages, modifiers): (&[Message], Modifiers),
) -> Result<(), Error> {
    let focus_off = reader.auto_set_focus_off();
    let send = |to: HWND, part: &[Message], hold: &dyn Fn() -> Result<(), Error>| {
        queued(window, to, (part, modifiers), hold)?;
        // An accessibility action after this line would go past what waits.
        _ = keys_taken::posted(to, part.len(), TAKES);
        Ok(())
    };
    match way(reader, window, to)? {
        Way::Own(own) => {
            if is_wpf(own) {
                wpf::window(messages)?;
            }
            send(own, messages, &|| Ok(()))
        }
        Way::Page(element) => send(window, messages, &|| {
            unfolded(window).and_then(|()| drawn::hold(element, focus_off))
        }),
        Way::Wpf(element) => wpf::each(messages, |part| {
            send(window, part, &|| wpf::hold(element, window, focus_off))
        }),
        Way::WinUi(element, (site, kind)) => {
            let app = winui::App {
                enabled: &|| winui::enabled(window),
                take: &|| drawn::hold(element, focus_off),
                has: &|| winui::has(element),
            };
            winui::each(kind, messages, &app, |part, ask| send(site, part, ask))
        }
    }
}

/// The element `to` of `window`'s latest snapshot, and the window it is.
pub(super) fn named(
    reader: &TreeReader,
    window: HWND,
    to: ElementHandle,
) -> Result<(&IUIAutomationElement, HWND), Error> {
    let element = of_window(reader.live(to), window)?;
    // No wait of its own: asked of a busy app, a Win32 field answered at once
    // and a WPF one failed after the usual time, not the longer one.
    // SAFETY: `element` is a live COM object, which is all the call needs.
    let own = unsafe { element.CurrentNativeWindowHandle() }
        .map_err(|failed| uia(failed, "say which window the element is"))?;
    Ok((element, own))
}

/// The way of the keys of the element `to` of `window`'s latest snapshot.
/// Judged before anything is asked of the element.
fn way(reader: &TreeReader, window: HWND, to: ElementHandle) -> Result<Way<'_>, Error> {
    let (element, own) = named(reader, window, to)?;
    if own.is_invalid() {
        if let Some(page) = drawn::page(element)? {
            // The keys go to the session's window, as in every run.
            // SAFETY: a handle that names no window makes the call return null.
            let root = unsafe { GetAncestor(page.host, GA_ROOT) };
            // SAFETY: the call takes the handle by value, whatever it names.
            let on_desktop = unsafe { IsWindowVisible(root) }.as_bool();
            drawn::drawn_there(held(root, window), on_desktop, || page.listed(window))?;
            return Ok(Way::Page(element));
        }
        if wpf::field(element, window)? {
            return Ok(Way::Wpf(element));
        }
        if let Some(taken) = winui::site(element, window)? {
            return Ok(Way::WinUi(element, taken));
        }
    } else {
        winui::own_window(&winui::class(own))?;
    }
    // SAFETY: a handle that names no window makes the call return null.
    let root = unsafe { GetAncestor(own, GA_ROOT) };
    receiver(own, root, window).map(Way::Own)
}
