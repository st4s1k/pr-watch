use crate::reader::settings::RunsWhere;

pub trait BuildCloud {
    fn runs_on(&self) -> RunsWhere {
        RunsWhere::Mac
    }
    fn cloud_tries(&self, _prefix: &str) -> usize {
        0
    }
    fn commit_here(&self, _sha: &str) -> bool {
        false
    }
    fn on_origin(&self, _sha: &str) -> bool {
        true
    }
    fn local_branches(&self, _sha: &str) -> Vec<String> {
        vec![]
    }
    fn push_branch(&self, _branch: &str) -> bool {
        true
    }
    fn cloud_prompt(&self) -> String {
        String::new()
    }
    fn cloud_wait(&self) -> f64 {
        30.0
    }
    fn cloud_compare(&self) -> Option<String> {
        None
    }
}
