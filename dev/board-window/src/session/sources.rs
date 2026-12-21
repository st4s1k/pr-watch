use super::masters::Masters;
use super::settings::Settings;
use crate::reader::settings::Source;
use crate::reader::sources::Step;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Room {
    pub step: Option<Step>,
    pub why: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StageOrder {
    pub steps: Vec<Step>,
    pub pinned: Option<Step>,
    pub unread: Option<String>,
}

pub trait SessionSources {
    fn order(&self, stage: &str) -> StageOrder;
    fn settings_of(&self, _step: &Step, _stage: &str, _size: &str) -> Option<Settings> {
        None
    }
    fn pick(&self, stage: &str) -> Source;
    fn masters(&self) -> Masters;
    fn ready(&self, step: &Step) -> bool;
    fn agy_key(&self, _step: &Step) -> bool {
        true
    }
    fn agy_refused(&self, step: &Step, words: &str, until: i64);
    fn agy_exhausted(&self, step: &Step, until: i64) {
        self.agy_refused(step, "quota exhausted", until);
    }
    fn agy_until(&self, steps: &[Step]) -> Option<i64>;
    fn room_on(&self, pools: &[Step]) -> Room;
    fn week_full(&self) -> bool {
        false
    }
    fn waits_for_room(&self, label: &str, back: Option<i64>, full: bool, why: &str);
    fn agy_missed(&self, step: &Step) -> u32;
    fn agy_ok(&self, step: &Step);
    fn read_quota(&self, _force: bool) -> Option<crate::reader::quota::Quota> {
        None
    }
}
