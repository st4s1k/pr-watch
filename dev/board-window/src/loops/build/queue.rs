use crate::loops::pick::Pick;

pub trait BuildQueue: QueueListed {
    fn lane(&self) -> String;
    fn new_items(&self) -> Vec<String>;
    fn groom(&self, added: &[String]);
    fn turn(&self, item: &str);
    fn work_at(&self, sha: &str) -> Vec<Pick>;
    fn item_text(&self, _title: &str) -> String {
        String::new()
    }
    fn first_item(&self, _sha: &str) -> String {
        String::new()
    }
    fn part_path(&self, item: &str, n: u32) -> String;
    fn drop_part(&self, item: &str, n: u32);
    fn parts(&self, item: &str) -> usize;
    fn claim(&self, item: &str) -> bool;
    fn first_lifted(&self) -> Option<Pick>;
    fn picture_ready(&self, _pick: &Pick) -> bool {
        true
    }
    fn drop_item(&self, title: &str, why: &str);
    fn later_item(&self, title: &str, why: &str);
}

pub trait QueueListed {
    fn listed(&self, title: &str) -> Option<bool>;
}
