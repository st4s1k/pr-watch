// The waits that are no gate's (gatewait.rs): a nap, the lock's and the empty list's wait, its code changed, and "pause here"
// (it was runner/ts/pass.ts, with pauseat.ts).
use super::passworld::{PassWorld, IDLE_WAIT, NEW_CODE, STOP_WAIT};
use crate::control::pause::REACHED;
use crate::room::plain;
use crate::session::waits::LOOK;

/// The waits of a loop between two items
pub struct Nap;

impl Nap {
    /// Sleeps `seconds`, 30 s at a time (a shorter nap, as long as it is); its stop ends it early
    pub fn of(w: &mut dyn PassWorld, seconds: u64) {
        Self::until(w, seconds, &mut |_| false);
    }

    /// The nap's looks: each as long as a look, or as the whole nap when that is shorter; its stop or `stir` ends it
    fn until<W: PassWorld + ?Sized>(w: &mut W, seconds: u64, stir: &mut dyn FnMut(&mut W) -> bool) {
        let mut looks = seconds.div_ceil(LOOK);
        while looks > 0 && !w.came() && !stir(w) {
            w.sleep(LOOK.min(seconds));
            looks -= 1;
        }
    }

    /// A wait of `seconds` that its stop ends within LOOK seconds, saying so (the lock's and the empty list's wait); `stir` ends
    /// it too, asked of the world at each look (a VIP mark)
    pub fn stop<W: PassWorld + ?Sized>(
        w: &mut W,
        seconds: u64,
        stir: &mut dyn FnMut(&mut W) -> bool,
    ) {
        Self::until(w, seconds, stir);
        if w.came() {
            w.say(STOP_WAIT);
        }
    }

    /// Nothing to build: `words` said once until there is, then 5 min; true when its code changed meanwhile (the restart asked)
    pub fn idle(w: &mut dyn PassWorld, words: &str, code: &str) -> bool {
        if !w.idle() {
            w.say(words);
        }
        w.set_idle(true);
        Self::stop(w, IDLE_WAIT, &mut |_| false);
        Self::new_code(w, code)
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
}
