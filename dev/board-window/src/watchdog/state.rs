use crate::control::holds::{Holds, Stop};
use crate::Error;

const HOLDS_UNREAD: &str = ".watchdog-holds-unread";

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
    fn holds(&self) -> Result<Holds, Error>;
    fn keep_stop(&self, id: &str, stop: &Stop);
    fn set_pause(&self, key: &str, why: Option<&str>);
    fn read_topic(&self, _name: &str) -> String {
        String::new()
    }
}

pub(crate) fn read_holds(state: &dyn WatchState) -> Option<Holds> {
    match state.holds() {
        Ok(holds) => {
            if !state.read(HOLDS_UNREAD).is_empty() {
                state.write(HOLDS_UNREAD, "");
                state.say("watchdog: state/holds.json is read again");
            }
            Some(holds)
        }
        Err(err) => {
            let line = format!("watchdog: {err}: nothing is started until it is read again");
            if state.read(HOLDS_UNREAD).trim() != line {
                state.write(HOLDS_UNREAD, &format!("{line}\n"));
                state.say(&line);
            }
            None
        }
    }
}
