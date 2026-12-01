pub mod baseline;
pub mod cargo;
pub mod checked;
pub mod clash;
pub mod covered;
pub mod docs;
pub mod each;
pub mod flight;
pub mod freeze;
pub mod held;
pub mod hold;
pub mod lane;
pub mod leftovers;
pub mod lints;
pub mod macwait;
pub mod park;
pub mod parsed;
pub mod process;
pub mod prw;
pub mod push;
pub mod queueby;
pub mod rebase;
pub mod release;
pub mod sessionend;
pub mod shipped;
pub mod shipping;
pub mod suite;
pub mod warning;
pub mod world;
pub mod wrong;

use crate::diskfull::DiskFull;
use crate::Error;
use cargo::Checks;
use flight::Flight;
use macwait::MacWait;
use sessionend::SessionEnd;

pub trait World {
    fn hold(&mut self, what: &str, next: &str);
    fn let_go(&mut self);
    fn fetch(&mut self);
    fn main_head(&mut self) -> String;
    fn say(&mut self, line: &str);
    fn sleep(&mut self, seconds: u64);
    fn disk_free(&mut self) -> f64 {
        DiskFull::main_free_gb()
    }
    fn subject(&mut self, sha: &str) -> String;
    fn queue_parked(
        &mut self,
        names: &[String],
        why: &str,
        build: &str,
    ) -> Option<(String, String)>;
    fn mark_parked(&mut self, slug: &str, sha: &str);
    fn shipped(&mut self, sha: &str);
    fn newest_tag(&mut self) -> String;
    fn changelog_at(&mut self, sha: &str) -> String;
    fn shipped_since(&mut self, sha: &str) -> Vec<String>;
    fn kind_left(&mut self) -> String;
    fn keep_kind(&mut self, kind: &str);
    fn cut(&mut self, version: &str, sha: &str) -> bool;
    fn keep_failed(&mut self, version: &str) -> String;
    fn mac_waits(&mut self) -> Result<Vec<MacWait>, Error>;
    fn is_ancestor(&mut self, a: &str, b: &str) -> bool;
    fn replay(&mut self, sha: &str) -> Replayed;
    fn wait_for_source(&mut self) -> bool;
    fn changed_in(&mut self, range: &str) -> Vec<String>;
    fn free_cargo(&mut self, sha: &str, checks: &Checks) -> (Vec<String>, String);
    fn push(&mut self, sha: &str) -> bool;
    fn flight(&mut self, folder: &str) -> Option<Flight>;
    fn set_flight(&mut self, folder: &str, record: Option<&Flight>);
    fn queued_as(&mut self, folder: &str, title: &str) -> bool;
    fn not_last_part(&mut self, folder: &str, title: &str, ahead: u32) -> bool;
    fn queue_done(&mut self, folder: &str, title: &str, sha: &str) -> String;
    fn queued_now(&mut self, folder: &str) -> Option<Vec<String>>;
    fn unmet_needs(&mut self, folder: &str) -> Vec<String>;
    fn held_by_hand(&mut self, folder: &str) -> Vec<String>;
    fn freeze(&mut self, folder: &str) -> Option<Vec<String>>;
    fn keep_freeze(&mut self, folder: &str, ids: &[String]);
    fn suite(&mut self, sha: &str) -> suite::Suite;
    fn mark_high(&mut self, folder: &str, ids: &[String]);
    fn queue_failures(&mut self, sha: &str, log: &str, failed: &[String]) -> Vec<String>;
    fn parked_text(&mut self, folder: &str, id: &str) -> Option<(String, String)>;
    fn write_topic(&mut self, name: &str, text: &str) -> bool;
    fn gate_wait(&mut self) -> Option<i64>;
    fn tag_at(&mut self) -> i64;
    fn seconds(&mut self) -> i64;
    fn docs_swept_at(&mut self) -> Option<i64>;
    fn docs_wait_began(&mut self) -> Option<i64>;
    fn docs_stopped(&mut self) -> Option<String>;
    fn docs_sweep(&mut self, head: &str) -> Result<Vec<String>, Error>;
}

#[derive(Clone, Debug, PartialEq)]
pub enum Replayed {
    On(String),
    Failed,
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

pub trait ShipWorld: World {
    fn is_commit(&mut self, sha: &str) -> bool;
    fn changed(&mut self, sha: &str) -> Vec<String>;
    fn file_at(&mut self, sha: &str, path: &str) -> Option<String>;
    fn parse(&mut self, path: &str, text: &str) -> parsed::Parsed;
    fn write(&mut self, path: &str, text: &str);
    fn log_of(&mut self, kind: &str, sha: &str) -> String;
    fn fix_tree(&mut self, sha: &str) -> bool;
    fn cargo(&mut self, sha: &str, log: &str, checks: &Checks) -> Vec<String>;
    fn base_commits(&mut self, sha: &str) -> Vec<Commit>;
    fn names_item(&mut self, subject: &str) -> bool;
    fn item_text(&mut self, title: &str) -> Option<String>;
    fn item_done(&mut self, title: &str, sha: &str) -> bool;
    fn parked_slug(&mut self, title: &str) -> Option<String>;
    fn bugs_queued(&mut self) -> usize;
    fn joined(&mut self, _title: &str) -> Option<String> {
        None
    }
    fn drop_joined(&mut self, _title: &str) {}
    fn close_joins(&mut self, _title: &str) -> Option<String> {
        None
    }
    fn open_joins(&mut self, _title: &str) {}
    fn fix_session(
        &mut self,
        prompt: &str,
        retry: bool,
        sha: &str,
        title: &str,
        seen: Option<&str>,
    ) -> SessionEnd;
}

pub(crate) const MAIN: &str = "origin/main";

pub fn wait_for_room<W: World + ?Sized>(w: &mut W, sha: &str) {
    let full = DiskFull::words(w.disk_free());
    w.say(&format!(
        "  {} waits, {full}: checked again when there is room",
        short(sha)
    ));
    DiskFull::wait(|seconds| {
        w.sleep(seconds);
        w.disk_free()
    });
}

pub fn short(sha: &str) -> String {
    sha.chars().take(7).collect()
}
