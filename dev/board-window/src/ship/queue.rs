use crate::testsjob::bugs::Found;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct QueuedFailures {
    pub ids: Vec<String>,
    pub skipped: Vec<String>,
}

pub trait Topics {
    fn write_topic(&self, name: &str, text: &str) -> bool;
    fn append_topic(&self, name: &str, text: &str) -> bool;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParkOutcome {
    Parked { title: String, slug: String },
    NotFound,
    Refused(String),
}

pub trait ShipQueue: Topics {
    fn queue_parked(&self, names: &[String], why: &str, build: &str) -> ParkOutcome;
    fn mark_parked(&self, slug: &str, sha: &str);
    fn queued_as(&self, folder: &str, title: &str) -> bool;
    fn not_last_part(&self, folder: &str, title: &str, ahead: u32) -> bool;
    fn queue_done(&self, folder: &str, title: &str, sha: &str) -> String;
    fn queued_now(&self, folder: &str) -> Option<Vec<String>>;
    fn unmet_needs(&self, folder: &str) -> Vec<String>;
    fn held_by_hand(&self, folder: &str) -> Vec<String>;
    fn freeze(&self, folder: &str) -> Option<Vec<String>>;
    fn keep_freeze(&self, folder: &str, ids: &[String]);
    fn mark_high(&self, folder: &str, ids: &[String]);
    fn queue_failures(
        &self,
        sha: &str,
        log: &str,
        failed: &[String],
        found: Found,
    ) -> QueuedFailures;
    fn parked_text(&self, folder: &str, id: &str) -> Option<(String, String)>;
    fn queued_text(&self, _folder: &str, _id: &str) -> Option<(String, String)> {
        None
    }
}
