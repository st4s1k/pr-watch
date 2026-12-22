use super::build::ship::BuildShip;
use super::passworld::PassWorld;

pub struct BugsLook {
    was: Option<usize>,
}

impl Default for BugsLook {
    fn default() -> Self {
        Self { was: Some(0) }
    }
}

impl BugsLook {
    pub fn look(&mut self, pass: &mut dyn PassWorld, ship: &dyn BuildShip) -> bool {
        let queued = ship.bugs_queued();
        if let Some(bugs) = queued {
            ship.mark_bugs(bugs);
        }
        let why = queued.map_or("waits: a good read of the bugs lane".to_string(), |bugs| {
            format!("waits: {bugs} bugs queued")
        });
        let (waits, waited) = (queued != Some(0), self.was != Some(0));
        if waits && (!waited || queued.is_none() != self.was.is_none()) {
            pass.say(&why);
        }
        if !waits && waited {
            pass.say("goes on: no bugs queued");
        }
        if waits || waited {
            pass.waiting(if waits { &why } else { "" });
        }
        self.was = queued;
        waits
    }
}
