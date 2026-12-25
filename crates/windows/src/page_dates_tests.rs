use super::page_dates::{Day, Entry, Moment, Part, Unfit, entries, moment, value};

const fn date(year: u32, month: u32, day: u32) -> Moment {
    Moment {
        day: Some(Day::Date(year, month, day)),
        time: None,
    }
}

const fn time(time: [u32; 4]) -> Moment {
    Moment {
        day: None,
        time: Some(time),
    }
}

#[test]
fn a_moment_is_read_as_a_page_writes_it() {
    let both = Moment {
        day: Some(Day::Date(2027, 3, 14)),
        time: Some([7, 30, 0, 0]),
    };
    let of = |day| Moment {
        day: Some(day),
        time: None,
    };
    for (text, is) in [
        ("2027-03-14", date(2027, 3, 14)),
        (" 2028-02-29 ", date(2028, 2, 29)),
        ("2000-02-29", date(2000, 2, 29)),
        ("07:30", time([7, 30, 0, 0])),
        ("23:59:58", time([23, 59, 58, 0])),
        ("00:00:01.5", time([0, 0, 1, 500])),
        ("00:00:01.005", time([0, 0, 1, 5])),
        ("2027-03-14T07:30", both),
        ("2027-03-14 07:30", both),
        ("2027-03", of(Day::Month(2027, 3))),
        ("2027-W11", of(Day::Week(2027, 11))),
        // 2026 begins on a Thursday, 2020 ends on one.
        ("2026-W53", of(Day::Week(2026, 53))),
        ("2020-W53", of(Day::Week(2020, 53))),
    ] {
        assert_eq!(moment(text), Some(is), "{text}");
    }
}

#[test]
fn a_moment_that_no_calendar_has_or_that_is_written_otherwise_is_none() {
    for text in [
        "",
        "2027-02-29",
        "2100-02-29",
        "2027-02-30",
        "2027-04-31",
        "2027-13-01",
        "2027-00-01",
        "2027-01-00",
        "0000-01-01",
        "2027-W53",
        "2027-W00",
        "2027-3-14",
        "27-03-14",
        "03/14/2027",
        "14.03.2027",
        "+027-03-14",
        "٢٠٢٧-03-14",
        "24:00",
        "7:30",
        "07:60",
        "07:30 PM",
        "07:30:00.",
        "07:30.5",
        "2027-03T07:30",
        "2027-03-14T",
        "tomorrow",
    ] {
        assert_eq!(moment(text), None, "{text}");
    }
}

const fn part(least: u32, most: u32) -> Part {
    Part {
        least,
        most,
        now: None,
        dashes: false,
        enabled: true,
    }
}

const fn of_time(least: u32, most: u32) -> Part {
    Part {
        dashes: true,
        ..part(least, most)
    }
}

const YEAR: Part = part(1, 275_760);
const MONTH: Part = part(1, 12);
const DAY: Part = part(1, 31);
const HOUR: Part = of_time(1, 12);
const SIXTY: Part = of_time(0, 59);
const HALF: Part = of_time(1, 2);

/// The part and the number of each entry, in the order they are given.
fn given(wanted: Moment, parts: &[Part]) -> Result<Vec<(usize, u32)>, Unfit> {
    let given = entries(wanted, parts)?.into_iter();
    Ok(given.map(|entry| (entry.part, entry.number)).collect())
}

#[test]
fn the_parts_of_a_date_are_told_by_what_they_take_and_not_by_their_order() {
    let wanted = date(2027, 3, 4);
    assert_eq!(
        given(wanted, &[MONTH, DAY, YEAR]),
        Ok(vec![(2, 2027), (0, 3), (1, 4)])
    );
    assert_eq!(
        given(wanted, &[DAY, MONTH, YEAR]),
        Ok(vec![(2, 2027), (1, 3), (0, 4)])
    );
    assert_eq!(
        given(wanted, &[YEAR, MONTH, DAY]),
        Ok(vec![(0, 2027), (1, 3), (2, 4)])
    );
}

#[test]
fn a_date_goes_into_a_field_that_is_held_to_some_days_of_one_month() {
    // March 2027, from the 2nd to the 9th.
    let one = |number| Part {
        now: Some(number),
        enabled: false,
        ..part(number, number)
    };
    let parts = [part(2, 9), one(3), one(2027)];
    assert_eq!(given(date(2027, 3, 4), &parts), Ok(vec![(0, 4)]));
    let refused = |number, least, most| {
        Err(Unfit::Range {
            number,
            least,
            most,
        })
    };
    assert_eq!(given(date(2027, 3, 10), &parts), refused(10, 2, 9));
    assert_eq!(given(date(2026, 3, 4), &parts), refused(2026, 2027, 2027));
}

#[test]
fn a_time_goes_by_the_clock_that_the_field_has() {
    let at = |hour, minute| time([hour, minute, 0, 0]);
    let twelve = [HOUR, SIXTY, HALF];
    for (hour, shown, half) in [(0, 12, 1), (7, 7, 1), (12, 12, 2), (21, 9, 2)] {
        assert_eq!(
            given(at(hour, 5), &twelve),
            Ok(vec![(2, half), (0, shown), (1, 5)]),
            "{hour}"
        );
        // Chinese and Korean have the half of the day first.
        assert_eq!(
            given(at(hour, 5), &[HALF, HOUR, SIXTY]),
            Ok(vec![(0, half), (1, shown), (2, 5)]),
            "{hour}"
        );
    }
    let day = of_time(0, 23);
    assert_eq!(given(at(21, 5), &[day, SIXTY]), Ok(vec![(0, 21), (1, 5)]));
    assert_eq!(given(at(0, 0), &[day, SIXTY]), Ok(vec![(0, 0), (1, 0)]));
    // A clock that goes from 0 to 11, and one from 1 to 24.
    let from_0 = [of_time(0, 11), SIXTY, HALF];
    assert_eq!(given(at(12, 0), &from_0), Ok(vec![(2, 2), (0, 0), (1, 0)]));
    let to_24 = [of_time(1, 24), SIXTY];
    assert_eq!(given(at(0, 5), &to_24), Ok(vec![(0, 24), (1, 5)]));
}

#[test]
fn only_the_half_of_a_day_and_the_month_of_a_month_field_are_stepped_to() {
    let steps = |wanted, parts: &[Part]| {
        let entries = entries(wanted, parts).expect("the field takes it");
        let stepped = entries.into_iter().filter(|entry| entry.steps);
        stepped
            .map(|Entry { part, .. }| part)
            .collect::<Vec<usize>>()
    };
    assert_eq!(steps(time([21, 5, 0, 0]), &[HOUR, SIXTY, HALF]), [2]);
    assert!(steps(date(2027, 3, 4), &[MONTH, DAY, YEAR]).is_empty());
    let month = moment("2027-03").expect("it is a month");
    assert_eq!(steps(month, &[MONTH, YEAR]), [0]);
}

#[test]
fn a_date_with_a_time_goes_into_the_parts_of_each_whichever_comes_first() {
    let wanted = moment("2027-03-14T21:05").expect("it is one");
    let parts = [MONTH, DAY, YEAR, HOUR, SIXTY, HALF];
    let date = vec![(2, 2027), (0, 3), (1, 14)];
    let whole = [date, vec![(5, 2), (3, 9), (4, 5)]].concat();
    assert_eq!(given(wanted, &parts), Ok(whole));
    let parts = [of_time(0, 23), SIXTY, DAY, MONTH, YEAR];
    let whole = vec![(4, 2027), (3, 3), (2, 14), (0, 21), (1, 5)];
    assert_eq!(given(wanted, &parts), Ok(whole));
}

#[test]
fn seconds_go_where_the_field_has_them() {
    let wanted = time([7, 30, 15, 250]);
    let day = of_time(0, 23);
    let thousandths = of_time(0, 999);
    assert_eq!(given(wanted, &[day, SIXTY]), Err(Unfit::Seconds));
    assert_eq!(given(wanted, &[day, SIXTY, SIXTY]), Err(Unfit::Seconds));
    let all = given(wanted, &[day, SIXTY, SIXTY, thousandths]);
    assert_eq!(all, Ok(vec![(0, 7), (1, 30), (2, 15), (3, 250)]));
    let none = given(time([7, 30, 0, 0]), &[day, SIXTY, SIXTY]);
    assert_eq!(none, Ok(vec![(0, 7), (1, 30), (2, 0)]));
}

#[test]
fn what_a_part_holds_already_is_not_given_again() {
    let holds = |part: Part, now| Part {
        now: Some(now),
        ..part
    };
    let parts = [holds(MONTH, 3), holds(DAY, 6), holds(YEAR, 2027)];
    assert_eq!(given(date(2027, 3, 14), &parts), Ok(vec![(1, 14)]));
    assert_eq!(given(date(2027, 3, 6), &parts), Ok(Vec::new()));
    // A 0 that is there is no part that holds nothing.
    let parts = [holds(HOUR, 7), holds(SIXTY, 0), holds(HALF, 1)];
    assert_eq!(given(time([7, 0, 0, 0]), &parts), Ok(Vec::new()));
}

#[test]
fn a_field_for_another_kind_of_moment_is_refused() {
    let date_parts = [MONTH, DAY, YEAR];
    let time_parts = [HOUR, SIXTY, HALF];
    let both = [date_parts, time_parts].concat();
    let week = [part(1, 53), YEAR];
    for (text, parts) in [
        ("07:30", &date_parts[..]),
        ("2027-03-14", &time_parts),
        ("2027-03-14", &both),
        ("07:30", &both),
        ("2027-03-14T07:30", &date_parts),
        ("2027-03", &date_parts),
        ("2027-03", &week),
        ("2027-W11", &[MONTH, YEAR]),
        ("2027-03-14", &week),
        // What a page made of spin buttons of its own.
        ("07:30", &[part(0, 100), part(0, 100)]),
        ("2027-03-14", &[YEAR, YEAR, DAY]),
        ("2027-03-14", &[]),
    ] {
        let wanted = moment(text).expect("it is a moment");
        assert_eq!(given(wanted, parts), Err(Unfit::Kind), "{text}");
    }
}

#[test]
fn a_field_holds_what_its_parts_hold() {
    let all = |parts: &[(Part, u32)]| -> Vec<Part> {
        let holds = |(part, now): &(Part, u32)| Part {
            now: Some(*now),
            ..*part
        };
        parts.iter().map(holds).collect()
    };
    let day = of_time(0, 23);
    let date = [(MONTH, 3), (DAY, 4), (YEAR, 2027)];
    for (parts, is) in [
        (all(&date), "2027-03-04"),
        (all(&[(HOUR, 12), (SIXTY, 5), (HALF, 1)]), "00:05"),
        (all(&[(HALF, 2), (HOUR, 12), (SIXTY, 5)]), "12:05"),
        (all(&[(HOUR, 9), (SIXTY, 5), (HALF, 2)]), "21:05"),
        (all(&[(day, 21), (SIXTY, 5), (SIXTY, 0)]), "21:05:00"),
        (all(&[(of_time(1, 24), 24), (SIXTY, 5)]), "00:05"),
        (
            all(&[(day, 1), (SIXTY, 2), (SIXTY, 3), (of_time(0, 999), 4)]),
            "01:02:03.004",
        ),
        (
            all(&[date.as_slice(), &[(day, 7), (SIXTY, 30)]].concat()),
            "2027-03-04T07:30",
        ),
        (all(&[(MONTH, 3), (YEAR, 27)]), "0027-03"),
        (all(&[(part(1, 53), 11), (YEAR, 2027)]), "2027-W11"),
        // No calendar has it, and a page has no value then.
        (all(&[(MONTH, 2), (DAY, 30), (YEAR, 2027)]), ""),
        // One part holds nothing.
        (vec![MONTH, DAY, YEAR], ""),
    ] {
        assert_eq!(value(&parts).as_deref(), Some(is));
        if !is.is_empty() {
            let is = moment(is).expect("it is a moment");
            assert_eq!(entries(is, &parts), Ok(Vec::new()));
        }
    }
    let spins = all(&[(part(0, 100), 3), (part(0, 100), 4)]);
    assert_eq!(value(&spins), None);
    assert_eq!(value(&all(&[(MONTH, 3), (YEAR, 12027)])), None);
}
