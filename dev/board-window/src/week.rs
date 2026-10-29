// The week's time on the chart: x is the calendar's share of the week in % (0 at the week's start, Mon 07:00; 100 at
// its reset), as the read's series give it. Turns an x into "Thu 05:58" and a time with its offset into an x.

const WEEK_MIN: f64 = 7.0 * 24.0 * 60.0;
const DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const START_HOUR: f64 = 7.0; // the week starts Mon 07:00

/// "Thu 05:58" for an x
pub fn when(x: f64) -> String {
    let at = x.clamp(0.0, 100.0) / 100.0 * WEEK_MIN + START_HOUR * 60.0;
    let day = (at / (24.0 * 60.0)).floor() as usize % 7;
    let min = at.rem_euclid(24.0 * 60.0).round() as i64;
    format!("{} {:02}:{:02}", DAYS[day], min / 60, min % 60)
}

/// The x where each day starts at midnight, with its name, the chart's axis
pub fn days() -> Vec<(f64, &'static str)> {
    (1..7)
        .map(|d| {
            (
                ((d as f64) * 24.0 - START_HOUR) * 60.0 / WEEK_MIN * 100.0,
                DAYS[d],
            )
        })
        .collect()
}

/// Minutes since 1970 for "2026-10-26T23:24:40.768000+00:00" or "2026-10-26T07:00:00+02:00"
pub fn minutes(iso: &str) -> Option<f64> {
    let (date, rest) = iso.split_once('T')?;
    let mut d = date.split('-').map(|p| p.parse::<i64>().ok());
    let (y, m, day) = (d.next()??, d.next()??, d.next()??);
    let hm = |s: &str| -> Option<f64> {
        Some(s.get(..2)?.parse::<f64>().ok()? * 60.0 + s.get(3..5)?.parse::<f64>().ok()?)
    };
    let offset = match rest.rfind(['+', '-']) {
        Some(i) if i >= 8 => {
            (if &rest[i..i + 1] == "-" { -1.0 } else { 1.0 }) * hm(&rest[i + 1..])?
        }
        _ => 0.0,
    };
    Some(civil_days(y, m, day) as f64 * 1440.0 + hm(rest)? - offset)
}

/// Days since 1970-01-01 (Howard Hinnant's days_from_civil)
fn civil_days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468
}

/// The x of a moment in ms (the chart's numbers give the gate's times so)
pub fn x_at(ms: f64, start: &str) -> Option<f64> {
    Some((ms / 60_000.0 - minutes(start)?) / WEEK_MIN * 100.0)
}

/// A day's hour as the Day view's axis says it, `n` hours after the day's first (the week's start hour): "07"
pub fn hour(n: usize) -> String {
    format!("{:02}", (START_HOUR as usize + n) % 24)
}

/// "Wed 28 Oct": the date `d` days after the week's first day, "2026-10-26" (the pace line's start)
pub fn date(first: &str, d: i64) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let mut part = first.get(..10).unwrap_or("").split('-');
    let mut next = || part.next().and_then(|p| p.parse::<i64>().ok()).unwrap_or(1);
    let (y, m, day) = (next(), next(), next());
    let days = civil_days(y, m, day) + d;
    let (_, month, day) = civil_from_days(days);
    // 1970-01-01 was a Thursday
    let weekday = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"][days.rem_euclid(7) as usize];
    format!("{weekday} {day} {}", MONTHS[(month - 1) as usize])
}

/// The year, month and day of a day count since 1970-01-01 (Howard Hinnant's civil_from_days)
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_x_reads_as_the_day_and_time() {
        assert_eq!(when(0.0), "Mon 07:00");
        assert_eq!(when(42.27), "Thu 06:01");
        assert_eq!(when(100.0), "Mon 07:00");
    }

    #[test]
    fn a_day_of_the_week_reads_as_its_date() {
        assert_eq!(date("2026-10-26T07:00:00", 0), "Mon 26 Oct");
        assert_eq!(date("2026-10-26T07:00:00", 2), "Wed 28 Oct");
        assert_eq!(date("2026-10-26T07:00:00", 6), "Sun 1 Nov");
        assert_eq!(hour(0), "07");
        assert_eq!(hour(18), "01");
    }

    #[test]
    fn a_time_with_its_offset_is_an_x() {
        let start = "2026-10-26T05:00:00.503343+00:00";
        let x = |iso: &str| (minutes(iso).unwrap() - minutes(start).unwrap()) / WEEK_MIN * 100.0;
        assert_eq!(x("2026-10-26T07:00:00+02:00"), 0.0);
        assert!((x("2026-10-27T07:00:00+02:00") - 100.0 / 7.0).abs() < 1e-9);
        assert!(
            (x_at(1_792_990_800_000.0, start).unwrap() - x("2026-10-26T19:00:00+02:00")
                + 100.0 / 14.0)
                .abs()
                < 1e-3
        );
    }
}
