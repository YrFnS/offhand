//! What `set` does to the dates and times of a web page. Ignored by default.
//! Run the canary first (see `foreground/canary.rs`), then by hand
//! `cargo test -p offhand-windows --test own_web_dates -- --ignored --nocapture`.
//!
//! It makes a desktop and starts Edge on it and nowhere else, on a profile of
//! its own, showing a page that notes what its fields tell it. The one thing
//! that comes onto the person's screen is the watch window, without which no
//! key is posted. No name of a part and no order of theirs is written here:
//! both follow the language and the region of the system.

#![cfg(windows)]

#[allow(dead_code)]
mod own_browser_edge;
#[allow(dead_code)]
mod own_desk;
mod own_page_file;

use offhand_core::config::Watch;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Role;
use offhand_core::platform::{ElementAction, Platform, RawElement, WindowHandle};
use offhand_windows::WindowsPlatform;
use own_desk::{all, wait_for};

const PAGE: &str = r##"<!doctype html>
<html lang="en">
<head><meta charset="utf-8"><title>offhand dates</title></head>
<body>
  <p><input aria-label="Day" type="date" value="2026-05-06"> <input aria-label="Empty" type="date"></p>
  <p><input aria-label="Clock" type="time" value="07:08"> <input aria-label="No clock" type="time"></p>
  <p><input aria-label="Precise" type="time" step="1" value="07:08:09"></p>
  <p><input aria-label="Both" type="datetime-local"></p>
  <p><input aria-label="Month" type="month"> <input aria-label="Week" type="week"></p>
  <p><input aria-label="Few" type="date" min="2027-03-02" max="2027-03-09"></p>
  <p><input aria-label="Fixed" type="date" value="2026-05-06" readonly></p>
  <p><input aria-label="Off" type="date" value="2026-05-06" disabled></p>
  <div aria-label="Frame" role="group" tabindex="0">a frame</div>
  <p id="input">input:</p>
  <p id="change">change:</p>
  <p>the end</p>
  <script>
    // The last value that each field told of, in the order of the page.
    for (const kind of ["input", "change"]) {
      const told = {};
      document.addEventListener(kind, (event) => {
        told[event.target.getAttribute("aria-label")] = event.target.value;
        document.getElementById(kind).textContent = kind + ":" +
          Object.keys(told).map((name) => ` ${name}=${told[name]}`).join("");
      });
    }
  </script>
</body>
</html>
"##;

struct Page(WindowsPlatform, WindowHandle);

impl Page {
    /// The field called `name` once a read lists it. A read can fail while
    /// Edge draws the page again.
    fn field(&mut self, name: &str) -> RawElement {
        let field = |root: RawElement| {
            let is_it = |element: &&RawElement| element.name == name && element.role != Role::Text;
            all(&root).into_iter().find(is_it).cloned()
        };
        wait_for(|| self.0.snapshot(self.1).ok().and_then(field))
            .unwrap_or_else(|| panic!("the page has a field named {name:?}"))
    }

    fn set(&mut self, name: &str, value: &str) -> Result<(), Error> {
        let field = self.field(name).handle;
        let began = std::time::Instant::now();
        let set = self
            .0
            .act(field, &ElementAction::SetValue(value.to_owned()));
        println!("SET {name} to {value:?} in {:?}: {set:?}", began.elapsed());
        set
    }

    /// Waits until the page says that the last thing `name` told it, in both
    /// events, is `value`.
    fn told(&mut self, name: &str, value: &str) {
        let told = format!(" {name}={value} ");
        let mut last = Vec::new();
        let is = |root: RawElement| {
            let line = |kind: &str| {
                let texts = all(&root);
                let line = texts.iter().find(|text| text.name.starts_with(kind));
                format!(
                    "{} ",
                    line.map(|line| line.name.as_str()).unwrap_or_default()
                )
            };
            last = vec![line("input:"), line("change:")];
            last.iter().all(|line| line.contains(&told)).then_some(())
        };
        let mut is = is;
        let told = wait_for(|| self.0.snapshot(self.1).ok().and_then(&mut is));
        assert!(told.is_some(), "{name} is {value}: {last:?}");
    }
}

#[test]
#[ignore = "opens Edge on a desktop of its own: run by hand"]
fn set_puts_a_date_and_a_time_into_the_fields_of_a_page_and_the_page_sees_it() {
    own_page_file::shown(PAGE, "offhand dates", |platform, window| {
        let mut page = Page(platform, window);
        for name in [
            "Day", "Empty", "Clock", "No clock", "Precise", "Both", "Month", "Week",
        ] {
            let field = page.field(name);
            assert!(field.capabilities.set_value, "{name}");
            let parts = all(&field).into_iter().skip(1);
            for part in parts.filter(|part| part.role == Role::Other) {
                println!("PART {:?} {:?}", part.name, part.value);
                assert!(!part.capabilities.set_value, "{:?}", part.name);
            }
        }
        for name in ["Off", "Frame"] {
            assert!(!page.field(name).capabilities.set_value, "{name}");
        }

        // While nobody is shown the desktop, no key is posted.
        let unseen = page.set("Day", "2027-03-14").expect_err("no key is posted");
        assert_eq!(unseen.code, ErrorCode::Refused, "{unseen}");
        assert_eq!(page.field("Day").value.as_deref(), Some("2026-05-06"));
        let shown = page.0.show_own_desktop(&Watch::default());
        shown.expect("the watch window is made");

        for (name, value) in [
            ("Day", "2027-03-14"),
            // The month and the day of a field that has both, and only one of
            // them again, right after it was given.
            ("Day", "2028-02-29"),
            ("Day", "2028-02-02"),
            ("Day", "2028-02-01"),
            ("Day", "2028-02-12"),
            ("Day", "2026-12-31"),
            ("Empty", "2027-11-01"),
            ("Clock", "21:05"),
            ("Clock", "00:00"),
            ("Clock", "12:00"),
            ("Clock", "12:01"),
            ("Clock", "12:02"),
            ("No clock", "00:00"),
            ("Precise", "23:59:58"),
            ("Both", "2027-03-14T07:30"),
            ("Both", "2027-03-14T19:30"),
            ("Month", "2027-03"),
            ("Month", "2026-12"),
            ("Week", "2027-W11"),
            ("Few", "2027-03-04"),
        ] {
            page.set(name, value).expect("the field takes it");
            assert_eq!(page.field(name).value.as_deref(), Some(value), "{name}");
            page.told(name, value);
        }

        for (name, value, why) in [
            ("Day", "2027-02-30", "no date or time"),
            ("Day", "03/14/2027", "no date or time"),
            ("Day", "07:30", "another kind"),
            ("Day", "2027-03", "another kind"),
            ("Clock", "2027-03-14", "another kind"),
            ("Clock", "07:30:15", "no seconds"),
            ("Both", "2027-03-14", "another kind"),
            ("Week", "2027-03", "another kind"),
            ("Few", "2027-03-10", "takes only 2 to 9"),
            ("Few", "2026-03-04", "takes only 2027 to 2027"),
            ("Fixed", "2027-03-14", "can only be read"),
            ("Off", "2027-03-14", "disabled"),
        ] {
            let held = page.field(name).value;
            let refused = page.set(name, value).expect_err("it is refused");
            assert_eq!(refused.code, ErrorCode::Unsupported, "{refused}");
            assert!(refused.message.contains(why), "{name} {value}: {refused}");
            assert_eq!(page.field(name).value, held, "{name}");
        }
    });
}
