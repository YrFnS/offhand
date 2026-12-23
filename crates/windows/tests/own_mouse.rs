//! The mouse on a desktop of offhand's own, past the plain click: the right
//! and the middle button, a double click, the wheel at a point and a drag,
//! through a background session, on classic controls and on Character Map.
//! Ignored by default; run by hand with
//! `cargo test -p offhand-windows --test own_mouse -- --ignored --nocapture
//! --test-threads=1`.
//!
//! The classic controls are in a window that Windows PowerShell makes with
//! Windows Forms, in a job that ends with the test. Nothing here posts real
//! input, and nothing comes onto the person's screen but the watch window.
//! The test on Character Map fails at its start when one is running already.

#![cfg(windows)]

#[allow(dead_code)]
mod own_browser_edge;
#[allow(dead_code)]
mod own_desk;
mod own_input_person;
mod own_mouse_desk;

use offhand_core::error::ErrorCode;
use offhand_core::platform::{OpenTarget, Platform};
use own_mouse_desk::{Desk, own_platform, shown, stand_in};

const MENU: &str = "menu in front of the window:\n";

/// Each control writes what reaches it into the line that starts "told:".
/// "Pad" has a menu of its own for a right click, and "Bare" tells nothing.
const SCRIPT: &str = "Add-Type -AssemblyName System.Windows.Forms; \
    $form = New-Object Windows.Forms.Form -Property @{ Text='stand-in'; Width=700; Height=460 }; \
    $told = New-Object Windows.Forms.Label -Property @{ Text='told:'; Top=390; Width=3000 }; \
    function note($what) { $told.Text += ' ' + $what }; \
    $text = New-Object Windows.Forms.TextBox -Property @{ Text='one two three'; Left=10; \
        Top=10; Width=200; AccessibleName='Text' }; \
    $list = New-Object Windows.Forms.ListBox -Property @{ Left=10; Top=60; Width=150; \
        Height=120; AccessibleName='List' }; \
    0..60 | ForEach-Object { [void]$list.Items.Add('row ' + $_) }; \
    $list.Add_MouseWheel({ note ('top' + $list.TopIndex) }); \
    $list.Add_DoubleClick({ note ('opened ' + $list.SelectedItem) }); \
    $tree = New-Object Windows.Forms.TreeView -Property @{ Left=170; Top=60; Width=150; \
        Height=120; AccessibleName='Tree' }; \
    [void]$tree.Nodes.Add('Fruit').Nodes.Add('Plum'); \
    $tree.Add_AfterExpand({ param($s, $e) note ('expanded ' + $e.Node.Text) }); \
    $bar = New-Object Windows.Forms.TrackBar -Property @{ Left=10; Top=190; Width=300; \
        Maximum=100; AccessibleName='Bar' }; \
    $bar.Add_ValueChanged({ note ('bar' + $bar.Value) }); \
    $pad = New-Object Windows.Forms.Panel -Property @{ Left=10; Top=250; Width=300; Height=100; \
        BorderStyle='FixedSingle'; AccessibleName='Pad' }; \
    $pad.Add_MouseDown({ param($s, $e) note ('down' + $e.Button + $e.Clicks) }); \
    $pad.Add_MouseUp({ param($s, $e) note ('up' + $e.Button) }); \
    $menu = New-Object Windows.Forms.ContextMenu; $pad.ContextMenu = $menu; \
    [void]$menu.MenuItems.Add('Rename', { note 'renamed' }); \
    [void]$menu.MenuItems.Add('Copy it', { note 'copied' }); \
    $bare = New-Object Windows.Forms.Panel -Property @{ Left=330; Top=250; Width=300; \
        Height=100; BorderStyle='FixedSingle'; AccessibleName='Bare' }; \
    $form.Controls.AddRange(@($text, $list, $tree, $bar, $pad, $bare, $told)); \
    [void]$form.ShowDialog()";

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn classic_controls_take_each_button_a_double_click_the_wheel_and_a_drag() {
    stand_in(SCRIPT, |desk| {
        desk.until("the whole window", |desk| desk.text.contains("told:"));
        a_right_click_opens_a_menu_that_is_read_and_chosen_from(desk);

        desk.does("click {Pad} middle", |desk| {
            desk.told().ends_with("downMiddle1 upMiddle")
        });
        desk.does("click {Pad@0.4,0.4} double", |desk| {
            desk.told().ends_with("downLeft1 upLeft downLeft2 upLeft")
        });
        // On the last word of a field, on a row and on a closed branch.
        desk.does(
            "click {Text@0.3,0.5} double\nfocus {Text}\ntype \"X\"",
            |desk| desk.element("Text").value.as_deref() == Some("one two X"),
        );
        desk.does("click {List@0.3,0.3} double", |desk| {
            desk.told().contains("opened row")
        });
        desk.does("click {Tree@0.2,0.1} double", |desk| {
            desk.told().ends_with("expanded Fruit")
        });

        desk.does("scroll {List@0.5,0.5} down 3", |desk| {
            desk.told().contains("top3") || desk.told().contains("top6")
        });
        desk.does("drag {Bar@0.05,0.3} {Bar@0.6,0.3}", |desk| {
            let last = desk.told().rsplit("bar").next();
            last.is_some_and(|at| at.parse().is_ok_and(|at: u32| (50..70).contains(&at)))
        });
        desk.does(
            "drag {Text@0.01,0.5} {Text@0.9,0.5}\nfocus {Text}\ntype \"Z\"",
            |desk| desk.element("Text").value.as_deref() == Some("Z"),
        );
    });
}

/// On "Pad", whose menu is one that the app pops up itself.
fn a_right_click_opens_a_menu_that_is_read_and_chosen_from(desk: &mut Desk) {
    let open = |desk: &Desk| desk.text.starts_with(MENU) && desk.text.contains("\"Copy it\"");
    desk.does("click {Pad} right", open);
    // Behind the menu nothing is posted.
    for line in [
        "click {Pad} double",
        "click {Bare} right",
        "drag {Bare} {Pad}",
    ] {
        let refused = desk.stops(line);
        assert_eq!(refused.code, ErrorCode::Refused, "{line}");
        assert!(refused.message.starts_with("a menu is open"), "{refused}");
    }
    let closed = |desk: &Desk| !desk.text.starts_with(MENU);
    desk.does("collapse {Context}", closed);
    assert!(!desk.told().contains("copied"), "{}", desk.told());

    desk.does("click {Pad@0.3,0.3} right", open);
    desk.does("click {Copy it}", |desk| desk.told().ends_with("copied"));
    assert!(closed(desk), "{}", desk.text);
}

#[test]
#[ignore = "makes a desktop of its own and starts Character Map on it"]
fn a_double_click_in_character_map_puts_a_character_into_the_field() {
    let mut platform = own_platform();
    let app = OpenTarget::App("Character Map".to_owned());
    platform.open(&app, 1).expect("Character Map opens");
    let is_it = |app: &str| app.eq_ignore_ascii_case("charmap");
    let window = shown(&mut platform, |window| is_it(&window.app));
    let mut desk = Desk::new(platform, window);
    let holds = |wanted: &'static str| {
        move |desk: &Desk| {
            let value = desk.element("Characters to copy :").value.as_deref();
            value.map(str::trim_end) == Some(wanted)
        }
    };
    // The grid has 20 characters in a row, from U+0021: the first two.
    desk.does("click {Character Grid@0.025,0.05} double", holds("!"));
    desk.does("click {Character Grid@0.075,0.05} double", holds("!\""));
    // And in the field, a rich edit one, a double click selects a word.
    let word = "click {Characters to copy :@0.1,0.5} double";
    let field = "{Characters to copy :}";
    let lines = format!("set {field} \"longlonglonglong\"\n{word}\nfocus {field}\ntype \"b\"");
    desk.does(&lines, holds("b"));
    desk.end();
}
