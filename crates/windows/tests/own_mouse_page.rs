//! The mouse on a web page that Edge shows on a desktop of offhand's own:
//! each button, a double click, the wheel and a drag, through a background
//! session. Ignored by default; run by hand with
//! `cargo test -p offhand-windows --test own_mouse_page -- --ignored --nocapture`.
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
