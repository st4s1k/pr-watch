pub trait LandQueue {
    fn item_path(&self, item: &str) -> String;
    fn part_path(&self, item: &str) -> String;
    fn item_parked(&self, item: &str) -> bool {
        let _ = item;
        false
    }
    fn drop_part(&self, item: &str);
    fn joined(&self, _title: &str) -> Option<String> {
        None
    }
    fn drop_joined(&self, _title: &str) {}
    fn close_joins(&self, _title: &str) -> Option<String> {
        None
    }
    fn open_joins(&self, _title: &str) {}
    fn item_text(&self, item: &str) -> String;
    fn queue_done(&self, item: &str, sha: &str) -> bool;
    fn queue_part(&self, item: &str, file: &str, sha: &str) -> bool;
    fn queue_parked(&self, item: &str, why: &str) -> bool;
    fn keep_parked(&self, _item: &str, _branch: &str) {}
    fn drop_parked(&self, _item: &str) {}
}
