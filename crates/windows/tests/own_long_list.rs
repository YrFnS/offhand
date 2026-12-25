//! A list that makes only the rows on screen, on a desktop of offhand's
//! own: the snapshot says that it goes on, and `set` with the name of a row
//! that no snapshot holds brings that row on screen and chooses it. That
//! the safety gate judges the name as a click on the row is tested in core
//! (`gate_tests`). Ignored by default; run by hand with
//! `cargo test -p offhand-windows --test own_long_list -- --ignored --nocapture`.
//!
//! And a list with columns of the system's own controls, longer than one
//! request can read with all it has, beside a long rich text: at the default
//! limits the window is read, and a row either has its columns or says that
//! they were not read. The same holds for a list that gets rows while it is
//! read: no row has the columns of another one.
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
use offhand_core::perception::{Element, Filter, Role, Snapshot};
use offhand_core::platform::Platform;
use offhand_core::safety::RiskRules;
use offhand_core::session::Session;
use offhand_windows::WindowsPlatform;
use own_browser_edge::Job;
use own_desk::{in_front, same_front, wait_for};

/// 500 rows; two of one name, which are items of their own, since WPF takes
/// two equal strings for one item; and two that get another name while they
/// are brought on screen: "Plum" when the list makes its element, and "Pear"
/// when that is then scrolled into view, which is the last thing done before
/// a row is chosen. "Kiwi" and "Fig" get a second row of their name on top at
/// those same two moments. No name may match a risk rule: offhand would ask about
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
    foreach ($n in 'Fig','Kiwi') { \
        $one = New-Object Windows.Controls.ListBoxItem -Property @{ Content=$n }; \
        $one.Add_RequestBringIntoView({ param($one) \
            if (-not $one.Tag) { $one.Tag = 1; \
                $list.Items.Insert(0, (New-Object Windows.Controls.ListBoxItem \
                    -Property @{ Content=$one.Content })) } }); \
        if ($n -eq 'Kiwi') { $list.Items.Insert(100, $one) } \
        else { [void]$list.Items.Add($one) } }; \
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
    // A search for that row finds nothing, and says why.
    assert!(desk.list().state.rows_unread);
    let (_, snapshot) = (desk.session.observe(&mut desk.platform)).expect("the window is read");
    let search = Filter {
        text: Some("Row 400".to_owned()),
        ..Filter::default()
    };
    let none = snapshot.view(&search, &Limits::default());
    let none = none.expect("no subtree is named").to_text();
    assert!(none.starts_with("rows not searched, "), "{none}");
    desk.read();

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
    // Nor when a second row of the name comes while the first is shown.
    for name in ["Fig", "Kiwi"] {
        let (code, message) = desk.set(name).expect_err("nothing is chosen");
        assert_eq!(code, ErrorCode::StaleRef);
        assert!(message.contains("more than one"), "{name}: {message}");
        assert!(!desk.chosen(name), "{name}: {}", desk.text);
    }
    // Up again, to a row whose element the app kept from before.
    assert_eq!(desk.set("Row 2"), Ok(()));
    assert!(desk.chosen("Row 2"), "{}", desk.text);
    assert!(matches!(desk.list().state.scrolled, Some(0..=1)));
    drop(job);
    drop(desk);
    same_front(front);
}

/// The lists that make an element for every row, short or long, one of which
/// says how many rows it has, and a table of 300 rows that does not.
const WHOLE: &str = "function Rows($list, $name, $rows) { \
        [Windows.Automation.AutomationProperties]::SetName($list, $name); $list.Height = 90; \
        foreach ($n in 1..$rows) { [void]$list.Items.Add($name + ' ' + $n) }; \
        [void]$panel.Children.Add($list) }; \
    Rows (New-Object Windows.Controls.ListBox) 'Short' 3; \
    $all = New-Object Windows.Controls.ListBox; \
    [Windows.Controls.VirtualizingPanel]::SetIsVirtualizing($all, $false); \
    Rows $all 'All' 200; \
    $view = New-Object Windows.Controls.ListView; \
    $view.View = New-Object Windows.Controls.GridView; \
    [void]$view.View.Columns.Add((New-Object Windows.Controls.GridViewColumn \
        -Property @{ Header='Name' })); \
    [Windows.Controls.VirtualizingPanel]::SetIsVirtualizing($view, $false); \
    Rows $view 'View' 200; \
    $table = New-Object Windows.Controls.DataGrid -Property @{ IsReadOnly=$true }; \
    Rows $table 'Table' 300";

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn only_a_list_that_has_not_loaded_all_its_rows_says_so() {
    let front = in_front();
    let mut platform = WindowsPlatform::on_own_desktop(Duration::from_secs(5))
        .expect("Windows makes a desktop and UI Automation starts");
    let job = Job::new();
    let window = own_wpf::show(&mut platform, &job, WHOLE);
    let read = wait_for(|| {
        let read = Snapshot::read(&mut platform, window).expect("the window is read");
        let rows = |name: &str| {
            let of = |e: &&Element| e.role == Role::ListItem && e.name.starts_with(name);
            read.elements().iter().filter(of).count()
        };
        (rows("All ") == 200 && rows("View ") == 200).then_some(read)
    })
    .expect("the lists fill with rows");
    for (name, unread) in [
        ("Short", false),
        ("All", false),
        ("View", false),
        ("Table", true),
    ] {
        let list = read.elements().iter().find(|e| e.name == name);
        let list = list.expect("the window has them all");
        println!("{name}: {:?}", list.state);
        assert_eq!(list.state.rows_unread, unread, "{name}");
    }
    drop(job);
    same_front(front);
}

/// 1500 rows of six columns, the last ones never on screen, one hidden and
/// one that a person dragged to the second place, and a rich text of 200,000
/// characters.
const FORMS: &str = "Add-Type -AssemblyName System.Windows.Forms, WindowsFormsIntegration; \
    function Add($control) { [void]$panel.Children.Add((New-Object \
        Windows.Forms.Integration.WindowsFormsHost -Property @{ Height=200; Child=$control })) }; \
    $list = New-Object Windows.Forms.ListView -Property @{ View='Details' }; \
    foreach ($c in 'Name','Size','Kind','Place','Far','More') { [void]$list.Columns.Add($c, 80) }; \
    $list.Columns[4].Width = 0; $list.Columns[3].DisplayIndex = 1; \
    foreach ($n in 1..1500) { [void]$list.Items.Add((New-Object Windows.Forms.ListViewItem \
        (,[string[]]('Row','size','kind','place','unseen','more' | ForEach-Object { $_ + $n })))) }; \
    Add $list; \
    Add (New-Object Windows.Forms.RichTextBox -Property @{ AccessibleName='Story'; \
        Text='Apples, 20 letters.' * 10000 })";

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn a_long_list_with_columns_is_read_at_the_default_limits() {
    let front = in_front();
    let millis = Limits::default().request_millis;
    let mut platform = WindowsPlatform::on_own_desktop(Duration::from_millis(millis.into()))
        .expect("Windows makes a desktop and UI Automation starts");
    let job = Job::new();
    let window = own_wpf::show(&mut platform, &job, FORMS);
    let is_row = |e: &&Element| e.role == Role::ListItem && e.name.starts_with("Row");
    let (read, took) = wait_for(|| {
        let start = Instant::now();
        let read = Snapshot::read(&mut platform, window).expect("the window is read");
        let rows = read.elements().iter().filter(is_row).count();
        (rows == 1500).then_some((read, start.elapsed()))
    })
    .expect("the window fills");
    let mut unread = 0;
    for (n, row) in (1..).zip(read.elements().iter().filter(is_row)) {
        assert_eq!(row.name, format!("Row{n}"));
        if row.state.columns_unread {
            unread += 1;
            assert_eq!(row.value, None);
        } else {
            let columns = format!("place{n} | size{n} | kind{n} | more{n}");
            assert_eq!(row.value, Some(columns));
        }
    }
    let first = read.elements().iter().find(is_row).expect("it has rows");
    assert!(!first.state.columns_unread, "those on screen come first");
    let view = read.view(&Filter::default(), &Limits::default());
    let view = view.expect("no subtree is named");
    let told = view.to_text().contains("rows whose columns were not read");
    assert_eq!(told, unread > 0);
    println!("RAN: read in {took:?}, {unread} of 1500 rows without their columns");
    drop(job);
    same_front(front);
}

/// A list of three columns with `rows` rows, that gets one more on top every
/// `millis`: every row then has another place, by which the list knows it.
fn grows(rows: u32, millis: u32) -> String {
    format!(
        "Add-Type -AssemblyName System.Windows.Forms, WindowsFormsIntegration; \
        $list = New-Object Windows.Forms.ListView -Property @{{ View='Details' }}; \
        foreach ($c in 'Name','Size','Kind') {{ [void]$list.Columns.Add($c, 80) }}; \
        $script:n = 0; \
        function Put {{ $script:n++; \
            $row = [string[]]('Row','size','kind' | ForEach-Object {{ $_ + $script:n }}); \
            [void]$list.Items.Insert(0, (New-Object Windows.Forms.ListViewItem (,$row))) }}; \
        foreach ($i in 1..{rows}) {{ Put }}; \
        [void]$panel.Children.Add((New-Object Windows.Forms.Integration.WindowsFormsHost \
            -Property @{{ Height=400; Child=$list }})); \
        $timer = New-Object Windows.Forms.Timer -Property @{{ Interval={millis} }}; \
        $timer.Add_Tick({{ Put }}); $timer.Start()"
    )
}

/// What the row `name` of such a list holds.
fn columns_of(name: &str) -> String {
    let n = name.trim_start_matches("Row");
    format!("size{n} | kind{n}")
}

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn a_row_never_has_the_columns_of_another_one() {
    let front = in_front();
    let mut platform = WindowsPlatform::on_own_desktop(Duration::from_secs(10))
        .expect("Windows makes a desktop and UI Automation starts");
    // One that changes all the time, and a longer one that does now and then.
    for (rows, every) in [(40, 100), (300, 1000)] {
        let job = Job::new();
        let window = own_wpf::show(&mut platform, &job, &grows(rows, every));
        let is_row = |e: &&Element| e.role == Role::ListItem && e.name.starts_with("Row");
        wait_for(|| {
            let read = Snapshot::read(&mut platform, window).expect("the window is read");
            (read.elements().iter().filter(is_row).count() >= rows as usize).then_some(())
        })
        .expect("the list fills");
        let (mut all, mut unread, mut wrong) = (Vec::new(), 0, 0);
        for _ in 0..8 {
            let read = Snapshot::read(&mut platform, window).expect("the window is read");
            let listed: Vec<_> = read.elements().iter().filter(is_row).collect();
            for row in &listed {
                if row.state.columns_unread {
                    unread += 1;
                } else if row.value != Some(columns_of(&row.name)) {
                    wrong += 1;
                }
            }
            all.push(listed.len());
            // Nor has one that is read alone.
            for row in listed.iter().take(20) {
                let handle = read.handle(row.id).expect("it was listed");
                match platform.element(handle) {
                    Ok(now) => assert_eq!(now.value, Some(columns_of(&now.name))),
                    Err(error) => assert_eq!(error.code, ErrorCode::StaleRef),
                }
            }
        }
        println!("RAN: one more every {every} ms, {all:?} rows: {unread} unread, {wrong} wrong");
        assert!(all.first() < all.last(), "the list grows");
        assert_eq!(wrong, 0, "rows with the columns of another one");
        let all: usize = all.iter().sum();
        assert!(unread * 4 < all, "{unread} of {all} without their columns");
        drop(job);
    }
    same_front(front);
}
