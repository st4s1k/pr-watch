use crate::control::holds::{Holds, Stop};

pub trait WatchState {
    fn tools(&self) -> String;
    fn read(&self, name: &str) -> String;
    fn write(&self, name: &str, text: &str);
    fn there(&self, name: &str) -> bool;
    fn lane_mark(&self, key: &str, kind: &str) -> String;
    fn set_lane_mark(&self, key: &str, kind: &str, text: &str);
    fn say(&self, line: &str);
    fn lines(&self) -> Vec<String>;
    fn stopped(&self) -> bool;
    fn holds(&self) -> Holds;
    fn keep_stop(&self, id: &str, stop: &Stop);
    fn set_pause(&self, key: &str, why: Option<&str>);
    fn read_topic(&self, _name: &str) -> String {
        String::new()
    }
}
