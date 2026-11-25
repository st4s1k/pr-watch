// Times as the chart's model reads them (it was devboard/hooks/reader/clock.ts iso, gatemode.ts dayStart and workdaysLeft):
// ms since 1970, and the days of this Mac's time zone. A local time in the hour the clock skips or repeats is
// the earlier one of a repeat and the later one of a skip, as JavaScript's Date takes it (clock.ts local()'s "later if
// already past" is not ported).
use jiff::civil::{Date, DateTime};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan, Zoned};

/// Times and days of this Mac's time zone, as the chart's model reads them
pub struct Clock;

impl Clock {
    fn zoned(ms: i64, tz: &TimeZone) -> Option<Zoned> {
        Some(Timestamp::from_millisecond(ms).ok()?.to_zoned(tz.clone()))
    }

    /// The day of `ms` in `tz`
    pub fn date_of(ms: i64, tz: &TimeZone) -> Option<Date> {
        Some(Self::zoned(ms, tz)?.date())
    }

    /// 0 for Sunday to 6 for Saturday, as JavaScript's getDay()
    pub fn weekday(ms: i64, tz: &TimeZone) -> Option<i8> {
        Some(Self::date_of(ms, tz)?.weekday().to_sunday_zero_offset())
    }

    /// `secs` seconds after the midnight of `days` days from `date`, in ms (the seconds may run past the day, as JavaScript's
    /// `new Date(y, m, d + days, 0, 0, secs)`)
    pub fn at(date: Date, days: i64, secs: i64, tz: &TimeZone) -> Option<i64> {
        let dt = date.checked_add(days.days()).ok()?.at(0, 0, 0, 0);
        let zoned = dt
            .checked_add(secs.seconds())
            .ok()?
            .to_zoned(tz.clone())
            .ok()?;
        Some(zoned.timestamp().as_millisecond())
    }

    /// The digits of `s` when it is exactly `len` of them
    fn digits(s: &str, len: usize) -> Option<i64> {
        (s.len() == len && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse().ok())?
    }

    /// `s` without its zone ("Z", "+02:00", "-0500") and the zone's seconds east of UTC; none: no zone
    fn zone(s: &str) -> (&str, Option<i64>) {
        if !s.is_ascii() {
            return (s, None); // not a time: Self::iso() turns it down
        }
        if let Some(body) = s.strip_suffix('Z') {
            return (body, Some(0));
        }
        for len in [6, 5] {
            if s.len() <= 10 + len {
                continue;
            }
            let (body, z) = s.split_at(s.len() - len);
            let sign = match z.as_bytes()[0] {
                b'+' => 1,
                b'-' => -1,
                _ => continue,
            };
            let z = &z[1..];
            let (h, m) = if len == 6 {
                (&z[..2], &z[3..])
            } else {
                (&z[..2], &z[2..])
            };
            if let (Some(h), Some(m)) = (Self::digits(h, 2), Self::digits(m, 2)) {
                if len == 5 || z.as_bytes()[2] == b':' {
                    return (body, Some(sign * (h * 3600 + m * 60)));
                }
            }
        }
        (s, None)
    }

    /// An ISO time ("2026-10-07T14:41", with seconds, a zone or Z) in ms; one with no zone is `tz`'s; none when it is none
    pub fn iso(text: &str, tz: &TimeZone) -> Option<i64> {
        let (body, off) = Self::zone(text.trim());
        if body.len() < 10 || !body.is_ascii() {
            return None;
        }
        let (day, rest) = body.split_at(10);
        let (y, mo, d) = (
            Self::digits(&day[..4], 4)?,
            Self::digits(&day[5..7], 2)?,
            Self::digits(&day[8..], 2)?,
        );
        if &day[4..5] != "-" || &day[7..8] != "-" {
            return None;
        }
        let (mut h, mut mi, mut s, mut ms) = (0, 0, 0, 0);
        if !rest.is_empty() {
            let t = rest.strip_prefix(['T', ' '])?;
            if t.len() < 5 || &t[2..3] != ":" {
                return None;
            }
            (h, mi) = (Self::digits(&t[..2], 2)?, Self::digits(&t[3..5], 2)?);
            if t.len() > 5 {
                if t.len() < 8 || &t[5..6] != ":" {
                    return None;
                }
                s = Self::digits(&t[6..8], 2)?;
                if t.len() > 8 {
                    let frac = t[8..].strip_prefix('.')?;
                    if frac.is_empty() || !frac.bytes().all(|b| b.is_ascii_digit()) {
                        return None;
                    }
                    ms = Self::digits(&format!("{:0<3}", &frac[..frac.len().min(3)]), 3)?;
                }
            }
        } else if off.is_some() {
            return None; // a date and a zone only: JavaScript's Date takes it for no time
        }
        let dt = DateTime::new(y as i16, mo as i8, d as i8, h as i8, mi as i8, s as i8, 0).ok()?;
        let local = match off {
            Some(_) => dt.to_zoned(TimeZone::UTC),
            None => dt.to_zoned(tz.clone()),
        };
        let at = local.ok()?.timestamp().as_millisecond() + ms;
        Some(at - off.unwrap_or(0) * 1000)
    }

    /// The latest moment up to `now` at the reset's hour and minute: where a rate's day starts
    pub fn day_start(now: i64, reset: i64, tz: &TimeZone) -> Option<i64> {
        let r = Self::zoned(reset, tz)?;
        let secs = i64::from(r.hour()) * 3600 + i64::from(r.minute()) * 60;
        let day = Self::date_of(now, tz)?;
        let start = Self::at(day, 0, secs, tz)?;
        if start > now {
            Self::at(day, -1, secs, tz)
        } else {
            Some(start)
        }
    }

    /// The days from now to the reset, work days (Mon to Fri) or weekend days (Sat, Sun): today only while it is before the end
    /// of the work day, `end` hours (to the whole second)
    fn days(now: i64, reset: i64, end: f64, tz: &TimeZone, work: bool) -> Option<Vec<Date>> {
        let n = Self::zoned(now, tz)?;
        let secs = i64::from(n.hour()) * 3600 + i64::from(n.minute()) * 60 + i64::from(n.second());
        let mut day = n
            .date()
            .checked_add(i64::from(secs >= (end * 3600.0).ceil() as i64).days())
            .ok()?;
        let last = Self::date_of(reset, tz)?;
        let mut days = vec![];
        while day < last {
            if (1..=5).contains(&day.weekday().to_sunday_zero_offset()) == work {
                days.push(day);
            }
            day = day.tomorrow().ok()?;
        }
        Some(days)
    }

    /// How many work days are left
    pub fn workdays_left(now: i64, reset: i64, end: f64, tz: &TimeZone) -> Option<i64> {
        Some(Self::days(now, reset, end, tz, true)?.len() as i64)
    }

    /// How many weekend days (Sat, Sun) are left
    pub fn weekend_days_left(now: i64, reset: i64, end: f64, tz: &TimeZone) -> Option<i64> {
        Some(Self::days(now, reset, end, tz, false)?.len() as i64)
    }

    /// The share kept for your own work, %: `day` a work day left, `weekend` a weekend day left (none: none kept for them), at
    /// most `most` (100, or 100 less the builds' floor). The one owner of the kept share
    pub fn kept_left(
        now: i64,
        reset: i64,
        end: f64,
        day: f64,
        weekend: Option<f64>,
        most: f64,
        tz: &TimeZone,
    ) -> Option<f64> {
        let work = day * Self::workdays_left(now, reset, end, tz)? as f64;
        let rest = weekend.unwrap_or(0.0) * Self::weekend_days_left(now, reset, end, tz)? as f64;
        Some((work + rest).min(most))
    }

    /// Their names, "Thu"
    pub fn workday_names(now: i64, reset: i64, end: f64, tz: &TimeZone) -> Vec<String> {
        let days = Self::days(now, reset, end, tz, true).unwrap_or_default();
        days.iter().map(|d| d.strftime("%a").to_string()).collect()
    }
}

#[cfg(test)]
#[path = "tests/clock.rs"]
mod tests;
