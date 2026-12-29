//! What one click by name costs beside a table of 500 rows, on a desktop of
//! offhand's own: the line through a session and the reads that follow it
//! before its caller is answered, held against one read of the window
//! (issue 198). Ignored by default; run by hand with
//! `cargo test -p offhand-windows --test own_click_cost -- --ignored --nocapture`.
//!
//! The window is one of Windows Forms that Windows PowerShell makes: the
//! table, a button "Count" that counts its presses in a label, and a button
//! "Still" that does nothing. Nothing of it comes to the person's desktop.
//!
//! Every request to the platform is noted with the time it took, so a click
//! says how often it read the whole window, and the clicks of a button say
//! what each kind of request took in them. At the end the window is read
//! twice at rest and looked at twice, and the test says whether those agree:
//! where they do not, nothing short of a read says that the window is as it
//! was. Every time is printed and none is held to anything: a busy machine
//! is slow.

#![cfg(windows)]

#[allow(dead_code)]
mod own_browser_edge;
#[allow(dead_code)]
mod own_desk;
#[allow(dead_code)]
mod own_forms;

use std::time::{Duration, Instant};

use offhand_core::actions::{Key, WindowChange, parse_batch};
use offhand_core::config::{Actions, Limits, Watch};
use offhand_core::desktop::Desktop;
use offhand_core::error::Error;
use offhand_core::modes::Mode;
use offhand_core::perception::Bounds;
use offhand_core::platform::{
    Ahead, Answer, App, CaptureTarget, Captured, Clipboard, Display, Drawing, ElementAction,
    ElementHandle, InputEvent, MadeBy, Menu, OpenTarget, PersonInput, PersonWatch, Placed,
    Platform, Posted, RawElement, ReadPresses, Started, Window, WindowHandle,
};
use offhand_core::safety::RiskRules;
use offhand_core::session::Session;
use offhand_windows::WindowsPlatform;
use own_browser_edge::{Job, start};
use own_desk::{in_front, same_front};

/// How often the window is read, and how often each button is clicked.
const TIMES: usize = 6;

/// No name in it may match a risk rule.
const WINDOW: &str = "Add-Type -AssemblyName System.Windows.Forms; \
    $form = New-Object Windows.Forms.Form -Property @{ Text='stand-in'; Width=520; Height=440 }; \
    $count = New-Object Windows.Forms.Button -Property @{ Text='Count'; Left=8; Top=6; Width=90 }; \
    $still = New-Object Windows.Forms.Button -Property @{ Text='Still'; Left=108; Top=6; Width=90 }; \
    $label = New-Object Windows.Forms.Label -Property @{ \
        Text='Counted 0'; Left=210; Top=10; Width=200 }; \
    $count.Add_Click({ $form.Tag = 1 + $form.Tag; $label.Text = 'Counted ' + $form.Tag }); \
    $table = New-Object Windows.Forms.DataGridView -Property @{ \
        Left=8; Top=40; Width=480; Height=340; AllowUserToAddRows=$false }; \
    foreach ($name in 'City', 'Note', 'Kind') { [void]$table.Columns.Add($name, $name) }; \
    foreach ($n in 1..500) { [void]$table.Rows.Add('City ' + $n, 'Note ' + $n, 'Kind ' + $n) }; \
    $form.Controls.AddRange(@($count, $still, $label, $table)); \
    [Windows.Forms.Application]::Run($form)";

/// The platform, with every request to it noted: its name and its time.
struct Counted {
    on: WindowsPlatform,
    asked: Vec<(&'static str, Duration)>,
}

impl Counted {
    fn timed<T>(&mut self, what: &'static str, ask: impl FnOnce(&mut WindowsPlatform) -> T) -> T {
        let began = Instant::now();
        let answer = ask(&mut self.on);
        self.asked.push((what, began.elapsed()));
        answer
    }
}

/// Passes each method on as it is, and notes it. The list has to hold every
/// method of `Platform` but the two below it: one that is left out here would
/// answer as a platform that cannot.
macro_rules! passed_on {
    ($($name:ident($($given:ident: $kind:ty),*) -> $answer:ty;)*) => {
        $(fn $name(&mut self, $($given: $kind),*) -> $answer {
            self.timed(stringify!($name), |on| on.$name($($given),*))
        })*
    };
}

impl Platform for Counted {
    passed_on! {
        windows() -> Result<Vec<Window>, Error>;
        snapshot(window: WindowHandle) -> Result<RawElement, Error>;
        glance(window: WindowHandle) -> Result<Option<RawElement>, Error>;
        moved(window: WindowHandle) -> Result<Option<bool>, Error>;
        owned(window: WindowHandle) -> Result<Vec<WindowHandle>, Error>;
        owners(window: WindowHandle) -> Result<Vec<WindowHandle>, Error>;
        keyboard_in(window: WindowHandle) -> Result<WindowHandle, Error>;
        popup_at(window: WindowHandle, x: i32, y: i32) -> Result<bool, Error>;
        display_number() -> Option<u16>;
        made_by(window: WindowHandle) -> MadeBy;
        menu(window: WindowHandle) -> Result<Menu, Error>;
        focused(window: WindowHandle) -> Result<Option<RawElement>, Error>;
        element(element: ElementHandle) -> Result<RawElement, Error>;
        text(element: ElementHandle, most: usize) -> Result<Option<String>, Error>;
        act(element: ElementHandle, action: &ElementAction) -> Result<(), Error>;
        act_in_drive(on: ElementHandle, action: &ElementAction) -> Result<(), Error>;
        input(event: &InputEvent) -> Result<(), Error>;
        pointer() -> Result<(i32, i32), Error>;
        confirm(question: &str, wait: Duration) -> Result<Answer, Error>;
        presses(key: Key) -> Result<Vec<Instant>, Error>;
        read_presses_by(reader: &ReadPresses) -> ();
        ahead(window: WindowHandle) -> Option<Ahead>;
        capture(target: CaptureTarget) -> Result<Captured, Error>;
        apps() -> Result<Vec<App>, Error>;
        displays() -> Result<Vec<Display>, Error>;
        open(target: &OpenTarget, names: usize) -> Result<(), Error>;
        notes() -> Vec<String>;
        person_input(watch: PersonWatch) -> Result<Option<PersonInput>, Error>;
        shows_at(window: WindowHandle, x: i32, y: i32) -> Result<bool, Error>;
        pictured(window: WindowHandle, whole: Bounds) -> Bounds;
        element_at(window: WindowHandle, x: i32, y: i32) -> Result<Option<RawElement>, Error>;
        said_at(on: WindowHandle, x: i32, y: i32) -> Result<Vec<RawElement>, Error>;
        shown_to_person() -> bool;
        show_to_person(watch: &Watch) -> Result<(), Error>;
        post(window: WindowHandle, what: &Posted) -> Result<(), Error>;
        page(window: WindowHandle, element: ElementHandle) -> Result<Option<String>, Error>;
        window(window: WindowHandle, to: Option<WindowChange>) -> Result<Placed, Error>;
        file_dialog(window: WindowHandle, named: Option<&str>)
            -> Result<Option<WindowHandle>, Error>;
        close(window: WindowHandle) -> Result<(), Error>;
        draw(drawing: &Drawing) -> Result<(), Error>;
        restore_takes_front() -> bool;
    }

    fn started(&self, name: Option<&str>) -> Option<Started> {
        self.on.started(name)
    }

    fn clipboard(&mut self) -> Result<&mut dyn Clipboard, Error> {
        self.on.clipboard()
    }
}

/// The reads of a whole window among `asked`, each with its time, and how
/// many other requests there were and what they took together.
fn told(asked: &[(&'static str, Duration)]) -> String {
    let whole = |(what, _): &&(&str, Duration)| ["snapshot", "glance"].contains(what);
    let reads: Vec<_> = asked.iter().filter(whole).collect();
    let rest: Vec<_> = asked.iter().filter(|one| !whole(one)).collect();
    let rest_took: Duration = rest.iter().map(|(_, took)| *took).sum();
    let reads: Vec<_> = (reads
        .iter()
        .map(|(what, took)| format!("{what} {took:.2?}")))
    .collect();
    format!(
        "{} whole reads [{}], {} other requests in {rest_took:.2?}",
        reads.len(),
        reads.join(", "),
        rest.len()
    )
}

/// Puts `one` with the others of its `name`, in the order the names came.
fn put(to: &mut Vec<(String, Vec<Duration>)>, name: String, one: Duration) {
    match to.iter_mut().find(|(known, _)| *known == name) {
        Some((_, all)) => all.push(one),
        None => to.push((name, vec![one])),
    }
}

/// The parts of `took`, the time in which `asked` was asked: each kind of
/// request with how often it came and what those took together, and the rest,
/// which went to no request: a pause, and what offhand does itself.
fn parts(of: &str, asked: &[(&'static str, Duration)], took: Duration) -> Vec<(String, Duration)> {
    let mut kinds = Vec::new();
    for (what, time) in asked {
        put(&mut kinds, (*what).to_owned(), *time);
    }
    let requests: Duration = asked.iter().map(|(_, time)| *time).sum();
    let named = |(what, times): (String, Vec<Duration>)| {
        (format!("{of}, {what} x{}", times.len()), times.iter().sum())
    };
    let rest = (format!("{of}, no request"), took.saturating_sub(requests));
    kinds.into_iter().map(named).chain([rest]).collect()
}

#[test]
fn the_parts_of_a_time_are_its_kinds_of_request_and_the_rest() {
    let millis = Duration::from_millis;
    let asked = [
        ("owned", millis(1)),
        ("snapshot", millis(30)),
        ("owned", millis(2)),
    ];
    let wanted = [
        ("in the line, owned x2", 3),
        ("in the line, snapshot x1", 30),
        ("in the line, no request", 7),
    ];
    let wanted = wanted.map(|(part, took)| (part.to_owned(), millis(took)));
    assert_eq!(parts("in the line", &asked, millis(40)), wanted);
}

fn median(took: &mut [Duration]) -> Duration {
    took.sort();
    (took[(took.len() - 1) / 2] + took[took.len() / 2]) / 2
}

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn what_a_click_beside_a_table_of_500_rows_costs() {
    let front = in_front();
    let wait = Duration::from_millis(Limits::default().request_millis.into());
    let mut platform = WindowsPlatform::on_own_desktop(wait)
        .expect("Windows makes a desktop and UI Automation starts");
    let desktop = platform.own_desktop().expect("it has one").to_owned();
    let job = Job::new();
    let arguments = format!("-NoProfile -Sta -Command \"{WINDOW}\"");
    start(&job, &desktop, &own_forms::shell(), &arguments).expect("the stand-in starts");
    let window = own_forms::listed(&mut platform, "stand-in");
    let mut platform = Counted {
        on: platform,
        asked: Vec::new(),
    };
    let rules = RiskRules::new(&[], &[], &[]).expect("no rules are valid rules");
    let (limits, actions) = (Limits::default(), Actions::default());
    let session = Session::unbound(Mode::Background, rules, limits, actions);
    let mut session = session.on_desktop(Desktop::Own).expect("background mode");
    session.bind(window).expect("the session had none");

    let (mut reads, mut number, mut elements) = (Vec::new(), 0, 0);
    for _ in 0..TIMES {
        let began = Instant::now();
        let (read, snapshot) = session.observe(&mut platform).expect("the window is read");
        reads.push(began.elapsed());
        (number, elements) = (read, snapshot.elements().len());
    }
    assert!(elements > 2000, "the table has its rows: {elements}");
    let read = median(&mut reads);
    println!(
        "RAN: {elements} elements, one read: least {:.2?}, median {read:.2?}, most {:.2?}",
        reads[0],
        reads[TIMES - 1]
    );

    for name in ["Count", "Still"] {
        let (mut clicks, mut measured) = (Vec::new(), Vec::new());
        for click in 1..=TIMES {
            platform.asked.clear();
            let batch = parse_batch(&format!("click \"{name}\""), 1).expect("the line parses");
            let began = Instant::now();
            let ran = session.run(&mut platform, number, &batch);
            let (line, in_line) = (began.elapsed(), platform.asked.len());
            let ran = ran.expect("the batch is taken");
            assert!(ran.stopped.is_none(), "{:?}", ran.stopped);
            // What follows a batch before its caller is answered (`act`).
            let settled = session.settle_on_screen(&mut platform);
            let whole = began.elapsed();
            let settled = settled.expect("the window is read");
            let (same, on_screen_only) = (settled.same, settled.on_screen_only);
            number = settled.number;
            if name == "Count" {
                let counted = format!("Counted {click}");
                let said = settled.snapshot.elements().iter();
                assert!(said.into_iter().any(|e| e.name == counted), "{counted}");
            }
            println!(
                "RAN: click \"{name}\" {click}: {whole:.2?}; the line {line:.2?}, {:?}, {}; \
                 then, same {same}, on screen only {on_screen_only}, {}",
                ran.screen,
                told(&platform.asked[..in_line]),
                told(&platform.asked[in_line..]),
            );
            clicks.push(whole);
            let (in_it, after) = platform.asked.split_at(in_line);
            let of_line = parts("in the line", in_it, line);
            for (part, took) in of_line
                .into_iter()
                .chain(parts("after it", after, whole - line))
            {
                put(&mut measured, part, took);
            }
        }
        // A part that not every click has says in how many it was.
        for (part, took) in &mut measured {
            took.sort();
            println!(
                "RAN: click \"{name}\", {part}: least {:.2?}, most {:.2?}, in {} clicks",
                took[0],
                took[took.len() - 1],
                took.len()
            );
        }
        let click = median(&mut clicks);
        println!(
            "RAN: click \"{name}\" {TIMES} times: least {:.2?}, median {click:.2?}, most {:.2?}; \
             a read of the window has the median {read:.2?}",
            clicks[0],
            clicks[TIMES - 1]
        );
    }
    // The window at rest: whether two reads of it list the same, and what a
    // look says of it after a read (`Platform::moved`), and the look after.
    let mut at_rest = || {
        let read = session.observe(&mut platform).expect("the window is read");
        read.1.elements().to_vec()
    };
    let (one, other) = (at_rest(), at_rest());
    let differ = one.iter().zip(&other).filter(|(one, other)| one != other);
    let differ = differ.count();
    let mut look = || {
        let began = Instant::now();
        let moved = platform.moved(window).expect("the window is looked at");
        format!("{moved:?} in {:.2?}", began.elapsed())
    };
    let (first, second) = (look(), look());
    println!(
        "RAN: at rest, two reads differ in {differ} of {} elements; a look after a read says \
         moved {first}, and the next one {second}",
        one.len()
    );
    drop(job);
    same_front(front);
}
