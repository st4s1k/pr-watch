pub trait Git {
    fn wt(&self) -> String;
    fn head(&self, dir: &str) -> String;
    fn fetch(&self);
    fn branch_now(&self) -> String;
    fn checkout_branch(&self, branch: &str);
    fn dirty(&self) -> Vec<String>;
    fn ahead(&self, branch: &str) -> Option<u64>;
    fn on_main(&self) -> bool;
    fn message(&self) -> String;
    fn reword(&self, message: &str);
    fn push(&self) -> bool;
    fn changed_since(&self, sha: &str) -> Option<Vec<String>>;
    fn drop_tree(&self, branch: &str);
    fn clean_tree(&self);
    fn delete_branch(&self, branch: &str);
}
