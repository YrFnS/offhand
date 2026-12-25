use super::moment::{Moment, Part, Wanted};
use super::moment_tests::at;
use super::turning::{Kind, Range, Seen, Step, turn};

const DATE: &[Option<Part>] = &[Some(Part::Month), Some(Part::Day), Some(Part::Year)];
const TIME: &[Option<Part>] = &[
    Some(Part::Hour),
    Some(Part::Minute),
    Some(Part::Second),
    Some(Part::Half),
];

/// A picker as those of Windows were seen to be: nothing is selected in it at
/// first, it takes nothing outside its range, a key that would leave the
/// range stops at its end, a key does nothing on the check box or while that is
/// not ticked, and a picker with one goes back to it with each date it is given.
struct Picker {
    holds: Option<Moment>,
    range: Range,
    /// The parts it shows, None for its check box.
    parts: &'static [Option<Part>],
    selected: Option<usize>,
    /// What its app makes of a date it hears of.
    app: fn(Moment) -> Moment,
    heard: Vec<String>,
}

impl Picker {
    fn new(holds: &str, parts: &'static [Option<Part>]) -> Self {
        Self {
            holds: Some(at(holds)),
            range: (None, None),
            parts,
            selected: None,
            app: |moment| moment,
            heard: Vec::new(),
        }
    }

    fn boxed(&self) -> bool {
        self.parts[0].is_none()
    }

    fn text(&self) -> String {
        let text = self.holds.map(|holds| holds.to_string());
        let text = text.unwrap_or_default();
        let shows = |part| self.parts.contains(&Some(part));
        let (date, time) = text.split_once('T').unwrap_or_default();
        let part = |shows, text: &str| {
            if shows {
                text.to_owned()
            } else {
                String::new()
            }
        };
        part(shows(Part::Year), date) + &part(shows(Part::Hour), time)
    }

    fn take(&mut self, step: Step) -> Seen {
        let (least, most) = self.range;
        if matches!(step, Step::Hold(_)) && self.boxed() {
            self.selected = Some(0);
        }
        match step {
            Step::Hold(None) => self.holds = None,
            Step::Hold(Some(to)) => {
                let below = least.is_some_and(|least| to < least);
                if !below && most.is_none_or(|most| to <= most) {
                    self.holds = Some(to);
                }
            }
            Step::Next => {
                let next = self.selected.map_or(0, |at| (at + 1) % self.parts.len());
                self.selected = Some(next);
            }
            Step::Press(arrow) => {
                let part = self.selected.and_then(|at| self.parts[at]);
                if let (Some(holds), Some(part)) = (self.holds, part) {
                    let mut now = holds.turned(part, arrow);
                    now = least.map_or(now, |least| now.max(least));
                    now = most.map_or(now, |most| now.min(most));
                    self.heard.push(now.to_string());
                    self.holds = Some((self.app)(now));
                }
            }
        }
        Seen {
            moment: self.holds,
            text: self.text(),
        }
    }

    fn set(&mut self, text: &str) -> Option<String> {
        let first = Seen {
            moment: self.holds,
            text: self.text(),
        };
        let wanted = Wanted::parse(text).expect("a text that a picker takes");
        let kind = Kind {
            range: self.range,
            boxed: self.boxed(),
        };
        turn(first, wanted, kind, |step| Ok(self.take(step))).expect("every step is answered")
    }

    fn told(&self) -> String {
        self.holds.expect("it holds a date").to_string()
    }
}

#[test]
fn the_app_hears_of_the_date_and_of_nothing_else_when_the_first_part_is_guessed() {
    let mut picker = Picker::new("2026-05-06T07:08", DATE);
    assert_eq!(picker.set("2027-03-14"), None);
    assert_eq!(picker.heard, ["2027-03-14T07:08:00"]);
    assert_eq!(picker.told(), "2027-03-14T07:08:00");
    // Again, with that part still selected, and the date it has once more.
    assert_eq!(picker.set("2030-12-31"), None);
    assert_eq!(picker.set("2030-12-31"), None);
    assert_eq!(picker.told(), "2030-12-31T07:08:00");
    assert_eq!(picker.heard.last(), Some(&picker.told()));
}

#[test]
fn every_date_is_come_to_from_every_part_with_two_dates_between_at_most() {
    for parts in [
        DATE,
        &[Some(Part::Day), Some(Part::Month), Some(Part::Year)],
        &[None, Some(Part::Year), Some(Part::Month), Some(Part::Day)],
        &[Some(Part::Month), Some(Part::Year)],
        &[Some(Part::Year)],
    ] {
        for selected in [None, Some(0), Some(1), Some(2)] {
            for to in ["2027-01-01", "2027-12-31", "2027-03-31", "2027-02-28"] {
                let mut picker = Picker::new("2026-05-06T07:08", parts);
                picker.selected = selected.filter(|at| *at < parts.len());
                assert_eq!(picker.set(to), None, "{parts:?} {selected:?} {to}");
                assert_eq!(picker.told(), format!("{to}T07:08:00"));
                assert_eq!(picker.heard.last(), Some(&picker.told()));
                assert!(picker.heard.len() <= 3, "{:?}", picker.heard);
            }
        }
    }
}

#[test]
fn a_time_alone_is_set_where_a_time_is_shown() {
    for to in ["00:00", "07:30", "12:00:59", "23:59"] {
        for selected in 0..TIME.len() {
            let mut picker = Picker::new("2026-05-06T07:08", TIME);
            picker.selected = Some(selected);
            assert_eq!(picker.set(to), None, "{to}");
            assert!(picker.told().starts_with(&format!("2026-05-06T{to}")));
            assert_eq!(picker.heard.last(), Some(&picker.told()));
        }
    }
    let mut both = Picker::new(
        "2026-05-06T07:08",
        &[
            Some(Part::Day),
            Some(Part::Month),
            Some(Part::Year),
            Some(Part::Hour),
        ],
    );
    assert_eq!(both.set("2027-03-14T19:30"), None);
    assert_eq!(both.told(), "2027-03-14T19:30:00");
}

#[test]
fn what_a_picker_does_not_show_is_refused_and_its_app_hears_nothing() {
    for (parts, text, why) in [
        (TIME, "2027-03-14", "shows no date"),
        (TIME, "2027-03-14T19:30", "shows no date"),
        (DATE, "19:30", "shows no time"),
        (DATE, "2027-03-14T19:30", "shows no time"),
    ] {
        let mut picker = Picker::new("2026-05-06T07:08", parts);
        let refused = picker.set(text).expect("it is refused");
        assert!(refused.contains(why), "{refused}");
        assert!(refused.ends_with("nothing was set"), "{refused}");
        assert_eq!(picker.told(), "2026-05-06T07:08:00");
        assert!(picker.heard.is_empty());
    }
}

#[test]
fn a_range_is_kept_and_named() {
    let ranged = || {
        let mut picker = Picker::new("2026-05-06T07:08", DATE);
        picker.range = (Some(at("2026-05-01T00:00")), Some(at("2026-12-31T00:00")));
        picker
    };
    let mut picker = ranged();
    let refused = picker.set("2027-03-14").expect("it is refused");
    assert!(
        refused.contains("2026-05-01T00:00:00 to 2026-12-31T00:00:00"),
        "{refused}"
    );
    assert!(picker.heard.is_empty());
    // The last day is asked for, and not a time after the last moment.
    for (to, holds) in [
        ("2026-12-31", "2026-12-31T00:00:00"),
        ("2026-05-01", "2026-05-01T07:08:00"),
        ("2026-12-30", "2026-12-30T07:08:00"),
    ] {
        for selected in 0..DATE.len() {
            let mut picker = ranged();
            picker.selected = Some(selected);
            assert_eq!(picker.set(to), None, "{to} {selected}");
            assert_eq!(picker.told(), holds);
            assert_eq!(picker.heard.last(), Some(&picker.told()));
        }
    }
}

#[test]
fn a_box_that_is_not_ticked_is_ticked_by_a_date_and_asks_for_one() {
    let parts = &[None, Some(Part::Month), Some(Part::Day), Some(Part::Year)];
    let mut picker = Picker::new("2026-05-06T07:08", parts);
    picker.holds = None;
    let refused = picker.set("07:30").expect("it is refused");
    assert!(refused.contains("no date while its box"), "{refused}");
    assert_eq!(picker.holds, None);
    assert_eq!(picker.set("2027-03-14"), None);
    assert_eq!(picker.heard, ["2027-03-14T00:00:00"]);
}

#[test]
fn a_date_that_the_app_does_not_keep_is_said_and_not_fought_over() {
    // To the first of its month.
    let mut picker = Picker::new("2026-05-06T07:08", DATE);
    picker.app = |moment| Moment {
        date: super::moment::Date {
            day: 1,
            ..moment.date
        },
        ..moment
    };
    let refused = picker.set("2027-03-14").expect("it is refused");
    assert!(refused.contains("does not keep that date"), "{refused}");
    assert!(refused.contains(&format!("it now holds {}", picker.told())));
    assert!(picker.heard.len() <= 2, "{:?}", picker.heard);
}

#[test]
fn a_picker_whose_keys_do_nothing_is_given_its_date_back() {
    let mut picker = Picker::new("2026-05-06T07:08", &[None]);
    let refused = picker.set("2027-03-14T19:30").expect("it is refused");
    assert!(refused.ends_with("nothing was set"), "{refused}");
    assert_eq!(picker.told(), "2026-05-06T07:08:00");
}
