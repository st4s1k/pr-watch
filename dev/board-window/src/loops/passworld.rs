// What the build loops do alike at each pass, as a `PassWorld` (it was runner/ts/pass.ts, with pauseat.ts): its stop ends a loop after its item,
// the usage gate holds new builds (gatewait.rs), so does the lock on origin while another Mac holds it (control/originlock.rs), an
// empty list is said once and looked at again (nap.rs), an item that does not move stops it, and "pause here" holds it before the
// item marked (nap.rs). Pure: the runner's world comes in as a `PassWorld` (the real one, for every runner: pass.rs).
use super::nap::Nap;
use jiff::Zoned;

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

impl LoopEnd {
    /// The stop came: said with `words`, the stop gone
    pub fn stopped(w: &mut dyn PassWorld, words: &str) -> LoopEnd {
        w.say(words);
        w.unstop();
        LoopEnd::Stopped
    }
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
        Nap::stop(w, LOCK_WAIT, &mut |_| false);
    }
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
