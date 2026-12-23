//! A list that makes only the rows on screen, on a desktop of offhand's
//! own: the snapshot says that it goes on, and `set` with the name of a row
//! that no snapshot holds brings that row on screen and chooses it. That
//! the safety gate judges the name as a click on the row is tested in core
//! (`gate_tests`). Ignored by default; run by hand with
//! `cargo test -p offhand-windows --test own_long_list -- --ignored --nocapture`.
//!
//! The app is a WPF window (`own_wpf`). Nothing of it comes to the person's
//! desktop, and nothing posts input: every line goes through accessibility.

#![cfg(windows)]

#[allow(dead_code)]
mod own_browser_edge;
#[allow(dead_code)]
mod own_desk;
mod own_wpf;

use std::time::{Duration, Instant};

use offhand_core::actions::parse_batch;
use offhand_core::config::{Actions, Limits};
use offhand_core::desktop::Desktop;
use offhand_core::error::ErrorCode;
use offhand_core::modes::Mode;
use offhand_core::perception::{Element, Filter, Role};
use offhand_core::safety::RiskRules;
use offhand_core::session::Session;
use offhand_windows::WindowsPlatform;
use own_browser_edge::Job;
use own_desk::{in_front, same_front, wait_for};

/// 500 rows; two of one name, which are items of their own, since WPF takes
/// two equal strings for one item; and two that get another name while they
/// are brought on screen: "Plum" when the list makes its element, and "Pear"
/// when that is then scrolled into view, which is the last thing done before
/// a row is chosen. No name may match a risk rule: offhand would ask about
/// it on the person's desktop.
const SCRIPT: &str = "$list = New-Object Windows.Controls.ListBox -Property @{ Height=300 }; \
    foreach ($n in 1..500) { [void]$list.Items.Add('Row ' + $n) }; \
    foreach ($n in 'Twin','Twin') { \
        $twin = New-Object Windows.Controls.ListBoxItem -Property @{ Content=$n }; \
        [void]$list.Items.Add($twin) }; \
    $plum = New-Object Windows.Controls.ListBoxItem -Property @{ Content='Plum' }; \
    $plum.Add_RequestBringIntoView({ $plum.Content = 'Apple' }); \
    $list.Items.Insert(200, $plum); \
    $pear = New-Object Windows.Controls.ListBoxItem -Property @{ Content='Pear' }; \
    $pear.Add_RequestBringIntoView({ \
        if ($pear.Tag) { $pear.Content = 'Grape' }; $pear.Tag = 1 }); \
    [void]$list.Items.Add($pear); \
    [void]$panel.Children.Add($list)";

/// A background session on the window, and what it last read.
struct Desk {
    platform: WindowsPlatform,
    session: Session,
    number: u64,
    elements: Vec<Element>,
    text: String,
}

impl Desk {
    fn read(&mut self) {
        let started = Instant::now();
        let read = self.session.observe(&mut self.platform);
        let (number, snapshot) = read.expect("the window is read");
        let view = snapshot.view(&Filter::default(), &Limits::default());
        self.text = view.expect("no subtree is named").to_text();
        (self.number, self.elements) = (number, snapshot.elements().to_vec());
        println!("READ in {:?}\n{}", started.elapsed(), self.text);
    }

    fn list(&self) -> &Element {
        let list = self.elements.iter().find(|e| e.role == Role::List);
        list.expect("the window has a list")
    }

    /// Runs `set` with `name` on the list, and gives the code and the
    /// message of what stopped it.
    fn set(&mut self, name: &str) -> Result<(), (ErrorCode, String)> {
        let line = format!("set #{} \"{name}\"", self.list().id);
        let batch = parse_batch(&line, 1).expect("the line parses");
        let started = Instant::now();
        let ran = self
            .session
            .run(&mut self.platform, self.number, &batch)
            .expect("the batch is taken");
        println!("{line}: {:?}, {:?}", started.elapsed(), ran.stopped);
        self.read();
        ran.stopped
            .map_or(Ok(()), |stop| Err((stop.error.code, stop.error.message)))
    }

    /// The row called `name`, when the snapshot holds it and it is chosen.
    fn chosen(&self, name: &str) -> bool {
        let mut rows = self.elements.iter().filter(|e| e.role == Role::ListItem);
        rows.any(|row| row.name == name && row.state.selected == Some(true))
    }
}

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn a_row_no_snapshot_holds_is_brought_on_screen_by_its_name() {
    let front = in_front();
    let mut platform = WindowsPlatform::on_own_desktop(Duration::from_secs(5))
        .expect("Windows makes a desktop and UI Automation starts");
    let job = Job::new();
    let window = own_wpf::show(&mut platform, &job, SCRIPT);
    let rules = RiskRules::new(&[], &[], &[]).expect("no rules are valid rules");
    let (limits, actions) = (Limits::default(), Actions::default());
    let session = Session::unbound(Mode::Background, rules, limits, actions);
    let mut session = session.on_desktop(Desktop::Own).expect("background mode");
    session.bind(window).expect("the session had none");
    let mut desk = Desk {
        platform,
        session,
        number: 0,
        elements: Vec::new(),
        text: String::new(),
    };
    let filled = wait_for(|| {
        desk.read();
        desk.text.contains("\"Row 1\"").then_some(())
    });
    assert!(filled.is_some(), "the list fills with rows");
    // It goes on, and says so.
    assert_eq!(desk.list().state.scrolled, Some(0));
    assert!(desk.text.contains(" set scroll 0%"), "{}", desk.text);
    assert!(!desk.text.contains("\"Row 400\""), "a row off screen");

    assert_eq!(desk.set("Row 400"), Ok(()));
    assert!(desk.chosen("Row 400"), "{}", desk.text);
    assert!(matches!(desk.list().state.scrolled, Some(1..=99)));

    // Nothing is chosen when the name is of no row, or of two.
    for (name, why) in [("Row 4000", "no row of exactly"), ("Twin", "more than one")] {
        let (code, message) = desk.set(name).expect_err("nothing is chosen");
        assert_eq!(code, ErrorCode::StaleRef);
        assert!(message.contains(why), "{message}");
        assert!(desk.chosen("Row 400"), "{name}: {}", desk.text);
    }
    // Nor when the row that comes on screen is not the one that was named,
    // and so not the one the gate judged.
    for (name, now) in [("Plum", "Apple"), ("Pear", "Grape")] {
        let (code, message) = desk.set(name).expect_err("nothing is chosen");
        assert_eq!(code, ErrorCode::StaleRef);
        assert!(message.contains("another name"), "{message}");
        assert!(!desk.chosen(now), "{name}: {}", desk.text);
    }
    // Up again, to a row whose element the app kept from before.
    assert_eq!(desk.set("Row 2"), Ok(()));
    assert!(desk.chosen("Row 2"), "{}", desk.text);
    assert!(matches!(desk.list().state.scrolled, Some(0..=1)));
    drop(job);
    drop(desk);
    same_front(front);
}
