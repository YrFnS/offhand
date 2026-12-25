//! Text and keys that offhand posts for the fields of a WPF window, on a
//! desktop of its own (`post::wpf`): that each character is in the field it
//! was for and nowhere else, and what is refused. Ignored by default; run by
//! hand with
//! `cargo test -p offhand-windows --test own_wpf_typing -- --ignored --nocapture`.
//!
//! PowerShell makes the windows, in a job that ends with the test: Windows
//! PowerShell with the WPF of the .NET Framework, and PowerShell 7, where it
//! is installed, with that of .NET. Nothing of it comes to the person's
//! desktop, and a thread there holds that their window in front and their
//! keyboard stayed theirs.

#![cfg(windows)]

#[allow(dead_code)]
mod own_browser_edge;
#[allow(dead_code)]
mod own_desk;
mod own_input_person;
mod own_wpf;

use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::actions::{Key, Modifiers, NamedKey};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Role;
use offhand_core::platform::{
    ElementAction, ElementHandle, Menu, Platform, Posted, RawElement, WindowHandle,
};
use offhand_windows::WindowsPlatform;
use own_browser_edge::Job;
use own_desk::{all, wait_for};
use own_input_person::watch;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CHAR, WM_CLOSE, WM_KEYDOWN};

const FIELDS: [&str; 3] = ["First", "Second", "Third"];

/// What the window notes in the line that starts "told:": what its buttons
/// were pressed for, and how long its password is.
const HARD: &str = "$window.Height = 800; \
    $told = New-Object Windows.Controls.TextBlock -Property @{ Text='told:' }; \
    [void]$panel.Children.Add($told); \
    function note($what) { $told.Text += ' ' + $what }; \
    function put($kind, $name) { \
        $made = New-Object ('Windows.Controls.' + $kind); \
        [Windows.Automation.AutomationProperties]::SetName($made, $name); \
        [void]$panel.Children.Add($made); $made }; \
    $first = put 'TextBox' 'First'; \
    $secret = put 'PasswordBox' 'Secret'; \
    $secret.Add_PasswordChanged({ note ('secret' + $secret.Password.Length) }); \
    $hands = put 'TextBox' 'Hands'; $hands.Add_GotKeyboardFocus({ [void]$first.Focus() }); \
    $soon = put 'TextBox' 'Soon'; $later = [Action]{ [void]$first.Focus() }; \
    $soon.Add_GotKeyboardFocus({ [void]$window.Dispatcher.BeginInvoke($later) }); \
    $off = put 'TextBox' 'Off'; $off.IsEnabled = $false; \
    $locked = put 'TextBox' 'Locked'; $locked.IsReadOnly = $true; \
    $lines = put 'TextBox' 'Lines'; $lines.AcceptsReturn = $true; \
    $rich = put 'RichTextBox' 'Rich'; $rich.Add_TextChanged({ note 'rich' }); \
    $hops = put 'TextBox' 'Hops'; \
    $hops.Add_TextChanged({ if ($hops.Text.Length -eq 2) { [void]$go.Focus() } }); \
    $locks = put 'TextBox' 'Locks'; \
    $locks.Add_TextChanged({ if ($locks.Text.Length -eq 2) { $locks.IsReadOnly = $true } }); \
    $written = put 'ComboBox' 'Written'; $written.IsEditable = $true; \
    [void]$written.Items.Add('Pears'); \
    $pick = put 'ComboBox' 'Pick'; [void]$pick.Items.Add('Plums'); \
    $go = put 'Button' 'Go'; $go.Content = '_Go'; $go.IsDefault = $true; \
    $go.Add_Click({ note 'go' }); \
    $stop = put 'Button' 'Stop'; $stop.Content = '_Stop'; $stop.IsCancel = $true; \
    $stop.Add_Click({ note 'stop' }); $window.Add_Closing({ $_.Cancel = $true }); \
    $menu = New-Object Windows.Controls.ContextMenu -Property @{ PlacementTarget=$first }; \
    $quit = New-Object Windows.Controls.MenuItem -Property @{ Header='_Quit' }; \
    $quit.Add_Click({ note 'quit' }); [void]$menu.Items.Add($quit); \
    $opens = put 'Button' 'Opens'; $opens.Add_Click({ $menu.IsOpen = $true }); \
    $rows = New-Object Data.DataTable; [void]$rows.Columns.Add('Fruit'); \
    [void]$rows.Rows.Add('Apples'); \
    $table = put 'DataGrid' 'Table'; $table.Height = 80; $table.ItemsSource = $rows.DefaultView; \
    function another($title, $name) { \
        $made = New-Object Windows.Window -Property @{ Title=$title; Width=300; Height=200 }; \
        $box = New-Object Windows.Controls.TextBox; $made.Content = $box; \
        [Windows.Automation.AutomationProperties]::SetName($box, $name); \
        $made.Add_ContentRendered({ [void]$this.Activate(); [void]$this.Content.Focus() }); \
        $made }; \
    $side = put 'Button' 'Side'; $side.Add_Click({ (another 'beside' 'Beside').Show() }); \
    $asks = put 'Button' 'Asks'; $asks.Add_Click({ $modal = another 'modal' 'Asked'; \
        $modal.Owner = $window; [void]$modal.ShowDialog() })";

struct Tried {
    platform: WindowsPlatform,
    window: WindowHandle,
}

impl Tried {
    fn new(job: &Job, shell: &Path, script: &str) -> Self {
        let mut platform = WindowsPlatform::on_own_desktop(Duration::from_secs(5))
            .expect("Windows makes a desktop and UI Automation starts");
        let window = own_wpf::show_in(&mut platform, job, shell, script);
        Self { platform, window }
    }

    fn read(&mut self, window: WindowHandle) -> RawElement {
        wait_for(|| self.platform.snapshot(window).ok()).expect("the window is read")
    }

    /// The first element that `is`, in a new read of `window`.
    fn found(&mut self, window: WindowHandle, is: impl Fn(&RawElement) -> bool) -> RawElement {
        let read = self.read(window);
        let found = all(&read).into_iter().find(|element| is(element));
        found.expect("the window lists it").clone()
    }

    fn named(&mut self, window: WindowHandle, name: &str) -> RawElement {
        self.found(window, |element| {
            element.name == name && element.role != Role::Text
        })
    }

    fn value(&mut self, window: WindowHandle, name: &str) -> String {
        self.named(window, name).value.unwrap_or_default()
    }

    fn told(&mut self) -> String {
        let window = self.window;
        self.found(window, |element| element.name.starts_with("told:"))
            .name
    }

    fn text(&mut self, window: WindowHandle, name: &str, text: &str) -> Result<(), Error> {
        let to = self.named(window, name).handle;
        let text = text.to_owned();
        self.platform.post(window, &Posted::Text { to, text })
    }

    fn key(&mut self, name: &str, key: Key, held: Modifiers) -> Result<(), Error> {
        let window = self.window;
        let to = self.named(window, name).handle;
        self.platform
            .post(window, &Posted::Key { to, key }.held(held))
    }

    /// Holds that no text and no key gets to the element called `name`.
    fn refuses(&mut self, name: &str, code: ErrorCode) {
        let (window, none) = (self.window, Modifiers::default());
        for posted in [
            self.text(window, name, "gs"),
            self.key(name, Key::Char('g'), none),
        ] {
            let refused = posted.expect_err(name);
            assert_eq!(refused.code, code, "{name}: {refused}");
            println!("RAN: {name}: {refused}");
        }
    }

    fn does(&mut self, name: &str, action: &ElementAction) {
        let window = self.window;
        let on = self.named(window, name).handle;
        self.platform.act(on, action).expect(name);
    }

    fn fields(&mut self) -> [ElementHandle; 3] {
        let read = self.read(self.window);
        let named = |name| all(&read).into_iter().find(|element| element.name == name);
        FIELDS.map(|name| named(name).expect(name).handle)
    }
}

/// Posts one message for `key` to `window` with none of offhand's checks, and
/// gives the app the time to do what it does with it.
fn unchecked(window: WindowHandle, message: u32, key: char) {
    let (window, key) = (HWND(window.0 as usize as *mut _), WPARAM(key as usize));
    // SAFETY: the call takes its arguments by value.
    let posted = unsafe { PostMessageW(Some(window), message, key, LPARAM(1)) };
    posted.expect("the window takes the message");
    sleep(Duration::from_millis(500));
}

fn each_character_is_in_the_field_asked(shell: &Path) {
    let person = watch();
    let job = Job::new();
    let mut tried = Tried::new(&job, shell, own_wpf::FIELDS);
    let window = tried.window;
    for run in 0..3 {
        let fields = tried.fields();
        let mut should = FIELDS.map(|_| String::new());
        let started = Instant::now();
        for (index, character) in ('a'..='z').cycle().take(300).enumerate() {
            let at = (index * 7 + index / 5) % 3;
            should[at].push(character);
            let (to, text) = (fields[at], character.to_string());
            let posted = tried.platform.post(window, &Posted::Text { to, text });
            posted.unwrap_or_else(|refused| panic!("{index}: {refused}"));
        }
        let took = started.elapsed();
        assert_eq!(FIELDS.map(|name| tried.value(window, name)), should);
        println!("RAN: 300 characters in turn in {took:.1?}, run {run}, each in its field");
        for name in FIELDS {
            tried.does(name, &ElementAction::SetValue(String::new()));
        }
    }
    let text = "héß→日本 😀 x: ".repeat(15);
    let started = Instant::now();
    tried.text(window, "Second", &text).expect("it is posted");
    let took = started.elapsed();
    assert_eq!(tried.value(window, "Second"), text);
    let count = text.chars().count();
    println!("RAN: {count} characters in {took:.1?}, whole");
    drop(job);
    drop(tried);
    println!(
        "RAN: theirs were theirs in {} looks",
        person.same_throughout()
    );
}

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn each_character_is_in_the_field_it_was_for() {
    each_character_is_in_the_field_asked(&own_wpf::powershell());
}

#[test]
#[ignore = "makes a desktop of its own and starts PowerShell 7 on it, where it is installed"]
fn each_character_is_in_the_field_it_was_for_in_the_wpf_of_dotnet() {
    match own_wpf::powershell_7() {
        Some(shell) => each_character_is_in_the_field_asked(&shell),
        None => println!("SKIPPED: PowerShell 7 is not installed"),
    }
}

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn no_character_goes_astray_and_no_key_presses_a_button() {
    let (none, person, job) = (Modifiers::default(), watch(), Job::new());
    let mut tried = Tried::new(&job, &own_wpf::powershell(), HARD);
    let window = tried.window;

    // A field that hands the keyboard on, that is off or only read, and what
    // is no field. One in a cell and one in a combo box come below.
    for name in ["Hands", "Soon", "Off", "Locked"] {
        tried.refuses(name, ErrorCode::Refused);
    }
    for name in ["Rich", "Table", "Written", "Pick", "Go"] {
        tried.refuses(name, ErrorCode::Unsupported);
    }
    for key in [NamedKey::Enter, NamedKey::Escape] {
        for name in ["First", "Lines"] {
            let refused = tried.key(name, Key::Named(key), none);
            assert_eq!(refused.expect_err(name).code, ErrorCode::Refused);
        }
    }
    for text in ["a\nb", "a\tb"] {
        let refused = tried.text(window, "Lines", text);
        assert_eq!(refused.expect_err(text).code, ErrorCode::Refused);
    }
    assert_eq!(tried.told(), "told:");
    for name in ["First", "Lines", "Locked", "Hands", "Soon"] {
        assert_eq!(tried.value(window, name), "", "{name}");
    }

    // The keyboard is moved to a button, and the field is locked, after "ab".
    tried
        .text(window, "Hops", "abgsgs")
        .expect("it is asked again");
    assert_eq!(tried.value(window, "Hops"), "abgsgs");
    let locks = tried.text(window, "Locks", "abgsgs");
    let locks = locks.expect_err("it can only be read by then");
    assert!(locks.message.contains("the first 2 characters"), "{locks}");
    assert_eq!(tried.value(window, "Locks"), "ab");
    assert_eq!(tried.told(), "told:");

    // Keys, one of them with Ctrl, and a password, which core asks about.
    tried.text(window, "First", "abc").expect("it is posted");
    for key in [NamedKey::Backspace, NamedKey::Home, NamedKey::Delete] {
        tried
            .key("First", Key::Named(key), none)
            .expect("it is posted");
    }
    assert_eq!(tried.value(window, "First"), "b");
    let ctrl = Modifiers::parse("ctrl").expect("it is a modifier");
    tried
        .key("First", Key::Char('a'), ctrl)
        .expect("it is posted");
    tried
        .key("First", Key::Char('x'), none)
        .expect("it is posted");
    assert_eq!(tried.value(window, "First"), "x");
    tried.text(window, "Secret", "ab").expect("it is posted");
    assert_eq!(tried.told(), "told: secret1 secret2");

    // The field of a combo box, and that of a cell that is being written.
    let inner = |element: &RawElement| element.role == Role::TextField && element.name.is_empty();
    let to = tried.found(window, inner).handle;
    let text = "Pe".to_owned();
    let refused = tried.platform.post(window, &Posted::Text { to, text });
    let refused = refused.expect_err("it would choose an option");
    assert_eq!(refused.code, ErrorCode::Unsupported);
    let holds = |element: &RawElement| element.capabilities.press && element.name == "Apples";
    let cell = tried.found(window, holds).handle;
    tried
        .platform
        .act(cell, &ElementAction::Press)
        .expect("a press writes it");
    let apples = |element: &RawElement| {
        element.role == Role::TextField && element.value.as_deref() == Some("Apples")
    };
    let to = tried.found(window, apples).handle;
    let text = "s".to_owned();
    let posted = tried.platform.post(window, &Posted::Text { to, text });
    let now = tried.platform.element(to).map(|cell| cell.value);
    println!("RAN: a cell that is being written: {posted:?}, and it holds {now:?}");

    // With a list, a menu and another window of the app open, and a dialog.
    tried.does("Pick", &ElementAction::Expand);
    assert_eq!(tried.named(window, "Pick").state.expanded, Some(true));
    tried.text(window, "First", "q").expect("it is posted");
    // Core posts nothing while a menu is open. Were it to, the field takes it.
    tried.does("Opens", &ElementAction::Press);
    let open = wait_for(|| (tried.platform.menu(window).ok()? == Menu::Keys).then_some(()));
    assert!(open.is_some(), "the menu opens");
    tried.text(window, "First", "q").expect("it is posted");
    assert_eq!(tried.value(window, "First"), "xqq");
    tried.does("Side", &ElementAction::Press);
    let beside = wait_for(|| {
        let windows = tried.platform.windows().ok()?.into_iter();
        let mut beside = windows.filter(|window| window.title == "beside");
        beside.next().map(|window| window.handle)
    });
    let beside = beside.expect("the other window shows");
    tried.text(beside, "Beside", "one").expect("it is posted");
    tried.text(window, "First", " two").expect("it is posted");
    tried
        .text(beside, "Beside", " three")
        .expect("it is posted");
    assert_eq!(tried.value(window, "First"), "xqq two");
    assert_eq!(tried.value(beside, "Beside"), "one three");
    tried.does("Asks", &ElementAction::Press);
    let modal = wait_for(|| tried.platform.owned(window).ok()?.first().copied());
    let modal = modal.expect("the dialog opens");
    let refused = tried.text(window, "First", "gs");
    let refused = refused.expect_err("the dialog would take it");
    assert!(refused.message.contains("dialog"), "{refused}");
    assert_eq!(tried.value(modal, "Asked"), "");
    tried.text(modal, "Asked", "in it").expect("it is posted");
    assert_eq!(tried.value(modal, "Asked"), "in it");

    assert_eq!(tried.value(window, "First"), "xqq two");
    assert_eq!(tried.told(), "told: secret1 secret2");

    // What is refused above, posted all the same: into the dialog, and on the
    // buttons.
    unchecked(window, WM_CHAR, 'm');
    assert_eq!(tried.value(modal, "Asked"), "in itm");
    let modal = HWND(modal.0 as usize as *mut _);
    // SAFETY: the call takes its arguments by value.
    let closed = unsafe { PostMessageW(Some(modal), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    closed.expect("the dialog takes the message");
    let gone = wait_for(|| tried.platform.owned(window).ok()?.is_empty().then_some(()));
    assert!(gone.is_some(), "the dialog stayed");
    // It is asked first, and has the keyboard when it is refused.
    tried.refuses("Locked", ErrorCode::Refused);
    unchecked(window, WM_CHAR, 'g');
    assert_eq!(tried.told(), "told: secret1 secret2 go");
    for (key, pressed) in [('\r', "go go"), ('\u{1b}', "go go stop")] {
        tried
            .key("First", Key::Named(NamedKey::Home), none)
            .expect("it is posted");
        unchecked(window, WM_KEYDOWN, key);
        assert_eq!(tried.told(), format!("told: secret1 secret2 {pressed}"));
    }
    drop(job);
    drop(tried);
    println!(
        "RAN: theirs were theirs in {} looks",
        person.same_throughout()
    );
}
