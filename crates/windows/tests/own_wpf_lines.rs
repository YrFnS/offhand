//! `type` and `key` lines of a session for the fields of a WPF window, on a
//! desktop of offhand's own: what core allows there, asks about and refuses
//! (`own_wpf_typing` has what the platform does). Ignored by default; run by
//! hand with
//! `cargo test -p offhand-windows --test own_wpf_lines -- --ignored --nocapture`.
//!
//! The window is one that Windows PowerShell makes, in a job that ends with
//! the test. Nothing of it comes to the person's desktop.

#![cfg(windows)]

#[allow(dead_code)]
mod own_browser_edge;
#[allow(dead_code)]
mod own_desk;
mod own_input_person;
#[allow(dead_code)]
mod own_mouse_desk;

use offhand_core::error::ErrorCode;
use own_mouse_desk::stand_in;

/// The line that starts "told:" says what the button was pressed for and how
/// long the password is.
const SCRIPT: &str = "Add-Type -AssemblyName PresentationFramework; \
    $window = New-Object Windows.Window -Property @{ Title='stand-in'; Width=500; Height=400 }; \
    $panel = New-Object Windows.Controls.StackPanel; $window.Content = $panel; \
    $told = New-Object Windows.Controls.TextBlock -Property @{ Text='told:' }; \
    [void]$panel.Children.Add($told); \
    foreach ($name in 'Note', 'Card number') { \
        $field = New-Object Windows.Controls.TextBox; \
        [Windows.Automation.AutomationProperties]::SetName($field, $name); \
        [void]$panel.Children.Add($field) }; \
    $secret = New-Object Windows.Controls.PasswordBox; [void]$panel.Children.Add($secret); \
    [Windows.Automation.AutomationProperties]::SetName($secret, 'Secret'); \
    $secret.Add_PasswordChanged({ $told.Text += ' secret' + $secret.Password.Length }); \
    $button = New-Object Windows.Controls.Button -Property @{ Content='_Delete'; IsDefault=$true }; \
    $button.Add_Click({ $told.Text += ' deleted' }); [void]$panel.Children.Add($button); \
    $rows = New-Object Data.DataTable; [void]$rows.Columns.Add('Fruit'); \
    [void]$rows.Rows.Add('Apples'); [void]$rows.Rows.Add('Pears'); \
    $table = New-Object Windows.Controls.DataGrid -Property @{ Height=100; \
        ItemsSource=$rows.DefaultView }; [void]$panel.Children.Add($table); \
    [void]$window.ShowDialog()";

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn text_goes_to_a_field_a_password_waits_and_no_button_is_pressed() {
    stand_in(SCRIPT, |desk| {
        desk.until("the whole window", |desk| desk.text.contains("Secret"));
        let holds = |text: &'static str| {
            move |desk: &own_mouse_desk::Desk| desk.element("Note").value.as_deref() == Some(text)
        };
        desk.does("focus {Note}\ntype \"added in\"", holds("added in"));
        desk.does(
            "focus {Note}\nkey backspace*2\nkey ctrl+a\nkey d",
            holds("d"),
        );
        desk.does("focus {Note}\nkey tab\ntype \"one\"", holds("done"));

        for (lines, code) in [
            ("focus {Secret}\ntype \"dd\"", ErrorCode::NeedsConfirm),
            (
                "focus {Card number}\ntype \"4111\"",
                ErrorCode::NeedsConfirm,
            ),
            ("focus {Note}\nkey enter", ErrorCode::Refused),
            ("focus {Note}\nkey escape", ErrorCode::Refused),
            ("focus {Note}\ntype \"d\\nd\"", ErrorCode::Refused),
        ] {
            let stopped = desk.stops(lines);
            assert_eq!(stopped.code, code, "{lines}: {stopped}");
            desk.observe();
            assert_eq!(desk.told(), "", "{lines}");
            assert!(holds("done")(desk), "{lines}:\n{}", desk.text);
        }

        // The window itself is what has the keyboard, wherever that is: here
        // on the button, after a tab from the field above it.
        desk.does("focus {Secret}\nkey tab", |_| true);
        for key in ["key enter", "key space", "key escape"] {
            let stopped = desk.stops(&format!("focus {{stand-in}}\n{key}"));
            assert_eq!(stopped.code, ErrorCode::Refused, "{key}: {stopped}");
            desk.observe();
            assert_eq!(desk.told(), "", "{key}");
        }

        // A cell of a table takes no text there, and is `set`.
        let refused = desk.stops("focus {Apples}\ntype \"d\"");
        assert_eq!(refused.code, ErrorCode::Refused);
        desk.does("set {Apples} \"Plums\"", |desk| {
            !desk.text.contains("Apples") && desk.element("Plums").value.is_some()
        });
        assert_eq!(desk.told(), "");
    });
}
