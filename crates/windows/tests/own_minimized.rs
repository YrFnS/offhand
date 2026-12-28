//! Background lines on a window that is minimized: one of Windows Forms and
//! one of WPF, each of .NET Framework and, where PowerShell 7 is installed, of
//! .NET, on a desktop of offhand's own and on the person's. Browsers have
//! theirs in `own_other_browsers`.
//! Ignored by default; run by hand with
//! `cargo test -p offhand-windows --test own_minimized -- --ignored --nocapture`.
//!
//! PowerShell makes the windows, in a job that ends with the test. Four come to
//! the person's desktop, one after the other, and are minimized there at once.

#![cfg(windows)]

#[allow(dead_code)]
mod own_browser_edge;
#[allow(dead_code)]
mod own_desk;
#[allow(dead_code)]
mod own_wpf;

use std::path::Path;
use std::thread::sleep;
use std::time::Duration;

use offhand_core::actions::{WindowChange, parse_batch};
use offhand_core::config::{Actions, Limits, Watch};
use offhand_core::desktop::Desktop;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::modes::Mode;
use offhand_core::perception::{Element, Role};
use offhand_core::platform::{Platform, WindowHandle, WindowState};
use offhand_core::safety::RiskRules;
use offhand_core::session::Session;
use offhand_windows::WindowsPlatform;
use own_browser_edge::{Job, start};
use own_desk::{in_front, on_the_persons_desktop, runs, same_front, wait_for};

/// The controls, by `put`, which each of the two scripts has its own of. The
/// first says how often the button was pressed.
const CONTROLS: &str = "$told = put 'Label' 'pressed 0'; $field = put 'TextBox' 'Field'; \
    $check = put 'CheckBox' 'Check'; $go = put 'Button' 'Go'; $script:times = 0; \
    $go.Add_Click({ $script:times++; name $told ('pressed ' + $script:times) }); \
    $list = put 'ListBox' 'List'; foreach ($row in 'one', 'two') { [void]$list.Items.Add($row) };";
const WPF: &str = "Add-Type -AssemblyName PresentationFramework; \
    $window = New-Object Windows.Window -Property @{ Title='stand-in'; Width=500; Height=500 }; \
    $panel = New-Object Windows.Controls.StackPanel; $window.Content = $panel; \
    function name($of, $name) { \
        [Windows.Automation.AutomationProperties]::SetName($of, $name) }; \
    function put($kind, $name) { $made = New-Object ('Windows.Controls.' + $kind); \
        name $made $name; [void]$panel.Children.Add($made); $made };";
const FORMS: &str = "Add-Type -AssemblyName System.Windows.Forms; \
    $form = New-Object Windows.Forms.Form -Property @{ Text='stand-in'; Width=500; Height=500 }; \
    $script:top = 5; function name($of, $name) { $of.AccessibleName = $name }; \
    function put($kind, $name) { $made = New-Object ('Windows.Forms.' + $kind) -Property @{ \
        AccessibleName=$name; Top=$script:top; Width=200 }; \
        $script:top += 35; $form.Controls.Add($made); $made };";
const SHOW_WPF: &str = "[void]$window.ShowDialog()";
const SHOW_FORMS: &str = "[Windows.Forms.Application]::Run($form)";

struct Desk {
    platform: WindowsPlatform,
    session: Session,
    window: WindowHandle,
    front: (usize, u32),
    _job: Job,
}

impl Desk {
    /// The window of `shell`, of WPF or of Windows Forms, on a desktop of its
    /// own or on the person's.
    fn new(shell: &Path, wpf: bool, on: Desktop) -> Self {
        let (wait, job) = (Duration::from_secs(5), Job::new());
        let platform = match on {
            Desktop::Own => WindowsPlatform::on_own_desktop(wait),
            Desktop::Person => WindowsPlatform::new(wait),
        };
        let mut platform = platform.expect("UI Automation starts on the desktop");
        let own = platform.own_desktop().map(str::to_owned);
        if own.is_some() {
            let shown = platform.show_own_desktop(&Watch::default());
            shown.expect("the watch window is made");
        }
        let script = if wpf { WPF } else { FORMS };
        let run = if wpf { SHOW_WPF } else { SHOW_FORMS };
        let arguments = format!("-NoProfile -Sta -Command \"{script} {CONTROLS} {run}\"");
        let desktop = own.as_deref().unwrap_or("Default");
        let process = start(&job, desktop, shell, &arguments).expect("the stand-in starts");
        let mut listed = || {
            let windows = platform.windows().expect("the desktop's windows");
            let found = windows.into_iter().find(|w| w.title == "stand-in");
            found.map(|window| window.handle)
        };
        // A minute: on GitHub's runner the two windows of WPF that PowerShell 7
        // shows here took up to 28 s together, and one alone more than 30.
        let window = (0..6).find_map(|_| wait_for(&mut listed));
        if window.is_none() {
            let alive = runs(process);
            println!("NO WINDOW: the stand-in's process still runs: {alive}");
        }
        let window = window.expect("the stand-in shows its window");
        let rules = RiskRules::new(&[], &[], &[]).expect("no rules are valid rules");
        let (limits, actions) = (Limits::default(), Actions::default());
        let session = Session::unbound(Mode::Background, rules, limits, actions);
        let mut session = session.on_desktop(on).expect("it takes the desktop");
        session.bind(window).expect("the session had none");
        Self {
            platform,
            session,
            window,
            front: in_front(),
            _job: job,
        }
    }

    /// Minimizes the window, as the person would: no background line does that
    /// on their desktop. It can have been the one in front there, and Windows
    /// then takes another.
    fn minimize(&mut self) {
        let small = Some(WindowChange::Minimize);
        let placed = self.platform.window(self.window, small);
        let placed = placed.expect("the window is minimized");
        assert_eq!(placed.state, WindowState::Minimized);
        sleep(Duration::from_secs(1));
        self.front = in_front();
    }

    fn runs(&mut self, lines: &str) -> Option<Error> {
        let number = self.session.observe(&mut self.platform);
        let number = number.expect("the window is read").0;
        let batch = parse_batch(lines, 10).expect("the lines parse");
        let ran = self.session.run(&mut self.platform, number, &batch);
        same_front(self.front);
        ran.expect("the batch runs").stopped.map(|stop| stop.error)
    }

    /// Runs `lines` and waits until an element called `name` `is` as they
    /// leave it. The window is minimized before and after when `small` is.
    fn does(&mut self, small: bool, lines: &str, name: &str, is: impl Fn(&Element) -> bool) {
        assert_eq!(self.runs(lines), None, "{lines}");
        let mut last = Vec::new();
        let held = wait_for(|| {
            let read = self.session.observe(&mut self.platform);
            last = read.expect("the window is read").1.elements().to_vec();
            let mut named = last.iter().filter(|e| e.name == name);
            named.any(&is).then_some(())
        });
        assert!(held.is_some(), "{lines}: {last:?}");
        let state = self.platform.window(self.window, None);
        let state = state.expect("the window is there").state;
        assert_eq!(state == WindowState::Minimized, small, "{lines}: {state:?}");
    }
}

/// What works in the window as it is, `small` or not. `pressed` is how often
/// its button was pressed before.
fn works(desk: &mut Desk, small: bool, pressed: u32) {
    let value = |value: &'static str| move |e: &Element| e.value.as_deref() == Some(value);
    desk.does(small, "set \"Field\" \"by set\"", "Field", value("by set"));
    let told = format!("pressed {}", pressed + 1);
    desk.does(small, "click \"Go\"", &told, |_| true);
    let box_is = |on: bool| move |e: &Element| e.state.checked == Some(on);
    desk.does(small, "check \"Check\"", "Check", box_is(true));
    desk.does(small, "uncheck \"Check\"", "Check", box_is(false));
    for row in ["two", "one"] {
        let line = format!("select \"{row}\"");
        let chosen = |e: &Element| e.role == Role::ListItem && e.state.selected == Some(true);
        desk.does(small, &line, row, chosen);
    }
}

fn minimized(shell: &Path, wpf: bool) {
    let kind = if wpf { "WPF" } else { "Windows Forms" };
    let mut desk = Desk::new(shell, wpf, Desktop::Own);
    works(&mut desk, false, 0);
    desk.minimize();
    works(&mut desk, true, 1);
    let lines = "set \"Field\" \"\"\nfocus \"Field\"\ntype \"typed é\"";
    if wpf {
        // WPF gives no element of a minimized window the keyboard.
        let refused = desk.runs(lines).expect("nothing is typed");
        assert_eq!(refused.code, ErrorCode::Refused, "{refused}");
        desk.does(true, "click \"Go\"", "Field", |e| {
            e.value.as_deref() == Some("")
        });
    } else {
        desk.does(true, lines, "Field", |e| {
            e.value.as_deref() == Some("typed é")
        });
    }
    drop(desk);
    let on = shell.to_owned();
    on_the_persons_desktop(move || {
        let mut desk = Desk::new(&on, wpf, Desktop::Person);
        desk.minimize();
        works(&mut desk, true, 0);
    });
    println!(
        "RAN: {kind} of {}, minimized on both desktops",
        shell.display()
    );
}

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell there and on the real one"]
fn a_minimized_window_of_net_framework_is_worked() {
    for wpf in [false, true] {
        minimized(&own_wpf::powershell(), wpf);
    }
}

#[test]
#[ignore = "makes a desktop of its own and starts PowerShell 7 there and on the real one, where it is installed"]
fn a_minimized_window_of_dotnet_is_worked() {
    let Some(shell) = own_wpf::powershell_7() else {
        println!("SKIPPED: PowerShell 7 is not installed");
        return;
    };
    for wpf in [false, true] {
        minimized(&shell, wpf);
    }
}
