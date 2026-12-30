//! The case of `drive_lines.rs` over a closed list (the sixth item of issue
//! 214): does the real wheel there change what the list holds?
//!
//! "Choice" is a closed list of four options that tells each one it comes to
//! hold. First a `scroll` line is run over it, which a session is meant to
//! refuse: on a desktop of offhand's own each posted notch chose the next
//! option with no press on it (`own_mouse_whole.rs`). Whether the real wheel
//! does that had not been measured, and no line of offhand turns it there. So
//! the test then posts one notch itself, with `SendInput` and without
//! offhand's mark: once while another control has the keyboard and once while
//! the list has it. It does so only while its window is in front and the
//! pointer, which a `move` line took there, is on the list. Each line says
//! what the list read before and after and what the window told. Nothing is
//! held of them.

use std::thread::sleep;
use std::time::Duration;

use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_WHEEL, MOUSEINPUT, SendInput,
};
use windows::Win32::UI::WindowsAndMessaging::WHEEL_DELTA;

use super::common::front;
use super::{Desk, pointer, written};

/// The `scroll` line over the closed list, and then the two notches.
pub fn closed(desk: &mut Desk) {
    let case = "the wheel over a closed list";
    if let Some(mut session) = desk.begin(case) {
        let (was, before) = (desk.value("Choice"), desk.told().len());
        let look = desk.look(&mut session);
        let lines = format!("scroll {} down", look.id("Choice"));
        let ran = desk.runs(&mut session, &look, case, &lines);
        let said = if ran { "RAN" } else { "MEASURED" };
        let told = desk.since(before);
        println!(
            "{said}: {case}: after `{lines}` the list read {was:?} and reads {:?}; the window \
             told {told}",
            desk.value("Choice")
        );
    }
    for keyboard in [false, true] {
        notch(desk, keyboard);
    }
}

/// One notch of the real wheel, down, over the closed list, which `keyboard`
/// says has the keyboard or has not.
fn notch(desk: &mut Desk, keyboard: bool) {
    let has = if keyboard { "has" } else { "does not have" };
    let case = &format!("a notch of the real wheel over a closed list that {has} the keyboard");
    let Some(mut session) = desk.begin(case) else {
        return;
    };
    let look = desk.look(&mut session);
    let list = look.id("Choice");
    let takes = if keyboard { "Choice" } else { "Typed" };
    let lines = format!("focus {}\nmove {list}", look.id(takes));
    if !desk.runs(&mut session, &look, case, &lines) {
        return;
    }
    drop(session);
    let (was, before) = (desk.value("Choice"), desk.told().len());
    let on = look.element("Choice").bounds;
    let at = pointer();
    let there = at.zip(on).is_some_and(|((x, y), on)| on.holds(x, y));
    if !there || front(&mut desk.platform) != Some(desk.window) {
        println!(
            "NOT VERIFIED: {case}: after `{}` the pointer is at {at:?} and the list at {on:?}, \
             or the window is not in front, so no notch was posted",
            written(&lines)
        );
        return;
    }
    let mi = MOUSEINPUT {
        mouseData: WHEEL_DELTA.wrapping_neg(),
        dwFlags: MOUSEEVENTF_WHEEL,
        ..Default::default()
    };
    let turn = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 { mi },
    };
    // SAFETY: the slice holds one whole `INPUT`, whose type matches the union
    // field it filled, and the size is that of one.
    let taken = unsafe { SendInput(&[turn], size_of::<INPUT>() as i32) };
    // The list has taken a notch that changes it within a moment.
    sleep(Duration::from_millis(200));
    let told = desk.since(before);
    println!(
        "MEASURED: {case}: Windows took {taken} of 1 notch down that the test posted, by no \
         line of offhand; the list read {was:?} and reads {:?}; the window told {told}",
        desk.value("Choice")
    );
}
