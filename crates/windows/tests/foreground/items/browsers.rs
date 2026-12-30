//! The option of a page's drop-down list, called behind the window in front
//! in two more browsers (issue 214): Firefox, which is of another engine
//! than Edge, and Chrome, which is of the same. `items` calls it in Edge,
//! where it left the window in front, the keyboard and the pointer alone
//! and took effect 10 times of 10 on GitHub's runner, and offhand refuses
//! it all the same. These lines are to be set beside that one.
//!
//! `cargo test -p offhand-windows --test foreground items::browsers -- --ignored --nocapture`
//!
//! The page is that of `items` (`items.html`), the cover and the calls are
//! those of `items` (`Run::one`), and Invoke is called `REPEATS` times. The
//! list and the field that says what the page saw are found by their names
//! and not by their ids: `own_other_browsers` reads the name of a page's
//! list in both engines. Chrome is measured twice: with the flags `items`
//! gives Edge, and with those offhand starts a browser with, under which
//! `own_other_browsers` chooses an option of a page's list on GitHub's
//! runner. On the first run there, under the first flags, Chrome's list was
//! asked to open six times and showed no option.
//!
//! This is a measurement, and changes nothing of what offhand refuses. It
//! fails when a browser that is installed does not start or shows no window,
//! and when offhand's own press pressed the option, which `behind.rs`
//! refuses. All else is a line, and one that begins with `NOT VERIFIED`
//! says what was not measured and why: the browser is not installed, none
//! of its windows had the page's title, the page was not read through UI
//! Automation, its list did not open or holds no option to call.
//!
//! Before any call the list is opened once behind the cover, as a call opens
//! it, for the lines that say where a browser puts the options. `WINDOWS` is
//! every top-level window of the browser's processes. `PAGE` is what is
//! under each document of the window, and what each other window of the
//! browser holds: one of each with the list closed and one after it was
//! asked to open. `OPENED` is what the list and the page said from then on,
//! and how many options were in the window and in each other. `MEASURED` is
//! the Invoke of the option: how often each of the four held as `items`
//! counts them, after how many calls the list held another option, since a
//! call also took effect to `items` when the option was gone afterwards, then
//! how each call went and what the list held after it. `CALL` is one call
//! that moved something or left the list holding what it held.

use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::config::Browser;
use offhand_windows::WindowsPlatform;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{
    UIA_ComboBoxControlTypeId, UIA_DocumentControlTypeId, UIA_EditControlTypeId,
};

use super::calls::{self, PATTERNS, Pattern};
use super::controls::{Control, DROP};
use super::held::Tally;
use super::{REPEATS, Run};
use crate::apps::{self, Started};
use crate::uia::By::{self, Kind, Named};
use crate::uia::{self, Action, Element, Uia};

const PAGE: &str = include_str!("../items.html");

/// Firefox's first start on a new profile without a page about itself, as
/// `own_other_browsers` starts it.
const PREFERENCES: &str = r#"
user_pref("browser.aboutwelcome.enabled", false);
user_pref("browser.startup.homepage_override.mstone", "ignore");
user_pref("browser.shell.checkDefaultBrowser", false);
user_pref("datareporting.policy.dataSubmissionEnabled", false);
user_pref("termsofuse.bypassNotification", true);
"#;

/// The drop-down list of `items.html`, and the field that says what the
/// page saw.
const LIST: By = Named(UIA_ComboBoxControlTypeId, "Wood");
const SEEN: By = Named(UIA_EditControlTypeId, "Seen");
/// `DROP`, with its list found by name.
const OPTION: Control = Control {
    name: DROP.name,
    items: DROP.items,
    opener: Some(LIST),
};
/// How long a list that was asked to open is watched, which is as long as
/// `controls::target` looks for an option.
const WATCHED: Duration = Duration::from_secs(2);
/// The most elements of one document that a line holds.
const MOST: usize = 120;

/// Where Chrome is in a folder of programs.
const CHROME: &str = "Google/Chrome/Application/chrome.exe";

/// What a browser's command line holds before the page, given the folder
/// of its profile.
type Arguments = fn(&Path) -> std::io::Result<Vec<String>>;

fn firefox(profile: &Path) -> std::io::Result<Vec<String>> {
    std::fs::write(profile.join("user.js"), PREFERENCES)?;
    let profile = profile.display().to_string();
    Ok(vec![
        "-no-remote".to_owned(),
        "-profile".to_owned(),
        profile,
    ])
}

fn chromium(profile: &Path, flags: &[&str]) -> Vec<String> {
    let profile = format!("--user-data-dir={}", profile.display());
    let flags = flags.iter().map(|flag| (*flag).to_owned());
    [profile].into_iter().chain(flags).collect()
}

/// Those of the flags `apps::edge` gives Edge that are not Edge's alone.
fn chrome(profile: &Path) -> std::io::Result<Vec<String>> {
    let flags = ["--no-first-run", "--disable-sync", "--disable-extensions"];
    Ok(chromium(profile, &flags))
}

/// The flags offhand itself starts a browser with.
fn chrome_as_offhand_starts_it(profile: &Path) -> std::io::Result<Vec<String>> {
    let flags = Browser::default();
    let flags: Vec<&str> = flags.flags().collect();
    Ok(chromium(profile, &flags))
}

/// The browser at `place` in a folder of programs, where it is installed.
fn installed(place: &str) -> Option<PathBuf> {
    let folders = ["ProgramFiles", "ProgramFiles(x86)", "LocalAppData"];
    let folders = folders.iter().filter_map(std::env::var_os);
    let mut places = folders.map(|folder| PathBuf::from(folder).join(place));
    places.find(|place| place.exists())
}

/// The title of the page, which the window that shows it begins its own with.
fn title() -> &'static str {
    let title = PAGE.split_once("<title>").map_or("", |(_, rest)| rest);
    title.split_once("</title>").map_or("", |(title, _)| title)
}

/// Two lines of what the browser shows now: its windows, then what UI
/// Automation has under each document of `window` and in each other window.
fn told(run: &Run, name: &str, shown: &Started, window: HWND, when: &str) {
    // The elements first: what is asked of Windows below takes a second.
    let pages = run.uia.all(window, Kind(UIA_DocumentControlTypeId));
    let pages = pages.into_iter().map(|page| run.uia.under(page, MOST));
    let pages: Vec<Vec<String>> = pages.collect();
    let beside = apps::beside(window).into_iter();
    let beside: Vec<_> = beside
        .map(|at| (apps::told(at), run.uia.census(at, 40)))
        .collect();
    let windows: Vec<String> = shown.windows().into_iter().map(apps::told).collect();
    println!("WINDOWS: {name}: {when}: every top-level window of its processes: {windows:?}");
    println!(
        "PAGE: {name}: {when}: under each document of the window {:?}: {pages:?} | each other \
         window that it owns or that its process shows, and what it holds: {beside:?}",
        apps::told(window)
    );
}

/// Opens `list` once behind the cover, as a call does, and says what the
/// list and the page said for `WATCHED` after it, and where options were.
fn opened(run: &mut Run, name: &str, shown: &Started, window: HWND, list: &Element) {
    let cover = run.covered(window).map(|_| "in front");
    let seen = run.uia.first(window, SEEN);
    let was = calls::state(list, seen.as_ref());
    let (asked, began) = (uia::expand(list), Instant::now());
    let (mut steps, mut last) = (Vec::new(), String::new());
    while began.elapsed() < WATCHED {
        let places = [window].into_iter().chain(apps::beside(window));
        let options = |at: HWND| -> usize {
            let options = OPTION.items.iter().map(|by| run.uia.all(at, *by).len());
            options.sum()
        };
        let options: Vec<usize> = places.map(options).collect();
        let step = format!(
            "{}, options in the window and in each other {options:?}",
            calls::state(list, seen.as_ref())
        );
        if step != last {
            steps.push(format!("after {} ms: {step}", began.elapsed().as_millis()));
            last = step;
        }
        sleep(Duration::from_millis(100));
    }
    println!(
        "OPENED: {name}: the cover: {cover:?} | the list before: {was} | Expand answered, true \
         for a list that was not open: {asked:?} | what it said then, at each change: {steps:?}"
    );
    told(run, name, shown, window, "the list was asked to open");
}

/// Invoke on the option, `REPEATS` times or until a call brings a window
/// forward, as `Run::cell` calls it, after offhand's own press, and with a
/// line for each call that did not hold. True when offhand pressed the
/// option.
fn invoked(run: &mut Run, name: &str, window: HWND) -> bool {
    let line = format!("{name} {} Invoke", OPTION.name);
    let pressed = run.pressed(name, window, &OPTION).map(|cell| cell.pressed);
    let said = if matches!(pressed, Some(Ok(_))) {
        "PRESSED"
    } else {
        "NOT VERIFIED"
    };
    println!(
        "{said}: {line}: offhand's own press, behind the cover, or None for an option that was \
         not found or does not offer both Invoke and SelectionItem: {pressed:?}"
    );
    // The name of the list and the option it holds, or None when unread.
    let holds = |run: &Run| {
        let list = run.uia.first(window, LIST)?;
        uia::state(Action::Nothing, &list).ok()
    };
    let (mut tally, mut calls, mut first) = (Tally::default(), Vec::new(), None);
    // A call that could not be made is made again, three times at most: a
    // browser that has just started leaves a request unanswered at times.
    let (mut missed, mut changed) = (0, 0);
    while tally.calls < REPEATS && missed < 3 {
        let (call, held_before) = (tally.calls + 1, holds(run));
        match run.one(window, Some(SEEN), &OPTION, Pattern::Invoke) {
            Ok((Some(held), rest)) => {
                tally.add(held);
                let holds = holds(run);
                changed += u32::from(holds != held_before);
                let went = rest.split(" | ").next().unwrap_or_default();
                calls.push(format!("{went}, and the list holds {holds:?}"));
                if held.contains(&false) || holds == held_before {
                    println!(
                        "CALL: {line}: call {call}: the window in front, the keyboard and the \
                         pointer stayed and the call took effect: {held:?} | the list held \
                         {held_before:?} before and holds {holds:?} | {rest}"
                    );
                }
                first.get_or_insert(rest);
                // What came forward is not covered again, as in `Run::cell`.
                if !held[0] {
                    break;
                }
            }
            Ok((None, about)) => {
                println!("NOT VERIFIED: {line}: not offered by the element | {about}");
                break;
            }
            Err(why) => {
                println!("NOT VERIFIED: {line}: call {call}: {why}");
                missed += 1;
            }
        }
    }
    let short = tally.short();
    let said = if tally.calls == 0 {
        "NOT VERIFIED"
    } else {
        "MEASURED"
    };
    println!(
        "{said}: {line}: {short} | the list held another option after {changed} of {} | each \
         call, and what the list held after it: {calls:?} | the first call: {first:?}",
        tally.calls
    );
    let (control, pattern) = (OPTION.name, "Invoke");
    let line = format!("{name:<26}{control:<16}{pattern:<21}{short}");
    run.table.push(line);
    matches!(pressed, Some(Ok(Ok(_))))
}

/// The lines of one browser. Err is what fails the test: the browser is
/// installed and showed no window, or offhand pressed the option.
fn measured(run: &mut Run, name: &str, place: &str, arguments: Arguments) -> Result<(), String> {
    let Some(program) = installed(place) else {
        println!("NOT VERIFIED: {name}: {place} is not installed, so nothing was measured in it");
        return Ok(());
    };
    println!("RAN: {name}: {}", program.display());
    let shown = apps::browser(&program, PAGE, arguments);
    let shown = shown.map_err(|why| format!("{name} is installed, and {why}"))?;
    let wait = 2 * apps::PATIENCE;
    let Some(window) = apps::wait_for(wait, || shown.page(title())) else {
        println!(
            "NOT VERIFIED: {name}: none of the windows it shows had a title that begins with \
             {:?} within {wait:?}, so nothing was called",
            title()
        );
        told(
            run,
            name,
            &shown,
            shown.window,
            "no window had the page's title",
        );
        return Ok(());
    };
    let Some(list) = apps::wait_for(wait, || run.uia.first(window, LIST)) else {
        // What the window gave when it was asked for as `first` asks for it.
        let root = run.uia.root(window).map(|root| run.uia.under(root, 40));
        println!(
            "NOT VERIFIED: {name}: no combo box named \"Wood\" was read through UI Automation \
             in the window with the page's title within {wait:?}, so nothing was called: the \
             element of the window was asked for and every element under it looked through, \
             ten times a second | what the window gave at the end, or why none: {root:?}"
        );
        told(run, name, &shown, window, "the list was not read");
        return Ok(());
    };
    let under = run.uia.under(list.clone(), 30);
    println!("LISTED: {name}: the list and what is under it, before any call: {under:?}");
    told(run, name, &shown, window, "the list is closed");
    opened(run, name, &shown, window, &list);
    let mut pressed = false;
    for pattern in PATTERNS {
        if matches!(pattern, Pattern::Invoke) {
            pressed = invoked(run, name, window);
        } else {
            run.cell(name, window, Some(SEEN), &OPTION, pattern);
        }
    }
    let refused =
        "offhand pressed the option behind the window in front, which `behind.rs` refuses";
    if pressed {
        return Err(format!("{name}: {refused}"));
    }
    Ok(())
}

#[test]
fn the_title_of_the_page_is_read_from_it() {
    assert_eq!(title(), "offhand measurement (items of a web page)");
}

#[test]
#[ignore = "starts Firefox and Chrome on profiles of their own and Character Maps on the real desktop"]
fn calls_the_option_of_a_drop_down_list_of_a_page_behind_in_two_more_browsers() {
    let _alone = crate::alone();
    let platform = WindowsPlatform::new(Duration::from_secs(5));
    let mut run = Run {
        uia: Uia::new(false),
        platform: platform.expect("UI Automation starts on a desktop"),
        cover: None,
        table: Vec::new(),
        cells: Vec::new(),
    };
    let browsers: [(_, _, Arguments); 3] = [
        ("Gecko(Firefox)", "Mozilla Firefox/firefox.exe", firefox),
        ("Chromium(Chrome)", CHROME, chrome),
        (
            "Chrome(offhand's flags)",
            CHROME,
            chrome_as_offhand_starts_it,
        ),
    ];
    // One that fails is no reason to leave the next unmeasured.
    let failed = |(name, place, arguments)| measured(&mut run, name, place, arguments).err();
    let wrong: Vec<String> = browsers.into_iter().filter_map(failed).collect();
    drop(run.cover.take());

    println!(
        "SUMMARY: {} lines of the option of a page's drop-down list. Each call was made with \
         AutoSetFocus off, behind a Character Map that was in front: Invoke up to {REPEATS} \
         times, the others once.",
        run.table.len()
    );
    for line in &run.table {
        println!("{line}");
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
