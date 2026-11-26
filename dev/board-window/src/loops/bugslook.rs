use super::build::BuildWorld;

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
            w.waiting(if queued > 0 { &why } else { "" });
        }
        (self.was, self.waiting) = (queued, queued > 0);
        queued
    }
}
