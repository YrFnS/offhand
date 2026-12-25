//! The whole text of one element, read in pieces from an app on a desktop of
//! offhand's own: a document that has its text only in the Text pattern, a
//! field, and a password field, which is never read. Ignored by default; run
//! by hand with
//! `cargo test -p offhand-windows --test own_whole_text -- --ignored --nocapture`.
//!
//! The app is a WPF window (`own_wpf`). Nothing of it comes to the person's
//! desktop, and the test only reads.

#![cfg(windows)]

#[allow(dead_code)]
mod own_browser_edge;
#[allow(dead_code)]
mod own_desk;
mod own_wpf;

use std::time::Duration;

use offhand_core::config::Limits;
use offhand_core::error::ErrorCode;
use offhand_core::perception::{Element, Role, Snapshot};
use offhand_core::platform::{ElementAction, Platform};
use offhand_windows::WindowsPlatform;
use own_browser_edge::Job;
use own_desk::{in_front, same_front, wait_for};

/// 300 lines, the first with a character of two UTF-16 units, in a document
/// and in a field; then a group with a password field in it, and one with a
/// field that takes a card's number a moment after the window shows. Last a
/// text box and a rich text box of Windows Forms, each with twice the lines:
/// they have no Text pattern, and the Value pattern gives the first 4,095
/// units of their text and no word of the rest. And a control that says a
/// longer value by itself, and has no text as a window.
const SCRIPT: &str = "$lines = [char]::ConvertFromUtf32(0x1F600) + \
    ((1..300 | ForEach-Object { 'Line ' + $_ }) -join [Environment]::NewLine); \
    $rich = New-Object Windows.Controls.RichTextBox -Property @{ Height=100 }; \
    $rich.Document.Blocks.Clear(); $rich.AppendText($lines); [void]$panel.Children.Add($rich); \
    $field = New-Object Windows.Controls.TextBox \
        -Property @{ Height=100; AcceptsReturn=$true; Text=$lines }; \
    [void]$panel.Children.Add($field); \
    $secret = New-Object Windows.Controls.PasswordBox -Property @{ Password='dummy-string' }; \
    $group = New-Object Windows.Controls.GroupBox -Property @{ Header='Sign in'; Content=$secret }; \
    [void]$panel.Children.Add($group); \
    $card = New-Object Windows.Controls.TextBox -Property @{ Text='4111 1111' }; \
    [Windows.Automation.AutomationProperties]::SetName($card, 'Order'); \
    $way = New-Object Windows.Controls.GroupBox -Property @{ Header='Payment'; Content=$card }; \
    [void]$panel.Children.Add($way); \
    $field.Add_TextChanged({ [Windows.Automation.AutomationProperties]::SetName($card, \
        'Card number') }); \
    Add-Type -AssemblyName System.Windows.Forms, WindowsFormsIntegration; \
    foreach ($kind in 'TextBox', 'RichTextBox') { \
        $older = New-Object Windows.Forms.$kind \
            -Property @{ Multiline=$true; MaxLength=0; AccessibleName='Older ' + $kind; \
                Text=$lines + [Environment]::NewLine + $lines }; \
        $around = New-Object Windows.Forms.Integration.WindowsFormsHost \
            -Property @{ Height=60; Child=$older }; \
        [void]$panel.Children.Add($around) }; \
    Add-Type -ReferencedAssemblies System.Windows.Forms, Accessibility -TypeDefinition ' \
        using System.Windows.Forms; \
        public class Drawn : Control { \
            public string Said; \
            protected override AccessibleObject CreateAccessibilityInstance() { \
                return new Its(this); } \
            class Its : ControlAccessibleObject { \
                Drawn drawn; \
                public Its(Drawn it) : base(it) { drawn = it; } \
                public override AccessibleRole Role { get { return AccessibleRole.Text; } } \
                public override string Value { get { return drawn.Said; } set { } } } }'; \
    [void]$panel.Children.Add((New-Object Windows.Forms.Integration.WindowsFormsHost \
        -Property @{ Height=40; Child=(New-Object Drawn -Property @{ AccessibleName='Drawn'; \
            Said='0123456789' * 1000 + 'the last' }) }))";

/// The text of `element` put together from pieces of 700 characters.
fn whole(platform: &mut WindowsPlatform, snapshot: &Snapshot, element: &Element) -> String {
    let (mut text, mut from) = (String::new(), Some(0));
    while let Some(at) = from {
        let limits = Limits {
            text_piece_chars: 700,
            ..Limits::default()
        };
        let piece = snapshot
            .text(element.id, at, &limits, |handle, most| {
                platform.text(handle, most)
            })
            .expect("a piece is read");
        assert!(piece.text.chars().count() <= 700);
        text += &piece.text;
        from = piece.more_from;
    }
    text
}

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn a_long_text_is_read_whole_and_a_password_never() {
    let front = in_front();
    let mut platform = WindowsPlatform::on_own_desktop(Duration::from_secs(5))
        .expect("Windows makes a desktop and UI Automation starts");
    let job = Job::new();
    let window = own_wpf::show(&mut platform, &job, SCRIPT);
    let snapshot = wait_for(|| {
        let read = Snapshot::read(&mut platform, window).expect("the window is read");
        let filled = |e: &&Element| e.name.starts_with("Older ") && e.value.is_some();
        let drawn = read.elements().iter().any(|e| e.name == "Drawn");
        (drawn && read.elements().iter().filter(filled).count() == 2).then_some(read)
    })
    .expect("the window fills");
    let elements = snapshot.elements();
    let lines: Vec<String> = (1..=300).map(|n| format!("Line {n}")).collect();
    let expected = format!("\u{1f600}{}", lines.join("\r\n"));

    // The document says nothing of its text in a snapshot.
    let document = elements.iter().find(|e| e.role == Role::Document);
    let document = document.expect("the window has a document");
    assert_eq!(document.value, None);
    assert!(document.state.text_unread);
    let text = whole(&mut platform, &snapshot, document);
    assert_eq!(text.trim_end(), expected);

    let field = elements
        .iter()
        .find(|e| e.role == Role::TextField && !e.state.password)
        .expect("the window has a field");
    assert_eq!(whole(&mut platform, &snapshot, field), expected);
    assert!(!field.state.text_unread, "its value is whole");

    let twice = format!("{expected}\r\n{expected}");
    assert!(twice.encode_utf16().count() > 4095);
    for name in ["Older TextBox", "Older RichTextBox"] {
        let older = elements.iter().find(|e| e.name == name);
        let older = older.expect("the window has the older text boxes");
        assert!(older.state.text_unread, "{name}");
        assert_eq!(whole(&mut platform, &snapshot, older), twice, "{name}");
    }

    let drawn = elements.iter().find(|e| e.name == "Drawn");
    let drawn = drawn.expect("the window has the control that says its value");
    assert!(!drawn.state.text_unread, "a longer value is whole");
    let said = "0123456789".repeat(1000) + "the last";
    assert_eq!(whole(&mut platform, &snapshot, drawn), said);

    // The platform refuses by itself, whatever core has ruled out already.
    let secret = elements.iter().find(|e| e.state.password);
    let called = |name: &str| elements.iter().find(|e| e.name == name);
    // A field that takes a card's number only since the snapshot.
    let order = called("Order").expect("the window has it");
    assert_eq!(whole(&mut platform, &snapshot, order), "4111 1111");
    let handle = snapshot.handle(field.id).expect("it was listed");
    let typed = ElementAction::SetValue("Apples".to_owned());
    platform.act(handle, &typed).expect("the field takes text");
    wait_for(|| {
        let handle = snapshot.handle(order.id)?;
        let now = platform.element(handle).expect("it is there");
        (now.name == "Card number").then_some(())
    })
    .expect("the app names the field anew");
    let hiding = [
        secret,
        called("Sign in"),
        called("Order"),
        called("Payment"),
    ];
    for element in hiding.into_iter().chain([elements.first()]) {
        let element = element.expect("the window has them all");
        let handle = snapshot.handle(element.id).expect("it was listed");
        let refused = platform.text(handle, 700).expect_err("no password");
        assert_eq!(refused.code, ErrorCode::Refused);
    }
    assert!(!snapshot_text(&snapshot).contains("dummy"));
    drop(job);
    same_front(front);
}

/// `move` shows no tooltip there, so what one says is read as text.
#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn the_text_of_a_buttons_tooltip_is_read_as_its_text() {
    let mut platform = WindowsPlatform::on_own_desktop(Duration::from_secs(5))
        .expect("Windows makes a desktop and UI Automation starts");
    let job = Job::new();
    let script = "[void]$panel.Children.Add((New-Object Windows.Controls.Button \
         -Property @{ Content='Save'; ToolTip='Saves the file' })); \
         [void]$panel.Children.Add((New-Object Windows.Controls.Button \
         -Property @{ Content='Close' }))";
    let window = own_wpf::show(&mut platform, &job, script);
    let read = Snapshot::read(&mut platform, window).expect("the window is read");
    for (name, text) in [("Save", "Saves the file"), ("Close", "Close")] {
        let button = read.elements().iter().find(|e| e.name == name);
        let button = button.expect("the window has the button");
        assert_eq!(whole(&mut platform, &read, button), text);
    }
}

fn snapshot_text(snapshot: &Snapshot) -> String {
    let all = snapshot.view(&Default::default(), &Default::default());
    all.expect("no subtree is named").to_text()
}
