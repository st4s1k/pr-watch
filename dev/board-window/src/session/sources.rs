use super::masters::Masters;
use super::settings::Settings;
use crate::reader::settings::Source;
use crate::reader::sources::{Orders, Step};
use std::collections::BTreeMap;

pub trait SessionSources {
    fn order(&self, stage: &str) -> Vec<Step>;
    fn excluded(&self) -> BTreeMap<String, Vec<String>> {
        Orders::default_excluded()
    }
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
    fn agy_until(&self, steps: &[Step]) -> Option<i64>;
    fn no_room(&self) -> bool;
    fn week_full(&self) -> bool {
        false
    }
    fn waits_for_room(&self, label: &str, back: Option<i64>, full: bool);
    fn agy_missed(&self, step: &Step) -> u32;
    fn agy_ok(&self, step: &Step);
}
