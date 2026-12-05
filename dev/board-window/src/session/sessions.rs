use super::cloudstart::CloudStart;
use crate::reader::agy::AgyCatalog;

pub trait Sessions {
    fn claude(&self, answer: &str, label: &str, args: &[String], bin: &str);
    fn agy_signed_in(&self, _answer: &str) -> bool {
        false
    }
    fn company(&self, _text: &str) -> bool {
        false
    }
    fn agy_note(&self) -> String;
    fn agy_guard_dir(&self, answer: &str) -> String;
    fn agy_guard_drop(&self, dir: &str);
    fn agy_catalog(&self) -> AgyCatalog {
        AgyCatalog::fallback("no list was read")
    }
    fn credit_used_up(&self, next: &str);
    fn commit_of(&self, sha: &str) -> String;
    fn cloud_start(&self, _task: &str) -> CloudStart {
        CloudStart::said("")
    }
    fn cloud_tip(&self, _branch: &str) -> Option<(String, String)> {
        None
    }
    fn cloud_blocked(&self, _why: &str) {}
    fn usage(&self, sids: &[String]) -> String;
}
