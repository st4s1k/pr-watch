// The usage gate is closed: the wait until its room time, said, and ended by its stop, by a change to the gate or by a VIP item
// (what the build loops do alike at each pass is passworld.rs; the other waits are nap.rs).
use super::passworld::{PassWorld, GATE_WAIT, STOP_WAIT};
use crate::session::waits::LOOK;
use jiff::civil::DateTime;
use jiff::{Span, Timestamp, Zoned};
use regex::Regex;
use std::sync::LazyLock;

/// The wait at a shut usage gate
pub struct GateWait;

impl GateWait {
    /// When the wait a gate note names ("11:31", "Thu 14:20") ends: its minute and one more; none when it names no time or an odd one
    pub fn room_end(room: &str, now: &Zoned) -> Option<Zoned> {
        static ROOM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:(\w+) )?(\d\d):(\d\d)$").expect("a fixed pattern"));
        const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
        let found = ROOM.captures(room)?;
        let number = |i: usize| found[i].parse::<i8>().unwrap_or(-1);
        let days = match found.get(1) {
            Some(day) => {
                let day = DAYS.iter().position(|name| *name == day.as_str())?;
                (day as i64 - i64::from(now.weekday().to_sunday_zero_offset()) + 7) % 7
            }
            None => 0,
        };
        let date = now.date();
        let at = DateTime::new(date.year(), date.month(), date.day(), number(2), number(3), 0, 0);
        at.and_then(|at| at.checked_add(Span::new().days(days).minutes(1))).and_then(|at| at.to_zoned(now.time_zone().clone())).ok()
    }

    /// The wait before the gate is asked again: until a minute after the room time its note gave (the board's reader/lanes.rs reads
    /// the same notes), never over 30 min, never under one look; no time, or one over 30 min away: 30 min. The maintainer,
    /// 2026-10-20: "room about 11:31" shown at 11:51 while paused: the gate said 11:31, the runner slept to 12:01. The second: when
    /// the wait ends, said as "about 11:32"; "" for the 30 min
    pub fn sleep(room: &str, now: &Zoned) -> (u64, String) {
        let at = now.timestamp().as_second();
        let end = Self::room_end(room, now).map(|end| end.timestamp().as_second());
        let look = Self::look_again(end, at);
        let named = end.is_some_and(|end| end - at <= GATE_WAIT as i64);
        let ends = Timestamp::from_second(look).map_or(String::new(), |t| t.to_zoned(now.time_zone().clone()).strftime("%H:%M").to_string());
        ((look - at) as u64, if named { ends } else { String::new() })
    }

    /// When the gate is asked again, seconds since 1970: at `end` (the room time, when there is one) if it is at most 30 min away,
    /// never under one look from `now`; else 30 min from `now`
    pub fn look_again(end: Option<i64>, now: i64) -> i64 {
        match end {
            Some(end) if end - now <= GATE_WAIT as i64 => end.max(now + LOOK as i64),
            _ => now + GATE_WAIT as i64,
        }
    }

    /// The usage gate is closed: said, then until the gate's room time (or 30 min), ended early by its stop or by a change to the
    /// gate itself (the board's Gate box: switched off, more points) or by `stir` (a VIP item that can build), looked at every LOOK seconds. The maintainer, 2026-10-09:
    /// "why didn't it unpause as soon as I disabled the gate? check all runners for that bug"
    pub fn run<W: PassWorld + ?Sized>(w: &mut W, stir: &mut dyn FnMut(&mut W) -> bool) {
        let (room, now) = (w.room(), w.now());
        let (seconds, at) = Self::sleep(&room, &now);
        let again = if at.is_empty() { "in 30 min".to_string() } else { format!("about {at}") };
        let why = format!("paused by the usage gate; looking again {again}, or as soon as the gate changes");
        w.say(&why);
        w.waiting(&why); // a wait by a rule, in the holds
        let was = w.gate_file();
        let mut reads = was.clone();
        let mut looks = seconds.div_ceil(LOOK);
        let mut stirred = false;
        while looks > 0 && !w.came() && reads == was && !stirred {
            w.sleep(LOOK);
            reads = w.gate_file();
            stirred = stir(w);
            looks -= 1;
        }
        w.waiting("");
        if w.came() {
            w.say(STOP_WAIT);
        } else if stirred {
            w.say("a VIP item can build: going on");
        } else if reads != was {
            w.say("gate changed: going on");
        } else {
            w.say("gate open: going on"); // the wait ran out: the board ends the pause here
        }
    }

    /// A VIP item goes past the gate: when the gate is shut it says so, so the board keeps the pause on the first item that is not
    /// VIP. `vip`: its title; `agy`: the lane runs on Antigravity, which has no gate
    pub fn vip_past(w: &mut dyn PassWorld, vip: Option<&str>, agy: bool) {
        if let Some(title) = vip.filter(|_| !agy) {
            if !w.gate() {
                w.say(&format!("VIP \"{title}\" builds past the shut usage gate"));
            }
        }
    }
}
