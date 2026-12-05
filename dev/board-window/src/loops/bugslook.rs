use super::build::ship::BuildShip;
use super::passworld::PassWorld;

#[derive(Default)]
pub struct BugsLook {
    waiting: bool,
    was: usize,
}

impl BugsLook {
    pub fn look(&mut self, pass: &mut dyn PassWorld, ship: &dyn BuildShip) -> usize {
        let queued = ship.bugs_queued();
        let why = format!("waits: {queued} bugs queued");
        ship.mark_bugs(queued);
        if queued > 0 && !self.waiting {
            pass.say(&why);
        }
        if queued == 0 && self.waiting {
            pass.say("goes on: no bugs queued");
        }
        if queued > 0 || self.was > 0 {
            pass.waiting(if queued > 0 { &why } else { "" });
        }
        (self.was, self.waiting) = (queued, queued > 0);
        queued
    }
}
