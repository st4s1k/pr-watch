pub mod cloud;
pub mod git;
pub mod queue;
pub mod sessions;
pub mod ship;

use super::bugslook::BugsLook;
use super::buildrun::{Next, Run};
use super::nap::Nap;
use super::passworld::{LockGate, LoopEnd, PassWorld, BETWEEN};
use crate::ship::short;
use cloud::BuildCloud;
use git::Git;
use queue::BuildQueue;
use sessions::Sessions;
use ship::BuildShip;

pub struct BuildLoop<'a> {
    pass: &'a mut dyn PassWorld,
    git: &'a dyn Git,
    cloud: &'a dyn BuildCloud,
    queue: &'a dyn BuildQueue,
    ship: &'a dyn BuildShip,
    sessions: &'a dyn Sessions,
}

impl<'a> BuildLoop<'a> {
    pub fn new(
        pass: &'a mut dyn PassWorld,
        git: &'a dyn Git,
        cloud: &'a dyn BuildCloud,
        queue: &'a dyn BuildQueue,
        ship: &'a dyn BuildShip,
        sessions: &'a dyn Sessions,
    ) -> Self {
        Self {
            pass,
            git,
            cloud,
            queue,
            ship,
            sessions,
        }
    }

    pub fn run(self, first: &str) -> LoopEnd {
        self.pass.standing_init();
        let code = self.pass.code();
        let (mut lock, mut bugs) = (LockGate::default(), BugsLook::default());
        Nap::start_wait(self.pass);
        let mut run = Run::new(
            self.pass,
            self.git,
            self.cloud,
            self.queue,
            self.ship,
            self.sessions,
            first,
        );
        run.git.dev_tree();
        if !first.is_empty() {
            run.pass.say(&format!(
                "shipping {} first (the next item builds on it meanwhile)",
                short(first)
            ));
            run.ship.ship(first, "", false);
        }
        loop {
            match run.pass(&mut lock, &mut bugs, &code) {
                Next::End(end) => return end,
                Next::Nap => Nap::of(run.pass, BETWEEN),
                Next::Again => {}
            }
        }
    }
}
