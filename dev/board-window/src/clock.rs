use crate::whole::Whole;
use jiff::civil::{Date, DateTime};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan, Zoned};
use num_traits::ToPrimitive;

pub struct Clock;

impl Clock {
    fn zoned(ms: i64, tz: &TimeZone) -> Option<Zoned> {
        Some(Timestamp::from_millisecond(ms).ok()?.to_zoned(tz.clone()))
    }

    pub fn date_of(ms: i64, tz: &TimeZone) -> Option<Date> {
        Some(Self::zoned(ms, tz)?.date())
    }

    pub fn weekday(ms: i64, tz: &TimeZone) -> Option<i8> {
        Some(Self::date_of(ms, tz)?.weekday().to_sunday_zero_offset())
    }

    pub fn at(date: Date, days: i64, secs: i64, tz: &TimeZone) -> Option<i64> {
        let dt = date.checked_add(days.days()).ok()?.at(0, 0, 0, 0);
        let zoned = dt
            .checked_add(secs.seconds())
            .ok()?
            .to_zoned(tz.clone())
            .ok()?;
        Some(zoned.timestamp().as_millisecond())
    }

    fn digits(s: &str, len: usize) -> Option<i64> {
        (s.len() == len && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse().ok())?
    }

    fn zone(s: &str) -> (&str, Option<i64>) {
        if !s.is_ascii() {
            return (s, None);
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
            return None;
        }
        let small = |n: i64| i8::try_from(n).ok();
        let year = i16::try_from(y).ok()?;
        let dt = DateTime::new(
            year,
            small(mo)?,
            small(d)?,
            small(h)?,
            small(mi)?,
            small(s)?,
            0,
        )
        .ok()?;
        let local = match off {
            Some(_) => dt.to_zoned(TimeZone::UTC),
            None => dt.to_zoned(tz.clone()),
        };
        let at = local.ok()?.timestamp().as_millisecond() + ms;
        Some(at - off.unwrap_or(0) * 1000)
    }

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

    fn days(now: i64, reset: i64, end: f64, tz: &TimeZone, work: bool) -> Option<Vec<Date>> {
        let n = Self::zoned(now, tz)?;
        let secs = i64::from(n.hour()) * 3600 + i64::from(n.minute()) * 60 + i64::from(n.second());
        let mut day = n
            .date()
            .checked_add(i64::from(secs >= Whole::of((end * 3600.0).ceil())).days())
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

    pub fn workdays_left(now: i64, reset: i64, end: f64, tz: &TimeZone) -> Option<i64> {
        i64::try_from(Self::days(now, reset, end, tz, true)?.len()).ok()
    }

    pub fn weekend_days_left(now: i64, reset: i64, end: f64, tz: &TimeZone) -> Option<i64> {
        i64::try_from(Self::days(now, reset, end, tz, false)?.len()).ok()
    }

    pub fn kept_left(
        now: i64,
        reset: i64,
        end: f64,
        day: f64,
        weekend: Option<f64>,
        most: f64,
        tz: &TimeZone,
    ) -> Option<f64> {
        let work = day * Self::workdays_left(now, reset, end, tz)?.to_f64()?;
        let rest =
            weekend.unwrap_or(0.0) * Self::weekend_days_left(now, reset, end, tz)?.to_f64()?;
        Some((work + rest).min(most))
    }

    pub fn workday_names(now: i64, reset: i64, end: f64, tz: &TimeZone) -> Vec<String> {
        let days = Self::days(now, reset, end, tz, true).unwrap_or_default();
        days.iter().map(|d| d.strftime("%a").to_string()).collect()
    }
}

#[cfg(test)]
#[path = "tests/clock.rs"]
mod tests;
