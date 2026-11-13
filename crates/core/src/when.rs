//! A time and a span as every page, and every export, says it.
use crate::clock;

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sept", "Oct", "Nov", "Dec",
];
const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

/// A time in local time as `now` sees it: "14:41" today, "yesterday 14:41" ("tomorrow 08:00"), "Sat 14:41" within a
/// week, then "26 Sept 14:41" (with the year when it is another).
pub fn when(secs: i64, now: i64) -> String {
    let (moment, today) = (
        secs + clock::local_offset(secs),
        now + clock::local_offset(now),
    );
    let (day, then) = (moment.div_euclid(clock::DAY), today.div_euclid(clock::DAY));
    let rest = moment.rem_euclid(clock::DAY);
    let at = format!("{:02}:{:02}", rest / 3600, rest % 3600 / 60);
    match then - day {
        0 => at,
        1 => format!("yesterday {at}"),
        -1 => format!("tomorrow {at}"),
        far if far.abs() < 7 => format!("{} {at}", WEEKDAYS[(day + 3).rem_euclid(7) as usize]),
        _ => {
            let (year, month, number) = clock::civil(day);
            let other = clock::civil(then).0 != year;
            let year = if other {
                format!(" {year}")
            } else {
                String::new()
            };
            format!("{number} {}{year} {at}", MONTHS[month as usize - 1])
        }
    }
}

/// A span as every page says it: "42 s", "25 min", "3 h", "2 d", then whole weeks, never months. Rounded half up, never
/// "60 min", "24 h" or "7 d": those are "1 h", "1 d", "1 w".
pub fn span(secs: i64) -> String {
    let secs = secs.max(0);
    if secs < 60 {
        return format!("{secs} s");
    }
    for (size, unit, top) in [(60, "min", 60), (3600, "h", 24), (86400, "d", 7)] {
        let count = (secs as f64 / size as f64 + 0.5) as i64;
        if count < top {
            return format!("{count} {unit}");
        }
    }
    format!("{} w", (secs as f64 / 604_800.0 + 0.5) as i64)
}

#[cfg(test)]
#[path = "tests/when.rs"]
mod tests;
