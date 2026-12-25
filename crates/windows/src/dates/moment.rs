//! A date with its time, the parts of it that a picker turns by a key, and
//! what a `set` line asks for.

use std::fmt;

/// A date and a time of the calendar that `SYSTEMTIME` has, which is the
/// Gregorian one whatever the picker shows. In order of time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Moment {
    pub date: Date,
    pub time: Time,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Date {
    pub year: u16,
    pub month: u16,
    pub day: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Time {
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
    pub millis: u16,
}

pub(crate) const MIDNIGHT: Time = Time {
    hour: 0,
    minute: 0,
    second: 0,
    millis: 0,
};

/// A part of a date that is selected on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part {
    Year,
    Month,
    Day,
    Hour,
    Minute,
    Second,
    /// Before noon or after it.
    Half,
}

/// The arrow keys that turn the selected part.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Arrow {
    Up,
    Down,
}

impl Arrow {
    const fn by(self) -> i32 {
        match self {
            Self::Up => 1,
            Self::Down => -1,
        }
    }
}

const fn days(year: u16, month: u16) -> u16 {
    match month {
        2 if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) => {
            29
        }
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// `at` moved `by` one inside `least..=most`, from either end to the other.
fn round(at: u16, by: i32, least: u16, most: u16) -> u16 {
    let next = i32::from(at) + by;
    if next < i32::from(least) {
        most
    } else if next > i32::from(most) {
        least
    } else {
        next as u16
    }
}

impl Moment {
    /// The same to the second: a picker shows nothing finer.
    pub(crate) fn is(self, other: Self) -> bool {
        let whole = |moment: Self| Self {
            time: Time {
                millis: 0,
                ..moment.time
            },
            ..moment
        };
        whole(self) == whole(other)
    }

    /// What `arrow` makes of it while `part` is selected: the part alone goes
    /// round, and a day that its month does not have becomes the last.
    pub(crate) fn turned(self, part: Part, arrow: Arrow) -> Self {
        let Self { mut date, mut time } = self;
        let by = arrow.by();
        match part {
            Part::Year => date.year = round(date.year, by, 1601, 9999),
            Part::Month => date.month = round(date.month, by, 1, 12),
            Part::Day => date.day = round(date.day, by, 1, days(date.year, date.month)),
            Part::Hour => time.hour = round(time.hour, by, 0, 23),
            Part::Minute => time.minute = round(time.minute, by, 0, 59),
            Part::Second => time.second = round(time.second, by, 0, 59),
            Part::Half => time.hour = (time.hour + 12) % 24,
        }
        date.day = date.day.min(days(date.year, date.month));
        Self { date, time }
    }

    /// From where, and by which key, one press on `part` gives this. None of
    /// them goes round, and none passes noon by the hour, since how a picker
    /// does that is not known.
    pub(crate) fn steps_to(self, part: Part) -> impl Iterator<Item = (Self, Arrow)> {
        let step = move |(back, arrow)| {
            let from = self.turned(part, back);
            let same_half = from.time.hour / 12 == self.time.hour / 12;
            let whole = from.turned(part, arrow) == self
                && (arrow == Arrow::Up) == (from < self)
                && (part != Part::Hour || same_half);
            whole.then_some((from, arrow))
        };
        [(Arrow::Down, Arrow::Up), (Arrow::Up, Arrow::Down)]
            .into_iter()
            .filter_map(step)
    }

    /// The one part that a key has changed since `before`. None for no part,
    /// and for more than one, but for a day that its month does not have.
    pub(crate) fn part_since(self, before: Self) -> Option<Part> {
        let (now, was) = (self, before);
        let month = (now.date.year, now.date.month);
        let cut = month != (was.date.year, was.date.month)
            && now.date.day < was.date.day
            && now.date.day == days(month.0, month.1);
        let half = now.time.hour.abs_diff(was.time.hour) == 12;
        let changed = [
            (Part::Year, now.date.year != was.date.year),
            (Part::Month, now.date.month != was.date.month),
            (Part::Day, now.date.day != was.date.day && !cut),
            (Part::Hour, now.time.hour != was.time.hour && !half),
            (Part::Minute, now.time.minute != was.time.minute),
            (Part::Second, now.time.second != was.time.second),
            (Part::Half, half),
        ];
        let mut changed = changed.into_iter().filter(|(_, changed)| *changed);
        match (changed.next(), changed.next()) {
            (Some((part, _)), None) => Some(part),
            _ => None,
        }
    }

    /// Two moments of this time that have no part of the date in common with
    /// this, one a year on and one a year back.
    pub(crate) fn other_dates(self) -> [Self; 2] {
        let Date { year, month, day } = self.date;
        let month = month % 12 + 1;
        let day = if day > 14 { day - 14 } else { day + 14 };
        [year + 1, year.saturating_sub(1)].map(|year| Self {
            date: Date { year, month, day },
            ..self
        })
    }

    /// The same day with no part of the time in common with this.
    pub(crate) fn other_time(self) -> Self {
        let time = Time {
            hour: (self.time.hour + 7) % 24,
            minute: (self.time.minute + 30) % 60,
            second: (self.time.second + 30) % 60,
            millis: 0,
        };
        Self { time, ..self }
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

impl fmt::Display for Moment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Time {
            hour,
            minute,
            second,
            ..
        } = self.time;
        write!(f, "{}T{hour:02}:{minute:02}:{second:02}", self.date)
    }
}

/// What a picker holds, for a person to read.
pub(crate) fn told(holds: Option<Moment>) -> String {
    holds.map_or_else(|| "no date".to_owned(), |moment| moment.to_string())
}

/// What a `set` line asks for: a date, a time or both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Wanted {
    pub date: Option<Date>,
    pub time: Option<Time>,
}

impl Wanted {
    /// None for a text that is none of `2027-03-14`, `07:30`, `07:30:15` and
    /// a date and a time with a space or a `T` between them, and for a day or
    /// an hour that there is not.
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let (date, time) = match text.split_once(['T', 't', ' ']) {
            Some((date, time)) => (Some(date), Some(time.trim_start())),
            None if text.contains(':') => (None, Some(text)),
            None => (Some(text), None),
        };
        Some(Self {
            date: date.map(self::date).transpose().ok()?,
            time: time.map(self::time).transpose().ok()?,
        })
    }

    /// Whether `moment` has what is asked for.
    pub(crate) fn is_in(self, moment: Moment) -> bool {
        let whole = Moment {
            date: self.date.unwrap_or(moment.date),
            time: self.time.unwrap_or(moment.time),
        };
        whole.is(moment)
    }
}

/// `text` as numbers with `between` them, each of as many digits as `long`
/// says at the most and at the least.
fn numbers<const N: usize>(
    text: &str,
    between: char,
    long: [(usize, usize); N],
) -> Result<[u16; N], ()> {
    let mut parts = text.split(between);
    let mut numbers = [0; N];
    for (number, (least, most)) in numbers.iter_mut().zip(long) {
        let part = parts.next().ok_or(())?;
        let digits = part.bytes().all(|byte| byte.is_ascii_digit());
        if !digits || !(least..=most).contains(&part.len()) {
            return Err(());
        }
        *number = part.parse().map_err(|_| ())?;
    }
    parts.next().map_or(Ok(numbers), |_| Err(()))
}

fn date(text: &str) -> Result<Date, ()> {
    let [year, month, day] = numbers(text, '-', [(4, 4), (2, 2), (2, 2)])?;
    let is = (1..=12).contains(&month) && (1..=days(year, month)).contains(&day);
    is.then_some(Date { year, month, day }).ok_or(())
}

fn time(text: &str) -> Result<Time, ()> {
    let [hour, minute, second] = match text.matches(':').count() {
        1 => {
            let [hour, minute] = numbers(text, ':', [(1, 2), (2, 2)])?;
            [hour, minute, 0]
        }
        _ => numbers(text, ':', [(1, 2), (2, 2), (2, 2)])?,
    };
    let is = hour < 24 && minute < 60 && second < 60;
    is.then_some(Time {
        hour,
        minute,
        second,
        millis: 0,
    })
    .ok_or(())
}
