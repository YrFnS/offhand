//! The mouse on a desktop of offhand's own in a WPF window. WPF drops a
//! mouse message unless its window shows where the pointer is, and there
//! it takes that to be the top left corner of the screen: a click is
//! `unsupported` until the window covers it, and a drag always. Ignored by
//! default; run by hand with
//! `cargo test -p offhand-windows --test own_mouse_wpf -- --ignored --nocapture`.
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

/// "Pad" writes what reaches it into the line that starts "told:", and
/// "Button" has a menu for a right click.
const SCRIPT: &str = "Add-Type -AssemblyName PresentationFramework; \
    $window = New-Object Windows.Window -Property @{ Title='stand-in'; Width=500; Height=400 }; \
    $panel = New-Object Windows.Controls.StackPanel; $window.Content = $panel; \
    $told = New-Object Windows.Controls.TextBlock -Property @{ Text='told:' }; \
    function note($what) { $told.Text += ' ' + $what }; \
    $button = New-Object Windows.Controls.Button -Property @{ Content='Button' }; \
    $menu = New-Object Windows.Controls.ContextMenu; $button.ContextMenu = $menu; \
    $item = New-Object Windows.Controls.MenuItem -Property @{ Header='Rename' }; \
    $item.Add_Click({ note 'renamed' }); [void]$menu.Items.Add($item); \
    $pad = New-Object Windows.Controls.Border -Property @{ Height=80; Background='LightGray'; \
        Child=(New-Object Windows.Controls.TextBlock -Property @{ Text='Pad' }) }; \
    $pad.Add_MouseDown({ param($s, $e) note ('down' + $e.ChangedButton + $e.ClickCount) }); \
    $pad.Add_MouseWheel({ param($s, $e) note ('wheel' + $e.Delta) }); \
    foreach ($part in $told, $button, $pad) { [void]$panel.Children.Add($part) }; \
    [void]$window.ShowDialog()";

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn a_wpf_window_takes_clicks_and_the_wheel_only_over_the_corner_of_the_screen() {
    stand_in(SCRIPT, |desk| {
        desk.until("the whole window", |desk| desk.text.contains("\"Pad\""));
        for line in [
            "click {Pad}",
            "click {Pad} right",
            "scroll {Pad@0.5,0.5} down 1",
            "drag {Pad@0.1,0.5} {Pad@0.6,0.5}",
        ] {
            let refused = desk.stops(line);
            assert_eq!(refused.code, ErrorCode::Unsupported, "{line}");
            assert!(refused.message.contains("`window maximize`"), "{refused}");
        }
        assert_eq!(desk.told(), "");

        desk.does("window maximize", |_| true);
        desk.does("click {Pad}", |desk| desk.told().ends_with(" downLeft1"));
        desk.does("click {Pad} middle", |desk| {
            desk.told().ends_with(" downMiddle1")
        });
        desk.does("click {Pad@0.4,0.4} double", |desk| {
            desk.told().ends_with(" downLeft1 downLeft2")
        });
        desk.does("scroll {Pad@0.5,0.5} down 2", |desk| {
            desk.told().ends_with(" wheel-120 wheel-120")
        });
        // Its menu is a window of its own that WPF gives no owner.
        desk.does("click {Button@0.5,0.5} right", |desk| {
            desk.text.contains("menuitem \"Rename\"")
        });
        // It takes the keys, whichever element they are sent for.
        let refused = desk.stops("focus {Button}\nkey down");
        let drawn = "a menu is open that the app draws itself";
        assert!(refused.message.contains(drawn), "{refused}");
        // Escape does not close it, and may press a button of the window.
        let refused = desk.stops("focus {stand-in}\nkey escape");
        assert_eq!(refused.code, ErrorCode::Refused);
        desk.does("click {Rename}", |desk| desk.told().ends_with(" renamed"));

        let refused = desk.stops("drag {Pad@0.1,0.5} {Pad@0.6,0.5}");
        assert_eq!(refused.code, ErrorCode::Unsupported);
        assert!(refused.message.contains("no posted drag"), "{refused}");
    });
}
