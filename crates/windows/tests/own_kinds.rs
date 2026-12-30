//! Measurements, not checks: two kinds of app that had never run on a
//! desktop of offhand's own (issue 214). Ignored by default; run by hand with
//! `cargo test -p offhand-windows --test own_kinds -- --ignored --nocapture`.
//!
//! 1. A tooltip that shows. The app is a WPF window that Windows PowerShell
//!    makes, with a button that opens the tooltip of another button, since
//!    that desktop has no pointer to rest on one. What a read lists of it,
//!    and what a click and typed text are answered while it is open.
//! 2. An app that allows one copy of itself, which the person has open
//!    (`own_kinds/one_copy.rs`).
//!
//! Each prints lines that begin with `RAN`, `MEASURED`, `REFUSED` or `NOT
//! VERIFIED`, which say what was asked and what was seen. None is held to an
//! answer: a test fails only where it cannot be set up, or where the
//! person's window in front, their keyboard or their pointer changed, which
//! every test of that desktop holds. The element names are the English ones.

#![cfg(windows)]

#[path = "own_kinds/one_copy.rs"]
mod one_copy;
#[allow(dead_code)]
mod own_browser_edge;
#[allow(dead_code)]
mod own_desk;
mod own_input_person;
#[allow(dead_code)]
mod own_mouse_desk;

use std::thread::sleep;
use std::time::Duration;

use offhand_core::config::{Actions, Config, Limits};
use offhand_core::desktop::Desktop;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::modes::Mode;
use offhand_core::platform::{Platform, WindowHandle};
use offhand_core::session::Session;
use own_mouse_desk::{Desk, stand_in};

/// What the tooltip says.
const SAYS: &str = "Keeps the note";

/// A button with a tooltip, a button that opens that tooltip below it, where
/// it stays, and a field. The line that starts "told:" says when the tooltip
/// opened and when the first button was pressed.
const TIP: &str = "Add-Type -AssemblyName PresentationFramework; \
    $window = New-Object Windows.Window -Property @{ Title='stand-in'; Width=500; Height=400 }; \
    $panel = New-Object Windows.Controls.StackPanel; $window.Content = $panel; \
    $told = New-Object Windows.Controls.TextBlock -Property @{ Text='told:' }; \
    [void]$panel.Children.Add($told); \
    $tip = New-Object Windows.Controls.ToolTip \
        -Property @{ Content='Keeps the note'; Placement='Bottom' }; \
    $tip.Add_Opened({ $told.Text += ' opened' }); \
    $note = New-Object Windows.Controls.Button -Property @{ Content='Note'; ToolTip=$tip }; \
    $tip.PlacementTarget = $note; \
    $note.Add_Click({ $told.Text += ' noted' }); [void]$panel.Children.Add($note); \
    $show = New-Object Windows.Controls.Button -Property @{ Content='Show tip' }; \
    $show.Add_Click({ $tip.IsOpen = $true }); [void]$panel.Children.Add($show); \
    $field = New-Object Windows.Controls.TextBox; \
    [Windows.Automation.AutomationProperties]::SetName($field, 'Text'); \
    [void]$panel.Children.Add($field); \
    [void]$window.ShowDialog()";

/// The word a line begins with that tells of lines which were stopped:
/// `REFUSED` for what a session refuses or asks a person about, by design.
fn stopped(error: &Error) -> String {
    let by_design = [ErrorCode::Refused, ErrorCode::NeedsConfirm].contains(&error.code);
    let said = if by_design { "REFUSED" } else { "NOT VERIFIED" };
    format!("{said}: stopped with {}: {error}", error.code.as_str())
}

/// What offhand lists of `window` and of its desktop right now, and where
/// the snapshot last read says the tooltip's text.
fn listed(desk: &mut Desk, window: WindowHandle) -> String {
    let windows = desk.platform.windows().map(|windows| windows.len());
    let owned = desk.platform.owned(window).map(|owned| owned.len());
    let begins = desk.text.lines().next().unwrap_or_default();
    let says: Vec<&str> = (desk.text.lines())
        .filter(|line| line.contains(SAYS))
        .map(str::trim)
        .collect();
    format!(
        "the desktop lists {windows:?} windows, the window owns {owned:?}, its snapshot begins \
         with {begins:?} and says the tooltip's text in {says:?}"
    )
}

/// Whether a session reads `window` now. The session is one of the test's
/// own: where the desk's gets no read, the test fails.
fn reads(desk: &mut Desk, window: WindowHandle) -> Result<(), Error> {
    let rules = Config::default().risk_rules()?;
    let session = Session::unbound(
        Mode::Background,
        rules,
        Limits::default(),
        Actions::default(),
    );
    let mut session = session.on_desktop(Desktop::Own)?;
    session.bind(window)?;
    session.observe(&mut desk.platform).map(|_| ())
}

/// Observes until `is` holds, for two seconds at most.
fn settles(desk: &mut Desk, is: impl Fn(&Desk) -> bool) {
    for _ in 0..20 {
        desk.observe();
        if is(desk) {
            return;
        }
        sleep(Duration::from_millis(100));
    }
}

#[test]
#[ignore = "makes a desktop of its own and starts Windows PowerShell on it"]
fn a_tooltip_that_shows_there_is_read_and_the_lines_after_it_are_answered() {
    stand_in(TIP, |desk| {
        desk.until("the whole window", |desk| desk.text.contains("Show tip"));
        let windows = desk.platform.windows().expect("the desktop's windows");
        let window = windows.into_iter().find(|one| one.title == "stand-in");
        let window = window.expect("the stand-in is listed").handle;
        println!("RAN: at rest {}", listed(desk, window));
        desk.observe();
        if let Some(stop) = desk.run("click {Show tip}").stopped {
            let said = stopped(&stop.error);
            println!("{said}; that was the press that has the app open its tooltip");
            return;
        }
        // A read that fails while the app redraws itself comes a moment later.
        let read = (0..30).any(|_| {
            sleep(Duration::from_millis(100));
            reads(desk, window).is_ok()
        });
        if !read {
            let why = reads(desk, window).err();
            println!(
                "MEASURED: for three seconds after the press that has the app open its tooltip, \
                 the window was not read: {why:?}"
            );
            return;
        }
        settles(desk, |desk| desk.told().contains("opened"));
        if !desk.told().contains("opened") {
            println!("NOT VERIFIED: the app did not say that its tooltip opened, so none was read");
            return;
        }
        println!("MEASURED: with the tooltip open {}", listed(desk, window));
        for (what, lines, word) in [
            ("a click on the button it is of", "click {Note}", "noted"),
            ("a text for the field", "focus {Text}\ntype \"ab\"", "ab"),
        ] {
            desk.observe();
            if !["\"Note\"", "\"Text\""]
                .iter()
                .all(|name| desk.text.contains(name))
            {
                println!(
                    "NOT VERIFIED: the window's own elements are not listed, so {what} was not run"
                );
                continue;
            }
            if let Some(stop) = desk.run(lines).stopped {
                let said = stopped(&stop.error);
                println!("{said}; that was {what}, with the tooltip open");
                continue;
            }
            let field = |desk: &Desk| desk.element("Text").value.clone().unwrap_or_default();
            settles(desk, |desk| {
                desk.told().contains(word) || field(desk) == word
            });
            let (told, holds) = (desk.told().to_owned(), field(desk));
            println!(
                "RAN: with the tooltip open, {what} ran: the app says {told:?} and its field \
                 holds {holds:?}; after it {}",
                listed(desk, window)
            );
        }
    });
}
