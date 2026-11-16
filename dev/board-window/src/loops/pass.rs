// What the build loops do alike at each pass (it was runner/ts/pass.ts, with pauseat.ts): its stop ends a loop after its item,
// the usage gate holds new builds, so does the lock on origin while another Mac holds it (control/originlock.rs), an empty list
// is said once and looked at again, an item that does not move stops it, and "pause here" holds it before the item marked.
// Pure: the runner's world comes in as a `PassWorld` (the real one, for every runner: lane.rs).
use crate::control::pause::REACHED;
use crate::room::plain;
use crate::session::waits::LOOK;
use jiff::civil::DateTime;
use jiff::{Span, Timestamp, Zoned};
use regex::Regex;
use std::sync::LazyLock;

pub const GATE_WAIT: u64 = 1800; // seconds before the usage gate is asked again
pub const IDLE_WAIT: u64 = 300; // before an empty list is looked at again
pub const BETWEEN: u64 = 30; // between two items
pub const MOST_TRIES: u32 = 2; // builds of one item before the runner stops
pub const LOCK_WAIT: u64 = 300; // before the lock on origin is tried again

pub const NEW_CODE: &str = "its code changed: it starts again on the new files";
pub const STOP_WAIT: &str = "STOP file: the wait ends";

/// How a loop ended: its stop (the maintainer's), or stopping (said why; the watchdog looks). An empty queue waits, never ends
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LoopEnd {
    Stopped,
    Stopping,
}

/// What a pass needs of the world: the log, the clock, the loop's stop, the usage gate, the lock on origin, its idle mark, the
/// lane's "pause here" and its wait by a rule, its code's stamp and its restart
pub trait PassWorld {
    /// A queue.log line
    fn say(&mut self, line: &str);
    fn sleep(&mut self, seconds: u64);
    /// Its own stop came: it ends after its item
    fn came(&mut self) -> bool;
    /// That stop gone
    fn unstop(&mut self);
    /// The usage gate asked: false while builds wait
    fn gate(&mut self) -> bool;
    /// The room time in the gate's last note ("11:31", "Thu 14:20"; "" none)
    fn room(&mut self) -> String;
    fn now(&mut self) -> Zoned;
    /// state/gate.json as it reads now ("" with none): a change ends the gate's wait
    fn gate_file(&mut self) -> String;
    /// The lock on origin taken: "" when this Mac holds it, else why no build starts
    fn lock(&mut self) -> String;
    /// Its idle mark: the empty list was said
    fn idle(&mut self) -> bool;
    fn set_idle(&mut self, on: bool);
    /// The lane's "pause here" title, "" when none
    fn pause_mark(&mut self) -> String;
    /// The lane's wait by a rule now, "" when none
    fn wait_now(&mut self) -> String;
    /// The lane waits by a rule, with its words ("" ends it)
    fn waiting(&mut self, why: &str);
    /// Its code as one stamp: it changes when the code does
    fn code(&mut self) -> String;
    /// Asks for its own restart: its mark, its stop, the wait that starts it again
    fn restart_me(&mut self);
}

/// The stop came: said with `words`, the stop gone
pub fn stopped(w: &mut dyn PassWorld, words: &str) -> LoopEnd {
    w.say(words);
    w.unstop();
    LoopEnd::Stopped
}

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
pub fn gate_sleep(room: &str, now: &Zoned) -> (u64, String) {
    let at = now.timestamp().as_second();
    let end = room_end(room, now).map(|end| end.timestamp().as_second());
    let look = look_again(end, at);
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
pub fn gate_wait<W: PassWorld + ?Sized>(w: &mut W, stir: &mut dyn FnMut(&mut W) -> bool) {
    let (room, now) = (w.room(), w.now());
    let (seconds, at) = gate_sleep(&room, &now);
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
pub fn vip_past_gate(w: &mut dyn PassWorld, vip: Option<&str>, agy: bool) {
    if let Some(title) = vip.filter(|_| !agy) {
        if !w.gate() {
            w.say(&format!("VIP \"{title}\" builds past the shut usage gate"));
        }
    }
}

/// Sleeps `seconds`, 30 s at a time (a shorter nap, as long as it is); its stop ends it early
pub fn nap(w: &mut dyn PassWorld, seconds: u64) {
    nap_until(w, seconds, &mut |_| false);
}

/// The nap's looks: each as long as a look, or as the whole nap when that is shorter; its stop or `stir` ends it
fn nap_until<W: PassWorld + ?Sized>(w: &mut W, seconds: u64, stir: &mut dyn FnMut(&mut W) -> bool) {
    let mut looks = seconds.div_ceil(LOOK);
    while looks > 0 && !w.came() && !stir(w) {
        w.sleep(LOOK.min(seconds));
        looks -= 1;
    }
}

/// A wait of `seconds` that its stop ends within LOOK seconds, saying so (the lock's and the empty list's wait); `stir` ends
/// it too, asked of the world at each look (a VIP mark)
pub fn nap_stop<W: PassWorld + ?Sized>(w: &mut W, seconds: u64, stir: &mut dyn FnMut(&mut W) -> bool) {
    nap_until(w, seconds, stir);
    if w.came() {
        w.say(STOP_WAIT);
    }
}

/// The lock on origin before each build, said once until its words change
#[derive(Default)]
pub struct LockGate {
    said: String,
}

impl LockGate {
    /// False while another Mac holds the lock or origin is not reached; "goes on" said once it is this Mac's again
    pub fn take(&mut self, w: &mut dyn PassWorld) -> bool {
        let why = w.lock();
        if !why.is_empty() && why != self.said {
            w.say(&why);
        }
        if why.is_empty() && !self.said.is_empty() {
            w.say("the lock on origin is this Mac's: builds go on");
        }
        self.said = why;
        self.said.is_empty()
    }

    /// 5 min, its stop ends it early
    pub fn wait(&self, w: &mut dyn PassWorld) {
        nap_stop(w, LOCK_WAIT, &mut |_| false);
    }
}

/// Its code changed since `code` (the stamp at the loop's start), between two items: said, the restart asked, true. One that
/// was stopped stays stopped (the loop ends on its stop); the stamp is looked at, never mid-item
pub fn new_code(w: &mut dyn PassWorld, code: &str) -> bool {
    if w.came() || w.code() == code {
        return false;
    }
    w.say(NEW_CODE);
    w.restart_me();
    true
}

/// Nothing to build: `words` said once until there is, then 5 min; true when its code changed meanwhile (the restart asked)
pub fn idle_wait(w: &mut dyn PassWorld, words: &str, code: &str) -> bool {
    if !w.idle() {
        w.say(words);
    }
    w.set_idle(true);
    nap_stop(w, IDLE_WAIT, &mut |_| false);
    new_code(w, code)
}

/// The builds of one item in a row: stuck once it was built twice and comes a third time; a build cut off is not a try. Counted
/// by the item's text, not its title: an item built in parts keeps its title, so each part counts from 1 again (2026-10-08:
/// the one-look item, parts 1 and 2 shipped, stopped the runner as "no progress")
#[derive(Default)]
pub struct Tries {
    last: String,
    count: u32,
}

impl Tries {
    pub fn stuck(&mut self, text: &str) -> bool {
        self.count = if text == self.last { self.count + 1 } else { 1 };
        self.last = text.to_string();
        self.count > MOST_TRIES
    }

    /// The last build was no try. Never under none: node's count went below it when a VIP item (never counted) was cut off or
    /// waited at its "pause here", and the next item that did not move got that many more builds
    pub fn again(&mut self) {
        self.count = self.count.saturating_sub(1);
    }
}

/// "Pause here" (the maintainer, 2026-10-13: "'pause here' and a line will be drawn with a text for manual queue pauses, just
/// like for usage"; 2026-10-27: "yes, per lane"): the devboard's ‖ on a queue's row marks an item in its lane's own marks. It is
/// a line in the lane's queue, not a hold of the runner. `item` is about to start: true while it is the one marked (the runner
/// waits a look, said once); false when it is not, and a wait it had here ends. The mark follows the item, not its place
pub fn pause_here(w: &mut dyn PassWorld, item: &str) -> bool {
    let at = plain(&w.pause_mark());
    let why = format!("{REACHED} before \"{item}\"");
    if !at.is_empty() && at == plain(item) {
        if w.wait_now() != why {
            w.waiting(&why);
            w.say(&format!("waits: {why}"));
        }
        w.sleep(LOOK);
        return true;
    }
    if w.wait_now().starts_with(REACHED) {
        w.waiting("");
    }
    false
}
