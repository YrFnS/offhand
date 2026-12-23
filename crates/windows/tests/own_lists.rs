//! The lists of options and the fields of a Windows Forms window, on a
//! desktop of offhand's own. Ignored by default; run by hand with
//! `cargo test -p offhand-windows --test own_lists -- --ignored --nocapture`.
//!
//! The stand-in is a window that Windows PowerShell makes, in a job that
//! ends with the test. Nothing comes to the person's desktop.

#![cfg(windows)]

#[allow(dead_code)]
mod own_browser_edge;
#[allow(dead_code)]
mod own_desk;

use std::path::PathBuf;
use std::time::Duration;

use offhand_core::perception::Role;
use offhand_core::platform::{ElementAction, Platform, RawElement, WindowHandle};
use offhand_windows::WindowsPlatform;
use own_browser_edge::{Job, start};
use own_desk::{all, find, wait_for};

/// Lists with their options, one that gets them when it opens and one that
/// gets others when it closes, a field and a password, and a label that
/// notes what the app hears of the lists.
const SCRIPT: &str = "Add-Type -AssemblyName System.Windows.Forms, System.Drawing; STYLES \
    $form = New-Object Windows.Forms.Form; $form.Text = 'stand-in'; \
    $form.ClientSize = New-Object Drawing.Size 340, 480; $y = 10; \
    $told = New-Object Windows.Forms.Label; $told.Text = 'heard:'; \
    $told.SetBounds(10, 340, 320, 130); $form.Controls.Add($told); \
    foreach ($made in @(@('Fruit', 'DropDownList'), @('Tree', 'DropDown'), \
        @('Late', 'DropDownList'), @('Swap', 'DropDownList'))) { \
      $list = New-Object Windows.Forms.ComboBox; $list.AccessibleName = $made[0]; \
      $list.DropDownStyle = $made[1]; $list.SetBounds(20, $y, 260, 24); $y += 40; \
      if ($made[0] -ne 'Late') { $list.Items.AddRange([object[]]('Apples', 'Pears', 'Plums')) } \
      $list.Add_DropDown({ param($of) $told.Text += ' ' + $of.AccessibleName + '=opened'; \
        if ($of.Items.Count -eq 0) { $of.Items.AddRange([object[]]('Apples', 'Pears', 'Plums')) } }); \
      $list.Add_DropDownClosed({ param($of) $told.Text += ' ' + $of.AccessibleName + '=closed'; \
        if ($of.AccessibleName -eq 'Swap') { $of.Items.Clear(); \
          $of.Items.AddRange([object[]]('Dates', 'Figs', 'Limes')) } }); \
      $list.Add_SelectedIndexChanged({ param($of) \
        $told.Text += ' ' + $of.AccessibleName + '=' + $of.Text }); \
      $form.Controls.Add($list) }; \
    foreach ($name in 'Note', 'Secret') { \
      $field = New-Object Windows.Forms.TextBox; $field.AccessibleName = $name; \
      $field.Text = 'Row 12'; $field.UseSystemPasswordChar = $name -eq 'Secret'; \
      $field.SetBounds(20, $y, 260, 24); $y += 40; $form.Controls.Add($field) }; \
    [Windows.Forms.Application]::Run($form)";

/// What the label starts with that notes them.
const HEARD: &str = "heard:";

struct Form {
    platform: WindowsPlatform,
    window: WindowHandle,
    _job: Job,
}

impl Form {
    fn start(styles: bool) -> Self {
        let mut platform = WindowsPlatform::on_own_desktop(Duration::from_secs(3))
            .expect("Windows makes a desktop and UI Automation starts");
        let desktop = platform.own_desktop().expect("it has one").to_owned();
        let job = Job::new();
        let system = std::env::var_os("SystemRoot").expect("Windows has a folder");
        let shell = PathBuf::from(system).join("System32/WindowsPowerShell/v1.0/powershell.exe");
        let on = "[Windows.Forms.Application]::EnableVisualStyles();";
        let script = SCRIPT.replace("STYLES", if styles { on } else { "" });
        let arguments = format!("-NoProfile -Sta -Command \"{script}\"");
        start(&job, &desktop, &shell, &arguments).expect("the stand-in starts");
        let mut shown = || {
            let windows = platform.windows().expect("the desktop's windows");
            let found = windows.into_iter().find(|w| w.title == "stand-in");
            found.map(|window| window.handle)
        };
        let window = (0..3).find_map(|_| wait_for(&mut shown));
        Self {
            window: window.expect("the stand-in shows its window"),
            platform,
            _job: job,
        }
    }

    fn read(&mut self) -> RawElement {
        let read = self.platform.snapshot(self.window);
        read.expect("the window is read")
    }

    fn act(&mut self, (role, name): (Role, &str), action: &ElementAction) -> Result<(), String> {
        let element = find(&self.read(), role, name).handle;
        let done = self.platform.act(element, action);
        done.map_err(|error| error.message)
    }

    /// Presses the button that opens the list `name`, or closes it.
    fn press_button_of(&mut self, name: &str) {
        let list = find(&self.read(), Role::ComboBox, name);
        let mut parts = list.children.iter();
        let button = parts.find(|part| part.role == Role::Button);
        let button = button.expect("a list has its button").handle;
        let done = self.platform.act(button, &ElementAction::Press);
        done.expect("the button is pressed");
    }

    /// What the app has heard of its lists.
    fn heard(&mut self) -> String {
        let root = self.read();
        let label = all(&root).into_iter().find(|e| e.name.starts_with(HEARD));
        label.expect("the window has its label").name[HEARD.len()..].to_owned()
    }

    fn set(&mut self, on: (Role, &str), text: &str) -> Result<(), String> {
        self.act(on, &ElementAction::SetValue(text.to_owned()))
    }
}

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn a_field_is_emptied() {
    let note = (Role::TextField, "Note");
    let mut form = Form::start(false);
    assert_eq!(form.set(note, ""), Ok(()));
    assert_eq!(
        find(&form.read(), note.0, note.1).value.as_deref(),
        Some("")
    );
}

/// The options `root` lists, by name.
fn options(root: &RawElement) -> Vec<String> {
    let options = all(root).into_iter().filter(|e| e.role == Role::ListItem);
    options.map(|option| option.name.clone()).collect()
}

/// What `root` lists beside open lists and the names of buttons, which say
/// what is open, and the label.
fn rest(root: &RawElement) -> Vec<(Role, String, Option<String>)> {
    let shown = all(root).into_iter().filter(|element| {
        !matches!(element.role, Role::List | Role::ListItem | Role::Button)
            && !element.name.starts_with(HEARD)
    });
    shown
        .map(|e| (e.role, e.name.clone(), e.value.clone()))
        .collect()
}

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn a_window_with_an_open_list_is_read_whole_and_its_options_are_chosen() {
    const FRUITS: [&str; 3] = ["Apples", "Pears", "Plums"];
    for styles in [false, true] {
        let mut form = Form::start(styles);
        let closed = form.read();
        assert_eq!(options(&closed), [""; 0]);
        for (list, choice) in [
            ("Fruit", ElementAction::Press),
            ("Tree", ElementAction::Select),
        ] {
            let before = rest(&form.read());
            form.press_button_of(list);
            let open = form.read();
            // Each option and each other element once, and in its list.
            assert_eq!(options(&open), FRUITS, "{list}, styles {styles}");
            assert_eq!(options(&find(&open, Role::ComboBox, list)), FRUITS);
            assert_eq!(rest(&open), before, "{list}, styles {styles}");
            let secret = find(&open, Role::TextField, "Secret");
            assert_eq!((secret.state.password, secret.value), (true, None));

            let heard = form.heard();
            assert_eq!(form.act((Role::ListItem, "Pears"), &choice), Ok(()));
            let news = form.heard()[heard.len()..].to_owned();
            let told = format!(" {list}=Pears");
            assert_eq!(news.matches(&told).count(), 1, "{news:?}, styles {styles}");
            let now = find(&form.read(), Role::ComboBox, list);
            assert_eq!(now.value.as_deref(), Some("Pears"));
            // A press closes the list as a click does, a select leaves it.
            let left: &[&str] = if choice == ElementAction::Press {
                &[]
            } else {
                &FRUITS
            };
            assert_eq!(options(&now), left);
        }
    }
}

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn no_other_option_is_chosen_when_the_list_changes_as_it_closes() {
    for styles in [false, true] {
        let mut form = Form::start(styles);
        form.press_button_of("Swap");
        let pressed = form.act((Role::ListItem, "Pears"), &ElementAction::Press);
        assert!(pressed.is_err(), "styles {styles}");
        assert_eq!(form.heard(), " Swap=opened Swap=closed", "styles {styles}");
        let now = find(&form.read(), Role::ComboBox, "Swap");
        assert_eq!(now.value.as_deref(), Some(""), "styles {styles}");
    }
}

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn a_list_that_gets_its_options_as_it_opens_is_opened_for_them() {
    let late = (Role::ComboBox, "Late");
    for styles in [false, true] {
        let mut form = Form::start(styles);
        // On the person's desktop, in background mode, it stays closed. Such
        // a platform is not told that this thread is on another.
        let mut persons = WindowsPlatform::new(Duration::from_secs(3)).expect("it starts");
        persons.windows().expect("it lists the windows here");
        let root = persons.snapshot(form.window).expect("the window is read");
        let pears = ElementAction::SetValue("Pears".to_owned());
        let refused = persons.act(find(&root, late.0, late.1).handle, &pears);
        let refused = refused.expect_err("nothing is chosen").message;
        assert!(refused.contains("drive mode"), "{refused}");
        assert_eq!(form.heard(), "", "styles {styles}");

        for wrong in ["Cherries", "pears"] {
            let before = form.heard();
            let refused = form.set(late, wrong).expect_err("no option has the name");
            assert!(refused.contains("no option of exactly this name"));
            let news = form.heard()[before.len()..].to_owned();
            assert_eq!(news, " Late=opened Late=closed", "{wrong}, styles {styles}");
            let now = find(&form.read(), late.0, late.1);
            assert_eq!(now.value.as_deref(), Some(""), "{wrong}, styles {styles}");
        }

        let mut form = Form::start(styles);
        assert_eq!(form.set(late, "Pears"), Ok(()), "styles {styles}");
        let told = " Late=opened Late=closed Late=Pears";
        assert_eq!(form.heard(), told, "styles {styles}");
        let root = form.read();
        let now = find(&root, late.0, late.1);
        assert_eq!(now.value.as_deref(), Some("Pears"), "styles {styles}");
        assert_eq!(options(&root), [""; 0], "styles {styles}");
    }
}
