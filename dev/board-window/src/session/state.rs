use crate::control::holds::Bar;
use crate::reader::sources::Step;

pub trait SessionState {
    fn stopped(&self) -> String;
    fn paused(&self) -> Option<Bar>;
    fn mac_wait(&self) -> Option<&'static str> {
        None
    }
    fn came(&self, stop: &str) -> bool;
    fn item_parked(&self, _item: &str) -> bool {
        false
    }
    fn item_session(&self, _folder: &str, _title: &str, _answer: &str, _step: Step) {}
    fn waiting(&self, why: &str);
    fn red(&self) -> Option<String>;
    fn login_read(&self) -> String;
    fn login_write(&self, text: &str);
    fn login_clear(&self);
    fn say(&self, line: &str);
    fn log(&self) -> Vec<String> {
        Vec::new()
    }
    fn write(&self, path: &str, text: &str);
    fn read(&self, path: &str) -> String;
}
