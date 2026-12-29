//! What a window is really sent by the mouse of a background session on a
//! desktop of offhand's own: each click whole, a drag whose button comes up
//! however it ends, and nothing for a line that was refused. Ignored by
//! default; run by hand with
//! `cargo test -p offhand-windows --test own_mouse_whole -- --ignored
//! --nocapture --test-threads=1`.
//!
//! The window is one that Windows PowerShell makes, in a job that ends with
//! the test. Nothing comes onto the person's screen (`own_mouse_desk`).

#![cfg(windows)]

#[allow(dead_code)]
mod own_browser_edge;
#[allow(dead_code)]
mod own_desk;
mod own_input_person;
#[allow(dead_code)]
mod own_mouse_desk;

use offhand_core::error::ErrorCode;
use offhand_core::platform::{Answer, Platform};
use offhand_core::session::Screen;
use own_mouse_desk::{Desk, stand_in};

/// "Raw" and "Once" write each mouse message they are sent into the line
/// that starts "told:": "Raw" is of a class that asks for double clicks and
/// "Once" of one that does not. "Holder" has a "Send" button in its middle.
/// "Open box" shows a window of the form's with a control "Gone", which
/// hides that window as the button goes down on it, and "Open dialog" a
/// modal one. "Strip" has a menu of the kind Windows Forms draws itself, and
/// "Field" is for text. A "Send it" button comes over "Popper" as a button
/// goes up on it, and a "Delete here" button over "Place" as one goes down
/// on "Card", which tells whether it comes up at a point of a display.
/// "Show list" shows "Choice", a closed list.
const SCRIPT: &str = r#"Add-Type -AssemblyName System.Windows.Forms;
Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition '
using System.Windows.Forms;
public class Raw : Panel {
    public static Label Told;
    public static void Note(string what) { Told.Text += " " + what; }
    static string[] names = { "move", "down", "up", "twice", "rdown", "rup", "rtwice",
        "mdown", "mup", "mtwice" };
    protected override void WndProc(ref Message m) {
        int at = m.Msg - 0x200;
        bool held = (m.WParam.ToInt64() & 1) == 1;
        if (at > 0 && at < 10 || at == 0 && held && !Told.Text.EndsWith("move")) Note(names[at]);
        base.WndProc(ref m);
    }
}
public class Once : Raw {
    protected override CreateParams CreateParams {
        get { CreateParams made = base.CreateParams; made.ClassStyle &= ~8; return made; }
    }
}';
function put($what, $name, $left, $top, $width, $height) {
    $what.SetBounds($left, $top, $width, $height); if ($name) { $what.AccessibleName = $name }; $what };
function form($title) {
    New-Object Windows.Forms.Form -Property @{ Text=$title; StartPosition='Manual' } };
$form = form 'stand-in'; $form.SetBounds(20, 20, 700, 460);
$told = put (New-Object Windows.Forms.Label) $null 5 390 3000 20; $told.Text = 'told:';
[Raw]::Told = $told;
$holder = put (New-Object Windows.Forms.Panel) 'Holder' 10 100 200 80;
$send = put (New-Object Windows.Forms.Button) $null 60 25 80 30; $send.Text = 'Send';
$send.Add_MouseUp({ param($s, $e) [Raw]::Note('sent' + $e.Button) }); $holder.Controls.Add($send);
$box = form 'box'; $box.SetBounds(400, 60, 250, 150);
$gone = put (New-Object Raw) 'Gone' 10 10 200 80; $box.Controls.Add($gone);
$gone.Add_MouseDown({ $box.Hide() });
$box.Controls.Add((put (New-Object Raw) 'Beside' 10 95 200 15));
$opens = put (New-Object Windows.Forms.Button) $null 10 200 100 25; $opens.Text = 'Open box';
$opens.Add_Click({ $box.Show($form) });
$dialog = form 'dialog'; $dialog.SetBounds(400, 60, 250, 150);
$asks = put (New-Object Windows.Forms.Button) $null 10 230 100 25; $asks.Text = 'Open dialog';
$asks.Add_Click({ [void]$dialog.ShowDialog($form) });
$strip = put (New-Object Windows.Forms.Panel) 'Strip' 10 270 150 50;
$strip.BorderStyle = 'FixedSingle';
$strip.ContextMenuStrip = New-Object Windows.Forms.ContextMenuStrip;
[void]$strip.ContextMenuStrip.Items.Add('Rename', $null, { [Raw]::Note('renamed') });
$left = put (New-Object Windows.Forms.ListBox) 'Left' 230 100 70 100;
$right = put (New-Object Windows.Forms.ListBox) 'Right' 310 100 70 100;
$left.Add_MouseWheel({ [Raw]::Note('left' + $left.TopIndex) });
$right.Add_MouseWheel({ [Raw]::Note('right' + $right.TopIndex) });
0..20 | ForEach-Object { [void]$left.Items.Add("l$_"); [void]$right.Items.Add("r$_") };
$pane = put (New-Object Windows.Forms.Panel) 'Pane' 230 220 150 100; $pane.AutoScroll = $true;
$tall = put (New-Object Windows.Forms.Label) $null 0 0 100 600; $tall.Text = 'Tall';
$pane.Controls.Add($tall);
$field = put (New-Object Windows.Forms.TextBox) 'Field' 10 335 150 25;
$popper = put (New-Object Windows.Forms.Panel) 'Popper' 400 220 130 50;
$over = put (New-Object Windows.Forms.Button) $null 0 0 130 50; $over.Text = 'Send it';
$over.Add_Click({ [Raw]::Note('SENT') });
$popper.Add_MouseUp({ $popper.Controls.Add($over); [Raw]::Note('popped') });
$card = put (New-Object Windows.Forms.Panel) 'Card' 400 280 130 40;
$place = put (New-Object Windows.Forms.Panel) 'Place' 540 280 130 40;
$bin = put (New-Object Windows.Forms.Button) $null 0 0 130 40; $bin.Text = 'Delete here';
$card.Add_MouseDown({ $place.Controls.Add($bin); [Raw]::Note('taken') });
$card.Add_MouseUp({ param($s, $e) [Raw]::Note($(if ($e.X -lt -9999) { 'nowhere' } else { 'DROPPED' })) });
$choice = put (New-Object Windows.Forms.ComboBox) 'Choice' 400 330 130 25;
$choice.DropDownStyle = 'DropDownList'; [void]$choice.Items.AddRange(@('Keep it', 'Delete it'));
$choice.SelectedIndex = 0; $choice.Add_SelectedIndexChanged({ [Raw]::Note('CHOSE') });
$shows = put (New-Object Windows.Forms.Button) $null 540 330 130 25; $shows.Text = 'Show list';
$shows.Add_Click({ $form.Controls.Add($choice) });
$form.Controls.AddRange(@($field, $popper, $card, $place, $shows, (put (New-Object Raw) 'Raw' 10 10 180 80),
    (put (New-Object Once) 'Once' 200 10 180 80), $holder, $opens, $asks, $strip, $left, $right,
    $pane, $told));
[void]$form.ShowDialog()"#;

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn a_window_is_sent_whole_clicks_the_release_of_a_drag_and_nothing_of_a_refused_line() {
    stand_in(SCRIPT, |desk| {
        desk.until("the whole window", |desk| desk.text.contains("told:"));
        let step = own_desk::probe::step;
        step("nothing_is_sent_while_the_person_is_not_shown_the_desktop");
        nothing_is_sent_while_the_person_is_not_shown_the_desktop(desk);
        step("each_click_is_whole");
        each_click_is_whole(desk);
        step("what_a_click_lands_on_is_judged");
        what_a_click_lands_on_is_judged(desk);
        step("what_the_first_half_of_a_line_brings_up_is_judged");
        what_the_first_half_of_a_line_brings_up_is_judged(desk);
        step("a_menu_that_windows_forms_draws_is_chosen_from_and_closed");
        a_menu_that_windows_forms_draws_is_chosen_from_and_closed(desk);
        step("the_wheel_turns_what_is_under_the_point");
        the_wheel_turns_what_is_under_the_point(desk);
        step("a_line_with_no_effect_claims_none");
        a_line_with_no_effect_claims_none(desk);
        step("the_wheel_does_not_choose_from_a_closed_list");
        the_wheel_does_not_choose_from_a_closed_list(desk);
        step("a_drag_cut_short_lets_the_button_go");
        a_drag_cut_short_lets_the_button_go(desk);
        step("nothing_is_sent_behind_a_dialog");
        nothing_is_sent_behind_a_dialog(desk);
    });
}

/// Holds that the app was sent nothing by `line`, which is `refused`.
fn refuses(desk: &mut Desk, line: &str, why: &str) {
    let before = desk.told().to_owned();
    let refused = desk.stops(line);
    assert_eq!(refused.code, ErrorCode::Refused, "{line}: {refused}");
    assert!(refused.message.contains(why), "{line}: {refused}");
    desk.observe();
    assert_eq!(desk.told(), before, "{line}");
}

/// Runs `line` until the app has told `wanted` and no more.
fn sends(desk: &mut Desk, line: &str, wanted: &str) {
    let told = format!("{}{wanted}", desk.told());
    desk.does(line, |desk| desk.told() == told);
}

/// The one place where the platform's own answer is asked: no watch window
/// is up in these tests, and so it says that the person sees nothing.
fn nothing_is_sent_while_the_person_is_not_shown_the_desktop(desk: &mut Desk) {
    assert!(!desk.platform.platform.shown_to_person());
    for line in [
        "click {Raw} right",
        "click {Raw} double",
        "click {Raw@0.5,0.5} middle",
        "scroll {Left@0.4,0.5} down 2",
        "drag {Raw} {Once}",
    ] {
        desk.platform.shown = 0;
        refuses(desk, line, "watch window");
    }
    desk.platform.shown = usize::MAX;
}

fn each_click_is_whole(desk: &mut Desk) {
    for (line, wanted) in [
        ("click {Raw}", " down up"),
        ("click {Raw} right", " rdown rup"),
        ("click {Raw@0.5,0.5} middle", " mdown mup"),
        ("click {Raw} double", " down up twice up"),
        ("click {Once} double", " down up down up"),
        ("drag {Raw} {Once}", " down move up"),
    ] {
        sends(desk, line, wanted);
    }
}

/// "Send" is a risk word here, and the test answers for the person.
fn what_a_click_lands_on_is_judged(desk: &mut Desk) {
    for line in [
        "click {Holder}",
        "click {Holder} right",
        "click {Holder} double",
        "drag {Holder} {Raw}",
        "drag {Raw} {Holder}",
    ] {
        refuses(desk, line, "\"Send\", which matches the risk word");
    }
    assert_eq!(desk.platform.asked.len(), 0);
    for line in [
        "click {Send} right",
        "click {Send} double",
        "click {Send@0.5,0.5} right",
        "drag {Send} {Raw}",
        "drag {Raw} {Send}",
    ] {
        let (before, asked) = (desk.told().to_owned(), desk.platform.asked.len());
        assert_eq!(desk.stops(line).code, ErrorCode::NeedsConfirm, "{line}");
        assert_eq!(desk.platform.asked.len(), asked + 1, "{line}");
        desk.observe();
        assert_eq!(desk.told(), before, "{line}");
    }
    desk.platform.answer = Answer::Yes;
    sends(desk, "click {Send} right", " sentRight");
}

/// A press can change what the rest of its own line lands on.
fn what_the_first_half_of_a_line_brings_up_is_judged(desk: &mut Desk) {
    let asked = desk.platform.asked.len();
    for (line, wanted, why) in [
        ("click {Popper} double", " popped", "\"Send it\""),
        ("drag {Card} {Place}", " taken nowhere", "\"Delete here\""),
    ] {
        let told = format!("{}{wanted}", desk.told());
        let refused = desk.stops(line);
        assert_eq!(refused.code, ErrorCode::Refused, "{line}: {refused}");
        assert!(refused.message.contains(why), "{line}: {refused}");
        desk.until(line, |desk| desk.told() == told);
    }
    assert_eq!(desk.platform.asked.len(), asked);
}

fn a_menu_that_windows_forms_draws_is_chosen_from_and_closed(desk: &mut Desk) {
    let open = |desk: &Desk| desk.text.starts_with("menu in front of the window:");
    desk.does("click {Strip} right", open);
    // It takes the keys, whichever element they were sent for.
    let drawn = "a menu is open that the app draws itself";
    for lines in [
        "focus {Left}\nkey down enter",
        "focus {DropDown}\nkey down enter",
        "focus {Field}\ntype \"r\"",
    ] {
        refuses(desk, lines, drawn);
    }
    desk.does("focus {Field}\nkey escape", |desk| !open(desk));
    desk.does("click {Strip} right", open);
    desk.does("focus {DropDown}\nkey escape", |desk| !open(desk));
    desk.does("click {Strip} right", open);
    sends(desk, "click {Rename}", " renamed");
    assert!(!open(desk), "{}", desk.text);
}

/// The list that has the keyboard stays where it is.
fn the_wheel_turns_what_is_under_the_point(desk: &mut Desk) {
    let top = |desk: &Desk, row: &str| desk.element(row).bounds.map(|at| at.y);
    let (left, right) = (top(desk, "l5"), top(desk, "r5"));
    let line = "focus {Right}\nscroll {Left@0.4,0.5} down 2";
    desk.does(line, |desk| top(desk, "l5") < left);
    assert_eq!(top(desk, "r5"), right);
    assert!(!desk.told().contains("right"), "{}", desk.told());
}

/// Over it a notch is a choice, with no press and nobody asked.
fn the_wheel_does_not_choose_from_a_closed_list(desk: &mut Desk) {
    desk.does("click {Show list}", |desk| desk.text.contains("\"Choice\""));
    let closed = "a closed list is at this point";
    refuses(desk, "scroll {Choice@0.3,0.5} down 1", closed);
}

fn a_line_with_no_effect_claims_none(desk: &mut Desk) {
    for line in [
        "scroll {Raw@0.5,0.5} down 2",
        "drag {Strip@0.1,0.5} {Strip@0.9,0.5}",
    ] {
        let ran = desk.run(line);
        assert_eq!(ran.stopped, None, "{line}");
        assert!(matches!(ran.screen, Screen::Unchanged { .. }), "{line}");
        desk.observe();
    }
}

fn a_drag_cut_short_lets_the_button_go(desk: &mut Desk) {
    // The person closes the watch window after the first few steps.
    let told = format!("{} down move up", desk.told());
    desk.platform.shown = 6;
    let cut = desk.stops("drag {Raw} {Once}");
    assert_eq!(cut.code, ErrorCode::Refused, "{cut}");
    desk.platform.shown = usize::MAX;
    desk.until("the release", |desk| desk.told() == told);

    // The window that the button went down in hides at that moment.
    desk.does("click {Open box}", |desk| desk.text.contains("\"Gone\""));
    let told = format!("{} down move up", desk.told());
    let cut = desk.stops("drag {Gone} {Beside}");
    assert_eq!(cut.code, ErrorCode::StaleRef, "{cut}");
    desk.until("the release", |desk| desk.told() == told);
}

/// The messages would arrive, where a hand on a mouse reaches nothing.
fn nothing_is_sent_behind_a_dialog(desk: &mut Desk) {
    desk.does("click {Open dialog}", |desk| {
        desk.text.starts_with("dialog in front")
    });
    for line in ["click {Raw}", "click {Raw} double", "drag {Raw} {Once}"] {
        refuses(desk, line, "while a dialog of its app is open");
    }
}

/// "Show bar" shows a window of the form's with no title bar and a menu bar
/// of WPF in it, as a window of tools has.
const BAR: &str = r#"Add-Type -AssemblyName System.Windows.Forms, PresentationFramework;
$form = New-Object Windows.Forms.Form -Property @{ Text='stand-in' };
$field = New-Object Windows.Forms.TextBox -Property @{ AccessibleName='Field' };
$shows = New-Object Windows.Forms.Button -Property @{ Text='Show bar'; Top=40 };
$bar = New-Object Windows.Window -Property @{ Title='bar'; WindowStyle='None'; Width=200;
    Height=60; Left=600; Top=20; ResizeMode='NoResize'; ShowActivated=$false };
$bar.Content = New-Object Windows.Controls.Menu;
[void]$bar.Content.Items.Add((New-Object Windows.Controls.MenuItem -Property @{ Header='Tools' }));
$shows.Add_Click({ $of = New-Object Windows.Interop.WindowInteropHelper $bar;
    $of.Owner = $form.Handle; $bar.Show() });
$form.Controls.AddRange(@($field, $shows)); [void]$form.ShowDialog()"#;

/// The bar is a menu to UI Automation, for as long as its window is open.
#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn a_menu_bar_in_a_window_of_its_own_takes_no_keys() {
    stand_in(BAR, |desk| {
        desk.until("the window", |desk| desk.text.contains("\"Show bar\""));
        desk.does("click {Show bar}", |desk| desk.text.contains("\"Tools\""));
        desk.does("focus {Field}\ntype \"r\"", |desk| {
            desk.element("Field").value.as_deref() == Some("r")
        });
    });
}
