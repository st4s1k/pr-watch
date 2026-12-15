use super::settings::Settings;
use crate::ship::macwait::Hold;

pub trait SessionConfig {
    fn charter(&self) -> String;
    fn lane(&self) -> String;
    fn worker_key(&self) -> String {
        String::new()
    }
    fn pauses(&self) -> String;
    fn held(&self) -> String;
    fn guard(&self) -> String;
    fn mcp(&self) -> String;
    fn settings(&self, stage: &str, size: &str) -> Settings;
    fn answer_file(&self, label: &str) -> String;
    fn started(&self, answer: &str);
    fn probe(&self) -> bool;
    fn mac_holds(&self, h: &mut Hold) -> bool;
    fn ram_used(&self) -> Option<u64> {
        None
    }
    fn urgent(&self, _item: &str) -> bool {
        false
    }
    fn gate_fallback(&self) -> bool {
        false
    }
}
