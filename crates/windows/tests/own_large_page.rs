//! A web page of 20,000 rows, read at the default limits: every read of it
//! answers, one says so while the page is not in the tree yet, and the page
//! is then read whole. What is printed of it is cut and says how to ask for
//! the rest, and a search by text and one within an element reach a row near
//! its end. Ignored by default. Run the canary first (see
//! `foreground/canary.rs`), then by hand
//! `cargo test -p offhand-windows --test own_large_page -- --ignored --nocapture`.
//!
//! It makes a desktop and starts Edge on it and nowhere else, on a profile
//! of its own in a temporary folder, showing a page that the test wrote into
//! that folder. Nothing comes onto the person's screen and nothing is typed.

#![cfg(windows)]

#[allow(dead_code)]
mod own_browser_edge;
#[allow(dead_code)]
mod own_desk;
#[allow(dead_code)]
mod own_page_file;

use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::config::Limits;
use offhand_core::perception::{Element, Filter, Role, Snapshot};
use offhand_core::platform::WindowHandle;
use offhand_windows::WindowsPlatform;

const ROWS: usize = 20_000;

/// The most reads until the page is whole. The first is what makes Edge
/// build the page's elements (see `tree/page.rs`).
const READS: u32 = 10;

/// What a snapshot without its page says to wait before the next.
const BETWEEN: Duration = Duration::from_secs(1);

fn page() -> String {
    format!(
        r#"<!doctype html>
<html lang="en">
<head><meta charset="utf-8"><title>offhand large page</title></head>
<body>
  <p>the start</p>
  <ul></ul>
  <p>the end</p>
  <script>
    document.querySelector("ul").innerHTML =
      Array.from({{ length: {ROWS} }}, (_, at) => "<li>row " + at + "</li>").join("");
  </script>
</body>
</html>
"#
    )
}

fn rows(snapshot: &Snapshot) -> usize {
    let is_row = |element: &&Element| element.role == Role::ListItem;
    snapshot.elements().iter().filter(is_row).count()
}

/// One read, which has to answer, and how many rows it holds.
fn read(platform: &mut WindowsPlatform, window: WindowHandle, which: &str) -> (Snapshot, usize) {
    let started = Instant::now();
    let read = Snapshot::read(platform, window);
    let took = started.elapsed();
    let read = read.unwrap_or_else(|error| panic!("{which} failed after {took:?}: {error:?}"));
    let (all, rows) = (read.elements().len(), rows(&read));
    let unread = read.elements().iter().any(|e| e.state.page_unread);
    println!("TIMING: {which}: {took:?}, {all} elements, {rows} rows, page unread: {unread}");
    (read, rows)
}

/// What `filter` prints of `snapshot` at the default limits, and how many
/// elements that is.
fn printed(snapshot: &Snapshot, which: &str, filter: &Filter) -> (String, usize) {
    let started = Instant::now();
    let view = snapshot.view(filter, &Limits::default());
    let view = view.expect("the filter names an element of the snapshot");
    let (text, shown) = (view.to_text(), view.elements().len());
    let (took, total) = (started.elapsed(), view.total());
    println!("TIMING: {which}: {took:?}, {shown} of {total} elements printed");
    (text, shown)
}

fn run(mut platform: WindowsPlatform, window: WindowHandle) {
    let whole = (1..=READS).any(|at| {
        let (snapshot, rows) = read(&mut platform, window, &format!("read {at}"));
        if rows == ROWS {
            return true;
        }
        let unread = snapshot.elements().iter().any(|e| e.state.page_unread);
        assert!(unread || rows == 0, "read {at} holds a part of the page");
        sleep(BETWEEN);
        false
    });
    assert!(whole, "the page is read whole");
    // Edge has built the page by now: this is what every later read costs.
    let (again, rows) = read(&mut platform, window, "a read of the built page");
    assert_eq!(rows, ROWS);

    let most = Limits::default().snapshot_elements;
    let (text, shown) = printed(&again, "all of it", &Filter::default());
    let cut = text.lines().find(|line| line.contains(" elements"));
    println!("CUT: {cut:?}");
    assert!(shown <= most, "{text}");
    assert!(text.contains("ask by text, role or within"), "{text}");
    assert!(!text.contains("\"row 19999\""), "a row far off screen");

    let search = Filter {
        text: Some("row 19999".to_owned()),
        ..Filter::default()
    };
    let (text, _) = printed(&again, "a search by text", &search);
    assert!(text.contains("\"row 19999\""), "{text}");
    let late = again.elements().iter().find(|e| e.name == "row 19999");
    let within = Filter {
        subtree: late.map(|row| row.id),
        ..Filter::default()
    };
    let (text, _) = printed(&again, "within that row", &within);
    assert!(text.contains("\"row 19999\""), "{text}");
}

#[test]
#[ignore = "opens Edge on a desktop of its own: run by hand"]
fn a_page_of_20000_rows_is_read_at_the_default_limits() {
    let request = Limits::default().request_millis;
    let request = Duration::from_millis(request.into());
    own_page_file::listed(page().as_str(), "offhand large page", request, run);
}
