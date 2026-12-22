use super::unkept::Unkept;
use crate::diskfull::DiskFull;
use crate::session::End;
use crate::ship::train::TrainResult;

pub trait LandRun {
    fn t(&self) -> String;
    fn say(&self, line: &str);
    fn disk_free(&self) -> f64 {
        DiskFull::main_free_gb()
    }
    fn flight(&self, args: &[&str]);
    fn session(&self, task: &str, label: &str, item: &str, retry: bool) -> End;
    fn read(&self, path: &str) -> String;
    fn page_tests(&self) -> Vec<String>;
    fn drop_ignored(&self);
    fn check(&self, log: &str) -> bool;
    fn hold(&self);
    fn let_go(&self);
    fn hold_ship(&self);
    fn let_go_ship(&self);
    fn keep_left(&self) -> Result<(), Unkept>;
    fn train_land(&self, _item: &str, _branch: &str, _sha: &str) -> Option<TrainResult> {
        None
    }
}
