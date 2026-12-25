use super::moment::{Arrow, Date, Moment, Part, Time, Wanted};

/// `text` as a moment, of a date and a time.
pub(super) fn at(text: &str) -> Moment {
    let wanted = Wanted::parse(text).expect("a date and a time");
    Moment {
        date: wanted.date.expect("a date"),
        time: wanted.time.expect("a time"),
    }
}

#[test]
fn a_date_a_time_or_both_are_read() {
    let date = Date {
        year: 2027,
        month: 3,
        day: 14,
    };
    let time = |hour, minute, second| Time {
        hour,
        minute,
        second,
        millis: 0,
    };
    for (text, date, time) in [
        ("2027-03-14", Some(date), None),
        (" 2027-03-14 ", Some(date), None),
        ("07:30", None, Some(time(7, 30, 0))),
        ("7:30:15", None, Some(time(7, 30, 15))),
        ("2027-03-14T19:30", Some(date), Some(time(19, 30, 0))),
        ("2027-03-14 19:30:05", Some(date), Some(time(19, 30, 5))),
    ] {
        assert_eq!(Wanted::parse(text), Some(Wanted { date, time }), "{text}");
    }
}

#[test]
fn a_text_that_could_be_another_date_is_none() {
    for text in [
        "",
        "3/14/2027",
        "14-03-2027",
        "27-03-14",
        "2027-3-14",
        "2027-02-29",
        "2027-13-01",
        "2027-00-01",
        "2027-03-00",
        "2027-03",
        "2027-03-14-15",
        "24:00",
        "07:60",
        "7",
        "7:30 PM",
        "7:3",
        "+7:30",
        "2027-03-14T",
        "2027-03-14T7",
        "T07:30",
        "tomorrow",
    ] {
        assert_eq!(Wanted::parse(text), None, "{text}");
    }
    for leap in ["2028-02-29", "2000-02-29"] {
        assert!(Wanted::parse(leap).is_some(), "{leap}");
    }
    assert_eq!(Wanted::parse("2100-02-29"), None);
}

#[test]
fn a_part_goes_round_alone_and_a_day_too_many_becomes_the_last() {
    for (from, part, arrow, to) in [
        (
            "2027-12-14T07:30",
            Part::Month,
            Arrow::Up,
            "2027-01-14T07:30",
        ),
        (
            "2027-01-31T07:30",
            Part::Month,
            Arrow::Up,
            "2027-02-28T07:30",
        ),
        (
            "2028-02-29T07:30",
            Part::Year,
            Arrow::Down,
            "2027-02-28T07:30",
        ),
        ("2027-04-30T07:30", Part::Day, Arrow::Up, "2027-04-01T07:30"),
        (
            "2027-04-30T23:30",
            Part::Hour,
            Arrow::Up,
            "2027-04-30T00:30",
        ),
        (
            "2027-04-30T23:00",
            Part::Minute,
            Arrow::Down,
            "2027-04-30T23:59",
        ),
        (
            "2027-04-30T19:30",
            Part::Half,
            Arrow::Up,
            "2027-04-30T07:30",
        ),
    ] {
        let turned = at(from).turned(part, arrow);
        assert_eq!(turned, at(to), "{from} {part:?} {arrow:?}");
        assert_eq!(turned.part_since(at(from)), Some(part), "{from}");
    }
    let from = at("2027-04-30T19:30");
    assert_eq!(from.part_since(from), None);
    assert_eq!(at("2027-05-01T19:30").part_since(from), None);
}

#[test]
fn a_step_to_a_moment_passes_no_end_and_no_noon() {
    let steps = |to: &str, part| -> Vec<(String, Arrow)> {
        let steps = at(to).steps_to(part);
        steps
            .map(|(from, arrow)| (from.to_string(), arrow))
            .collect()
    };
    let none: [(String, Arrow); 0] = [];
    let one = |from: &str, arrow| [(from.to_owned(), arrow)];
    assert_eq!(
        steps("2027-01-14T07:30", Part::Month),
        one("2027-02-14T07:30:00", Arrow::Down)
    );
    // February has no such day, and April neither.
    assert_eq!(steps("2027-03-31T07:30", Part::Month), none);
    assert_eq!(steps("2028-02-29T07:30", Part::Year), none);
    assert_eq!(
        steps("2027-03-14T12:30", Part::Hour),
        one("2027-03-14T13:30:00", Arrow::Down)
    );
    assert_eq!(
        steps("2027-03-14T19:30", Part::Half),
        one("2027-03-14T07:30:00", Arrow::Up)
    );
    // Whatever the moment, some part of its date has a step to it.
    for to in ["2028-02-29T00:00", "2027-01-31T00:00", "2027-12-31T23:59"] {
        assert!(at(to).steps_to(Part::Day).next().is_some(), "{to}");
    }
}
