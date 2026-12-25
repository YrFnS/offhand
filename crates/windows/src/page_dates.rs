//! Dates and times as a page writes them, and which part of a field for one
//! takes which number. Nothing here calls the OS: `platform::choose::date` reads the
//! parts and gives them their numbers.
//!
//! The parts come in the order of the language of the system, and so do
//! their names and the hint each has for what goes in (`mm`, `tt`). None of
//! that is gone by. A part says the least and the most it takes, a year far
//! more than any other, and the hint of a part of a time is dashes in every
//! language. The parts of a time stand in one order everywhere, but for
//! the half of the day, which comes first in some languages.
//!
//! A page can hold a date to a part of a month. Its field then has the month
//! as a part that takes one number, and the day as one that takes a few.

/// A day of a year, as one of the three kinds of field for one has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Day {
    /// The year, the month and the day.
    Date(u32, u32, u32),
    /// The year and the month.
    Month(u32, u32),
    /// The year and the week.
    Week(u32, u32),
}

/// A date, a time or both. The time is the hours of 24, the minutes, the
/// seconds and the thousandths.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Moment {
    pub day: Option<Day>,
    pub time: Option<[u32; 4]>,
}

/// What is told of a text that is no `Moment`.
pub(crate) const WRITTEN: &str = "a date or a time is written as a page keeps it: `2027-03-14`, \
                                  `07:30`, `2027-03-14T07:30`, and for a field of a month or a \
                                  week `2027-03` or `2027-W11`";

/// One part of a field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Part {
    /// The least and the most it takes.
    pub least: u32,
    pub most: u32,
    /// The number it holds.
    pub now: Option<u32>,
    /// Its hint is dashes, as that of each part of a time is.
    pub dashes: bool,
    pub enabled: bool,
}

/// What `part` of a field, by its place, is to hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Entry {
    pub part: usize,
    pub number: u32,
    /// The part may show a word for its number, as `March` and `PM`, and
    /// takes no digits then: the arrow keys go through what it has.
    pub steps: bool,
}

/// Why a field does not take a moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unfit {
    /// It is for another kind of moment, or its parts are not understood.
    Kind,
    /// It has no part for the seconds, or for the thousandths of one.
    Seconds,
    /// One of its parts does not take this number, but `least` to `most`.
    Range { number: u32, least: u32, most: u32 },
}

/// `text` as a number, when it is `digits` digits and nothing else.
fn number(text: &str, digits: usize) -> Option<u32> {
    let plain = text.len() == digits && text.bytes().all(|byte| byte.is_ascii_digit());
    plain.then(|| text.parse().ok()).flatten()
}

fn leap(year: u32) -> bool {
    year.is_multiple_of(4) && !year.is_multiple_of(100) || year.is_multiple_of(400)
}

const fn days(year_is_leap: bool, month: u32) -> u32 {
    match month {
        2 if year_is_leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// How many weeks `year` has: 53 when it begins on a Thursday, or ends on
/// one.
fn weeks(year: u32) -> u32 {
    // The weekday of the last day of a year, with 0 for a Sunday.
    let ends = |year: u32| (year + year / 4 - year / 100 + year / 400) % 7;
    if ends(year) == 4 || ends(year - 1) == 3 {
        53
    } else {
        52
    }
}

fn day(text: &str) -> Option<Day> {
    let (year, rest) = text.split_once('-')?;
    let year = number(year, 4).filter(|year| *year > 0)?;
    if let Some(week) = rest.strip_prefix('W') {
        let week = number(week, 2)?;
        return (1..=weeks(year))
            .contains(&week)
            .then_some(Day::Week(year, week));
    }
    let (month, day) = match rest.split_once('-') {
        Some((month, day)) => (month, Some(day)),
        None => (rest, None),
    };
    let month = number(month, 2).filter(|month| (1..=12).contains(month))?;
    let Some(day) = day else {
        return Some(Day::Month(year, month));
    };
    let day = number(day, 2)?;
    let there = (1..=days(leap(year), month)).contains(&day);
    there.then_some(Day::Date(year, month, day))
}

fn time(text: &str) -> Option<[u32; 4]> {
    let (text, thousandths) = match text.split_once('.') {
        // `.5` is half a second.
        Some((text, part)) if (1..=3).contains(&part.len()) => {
            (text, Some(number(&format!("{part:0<3}"), 3)?))
        }
        Some(_) => return None,
        None => (text, None),
    };
    let parts: Option<Vec<u32>> = text.split(':').map(|part| number(part, 2)).collect();
    let (hour, minute, second) = match parts?[..] {
        [hour, minute] if thousandths.is_none() => (hour, minute, 0),
        [hour, minute, second] => (hour, minute, second),
        _ => return None,
    };
    let there = hour < 24 && minute < 60 && second < 60;
    there.then_some([hour, minute, second, thousandths.unwrap_or(0)])
}

/// The moment `text` names, or None: one that is written in another way, or
/// that no calendar has, as the 30th of February.
pub(crate) fn moment(text: &str) -> Option<Moment> {
    let text = text.trim();
    if let Some((date, clock)) = text.split_once(['T', ' ']) {
        let day = day(date).filter(|day| matches!(day, Day::Date(..)))?;
        return Some(Moment {
            day: Some(day),
            time: Some(time(clock)?),
        });
    }
    if text.contains(':') {
        return time(text).map(|time| Moment {
            day: None,
            time: Some(time),
        });
    }
    day(text).map(|day| Moment {
        day: Some(day),
        time: None,
    })
}

/// What a part of a field is, in the order the parts are given their numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum What {
    Year,
    Month,
    Week,
    Day,
    /// The half of the day: 1 before noon and 2 after.
    Half,
    Hour,
    Minute,
    Second,
    Thousandth,
}

/// What each of `parts` is, or None for a field with others than those of a
/// browser. One for a month and one for a week look alike where a page holds
/// them to a few, and are none either.
fn are(parts: &[Part]) -> Option<Vec<What>> {
    let (years, others): (Vec<usize>, Vec<usize>) =
        (0..parts.len()).partition(|at| parts[*at].most > 999);
    let mut are = vec![None; parts.len()];
    let clock = match years[..] {
        [] => others,
        [year] => {
            are[year] = Some(What::Year);
            let alone = others.len() < 3;
            let (clock, date): (Vec<usize>, Vec<usize>) =
                (others.into_iter()).partition(|at| !alone && parts[*at].dashes);
            for (at, what) in of_date(&date, parts)? {
                are[at] = Some(what);
            }
            clock
        }
        // The page made it of parts of its own.
        _ => return None,
    };
    if !clock.is_empty() {
        for (at, what) in of_clock(&clock, parts)? {
            are[at] = Some(what);
        }
    }
    are.into_iter().collect()
}

/// What the parts of a date at the places `date` are, beside its year.
fn of_date(date: &[usize], parts: &[Part]) -> Option<Vec<(usize, What)>> {
    if let [other] = *date {
        return match (parts[other].least, parts[other].most) {
            (1, 12) => Some(vec![(other, What::Month)]),
            (1, 52 | 53) => Some(vec![(other, What::Week)]),
            _ => None,
        };
    }
    let [one, two] = *date else {
        return None;
    };
    let is = |at: usize, most| parts[at].least >= 1 && parts[at].most <= most;
    let could_be = |month, day| is(month, 12) && is(day, 31);
    let single = |at: usize| parts[at].least == parts[at].most;
    let (month, day) = match (could_be(one, two), could_be(two, one)) {
        (true, false) => (one, two),
        (false, true) => (two, one),
        // The days are a few only in a month that is fixed.
        (true, true) if single(one) && !single(two) => (one, two),
        (true, true) if single(two) && !single(one) => (two, one),
        (true, true) | (false, false) => return None,
    };
    Some(vec![(month, What::Month), (day, What::Day)])
}

/// What the parts of a time at the places `clock` are.
fn of_clock(clock: &[usize], parts: &[Part]) -> Option<Vec<(usize, What)>> {
    // The half of the day is the last part or the first, where there is one.
    let is_half = |at: &usize| parts[*at].least == 1 && parts[*at].most == 2;
    let last = clock.split_last().filter(|(at, _)| is_half(at));
    let first = clock.split_first().filter(|(at, _)| is_half(at));
    let halved = [last, first].into_iter().flatten();
    let halved = halved.map(|(half, rest)| (Some(*half), rest));
    halved.chain([(None, clock)]).find_map(|(half, rest)| {
        let whats = [What::Hour, What::Minute, What::Second, What::Thousandth];
        let most = [if half.is_some() { 12 } else { 24 }, 59, 59, 999];
        let fits = rest
            .iter()
            .zip(most)
            .all(|(at, most)| parts[*at].most <= most);
        if !fits || !(2..=4).contains(&rest.len()) {
            return None;
        }
        let half = half.map(|half| (half, What::Half));
        Some(rest.iter().copied().zip(whats).chain(half).collect())
    })
}

impl Moment {
    /// The number of its part `what`, None for one it has not. The hours are
    /// those of 24.
    fn number(&self, what: What) -> Option<u32> {
        let time = |at: usize| self.time.map(|time| time[at]);
        match (what, self.day) {
            (What::Year, Some(Day::Date(year, ..) | Day::Month(year, _) | Day::Week(year, _))) => {
                Some(year)
            }
            (What::Month, Some(Day::Date(_, month, _) | Day::Month(_, month))) => Some(month),
            (What::Week, Some(Day::Week(_, week))) => Some(week),
            (What::Day, Some(Day::Date(_, _, day))) => Some(day),
            (What::Year | What::Month | What::Week | What::Day, _) => None,
            (What::Half, _) => time(0).map(|hour| if hour < 12 { 1 } else { 2 }),
            (What::Hour, _) => time(0),
            (What::Minute, _) => time(1),
            (What::Second, _) => time(2),
            (What::Thousandth, _) => time(3),
        }
    }

    /// Whether it is for a field whose parts are `are`: both have the same
    /// parts, but for the seconds and what is below them.
    fn is_for(&self, are: &[What]) -> bool {
        [What::Year, What::Month, What::Week, What::Day, What::Hour]
            .iter()
            .all(|what| self.number(*what).is_some() == are.contains(what))
    }
}

/// The hour of a day as the part `hours` of a clock has it: midnight and noon
/// are 12 on one clock, 0 on another, and midnight is 24 on a third.
fn on_clock(hour: u32, hours: &Part, half: bool) -> u32 {
    let hour = if half { hour % 12 } else { hour };
    if hour == 0 && hours.least > 0 && hours.most.is_multiple_of(12) {
        hours.most
    } else {
        hour
    }
}

/// What each of `parts` is to hold for the field to hold `moment`, without
/// those that hold it already.
pub(crate) fn entries(moment: Moment, parts: &[Part]) -> Result<Vec<Entry>, Unfit> {
    let are = are(parts)
        .filter(|are| moment.is_for(are))
        .ok_or(Unfit::Kind)?;
    for what in [What::Second, What::Thousandth] {
        if !are.contains(&what) && moment.number(what).is_some_and(|number| number != 0) {
            return Err(Unfit::Seconds);
        }
    }
    let half = are.contains(&What::Half);
    let mut order: Vec<(What, usize)> = are.iter().copied().zip(0..).collect();
    order.sort_unstable();
    let mut entries = Vec::new();
    for (what, at) in order {
        let part = parts[at];
        let number = moment.number(what).ok_or(Unfit::Kind)?;
        let number = if what == What::Hour {
            on_clock(number, &part, half)
        } else {
            number
        };
        // A part that is turned off stays at what it has.
        let (least, most) = match part.now {
            Some(now) if !part.enabled => (now, now),
            Some(_) | None => (part.least, part.most),
        };
        if !(least..=most).contains(&number) {
            return Err(Unfit::Range {
                number,
                least,
                most,
            });
        }
        if part.now != Some(number) {
            entries.push(Entry {
                part: at,
                number,
                // In a field for a month that part can be a word.
                steps: what == What::Half || what == What::Month && !are.contains(&What::Day),
            });
        }
    }
    Ok(entries)
}

/// What `parts` hold together, as a page has it as the value of their field:
/// nothing while one of them holds nothing, and while they make no day there
/// is. None for parts that are not understood.
pub(crate) fn value(parts: &[Part]) -> Option<String> {
    let are = are(parts)?;
    if parts.iter().any(|part| part.now.is_none()) {
        return Some(String::new());
    }
    let held = |what| parts[are.iter().position(|is| *is == what)?].now;
    // A `Moment` has no later one.
    if held(What::Year) > Some(9999) {
        return None;
    }
    let mut text = String::new();
    for (what, before, digits) in [
        (What::Year, "", 4),
        (What::Month, "-", 2),
        (What::Week, "-W", 2),
        (What::Day, "-", 2),
        (What::Hour, "T", 2),
        (What::Minute, ":", 2),
        (What::Second, ":", 2),
        (What::Thousandth, ".", 3),
    ] {
        let Some(number) = held(what) else {
            continue;
        };
        let number = match (what, held(What::Half)) {
            (What::Hour, Some(half)) => number % 12 + 12 * (half - 1),
            (What::Hour, None) => number % 24,
            _ => number,
        };
        let before = if text.is_empty() { "" } else { before };
        text += &format!("{before}{number:0digits$}");
    }
    Some(moment(&text).map_or_else(String::new, |_| text))
}
