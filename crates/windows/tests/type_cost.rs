//! What a long `type` line of drive mode costs, and how much of it is the
//! listing of the windows before each character. Ignored by default. It
//! types for real, so run it by hand and leave the mouse and the keyboard
//! alone meanwhile:
//! `cargo test -p offhand-windows --test type_cost -- --ignored --nocapture`.
//!
//! It types into a window of its own, which Windows PowerShell makes. The
//! line is typed twice: as a session types it, and with the listing answered
//! from memory, which nothing but this test does. What each call of the
//! platform took is printed for both. 1000 characters are typed, or as many
//! as the variable `CHARACTERS` says.

#![cfg(windows)]

use std::collections::BTreeMap;
use std::os::windows::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::actions::{Key, WindowChange, parse_batch};
use offhand_core::config::{Actions, Drive, Limits};
use offhand_core::error::Error;
use offhand_core::modes::Mode;
use offhand_core::perception::{Bounds, Role};
use offhand_core::platform::{
    Answer, App, CaptureTarget, Captured, Display, ElementAction, ElementHandle, InputEvent,
    MadeBy, Menu, OpenTarget, PersonInput, PersonWatch, Placed, Platform, RawElement, ReadPresses,
    Window, WindowHandle,
};
use offhand_core::safety::RiskRules;
use offhand_core::session::Session;
use offhand_windows::WindowsPlatform;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

/// A window with one field, and as many small ones beside it as `EXTRA`.
const WINDOWS: &str = "Add-Type -AssemblyName System.Windows.Forms; \
    for ($at = 0; $at -lt EXTRA; $at++) { \
        $small = New-Object Windows.Forms.Form -Property @{ \
            Text='beside'; Width=120; Height=80; StartPosition='Manual'; Left=600; Top=8 * $at }; \
        $small.Show() }; \
    $form = New-Object Windows.Forms.Form -Property @{ \
        Text='offhand typing'; Width=500; Height=400; StartPosition='Manual'; Left=20; Top=20 }; \
    $field = New-Object Windows.Forms.TextBox -Property @{ \
        AccessibleName='Field'; Multiline=$true; Dock='Fill'; MaxLength=0 }; \
    $form.Controls.Add($field); $form.Add_Shown({ $form.Activate() }); \
    [Windows.Forms.Application]::Run($form)";

/// The process that shows the windows, stopped when the test ends.
struct Shown(Child);

impl Drop for Shown {
    fn drop(&mut self) {
        _ = self.0.kill();
        _ = self.0.wait();
    }
}

/// The Windows platform, with what each kind of call took in all. While
/// `known` is set, a listing is answered with it.
struct Timed {
    platform: WindowsPlatform,
    spent: BTreeMap<&'static str, (u32, Duration)>,
    known: Option<Vec<Window>>,
}

impl Timed {
    fn note(&mut self, name: &'static str, began: Instant) {
        let (times, spent) = self.spent.entry(name).or_default();
        *times += 1;
        *spent += began.elapsed();
    }

    /// Prints what the calls took, the dearest first, and forgets it.
    fn print(&mut self) {
        let mut spent: Vec<_> = std::mem::take(&mut self.spent).into_iter().collect();
        spent.sort_by_key(|(_, (_, spent))| std::cmp::Reverse(*spent));
        for (name, (times, spent)) in spent {
            let each = spent.as_secs_f64() * 1e6 / f64::from(times);
            println!("  {name:14} {times:6} times, {spent:9.2?} in all, {each:7.0} us each");
        }
    }
}

macro_rules! passed_on {
    ($($name:ident($($argument:ident: $kind:ty),*) -> $gives:ty;)*) => {$(
        fn $name(&mut self, $($argument: $kind),*) -> $gives {
            let began = Instant::now();
            let answer = self.platform.$name($($argument),*);
            self.note(stringify!($name), began);
            answer
        }
    )*};
}

/// Every call a drive line of keys makes, and the few a platform must have.
impl Platform for Timed {
    fn windows(&mut self) -> Result<Vec<Window>, Error> {
        if let Some(known) = &self.known {
            return Ok(known.clone());
        }
        let began = Instant::now();
        let listed = self.platform.windows();
        self.note("windows", began);
        listed
    }

    fn read_presses_by(&mut self, reader: &ReadPresses) {
        self.platform.read_presses_by(reader);
    }

    passed_on! {
        snapshot(window: WindowHandle) -> Result<RawElement, Error>;
        glance(window: WindowHandle) -> Result<Option<RawElement>, Error>;
        moved(window: WindowHandle) -> Result<Option<bool>, Error>;
        owned(window: WindowHandle) -> Result<Vec<WindowHandle>, Error>;
        owners(window: WindowHandle) -> Result<Vec<WindowHandle>, Error>;
        made_by(window: WindowHandle) -> MadeBy;
        keyboard_in(window: WindowHandle) -> Result<WindowHandle, Error>;
        menu(window: WindowHandle) -> Result<Menu, Error>;
        focused(window: WindowHandle) -> Result<Option<RawElement>, Error>;
        element(element: ElementHandle) -> Result<RawElement, Error>;
        text(element: ElementHandle, most: usize) -> Result<Option<String>, Error>;
        act(element: ElementHandle, action: &ElementAction) -> Result<(), Error>;
        act_in_drive(on: ElementHandle, action: &ElementAction) -> Result<(), Error>;
        input(event: &InputEvent) -> Result<(), Error>;
        confirm(question: &str, wait: Duration) -> Result<Answer, Error>;
        presses(key: Key) -> Result<Vec<Instant>, Error>;
        capture(target: CaptureTarget) -> Result<Captured, Error>;
        apps() -> Result<Vec<App>, Error>;
        displays() -> Result<Vec<Display>, Error>;
        open(target: &OpenTarget, names: usize) -> Result<(), Error>;
        person_input(watch: PersonWatch) -> Result<Option<PersonInput>, Error>;
        pictured(window: WindowHandle, whole: Bounds) -> Bounds;
        window(window: WindowHandle, to: Option<WindowChange>) -> Result<Placed, Error>;
        restore_takes_front() -> bool;
    }
}

/// Asks again until `ask` answers or 30 seconds have passed.
fn wait_for<T>(mut ask: impl FnMut() -> Option<T>) -> Option<T> {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let answer = ask();
        if answer.is_some() || Instant::now() > deadline {
            return answer;
        }
        sleep(Duration::from_millis(100));
    }
}

/// Shows the windows with `extra` small ones, and gives the one to type in.
fn show(platform: &mut Timed, extra: usize) -> (Shown, WindowHandle) {
    let script = WINDOWS.replace("EXTRA", &extra.to_string());
    let shown = Command::new("powershell.exe")
        .args(["-NoProfile", "-Sta", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW.0)
        .stdin(Stdio::null())
        .spawn()
        .expect("Windows ships PowerShell");
    let shown = Shown(shown);
    let listed = wait_for(|| {
        let windows = platform.windows().expect("the windows are listed");
        let beside = windows.iter().filter(|w| w.title == "beside").count();
        let ours = windows.iter().find(|w| w.title == "offhand typing")?;
        (beside == extra).then_some(ours.handle)
    });
    (shown, listed.expect("the windows are shown"))
}

fn runs(session: &mut Session, platform: &mut Timed, lines: &str) -> Duration {
    let number = session.observe(platform).expect("the window is read").0;
    let batch = parse_batch(lines, 10).expect("the lines parse");
    platform.spent.clear();
    let began = Instant::now();
    let ran = session.run(platform, number, &batch);
    let took = began.elapsed();
    assert_eq!(ran.expect("the batch runs").stopped, None);
    took
}

/// Types `text` in a new window, and gives how long the line took.
fn typed(text: &str, extra: usize, listing: bool) -> Duration {
    let platform = WindowsPlatform::new(Duration::from_secs(5));
    let mut platform = Timed {
        platform: platform.expect("UI Automation starts on a desktop"),
        spent: BTreeMap::new(),
        known: None,
    };
    let (_shown, window) = show(&mut platform, extra);
    let rules = RiskRules::new(&[], &[], &[]).expect("no rules are valid rules");
    let session = Session::unbound(Mode::Drive, rules, Limits::default(), Actions::default());
    // Windows does not give the front to a program in the background, as this
    // is after other tests, without a key.
    let drive = Drive {
        front_tap: true,
        ..Drive::default()
    };
    let mut session = session.with_person(&drive);
    session.bind(window).expect("the session had none");
    runs(&mut session, &mut platform, "window front");
    runs(&mut session, &mut platform, "focus \"Field\"");
    let line = format!("type \"{text}\"");
    if !listing {
        let listed = platform.windows().expect("the windows are listed");
        assert!(listed.iter().any(|w| w.handle == window && w.focused));
        platform.known = Some(listed);
    }
    let took = runs(&mut session, &mut platform, &line);
    let (count, windows) = (text.chars().count(), extra + 1);
    let each = took.as_secs_f64() * 1000.0 / count as f64;
    let how = if listing { "with" } else { "without" };
    println!(
        "RAN: {count} characters {how} the listing, {windows} windows of the test: {took:.2?}, \
         {each:.2} ms each"
    );
    platform.print();
    platform.known = None;
    let read = platform.snapshot(window).expect("the window is read");
    let field = read.children.iter().find(|e| e.role == Role::TextField);
    let field = field.expect("the window has its field").handle;
    let whole = platform.text(field, text.len() + 1);
    let whole = whole.expect("the field is read").expect("it holds text");
    assert!(whole == text, "the field holds {} characters", whole.len());
    took
}

/// `count` characters in words of `word` letters, or one word for 0.
fn text(count: usize, word: usize) -> String {
    let letters = ('a'..='z').cycle().take(count).enumerate();
    let spaced = |(at, letter)| match word {
        0 => letter,
        _ if at % (word + 1) == word => ' ',
        _ => letter,
    };
    letters.map(spaced).collect()
}

fn characters() -> usize {
    let asked = std::env::var("CHARACTERS").ok();
    asked.map_or(1000, |asked| asked.parse().expect("CHARACTERS is a number"))
}

#[test]
#[ignore = "types with the real keyboard into windows of its own"]
fn what_the_listing_before_each_character_costs() {
    let text = text(characters(), 0);
    let with = typed(&text, 0, true);
    let without = typed(&text, 0, false);
    let share = 100.0 - 100.0 * without.as_secs_f64() / with.as_secs_f64();
    println!("RAN: the line is {share:.0} % shorter without the listing");
}

#[test]
#[ignore = "types with the real keyboard into windows of its own"]
fn what_it_costs_with_forty_windows_more_and_with_words() {
    let count = characters() / 5;
    typed(&text(count, 0), 40, true);
    typed(&text(count, 0), 40, false);
    typed(&text(count, 5), 0, true);
}
