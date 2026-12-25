//! What a WPF window on a desktop of offhand's own takes of typed text: a
//! measurement, which decides whether `type` may reach the controls that WPF
//! draws. Ignored by default; run by hand with
//! `cargo test -p offhand-windows --test own_wpf_typing -- --ignored --nocapture`.
//!
//! offhand refuses text for such a control, and the test holds that it says
//! so. Then it does by itself what `post::drawn` does for a web page, which no
//! run has shown for WPF: it asks the field to take the keyboard inside its
//! window, reads whether it has it, and posts a character and a key to that
//! window. Lines that start `MEASURED` say what the field held then, and what
//! became of a table's cell that was `set`. Read them, since no outcome fails
//! the test: with the field asked holding `ab` and the other nothing, in every
//! run, `WPF` can go on the list `SHOWN` there.
//!
//! Nothing of it comes to the person's desktop.

#![cfg(windows)]

#[allow(dead_code)]
mod own_browser_edge;
#[allow(dead_code)]
mod own_desk;
mod own_wpf;

use std::thread::sleep;
use std::time::Duration;

use offhand_core::error::ErrorCode;
use offhand_core::perception::Role;
use offhand_core::platform::{ElementAction, Platform, Posted, RawElement, WindowHandle};
use offhand_windows::WindowsPlatform;
use own_browser_edge::Job;
use own_desk::{all, in_front, same_front};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{
    CUIAutomation8, IUIAutomation, IUIAutomationElement, IUIAutomationLegacyIAccessiblePattern,
    SELFLAG_TAKEFOCUS, TreeScope_Descendants, UIA_LegacyIAccessiblePatternId, UIA_NamePropertyId,
};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CHAR, WM_KEYDOWN, WM_KEYUP};
use windows::core::{BSTR, Result};

/// Two fields, and a table with one cell that can be written.
const SCRIPT: &str = "foreach ($name in 'First', 'Second') { \
        $field = New-Object Windows.Controls.TextBox; \
        [Windows.Automation.AutomationProperties]::SetName($field, $name); \
        [void]$panel.Children.Add($field) }; \
    $rows = New-Object Data.DataTable; [void]$rows.Columns.Add('Fruit'); \
    [void]$rows.Rows.Add('Apples'); \
    $table = New-Object Windows.Controls.DataGrid -Property @{ Height=100; \
        ItemsSource=$rows.DefaultView }; \
    [void]$panel.Children.Add($table)";

/// Asks the field called `name` of `window` for the keyboard of its window, and
/// says whether it read as having it within half a second.
fn asked(automation: &IUIAutomation, window: HWND, name: &str) -> Result<bool> {
    let field = || -> Result<IUIAutomationElement> {
        // SAFETY: `automation` and what it returns are live COM objects, and
        // the handle and the variant go by value and by reference to a local.
        unsafe {
            let root = automation.ElementFromHandle(window)?;
            let name = VARIANT::from(BSTR::from(name));
            let is = automation.CreatePropertyCondition(UIA_NamePropertyId, &name)?;
            root.FindFirst(TreeScope_Descendants, &is)
        }
    };
    let field = field()?;
    // SAFETY: `field` and the pattern are live COM objects.
    unsafe {
        let legacy: IUIAutomationLegacyIAccessiblePattern =
            field.GetCurrentPatternAs(UIA_LegacyIAccessiblePatternId)?;
        legacy.Select(SELFLAG_TAKEFOCUS as i32)?;
        for _ in 0..50 {
            if field.CurrentHasKeyboardFocus()?.as_bool() {
                return Ok(true);
            }
            sleep(Duration::from_millis(10));
        }
    }
    Ok(false)
}

/// Posts the character `a` and a press of the key B to `window`.
fn typed(window: HWND) -> Result<()> {
    for (message, w, l) in [
        (WM_CHAR, 0x61, 1),
        (WM_KEYDOWN, 0x42, 0x0030_0001),
        (WM_KEYUP, 0x42, 0xC030_0001_u32 as i32 as isize),
    ] {
        // SAFETY: the call takes its arguments by value.
        unsafe { PostMessageW(Some(window), message, WPARAM(w), LPARAM(l)) }?;
    }
    sleep(Duration::from_millis(500));
    Ok(())
}

fn values(platform: &mut WindowsPlatform, window: WindowHandle) -> Vec<(String, Option<String>)> {
    let read = platform.snapshot(window).expect("the window is read");
    let fields = all(&read).into_iter();
    let fields = fields.filter(|e| ["First", "Second"].contains(&e.name.as_str()));
    fields.map(|e| (e.name.clone(), e.value.clone())).collect()
}

fn cell(read: &RawElement) -> Option<RawElement> {
    let holds = |e: &&RawElement| e.capabilities.set_value && e.value.as_deref() == Some("Apples");
    all(read).into_iter().find(holds).cloned()
}

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it; read what it prints"]
fn what_a_wpf_window_takes_of_typed_text_and_of_a_cell_that_is_set() {
    let front = in_front();
    let mut platform = WindowsPlatform::on_own_desktop(Duration::from_secs(5))
        .expect("Windows makes a desktop and UI Automation starts");
    let job = Job::new();
    let window = own_wpf::show(&mut platform, &job, SCRIPT);
    let read = platform.snapshot(window).expect("the window is read");
    let field = all(&read)
        .into_iter()
        .find(|e| e.role == Role::TextField && e.name == "First")
        .expect("the window has the field")
        .handle;
    let text = "x".to_owned();
    let refused = platform.post(window, &Posted::Text { to: field, text });
    let refused = refused.expect_err("nothing shows that it arrives");
    assert_eq!(refused.code, ErrorCode::Unsupported);
    assert!(refused.message.contains("WPF"), "{refused}");

    // SAFETY: the class id is a valid GUID, and the platform has started COM
    // on this thread.
    let automation: IUIAutomation =
        unsafe { CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER) }
            .expect("UI Automation starts");
    let hwnd = HWND(window.0 as usize as *mut _);
    for name in ["First", "Second", "First"] {
        let has = asked(&automation, hwnd, name);
        let posted = typed(hwnd);
        let now = values(&mut platform, window);
        println!("MEASURED: asked {name}, which had the keyboard: {has:?}; {posted:?}; {now:?}");
    }

    let read = platform.snapshot(window).expect("the window is read");
    match cell(&read) {
        None => println!("MEASURED: no cell of the table lists `set`"),
        Some(cell) => {
            let pears = ElementAction::SetValue("Pears".to_owned());
            let set = platform.act(cell.handle, &pears);
            sleep(Duration::from_millis(500));
            let now = platform.element(cell.handle).map(|cell| cell.value);
            println!(
                "MEASURED: {:?} {:?}: set {set:?}, and it holds {now:?}",
                cell.role, cell.name
            );
        }
    }
    drop(job);
    same_front(front);
}
