// A look at the Bugs queue each pass (the feature runner's; it was runner/ts/bugswait.ts; the maintainer, 2026-10-26: "bugs are more important
// than new features btw", then "no release and new feature untill bug queue is empty").
use super::build::BuildWorld;

/// A look at the Bugs queue each pass: the count, said once when it turns from none to some ("waits: 8 bugs queued"), and once
/// when it goes back to none; the board is told the count each look
#[derive(Default)]
pub struct BugsLook {
    waiting: bool,
    was: usize,
}

impl BugsLook {
    pub fn look(&mut self, w: &mut dyn BuildWorld) -> usize {
        let queued = w.bugs_queued();
        let why = format!("waits: {queued} bugs queued");
        w.mark_bugs(queued);
        if queued > 0 && !self.waiting {
            w.say(&why);
        }
        if queued == 0 && self.waiting {
            w.say("goes on: no bugs queued");
        }
        if queued > 0 || self.was > 0 {
            w.waiting(if queued > 0 { &why } else { "" }); // each look: another wait may have cleared it
        }
        (self.was, self.waiting) = (queued, queued > 0);
        queued
    }
}
