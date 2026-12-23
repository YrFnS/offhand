//! The mouse on a web page that Edge shows on a desktop of offhand's own:
//! each button, a double click, the wheel and a drag, through a background
//! session, and what each is judged by where one thing covers another.
//! Ignored by default; run by hand with
//! `cargo test -p offhand-windows --test own_mouse_page -- --ignored
//! --nocapture --test-threads=1`.
//!
//! Edge runs on a profile folder of the test's own, in a job that ends with
//! the test. Nothing comes onto the person's screen but the watch window.

#![cfg(windows)]

#[allow(dead_code)]
mod own_browser_edge;
#[allow(dead_code)]
mod own_desk;
mod own_input_person;
#[allow(dead_code)]
mod own_mouse_desk;
mod own_page_file;

use offhand_core::error::ErrorCode;
use own_mouse_desk::Desk;

/// Each part writes what reaches it into the line that starts "told:".
/// The first list is moved by the page's own script, from the pointer's
/// events, and the second with the browser's drag and drop.
const PAGE: &str = r##"<!doctype html>
<html lang="en">
<head><meta charset="utf-8"><title>offhand mouse</title>
<style>
  body { margin: 8px; font: 16px sans-serif } p { margin: 4px }
  #pad { border: 1px solid; width: 300px; height: 60px; user-select: none }
  #box { width: 200px; height: 80px; overflow: auto; border: 1px solid }
  ul { list-style: none; padding: 0; margin: 4px; width: 200px }
  li { border: 1px solid; height: 24px; user-select: none }
</style></head>
<body>
  <p id="told">told:</p>
  <div id="pad" role="img" aria-label="Pad"></div>
  <p><span id="words">alpha beta gamma</span></p>
  <p><input type="range" aria-label="Range" min="0" max="100" value="0" style="width:300px"></p>
  <div id="box" role="group" aria-label="Box"><div style="height:2000px">tall</div></div>
  <ul id="moved"><li>P one</li><li>P two</li><li>P three</li></ul>
  <ul id="dropped"><li draggable="true">H one</li><li draggable="true">H two</li></ul>
  <p>the end</p>
  <script>
    const by = (id) => document.getElementById(id);
    const note = (what) => { by("told").textContent += " " + what; };
    for (const kind of ["mousedown", "dblclick", "auxclick", "contextmenu"])
      by("pad").addEventListener(kind, (e) => note(kind + e.button));
    by("words").addEventListener("dblclick", () => note("[" + String(getSelection()).trim() + "]"));
    document.querySelector("input").addEventListener("change", (e) => note("range" + e.target.value));
    by("box").addEventListener("scrollend", (e) => note("box" + (e.target.scrollTop > 0)));
    const order = (list) => [...list.children].map((item) => item.textContent.slice(2)).join();
    let taken = null;
    by("moved").addEventListener("pointerdown", (e) => {
      taken = e.target;
      by("moved").setPointerCapture(e.pointerId);
    });
    by("moved").addEventListener("pointermove", (e) => {
      const over = document.elementFromPoint(e.clientX, e.clientY);
      if (taken && over !== taken && over.parentNode === by("moved")) over.after(taken);
    });
    by("moved").addEventListener("pointerup", () => { taken = null; note(order(by("moved"))); });
    let dragged = null;
    const drops = by("dropped");
    drops.addEventListener("dragstart", (e) => { dragged = e.target; note("dragstart"); });
    drops.addEventListener("dragover", (e) => e.preventDefault());
    drops.addEventListener("drop", (e) => { e.target.after(dragged); note("dropped"); });
    drops.addEventListener("dragend", () => note("dragend:" + order(drops)));
  </script>
</body>
</html>
"##;

#[test]
#[ignore = "makes a desktop of its own and starts Edge on it"]
fn a_page_takes_each_button_a_double_click_the_wheel_and_a_drag() {
    own_page_file::shown(PAGE, "offhand mouse", |platform, window| {
        let mut desk = Desk::new(platform, window);
        let ends = |wanted: &'static str| move |desk: &Desk| desk.told().ends_with(wanted);
        desk.does("click {Pad} middle", ends(" mousedown1 auxclick1"));
        let twice = " mousedown0 mousedown0 dblclick0";
        desk.does("click {Pad@0.3,0.3} double", ends(twice));
        desk.does("scroll {Box@0.5,0.5} down 2", ends(" boxtrue"));
        desk.does("drag {Range@0.03,0.5} {Range@0.7,0.5}", |desk| {
            let last = desk.told().rsplit("range").next();
            last.is_some_and(|at| at.parse().is_ok_and(|at: u32| (60..80).contains(&at)))
        });
        desk.does("drag {P one} {P three}", ends(" two,three,one"));

        // The browser's own drag and drop asks for the real mouse: it ends
        // where it began, and the page goes on.
        desk.does("drag {H one} {H two}", ends(" dragstart dragend:one,two"));
        desk.does("click {Pad} middle", ends(" mousedown1 auxclick1"));

        // The browser's menu is read with the page and chosen from: the
        // page is loaded again, so it has nothing to tell.
        desk.does("click {Pad} right", |desk| {
            desk.text.contains("menuitem \"Refresh\"")
        });
        desk.does("click {Refresh}", |desk| {
            desk.text.contains("the end") && desk.told().is_empty()
        });
        // Last, since Edge shows a bubble of its own over a selected word.
        desk.does("click {alpha beta gamma@0.5,0.5} double", ends(" [beta]"));
        desk.end();
    });
}

/// A button lies over "Under" from the start, one comes over "Popper" with
/// the first click on it, and one over "Place" as a button goes down on
/// "Card". Each says so when it is reached.
const COVERED: &str = r##"<!doctype html>
<html lang="en">
<head><meta charset="utf-8"><title>offhand covered</title>
<style>
  body { margin: 8px; font: 16px sans-serif }
  .pad { position: relative; border: 1px solid; width: 300px; height: 50px; margin: 4px }
  .pad * { position: absolute; inset: 0; width: 300px; height: 50px; user-select: none }
  .pad button { z-index: 1 }
</style></head>
<body>
  <p id="told">told:</p>
  <div class="pad"><div role="img" tabindex="0" aria-label="Under"></div></div>
  <div class="pad"><div role="img" aria-label="Popper"></div></div>
  <div class="pad"><div role="img" aria-label="Card"></div></div>
  <div class="pad"><div role="img" aria-label="Place"></div></div>
  <p>the end</p>
  <script>
    const pads = document.querySelectorAll(".pad");
    const note = (what) => { document.getElementById("told").textContent += " " + what; };
    const cover = (pad, name) => {
      const button = document.createElement("button");
      button.textContent = name;
      button.addEventListener("mouseup", () => note("REACHED"));
      pad.prepend(button);
    };
    cover(pads[0], "Delete all");
    pads[1].addEventListener("click", () => { note("popped"); cover(pads[1], "Send now"); });
    pads[2].addEventListener("mousedown", () => { note("taken"); cover(pads[3], "Delete here"); });
  </script>
</body>
</html>
"##;

/// Edge's first answer for a point is a guess: here what is under the button,
/// which comes later in the page.
#[test]
#[ignore = "makes a desktop of its own and starts Edge on it"]
fn a_click_on_a_page_is_judged_by_the_button_that_covers_its_element() {
    own_page_file::shown(COVERED, "offhand covered", |platform, window| {
        let mut desk = Desk::new(platform, window);
        desk.until("the script", |desk| desk.text.contains("\"Delete all\""));
        for (line, code, wanted) in [
            ("click {Under}", ErrorCode::Refused, ""),
            ("click {Under} right", ErrorCode::Refused, ""),
            ("click {Under@0.3,0.5}", ErrorCode::NeedsConfirm, ""),
            ("drag {Card} {Under}", ErrorCode::Refused, ""),
            ("click \"Under\"", ErrorCode::Refused, ""),
            ("drag \"Card\" image \"Under\"", ErrorCode::Refused, ""),
            // Looked up once the page rests after the first line.
            (
                "focus \"Under\"\nclick \"Under\" double",
                ErrorCode::Refused,
                "",
            ),
            ("click {Popper} double", ErrorCode::Refused, " popped"),
            ("drag {Card} {Place}", ErrorCode::Refused, " taken"),
        ] {
            let told = format!("{}{wanted}", desk.told());
            let stopped = desk.stops(line);
            assert_eq!(stopped.code, code, "{line}: {stopped}");
            desk.until(line, |desk| desk.told() == told);
        }
        // The one line whose point the person was asked about.
        assert_eq!(desk.platform.asked.len(), 1);
        desk.end();
    });
}

/// "Item" is dropped on what the last move was over, wherever the button
/// comes up, and a "Delete zone" comes over "Zone" as a button goes down on
/// "Item". `act()` says when the page looks at what a move is over.
const DROPS: &str = r##"<!doctype html>
<html lang="en">
<head><meta charset="utf-8"><title>offhand drops</title>
<style>
  body { margin: 8px; font: 16px sans-serif }
  .pad { position: relative; border: 1px solid; width: 300px; height: 50px; margin: 4px }
  .pad * { position: absolute; inset: 0; width: 300px; height: 50px; user-select: none }
</style></head>
<body>
  <p id="told">told:</p>
  <div class="pad"><div role="img" aria-label="Item"></div></div>
  <div class="pad"><div role="img" aria-label="Zone"></div></div>
  <p>the end</p>
  <script>
    const [item, zone] = document.querySelectorAll(".pad");
    const note = (what) => { document.getElementById("told").textContent += " " + what; };
    const button = document.createElement("button");
    button.textContent = "Delete zone";
    let taken = false, over = null;
    item.addEventListener("pointerdown", () => { taken = true; note("taken"); zone.append(button); });
    addEventListener("pointermove", (e) => {
      const act = () => { over = document.elementFromPoint(e.clientX, e.clientY); };
      if (taken) act();
    });
    addEventListener("pointerup", () => {
      if (taken) note("on:" + (over ? over.ariaLabel || over.textContent : "nothing"));
      taken = false;
      button.remove();
    });
  </script>
</body>
</html>
"##;

#[test]
#[ignore = "makes a desktop of its own and starts Edge on it"]
fn a_drag_cut_short_drops_on_nothing_that_its_last_move_was_over() {
    // As the move comes, and with the next frame.
    for looks in [
        "if (taken) act();",
        "if (taken) requestAnimationFrame(act);",
    ] {
        let page = DROPS.replace("if (taken) act();", looks);
        own_page_file::shown(&page, "offhand drops", |platform, window| {
            let mut desk = Desk::new(platform, window);
            for line in ["drag {Item} {Zone}", "drag {Item@0.5,0.5} {Zone@0.5,0.5}"] {
                let told = format!("{} taken on:Item", desk.told());
                let stopped = desk.stops(line);
                assert_eq!(stopped.code, ErrorCode::Refused, "{line}: {stopped}");
                assert!(stopped.message.contains("\"Delete zone\""), "{stopped}");
                desk.until(line, |desk| desk.told() == told);
            }
            assert_eq!(desk.platform.asked.len(), 0);
            desk.end();
        });
    }
}
