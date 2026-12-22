use crate::loops::plan::Ask;
use crate::session::waits::Ready;
use crate::session::End;

pub trait Sessions {
    fn off_subscription(&self) -> bool;
    fn off_subscription_for(&self, _size: &str) -> bool {
        self.off_subscription()
    }
    fn prompt(&self) -> String;
    fn plan_prompt(&self) -> String;
    fn review_prompt(&self) -> String;
    fn review_on(&self, size: &str) -> String;
    fn plan_file(&self, slug: &str) -> String;
    fn plan_path(&self, slug: &str) -> String;
    fn session(&self, task: &str, label: &str, size: &str, item: &str, ask: &Ask) -> End;
    fn ready(&self) -> Ready;
    fn over(&self) -> Option<u32> {
        None
    }
    fn leave(&self) {}
}
