pub mod bugshold;
pub mod cargo;
pub mod checked;
pub mod cicheck;
pub mod cirun;
pub mod ciworld;
pub mod clash;
pub mod clock;
mod clonewaits;
pub mod cloudcheck;
pub mod covered;
pub mod devchecks;
pub mod each;
pub mod flight;
pub mod freeze;
pub mod git;
pub mod handpush;
pub mod held;
pub mod hold;
pub mod joins;
pub mod lane;
pub mod leftovers;
pub mod lints;
pub mod liveclone;
pub mod macwait;
mod noteedit;
pub mod notes;
pub mod onmain;
pub mod ownchecks;
pub mod packages;
pub mod park;
pub mod parsed;
pub mod pictures;
pub mod process;
pub mod prw;
pub mod push;
pub mod queue;
pub mod queueby;
pub mod rebase;
pub mod release;
mod runnerfail;
mod savedchecks;
pub mod sessionend;
pub mod shipenv;
pub mod shipped;
pub mod shipping;
pub mod shipworld;
pub mod steps;
pub mod suite;
pub mod symbols;
pub mod taken;
pub mod train;
pub mod trainworld;
pub mod trylock;
pub mod underway;
pub mod undoes;
pub mod warning;
pub mod world;
pub mod wrong;

pub use clock::Clock;
pub use git::{CloudChecks, DraftRelease, Git, HandRefusal, ReleaseState};
pub use joins::ShipJoins;
pub use queue::ShipQueue;
pub use release::ShipRelease;
pub use shipworld::{ItemText, ShipWorld};

use crate::diskfull::DiskFull;

#[derive(Clone, Debug, PartialEq)]
pub enum Replayed {
    On(String),
    Failed,
    Clashes,
    WaitsForSource,
}

impl Replayed {
    pub fn sha(self) -> String {
        match self {
            Replayed::On(moved) => moved,
            _ => String::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Commit {
    pub sha: String,
    pub subject: String,
}

pub(crate) const MAIN: &str = "origin/main";

pub fn wait_for_room(clock: &dyn Clock, release: &dyn ShipRelease, sha: &str) {
    let full = DiskFull::words(release.disk_free());
    release.say(&format!(
        "  {} waits, {full}: checked again when there is room",
        short(sha)
    ));
    crate::standing::update_current(|s, now| {
        s.set_wait(crate::standing::WaitWhy::DiskFull, None, now);
    });
    DiskFull::wait(|seconds| {
        clock.sleep(seconds);
        release.disk_free()
    });
    crate::standing::update_current(crate::standing::Standing::clear_wait);
}

pub fn short(sha: &str) -> String {
    sha.chars().take(7).collect()
}

pub fn valid_sha(sha: &str) -> bool {
    (7..=40).contains(&sha.len()) && sha.bytes().all(|b| b.is_ascii_hexdigit())
}
