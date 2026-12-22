use super::cargo::Checks;
use super::parsed::Parsed;
use super::sessionend::SessionEnd;
use super::steps::Steps;
use super::Commit;

pub trait ShipWorld {
    fn is_commit(&self, sha: &str) -> bool;
    fn changed(&self, sha: &str) -> Option<Vec<String>>;
    fn file_at(&self, sha: &str, path: &str) -> Option<String>;
    fn parse(&self, path: &str, text: &str) -> Parsed;
    fn write(&self, path: &str, text: &str);
    fn log_of(&self, kind: &str, sha: &str) -> String;
    fn fix_tree(&self, sha: &str) -> bool;
    fn cargo(&self, sha: &str, log: &str, checks: &Checks, steps: Steps) -> Vec<String>;
    fn base_commits(&self, sha: &str) -> Vec<Commit>;
    fn names_item(&self, subject: &str) -> bool;
    fn item_text(&self, title: &str) -> Option<String>;
    fn item_done(&self, title: &str, sha: &str) -> bool;
    fn parked_slug(&self, title: &str) -> Option<String>;
    fn bugs_queued(&self) -> Option<usize>;
    fn fix_session(
        &self,
        prompt: &str,
        retry: bool,
        sha: &str,
        title: &str,
        seen: Option<&str>,
    ) -> SessionEnd;
}
