//! What `set` does to each control of a web page. Ignored by default. Run
//! the canary first (see `foreground/canary.rs`), then by hand
//! `cargo test -p offhand-windows --test own_web_controls -- --ignored --nocapture`.
//!
//! It makes a desktop and starts Edge on it and nowhere else, on a profile
//! of its own, showing a page that notes every change its controls tell it
//! of. Nothing comes onto the person's screen and nothing is typed.

#![cfg(windows)]

#[allow(dead_code)]
mod own_browser_edge;
#[allow(dead_code)]
mod own_desk;
mod own_page_file;

use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Role;
use offhand_core::platform::{ElementAction, Platform, RawElement, WindowHandle};
use offhand_windows::WindowsPlatform;
use own_desk::{all, wait_for};

const PAGE: &str = r##"<!doctype html>
<html lang="en">
<head><meta charset="utf-8"><title>offhand controls</title></head>
<body>
  <p><select aria-label="Country"><option>Choose</option><option>Norway</option></select></p>
  <p><select aria-label="City">
    <optgroup label="North"><option>Oslo</option><option>Bergen</option></optgroup>
    <optgroup label="South"><option>Madrid</option><option disabled>Rome</option></optgroup>
  </select></p>
  <p><input aria-label="Fruit" list="fruits"><datalist id="fruits"><option>Plum</option></datalist></p>
  <p><input aria-label="Many" type="number"></p>
  <p><input aria-label="Loud" type="range" max="10" value="2"></p>
  <p><input aria-label="Small" type="radio"> <input aria-label="Gift" type="checkbox"></p>
  <p><input aria-label="Day" type="date"> <input aria-label="Shade" type="color"></p>
  <p><textarea aria-label="Notes"></textarea> <input aria-label="Fixed" value="1" readonly></p>
  <div aria-label="Made" role="slider" tabindex="0" aria-valuemin="0" aria-valuemax="10"
       aria-valuenow="3">three</div>
  <button aria-label="Apart" role="combobox" aria-expanded="false" aria-controls="apart">none</button>
  <div id="apart" role="listbox" hidden><div role="option">Here</div></div>
  <p><select aria-label="Tags" multiple><option>red</option><option>blue</option></select></p>
  <p><select aria-label="Slow"><option>First</option></select></p>
  <p id="told">told:</p>
  <p>the end</p>
  <script>
    const apart = document.querySelector("button");
    apart.addEventListener("click", () => {
      const open = apart.getAttribute("aria-expanded") === "true";
      apart.setAttribute("aria-expanded", String(!open));
      document.getElementById("apart").hidden = open;
    });
    // An option that comes a moment after the list opened.
    const slow = document.querySelector("[aria-label=Slow]");
    const wait = setInterval(() => {
      if (!slow.matches(":open")) return;
      clearInterval(wait);
      setTimeout(() => slow.add(new Option("Later")), 400);
    }, 50);
    for (const control of document.querySelectorAll("select, input"))
      control.addEventListener("change", () => {
        document.getElementById("told").textContent +=
          " " + control.getAttribute("aria-label") + "=" + control.value;
      });
  </script>
</body>
</html>
"##;

struct Page(WindowsPlatform, WindowHandle);

impl Page {
    /// The page once it can be read: a read can fail while Edge redraws
    /// it, as when a list closes. Core reads again then too.
    fn read(&mut self) -> RawElement {
        let mut last = None;
        let read = wait_for(|| match self.0.snapshot(self.1) {
            Ok(root) => Some(root),
            Err(error) => {
                last = Some(error);
                None
            }
        });
        read.unwrap_or_else(|| panic!("the page is read: {last:?}"))
    }

    /// The control `on` once a read lists it: while a list closes, one can
    /// miss a part of the page.
    fn control(&mut self, (role, name): (Role, &str)) -> RawElement {
        let is_it = |element: &&RawElement| element.role == role && element.name == name;
        let mut listed = || all(&self.read()).into_iter().find(is_it).cloned();
        wait_for(&mut listed).unwrap_or_else(|| panic!("the page has a {role:?} named {name:?}"))
    }

    fn act(&mut self, on: (Role, &str), action: &ElementAction) -> Result<(), Error> {
        let on = self.control(on);
        self.0.act(on.handle, action)
    }

    fn set(&mut self, on: (Role, &str), value: &str) -> Result<(), Error> {
        self.act(on, &ElementAction::SetValue(value.to_owned()))
    }

    /// Waits until the page says it was told of `changes` and no other.
    fn told(&mut self, changes: &str) {
        let line = format!("told:{changes}");
        let mut last = None;
        let told = wait_for(|| {
            let root = self.read();
            let told = |text: &&RawElement| text.name.starts_with("told:");
            last = all(&root).into_iter().find(told).map(|e| e.name.clone());
            (last.as_ref() == Some(&line)).then_some(())
        });
        assert!(told.is_some(), "the page says {last:?}, not {line:?}");
    }

    /// The value of the list `name`, and whether it is open.
    fn list(&mut self, name: &str) -> (Option<String>, Option<bool>) {
        let list = self.control((Role::ComboBox, name));
        (list.value, list.state.expanded)
    }
}

#[test]
#[ignore = "opens Edge on a desktop of its own: run by hand"]
fn set_chooses_an_option_by_name_and_is_offered_only_where_it_does_something() {
    const COUNTRY: (Role, &str) = (Role::ComboBox, "Country");
    const CITY: (Role, &str) = (Role::ComboBox, "City");
    own_page_file::shown(PAGE, "offhand controls", |platform, window| {
        let mut page = Page(platform, window);
        let root = page.read();
        let sets = |name: &str| {
            let is_it = |element: &&&RawElement| {
                element.name == name && !matches!(element.role, Role::Text | Role::Group)
            };
            let elements = all(&root);
            let found = elements.iter().find(is_it);
            let found = found.unwrap_or_else(|| panic!("the page has {name:?}"));
            found.capabilities.set_value
        };
        for name in ["Country", "City", "Fruit", "Many", "Loud", "Day", "Notes"] {
            assert!(sets(name), "{name}");
        }
        for name in ["Small", "Gift", "Shade", "Tags", "Fixed"] {
            assert!(!sets(name), "{name}");
        }

        page.set(COUNTRY, "Norway").expect("the option is chosen");
        page.told(" Country=Norway");
        // An option in a group, in a list that is open already.
        page.act(CITY, &ElementAction::Expand)
            .expect("the list is opened");
        wait_for(|| (page.list("City").1 == Some(true)).then_some(())).expect("it is open");
        page.set(CITY, "Madrid").expect("the option is chosen");
        page.told(" Country=Norway City=Madrid");
        assert_eq!(page.list("City"), (Some("Madrid".to_owned()), Some(false)));
        // No such option, one of another case, or one the page has turned
        // off: nothing is chosen.
        let (none, off) = ("no option of exactly this name", "disabled");
        for (name, why) in [("Paris", none), ("oslo", none), ("", none), ("Rome", off)] {
            let refused = page.set(CITY, name).expect_err("it cannot be chosen");
            assert_eq!(refused.code, ErrorCode::Unsupported, "{refused}");
            assert!(refused.message.contains(why), "{name:?}: {refused}");
            assert_eq!(page.list("City"), (Some("Madrid".to_owned()), Some(false)));
        }
        for (on, value) in [
            ((Role::ComboBox, "Fruit"), "Plum"),
            ((Role::Slider, "Loud"), "7"),
        ] {
            page.set(on, value).expect("the value is set");
        }
        page.told(" Country=Norway City=Madrid Fruit=Plum Loud=7");
        // What a page made itself: a slider that takes no value, and a list
        // whose options are elsewhere, which is left closed. And a value
        // the browser's own slider does not have.
        for (on, value, why) in [
            ((Role::Slider, "Made"), "8", "does not show that value"),
            ((Role::Slider, "Loud"), "loud", "takes a number"),
            ((Role::Slider, "Loud"), "99", "does not show that value"),
            ((Role::ComboBox, "Apart"), "Here", "no options of its own"),
        ] {
            let refused = page.set(on, value).expect_err("the page takes no value");
            assert!(refused.message.contains(why), "{refused}");
        }
        wait_for(|| (page.list("Apart").1 == Some(false)).then_some(())).expect("it is closed");
        page.set((Role::ComboBox, "Slow"), "Later")
            .expect("the late option is chosen");
        // The slider went to its end at 99, which the line above said.
        page.told(" Country=Norway City=Madrid Fruit=Plum Loud=7 Loud=10 Slow=Later");
    });
}
