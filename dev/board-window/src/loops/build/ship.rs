pub trait BuildShip: ParkedBuilds {
    fn test_rules(&self, base: &str) -> String;
    fn ship(&self, sha: &str, title: &str, past: bool);
    fn resumable(&self) -> Option<(String, String)>;
    fn held_behind(&self) -> bool;
    fn follow(&self, sha: &str, from: &str, title: &str) -> String;
    fn shipped(&self) -> String;
    fn last_shipped(&self) -> String;
    fn park(&self, sha: &str, why: &str, title: &str) -> bool;
    fn retry_alone(&self, title: &str, why: &str) -> bool;
    fn sweep(&self, verb: &str);
    fn recheck(&self, sha: &str, tests: &[String]) -> Option<Vec<String>>;
    fn bugs_queued(&self) -> Option<usize>;
    fn mark_bugs(&self, n: usize);
}

pub trait ParkedBuilds {
    fn parked_build(&self, _title: &str) -> Option<String> {
        None
    }
    fn drop_parked(&self, _title: &str) {}
    fn keep_build(&self, _title: &str, _sha: &str, _from: &str) {}
    fn parked_from(&self, _sha: &str) -> String {
        String::new()
    }
}
