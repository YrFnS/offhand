//! Case 6 of `drive_lines.rs`: a `type` line while a second keyboard layout
//! is the one of the window.
//!
//! A layout that is loaded already is used, or else the German one is loaded,
//! and unloaded again when the test ends. The window's thread is asked to
//! change to it, as the language bar asks, and to change back after the line.

use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};

use offhand_core::platform::Platform;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ACTIVATE_KEYBOARD_LAYOUT_FLAGS, GetKeyboardLayout, GetKeyboardLayoutList, HKL,
    LoadKeyboardLayoutW, UnloadKeyboardLayout,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowThreadProcessId, PostMessageW, WM_INPUTLANGCHANGEREQUEST,
};
use windows::core::w;

use super::common::{all, wait_for};
use super::{Desk, written};

/// What the line types: on the German layout the keys of y and z change
/// places, and the hyphen is on another key.
const TEXT: &str = "Lazy-yz";

/// The keyboard layout the test loaded, if it did, unloaded when the test
/// ends. It is made before the window, and so dropped after it: Windows
/// unloads no layout that a thread still has.
pub struct Loaded(pub Option<HKL>);

impl Drop for Loaded {
    fn drop(&mut self) {
        let Some(layout) = self.0 else { return };
        // SAFETY: the call takes a handle by value, which Windows gave.
        if let Err(error) = unsafe { UnloadKeyboardLayout(layout) } {
            println!("NOT VERIFIED: the keyboard layout the test loaded is still loaded: {error}");
        }
    }
}

impl Desk {
    /// What the field called `name` holds.
    pub(super) fn value(&mut self, name: &str) -> Option<String> {
        let root = self.platform.snapshot(self.window).ok()?;
        let field = all(&root)
            .into_iter()
            .find(|element| element.name == name)?;
        field.value.clone()
    }

    /// Types `TEXT` into the field "Typed", with the layout as `with` says,
    /// and prints what the field holds then.
    fn typed(&mut self, case: &str, with: &str) {
        let Some(mut session) = self.begin(case) else {
            return;
        };
        let look = self.look(&mut session);
        let lines = format!("focus {}\ntype \"{TEXT}\"", look.id("Typed"));
        if !self.runs(&mut session, &look, case, &lines) {
            return;
        }
        _ = wait_for(|| self.value("Typed").filter(|held| held == TEXT));
        let held = self.value("Typed");
        let line = written(&lines);
        println!("RAN: {case}: `{line}` with {with} -> the field holds {held:?}");
        if held.as_deref() != Some(TEXT) {
            self.failed.push(case.to_owned());
        }
    }
}

/// Has the window's thread change to a second keyboard layout, types there,
/// and has it change back. A layout this loads is put into `loaded`.
pub fn second(desk: &mut Desk, loaded: &mut Loaded) {
    let case = "type with a second keyboard layout";
    let hwnd = HWND(desk.window.0 as usize as *mut c_void);
    // SAFETY: the call takes a handle by value and is given nothing to fill.
    let thread = unsafe { GetWindowThreadProcessId(hwnd, None) };
    // SAFETY: the call takes a number and no pointer.
    let layout = || unsafe { GetKeyboardLayout(thread) };
    let was = layout();
    let mut list = [HKL::default(); 32];
    // SAFETY: the call fills the slice it is given, and says how much of it.
    let count = unsafe { GetKeyboardLayoutList(Some(&mut list)) };
    let listed = list.iter().take(usize::try_from(count).unwrap_or(0));
    let other = listed.copied().find(|other| *other != was).or_else(|| {
        // SAFETY: the name is a string that ends in a zero, and no flag
        // makes the layout that of any thread.
        let german =
            unsafe { LoadKeyboardLayoutW(w!("00000407"), ACTIVATE_KEYBOARD_LAYOUT_FLAGS(0)) };
        loaded.0 = german.ok().filter(|german| *german != was);
        loaded.0
    });
    let Some(other) = other else {
        println!(
            "NOT VERIFIED: {case}: {was:?} is the one keyboard layout that is loaded, and Windows \
             loaded no German one beside it"
        );
        return;
    };
    let change = |to: HKL| {
        let asked = LPARAM(to.0 as isize);
        // SAFETY: the message carries two numbers to the test's own window.
        _ = unsafe { PostMessageW(Some(hwnd), WM_INPUTLANGCHANGEREQUEST, WPARAM(0), asked) };
        wait_for(|| (layout() == to).then_some(())).is_some()
    };
    if !change(other) {
        println!(
            "NOT VERIFIED: {case}: the window's thread has the layout {:?} and was asked to \
             change to {other:?}",
            layout()
        );
        change(was);
        return;
    }
    let with = format!(
        "the layout {other:?} in place of {was:?}, loaded for this: {}",
        loaded.0.is_some()
    );
    let typed = catch_unwind(AssertUnwindSafe(|| desk.typed(case, &with)));
    if !change(was) {
        println!("NOT VERIFIED: {case}: the window's thread did not change back to {was:?}");
    }
    typed.unwrap_or_else(|failed| resume_unwind(failed));
}
