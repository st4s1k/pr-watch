use super::passworld::{PassWorld, GATE_WAIT, STOP_WAIT};
use super::pick::Pick;
use crate::reader::items::Priority;
use crate::session::waits::LOOK;
use jiff::civil::DateTime;
use jiff::{Span, Timestamp, Zoned};
use regex::Regex;
use std::sync::LazyLock;
use tracing::field::Empty;

pub struct GateWait;

impl GateWait {
    pub fn room_end(room: &str, now: &Zoned) -> Option<Zoned> {
        static ROOM: LazyLock<&'static Regex> =
            LazyLock::new(|| lazy_regex::regex!(r"^(?:(\w+) )?(\d\d):(\d\d)$"));
        const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
        let found = ROOM.captures(room)?;
        let number = |i: usize| found[i].parse::<i8>().unwrap_or(-1);
        let days = match found.get(1) {
            Some(day) => {
                let day = DAYS.iter().position(|name| *name == day.as_str())?;
                let day = i64::try_from(day).ok()?;
                (day - i64::from(now.weekday().to_sunday_zero_offset()) + 7) % 7
            }
            None => 0,
        };
        let date = now.date();
        let at = DateTime::new(
            date.year(),
            date.month(),
            date.day(),
            number(2),
            number(3),
            0,
            0,
        );
        at.and_then(|at| at.checked_add(Span::new().days(days).minutes(1)))
            .and_then(|at| at.to_zoned(now.time_zone().clone()))
            .ok()
    }

    pub fn sleep(room: &str, now: &Zoned) -> (u64, String) {
        let at = now.timestamp().as_second();
        let end = Self::room_end(room, now).map(|end| end.timestamp().as_second());
        let look = Self::look_again(end, at);
        let named = end.is_some_and(|end| end - at <= GATE_WAIT.cast_signed());
        let ends = Timestamp::from_second(look).map_or(String::new(), |t| {
            t.to_zoned(now.time_zone().clone())
                .strftime("%H:%M")
                .to_string()
        });
        (
            (look - at).cast_unsigned(),
            if named { ends } else { String::new() },
        )
    }

    pub fn look_again(end: Option<i64>, now: i64) -> i64 {
        match end {
            Some(end) if end - now <= GATE_WAIT.cast_signed() => end.max(now + LOOK.cast_signed()),
            _ => now + GATE_WAIT.cast_signed(),
        }
    }

    pub fn shut<W: PassWorld + ?Sized>(w: &mut W, lifted: Option<&Pick>, off: bool) -> bool {
        if lifted.is_some_and(|pick| pick.level == Priority::Urgent) {
            !off && w.week_full()
        } else {
            !w.gate()
        }
    }

    pub fn run<W: PassWorld + ?Sized>(w: &mut W) {
        let (room, now) = (w.room(), w.now());
        let span = tracing::info_span!("wait", "for" = "gate", room = Empty, result = Empty);
        if !room.is_empty() {
            span.record("room", room.as_str());
        }
        let (seconds, at) = Self::sleep(&room, &now);
        let until = Self::room_end(&room, &now).map(|z| z.timestamp().as_second());
        let again = if at.is_empty() {
            "in 30 min".to_string()
        } else {
            format!("about {at}")
        };
        let why = format!(
            "paused by the usage gate; looking again {again}, or as soon as the gate changes"
        );
        w.say(&why);
        w.waiting(&why);
        w.standing_wait(Some(crate::standing::WaitWhy::Gate), until);
        let was = w.gate_file();
        let mut reads = was.clone();
        let mut looks = seconds.div_ceil(LOOK);
        while looks > 0 && !w.came() && reads == was {
            w.sleep(LOOK);
            reads = w.gate_file();
            looks -= 1;
        }
        w.waiting("");
        w.standing_wait(None, None);
        let (result, said) = if w.came() {
            ("came", Some(STOP_WAIT))
        } else if reads != was {
            ("gate changed", Some("gate changed: going on"))
        } else {
            ("gate open", None)
        };
        span.record("result", result);
        if let Some(said) = said {
            w.say(said);
        }
    }
}
